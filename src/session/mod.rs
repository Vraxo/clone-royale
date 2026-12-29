//! Player-facing battle model: the session the front end drives, plus the
//! HUD text, deck rules, and press-and-hold logic. Pure Rust, no rendering.

pub mod battle;
pub mod deck;
pub mod hold;
pub mod hud;

pub use battle::{BattleSession, HudSnapshot, MAX_FRAME_SECONDS, SPEEDS};
pub use deck::{is_valid_deck, load_saved_deck, save_deck, DeckEditor};
pub use hold::HoldRepeat;
