//! Where cards may be played. Deployment zones and placement checks.

use super::cards::{card_def, CardKind};
use super::constants::*;
use super::state::GameState;
use super::types::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeploymentZone {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

impl DeploymentZone {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }
}

/// Snaps a point to the centre of its 30×30 arena tile, clamped to the field.
#[must_use]
pub fn snap_to_arena_tile(x: f64, y: f64) -> (f64, f64) {
    let half = ARENA_TILE_SIZE / 2.0;
    let snapped_x = ((x / ARENA_TILE_SIZE).floor() * ARENA_TILE_SIZE + half)
        .min(FIELD_WIDTH - half)
        .max(half);
    let snapped_y = ((y / ARENA_TILE_SIZE).floor() * ARENA_TILE_SIZE + half)
        .min(FIELD_HEIGHT - half)
        .max(half);
    (snapped_x, snapped_y)
}

impl GameState {
    /// Own-half deployment zones, plus a pocket per lane whose enemy watchtower has fallen.
    #[must_use]
    pub fn ground_deployment_zones(&self, side: Side, radius: f64) -> Vec<DeploymentZone> {
        let min_x = radius + 12.0;
        let max_x = FIELD_WIDTH - radius - 12.0;
        let own_min_y = if side == Side::Blue {
            RIVER_BOTTOM + radius + 8.0
        } else {
            radius + 12.0
        };
        let own_max_y = if side == Side::Blue {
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
            let pocket_unlocked = self.towers.iter().any(|tower| {
                tower.side != side
                    && tower.kind == TowerKind::Watchtower
                    && tower.lane == Some(lane)
                    && tower.hp <= 0.0
            });
            if !pocket_unlocked {
                continue;
            }

            let is_left = lane == Lane::Left;
            zones.push(DeploymentZone {
                min_x: if is_left { min_x } else { FIELD_WIDTH / 2.0 },
                max_x: if is_left { FIELD_WIDTH / 2.0 } else { max_x },
                min_y: if side == Side::Blue {
                    RIVER_TOP - DESTROYED_TOWER_LANE_DEPTH + radius
                } else {
                    own_min_y
                },
                max_y: if side == Side::Blue {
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

    /// Whether `card_id` can be played by `side` at `(x, y)` right now.
    #[must_use]
    pub fn can_place_card(&self, side: Side, card_id: CardId, x: f64, y: f64) -> bool {
        let card = card_def(card_id);
        let runtime = self.side(side);
        if !runtime.hand.contains(&card_id) || runtime.energy < (card.cost as f64) {
            return false;
        }
        if !x.is_finite() || !y.is_finite() {
            return false;
        }

        match card.kind {
            CardKind::Spell(_) => x >= 12.0 && x <= FIELD_WIDTH - 12.0 && y >= 12.0 && y <= FIELD_HEIGHT - 12.0,
            CardKind::Troop(unit) | CardKind::Building(unit) => self
                .ground_deployment_zones(side, unit.radius)
                .iter()
                .any(|zone| zone.contains(x, y)),
        }
    }
}
