//! Player input. Translates keys, buttons and pointer clicks into `Battle` intents.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::hud::{Control, ControlButton, HandButton};
use super::{seed_from_clock, world_to_field, Battle};
use crate::game::{FIELD_HEIGHT, FIELD_WIDTH};

const HAND_KEYS: [KeyCode; 4] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];

/// Field point under the cursor, or `None` when the pointer is outside the arena.
pub fn pointer_field_point(
    windows: &Query<&Window, With<PrimaryWindow>>,
    cameras: &Query<(&Camera, &GlobalTransform), With<Camera2d>>,
) -> Option<(f64, f64)> {
    let window = windows.single().ok()?;
    let cursor = window.cursor_position()?;
    let (camera, camera_transform) = cameras.single().ok()?;
    let world = camera.viewport_to_world_2d(camera_transform, cursor).ok()?;

    let (x, y) = world_to_field(world);
    if (0.0..=FIELD_WIDTH).contains(&x) && (0.0..=FIELD_HEIGHT).contains(&y) {
        Some((x, y))
    } else {
        None
    }
}

pub fn keyboard(keys: Res<ButtonInput<KeyCode>>, mut battle: ResMut<Battle>) {
    for (slot, key) in HAND_KEYS.iter().enumerate() {
        if keys.just_pressed(*key) {
            if let Some(card) = battle.hand_card(slot) {
                battle.select_card(card);
            }
        }
    }

    if keys.just_pressed(KeyCode::Escape) {
        battle.clear_selection();
    }
    if keys.just_pressed(KeyCode::KeyP) {
        battle.toggle_pause();
    }
    if keys.just_pressed(KeyCode::KeyS) {
        battle.cycle_speed();
    }
    if keys.just_pressed(KeyCode::KeyN) {
        battle.restart(seed_from_clock());
    }
}

pub fn hand_buttons(
    buttons: Query<(&Interaction, &HandButton), Changed<Interaction>>,
    mut battle: ResMut<Battle>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if let Some(card) = battle.hand_card(button.0) {
            battle.select_card(card);
        }
    }
}

pub fn control_buttons(
    buttons: Query<(&Interaction, &ControlButton), Changed<Interaction>>,
    mut battle: ResMut<Battle>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match button.0 {
            Control::Pause => battle.toggle_pause(),
            Control::Speed => battle.cycle_speed(),
            Control::NewBattle => battle.restart(seed_from_clock()),
        }
    }
}

/// Left-click on the arena plays the selected card. Clicks on UI controls are ignored.
pub fn field_click(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    ui: Query<&Interaction, With<Button>>,
    mut battle: ResMut<Battle>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    if ui.iter().any(|interaction| *interaction != Interaction::None) {
        return;
    }
    if let Some((x, y)) = pointer_field_point(&windows, &cameras) {
        battle.deploy_at(x, y);
    }
}
