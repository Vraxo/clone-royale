use crate::game::types::{CardId, TroopCardDefinition};

use super::valkyrie::VALKYRIE;

pub const VALKYRIE_CARD: TroopCardDefinition = TroopCardDefinition {
    id: CardId::Valkyrie,
    name: "Valkyrie",
    cost: 4,
    deploy_time: Some(1.0),
    count: 1,
    unit: VALKYRIE,
};
