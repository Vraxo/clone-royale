//! Bevy front end for a battle against the bot.
//!
//! This layer only presents the game core and forwards player intent to it.
//! Gameplay outcomes (damage, targeting, placement validity) are decided in
//! `crate::game`; the systems here never compute them.

mod hud;
mod input;
mod view;

use bevy::prelude::*;
use bevy::window::WindowResolution;

use crate::game::{
    card_def, lane_for_x, snap_to_arena_tile, CardId, CardKind, GameState, PlayError, Side,
    FIELD_HEIGHT, FIELD_WIDTH, SIMULATION_STEP,
};

pub const WINDOW_WIDTH: f32 = FIELD_WIDTH as f32;
/// The field fills the top `FIELD_HEIGHT` pixels; the bottom strip holds the hand.
pub const WINDOW_HEIGHT: f32 = FIELD_HEIGHT as f32 + HAND_PANEL_HEIGHT;
pub const HAND_PANEL_HEIGHT: f32 = 160.0;
/// Camera offset that lines the field up with the window's top area.
pub const CAMERA_Y: f32 = -HAND_PANEL_HEIGHT / 2.0;

const MAX_FRAME_SECONDS: f64 = 0.1;
const SPEEDS: [f64; 5] = [0.5, 1.0, 2.0, 4.0, 8.0];
const DEFAULT_MESSAGE: &str = "Choose a card, then deploy on your side.";

/// Session state for one battle. The core `GameState` is the source of truth.
#[derive(Resource)]
pub struct Battle {
    pub game: GameState,
    pub selected: Option<CardId>,
    pub paused: bool,
    pub speed_index: usize,
    pub accumulator: f64,
    pub message: String,
}

impl Battle {
    pub fn new(seed: u32) -> Self {
        Battle {
            game: GameState::new(seed),
            selected: None,
            paused: false,
            speed_index: 1,
            accumulator: 0.0,
            message: DEFAULT_MESSAGE.to_string(),
        }
    }

    pub fn restart(&mut self, seed: u32) {
        let speed_index = self.speed_index;
        *self = Battle::new(seed);
        self.speed_index = speed_index;
    }

    pub fn speed(&self) -> f64 {
        SPEEDS[self.speed_index]
    }

    pub fn cycle_speed(&mut self) {
        self.speed_index = (self.speed_index + 1) % SPEEDS.len();
    }

    pub fn toggle_pause(&mut self) {
        if !self.game.game_over {
            self.paused = !self.paused;
        }
    }

    pub fn is_live(&self) -> bool {
        !self.paused && !self.game.game_over
    }

    pub fn hand_card(&self, slot: usize) -> Option<CardId> {
        self.game.side(Side::Blue).hand.get(slot).copied()
    }

    /// Fixed-step simulation driven by real frame time, scaled by the speed setting.
    pub fn advance(&mut self, elapsed_seconds: f64) {
        if !self.is_live() {
            return;
        }

        self.accumulator += elapsed_seconds.min(MAX_FRAME_SECONDS) * self.speed();
        while self.accumulator >= SIMULATION_STEP {
            self.accumulator -= SIMULATION_STEP;
            self.game.step_game(SIMULATION_STEP, Some(Side::Red));
            if self.game.game_over {
                break;
            }
        }
    }

    /// Selecting a card toggles it; unaffordable cards are refused.
    pub fn select_card(&mut self, card_id: CardId) {
        if self.paused || self.game.game_over {
            return;
        }

        if self.selected == Some(card_id) {
            self.clear_selection();
            return;
        }

        let card = card_def(card_id);
        if self.game.side(Side::Blue).energy < (card.cost as f64) {
            self.message = format!("You need {} energy to play {}.", card.cost, card.name);
            return;
        }

        self.selected = Some(card_id);
        self.message = match card.kind {
            CardKind::Spell(_) => format!("Click anywhere on the arena to cast {}.", card.name),
            _ => format!("Place {} in your deployment area.", card.name),
        };
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.message = DEFAULT_MESSAGE.to_string();
    }

    /// Attempts to play the selected card at a field point, snapped to the arena grid.
    pub fn deploy_at(&mut self, x: f64, y: f64) {
        if self.paused || self.game.game_over {
            return;
        }

        let (point_x, point_y) = snap_to_arena_tile(x, y);
        let Some(card_id) = self.selected else {
            self.message = "Select a card first.".to_string();
            return;
        };

        let card = card_def(card_id);
        if !self.game.can_place_card(Side::Blue, card_id, point_x, point_y) {
            self.message = match card.kind {
                CardKind::Spell(_) => "That spell target is outside the arena or the card is unavailable.".to_string(),
                _ => "Invalid deployment. Place troops and buildings in an unlocked deployment area.".to_string(),
            };
            return;
        }

        // The lane follows the half of the arena the point lies in.
        let lane = lane_for_x(point_x);
        if let Err(error) = self.game.play_card(
            Side::Blue,
            card_id,
            lane,
            Some(point_x),
            Some(point_y),
            Some((point_x, point_y)),
        ) {
            self.message = match error {
                PlayError::NotInHand => "That card is no longer in your hand.".to_string(),
                PlayError::Unaffordable => format!("You need {} energy to play {}.", card.cost, card.name),
            };
            return;
        }

        self.selected = None;
        self.message = format!("{} deployed.", card.name);
    }
}

/// Seed from the wall clock, so each battle is different.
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

/// Maps field coordinates (origin top-left, blue at the bottom) to world space
/// (origin at the field centre, y up).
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
                title: "Riverhold".to_string(),
                resolution: WindowResolution::new(WINDOW_WIDTH, WINDOW_HEIGHT),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.06, 0.07, 0.09)))
        .insert_resource(Battle::new(seed_from_clock()))
        .init_resource::<view::ColorCache>()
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
                input::field_click,
                battle_tick,
                view::draw_field,
                hud::update_hud,
            )
                .chain(),
        )
        .run();
}
