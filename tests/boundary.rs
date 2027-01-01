//! Boundary cases: situations in which the numbers sit exactly on the
//! thresholds the rules compare against (a target at precisely attack range, a
//! hit that leaves precisely zero hit points, elixir precisely equal to a card's
//! cost, the clock precisely on a phase change).
//!
//! `tools/golden/generate.mjs` builds each case from the original TypeScript
//! game as a seed plus a list of small operations and records a digest of the
//! whole state after every operation. The same operations are applied here.

mod common;

use clone_royale::game::collision::resolve_unit_collisions;
use clone_royale::game::combat::update_units;
use clone_royale::game::deployment::play_card;
use clone_royale::game::effects::update_effects;
use clone_royale::game::health::damage_target;
use clone_royale::game::placement::can_place_card;
use clone_royale::game::projectiles::update_projectiles;
use clone_royale::game::scheduled_game_events::update_scheduled_game_events;
use clone_royale::game::simulation::{create_game, step_game, SIMULATION_STEP};
use clone_royale::game::state::lane_for_point;
use clone_royale::game::targeting::{find_enemy_tower, find_enemy_unit, find_tower_target};
use clone_royale::game::targets::Point;
use clone_royale::game::tower_combat::update_towers;
use clone_royale::game::types::{CardId, GameState, Side};
use serde::Deserialize;
use serde_json::Value;

use common::{digest_queries, digest_state, golden, Digest};

#[derive(Deserialize)]
struct Case {
    t: String,
    seed: u32,
    ops: Vec<Vec<Value>>,
    trail: String,
    digest: String,
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("expected a number, found {value}"))
}

fn index(value: &Value) -> usize {
    usize::try_from(value.as_u64().expect("an index")).expect("fits")
}

fn parse<T: serde::de::DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone())
        .unwrap_or_else(|error| panic!("cannot read {value}: {error}"))
}

/// Writes `value` at a dotted path ("units.3.health.hp") by way of the state's JSON form.
fn set_path(state: &mut GameState, path: &str, value: &Value) {
    let mut json = serde_json::to_value(&*state).expect("state serializes");
    let mut node = &mut json;
    let keys: Vec<&str> = path.split('.').collect();
    for key in &keys[..keys.len() - 1] {
        node = match key.parse::<usize>() {
            Ok(position) => &mut node[position],
            Err(_) => &mut node[*key],
        };
    }
    let last = keys[keys.len() - 1];
    match last.parse::<usize>() {
        Ok(position) => node[position] = value.clone(),
        Err(_) => node[last] = value.clone(),
    }
    *state = serde_json::from_value(json)
        .unwrap_or_else(|error| panic!("state unreadable after setting {path}: {error}"));
}

/// Applies one operation. Returns false for pure edits, after which no digest is recorded.
fn apply(state: &mut GameState, op: &[Value], d: &mut Digest) -> bool {
    let name = op[0].as_str().expect("operation name");
    let args = &op[1..];
    match name {
        "set" => {
            set_path(state, args[0].as_str().expect("path"), &args[1]);
            return false;
        }
        "move" => {
            let unit = &mut state.units[index(&args[0])];
            unit.transform.x = number(&args[1]);
            unit.transform.y = number(&args[2]);
            return false;
        }
        "ready" => {
            for unit in &mut state.units {
                unit.deployment.remaining = 0.0;
                unit.deployment.appearance_delay = 0.0;
            }
            return false;
        }
        "play" => {
            let side: Side = parse(&args[0]);
            let card_id: CardId = parse(&args[1]);
            let (x, y) = (number(&args[2]), number(&args[3]));
            let runtime = &mut state.sides[side];
            runtime.elixir = 10.0;
            if !runtime.hand.contains(&card_id) {
                if runtime.hand.is_empty() {
                    runtime.hand.push(card_id);
                } else {
                    runtime.hand[0] = card_id;
                }
            }
            let played = play_card(
                state,
                side,
                card_id,
                lane_for_point(x),
                Some(x),
                Some(y),
                Some(Point { x, y }),
            );
            d.bool(played);
        }
        "units" => update_units(state, number(&args[0])),
        "towers" => update_towers(state, number(&args[0])),
        "projectiles" => update_projectiles(state, number(&args[0])),
        "collide" => resolve_unit_collisions(state),
        "effects" => update_effects(state, number(&args[0])),
        "scheduled" => update_scheduled_game_events(state),
        "damage" => damage_target(state, parse::<u32>(&args[0]), number(&args[1])),
        "step" => {
            let bot_side = if args[1].is_null() {
                None
            } else {
                Some(parse::<Side>(&args[1]))
            };
            let disable_bots = args[2].as_bool().expect("flag");
            for _ in 0..index(&args[0]) {
                step_game(state, SIMULATION_STEP, bot_side, disable_bots);
                digest_state(d, state);
            }
        }
        "queries" => digest_queries(d, state),
        "place" => {
            let allowed = can_place_card(
                state,
                parse(&args[0]),
                parse(&args[1]),
                number(&args[2]),
                number(&args[3]),
            );
            d.bool(allowed);
        }
        "find" => {
            let unit = state.units[index(&args[0])];
            let found = find_enemy_unit(
                state,
                &unit,
                number(&args[1]),
                args[2].as_bool().expect("flag"),
                args[3].as_bool().expect("flag"),
            );
            d.opt_num(found.map(|found| f64::from(found.id)));
        }
        "findTower" => {
            let unit = state.units[index(&args[0])];
            d.opt_num(find_enemy_tower(state, &unit).map(|tower| f64::from(tower.id)));
        }
        "towerTarget" => {
            let tower = state.towers[index(&args[0])];
            d.opt_num(find_tower_target(&tower, &state.units).map(|unit| f64::from(unit.id)));
        }
        other => panic!("unknown boundary operation `{other}`"),
    }
    digest_state(d, state);
    true
}

fn run(case: &Case) -> Result<(), String> {
    let mut state = create_game(Some(case.seed));
    let mut d = Digest::new();
    let mut recorded = 0;
    for (position, op) in case.ops.iter().enumerate() {
        if !apply(&mut state, op, &mut d) {
            continue;
        }
        let expected = &case.trail[recorded * 4..recorded * 4 + 4];
        recorded += 1;
        if &d.hex()[..4] != expected {
            let history: Vec<String> = case.ops[..=position]
                .iter()
                .map(|op| Value::Array(op.clone()).to_string())
                .collect();
            return Err(format!(
                "differs after operation {position}:\n    {}",
                history.join("\n    ")
            ));
        }
    }
    if d.hex() != case.digest {
        return Err("final digest differs".to_string());
    }
    Ok(())
}

#[test]
fn values_exactly_on_a_threshold_are_decided_like_the_original() {
    let cases: Vec<Case> = serde_json::from_value(golden("boundary.json")["cases"].clone())
        .expect("boundary.json parses");
    assert!(
        cases.len() >= 1500,
        "expected the full boundary set, found {} cases",
        cases.len()
    );

    let mut failures = Vec::new();
    let mut per_template = std::collections::BTreeMap::new();
    for (number, case) in cases.iter().enumerate() {
        *per_template.entry(case.t.as_str()).or_insert(0u32) += 1;
        if let Err(message) = run(case) {
            failures.push(format!(
                "case {number} ({}, seed {}) {message}",
                case.t, case.seed
            ));
        }
    }
    assert!(per_template.len() >= 8, "templates: {per_template:?}");
    assert!(
        failures.is_empty(),
        "{} of {} boundary cases differ; the first few:\n{}",
        failures.len(),
        cases.len(),
        failures
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
