use serde::Serialize;

use super::card_definition_base::CardDefinitionBase;
use super::card_id::CardId;

/// `SpellCardDefinition["effect"]["projectile"]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SpellProjectileDefinition {
    pub duration: f64,
}

/// `SpellCardDefinition["effect"]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpellEffectDefinition {
    pub damage: f64,
    pub radius: f64,
    pub tower_damage_multiplier: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projectile: Option<SpellProjectileDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stun_duration: Option<f64>,
}

/// A card with `category: "spell"`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpellCardDefinition {
    pub id: CardId,
    pub name: &'static str,
    pub cost: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploy_time: Option<f64>,
    pub effect: SpellEffectDefinition,
}

impl CardDefinitionBase for SpellCardDefinition {
    fn id(&self) -> CardId {
        self.id
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn cost(&self) -> u32 {
        self.cost
    }

    fn deploy_time(&self) -> Option<f64> {
        self.deploy_time
    }
}
