//! Text of the battle feed (`src/battle/battleEventFeed.ts`).

use crate::game::cards::card_by_id;
use crate::game::types::{
    CardDefinitionBase, GameLogEvent, MatchEndReason, MatchPhase, Side, TowerKind, Winner,
};

fn side_name(side: Side) -> &'static str {
    if side == Side::Blue {
        "Blue"
    } else {
        "Red"
    }
}

/// `event.winner === "blue" ? "Blue" : "Red"`: a draw reads as "Red", exactly as in the original.
fn winner_name(winner: Winner) -> &'static str {
    if winner == Winner::Blue {
        "Blue"
    } else {
        "Red"
    }
}

#[must_use]
pub fn format_battle_event(event: &GameLogEvent) -> String {
    match *event {
        GameLogEvent::BattleStarted => "Both commanders are ready.".to_string(),
        GameLogEvent::CardPlayed { side, card_id } => {
            format!("{} played {}.", side_name(side), card_by_id(card_id).name())
        }
        GameLogEvent::TowerDestroyed { side, tower_kind } => {
            let tower_kind = if tower_kind == TowerKind::King {
                "king"
            } else {
                "princess"
            };
            format!("{} {} tower destroyed!", side_name(side), tower_kind)
        }
        GameLogEvent::MatchPhaseChanged { phase } => {
            if phase == MatchPhase::Overtime {
                "Overtime! The first tower destroyed wins.".to_string()
            } else {
                "Tiebreaker! All remaining towers are taking damage.".to_string()
            }
        }
        GameLogEvent::MatchEnded { winner, reason } => {
            if reason == MatchEndReason::Tiebreaker && winner == Winner::Draw {
                return "The tiebreaker ended in a draw.".to_string();
            }
            match reason {
                MatchEndReason::Tiebreaker => {
                    format!("{} wins the tiebreaker!", winner_name(winner))
                }
                MatchEndReason::KingTower => {
                    format!("{} wins by destroying the King Tower!", winner_name(winner))
                }
                MatchEndReason::Crowns => format!("{} wins on crowns!", winner_name(winner)),
                MatchEndReason::Overtime => format!("{} wins in overtime!", winner_name(winner)),
            }
        }
    }
}
