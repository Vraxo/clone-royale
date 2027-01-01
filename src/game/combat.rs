use std::collections::HashSet;

use super::area_damage::{apply_area_damage, AreaDamage};
use super::collision::resolve_unit_collisions;
use super::effects::{spawn_effect, NewEffect};
use super::health::damage_target;
use super::lifetime::update_unit_lifetime;
use super::movement::{keep_ground_units_on_bridges, move_unit_toward_target};
use super::targeting::{find_enemy_tower, find_enemy_unit};
use super::targets::{distance_between, target_radius};
use super::types::{GameState, Unit};
use super::unit_attacks::{attack_unit, AttackTarget, PendingMeleeAttack};
use super::unit_deployment::update_unit_deployment;
use super::unit_movement_events::update_unit_movement_events;

pub fn update_units(state: &mut GameState, dt: f64) {
    let mut pending_melee_attacks: Vec<PendingMeleeAttack> = Vec::new();
    let mut moving_units: HashSet<u32> = HashSet::new();

    for index in 0..state.units.len() {
        // Units are plain data: work on a copy so the rest of the state can be
        // read and extended (events, projectiles, effects) while it is updated.
        let mut unit = state.units[index];
        if unit.health.hp <= 0.0 {
            continue;
        }

        update_unit(
            state,
            &mut unit,
            dt,
            &mut pending_melee_attacks,
            &mut moving_units,
        );
        state.units[index] = unit;
    }

    for attack in pending_melee_attacks {
        spawn_effect(
            state,
            NewEffect {
                x: attack.x,
                y: attack.y,
                lifetime: 0.28,
                radius: 25.0,
                style: attack.effect_style,
                side: Some(attack.side),
            },
        );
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

    let GameState {
        units,
        simulation_events,
        ..
    } = state;
    for unit in units.iter_mut() {
        if unit.health.hp <= 0.0 || unit.is_building() {
            continue;
        }

        let is_moving = moving_units.contains(&unit.id);
        update_unit_movement_events(unit, is_moving, simulation_events, dt);
    }

    resolve_unit_collisions(state);
    keep_ground_units_on_bridges(&mut state.units);
}

/// One unit's turn: the body of the main loop in the TypeScript `updateUnits`.
fn update_unit(
    state: &mut GameState,
    unit: &mut Unit,
    dt: f64,
    pending_melee_attacks: &mut Vec<PendingMeleeAttack>,
    moving_units: &mut HashSet<u32>,
) {
    if update_unit_deployment(state, unit, dt) {
        return;
    }

    if unit.stun_remaining.unwrap_or(0.0) > 0.0 {
        unit.stun_remaining = Some((unit.stun_remaining.unwrap_or(0.0) - dt).max(0.0));
        return;
    }

    unit.combat.attack_cooldown = (unit.combat.attack_cooldown - dt).max(0.0);
    if update_unit_lifetime(unit, dt) {
        return;
    }

    if unit.is_building() {
        let target =
            find_enemy_unit(state, unit, unit.combat.range, false, true).map(AttackTarget::from);
        if let Some(target) = target {
            if unit.combat.attack_cooldown <= 0.0 {
                attack_unit(state, unit, target, pending_melee_attacks);
            }
        }
        return;
    }

    let detection_range = (unit.combat.range + 65.0).max(105.0);
    let enemy = find_enemy_unit(
        state,
        unit,
        detection_range,
        unit.targeting.targets_buildings_only,
        false,
    )
    .copied();

    if let Some(enemy) = enemy {
        let distance = distance_between(enemy.transform, unit.transform);
        if distance <= unit.combat.range + target_radius(&enemy) {
            if unit.combat.attack_cooldown <= 0.0 {
                attack_unit(
                    state,
                    unit,
                    AttackTarget::from(&enemy),
                    pending_melee_attacks,
                );
            }
        } else if move_unit_toward_target(
            state,
            unit,
            enemy.transform.x,
            enemy.transform.y,
            dt,
            enemy.id,
        ) {
            moving_units.insert(unit.id);
        }
        return;
    }

    let Some(tower) = find_enemy_tower(state, unit).copied() else {
        return;
    };

    let tower_distance = distance_between(tower, unit.transform);
    if tower_distance <= unit.combat.range + target_radius(&tower) {
        if unit.combat.attack_cooldown <= 0.0 {
            attack_unit(
                state,
                unit,
                AttackTarget::from(&tower),
                pending_melee_attacks,
            );
        }
    } else if move_unit_toward_target(state, unit, tower.x, tower.y, dt, tower.id) {
        moving_units.insert(unit.id);
    }
}
