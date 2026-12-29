//! Riverhold: a real-time card battler with a deterministic core.
//!
//! * [`game`] is the deterministic rules core. It has no rendering, input or
//!   engine dependencies, so it can be tested and hosted anywhere.
//! * `battle` (behind the default `app` feature) is the Bevy front end that
//!   presents the core and turns player input into card plays.

pub mod game;

#[cfg(feature = "app")]
pub mod battle;
