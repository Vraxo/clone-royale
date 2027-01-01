use crate::game::types::{
    StationaryUnitDefinition, UnitAttack, UnitCollisionDefinition, UnitCombatDefinition,
    UnitHealthDefinition, UnitIdentityDefinition, UnitLifetimeDefinition, UnitTargetingDefinition,
    UnitType,
};

pub const CANNON: StationaryUnitDefinition = StationaryUnitDefinition {
    identity: UnitIdentityDefinition {
        r#type: UnitType::Cannon,
    },
    health: UnitHealthDefinition { hp: 1050.0 },
    collision: UnitCollisionDefinition {
        radius: 15.0,
        mass: None,
    },
    combat: UnitCombatDefinition {
        damage: 78.0,
        range: 185.0,
        attack_interval: 1.05,
        attack: UnitAttack::Projectile { speed: 430.0 },
        splash_radius: 0.0,
    },
    targeting: UnitTargetingDefinition {
        can_target_air: false,
        targets_buildings_only: false,
    },
    lifetime: Some(UnitLifetimeDefinition { duration: 32.0 }),
};
