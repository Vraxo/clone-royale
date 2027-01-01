use super::area_damage::{apply_area_damage, AreaDamage};
use super::effects::{spawn_effect, NewEffect};
use super::health::damage_target;
use super::math::round;
use super::scheduled_game_events::schedule_game_event;
use super::types::{
    CardId, EffectStyle, GameEvent, GameState, Projectile, ProjectileSource, Side, TargetKind,
    UnitType,
};

const ARROW_VOLLEY_DELAYS: [f64; 3] = [0.0, 0.18, 0.36];

fn is_spell_from(source: ProjectileSource, card_id: CardId) -> bool {
    matches!(source, ProjectileSource::Spell { card_id: source_card } if source_card == card_id)
}

#[allow(clippy::too_many_arguments)]
pub fn add_projectile(
    state: &mut GameState,
    side: Side,
    x: f64,
    y: f64,
    target_id: Option<u32>,
    target_x: f64,
    target_y: f64,
    damage: f64,
    splash_radius: f64,
    source: ProjectileSource,
    duration: f64,
    tower_damage_multiplier: f64,
) {
    let id = state.next_id;
    state.next_id += 1;
    state.projectiles.push(Projectile {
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

fn add_splash_effect(state: &mut GameState, projectile: &Projectile) {
    let fireball = is_spell_from(projectile.source, CardId::Fireball);
    let arrows = is_spell_from(projectile.source, CardId::Arrows);
    spawn_effect(
        state,
        NewEffect {
            x: projectile.target_x,
            y: projectile.target_y,
            lifetime: if fireball {
                0.82
            } else if arrows {
                0.94
            } else {
                0.48
            },
            radius: projectile.splash_radius,
            side: Some(projectile.side),
            style: if fireball {
                EffectStyle::Fireball
            } else if arrows {
                EffectStyle::Arrows
            } else {
                EffectStyle::Explosion
            },
        },
    );
}

fn add_direct_impact_effect(state: &mut GameState, projectile: &Projectile) {
    let cannon = projectile.source
        == ProjectileSource::Unit {
            unit_type: UnitType::Cannon,
        };
    spawn_effect(
        state,
        NewEffect {
            x: projectile.target_x,
            y: projectile.target_y,
            lifetime: if cannon { 0.34 } else { 0.26 },
            radius: if cannon { 20.0 } else { 13.0 },
            side: Some(projectile.side),
            style: if cannon {
                EffectStyle::CannonImpact
            } else {
                EffectStyle::ArrowImpact
            },
        },
    );
}

fn emit_impact_events(state: &mut GameState, projectile: &Projectile) {
    if is_spell_from(projectile.source, CardId::Fireball) {
        state.simulation_events.push(GameEvent::SpellExploded {
            spell: CardId::Fireball,
            side: projectile.side,
        });
    }

    if is_spell_from(projectile.source, CardId::Arrows) {
        for (volley_index, delay) in ARROW_VOLLEY_DELAYS.into_iter().enumerate() {
            schedule_game_event(
                state,
                delay,
                GameEvent::ProjectileVolleyLanded {
                    spell: CardId::Arrows,
                    volley_index: volley_index as u8,
                },
            );
        }
    }
}

pub fn update_projectiles(state: &mut GameState, dt: f64) {
    let mut index = state.projectiles.len();
    while index > 0 {
        index -= 1;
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
                    tower_damage: round(projectile.damage * projectile.tower_damage_multiplier),
                    skip_air_troops: false,
                    stun_duration: None,
                },
            );
            add_splash_effect(state, &projectile);
        } else if let Some(target_id) = projectile.target_id {
            add_direct_impact_effect(state, &projectile);
            let unit_target = state.units.iter().find(|unit| unit.id == target_id);
            let tower_target = state.towers.iter().find(|tower| tower.id == target_id);

            if unit_target.is_some_and(|unit| unit.health.hp > projectile.damage) {
                state.simulation_events.push(GameEvent::ProjectileHit {
                    target_kind: TargetKind::Unit,
                    side: projectile.side,
                });
            } else if tower_target.is_some_and(|tower| tower.hp > projectile.damage) {
                state.simulation_events.push(GameEvent::ProjectileHit {
                    target_kind: TargetKind::Tower,
                    side: projectile.side,
                });
            }

            damage_target(state, target_id, projectile.damage);
        }

        state.projectiles.remove(index);
    }
}
