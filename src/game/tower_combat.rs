//! Tower fire (`src/game/towerCombat.ts`). The King Tower stays silent until it
//! is damaged or one of its side's Princess Towers has fallen.

use super::projectiles::{add_projectile, NewProjectile};
use super::state::GameState;
use super::targeting::{distance, find_tower_target};
use super::types::{GameEvent, ProjectileSource, TowerKind};

/// Projectile speed used to turn tower shot distance into flight time.
pub const TOWER_PROJECTILE_SPEED: f64 = 480.0;

pub fn update_towers(state: &mut GameState, dt: f64) {
    for index in 0..state.towers.len() {
        if state.towers[index].hp <= 0.0 {
            continue;
        }

        if state.towers[index].stun_remaining > 0.0 {
            let remaining = state.towers[index].stun_remaining;
            state.towers[index].stun_remaining = (remaining - dt).max(0.0);
            continue;
        }

        let tower = state.towers[index];
        if tower.kind == TowerKind::King {
            let princess_destroyed = state.towers.iter().any(|candidate| {
                candidate.side == tower.side
                    && candidate.kind == TowerKind::Princess
                    && candidate.hp <= 0.0
            });
            let king_damaged = tower.hp < tower.max_hp;
            if !princess_destroyed && !king_damaged {
                continue;
            }
        }

        let cooldown = (state.towers[index].attack_cooldown - dt).max(0.0);
        state.towers[index].attack_cooldown = cooldown;
        if cooldown > 0.0 {
            continue;
        }

        let Some(target_index) = find_tower_target(&state.towers[index], &state.units) else {
            continue;
        };
        let target = state.units[target_index];
        let edge_distance = distance(target.x, target.y, tower.x, tower.y) - target.radius;

        state.towers[index].attack_cooldown = tower.attack_interval;
        state.push_simulation_event(GameEvent::TowerAttacked {
            tower_id: tower.id,
            tower_kind: tower.kind,
            side: tower.side,
        });
        add_projectile(
            state,
            NewProjectile {
                side: tower.side,
                x: tower.x,
                y: tower.y,
                target_id: Some(target.id),
                target_x: target.x,
                target_y: target.y,
                damage: tower.damage,
                splash_radius: 0.0,
                source: ProjectileSource::Tower(tower.kind),
                duration: edge_distance / TOWER_PROJECTILE_SPEED,
                tower_damage_multiplier: 1.0,
            },
        );
    }
}
