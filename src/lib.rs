//! Clone Royale: a Rust port of the TypeScript game at
//! <https://github.com/Vraxo/cloneroyale>.
//!
//! The crate follows the original's layout file for file: `src/game/health.ts`
//! is `game::health`, `src/audio/gameAudio.ts` is `audio::game_audio`, and so
//! on. Functions, constants and types keep their names (in Rust's naming
//! style). `platform` is the one module without a counterpart: it stands in
//! for the browser facilities the original uses.

pub mod app;
pub mod audio;
pub mod battle;
pub mod cards;
pub mod format_clock;
pub mod game;
#[cfg(feature = "app")]
pub mod game_main;
#[cfg(feature = "app")]
pub mod host;
pub mod multiplayer;
pub mod platform;
pub mod replays;
