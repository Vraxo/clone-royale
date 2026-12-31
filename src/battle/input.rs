use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::hud::{Control, ControlButton, HandButton};
use super::{seed_from_clock, world_to_field, Battle};
use crate::audio::UiSound;
use crate::game::{FIELD_HEIGHT, FIELD_WIDTH};
use crate::session::HoldRepeat;

const HAND_KEYS: [KeyCode; 4] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];

/// Hold-to-repeat state for the step buttons (`holdControl.ts`).
#[derive(Resource, Default)]
pub struct StepHolds {
    step: HoldRepeat,
    back: HoldRepeat,
}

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
    mut ui: EventWriter<UiSound>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        ui.write(UiSound::Click);
        if let Some(card) = battle.hand_card(button.0) {
            battle.select_card(card);
        }
    }
}

pub fn control_buttons(
    buttons: Query<(&Interaction, &ControlButton), Changed<Interaction>>,
    mut battle: ResMut<Battle>,
    mut ui: EventWriter<UiSound>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if !matches!(button.0, Control::Step | Control::StepBack) {
            ui.write(UiSound::Click);
        }
        match button.0 {
            Control::Pause => battle.toggle_pause(),
            Control::Speed => battle.cycle_speed(),
            Control::NewBattle => battle.restart(seed_from_clock()),
            Control::WatchReplay => {
                if let Some(replay) = battle.session.last_replay().cloned() {
                    battle.session.start_replay(replay);
                }
            }
            Control::ExitReplay => battle.session.exit_replay(),
            Control::ReplayPlayPause => battle.toggle_pause(),
            // Step buttons repeat while held; `step_buttons` handles them.
            Control::Step | Control::StepBack => {}
        }
    }
}

/// Advances one hold-repeat timer. Returns how many actions are due this frame.
fn advance_hold(hold: &mut HoldRepeat, down: bool, dt: f64) -> u32 {
    if !down {
        hold.release();
        return 0;
    }
    if !hold.is_held() {
        // The first action fires on press; repeats start after the delay.
        hold.press();
        return 1;
    }
    hold.tick(dt)
}

pub fn step_buttons(
    time: Res<Time>,
    buttons: Query<(&Interaction, &ControlButton)>,
    mut holds: ResMut<StepHolds>,
    mut battle: ResMut<Battle>,
    mut ui: EventWriter<UiSound>,
) {
    let dt = f64::from(time.delta_secs());
    let mut step_down = false;
    let mut back_down = false;
    for (interaction, button) in &buttons {
        let down = *interaction == Interaction::Pressed;
        match button.0 {
            Control::Step => step_down = down,
            Control::StepBack => back_down = down,
            _ => {}
        }
    }

    if step_down && !holds.step.is_held() || back_down && !holds.back.is_held() {
        ui.write(UiSound::Click);
    }
    for _ in 0..advance_hold(&mut holds.step, step_down, dt) {
        battle.session.step_forward();
    }
    for _ in 0..advance_hold(&mut holds.back, back_down, dt) {
        battle.session.step_back();
    }
}

pub fn field_click(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    buttons: Query<&Interaction, With<Button>>,
    mut battle: ResMut<Battle>,
    mut ui: EventWriter<UiSound>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    if buttons.iter().any(|interaction| *interaction != Interaction::None) {
        return;
    }
    if let Some((x, y)) = pointer_field_point(&windows, &cameras) {
        let deployed = battle.deploy_at(x, y);
        if !deployed && battle.is_live() {
            ui.write(UiSound::Invalid);
        }
    }
}
