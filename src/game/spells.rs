//! Instant spells. Projectile spells live in `projectiles.rs`.

use super::constants::length;
use super::state::GameState;
use super::types::*;

impl GameState {
    /// Jolt: instantly damages and stuns enemies in range, then leaves a visual effect.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_jolt(
        &mut self,
        side: Side,
        x: f64,
        y: f64,
        damage: f64,
        radius: f64,
        stun_duration: f64,
        tower_damage_multiplier: f64,
    ) {
        for index in 0..self.units.len() {
            let unit = self.units[index];
            if unit.side == side || unit.hp <= 0.0 || unit.appearance_delay > 0.0 {
                continue;
            }
            if length(unit.x - x, unit.y - y) > radius + unit.radius {
                continue;
            }

            self.damage_target(unit.id, damage);
            if self.units[index].hp > 0.0 {
                let current = self.units[index].stun_remaining;
                self.units[index].stun_remaining = current.max(stun_duration);
            }
        }

        for index in 0..self.towers.len() {
            let tower = self.towers[index];
            if tower.side == side || tower.hp <= 0.0 {
                continue;
            }
            if length(tower.x - x, tower.y - y) > radius + tower.radius {
                continue;
            }

            let tower_damage = (damage * tower_damage_multiplier).round();
            self.damage_target(tower.id, tower_damage);
            if self.towers[index].hp > 0.0 {
                let current = self.towers[index].stun_remaining;
                self.towers[index].stun_remaining = current.max(stun_duration);
            }
        }

        self.push_effect(x, y, 0.42, radius, EffectStyle::Jolt, Some(side));
    }
}
