use serde::{Deserialize, Serialize};

use super::side::Side;

/// `Effect["style"]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffectStyle {
    Hit,
    Slash,
    Blunt,
    Spin,
    ArrowImpact,
    CannonImpact,
    Explosion,
    Fireball,
    Arrows,
    Deployment,
    Zap,
    Death,
}

impl EffectStyle {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            EffectStyle::Hit => "hit",
            EffectStyle::Slash => "slash",
            EffectStyle::Blunt => "blunt",
            EffectStyle::Spin => "spin",
            EffectStyle::ArrowImpact => "arrow-impact",
            EffectStyle::CannonImpact => "cannon-impact",
            EffectStyle::Explosion => "explosion",
            EffectStyle::Fireball => "fireball",
            EffectStyle::Arrows => "arrows",
            EffectStyle::Deployment => "deployment",
            EffectStyle::Zap => "zap",
            EffectStyle::Death => "death",
        }
    }
}

/// Purely visual feedback. Effects never change the outcome of the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub age: f64,
    pub lifetime: f64,
    pub radius: f64,
    pub style: EffectStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
}
