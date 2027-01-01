use crate::game::types::{CardId, TroopCardDefinition};

use super::knight::KNIGHT;

pub const KNIGHT_CARD: TroopCardDefinition = TroopCardDefinition {
    id: CardId::Knight,
    name: "Knight",
    cost: 3,
    deploy_time: Some(1.0),
    count: 1,
    unit: KNIGHT,
};
