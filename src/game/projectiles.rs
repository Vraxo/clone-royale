//! Projectiles and visual effects (`src/game/projectiles.ts`, `effects.ts`).

use super::health::{apply_area_damage, damage_target, AreaDamage};
use super::state::GameState;
use super::types::{
    CardId, EffectStyle, EntityId, GameEvent, Projectile, ProjectileSource, Side, UnitType,
};

/// Arrows deal three volleys; each one is announced by a scheduled event.
pub const ARROW_VOLLEY_DELAYS: [f64; 3] = [0.0, 0.18, 0.36];
/// Shortest flight time, so even point-blank shots are visible.
pub const MIN_PROJECTILE_DURATION: f64 = 0.12;

/// Everything needed to launch a projectile. Named fields keep call sites readable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewProjectile {
    pub side: Side,
    pub x: f64,
    pub y: f64,
    pub target_id: Option<EntityId>,
    pub target_x: f64,
    pub target_y: f64,
    pub damage: f64,
    pub splash_radius: f64,
    pub source: ProjectileSource,
    pub duration: f64,
    pub tower_damage_multiplier: f64,
}

pub fn add_projectile(state: &mut GameState, spec: NewProjectile) {
    let id = state.allocate_id();
    state.projectiles.push(Projectile {
        id,
        side: spec.side,
        source: spec.source,
        start_x: spec.x,
        start_y: spec.y,
        target_id: spec.target_id,
        target_x: spec.target_x,
        target_y: spec.target_y,
        age: 0.0,
        duration: spec.duration.max(MIN_PROJECTILE_DURATION),
        damage: spec.damage,
        splash_radius: spec.splash_radius,
        tower_damage_multiplier: spec.tower_damage_multiplier,
    });
}

fn is_spell(source: ProjectileSource, card: CardId) -> bool {
    source == ProjectileSource::Spell(card)
}

fn add_splash_effect(state: &mut GameState, projectile: &Projectile) {
    let fireball = is_spell(projectile.source, CardId::Fireball);
    let arrows = is_spell(projectile.source, CardId::Arrows);
    let (lifetime, style) = if fireball {
        (0.82, EffectStyle::Fireball)
    } else if arrows {
        (0.94, EffectStyle::Arrows)
    } else {
        (0.48, EffectStyle::Explosion)
    };
    state.spawn_effect(
        projectile.target_x,
        projectile.target_y,
        lifetime,
        projectile.splash_radius,
        style,
        Some(projectile.side),
    );
}

fn add_direct_impact_effect(state: &mut GameState, projectile: &Projectile) {
    let cannon = projectile.source == ProjectileSource::Unit(UnitType::Cannon);
    let (lifetime, radius, style) = if cannon {
        (0.34, 20.0, EffectStyle::CannonImpact)
    } else {
        (0.26, 13.0, EffectStyle::ArrowImpact)
    };
    state.spawn_effect(
        projectile.target_x,
        projectile.target_y,
        lifetime,
        radius,
        style,
        Some(projectile.side),
    );
}

fn emit_impact_events(state: &mut GameState, projectile: &Projectile) {
    if is_spell(projectile.source, CardId::Fireball) {
        state.push_simulation_event(GameEvent::SpellExploded {
            side: projectile.side,
        });
    }

    if is_spell(projectile.source, CardId::Arrows) {
        for (volley_index, delay) in ARROW_VOLLEY_DELAYS.iter().enumerate() {
            state.schedule_event(
                *delay,
                GameEvent::ProjectileVolleyLanded {
                    volley_index: volley_index as u8,
                },
            );
        }
    }
}

/// Advances every projectile. Splash projectiles damage an area on landing;
/// direct projectiles damage their target.
pub fn update_projectiles(state: &mut GameState, dt: f64) {
    for index in (0..state.projectiles.len()).rev() {
        state.projectiles[index].age += dt;
        let projectile = state.projectiles[index];

        let progress = (projectile.age / projectile.duration).min(1.0);
        if progress < 1.0 {
            continue;
        }

        if projectile.splash_radius > 0.0 {
            emit_impact_events(state, &projectile);
            apply_area_damage(
                state,
                AreaDamage {
                    side: projectile.side,
                    x: projectile.target_x,
                    y: projectile.target_y,
                    radius: projectile.splash_radius,
                    unit_damage: projectile.damage,
                    tower_damage: (projectile.damage * projectile.tower_damage_multiplier).round(),
                    skip_air_troops: false,
                    stun_duration: None,
                },
            );
            add_splash_effect(state, &projectile);
        } else if let Some(target_id) = projectile.target_id {
            add_direct_impact_effect(state, &projectile);

            let unit_hp = state
                .unit_index(target_id)
                .map(|unit_index| state.units[unit_index].hp);
            let tower_hp = state
                .tower_index(target_id)
                .map(|tower_index| state.towers[tower_index].hp);

            if unit_hp.map_or(false, |hp| hp > projectile.damage) {
                state.push_simulation_event(GameEvent::ProjectileHit {
                    target_is_unit: true,
                    side: projectile.side,
                });
            } else if tower_hp.map_or(false, |hp| hp > projectile.damage) {
                state.push_simulation_event(GameEvent::ProjectileHit {
                    target_is_unit: false,
                    side: projectile.side,
                });
            }

            damage_target(state, target_id, projectile.damage);
        }

        state.projectiles.remove(index);
    }
}

/// Ages visual effects and drops the expired ones.
pub fn update_effects(state: &mut GameState, dt: f64) {
    for effect in state.effects.iter_mut() {
        effect.age += dt;
    }
    state.effects.retain(|effect| effect.age < effect.lifetime);
}
