//! Constants, card data and pure helpers, checked against values dumped from
//! the original TypeScript (`tests/golden/reference.json`).

mod common;

use clone_royale::cards::{
    archer::{ARCHER, ARCHERS_CARD},
    arrows::ARROWS_CARD,
    baby_dragon::{BABY_DRAGON, BABY_DRAGON_CARD},
    cannon::{CANNON, CANNON_CARD},
    fireball::FIREBALL_CARD,
    giant::{GIANT, GIANT_CARD},
    knight::{KNIGHT, KNIGHT_CARD},
    mini_pekka::{MINI_PEKKA, MINI_PEKKA_CARD},
    skeleton::{SKELETON, SKELETON_ARMY_CARD},
    valkyrie::{VALKYRIE, VALKYRIE_CARD},
    zap::ZAP_CARD,
};
use clone_royale::format_clock::format_clock;
use clone_royale::game::cards::{
    card_by_id, deal_opening_hand, CARDS, OPENING_HAND_SIZE, STARTER_DECK,
};
use clone_royale::game::formation::get_formation_offsets;
use clone_royale::game::history::create_game_history;
use clone_royale::game::match_rules::MATCH_RULES;
use clone_royale::game::math::{hypot, round, to_uint32};
use clone_royale::game::placement::snap_to_arena_tile;
use clone_royale::game::replay_playback::ReplayPlaybackSession;
use clone_royale::game::simulation::{create_game, step_game, SIMULATION_STEP};
use clone_royale::game::state::{
    add_event, direction_for, lane_for_point, next_random, other_side, ticks_to_seconds,
    ARENA_TILE_SIZE, FIELD_HEIGHT, FIELD_WIDTH, KING_TOWER_Y, LANE_SPLIT_X, LANE_X, MATCH_LENGTH,
    MAX_ELIXIR, PRINCESS_TOWER_Y, RIVER_BOTTOM, RIVER_TOP, SIMULATION_RATE,
};
use clone_royale::game::targets::Point;
use clone_royale::game::types::{
    CardDefinition, CardDefinitionBase, CardId, GameLogEvent, Side, UnitType,
};
use serde_json::{json, Value};

use common::{compare_json, digest_state, from_bits, golden, Digest};

fn reference() -> Value {
    golden("reference.json")
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("expected a number, found {value}"))
}

fn same(path: &str, ours: &impl serde::Serialize, theirs: &Value) {
    let ours = serde_json::to_value(ours).expect("serializes");
    compare_json(path, &ours, theirs).unwrap_or_else(|message| panic!("{message}"));
}

#[test]
fn the_reference_data_names_its_source() {
    let reference = reference();
    assert_eq!(
        reference["source"]["repository"],
        "https://github.com/Vraxo/cloneroyale.git"
    );
    assert_eq!(
        reference["source"]["commit"].as_str().map(str::len),
        Some(40)
    );
}

#[test]
fn constants_equal_the_original() {
    let reference = reference();
    let constants = &reference["constants"];
    for (name, ours) in [
        ("FIELD_WIDTH", FIELD_WIDTH),
        ("FIELD_HEIGHT", FIELD_HEIGHT),
        ("ARENA_TILE_SIZE", ARENA_TILE_SIZE),
        ("RIVER_TOP", RIVER_TOP),
        ("RIVER_BOTTOM", RIVER_BOTTOM),
        ("KING_TOWER_Y", KING_TOWER_Y),
        ("PRINCESS_TOWER_Y", PRINCESS_TOWER_Y),
        ("LANE_SPLIT_X", LANE_SPLIT_X),
        ("MAX_ELIXIR", MAX_ELIXIR),
        ("MATCH_LENGTH", MATCH_LENGTH),
        ("SIMULATION_RATE", SIMULATION_RATE),
        ("SIMULATION_STEP", SIMULATION_STEP),
        ("OPENING_HAND_SIZE", OPENING_HAND_SIZE as f64),
    ] {
        assert_eq!(ours, number(&constants[name]), "{name}");
    }
    same("LANE_X", &LANE_X, &constants["LANE_X"]);

    // Derived values, bit for bit.
    let bits = &reference["constantBits"];
    assert_eq!(
        LANE_X.left.to_bits(),
        from_bits(&bits["LANE_X_left"]).to_bits()
    );
    assert_eq!(
        LANE_X.right.to_bits(),
        from_bits(&bits["LANE_X_right"]).to_bits()
    );
    assert_eq!(
        LANE_SPLIT_X.to_bits(),
        from_bits(&bits["LANE_SPLIT_X"]).to_bits()
    );
    assert_eq!(
        SIMULATION_STEP.to_bits(),
        from_bits(&bits["SIMULATION_STEP"]).to_bits()
    );

    let rules = &reference["MATCH_RULES"];
    assert_eq!(rules.as_object().map(serde_json::Map::len), Some(5));
    assert_eq!(
        MATCH_RULES.regulation_seconds,
        number(&rules["regulationSeconds"])
    );
    assert_eq!(
        MATCH_RULES.overtime_seconds,
        number(&rules["overtimeSeconds"])
    );
    assert_eq!(
        MATCH_RULES.double_elixir_starts_at,
        number(&rules["doubleElixirStartsAt"])
    );
    assert_eq!(
        MATCH_RULES.overtime_triple_elixir_starts_at,
        number(&rules["overtimeTripleElixirStartsAt"])
    );
    assert_eq!(
        MATCH_RULES.tiebreaker_damage_per_second,
        number(&rules["tiebreakerDamagePerSecond"])
    );
}

#[test]
fn every_card_definition_equals_the_original() {
    let reference = reference();

    let order: Vec<&str> = reference["cardOrder"]
        .as_array()
        .expect("array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let ours: Vec<&str> = CardId::ALL.iter().map(|id| id.as_str()).collect();
    assert_eq!(ours, order, "CardId order is the key order of CARDS");
    assert_eq!(CARDS.len(), order.len());

    for id in CardId::ALL {
        let card = card_by_id(id);
        assert_eq!(card.id(), id);
        // Serialized, a Rust card is the original's object: same keys, same values.
        same(
            &format!("CARDS.{id}"),
            card,
            &reference["CARDS"][id.as_str()],
        );
    }

    same("STARTER_DECK", &STARTER_DECK, &reference["STARTER_DECK"]);
    let opening = deal_opening_hand(&STARTER_DECK);
    assert_eq!(opening.hand, STARTER_DECK[..4]);
    assert_eq!(opening.draw_pile, STARTER_DECK[4..]);
    let short = deal_opening_hand(&STARTER_DECK[..2]);
    assert_eq!((short.hand.len(), short.draw_pile.len()), (2, 0));
}

#[test]
fn card_modules_export_the_units_their_cards_use() {
    let pairs: [(CardDefinition, UnitType); 8] = [
        (CardDefinition::Troop(ARCHERS_CARD), ARCHER.identity.r#type),
        (
            CardDefinition::Troop(BABY_DRAGON_CARD),
            BABY_DRAGON.identity.r#type,
        ),
        (
            CardDefinition::Building(CANNON_CARD),
            CANNON.identity.r#type,
        ),
        (CardDefinition::Troop(GIANT_CARD), GIANT.identity.r#type),
        (CardDefinition::Troop(KNIGHT_CARD), KNIGHT.identity.r#type),
        (
            CardDefinition::Troop(MINI_PEKKA_CARD),
            MINI_PEKKA.identity.r#type,
        ),
        (
            CardDefinition::Troop(SKELETON_ARMY_CARD),
            SKELETON.identity.r#type,
        ),
        (
            CardDefinition::Troop(VALKYRIE_CARD),
            VALKYRIE.identity.r#type,
        ),
    ];
    for (card, unit_type) in pairs {
        let unit_card = card.as_unit_card().expect("a unit card");
        assert_eq!(
            unit_card.unit().identity().r#type,
            unit_type,
            "{}",
            card.name()
        );
        assert_eq!(*card_by_id(card.id()), card);
    }
    for spell in [ARROWS_CARD, FIREBALL_CARD, ZAP_CARD] {
        assert_eq!(card_by_id(spell.id).as_spell_card(), Some(&spell));
        assert!(card_by_id(spell.id).as_unit_card().is_none());
    }
}

#[test]
fn a_new_game_equals_the_original() {
    let reference = reference();
    same(
        "createGame()",
        &create_game(None),
        &reference["initialState"],
    );
    same(
        "createGame(0)",
        &create_game(Some(0)),
        &reference["initialStateSeedZero"],
    );
    assert_eq!(create_game(Some(0)).seed, 1.0, "seed 0 is replaced by 1");
    assert_eq!(create_game(None), create_game(Some(20_261_115)));
}

#[test]
fn next_random_reproduces_the_original_sequence() {
    for run in reference()["nextRandom"].as_array().expect("array") {
        let seed = number(&run["seed"]);
        let mut state = create_game(Some(to_uint32(seed)));
        for (index, expected) in run["values"].as_array().expect("array").iter().enumerate() {
            let value = next_random(&mut state);
            assert_eq!(
                value.to_bits(),
                from_bits(expected).to_bits(),
                "seed {seed}, draw {index}"
            );
            assert!((0.0..1.0).contains(&value));
        }
        // Far beyond 2^53 the seed additions round; the generator must follow.
        state.seed = 9_007_199_254_740_000.0;
        for (index, expected) in run["far"].as_array().expect("array").iter().enumerate() {
            assert_eq!(
                next_random(&mut state).to_bits(),
                from_bits(expected).to_bits(),
                "seed {seed}, far draw {index}"
            );
        }
        assert_eq!(state.seed.to_bits(), from_bits(&run["finalSeed"]).to_bits());
    }
}

#[test]
fn javascript_math_helpers_are_bit_identical() {
    let reference = reference();

    let cases = reference["hypot"].as_array().expect("array");
    assert!(cases.len() >= 2000);
    for case in cases {
        let (x, y, expected) = (
            from_bits(&case[0]),
            from_bits(&case[1]),
            from_bits(&case[2]),
        );
        assert_eq!(
            hypot(x, y).to_bits(),
            expected.to_bits(),
            "Math.hypot({x:?}, {y:?}) = {expected:?}, got {:?}",
            hypot(x, y)
        );
    }

    let cases = reference["round"].as_array().expect("array");
    assert!(cases.len() >= 600);
    for case in cases {
        let (value, expected) = (from_bits(&case[0]), from_bits(&case[1]));
        // `-0` and `0` are both acceptable where JavaScript returns a signed zero.
        assert!(
            round(value) == expected,
            "Math.round({value:?}) = {expected:?}, got {:?}",
            round(value)
        );
    }

    for case in reference["toUint32"].as_array().expect("array") {
        let value = from_bits(&case[0]);
        assert_eq!(
            f64::from(to_uint32(value)),
            number(&case[1]),
            "{value:?} >>> 0"
        );
    }
}

#[test]
fn formation_offsets_equal_the_original() {
    let cases = reference()["formation"].clone();
    for case in cases.as_array().expect("array") {
        let count = number(&case["count"]) as u32;
        let offsets =
            get_formation_offsets(count, number(&case["radius"]), number(&case["direction"]));
        let ours: Vec<Value> = offsets
            .iter()
            .map(|offset| json!({ "x": offset.x, "y": offset.y }))
            .collect();
        same(&format!("formation({count})"), &ours, &case["offsets"]);
    }
}

#[test]
fn arena_helpers_equal_the_original() {
    let reference = reference();

    for case in reference["snap"].as_array().expect("array") {
        let point = Point {
            x: number(&case["point"]["x"]),
            y: number(&case["point"]["y"]),
        };
        let snapped = snap_to_arena_tile(point);
        assert_eq!(
            (snapped.x, snapped.y),
            (number(&case["snapped"]["x"]), number(&case["snapped"]["y"])),
            "{point:?}"
        );
    }
    for case in reference["lanes"].as_array().expect("array") {
        let x = number(&case["x"]);
        assert_eq!(
            lane_for_point(x).as_str(),
            case["lane"].as_str().expect("lane"),
            "laneForPoint({x})"
        );
    }
    for case in reference["sides"].as_array().expect("array") {
        let side = Side::parse(case["side"].as_str().expect("side")).expect("a side");
        assert_eq!(
            other_side(side).as_str(),
            case["other"].as_str().expect("side")
        );
        assert_eq!(direction_for(side), number(&case["direction"]));
    }
    for case in reference["ticksToSeconds"].as_array().expect("array") {
        assert_eq!(
            ticks_to_seconds(number(&case["ticks"])),
            number(&case["seconds"])
        );
    }
    for case in reference["formatClock"].as_array().expect("array") {
        let seconds = number(&case["seconds"]);
        assert_eq!(
            format_clock(seconds),
            case["text"].as_str().expect("text"),
            "formatClock({seconds})"
        );
    }
}

#[test]
fn the_battle_feed_keeps_the_newest_five_entries() {
    let reference = reference();
    let mut state = create_game(Some(9));
    for (index, expected) in reference["addEvent"]
        .as_array()
        .expect("array")
        .iter()
        .enumerate()
    {
        let side = if index % 2 == 0 {
            Side::Blue
        } else {
            Side::Red
        };
        add_event(
            &mut state,
            GameLogEvent::CardPlayed {
                side,
                card_id: CardId::ALL[index],
            },
        );
        same(&format!("events after {index}"), &state.events, expected);
    }
    assert_eq!(state.events.len(), 5);
}

#[test]
fn history_steps_back_through_the_last_thirty_seconds() {
    let reference = reference();
    let trace = &reference["history"];

    let mut state = create_game(Some(9));
    for index in 0..8 {
        let side = if index % 2 == 0 {
            Side::Blue
        } else {
            Side::Red
        };
        add_event(
            &mut state,
            GameLogEvent::CardPlayed {
                side,
                card_id: CardId::ALL[index],
            },
        );
    }
    let mut history = create_game_history(&state);
    assert!(!history.can_step_back());
    for _ in 0..950 {
        step_game(&mut state, SIMULATION_STEP, None, false);
        history.record(&state);
    }

    let mut steps = 0;
    let mut last = None;
    while history.can_step_back() {
        last = history.step_back();
        steps += 1;
    }
    assert_eq!(f64::from(steps), number(&trace[0]["stepsBack"]));
    assert_eq!(
        last.expect("a snapshot").time.to_bits(),
        from_bits(&trace[0]["oldestTime"]).to_bits()
    );
    assert!(history.step_back().is_none());

    history.reset(&state);
    assert_eq!(
        history.can_step_back(),
        trace[1]["canStepBackAfterReset"].as_bool().expect("bool")
    );
    history.record(&state);
    assert_eq!(history.step_back().as_ref(), Some(&state));
}

#[test]
fn the_playback_session_follows_the_original_contract() {
    let reference = reference();
    let steps = reference["playbackSession"].as_array().expect("array");
    let replay = golden("replays.json")[0]["replay"].clone();
    let by_name = |name: &str| {
        steps
            .iter()
            .find(|step| step["step"] == name)
            .unwrap_or_else(|| panic!("no step {name}"))
    };

    fn check(session: &ReplayPlaybackSession, expected: &Value) {
        let name = &expected["step"];
        assert_eq!(
            session.is_active(),
            expected["isActive"].as_bool().expect("bool"),
            "{name}: isActive"
        );
        assert_eq!(
            f64::from(session.tick()),
            expected["tick"].as_f64().expect("number"),
            "{name}: tick"
        );
        assert_eq!(
            f64::from(session.duration_ticks()),
            expected["durationTicks"].as_f64().expect("number"),
            "{name}: durationTicks"
        );
        assert_eq!(
            session.is_finished(),
            expected["isFinished"].as_bool().expect("bool"),
            "{name}: isFinished"
        );
    }

    let mut session = ReplayPlaybackSession::new();
    let mut live = create_game(Some(3));
    step_game(&mut live, SIMULATION_STEP, None, false);

    let fresh = by_name("fresh");
    check(&session, fresh);
    assert_eq!(session.step().is_none(), fresh["stepResult"].is_null());
    assert_eq!(session.seek(5.0).is_none(), fresh["seekResult"].is_null());
    assert_eq!(session.exit().is_none(), fresh["exitResult"].is_null());

    let invalid = by_name("start-invalid");
    assert_eq!(
        session
            .start(live.clone(), &json!({ "nope": true }))
            .is_some(),
        invalid["started"].as_bool().expect("bool")
    );
    check(&session, invalid);

    let start = by_name("start");
    let first = session.start(live.clone(), &replay).map(|state| state.time);
    assert_eq!(first.is_some(), start["started"].as_bool().expect("bool"));
    assert_eq!(first, start["time"].as_f64());
    check(&session, start);

    let again = by_name("start-again");
    assert_eq!(
        session.start(live.clone(), &replay).is_some(),
        again["started"].as_bool().expect("bool")
    );
    check(&session, again);

    session.step();
    session.step();
    session.step();
    check(&session, by_name("after-3-steps"));

    let seek = by_name("seek-120");
    let mut digest = Digest::new();
    digest_state(
        &mut digest,
        session.seek(120.0).expect("a replay is playing"),
    );
    assert_eq!(digest.hex(), seek["digest"].as_str().expect("digest"));
    check(&session, seek);

    session.seek(number(&replay["durationTicks"]));
    check(&session, by_name("seek-end"));

    let exit = by_name("exit");
    let restored = session.exit().expect("the live state comes back");
    assert_eq!(restored, live, "exit returns the live match untouched");
    assert_eq!(restored.time, number(&exit["restoredTime"]));
    check(&session, exit);

    let exit_again = by_name("exit-again");
    assert_eq!(session.exit().is_none(), exit_again["result"].is_null());
    check(&session, exit_again);
}
