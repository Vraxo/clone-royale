use std::fmt;

use serde::{Deserialize, Serialize};

use super::effect::Effect;
use super::game_event::GameEvent;
use super::game_log_event::GameLogEvent;
use super::projectile::Projectile;
use super::scheduled_game_event::ScheduledGameEvent;
use super::side::{Side, SideRecord};
use super::side_state::SideState;
use super::tower::Tower;
use super::unit::Unit;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchPhase {
    Regulation,
    Overtime,
    Tiebreaker,
    Finished,
}

impl MatchPhase {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            MatchPhase::Regulation => "regulation",
            MatchPhase::Overtime => "overtime",
            MatchPhase::Tiebreaker => "tiebreaker",
            MatchPhase::Finished => "finished",
        }
    }
}

/// The TypeScript `Side | "draw"` used by `GameState.winner` and the match-ended events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Winner {
    Blue,
    Red,
    Draw,
}

impl Winner {
    /// The winning side, or `None` for a draw.
    #[must_use]
    pub const fn side(self) -> Option<Side> {
        match self {
            Winner::Blue => Some(Side::Blue),
            Winner::Red => Some(Side::Red),
            Winner::Draw => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Winner::Blue => "blue",
            Winner::Red => "red",
            Winner::Draw => "draw",
        }
    }
}

impl From<Side> for Winner {
    fn from(side: Side) -> Winner {
        match side {
            Side::Blue => Winner::Blue,
            Side::Red => Winner::Red,
        }
    }
}

impl PartialEq<Side> for Winner {
    fn eq(&self, side: &Side) -> bool {
        self.side() == Some(*side)
    }
}

impl fmt::Display for Winner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The complete, cloneable state of one match.
///
/// Serializes to the same JSON shape as the TypeScript `GameState`, so
/// snapshots are interchangeable with the original client and server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub time: f64,
    pub phase: MatchPhase,
    pub overtime_start_crowns: Option<SideRecord<u32>>,
    pub game_over: bool,
    pub winner: Option<Winner>,
    pub units: Vec<Unit>,
    pub towers: Vec<Tower>,
    pub projectiles: Vec<Projectile>,
    pub effects: Vec<Effect>,
    pub scheduled_events: Vec<ScheduledGameEvent>,
    pub sides: SideRecord<SideState>,
    /// Shared by units, towers, projectiles and effects.
    pub next_id: u32,
    /// Kept as a double, exactly like the original: `nextRandom` adds to it
    /// without wrapping and only the low 32 bits feed the generator.
    pub seed: f64,
    /// Newest first, capped at five entries.
    pub events: Vec<GameLogEvent>,
    /// Events from the most recent `step_game` call (or deployment action).
    pub simulation_events: Vec<GameEvent>,
}
