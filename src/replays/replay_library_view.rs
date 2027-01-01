//! How replays are listed (`src/replays/replayLibraryView.ts`).
//!
//! The original builds page elements; here a row is described and the host
//! draws it. `describePublicReplay` belongs to the server's replay list, which
//! is not ported.

use crate::format_clock::format_clock;
use crate::game::replay::{BattleReplay, ReplayMode};
use crate::game::state::ticks_to_seconds;
use crate::game::types::Winner;
use crate::platform::clock::to_locale_string;

/// One entry of a replay list (`createReplayRow`): a heading, a line of
/// details and the labels of its buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayRow {
    pub title: String,
    pub subtitle: String,
    pub actions: Vec<String>,
}

#[must_use]
pub fn create_replay_row(title: &str, subtitle: &str, actions: &[&str]) -> ReplayRow {
    ReplayRow {
        title: title.to_string(),
        subtitle: subtitle.to_string(),
        actions: actions.iter().map(|label| (*label).to_string()).collect(),
    }
}

#[must_use]
pub fn replay_result_label(winner: Option<Winner>) -> &'static str {
    match winner {
        Some(Winner::Draw) => "DRAW",
        Some(Winner::Blue) => "BLUE VICTORY",
        Some(Winner::Red) => "RED VICTORY",
        None => "MATCH",
    }
}

#[must_use]
pub fn describe_local_replay(replay: &BattleReplay) -> String {
    let players = match &replay.players {
        Some(players) => format!("{} vs {}", players.blue, players.red),
        None if replay.mode == Some(ReplayMode::Online) => "Multiplayer match".to_string(),
        None => "Solo match".to_string(),
    };
    format!(
        "{players} · {} · {} · {}",
        replay_result_label(replay.winner),
        format_clock(ticks_to_seconds(f64::from(replay.duration_ticks))),
        to_locale_string(replay.created_at)
    )
}
