use super::state::other_side;
use super::targets::{distance_between, has_appeared, is_live_unit, target_radius};
use super::types::{GameState, Tower, TowerKind, Unit};

/// The nearest live, landed enemy unit within `detection_range`.
///
/// `buildings_only` restricts candidates to buildings; `include_target_radius`
/// measures to the candidate's edge instead of its centre.
#[must_use]
pub fn find_enemy_unit<'a>(
    state: &'a GameState,
    unit: &Unit,
    detection_range: f64,
    buildings_only: bool,
    include_target_radius: bool,
) -> Option<&'a Unit> {
    let mut nearest: Option<&Unit> = None;
    let mut nearest_distance = detection_range;

    for candidate in &state.units {
        if candidate.side == unit.side || !is_live_unit(candidate) {
            continue;
        }
        if !has_appeared(candidate) {
            continue;
        }
        if buildings_only && !candidate.is_building() {
            continue;
        }
        if !unit.targeting.can_target_air && candidate.is_air_troop() {
            continue;
        }

        let distance = distance_between(candidate.transform, unit.transform);
        let effective_distance = distance
            - if include_target_radius {
                target_radius(candidate)
            } else {
                0.0
            };
        if effective_distance < nearest_distance {
            nearest = Some(candidate);
            nearest_distance = effective_distance;
        }
    }

    nearest
}

#[must_use]
pub fn find_enemy_tower<'a>(state: &'a GameState, unit: &Unit) -> Option<&'a Tower> {
    let enemy_side = other_side(unit.side);
    let princess = state.towers.iter().find(|tower| {
        tower.side == enemy_side
            && tower.kind == TowerKind::Princess
            && tower.lane == unit.lane
            && tower.hp > 0.0
    });
    let king = state
        .towers
        .iter()
        .find(|tower| tower.side == enemy_side && tower.kind == TowerKind::King && tower.hp > 0.0);

    let Some(king) = king else {
        return princess;
    };
    let Some(princess) = princess else {
        return Some(king);
    };

    let princess_distance = distance_between(princess, unit.transform);
    let king_distance = distance_between(king, unit.transform);

    if king_distance < princess_distance {
        Some(king)
    } else {
        Some(princess)
    }
}

/// The nearest live, landed enemy unit whose edge is inside the tower's range.
#[must_use]
pub fn find_tower_target<'a>(tower: &Tower, units: &'a [Unit]) -> Option<&'a Unit> {
    let mut nearest: Option<&Unit> = None;
    let mut nearest_distance = tower.range;

    for unit in units {
        if unit.side == tower.side || !is_live_unit(unit) {
            continue;
        }
        if !has_appeared(unit) {
            continue;
        }

        let distance = distance_between(unit.transform, tower) - target_radius(unit);
        if distance < nearest_distance {
            nearest_distance = distance;
            nearest = Some(unit);
        }
    }

    nearest
}
