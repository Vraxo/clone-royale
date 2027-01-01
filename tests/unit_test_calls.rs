//! The original unit tests, replayed.
//!
//! `tools/golden/trace-unit-tests.mjs` runs the original TypeScript test suite
//! and records every call the tests make into the game core: the arguments
//! before the call, the arguments after it and the return value
//! (`tests/golden/unit-test-calls.json`). This test feeds each recorded call to
//! the corresponding Rust function and requires the same mutations and the same
//! return value, so every state the original authors thought worth testing is
//! exercised here too, with their exact inputs.

mod common;

use std::collections::BTreeMap;

use clone_royale::game::bot::choose_bot_action;
use clone_royale::game::cards::{card_by_id, deal_opening_hand};
use clone_royale::game::collision::resolve_unit_collisions;
use clone_royale::game::combat::update_units;
use clone_royale::game::deployment::play_card;
use clone_royale::game::effects::update_effects;
use clone_royale::game::formation::get_formation_offsets;
use clone_royale::game::health::damage_target;
use clone_royale::game::lifetime::update_unit_lifetime;
use clone_royale::game::math::to_uint32;
use clone_royale::game::movement::{keep_ground_units_on_bridges, move_unit_toward_target};
use clone_royale::game::placement::{
    can_place_card, get_ground_deployment_zones, snap_to_arena_tile,
};
use clone_royale::game::projectiles::{add_projectile, update_projectiles};
use clone_royale::game::scheduled_game_events::update_scheduled_game_events;
use clone_royale::game::simulation::{create_game, step_game};
use clone_royale::game::state::lane_for_point;
use clone_royale::game::targeting::{find_enemy_tower, find_enemy_unit, find_tower_target};
use clone_royale::game::targets::Point;
use clone_royale::game::tower_combat::update_towers;
use clone_royale::game::types::{
    CardId, GameState, Lane, ProjectileSource, Side, Tower, Unit, UnitAttack, UnitCollision,
    UnitCombat, UnitDeployment, UnitHealth, UnitKind, UnitLifetime, UnitMovement, UnitTargeting,
    UnitTransform, UnitType,
};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use common::{compare_json, golden};

#[derive(Deserialize)]
struct Alias {
    arg: usize,
    state: usize,
    #[serde(rename = "unitIndex")]
    unit_index: usize,
}

#[derive(Deserialize)]
struct Call {
    tests: Vec<String>,
    r#fn: String,
    args: Vec<Value>,
    after: Vec<Value>,
    #[serde(default)]
    aliases: Vec<Alias>,
    #[serde(default)]
    result: Value,
}

fn marker(value: &Value) -> Option<&str> {
    value
        .as_object()
        .filter(|object| object.len() == 1)
        .and_then(|object| object.get("$"))
        .and_then(Value::as_str)
}

fn is_undefined(value: &Value) -> bool {
    marker(value) == Some("undefined")
}

/// A recorded number, including the non-finite ones JSON cannot hold.
fn number(value: &Value) -> f64 {
    match marker(value) {
        Some("NaN") => f64::NAN,
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => value
            .as_f64()
            .unwrap_or_else(|| panic!("expected a number, found {value}")),
    }
}

/// An entity id argument. The original's ids are plain numbers and its tests pass
/// `-1` for "no such entity"; Rust ids are `u32`, so map any negative id to one
/// that no entity in the recorded state carries (ids are only ever compared).
fn entity_id(value: &Value, state: &GameState) -> u32 {
    let id = number(value);
    if id >= 0.0 {
        return parse::<u32>(value);
    }
    let unused = u32::MAX;
    assert!(
        state.units.iter().all(|unit| unit.id != unused)
            && state.towers.iter().all(|tower| tower.id != unused)
    );
    unused
}

/// An optional argument: absent, `undefined` and `null` all mean "not given".
fn optional(args: &[Value], index: usize) -> Option<&Value> {
    args.get(index)
        .filter(|value| !is_undefined(value) && !value.is_null())
}

fn parse<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone())
        .unwrap_or_else(|error| panic!("cannot read {value}: {error}"))
}

/// The recorded state after a call: the state before with the changed top-level keys replaced.
fn expected_after(before: &Value, after: &Value) -> Value {
    if marker(after) == Some("same") {
        return before.clone();
    }
    let Some(changed) = after.get("$changed").and_then(Value::as_object) else {
        return after.clone();
    };
    let mut state = before.as_object().expect("states are objects").clone();
    for (key, value) in changed {
        state.insert(key.clone(), value.clone());
    }
    for key in after
        .get("$removed")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        state.remove(key.as_str().expect("key names"));
    }
    Value::Object(state)
}

/// `Tower.activated` is optional in the original and only ever tested for
/// truthiness; the Rust field is a plain `bool`. Treat "absent" as `false`.
fn normalize(value: &mut Value) {
    match value {
        Value::Object(object) => {
            let is_tower = object.contains_key("maxHp")
                && object.contains_key("attackInterval")
                && object.contains_key("kind");
            if is_tower && !object.contains_key("activated") {
                object.insert("activated".to_string(), Value::Bool(false));
            }
            object.values_mut().for_each(normalize);
        }
        Value::Array(items) => items.iter_mut().for_each(normalize),
        _ => {}
    }
}

fn same(what: &str, ours: &impl serde::Serialize, theirs: &Value) -> Result<(), String> {
    let mut ours = serde_json::to_value(ours).expect("serializes");
    let mut theirs = theirs.clone();
    normalize(&mut ours);
    normalize(&mut theirs);
    compare_json(what, &ours, &theirs)
}

/// The original passes structurally-typed fragments (`Pick<Unit, "health" | "lifetime">`).
/// Fill everything the fragment leaves out with neutral values.
fn unit_from_fragment(fragment: &Value) -> Unit {
    let mut unit = Unit {
        id: 1,
        side: Side::Blue,
        card_id: CardId::Knight,
        r#type: UnitType::Knight,
        lane: Lane::Left,
        transform: UnitTransform {
            x: 0.0,
            y: 0.0,
            facing: 0.0,
        },
        health: UnitHealth {
            hp: 1.0,
            max_hp: 1.0,
        },
        collision: UnitCollision {
            radius: 1.0,
            mass: None,
        },
        combat: UnitCombat {
            damage: 0.0,
            range: 0.0,
            attack_interval: 1.0,
            attack_cooldown: 0.0,
            attack: UnitAttack::Melee,
            splash_radius: 0.0,
        },
        targeting: UnitTargeting {
            can_target_air: false,
            targets_buildings_only: false,
        },
        lifetime: None,
        deployment: UnitDeployment {
            appearance_delay: 0.0,
            duration: 0.0,
            remaining: 0.0,
        },
        stun_remaining: None,
        kind: UnitKind::Troop,
        movement: Some(UnitMovement {
            speed: 0.0,
            is_air: false,
            formation_slot: None,
            step_cooldown: None,
        }),
    };
    if let Some(health) = fragment.get("health") {
        unit.health = parse::<UnitHealth>(health);
    }
    if let Some(lifetime) = fragment.get("lifetime") {
        unit.lifetime = Some(parse::<UnitLifetime>(lifetime));
    }
    unit
}

fn decision_json(state: &GameState, side: Side) -> Value {
    match choose_bot_action(state, side) {
        None => Value::Null,
        Some(decision) => {
            let mut object = Map::new();
            object.insert("cardId".into(), json!(decision.card_id));
            object.insert("lane".into(), json!(decision.lane));
            if let Some(x) = decision.target_x {
                object.insert("targetX".into(), json!(x));
            }
            if let Some(y) = decision.target_y {
                object.insert("targetY".into(), json!(y));
            }
            Value::Object(object)
        }
    }
}

/// Replays one recorded call. `Ok(false)` means the function is not one this
/// dispatcher knows; the test fails on any of those.
fn replay(call: &Call) -> Result<bool, String> {
    let args = &call.args;
    let after = |index: usize| expected_after(&args[index], &call.after[index]);
    let state = || parse::<GameState>(&args[0]);
    let result = if is_undefined(&call.result) {
        &Value::Null
    } else {
        &call.result
    };
    let side = |index: usize| parse::<Side>(&args[index]);

    match call.r#fn.as_str() {
        "simulation.createGame" => {
            let seed = optional(args, 0).map(|seed| to_uint32(number(seed)));
            same("result", &create_game(seed), result)?;
        }
        "simulation.stepGame" => {
            let mut state = state();
            let bot_side = optional(args, 2).map(parse::<Side>);
            let disable_bots = optional(args, 3).is_some_and(|value| value.as_bool() == Some(true));
            step_game(&mut state, number(&args[1]), bot_side, disable_bots);
            same("state", &state, &after(0))?;
        }
        "combat.updateUnits" => {
            let mut state = state();
            update_units(&mut state, number(&args[1]));
            same("state", &state, &after(0))?;
        }
        "towerCombat.updateTowers" => {
            let mut state = state();
            update_towers(&mut state, number(&args[1]));
            same("state", &state, &after(0))?;
        }
        "projectiles.updateProjectiles" => {
            let mut state = state();
            update_projectiles(&mut state, number(&args[1]));
            same("state", &state, &after(0))?;
        }
        "effects.updateEffects" => {
            let mut state = state();
            update_effects(&mut state, number(&args[1]));
            same("state", &state, &after(0))?;
        }
        "scheduledGameEvents.updateScheduledGameEvents" => {
            let mut state = state();
            update_scheduled_game_events(&mut state);
            same("state", &state, &after(0))?;
        }
        "collision.resolveUnitCollisions" => {
            let mut state = state();
            resolve_unit_collisions(&mut state);
            same("state", &state, &after(0))?;
        }
        "health.damageTarget" => {
            let mut state = state();
            let target_id = entity_id(&args[1], &state);
            damage_target(&mut state, target_id, number(&args[2]));
            same("state", &state, &after(0))?;
        }
        "deployment.playCard" => {
            let mut state = state();
            let played = play_card(
                &mut state,
                side(1),
                parse::<CardId>(&args[2]),
                parse::<Lane>(&args[3]),
                optional(args, 4).map(number),
                optional(args, 5).map(number),
                optional(args, 6).map(|point| Point {
                    x: number(&point["x"]),
                    y: number(&point["y"]),
                }),
            );
            same("result", &played, result)?;
            same("state", &state, &after(0))?;
        }
        "projectiles.addProjectile" => {
            let mut state = state();
            let target_id = optional(args, 4).map(|id| entity_id(id, &state));
            add_projectile(
                &mut state,
                side(1),
                number(&args[2]),
                number(&args[3]),
                target_id,
                number(&args[5]),
                number(&args[6]),
                number(&args[7]),
                number(&args[8]),
                parse::<ProjectileSource>(&args[9]),
                number(&args[10]),
                optional(args, 11).map_or(1.0, number),
            );
            same("state", &state, &after(0))?;
        }
        "placement.canPlaceCard" => {
            let state = state();
            let allowed = can_place_card(
                &state,
                side(1),
                parse::<CardId>(&args[2]),
                number(&args[3]),
                number(&args[4]),
            );
            same("result", &allowed, result)?;
            same("state", &state, &after(0))?;
        }
        "placement.getGroundDeploymentZones" => {
            let zones: Vec<Value> = get_ground_deployment_zones(&state(), side(1), number(&args[2]))
                .iter()
                .map(|zone| json!({ "minX": zone.min_x, "maxX": zone.max_x, "minY": zone.min_y, "maxY": zone.max_y }))
                .collect();
            same("result", &zones, result)?;
        }
        "placement.snapToArenaTile" => {
            let snapped = snap_to_arena_tile(Point {
                x: number(&args[0]["x"]),
                y: number(&args[0]["y"]),
            });
            same("result", &json!({ "x": snapped.x, "y": snapped.y }), result)?;
        }
        "state.laneForPoint" => same("result", &lane_for_point(number(&args[0])), result)?,
        "cards.cardById" => same("result", card_by_id(parse::<CardId>(&args[0])), result)?,
        "cards.dealOpeningHand" => {
            let opening = deal_opening_hand(&parse::<Vec<CardId>>(&args[0]));
            same(
                "result",
                &json!({ "hand": opening.hand, "drawPile": opening.draw_pile }),
                result,
            )?;
        }
        "formation.getFormationOffsets" => {
            let offsets: Vec<Value> = get_formation_offsets(
                parse::<u32>(&args[0]),
                number(&args[1]),
                optional(args, 2).map_or(1.0, number),
            )
            .iter()
            .map(|offset| json!({ "x": offset.x, "y": offset.y }))
            .collect();
            same("result", &offsets, result)?;
        }
        "bot.chooseBotAction" => {
            let state = state();
            same("result", &decision_json(&state, side(1)), result)?;
            same("state", &state, &after(0))?;
        }
        "targeting.findEnemyUnit" => {
            let state = state();
            let found = find_enemy_unit(
                &state,
                &parse::<Unit>(&args[1]),
                number(&args[2]),
                optional(args, 3).is_some_and(|value| value.as_bool() == Some(true)),
                optional(args, 4).is_some_and(|value| value.as_bool() == Some(true)),
            );
            same("result", &found, result)?;
        }
        "targeting.findEnemyTower" => {
            let state = state();
            same(
                "result",
                &find_enemy_tower(&state, &parse::<Unit>(&args[1])),
                result,
            )?;
        }
        "targeting.findTowerTarget" => {
            let units = parse::<Vec<Unit>>(&args[1]);
            same(
                "result",
                &find_tower_target(&parse::<Tower>(&args[0]), &units),
                result,
            )?;
        }
        "movement.moveUnitTowardTarget" => {
            let mut state = state();
            let mut unit = parse::<Unit>(&args[1]);
            let target_id = entity_id(&args[5], &state);
            let moved = move_unit_toward_target(
                &state,
                &mut unit,
                number(&args[2]),
                number(&args[3]),
                number(&args[4]),
                target_id,
            );
            // Where the original was handed the very object stored in
            // `state.units`, its in-place mutation shows in the state as well.
            for alias in call
                .aliases
                .iter()
                .filter(|alias| alias.arg == 1 && alias.state == 0)
            {
                state.units[alias.unit_index] = unit;
            }
            same("result", &moved, result)?;
            same("unit", &unit, &after(1))?;
            same("state", &state, &after(0))?;
        }
        "movement.keepGroundUnitsOnBridges" => {
            let mut units = parse::<Vec<Unit>>(&args[0]);
            keep_ground_units_on_bridges(&mut units);
            same("units", &units, &after(0))?;
        }
        "lifetime.updateUnitLifetime" => {
            let mut unit = unit_from_fragment(&args[0]);
            let expired = update_unit_lifetime(&mut unit, number(&args[1]));
            same("result", &expired, result)?;
            let expected = after(0);
            same("unit.health", &unit.health, &expected["health"])?;
            match expected.get("lifetime") {
                Some(lifetime) => same("unit.lifetime", &unit.lifetime, lifetime)?,
                None => same("unit.lifetime", &unit.lifetime, &Value::Null)?,
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[test]
fn every_call_made_by_the_original_unit_tests_gives_the_same_result() {
    #[derive(Deserialize)]
    struct TestFile {
        file: String,
        tests: u32,
        calls: u32,
    }
    #[derive(Deserialize)]
    struct Trace {
        files: Vec<TestFile>,
        calls: Vec<Call>,
    }
    let trace: Trace = serde_json::from_value(golden("unit-test-calls.json"))
        .expect("unit-test-calls.json parses");
    assert!(
        trace.calls.len() >= 250,
        "expected the full trace, found {} calls",
        trace.calls.len()
    );
    assert!(trace.files.iter().map(|file| file.tests).sum::<u32>() >= 180);

    let mut replayed: BTreeMap<&str, u32> = BTreeMap::new();
    let mut failures = Vec::new();
    for (index, call) in trace.calls.iter().enumerate() {
        match replay(call) {
            Ok(true) => *replayed.entry(call.r#fn.as_str()).or_default() += 1,
            Ok(false) => failures.push(format!(
                "call {index}: no Rust counterpart wired up for `{}`",
                call.r#fn
            )),
            Err(message) => failures.push(format!(
                "call {index} `{}` (from {}): {message}",
                call.r#fn,
                call.tests.join(", ")
            )),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} calls differ:\n{}",
        failures.len(),
        trace.calls.len(),
        failures.join("\n")
    );

    // Every original test file that touches the core contributed calls.
    for file in trace.files.iter().filter(|file| file.calls > 0) {
        assert!(
            trace
                .calls
                .iter()
                .any(|call| call.tests.contains(&file.file)),
            "{} contributed nothing",
            file.file
        );
    }
    assert!(
        replayed.len() >= 25,
        "only {} distinct functions were exercised",
        replayed.len()
    );
    println!(
        "{} calls across {} functions, all identical to the original",
        trace.calls.len(),
        replayed.len()
    );
}
