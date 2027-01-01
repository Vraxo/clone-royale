//! Sound: which sounds the game asks for and how they are played
//! (`src/audio/*.ts`). The modules decide; `platform::audio::AudioHost` records
//! the decisions for the output layer.

pub mod audio_event;
pub mod audio_settings;
pub mod battle_music;
pub mod game_audio;
pub mod menu_audio;
pub mod sound_effects;

pub use audio_event::AudioEvent;
