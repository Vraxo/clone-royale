//! Opponent AI: a fixed priority list of counter-plays keyed off enemy clusters
//! and threats, with no randomness of its own.

use super::cards::{card_def, CardKind};
use super::constants::*;
use super::state::GameState;
use super::types::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotDecision {
    pub card_id: CardId,
    pub lane: Lane,
    pub target_x: Option<f64>,
    pub target_y: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
struct Cluster {
    x: f64,
    y: f64,
    count: usize,
}

fn best_enemy_cluster(enemies: &[Unit], radius: f64) -> Option<Cluster> {
    let mut best: Option<Cluster> = None;

    for candidate in enemies {
        let nearby: Vec<&Unit> = enemies
            .iter()
            .filter(|unit| length(unit.x - candidate.x, unit.y - candidate.y) <= radius)
            .collect();

        let better = match best {
            None => true,
            Some(current) => nearby.len() > current.count,
        };
        if better {
            let count = nearby.len() as f64;
            let x = nearby.iter().map(|unit| unit.x).sum::<f64>() / count;
            let y = nearby.iter().map(|unit| unit.y).sum::<f64>() / count;
            best = Some(Cluster {
                x,
                y,
                count: nearby.len(),
            });
        }
    }

    best
}

/// Enemy units in the bot's own half are threats.
fn is_on_own_half(unit: &Unit, side: Side) -> bool {
    match side {
        Side::Blue => unit.y > 480.0,
        Side::Red => unit.y < 480.0,
    }
}

impl GameState {
    /// Lane with fewer friendly troops, or alternating every 5 s when tied.
    fn choose_lane(&self, side: Side) -> Lane {
        let friendly: Vec<&Unit> = self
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

        let phase_offset = if side == Side::Blue { 0.0 } else { 1.0 };
        if ((self.time / 5.0 + phase_offset).floor() as i64) % 2 == 0 {
            Lane::Left
        } else {
            Lane::Right
        }
    }

    /// Picks the bot's next card, or `None` when nothing affordable is worth playing.
    #[must_use]
    pub fn choose_bot_action(&self, side: Side) -> Option<BotDecision> {
        let own = self.side(side);
        let enemy_side = side.other();

        let enemies: Vec<Unit> = self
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
        let own_troops: Vec<Unit> = self
            .units
            .iter()
            .filter(|unit| unit.side == side && !unit.is_building && unit.deploy_remaining <= 0.0)
            .copied()
            .collect();

        let affordable: Vec<CardId> = own
            .hand
            .iter()
            .copied()
            .filter(|card_id| (card_def(*card_id).cost as f64) <= own.energy)
            .collect();
        if affordable.is_empty() {
            return None;
        }
        let has = |card_id: CardId| affordable.contains(&card_id);

        let default_lane = self.choose_lane(side);
        let decision = |card_id: CardId, lane: Lane| BotDecision {
            card_id,
            lane,
            target_x: None,
            target_y: None,
        };

        let swarm: Vec<Unit> = threats
            .iter()
            .filter(|unit| unit.card_id == CardId::BoneLegion)
            .copied()
            .collect();

        if has(CardId::RainOfDarts) {
            if let Some(cluster) = best_enemy_cluster(&swarm, 150.0) {
                if cluster.count >= 5 {
                    return Some(BotDecision {
                        card_id: CardId::RainOfDarts,
                        lane: lane_for_x(cluster.x),
                        target_x: Some(cluster.x),
                        target_y: Some(cluster.y),
                    });
                }
            }
        }

        if has(CardId::Jolt) {
            if let Some(cluster) = best_enemy_cluster(&threats, 92.0) {
                if cluster.count >= 2 {
                    return Some(BotDecision {
                        card_id: CardId::Jolt,
                        lane: lane_for_x(cluster.x),
                        target_x: Some(cluster.x),
                        target_y: Some(cluster.y),
                    });
                }
            }
        }

        if has(CardId::BlazeOrb) {
            if let Some(cluster) = best_enemy_cluster(&threats, 92.0) {
                if cluster.count >= 3 {
                    return Some(BotDecision {
                        card_id: CardId::BlazeOrb,
                        lane: lane_for_x(cluster.x),
                        target_x: Some(cluster.x),
                        target_y: Some(cluster.y),
                    });
                }
            }
        }

        if has(CardId::Whirlblade) {
            if let Some(cluster) = best_enemy_cluster(&threats, 82.0) {
                if cluster.count >= 3 {
                    return Some(BotDecision {
                        card_id: CardId::Whirlblade,
                        lane: lane_for_x(cluster.x),
                        target_x: Some(cluster.x),
                        target_y: Some(cluster.y),
                    });
                }
            }
        }

        let enemy_bulwark = threats.iter().find(|unit| unit.card_id == CardId::Bulwark).copied();
        if let Some(bulwark) = enemy_bulwark {
            if has(CardId::Hammerwright) {
                return Some(decision(CardId::Hammerwright, bulwark.lane));
            }
        }

        let enemy_tank = threats.iter().find(|unit| unit.hp > 650.0).copied();
        if let Some(tank) = enemy_tank {
            if has(CardId::Vanguard) && !has(CardId::Hammerwright) {
                return Some(decision(CardId::Vanguard, tank.lane));
            }
        }

        if threats.len() >= 3 && has(CardId::SentryTurret) {
            let left = threats.iter().filter(|unit| unit.lane == Lane::Left).count();
            let right = threats.iter().filter(|unit| unit.lane == Lane::Right).count();
            let lane = if left >= right { Lane::Left } else { Lane::Right };
            return Some(decision(CardId::SentryTurret, lane));
        }

        if (swarm.len() >= 3 || threats.len() >= 4) && has(CardId::Wyrmling) {
            let lane = match best_enemy_cluster(&threats, 130.0) {
                Some(cluster) => lane_for_x(cluster.x),
                None => default_lane,
            };
            return Some(decision(CardId::Wyrmling, lane));
        }

        if let Some(tank) = enemy_tank {
            let (tank_x, tank_y) = (tank.x, tank.y);
            let friendly_splash_nearby = own_troops.iter().any(|unit| {
                unit.splash_radius > 0.0 && length(unit.x - tank_x, unit.y - tank_y) < 180.0
            });
            if !friendly_splash_nearby && has(CardId::BoneLegion) {
                return Some(decision(CardId::BoneLegion, tank.lane));
            }
        }

        let friendly_tanks = own_troops.iter().filter(|unit| unit.card_id == CardId::Bulwark).count();
        if has(CardId::Bulwark) && friendly_tanks == 0 {
            return Some(decision(CardId::Bulwark, default_lane));
        }

        let friendly_twin_slingers = own_troops.iter().filter(|unit| unit.card_id == CardId::TwinSlingers).count();
        if has(CardId::TwinSlingers) && friendly_twin_slingers < 2 {
            return Some(decision(CardId::TwinSlingers, default_lane));
        }

        let priority = [
            CardId::Hammerwright,
            CardId::Whirlblade,
            CardId::Vanguard,
            CardId::Wyrmling,
            CardId::BoneLegion,
            CardId::SentryTurret,
            CardId::TwinSlingers,
            CardId::Bulwark,
            CardId::BlazeOrb,
            CardId::RainOfDarts,
            CardId::Jolt,
        ];
        let card_id = priority.into_iter().find(|candidate| has(*candidate))?;

        let card = card_def(card_id);
        let cluster = match card.kind {
            CardKind::Spell(spell) => best_enemy_cluster(&threats, spell.radius),
            _ => None,
        };

        Some(match cluster {
            Some(cluster) => BotDecision {
                card_id,
                lane: lane_for_x(cluster.x),
                target_x: Some(cluster.x),
                target_y: Some(cluster.y),
            },
            None => BotDecision {
                card_id,
                lane: default_lane,
                target_x: Some(lane_x(default_lane)),
                target_y: None,
            },
        })
    }
}
