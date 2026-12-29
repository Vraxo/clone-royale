//! HUD text and numbers (`src/battle/battleEventFeed.ts`, `battleHud.ts`).
//! Everything here is a pure function of the game state, so it is unit-tested.

use crate::game::{
    card_def, hud_crown_count, GameLogEvent, GameState, MatchEndReason, MatchPhase, Outcome,
    Side, TowerKind,
};

/// Text for one entry of the five-line event feed.
#[must_use]
pub fn format_battle_event(event: &GameLogEvent) -> String {
    match *event {
        GameLogEvent::BattleStarted => "Both commanders are ready.".to_string(),
        GameLogEvent::CardPlayed { side, card_id } => {
            format!("{} played {}.", side_name(side), card_def(card_id).name)
        }
        GameLogEvent::TowerDestroyed { side, tower_kind } => format!(
            "{} {} tower destroyed!",
            side_name(side),
            tower_kind_word(tower_kind)
        ),
        GameLogEvent::MatchPhaseChanged { phase } => match phase {
            MatchPhase::Overtime => "Overtime! The first tower destroyed wins.".to_string(),
            _ => "Tiebreaker! All remaining towers are taking damage.".to_string(),
        },
        GameLogEvent::MatchEnded { winner, reason } => format_match_end(winner, reason),
    }
}

fn format_match_end(winner: Outcome, reason: MatchEndReason) -> String {
    match (winner, reason) {
        (Outcome::Draw, MatchEndReason::Tiebreaker) => {
            "The tiebreaker ended in a draw.".to_string()
        }
        (Outcome::Draw, _) => "The battle ended in a draw.".to_string(),
        (Outcome::Winner(side), MatchEndReason::Tiebreaker) => {
            format!("{} wins the tiebreaker!", side_name(side))
        }
        (Outcome::Winner(side), MatchEndReason::KingTower) => {
            format!("{} wins by destroying the King Tower!", side_name(side))
        }
        (Outcome::Winner(side), MatchEndReason::Crowns) => {
            format!("{} wins on crowns!", side_name(side))
        }
        (Outcome::Winner(side), MatchEndReason::Overtime) => {
            format!("{} wins in overtime!", side_name(side))
        }
    }
}

#[must_use]
pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Blue => "Blue",
        Side::Red => "Red",
    }
}

fn tower_kind_word(kind: TowerKind) -> &'static str {
    match kind {
        TowerKind::King => "king",
        TowerKind::Princess => "princess",
    }
}

#[must_use]
pub fn phase_label(state: &GameState) -> &'static str {
    match state.phase {
        MatchPhase::Regulation => "Regulation",
        MatchPhase::Overtime => "Overtime",
        MatchPhase::Tiebreaker => "Tiebreaker",
        MatchPhase::Finished => "Battle complete",
    }
}

/// Live towers standing for `side`.
#[must_use]
pub fn towers_standing(state: &GameState, side: Side) -> usize {
    state
        .towers
        .iter()
        .filter(|tower| tower.side == side && tower.hp > 0.0)
        .count()
}

/// Units on the field that belong to `side`.
#[must_use]
pub fn units_on_field(state: &GameState, side: Side) -> usize {
    state.units.iter().filter(|unit| unit.side == side).count()
}

/// The HUD crown display: 3 once the enemy King has fallen.
#[must_use]
pub fn crowns(state: &GameState, side: Side) -> u32 {
    hud_crown_count(state, side)
}

/// The status line at the top of the battle screen.
#[must_use]
pub fn status_label(state: &GameState, paused: bool, replaying: bool) -> String {
    if state.game_over && !replaying {
        return match state.winner {
            Some(Outcome::Draw) => "Draw".to_string(),
            Some(Outcome::Winner(side)) => format!("{} wins", side_name(side)),
            None => phase_label(state).to_string(),
        };
    }
    if paused {
        return "Paused".to_string();
    }
    phase_label(state).to_string()
}

/// The message shown beside the hand when a card is selected or a play fails.
#[must_use]
pub fn placement_status(state: &GameState, paused: bool, placement_message: &str) -> String {
    if state.game_over {
        return "Match complete.".to_string();
    }
    if paused {
        return "Resume to continue playing.".to_string();
    }
    placement_message.to_string()
}

/// Title and summary for the result panel after a battle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultView {
    pub title: &'static str,
    pub summary: String,
}

/// The result panel for a finished battle, seen from the player's side.
#[must_use]
pub fn result_view(state: &GameState, player: Side) -> Option<ResultView> {
    if !state.game_over {
        return None;
    }
    let title = match state.winner {
        Some(Outcome::Draw) => "Draw",
        Some(Outcome::Winner(side)) if side == player => "Victory",
        _ => "Defeat",
    };
    Some(ResultView {
        title,
        summary: format!(
            "Crowns {} – {}",
            crowns(state, player),
            crowns(state, player.other())
        ),
    })
}

/// Solo battles offer "Play again". Online rematches use a different label.
pub const PLAY_AGAIN_LABEL: &str = "Play again";

/// Formats whole seconds as mm:ss, clamping negative and fractional input.
#[must_use]
pub fn format_clock(seconds: f64) -> String {
    let safe = seconds.floor().max(0.0) as u64;
    format!("{:02}:{:02}", safe / 60, safe % 60)
}

/// Replay progress readout: `mm:ss / mm:ss`.
#[must_use]
pub fn replay_clock(tick: u32, duration_ticks: u32, simulation_step: f64) -> String {
    format!(
        "{} / {}",
        format_clock(f64::from(tick) * simulation_step),
        format_clock(f64::from(duration_ticks) * simulation_step)
    )
}

/// Stats row values: units, towers and cards played for both sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SideStats {
    pub units: usize,
    pub towers: usize,
    pub cards_played: u32,
}

#[must_use]
pub fn side_stats(state: &GameState, side: Side) -> SideStats {
    SideStats {
        units: units_on_field(state, side),
        towers: towers_standing(state, side),
        cards_played: state.side(side).cards_played,
    }
}

/// Last five events, newest first, formatted for the feed.
#[must_use]
pub fn event_feed_lines(state: &GameState) -> Vec<String> {
    state.events.iter().map(format_battle_event).collect()
}
