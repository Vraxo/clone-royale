use crate::game::types::{CardId, TroopCardDefinition};

use super::giant::GIANT;

pub const GIANT_CARD: TroopCardDefinition = TroopCardDefinition {
    id: CardId::Giant,
    name: "Giant",
    cost: 5,
    deploy_time: Some(1.0),
    count: 1,
    unit: GIANT,
};
