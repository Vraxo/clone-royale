//! Bevy front end for a battle against the bot.
//!
//! This layer only presents the battle session and forwards player intent to
//! it. Gameplay outcomes (damage, targeting, placement validity) are decided in
//! `crate::game`, and the session in `crate::session` owns match flow. The
//! systems here never compute them.

mod hud;
mod input;
mod view;

use bevy::prelude::*;
use bevy::window::WindowResolution;

use crate::game::{CardId, GameState, Side, FIELD_HEIGHT, FIELD_WIDTH};
use crate::session::{load_saved_deck, BattleSession};

pub const WINDOW_WIDTH: f32 = FIELD_WIDTH as f32;
pub const WINDOW_HEIGHT: f32 = FIELD_HEIGHT as f32 + HAND_PANEL_HEIGHT;
pub const HAND_PANEL_HEIGHT: f32 = 160.0;
pub const CAMERA_Y: f32 = -HAND_PANEL_HEIGHT / 2.0;

/// The Bevy resource. It wraps the session so the input and draw systems use
/// the same entry points as the rest of the front end.
#[derive(Resource)]
pub struct Battle {
    pub session: BattleSession,
}

impl Battle {
    pub fn new(seed: u32) -> Self {
        Battle {
            session: BattleSession::new(seed, load_saved_deck()),
        }
    }

    pub fn restart(&mut self, seed: u32) {
        self.session.restart(seed);
    }

    pub fn game(&self) -> &GameState {
        self.session.game()
    }

    /// True while the battle accepts input and advances on its own.
    pub fn is_live(&self) -> bool {
        !self.session.is_paused() && !self.session.game().game_over
    }

    pub fn hand_card(&self, slot: usize) -> Option<CardId> {
        self.session.game().side(Side::Blue).hand.get(slot).copied()
    }

    pub fn advance(&mut self, elapsed_seconds: f64) {
        self.session.update(elapsed_seconds);
    }

    pub fn select_card(&mut self, card_id: CardId) {
        self.session.select_card(card_id);
    }

    pub fn clear_selection(&mut self) {
        self.session.clear_selection();
    }

    /// Returns whether a card was deployed.
    pub fn deploy_at(&mut self, x: f64, y: f64) -> bool {
        self.session.play_selected_at(x, y)
    }

    pub fn toggle_pause(&mut self) {
        self.session.toggle_pause();
    }

    pub fn cycle_speed(&mut self) {
        self.session.cycle_speed();
    }
}

pub fn seed_from_clock() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u32)
        .unwrap_or(20_261_116)
        .max(1)
}

fn battle_tick(time: Res<Time>, mut battle: ResMut<Battle>) {
    battle.advance(f64::from(time.delta_secs()));
}

fn setup_camera(mut commands: Commands) {
    commands.spawn((Camera2d, Transform::from_xyz(0.0, CAMERA_Y, 0.0)));
}

pub fn field_to_world(x: f64, y: f64) -> Vec2 {
    Vec2::new(
        (x - FIELD_WIDTH / 2.0) as f32,
        (FIELD_HEIGHT / 2.0 - y) as f32,
    )
}

pub fn world_to_field(point: Vec2) -> (f64, f64) {
    (
        f64::from(point.x) + FIELD_WIDTH / 2.0,
        FIELD_HEIGHT / 2.0 - f64::from(point.y),
    )
}

pub fn run() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Clone Royale — Player vs AI".to_string(),
                resolution: WindowResolution::new(WINDOW_WIDTH, WINDOW_HEIGHT),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.06, 0.07, 0.09)))
        .insert_resource(Battle::new(seed_from_clock()))
        .init_resource::<view::ColorCache>()
        .init_resource::<input::StepHolds>()
        .init_resource::<crate::audio::SoundEffects>()
        .add_event::<crate::audio::UiSound>()
        .add_systems(
            Startup,
            (setup_camera, view::setup_shapes, hud::spawn_hud),
        )
        .add_systems(
            Update,
            (
                input::keyboard,
                input::hand_buttons,
                input::control_buttons,
                input::step_buttons,
                input::field_click,
                battle_tick,
                crate::audio::play_battle_sounds,
                crate::audio::play_ui_sounds,
                view::draw_field,
                hud::update_gates,
                hud::update_hud,
            )
                .chain(),
        )
        .run();
}
