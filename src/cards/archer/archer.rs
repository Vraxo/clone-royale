use crate::game::types::{
    FormationPattern, MovableUnitDefinition, UnitAttack, UnitCollisionDefinition,
    UnitCombatDefinition, UnitFormationDefinition, UnitHealthDefinition, UnitIdentityDefinition,
    UnitMovementDefinition, UnitTargetingDefinition, UnitType,
};

pub const ARCHER: MovableUnitDefinition = MovableUnitDefinition {
    identity: UnitIdentityDefinition {
        r#type: UnitType::Archer,
    },
    health: UnitHealthDefinition { hp: 285.0 },
    collision: UnitCollisionDefinition {
        radius: 10.0,
        mass: None,
    },
    movement: UnitMovementDefinition {
        speed: 30.0,
        is_air: false,
        formation: Some(UnitFormationDefinition {
            pattern: FormationPattern::Paired,
        }),
    },
    combat: UnitCombatDefinition {
        damage: 48.0,
        range: 155.0,
        attack_interval: 1.15,
        attack: UnitAttack::Projectile { speed: 430.0 },
        splash_radius: 0.0,
    },
    targeting: UnitTargetingDefinition {
        can_target_air: true,
        targets_buildings_only: false,
    },
    lifetime: None,
};
