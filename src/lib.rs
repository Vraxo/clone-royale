//! CloneRoyale: a real-time card battler, ported from the TypeScript/three.js
//! original (github.com/vraxo/cloneroyale).
//!
//! - `game`: the deterministic battle core, with no engine dependency.
//! - `session`: the player-facing battle model (HUD text, controls, deck rules).
//!   It is pure Rust, so it builds and tests without a window.
//! - `battle` (feature `app`): the Bevy front end.

pub mod game;
pub mod session;

#[cfg(feature = "app")]
pub mod audio;
#[cfg(feature = "app")]
pub mod battle;
