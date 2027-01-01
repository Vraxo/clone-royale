use crate::game::types::{
    CardId, SpellCardDefinition, SpellEffectDefinition, SpellProjectileDefinition,
};

pub const ARROWS_CARD: SpellCardDefinition = SpellCardDefinition {
    id: CardId::Arrows,
    name: "Arrows",
    cost: 3,
    deploy_time: None,
    effect: SpellEffectDefinition {
        damage: 132.0,
        radius: 132.0,
        tower_damage_multiplier: 0.28,
        projectile: Some(SpellProjectileDefinition { duration: 0.36 }),
        stun_duration: None,
    },
};
