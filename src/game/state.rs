use super::math::to_uint32;
use super::types::{GameLogEvent, GameState, Lane, LaneRecord, Side};

pub const FIELD_WIDTH: f64 = 540.0;
pub const FIELD_HEIGHT: f64 = 960.0;
pub const ARENA_TILE_SIZE: f64 = 30.0;
pub const RIVER_TOP: f64 = FIELD_HEIGHT / 2.0 - ARENA_TILE_SIZE;
pub const RIVER_BOTTOM: f64 = FIELD_HEIGHT / 2.0 + ARENA_TILE_SIZE;
pub const KING_TOWER_Y: f64 = 3.0 * ARENA_TILE_SIZE;
pub const PRINCESS_TOWER_Y: f64 = 6.5 * ARENA_TILE_SIZE;
pub const LANE_X: LaneRecord<f64> = LaneRecord {
    left: FIELD_WIDTH * 7.0 / 36.0,
    right: FIELD_WIDTH * 29.0 / 36.0,
};
/// The midline between the two bridges; deployments left of it use the left lane.
pub const LANE_SPLIT_X: f64 = (LANE_X.left + LANE_X.right) / 2.0;
pub const MAX_ELIXIR: f64 = 10.0;
pub const MATCH_LENGTH: f64 = 180.0;
pub const SIMULATION_RATE: f64 = 30.0;
pub const SIMULATION_STEP: f64 = 1.0 / SIMULATION_RATE;

#[must_use]
pub fn ticks_to_seconds(ticks: f64) -> f64 {
    ticks / SIMULATION_RATE
}

#[must_use]
pub fn lane_for_point(x: f64) -> Lane {
    if x < LANE_SPLIT_X {
        Lane::Left
    } else {
        Lane::Right
    }
}

#[must_use]
pub fn other_side(side: Side) -> Side {
    match side {
        Side::Blue => Side::Red,
        Side::Red => Side::Blue,
    }
}

#[must_use]
pub fn direction_for(side: Side) -> f64 {
    match side {
        Side::Blue => -1.0,
        Side::Red => 1.0,
    }
}

/// Prepends an entry to the battle feed, keeping only the newest five.
pub fn add_event(state: &mut GameState, event: GameLogEvent) {
    state.events.insert(0, event);
    state.events.truncate(5);
}

/// Deterministic 0..1 random number. Bit-for-bit the same sequence as the
/// TypeScript `nextRandom`: the seed grows as a double and only its low 32
/// bits feed the integer mixing.
pub fn next_random(state: &mut GameState) -> f64 {
    state.seed += 1_831_565_813.0; // 0x6D2B79F5
    let mut value = to_uint32(state.seed);
    value = (value ^ (value >> 15)).wrapping_mul(value | 1);
    value ^= value.wrapping_add((value ^ (value >> 7)).wrapping_mul(value | 61));
    f64::from(value ^ (value >> 14)) / 4_294_967_296.0
}
