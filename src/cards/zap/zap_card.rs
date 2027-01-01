use crate::game::types::{CardId, SpellCardDefinition, SpellEffectDefinition};

pub const ZAP_CARD: SpellCardDefinition = SpellCardDefinition {
    id: CardId::Zap,
    name: "Zap",
    cost: 2,
    deploy_time: None,
    effect: SpellEffectDefinition {
        damage: 100.0,
        radius: 92.0,
        tower_damage_multiplier: 0.28,
        projectile: None,
        stun_duration: Some(0.5),
    },
};
