//! Maps simulation events to sounds (`src/audio/gameAudio.ts`).

use super::audio_event::AudioEvent;
use super::sound_effects::SoundEffects;
use crate::game::types::{CardId, GameEvent, MatchPhase, TargetKind, TowerKind, UnitType, Winner};

#[derive(Clone, Copy, Debug, Default)]
struct UnitSoundProfile {
    deploy: Option<AudioEvent>,
    attack: Option<AudioEvent>,
    impact: Option<AudioEvent>,
    death: Option<AudioEvent>,
    step: Option<AudioEvent>,
}

/// `UNIT_SOUNDS`: the sounds of each unit type. A unit without an entry is silent.
fn unit_sounds(unit_type: UnitType) -> UnitSoundProfile {
    use AudioEvent as A;
    match unit_type {
        UnitType::Knight => UnitSoundProfile {
            deploy: Some(A::KnightDeploy),
            attack: Some(A::KnightAttack),
            impact: Some(A::KnightHit),
            death: Some(A::KnightDeath),
            step: Some(A::KnightStep),
        },
        UnitType::Valkyrie => UnitSoundProfile {
            deploy: Some(A::ValkyrieDeploy),
            attack: Some(A::ValkyrieAttack),
            impact: Some(A::ValkyrieHit),
            death: Some(A::ValkyrieDeath),
            step: Some(A::ValkyrieStep),
        },
        UnitType::MiniPekka => UnitSoundProfile {
            deploy: Some(A::MiniPekkaDeploy),
            attack: Some(A::MiniPekkaAttack),
            impact: Some(A::MiniPekkaHit),
            death: Some(A::MiniPekkaDeath),
            step: Some(A::MiniPekkaStep),
        },
        UnitType::Giant => UnitSoundProfile {
            deploy: Some(A::GiantDeploy),
            attack: Some(A::GiantAttack),
            impact: Some(A::GiantHit),
            death: Some(A::GiantDeath),
            step: Some(A::GiantStep),
        },
        UnitType::Skeleton => UnitSoundProfile {
            deploy: Some(A::SkeletonDeploy),
            attack: Some(A::SkeletonAttack),
            impact: Some(A::SkeletonHit),
            death: Some(A::SkeletonDeath),
            step: Some(A::SkeletonStep),
        },
        UnitType::Archer => UnitSoundProfile {
            deploy: Some(A::ArcherDeploy),
            attack: Some(A::ArcherAttack),
            impact: None,
            death: Some(A::ArcherDeath),
            step: Some(A::ArcherStep),
        },
        UnitType::BabyDragon => UnitSoundProfile {
            deploy: Some(A::BabyDragonDeploy),
            attack: Some(A::BabyDragonAttack),
            impact: None,
            death: Some(A::BabyDragonDeath),
            step: Some(A::BabyDragonWing),
        },
        UnitType::Cannon => UnitSoundProfile {
            deploy: Some(A::CannonDeploy),
            attack: Some(A::CannonAttack),
            impact: None,
            death: Some(A::CannonDeath),
            step: None,
        },
    }
}

fn cue(event: Option<AudioEvent>) -> Vec<AudioEvent> {
    event.into_iter().collect()
}

fn countdown(seconds: u8) -> Vec<AudioEvent> {
    use AudioEvent as A;
    let event = match seconds {
        10 => A::Countdown10,
        9 => A::Countdown9,
        8 => A::Countdown8,
        7 => A::Countdown7,
        6 => A::Countdown6,
        5 => A::Countdown5,
        4 => A::Countdown4,
        3 => A::Countdown3,
        2 => A::Countdown2,
        1 => A::Countdown1,
        _ => return Vec::new(),
    };
    vec![event]
}

/// The sounds one simulation event calls for, in playing order.
#[must_use]
pub fn audio_events_for_game_event(event: &GameEvent) -> Vec<AudioEvent> {
    use AudioEvent as A;
    match *event {
        GameEvent::UnitDeployed { unit_type, .. } => cue(unit_sounds(unit_type).deploy),
        GameEvent::UnitAttacked { unit_type, .. } => cue(unit_sounds(unit_type).attack),
        GameEvent::UnitAttackImpact { unit_type, .. } => cue(unit_sounds(unit_type).impact),
        GameEvent::UnitDied { unit_type, .. } => cue(unit_sounds(unit_type).death),
        GameEvent::UnitStepped { unit_type, .. } => cue(unit_sounds(unit_type).step),
        GameEvent::SpellCast { card_id, .. } => match card_id {
            CardId::Fireball => vec![A::FireballLaunch],
            CardId::Zap => vec![A::ZapCast],
            _ => Vec::new(),
        },
        GameEvent::SpellResolved { spell, .. } => {
            if spell == CardId::Zap {
                vec![A::ZapImpact]
            } else {
                Vec::new()
            }
        }
        GameEvent::SpellExploded { .. } => vec![A::FireballExplosion],
        GameEvent::ProjectileVolleyLanded { .. } => vec![A::ArrowsImpact],
        GameEvent::ProjectileHit { target_kind, .. } => {
            vec![if target_kind == TargetKind::Unit {
                A::ProjectileImpact
            } else {
                A::TowerHit
            }]
        }
        GameEvent::TowerAttacked { tower_kind, .. } => {
            vec![if tower_kind == TowerKind::King {
                A::KingTowerAttack
            } else {
                A::PrincessTowerAttack
            }]
        }
        GameEvent::TowerActivated { .. } => vec![A::KingActivation],
        GameEvent::TowerDestroyed { tower_kind, .. } => {
            if tower_kind == TowerKind::King {
                vec![A::KingTowerDestroyed]
            } else {
                vec![A::TowerDestroyed, A::CrownEarned]
            }
        }
        GameEvent::MatchPhaseChanged { phase } => {
            if phase == MatchPhase::Overtime {
                vec![A::OvertimeStart]
            } else {
                Vec::new()
            }
        }
        GameEvent::MatchEnded { winner } => match winner {
            Winner::Draw => vec![A::MatchDraw],
            Winner::Blue => vec![A::MatchVictory],
            Winner::Red => vec![A::MatchDefeat],
        },
        GameEvent::CountdownStarted { seconds } => countdown(seconds),
        GameEvent::ElixirBoostStarted { multiplier } => {
            vec![if multiplier == 2 {
                A::DoubleElixir
            } else {
                A::TripleElixir
            }]
        }
    }
}

/// Plays the sounds of every event, in order.
pub fn play_game_events(events: &[GameEvent], sound_effects: &mut SoundEffects) {
    for event in events {
        for cue_event in audio_events_for_game_event(event) {
            sound_effects.play(cue_event);
        }
    }
}
