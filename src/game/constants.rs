//! Arena geometry and match rules.

use super::types::Lane;

pub const FIELD_WIDTH: f64 = 540.0;
pub const FIELD_HEIGHT: f64 = 960.0;
pub const ARENA_TILE_SIZE: f64 = 30.0;
pub const RIVER_TOP: f64 = FIELD_HEIGHT / 2.0 - ARENA_TILE_SIZE;
pub const RIVER_BOTTOM: f64 = FIELD_HEIGHT / 2.0 + ARENA_TILE_SIZE;
pub const KEEP_TOWER_Y: f64 = 3.0 * ARENA_TILE_SIZE;
pub const WATCHTOWER_TOWER_Y: f64 = 6.5 * ARENA_TILE_SIZE;
pub const LANE_LEFT_X: f64 = FIELD_WIDTH * 7.0 / 36.0;
pub const LANE_RIGHT_X: f64 = FIELD_WIDTH * 29.0 / 36.0;
pub const KEEP_X: f64 = FIELD_WIDTH / 2.0;
pub const BRIDGE_HALF_WIDTH: f64 = 1.5 * ARENA_TILE_SIZE;
pub const DESTROYED_TOWER_LANE_DEPTH: f64 = 9.0 * ARENA_TILE_SIZE;

pub const MAX_ENERGY: f64 = 10.0;
pub const STARTING_ENERGY: f64 = 5.0;
/// Fixed simulation tick (30 Hz), shared by every host.
pub const SIMULATION_STEP: f64 = 1.0 / 30.0;

pub const REGULATION_SECONDS: f64 = 180.0;
pub const OVERTIME_SECONDS: f64 = 120.0;
pub const DOUBLE_ENERGY_AT: f64 = 120.0;
/// Seconds into overtime when energy becomes triple speed.
pub const OVERTIME_TRIPLE_ENERGY_AT: f64 = 60.0;
pub const TIEBREAKER_DAMAGE_PER_SECOND: f64 = 1200.0;

#[must_use]

pub fn lane_x(lane: Lane) -> f64 {
    match lane {
        Lane::Left => LANE_LEFT_X,
        Lane::Right => LANE_RIGHT_X,
    }
}

/// Lane a unit belongs to, from its horizontal position (bot rule).
#[must_use]
pub fn lane_for_x(x: f64) -> Lane {
    if x < FIELD_WIDTH / 2.0 {
        Lane::Left
    } else {
        Lane::Right
    }
}

/// Euclidean length of `(dx, dy)`. Uses `sqrt`, which IEEE 754 rounds exactly, so
/// results match on every platform. `f64::hypot` calls the platform libm and does not.
#[inline]
pub fn length(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}
