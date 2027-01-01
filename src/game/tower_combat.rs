use super::projectiles::add_projectile;
use super::targeting::find_tower_target;
use super::targets::{distance_between, target_radius};
use super::types::{GameEvent, GameState, ProjectileSource, Tower, TowerKind};

pub fn update_towers(state: &mut GameState, dt: f64) {
    for index in 0..state.towers.len() {
        let mut tower = state.towers[index];
        if tower.hp <= 0.0 {
            continue;
        }

        update_tower(state, &mut tower, dt);
        state.towers[index] = tower;
    }
}

fn update_tower(state: &mut GameState, tower: &mut Tower, dt: f64) {
    if tower.stun_remaining.unwrap_or(0.0) > 0.0 {
        tower.stun_remaining = Some((tower.stun_remaining.unwrap_or(0.0) - dt).max(0.0));
        return;
    }

    if tower.kind == TowerKind::King {
        let princess_destroyed = state.towers.iter().any(|candidate| {
            candidate.side == tower.side
                && candidate.kind == TowerKind::Princess
                && candidate.hp <= 0.0
        });
        let king_damaged = tower.hp < tower.max_hp;

        if !princess_destroyed && !king_damaged {
            return;
        }
    }

    tower.attack_cooldown = (tower.attack_cooldown - dt).max(0.0);
    if tower.attack_cooldown > 0.0 {
        return;
    }

    let Some(target) = find_tower_target(tower, &state.units).copied() else {
        return;
    };

    let nearest_distance = distance_between(target.transform, *tower) - target_radius(&target);

    tower.attack_cooldown = tower.attack_interval;
    state.simulation_events.push(GameEvent::TowerAttacked {
        tower_id: tower.id,
        tower_kind: tower.kind,
        side: tower.side,
    });
    add_projectile(
        state,
        tower.side,
        tower.x,
        tower.y,
        Some(target.id),
        target.transform.x,
        target.transform.y,
        tower.damage,
        0.0,
        ProjectileSource::Tower {
            tower_kind: tower.kind,
        },
        nearest_distance / 480.0,
        1.0,
    );
}
