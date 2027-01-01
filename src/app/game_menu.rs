//! Opening and closing the game menu (`src/app/gameMenu.ts`).

use crate::audio::menu_audio::MenuAudio;
use crate::platform::document::BodyDataset;

/// `setGameMenuOpen`: the menu is open exactly when `data-controls-open` is "true".
pub fn set_game_menu_open(body: &mut BodyDataset, open: bool) {
    body.controls_open = open;
}

/// `#game-menu-toggle` clicked.
pub fn toggle_click(body: &mut BodyDataset, menu_audio: &mut MenuAudio) {
    let open = !body.controls_open;
    menu_audio.play_transition();
    set_game_menu_open(body, open);
}

/// `#close-game-menu` clicked.
pub fn close_click(body: &mut BodyDataset) {
    set_game_menu_open(body, false);
}

/// A key went down anywhere on the page.
pub fn key_down(body: &mut BodyDataset, key: &str) {
    if key == "Escape" {
        set_game_menu_open(body, false);
    }
}

/// The pointer went down outside the menu panel and its toggle.
pub fn pointer_down_outside(body: &mut BodyDataset) {
    if !body.controls_open {
        return;
    }
    set_game_menu_open(body, false);
}
