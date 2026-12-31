//! Ground and air movement (`src/game/movement.ts`).
//!
//! Ground troops route through the lane bridge when crossing the river and
//! steer around buildings and towers using a single waypoint.

use super::constants::{
    lane_x, BRIDGE_HALF_WIDTH, FIELD_HEIGHT, FIELD_WIDTH, RIVER_BOTTOM, RIVER_TOP,
};
use super::targeting::distance;
use super::types::{EntityId, Tower, Unit};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}

fn river_bank(y: f64) -> i8 {
    if y < RIVER_TOP {
        -1
    } else if y > RIVER_BOTTOM {
        1
    } else {
        0
    }
}

/// Where a ground unit should head next so it crosses the river only at its bridge.
fn movement_target(unit: &Unit, target_x: f64, target_y: f64) -> Point {
    if unit.is_air {
        return Point { x: target_x, y: target_y };
    }

    let current_bank = river_bank(unit.y);
    let target_bank = river_bank(target_y);
    let bridge_x = lane_x(unit.lane);

    if current_bank == target_bank && current_bank != 0 {
        return Point { x: target_x, y: target_y };
    }

    if current_bank == 0 {
        if target_bank == 0 {
            let target_fits_bridge =
                (target_x - bridge_x).abs() <= BRIDGE_HALF_WIDTH - unit.radius;
            return Point {
                x: if target_fits_bridge { target_x } else { bridge_x },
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
        return Point { x: bridge_x, y: target_y };
    }

    Point {
        x: bridge_x,
        y: if current_bank < 0 { RIVER_TOP } else { RIVER_BOTTOM },
    }
}

/// Moves `unit` up to `speed * dt` toward (x, y). Returns true if it moved.
fn move_toward(unit: &mut Unit, x: f64, y: f64, dt: f64) -> bool {
    let dx = x - unit.x;
    let dy = y - unit.y;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 0.001 || unit.speed <= 0.0 {
        return false;
    }

    unit.facing = dy.atan2(dx);
    let amount = dist.min(unit.speed * dt);
    unit.x += dx / dist * amount;
    unit.y += dy / dist * amount;
    amount > 0.0
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Obstacle {
    x: f64,
    y: f64,
    radius: f64,
}

/// A waypoint that bends around the first building or tower on the straight
/// path to the target. Returns `None` when the path is clear.
fn find_obstacle_waypoint(
    units: &[Unit],
    towers: &[Tower],
    unit: &Unit,
    target_x: f64,
    target_y: f64,
    target_id: EntityId,
) -> Option<Point> {
    if unit.is_air {
        return None;
    }

    let dx = target_x - unit.x;
    let dy = target_y - unit.y;
    let path_length_squared = dx * dx + dy * dy;
    if path_length_squared < 1.0 {
        return None;
    }

    let mut obstacles: Vec<Obstacle> = Vec::new();
    for candidate in units {
        if candidate.id != target_id
            && candidate.id != unit.id
            && candidate.is_building
            && candidate.hp > 0.0
            && candidate.appearance_delay <= 0.0
        {
            obstacles.push(Obstacle {
                x: candidate.x,
                y: candidate.y,
                radius: candidate.radius,
            });
        }
    }
    for tower in towers {
        if tower.id != target_id && tower.hp > 0.0 {
            obstacles.push(Obstacle {
                x: tower.x,
                y: tower.y,
                radius: tower.radius,
            });
        }
    }

    let mut first_obstacle: Option<Obstacle> = None;
    let mut first_projection = f64::INFINITY;

    for obstacle in &obstacles {
        let projection = ((obstacle.x - unit.x) * dx + (obstacle.y - unit.y) * dy)
            / path_length_squared;
        if projection <= 0.0 || projection >= 1.0 || projection >= first_projection {
            continue;
        }

        let closest_x = unit.x + dx * projection;
        let closest_y = unit.y + dy * projection;
        let clearance = unit.radius + obstacle.radius + 7.0;
        let offset_x = obstacle.x - closest_x;
        let offset_y = obstacle.y - closest_y;
        if offset_x * offset_x + offset_y * offset_y >= clearance * clearance {
            continue;
        }

        first_obstacle = Some(*obstacle);
        first_projection = projection;
    }

    let obstacle = first_obstacle?;

    let path_length = path_length_squared.sqrt();
    let perpendicular_x = -dy / path_length;
    let perpendicular_y = dx / path_length;
    let clearance = unit.radius + obstacle.radius + 9.0;
    let left = Point {
        x: obstacle.x + perpendicular_x * clearance,
        y: obstacle.y + perpendicular_y * clearance,
    };
    let right = Point {
        x: obstacle.x - perpendicular_x * clearance,
        y: obstacle.y - perpendicular_y * clearance,
    };

    let left_distance = distance(left.x, left.y, unit.x, unit.y)
        + distance(target_x, target_y, left.x, left.y);
    let right_distance = distance(right.x, right.y, unit.x, unit.y)
        + distance(target_x, target_y, right.x, right.y);

    if (left_distance - right_distance).abs() < 0.01 {
        return Some(if unit.id.0 % 2 == 0 { left } else { right });
    }

    Some(if left_distance < right_distance { left } else { right })
}

/// Steers `unit` toward (x, y), honouring paired formations, bridges, and
/// obstacles. `units` and `towers` describe the rest of the board; `unit`
/// must be a copy that is not also present in `units` with a different id.
pub fn move_unit_toward_target(
    units: &[Unit],
    towers: &[Tower],
    unit: &mut Unit,
    mut x: f64,
    mut y: f64,
    dt: f64,
    target_id: EntityId,
) -> bool {
    if let Some(slot) = unit.formation_slot {
        let dx = unit.x - x;
        let dy = unit.y - y;
        let distance_to_target = {
            let d = (dx * dx + dy * dy).sqrt();
            if d == 0.0 { 1.0 } else { d }
        };
        let offset = slot.sign() * (unit.radius + 3.0);
        let perpendicular_x = -dy / distance_to_target;
        let perpendicular_y = dx / distance_to_target;
        x += perpendicular_x * offset;
        y += perpendicular_y * offset;
    }

    let target = movement_target(unit, x, y);
    let waypoint = find_obstacle_waypoint(units, towers, unit, target.x, target.y, target_id);
    let goal = waypoint.unwrap_or(target);
    move_toward(unit, goal.x, goal.y, dt)
}

/// Keeps ground units inside their bridge while they cross the river.
pub fn keep_ground_units_on_bridges(units: &mut [Unit]) {
    for unit in units.iter_mut() {
        if unit.is_building
            || unit.hp <= 0.0
            || unit.is_air
            || unit.appearance_delay > 0.0
        {
            continue;
        }
        if unit.y < RIVER_TOP || unit.y > RIVER_BOTTOM {
            continue;
        }

        let bridge_x = lane_x(unit.lane);
        let half_width = (BRIDGE_HALF_WIDTH - unit.radius).max(0.0);
        unit.x = clamp(unit.x, bridge_x - half_width, bridge_x + half_width);
    }
}

pub(crate) fn clamp(value: f64, minimum: f64, maximum: f64) -> f64 {
    value.max(minimum).min(maximum)
}

/// Field clamp helpers shared with collision.
pub(crate) fn clamp_to_field(unit: &mut Unit) {
    unit.x = clamp(unit.x, unit.radius, FIELD_WIDTH - unit.radius);
    unit.y = clamp(unit.y, unit.radius, FIELD_HEIGHT - unit.radius);
}
