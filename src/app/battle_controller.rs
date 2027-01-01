//! Runs a battle for the player (`src/app/battleController.ts`): the match
//! itself, pausing and speed, stepping back, the replay of a finished battle,
//! and keeping the HUD, music and sounds in step with it.

use serde_json::Value;

use crate::audio::audio_event::AudioEvent;
use crate::audio::battle_music::{create_battle_music, BattleMusic};
use crate::audio::game_audio::play_game_events;
use crate::audio::sound_effects::{create_sound_effects, SoundEffects};
use crate::battle::battle_actions::{BattleActions, BattleActionsOptions};
use crate::battle::battle_completion::{complete_battle, BattleCompletionOptions};
use crate::battle::battle_hud::BattleHud;
use crate::battle::battle_online::BattleOnline;
use crate::battle::battle_simulation::BattleSimulationClock;
use crate::battle::render::arena_renderer::ArenaRenderer;
use crate::game::cards::{deal_opening_hand, STARTER_DECK};
use crate::game::history::{create_game_history, GameHistory};
use crate::game::math::to_uint32;
use crate::game::replay::BattleReplay;
use crate::game::replay_playback::ReplayPlaybackSession;
use crate::game::replay_recording::ReplayRecordingSession;
use crate::game::simulation::{create_game, step_game, SIMULATION_STEP};
use crate::game::types::{CardId, GameState, Side, Winner};
use crate::platform::clock::{Clock, SystemClock};
use crate::platform::document::BodyDataset;
use crate::platform::storage::{MemoryStorage, Storage};

pub struct BattleController {
    game: GameState,
    history: Option<GameHistory>,
    paused: bool,
    simulation: BattleSimulationClock,
    last_hud_update: f64,
    previous_game_over: bool,
    selected_card: Option<CardId>,
    player_deck: Vec<CardId>,
    battle_seed: u32,
    replay_recording: ReplayRecordingSession,
    replay_playback: ReplayPlaybackSession,
    last_replay: Option<BattleReplay>,
    last_replay_share_token: Option<String>,
    online: BattleOnline,
    hud: BattleHud,
    actions: BattleActions,

    pub renderer: ArenaRenderer,
    pub music: BattleMusic,
    pub sound_effects: SoundEffects,

    /// The page-wide flags the original keeps on `document.body`.
    pub body: BodyDataset,
    clock: Box<dyn Clock>,
    storage: Box<dyn Storage>,
}

impl BattleController {
    /// `enable_debug_tools` defaults to false in the original.
    #[must_use]
    pub fn new(
        renderer: ArenaRenderer,
        hud: BattleHud,
        enable_debug_tools: bool,
    ) -> BattleController {
        BattleController::with_environment(
            renderer,
            hud,
            enable_debug_tools,
            Box::new(SystemClock::new()),
            Box::new(MemoryStorage::new()),
            create_sound_effects(),
        )
    }

    /// The controller with the given clocks, storage and sound player in place
    /// of the browser's.
    #[must_use]
    pub fn with_environment(
        renderer: ArenaRenderer,
        hud: BattleHud,
        enable_debug_tools: bool,
        clock: Box<dyn Clock>,
        storage: Box<dyn Storage>,
        sound_effects: SoundEffects,
    ) -> BattleController {
        let player_deck = STARTER_DECK.to_vec();
        let battle_seed = to_uint32(clock.date_now());
        let game = create_game(Some(battle_seed));
        let replay_recording = ReplayRecordingSession::new(battle_seed, &player_deck);
        let history = if enable_debug_tools {
            Some(create_game_history(&game))
        } else {
            None
        };

        BattleController {
            game,
            history,
            paused: false,
            simulation: BattleSimulationClock::new(),
            last_hud_update: 0.0,
            previous_game_over: false,
            selected_card: None,
            player_deck,
            battle_seed,
            replay_recording,
            replay_playback: ReplayPlaybackSession::new(),
            last_replay: None,
            last_replay_share_token: None,
            online: BattleOnline::new(),
            hud,
            actions: BattleActions::new(),
            renderer,
            music: create_battle_music(),
            sound_effects,
            body: BodyDataset::default(),
            clock,
            storage,
        }
    }

    /// The first key press or click: sound is allowed from here on (browsers
    /// keep pages silent until then, and so does this game).
    pub fn unlock_audio(&mut self) {
        self.sound_effects.unlock();
    }

    pub fn enable_debug_tools(&mut self) {
        if self.history.is_some() {
            return;
        }
        self.history = Some(create_game_history(&self.game));
    }

    #[must_use]
    pub fn is_online(&self) -> bool {
        self.online.is_active()
    }

    #[must_use]
    pub fn hand_card_at(&self, client_x: f64, client_y: f64) -> Option<usize> {
        self.hud.hand_card_at(client_x, client_y)
    }

    pub fn destroy(&mut self) {
        self.hud.destroy();
        self.renderer.destroy();
        self.music.stop();
        self.sound_effects.stop_all();
    }

    #[must_use]
    pub fn side(&self) -> Side {
        self.online.side()
    }

    #[must_use]
    pub fn current_selected_card(&self) -> Option<CardId> {
        self.selected_card
    }

    /// Takes a deck of eight different cards; anything else is ignored.
    pub fn set_player_deck(&mut self, deck: &[CardId]) {
        let distinct: std::collections::HashSet<CardId> = deck.iter().copied().collect();
        if deck.len() != 8 || distinct.len() != 8 {
            return;
        }
        self.player_deck = deck.to_vec();
        self.apply_player_deck();
        self.update_hud();
    }

    fn apply_player_deck(&mut self) {
        let opening = deal_opening_hand(&self.player_deck);
        let player = &mut self.game.sides[Side::Blue];
        player.hand = opening.hand;
        player.draw_pile = opening.draw_pile;
    }

    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.game
    }

    /// The readouts of the battle screen.
    #[must_use]
    pub fn hud(&self) -> &BattleHud {
        &self.hud
    }

    pub fn hud_mut(&mut self) -> &mut BattleHud {
        &mut self.hud
    }

    #[must_use]
    pub fn battle_seed(&self) -> u32 {
        self.battle_seed
    }

    #[must_use]
    pub fn player_deck(&self) -> &[CardId] {
        &self.player_deck
    }

    pub fn storage_mut(&mut self) -> &mut dyn Storage {
        self.storage.as_mut()
    }

    #[must_use]
    pub fn is_replaying(&self) -> bool {
        self.replay_playback.is_active()
    }

    #[must_use]
    pub fn replay_tick(&self) -> u32 {
        self.replay_playback.tick()
    }

    #[must_use]
    pub fn replay_duration_ticks(&self) -> u32 {
        self.replay_playback.duration_ticks()
    }

    #[must_use]
    pub fn completed_replay(&self) -> Option<&BattleReplay> {
        self.last_replay.as_ref()
    }

    #[must_use]
    pub fn completed_replay_share_token(&self) -> Option<&str> {
        self.last_replay_share_token.as_deref()
    }

    /// Starts playing replay JSON in place of the live battle. Returns false
    /// (and changes nothing) when the JSON is not a replay.
    pub fn start_replay(&mut self, replay: &Value) -> bool {
        let Some(replay_state) = self
            .replay_playback
            .start(self.game.clone(), replay)
            .cloned()
        else {
            return false;
        };
        self.body.replaying = true;
        self.game = replay_state;
        self.renderer.reset_animations();
        self.selected_card = None;
        self.paused = false;
        self.simulation.set_speed(1.0);
        self.simulation.reset();
        self.renderer.clear_unit_preview();
        self.music.start(self.game.time, self.game.phase);
        self.renderer.render();
        self.update_hud();
        true
    }

    pub fn seek_replay(&mut self, tick: f64) {
        let Some(replay_state) = self.replay_playback.seek(tick).cloned() else {
            return;
        };
        self.game = replay_state;
        self.renderer.reset_animations();
        self.game.simulation_events = Vec::new();
        self.simulation.reset();
        self.music.seek(self.game.time, self.game.phase);
        self.renderer.render();
        self.update_hud();
    }

    pub fn exit_replay(&mut self) {
        let Some(live_state) = self.replay_playback.exit() else {
            return;
        };
        self.game = live_state;
        self.renderer.reset_animations();
        self.music.stop();
        self.body.replaying = false;
        self.paused = true;
        self.simulation.reset();
        self.renderer.render();
        self.update_hud();
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    #[must_use]
    pub fn is_game_over(&self) -> bool {
        self.game.game_over
    }

    #[must_use]
    pub fn can_step_back(&self) -> bool {
        self.history
            .as_ref()
            .is_some_and(GameHistory::can_step_back)
            && !self.game.game_over
    }

    pub fn set_online_notice(&mut self, message: &str) {
        if !self.is_online() {
            return;
        }
        self.actions.set_notice(message);
        self.update_hud();
    }

    pub fn leave_online(&mut self) {
        if !self.online.leave() {
            return;
        }
        self.start_new_battle();
    }

    pub fn initialize(&mut self) {
        self.renderer.render();
        self.update_hud();
    }

    pub fn set_paused(&mut self, value: bool) {
        if self.is_online() && !self.replay_playback.is_active() {
            return;
        }
        self.paused = value;
        self.hud.set_paused(value, &self.game);
        self.music.set_paused(self.paused || self.game.game_over);
        if value {
            self.renderer.clear_unit_preview();
        }
    }

    pub fn toggle_paused(&mut self) {
        if self.is_online() {
            return;
        }
        self.set_paused(!self.paused);
    }

    pub fn start_new_battle(&mut self) {
        if self.is_online() {
            return;
        }
        self.sound_effects.stop_all();
        self.battle_seed = to_uint32(self.clock.date_now())
            ^ to_uint32((self.clock.performance_now() * 1000.0).floor());
        self.game = create_game(Some(self.battle_seed));
        self.renderer.reset_animations();
        self.apply_player_deck();
        self.replay_recording
            .reset(self.battle_seed, &self.player_deck);
        self.last_replay = None;
        self.last_replay_share_token = None;
        self.body.replay_available = false;
        self.replay_playback.exit();
        self.selected_card = None;
        self.actions
            .reset(&mut self.selected_card, &mut self.renderer);
        self.renderer.clear_unit_preview();
        self.simulation.reset();
        if let Some(history) = self.history.as_mut() {
            history.reset(&self.game);
        }
        self.previous_game_over = false;
        self.set_paused(false);
        self.music.start(self.game.time, self.game.phase);
        self.renderer.render();
        self.update_hud();
    }

    fn actions_options(&mut self) -> (&mut BattleActions, BattleActionsOptions<'_>) {
        let options = BattleActionsOptions {
            renderer: &mut self.renderer,
            sound_effects: &mut self.sound_effects,
            replay_recording: &mut self.replay_recording,
            game: &mut self.game,
            side: self.online.side(),
            selected_card: &mut self.selected_card,
            is_paused: self.paused,
            is_replay_active: self.replay_playback.is_active(),
            history: self.history.as_mut(),
        };
        (&mut self.actions, options)
    }

    pub fn select_card(&mut self, card_id: CardId) {
        let (actions, mut options) = self.actions_options();
        if actions.select_card(&mut options, card_id) {
            self.update_hud();
        }
    }

    pub fn play_selected_card_at(&mut self, client_x: f64, client_y: f64) {
        let (actions, mut options) = self.actions_options();
        if actions.play_selected_card_at(&mut options, client_x, client_y) {
            self.update_hud();
        }
    }

    /// The pointer moved to a screen position.
    pub fn update_placement_preview(&mut self, client_x: f64, client_y: f64) {
        let (actions, mut options) = self.actions_options();
        actions.update_placement_preview(&mut options, client_x, client_y);
    }

    pub fn clear_pointer_preview(&mut self) {
        self.actions.clear_pointer_preview(&mut self.renderer);
    }

    pub fn step_forward(&mut self) {
        self.advance_one_step();
        self.renderer.render();
        self.update_hud();
    }

    pub fn step_backward(&mut self) {
        let Some(previous_state) = self.history.as_mut().and_then(GameHistory::step_back) else {
            return;
        };
        self.game = previous_state;
        self.renderer.reset_animations();
        self.selected_card = None;
        self.actions
            .reset(&mut self.selected_card, &mut self.renderer);
        self.sound_effects.stop_all();
        self.simulation.reset();
        self.set_paused(true);
        self.previous_game_over = self.game.game_over;
        self.music.seek(self.game.time, self.game.phase);
        self.music.set_paused(true);
        self.renderer.render();
        self.update_hud();
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.simulation.set_speed(speed);
        self.music.set_speed(speed);
        self.sound_effects.set_speed(speed);
    }

    /// One display frame: `elapsed_seconds` since the previous one.
    pub fn update(&mut self, elapsed_seconds: f64) {
        let should_advance = (!self.is_online() || self.replay_playback.is_active())
            && !self.paused
            && !self.game.game_over;
        self.simulation.accumulate(elapsed_seconds, should_advance);
        while should_advance && self.simulation.take_step() {
            self.advance_one_step();
            if self.game.game_over {
                break;
            }
        }

        if self.game.game_over && !self.previous_game_over {
            self.music.stop();
            self.sound_effects.play(match self.game.winner {
                Some(Winner::Draw) => AudioEvent::MatchDraw,
                Some(Winner::Blue) => AudioEvent::MatchVictory,
                _ => AudioEvent::MatchDefeat,
            });
        }
        self.previous_game_over = self.game.game_over;
        self.renderer.render();

        let now = self.clock.performance_now();
        if now - self.last_hud_update >= 150.0 {
            self.update_hud();
            self.last_hud_update = now;
        }
    }

    pub fn update_hud(&mut self) {
        self.hud.update(
            &self.game,
            self.selected_card,
            self.paused,
            self.actions.current_placement_message(),
            self.history
                .as_ref()
                .is_some_and(GameHistory::can_step_back),
            self.online.side(),
            self.replay_playback.tick(),
            self.replay_playback.duration_ticks(),
            &self.body,
        );
    }

    fn advance_one_step(&mut self) {
        if self.game.game_over {
            return;
        }
        if self.replay_playback.is_active() {
            if let Some(replay_state) = self.replay_playback.step().cloned() {
                self.game = replay_state;
            }
            self.renderer
                .consume_events(&self.game.simulation_events, self.game.time);
            self.music.update(self.game.time, self.game.phase);
            play_game_events(&self.game.simulation_events, &mut self.sound_effects);
            self.game.simulation_events = Vec::new();
            if self.replay_playback.is_finished() {
                self.paused = true;
                self.music.set_paused(true);
            }
            return;
        }
        let previous_time = self.game.time;
        step_game(&mut self.game, SIMULATION_STEP, Some(Side::Red), false);
        if self.game.time == previous_time {
            return;
        }

        self.renderer
            .consume_events(&self.game.simulation_events, self.game.time);
        self.music.update(self.game.time, self.game.phase);
        play_game_events(&self.game.simulation_events, &mut self.sound_effects);
        self.game.simulation_events = Vec::new();
        if let Some(history) = self.history.as_mut() {
            history.record(&self.game);
        }

        if self.game.game_over {
            complete_battle(BattleCompletionOptions {
                game: &self.game,
                replay_recording: &self.replay_recording,
                renderer: &mut self.renderer,
                music: &mut self.music,
                selected_card: &mut self.selected_card,
                body: &mut self.body,
                last_replay: &mut self.last_replay,
                previous_game_over: &mut self.previous_game_over,
                simulation: &mut self.simulation,
                storage: self.storage.as_mut(),
            });
            self.update_hud();
        }
    }
}
