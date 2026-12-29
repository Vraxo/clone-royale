//! Deterministic game core for Riverhold.
//!
//! Everything here is pure Rust: no rendering, audio, input or engine types.
//! Hosts advance the match with [`GameState::step_game`] at the fixed
//! [`SIMULATION_STEP`] interval.

pub mod bot;
pub mod cards;
pub mod collision;
pub mod combat;
pub mod constants;
pub mod deployment;
pub mod formation;
pub mod movement;
pub mod placement;
pub mod projectiles;
pub mod simulation;
pub mod spells;
pub mod state;
pub mod targeting;
pub mod towers;
pub mod types;

pub use bot::BotDecision;
pub use cards::{card_def, CardDef, CardKind, SpellStats, UnitStats, STARTER_DECK};
pub use constants::*;
pub use formation::formation_offsets;
pub use placement::snap_to_arena_tile;
pub use state::GameState;
pub use types::*;
