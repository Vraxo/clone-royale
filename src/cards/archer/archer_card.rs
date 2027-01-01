use crate::game::types::{CardId, TroopCardDefinition};

use super::archer::ARCHER;

pub const ARCHERS_CARD: TroopCardDefinition = TroopCardDefinition {
    id: CardId::Archers,
    name: "Archers",
    cost: 3,
    deploy_time: Some(1.0),
    count: 2,
    unit: ARCHER,
};
