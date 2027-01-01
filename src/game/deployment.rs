use std::f64::consts::PI;

use super::cards::card_by_id;
use super::formation::get_formation_offsets;
use super::projectiles::add_projectile;
use super::spells::resolve_zap;
use super::state::{add_event, direction_for, next_random, FIELD_HEIGHT, LANE_X};
use super::targets::Point;
use super::types::{
    CardDefinition, CardDefinitionBase, CardId, FormationPattern, GameEvent, GameLogEvent,
    GameState, Lane, ProjectileSource, Side, TowerKind, Unit, UnitCardDefinition, UnitCollision,
    UnitCombat, UnitDeployment, UnitHealth, UnitKind, UnitLifetime, UnitMovement, UnitTargeting,
    UnitTransform,
};

fn rotate_card(state: &mut GameState, side: Side, card_id: CardId) {
    let runtime = &mut state.sides[side];
    let Some(index) = runtime
        .hand
        .iter()
        .position(|candidate| *candidate == card_id)
    else {
        return;
    };
    runtime.hand.remove(index);
    if runtime.draw_pile.is_empty() {
        return;
    }
    let next_card = runtime.draw_pile.remove(0);
    runtime.hand.push(next_card);
    runtime.draw_pile.push(card_id);
    runtime.cards_played += 1;
}

fn spawn_card(
    state: &mut GameState,
    side: Side,
    card: &UnitCardDefinition,
    lane: Lane,
    placement: Option<Point>,
) {
    let definition = card.unit();
    let direction = direction_for(side);
    let is_building = matches!(card, UnitCardDefinition::Building(_));
    let center_x = placement.map_or(LANE_X[lane], |placement| placement.x);
    let base_y = placement.map_or_else(
        || match (is_building, side) {
            (true, Side::Blue) => 690.0,
            (true, Side::Red) => 270.0,
            (false, Side::Blue) => 748.0,
            (false, Side::Red) => 212.0,
        },
        |placement| placement.y,
    );

    let appearance_delay = 1.0;
    let base_deploy_time = card.deploy_time().unwrap_or(1.0);
    let count = card.count();
    let stagger_interval = if count > 1 {
        (0.45 / f64::from(count - 1)).min(0.05)
    } else {
        0.0
    };
    let formation = get_formation_offsets(count, definition.collision().radius, direction);

    for index in 0..count {
        let offset = formation[index as usize];
        let x = center_x + offset.x;
        let y = base_y + offset.y;
        let deployment_duration = base_deploy_time + f64::from(index) * stagger_interval;
        // Preserve the established gameplay RNG sequence after removing the visual animation seed.
        next_random(state);

        let id = state.next_id;
        state.next_id += 1;
        let combat = definition.combat();
        let targeting = definition.targeting();
        let attack_cooldown = 0.25 + next_random(state) * 0.35;

        let movement = definition.movement().map(|movement| UnitMovement {
            speed: movement.speed,
            is_air: movement.is_air,
            formation_slot: if movement
                .formation
                .is_some_and(|formation| formation.pattern == FormationPattern::Paired)
                && count == 2
            {
                Some(if index == 0 { -1 } else { 1 })
            } else {
                None
            },
            step_cooldown: None,
        });

        state.units.push(Unit {
            id,
            side,
            card_id: card.id(),
            r#type: definition.identity().r#type,
            lane,
            transform: UnitTransform {
                x,
                y,
                facing: if side == Side::Blue {
                    -PI / 2.0
                } else {
                    PI / 2.0
                },
            },
            health: UnitHealth {
                hp: definition.health().hp,
                max_hp: definition.health().hp,
            },
            collision: UnitCollision {
                radius: definition.collision().radius,
                mass: Some(definition.collision().mass.unwrap_or(1.0)),
            },
            combat: UnitCombat {
                damage: combat.damage,
                range: combat.range,
                attack_interval: combat.attack_interval,
                attack_cooldown,
                attack: combat.attack,
                splash_radius: combat.splash_radius,
            },
            targeting: UnitTargeting {
                can_target_air: targeting.can_target_air,
                targets_buildings_only: targeting.targets_buildings_only,
            },
            lifetime: definition.lifetime().map(|lifetime| UnitLifetime {
                duration: lifetime.duration,
                elapsed: 0.0,
            }),
            deployment: UnitDeployment {
                appearance_delay,
                duration: deployment_duration,
                remaining: deployment_duration,
            },
            stun_remaining: None,
            kind: if is_building {
                UnitKind::Building
            } else {
                UnitKind::Troop
            },
            movement: if is_building { None } else { movement },
        });
    }
}

/// Plays `card_id` from `side`'s hand. Returns `false` (and changes nothing)
/// when the card is not in hand or the side cannot afford it.
///
/// `target_x`/`target_y` aim spells; `placement` positions troops and
/// buildings. When omitted, the lane's default positions are used.
pub fn play_card(
    state: &mut GameState,
    side: Side,
    card_id: CardId,
    lane: Lane,
    target_x: Option<f64>,
    target_y: Option<f64>,
    placement: Option<Point>,
) -> bool {
    let card = card_by_id(card_id);
    let cost = f64::from(card.cost());
    {
        let runtime = &mut state.sides[side];
        if !runtime.hand.contains(&card_id) || runtime.elixir < cost {
            return false;
        }
        runtime.elixir -= cost;
    }
    rotate_card(state, side, card_id);

    match card {
        CardDefinition::Spell(card) => {
            let default_tower = {
                let mut enemy_towers = state
                    .towers
                    .iter()
                    .filter(|tower| tower.side != side && tower.hp > 0.0);
                enemy_towers
                    .clone()
                    .find(|tower| tower.kind == TowerKind::Princess && tower.lane == lane)
                    .or_else(|| enemy_towers.find(|tower| tower.kind == TowerKind::King))
                    .copied()
            };
            let x = target_x
                .or(default_tower.map(|tower| tower.x))
                .unwrap_or(LANE_X[lane]);
            let y = target_y
                .or(default_tower.map(|tower| tower.y))
                .unwrap_or(if side == Side::Blue { 180.0 } else { 780.0 });
            let effect = card.effect;
            state.simulation_events.push(GameEvent::SpellCast {
                card_id: card.id,
                side,
            });

            if let Some(projectile) = effect.projectile {
                add_projectile(
                    state,
                    side,
                    x,
                    if side == Side::Blue {
                        FIELD_HEIGHT - 50.0
                    } else {
                        50.0
                    },
                    None,
                    x,
                    y,
                    effect.damage,
                    effect.radius,
                    ProjectileSource::Spell { card_id: card.id },
                    projectile.duration,
                    effect.tower_damage_multiplier,
                );
            } else if let Some(stun_duration) = effect.stun_duration {
                resolve_zap(
                    state,
                    side,
                    x,
                    y,
                    effect.damage,
                    effect.radius,
                    stun_duration,
                    effect.tower_damage_multiplier,
                );
            }
        }
        CardDefinition::Troop(_) | CardDefinition::Building(_) => {
            if let Some(unit_card) = card.as_unit_card() {
                spawn_card(state, side, &unit_card, lane, placement);
            }
        }
    }

    add_event(state, GameLogEvent::CardPlayed { side, card_id });
    true
}
