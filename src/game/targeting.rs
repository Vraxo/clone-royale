//! Target selection (`src/game/targeting.ts`, `targets.ts`). Functions return
//! indices into `state.units` / `state.towers` so callers can mutate safely.

use super::state::GameState;
use super::types::{Side, Tower, Unit};

#[must_use]
pub fn distance(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = ax - bx;
    let dy = ay - by;
    (dx * dx + dy * dy).sqrt()
}

/// Nearest living, deployed enemy unit within `detection_range`.
/// With `buildings_only`, only enemy buildings qualify. With
/// `include_target_radius`, distance is measured to the target's edge.
#[must_use]
pub fn find_enemy_unit(
    state: &GameState,
    unit: &Unit,
    detection_range: f64,
    buildings_only: bool,
    include_target_radius: bool,
) -> Option<usize> {
    let mut nearest: Option<usize> = None;
    let mut nearest_distance = detection_range;

    for (index, candidate) in state.units.iter().enumerate() {
        if candidate.side == unit.side || !candidate.is_live() {
            continue;
        }
        if !candidate.has_appeared() {
            continue;
        }
        if buildings_only && !candidate.is_building {
            continue;
        }
        if !unit.can_target_air && candidate.is_air_troop() {
            continue;
        }

        let raw = distance(candidate.x, candidate.y, unit.x, unit.y);
        let effective = if include_target_radius {
            raw - candidate.radius
        } else {
            raw
        };
        if effective < nearest_distance {
            nearest = Some(index);
            nearest_distance = effective;
        }
    }

    nearest
}

/// The tower a unit walks toward: the lane's Princess Tower, or the King Tower
/// when it is closer or the Princess Tower has fallen.
#[must_use]
pub fn find_enemy_tower(state: &GameState, unit: &Unit) -> Option<usize> {
    let enemy = unit.side.other();
    let princess = state.towers.iter().position(|tower| {
        tower.side == enemy
            && tower.kind == super::types::TowerKind::Princess
            && tower.lane == Some(unit.lane)
            && tower.hp > 0.0
    });
    let king = state.towers.iter().position(|tower| {
        tower.side == enemy && tower.kind == super::types::TowerKind::King && tower.hp > 0.0
    });

    match (king, princess) {
        (None, princess) => princess,
        (king, None) => king,
        (Some(king_index), Some(princess_index)) => {
            let king_tower = &state.towers[king_index];
            let princess_tower = &state.towers[princess_index];
            let king_distance = distance(king_tower.x, king_tower.y, unit.x, unit.y);
            let princess_distance = distance(princess_tower.x, princess_tower.y, unit.x, unit.y);
            if king_distance < princess_distance {
                Some(king_index)
            } else {
                Some(princess_index)
            }
        }
    }
}

/// Nearest living, deployed enemy unit within a tower's range (edge to edge).
#[must_use]
pub fn find_tower_target(tower: &Tower, units: &[Unit]) -> Option<usize> {
    let mut nearest: Option<usize> = None;
    let mut nearest_distance = tower.range;

    for (index, unit) in units.iter().enumerate() {
        if unit.side == tower.side || !unit.is_live() || !unit.has_appeared() {
            continue;
        }
        let edge_distance = distance(unit.x, unit.y, tower.x, tower.y) - unit.radius;
        if edge_distance < nearest_distance {
            nearest_distance = edge_distance;
            nearest = Some(index);
        }
    }

    nearest
}

/// Helper for side-specific bookkeeping in the bot and HUD.
#[must_use]
pub fn is_enemy(unit_side: Side, other: Side) -> bool {
    unit_side != other
}
