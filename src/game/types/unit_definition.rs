use serde::Serialize;

use super::unit::UnitType;
use super::unit_attack::UnitAttack;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct UnitIdentityDefinition {
    pub r#type: UnitType,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct UnitHealthDefinition {
    pub hp: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct UnitCollisionDefinition {
    pub radius: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mass: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitMovementDefinition {
    pub speed: f64,
    pub is_air: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formation: Option<UnitFormationDefinition>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitCombatDefinition {
    pub damage: f64,
    pub range: f64,
    pub attack_interval: f64,
    pub attack: UnitAttack,
    pub splash_radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitTargetingDefinition {
    pub can_target_air: bool,
    pub targets_buildings_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct UnitLifetimeDefinition {
    pub duration: f64,
}

/// `UnitFormationDefinition["pattern"]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FormationPattern {
    Paired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct UnitFormationDefinition {
    pub pattern: FormationPattern,
}

/// A unit that walks or flies: every troop.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct MovableUnitDefinition {
    pub identity: UnitIdentityDefinition,
    pub health: UnitHealthDefinition,
    pub collision: UnitCollisionDefinition,
    pub movement: UnitMovementDefinition,
    pub combat: UnitCombatDefinition,
    pub targeting: UnitTargetingDefinition,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<UnitLifetimeDefinition>,
}

/// A unit that never moves: every building.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct StationaryUnitDefinition {
    pub identity: UnitIdentityDefinition,
    pub health: UnitHealthDefinition,
    pub collision: UnitCollisionDefinition,
    pub combat: UnitCombatDefinition,
    pub targeting: UnitTargetingDefinition,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<UnitLifetimeDefinition>,
}

/// `MovableUnitDefinition | StationaryUnitDefinition`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum UnitDefinition {
    Movable(MovableUnitDefinition),
    Stationary(StationaryUnitDefinition),
}

impl UnitDefinition {
    #[must_use]
    pub const fn identity(&self) -> &UnitIdentityDefinition {
        match self {
            UnitDefinition::Movable(unit) => &unit.identity,
            UnitDefinition::Stationary(unit) => &unit.identity,
        }
    }

    #[must_use]
    pub const fn health(&self) -> &UnitHealthDefinition {
        match self {
            UnitDefinition::Movable(unit) => &unit.health,
            UnitDefinition::Stationary(unit) => &unit.health,
        }
    }

    #[must_use]
    pub const fn collision(&self) -> &UnitCollisionDefinition {
        match self {
            UnitDefinition::Movable(unit) => &unit.collision,
            UnitDefinition::Stationary(unit) => &unit.collision,
        }
    }

    /// `Some` for troops, `None` for buildings.
    #[must_use]
    pub const fn movement(&self) -> Option<&UnitMovementDefinition> {
        match self {
            UnitDefinition::Movable(unit) => Some(&unit.movement),
            UnitDefinition::Stationary(_) => None,
        }
    }

    #[must_use]
    pub const fn combat(&self) -> &UnitCombatDefinition {
        match self {
            UnitDefinition::Movable(unit) => &unit.combat,
            UnitDefinition::Stationary(unit) => &unit.combat,
        }
    }

    #[must_use]
    pub const fn targeting(&self) -> &UnitTargetingDefinition {
        match self {
            UnitDefinition::Movable(unit) => &unit.targeting,
            UnitDefinition::Stationary(unit) => &unit.targeting,
        }
    }

    #[must_use]
    pub const fn lifetime(&self) -> Option<&UnitLifetimeDefinition> {
        match self {
            UnitDefinition::Movable(unit) => unit.lifetime.as_ref(),
            UnitDefinition::Stationary(unit) => unit.lifetime.as_ref(),
        }
    }
}

impl From<MovableUnitDefinition> for UnitDefinition {
    fn from(unit: MovableUnitDefinition) -> UnitDefinition {
        UnitDefinition::Movable(unit)
    }
}

impl From<StationaryUnitDefinition> for UnitDefinition {
    fn from(unit: StationaryUnitDefinition) -> UnitDefinition {
        UnitDefinition::Stationary(unit)
    }
}
