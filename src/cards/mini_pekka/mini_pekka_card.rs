use crate::game::types::{CardId, TroopCardDefinition};

use super::mini_pekka::MINI_PEKKA;

pub const MINI_PEKKA_CARD: TroopCardDefinition = TroopCardDefinition {
    id: CardId::MiniPekka,
    name: "Mini P.E.K.K.A",
    cost: 4,
    deploy_time: Some(1.0),
    count: 1,
    unit: MINI_PEKKA,
};
