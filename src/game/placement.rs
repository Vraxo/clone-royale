use super::cards::card_by_id;
use super::state::{ARENA_TILE_SIZE, FIELD_HEIGHT, FIELD_WIDTH, RIVER_BOTTOM, RIVER_TOP};
use super::targets::Point;
use super::types::{CardDefinition, CardDefinitionBase, CardId, GameState, Lane, Side, TowerKind};

const DESTROYED_TOWER_LANE_DEPTH: f64 = 9.0 * ARENA_TILE_SIZE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeploymentZone {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

#[must_use]
pub fn snap_to_arena_tile(point: Point) -> Point {
    let half_tile = ARENA_TILE_SIZE / 2.0;
    Point {
        x: half_tile.max(
            (FIELD_WIDTH - half_tile)
                .min((point.x / ARENA_TILE_SIZE).floor() * ARENA_TILE_SIZE + half_tile),
        ),
        y: half_tile.max(
            (FIELD_HEIGHT - half_tile)
                .min((point.y / ARENA_TILE_SIZE).floor() * ARENA_TILE_SIZE + half_tile),
        ),
    }
}

#[must_use]
pub fn get_ground_deployment_zones(
    state: &GameState,
    side: Side,
    radius: f64,
) -> Vec<DeploymentZone> {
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

    for lane in Lane::ALL {
        let pocket_unlocked = state.towers.iter().any(|tower| {
            tower.side != side
                && tower.kind == TowerKind::Princess
                && tower.lane == lane
                && tower.hp <= 0.0
        });
        if !pocket_unlocked {
            continue;
        }

        let is_left_lane = lane == Lane::Left;
        zones.push(DeploymentZone {
            min_x: if is_left_lane {
                min_x
            } else {
                FIELD_WIDTH / 2.0
            },
            max_x: if is_left_lane {
                FIELD_WIDTH / 2.0
            } else {
                max_x
            },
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

    zones.retain(|zone| zone.min_x <= zone.max_x && zone.min_y <= zone.max_y);
    zones
}

#[must_use]
pub fn can_place_card(state: &GameState, side: Side, card_id: CardId, x: f64, y: f64) -> bool {
    let card = card_by_id(card_id);
    let runtime = &state.sides[side];
    if !runtime.hand.contains(&card_id) || runtime.elixir < f64::from(card.cost()) {
        return false;
    }
    if !x.is_finite() || !y.is_finite() {
        return false;
    }

    let radius = match card {
        CardDefinition::Spell(_) => {
            return (12.0..=FIELD_WIDTH - 12.0).contains(&x)
                && (12.0..=FIELD_HEIGHT - 12.0).contains(&y);
        }
        CardDefinition::Troop(card) => card.unit.collision.radius,
        CardDefinition::Building(card) => card.unit.collision.radius,
    };

    get_ground_deployment_zones(state, side, radius)
        .iter()
        .any(|zone| x >= zone.min_x && x <= zone.max_x && y >= zone.min_y && y <= zone.max_y)
}
