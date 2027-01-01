use serde::Serialize;

use super::building_card_definition::BuildingCardDefinition;
use super::card_definition_base::CardDefinitionBase;
use super::card_id::CardId;
use super::spell_card_definition::SpellCardDefinition;
use super::troop_card_definition::TroopCardDefinition;
use super::unit_card_definition::UnitCardDefinition;

/// `CardDefinition["category"]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CardCategory {
    Troop,
    Building,
    Spell,
}

impl CardCategory {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            CardCategory::Troop => "troop",
            CardCategory::Building => "building",
            CardCategory::Spell => "spell",
        }
    }
}

/// `TroopCardDefinition | BuildingCardDefinition | SpellCardDefinition`,
/// discriminated by `category`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "category", rename_all = "lowercase")]
pub enum CardDefinition {
    Troop(TroopCardDefinition),
    Building(BuildingCardDefinition),
    Spell(SpellCardDefinition),
}

impl CardDefinition {
    #[must_use]
    pub const fn category(&self) -> CardCategory {
        match self {
            CardDefinition::Troop(_) => CardCategory::Troop,
            CardDefinition::Building(_) => CardCategory::Building,
            CardDefinition::Spell(_) => CardCategory::Spell,
        }
    }

    /// The troop or building definition, or `None` for spells.
    #[must_use]
    pub const fn as_unit_card(&self) -> Option<UnitCardDefinition> {
        match self {
            CardDefinition::Troop(card) => Some(UnitCardDefinition::Troop(*card)),
            CardDefinition::Building(card) => Some(UnitCardDefinition::Building(*card)),
            CardDefinition::Spell(_) => None,
        }
    }

    /// The spell definition, or `None` for troops and buildings.
    #[must_use]
    pub const fn as_spell_card(&self) -> Option<&SpellCardDefinition> {
        match self {
            CardDefinition::Spell(card) => Some(card),
            CardDefinition::Troop(_) | CardDefinition::Building(_) => None,
        }
    }
}

impl CardDefinitionBase for CardDefinition {
    fn id(&self) -> CardId {
        match self {
            CardDefinition::Troop(card) => card.id,
            CardDefinition::Building(card) => card.id,
            CardDefinition::Spell(card) => card.id,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            CardDefinition::Troop(card) => card.name,
            CardDefinition::Building(card) => card.name,
            CardDefinition::Spell(card) => card.name,
        }
    }

    fn cost(&self) -> u32 {
        match self {
            CardDefinition::Troop(card) => card.cost,
            CardDefinition::Building(card) => card.cost,
            CardDefinition::Spell(card) => card.cost,
        }
    }

    fn deploy_time(&self) -> Option<f64> {
        match self {
            CardDefinition::Troop(card) => card.deploy_time,
            CardDefinition::Building(card) => card.deploy_time,
            CardDefinition::Spell(card) => card.deploy_time,
        }
    }
}
