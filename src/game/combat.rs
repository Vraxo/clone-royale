//! Unit updates: deployment, stuns, attacks, movement and footsteps
//! (`src/game/combat.ts`, `unitAttacks.ts`, `unitDeployment.ts`,
//! `unitMovementEvents.ts`, `lifetime.ts`).

use std::collections::HashSet;

use super::collision::resolve_unit_collisions;
use super::health::{apply_area_damage, damage_target, AreaDamage};
use super::movement::{keep_ground_units_on_bridges, move_unit_toward_target};
use super::projectiles::{add_projectile, NewProjectile};
use super::state::GameState;
use super::targeting::{distance, find_enemy_tower, find_enemy_unit};
use super::types::{
    EffectStyle, EntityId, GameEvent, Lifetime, ProjectileSource, Side, Unit, UnitAttack,
    UnitType,
};

/// Detection range for troops: at least 105, or attack range plus 65.
pub const MIN_DETECTION_RANGE: f64 = 105.0;
pub const DETECTION_RANGE_BONUS: f64 = 65.0;

/// Seconds between footstep events for each walking unit type.
#[must_use]
pub fn step_interval(unit_type: UnitType) -> Option<f64> {
    match unit_type {
        UnitType::Knight => Some(0.56),
        UnitType::Valkyrie => Some(0.58),
        UnitType::MiniPekka => Some(0.42),
        UnitType::Giant => Some(0.62),
        UnitType::Skeleton => Some(0.5),
        UnitType::Archer => Some(0.48),
        UnitType::BabyDragon => Some(0.58),
        UnitType::Cannon => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PendingMeleeAttack {
    target_id: EntityId,
    damage: f64,
    side: Side,
    x: f64,
    y: f64,
    splash_radius: f64,
    effect_style: EffectStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct AttackTarget {
    id: EntityId,
    x: f64,
    y: f64,
}

fn melee_effect_style(unit_type: UnitType) -> EffectStyle {
    match unit_type {
        UnitType::Valkyrie => EffectStyle::Spin,
        UnitType::Giant => EffectStyle::Blunt,
        _ => EffectStyle::Slash,
    }
}

/// Starts an attack. Melee hits resolve at the end of the frame; projectiles fly.
fn attack_unit(
    state: &mut GameState,
    attacker_index: usize,
    target: AttackTarget,
    pending: &mut Vec<PendingMeleeAttack>,
) {
    let attacker = state.units[attacker_index];
    state.units[attacker_index].attack_cooldown = attacker.attack_interval;
    state.push_simulation_event(GameEvent::UnitAttacked {
        unit_id: attacker.id,
        unit_type: attacker.unit_type,
        side: attacker.side,
    });

    match attacker.attack {
        UnitAttack::Melee => {
            pending.push(PendingMeleeAttack {
                target_id: target.id,
                damage: attacker.damage,
                side: attacker.side,
                x: target.x,
                y: target.y,
                splash_radius: attacker.splash_radius,
                effect_style: melee_effect_style(attacker.unit_type),
            });
            state.push_simulation_event(GameEvent::UnitAttackImpact {
                unit_id: attacker.id,
                unit_type: attacker.unit_type,
                side: attacker.side,
            });
        }
        UnitAttack::Projectile { speed } => {
            let travel = distance(target.x, target.y, attacker.x, attacker.y);
            add_projectile(
                state,
                NewProjectile {
                    side: attacker.side,
                    x: attacker.x,
                    y: attacker.y,
                    target_id: Some(target.id),
                    target_x: target.x,
                    target_y: target.y,
                    damage: attacker.damage,
                    splash_radius: attacker.splash_radius,
                    source: ProjectileSource::Unit(attacker.unit_type),
                    duration: travel / speed,
                    tower_damage_multiplier: 1.0,
                },
            );
        }
    }
}

/// Runs the deploy animation. Returns true while the unit is still deploying
/// (during which it cannot act or be targeted).
fn update_unit_deployment(state: &mut GameState, index: usize, dt: f64) -> bool {
    let delay = state.units[index].appearance_delay;
    if delay > 0.0 {
        let remaining = (delay - dt).max(0.0);
        state.units[index].appearance_delay = remaining;
        if remaining <= 0.0 {
            let unit = state.units[index];
            state.push_simulation_event(GameEvent::UnitDeployed {
                unit_id: unit.id,
                unit_type: unit.unit_type,
                side: unit.side,
            });
            let radius = (unit.radius * 2.2).max(22.0);
            state.spawn_effect(unit.x, unit.y, 0.62, radius, EffectStyle::Deployment, Some(unit.side));
        }
        return true;
    }

    let remaining = state.units[index].deploy_remaining;
    if remaining <= 0.0 {
        return false;
    }
    state.units[index].deploy_remaining = (remaining - dt).max(0.0);
    true
}

/// Advances a timed unit (such as a Cannon). Returns true when it has expired.
pub fn update_unit_lifetime(unit: &mut Unit, dt: f64) -> bool {
    let Some(lifetime) = unit.lifetime.as_mut() else {
        return false;
    };
    lifetime.elapsed += dt;
    if lifetime.duration <= 0.0 || lifetime.elapsed < lifetime.duration {
        return false;
    }
    unit.hp = 0.0;
    true
}

/// Emits footstep events on a cadence while a unit walks; resets when it stops.
fn update_unit_movement_events(
    unit: &mut Unit,
    is_moving: bool,
    events: &mut Vec<GameEvent>,
    dt: f64,
) {
    let Some(interval) = step_interval(unit.unit_type) else {
        return;
    };

    if is_moving {
        let cooldown = unit.step_cooldown.unwrap_or(0.0) - dt;
        unit.step_cooldown = Some(cooldown);
        if cooldown <= 0.0 {
            events.push(GameEvent::UnitStepped {
                unit_id: unit.id,
                unit_type: unit.unit_type,
                side: unit.side,
            });
            unit.step_cooldown = Some(interval);
        }
    } else {
        unit.step_cooldown = Some(unit.step_cooldown.unwrap_or(0.12).min(0.12));
    }
}

fn move_unit(state: &mut GameState, index: usize, x: f64, y: f64, dt: f64, target_id: EntityId) -> bool {
    let mut unit = state.units[index];
    let moved = move_unit_toward_target(&state.units, &state.towers, &mut unit, x, y, dt, target_id);
    state.units[index] = unit;
    moved
}

/// Advances every unit by `dt`: deployment, stuns, lifetime, targeting,
/// attacks and movement, then resolves collisions and bridge constraints.
pub fn update_units(state: &mut GameState, dt: f64) {
    let mut pending: Vec<PendingMeleeAttack> = Vec::new();
    let mut moving: HashSet<EntityId> = HashSet::new();

    for index in 0..state.units.len() {
        if state.units[index].hp <= 0.0 {
            continue;
        }

        if update_unit_deployment(state, index, dt) {
            continue;
        }

        if state.units[index].stun_remaining > 0.0 {
            let remaining = state.units[index].stun_remaining;
            state.units[index].stun_remaining = (remaining - dt).max(0.0);
            continue;
        }

        let cooldown = state.units[index].attack_cooldown;
        state.units[index].attack_cooldown = (cooldown - dt).max(0.0);
        if update_unit_lifetime(&mut state.units[index], dt) {
            continue;
        }

        let unit = state.units[index];

        if unit.is_building {
            if let Some(target_index) = find_enemy_unit(state, &unit, unit.range, false, true) {
                let target = state.units[target_index];
                if state.units[index].attack_cooldown <= 0.0 {
                    attack_unit(
                        state,
                        index,
                        AttackTarget { id: target.id, x: target.x, y: target.y },
                        &mut pending,
                    );
                }
            }
            continue;
        }

        let detection_range = MIN_DETECTION_RANGE.max(unit.range + DETECTION_RANGE_BONUS);
        if let Some(enemy_index) = find_enemy_unit(
            state,
            &unit,
            detection_range,
            unit.targets_buildings_only,
            false,
        ) {
            let enemy = state.units[enemy_index];
            let enemy_distance = distance(enemy.x, enemy.y, unit.x, unit.y);
            if enemy_distance <= unit.range + enemy.radius {
                if state.units[index].attack_cooldown <= 0.0 {
                    attack_unit(
                        state,
                        index,
                        AttackTarget { id: enemy.id, x: enemy.x, y: enemy.y },
                        &mut pending,
                    );
                }
            } else if move_unit(state, index, enemy.x, enemy.y, dt, enemy.id) {
                moving.insert(unit.id);
            }
            continue;
        }

        let Some(tower_index) = find_enemy_tower(state, &unit) else {
            continue;
        };
        let tower = state.towers[tower_index];
        let tower_distance = distance(tower.x, tower.y, unit.x, unit.y);
        if tower_distance <= unit.range + tower.radius {
            if state.units[index].attack_cooldown <= 0.0 {
                attack_unit(
                    state,
                    index,
                    AttackTarget { id: tower.id, x: tower.x, y: tower.y },
                    &mut pending,
                );
            }
        } else if move_unit(state, index, tower.x, tower.y, dt, tower.id) {
            moving.insert(unit.id);
        }
    }

    for attack in pending {
        state.spawn_effect(attack.x, attack.y, 0.28, 25.0, attack.effect_style, Some(attack.side));
        if attack.splash_radius <= 0.0 {
            damage_target(state, attack.target_id, attack.damage);
            continue;
        }

        apply_area_damage(
            state,
            AreaDamage {
                side: attack.side,
                x: attack.x,
                y: attack.y,
                radius: attack.splash_radius,
                unit_damage: attack.damage,
                tower_damage: attack.damage,
                skip_air_troops: true,
                stun_duration: None,
            },
        );
    }

    for index in 0..state.units.len() {
        let unit = state.units[index];
        if unit.hp <= 0.0 || unit.is_building {
            continue;
        }
        let mut walker = unit;
        update_unit_movement_events(
            &mut walker,
            moving.contains(&unit.id),
            &mut state.simulation_events,
            dt,
        );
        state.units[index] = walker;
    }

    resolve_unit_collisions(&mut state.units, &state.towers);
    keep_ground_units_on_bridges(&mut state.units);
}

/// Lifetime used by `spawn` for cannons and other timed buildings.
#[must_use]
pub fn lifetime_for(duration: Option<f64>) -> Option<Lifetime> {
    duration.map(|duration| Lifetime { duration, elapsed: 0.0 })
}
