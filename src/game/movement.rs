use super::math::hypot;
use super::state::{ARENA_TILE_SIZE, LANE_X, RIVER_BOTTOM, RIVER_TOP};
use super::targets::Point;
use super::types::{GameState, Unit};

const BRIDGE_HALF_WIDTH: f64 = 1.5 * ARENA_TILE_SIZE;

fn river_bank(y: f64) -> i8 {
    if y < RIVER_TOP {
        return -1;
    }
    if y > RIVER_BOTTOM {
        return 1;
    }
    0
}

fn is_air(unit: &Unit) -> bool {
    unit.movement.is_some_and(|movement| movement.is_air)
}

fn movement_target(unit: &Unit, target_x: f64, target_y: f64) -> Point {
    if is_air(unit) {
        return Point {
            x: target_x,
            y: target_y,
        };
    }

    let current_bank = river_bank(unit.transform.y);
    let target_bank = river_bank(target_y);
    let bridge_x = LANE_X[unit.lane];

    if current_bank == target_bank && current_bank != 0 {
        return Point {
            x: target_x,
            y: target_y,
        };
    }

    if current_bank == 0 {
        if target_bank == 0 {
            let target_fits_bridge =
                (target_x - bridge_x).abs() <= BRIDGE_HALF_WIDTH - unit.collision.radius;
            return Point {
                x: if target_fits_bridge {
                    target_x
                } else {
                    bridge_x
                },
                y: target_y,
            };
        }

        return Point {
            x: bridge_x,
            y: if target_bank < 0 {
                RIVER_TOP - 1.0
            } else {
                RIVER_BOTTOM + 1.0
            },
        };
    }

    if target_bank == 0 {
        return Point {
            x: bridge_x,
            y: target_y,
        };
    }

    Point {
        x: bridge_x,
        y: if current_bank < 0 {
            RIVER_TOP
        } else {
            RIVER_BOTTOM
        },
    }
}

fn move_toward(unit: &mut Unit, x: f64, y: f64, dt: f64) -> bool {
    let speed = unit.movement.map_or(0.0, |movement| movement.speed);
    let dx = x - unit.transform.x;
    let dy = y - unit.transform.y;
    let distance = hypot(dx, dy);
    if distance < 0.001 || speed <= 0.0 {
        return false;
    }

    unit.transform.facing = dy.atan2(dx);
    let amount = distance.min(speed * dt);
    unit.transform.x += (dx / distance) * amount;
    unit.transform.y += (dy / distance) * amount;
    amount > 0.0
}

#[derive(Clone, Copy)]
struct MovementObstacle {
    x: f64,
    y: f64,
    radius: f64,
}

fn find_obstacle_waypoint(
    state: &GameState,
    unit: &Unit,
    target_x: f64,
    target_y: f64,
    target_id: u32,
) -> Option<Point> {
    if is_air(unit) {
        return None;
    }

    let dx = target_x - unit.transform.x;
    let dy = target_y - unit.transform.y;
    let path_length_squared = dx * dx + dy * dy;
    if path_length_squared < 1.0 {
        return None;
    }

    let obstacles = state
        .units
        .iter()
        .filter(|candidate| {
            candidate.id != target_id
                && candidate.id != unit.id
                && candidate.is_building()
                && candidate.health.hp > 0.0
                && candidate.deployment.appearance_delay <= 0.0
        })
        .map(|candidate| MovementObstacle {
            x: candidate.transform.x,
            y: candidate.transform.y,
            radius: candidate.collision.radius,
        })
        .chain(
            state
                .towers
                .iter()
                .filter(|tower| tower.id != target_id && tower.hp > 0.0)
                .map(|tower| MovementObstacle {
                    x: tower.x,
                    y: tower.y,
                    radius: tower.radius,
                }),
        );

    let mut first_obstacle: Option<MovementObstacle> = None;
    let mut first_projection = f64::INFINITY;

    for obstacle in obstacles {
        let projection = ((obstacle.x - unit.transform.x) * dx
            + (obstacle.y - unit.transform.y) * dy)
            / path_length_squared;
        if projection <= 0.0 || projection >= 1.0 || projection >= first_projection {
            continue;
        }

        let closest_x = unit.transform.x + dx * projection;
        let closest_y = unit.transform.y + dy * projection;
        let clearance = unit.collision.radius + obstacle.radius + 7.0;
        let offset_x = obstacle.x - closest_x;
        let offset_y = obstacle.y - closest_y;
        if offset_x * offset_x + offset_y * offset_y >= clearance * clearance {
            continue;
        }

        first_obstacle = Some(obstacle);
        first_projection = projection;
    }

    let first_obstacle = first_obstacle?;

    let path_length = path_length_squared.sqrt();
    let perpendicular_x = -dy / path_length;
    let perpendicular_y = dx / path_length;
    let clearance = unit.collision.radius + first_obstacle.radius + 9.0;
    let left = Point {
        x: first_obstacle.x + perpendicular_x * clearance,
        y: first_obstacle.y + perpendicular_y * clearance,
    };
    let right = Point {
        x: first_obstacle.x - perpendicular_x * clearance,
        y: first_obstacle.y - perpendicular_y * clearance,
    };
    let left_distance = hypot(left.x - unit.transform.x, left.y - unit.transform.y)
        + hypot(target_x - left.x, target_y - left.y);
    let right_distance = hypot(right.x - unit.transform.x, right.y - unit.transform.y)
        + hypot(target_x - right.x, target_y - right.y);

    if (left_distance - right_distance).abs() < 0.01 {
        return Some(if unit.id % 2 == 0 { left } else { right });
    }

    Some(if left_distance < right_distance {
        left
    } else {
        right
    })
}

/// Moves a troop one step toward `(x, y)`, routing ground troops over their
/// lane's bridge and around buildings. Returns whether the unit moved.
pub fn move_unit_toward_target(
    state: &GameState,
    unit: &mut Unit,
    mut x: f64,
    mut y: f64,
    dt: f64,
    target_id: u32,
) -> bool {
    if let Some(formation_slot) = unit.movement.and_then(|movement| movement.formation_slot) {
        let dx = unit.transform.x - x;
        let dy = unit.transform.y - y;
        let mut distance = hypot(dx, dy);
        if distance == 0.0 {
            distance = 1.0;
        }
        let offset = f64::from(formation_slot) * (unit.collision.radius + 3.0);
        let perpendicular_x = -dy / distance;
        let perpendicular_y = dx / distance;
        x += perpendicular_x * offset;
        y += perpendicular_y * offset;
    }

    let target = movement_target(unit, x, y);
    let waypoint = find_obstacle_waypoint(state, unit, target.x, target.y, target_id);
    let destination = waypoint.unwrap_or(target);
    move_toward(unit, destination.x, destination.y, dt)
}

pub fn keep_ground_units_on_bridges(units: &mut [Unit]) {
    for unit in units {
        if unit.is_building()
            || unit.health.hp <= 0.0
            || is_air(unit)
            || unit.deployment.appearance_delay > 0.0
        {
            continue;
        }
        if unit.transform.y < RIVER_TOP || unit.transform.y > RIVER_BOTTOM {
            continue;
        }

        let bridge_x = LANE_X[unit.lane];
        let half_width = (BRIDGE_HALF_WIDTH - unit.collision.radius).max(0.0);
        unit.transform.x = clamp(
            unit.transform.x,
            bridge_x - half_width,
            bridge_x + half_width,
        );
    }
}

fn clamp(value: f64, minimum: f64, maximum: f64) -> f64 {
    minimum.max(maximum.min(value))
}
