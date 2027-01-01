//! What the player's clicks and pointer movements do during a battle
//! (`src/battle/battleInput.ts`).
//!
//! The original attaches listeners to page elements. Here each listener is a
//! method; the host calls it when the matching element is used.

use crate::app::battle_controller::BattleController;
use crate::audio::audio_settings::volume_label;
use crate::audio::AudioEvent;

use super::hold_control::HoldControl;

/// The speeds the speed button steps through.
pub const SPEEDS: [f64; 5] = [0.5, 1.0, 2.0, 4.0, 8.0];

/// The text of a speed: `${speed}×`.
#[must_use]
pub fn speed_label(speed: f64) -> String {
    format!("{}×", crate::game::math::number_to_string(speed))
}

/// The elements `bindBattleInput` writes to, and the two hold-to-repeat buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct BattleInput {
    /// `#speed`'s text.
    pub speed_button: String,
    /// `#music-value`'s text.
    pub music_volume_value: String,
    /// `#sound-effects-value`'s text.
    pub sound_effects_volume_value: String,
    /// `#step`
    pub step: HoldControl,
    /// `#step-back`
    pub step_back: HoldControl,
}

impl Default for BattleInput {
    fn default() -> BattleInput {
        BattleInput::new()
    }
}

impl BattleInput {
    /// The page as `index.html` has it before anything is clicked.
    #[must_use]
    pub fn new() -> BattleInput {
        BattleInput {
            speed_button: "1×".to_string(),
            music_volume_value: "100%".to_string(),
            sound_effects_volume_value: "100%".to_string(),
            step: HoldControl::new(),
            step_back: HoldControl::new(),
        }
    }

    /// `#new-battle` clicked.
    pub fn new_battle_click(&mut self, controller: &mut BattleController) {
        controller.sound_effects.play(AudioEvent::UiClick);
        controller.start_new_battle();
    }

    /// `#play-again` clicked.
    pub fn play_again_click(&mut self, controller: &mut BattleController) {
        controller.sound_effects.play(AudioEvent::UiClick);
        controller.start_new_battle();
    }

    /// `#pause` clicked.
    pub fn pause_click(&mut self, controller: &mut BattleController) {
        controller.sound_effects.play(AudioEvent::UiClick);
        controller.toggle_paused();
    }

    /// `pointermove` over the battlefield.
    pub fn pointer_move(
        &mut self,
        controller: &mut BattleController,
        client_x: f64,
        client_y: f64,
    ) {
        controller.update_placement_preview(client_x, client_y);
    }

    /// `pointerleave`
    pub fn pointer_leave(&mut self, controller: &mut BattleController) {
        controller.clear_pointer_preview();
    }

    /// `pointerdown` on the battlefield or on a card of the hand.
    pub fn pointer_down(
        &mut self,
        controller: &mut BattleController,
        button: u8,
        client_x: f64,
        client_y: f64,
    ) {
        if button != 0 {
            return;
        }
        if let Some(hand_index) = controller.hand_card_at(client_x, client_y) {
            let card_id = controller.state().sides[controller.side()]
                .hand
                .get(hand_index)
                .copied();
            if let Some(card_id) = card_id {
                controller.select_card(card_id);
            }
            controller.clear_pointer_preview();
            return;
        }
        controller.play_selected_card_at(client_x, client_y);
    }

    /// `pointerdown` on `#step`.
    pub fn step_pointer_down(&mut self, controller: &mut BattleController, button: u8, now: f64) {
        if self.step.pointer_down(button, false, now) {
            controller.sound_effects.play(AudioEvent::UiClick);
            controller.step_forward();
        }
    }

    /// `pointerdown` on `#step-back`. The button is disabled while there is nothing to step back to.
    pub fn step_back_pointer_down(
        &mut self,
        controller: &mut BattleController,
        button: u8,
        now: f64,
    ) {
        let disabled = controller.hud().step_back_button_disabled;
        if self.step_back.pointer_down(button, disabled, now) {
            controller.sound_effects.play(AudioEvent::UiClick);
            controller.step_backward();
        }
    }

    /// The pointer was released (or lost) anywhere.
    pub fn pointer_up(&mut self) {
        self.step.stop_holding();
        self.step_back.stop_holding();
    }

    /// The repeat timers of the two step buttons, looked at once per frame.
    pub fn tick(&mut self, controller: &mut BattleController, now: f64) {
        if self.step.tick(now, !controller.is_game_over()) {
            controller.step_forward();
        }
        if self.step_back.tick(now, controller.can_step_back()) {
            controller.step_backward();
        }
    }

    /// `#speed` clicked: on to the next speed, and around.
    pub fn speed_click(&mut self, controller: &mut BattleController) {
        controller.sound_effects.play(AudioEvent::UiClick);
        // `Number.parseFloat(speedButton.textContent ?? "1")`
        let current: f64 = self
            .speed_button
            .trim_end_matches('×')
            .parse()
            .unwrap_or(f64::NAN);
        // `indexOf` gives -1 for a speed that is not in the list, and (-1 + 1) % 5 is 0.
        let next_index = SPEEDS
            .iter()
            .position(|speed| *speed == current)
            .map_or(0, |index| (index + 1) % SPEEDS.len());
        let next_speed = SPEEDS[next_index];
        self.speed_button = speed_label(next_speed);
        controller.set_speed(next_speed);
    }

    /// `#sound-effects-volume` moved.
    pub fn sound_effects_volume_input(&mut self, controller: &mut BattleController, volume: f64) {
        controller.sound_effects.unlock();
        controller.sound_effects.set_volume(volume);
        self.sound_effects_volume_value = volume_label(volume);
    }

    /// `#music-volume` moved.
    pub fn music_volume_input(&mut self, controller: &mut BattleController, volume: f64) {
        controller.music.set_volume(volume);
        self.music_volume_value = volume_label(volume);
    }
}
