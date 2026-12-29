//! Arena geometry and match rules. Values mirror `src/game/state.ts` and
//! `src/game/matchRules.ts` in the TypeScript original.

use super::types::Lane;

pub const FIELD_WIDTH: f64 = 540.0;
pub const FIELD_HEIGHT: f64 = 960.0;
pub const ARENA_TILE_SIZE: f64 = 30.0;
pub const RIVER_TOP: f64 = FIELD_HEIGHT / 2.0 - ARENA_TILE_SIZE;
pub const RIVER_BOTTOM: f64 = FIELD_HEIGHT / 2.0 + ARENA_TILE_SIZE;
pub const KING_TOWER_Y: f64 = 3.0 * ARENA_TILE_SIZE;
pub const PRINCESS_TOWER_Y: f64 = 6.5 * ARENA_TILE_SIZE;
pub const LANE_LEFT_X: f64 = FIELD_WIDTH * 7.0 / 36.0;
pub const LANE_RIGHT_X: f64 = FIELD_WIDTH * 29.0 / 36.0;
/// The x-coordinate of the King Tower and the midline between the two lanes.
pub const KING_X: f64 = 270.0;
/// Deployments left of this x-coordinate belong to the left lane.
pub const LANE_SPLIT_X: f64 = (LANE_LEFT_X + LANE_RIGHT_X) / 2.0;
pub const BRIDGE_HALF_WIDTH: f64 = 1.5 * ARENA_TILE_SIZE;
/// Depth of the deployment pocket unlocked by a destroyed Princess Tower.
pub const DESTROYED_TOWER_LANE_DEPTH: f64 = 9.0 * ARENA_TILE_SIZE;

pub const MAX_ELIXIR: f64 = 10.0;
pub const STARTING_ELIXIR: f64 = 5.0;
/// Seconds to regenerate one elixir in regulation (halved in double elixir, thirded in triple).
pub const ELIXIR_SECONDS_PER_POINT: f64 = 2.8;
pub const SIMULATION_RATE: f64 = 30.0;
pub const SIMULATION_STEP: f64 = 1.0 / SIMULATION_RATE;

pub const REGULATION_SECONDS: f64 = 180.0;
pub const OVERTIME_SECONDS: f64 = 120.0;
pub const DOUBLE_ELIXIR_STARTS_AT: f64 = 120.0;
/// Seconds into overtime when elixir becomes triple speed.
pub const OVERTIME_TRIPLE_ELIXIR_STARTS_AT: f64 = 60.0;
pub const TIEBREAKER_DAMAGE_PER_SECOND: f64 = 1200.0;

/// Starting hit points, damage and attack stats for the two tower kinds.
pub const KING_TOWER_HP: f64 = 2800.0;
pub const PRINCESS_TOWER_HP: f64 = 1650.0;

#[must_use]
pub fn lane_x(lane: Lane) -> f64 {
    match lane {
        Lane::Left => LANE_LEFT_X,
        Lane::Right => LANE_RIGHT_X,
    }
}

#[must_use]
pub fn lane_for_x(x: f64) -> Lane {
    if x < LANE_SPLIT_X {
        Lane::Left
    } else {
        Lane::Right
    }
}

/// Snaps a point to the centre of its arena tile, clamped to the field.
#[must_use]
pub fn snap_to_arena_tile(x: f64, y: f64) -> (f64, f64) {
    let half = ARENA_TILE_SIZE / 2.0;
    let sx = ((x / ARENA_TILE_SIZE).floor() * ARENA_TILE_SIZE + half)
        .max(half)
        .min(FIELD_WIDTH - half);
    let sy = ((y / ARENA_TILE_SIZE).floor() * ARENA_TILE_SIZE + half)
        .max(half)
        .min(FIELD_HEIGHT - half);
    (sx, sy)
}
