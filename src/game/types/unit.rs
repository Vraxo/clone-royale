use std::fmt;

use serde::{Deserialize, Serialize};

use super::card_id::CardId;
use super::lane::Lane;
use super::side::Side;
use super::unit_attack::UnitAttack;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnitType {
    Giant,
    Archer,
    MiniPekka,
    BabyDragon,
    Skeleton,
    Cannon,
    Knight,
    Valkyrie,
}

impl UnitType {
    pub const ALL: [UnitType; 8] = [
        UnitType::Giant,
        UnitType::Archer,
        UnitType::MiniPekka,
        UnitType::BabyDragon,
        UnitType::Skeleton,
        UnitType::Cannon,
        UnitType::Knight,
        UnitType::Valkyrie,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            UnitType::Giant => "giant",
            UnitType::Archer => "archer",
            UnitType::MiniPekka => "mini-pekka",
            UnitType::BabyDragon => "baby-dragon",
            UnitType::Skeleton => "skeleton",
            UnitType::Cannon => "cannon",
            UnitType::Knight => "knight",
            UnitType::Valkyrie => "valkyrie",
        }
    }
}

impl fmt::Display for UnitType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitTransform {
    pub x: f64,
    pub y: f64,
    pub facing: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitHealth {
    pub hp: f64,
    pub max_hp: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitCollision {
    pub radius: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitMovement {
    pub speed: f64,
    pub is_air: bool,
    /// `-1` or `1` for the two members of a paired formation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formation_slot: Option<i8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_cooldown: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitCombat {
    pub damage: f64,
    pub range: f64,
    pub attack_interval: f64,
    pub attack_cooldown: f64,
    pub attack: UnitAttack,
    pub splash_radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitTargeting {
    pub can_target_air: bool,
    pub targets_buildings_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitLifetime {
    pub duration: f64,
    pub elapsed: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitDeployment {
    /// Time before the unit lands on the field; it cannot be targeted until this reaches 0.
    pub appearance_delay: f64,
    pub duration: f64,
    pub remaining: f64,
}

/// The `kind` discriminant of the TypeScript `TroopUnit | BuildingUnit` union.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnitKind {
    Troop,
    Building,
}

impl UnitKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            UnitKind::Troop => "troop",
            UnitKind::Building => "building",
        }
    }
}

/// A deployed troop or building.
///
/// TypeScript models this as `TroopUnit | BuildingUnit`; here `kind` carries the
/// discriminant and `movement` is `Some` exactly when `kind` is [`UnitKind::Troop`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    pub id: u32,
    pub side: Side,
    pub card_id: CardId,
    pub r#type: UnitType,
    pub lane: Lane,
    pub transform: UnitTransform,
    pub health: UnitHealth,
    pub collision: UnitCollision,
    pub combat: UnitCombat,
    pub targeting: UnitTargeting,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<UnitLifetime>,
    pub deployment: UnitDeployment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stun_remaining: Option<f64>,
    pub kind: UnitKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement: Option<UnitMovement>,
}

impl Unit {
    /// `unit.kind === "troop"`.
    #[must_use]
    pub fn is_troop(&self) -> bool {
        self.kind == UnitKind::Troop
    }

    /// `unit.kind === "building"`.
    #[must_use]
    pub fn is_building(&self) -> bool {
        self.kind == UnitKind::Building
    }

    /// `unit.kind === "troop" && unit.movement.isAir`.
    #[must_use]
    pub fn is_air_troop(&self) -> bool {
        self.is_troop() && self.movement.is_some_and(|movement| movement.is_air)
    }
}
