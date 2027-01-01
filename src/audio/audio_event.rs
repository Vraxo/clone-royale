//! Every sound the game can ask for (`src/audio/AudioEvent.ts`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioEvent {
    #[serde(rename = "knight-deploy")]
    KnightDeploy,
    #[serde(rename = "knight-attack")]
    KnightAttack,
    #[serde(rename = "knight-hit")]
    KnightHit,
    #[serde(rename = "knight-death")]
    KnightDeath,
    #[serde(rename = "knight-step")]
    KnightStep,
    #[serde(rename = "valkyrie-deploy")]
    ValkyrieDeploy,
    #[serde(rename = "valkyrie-attack")]
    ValkyrieAttack,
    #[serde(rename = "valkyrie-hit")]
    ValkyrieHit,
    #[serde(rename = "valkyrie-death")]
    ValkyrieDeath,
    #[serde(rename = "valkyrie-step")]
    ValkyrieStep,
    #[serde(rename = "mini-pekka-deploy")]
    MiniPekkaDeploy,
    #[serde(rename = "mini-pekka-attack")]
    MiniPekkaAttack,
    #[serde(rename = "mini-pekka-hit")]
    MiniPekkaHit,
    #[serde(rename = "mini-pekka-death")]
    MiniPekkaDeath,
    #[serde(rename = "mini-pekka-step")]
    MiniPekkaStep,
    #[serde(rename = "giant-deploy")]
    GiantDeploy,
    #[serde(rename = "giant-attack")]
    GiantAttack,
    #[serde(rename = "giant-hit")]
    GiantHit,
    #[serde(rename = "giant-step")]
    GiantStep,
    #[serde(rename = "giant-death")]
    GiantDeath,
    #[serde(rename = "skeleton-deploy")]
    SkeletonDeploy,
    #[serde(rename = "skeleton-attack")]
    SkeletonAttack,
    #[serde(rename = "skeleton-hit")]
    SkeletonHit,
    #[serde(rename = "skeleton-step")]
    SkeletonStep,
    #[serde(rename = "skeleton-death")]
    SkeletonDeath,
    #[serde(rename = "archer-deploy")]
    ArcherDeploy,
    #[serde(rename = "archer-attack")]
    ArcherAttack,
    #[serde(rename = "archer-step")]
    ArcherStep,
    #[serde(rename = "archer-death")]
    ArcherDeath,
    #[serde(rename = "baby-dragon-deploy")]
    BabyDragonDeploy,
    #[serde(rename = "baby-dragon-attack")]
    BabyDragonAttack,
    #[serde(rename = "baby-dragon-death")]
    BabyDragonDeath,
    #[serde(rename = "baby-dragon-wing")]
    BabyDragonWing,
    #[serde(rename = "princess-tower-attack")]
    PrincessTowerAttack,
    #[serde(rename = "king-tower-attack")]
    KingTowerAttack,
    #[serde(rename = "countdown-10")]
    Countdown10,
    #[serde(rename = "countdown-9")]
    Countdown9,
    #[serde(rename = "countdown-8")]
    Countdown8,
    #[serde(rename = "countdown-7")]
    Countdown7,
    #[serde(rename = "countdown-6")]
    Countdown6,
    #[serde(rename = "countdown-5")]
    Countdown5,
    #[serde(rename = "countdown-4")]
    Countdown4,
    #[serde(rename = "countdown-3")]
    Countdown3,
    #[serde(rename = "countdown-2")]
    Countdown2,
    #[serde(rename = "countdown-1")]
    Countdown1,
    #[serde(rename = "double-elixir")]
    DoubleElixir,
    #[serde(rename = "triple-elixir")]
    TripleElixir,
    #[serde(rename = "cannon-deploy")]
    CannonDeploy,
    #[serde(rename = "cannon-attack")]
    CannonAttack,
    #[serde(rename = "cannon-death")]
    CannonDeath,
    #[serde(rename = "arrows-impact")]
    ArrowsImpact,
    #[serde(rename = "fireball-launch")]
    FireballLaunch,
    #[serde(rename = "fireball-explosion")]
    FireballExplosion,
    #[serde(rename = "zap-cast")]
    ZapCast,
    #[serde(rename = "zap-impact")]
    ZapImpact,
    #[serde(rename = "projectile-impact")]
    ProjectileImpact,
    #[serde(rename = "tower-hit")]
    TowerHit,
    #[serde(rename = "ui-click")]
    UiClick,
    #[serde(rename = "ui-invalid")]
    UiInvalid,
    #[serde(rename = "king-activation")]
    KingActivation,
    #[serde(rename = "tower-destroyed")]
    TowerDestroyed,
    #[serde(rename = "king-tower-destroyed")]
    KingTowerDestroyed,
    #[serde(rename = "crown-earned")]
    CrownEarned,
    #[serde(rename = "overtime-start")]
    OvertimeStart,
    #[serde(rename = "match-victory")]
    MatchVictory,
    #[serde(rename = "match-defeat")]
    MatchDefeat,
    #[serde(rename = "match-draw")]
    MatchDraw,
    #[serde(rename = "emote-thumbs-up")]
    EmoteThumbsUp,
    #[serde(rename = "emote-angry")]
    EmoteAngry,
    #[serde(rename = "emote-cry")]
    EmoteCry,
    #[serde(rename = "emote-laugh")]
    EmoteLaugh,
}

impl AudioEvent {
    pub const ALL: [AudioEvent; 71] = [
        AudioEvent::KnightDeploy,
        AudioEvent::KnightAttack,
        AudioEvent::KnightHit,
        AudioEvent::KnightDeath,
        AudioEvent::KnightStep,
        AudioEvent::ValkyrieDeploy,
        AudioEvent::ValkyrieAttack,
        AudioEvent::ValkyrieHit,
        AudioEvent::ValkyrieDeath,
        AudioEvent::ValkyrieStep,
        AudioEvent::MiniPekkaDeploy,
        AudioEvent::MiniPekkaAttack,
        AudioEvent::MiniPekkaHit,
        AudioEvent::MiniPekkaDeath,
        AudioEvent::MiniPekkaStep,
        AudioEvent::GiantDeploy,
        AudioEvent::GiantAttack,
        AudioEvent::GiantHit,
        AudioEvent::GiantStep,
        AudioEvent::GiantDeath,
        AudioEvent::SkeletonDeploy,
        AudioEvent::SkeletonAttack,
        AudioEvent::SkeletonHit,
        AudioEvent::SkeletonStep,
        AudioEvent::SkeletonDeath,
        AudioEvent::ArcherDeploy,
        AudioEvent::ArcherAttack,
        AudioEvent::ArcherStep,
        AudioEvent::ArcherDeath,
        AudioEvent::BabyDragonDeploy,
        AudioEvent::BabyDragonAttack,
        AudioEvent::BabyDragonDeath,
        AudioEvent::BabyDragonWing,
        AudioEvent::PrincessTowerAttack,
        AudioEvent::KingTowerAttack,
        AudioEvent::Countdown10,
        AudioEvent::Countdown9,
        AudioEvent::Countdown8,
        AudioEvent::Countdown7,
        AudioEvent::Countdown6,
        AudioEvent::Countdown5,
        AudioEvent::Countdown4,
        AudioEvent::Countdown3,
        AudioEvent::Countdown2,
        AudioEvent::Countdown1,
        AudioEvent::DoubleElixir,
        AudioEvent::TripleElixir,
        AudioEvent::CannonDeploy,
        AudioEvent::CannonAttack,
        AudioEvent::CannonDeath,
        AudioEvent::ArrowsImpact,
        AudioEvent::FireballLaunch,
        AudioEvent::FireballExplosion,
        AudioEvent::ZapCast,
        AudioEvent::ZapImpact,
        AudioEvent::ProjectileImpact,
        AudioEvent::TowerHit,
        AudioEvent::UiClick,
        AudioEvent::UiInvalid,
        AudioEvent::KingActivation,
        AudioEvent::TowerDestroyed,
        AudioEvent::KingTowerDestroyed,
        AudioEvent::CrownEarned,
        AudioEvent::OvertimeStart,
        AudioEvent::MatchVictory,
        AudioEvent::MatchDefeat,
        AudioEvent::MatchDraw,
        AudioEvent::EmoteThumbsUp,
        AudioEvent::EmoteAngry,
        AudioEvent::EmoteCry,
        AudioEvent::EmoteLaugh,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            AudioEvent::KnightDeploy => "knight-deploy",
            AudioEvent::KnightAttack => "knight-attack",
            AudioEvent::KnightHit => "knight-hit",
            AudioEvent::KnightDeath => "knight-death",
            AudioEvent::KnightStep => "knight-step",
            AudioEvent::ValkyrieDeploy => "valkyrie-deploy",
            AudioEvent::ValkyrieAttack => "valkyrie-attack",
            AudioEvent::ValkyrieHit => "valkyrie-hit",
            AudioEvent::ValkyrieDeath => "valkyrie-death",
            AudioEvent::ValkyrieStep => "valkyrie-step",
            AudioEvent::MiniPekkaDeploy => "mini-pekka-deploy",
            AudioEvent::MiniPekkaAttack => "mini-pekka-attack",
            AudioEvent::MiniPekkaHit => "mini-pekka-hit",
            AudioEvent::MiniPekkaDeath => "mini-pekka-death",
            AudioEvent::MiniPekkaStep => "mini-pekka-step",
            AudioEvent::GiantDeploy => "giant-deploy",
            AudioEvent::GiantAttack => "giant-attack",
            AudioEvent::GiantHit => "giant-hit",
            AudioEvent::GiantStep => "giant-step",
            AudioEvent::GiantDeath => "giant-death",
            AudioEvent::SkeletonDeploy => "skeleton-deploy",
            AudioEvent::SkeletonAttack => "skeleton-attack",
            AudioEvent::SkeletonHit => "skeleton-hit",
            AudioEvent::SkeletonStep => "skeleton-step",
            AudioEvent::SkeletonDeath => "skeleton-death",
            AudioEvent::ArcherDeploy => "archer-deploy",
            AudioEvent::ArcherAttack => "archer-attack",
            AudioEvent::ArcherStep => "archer-step",
            AudioEvent::ArcherDeath => "archer-death",
            AudioEvent::BabyDragonDeploy => "baby-dragon-deploy",
            AudioEvent::BabyDragonAttack => "baby-dragon-attack",
            AudioEvent::BabyDragonDeath => "baby-dragon-death",
            AudioEvent::BabyDragonWing => "baby-dragon-wing",
            AudioEvent::PrincessTowerAttack => "princess-tower-attack",
            AudioEvent::KingTowerAttack => "king-tower-attack",
            AudioEvent::Countdown10 => "countdown-10",
            AudioEvent::Countdown9 => "countdown-9",
            AudioEvent::Countdown8 => "countdown-8",
            AudioEvent::Countdown7 => "countdown-7",
            AudioEvent::Countdown6 => "countdown-6",
            AudioEvent::Countdown5 => "countdown-5",
            AudioEvent::Countdown4 => "countdown-4",
            AudioEvent::Countdown3 => "countdown-3",
            AudioEvent::Countdown2 => "countdown-2",
            AudioEvent::Countdown1 => "countdown-1",
            AudioEvent::DoubleElixir => "double-elixir",
            AudioEvent::TripleElixir => "triple-elixir",
            AudioEvent::CannonDeploy => "cannon-deploy",
            AudioEvent::CannonAttack => "cannon-attack",
            AudioEvent::CannonDeath => "cannon-death",
            AudioEvent::ArrowsImpact => "arrows-impact",
            AudioEvent::FireballLaunch => "fireball-launch",
            AudioEvent::FireballExplosion => "fireball-explosion",
            AudioEvent::ZapCast => "zap-cast",
            AudioEvent::ZapImpact => "zap-impact",
            AudioEvent::ProjectileImpact => "projectile-impact",
            AudioEvent::TowerHit => "tower-hit",
            AudioEvent::UiClick => "ui-click",
            AudioEvent::UiInvalid => "ui-invalid",
            AudioEvent::KingActivation => "king-activation",
            AudioEvent::TowerDestroyed => "tower-destroyed",
            AudioEvent::KingTowerDestroyed => "king-tower-destroyed",
            AudioEvent::CrownEarned => "crown-earned",
            AudioEvent::OvertimeStart => "overtime-start",
            AudioEvent::MatchVictory => "match-victory",
            AudioEvent::MatchDefeat => "match-defeat",
            AudioEvent::MatchDraw => "match-draw",
            AudioEvent::EmoteThumbsUp => "emote-thumbs-up",
            AudioEvent::EmoteAngry => "emote-angry",
            AudioEvent::EmoteCry => "emote-cry",
            AudioEvent::EmoteLaugh => "emote-laugh",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<AudioEvent> {
        AudioEvent::ALL
            .into_iter()
            .find(|event| event.as_str() == value)
    }
}
