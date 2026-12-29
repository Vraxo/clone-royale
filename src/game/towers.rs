//! Tower fire.

use super::constants::length;
use super::state::GameState;
use super::types::*;

impl GameState {
    /// Watchtowers fire from the start. A keep stays dormant until one of its
    /// watchtowers falls or it is struck.
    pub fn update_towers(&mut self, dt: f64) {
        for index in 0..self.towers.len() {
            let mut tower = self.towers[index];
            if tower.hp <= 0.0 {
                continue;
            }
            self.step_tower(&mut tower, dt);
            self.towers[index] = tower;
        }
    }

    fn step_tower(&mut self, tower: &mut Tower, dt: f64) {
        if tower.stun_remaining > 0.0 {
            tower.stun_remaining = (tower.stun_remaining - dt).max(0.0);
            return;
        }

        if tower.kind == TowerKind::Keep {
            let watchtower_destroyed = self.towers.iter().any(|candidate| {
                candidate.side == tower.side
                    && candidate.kind == TowerKind::Watchtower
                    && candidate.hp <= 0.0
            });
            let keep_damaged = tower.hp < tower.max_hp;
            if !watchtower_destroyed && !keep_damaged {
                return;
            }
        }

        tower.attack_cooldown = (tower.attack_cooldown - dt).max(0.0);
        if tower.attack_cooldown > 0.0 {
            return;
        }

        let Some(target_id) = self.find_tower_target(tower) else {
            return;
        };
        let Some(target) = self.unit_by_id(target_id) else {
            return;
        };
        let nearest_distance = length(target.x - tower.x, target.y - tower.y) - target.radius;

        tower.attack_cooldown = tower.attack_interval;
        self.add_projectile(
            tower.side,
            tower.x,
            tower.y,
            Some(target.id),
            target.x,
            target.y,
            tower.damage,
            0.0,
            ProjectileSource::Tower(tower.kind),
            nearest_distance / 480.0,
            1.0,
        );
    }

    /// Nearest living enemy unit within the tower's range (edge-to-centre).
    fn find_tower_target(&self, tower: &Tower) -> Option<EntityId> {
        let mut nearest = None;
        let mut nearest_distance = tower.range;

        for unit in self.units.iter() {
            if unit.side == tower.side || unit.hp <= 0.0 || unit.appearance_delay > 0.0 {
                continue;
            }
            let distance = length(unit.x - tower.x, unit.y - tower.y) - unit.radius;
            if distance < nearest_distance {
                nearest_distance = distance;
                nearest = Some(unit.id);
            }
        }

        nearest
    }
}
