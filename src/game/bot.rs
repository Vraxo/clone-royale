use super::cards::card_by_id;
use super::math::hypot;
use super::state::{lane_for_point, other_side, LANE_X};
use super::targets::distance_between;
use super::types::{CardDefinition, CardDefinitionBase, CardId, GameState, Lane, Side, Unit};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotDecision {
    pub card_id: CardId,
    pub lane: Lane,
    pub target_x: Option<f64>,
    pub target_y: Option<f64>,
}

fn is_on_own_half(unit: &Unit, side: Side) -> bool {
    if side == Side::Blue {
        unit.transform.y > 480.0
    } else {
        unit.transform.y < 480.0
    }
}

struct EnemyCluster {
    x: f64,
    y: f64,
    count: usize,
}

fn best_enemy_cluster(enemies: &[&Unit], radius: f64) -> Option<EnemyCluster> {
    let mut best: Option<EnemyCluster> = None;

    for candidate in enemies {
        let nearby: Vec<&Unit> = enemies
            .iter()
            .copied()
            .filter(|unit| distance_between(unit.transform, candidate.transform) <= radius)
            .collect();
        if best.as_ref().is_none_or(|best| nearby.len() > best.count) {
            let count = nearby.len() as f64;
            let x = nearby.iter().fold(0.0, |sum, unit| sum + unit.transform.x) / count;
            let y = nearby.iter().fold(0.0, |sum, unit| sum + unit.transform.y) / count;
            best = Some(EnemyCluster {
                x,
                y,
                count: nearby.len(),
            });
        }
    }

    best
}

fn choose_lane(state: &GameState, side: Side) -> Lane {
    let friendly = state
        .units
        .iter()
        .filter(|unit| unit.side == side && unit.is_troop());
    let friendly_count = friendly.clone().count();
    let left_count = friendly.filter(|unit| unit.lane == Lane::Left).count();
    let right_count = friendly_count - left_count;

    if left_count != right_count {
        return if left_count < right_count {
            Lane::Left
        } else {
            Lane::Right
        };
    }

    let bucket = (state.time / 5.0 + if side == Side::Blue { 0.0 } else { 1.0 }).floor();
    if bucket % 2.0 == 0.0 {
        Lane::Left
    } else {
        Lane::Right
    }
}

#[must_use]
pub fn choose_bot_action(state: &GameState, side: Side) -> Option<BotDecision> {
    let own = &state.sides[side];
    let enemy_side = other_side(side);
    let enemies: Vec<&Unit> = state
        .units
        .iter()
        .filter(|unit| {
            unit.side == enemy_side && unit.is_troop() && unit.deployment.remaining <= 0.0
        })
        .collect();
    let threats: Vec<&Unit> = enemies
        .iter()
        .copied()
        .filter(|unit| is_on_own_half(unit, side))
        .collect();
    let own_troops: Vec<&Unit> = state
        .units
        .iter()
        .filter(|unit| unit.side == side && unit.is_troop() && unit.deployment.remaining <= 0.0)
        .collect();
    let affordable: Vec<CardId> = own
        .hand
        .iter()
        .copied()
        .filter(|card_id| f64::from(card_by_id(*card_id).cost()) <= own.elixir)
        .collect();
    let has = |card_id: CardId| affordable.contains(&card_id);
    let default_lane = choose_lane(state, side);

    if affordable.is_empty() {
        return None;
    }

    let spell_at = |card_id: CardId, x: f64, y: f64| BotDecision {
        card_id,
        lane: lane_for_point(x),
        target_x: Some(x),
        target_y: Some(y),
    };
    let troop_in = |card_id: CardId, lane: Lane| BotDecision {
        card_id,
        lane,
        target_x: None,
        target_y: None,
    };

    let swarm: Vec<&Unit> = threats
        .iter()
        .copied()
        .filter(|unit| unit.card_id == CardId::SkeletonArmy)
        .collect();
    if let Some(arrows_cluster) = best_enemy_cluster(&swarm, 150.0) {
        if has(CardId::Arrows) && arrows_cluster.count >= 5 {
            return Some(spell_at(CardId::Arrows, arrows_cluster.x, arrows_cluster.y));
        }
    }

    if let Some(zap_cluster) = best_enemy_cluster(&threats, 92.0) {
        if has(CardId::Zap) && zap_cluster.count >= 2 {
            return Some(spell_at(CardId::Zap, zap_cluster.x, zap_cluster.y));
        }
    }

    if let Some(fireball_cluster) = best_enemy_cluster(&threats, 92.0) {
        if has(CardId::Fireball) && fireball_cluster.count >= 3 {
            return Some(spell_at(
                CardId::Fireball,
                fireball_cluster.x,
                fireball_cluster.y,
            ));
        }
    }

    if let Some(valkyrie_cluster) = best_enemy_cluster(&threats, 82.0) {
        if has(CardId::Valkyrie) && valkyrie_cluster.count >= 3 {
            return Some(spell_at(
                CardId::Valkyrie,
                valkyrie_cluster.x,
                valkyrie_cluster.y,
            ));
        }
    }

    let enemy_giant = threats
        .iter()
        .copied()
        .find(|unit| unit.card_id == CardId::Giant);
    if let Some(enemy_giant) = enemy_giant {
        if has(CardId::MiniPekka) {
            return Some(troop_in(CardId::MiniPekka, enemy_giant.lane));
        }
    }

    let enemy_tank = threats.iter().copied().find(|unit| unit.health.hp > 650.0);
    if let Some(enemy_tank) = enemy_tank {
        if has(CardId::Knight) && !has(CardId::MiniPekka) {
            return Some(troop_in(CardId::Knight, enemy_tank.lane));
        }
    }

    if threats.len() >= 3 && has(CardId::Cannon) {
        let left = threats
            .iter()
            .filter(|unit| unit.lane == Lane::Left)
            .count();
        let right = threats
            .iter()
            .filter(|unit| unit.lane == Lane::Right)
            .count();
        let lane = if left >= right {
            Lane::Left
        } else {
            Lane::Right
        };
        return Some(troop_in(CardId::Cannon, lane));
    }

    if (swarm.len() >= 3 || threats.len() >= 4) && has(CardId::BabyDragon) {
        let cluster = best_enemy_cluster(&threats, 130.0);
        let lane = cluster.map_or(default_lane, |cluster| lane_for_point(cluster.x));
        return Some(troop_in(CardId::BabyDragon, lane));
    }

    let tank_x = enemy_tank.map_or(0.0, |unit| unit.transform.x);
    let tank_y = enemy_tank.map_or(0.0, |unit| unit.transform.y);
    let friendly_splash_nearby = own_troops.iter().any(|unit| {
        unit.combat.splash_radius > 0.0
            && hypot(unit.transform.x - tank_x, unit.transform.y - tank_y) < 180.0
    });
    if let Some(enemy_tank) = enemy_tank {
        if !friendly_splash_nearby && has(CardId::SkeletonArmy) {
            return Some(troop_in(CardId::SkeletonArmy, enemy_tank.lane));
        }
    }

    let friendly_tanks = own_troops
        .iter()
        .filter(|unit| unit.card_id == CardId::Giant)
        .count();
    if has(CardId::Giant) && friendly_tanks == 0 {
        return Some(troop_in(CardId::Giant, default_lane));
    }

    let friendly_archers = own_troops
        .iter()
        .filter(|unit| unit.card_id == CardId::Archers)
        .count();
    if has(CardId::Archers) && friendly_archers < 2 {
        return Some(troop_in(CardId::Archers, default_lane));
    }

    const PRIORITY: [CardId; 11] = [
        CardId::MiniPekka,
        CardId::Valkyrie,
        CardId::Knight,
        CardId::BabyDragon,
        CardId::SkeletonArmy,
        CardId::Cannon,
        CardId::Archers,
        CardId::Giant,
        CardId::Fireball,
        CardId::Arrows,
        CardId::Zap,
    ];
    let card_id = PRIORITY.into_iter().find(|candidate| has(*candidate))?;

    let cluster = match card_by_id(card_id) {
        CardDefinition::Spell(card) => best_enemy_cluster(&threats, card.effect.radius),
        CardDefinition::Troop(_) | CardDefinition::Building(_) => None,
    };

    Some(match cluster {
        Some(cluster) => spell_at(card_id, cluster.x, cluster.y),
        None => BotDecision {
            card_id,
            lane: default_lane,
            target_x: Some(LANE_X[default_lane]),
            target_y: None,
        },
    })
}
