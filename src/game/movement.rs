//! Ground and air movement. River crossings funnel through lane bridges, and
//! ground units detour around buildings and towers.

use super::constants::*;
use super::state::GameState;
use super::types::*;

/// -1 above the river (red side), 1 below it (blue side), 0 on the river.
fn river_bank(y: f64) -> i8 {
    if y < RIVER_TOP {
        -1
    } else if y > RIVER_BOTTOM {
        1
    } else {
        0
    }
}

fn clamp(value: f64, minimum: f64, maximum: f64) -> f64 {
    value.min(maximum).max(minimum)
}

/// The point a ground unit should head for so it crosses the river via its bridge.
fn movement_target(unit: &Unit, target_x: f64, target_y: f64) -> (f64, f64) {
    if unit.is_air {
        return (target_x, target_y);
    }

    let current_bank = river_bank(unit.y);
    let target_bank = river_bank(target_y);
    let bridge_x = lane_x(unit.lane);

    if current_bank == target_bank && current_bank != 0 {
        return (target_x, target_y);
    }

    if current_bank == 0 {
        if target_bank == 0 {
            let target_fits_bridge = (target_x - bridge_x).abs() <= BRIDGE_HALF_WIDTH - unit.radius;
            return (if target_fits_bridge { target_x } else { bridge_x }, target_y);
        }
        let edge_y = if target_bank < 0 {
            RIVER_TOP - 1.0
        } else {
            RIVER_BOTTOM + 1.0
        };
        return (bridge_x, edge_y);
    }

    if target_bank == 0 {
        return (bridge_x, target_y);
    }

    let edge_y = if current_bank < 0 { RIVER_TOP } else { RIVER_BOTTOM };
    (bridge_x, edge_y)
}

/// Steps `unit` toward `(x, y)` by at most `speed * dt`. Returns `true` if it moved.
fn move_toward(unit: &mut Unit, x: f64, y: f64, dt: f64) -> bool {
    let dx = x - unit.x;
    let dy = y - unit.y;
    let distance = length(dx, dy);
    if distance < 0.001 || unit.speed <= 0.0 {
        return false;
    }

    unit.facing = dy.atan2(dx);
    let amount = distance.min(unit.speed * dt);
    unit.x += dx / distance * amount;
    unit.y += dy / distance * amount;
    amount > 0.0
}

impl GameState {
    /// If a building or tower sits across the straight path to `(target_x, target_y)`,
    /// returns a waypoint that routes around the nearest such obstacle.
    fn find_obstacle_waypoint(
        &self,
        unit: &Unit,
        target_x: f64,
        target_y: f64,
        target_id: EntityId,
    ) -> Option<(f64, f64)> {
        if unit.is_air {
            return None;
        }

        let dx = target_x - unit.x;
        let dy = target_y - unit.y;
        let path_length_squared = dx * dx + dy * dy;
        if path_length_squared < 1.0 {
            return None;
        }

        // (x, y, radius) of every obstacle that could block this path.
        let mut obstacles: Vec<(f64, f64, f64)> = Vec::new();
        for candidate in &self.units {
            if candidate.id != target_id
                && candidate.id != unit.id
                && candidate.is_building
                && candidate.hp > 0.0
                && candidate.appearance_delay <= 0.0
            {
                obstacles.push((candidate.x, candidate.y, candidate.radius));
            }
        }
        for tower in &self.towers {
            if tower.id != target_id && tower.hp > 0.0 {
                obstacles.push((tower.x, tower.y, tower.radius));
            }
        }

        let mut first: Option<(f64, f64, f64)> = None;
        let mut first_projection = f64::INFINITY;

        for &(obstacle_x, obstacle_y, obstacle_radius) in &obstacles {
            let projection = ((obstacle_x - unit.x) * dx + (obstacle_y - unit.y) * dy) / path_length_squared;
            if projection <= 0.0 || projection >= 1.0 || projection >= first_projection {
                continue;
            }

            let closest_x = unit.x + dx * projection;
            let closest_y = unit.y + dy * projection;
            let clearance = unit.radius + obstacle_radius + 7.0;
            let offset_x = obstacle_x - closest_x;
            let offset_y = obstacle_y - closest_y;
            if offset_x * offset_x + offset_y * offset_y >= clearance * clearance {
                continue;
            }

            first = Some((obstacle_x, obstacle_y, obstacle_radius));
            first_projection = projection;
        }

        let (obstacle_x, obstacle_y, obstacle_radius) = first?;

        let path_length = path_length_squared.sqrt();
        let perpendicular_x = -dy / path_length;
        let perpendicular_y = dx / path_length;
        let clearance = unit.radius + obstacle_radius + 9.0;
        let left = (
            obstacle_x + perpendicular_x * clearance,
            obstacle_y + perpendicular_y * clearance,
        );
        let right = (
            obstacle_x - perpendicular_x * clearance,
            obstacle_y - perpendicular_y * clearance,
        );

        let left_distance = length(left.0 - unit.x, left.1 - unit.y)
            + length(target_x - left.0, target_y - left.1);
        let right_distance = length(right.0 - unit.x, right.1 - unit.y)
            + length(target_x - right.0, target_y - right.1);

        if (left_distance - right_distance).abs() < 0.01 {
            return Some(if unit.id % 2 == 0 { left } else { right });
        }
        Some(if left_distance < right_distance { left } else { right })
    }

    /// Moves `unit` toward `(x, y)` for one tick. TwinSlingers in a pair offset sideways
    /// so they don't stack. Returns `true` if the unit moved.
    pub fn move_unit_toward_target(
        &self,
        unit: &mut Unit,
        mut x: f64,
        mut y: f64,
        dt: f64,
        target_id: EntityId,
    ) -> bool {
        if let Some(slot) = unit.formation_slot {
            let dx = unit.x - x;
            let dy = unit.y - y;
            let raw_distance = length(dx, dy);
            let distance = if raw_distance == 0.0 { 1.0 } else { raw_distance };
            let offset = slot.sign() * (unit.radius + 3.0);
            let perpendicular_x = -dy / distance;
            let perpendicular_y = dx / distance;
            x += perpendicular_x * offset;
            y += perpendicular_y * offset;
        }

        let (target_x, target_y) = movement_target(unit, x, y);
        let (way_x, way_y) = self
            .find_obstacle_waypoint(unit, target_x, target_y, target_id)
            .unwrap_or((target_x, target_y));
        move_toward(unit, way_x, way_y, dt)
    }
}

/// Keeps ground units inside their bridge's width while they cross the river.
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
