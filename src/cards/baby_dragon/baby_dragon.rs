use crate::game::types::{
    MovableUnitDefinition, UnitAttack, UnitCollisionDefinition, UnitCombatDefinition,
    UnitHealthDefinition, UnitIdentityDefinition, UnitMovementDefinition, UnitTargetingDefinition,
    UnitType,
};

pub const BABY_DRAGON: MovableUnitDefinition = MovableUnitDefinition {
    identity: UnitIdentityDefinition {
        r#type: UnitType::BabyDragon,
    },
    health: UnitHealthDefinition { hp: 850.0 },
    collision: UnitCollisionDefinition {
        radius: 17.0,
        mass: None,
    },
    movement: UnitMovementDefinition {
        speed: 45.0,
        is_air: true,
        formation: None,
    },
    combat: UnitCombatDefinition {
        damage: 88.0,
        range: 125.0,
        attack_interval: 1.4,
        attack: UnitAttack::Projectile { speed: 290.0 },
        splash_radius: 42.0,
    },
    targeting: UnitTargetingDefinition {
        can_target_air: true,
        targets_buildings_only: false,
    },
    lifetime: None,
};
