//! The two volume settings and where they are kept (`src/audio/audioSettings.ts`).

use serde::Serialize;
use serde_json::Value;

use crate::platform::storage::Storage;

/// The storage key, unchanged from the original.
pub const STORAGE_KEY: &str = "cloneroyale.settings";

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSettings {
    pub sound_effects_volume: f64,
    pub music_volume: f64,
}

/// A stored value counts only when it is a finite number; it is then limited to `0..=1`.
#[must_use]
pub fn clamp_volume(value: Option<&Value>, fallback: f64) -> f64 {
    match value.and_then(Value::as_f64) {
        Some(number) if number.is_finite() => number.clamp(0.0, 1.0),
        _ => fallback,
    }
}

#[must_use]
pub fn load_audio_settings(storage: &dyn Storage) -> AudioSettings {
    let stored = storage
        .get_item(STORAGE_KEY)
        .unwrap_or_else(|| "null".to_string());
    match serde_json::from_str::<Value>(&stored) {
        Ok(stored) => AudioSettings {
            sound_effects_volume: clamp_volume(stored.get("soundEffectsVolume"), 1.0),
            music_volume: clamp_volume(stored.get("musicVolume"), 1.0),
        },
        Err(_) => AudioSettings {
            sound_effects_volume: 1.0,
            music_volume: 1.0,
        },
    }
}

pub fn save_audio_settings(storage: &mut dyn Storage, settings: AudioSettings) {
    if let Ok(text) = serde_json::to_string(&settings) {
        storage.set_item(STORAGE_KEY, &text);
    }
}

/// `render` inside `initializeAudioSettings`: hands the two volumes to
/// everything that plays sound. The sliders and their labels are drawn by the
/// host from `settings` and [`volume_label`].
pub fn render_audio_settings(
    settings: AudioSettings,
    battle: &mut crate::app::battle_controller::BattleController,
    menu_audio: &mut super::menu_audio::MenuAudio,
) {
    battle
        .sound_effects
        .set_volume(settings.sound_effects_volume);
    battle.music.set_volume(settings.music_volume);
    menu_audio.set_volumes(settings.sound_effects_volume, settings.music_volume);
}

/// A slider of the game menu was moved to `value` (the `input` listeners of
/// `initializeAudioSettings`): the new volume is applied and stored.
pub fn volume_input(
    settings: &mut AudioSettings,
    sound_effects: bool,
    value: f64,
    battle: &mut crate::app::battle_controller::BattleController,
    menu_audio: &mut super::menu_audio::MenuAudio,
) {
    let value = clamp_volume(Some(&Value::from(value)), 1.0);
    if sound_effects {
        settings.sound_effects_volume = value;
    } else {
        settings.music_volume = value;
    }
    render_audio_settings(*settings, battle, menu_audio);
    save_audio_settings(battle.storage_mut(), *settings);
}

/// The label next to a volume slider: `Math.round(value * 100) + "%"`.
#[must_use]
pub fn volume_label(value: f64) -> String {
    format!("{}%", crate::game::math::round(value * 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::storage::MemoryStorage;

    #[test]
    fn stored_volumes_are_clamped_and_bad_values_fall_back() {
        let mut storage = MemoryStorage::new();
        assert_eq!(
            load_audio_settings(&storage),
            AudioSettings {
                sound_effects_volume: 1.0,
                music_volume: 1.0
            }
        );

        storage.set_item(
            STORAGE_KEY,
            r#"{"soundEffectsVolume":1.7,"musicVolume":-3}"#,
        );
        assert_eq!(
            load_audio_settings(&storage),
            AudioSettings {
                sound_effects_volume: 1.0,
                music_volume: 0.0
            }
        );

        storage.set_item(
            STORAGE_KEY,
            r#"{"soundEffectsVolume":"loud","musicVolume":0.25}"#,
        );
        assert_eq!(
            load_audio_settings(&storage),
            AudioSettings {
                sound_effects_volume: 1.0,
                music_volume: 0.25
            }
        );

        storage.set_item(STORAGE_KEY, "not json");
        assert_eq!(
            load_audio_settings(&storage),
            AudioSettings {
                sound_effects_volume: 1.0,
                music_volume: 1.0
            }
        );
    }

    #[test]
    fn settings_survive_a_save_and_load() {
        let mut storage = MemoryStorage::new();
        let settings = AudioSettings {
            sound_effects_volume: 0.4,
            music_volume: 0.85,
        };
        save_audio_settings(&mut storage, settings);
        assert_eq!(
            storage.get_item(STORAGE_KEY).as_deref(),
            Some(r#"{"soundEffectsVolume":0.4,"musicVolume":0.85}"#)
        );
        assert_eq!(load_audio_settings(&storage), settings);
        assert_eq!(volume_label(0.4), "40%");
        assert_eq!(volume_label(0.855), "86%");
    }
}
