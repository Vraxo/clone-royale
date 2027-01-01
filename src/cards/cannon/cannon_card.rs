use crate::game::types::{BuildingCardDefinition, CardId};

use super::cannon::CANNON;

pub const CANNON_CARD: BuildingCardDefinition = BuildingCardDefinition {
    id: CardId::Cannon,
    name: "Cannon",
    cost: 3,
    deploy_time: Some(1.0),
    count: 1,
    unit: CANNON,
};
