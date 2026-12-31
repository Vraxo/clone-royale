//! The player's battle session (`src/app/battleController.ts`,
//! `src/battle/battleActions.ts`, `battleCompletion.ts`, `battleSimulation.ts`,
//! and the replay session). The session owns the match, the step-back
//! history, replay recording, and playback. Front ends call its methods and
//! read `hud_snapshot()`. The session never renders anything.

use std::sync::atomic::{AtomicU32, Ordering};

use super::deck::{is_valid_deck, DECK_SIZE};
use super::hud::{self, ResultView, SideStats, PLAY_AGAIN_LABEL};
use crate::game::constants::{lane_for_x, snap_to_arena_tile, SIMULATION_STEP};
use crate::game::{
    can_place_card, card_def, create_game, play_card, step_game, BattleReplay, CardId,
    GameEvent, GameHistory, GameState, Play, ReplayMode, ReplayPlayer, ReplayRecorder, Side,
    STARTER_DECK,
};

pub const PLACEMENT_PROMPT: &str = "Choose a card, then deploy on your side.";
/// Playback and live speeds, cycled by the speed button.
pub const SPEEDS: [f64; 5] = [0.5, 1.0, 2.0, 4.0, 8.0];
/// Longest frame that advances the clock, so a stalled tab does not jump ahead.
pub const MAX_FRAME_SECONDS: f64 = 0.1;

static REPLAY_NONCE: AtomicU32 = AtomicU32::new(1);

fn new_replay_id(seed: u32) -> String {
    let nonce = REPLAY_NONCE.fetch_add(1, Ordering::Relaxed);
    format!("{seed:08x}-{nonce:06x}")
}

/// Everything the battle screen shows, computed from the session.
#[derive(Clone, Debug, PartialEq)]
pub struct HudSnapshot {
    pub status: String,
    pub placement: String,
    pub phase_label: &'static str,
    pub paused: bool,
    pub replaying: bool,
    pub selected_card: Option<CardId>,
    pub speed: f64,
    pub player: SideStats,
    pub opponent: SideStats,
    pub crowns_player: u32,
    pub crowns_opponent: u32,
    pub feed: Vec<String>,
    pub result: Option<ResultView>,
    pub play_again_label: &'static str,
    pub watch_replay_available: bool,
    pub can_step_back: bool,
    pub replay_clock: Option<String>,
}

#[derive(Debug)]
pub struct BattleSession {
    game: GameState,
    history: GameHistory,
    paused: bool,
    speed_index: usize,
    accumulator: f64,
    selected: Option<CardId>,
    placement_message: String,
    player_deck: Vec<CardId>,
    seed: u32,
    recorder: ReplayRecorder,
    playback: Option<ReplayPlayer>,
    live_game: Option<GameState>,
    last_replay: Option<BattleReplay>,
    event_queue: Vec<GameEvent>,
}

/// Blue's hand and draw pile come from the player's deck. Red keeps the starter deck.
fn apply_player_deck(game: &mut GameState, deck: &[CardId]) {
    let split = 4usize.min(deck.len());
    game.side_mut(Side::Blue).hand = deck[..split].to_vec();
    game.side_mut(Side::Blue).draw_pile = deck[split..].to_vec();
}

impl BattleSession {
    /// Starts a new battle. An invalid deck falls back to the starter deck.
    #[must_use]
    pub fn new(seed: u32, deck: Vec<CardId>) -> BattleSession {
        let deck = if is_valid_deck(&deck) {
            deck
        } else {
            STARTER_DECK.to_vec()
        };
        let mut game = create_game(seed);
        apply_player_deck(&mut game, &deck);
        let history = GameHistory::new(&game);
        let recorder = ReplayRecorder::new(
            seed,
            deck.clone(),
            new_replay_id(seed),
            ReplayMode::Solo,
        );

        BattleSession {
            game,
            history,
            paused: false,
            speed_index: 1,
            accumulator: 0.0,
            selected: None,
            placement_message: PLACEMENT_PROMPT.to_string(),
            player_deck: deck,
            seed,
            recorder,
            playback: None,
            live_game: None,
            last_replay: None,
            event_queue: Vec::new(),
        }
    }

    #[must_use]
    pub fn game(&self) -> &GameState {
        &self.game
    }

    #[must_use]
    pub fn seed(&self) -> u32 {
        self.seed
    }

    #[must_use]
    pub fn player_deck(&self) -> &[CardId] {
        &self.player_deck
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    #[must_use]
    pub fn selected_card(&self) -> Option<CardId> {
        self.selected
    }

    #[must_use]
    pub fn placement_message(&self) -> &str {
        &self.placement_message
    }

    #[must_use]
    pub fn speed(&self) -> f64 {
        SPEEDS[self.speed_index]
    }

    /// Moves to the next speed in `SPEEDS`, wrapping around.
    pub fn cycle_speed(&mut self) {
        self.speed_index = (self.speed_index + 1) % SPEEDS.len();
    }

    #[must_use]
    pub fn last_replay(&self) -> Option<&BattleReplay> {
        self.last_replay.as_ref()
    }

    #[must_use]
    pub fn is_replaying(&self) -> bool {
        self.playback.is_some()
    }

    #[must_use]
    pub fn replay_tick(&self) -> u32 {
        self.playback.as_ref().map_or(0, ReplayPlayer::tick)
    }

    #[must_use]
    pub fn replay_duration_ticks(&self) -> u32 {
        self.playback
            .as_ref()
            .map_or(0, ReplayPlayer::duration_ticks)
    }

    /// Whether the step-back control is available (a live, unfinished battle with history).
    #[must_use]
    pub fn can_step_back(&self) -> bool {
        self.history.can_step_back() && !self.game.game_over
    }

    /// Takes the simulation events produced since the last call, for sound and effects.
    pub fn take_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.event_queue)
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    /// Replaces the player's deck. Returns false (and changes nothing) if the deck is invalid.
    pub fn set_player_deck(&mut self, deck: Vec<CardId>) -> bool {
        if deck.len() != DECK_SIZE || !is_valid_deck(&deck) {
            return false;
        }
        self.player_deck = deck;
        apply_player_deck(&mut self.game, &self.player_deck);
        true
    }

    /// Selects a card from the hand. Tapping the selected card again clears it.
    pub fn select_card(&mut self, card_id: CardId) {
        if self.paused || self.game.game_over || self.is_replaying() {
            return;
        }

        if self.selected == Some(card_id) {
            self.selected = None;
            self.placement_message = PLACEMENT_PROMPT.to_string();
            return;
        }

        let card = card_def(card_id);
        let elixir = self.game.side(Side::Blue).elixir;
        if elixir < card.cost {
            self.placement_message = format!(
                "You need {} elixir to play {}.",
                card.cost as u32, card.name
            );
            return;
        }

        self.selected = Some(card_id);
        self.placement_message = if card.is_spell() {
            format!("Click anywhere on the arena to cast {}.", card.name)
        } else {
            format!("Place {} in your deployment area.", card.name)
        };
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
    }

    /// Deploys the selected card at an arena point. Returns true when it was played.
    pub fn play_selected_at(&mut self, x: f64, y: f64) -> bool {
        if self.paused || self.game.game_over {
            return false;
        }

        let Some(card_id) = self.selected else {
            self.placement_message = "Select a card first.".to_string();
            return false;
        };

        let (point_x, point_y) = snap_to_arena_tile(x, y);
        let card = card_def(card_id);
        if !can_place_card(&self.game, Side::Blue, card_id, point_x, point_y) {
            self.placement_message = if card.is_spell() {
                "That spell target is outside the arena or the card is unavailable.".to_string()
            } else {
                "Invalid deployment. Place troops and buildings in an unlocked deployment area."
                    .to_string()
            };
            return false;
        }

        let played = play_card(
            &mut self.game,
            Play {
                side: Side::Blue,
                card_id,
                lane: lane_for_x(point_x),
                target_x: Some(point_x),
                target_y: Some(point_y),
                placement: Some((point_x, point_y)),
            },
        );
        if !played {
            self.placement_message = "That card can no longer be played.".to_string();
            return false;
        }

        self.event_queue.append(&mut self.game.simulation_events);
        self.recorder
            .record(&self.game, Side::Blue, card_id, point_x, point_y);
        self.history.record(&self.game);
        self.selected = None;
        self.placement_message = format!("{} deployed.", card.name);
        true
    }

    /// Advances the battle by one fixed simulation step.
    pub fn advance_one_step(&mut self) {
        if self.game.game_over {
            return;
        }

        if let Some(player) = self.playback.as_mut() {
            player.step();
            self.game = player.state().clone();
            self.event_queue.append(&mut self.game.simulation_events);
            if player.is_finished() {
                self.paused = true;
            }
            return;
        }

        step_game(&mut self.game, SIMULATION_STEP, Some(Side::Red), false);

        self.event_queue.append(&mut self.game.simulation_events);
        self.history.record(&self.game);

        if self.game.game_over {
            self.complete_battle();
        }
    }

    /// Steps forward one fixed step, used by the step button.
    pub fn step_forward(&mut self) {
        self.advance_one_step();
    }

    /// Rewinds one step. Pauses the battle and clears the selection.
    pub fn step_back(&mut self) -> bool {
        if self.game.game_over {
            return false;
        }
        let Some(previous) = self.history.step_back() else {
            return false;
        };

        self.game = previous;
        self.selected = None;
        self.placement_message = PLACEMENT_PROMPT.to_string();
        self.event_queue.clear();
        self.paused = true;
        self.accumulator = 0.0;
        true
    }

    /// Advances the simulation clock by `elapsed_seconds` of wall time, scaled by speed.
    pub fn update(&mut self, elapsed_seconds: f64) {
        if self.paused || self.game.game_over {
            return;
        }

        self.accumulator += elapsed_seconds.min(MAX_FRAME_SECONDS) * self.speed();
        while self.accumulator >= SIMULATION_STEP {
            self.accumulator -= SIMULATION_STEP;
            self.advance_one_step();
            if self.game.game_over {
                break;
            }
        }
    }

    /// Records the finished battle as a replay. Called once when the match ends.
    fn complete_battle(&mut self) {
        let replay = self.recorder.finish(&self.game);
        self.last_replay = Some(replay);
        self.selected = None;
    }

    /// Starts a fresh battle with the same deck and speed.
    pub fn restart(&mut self, seed: u32) {
        let deck = self.player_deck.clone();
        let speed_index = self.speed_index;
        *self = BattleSession::new(seed, deck);
        self.speed_index = speed_index;
    }

    /// Starts playing back a replay. Returns false if one is already playing or the replay is invalid.
    pub fn start_replay(&mut self, replay: BattleReplay) -> bool {
        if self.playback.is_some() {
            return false;
        }
        let Some(player) = ReplayPlayer::new(replay) else {
            return false;
        };

        self.live_game = Some(self.game.clone());
        self.game = player.state().clone();
        self.playback = Some(player);
        self.selected = None;
        self.paused = false;
        self.speed_index = 1;
        self.accumulator = 0.0;
        self.event_queue.clear();
        true
    }

    /// Jumps to `tick` in the replay being played.
    pub fn seek_replay(&mut self, tick: u32) -> bool {
        let Some(player) = self.playback.as_mut() else {
            return false;
        };
        self.game = player.seek(tick).clone();
        self.game.simulation_events.clear();
        self.event_queue.clear();
        self.accumulator = 0.0;
        true
    }

    /// Leaves playback and returns to the battle that was paused when playback started.
    pub fn exit_replay(&mut self) {
        let Some(live) = self.live_game.take() else {
            return;
        };
        self.playback = None;
        self.game = live;
        self.paused = true;
        self.accumulator = 0.0;
        self.event_queue.clear();
    }

    /// Result panel for the player (blue), once the battle has ended and no replay is playing.
    #[must_use]
    pub fn result_view(&self) -> Option<ResultView> {
        if self.is_replaying() {
            return None;
        }
        hud::result_view(&self.game, Side::Blue)
    }

    #[must_use]
    pub fn hud_snapshot(&self) -> HudSnapshot {
        let replaying = self.is_replaying();
        let replay_clock = if replaying {
            Some(hud::replay_clock(
                self.replay_tick(),
                self.replay_duration_ticks(),
                SIMULATION_STEP,
            ))
        } else {
            None
        };

        HudSnapshot {
            status: hud::status_label(&self.game, self.paused, replaying),
            placement: hud::placement_status(&self.game, self.paused, &self.placement_message),
            phase_label: hud::phase_label(&self.game),
            paused: self.paused,
            replaying,
            selected_card: self.selected,
            speed: self.speed(),
            player: hud::side_stats(&self.game, Side::Blue),
            opponent: hud::side_stats(&self.game, Side::Red),
            crowns_player: hud::crowns(&self.game, Side::Blue),
            crowns_opponent: hud::crowns(&self.game, Side::Red),
            feed: hud::event_feed_lines(&self.game),
            result: self.result_view(),
            play_again_label: PLAY_AGAIN_LABEL,
            watch_replay_available: self.last_replay.is_some() && !replaying,
            can_step_back: self.can_step_back(),
            replay_clock,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{ReplayPlayer, STARTER_DECK};

    #[test]
    fn step_back_rewinds_one_step_and_pauses() {
        let mut session = BattleSession::new(7, STARTER_DECK.to_vec());
        for _ in 0..10 {
            session.advance_one_step();
        }
        let before = session.game().time;
        assert!(session.step_back());
        assert!(session.is_paused());
        assert!(session.game().time < before);
    }

    #[test]
    fn finished_battle_replays_to_the_same_winner() {
        let mut session = BattleSession::new(12_345, STARTER_DECK.to_vec());
        let mut steps = 0;
        while !session.game().game_over && steps < 20_000 {
            session.advance_one_step();
            steps += 1;
        }
        assert!(session.game().game_over, "battle should finish within the step budget");

        let replay = session.last_replay().cloned().expect("a finished battle records a replay");
        assert!(replay.is_valid());

        let mut player = ReplayPlayer::new(replay).expect("recorded replay is valid");
        while !player.is_finished() {
            player.step();
        }
        assert_eq!(player.state().winner, session.game().winner);
    }
}
