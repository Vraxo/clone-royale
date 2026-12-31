//! Sound effects (`src/audio/gameAudio.ts`, `src/audio/soundEffects.ts`).
//!
//! The cue table in `events.rs` is generated from the TypeScript original.
//! This module maps simulation events to cues and plays them through Bevy.
//! Battle music is not ported yet: the opening track is `battle.opus`, which
//! Bevy cannot decode with its default features.

mod events;

pub use events::AudioEvent;

use std::collections::{HashMap, VecDeque};

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::game::{GameEvent, Outcome, Side, TowerKind, UnitType};

const MAX_VOICES_PER_SOUND: usize = 6;
const MAX_HIT_VOICES: usize = 2;
/// Mini P.E.K.K.A and Giant hits share one throttle so big hits don't stack.
const HIT_SOUND_MIN_INTERVAL: f64 = 0.18;
const PITCH_VARIATION: f64 = 0.025;

/// Marks a playing clip so the voice limit can find and stop it.
#[derive(Component)]
pub struct SfxVoice;

/// UI feedback that is not part of the simulation.
#[derive(Event, Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiSound {
    Click,
    Invalid,
}

impl UiSound {
    fn cue(self) -> AudioEvent {
        match self {
            UiSound::Click => AudioEvent::UiClick,
            UiSound::Invalid => AudioEvent::UiInvalid,
        }
    }
}

/// Minimum seconds between two plays of the same event, for frequent sounds.
fn throttle_interval(event: AudioEvent) -> Option<f64> {
    use AudioEvent::*;
    match event {
        KnightStep | ValkyrieStep => Some(0.125),
        SkeletonStep | ArcherStep | BabyDragonWing => Some(0.115),
        TowerHit => Some(0.15),
        SkeletonAttack | KnightHit | ValkyrieHit | SkeletonHit | SkeletonDeath | ArcherAttack
        | ArcherDeath | ProjectileImpact => Some(0.09),
        _ => None,
    }
}

/// Frequent sounds keep at most two voices playing at once.
fn voice_limit(event: AudioEvent) -> usize {
    use AudioEvent::*;
    match event {
        MiniPekkaHit | GiantHit | SkeletonHit | KnightStep | KnightHit | ValkyrieHit
        | ValkyrieStep | SkeletonAttack | SkeletonDeath | SkeletonStep | ArcherStep
        | BabyDragonWing | ProjectileImpact | TowerHit => MAX_HIT_VOICES,
        _ => MAX_VOICES_PER_SOUND,
    }
}

/// The cues a single simulation event should play, as in `audioEventsForGameEvent`.
#[must_use]
pub fn audio_events_for(event: &GameEvent) -> Vec<AudioEvent> {
    match *event {
        GameEvent::UnitDeployed { unit_type, .. } => unit_cue(unit_type, UnitCue::Deploy),
        GameEvent::UnitAttacked { unit_type, .. } => unit_cue(unit_type, UnitCue::Attack),
        GameEvent::UnitAttackImpact { unit_type, .. } => unit_cue(unit_type, UnitCue::Impact),
        GameEvent::UnitDied { unit_type, .. } => unit_cue(unit_type, UnitCue::Death),
        GameEvent::UnitStepped { unit_type, .. } => unit_cue(unit_type, UnitCue::Step),
        GameEvent::SpellCast { card_id, .. } => match card_id {
            crate::game::CardId::Fireball => vec![AudioEvent::FireballLaunch],
            crate::game::CardId::Zap => vec![AudioEvent::ZapCast],
            _ => Vec::new(),
        },
        GameEvent::SpellResolved { spell, .. } => match spell {
            crate::game::CardId::Zap => vec![AudioEvent::ZapImpact],
            _ => Vec::new(),
        },
        GameEvent::SpellExploded { .. } => vec![AudioEvent::FireballExplosion],
        GameEvent::ProjectileVolleyLanded { .. } => vec![AudioEvent::ArrowsImpact],
        GameEvent::ProjectileHit { target_is_unit, .. } => vec![if target_is_unit {
            AudioEvent::ProjectileImpact
        } else {
            AudioEvent::TowerHit
        }],
        GameEvent::TowerAttacked { tower_kind, .. } => vec![match tower_kind {
            TowerKind::King => AudioEvent::KingTowerAttack,
            TowerKind::Princess => AudioEvent::PrincessTowerAttack,
        }],
        GameEvent::TowerActivated { .. } => vec![AudioEvent::KingActivation],
        GameEvent::TowerDestroyed { tower_kind, .. } => match tower_kind {
            TowerKind::King => vec![AudioEvent::KingTowerDestroyed],
            TowerKind::Princess => vec![AudioEvent::TowerDestroyed, AudioEvent::CrownEarned],
        },
        GameEvent::MatchPhaseChanged { phase } => match phase {
            crate::game::MatchPhase::Overtime => vec![AudioEvent::OvertimeStart],
            _ => Vec::new(),
        },
        GameEvent::MatchEnded { winner } => vec![match winner {
            Outcome::Draw => AudioEvent::MatchDraw,
            Outcome::Winner(Side::Blue) => AudioEvent::MatchVictory,
            Outcome::Winner(Side::Red) => AudioEvent::MatchDefeat,
        }],
        GameEvent::CountdownStarted { seconds } => countdown_cue(seconds).into_iter().collect(),
        GameEvent::ElixirBoostStarted { multiplier } => vec![match multiplier {
            2 => AudioEvent::DoubleElixir,
            _ => AudioEvent::TripleElixir,
        }],
    }
}

#[derive(Clone, Copy)]
enum UnitCue {
    Deploy,
    Attack,
    Impact,
    Death,
    Step,
}

/// Sound profiles from `UNIT_SOUNDS`. Units without a profile for a cue stay silent.
fn unit_cue(unit_type: UnitType, cue: UnitCue) -> Vec<AudioEvent> {
    use AudioEvent::*;
    let event = match (unit_type, cue) {
        (UnitType::Knight, UnitCue::Deploy) => Some(KnightDeploy),
        (UnitType::Knight, UnitCue::Attack) => Some(KnightAttack),
        (UnitType::Knight, UnitCue::Impact) => Some(KnightHit),
        (UnitType::Knight, UnitCue::Death) => Some(KnightDeath),
        (UnitType::Knight, UnitCue::Step) => Some(KnightStep),
        (UnitType::Valkyrie, UnitCue::Deploy) => Some(ValkyrieDeploy),
        (UnitType::Valkyrie, UnitCue::Attack) => Some(ValkyrieAttack),
        (UnitType::Valkyrie, UnitCue::Impact) => Some(ValkyrieHit),
        (UnitType::Valkyrie, UnitCue::Death) => Some(ValkyrieDeath),
        (UnitType::Valkyrie, UnitCue::Step) => Some(ValkyrieStep),
        (UnitType::MiniPekka, UnitCue::Deploy) => Some(MiniPekkaDeploy),
        (UnitType::MiniPekka, UnitCue::Attack) => Some(MiniPekkaAttack),
        (UnitType::MiniPekka, UnitCue::Impact) => Some(MiniPekkaHit),
        (UnitType::MiniPekka, UnitCue::Death) => Some(MiniPekkaDeath),
        (UnitType::MiniPekka, UnitCue::Step) => Some(MiniPekkaStep),
        (UnitType::Giant, UnitCue::Deploy) => Some(GiantDeploy),
        (UnitType::Giant, UnitCue::Attack) => Some(GiantAttack),
        (UnitType::Giant, UnitCue::Impact) => Some(GiantHit),
        (UnitType::Giant, UnitCue::Death) => Some(GiantDeath),
        (UnitType::Giant, UnitCue::Step) => Some(GiantStep),
        (UnitType::Skeleton, UnitCue::Deploy) => Some(SkeletonDeploy),
        (UnitType::Skeleton, UnitCue::Attack) => Some(SkeletonAttack),
        (UnitType::Skeleton, UnitCue::Impact) => Some(SkeletonHit),
        (UnitType::Skeleton, UnitCue::Death) => Some(SkeletonDeath),
        (UnitType::Skeleton, UnitCue::Step) => Some(SkeletonStep),
        (UnitType::Archer, UnitCue::Deploy) => Some(ArcherDeploy),
        (UnitType::Archer, UnitCue::Attack) => Some(ArcherAttack),
        (UnitType::Archer, UnitCue::Death) => Some(ArcherDeath),
        (UnitType::Archer, UnitCue::Step) => Some(ArcherStep),
        (UnitType::BabyDragon, UnitCue::Deploy) => Some(BabyDragonDeploy),
        (UnitType::BabyDragon, UnitCue::Attack) => Some(BabyDragonAttack),
        (UnitType::BabyDragon, UnitCue::Death) => Some(BabyDragonDeath),
        (UnitType::BabyDragon, UnitCue::Step) => Some(BabyDragonWing),
        (UnitType::Cannon, UnitCue::Deploy) => Some(CannonDeploy),
        (UnitType::Cannon, UnitCue::Attack) => Some(CannonAttack),
        (UnitType::Cannon, UnitCue::Death) => Some(CannonDeath),
        _ => None,
    };
    event.into_iter().collect()
}

fn countdown_cue(seconds: u8) -> Option<AudioEvent> {
    use AudioEvent::*;
    Some(match seconds {
        1 => Countdown1,
        2 => Countdown2,
        3 => Countdown3,
        4 => Countdown4,
        5 => Countdown5,
        6 => Countdown6,
        7 => Countdown7,
        8 => Countdown8,
        9 => Countdown9,
        10 => Countdown10,
        _ => return None,
    })
}

/// Playback state: volume, variant memory, throttles, and live voices.
#[derive(Resource)]
pub struct SoundEffects {
    pub enabled: bool,
    /// Player volume, 0 to 1. Multiplies each clip's base volume.
    pub volume: f32,
    rng: u64,
    last_variant: HashMap<AudioEvent, usize>,
    last_throttled_at: HashMap<AudioEvent, f64>,
    last_hit_at: f64,
    voices: HashMap<AudioEvent, VecDeque<Entity>>,
}

impl Default for SoundEffects {
    fn default() -> Self {
        SoundEffects {
            enabled: true,
            volume: 1.0,
            rng: 0x9E37_79B9_7F4A_7C15,
            last_variant: HashMap::new(),
            last_throttled_at: HashMap::new(),
            last_hit_at: f64::NEG_INFINITY,
            voices: HashMap::new(),
        }
    }
}

impl SoundEffects {
    /// Uniform random number in [0, 1). Playback choices don't affect the match,
    /// so they use their own generator rather than the simulation's.
    fn next_unit(&mut self) -> f64 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        let value = self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (value >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Picks a clip, never repeating the previous one when there is a choice.
    fn choose_source(&mut self, event: AudioEvent) -> &'static str {
        let options = event.sources();
        if options.len() == 1 {
            return options[0];
        }

        let previous = self.last_variant.get(&event).copied().unwrap_or(usize::MAX);
        let count = options.len();
        let mut selected = ((self.next_unit() * count as f64) as usize).min(count - 1);
        if selected == previous {
            let offset = (self.next_unit() * (count - 1) as f64) as usize;
            selected = (selected + 1 + offset) % count;
        }

        self.last_variant.insert(event, selected);
        options[selected]
    }

    /// Plays one cue. `now` is wall-clock seconds and `speed` the battle speed.
    pub fn play(
        &mut self,
        event: AudioEvent,
        now: f64,
        speed: f64,
        commands: &mut Commands,
        assets: &AssetServer,
        live: &Query<(), With<SfxVoice>>,
    ) {
        if !self.enabled {
            return;
        }

        if let Some(interval) = throttle_interval(event) {
            let previous = self
                .last_throttled_at
                .get(&event)
                .copied()
                .unwrap_or(f64::NEG_INFINITY);
            if now - previous < interval {
                return;
            }
            self.last_throttled_at.insert(event, now);
        }

        if matches!(event, AudioEvent::MiniPekkaHit | AudioEvent::GiantHit) {
            if now - self.last_hit_at < HIT_SOUND_MIN_INTERVAL {
                return;
            }
            self.last_hit_at = now;
        }

        let path = self.choose_source(event);
        let pitch = 1.0 + (self.next_unit() * 2.0 - 1.0) * PITCH_VARIATION;
        let volume = event.base_volume() * self.volume;
        let limit = voice_limit(event);

        let voices = self.voices.entry(event).or_default();
        // Drop voices that finished on their own (they despawn when done).
        voices.retain(|entity| live.contains(*entity));
        while voices.len() >= limit {
            if let Some(oldest) = voices.pop_front() {
                commands.entity(oldest).despawn();
            }
        }

        let settings = PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(volume))
            .with_speed((speed * pitch) as f32);
        let entity = commands
            .spawn((AudioPlayer(assets.load::<AudioSource>(path)), settings, SfxVoice))
            .id();
        voices.push_back(entity);
    }

    /// Stops every playing voice, for example when a battle restarts.
    pub fn stop_all(&mut self, commands: &mut Commands) {
        for voices in self.voices.values_mut() {
            for entity in voices.drain(..) {
                commands.entity(entity).despawn();
            }
        }
    }
}

/// Plays the sound cues for simulation events from the battle session.
pub fn play_battle_sounds(
    time: Res<Time>,
    mut battle: ResMut<crate::battle::Battle>,
    mut sounds: ResMut<SoundEffects>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    live: Query<(), With<SfxVoice>>,
) {
    let now = time.elapsed_secs_f64();
    let speed = battle.session.speed();
    for event in battle.session.take_events() {
        for cue in audio_events_for(&event) {
            sounds.play(cue, now, speed, &mut commands, &assets, &live);
        }
    }
}

/// Plays UI clicks and invalid-action feedback.
pub fn play_ui_sounds(
    time: Res<Time>,
    mut requests: EventReader<UiSound>,
    mut sounds: ResMut<SoundEffects>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    live: Query<(), With<SfxVoice>>,
) {
    let now = time.elapsed_secs_f64();
    for request in requests.read() {
        sounds.play(request.cue(), now, 1.0, &mut commands, &assets, &live);
    }
}
