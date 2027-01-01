//! Home-menu music and button sounds (`src/audio/menuAudio.ts`).

use crate::platform::audio::{AudioHost, AudioId};

pub struct MenuAudio {
    host: AudioHost,
    music: AudioId,
    button: AudioId,
    transition: AudioId,
    launch: AudioId,
    unlocked: bool,
    wants_music: bool,
    sound_effects_volume: f64,
    music_volume: f64,
}

#[must_use]
pub fn create_menu_audio() -> MenuAudio {
    let mut host = AudioHost::new();
    let music = host.create(Some("/audio/music/home-menu-loop.m4a"));
    host.set_loop(music, true);

    let button = host.create(Some("/audio/sfx/ui/menu-click.ogg"));
    let transition = host.create(Some("/audio/sfx/ui/menu-swipe.ogg"));
    let launch = host.create(Some("/audio/sfx/ui/menu-play.ogg"));

    MenuAudio {
        host,
        music,
        button,
        transition,
        launch,
        unlocked: false,
        wants_music: false,
        sound_effects_volume: 1.0,
        music_volume: 1.0,
    }
}

impl MenuAudio {
    /// The audio elements behind the menu sounds, for the output layer.
    pub fn host_mut(&mut self) -> &mut AudioHost {
        &mut self.host
    }

    fn play_one_shot(&mut self, source: AudioId, level: f64) {
        if !self.unlocked || self.sound_effects_volume <= 0.0 {
            return;
        }
        let audio = self.host.clone_node(source);
        self.host
            .set_volume(audio, (level * self.sound_effects_volume).clamp(0.0, 1.0));
        self.host.play(audio);
    }

    /// Called by the output layer when a one-shot has played to its end.
    pub fn one_shot_ended(&mut self, audio: AudioId) {
        if ![self.music, self.button, self.transition, self.launch].contains(&audio) {
            self.host.release(audio);
        }
    }

    fn synchronize_music(&mut self) {
        self.host.set_volume(self.music, 0.24 * self.music_volume);
        if !self.wants_music || !self.unlocked {
            self.host.pause(self.music);
            return;
        }
        if self.host.paused(self.music) {
            self.host.play(self.music);
        }
    }

    pub fn unlock(&mut self) {
        self.unlocked = true;
        self.synchronize_music();
    }

    pub fn play_button(&mut self) {
        self.play_one_shot(self.button, 0.58);
    }

    pub fn play_transition(&mut self) {
        self.play_one_shot(self.transition, 0.52);
    }

    pub fn play_launch(&mut self) {
        self.play_one_shot(self.launch, 0.72);
    }

    pub fn start_music(&mut self) {
        self.wants_music = true;
        self.synchronize_music();
    }

    pub fn stop_music(&mut self) {
        self.wants_music = false;
        self.host.pause(self.music);
        self.host.set_current_time(self.music, 0.0);
    }

    pub fn set_volumes(&mut self, sound_effects: f64, music_level: f64) {
        self.sound_effects_volume = sound_effects.clamp(0.0, 1.0);
        self.music_volume = music_level.clamp(0.0, 1.0);
        self.synchronize_music();
    }
}
