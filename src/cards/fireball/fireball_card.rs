use crate::game::types::{
    CardId, SpellCardDefinition, SpellEffectDefinition, SpellProjectileDefinition,
};

pub const FIREBALL_CARD: SpellCardDefinition = SpellCardDefinition {
    id: CardId::Fireball,
    name: "Fireball",
    cost: 4,
    deploy_time: None,
    effect: SpellEffectDefinition {
        damage: 325.0,
        radius: 92.0,
        tower_damage_multiplier: 0.28,
        projectile: Some(SpellProjectileDefinition { duration: 0.55 }),
        stun_duration: None,
    },
};
