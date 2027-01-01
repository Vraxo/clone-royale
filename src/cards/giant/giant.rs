use crate::game::types::{
    MovableUnitDefinition, UnitAttack, UnitCollisionDefinition, UnitCombatDefinition,
    UnitHealthDefinition, UnitIdentityDefinition, UnitMovementDefinition, UnitTargetingDefinition,
    UnitType,
};

pub const GIANT: MovableUnitDefinition = MovableUnitDefinition {
    identity: UnitIdentityDefinition {
        r#type: UnitType::Giant,
    },
    health: UnitHealthDefinition { hp: 1850.0 },
    collision: UnitCollisionDefinition {
        radius: 22.0,
        mass: Some(100.0),
    },
    movement: UnitMovementDefinition {
        speed: 22.5,
        is_air: false,
        formation: None,
    },
    combat: UnitCombatDefinition {
        damage: 125.0,
        range: 27.0,
        attack_interval: 1.55,
        attack: UnitAttack::Melee,
        splash_radius: 0.0,
    },
    targeting: UnitTargetingDefinition {
        can_target_air: false,
        targets_buildings_only: true,
    },
    lifetime: None,
};
