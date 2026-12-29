//! Projectiles and their impacts.

use super::constants::length;
use super::state::GameState;
use super::types::*;

impl GameState {
    /// Launches a projectile. Durations are clamped to at least 0.12 s.
    #[allow(clippy::too_many_arguments)]
    pub fn add_projectile(
        &mut self,
        side: Side,
        x: f64,
        y: f64,
        target_id: Option<EntityId>,
        target_x: f64,
        target_y: f64,
        damage: f64,
        splash_radius: f64,
        source: ProjectileSource,
        duration: f64,
        tower_damage_multiplier: f64,
    ) {
        let id = self.alloc_id();
        self.projectiles.push(Projectile {
            id,
            side,
            source,
            start_x: x,
            start_y: y,
            target_id,
            target_x,
            target_y,
            age: 0.0,
            duration: duration.max(0.12),
            damage,
            splash_radius,
            tower_damage_multiplier,
        });
    }

    /// Advances projectiles and resolves any that have landed.
    pub fn update_projectiles(&mut self, dt: f64) {
        for index in (0..self.projectiles.len()).rev() {
            self.projectiles[index].age += dt;
            let projectile = self.projectiles[index];

            let progress = (projectile.age / projectile.duration).min(1.0);
            if progress < 1.0 {
                continue;
            }

            if projectile.splash_radius > 0.0 {
                self.apply_splash(&projectile, projectile.target_x, projectile.target_y);
                self.add_splash_effect(&projectile);
            } else if let Some(target_id) = projectile.target_id {
                self.add_direct_impact_effect(&projectile);
                self.damage_target(target_id, projectile.damage);
            }

            self.projectiles.remove(index);
        }
    }

    /// Area damage: units take full damage, towers take the spell's tower multiplier.
    fn apply_splash(&mut self, projectile: &Projectile, x: f64, y: f64) {
        for index in 0..self.units.len() {
            let unit = self.units[index];
            if unit.side == projectile.side || unit.hp <= 0.0 || unit.appearance_delay > 0.0 {
                continue;
            }
            if length(unit.x - x, unit.y - y) <= projectile.splash_radius + unit.radius {
                self.damage_target(unit.id, projectile.damage);
            }
        }

        for index in 0..self.towers.len() {
            let tower = self.towers[index];
            if tower.side == projectile.side || tower.hp <= 0.0 {
                continue;
            }
            if length(tower.x - x, tower.y - y) <= projectile.splash_radius + tower.radius {
                let damage = (projectile.damage * projectile.tower_damage_multiplier).round();
                self.damage_target(tower.id, damage);
            }
        }
    }

    fn add_splash_effect(&mut self, projectile: &Projectile) {
        let (lifetime, style) = match projectile.source {
            ProjectileSource::Spell(CardId::BlazeOrb) => (0.82, EffectStyle::Blaze),
            ProjectileSource::Spell(CardId::RainOfDarts) => (0.94, EffectStyle::Darts),
            _ => (0.48, EffectStyle::Explosion),
        };
        self.push_effect(
            projectile.target_x,
            projectile.target_y,
            lifetime,
            projectile.splash_radius,
            style,
            Some(projectile.side),
        );
    }

    fn add_direct_impact_effect(&mut self, projectile: &Projectile) {
        let turret = projectile.source == ProjectileSource::Unit(UnitType::Turret);
        let (lifetime, radius, style) = if turret {
            (0.34, 20.0, EffectStyle::TurretImpact)
        } else {
            (0.26, 13.0, EffectStyle::ArrowImpact)
        };
        self.push_effect(
            projectile.target_x,
            projectile.target_y,
            lifetime,
            radius,
            style,
            Some(projectile.side),
        );
    }
}
