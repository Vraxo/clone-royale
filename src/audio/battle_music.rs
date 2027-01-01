//! Battle music (`src/audio/battleMusic.ts`): which track plays at which point
//! of the match, where in the track playback stands, and the overtime sting.

use crate::game::types::MatchPhase;
use crate::platform::audio::{AudioHost, AudioId};

struct MusicSegment {
    id: &'static str,
    source: &'static str,
    start_time: f64,
}

const REGULATION_SEGMENTS: [MusicSegment; 3] = [
    MusicSegment {
        id: "opening",
        source: "/battle.opus",
        start_time: 0.0,
    },
    MusicSegment {
        id: "final-minute",
        source: "/audio/music/battle-60sec-loop.ogg",
        start_time: 120.0,
    },
    MusicSegment {
        id: "final-thirty-seconds",
        source: "/audio/music/battle-30sec-loop.ogg",
        start_time: 150.0,
    },
];

const OVERTIME_SEGMENT: MusicSegment = MusicSegment {
    id: "overtime",
    source: "/audio/music/battle-60sec-loop.ogg",
    start_time: 180.0,
};

const BASE_VOLUME: f64 = 0.35;

pub struct BattleMusic {
    host: AudioHost,
    audio: AudioId,
    overtime_start: AudioId,
    volume: f64,
    enabled: bool,
    paused: bool,
    speed: f64,
    play_blocked: bool,
    pending_position: Option<f64>,
    current_segment_id: Option<&'static str>,
    current_phase: MatchPhase,
}

#[must_use]
pub fn create_battle_music() -> BattleMusic {
    let mut host = AudioHost::new();
    let audio = host.create(None);
    host.set_loop(audio, true);
    let overtime_start = host.create(Some("/audio/music/battle-overtime-start.ogg"));

    BattleMusic {
        host,
        audio,
        overtime_start,
        volume: 1.0,
        enabled: true,
        paused: false,
        speed: 1.0,
        play_blocked: false,
        pending_position: None,
        current_segment_id: None,
        current_phase: MatchPhase::Regulation,
    }
}

fn segment_for(game_time: f64, phase: MatchPhase) -> Option<&'static MusicSegment> {
    if phase == MatchPhase::Finished {
        return None;
    }
    if phase == MatchPhase::Overtime || phase == MatchPhase::Tiebreaker {
        return Some(&OVERTIME_SEGMENT);
    }

    let mut segment = &REGULATION_SEGMENTS[0];
    for candidate in &REGULATION_SEGMENTS {
        if game_time >= candidate.start_time {
            segment = candidate;
        }
    }

    Some(segment)
}

impl BattleMusic {
    /// The audio elements behind the music, for the output layer.
    pub fn host_mut(&mut self) -> &mut AudioHost {
        &mut self.host
    }

    /// The looping track element.
    #[must_use]
    pub fn track(&self) -> AudioId {
        self.audio
    }

    fn set_position(&mut self, game_time: f64, segment: &MusicSegment) {
        let elapsed = (game_time - segment.start_time).max(0.0);
        let duration = self.host.duration(self.audio);
        if duration.is_finite() && duration > 0.0 {
            self.host.set_current_time(self.audio, elapsed % duration);
            self.pending_position = None;
            return;
        }

        self.pending_position = Some(elapsed);
    }

    /// Called by the output layer once the length of the loaded track is known
    /// (the `loadedmetadata` listener).
    pub fn loaded_metadata(&mut self, duration: f64) {
        self.host.set_duration(self.audio, duration);
        let Some(pending_position) = self.pending_position else {
            return;
        };
        if !duration.is_finite() || duration <= 0.0 {
            return;
        }

        self.host
            .set_current_time(self.audio, pending_position % duration);
        self.pending_position = None;
    }

    fn synchronize_playback(&mut self) {
        self.host.set_playback_rate(self.audio, self.speed);
        self.host.set_playback_rate(self.overtime_start, self.speed);
        self.host.set_volume(self.audio, BASE_VOLUME * self.volume);
        self.host
            .set_volume(self.overtime_start, BASE_VOLUME * self.volume);

        if !self.enabled || self.paused || self.host.src(self.audio).is_empty() {
            self.host.pause(self.audio);
            return;
        }

        if self.host.paused(self.audio) && !self.play_blocked {
            self.host.play(self.audio);
        }
    }

    fn synchronize_track(&mut self, game_time: f64, phase: MatchPhase, play_transition: bool) {
        let previous_phase = self.current_phase;
        let entered_overtime = play_transition
            && phase == MatchPhase::Overtime
            && previous_phase != MatchPhase::Overtime
            && previous_phase != MatchPhase::Tiebreaker;
        self.current_phase = phase;

        let Some(segment) = segment_for(game_time, phase) else {
            self.stop();
            return;
        };

        if Some(segment.id) != self.current_segment_id {
            self.current_segment_id = Some(segment.id);
            self.pending_position = None;
            self.host.pause(self.audio);
            self.host.set_src(self.audio, segment.source);
            self.host.load(self.audio);
            self.set_position(game_time, segment);
            self.play_blocked = false;
        }

        if entered_overtime {
            self.host.set_current_time(self.overtime_start, 0.0);
            if self.enabled && !self.paused {
                self.host.play(self.overtime_start);
            }
        }

        self.synchronize_playback();
    }

    pub fn stop(&mut self) {
        self.host.pause(self.audio);
        self.host.set_current_time(self.audio, 0.0);
        self.host.pause(self.overtime_start);
        self.host.set_current_time(self.overtime_start, 0.0);
        self.current_segment_id = None;
        self.pending_position = None;
    }

    pub fn start(&mut self, game_time: f64, phase: MatchPhase) {
        self.paused = false;
        self.play_blocked = false;
        self.current_segment_id = None;
        self.current_phase = phase;
        self.synchronize_track(game_time, phase, false);
    }

    pub fn update(&mut self, game_time: f64, phase: MatchPhase) {
        self.synchronize_track(game_time, phase, true);
    }

    pub fn set_volume(&mut self, value: f64) {
        self.volume = value.clamp(0.0, 1.0);
        self.synchronize_playback();
    }

    pub fn set_enabled(&mut self, value: bool) {
        self.enabled = value;
        if self.enabled {
            self.play_blocked = false;
        }
        self.synchronize_playback();
    }

    pub fn set_paused(&mut self, value: bool) {
        self.paused = value;
        if !self.paused {
            self.play_blocked = false;
        }
        if self.paused {
            self.host.pause(self.overtime_start);
        }
        self.synchronize_playback();
    }

    pub fn set_speed(&mut self, value: f64) {
        self.speed = value.clamp(0.25, 8.0);
        self.play_blocked = false;
        self.synchronize_playback();
    }

    pub fn seek(&mut self, game_time: f64, phase: MatchPhase) {
        self.synchronize_track(game_time, phase, false);
        if let Some(segment) = segment_for(game_time, phase) {
            self.set_position(game_time, segment);
        }
        self.host.pause(self.overtime_start);
        self.host.set_current_time(self.overtime_start, 0.0);
        self.synchronize_playback();
    }
}
