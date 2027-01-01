//! Everything outside the simulation core, compared with the original.
//!
//! `tools/golden/frontend.mjs` runs the original TypeScript modules in Node with
//! stand-ins for the browser (audio elements, clocks, `Math.random`) and
//! records what they ask of it. The same steps are driven through the Rust
//! modules here, and the same requests are required.

mod common;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use clone_royale::app::battle_controller::BattleController;
use clone_royale::audio::audio_event::AudioEvent;
use clone_royale::audio::battle_music::create_battle_music;
use clone_royale::audio::game_audio::audio_events_for_game_event;
use clone_royale::audio::menu_audio::create_menu_audio;
use clone_royale::audio::sound_effects::{SoundEffects, SOUND_TABLE};
use clone_royale::battle::battle_event_feed::format_battle_event;
use clone_royale::battle::battle_hud::create_battle_hud;
use clone_royale::battle::battle_loop::start_battle_loop;
use clone_royale::battle::battle_simulation::BattleSimulationClock;
use clone_royale::battle::render::arena_renderer::{ArenaRenderer, RenderRequest};
use clone_royale::battle::render::battle_overlay::BattleOverlay;
use clone_royale::battle::render3d::battle_scene::{
    camera_position, screen_to_world, ViewRect, CAMERA_FAR, CAMERA_FOV_DEGREES, CAMERA_NEAR,
};
use clone_royale::battle::render3d::projectile_presentation::{
    projectile_visual_style, spell_preview_color,
};
use clone_royale::battle::render3d::render_identity::{
    effect_render_identity, projectile_source_identity, unit_render_identity,
};
use clone_royale::battle::render3d::unit_animation_state::{UnitAnimationState, UnitPosition};
use clone_royale::battle::simulation_runtime::SimulationRuntime;
use clone_royale::game::deployment::play_card;
use clone_royale::game::math::{number_to_string, to_fixed};
use clone_royale::game::simulation::create_game;
use clone_royale::game::state::{lane_for_point, SIMULATION_STEP};
use clone_royale::game::targets::Point;
use clone_royale::game::types::{
    CardId, Effect, GameEvent, GameLogEvent, MatchPhase, ProjectileSource, Side, UnitKind, UnitType,
};
use clone_royale::platform::audio::{AudioCommand, AudioHost, AudioId};
use clone_royale::platform::clock::ManualClock;
use clone_royale::platform::random::{Random, SystemRandom};
use clone_royale::platform::storage::MemoryStorage;
use clone_royale::replays::replay_storage::read_saved_battle_replays;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use common::{from_bits, golden, Digest};

fn frontend() -> Value {
    golden("frontend.json")
}

fn parse<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone())
        .unwrap_or_else(|error| panic!("cannot read {value}: {error}"))
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("expected a number, found {value}"))
}

/// The requests in the notation of the recording: `["volume", 3, 0.5]`.
fn audio_log(host: &mut AudioHost) -> Value {
    Value::Array(
        host.take_commands()
            .into_iter()
            .map(|command| match command {
                AudioCommand::New { id, src } => json!(["new", id.0, src]),
                AudioCommand::Clone { id, from } => json!(["clone", id.0, from.0]),
                AudioCommand::Src { id, value } => json!(["src", id.0, value]),
                AudioCommand::Volume { id, value } => json!(["volume", id.0, value]),
                AudioCommand::PlaybackRate { id, value } => json!(["playbackRate", id.0, value]),
                AudioCommand::CurrentTime { id, value } => json!(["currentTime", id.0, value]),
                AudioCommand::Loop { id, value } => json!(["loop", id.0, value]),
                AudioCommand::Play { id } => json!(["play", id.0]),
                AudioCommand::Pause { id } => json!(["pause", id.0]),
                AudioCommand::Load { id } => json!(["load", id.0]),
            })
            .collect(),
    )
}

/// Integers and floats that are the same number are the same request (`1` and `1.0`).
fn same_requests(ours: &Value, theirs: &Value) -> bool {
    match (ours, theirs) {
        (Value::Number(a), Value::Number(b)) => {
            a.as_f64().map(f64::to_bits) == b.as_f64().map(f64::to_bits)
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_requests(a, b))
        }
        _ => ours == theirs,
    }
}

#[track_caller]
fn assert_requests(step: usize, description: &Value, ours: &Value, theirs: &Value) {
    assert!(
        same_requests(ours, theirs),
        "step {step} ({description}):\n  rust:     {ours}\n  original: {theirs}"
    );
}

#[test]
fn every_sound_has_the_original_files_and_volume() {
    let table = frontend()["soundTable"]
        .as_array()
        .expect("soundTable")
        .clone();
    assert_eq!(table.len(), SOUND_TABLE.len());
    assert_eq!(table.len(), AudioEvent::ALL.len());
    for (row, (event, sources, volume)) in table.iter().zip(SOUND_TABLE) {
        assert_eq!(row["event"], event.as_str(), "table order");
        assert_eq!(
            parse::<Vec<String>>(&row["sources"]),
            sources.to_vec(),
            "{}",
            event.as_str()
        );
        assert_eq!(number(&row["volume"]), volume, "{}", event.as_str());
        assert_eq!(AudioEvent::parse(event.as_str()), Some(event));
        assert_eq!(
            serde_json::to_value(event).expect("serializes"),
            row["event"]
        );
    }
}

#[test]
fn game_events_call_for_the_same_sounds() {
    let cases = frontend()["gameAudio"]
        .as_array()
        .expect("gameAudio")
        .clone();
    assert!(cases.len() > 60, "only {} cases", cases.len());
    let mut event_kinds = std::collections::BTreeSet::new();
    for case in &cases {
        let event: GameEvent = parse(&case["event"]);
        event_kinds.insert(case["event"]["type"].as_str().expect("type").to_string());
        let cues: Vec<&str> = audio_events_for_game_event(&event)
            .into_iter()
            .map(AudioEvent::as_str)
            .collect();
        assert_eq!(json!(cues), case["cues"], "{}", case["event"]);
    }
    assert_eq!(
        event_kinds.len(),
        17,
        "every kind of game event is covered: {event_kinds:?}"
    );
}

#[test]
fn the_battle_feed_reads_the_same() {
    let cases = frontend()["battleFeed"]
        .as_array()
        .expect("battleFeed")
        .clone();
    assert!(cases.len() > 40);
    for case in &cases {
        let event: GameLogEvent = parse(&case["event"]);
        assert_eq!(
            format_battle_event(&event),
            case["text"].as_str().expect("text"),
            "{}",
            case["event"]
        );
    }
}

#[test]
fn projectiles_and_spell_previews_look_the_same() {
    let golden = frontend();
    for case in golden["projectileStyles"]
        .as_array()
        .expect("projectileStyles")
    {
        let source: ProjectileSource = parse(&case["source"]);
        assert_eq!(
            projectile_visual_style(&source).as_str(),
            case["style"].as_str().expect("style"),
            "{}",
            case["source"]
        );
    }
    for case in golden["spellPreviewColors"]
        .as_array()
        .expect("spellPreviewColors")
    {
        let card_id: CardId = parse(&case["cardId"]);
        assert_eq!(
            spell_preview_color(card_id),
            case["color"].as_str().expect("color")
        );
    }
}

#[test]
fn render_identities_are_the_same() {
    let golden = frontend();
    let identities = &golden["renderIdentity"];

    // Real units of every type on both sides.
    let mut units = HashMap::new();
    for side in Side::ALL {
        let mut state = create_game(Some(1));
        for card_id in CardId::ALL {
            state.sides[side].elixir = 10.0;
            state.sides[side].hand[0] = card_id;
            let (x, y) = (105.0, if side == Side::Blue { 735.0 } else { 225.0 });
            play_card(
                &mut state,
                side,
                card_id,
                lane_for_point(x),
                Some(x),
                Some(y),
                Some(Point { x, y }),
            );
        }
        for unit in &state.units {
            units.insert((unit.kind, unit.r#type, unit.side), *unit);
        }
    }
    let cases = identities["units"].as_array().expect("units");
    assert_eq!(cases.len(), 16);
    for case in cases {
        let key: (UnitKind, UnitType, Side) = (
            parse(&case["unit"]["kind"]),
            parse(&case["unit"]["type"]),
            parse(&case["unit"]["side"]),
        );
        let unit = units
            .get(&key)
            .unwrap_or_else(|| panic!("no unit {key:?} was deployed"));
        assert_eq!(
            unit_render_identity(unit),
            case["identity"].as_str().expect("identity")
        );
    }

    for case in identities["projectiles"].as_array().expect("projectiles") {
        let source: ProjectileSource = parse(&case["source"]);
        assert_eq!(
            projectile_source_identity(&source, parse(&case["side"])),
            case["identity"].as_str().expect("identity")
        );
    }

    for case in identities["effects"].as_array().expect("effects") {
        let mut effect = case["effect"].clone();
        for (key, value) in [
            ("id", json!(1)),
            ("x", json!(0)),
            ("y", json!(0)),
            ("age", json!(0)),
            ("lifetime", json!(1)),
        ] {
            effect[key] = value;
        }
        let effect: Effect = parse(&effect);
        assert_eq!(
            effect_render_identity(&effect),
            case["identity"].as_str().expect("identity"),
            "{}",
            case["effect"]
        );
    }
}

#[test]
fn unit_animation_state_follows_the_original() {
    let golden = frontend();
    let trace = &golden["unitAnimation"];
    let mut animation = UnitAnimationState::new();
    let mut positions: HashMap<u32, (f64, f64)> = HashMap::new();
    let mut probes = 0;

    for (index, step) in trace["steps"].as_array().expect("steps").iter().enumerate() {
        match step["op"].as_str().expect("op") {
            "consume" => animation.consume(
                &parse::<Vec<GameEvent>>(&step["events"]),
                number(&step["time"]),
            ),
            "sync" => {
                let units: Vec<UnitPosition> = step["units"]
                    .as_array()
                    .expect("units")
                    .iter()
                    .map(|unit| UnitPosition {
                        id: parse(&unit["id"]),
                        x: number(&unit["transform"]["x"]),
                        y: number(&unit["transform"]["y"]),
                    })
                    .collect();
                positions = units
                    .iter()
                    .map(|unit| (unit.id, (unit.x, unit.y)))
                    .collect();
                animation.sync(&units, number(&step["time"]));
            }
            "reset" => animation.reset(),
            "probe" => {
                let time = number(&step["time"]);
                for (offset, expected) in
                    step["probe"].as_array().expect("probe").iter().enumerate()
                {
                    let id = u32::try_from(offset).expect("small") + 1;
                    assert_eq!(
                        animation.attack_remaining(id, time).to_bits(),
                        number(&expected[0]).to_bits(),
                        "step {index}, unit {id}: attack time left"
                    );
                    assert_eq!(
                        animation.is_moving(id, time),
                        expected[1].as_bool().expect("flag"),
                        "step {index}, unit {id}: moving"
                    );
                }
                probes += 1;
            }
            other => panic!("unknown step {other}"),
        }
    }
    assert!(probes > 150 && !positions.is_empty());

    for case in trace["offsets"].as_array().expect("offsets") {
        let id: u32 = parse(&case["id"]);
        assert_eq!(
            animation.animation_offset(id).to_bits(),
            number(&case["offset"]).to_bits(),
            "offset of unit {id}"
        );
    }

    // The original's own first unit test expects exactly 0.32 here and fails; the
    // sum is not exactly representable. The port keeps the original's arithmetic.
    let mut fresh = UnitAnimationState::new();
    fresh.consume(
        &[GameEvent::UnitAttacked {
            unit_id: 12,
            unit_type: UnitType::Knight,
            side: Side::Blue,
        }],
        4.0,
    );
    assert_eq!(fresh.attack_remaining(12, 4.0), 4.0 + 0.32 - 4.0);
}

#[test]
fn the_simulation_clock_runs_the_same_number_of_steps() {
    let golden = frontend();
    let mut clock = BattleSimulationClock::new();
    for (index, step) in golden["simulationClock"]
        .as_array()
        .expect("simulationClock")
        .iter()
        .enumerate()
    {
        match step["op"].as_str().expect("op") {
            "setSpeed" => clock.set_speed(number(&step["speed"])),
            "reset" => clock.reset(),
            "advance" => {
                let mut remaining = step["completeAfter"].as_i64().expect("completeAfter");
                let mut ran = 0;
                clock.advance(
                    number(&step["elapsed"]),
                    step["shouldAdvance"].as_bool().expect("flag"),
                    || {
                        ran += 1;
                        remaining -= 1;
                        remaining <= 0
                    },
                );
                assert_eq!(
                    ran,
                    step["ran"].as_i64().expect("ran"),
                    "step {index}: {step}"
                );
            }
            other => panic!("unknown step {other}"),
        }
    }
}

#[test]
fn the_unattended_runtime_plays_the_same_battles() {
    let golden = frontend();
    for case in golden["simulationRuntime"]
        .as_array()
        .expect("simulationRuntime")
    {
        let seed: Option<u32> = parse(&case["seed"]);
        let mut runtime = SimulationRuntime::new(seed);
        let steps = runtime.run_to_completion(None, None);
        assert_eq!(steps, parse::<u32>(&case["steps"]), "seed {seed:?}");
        assert_eq!(
            runtime.state().time.to_bits(),
            number(&case["time"]).to_bits()
        );
        assert_eq!(
            serde_json::to_value(runtime.state().winner).expect("serializes"),
            case["winner"]
        );
        assert_eq!(runtime.state().next_id, parse::<u32>(&case["nextId"]));

        let mut capped = SimulationRuntime::new(Some(seed.unwrap_or(20_261_116)));
        assert_eq!(
            capped.run_to_completion(Some(Side::Red), Some(500)),
            parse::<u32>(&case["cappedSteps"])
        );
        capped.reset(5);
        capped.step(SIMULATION_STEP, None);
        assert_eq!(
            capped.state().time.to_bits(),
            number(&case["cappedTimeAfterReset"]).to_bits()
        );
    }
}

#[test]
fn the_frame_loop_measures_time_the_same_way() {
    let golden = frontend();
    let mut battle_loop = start_battle_loop();
    for (index, step) in golden["battleLoop"]
        .as_array()
        .expect("battleLoop")
        .iter()
        .enumerate()
    {
        match step["op"].as_str().expect("op") {
            "setActive" => battle_loop.set_active(step["active"].as_bool().expect("flag")),
            "frame" => {
                assert_eq!(
                    battle_loop.is_active(),
                    step["scheduled"].as_bool().expect("flag"),
                    "step {index}"
                );
                let elapsed = battle_loop.frame(number(&step["timestamp"]));
                assert_eq!(
                    elapsed.map(f64::to_bits),
                    step["elapsed"].as_f64().map(f64::to_bits),
                    "step {index}: {step}"
                );
            }
            other => panic!("unknown step {other}"),
        }
    }
}

/// `Math.random()` replayed from the recording; every recorded draw must be used.
struct RecordedRandom(Arc<Mutex<VecDeque<f64>>>);

impl Random for RecordedRandom {
    fn next(&mut self) -> f64 {
        self.0
            .lock()
            .expect("lock")
            .pop_front()
            .expect("the original drew fewer random numbers at this step")
    }
}

#[test]
fn sound_effects_make_the_same_requests() {
    let golden = frontend();
    let trace = &golden["soundEffects"];
    let draws = Arc::new(Mutex::new(VecDeque::new()));
    let clock = ManualClock::new(1000.0, 0.0);
    let mut sounds = SoundEffects::with_environment(
        Box::new(RecordedRandom(draws.clone())),
        Box::new(clock.clone()),
    );
    assert_requests(
        0,
        &json!("created"),
        &audio_log(sounds.host_mut()),
        &trace["created"],
    );

    let mut played = 0;
    for (index, step) in trace["steps"].as_array().expect("steps").iter().enumerate() {
        draws.lock().expect("lock").extend(
            step["random"]
                .as_array()
                .expect("random")
                .iter()
                .map(number),
        );
        match step["op"].as_str().expect("op") {
            "play" => {
                clock.set_date_now(number(&step["now"]));
                sounds.play(parse(&step["event"]));
                played += 1;
            }
            "unlock" => sounds.unlock(),
            "setVolume" => sounds.set_volume(number(&step["value"])),
            "setSpeed" => sounds.set_speed(number(&step["value"])),
            "setEnabled" => sounds.set_enabled(step["value"].as_bool().expect("flag")),
            "stopAll" => sounds.stop_all(),
            "ended" => sounds.voice_ended(AudioId(parse(&step["id"]))),
            other => panic!("unknown step {other}"),
        }
        let description = json!({ "op": step["op"], "event": step["event"], "now": step["now"] });
        assert_requests(
            index,
            &description,
            &audio_log(sounds.host_mut()),
            &step["audio"],
        );
        assert!(
            draws.lock().expect("lock").is_empty(),
            "step {index} ({description}): the original drew more random numbers"
        );
    }
    assert!(played > 350);
}

#[test]
fn battle_music_makes_the_same_requests() {
    let golden = frontend();
    let trace = &golden["battleMusic"];
    let mut music = create_battle_music();
    assert_requests(
        0,
        &json!("created"),
        &audio_log(music.host_mut()),
        &trace["created"],
    );

    for (index, step) in trace["steps"].as_array().expect("steps").iter().enumerate() {
        let phase = || parse::<MatchPhase>(&step["phase"]);
        match step["op"].as_str().expect("op") {
            "start" => music.start(number(&step["gameTime"]), phase()),
            "update" => music.update(number(&step["gameTime"]), phase()),
            "seek" => music.seek(number(&step["gameTime"]), phase()),
            "setPaused" => music.set_paused(step["value"].as_bool().expect("flag")),
            "setSpeed" => music.set_speed(number(&step["value"])),
            "setVolume" => music.set_volume(number(&step["value"])),
            "setEnabled" => music.set_enabled(step["value"].as_bool().expect("flag")),
            "stop" => music.stop(),
            "loadedmetadata" => music.loaded_metadata(number(&step["duration"])),
            other => panic!("unknown step {other}"),
        }
        let mut description = step.clone();
        description.as_object_mut().expect("object").remove("audio");
        assert_requests(
            index,
            &description,
            &audio_log(music.host_mut()),
            &step["audio"],
        );
    }
}

#[test]
fn menu_audio_makes_the_same_requests() {
    let golden = frontend();
    let trace = &golden["menuAudio"];
    let mut menu = create_menu_audio();
    assert_requests(
        0,
        &json!("created"),
        &audio_log(menu.host_mut()),
        &trace["created"],
    );

    for (index, step) in trace["steps"].as_array().expect("steps").iter().enumerate() {
        match step["op"].as_str().expect("op") {
            "unlock" => menu.unlock(),
            "playButton" => menu.play_button(),
            "playTransition" => menu.play_transition(),
            "playLaunch" => menu.play_launch(),
            "startMusic" => menu.start_music(),
            "stopMusic" => menu.stop_music(),
            "setVolumes" => menu.set_volumes(number(&step["soundEffects"]), number(&step["music"])),
            other => panic!("unknown step {other}"),
        }
        let mut description = step.clone();
        description.as_object_mut().expect("object").remove("audio");
        assert_requests(
            index,
            &description,
            &audio_log(menu.host_mut()),
            &step["audio"],
        );
    }
}

#[test]
fn numbers_are_written_the_way_javascript_writes_them() {
    let golden = frontend();
    let formatting = &golden["numberFormatting"];
    for case in formatting["string"].as_array().expect("string") {
        let value = from_bits(&case["bits"]);
        assert_eq!(
            number_to_string(value),
            case["text"].as_str().expect("text"),
            "String({value:e})"
        );
    }
    for (digits, key) in [(0, "fixed0"), (1, "fixed1"), (2, "fixed2")] {
        let cases = formatting[key].as_array().expect("cases");
        assert!(cases.len() >= 30);
        for case in cases {
            let value = from_bits(&case["bits"]);
            assert_eq!(
                to_fixed(value, digits),
                case["text"].as_str().expect("text"),
                "({value:?}).toFixed({digits})"
            );
        }
    }
}

// ---------------------------------------------------------------- the battle controller

/// The page readouts and controller state, keyed and written as in the recording.
fn controller_snapshot(
    controller: &BattleController,
    storage: &MemoryStorage,
) -> std::collections::BTreeMap<String, String> {
    let mut flat = std::collections::BTreeMap::new();
    let mut put = |key: &str, value: String| {
        flat.insert(key.to_string(), value);
    };
    let hud = controller.hud();
    put("hud.pause", hud.pause_button.clone());
    put(
        "hud.stepBackDisabled",
        hud.step_back_button_disabled.to_string(),
    );
    put("hud.match-status", hud.status_label.clone());
    put("hud.blue-units", hud.blue_units_label.clone());
    put("hud.red-units", hud.red_units_label.clone());
    put("hud.blue-towers", hud.blue_towers_label.clone());
    put("hud.red-towers", hud.red_towers_label.clone());
    put("hud.blue-played", hud.blue_played_label.clone());
    put("hud.red-played", hud.red_played_label.clone());
    put("hud.result-title", hud.result_title.clone());
    put("hud.result-summary", hud.result_summary.clone());
    put("hud.play-again", hud.play_again_button.clone());
    put("hud.replay-time", hud.replay_time.clone());
    put("hud.replay-play", hud.replay_play_button.clone());
    put(
        "hud.match-result.hidden",
        hud.match_result_hidden.to_string(),
    );
    put(
        "hud.leave-result.hidden",
        hud.leave_result_button_hidden.to_string(),
    );
    put(
        "hud.watch-replay.hidden",
        hud.watch_replay_button_hidden.to_string(),
    );
    put("hud.feed", hud.event_feed.join(" | "));
    put(
        "hud.timeline",
        format!("{}/{}", hud.replay_timeline_max, hud.replay_timeline_value),
    );
    for (key, label) in [
        ("hud.your-side-label", &hud.your_side_label),
        ("hud.opponent-side-label", &hud.opponent_side_label),
    ] {
        put(
            key,
            format!(
                "{}{}{}",
                label.text,
                if label.blue_text { " [blue]" } else { "" },
                if label.red_text { " [red]" } else { "" }
            ),
        );
    }

    let overlay = &hud.overlay;
    if !overlay.is_destroyed() {
        let populated = overlay.is_populated();
        put(
            "ov.clock",
            format!(
                "{} [{}]",
                overlay.clock,
                if populated {
                    overlay.clock_mode.as_str()
                } else {
                    ""
                }
            ),
        );
        put("ov.mode", overlay.mode.clone());
        put("ov.hint", overlay.hint.clone());
        put(
            "ov.elixir",
            format!("{} {}", overlay.elixir_fill_width, overlay.elixir_label),
        );
        put(
            "ov.next",
            overlay
                .next_card
                .as_ref()
                .map_or_else(String::new, |next| format!("{} {}", next.image, next.cost)),
        );
        let visible = if overlay.notice_serial == 0 {
            String::new()
        } else {
            overlay.notice_visible.to_string()
        };
        put(
            "ov.notice",
            format!(
                "{} / {} [{}]",
                overlay.notice_title, overlay.notice_subtitle, visible
            ),
        );
        if populated {
            for (index, card) in overlay.hand.iter().enumerate() {
                put(
                    &format!("ov.hand.{index}"),
                    [
                        index.to_string(),
                        card.selected.to_string(),
                        card.affordable.to_string(),
                        card.just_ready.to_string(),
                        card.charge_progress.map_or_else(String::new, |charge| {
                            format!("{}turn", number_to_string(charge))
                        }),
                        card.label.clone(),
                        card.image.map_or_else(String::new, |image| {
                            format!("{image} ({})", card.image_alt)
                        }),
                        card.cost.clone(),
                    ]
                    .join(" ; "),
                );
            }
        }
        put(
            "ov.handCount",
            if populated { "4" } else { "0" }.to_string(),
        );
    }

    let state = controller.state();
    let hand: Vec<&str> = state.sides[Side::Blue]
        .hand
        .iter()
        .map(|card| card.as_str())
        .collect();
    put(
        "state",
        [
            number_to_string(state.time),
            serde_json::to_value(state.phase)
                .expect("phase")
                .as_str()
                .expect("text")
                .to_string(),
            state.winner.map_or_else(
                || "none".to_string(),
                |winner| {
                    serde_json::to_value(winner)
                        .expect("winner")
                        .as_str()
                        .expect("text")
                        .to_string()
                },
            ),
            state.units.len().to_string(),
            state.projectiles.len().to_string(),
            state.next_id.to_string(),
            number_to_string(state.seed),
            number_to_string(state.sides[Side::Blue].elixir),
            number_to_string(state.sides[Side::Red].elixir),
            state.sides[Side::Blue].cards_played.to_string(),
            state.sides[Side::Red].cards_played.to_string(),
            number_to_string(state.towers.iter().fold(0.0, |sum, tower| sum + tower.hp)),
            hand.join("+"),
            state.simulation_events.len().to_string(),
        ]
        .join(" ; "),
    );
    put(
        "ctl",
        [
            controller.is_paused().to_string(),
            controller.is_game_over().to_string(),
            controller.can_step_back().to_string(),
            controller.is_replaying().to_string(),
            controller.replay_tick().to_string(),
            controller.replay_duration_ticks().to_string(),
            controller
                .current_selected_card()
                .map_or("none", CardId::as_str)
                .to_string(),
            controller.completed_replay().map_or_else(
                || "none".to_string(),
                |replay| replay.actions.len().to_string(),
            ),
            controller.side().as_str().to_string(),
            controller.is_online().to_string(),
        ]
        .join(" ; "),
    );
    put(
        "body",
        format!(
            "{} ; {}",
            controller.body.replay_available, controller.body.replaying
        ),
    );
    let saved = read_saved_battle_replays(storage);
    let summary: Vec<String> = saved
        .iter()
        .map(|replay| format!("{}:{}", replay.duration_ticks, replay.actions.len()))
        .collect();
    put(
        "storage",
        format!("{} ; {}", saved.len(), summary.join(",")),
    );
    flat
}

fn renderer_log(renderer: &mut ArenaRenderer) -> Value {
    Value::Array(
        renderer
            .take_requests()
            .into_iter()
            .map(|request| match request {
                RenderRequest::SetActive(active) => json!(["setActive", active]),
                RenderRequest::SetUnitPreview {
                    card_id,
                    point,
                    side,
                } => json!(["setUnitPreview", card_id, point.x, point.y, side]),
                RenderRequest::ClearUnitPreview => json!(["clearUnitPreview"]),
                RenderRequest::ConsumeEvents { events, time } => {
                    json!(["consumeEvents", events.len(), time])
                }
                RenderRequest::ResetAnimations => json!(["resetAnimations"]),
                RenderRequest::Render => json!(["render"]),
                RenderRequest::Destroy => json!(["destroy"]),
            })
            .collect(),
    )
}

/// `logDigest` of tools/golden/frontend.mjs.
fn log_digest(log: &Value) -> String {
    let mut d = Digest::new();
    for entry in log.as_array().expect("log") {
        for value in entry.as_array().expect("entry") {
            match value {
                Value::String(text) => {
                    d.byte(1);
                    d.str(text);
                }
                Value::Number(number) => {
                    d.byte(2);
                    d.num(number.as_f64().expect("number"));
                }
                Value::Bool(flag) => {
                    d.byte(3);
                    d.byte(u8::from(*flag));
                }
                _ => d.byte(4),
            }
        }
        d.byte(0xfe);
    }
    d.hex()
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn run_controller_session(session: &Value) {
    let session_seed: u32 = parse(&session["sessionSeed"]);
    let clock = ManualClock::new(
        1_700_000_000_000.0 + f64::from(session_seed) * 1000.0,
        100.0,
    );
    let storage = MemoryStorage::new();
    let sounds = SoundEffects::with_environment(
        Box::new(SystemRandom::seeded(session_seed)),
        Box::new(clock.clone()),
    );

    let mut renderer = ArenaRenderer::new();
    renderer.initialize();
    renderer.set_screen_projection(Box::new(
        |x, y| if x < 0.0 { None } else { Some(Point { x, y }) },
    ));
    let hud = create_battle_hud(BattleOverlay::new());
    let mut controller = BattleController::with_environment(
        renderer,
        hud,
        session["enableDebugTools"].as_bool().expect("flag"),
        Box::new(clock.clone()),
        Box::new(storage.clone()),
        sounds,
    );

    // The page before anything ran.
    let initial = controller_snapshot(&controller, &storage);
    for (key, expected) in session["initialPage"].as_object().expect("initialPage") {
        assert_eq!(
            initial.get(key).map(String::as_str),
            Some(text_of(expected).as_str()),
            "initial page: {key}"
        );
    }

    // The audio elements the controller creates: two for the music, the rest for sounds.
    let created = session["created"].as_array().expect("created");
    let music_created: Vec<Value> = created
        .iter()
        .filter(|entry| entry[1].as_u64() < Some(2))
        .cloned()
        .collect();
    let sounds_created: Vec<Value> = created
        .iter()
        .filter(|entry| entry[1].as_u64() >= Some(2))
        .map(|entry| {
            let mut entry = entry.clone();
            entry[1] = json!(entry[1].as_u64().expect("id") - 2);
            entry
        })
        .collect();
    assert_requests(
        0,
        &json!("music created"),
        &audio_log(controller.music.host_mut()),
        &Value::Array(music_created),
    );
    assert_requests(
        0,
        &json!("sounds created"),
        &audio_log(controller.sound_effects.host_mut()),
        &Value::Array(sounds_created),
    );

    let mut expected: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    let steps = session["steps"].as_array().expect("steps");
    for (index, step) in steps.iter().enumerate() {
        clock.set_date_now(number(&step["now"]));
        clock.set_performance_now(number(&step["performanceNow"]));
        let op = step["op"].as_str().expect("op");
        match op {
            "initialize" => controller.initialize(),
            "setPaused" => controller.set_paused(step["value"].as_bool().expect("flag")),
            "togglePaused" => controller.toggle_paused(),
            "selectCard" => controller.select_card(parse(&step["cardId"])),
            "startNewBattle" => controller.start_new_battle(),
            "unlock" => controller.unlock_audio(),
            "updatePlacementPreview" => {
                controller.update_placement_preview(number(&step["x"]), number(&step["y"]))
            }
            "clearPointerPreview" => controller.clear_pointer_preview(),
            "playSelectedCardAt" => {
                controller.play_selected_card_at(number(&step["x"]), number(&step["y"]))
            }
            "setSpeed" => controller.set_speed(number(&step["value"])),
            "stepForward" => controller.step_forward(),
            "stepBackward" => controller.step_backward(),
            "enableDebugTools" => controller.enable_debug_tools(),
            "setPlayerDeck" => controller.set_player_deck(&parse::<Vec<CardId>>(&step["deck"])),
            "setOnlineNotice" => controller.set_online_notice("ignored outside online play"),
            "update" => controller.update(number(&step["elapsed"])),
            "noticeTimeout" => controller.hud_mut().overlay.notice_timeout(),
            "startReplay" => {
                controller.start_replay(&step["replay"]);
            }
            "seekReplay" => controller.seek_replay(number(&step["tick"])),
            "exitReplay" => controller.exit_replay(),
            "destroy" => controller.destroy(),
            other => panic!("unknown step {other}"),
        }
        let context = format!("session {session_seed}, step {index} ({op})");

        for (key, value) in step["changed"].as_object().expect("changed") {
            expected.insert(key.clone(), text_of(value));
        }
        let ours = controller_snapshot(&controller, &storage);
        for (key, value) in &expected {
            // After destroy() the overlay is gone from the page; its last readouts no longer count.
            if key.starts_with("ov.") && !ours.contains_key(key) {
                continue;
            }
            assert_eq!(ours.get(key), Some(value), "{context}: {key}");
        }

        let logs = [
            ("music", audio_log(controller.music.host_mut())),
            ("sfx", audio_log(controller.sound_effects.host_mut())),
            ("renderer", renderer_log(&mut controller.renderer)),
        ];
        for (name, ours) in logs {
            let count = ours.as_array().expect("log").len();
            if let Some(theirs) = step.get(format!("{name}Log")) {
                assert!(
                    same_requests(&ours, theirs),
                    "{context}: {name} requests\n  rust:     {ours}\n  original: {theirs}"
                );
            }
            match step.get(name) {
                Some(summary) => {
                    assert_eq!(
                        count as u64,
                        summary[0].as_u64().expect("count"),
                        "{context}: number of {name} requests\n  rust: {ours}"
                    );
                    assert_eq!(
                        log_digest(&ours),
                        summary[1].as_str().expect("digest"),
                        "{context}: {name} requests\n  rust: {ours}"
                    );
                }
                None => assert_eq!(
                    count, 0,
                    "{context}: the original made no {name} requests\n  rust: {ours}"
                ),
            }
        }
    }
    assert!(steps.len() > 400);
}

#[test]
fn the_battle_controller_behaves_like_the_original_through_a_whole_session() {
    let golden = frontend();
    let sessions = golden["controller"].as_array().expect("controller");
    assert_eq!(sessions.len(), 2);
    for session in sessions {
        run_controller_session(session);
    }
}

// ---------------------------------------------------------------- HUD and overlay on crafted states

/// Writes `value` at a dotted path ("towers.3.hp") by way of the state's JSON form.
fn set_path(state: &mut clone_royale::game::types::GameState, path: &str, value: &Value) {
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

#[test]
fn the_hud_and_overlay_show_crafted_states_like_the_original() {
    use clone_royale::platform::document::BodyDataset;

    let golden = frontend();
    let cases = golden["hudStates"].as_array().expect("hudStates");
    assert!(cases.len() >= 40);
    let storage = MemoryStorage::new();

    for (number, case) in cases.iter().enumerate() {
        let mut hud = create_battle_hud(BattleOverlay::new());
        let mut state = create_game(Some(parse(&case["seed"])));
        // The recording lists what changed with each update, starting from the untouched page.
        let mut expected = hud_only_snapshot(&hud, &storage);
        let body = BodyDataset {
            online: case["body"]["online"].as_bool().expect("flag"),
            replaying: case["body"]["replaying"].as_bool().expect("flag"),
            replay_available: case["body"]["replayAvailable"].as_bool().expect("flag"),
            ..BodyDataset::default()
        };

        for (round, update) in case["updates"]
            .as_array()
            .expect("updates")
            .iter()
            .enumerate()
        {
            for op in update["ops"].as_array().expect("ops") {
                match op[0].as_str().expect("op") {
                    "set" => set_path(&mut state, op[1].as_str().expect("path"), &op[2]),
                    "play" => {
                        let side: Side = parse(&op[1]);
                        let card_id: CardId = parse(&op[2]);
                        let (x, y) = (number_of(&op[3]), number_of(&op[4]));
                        state.sides[side].elixir = 10.0;
                        if state.sides[side].hand.is_empty() {
                            state.sides[side].hand.push(card_id);
                        } else {
                            state.sides[side].hand[0] = card_id;
                        }
                        play_card(
                            &mut state,
                            side,
                            card_id,
                            lane_for_point(x),
                            Some(x),
                            Some(y),
                            Some(Point { x, y }),
                        );
                    }
                    other => panic!("unknown op {other}"),
                }
            }
            if let Some(paused) = update["setPaused"].as_bool() {
                hud.set_paused(paused, &state);
            }
            hud.update(
                &state,
                parse::<Option<CardId>>(&update["selectedCard"]),
                update["paused"].as_bool().expect("flag"),
                update["message"].as_str().expect("message"),
                update["canStepBack"].as_bool().expect("flag"),
                parse(&update["side"]),
                parse(&update["replayTick"]),
                parse(&update["replayDuration"]),
                &body,
            );

            for (key, value) in update["changed"].as_object().expect("changed") {
                expected.insert(key.clone(), text_of(value));
            }
            let ours = hud_only_snapshot(&hud, &storage);
            assert_eq!(
                ours.len(),
                expected.len(),
                "case {number}, update {round}: the same readouts exist"
            );
            for (key, value) in &expected {
                assert_eq!(
                    ours.get(key),
                    Some(value),
                    "case {number}, update {round}: {key}\n  ops: {}",
                    update["ops"]
                );
            }
        }
    }
}

fn number_of(value: &Value) -> f64 {
    number(value)
}

/// The `hud.*` and `ov.*` part of [`controller_snapshot`] for a HUD that has no controller.
fn hud_only_snapshot(
    hud: &clone_royale::battle::battle_hud::BattleHud,
    storage: &MemoryStorage,
) -> std::collections::BTreeMap<String, String> {
    let mut renderer = ArenaRenderer::new();
    renderer.initialize();
    let mut controller = BattleController::with_environment(
        renderer,
        hud.clone(),
        false,
        Box::new(ManualClock::new(1.0, 0.0)),
        Box::new(storage.clone()),
        SoundEffects::with_environment(
            Box::new(SystemRandom::seeded(1)),
            Box::new(ManualClock::new(1.0, 0.0)),
        ),
    );
    *controller.hud_mut() = hud.clone();
    controller_snapshot(&controller, storage)
        .into_iter()
        .filter(|(key, _)| key.starts_with("hud.") || key.starts_with("ov."))
        .collect()
}

// ---------------------------------------------------------------- picking

#[test]
fn a_screen_position_maps_to_the_same_arena_point_as_three_js() {
    let golden = frontend();
    let camera = &golden["camera"];
    for (ours, theirs) in camera_position()
        .iter()
        .zip(camera["position"].as_array().expect("position"))
    {
        assert_eq!(ours.to_bits(), number(theirs).to_bits(), "camera position");
    }
    assert_eq!(CAMERA_FOV_DEGREES, number(&camera["fov"]));
    assert_eq!(CAMERA_NEAR, number(&camera["near"]));
    assert_eq!(CAMERA_FAR, number(&camera["far"]));

    let samples = golden["screenToWorld"].as_array().expect("screenToWorld");
    let mut on_arena = 0;
    for sample in samples {
        let rect = ViewRect {
            left: number(&sample["rect"]["left"]),
            top: number(&sample["rect"]["top"]),
            width: number(&sample["rect"]["width"]),
            height: number(&sample["rect"]["height"]),
        };
        let ours = screen_to_world(rect, number(&sample["clientX"]), number(&sample["clientY"]));
        match (&sample["point"], ours) {
            (Value::Null, None) => {}
            (theirs, Some(ours)) if theirs.is_object() => {
                on_arena += 1;
                assert!(
                    (ours.x - number(&theirs["x"])).abs() < 1e-8
                        && (ours.y - number(&theirs["y"])).abs() < 1e-8,
                    "{sample}: rust {ours:?}"
                );
            }
            (theirs, ours) => panic!("{sample}: three.js says {theirs}, rust says {ours:?}"),
        }
    }
    assert!(on_arena > 60, "only {on_arena} samples landed on the arena");
}
