use crate::game::types::{
    MovableUnitDefinition, UnitAttack, UnitCollisionDefinition, UnitCombatDefinition,
    UnitHealthDefinition, UnitIdentityDefinition, UnitMovementDefinition, UnitTargetingDefinition,
    UnitType,
};

pub const MINI_PEKKA: MovableUnitDefinition = MovableUnitDefinition {
    identity: UnitIdentityDefinition {
        r#type: UnitType::MiniPekka,
    },
    health: UnitHealthDefinition { hp: 900.0 },
    collision: UnitCollisionDefinition {
        radius: 14.0,
        mass: None,
    },
    movement: UnitMovementDefinition {
        speed: 45.0,
        is_air: false,
        formation: None,
    },
    combat: UnitCombatDefinition {
        damage: 245.0,
        range: 27.0,
        attack_interval: 1.45,
        attack: UnitAttack::Melee,
        splash_radius: 0.0,
    },
    targeting: UnitTargetingDefinition {
        can_target_air: false,
        targets_buildings_only: false,
    },
    lifetime: None,
};
