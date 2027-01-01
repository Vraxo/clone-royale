use std::fmt;

use serde::{Deserialize, Serialize};

use super::lane::Lane;
use super::side::Side;

/// `Tower["kind"]`: `"princess" | "king"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TowerKind {
    Princess,
    King,
}

impl TowerKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            TowerKind::Princess => "princess",
            TowerKind::King => "king",
        }
    }
}

impl fmt::Display for TowerKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// `Tower["lane"]`: `Lane | "center"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TowerLane {
    Left,
    Right,
    Center,
}

impl TowerLane {
    /// The lane this tower guards, or `None` for the centre King Tower.
    #[must_use]
    pub const fn lane(self) -> Option<Lane> {
        match self {
            TowerLane::Left => Some(Lane::Left),
            TowerLane::Right => Some(Lane::Right),
            TowerLane::Center => None,
        }
    }
}

impl From<Lane> for TowerLane {
    fn from(lane: Lane) -> TowerLane {
        match lane {
            Lane::Left => TowerLane::Left,
            Lane::Right => TowerLane::Right,
        }
    }
}

impl PartialEq<Lane> for TowerLane {
    fn eq(&self, lane: &Lane) -> bool {
        self.lane() == Some(*lane)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tower {
    pub id: u32,
    pub side: Side,
    pub kind: TowerKind,
    pub lane: TowerLane,
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub radius: f64,
    pub damage: f64,
    pub range: f64,
    pub attack_interval: f64,
    pub attack_cooldown: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stun_remaining: Option<f64>,
    /// Set once the King has taken damage, or a Princess Tower on its side has fallen.
    #[serde(default)]
    pub activated: bool,
}
