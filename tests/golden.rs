//! Parity with the original TypeScript game.
//!
//! `tests/golden/*.json` is produced by `tools/golden/generate.mjs`, which runs
//! the *original* TypeScript core (compiled, on Node) through a set of matches
//! and records what happened. These tests run the same matches through the Rust
//! core and require identical results: every number in the game state must
//! match bit for bit on every tick.
//!
//! The one exception is `transform.facing`: it comes from `atan2`, which is not
//! correctly rounded and differs in the last bit between JavaScript engines and
//! C libraries. Nothing in the simulation reads it (renderers do), so it is left
//! out of the per-tick digest and compared with a tolerance in the full-state
//! checkpoints instead.

mod common;

use std::collections::BTreeMap;

use clone_royale::game::cards::{card_by_id, deal_opening_hand};
use clone_royale::game::deployment::play_card;
use clone_royale::game::math::to_uint32;
use clone_royale::game::placement::can_place_card;
use clone_royale::game::replay::{
    is_battle_replay, parse_battle_replay, BattleReplay, ReplayMode, ReplayPlayer, ReplayRecorder,
};
use clone_royale::game::simulation::{create_game, step_game, SIMULATION_STEP};
use clone_royale::game::state::lane_for_point;
use clone_royale::game::targets::Point;
use clone_royale::game::types::{
    CardDefinitionBase, CardId, GameState, Lane, MatchPhase, Side, Winner,
};
use serde::Deserialize;
use serde_json::Value;

use common::{compare_json, digest_queries, digest_state, golden, Digest};

#[derive(Deserialize)]
struct PointJson {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Action {
    tick: u32,
    side: Side,
    card_id: CardId,
    lane: Lane,
    #[serde(default)]
    target_x: Option<f64>,
    #[serde(default)]
    target_y: Option<f64>,
    #[serde(default)]
    placement: Option<PointJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScenarioResult {
    ticks: u32,
    digests: Vec<String>,
    final_digest: String,
    winner: Option<Winner>,
    phase: MatchPhase,
    event_counts: BTreeMap<String, u64>,
    checkpoints: BTreeMap<String, Value>,
    final_state: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scenario {
    name: String,
    seed: f64,
    bot_side: Option<Side>,
    disable_bots: bool,
    #[serde(default)]
    blue_deck: Option<Vec<CardId>>,
    #[serde(default)]
    red_deck: Option<Vec<CardId>>,
    max_ticks: u32,
    digest_every: u32,
    query_every: u32,
    #[serde(default)]
    actions: Vec<Action>,
    result: ScenarioResult,
}

fn set_deck(state: &mut GameState, side: Side, deck: &[CardId]) {
    let opening = deal_opening_hand(deck);
    state.sides[side].hand = opening.hand;
    state.sides[side].draw_pile = opening.draw_pile;
}

fn state_json(state: &GameState) -> Value {
    serde_json::to_value(state).expect("the game state serializes")
}

/// Runs one scenario exactly like `runScenario` in the generator.
fn run_scenario(scenario: &Scenario) -> Result<(), String> {
    let name = &scenario.name;
    let expected = &scenario.result;
    let mut state = create_game(Some(to_uint32(scenario.seed)));
    if let Some(deck) = &scenario.blue_deck {
        set_deck(&mut state, Side::Blue, deck);
    }
    if let Some(deck) = &scenario.red_deck {
        set_deck(&mut state, Side::Red, deck);
    }

    let mut digest = Digest::new();
    let mut digests: Vec<String> = Vec::new();
    let mut event_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut action_index = 0;
    let mut tick: u32 = 0;

    let check_checkpoint = |tick: u32, state: &GameState| -> Result<(), String> {
        match expected.checkpoints.get(&tick.to_string()) {
            Some(golden_state) => {
                compare_json(&format!("{name}@{tick}"), &state_json(state), golden_state)
            }
            None => Ok(()),
        }
    };

    digest_state(&mut digest, &state);
    digest_queries(&mut digest, &state);
    check_checkpoint(0, &state)?;

    while tick < scenario.max_ticks && !state.game_over {
        while action_index < scenario.actions.len() && scenario.actions[action_index].tick <= tick {
            let action = &scenario.actions[action_index];
            action_index += 1;
            let played = play_card(
                &mut state,
                action.side,
                action.card_id,
                action.lane,
                action.target_x,
                action.target_y,
                action.placement.as_ref().map(|point| Point {
                    x: point.x,
                    y: point.y,
                }),
            );
            digest.bool(played);
        }
        step_game(
            &mut state,
            SIMULATION_STEP,
            scenario.bot_side,
            scenario.disable_bots,
        );
        tick += 1;

        digest_state(&mut digest, &state);
        if tick % scenario.query_every == 0 {
            digest_queries(&mut digest, &state);
        }
        for event in &state.simulation_events {
            let value = serde_json::to_value(event).expect("events serialize");
            let kind = value["type"]
                .as_str()
                .expect("events carry a type tag")
                .to_string();
            *event_counts.entry(kind).or_default() += 1;
        }
        if tick % scenario.digest_every == 0 {
            let index = digests.len();
            let hex = digest.hex();
            if expected.digests.get(index) != Some(&hex) {
                return Err(format!(
                    "{name}: state diverged from the original between tick {} and tick {tick} \
                     (digest {hex}, expected {:?})",
                    tick - scenario.digest_every,
                    expected.digests.get(index)
                ));
            }
            digests.push(hex);
        }
        check_checkpoint(tick, &state)?;
    }

    if tick != expected.ticks {
        return Err(format!(
            "{name}: ran {tick} ticks, the original ran {}",
            expected.ticks
        ));
    }
    if digests.len() != expected.digests.len() {
        return Err(format!(
            "{name}: {} digests, expected {}",
            digests.len(),
            expected.digests.len()
        ));
    }
    if digest.hex() != expected.final_digest {
        return Err(format!(
            "{name}: final digest {} != {}",
            digest.hex(),
            expected.final_digest
        ));
    }
    if state.winner != expected.winner || state.phase != expected.phase {
        return Err(format!(
            "{name}: ended {:?}/{:?}, the original ended {:?}/{:?}",
            state.phase, state.winner, expected.phase, expected.winner
        ));
    }
    if event_counts != expected.event_counts {
        return Err(format!(
            "{name}: event counts {event_counts:?} != {:?}",
            expected.event_counts
        ));
    }
    if let Some(final_state) = &expected.final_state {
        compare_json(&format!("{name}@final"), &state_json(&state), final_state)?;
    }
    Ok(())
}

#[test]
fn matches_play_out_exactly_like_the_original() {
    let scenarios: Vec<Scenario> =
        serde_json::from_value(golden("scenarios.json")).expect("scenarios.json parses");
    assert!(
        scenarios.len() >= 30,
        "expected the full scenario set, found {}",
        scenarios.len()
    );

    // Scenarios are independent: spread them over the available cores.
    let workers = std::thread::available_parallelism()
        .map_or(2, usize::from)
        .min(scenarios.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failures = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some(scenario) = scenarios.get(index) else {
                    break;
                };
                if let Err(message) = run_scenario(scenario) {
                    failures.lock().expect("no poisoned lock").push(message);
                }
            });
        }
    });

    let failures = failures.into_inner().expect("no poisoned lock");
    let total_ticks: u32 = scenarios.iter().map(|scenario| scenario.result.ticks).sum();
    assert!(
        failures.is_empty(),
        "{} of {} scenarios diverged from the original:\n{}",
        failures.len(),
        scenarios.len(),
        failures.join("\n")
    );
    println!(
        "{} scenarios, {total_ticks} simulation ticks, all identical to the original",
        scenarios.len()
    );
}

#[test]
fn the_scenario_set_covers_every_card_event_and_match_ending() {
    let scenarios: Vec<Scenario> =
        serde_json::from_value(golden("scenarios.json")).expect("scenarios.json parses");

    let mut events: BTreeMap<&str, u64> = BTreeMap::new();
    for scenario in &scenarios {
        for (kind, count) in &scenario.result.event_counts {
            *events.entry(kind.as_str()).or_default() += count;
        }
    }
    for kind in [
        "unit-deployed",
        "unit-attacked",
        "unit-attack-impact",
        "unit-died",
        "unit-stepped",
        "spell-cast",
        "spell-resolved",
        "spell-exploded",
        "projectile-volley-landed",
        "projectile-hit",
        "tower-attacked",
        "tower-activated",
        "tower-destroyed",
        "match-phase-changed",
        "match-ended",
        "countdown-started",
        "elixir-boost-started",
    ] {
        assert!(
            events.get(kind).copied().unwrap_or(0) > 0,
            "no scenario emits `{kind}`"
        );
    }

    // Every card is successfully played somewhere: replay the scripted
    // scenarios and note which deployments the core accepts.
    let mut played: BTreeMap<CardId, u32> = BTreeMap::new();
    for scenario in scenarios
        .iter()
        .filter(|scenario| !scenario.actions.is_empty())
    {
        let mut state = create_game(Some(to_uint32(scenario.seed)));
        if let Some(deck) = &scenario.blue_deck {
            set_deck(&mut state, Side::Blue, deck);
        }
        if let Some(deck) = &scenario.red_deck {
            set_deck(&mut state, Side::Red, deck);
        }
        let mut action_index = 0;
        let mut tick = 0;
        while tick < scenario.max_ticks && !state.game_over {
            while action_index < scenario.actions.len()
                && scenario.actions[action_index].tick <= tick
            {
                let action = &scenario.actions[action_index];
                action_index += 1;
                let elixir_before = state.sides[action.side].elixir;
                let accepted = play_card(
                    &mut state,
                    action.side,
                    action.card_id,
                    action.lane,
                    action.target_x,
                    action.target_y,
                    action.placement.as_ref().map(|point| Point {
                        x: point.x,
                        y: point.y,
                    }),
                );
                if accepted {
                    *played.entry(action.card_id).or_default() += 1;
                    let cost = f64::from(card_by_id(action.card_id).cost());
                    assert_eq!(state.sides[action.side].elixir, elixir_before - cost);
                }
            }
            step_game(
                &mut state,
                SIMULATION_STEP,
                scenario.bot_side,
                scenario.disable_bots,
            );
            tick += 1;
        }
    }
    for card_id in CardId::ALL {
        assert!(
            played.get(&card_id).copied().unwrap_or(0) > 0,
            "no scripted scenario plays {card_id}"
        );
    }

    let endings: Vec<(MatchPhase, Option<Winner>, u32)> = scenarios
        .iter()
        .map(|scenario| {
            (
                scenario.result.phase,
                scenario.result.winner,
                scenario.result.ticks,
            )
        })
        .collect();
    assert!(endings
        .iter()
        .all(|(phase, _, _)| *phase == MatchPhase::Finished));
    assert!(endings
        .iter()
        .any(|(_, winner, _)| *winner == Some(Winner::Blue)));
    assert!(endings
        .iter()
        .any(|(_, winner, _)| *winner == Some(Winner::Red)));
    assert!(
        endings
            .iter()
            .any(|(_, winner, _)| *winner == Some(Winner::Draw)),
        "no tiebreaker draw"
    );
    assert!(
        endings.iter().any(|(_, _, ticks)| *ticks < 5400),
        "no match ends by King Tower in regulation"
    );
    assert!(
        endings.iter().any(|(_, _, ticks)| *ticks == 5401),
        "no match ends on crowns at the buzzer"
    );
    assert!(
        endings.iter().any(|(_, _, ticks)| *ticks > 9000),
        "no match reaches the tiebreaker"
    );
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Seek {
    target: f64,
    tick: u32,
    is_finished: bool,
    digest: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Playback {
    ticks: u32,
    is_finished: bool,
    digests: Vec<String>,
    running_digest: String,
    final_state_digest: String,
    winner: Option<Winner>,
    seeks: Vec<Seek>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReplayCase {
    name: String,
    replay: Value,
    #[serde(default)]
    live_final_digest: Option<String>,
    /// Only meaningful when `live_final_digest` is present.
    #[serde(default)]
    live_winner: Option<Winner>,
    playback: Playback,
}

fn state_digest(state: &GameState) -> String {
    let mut digest = Digest::new();
    digest_state(&mut digest, state);
    digest.hex()
}

fn replay_cases() -> Vec<ReplayCase> {
    serde_json::from_value(golden("replays.json")).expect("replays.json parses")
}

#[test]
fn replays_recorded_by_the_original_play_back_identically() {
    let cases = replay_cases();
    assert!(cases.len() >= 12);

    for case in &cases {
        let name = &case.name;
        assert!(
            is_battle_replay(&case.replay),
            "{name}: rejected by is_battle_replay"
        );
        let replay =
            parse_battle_replay(&case.replay).unwrap_or_else(|| panic!("{name}: does not parse"));

        let mut player = ReplayPlayer::new(replay.clone());
        let mut digest = Digest::new();
        let mut digests = Vec::new();
        digest_state(&mut digest, player.state());
        while !player.is_finished() {
            player.step();
            digest_state(&mut digest, player.state());
            if player.tick() % 30 == 0 {
                digests.push(digest.hex());
            }
        }
        let first_difference = digests
            .iter()
            .zip(&case.playback.digests)
            .position(|(ours, theirs)| ours != theirs);
        assert_eq!(
            first_difference,
            None,
            "{name}: playback diverged around tick {:?}",
            first_difference.map(|index| (index + 1) * 30)
        );
        assert_eq!(
            digests.len(),
            case.playback.digests.len(),
            "{name}: playback length"
        );
        assert_eq!(player.tick(), case.playback.ticks, "{name}: final tick");
        assert_eq!(
            player.is_finished(),
            case.playback.is_finished,
            "{name}: is_finished"
        );
        assert_eq!(
            player.duration_ticks(),
            replay.duration_ticks,
            "{name}: duration_ticks"
        );
        assert_eq!(
            digest.hex(),
            case.playback.running_digest,
            "{name}: running digest"
        );
        assert_eq!(
            state_digest(player.state()),
            case.playback.final_state_digest,
            "{name}: final state"
        );
        assert_eq!(
            player.state().winner,
            case.playback.winner,
            "{name}: winner"
        );
        if let Some(live) = &case.live_final_digest {
            assert_eq!(
                &state_digest(player.state()),
                live,
                "{name}: playback ends where the live match ended"
            );
        }

        // Stepping a finished replay changes nothing.
        let before = player.state().clone();
        player.step();
        assert_eq!(player.state(), &before, "{name}: stepping past the end");

        for seek in &case.playback.seeks {
            let mut seeker = ReplayPlayer::new(replay.clone());
            seeker.step();
            seeker.step();
            let digest = state_digest(seeker.seek(seek.target));
            assert_eq!(
                seeker.tick(),
                seek.tick,
                "{name}: seek({}) tick",
                seek.target
            );
            assert_eq!(
                seeker.is_finished(),
                seek.is_finished,
                "{name}: seek({}) is_finished",
                seek.target
            );
            assert_eq!(digest, seek.digest, "{name}: seek({}) state", seek.target);
            assert!(
                seeker.state().simulation_events.is_empty(),
                "{name}: seek clears the step's events"
            );
        }
    }
}

/// Re-records each original replay by driving a live Rust match with its
/// deployments the way the client does, and checks the recorder writes the same file.
#[test]
fn the_recorder_writes_the_same_replay_files_as_the_original() {
    for case in replay_cases()
        .iter()
        .filter(|case| case.live_final_digest.is_some())
    {
        let name = &case.name;
        let original: BattleReplay =
            parse_battle_replay(&case.replay).unwrap_or_else(|| panic!("{name}: does not parse"));
        let mode = original.mode.unwrap_or(ReplayMode::Solo);
        let online = mode == ReplayMode::Online;
        let seed = to_uint32(original.seed);

        let mut state = create_game(Some(seed));
        set_deck(&mut state, Side::Blue, &original.deck);
        let mut recorder =
            ReplayRecorder::new(seed, &original.deck, Some(original.id.clone()), Some(mode));

        let mut action_index = 0;
        let mut tick = 0;
        while tick < original.duration_ticks && !state.game_over {
            while action_index < original.actions.len()
                && original.actions[action_index].tick <= tick
            {
                let action = original.actions[action_index];
                action_index += 1;
                assert!(
                    can_place_card(&state, action.side, action.card_id, action.x, action.y),
                    "{name}: tick {tick}"
                );
                let point = Point {
                    x: action.x,
                    y: action.y,
                };
                assert!(play_card(
                    &mut state,
                    action.side,
                    action.card_id,
                    lane_for_point(action.x),
                    Some(action.x),
                    Some(action.y),
                    Some(point)
                ));
                recorder.record(&state, action.side, action.card_id, action.x, action.y);
            }
            step_game(
                &mut state,
                SIMULATION_STEP,
                if online { None } else { Some(Side::Red) },
                online,
            );
            tick += 1;
        }

        let mut recorded = recorder.finish(&state);
        assert!(
            recorded.created_at > 1.6e12,
            "{name}: created_at is a millisecond timestamp"
        );
        recorded.created_at = original.created_at;
        assert_eq!(
            recorded, original,
            "{name}: the Rust recorder produced a different replay"
        );
        assert_eq!(state.winner, case.live_winner, "{name}: live winner");
        assert_eq!(
            Some(state_digest(&state)),
            case.live_final_digest,
            "{name}: live final state"
        );

        // And the file it writes has the original's JSON shape.
        let json = serde_json::to_value(&recorded).expect("replays serialize");
        compare_json(name, &json, &case.replay).unwrap_or_else(|message| panic!("{message}"));
        assert!(
            is_battle_replay(&json),
            "{name}: the written file validates"
        );
    }
}

#[test]
fn replay_validation_agrees_with_the_original_type_guard() {
    #[derive(Deserialize)]
    struct Case {
        value: Value,
        expected: Value,
    }
    let cases: Vec<Case> = serde_json::from_value(golden("replay-validation.json"))
        .expect("replay-validation.json parses");
    assert!(cases.len() >= 60);

    let mut accepted = 0;
    for (index, case) in cases.iter().enumerate() {
        // Where the original guard throws on malformed input, rejecting is the equivalent.
        let expected = case.expected.as_bool().unwrap_or(false);
        assert_eq!(
            is_battle_replay(&case.value),
            expected,
            "case {index}: {}",
            serde_json::to_string(&case.value)
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect::<String>()
        );
        if expected {
            accepted += 1;
            // Everything the guard accepts must also load.
            assert!(
                parse_battle_replay(&case.value).is_some(),
                "case {index}: accepted but does not parse"
            );
        } else {
            assert!(
                parse_battle_replay(&case.value).is_none(),
                "case {index}: rejected but parses"
            );
        }
    }
    assert!(accepted >= 15 && accepted < cases.len());
}
