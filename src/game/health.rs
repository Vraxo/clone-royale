//! Damage application (`src/game/health.ts`) and area damage
//! (`src/game/areaDamage.ts`).

use super::state::GameState;
use super::targeting::distance;
use super::types::{EffectStyle, EntityId, GameEvent, GameLogEvent, Side, TowerKind};

/// Applies `damage` to a unit or tower. Emits death/activation/destruction
/// events and the matching visual effects. Unknown or already-dead ids are ignored.
pub fn damage_target(state: &mut GameState, target: EntityId, damage: f64) {
    if let Some(index) = state.unit_index(target) {
        let was_alive = state.units[index].hp > 0.0;
        state.units[index].hp -= damage;
        let now_dead = state.units[index].hp <= 0.0;
        let unit = state.units[index];

        if was_alive && now_dead {
            state.push_simulation_event(GameEvent::UnitDied {
                unit_id: unit.id,
                unit_type: unit.unit_type,
                side: unit.side,
            });
        }
        state.spawn_effect(unit.x, unit.y, 0.22, 11.0, EffectStyle::Hit, None);
        if was_alive && now_dead {
            state.spawn_effect(unit.x, unit.y, 0.42, 25.0, EffectStyle::Death, Some(unit.side));
        }
        return;
    }

    let Some(index) = state.tower_index(target) else {
        return;
    };
    if state.towers[index].hp <= 0.0 {
        return;
    }

    state.towers[index].hp = (state.towers[index].hp - damage).max(0.0);
    let tower = state.towers[index];

    state.spawn_effect(tower.x, tower.y, 0.24, 30.0, EffectStyle::Hit, Some(tower.side));
    if tower.hp <= 0.0 {
        state.spawn_effect(tower.x, tower.y, 0.55, 48.0, EffectStyle::Death, Some(tower.side));
    }

    if tower.kind == TowerKind::King && !tower.activated {
        state.towers[index].activated = true;
        state.push_simulation_event(GameEvent::TowerActivated {
            tower_id: tower.id,
            side: tower.side,
        });
    }

    if tower.hp <= 0.0 {
        state.add_event(GameLogEvent::TowerDestroyed {
            side: tower.side,
            tower_kind: tower.kind,
        });

        if tower.kind == TowerKind::Princess {
            state.push_simulation_event(GameEvent::TowerDestroyed {
                tower_id: tower.id,
                tower_kind: TowerKind::Princess,
                side: tower.side,
            });
            // A fallen Princess Tower activates its side's King Tower.
            let king_index = state
                .towers
                .iter()
                .position(|candidate| candidate.side == tower.side && candidate.kind == TowerKind::King);
            if let Some(king_index) = king_index {
                if !state.towers[king_index].activated {
                    state.towers[king_index].activated = true;
                    let king_id = state.towers[king_index].id;
                    state.push_simulation_event(GameEvent::TowerActivated {
                        tower_id: king_id,
                        side: tower.side,
                    });
                }
            }
        } else {
            state.push_simulation_event(GameEvent::TowerDestroyed {
                tower_id: tower.id,
                tower_kind: TowerKind::King,
                side: tower.side,
            });
        }
    }
}

/// Damage dealt to every enemy unit and tower within reach of an impact point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AreaDamage {
    /// Attacker side; friendly units and towers are never hit.
    pub side: Side,
    pub x: f64,
    pub y: f64,
    /// Reach measured from the impact point to each target's edge.
    pub radius: f64,
    pub unit_damage: f64,
    pub tower_damage: f64,
    /// Melee splash cannot reach flying troops.
    pub skip_air_troops: bool,
    /// When set, surviving units and towers are stunned for this many seconds.
    pub stun_duration: Option<f64>,
}

pub fn apply_area_damage(state: &mut GameState, area: AreaDamage) {
    for index in 0..state.units.len() {
        let unit = state.units[index];
        if unit.side == area.side || !unit.is_live() || !unit.has_appeared() {
            continue;
        }
        if area.skip_air_troops && unit.is_air_troop() {
            continue;
        }
        if distance(area.x, area.y, unit.x, unit.y) > area.radius + unit.radius {
            continue;
        }

        damage_target(state, unit.id, area.unit_damage);
        if let Some(stun) = area.stun_duration {
            if state.units[index].is_live() {
                let current = state.units[index].stun_remaining;
                state.units[index].stun_remaining = current.max(stun);
            }
        }
    }

    for index in 0..state.towers.len() {
        let tower = state.towers[index];
        if tower.side == area.side || tower.hp <= 0.0 {
            continue;
        }
        if distance(area.x, area.y, tower.x, tower.y) > area.radius + tower.radius {
            continue;
        }

        damage_target(state, tower.id, area.tower_damage);
        if let Some(stun) = area.stun_duration {
            if state.towers[index].hp > 0.0 {
                let current = state.towers[index].stun_remaining;
                state.towers[index].stun_remaining = current.max(stun);
            }
        }
    }
}
