use super::bot::choose_bot_action;
use super::cards::{deal_opening_hand, STARTER_DECK};
use super::combat::update_units;
use super::deployment::play_card;
use super::effects::update_effects;
use super::match_rules::MATCH_RULES;
use super::projectiles::update_projectiles;
use super::scheduled_game_events::update_scheduled_game_events;
use super::state::{
    add_event, next_random, FIELD_HEIGHT, KING_TOWER_Y, LANE_X, MAX_ELIXIR, PRINCESS_TOWER_Y,
};
use super::tower_combat::update_towers;
use super::types::{
    GameEvent, GameLogEvent, GameState, MatchEndReason, MatchPhase, Side, SideRecord, SideState,
    Tower, TowerKind, TowerLane, Winner,
};

pub use super::state::SIMULATION_STEP;

fn make_side_state() -> SideState {
    let opening = deal_opening_hand(&STARTER_DECK);
    SideState {
        elixir: 5.0,
        hand: opening.hand,
        draw_pile: opening.draw_pile,
        think_in: 0.55,
        cards_played: 0,
    }
}

fn add_tower(state: &mut GameState, side: Side, kind: TowerKind, lane: TowerLane, x: f64, y: f64) {
    let king = kind == TowerKind::King;
    let id = state.next_id;
    state.next_id += 1;
    state.towers.push(Tower {
        id,
        side,
        kind,
        lane,
        x,
        y,
        hp: if king { 2800.0 } else { 1650.0 },
        max_hp: if king { 2800.0 } else { 1650.0 },
        radius: if king { 60.0 } else { 45.0 },
        damage: if king { 92.0 } else { 76.0 },
        range: if king { 275.0 } else { 245.0 },
        attack_interval: if king { 0.95 } else { 1.05 },
        attack_cooldown: 0.3,
        stun_remaining: None,
        activated: false,
    });
}

/// Creates a fresh match. `None` uses the original's default seed, `20261115`
/// (`createGame(seed = 20261115)`).
#[must_use]
pub fn create_game(seed: Option<u32>) -> GameState {
    let safe_seed = seed.unwrap_or(20_261_115);
    let mut state = GameState {
        time: 0.0,
        phase: MatchPhase::Regulation,
        overtime_start_crowns: None,
        game_over: false,
        winner: None,
        units: Vec::new(),
        towers: Vec::new(),
        projectiles: Vec::new(),
        effects: Vec::new(),
        scheduled_events: Vec::new(),
        sides: SideRecord {
            blue: make_side_state(),
            red: make_side_state(),
        },
        next_id: 1,
        seed: f64::from(if safe_seed == 0 { 1 } else { safe_seed }),
        events: vec![GameLogEvent::BattleStarted],
        simulation_events: Vec::new(),
    };

    add_tower(
        &mut state,
        Side::Red,
        TowerKind::Princess,
        TowerLane::Left,
        LANE_X.left,
        PRINCESS_TOWER_Y,
    );
    add_tower(
        &mut state,
        Side::Red,
        TowerKind::Princess,
        TowerLane::Right,
        LANE_X.right,
        PRINCESS_TOWER_Y,
    );
    add_tower(
        &mut state,
        Side::Red,
        TowerKind::King,
        TowerLane::Center,
        270.0,
        KING_TOWER_Y,
    );
    add_tower(
        &mut state,
        Side::Blue,
        TowerKind::Princess,
        TowerLane::Left,
        LANE_X.left,
        FIELD_HEIGHT - PRINCESS_TOWER_Y,
    );
    add_tower(
        &mut state,
        Side::Blue,
        TowerKind::Princess,
        TowerLane::Right,
        LANE_X.right,
        FIELD_HEIGHT - PRINCESS_TOWER_Y,
    );
    add_tower(
        &mut state,
        Side::Blue,
        TowerKind::King,
        TowerLane::Center,
        270.0,
        FIELD_HEIGHT - KING_TOWER_Y,
    );

    state
}

fn crown_count(state: &GameState, side: Side) -> u32 {
    state
        .towers
        .iter()
        .filter(|tower| tower.side != side && tower.kind == TowerKind::Princess && tower.hp <= 0.0)
        .count() as u32
}

fn finish_game(state: &mut GameState, winner: Winner, reason: MatchEndReason) {
    state.game_over = true;
    state.phase = MatchPhase::Finished;
    state.winner = Some(winner);
    state
        .simulation_events
        .push(GameEvent::MatchEnded { winner });
    add_event(state, GameLogEvent::MatchEnded { winner, reason });
}

fn begin_overtime(state: &mut GameState) {
    state.phase = MatchPhase::Overtime;
    state.simulation_events.push(GameEvent::MatchPhaseChanged {
        phase: MatchPhase::Overtime,
    });
    state.overtime_start_crowns = Some(SideRecord {
        blue: crown_count(state, Side::Blue),
        red: crown_count(state, Side::Red),
    });
    add_event(
        state,
        GameLogEvent::MatchPhaseChanged {
            phase: MatchPhase::Overtime,
        },
    );
}

fn begin_tiebreaker(state: &mut GameState) {
    state.phase = MatchPhase::Tiebreaker;
    state.simulation_events.push(GameEvent::MatchPhaseChanged {
        phase: MatchPhase::Tiebreaker,
    });
    state.units = Vec::new();
    state.projectiles = Vec::new();
    state.effects = Vec::new();
    state.scheduled_events = Vec::new();
    add_event(
        state,
        GameLogEvent::MatchPhaseChanged {
            phase: MatchPhase::Tiebreaker,
        },
    );
}

fn check_game_end(state: &mut GameState) {
    let king_fallen = |side: Side| {
        state
            .towers
            .iter()
            .find(|tower| tower.side == side && tower.kind == TowerKind::King)
            .is_some_and(|king| king.hp <= 0.0)
    };

    if king_fallen(Side::Blue) {
        finish_game(state, Winner::Red, MatchEndReason::KingTower);
        return;
    }

    if king_fallen(Side::Red) {
        finish_game(state, Winner::Blue, MatchEndReason::KingTower);
        return;
    }

    if state.phase == MatchPhase::Regulation && state.time >= MATCH_RULES.regulation_seconds {
        let blue_crowns = crown_count(state, Side::Blue);
        let red_crowns = crown_count(state, Side::Red);

        if blue_crowns != red_crowns {
            let winner = if blue_crowns > red_crowns {
                Winner::Blue
            } else {
                Winner::Red
            };
            finish_game(state, winner, MatchEndReason::Crowns);
            return;
        }

        begin_overtime(state);
        return;
    }

    if state.phase == MatchPhase::Overtime {
        if let Some(start_crowns) = state.overtime_start_crowns {
            let blue_took_tower = crown_count(state, Side::Blue) > start_crowns.blue;
            let red_took_tower = crown_count(state, Side::Red) > start_crowns.red;

            if blue_took_tower != red_took_tower {
                let winner = if blue_took_tower {
                    Winner::Blue
                } else {
                    Winner::Red
                };
                finish_game(state, winner, MatchEndReason::Overtime);
                return;
            }
        }

        if state.time >= MATCH_RULES.regulation_seconds + MATCH_RULES.overtime_seconds {
            begin_tiebreaker(state);
        }
    }
}

fn update_tiebreaker(state: &mut GameState, dt: f64) {
    let damage = MATCH_RULES.tiebreaker_damage_per_second * dt;
    let lowest_tower = |side: Side| {
        state
            .towers
            .iter()
            .filter(|tower| tower.side == side && tower.hp > 0.0)
            .map(|tower| tower.hp)
            .fold(f64::INFINITY, f64::min)
    };
    let lowest_blue_tower = lowest_tower(Side::Blue);
    let lowest_red_tower = lowest_tower(Side::Red);
    let blue_loses = lowest_blue_tower <= damage;
    let red_loses = lowest_red_tower <= damage;

    for tower in &mut state.towers {
        tower.hp = (tower.hp - damage).max(0.0);
    }

    if blue_loses && red_loses {
        finish_game(state, Winner::Draw, MatchEndReason::Tiebreaker);
    } else if blue_loses {
        finish_game(state, Winner::Red, MatchEndReason::Tiebreaker);
    } else if red_loses {
        finish_game(state, Winner::Blue, MatchEndReason::Tiebreaker);
    }
}

fn elixir_interval(state: &GameState) -> f64 {
    if state.phase == MatchPhase::Overtime {
        let overtime_time = state.time - MATCH_RULES.regulation_seconds;
        return if overtime_time >= MATCH_RULES.overtime_triple_elixir_starts_at {
            2.8 / 3.0
        } else {
            2.8 / 2.0
        };
    }

    if state.time >= MATCH_RULES.double_elixir_starts_at {
        2.8 / 2.0
    } else {
        2.8
    }
}

fn emit_countdown_events(
    state: &mut GameState,
    previous_time: f64,
    current_time: f64,
    end_time: f64,
) {
    for seconds in (1..=10_u8).rev() {
        let trigger_time = end_time - f64::from(seconds);
        if previous_time < trigger_time && current_time >= trigger_time {
            state
                .simulation_events
                .push(GameEvent::CountdownStarted { seconds });
        }
    }
}

/// Advances the match by `dt` seconds.
///
/// `bot_side` limits the built-in bot to one side (`None` lets it play both);
/// `disable_bots` turns it off entirely.
pub fn step_game(state: &mut GameState, dt: f64, bot_side: Option<Side>, disable_bots: bool) {
    if state.game_over {
        return;
    }

    state.simulation_events = Vec::new();
    let previous_time = state.time;
    state.time += dt;

    if state.phase == MatchPhase::Regulation {
        emit_countdown_events(
            state,
            previous_time,
            state.time,
            MATCH_RULES.regulation_seconds,
        );
    } else if state.phase == MatchPhase::Overtime {
        emit_countdown_events(
            state,
            previous_time,
            state.time,
            MATCH_RULES.regulation_seconds + MATCH_RULES.overtime_seconds,
        );
    }

    if previous_time < MATCH_RULES.double_elixir_starts_at
        && state.time >= MATCH_RULES.double_elixir_starts_at
    {
        state
            .simulation_events
            .push(GameEvent::ElixirBoostStarted { multiplier: 2 });
    }

    let triple_elixir_starts_at =
        MATCH_RULES.regulation_seconds + MATCH_RULES.overtime_triple_elixir_starts_at;
    if previous_time < triple_elixir_starts_at && state.time >= triple_elixir_starts_at {
        state
            .simulation_events
            .push(GameEvent::ElixirBoostStarted { multiplier: 3 });
    }

    if state.phase == MatchPhase::Tiebreaker {
        update_tiebreaker(state, dt);
        return;
    }

    let regeneration_interval = elixir_interval(state);

    for side in Side::ALL {
        let runtime = &mut state.sides[side];
        runtime.elixir = MAX_ELIXIR.min(runtime.elixir + dt / regeneration_interval);
        if disable_bots || bot_side.is_some_and(|bot_side| side != bot_side) {
            continue;
        }

        runtime.think_in -= dt;

        if runtime.think_in <= 0.0 {
            let think_in = 0.75 + next_random(state) * 0.3;
            state.sides[side].think_in = think_in;
            if let Some(decision) = choose_bot_action(state, side) {
                play_card(
                    state,
                    side,
                    decision.card_id,
                    decision.lane,
                    decision.target_x,
                    decision.target_y,
                    None,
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
        unit.health.hp > 0.0
            && unit.transform.x > -40.0
            && unit.transform.x < 760.0
            && unit.transform.y > -40.0
            && unit.transform.y < 1000.0
    });

    check_game_end(state);
}
