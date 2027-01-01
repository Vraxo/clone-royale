use crate::game::types::{
    MovableUnitDefinition, UnitAttack, UnitCollisionDefinition, UnitCombatDefinition,
    UnitHealthDefinition, UnitIdentityDefinition, UnitMovementDefinition, UnitTargetingDefinition,
    UnitType,
};

pub const SKELETON: MovableUnitDefinition = MovableUnitDefinition {
    identity: UnitIdentityDefinition {
        r#type: UnitType::Skeleton,
    },
    health: UnitHealthDefinition { hp: 115.0 },
    collision: UnitCollisionDefinition {
        radius: 7.0,
        mass: Some(0.5),
    },
    movement: UnitMovementDefinition {
        speed: 45.0,
        is_air: false,
        formation: None,
    },
    combat: UnitCombatDefinition {
        damage: 54.0,
        range: 21.0,
        attack_interval: 1.05,
        attack: UnitAttack::Melee,
        splash_radius: 0.0,
    },
    targeting: UnitTargetingDefinition {
        can_target_air: false,
        targets_buildings_only: false,
    },
    lifetime: None,
};
