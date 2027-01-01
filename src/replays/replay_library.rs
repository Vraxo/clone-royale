//! Watching replays and the list of saved ones (`src/replays/replayLibrary.ts`).
//!
//! The original also lists and publishes replays through the game server
//! (`replayLibraryApi.ts`, `replaySharing.ts`). That part is not ported: the
//! public list, the share buttons and the `?replay=` link are left out.

use serde_json::Value;

use super::replay_library_view::{
    create_replay_row, describe_local_replay, replay_result_label, ReplayRow,
};
use super::replay_storage::read_saved_battle_replays;
use crate::app::battle_controller::BattleController;
use crate::app::game_menu::set_game_menu_open;
use crate::app::game_navigation::GameNavigation;
use crate::audio::menu_audio::MenuAudio;
use crate::battle::battle_loop::BattleLoop;
use crate::game::replay::BattleReplay;
use crate::platform::document::GameScreen;

/// The text of `#replay-play` while a replay runs.
pub const REPLAY_PAUSE_LABEL: &str = "Ⅱ PAUSE";
/// The text of `#replay-play` while a replay is paused.
pub const REPLAY_PLAY_LABEL: &str = "▶ PLAY";
/// Shown when nothing has been saved yet.
pub const NO_LOCAL_REPLAYS: &str =
    "No saved replays yet. Finish a solo or multiplayer match to see it here.";

/// The page elements `initializeReplayLibrary` shows, hides and fills.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayLibrary {
    /// `#replay-controls`' `hidden` attribute.
    pub replay_controls_hidden: bool,
    /// `#replays-page`'s `hidden` attribute.
    pub replay_library_page_hidden: bool,
    /// `#replay-library-status`
    pub replay_library_status: String,
    /// `#local-replay-list`: one row per saved replay, newest first.
    pub local_replay_list: Vec<ReplayRow>,
    /// The text shown instead of rows when there are none.
    pub local_replay_empty: Option<String>,
    /// The replays behind the rows, in the same order.
    local_replays: Vec<BattleReplay>,
    replay_return_screen: GameScreen,
}

impl Default for ReplayLibrary {
    fn default() -> ReplayLibrary {
        initialize_replay_library()
    }
}

/// The page as `index.html` has it.
#[must_use]
pub fn initialize_replay_library() -> ReplayLibrary {
    ReplayLibrary {
        replay_controls_hidden: true,
        replay_library_page_hidden: true,
        replay_library_status:
            "Completed PvP matches are automatically added to the public Replay Library."
                .to_string(),
        local_replay_list: Vec::new(),
        local_replay_empty: Some("No saved replays yet.".to_string()),
        local_replays: Vec::new(),
        replay_return_screen: GameScreen::Home,
    }
}

impl ReplayLibrary {
    /// `watchReplay`: starts playing `replay` on the battle screen. Nothing
    /// happens when it is not a valid replay.
    pub fn watch_replay(
        &mut self,
        replay: &Value,
        battle: &mut BattleController,
        navigation: &mut GameNavigation,
        menu_audio: &mut MenuAudio,
        battle_loop: &mut BattleLoop,
    ) {
        if !battle.start_replay(replay) {
            return;
        }
        self.replay_return_screen = if battle.body.screen == GameScreen::Battle {
            GameScreen::Battle
        } else {
            GameScreen::Home
        };
        self.replay_controls_hidden = false;
        battle.hud_mut().replay_play_button = REPLAY_PAUSE_LABEL.to_string();
        self.replay_library_page_hidden = true;
        navigation.set_game_screen(GameScreen::Battle, battle, menu_audio, battle_loop);
        set_game_menu_open(&mut battle.body, false);
    }

    /// `renderLocalReplays`
    pub fn render_local_replays(&mut self, battle: &mut BattleController) {
        self.local_replay_list.clear();
        self.local_replays = read_saved_battle_replays(battle.storage_mut());
        if self.local_replays.is_empty() {
            self.local_replay_empty = Some(NO_LOCAL_REPLAYS.to_string());
            return;
        }
        self.local_replay_empty = None;
        for replay in &self.local_replays {
            self.local_replay_list.push(create_replay_row(
                replay_result_label(replay.winner),
                &describe_local_replay(replay),
                &["▶ WATCH"],
            ));
        }
    }

    /// The "WATCH" button of row `index` of the local list.
    pub fn watch_local_replay_click(
        &mut self,
        index: usize,
        battle: &mut BattleController,
        navigation: &mut GameNavigation,
        menu_audio: &mut MenuAudio,
        battle_loop: &mut BattleLoop,
    ) {
        let Some(replay) = self.local_replays.get(index) else {
            return;
        };
        let Ok(replay) = serde_json::to_value(replay) else {
            return;
        };
        self.watch_replay(&replay, battle, navigation, menu_audio, battle_loop);
    }

    /// `openReplayLibrary` (`#menu-replays` clicked).
    pub fn open_replay_library(&mut self, battle: &mut BattleController) {
        self.render_local_replays(battle);
        self.replay_library_page_hidden = false;
        battle.body.screen = GameScreen::Replays;
        set_game_menu_open(&mut battle.body, false);
    }

    /// `closeReplayLibrary` (`#replays-back` or `#replays-done` clicked).
    pub fn close_replay_library(&mut self, battle: &mut BattleController) {
        self.replay_library_page_hidden = true;
        battle.body.screen = GameScreen::Home;
    }

    /// `#replays-refresh` clicked.
    pub fn refresh_click(&mut self, battle: &mut BattleController) {
        self.render_local_replays(battle);
    }

    /// `#watch-replay` clicked on the result panel.
    pub fn watch_replay_click(
        &mut self,
        battle: &mut BattleController,
        navigation: &mut GameNavigation,
        menu_audio: &mut MenuAudio,
        battle_loop: &mut BattleLoop,
    ) {
        let Some(replay) = battle.completed_replay() else {
            return;
        };
        let Ok(replay) = serde_json::to_value(replay) else {
            return;
        };
        self.watch_replay(&replay, battle, navigation, menu_audio, battle_loop);
    }

    /// `#replay-play` clicked.
    pub fn replay_play_click(&mut self, battle: &mut BattleController) {
        battle.set_paused(!battle.is_paused());
        battle.hud_mut().replay_play_button = if battle.is_paused() {
            REPLAY_PLAY_LABEL
        } else {
            REPLAY_PAUSE_LABEL
        }
        .to_string();
    }

    /// `#replay-exit` clicked.
    pub fn replay_exit_click(
        &mut self,
        battle: &mut BattleController,
        navigation: &mut GameNavigation,
        menu_audio: &mut MenuAudio,
        battle_loop: &mut BattleLoop,
    ) {
        battle.exit_replay();
        self.replay_controls_hidden = true;
        battle.body.replaying = false;
        navigation.set_game_screen(self.replay_return_screen, battle, menu_audio, battle_loop);
    }

    /// `#replay-timeline` moved to `value` ticks.
    pub fn replay_timeline_input(&mut self, battle: &mut BattleController, value: f64) {
        battle.seek_replay(value);
    }

    /// `#replay-speed` changed.
    pub fn replay_speed_change(&mut self, battle: &mut BattleController, value: f64) {
        battle.set_speed(value);
    }
}
