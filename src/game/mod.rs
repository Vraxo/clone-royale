//! The deterministic battle core: a file-for-file port of the TypeScript
//! `src/game` directory.
//!
//! Nothing here knows about Bevy, windows, audio or the network. Hosts create a
//! match with [`simulation::create_game`], advance it with
//! [`simulation::step_game`], and react to the typed facts it leaves in
//! `GameState::simulation_events` (sound, animation) and `GameState::events`
//! (the battle feed).

pub mod area_damage;
pub mod bot;
pub mod cards;
pub mod collision;
pub mod combat;
pub mod deployment;
pub mod effects;
pub mod formation;
pub mod health;
pub mod history;
pub mod lifetime;
pub mod match_rules;
pub mod math;
pub mod movement;
pub mod placement;
pub mod projectiles;
pub mod replay;
pub mod replay_playback;
pub mod replay_recording;
pub mod scheduled_game_events;
pub mod simulation;
pub mod spells;
pub mod state;
pub mod targeting;
pub mod targets;
pub mod tower_combat;
pub mod types;
pub mod unit_attacks;
pub mod unit_deployment;
pub mod unit_movement_events;
