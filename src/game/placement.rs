//! Where cards may be played (`src/game/placement.ts`).

use super::cards::card_def;
use super::constants::{
    DESTROYED_TOWER_LANE_DEPTH, FIELD_HEIGHT, FIELD_WIDTH, RIVER_BOTTOM, RIVER_TOP,
};
use super::state::GameState;
use super::types::{CardId, Lane, Side, TowerKind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeploymentZone {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

impl DeploymentZone {
    #[must_use]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }
}

/// Spells may target anywhere this far inside the field edges.
pub const SPELL_EDGE_MARGIN: f64 = 12.0;

/// Deployment zones for a troop or building of the given radius. The main
/// half is always available; each destroyed enemy Princess Tower also opens a
/// pocket in its lane.
#[must_use]
pub fn ground_deployment_zones(state: &GameState, side: Side, radius: f64) -> Vec<DeploymentZone> {
    let blue = side == Side::Blue;
    let min_x = radius + 12.0;
    let max_x = FIELD_WIDTH - radius - 12.0;
    let own_min_y = if blue {
        RIVER_BOTTOM + radius + 8.0
    } else {
        radius + 12.0
    };
    let own_max_y = if blue {
        FIELD_HEIGHT - radius - 12.0
    } else {
        RIVER_TOP - radius - 8.0
    };

    let mut zones = vec![DeploymentZone {
        min_x,
        max_x,
        min_y: own_min_y,
        max_y: own_max_y,
    }];

    for lane in [Lane::Left, Lane::Right] {
        let pocket_unlocked = state.towers.iter().any(|tower| {
            tower.side != side
                && tower.kind == TowerKind::Princess
                && tower.lane == Some(lane)
                && tower.hp <= 0.0
        });
        if !pocket_unlocked {
            continue;
        }

        let left_lane = lane == Lane::Left;
        zones.push(DeploymentZone {
            min_x: if left_lane { min_x } else { FIELD_WIDTH / 2.0 },
            max_x: if left_lane { FIELD_WIDTH / 2.0 } else { max_x },
            min_y: if blue {
                RIVER_TOP - DESTROYED_TOWER_LANE_DEPTH + radius
            } else {
                own_min_y
            },
            max_y: if blue {
                own_max_y
            } else {
                RIVER_BOTTOM + DESTROYED_TOWER_LANE_DEPTH - radius
            },
        });
    }

    zones
        .into_iter()
        .filter(|zone| zone.min_x <= zone.max_x && zone.min_y <= zone.max_y)
        .collect()
}

/// Whether `card_id` could be played at (x, y) right now.
#[must_use]
pub fn can_place_card(state: &GameState, side: Side, card_id: CardId, x: f64, y: f64) -> bool {
    let card = card_def(card_id);
    let runtime = state.side(side);
    if !runtime.hand.contains(&card_id) || runtime.elixir < card.cost {
        return false;
    }
    if !x.is_finite() || !y.is_finite() {
        return false;
    }

    if card.is_spell() {
        return x >= SPELL_EDGE_MARGIN
            && x <= FIELD_WIDTH - SPELL_EDGE_MARGIN
            && y >= SPELL_EDGE_MARGIN
            && y <= FIELD_HEIGHT - SPELL_EDGE_MARGIN;
    }

    let radius = card.unit().map_or(0.0, |unit| unit.radius);
    ground_deployment_zones(state, side, radius)
        .iter()
        .any(|zone| zone.contains(x, y))
}
