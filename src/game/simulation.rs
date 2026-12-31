//! Match setup, the fixed-step loop, and win conditions (`src/game/simulation.ts`).

use super::bot::choose_bot_action;
use super::cards::STARTER_DECK;
use super::combat::update_units;
use super::constants::{
    FIELD_HEIGHT, KING_TOWER_HP, KING_TOWER_Y, KING_X, LANE_LEFT_X, LANE_RIGHT_X,
    MAX_ELIXIR, OVERTIME_SECONDS, OVERTIME_TRIPLE_ELIXIR_STARTS_AT, DOUBLE_ELIXIR_STARTS_AT,
    ELIXIR_SECONDS_PER_POINT, PRINCESS_TOWER_HP, PRINCESS_TOWER_Y, REGULATION_SECONDS,
    TIEBREAKER_DAMAGE_PER_SECOND,
};
use super::deployment::{play_card, Play};
use super::projectiles::{update_effects, update_projectiles};
use super::state::GameState;
use super::tower_combat::update_towers;
use super::types::{
    EntityId, GameEvent, GameLogEvent, Lane, MatchEndReason, MatchPhase, Outcome, ScheduledGameEvent,
    Side, Tower, TowerKind,
};

/// The seed used by the original when none is given.
pub const DEFAULT_SEED: u32 = 20_261_115;

/// Builds a fresh match: six towers and a starter deck for each side.
#[must_use]
pub fn create_game(seed: u32) -> GameState {
    let mut state = GameState::empty(seed);
    state.sides[Side::Blue.index()].hand = STARTER_DECK[..4].to_vec();
    state.sides[Side::Blue.index()].draw_pile = STARTER_DECK[4..].to_vec();
    state.sides[Side::Red.index()].hand = STARTER_DECK[..4].to_vec();
    state.sides[Side::Red.index()].draw_pile = STARTER_DECK[4..].to_vec();

    add_tower(&mut state, Side::Red, TowerKind::Princess, Some(Lane::Left), LANE_LEFT_X, PRINCESS_TOWER_Y);
    add_tower(&mut state, Side::Red, TowerKind::Princess, Some(Lane::Right), LANE_RIGHT_X, PRINCESS_TOWER_Y);
    add_tower(&mut state, Side::Red, TowerKind::King, None, KING_X, KING_TOWER_Y);
    add_tower(
        &mut state,
        Side::Blue,
        TowerKind::Princess,
        Some(Lane::Left),
        LANE_LEFT_X,
        FIELD_HEIGHT - PRINCESS_TOWER_Y,
    );
    add_tower(
        &mut state,
        Side::Blue,
        TowerKind::Princess,
        Some(Lane::Right),
        LANE_RIGHT_X,
        FIELD_HEIGHT - PRINCESS_TOWER_Y,
    );
    add_tower(&mut state, Side::Blue, TowerKind::King, None, KING_X, FIELD_HEIGHT - KING_TOWER_Y);

    state
}

fn add_tower(
    state: &mut GameState,
    side: Side,
    kind: TowerKind,
    lane: Option<Lane>,
    x: f64,
    y: f64,
) {
    let king = kind == TowerKind::King;
    let hp = if king { KING_TOWER_HP } else { PRINCESS_TOWER_HP };
    let id: EntityId = state.allocate_id();
    state.towers.push(Tower {
        id,
        side,
        kind,
        lane,
        x,
        y,
        hp,
        max_hp: hp,
        radius: if king { 60.0 } else { 45.0 },
        damage: if king { 92.0 } else { 76.0 },
        range: if king { 275.0 } else { 245.0 },
        attack_interval: if king { 0.95 } else { 1.05 },
        attack_cooldown: 0.3,
        stun_remaining: 0.0,
        activated: false,
    });
}

/// Number of Princess Towers `side` has destroyed on the enemy side.
#[must_use]
pub fn crown_count(state: &GameState, side: Side) -> u32 {
    state
        .towers
        .iter()
        .filter(|tower| {
            tower.side != side && tower.kind == TowerKind::Princess && tower.hp <= 0.0
        })
        .count() as u32
}

fn finish_game(state: &mut GameState, winner: Outcome, reason: MatchEndReason) {
    state.game_over = true;
    state.phase = MatchPhase::Finished;
    state.winner = Some(winner);
    state.push_simulation_event(GameEvent::MatchEnded { winner });
    state.add_event(GameLogEvent::MatchEnded { winner, reason });
}

fn begin_overtime(state: &mut GameState) {
    state.phase = MatchPhase::Overtime;
    state.push_simulation_event(GameEvent::MatchPhaseChanged {
        phase: MatchPhase::Overtime,
    });
    state.overtime_start_crowns = Some([
        crown_count(state, Side::Blue),
        crown_count(state, Side::Red),
    ]);
    state.add_event(GameLogEvent::MatchPhaseChanged {
        phase: MatchPhase::Overtime,
    });
}

fn begin_tiebreaker(state: &mut GameState) {
    state.phase = MatchPhase::Tiebreaker;
    state.push_simulation_event(GameEvent::MatchPhaseChanged {
        phase: MatchPhase::Tiebreaker,
    });
    state.units.clear();
    state.projectiles.clear();
    state.effects.clear();
    state.scheduled_events.clear();
    state.add_event(GameLogEvent::MatchPhaseChanged {
        phase: MatchPhase::Tiebreaker,
    });
}

fn check_game_end(state: &mut GameState) {
    let blue_king_hp = king_hp(state, Side::Blue);
    let red_king_hp = king_hp(state, Side::Red);

    if blue_king_hp.is_some_and(|hp| hp <= 0.0) {
        finish_game(state, Outcome::Winner(Side::Red), MatchEndReason::KingTower);
        return;
    }
    if red_king_hp.is_some_and(|hp| hp <= 0.0) {
        finish_game(state, Outcome::Winner(Side::Blue), MatchEndReason::KingTower);
        return;
    }

    if state.phase == MatchPhase::Regulation && state.time >= REGULATION_SECONDS {
        let blue_crowns = crown_count(state, Side::Blue);
        let red_crowns = crown_count(state, Side::Red);

        if blue_crowns != red_crowns {
            let winner = if blue_crowns > red_crowns {
                Side::Blue
            } else {
                Side::Red
            };
            finish_game(state, Outcome::Winner(winner), MatchEndReason::Crowns);
            return;
        }

        begin_overtime(state);
        return;
    }

    if state.phase == MatchPhase::Overtime {
        if let Some(start) = state.overtime_start_crowns {
            let blue_took_tower = crown_count(state, Side::Blue) > start[Side::Blue.index()];
            let red_took_tower = crown_count(state, Side::Red) > start[Side::Red.index()];

            if blue_took_tower != red_took_tower {
                let winner = if blue_took_tower {
                    Side::Blue
                } else {
                    Side::Red
                };
                finish_game(state, Outcome::Winner(winner), MatchEndReason::Overtime);
                return;
            }
        }

        if state.time >= REGULATION_SECONDS + OVERTIME_SECONDS {
            begin_tiebreaker(state);
        }
    }
}

fn king_hp(state: &GameState, side: Side) -> Option<f64> {
    state
        .towers
        .iter()
        .find(|tower| tower.side == side && tower.kind == TowerKind::King)
        .map(|tower| tower.hp)
}

/// Tiebreaker: every tower loses hit points each step; the side whose weakest
/// tower falls first loses.
fn update_tiebreaker(state: &mut GameState, dt: f64) {
    let damage = TIEBREAKER_DAMAGE_PER_SECOND * dt;
    let lowest_blue = lowest_live_hp(state, Side::Blue);
    let lowest_red = lowest_live_hp(state, Side::Red);
    let blue_loses = lowest_blue <= damage;
    let red_loses = lowest_red <= damage;

    for tower in state.towers.iter_mut() {
        tower.hp = (tower.hp - damage).max(0.0);
    }

    if blue_loses && red_loses {
        finish_game(state, Outcome::Draw, MatchEndReason::Tiebreaker);
    } else if blue_loses {
        finish_game(state, Outcome::Winner(Side::Red), MatchEndReason::Tiebreaker);
    } else if red_loses {
        finish_game(state, Outcome::Winner(Side::Blue), MatchEndReason::Tiebreaker);
    }
}

fn lowest_live_hp(state: &GameState, side: Side) -> f64 {
    state
        .towers
        .iter()
        .filter(|tower| tower.side == side && tower.hp > 0.0)
        .map(|tower| tower.hp)
        .fold(f64::INFINITY, f64::min)
}

fn elixir_interval(state: &GameState) -> f64 {
    if state.phase == MatchPhase::Overtime {
        let overtime_time = state.time - REGULATION_SECONDS;
        return if overtime_time >= OVERTIME_TRIPLE_ELIXIR_STARTS_AT {
            ELIXIR_SECONDS_PER_POINT / 3.0
        } else {
            ELIXIR_SECONDS_PER_POINT / 2.0
        };
    }

    if state.time >= DOUBLE_ELIXIR_STARTS_AT {
        ELIXIR_SECONDS_PER_POINT / 2.0
    } else {
        ELIXIR_SECONDS_PER_POINT
    }
}

fn emit_countdown_events(state: &mut GameState, previous_time: f64, current_time: f64, end_time: f64) {
    for seconds in (1..=10u8).rev() {
        let trigger_time = end_time - f64::from(seconds);
        if previous_time < trigger_time && current_time >= trigger_time {
            state.push_simulation_event(GameEvent::CountdownStarted { seconds });
        }
    }
}

fn update_scheduled_game_events(state: &mut GameState) {
    let now = state.time;
    let mut due: Vec<ScheduledGameEvent> = Vec::new();
    let mut remaining: Vec<ScheduledGameEvent> = Vec::new();
    for scheduled in state.scheduled_events.drain(..) {
        if scheduled.time <= now {
            due.push(scheduled);
        } else {
            remaining.push(scheduled);
        }
    }
    state.scheduled_events = remaining;

    due.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    for scheduled in due {
        state.push_simulation_event(scheduled.event);
    }
}

/// Advances the match by `dt` seconds.
///
/// `bot_side` chooses which side the bot plays for: `Some(side)` runs only that
/// side's bot, and `None` runs bots for both sides unless `disable_bots` is set.
pub fn step_game(state: &mut GameState, dt: f64, bot_side: Option<Side>, disable_bots: bool) {
    if state.game_over {
        return;
    }

    state.simulation_events.clear();
    let previous_time = state.time;
    state.time += dt;
    let current_time = state.time;

    match state.phase {
        MatchPhase::Regulation => {
            emit_countdown_events(state, previous_time, current_time, REGULATION_SECONDS);
        }
        MatchPhase::Overtime => {
            emit_countdown_events(
                state,
                previous_time,
                current_time,
                REGULATION_SECONDS + OVERTIME_SECONDS,
            );
        }
        _ => {}
    }

    if previous_time < DOUBLE_ELIXIR_STARTS_AT && state.time >= DOUBLE_ELIXIR_STARTS_AT {
        state.push_simulation_event(GameEvent::ElixirBoostStarted { multiplier: 2 });
    }

    let triple_elixir_starts_at = REGULATION_SECONDS + OVERTIME_TRIPLE_ELIXIR_STARTS_AT;
    if previous_time < triple_elixir_starts_at && state.time >= triple_elixir_starts_at {
        state.push_simulation_event(GameEvent::ElixirBoostStarted { multiplier: 3 });
    }

    if state.phase == MatchPhase::Tiebreaker {
        update_tiebreaker(state, dt);
        return;
    }

    let regeneration_interval = elixir_interval(state);

    for side in Side::ALL {
        {
            let runtime = state.side_mut(side);
            runtime.elixir = (runtime.elixir + dt / regeneration_interval).min(MAX_ELIXIR);
        }

        if disable_bots {
            continue;
        }
        if let Some(bot) = bot_side {
            if bot != side {
                continue;
            }
        }

        let think_in = state.side(side).think_in - dt;
        state.side_mut(side).think_in = think_in;
        if think_in <= 0.0 {
            let next_think = 0.75 + state.next_random() * 0.3;
            state.side_mut(side).think_in = next_think;

            if let Some(decision) = choose_bot_action(state, side) {
                play_card(
                    state,
                    Play {
                        side,
                        card_id: decision.card_id,
                        lane: decision.lane,
                        target_x: decision.target_x,
                        target_y: decision.target_y,
                        placement: None,
                    },
                );
            }
        }
    }

    update_units(state, dt);
    update_towers(state, dt);
    update_projectiles(state, dt);
    update_effects(state, dt);
    update_scheduled_game_events(state);

    state.units.retain(|unit| {
        unit.hp > 0.0 && unit.x > -40.0 && unit.x < 760.0 && unit.y > -40.0 && unit.y < 1000.0
    });

    check_game_end(state);
}

/// Crowns shown in the HUD: 3 once the enemy King has fallen, otherwise the
/// number of enemy Princess Towers destroyed.
#[must_use]
pub fn hud_crown_count(state: &GameState, side: Side) -> u32 {
    let enemy = side.other();
    if king_hp(state, enemy).is_some_and(|hp| hp <= 0.0) {
        return 3;
    }
    crown_count(state, side)
}
