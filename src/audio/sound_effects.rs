//! Plays one-shot sounds (`src/audio/soundEffects.ts`).
//!
//! Each sound has one or more sample files and a volume. Playing a sound picks
//! a sample (never the same one twice in a row), varies the pitch slightly,
//! limits how many copies sound at once and drops repeats that come too fast.

use std::collections::HashMap;

use super::audio_event::AudioEvent;
use crate::platform::audio::{AudioHost, AudioId};
use crate::platform::clock::{Clock, SystemClock};
use crate::platform::random::{Random, SystemRandom};

/// One row per sound, in the order of the original `SOUND_SOURCES` table (voices are
/// created and updated in this order): the event, its sample files and its volume
/// (`SOUND_VOLUMES`).
pub const SOUND_TABLE: [(AudioEvent, &[&str], f64); 71] = [
    (
        AudioEvent::KnightDeploy,
        &["/audio/sfx/knight/knight-deployment.ogg"],
        0.78,
    ),
    (
        AudioEvent::KnightAttack,
        &[
            "/audio/sfx/knight/knight-attack-01.ogg",
            "/audio/sfx/knight/knight-attack-02.ogg",
            "/audio/sfx/knight/knight-attack-03.ogg",
            "/audio/sfx/knight/knight-attack-04.ogg",
            "/audio/sfx/knight/knight-attack-05.ogg",
        ],
        0.64,
    ),
    (
        AudioEvent::KnightHit,
        &["/audio/sfx/knight/knight-hit.ogg"],
        0.62,
    ),
    (
        AudioEvent::KnightDeath,
        &["/audio/sfx/knight/knight-death.ogg"],
        0.72,
    ),
    (
        AudioEvent::KnightStep,
        &[
            "/audio/sfx/knight/knight-footstep-01.ogg",
            "/audio/sfx/knight/knight-footstep-02.ogg",
            "/audio/sfx/knight/knight-footstep-03.ogg",
            "/audio/sfx/knight/knight-footstep-04.ogg",
        ],
        0.28,
    ),
    (
        AudioEvent::ValkyrieDeploy,
        &["/audio/sfx/valkyrie/valkyrie-deploy.ogg"],
        0.72,
    ),
    (
        AudioEvent::ValkyrieAttack,
        &[
            "/audio/sfx/valkyrie/valkyrie-attack-01.ogg",
            "/audio/sfx/valkyrie/valkyrie-attack-02.ogg",
            "/audio/sfx/valkyrie/valkyrie-attack-03.ogg",
            "/audio/sfx/valkyrie/valkyrie-attack-04.ogg",
            "/audio/sfx/valkyrie/valkyrie-attack-05.ogg",
            "/audio/sfx/valkyrie/valkyrie-attack-06.ogg",
            "/audio/sfx/valkyrie/valkyrie-attack-07.ogg",
        ],
        0.68,
    ),
    (
        AudioEvent::ValkyrieHit,
        &["/audio/sfx/valkyrie/valkyrie-hit.ogg"],
        0.62,
    ),
    (
        AudioEvent::ValkyrieDeath,
        &["/audio/sfx/valkyrie/valkyrie-death.ogg"],
        0.72,
    ),
    (
        AudioEvent::ValkyrieStep,
        &["/audio/sfx/valkyrie/valkyrie-step.ogg"],
        0.24,
    ),
    (
        AudioEvent::MiniPekkaDeploy,
        &["/audio/sfx/mini-pekka/mini-pekka-deployment.ogg"],
        0.8,
    ),
    (
        AudioEvent::MiniPekkaAttack,
        &["/audio/sfx/mini-pekka/mini-pekka-attack-swing.ogg"],
        0.8,
    ),
    (
        AudioEvent::MiniPekkaHit,
        &["/audio/sfx/mini-pekka/mini-pekka-hit-impact.ogg"],
        0.65,
    ),
    (
        AudioEvent::MiniPekkaDeath,
        &["/audio/sfx/mini-pekka/mini-pekka-death.ogg"],
        0.72,
    ),
    (
        AudioEvent::MiniPekkaStep,
        &["/audio/sfx/mini-pekka/mini-pekka-footsteps.ogg"],
        0.28,
    ),
    (
        AudioEvent::GiantDeploy,
        &["/audio/sfx/giant/giant-deployment.ogg"],
        0.8,
    ),
    (
        AudioEvent::GiantAttack,
        &[
            "/audio/sfx/giant/giant-attack-swing-01.ogg",
            "/audio/sfx/giant/giant-attack-swing-02.ogg",
            "/audio/sfx/giant/giant-attack-swing-03.ogg",
        ],
        0.72,
    ),
    (
        AudioEvent::GiantHit,
        &["/audio/sfx/giant/giant-hit-impact.ogg"],
        0.68,
    ),
    (
        AudioEvent::GiantStep,
        &[
            "/audio/sfx/giant/giant-footstep-01.ogg",
            "/audio/sfx/giant/giant-footstep-02.ogg",
            "/audio/sfx/giant/giant-footstep-03.ogg",
            "/audio/sfx/giant/giant-footstep-04.ogg",
        ],
        0.42,
    ),
    (
        AudioEvent::GiantDeath,
        &["/audio/sfx/giant/giant-death.ogg"],
        0.75,
    ),
    (
        AudioEvent::SkeletonDeploy,
        &["/audio/sfx/skeleton/skeleton-deployment.ogg"],
        0.68,
    ),
    (
        AudioEvent::SkeletonAttack,
        &["/audio/sfx/skeleton/skeleton-attack-swing.ogg"],
        0.48,
    ),
    (
        AudioEvent::SkeletonHit,
        &[
            "/audio/sfx/skeleton/skeleton-hit-impact-01.ogg",
            "/audio/sfx/skeleton/skeleton-hit-impact-02.ogg",
            "/audio/sfx/skeleton/skeleton-hit-impact-03.ogg",
            "/audio/sfx/skeleton/skeleton-hit-impact-04.ogg",
        ],
        0.42,
    ),
    (
        AudioEvent::SkeletonStep,
        &["/audio/sfx/skeleton/skeleton-footsteps.ogg"],
        0.2,
    ),
    (
        AudioEvent::SkeletonDeath,
        &["/audio/sfx/skeleton/skeleton-death.ogg"],
        0.52,
    ),
    (
        AudioEvent::ArcherDeploy,
        &["/audio/sfx/archer/archer-deployment.ogg"],
        0.58,
    ),
    (
        AudioEvent::ArcherAttack,
        &["/audio/sfx/archer/archer-arrow-shot.ogg"],
        0.48,
    ),
    (
        AudioEvent::ArcherStep,
        &["/audio/sfx/archer/archer-footsteps.ogg"],
        0.18,
    ),
    (
        AudioEvent::ArcherDeath,
        &["/audio/sfx/archer/archer-death.ogg"],
        0.52,
    ),
    (
        AudioEvent::BabyDragonDeploy,
        &["/audio/sfx/baby-dragon/baby-dragon-deployment.ogg"],
        0.72,
    ),
    (
        AudioEvent::BabyDragonAttack,
        &["/audio/sfx/baby-dragon/baby-dragon-fire-breath.ogg"],
        0.58,
    ),
    (
        AudioEvent::BabyDragonDeath,
        &["/audio/sfx/baby-dragon/baby-dragon-death.ogg"],
        0.68,
    ),
    (
        AudioEvent::BabyDragonWing,
        &["/audio/sfx/baby-dragon/baby-dragon-wing-flap.ogg"],
        0.2,
    ),
    (
        AudioEvent::PrincessTowerAttack,
        &["/audio/sfx/towers/princess-tower-arrow-shot.ogg"],
        0.42,
    ),
    (
        AudioEvent::KingTowerAttack,
        &["/audio/sfx/towers/king-tower-projectile-shot.ogg"],
        0.48,
    ),
    (
        AudioEvent::Countdown10,
        &["/audio/sfx/countdown/10.ogg"],
        0.76,
    ),
    (
        AudioEvent::Countdown9,
        &["/audio/sfx/countdown/9.ogg"],
        0.76,
    ),
    (
        AudioEvent::Countdown8,
        &["/audio/sfx/countdown/8.ogg"],
        0.76,
    ),
    (
        AudioEvent::Countdown7,
        &["/audio/sfx/countdown/7.ogg"],
        0.76,
    ),
    (
        AudioEvent::Countdown6,
        &["/audio/sfx/countdown/6.ogg"],
        0.76,
    ),
    (
        AudioEvent::Countdown5,
        &["/audio/sfx/countdown/5.ogg"],
        0.76,
    ),
    (
        AudioEvent::Countdown4,
        &["/audio/sfx/countdown/4.ogg"],
        0.76,
    ),
    (AudioEvent::Countdown3, &["/audio/sfx/countdown/3.ogg"], 0.8),
    (
        AudioEvent::Countdown2,
        &["/audio/sfx/countdown/2.ogg"],
        0.84,
    ),
    (AudioEvent::Countdown1, &["/audio/sfx/countdown/1.ogg"], 0.9),
    (
        AudioEvent::DoubleElixir,
        &["/audio/sfx/elixir/double-elixir-start.ogg"],
        0.72,
    ),
    (
        AudioEvent::TripleElixir,
        &["/audio/sfx/elixir/triple-elixir-start.ogg"],
        0.78,
    ),
    (
        AudioEvent::CannonDeploy,
        &["/audio/sfx/cannon/cannon-deployment.ogg"],
        0.72,
    ),
    (
        AudioEvent::CannonAttack,
        &["/audio/sfx/cannon/cannon-fire.ogg"],
        0.62,
    ),
    (
        AudioEvent::CannonDeath,
        &["/audio/sfx/cannon/cannon-destruction.ogg"],
        0.78,
    ),
    (
        AudioEvent::ArrowsImpact,
        &["/audio/sfx/spells/arrows-impact.ogg"],
        0.62,
    ),
    (
        AudioEvent::ZapCast,
        &["/audio/sfx/spells/zap-cast.ogg"],
        0.58,
    ),
    (
        AudioEvent::ZapImpact,
        &[
            "/audio/sfx/spells/zap-impact.ogg",
            "/audio/sfx/spells/zap-impact-evolved.ogg",
        ],
        0.82,
    ),
    (
        AudioEvent::FireballLaunch,
        &["/audio/sfx/spells/fireball-launch.ogg"],
        0.64,
    ),
    (
        AudioEvent::FireballExplosion,
        &["/audio/sfx/spells/fireball-explosion.ogg"],
        0.78,
    ),
    (
        AudioEvent::ProjectileImpact,
        &["/audio/sfx/projectiles/projectile-impact.ogg"],
        0.46,
    ),
    (
        AudioEvent::TowerHit,
        &["/audio/sfx/towers/tower-damage-impact.ogg"],
        0.58,
    ),
    (
        AudioEvent::UiClick,
        &["/audio/sfx/ui/ui-button-click.ogg"],
        0.32,
    ),
    (
        AudioEvent::UiInvalid,
        &["/audio/sfx/ui/ui-invalid-action.ogg"],
        0.48,
    ),
    (
        AudioEvent::KingActivation,
        &["/audio/sfx/towers/king-tower-activation.ogg"],
        0.9,
    ),
    (
        AudioEvent::TowerDestroyed,
        &["/audio/sfx/towers/princess-tower-destroyed.ogg"],
        0.78,
    ),
    (
        AudioEvent::KingTowerDestroyed,
        &["/audio/sfx/towers/king-tower-destroyed.ogg"],
        0.95,
    ),
    (
        AudioEvent::CrownEarned,
        &["/audio/sfx/towers/crown-earned.ogg"],
        0.72,
    ),
    (
        AudioEvent::OvertimeStart,
        &["/audio/sfx/ui/overtime-start.ogg"],
        0.85,
    ),
    (
        AudioEvent::MatchVictory,
        &["/audio/sfx/ui/match-victory.ogg"],
        0.9,
    ),
    (
        AudioEvent::MatchDefeat,
        &["/audio/sfx/ui/match-defeat.ogg"],
        0.85,
    ),
    (
        AudioEvent::MatchDraw,
        &["/audio/sfx/ui/match-draw.ogg"],
        0.8,
    ),
    (
        AudioEvent::EmoteThumbsUp,
        &["/audio/sfx/emotes/king-thumbs-up.ogg"],
        0.9,
    ),
    (
        AudioEvent::EmoteAngry,
        &["/audio/sfx/emotes/king-angry.ogg"],
        0.9,
    ),
    (
        AudioEvent::EmoteCry,
        &["/audio/sfx/emotes/king-cry.ogg"],
        0.9,
    ),
    (
        AudioEvent::EmoteLaugh,
        &["/audio/sfx/emotes/king-laugh.ogg"],
        0.9,
    ),
];

const MAX_VOICES_PER_SOUND: usize = 6;
const MAX_HIT_VOICES: usize = 2;
const HIT_SOUND_MIN_INTERVAL_MS: f64 = 180.0;
const PITCH_VARIATION: f64 = 0.025;

fn sound_volume(event: AudioEvent) -> f64 {
    SOUND_TABLE
        .iter()
        .find(|row| row.0 == event)
        .map_or(0.0, |row| row.2)
}

/// Sounds that many units make at once: a minimum gap between two of the same kind applies.
fn is_rate_limited(event: AudioEvent) -> bool {
    use AudioEvent as A;
    matches!(
        event,
        A::SkeletonAttack
            | A::KnightHit
            | A::KnightStep
            | A::ValkyrieHit
            | A::ValkyrieStep
            | A::SkeletonHit
            | A::SkeletonStep
            | A::SkeletonDeath
            | A::ArcherAttack
            | A::ArcherStep
            | A::ArcherDeath
            | A::BabyDragonWing
            | A::ProjectileImpact
            | A::TowerHit
    )
}

fn minimum_interval(event: AudioEvent) -> f64 {
    use AudioEvent as A;
    match event {
        A::KnightStep | A::ValkyrieStep => 125.0,
        A::SkeletonStep | A::ArcherStep | A::BabyDragonWing => 115.0,
        A::TowerHit => 150.0,
        _ => 90.0,
    }
}

fn voice_limit(event: AudioEvent) -> usize {
    use AudioEvent as A;
    match event {
        A::MiniPekkaHit
        | A::GiantHit
        | A::SkeletonHit
        | A::KnightStep
        | A::KnightHit
        | A::ValkyrieHit
        | A::ValkyrieStep
        | A::SkeletonAttack
        | A::SkeletonDeath
        | A::SkeletonStep
        | A::ArcherStep
        | A::BabyDragonWing
        | A::ProjectileImpact
        | A::TowerHit => MAX_HIT_VOICES,
        _ => MAX_VOICES_PER_SOUND,
    }
}

pub struct SoundEffects {
    host: AudioHost,
    sources: HashMap<AudioEvent, Vec<AudioId>>,
    voices: HashMap<AudioEvent, Vec<AudioId>>,
    last_variant: HashMap<AudioEvent, usize>,
    last_unit_sound_at: HashMap<AudioEvent, f64>,
    enabled: bool,
    volume: f64,
    unlocked: bool,
    speed: f64,
    last_hit_sound_at: f64,
    random: Box<dyn Random>,
    clock: Box<dyn Clock>,
}

/// The sound player with the real clock and a fresh random sequence.
#[must_use]
pub fn create_sound_effects() -> SoundEffects {
    SoundEffects::with_environment(Box::new(SystemRandom::new()), Box::new(SystemClock::new()))
}

impl SoundEffects {
    /// The sound player with the given `Math.random()` and `Date.now()`.
    #[must_use]
    pub fn with_environment(random: Box<dyn Random>, clock: Box<dyn Clock>) -> SoundEffects {
        let mut host = AudioHost::new();
        let mut sources = HashMap::new();
        let mut voices = HashMap::new();
        for (event, paths, _) in SOUND_TABLE {
            sources.insert(
                event,
                paths
                    .iter()
                    .map(|path| host.create(Some(path)))
                    .collect::<Vec<_>>(),
            );
            voices.insert(event, Vec::new());
        }
        SoundEffects {
            host,
            sources,
            voices,
            last_variant: HashMap::new(),
            last_unit_sound_at: HashMap::new(),
            enabled: true,
            volume: 1.0,
            unlocked: false,
            speed: 1.0,
            last_hit_sound_at: f64::NEG_INFINITY,
            random,
            clock,
        }
    }

    /// The audio elements behind this player, for the output layer.
    pub fn host_mut(&mut self) -> &mut AudioHost {
        &mut self.host
    }

    fn remove_voice(&mut self, event: AudioEvent, audio: AudioId) {
        let Some(active) = self.voices.get_mut(&event) else {
            return;
        };
        if let Some(index) = active.iter().position(|voice| *voice == audio) {
            active.remove(index);
            self.host.release(audio);
        }
    }

    fn stop_voice(&mut self, event: AudioEvent, audio: AudioId) {
        self.host.pause(audio);
        self.host.set_current_time(audio, 0.0);
        self.remove_voice(event, audio);
    }

    pub fn stop_all(&mut self) {
        for (event, _, _) in SOUND_TABLE {
            for audio in self.voices.get(&event).cloned().unwrap_or_default() {
                self.stop_voice(event, audio);
            }
        }
    }

    fn choose_source(&mut self, event: AudioEvent) -> Option<AudioId> {
        let options = self.sources.get(&event)?;
        if options.is_empty() {
            return None;
        }
        if options.len() == 1 {
            return Some(options[0]);
        }

        let count = options.len();
        let previous = self.last_variant.get(&event).copied();
        let mut selected = (self.random.next() * count as f64).floor() as usize;

        if Some(selected) == previous {
            selected =
                (selected + 1 + (self.random.next() * (count - 1) as f64).floor() as usize) % count;
        }

        self.last_variant.insert(event, selected);
        Some(self.sources[&event][selected])
    }

    pub fn play(&mut self, event: AudioEvent) {
        if !self.enabled || !self.unlocked {
            return;
        }

        let now = self.clock.date_now();
        if is_rate_limited(event) {
            let previous = self
                .last_unit_sound_at
                .get(&event)
                .copied()
                .unwrap_or(f64::NEG_INFINITY);
            if now - previous < minimum_interval(event) {
                return;
            }
            self.last_unit_sound_at.insert(event, now);
        }

        if event == AudioEvent::MiniPekkaHit || event == AudioEvent::GiantHit {
            if now - self.last_hit_sound_at < HIT_SOUND_MIN_INTERVAL_MS {
                return;
            }
            self.last_hit_sound_at = now;
        }

        let Some(source) = self.choose_source(event) else {
            return;
        };
        let Some(active) = self.voices.get(&event) else {
            return;
        };

        if active.len() >= voice_limit(event) {
            let oldest = active[0];
            self.stop_voice(event, oldest);
        }

        let audio = self.host.clone_node(source);
        let pitch = 1.0 + (self.random.next() * 2.0 - 1.0) * PITCH_VARIATION;
        self.host
            .set_volume(audio, sound_volume(event) * self.volume);
        self.host.set_playback_rate(audio, self.speed * pitch);
        self.host.set_current_time(audio, 0.0);
        if let Some(active) = self.voices.get_mut(&event) {
            active.push(audio);
        }
        self.host.play(audio);
    }

    /// Called by the output layer when a voice has played to its end (the `ended` listener).
    pub fn voice_ended(&mut self, audio: AudioId) {
        self.host.set_ended(audio);
        for (event, _, _) in SOUND_TABLE {
            if self
                .voices
                .get(&event)
                .is_some_and(|active| active.contains(&audio))
            {
                self.remove_voice(event, audio);
                return;
            }
        }
    }

    pub fn set_volume(&mut self, value: f64) {
        self.volume = value.clamp(0.0, 1.0);
        for (event, _, level) in SOUND_TABLE {
            for audio in self.voices.get(&event).cloned().unwrap_or_default() {
                self.host.set_volume(audio, level * self.volume);
            }
        }
    }

    pub fn set_enabled(&mut self, value: bool) {
        self.enabled = value;
        if !self.enabled {
            self.stop_all();
        }
    }

    pub fn set_speed(&mut self, value: f64) {
        self.speed = value;
        for (event, _, _) in SOUND_TABLE {
            for audio in self.voices.get(&event).cloned().unwrap_or_default() {
                self.host.set_playback_rate(audio, self.speed);
            }
        }
    }

    pub fn unlock(&mut self) {
        self.unlocked = true;
    }
}
