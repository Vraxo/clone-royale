//! The battle screen's readouts (`src/battle/battleHud.ts`): status line,
//! statistics, the feed, the result panel and the replay controls.
//!
//! The original writes into page elements. [`BattleHud`] holds what each of
//! those elements shows, one field per element; the windowed front end draws
//! the fields.

use super::battle_event_feed::format_battle_event;
use super::render::battle_overlay::BattleOverlay;
use crate::format_clock::format_clock;
use crate::game::state::{other_side, ticks_to_seconds};
use crate::game::types::{CardId, GameState, MatchPhase, Side, TowerKind, Winner};
use crate::platform::document::BodyDataset;

/// A side label and its colour classes (`#your-side-label`, `#opponent-side-label`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideLabel {
    pub text: String,
    pub blue_text: bool,
    pub red_text: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BattleHud {
    /// `#pause`
    pub pause_button: String,
    /// `#step-back` is disabled.
    pub step_back_button_disabled: bool,
    /// `#match-status`
    pub status_label: String,
    /// `#blue-units`: the player's units, whichever side the player is on.
    pub blue_units_label: String,
    /// `#red-units`
    pub red_units_label: String,
    /// `#blue-towers`
    pub blue_towers_label: String,
    /// `#red-towers`
    pub red_towers_label: String,
    /// `#blue-played`
    pub blue_played_label: String,
    /// `#red-played`
    pub red_played_label: String,
    /// `#your-side-label`
    pub your_side_label: SideLabel,
    /// `#opponent-side-label`
    pub opponent_side_label: SideLabel,
    /// `#event-feed`, one entry per line.
    pub event_feed: Vec<String>,
    /// `#match-result` is hidden.
    pub match_result_hidden: bool,
    /// `#result-title`
    pub result_title: String,
    /// `#result-summary`
    pub result_summary: String,
    /// `#play-again`
    pub play_again_button: String,
    /// `#leave-result` is hidden.
    pub leave_result_button_hidden: bool,
    /// `#watch-replay` is hidden.
    pub watch_replay_button_hidden: bool,
    /// `#replay-time`
    pub replay_time: String,
    /// `#replay-play`
    pub replay_play_button: String,
    /// `#replay-timeline`'s `max`.
    pub replay_timeline_max: String,
    /// `#replay-timeline`'s `value`.
    pub replay_timeline_value: String,
    /// The clock, hand and elixir bar drawn over the arena.
    pub overlay: BattleOverlay,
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

fn tower_health(game: &GameState, side: Side) -> usize {
    game.towers
        .iter()
        .filter(|tower| tower.side == side && tower.hp > 0.0)
        .count()
}

fn crown_count(game: &GameState, side: Side) -> usize {
    let enemy_king = game
        .towers
        .iter()
        .find(|tower| tower.side != side && tower.kind == TowerKind::King);
    if enemy_king.is_some_and(|enemy_king| enemy_king.hp <= 0.0) {
        return 3;
    }

    game.towers
        .iter()
        .filter(|tower| tower.side != side && tower.kind == TowerKind::Princess && tower.hp <= 0.0)
        .count()
}

fn side_label(side: Side) -> SideLabel {
    SideLabel {
        text: format!(
            "{}{}",
            side.as_str().to_uppercase(),
            if side == Side::Blue {
                " · SOUTH"
            } else {
                " · NORTH"
            }
        ),
        blue_text: side == Side::Blue,
        red_text: side == Side::Red,
    }
}

fn placement_status(game: &GameState, paused: bool, placement_message: &str) -> String {
    if game.game_over {
        return "Match complete.".to_string();
    }
    if paused {
        return "Resume to continue playing.".to_string();
    }
    placement_message.to_string()
}

/// The readouts as the page first shows them, before any update.
#[must_use]
pub fn create_battle_hud(overlay: BattleOverlay) -> BattleHud {
    BattleHud {
        pause_button: "Ⅱ \u{a0} Pause".to_string(),
        step_back_button_disabled: true,
        status_label: "Regulation".to_string(),
        blue_units_label: "0".to_string(),
        red_units_label: "0".to_string(),
        blue_towers_label: "3".to_string(),
        red_towers_label: "3".to_string(),
        blue_played_label: "0".to_string(),
        red_played_label: "0".to_string(),
        your_side_label: side_label(Side::Blue),
        opponent_side_label: side_label(Side::Red),
        event_feed: vec!["Waiting for the first deployment…".to_string()],
        match_result_hidden: true,
        result_title: "Victory".to_string(),
        result_summary: "Crowns 1 – 0".to_string(),
        play_again_button: "Play again".to_string(),
        leave_result_button_hidden: true,
        watch_replay_button_hidden: true,
        replay_time: "00:00 / 00:00".to_string(),
        replay_play_button: "Ⅱ PAUSE".to_string(),
        replay_timeline_max: "1".to_string(),
        replay_timeline_value: "0".to_string(),
        overlay,
    }
}

impl BattleHud {
    fn update_statistics(&mut self, game: &GameState, player_side: Side) {
        let opponent_side = other_side(player_side);
        self.blue_units_label = game
            .units
            .iter()
            .filter(|unit| unit.side == player_side)
            .count()
            .to_string();
        self.red_units_label = game
            .units
            .iter()
            .filter(|unit| unit.side == opponent_side)
            .count()
            .to_string();
        self.blue_towers_label = tower_health(game, player_side).to_string();
        self.red_towers_label = tower_health(game, opponent_side).to_string();
        self.blue_played_label = game.sides[player_side].cards_played.to_string();
        self.red_played_label = game.sides[opponent_side].cards_played.to_string();
        self.your_side_label = side_label(player_side);
        self.opponent_side_label = side_label(opponent_side);
    }

    fn update_event_feed(&mut self, game: &GameState) {
        self.event_feed = game.events.iter().map(format_battle_event).collect();
    }

    fn update_match_result(
        &mut self,
        game: &GameState,
        paused: bool,
        player_side: Side,
        body: &BodyDataset,
    ) {
        self.watch_replay_button_hidden = !body.replay_available || body.replaying;
        if !game.game_over || body.replaying {
            if !paused {
                self.status_label = phase_label(game).to_string();
            }
            self.match_result_hidden = true;
            return;
        }

        self.status_label = if game.winner == Some(Winner::Draw) {
            "Draw".to_string()
        } else {
            format!(
                "{} wins",
                if game.winner == Some(Winner::Blue) {
                    "Blue"
                } else {
                    "Red"
                }
            )
        };
        let player_won = match player_side {
            Side::Blue => game.winner == Some(Winner::Blue),
            Side::Red => game.winner == Some(Winner::Red),
        };
        self.result_title = if game.winner == Some(Winner::Draw) {
            "Draw"
        } else if player_won {
            "Victory"
        } else {
            "Defeat"
        }
        .to_string();
        self.result_summary = format!(
            "Crowns {} – {}",
            crown_count(game, player_side),
            crown_count(game, other_side(player_side))
        );
        self.play_again_button = if body.online { "Rematch" } else { "Play again" }.to_string();
        self.leave_result_button_hidden = !body.online;
        self.match_result_hidden = false;
    }

    fn update_replay_controls(
        &mut self,
        replay_tick: u32,
        replay_duration: u32,
        paused: bool,
        body: &BodyDataset,
    ) {
        self.replay_time = format!(
            "{} / {}",
            format_clock(ticks_to_seconds(f64::from(replay_tick))),
            format_clock(ticks_to_seconds(f64::from(replay_duration)))
        );
        if body.replaying {
            self.replay_play_button = if paused { "▶ PLAY" } else { "Ⅱ PAUSE" }.to_string();
        }
    }

    pub fn set_paused(&mut self, paused: bool, game: &GameState) {
        self.pause_button = if paused {
            "▶ \u{a0} Resume"
        } else {
            "Ⅱ \u{a0} Pause"
        }
        .to_string();
        self.status_label = if game.game_over {
            phase_label(game)
        } else if paused {
            "Paused"
        } else {
            phase_label(game)
        }
        .to_string();
    }

    /// `player_side` defaults to blue and the replay position to zero in the
    /// original; callers pass them explicitly here, along with the page flags
    /// the original reads from `document.body`.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        game: &GameState,
        selected_card: Option<CardId>,
        paused: bool,
        placement_message: &str,
        can_step_back: bool,
        player_side: Side,
        replay_tick: u32,
        replay_duration: u32,
        body: &BodyDataset,
    ) {
        self.step_back_button_disabled = !can_step_back || game.game_over;
        self.leave_result_button_hidden = !body.online || !game.game_over;
        if body.replaying {
            self.replay_timeline_max = replay_duration.max(1).to_string();
            self.replay_timeline_value = replay_tick.to_string();
        }

        self.update_replay_controls(replay_tick, replay_duration, paused, body);
        self.update_statistics(game, player_side);
        self.update_event_feed(game);
        self.update_match_result(game, paused, player_side, body);

        self.overlay.update(
            game,
            selected_card,
            &placement_status(game, paused, placement_message),
            player_side,
        );
    }

    /// The hand slot under a screen position, if any.
    #[must_use]
    pub fn hand_card_at(&self, client_x: f64, client_y: f64) -> Option<usize> {
        self.overlay.hand_card_at(client_x, client_y)
    }

    pub fn destroy(&mut self) {
        self.overlay.destroy();
    }
}
