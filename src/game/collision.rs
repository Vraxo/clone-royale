//! Unit-vs-unit and unit-vs-tower separation (`src/game/collision.ts`).

use super::constants::{FIELD_HEIGHT, FIELD_WIDTH};
use super::movement::clamp;
use super::types::{Side, Tower, Unit};

fn is_pushable(unit: &Unit) -> bool {
    unit.hp > 0.0 && unit.appearance_delay <= 0.0
}

fn is_deploying(unit: &Unit) -> bool {
    unit.appearance_delay > 0.0 || unit.deploy_remaining > 0.0
}

fn can_move(unit: &Unit) -> bool {
    !unit.is_building && unit.speed > 0.0
}

/// Pushes two overlapping units apart (three passes), splitting the overlap by mass.
/// Deploying units are stationary: they push others but are never pushed.
fn separate_units(units: &mut [Unit]) {
    for _ in 0..3 {
        for first_index in 0..units.len() {
            if !is_pushable(&units[first_index]) {
                continue;
            }

            for second_index in (first_index + 1)..units.len() {
                if !is_pushable(&units[second_index]) {
                    continue;
                }

                let mut first = units[first_index];
                let mut second = units[second_index];

                if first.is_air_troop() != second.is_air_troop() {
                    continue;
                }

                let first_deploying = is_deploying(&first);
                let second_deploying = is_deploying(&second);
                let first_can_move = can_move(&first);
                let second_can_move = can_move(&second);
                if !first_can_move && !second_can_move {
                    continue;
                }

                let dx = second.x - first.x;
                let dy = second.y - first.y;
                let distance_squared = dx * dx + dy * dy;
                let minimum_distance = first.radius + second.radius + 2.0;
                if distance_squared >= minimum_distance * minimum_distance {
                    continue;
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
                    let total_mass = first.mass + second.mass;
                    first_displacement = overlap * second.mass / total_mass;
                    second_displacement = overlap * first.mass / total_mass;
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

                units[first_index] = first;
                units[second_index] = second;
            }
        }
    }
}

/// Pushes ground and air troops out of living towers (two passes).
fn separate_units_from_towers(units: &mut [Unit], towers: &[Tower]) {
    for _ in 0..2 {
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

pub fn resolve_unit_collisions(units: &mut [Unit], towers: &[Tower]) {
    separate_units(units);
    separate_units_from_towers(units, towers);
}
