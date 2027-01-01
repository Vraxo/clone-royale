//! Sound output: carries out what the game asked its audio elements to do.
//!
//! The ported audio modules talk to `platform::audio::AudioHost`, a model of
//! the browser's `HTMLAudioElement`s that records every request. This module
//! is the other half: each frame it takes the recorded requests and turns them
//! into Bevy audio players, and tells the game what a browser would tell it
//! back (how long a loaded track is, that a sound has played to its end).
//!
//! Two things differ from a browser and cannot be helped here:
//! - Bevy's decoder reads Ogg Vorbis but neither Opus nor AAC, so
//!   `battle.opus` and `home-menu-loop.m4a` are stored re-encoded as Vorbis
//!   (see [`asset_path`]).
//! - A playback rate other than 1 also changes the pitch. A browser keeps the
//!   pitch.

use std::collections::HashMap;

use bevy::audio::{AddAudioSource, AudioSinkPlayback, Decodable, PlaybackMode, Source, Volume};
use bevy::prelude::*;

use crate::game_main::Game;
use crate::platform::audio::{AudioCommand, AudioHost, AudioId};

/// The three sets of audio elements the game keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Channel {
    /// `battle.soundEffects`
    SoundEffects,
    /// `battle.music`
    BattleMusic,
    /// `menuAudio`
    MenuAudio,
}

const CHANNELS: [Channel; 3] = [
    Channel::SoundEffects,
    Channel::BattleMusic,
    Channel::MenuAudio,
];

fn host(game: &mut Game, channel: Channel) -> &mut AudioHost {
    match channel {
        Channel::SoundEffects => game.battle.sound_effects.host_mut(),
        Channel::BattleMusic => game.battle.music.host_mut(),
        Channel::MenuAudio => game.menu_audio.host_mut(),
    }
}

/// Where the file behind one of the original's URLs is under `assets/`.
#[must_use]
pub fn asset_path(src: &str) -> String {
    match src {
        "/battle.opus" => "audio/music/battle.ogg".to_string(),
        "/audio/music/home-menu-loop.m4a" => "audio/music/home-menu-loop.ogg".to_string(),
        other => other.trim_start_matches('/').to_string(),
    }
}

/// The length in seconds of an Ogg Vorbis file: the sample position of its
/// last page divided by its sample rate. This is the `duration` a browser
/// reports once a track's metadata is loaded.
#[must_use]
pub fn ogg_vorbis_duration(bytes: &[u8]) -> Option<f64> {
    let header = bytes
        .windows(7)
        .position(|window| window == b"\x01vorbis")?;
    let rate = bytes.get(header + 12..header + 16)?;
    let sample_rate = u32::from_le_bytes([rate[0], rate[1], rate[2], rate[3]]);
    if sample_rate == 0 {
        return None;
    }
    let last_page = bytes.windows(4).rposition(|window| window == b"OggS")?;
    let position = bytes.get(last_page + 6..last_page + 14)?;
    let samples = u64::from_le_bytes(position.try_into().ok()?);
    Some(samples as f64 / f64::from(sample_rate))
}

type FileDecoder = <AudioSource as Decodable>::Decoder;
type FileSample = <AudioSource as Decodable>::DecoderItem;

/// A sound file played from a given position, once or around and around:
/// what an audio element with `currentTime` and `loop` set plays.
#[derive(Asset, TypePath, Clone)]
pub struct Track {
    source: AudioSource,
    start_seconds: f64,
    looping: bool,
}

/// Decodes a [`Track`].
pub struct TrackDecoder {
    source: AudioSource,
    inner: Option<FileDecoder>,
    /// Samples still to be thrown away before the start position is reached.
    skip: u64,
    looping: bool,
    /// Whether the current pass over the file has produced any sample.
    produced: bool,
    channels: u16,
    sample_rate: u32,
}

impl Iterator for TrackDecoder {
    type Item = FileSample;

    fn next(&mut self) -> Option<FileSample> {
        loop {
            let inner = self.inner.as_mut()?;
            while self.skip > 0 {
                self.skip -= 1;
                if inner.next().is_none() {
                    self.skip = 0;
                }
            }
            if let Some(sample) = inner.next() {
                self.produced = true;
                return Some(sample);
            }
            if !self.looping || !self.produced {
                self.inner = None;
                return None;
            }
            // Around again, from the very beginning.
            self.inner = Some(self.source.decoder());
            self.produced = false;
        }
    }
}

impl Source for TrackDecoder {
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.as_ref().and_then(Source::current_frame_len)
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

impl Decodable for Track {
    type DecoderItem = FileSample;
    type Decoder = TrackDecoder;

    fn decoder(&self) -> TrackDecoder {
        let inner = self.source.decoder();
        let (channels, sample_rate) = (inner.channels(), inner.sample_rate());
        let frames = (self.start_seconds.max(0.0) * f64::from(sample_rate)) as u64;
        TrackDecoder {
            source: self.source.clone(),
            inner: Some(inner),
            skip: frames * u64::from(channels),
            looping: self.looping,
            produced: false,
            channels,
            sample_rate,
        }
    }
}

/// What is known about one audio element.
#[derive(Debug, Default)]
struct Element {
    src: String,
    file: Option<Handle<AudioSource>>,
    volume: f64,
    playback_rate: f64,
    looping: bool,
    /// `currentTime` as last set: where the next player starts.
    start_seconds: f64,
    /// `play()` was called and neither `pause()` nor the end of the sound followed.
    playing: bool,
    /// The Bevy entity that plays the element, while there is one.
    player: Option<Entity>,
    /// The game has been told how long the loaded file is.
    duration_reported: bool,
}

impl Element {
    fn new(src: &str) -> Element {
        Element {
            src: src.to_string(),
            volume: 1.0,
            playback_rate: 1.0,
            ..Element::default()
        }
    }
}

/// Marks the entity that plays an audio element.
#[derive(Component)]
pub struct ElementPlayer;

/// Every audio element of the game and the Bevy player behind it.
#[derive(Resource, Default)]
pub struct AudioOutput {
    elements: HashMap<(Channel, AudioId), Element>,
}

fn stop(element: &mut Element, commands: &mut Commands) {
    if let Some(entity) = element.player.take() {
        commands.entity(entity).despawn();
    }
}

fn apply(
    elements: &mut HashMap<(Channel, AudioId), Element>,
    channel: Channel,
    command: AudioCommand,
    sinks: &mut Query<&mut AudioSink>,
    commands: &mut Commands,
) {
    let key = |id: AudioId| (channel, id);
    match command {
        AudioCommand::New { id, src } => {
            elements.insert(key(id), Element::new(src.as_deref().unwrap_or("")));
        }
        AudioCommand::Clone { id, from } => {
            // `cloneNode` copies the element's attributes (its source), not its state.
            let (src, file) = elements
                .get(&key(from))
                .map(|original| (original.src.clone(), original.file.clone()))
                .unwrap_or_default();
            let mut element = Element::new(&src);
            element.file = file;
            elements.insert(key(id), element);
        }
        AudioCommand::Src { id, value } => {
            if let Some(element) = elements.get_mut(&key(id)) {
                stop(element, commands);
                element.src = value;
                element.file = None;
                element.start_seconds = 0.0;
                element.duration_reported = false;
            }
        }
        AudioCommand::Volume { id, value } => {
            if let Some(element) = elements.get_mut(&key(id)) {
                element.volume = value;
                if let Some(mut sink) = element.player.and_then(|entity| sinks.get_mut(entity).ok())
                {
                    sink.set_volume(Volume::Linear(value as f32));
                }
            }
        }
        AudioCommand::PlaybackRate { id, value } => {
            if let Some(element) = elements.get_mut(&key(id)) {
                element.playback_rate = value;
                if let Some(sink) = element.player.and_then(|entity| sinks.get(entity).ok()) {
                    sink.set_speed(value as f32);
                }
            }
        }
        AudioCommand::CurrentTime { id, value } => {
            if let Some(element) = elements.get_mut(&key(id)) {
                // The decoder cannot jump, so a new position means a new player.
                stop(element, commands);
                element.start_seconds = value;
            }
        }
        AudioCommand::Loop { id, value } => {
            if let Some(element) = elements.get_mut(&key(id)) {
                if element.looping != value {
                    element.looping = value;
                    stop(element, commands);
                }
            }
        }
        AudioCommand::Play { id } => {
            if let Some(element) = elements.get_mut(&key(id)) {
                element.playing = true;
            }
        }
        AudioCommand::Pause { id } => {
            if let Some(element) = elements.get_mut(&key(id)) {
                element.playing = false;
                if let Some(sink) = element.player.and_then(|entity| sinks.get(entity).ok()) {
                    sink.pause();
                }
            }
        }
        AudioCommand::Load { id } => {
            if let Some(element) = elements.get_mut(&key(id)) {
                stop(element, commands);
                element.start_seconds = 0.0;
                element.duration_reported = false;
            }
        }
    }
}

/// Once per frame: carry out the game's audio requests and report back.
pub fn drive_audio(
    mut game: ResMut<Game>,
    mut output: ResMut<AudioOutput>,
    asset_server: Res<AssetServer>,
    files: Res<Assets<AudioSource>>,
    mut tracks: ResMut<Assets<Track>>,
    mut sinks: Query<&mut AudioSink>,
    mut commands: Commands,
) {
    let game = &mut *game;
    let elements = &mut output.elements;

    for channel in CHANNELS {
        for command in host(game, channel).take_commands() {
            apply(elements, channel, command, &mut sinks, &mut commands);
        }
        for id in host(game, channel).take_released() {
            if let Some(mut element) = elements.remove(&(channel, id)) {
                stop(&mut element, &mut commands);
            }
        }
    }

    let mut ended = Vec::new();
    for (&(channel, id), element) in elements.iter_mut() {
        if element.src.is_empty() {
            continue;
        }
        let file = element
            .file
            .get_or_insert_with(|| asset_server.load(asset_path(&element.src)))
            .clone();
        let Some(source) = files.get(&file) else {
            continue;
        };

        if !element.duration_reported {
            element.duration_reported = true;
            let duration = ogg_vorbis_duration(&source.bytes).unwrap_or(f64::NAN);
            if channel == Channel::BattleMusic && id == game.battle.music.track() {
                // The `loadedmetadata` listener of the battle music.
                game.battle.music.loaded_metadata(duration);
            } else {
                host(game, channel).set_duration(id, duration);
            }
        }

        match element.player {
            None if element.playing => {
                let track = tracks.add(Track {
                    source: source.clone(),
                    start_seconds: element.start_seconds,
                    looping: element.looping,
                });
                let player = commands
                    .spawn((
                        AudioPlayer::<Track>(track),
                        PlaybackSettings {
                            mode: PlaybackMode::Once,
                            volume: Volume::Linear(element.volume as f32),
                            speed: element.playback_rate as f32,
                            ..PlaybackSettings::ONCE
                        },
                        ElementPlayer,
                    ))
                    .id();
                element.player = Some(player);
            }
            Some(entity) => {
                // No sink yet means the player has not started (or there is no sound device).
                if let Ok(sink) = sinks.get(entity) {
                    if sink.empty() {
                        ended.push((channel, id));
                    } else if element.playing && sink.is_paused() {
                        sink.play();
                    }
                }
            }
            None => {}
        }
    }

    // The `ended` listeners.
    for (channel, id) in ended {
        if let Some(element) = elements.get_mut(&(channel, id)) {
            stop(element, &mut commands);
            element.playing = false;
            element.start_seconds = 0.0;
        }
        match channel {
            Channel::SoundEffects => game.battle.sound_effects.voice_ended(id),
            Channel::BattleMusic => game.battle.music.host_mut().set_ended(id),
            Channel::MenuAudio => {
                game.menu_audio.host_mut().set_ended(id);
                game.menu_audio.one_shot_ended(id);
            }
        }
    }
}

/// Adds sound output to the application.
pub struct AudioOutputPlugin;

impl Plugin for AudioOutputPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Track>()
            .init_resource::<AudioOutput>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_the_original_urls_to_asset_files() {
        assert_eq!(asset_path("/battle.opus"), "audio/music/battle.ogg");
        assert_eq!(
            asset_path("/audio/music/home-menu-loop.m4a"),
            "audio/music/home-menu-loop.ogg"
        );
        assert_eq!(
            asset_path("/audio/sfx/ui/menu-click.ogg"),
            "audio/sfx/ui/menu-click.ogg"
        );
    }

    #[test]
    fn reads_the_length_of_the_battle_tracks() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/audio/music/");
        for (file, seconds) in [
            ("battle-30sec-loop.ogg", 20.0),
            ("battle-60sec-loop.ogg", 30.0),
            ("battle.ogg", 92.0),
        ] {
            let bytes = std::fs::read(format!("{root}{file}")).expect("the track exists");
            let duration = ogg_vorbis_duration(&bytes).expect("an Ogg Vorbis file");
            assert!((duration - seconds).abs() < 0.1, "{file}: {duration}");
        }
    }
}
