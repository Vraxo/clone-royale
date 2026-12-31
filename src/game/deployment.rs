//! Playing cards (`src/game/deployment.ts`) and spell resolution (`spells.ts`).

use std::f64::consts::FRAC_PI_2;

use super::cards::{card_def, CardDef};
use super::constants::{lane_x, FIELD_HEIGHT};
use super::formation::formation_offsets;
use super::health::{apply_area_damage, AreaDamage};
use super::projectiles::{add_projectile, NewProjectile};
use super::state::GameState;
use super::types::{
    CardId, EffectStyle, GameEvent, GameLogEvent, Lane, Lifetime, PairSlot, ProjectileSource,
    Side, Tower, TowerKind, Unit,
};

/// One card play. `target_*` aim spells, `placement` positions troops and buildings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub side: Side,
    pub card_id: CardId,
    pub lane: Lane,
    pub target_x: Option<f64>,
    pub target_y: Option<f64>,
    pub placement: Option<(f64, f64)>,
}

/// Plays a card if it is in hand and affordable. Returns whether it was played.
pub fn play_card(state: &mut GameState, play: Play) -> bool {
    let card = card_def(play.card_id);
    {
        let runtime = state.side(play.side);
        if !runtime.hand.contains(&play.card_id) || runtime.elixir < card.cost {
            return false;
        }
    }

    state.side_mut(play.side).elixir -= card.cost;
    rotate_card(state, play.side, play.card_id);

    if let Some(spell) = card.spell() {
        let default_tower: Option<Tower> = find_default_spell_tower(state, play.side, play.lane);
        let x = play
            .target_x
            .or(default_tower.map(|tower| tower.x))
            .unwrap_or(lane_x(play.lane));
        let y = play
            .target_y
            .or(default_tower.map(|tower| tower.y))
            .unwrap_or(if play.side == Side::Blue { 180.0 } else { 780.0 });

        state.push_simulation_event(GameEvent::SpellCast {
            card_id: card.id,
            side: play.side,
        });

        if let Some(duration) = spell.projectile_duration {
            let start_y = if play.side == Side::Blue {
                FIELD_HEIGHT - 50.0
            } else {
                50.0
            };
            add_projectile(
                state,
                NewProjectile {
                    side: play.side,
                    x,
                    y: start_y,
                    target_id: None,
                    target_x: x,
                    target_y: y,
                    damage: spell.damage,
                    splash_radius: spell.radius,
                    source: ProjectileSource::Spell(card.id),
                    duration,
                    tower_damage_multiplier: spell.tower_damage_multiplier,
                },
            );
        } else if let Some(stun) = spell.stun_duration {
            resolve_zap(
                state,
                play.side,
                x,
                y,
                spell.damage,
                spell.radius,
                stun,
                spell.tower_damage_multiplier,
            );
        }
    } else {
        spawn_card(state, play.side, card, play.lane, play.placement);
    }

    state.add_event(GameLogEvent::CardPlayed {
        side: play.side,
        card_id: card.id,
    });
    true
}

/// The enemy Princess Tower in the lane if it stands, otherwise the enemy King.
fn find_default_spell_tower(state: &GameState, side: Side, lane: Lane) -> Option<Tower> {
    let princess = state
        .towers
        .iter()
        .find(|tower| {
            tower.side != side
                && tower.hp > 0.0
                && tower.kind == TowerKind::Princess
                && tower.lane == Some(lane)
        })
        .copied();
    if princess.is_some() {
        return princess;
    }

    state
        .towers
        .iter()
        .find(|tower| tower.side != side && tower.hp > 0.0 && tower.kind == TowerKind::King)
        .copied()
}

/// Moves the played card to the bottom of the draw pile and draws a replacement.
fn rotate_card(state: &mut GameState, side: Side, card_id: CardId) {
    let runtime = state.side_mut(side);
    let Some(index) = runtime.hand.iter().position(|card| *card == card_id) else {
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
    card: &CardDef,
    lane: Lane,
    placement: Option<(f64, f64)>,
) {
    let Some(definition) = card.unit() else {
        return;
    };
    let is_building = card.is_building();
    let direction = side.direction();
    let blue = side == Side::Blue;

    let (center_x, base_y) = match placement {
        Some((x, y)) => (x, y),
        None => {
            let y = if is_building {
                if blue { 690.0 } else { 270.0 }
            } else if blue {
                748.0
            } else {
                212.0
            };
            (lane_x(lane), y)
        }
    };

    let appearance_delay = 1.0;
    let base_deploy_time = card.deploy_time;
    let count = card.count;
    let stagger = if count > 1 {
        let denominator = (count - 1) as f64;
        (0.45 / denominator).min(0.05)
    } else {
        0.0
    };
    let offsets = formation_offsets(count, definition.radius, direction);

    for index in 0..count {
        let offset = offsets[index];
        let x = center_x + offset.x;
        let y = base_y + offset.y;
        let deployment_duration = base_deploy_time + index as f64 * stagger;

        // Preserve the established gameplay RNG sequence after removing the visual animation seed.
        state.next_random();
        let id = state.allocate_id();
        let attack_cooldown = 0.25 + state.next_random() * 0.35;

        let formation_slot = if definition.paired_formation && count == 2 {
            Some(if index == 0 { PairSlot::First } else { PairSlot::Second })
        } else {
            None
        };

        state.units.push(Unit {
            id,
            side,
            card_id: card.id,
            unit_type: definition.unit_type,
            lane,
            is_building,
            x,
            y,
            facing: if blue { -FRAC_PI_2 } else { FRAC_PI_2 },
            hp: definition.hp,
            max_hp: definition.hp,
            radius: definition.radius,
            mass: definition.mass,
            speed: definition.speed,
            is_air: definition.is_air,
            formation_slot,
            step_cooldown: None,
            damage: definition.damage,
            range: definition.range,
            attack_interval: definition.attack_interval,
            attack_cooldown,
            attack: definition.attack,
            splash_radius: definition.splash_radius,
            can_target_air: definition.can_target_air,
            targets_buildings_only: definition.targets_buildings_only,
            lifetime: definition.lifetime.map(|duration| Lifetime {
                duration,
                elapsed: 0.0,
            }),
            appearance_delay,
            deploy_remaining: deployment_duration,
            stun_remaining: 0.0,
        });
    }
}

/// Spell that stuns survivors in its area (Zap).
#[allow(clippy::too_many_arguments)]
pub fn resolve_zap(
    state: &mut GameState,
    side: Side,
    x: f64,
    y: f64,
    damage: f64,
    radius: f64,
    stun_duration: f64,
    tower_damage_multiplier: f64,
) {
    apply_area_damage(
        state,
        AreaDamage {
            side,
            x,
            y,
            radius,
            unit_damage: damage,
            tower_damage: (damage * tower_damage_multiplier).round(),
            skip_air_troops: false,
            stun_duration: Some(stun_duration),
        },
    );

    state.push_simulation_event(GameEvent::SpellResolved { spell: CardId::Zap, side });
    state.spawn_effect(x, y, 0.42, radius, EffectStyle::Zap, Some(side));
}
