use crate::game::types::{CardId, TroopCardDefinition};

use super::skeleton::SKELETON;

pub const SKELETON_ARMY_CARD: TroopCardDefinition = TroopCardDefinition {
    id: CardId::SkeletonArmy,
    name: "Skeleton Army",
    cost: 3,
    deploy_time: Some(1.0),
    count: 15,
    unit: SKELETON,
};
