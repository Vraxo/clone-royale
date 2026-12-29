//! Target selection. Functions return indices into `units` / `towers` so callers can re-read live state.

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
    ) -> Option<usize> {
        let mut nearest = None;
        let mut nearest_distance = detection_range;

        for (index, candidate) in self.units.iter().enumerate() {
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
                nearest = Some(index);
                nearest_distance = effective_distance;
            }
        }

        nearest
    }

    /// The enemy tower a unit marches on when no unit is in range: its lane's
    /// watchtower, or the keep when that watchtower is gone (or the nearer of the two).
    #[must_use]
    pub fn find_enemy_tower(&self, source: &Unit) -> Option<usize> {
        let enemy = source.side.other();
        let watchtower = self.towers.iter().position(|tower| {
            tower.side == enemy
                && tower.kind == TowerKind::Watchtower
                && tower.lane == Some(source.lane)
                && tower.hp > 0.0
        });
        let keep = self
            .towers
            .iter()
            .position(|tower| tower.side == enemy && tower.kind == TowerKind::Keep && tower.hp > 0.0);

        match (keep, watchtower) {
            (None, watchtower) => watchtower,
            (keep, None) => keep,
            (Some(keep_index), Some(watchtower_index)) => {
                let keep_tower = self.towers[keep_index];
                let watchtower_tower = self.towers[watchtower_index];
                let watchtower_distance =
                    length(watchtower_tower.x - source.x, watchtower_tower.y - source.y);
                let keep_distance = length(keep_tower.x - source.x, keep_tower.y - source.y);
                Some(if keep_distance < watchtower_distance {
                    keep_index
                } else {
                    watchtower_index
                })
            }
        }
    }
}
