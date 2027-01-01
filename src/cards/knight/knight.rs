use crate::game::types::{
    MovableUnitDefinition, UnitAttack, UnitCollisionDefinition, UnitCombatDefinition,
    UnitHealthDefinition, UnitIdentityDefinition, UnitMovementDefinition, UnitTargetingDefinition,
    UnitType,
};

pub const KNIGHT: MovableUnitDefinition = MovableUnitDefinition {
    identity: UnitIdentityDefinition {
        r#type: UnitType::Knight,
    },
    health: UnitHealthDefinition { hp: 1120.0 },
    collision: UnitCollisionDefinition {
        radius: 14.0,
        mass: Some(38.0),
    },
    movement: UnitMovementDefinition {
        speed: 30.0,
        is_air: false,
        formation: None,
    },
    combat: UnitCombatDefinition {
        damage: 112.0,
        range: 25.0,
        attack_interval: 1.15,
        attack: UnitAttack::Melee,
        splash_radius: 0.0,
    },
    targeting: UnitTargetingDefinition {
        can_target_air: false,
        targets_buildings_only: false,
    },
    lifetime: None,
};
