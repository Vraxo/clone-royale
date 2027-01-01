//! Leaving a match (`src/multiplayer/matchLifecycle.ts`).
//!
//! The original's `leaveOnlineMatch` and the reconnect overlay belong to
//! online play, which is not ported; what remains is the "Main menu" button.

use crate::app::battle_controller::BattleController;
use crate::app::game_navigation::GameNavigation;
use crate::audio::menu_audio::MenuAudio;
use crate::battle::battle_loop::BattleLoop;
use crate::platform::document::GameScreen;

/// `#return-main-menu` clicked: a solo battle is paused and the home screen shown.
pub fn return_main_menu_click(
    battle: &mut BattleController,
    navigation: &mut GameNavigation,
    menu_audio: &mut MenuAudio,
    battle_loop: &mut BattleLoop,
) {
    if battle.is_online() {
        battle.leave_online();
    } else {
        battle.set_paused(true);
    }
    navigation.set_game_screen(GameScreen::Home, battle, menu_audio, battle_loop);
}
