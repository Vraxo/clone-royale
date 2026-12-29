//! Card plays: hand cycling, spell casting and unit spawning.
//! Entry points: `play_card`, `spawn_card`, `rotate_card`.

use super::cards::{card_def, CardDef, CardKind, UnitStats};
use super::constants::*;
use super::formation::formation_offsets;
use super::state::GameState;
use super::types::*;

impl GameState {
    /// Plays `card_id` for `side`. Returns `false` if it is not in hand or unaffordable.
    ///
    /// * Spells use `target_x` / `target_y`, falling back to the enemy tower in
    ///   `lane` (then the enemy keep) and to a default y near the enemy side.
    /// * Units spawn at `placement` when given, otherwise at the lane centre.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn play_card(
        &mut self,
        side: Side,
        card_id: CardId,
        lane: Lane,
        target_x: Option<f64>,
        target_y: Option<f64>,
        placement: Option<(f64, f64)>,
    ) -> Result<(), PlayError> {
        let card = card_def(card_id);
        {
            let runtime = self.side(side);
            if !runtime.hand.contains(&card_id) {
                return Err(PlayError::NotInHand);
            }
            if runtime.energy < (card.cost as f64) {
                return Err(PlayError::Unaffordable);
            }
        }
        self.side_mut(side).energy -= card.cost as f64;
        self.rotate_card(side, card_id);

        match card.kind {
            CardKind::Spell(spell) => {
                let enemy_towers: Vec<Tower> = self
                    .towers
                    .iter()
                    .filter(|tower| tower.side != side && tower.hp > 0.0)
                    .copied()
                    .collect();
                let default_tower = enemy_towers
                    .iter()
                    .find(|tower| tower.kind == TowerKind::Watchtower && tower.lane == Some(lane))
                    .or_else(|| enemy_towers.iter().find(|tower| tower.kind == TowerKind::Keep))
                    .copied();

                let x = target_x
                    .or(default_tower.map(|tower| tower.x))
                    .unwrap_or_else(|| lane_x(lane));
                let y = target_y
                    .or(default_tower.map(|tower| tower.y))
                    .unwrap_or(if side == Side::Blue { 180.0 } else { 780.0 });

                if let Some(duration) = spell.projectile_duration {
                    let start_y = if side == Side::Blue {
                        FIELD_HEIGHT - 50.0
                    } else {
                        50.0
                    };
                    self.add_projectile(
                        side,
                        x,
                        start_y,
                        None,
                        x,
                        y,
                        spell.damage,
                        spell.radius,
                        ProjectileSource::Spell(card_id),
                        duration,
                        spell.tower_damage_multiplier,
                    );
                } else if let Some(stun) = spell.stun_duration {
                    self.resolve_jolt(side, x, y, spell.damage, spell.radius, stun, spell.tower_damage_multiplier);
                }
            }
            CardKind::Troop(unit) => self.spawn_card(side, &card, unit, false, lane, placement),
            CardKind::Building(unit) => self.spawn_card(side, &card, unit, true, lane, placement),
        }

        Ok(())
    }

    /// Moves the played card to the back of the queue and draws the next one.
    fn rotate_card(&mut self, side: Side, card_id: CardId) {
        let runtime = self.side_mut(side);
        let Some(index) = runtime.hand.iter().position(|card| *card == card_id) else {
            return;
        };
        runtime.hand.remove(index);
        if runtime.draw_pile.is_empty() {
            return;
        }
        let next_card = runtime.draw_pile.remove(0);
        runtime.hand.push(next_card);
        runtime.draw_pile.push(card_id);
        runtime.cards_played += 1;
    }

    fn spawn_card(
        &mut self,
        side: Side,
        card: &CardDef,
        unit: UnitStats,
        is_building: bool,
        lane: Lane,
        placement: Option<(f64, f64)>,
    ) {
        let direction = side.direction();
        let center_x = placement.map(|(x, _)| x).unwrap_or_else(|| lane_x(lane));
        let base_y = placement.map(|(_, y)| y).unwrap_or(match (is_building, side) {
            (true, Side::Blue) => 690.0,
            (true, Side::Red) => 270.0,
            (false, Side::Blue) => 748.0,
            (false, Side::Red) => 212.0,
        });

        let count = card.count;
        let appearance_delay = 1.0;
        let stagger_interval = if count > 1 {
            (0.05_f64).min(0.45 / (count as f64 - 1.0))
        } else {
            0.0
        };
        let formation = formation_offsets(count, unit.radius, direction);

        for (index, (offset_x, offset_y)) in formation.into_iter().enumerate() {
            let x = center_x + offset_x;
            let y = base_y + offset_y;
            let deploy_duration = card.deploy_time + index as f64 * stagger_interval;

            // Kept so the RNG sequence stays stable across spawns.
            let _visual_seed = self.next_random();

            let id = self.alloc_id();
            let attack_cooldown = 0.25 + self.next_random() * 0.35;
            let formation_slot = if !is_building && unit.paired_formation && count == 2 {
                Some(if index == 0 { PairSlot::First } else { PairSlot::Second })
            } else {
                None
            };

            self.units.push(Unit {
                id,
                side,
                card_id: card.id,
                unit_type: unit.unit_type,
                lane,
                is_building,
                x,
                y,
                facing: if side == Side::Blue {
                    -std::f64::consts::FRAC_PI_2
                } else {
                    std::f64::consts::FRAC_PI_2
                },
                hp: unit.hp,
                max_hp: unit.hp,
                radius: unit.radius,
                mass: unit.mass,
                speed: if is_building { 0.0 } else { unit.speed },
                is_air: !is_building && unit.is_air,
                formation_slot,
                damage: unit.damage,
                range: unit.range,
                attack_interval: unit.attack_interval,
                attack_cooldown,
                attack: unit.attack,
                splash_radius: unit.splash_radius,
                can_target_air: unit.can_target_air,
                targets_buildings_only: unit.targets_buildings_only,
                lifetime: unit.lifetime.map(|duration| Lifetime {
                    duration,
                    elapsed: 0.0,
                }),
                appearance_delay,
                deploy_remaining: deploy_duration,
                stun_remaining: 0.0,
            });
        }
    }
}
