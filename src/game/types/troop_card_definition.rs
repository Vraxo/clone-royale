use serde::Serialize;

use super::card_definition_base::CardDefinitionBase;
use super::card_id::CardId;
use super::unit_definition::MovableUnitDefinition;

/// A card with `category: "troop"`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TroopCardDefinition {
    pub id: CardId,
    pub name: &'static str,
    pub cost: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploy_time: Option<f64>,
    pub count: u32,
    pub unit: MovableUnitDefinition,
}

impl CardDefinitionBase for TroopCardDefinition {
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
