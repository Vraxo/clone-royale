//! Per-tick unit behaviour. Covers attacks, deployment and lifetimes.

use super::constants::length;
use super::movement::keep_ground_units_on_bridges;
use super::state::GameState;
use super::types::*;

/// A melee hit that lands after all units have acted this tick.
struct PendingMelee {
    target_id: EntityId,
    damage: f64,
    side: Side,
    x: f64,
    y: f64,
    splash_radius: f64,
    style: EffectStyle,
}

impl GameState {
    /// Advances every unit by `dt`. Melee damage resolves after all units have
    /// acted, so simultaneous attacks don't depend on array order.
    pub fn update_units(&mut self, dt: f64) {
        let mut pending: Vec<PendingMelee> = Vec::new();

        for index in 0..self.units.len() {
            let mut unit = self.units[index];
            if unit.hp <= 0.0 {
                continue;
            }
            self.step_unit(&mut unit, dt, &mut pending);
            self.units[index] = unit;
        }

        for attack in pending {
            self.push_effect(attack.x, attack.y, 0.28, 25.0, attack.style, Some(attack.side));

            if attack.splash_radius <= 0.0 {
                self.damage_target(attack.target_id, attack.damage);
                continue;
            }

            for index in 0..self.units.len() {
                let target = self.units[index];
                if target.side == attack.side || target.hp <= 0.0 {
                    continue;
                }
                if target.appearance_delay > 0.0 {
                    continue;
                }
                if !target.is_building && target.is_air {
                    continue;
                }
                let distance = length(target.x - attack.x, target.y - attack.y);
                if distance <= attack.splash_radius + target.radius {
                    self.damage_target(target.id, attack.damage);
                }
            }

            for index in 0..self.towers.len() {
                let tower = self.towers[index];
                if tower.side == attack.side || tower.hp <= 0.0 {
                    continue;
                }
                let distance = length(tower.x - attack.x, tower.y - attack.y);
                if distance <= attack.splash_radius + tower.radius {
                    self.damage_target(tower.id, attack.damage);
                }
            }
        }

        self.resolve_unit_collisions();
        keep_ground_units_on_bridges(&mut self.units);
    }

    fn step_unit(&mut self, unit: &mut Unit, dt: f64, pending: &mut Vec<PendingMelee>) {
        if self.update_unit_deployment(unit, dt) {
            return;
        }

        if unit.stun_remaining > 0.0 {
            unit.stun_remaining = (unit.stun_remaining - dt).max(0.0);
            return;
        }

        unit.attack_cooldown = (unit.attack_cooldown - dt).max(0.0);
        if update_unit_lifetime(unit, dt) {
            return;
        }

        if unit.is_building {
            if let Some(target_id) = self.find_enemy_unit(unit, unit.range, false, true) {
                if let Some(target) = self.unit_by_id(target_id) {
                    if unit.attack_cooldown <= 0.0 {
                        self.attack_unit(unit, target.id, target.x, target.y, pending);
                    }
                }
            }
            return;
        }

        let detection_range = (unit.range + 65.0).max(105.0);
        let enemy_id = self.find_enemy_unit(unit, detection_range, unit.targets_buildings_only, false);
        if let Some(enemy_id) = enemy_id {
            let Some(enemy) = self.unit_by_id(enemy_id) else {
                return;
            };
            let distance = length(enemy.x - unit.x, enemy.y - unit.y);
            if distance <= unit.range + enemy.radius {
                if unit.attack_cooldown <= 0.0 {
                    self.attack_unit(unit, enemy.id, enemy.x, enemy.y, pending);
                }
            } else {
                self.move_unit_toward_target(unit, enemy.x, enemy.y, dt, enemy.id);
            }
            return;
        }

        let Some(tower_id) = self.find_enemy_tower(unit) else {
            return;
        };
        let Some(tower) = self.tower_by_id(tower_id) else {
            return;
        };
        let tower_distance = length(tower.x - unit.x, tower.y - unit.y);
        if tower_distance <= unit.range + tower.radius {
            if unit.attack_cooldown <= 0.0 {
                self.attack_unit(unit, tower.id, tower.x, tower.y, pending);
            }
        } else {
            self.move_unit_toward_target(unit, tower.x, tower.y, dt, tower.id);
        }
    }

    /// Starts an attack: melee queues a hit, projectile units launch a missile.
    fn attack_unit(
        &mut self,
        unit: &mut Unit,
        target_id: EntityId,
        target_x: f64,
        target_y: f64,
        pending: &mut Vec<PendingMelee>,
    ) {
        unit.attack_cooldown = unit.attack_interval;

        match unit.attack {
            UnitAttack::Melee => {
                let style = match unit.unit_type {
                    UnitType::Whirlblade => EffectStyle::Spin,
                    UnitType::Bulwark => EffectStyle::Blunt,
                    _ => EffectStyle::Slash,
                };
                pending.push(PendingMelee {
                    target_id,
                    damage: unit.damage,
                    side: unit.side,
                    x: target_x,
                    y: target_y,
                    splash_radius: unit.splash_radius,
                    style,
                });
            }
            UnitAttack::Projectile { speed } => {
                let distance = length(target_x - unit.x, target_y - unit.y);
                self.add_projectile(
                    unit.side,
                    unit.x,
                    unit.y,
                    Some(target_id),
                    target_x,
                    target_y,
                    unit.damage,
                    unit.splash_radius,
                    ProjectileSource::Unit(unit.unit_type),
                    distance / speed,
                    1.0,
                );
            }
        }
    }

    /// Spawn-in animation. Returns `true` while the unit is still busy (cannot act).
    fn update_unit_deployment(&mut self, unit: &mut Unit, dt: f64) -> bool {
        if unit.appearance_delay > 0.0 {
            let remaining = (unit.appearance_delay - dt).max(0.0);
            unit.appearance_delay = remaining;
            if remaining <= 0.0 {
                let radius = (unit.radius * 2.2).max(22.0);
                self.push_effect(unit.x, unit.y, 0.62, radius, EffectStyle::Deployment, Some(unit.side));
            }
            return true;
        }

        if unit.deploy_remaining <= 0.0 {
            return false;
        }
        unit.deploy_remaining = (unit.deploy_remaining - dt).max(0.0);
        true
    }
}

/// Timed units (turrets) die when their lifetime runs out. Returns `true` if the unit expired.
fn update_unit_lifetime(unit: &mut Unit, dt: f64) -> bool {
    let Some(lifetime) = unit.lifetime.as_mut() else {
        return false;
    };
    lifetime.elapsed += dt;
    if lifetime.duration <= 0.0 || lifetime.elapsed < lifetime.duration {
        return false;
    }
    unit.hp = 0.0;
    true
}
