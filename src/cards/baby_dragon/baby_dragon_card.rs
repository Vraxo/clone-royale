use crate::game::types::{CardId, TroopCardDefinition};

use super::baby_dragon::BABY_DRAGON;

pub const BABY_DRAGON_CARD: TroopCardDefinition = TroopCardDefinition {
    id: CardId::BabyDragon,
    name: "Baby Dragon",
    cost: 4,
    deploy_time: Some(1.0),
    count: 1,
    unit: BABY_DRAGON,
};
