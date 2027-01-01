//! `HTMLAudioElement`, reduced to what the game uses.
//!
//! The original creates audio elements, sets `src`, `volume`, `playbackRate`,
//! `currentTime` and `loop` on them, and calls `play()`, `pause()` and
//! `load()`. An [`AudioHost`] is a set of such elements. It keeps the property
//! values the game reads back (`paused`, `src`, `duration`) and records every
//! request in order, so that an output layer can carry the requests out and a
//! test can compare them with what the original asked a browser to do.

use std::collections::HashMap;

/// Identifies one element of an [`AudioHost`]. Ids count up from zero and are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AudioId(pub u32);

/// One request made to an audio element.
#[derive(Clone, Debug, PartialEq)]
pub enum AudioCommand {
    /// `new Audio(src)`
    New { id: AudioId, src: Option<String> },
    /// `from.cloneNode(true)`
    Clone { id: AudioId, from: AudioId },
    /// `element.src = value`
    Src { id: AudioId, value: String },
    /// `element.volume = value`
    Volume { id: AudioId, value: f64 },
    /// `element.playbackRate = value`
    PlaybackRate { id: AudioId, value: f64 },
    /// `element.currentTime = value`
    CurrentTime { id: AudioId, value: f64 },
    /// `element.loop = value`
    Loop { id: AudioId, value: bool },
    /// `element.play()`
    Play { id: AudioId },
    /// `element.pause()`
    Pause { id: AudioId },
    /// `element.load()`
    Load { id: AudioId },
}

#[derive(Clone, Debug)]
struct Element {
    src: String,
    volume: f64,
    playback_rate: f64,
    current_time: f64,
    looping: bool,
    paused: bool,
    duration: f64,
}

impl Element {
    fn new(src: &str) -> Element {
        Element {
            src: src.to_string(),
            volume: 1.0,
            playback_rate: 1.0,
            current_time: 0.0,
            looping: false,
            paused: true,
            duration: f64::NAN,
        }
    }
}

#[derive(Debug, Default)]
pub struct AudioHost {
    elements: HashMap<AudioId, Element>,
    next_id: u32,
    commands: Vec<AudioCommand>,
    released: Vec<AudioId>,
}

impl AudioHost {
    #[must_use]
    pub fn new() -> AudioHost {
        AudioHost::default()
    }

    fn insert(&mut self, element: Element) -> AudioId {
        let id = AudioId(self.next_id);
        self.next_id += 1;
        self.elements.insert(id, element);
        id
    }

    fn element(&self, id: AudioId) -> &Element {
        self.elements.get(&id).expect("audio element was released")
    }

    fn element_mut(&mut self, id: AudioId) -> &mut Element {
        self.elements
            .get_mut(&id)
            .expect("audio element was released")
    }

    /// `new Audio(src)`
    pub fn create(&mut self, src: Option<&str>) -> AudioId {
        let id = self.insert(Element::new(src.unwrap_or("")));
        self.commands.push(AudioCommand::New {
            id,
            src: src.map(str::to_string),
        });
        id
    }

    /// `from.cloneNode(true)`: a fresh element with the same source.
    pub fn clone_node(&mut self, from: AudioId) -> AudioId {
        let src = self.element(from).src.clone();
        let id = self.insert(Element::new(&src));
        self.commands.push(AudioCommand::Clone { id, from });
        id
    }

    #[must_use]
    pub fn contains(&self, id: AudioId) -> bool {
        self.elements.contains_key(&id)
    }

    #[must_use]
    pub fn src(&self, id: AudioId) -> &str {
        &self.element(id).src
    }

    pub fn set_src(&mut self, id: AudioId, value: &str) {
        let element = self.element_mut(id);
        element.src = value.to_string();
        element.duration = f64::NAN;
        self.commands.push(AudioCommand::Src {
            id,
            value: value.to_string(),
        });
    }

    #[must_use]
    pub fn volume(&self, id: AudioId) -> f64 {
        self.element(id).volume
    }

    pub fn set_volume(&mut self, id: AudioId, value: f64) {
        self.element_mut(id).volume = value;
        self.commands.push(AudioCommand::Volume { id, value });
    }

    #[must_use]
    pub fn playback_rate(&self, id: AudioId) -> f64 {
        self.element(id).playback_rate
    }

    pub fn set_playback_rate(&mut self, id: AudioId, value: f64) {
        self.element_mut(id).playback_rate = value;
        self.commands.push(AudioCommand::PlaybackRate { id, value });
    }

    #[must_use]
    pub fn current_time(&self, id: AudioId) -> f64 {
        self.element(id).current_time
    }

    pub fn set_current_time(&mut self, id: AudioId, value: f64) {
        self.element_mut(id).current_time = value;
        self.commands.push(AudioCommand::CurrentTime { id, value });
    }

    #[must_use]
    pub fn looping(&self, id: AudioId) -> bool {
        self.element(id).looping
    }

    pub fn set_loop(&mut self, id: AudioId, value: bool) {
        self.element_mut(id).looping = value;
        self.commands.push(AudioCommand::Loop { id, value });
    }

    #[must_use]
    pub fn paused(&self, id: AudioId) -> bool {
        self.element(id).paused
    }

    /// The length of the loaded file in seconds; `NaN` until the output layer reports it.
    #[must_use]
    pub fn duration(&self, id: AudioId) -> f64 {
        self.element(id).duration
    }

    /// `element.play()`
    pub fn play(&mut self, id: AudioId) {
        self.element_mut(id).paused = false;
        self.commands.push(AudioCommand::Play { id });
    }

    /// `element.pause()`
    pub fn pause(&mut self, id: AudioId) {
        self.element_mut(id).paused = true;
        self.commands.push(AudioCommand::Pause { id });
    }

    /// `element.load()`
    pub fn load(&mut self, id: AudioId) {
        self.commands.push(AudioCommand::Load { id });
    }

    /// Reported by the output layer: the file behind `id` is loaded and this long.
    pub fn set_duration(&mut self, id: AudioId, seconds: f64) {
        if let Some(element) = self.elements.get_mut(&id) {
            element.duration = seconds;
        }
    }

    /// Reported by the output layer: `id` played to its end.
    pub fn set_ended(&mut self, id: AudioId) {
        if let Some(element) = self.elements.get_mut(&id) {
            element.paused = true;
        }
    }

    /// Forgets an element nothing refers to any more (a browser's garbage collector does this).
    pub fn release(&mut self, id: AudioId) {
        if self.elements.remove(&id).is_some() {
            self.released.push(id);
        }
    }

    /// The requests made since the last call, oldest first.
    pub fn take_commands(&mut self) -> Vec<AudioCommand> {
        std::mem::take(&mut self.commands)
    }

    /// The elements released since the last call.
    pub fn take_released(&mut self) -> Vec<AudioId> {
        std::mem::take(&mut self.released)
    }
}
