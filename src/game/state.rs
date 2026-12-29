//! Match state and shared helpers.

use super::cards::STARTER_DECK;
use super::constants::*;
use super::types::*;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct GameState {
    pub time: f64,
    pub phase: MatchPhase,
    /// Banners each side held when overtime began, indexed by [`Side::index`].
    pub overtime_start_banners: Option<[u32; 2]>,
    pub game_over: bool,
    pub winner: Option<Outcome>,
    pub units: Vec<Unit>,
    pub towers: Vec<Tower>,
    pub projectiles: Vec<Projectile>,
    pub effects: Vec<Effect>,
    pub sides: [SideState; 2],
    pub next_id: u32,
    pub seed: u32,
}

impl SideState {
    fn new() -> Self {
        SideState {
            energy: STARTING_ENERGY,
            hand: STARTER_DECK[..4].to_vec(),
            draw_pile: STARTER_DECK[4..].to_vec(),
            think_in: 0.55,
            cards_played: 0,
        }
    }
}

impl GameState {
    /// Creates a fresh match. `seed == 0` is mapped to `1`, as the rules require.
    pub fn new(seed: u32) -> Self {
        let mut state = GameState {
            time: 0.0,
            phase: MatchPhase::Regulation,
            overtime_start_banners: None,
            game_over: false,
            winner: None,
            units: Vec::new(),
            towers: Vec::new(),
            projectiles: Vec::new(),
            effects: Vec::new(),
            sides: [SideState::new(), SideState::new()],
            next_id: 1,
            seed: if seed == 0 { 1 } else { seed },
        };

        state.add_tower(Side::Red, TowerKind::Watchtower, Some(Lane::Left), LANE_LEFT_X, WATCHTOWER_TOWER_Y);
        state.add_tower(Side::Red, TowerKind::Watchtower, Some(Lane::Right), LANE_RIGHT_X, WATCHTOWER_TOWER_Y);
        state.add_tower(Side::Red, TowerKind::Keep, None, KEEP_X, KEEP_TOWER_Y);
        state.add_tower(
            Side::Blue,
            TowerKind::Watchtower,
            Some(Lane::Left),
            LANE_LEFT_X,
            FIELD_HEIGHT - WATCHTOWER_TOWER_Y,
        );
        state.add_tower(
            Side::Blue,
            TowerKind::Watchtower,
            Some(Lane::Right),
            LANE_RIGHT_X,
            FIELD_HEIGHT - WATCHTOWER_TOWER_Y,
        );
        state.add_tower(Side::Blue, TowerKind::Keep, None, KEEP_X, FIELD_HEIGHT - KEEP_TOWER_Y);

        state
    }

    fn add_tower(&mut self, side: Side, kind: TowerKind, lane: Option<Lane>, x: f64, y: f64) {
        let keep = kind == TowerKind::Keep;
        let max_hp = if keep { 2800.0 } else { 1650.0 };
        let id = self.alloc_id();
        self.towers.push(Tower {
            id,
            side,
            kind,
            lane,
            x,
            y,
            hp: max_hp,
            max_hp,
            radius: if keep { 60.0 } else { 45.0 },
            damage: if keep { 92.0 } else { 76.0 },
            range: if keep { 275.0 } else { 245.0 },
            attack_interval: if keep { 0.95 } else { 1.05 },
            attack_cooldown: 0.3,
            stun_remaining: 0.0,
        });
    }

    /// Current copy of the unit with this id, if it is still in the match.
    #[must_use]
    pub fn unit_by_id(&self, id: EntityId) -> Option<Unit> {
        self.units.iter().find(|unit| unit.id == id).copied()
    }

    /// Current copy of the tower with this id, if it is still in the match.
    #[must_use]
    pub fn tower_by_id(&self, id: EntityId) -> Option<Tower> {
        self.towers.iter().find(|tower| tower.id == id).copied()
    }

    pub fn alloc_id(&mut self) -> EntityId {
        let id = EntityId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Seeded mulberry32-style generator. Gameplay randomness must come from here
    /// so that replays and every host stay in lockstep.
    pub fn next_random(&mut self) -> f64 {
        self.seed = self.seed.wrapping_add(0x6D2B_79F5);
        let mut value = self.seed;
        value = (value ^ (value >> 15)).wrapping_mul(value | 1);
        value ^= value.wrapping_add((value ^ (value >> 7)).wrapping_mul(value | 61));
        f64::from(value ^ (value >> 14)) / 4_294_967_296.0
    }

    pub fn side(&self, side: Side) -> &SideState {
        &self.sides[side.index()]
    }

    pub fn side_mut(&mut self, side: Side) -> &mut SideState {
        &mut self.sides[side.index()]
    }

    /// Enemy watchtower towers destroyed by `side` (its banners).
    #[must_use]
    pub fn banner_count(&self, side: Side) -> u32 {
        self.towers
            .iter()
            .filter(|tower| tower.side != side && tower.kind == TowerKind::Watchtower && tower.hp <= 0.0)
            .count() as u32
    }

    pub fn push_effect(
        &mut self,
        x: f64,
        y: f64,
        lifetime: f64,
        radius: f64,
        style: EffectStyle,
        side: Option<Side>,
    ) {
        let id = self.alloc_id();
        self.effects.push(Effect {
            id,
            x,
            y,
            age: 0.0,
            lifetime,
            radius,
            style,
            side,
        });
    }

    /// Ages visual effects and drops the ones that have finished.
    pub fn update_effects(&mut self, dt: f64) {
        for effect in self.effects.iter_mut() {
            effect.age += dt;
        }
        self.effects.retain(|effect| effect.age < effect.lifetime);
    }

    /// Applies damage to a unit or tower by id, with hit and death feedback.
    /// Units may go below zero; towers clamp at zero, as the rules require.
    pub fn damage_target(&mut self, target_id: EntityId, damage: f64) {
        if let Some(index) = self.units.iter().position(|unit| unit.id == target_id) {
            let unit = self.units[index];
            let was_alive = unit.hp > 0.0;
            let new_hp = unit.hp - damage;
            self.units[index].hp = new_hp;

            self.push_effect(unit.x, unit.y, 0.22, 11.0, EffectStyle::Hit, None);
            if was_alive && new_hp <= 0.0 {
                self.push_effect(unit.x, unit.y, 0.42, 25.0, EffectStyle::Death, Some(unit.side));
            }
            return;
        }

        let Some(index) = self.towers.iter().position(|tower| tower.id == target_id) else {
            return;
        };
        let tower = self.towers[index];
        if tower.hp <= 0.0 {
            return;
        }

        let new_hp = (tower.hp - damage).max(0.0);
        self.towers[index].hp = new_hp;
        self.push_effect(tower.x, tower.y, 0.24, 30.0, EffectStyle::Hit, Some(tower.side));
        if new_hp == 0.0 {
            self.push_effect(tower.x, tower.y, 0.55, 48.0, EffectStyle::Death, Some(tower.side));
        }
    }
}
