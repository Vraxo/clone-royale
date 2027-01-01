use crate::game::types::{
    MovableUnitDefinition, UnitAttack, UnitCollisionDefinition, UnitCombatDefinition,
    UnitHealthDefinition, UnitIdentityDefinition, UnitMovementDefinition, UnitTargetingDefinition,
    UnitType,
};

pub const VALKYRIE: MovableUnitDefinition = MovableUnitDefinition {
    identity: UnitIdentityDefinition {
        r#type: UnitType::Valkyrie,
    },
    health: UnitHealthDefinition { hp: 1400.0 },
    collision: UnitCollisionDefinition {
        radius: 16.0,
        mass: Some(46.0),
    },
    movement: UnitMovementDefinition {
        speed: 30.0,
        is_air: false,
        formation: None,
    },
    combat: UnitCombatDefinition {
        damage: 120.0,
        range: 27.0,
        attack_interval: 1.35,
        attack: UnitAttack::Melee,
        splash_radius: 42.0,
    },
    targeting: UnitTargetingDefinition {
        can_target_air: false,
        targets_buildings_only: false,
    },
    lifetime: None,
};
