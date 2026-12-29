//! The opponent AI (`src/game/bot.ts`). Reacts to threats first, then plays by
//! priority. Decisions are pure: the caller applies them with `play_card`.

use super::cards::card_def;
use super::constants::{lane_for_x, lane_x};
use super::state::GameState;
use super::targeting::distance;
use super::types::{CardId, Lane, Side, Unit};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotDecision {
    pub card_id: CardId,
    pub lane: Lane,
    pub target_x: Option<f64>,
    pub target_y: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cluster {
    x: f64,
    y: f64,
    count: usize,
}

/// The midline between the two halves. Threats past it are on the bot's own half.
const HALF_LINE_Y: f64 = 480.0;

fn is_on_own_half(unit: &Unit, side: Side) -> bool {
    match side {
        Side::Blue => unit.y > HALF_LINE_Y,
        Side::Red => unit.y < HALF_LINE_Y,
    }
}

/// The densest group of enemies around any single member, with their centroid.
fn best_enemy_cluster(enemies: &[Unit], radius: f64) -> Option<Cluster> {
    let mut best: Option<Cluster> = None;

    for candidate in enemies {
        let nearby: Vec<&Unit> = enemies
            .iter()
            .filter(|unit| distance(unit.x, unit.y, candidate.x, candidate.y) <= radius)
            .collect();
        let count = nearby.len();

        let improves = match best {
            None => true,
            Some(current) => count > current.count,
        };
        if improves {
            let total = count as f64;
            let x = nearby.iter().map(|unit| unit.x).sum::<f64>() / total;
            let y = nearby.iter().map(|unit| unit.y).sum::<f64>() / total;
            best = Some(Cluster { x, y, count });
        }
    }

    best
}

/// The lane with fewer friendly troops, breaking ties by time and side.
fn choose_lane(state: &GameState, side: Side) -> Lane {
    let friendly: Vec<&Unit> = state
        .units
        .iter()
        .filter(|unit| unit.side == side && !unit.is_building)
        .collect();
    let left_count = friendly.iter().filter(|unit| unit.lane == Lane::Left).count();
    let right_count = friendly.len() - left_count;

    if left_count != right_count {
        return if left_count < right_count {
            Lane::Left
        } else {
            Lane::Right
        };
    }

    let offset: i64 = if side == Side::Blue { 0 } else { 1 };
    let slot = (state.time / 5.0).floor() as i64 + offset;
    if slot.rem_euclid(2) == 0 {
        Lane::Left
    } else {
        Lane::Right
    }
}

/// Picks the bot's next play, if it can afford one.
#[must_use]
pub fn choose_bot_action(state: &GameState, side: Side) -> Option<BotDecision> {
    let own = state.side(side);
    let enemy_side = side.other();

    let enemies: Vec<Unit> = state
        .units
        .iter()
        .filter(|unit| unit.side == enemy_side && !unit.is_building && unit.deploy_remaining <= 0.0)
        .copied()
        .collect();
    let threats: Vec<Unit> = enemies
        .iter()
        .filter(|unit| is_on_own_half(unit, side))
        .copied()
        .collect();
    let own_troops: Vec<Unit> = state
        .units
        .iter()
        .filter(|unit| unit.side == side && !unit.is_building && unit.deploy_remaining <= 0.0)
        .copied()
        .collect();

    let affordable: Vec<CardId> = own
        .hand
        .iter()
        .filter(|card| card_def(**card).cost <= own.elixir)
        .copied()
        .collect();
    let has = |card: CardId| affordable.contains(&card);

    if affordable.is_empty() {
        return None;
    }

    let default_lane = choose_lane(state, side);

    let swarm: Vec<Unit> = threats
        .iter()
        .filter(|unit| unit.card_id == CardId::SkeletonArmy)
        .copied()
        .collect();

    // Reactions to threats come first.
    if has(CardId::Arrows) {
        if let Some(cluster) = best_enemy_cluster(&swarm, 150.0) {
            if cluster.count >= 5 {
                return Some(spell_at(CardId::Arrows, cluster));
            }
        }
    }

    if has(CardId::Zap) {
        if let Some(cluster) = best_enemy_cluster(&threats, 92.0) {
            if cluster.count >= 2 {
                return Some(spell_at(CardId::Zap, cluster));
            }
        }
    }

    if has(CardId::Fireball) {
        if let Some(cluster) = best_enemy_cluster(&threats, 92.0) {
            if cluster.count >= 3 {
                return Some(spell_at(CardId::Fireball, cluster));
            }
        }
    }

    if has(CardId::Valkyrie) {
        if let Some(cluster) = best_enemy_cluster(&threats, 82.0) {
            if cluster.count >= 3 {
                return Some(spell_at(CardId::Valkyrie, cluster));
            }
        }
    }

    let enemy_giant = threats.iter().find(|unit| unit.card_id == CardId::Giant);
    if let Some(giant) = enemy_giant {
        if has(CardId::MiniPekka) {
            return Some(troop_in(CardId::MiniPekka, giant.lane));
        }
    }

    let enemy_tank = threats.iter().find(|unit| unit.hp > 650.0);
    if let Some(tank) = enemy_tank {
        if has(CardId::Knight) && !has(CardId::MiniPekka) {
            return Some(troop_in(CardId::Knight, tank.lane));
        }
    }

    if threats.len() >= 3 && has(CardId::Cannon) {
        let left_threats = threats.iter().filter(|unit| unit.lane == Lane::Left).count();
        let right_threats = threats.iter().filter(|unit| unit.lane == Lane::Right).count();
        let lane = if left_threats >= right_threats {
            Lane::Left
        } else {
            Lane::Right
        };
        return Some(troop_in(CardId::Cannon, lane));
    }

    if (swarm.len() >= 3 || threats.len() >= 4) && has(CardId::BabyDragon) {
        let lane = match best_enemy_cluster(&threats, 130.0) {
            Some(cluster) => lane_for_x(cluster.x),
            None => default_lane,
        };
        return Some(troop_in(CardId::BabyDragon, lane));
    }

    let (tank_x, tank_y) = match enemy_tank {
        Some(tank) => (tank.x, tank.y),
        None => (0.0, 0.0),
    };
    let friendly_splash_nearby = own_troops.iter().any(|unit| {
        unit.splash_radius > 0.0 && distance(unit.x, unit.y, tank_x, tank_y) < 180.0
    });
    if let Some(tank) = enemy_tank {
        if !friendly_splash_nearby && has(CardId::SkeletonArmy) {
            return Some(troop_in(CardId::SkeletonArmy, tank.lane));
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

    let priority = [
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
    let card_id = priority.iter().copied().find(|candidate| has(*candidate))?;

    let card = card_def(card_id);
    let cluster = if card.is_spell() {
        let radius = card.spell().map_or(0.0, |spell| spell.radius);
        best_enemy_cluster(&threats, radius)
    } else {
        None
    };

    match cluster {
        Some(cluster) => Some(BotDecision {
            card_id,
            lane: lane_for_x(cluster.x),
            target_x: Some(cluster.x),
            target_y: Some(cluster.y),
        }),
        None => Some(BotDecision {
            card_id,
            lane: default_lane,
            target_x: Some(lane_x(default_lane)),
            target_y: None,
        }),
    }
}

fn spell_at(card_id: CardId, cluster: Cluster) -> BotDecision {
    BotDecision {
        card_id,
        lane: lane_for_x(cluster.x),
        target_x: Some(cluster.x),
        target_y: Some(cluster.y),
    }
}

fn troop_in(card_id: CardId, lane: Lane) -> BotDecision {
    BotDecision {
        card_id,
        lane,
        target_x: None,
        target_y: None,
    }
}
