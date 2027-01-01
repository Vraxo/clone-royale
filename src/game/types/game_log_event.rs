use serde::{Deserialize, Serialize};

use super::card_id::CardId;
use super::game_state::{MatchPhase, Winner};
use super::side::Side;
use super::tower::TowerKind;

/// `reason` in the `match-ended` log entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MatchEndReason {
    KingTower,
    Crowns,
    Overtime,
    Tiebreaker,
}

/// Human-readable match history; the newest five entries are kept in `GameState::events`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum GameLogEvent {
    BattleStarted,
    CardPlayed {
        side: Side,
        card_id: CardId,
    },
    TowerDestroyed {
        side: Side,
        tower_kind: TowerKind,
    },
    /// `phase` is `"overtime"` or `"tiebreaker"`.
    MatchPhaseChanged {
        phase: MatchPhase,
    },
    MatchEnded {
        winner: Winner,
        reason: MatchEndReason,
    },
}
