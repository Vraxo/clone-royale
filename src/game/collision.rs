use super::state::{FIELD_HEIGHT, FIELD_WIDTH};
use super::types::{GameState, Side, Tower, Unit};

fn is_air(unit: &Unit) -> bool {
    unit.is_troop() && unit.movement.is_some_and(|movement| movement.is_air)
}

fn can_move(unit: &Unit) -> bool {
    unit.is_troop() && unit.movement.is_some_and(|movement| movement.speed > 0.0)
}

fn separate_units(units: &mut [Unit]) {
    for _iteration in 0..3 {
        for first_index in 0..units.len() {
            {
                let first = &units[first_index];
                if first.health.hp <= 0.0 || first.deployment.appearance_delay > 0.0 {
                    continue;
                }
            }

            for second_index in first_index + 1..units.len() {
                let (head, tail) = units.split_at_mut(second_index);
                let first = &mut head[first_index];
                let second = &mut tail[0];
                if second.health.hp <= 0.0
                    || second.deployment.appearance_delay > 0.0
                    || is_air(first) != is_air(second)
                {
                    continue;
                }

                let first_deploying =
                    first.deployment.appearance_delay > 0.0 || first.deployment.remaining > 0.0;
                let second_deploying =
                    second.deployment.appearance_delay > 0.0 || second.deployment.remaining > 0.0;
                let first_can_move = can_move(first);
                let second_can_move = can_move(second);
                if !first_can_move && !second_can_move {
                    continue;
                }

                let dx = second.transform.x - first.transform.x;
                let dy = second.transform.y - first.transform.y;
                let distance_squared = dx * dx + dy * dy;
                let minimum_distance = first.collision.radius + second.collision.radius + 2.0;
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
                    let first_mass = first.collision.mass.unwrap_or(1.0);
                    let second_mass = second.collision.mass.unwrap_or(1.0);
                    let total_mass = first_mass + second_mass;
                    first_displacement = overlap * second_mass / total_mass;
                    second_displacement = overlap * first_mass / total_mass;
                } else if first_can_move {
                    first_displacement = overlap;
                } else if second_can_move {
                    second_displacement = overlap;
                }

                if first_displacement > 0.0 {
                    first.transform.x = clamp(
                        first.transform.x - direction_x * first_displacement,
                        first.collision.radius,
                        FIELD_WIDTH - first.collision.radius,
                    );
                    first.transform.y = clamp(
                        first.transform.y - direction_y * first_displacement,
                        first.collision.radius,
                        FIELD_HEIGHT - first.collision.radius,
                    );
                }

                if second_displacement > 0.0 {
                    second.transform.x = clamp(
                        second.transform.x + direction_x * second_displacement,
                        second.collision.radius,
                        FIELD_WIDTH - second.collision.radius,
                    );
                    second.transform.y = clamp(
                        second.transform.y + direction_y * second_displacement,
                        second.collision.radius,
                        FIELD_HEIGHT - second.collision.radius,
                    );
                }
            }
        }
    }
}

fn separate_units_from_towers(units: &mut [Unit], towers: &[Tower]) {
    for _iteration in 0..2 {
        for unit in units.iter_mut() {
            if unit.is_building() || unit.health.hp <= 0.0 || unit.deployment.appearance_delay > 0.0
            {
                continue;
            }

            for tower in towers {
                if tower.hp <= 0.0 {
                    continue;
                }

                let dx = unit.transform.x - tower.x;
                let dy = unit.transform.y - tower.y;
                let distance_squared = dx * dx + dy * dy;
                let minimum_distance = unit.collision.radius + tower.radius + 2.0;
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

                unit.transform.x = clamp(
                    unit.transform.x + direction_x * overlap,
                    unit.collision.radius,
                    FIELD_WIDTH - unit.collision.radius,
                );
                unit.transform.y = clamp(
                    unit.transform.y + direction_y * overlap,
                    unit.collision.radius,
                    FIELD_HEIGHT - unit.collision.radius,
                );
            }
        }
    }
}

fn clamp(value: f64, minimum: f64, maximum: f64) -> f64 {
    minimum.max(maximum.min(value))
}

pub fn resolve_unit_collisions(state: &mut GameState) {
    separate_units(&mut state.units);
    separate_units_from_towers(&mut state.units, &state.towers);
}
