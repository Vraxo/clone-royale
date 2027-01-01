use serde::Serialize;

use super::building_card_definition::BuildingCardDefinition;
use super::card_definition_base::CardDefinitionBase;
use super::card_id::CardId;
use super::troop_card_definition::TroopCardDefinition;
use super::unit_definition::UnitDefinition;

/// `TroopCardDefinition | BuildingCardDefinition`: every card that spawns units.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "category", rename_all = "lowercase")]
pub enum UnitCardDefinition {
    Troop(TroopCardDefinition),
    Building(BuildingCardDefinition),
}

impl UnitCardDefinition {
    #[must_use]
    pub const fn count(&self) -> u32 {
        match self {
            UnitCardDefinition::Troop(card) => card.count,
            UnitCardDefinition::Building(card) => card.count,
        }
    }

    #[must_use]
    pub const fn unit(&self) -> UnitDefinition {
        match self {
            UnitCardDefinition::Troop(card) => UnitDefinition::Movable(card.unit),
            UnitCardDefinition::Building(card) => UnitDefinition::Stationary(card.unit),
        }
    }
}

impl CardDefinitionBase for UnitCardDefinition {
    fn id(&self) -> CardId {
        match self {
            UnitCardDefinition::Troop(card) => card.id,
            UnitCardDefinition::Building(card) => card.id,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            UnitCardDefinition::Troop(card) => card.name,
            UnitCardDefinition::Building(card) => card.name,
        }
    }

    fn cost(&self) -> u32 {
        match self {
            UnitCardDefinition::Troop(card) => card.cost,
            UnitCardDefinition::Building(card) => card.cost,
        }
    }

    fn deploy_time(&self) -> Option<f64> {
        match self {
            UnitCardDefinition::Troop(card) => card.deploy_time,
            UnitCardDefinition::Building(card) => card.deploy_time,
        }
    }
}
