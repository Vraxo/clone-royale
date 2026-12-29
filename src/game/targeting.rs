//! Target selection. Functions return entity ids; callers look up current state by id.

use super::constants::length;
use super::state::GameState;
use super::types::*;

impl GameState {
    /// Nearest living enemy unit within `detection_range` (centre-to-centre, or
    /// edge-to-centre when `include_target_radius`). Skips units still spawning.
    #[must_use]
    pub fn find_enemy_unit(
        &self,
        source: &Unit,
        detection_range: f64,
        buildings_only: bool,
        include_target_radius: bool,
    ) -> Option<EntityId> {
        let mut nearest = None;
        let mut nearest_distance = detection_range;

        for candidate in self.units.iter() {
            if candidate.side == source.side || candidate.hp <= 0.0 {
                continue;
            }
            if candidate.appearance_delay > 0.0 {
                continue;
            }
            if buildings_only && !candidate.is_building {
                continue;
            }
            if !source.can_target_air && !candidate.is_building && candidate.is_air {
                continue;
            }

            let distance = length(candidate.x - source.x, candidate.y - source.y);
            let effective_distance = if include_target_radius {
                distance - candidate.radius
            } else {
                distance
            };
            if effective_distance < nearest_distance {
                nearest = Some(candidate.id);
                nearest_distance = effective_distance;
            }
        }

        nearest
    }

    /// The enemy tower a unit marches on when no unit is in range: its lane's
    /// watchtower, or the keep when that watchtower is gone (or the nearer of the two).
    #[must_use]
    pub fn find_enemy_tower(&self, source: &Unit) -> Option<EntityId> {
        let enemy = source.side.other();
        let watchtower = self
            .towers
            .iter()
            .find(|tower| {
                tower.side == enemy
                    && tower.kind == TowerKind::Watchtower
                    && tower.lane == Some(source.lane)
                    && tower.hp > 0.0
            })
            .copied();
        let keep = self
            .towers
            .iter()
            .find(|tower| tower.side == enemy && tower.kind == TowerKind::Keep && tower.hp > 0.0)
            .copied();

        match (keep, watchtower) {
            (None, watchtower) => watchtower.map(|tower| tower.id),
            (keep, None) => keep.map(|tower| tower.id),
            (Some(keep_tower), Some(watchtower_tower)) => {
                let watchtower_distance =
                    length(watchtower_tower.x - source.x, watchtower_tower.y - source.y);
                let keep_distance = length(keep_tower.x - source.x, keep_tower.y - source.y);
                Some(if keep_distance < watchtower_distance {
                    keep_tower.id
                } else {
                    watchtower_tower.id
                })
            }
        }
    }
}
