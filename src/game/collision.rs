//! Body separation between units and between units and towers.

use super::constants::*;
use super::state::GameState;
use super::types::*;

fn clamp(value: f64, minimum: f64, maximum: f64) -> f64 {
    value.min(maximum).max(minimum)
}

/// Pushes two overlapping bodies apart. Mass decides who yields when both can
/// move; deploying units never shove others, and buildings never move.
fn resolve_pair(first: &mut Unit, second: &mut Unit) {
    if second.hp <= 0.0 || second.appearance_delay > 0.0 {
        return;
    }
    let first_is_air = !first.is_building && first.is_air;
    let second_is_air = !second.is_building && second.is_air;
    if first_is_air != second_is_air {
        return;
    }

    let first_deploying = first.appearance_delay > 0.0 || first.deploy_remaining > 0.0;
    let second_deploying = second.appearance_delay > 0.0 || second.deploy_remaining > 0.0;
    let first_can_move = !first.is_building && first.speed > 0.0;
    let second_can_move = !second.is_building && second.speed > 0.0;
    if !first_can_move && !second_can_move {
        return;
    }

    let dx = second.x - first.x;
    let dy = second.y - first.y;
    let distance_squared = dx * dx + dy * dy;
    let minimum_distance = first.radius + second.radius + 2.0;
    if distance_squared >= minimum_distance * minimum_distance {
        return;
    }

    let distance = distance_squared.sqrt();
    let direction_x = if distance > 0.001 {
        dx / distance
    } else if first.id < second.id {
        1.0
    } else {
        -1.0
    };
    let direction_y = if distance > 0.001 { dy / distance } else { 0.0 };
    let overlap = minimum_distance - distance;

    let mut first_displacement = 0.0;
    let mut second_displacement = 0.0;

    if first_deploying && !second_deploying {
        second_displacement = if second_can_move { overlap } else { 0.0 };
    } else if second_deploying && !first_deploying {
        first_displacement = if first_can_move { overlap } else { 0.0 };
    } else if first_can_move && second_can_move {
        let first_mass = first.mass;
        let second_mass = second.mass;
        let total_mass = first_mass + second_mass;
        first_displacement = overlap * second_mass / total_mass;
        second_displacement = overlap * first_mass / total_mass;
    } else if first_can_move {
        first_displacement = overlap;
    } else if second_can_move {
        second_displacement = overlap;
    }

    if first_displacement > 0.0 {
        first.x = clamp(
            first.x - direction_x * first_displacement,
            first.radius,
            FIELD_WIDTH - first.radius,
        );
        first.y = clamp(
            first.y - direction_y * first_displacement,
            first.radius,
            FIELD_HEIGHT - first.radius,
        );
    }

    if second_displacement > 0.0 {
        second.x = clamp(
            second.x + direction_x * second_displacement,
            second.radius,
            FIELD_WIDTH - second.radius,
        );
        second.y = clamp(
            second.y + direction_y * second_displacement,
            second.radius,
            FIELD_HEIGHT - second.radius,
        );
    }
}

fn separate_units(units: &mut [Unit]) {
    for _iteration in 0..3 {
        for first_index in 0..units.len() {
            if units[first_index].hp <= 0.0 || units[first_index].appearance_delay > 0.0 {
                continue;
            }
            for second_index in (first_index + 1)..units.len() {
                let (left, right) = units.split_at_mut(second_index);
                resolve_pair(&mut left[first_index], &mut right[0]);
            }
        }
    }
}

/// Pushes troops out of towers. Buildings are never displaced.
fn separate_units_from_towers(units: &mut [Unit], towers: &[Tower]) {
    for _iteration in 0..2 {
        for unit in units.iter_mut() {
            if unit.is_building || unit.hp <= 0.0 || unit.appearance_delay > 0.0 {
                continue;
            }

            for tower in towers {
                if tower.hp <= 0.0 {
                    continue;
                }

                let dx = unit.x - tower.x;
                let dy = unit.y - tower.y;
                let distance_squared = dx * dx + dy * dy;
                let minimum_distance = unit.radius + tower.radius + 2.0;
                if distance_squared >= minimum_distance * minimum_distance {
                    continue;
                }

                let distance = distance_squared.sqrt();
                let direction_x = if distance > 0.001 { dx / distance } else { 0.0 };
                let direction_y = if distance > 0.001 {
                    dy / distance
                } else if unit.side == Side::Blue {
                    1.0
                } else {
                    -1.0
                };
                let overlap = minimum_distance - distance;

                unit.x = clamp(
                    unit.x + direction_x * overlap,
                    unit.radius,
                    FIELD_WIDTH - unit.radius,
                );
                unit.y = clamp(
                    unit.y + direction_y * overlap,
                    unit.radius,
                    FIELD_HEIGHT - unit.radius,
                );
            }
        }
    }
}

impl GameState {
    pub fn resolve_unit_collisions(&mut self) {
        separate_units(&mut self.units);
        separate_units_from_towers(&mut self.units, &self.towers);
    }
}
