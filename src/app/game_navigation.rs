//! Moving between the home screen and a battle (`src/app/gameNavigation.ts`).

use super::battle_controller::BattleController;
use super::game_menu::set_game_menu_open;
use crate::audio::menu_audio::MenuAudio;
use crate::battle::battle_loop::BattleLoop;
use crate::platform::document::GameScreen;

/// Where `startSoloBattle` is between two animation frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Preparation {
    /// Waiting for the first frame, so that the overlay is seen before the work starts.
    Announced,
    /// The battle exists; waiting for one more frame before showing it.
    Ready,
}

/// The state `createGameNavigation` closes over, and the loading overlay
/// (`#battle-preparation`) it writes to.
#[derive(Clone, Debug, PartialEq)]
pub struct GameNavigation {
    current_screen: GameScreen,
    starting_battle: bool,
    preparation: Option<Preparation>,
    /// `document.hidden`: the window is minimised or covered.
    document_hidden: bool,
    /// `#battle-preparation`'s `hidden` attribute.
    pub preparation_hidden: bool,
    /// `#battle-preparation-status`
    pub preparation_status: String,
    /// `aria-valuenow`, the width of the bar in percent and `#battle-preparation-percent`.
    pub preparation_progress: u32,
}

/// The sound a button of the home screen makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeButton {
    /// `#menu-play`
    Play,
    /// `#menu-settings`
    Settings,
    /// Any other button.
    Other,
}

/// `createGameNavigation`: the game starts on the home screen.
pub fn create_game_navigation(
    battle: &mut BattleController,
    battle_loop: &mut BattleLoop,
) -> GameNavigation {
    let mut navigation = GameNavigation {
        current_screen: GameScreen::Home,
        starting_battle: false,
        preparation: None,
        document_hidden: false,
        preparation_hidden: true,
        preparation_status: "Getting the battlefield ready…".to_string(),
        preparation_progress: 0,
    };
    battle.body.screen = GameScreen::Home;
    navigation.update_battle_activity(battle, battle_loop);
    navigation
}

impl GameNavigation {
    #[must_use]
    pub fn current_screen(&self) -> GameScreen {
        self.current_screen
    }

    #[must_use]
    pub fn is_starting_battle(&self) -> bool {
        self.starting_battle
    }

    /// `updateBattleActivity`: the battle runs only while its screen is showing.
    pub fn update_battle_activity(
        &mut self,
        battle: &mut BattleController,
        battle_loop: &mut BattleLoop,
    ) {
        let active = self.current_screen == GameScreen::Battle && !self.document_hidden;
        battle.renderer.set_active(active);
        battle_loop.set_active(active);
    }

    /// `suspendBattleActivity`
    pub fn suspend_battle_activity(
        &mut self,
        battle: &mut BattleController,
        battle_loop: &mut BattleLoop,
    ) {
        battle.renderer.set_active(false);
        battle_loop.set_active(false);
    }

    /// `visibilitychange`, `pagehide` and `pageshow`.
    pub fn set_document_hidden(
        &mut self,
        hidden: bool,
        battle: &mut BattleController,
        battle_loop: &mut BattleLoop,
    ) {
        self.document_hidden = hidden;
        self.update_battle_activity(battle, battle_loop);
    }

    /// `setGameScreen`
    pub fn set_game_screen(
        &mut self,
        screen: GameScreen,
        battle: &mut BattleController,
        menu_audio: &mut MenuAudio,
        battle_loop: &mut BattleLoop,
    ) {
        self.current_screen = screen;
        battle.body.screen = screen;
        self.update_battle_activity(battle, battle_loop);

        if screen == GameScreen::Battle {
            menu_audio.stop_music();
            set_game_menu_open(&mut battle.body, false);
        } else {
            menu_audio.start_music();
        }
    }

    /// `updatePreparation`
    fn update_preparation(&mut self, progress: u32, message: &str) {
        self.preparation_status = message.to_string();
        self.preparation_progress = progress;
        self.preparation_hidden = false;
    }

    /// `startSoloBattle`, up to its first wait for an animation frame.
    pub fn start_solo_battle(
        &mut self,
        battle: &mut BattleController,
        battle_loop: &mut BattleLoop,
    ) {
        if self.starting_battle {
            return;
        }
        self.starting_battle = true;
        self.suspend_battle_activity(battle, battle_loop);

        battle.body.preparing_battle = true;
        self.update_preparation(12, "Getting the battlefield ready…");
        self.preparation = Some(Preparation::Announced);
    }

    /// One animation frame: the rest of `startSoloBattle`, a step per frame.
    pub fn animation_frame(
        &mut self,
        battle: &mut BattleController,
        menu_audio: &mut MenuAudio,
        battle_loop: &mut BattleLoop,
    ) {
        match self.preparation {
            Some(Preparation::Announced) => {
                // `await battle.renderer.prepare()` compiles the scene's shaders
                // in the original. Here the scene is built before the first frame.
                self.update_preparation(48, "Preparing arena graphics…");
                self.update_preparation(82, "Creating your match…");
                battle.start_new_battle();
                self.update_preparation(100, "Ready to battle!");
                self.preparation = Some(Preparation::Ready);
            }
            Some(Preparation::Ready) => {
                self.set_game_screen(GameScreen::Battle, battle, menu_audio, battle_loop);
                self.preparation_hidden = true;
                battle.body.preparing_battle = false;
                self.starting_battle = false;
                self.preparation = None;
            }
            None => {}
        }
    }

    /// A button of the home screen was clicked: every one of them makes a sound.
    pub fn home_button_click(
        &mut self,
        button: HomeButton,
        battle: &BattleController,
        menu_audio: &mut MenuAudio,
    ) {
        if battle.body.screen != GameScreen::Home {
            return;
        }
        match button {
            HomeButton::Play => menu_audio.play_launch(),
            HomeButton::Settings => menu_audio.play_transition(),
            HomeButton::Other => menu_audio.play_button(),
        }
    }
}
