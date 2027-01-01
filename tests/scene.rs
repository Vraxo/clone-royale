//! The 3D scene, compared with what the original builds for three.js.
//!
//! `tools/golden/scene.mjs` constructs the original's `BattleScene` in Node
//! (with a renderer that draws nothing) and writes down its lights, materials,
//! tower models and the pose of every kind of unit over a short battle. The
//! Rust scene code must describe the same objects.

mod common;

use std::collections::HashMap;

use clone_royale::battle::render3d::battle_arena::{create_tower, sync_tower};
use clone_royale::battle::render3d::battle_arena_materials::{parse_hex_color, BATTLE_MATERIALS};
use clone_royale::battle::render3d::battle_scene::{
    camera_position, BACKGROUND_COLOR, CAMERA_FAR, CAMERA_FOV_DEGREES, CAMERA_NEAR, FILL_LIGHT,
    FOG_FAR, FOG_NEAR, HEMISPHERE_LIGHT, SUN_LIGHT, SUN_SHADOW_BIAS, SUN_SHADOW_BOX,
    SUN_SHADOW_MAP_SIZE, SUN_SHADOW_NORMAL_BIAS, SUN_SHADOW_RADIUS, TONE_MAPPING_EXPOSURE,
};
use clone_royale::battle::render3d::battle_unit_factory::{BattleUnitFactory, PartTransform};
use clone_royale::battle::render3d::battle_unit_renderer::BattleUnitRenderer;
use clone_royale::battle::render3d::scene_graph::{
    cylinder_geometry, Geometry, MaterialRef, SceneNode,
};
use clone_royale::game::deployment::play_card;
use clone_royale::game::simulation::{create_game, step_game, SIMULATION_STEP};
use clone_royale::game::state::lane_for_point;
use clone_royale::game::targets::Point;
use clone_royale::game::types::{CardId, Side, Tower};
use serde_json::Value;

use common::golden;

const TOLERANCE: f64 = 2e-6;

fn asset(name: &str) -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets/arena")
        .join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("expected a number, found {value}"))
}

fn close(ours: f64, theirs: f64) -> bool {
    (ours - theirs).abs() <= TOLERANCE * theirs.abs().max(1.0)
}

/// A node tree as a flat list of labelled numbers and words, for comparison.
fn flatten(node: &SceneNode, path: &str, out: &mut Vec<(String, f64, String)>) {
    for (label, values) in [
        ("p", node.position),
        ("r", node.rotation),
        ("s", node.scale),
    ] {
        for (axis, value) in values.iter().enumerate() {
            out.push((format!("{path}.{label}{axis}"), *value, String::new()));
        }
    }
    out.push((
        format!("{path}.visible"),
        f64::from(u8::from(node.visible)),
        String::new(),
    ));
    if let Some(mesh) = &node.mesh {
        let (kind, parameters): (&str, Vec<f64>) = match &mesh.geometry {
            Geometry::Box {
                width,
                height,
                depth,
            } => ("Box", vec![*width, *height, *depth]),
            Geometry::Cylinder {
                radius_top,
                radius_bottom,
                height,
                radial_segments,
            } => (
                "Cylinder",
                vec![
                    *radius_top,
                    *radius_bottom,
                    *height,
                    f64::from(*radial_segments),
                ],
            ),
            Geometry::Cone {
                radius,
                height,
                radial_segments,
            } => ("Cone", vec![*radius, *height, f64::from(*radial_segments)]),
            other => panic!("unexpected geometry in a ported model: {other:?}"),
        };
        let material = match &mesh.material {
            MaterialRef::Shared(name) => name.clone(),
            MaterialRef::Inline(_) => "(inline)".to_string(),
        };
        out.push((
            format!("{path}.mesh"),
            0.0,
            format!(
                "{kind}:{material}:{}:{}",
                mesh.cast_shadow, mesh.receive_shadow
            ),
        ));
        for (index, value) in parameters.iter().enumerate() {
            out.push((format!("{path}.g{index}"), *value, String::new()));
        }
    }
    out.push((
        format!("{path}.children"),
        node.children.len() as f64,
        String::new(),
    ));
    for (index, child) in node.children.iter().enumerate() {
        flatten(child, &format!("{path}/{index}"), out);
    }
}

#[track_caller]
fn assert_same_tree(what: &str, ours: &SceneNode, theirs: &SceneNode) {
    let (mut a, mut b) = (Vec::new(), Vec::new());
    flatten(ours, "", &mut a);
    flatten(theirs, "", &mut b);
    for (ours, theirs) in a.iter().zip(&b) {
        assert_eq!(ours.0, theirs.0, "{what}: structure differs");
        assert_eq!(ours.2, theirs.2, "{what}: {}", ours.0);
        assert!(
            close(ours.1, theirs.1),
            "{what}: {} is {} here and {} in the original",
            ours.0,
            ours.1,
            theirs.1
        );
    }
    assert_eq!(a.len(), b.len(), "{what}: number of entries");
}

#[test]
fn camera_lights_fog_and_materials_are_the_originals() {
    let golden = golden("scene.json");
    assert_eq!(golden["background"], BACKGROUND_COLOR);
    assert_eq!(golden["fog"]["color"], BACKGROUND_COLOR);
    assert_eq!(number(&golden["fog"]["near"]), FOG_NEAR);
    assert_eq!(number(&golden["fog"]["far"]), FOG_FAR);
    assert_eq!(
        number(&golden["toneMapping"]["exposure"]),
        TONE_MAPPING_EXPOSURE
    );
    assert_eq!(number(&golden["camera"]["fov"]), CAMERA_FOV_DEGREES);
    assert_eq!(number(&golden["camera"]["near"]), CAMERA_NEAR);
    assert_eq!(number(&golden["camera"]["far"]), CAMERA_FAR);
    for (ours, theirs) in camera_position()
        .iter()
        .zip(golden["camera"]["position"].as_array().expect("position"))
    {
        assert_eq!(*ours, number(theirs));
    }

    let lights = golden["lights"].as_array().expect("lights");
    assert_eq!(lights.len(), 3);
    assert_eq!(lights[0]["light"]["type"], "HemisphereLight");
    assert_eq!(lights[0]["light"]["color"], HEMISPHERE_LIGHT.0);
    assert_eq!(lights[0]["light"]["groundColor"], HEMISPHERE_LIGHT.1);
    assert_eq!(number(&lights[0]["light"]["intensity"]), HEMISPHERE_LIGHT.2);
    for (ours, theirs) in [(SUN_LIGHT, &lights[1]), (FILL_LIGHT, &lights[2])] {
        assert_eq!(theirs["light"]["type"], "DirectionalLight");
        assert_eq!(theirs["light"]["color"], ours.color);
        assert_eq!(number(&theirs["light"]["intensity"]), ours.intensity);
        assert_eq!(
            serde_json::from_value::<[f64; 3]>(theirs["p"].clone()).expect("position"),
            ours.position
        );
        assert_eq!(theirs["light"].get("shadow").is_some(), ours.cast_shadow);
    }
    let shadow = &lights[1]["light"]["shadow"];
    assert_eq!(number(&shadow["mapSize"]), f64::from(SUN_SHADOW_MAP_SIZE));
    assert_eq!(
        [
            number(&shadow["left"]),
            number(&shadow["right"]),
            number(&shadow["top"]),
            number(&shadow["bottom"])
        ],
        SUN_SHADOW_BOX
    );
    assert_eq!(number(&shadow["normalBias"]), SUN_SHADOW_NORMAL_BIAS);
    assert_eq!(number(&shadow["bias"]), SUN_SHADOW_BIAS);
    assert_eq!(number(&shadow["radius"]), SUN_SHADOW_RADIUS);

    let materials = golden["materials"].as_object().expect("materials");
    assert_eq!(materials.len(), BATTLE_MATERIALS.len());
    for (ours, (name, theirs)) in BATTLE_MATERIALS.iter().zip(materials) {
        // serde_json keeps object keys sorted; look the material up by name instead of by position.
        let _ = (name, theirs);
        let theirs = &materials[ours.name];
        assert_eq!(theirs["type"], "Standard", "{}", ours.name);
        assert_eq!(theirs["color"], ours.color, "{}", ours.name);
        assert_eq!(
            theirs.get("roughness").map_or(1.0, number),
            ours.roughness,
            "{}",
            ours.name
        );
        assert_eq!(
            theirs.get("metalness").map_or(0.0, number),
            ours.metalness,
            "{}",
            ours.name
        );
        assert_eq!(
            theirs.get("emissive").and_then(Value::as_str),
            ours.emissive,
            "{}",
            ours.name
        );
        if ours.emissive.is_some() {
            assert_eq!(
                number(&theirs["emissiveIntensity"]),
                ours.emissive_intensity
            );
        }
    }
    assert_eq!(parse_hex_color("#ff8000"), [1.0, 128.0 / 255.0, 0.0]);
}

#[test]
fn cylinders_and_cones_have_three_js_vertices() {
    let golden = golden("scene.json");
    let cases = golden["cylinders"].as_array().expect("cylinders");
    assert!(cases.len() >= 7);
    for case in cases {
        let data = cylinder_geometry(
            number(&case["radiusTop"]),
            number(&case["radiusBottom"]),
            number(&case["height"]),
            u32::try_from(case["radialSegments"].as_u64().expect("segments")).expect("small"),
        );
        let flat = |values: &Vec<[f32; 3]>| values.iter().flatten().copied().collect::<Vec<f32>>();
        let theirs = |key: &str| {
            case[key]
                .as_array()
                .expect("array")
                .iter()
                .map(|value| number(value) as f32)
                .collect::<Vec<f32>>()
        };
        let label = format!(
            "cylinder {} {} {} {}",
            case["radiusTop"], case["radiusBottom"], case["height"], case["radialSegments"]
        );
        assert_eq!(
            flat(&data.positions),
            theirs("positions"),
            "{label}: positions"
        );
        let (ours, original) = (flat(&data.normals), theirs("normals"));
        assert_eq!(ours.len(), original.len(), "{label}: normals");
        for (a, b) in ours.iter().zip(&original) {
            assert!((a - b).abs() < 1e-6, "{label}: normal {a} vs {b}");
        }
        let indices: Vec<u32> = case["indices"]
            .as_array()
            .expect("indices")
            .iter()
            .map(|value| value.as_u64().expect("index") as u32)
            .collect();
        assert_eq!(data.indices, indices, "{label}: indices");
    }
}

#[test]
fn towers_are_built_and_updated_like_the_original() {
    let golden = golden("scene.json");
    let fresh = &golden["towers"][0];
    let towers = fresh["towers"].as_array().expect("towers");
    assert_eq!(towers.len(), 6);
    for entry in towers {
        let tower: Tower = serde_json::from_value(entry["tower"].clone()).expect("tower");
        let theirs: SceneNode = serde_json::from_value(entry["model"].clone()).expect("model");
        let mut ours = create_tower(&tower);
        sync_tower(&mut ours, &tower, number(&fresh["time"]));
        assert_same_tree(
            &format!("{:?} {:?} tower", tower.side, tower.kind),
            &ours,
            &theirs,
        );
        assert_eq!(ours.mesh_count(), 22);
    }

    let damaged = &golden["towers"][1];
    for entry in damaged["towers"].as_array().expect("towers") {
        let tower: Tower = serde_json::from_value(entry["tower"].clone()).expect("tower");
        let mut ours = create_tower(&tower);
        sync_tower(&mut ours, &tower, number(&damaged["time"]));
        let model = &entry["model"];
        assert_eq!(
            ours.visible,
            model["visible"].as_bool().expect("visible"),
            "tower {}",
            tower.id
        );
        for (label, ours, theirs) in [
            ("p", ours.position, &model["p"]),
            ("r", ours.rotation, &model["r"]),
            ("s", ours.scale, &model["s"]),
        ] {
            for (axis, value) in ours.iter().enumerate() {
                assert!(
                    close(*value, number(&theirs[axis])),
                    "tower {} {label}{axis}: {value} vs {}",
                    tower.id,
                    theirs[axis]
                );
            }
        }
    }
}

#[test]
fn the_stored_arena_and_unit_models_load() {
    let environment: SceneNode =
        serde_json::from_str(&asset("environment.json")).expect("environment.json parses");
    assert_eq!(
        environment.name.as_deref(),
        Some("battle-arena-environment")
    );
    assert_eq!(environment.mesh_count(), 171);

    let factory =
        BattleUnitFactory::from_json(&asset("unit-models.json")).expect("unit-models.json parses");
    assert_eq!(factory.identities().len(), 16);
    for identity in factory.identities() {
        let model = factory.model(identity).expect("model");
        assert!(model.root.mesh_count() >= 5, "{identity}");
        assert_eq!(
            model.is_building,
            identity.starts_with("building:"),
            "{identity}"
        );
        let rig = model.rig();
        if identity.contains("baby-dragon") {
            assert_eq!(rig.wings.len(), 2);
        } else if !model.is_building {
            assert!(
                rig.left_leg.is_some()
                    && rig.right_leg.is_some()
                    && rig.left_arm.is_some()
                    && rig.right_arm.is_some(),
                "{identity}"
            );
        }
    }
}

#[test]
fn units_are_posed_like_the_original_through_a_battle() {
    let golden = golden("scene.json");
    let factory =
        BattleUnitFactory::from_json(&asset("unit-models.json")).expect("unit-models.json parses");
    let scenario = &golden["scenario"];
    let mut state = create_game(Some(
        u32::try_from(scenario["seed"].as_u64().expect("seed")).expect("seed"),
    ));
    for spawn in scenario["spawns"].as_array().expect("spawns") {
        let side: Side = serde_json::from_value(spawn[0].clone()).expect("side");
        let card_id: CardId = serde_json::from_value(spawn[1].clone()).expect("card");
        let (x, y) = (number(&spawn[2]), number(&spawn[3]));
        state.sides[side].elixir = 10.0;
        state.sides[side].hand[0] = card_id;
        assert!(play_card(
            &mut state,
            side,
            card_id,
            lane_for_point(x),
            Some(x),
            Some(y),
            Some(Point { x, y })
        ));
    }

    let frames: HashMap<u64, &Value> = golden["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .map(|frame| (frame["tick"].as_u64().expect("tick"), frame))
        .collect();
    let mut renderer = BattleUnitRenderer::new();
    let mut compared_parts = 0;
    let mut attack_poses = 0;

    for tick in 1..=scenario["ticks"].as_u64().expect("ticks") {
        step_game(&mut state, SIMULATION_STEP, None, true);
        renderer.consume_events(&state.simulation_events, state.time);
        renderer.sync(&state.units, state.time, &factory);

        let Some(frame) = frames.get(&tick) else {
            continue;
        };
        for pose in frame["poses"].as_array().expect("poses") {
            let unit_id = u32::try_from(pose["id"].as_u64().expect("id")).expect("id");
            let rig = renderer
                .unit_models()
                .get(&unit_id)
                .unwrap_or_else(|| panic!("tick {tick}: no rig for unit {unit_id}"));
            let identity = renderer.unit_model_identity(unit_id).expect("identity");
            for (name, theirs) in pose.as_object().expect("pose") {
                if name == "id" {
                    continue;
                }
                let ours: &PartTransform = if name == "root" {
                    &rig.root
                } else if let Some(part) = rig.part(name) {
                    part
                } else {
                    // The original's dragon and cannon rigs carry limb entries that are not
                    // part of the model and that nothing moves; every other rig has all its parts.
                    assert!(
                        identity.contains("baby-dragon") || identity.contains("cannon"),
                        "{identity} has no {name}"
                    );
                    continue;
                };
                let values: Vec<f64> = theirs
                    .as_array()
                    .expect("part")
                    .iter()
                    .map(number)
                    .collect();
                let flat = [ours.position, ours.rotation, ours.scale].concat();
                for (index, value) in flat.iter().enumerate() {
                    assert!(
                        close(*value, values[index]),
                        "tick {tick}, {identity} (unit {unit_id}), {name}[{index}]: {value} here, {} in the original",
                        values[index]
                    );
                }
                assert_eq!(
                    ours.visible,
                    values[9] == 1.0,
                    "tick {tick}, {identity}, {name}: visible"
                );
                compared_parts += 1;
                if name == "rightArm" && ours.rotation[2] != 0.0 {
                    attack_poses += 1;
                }
            }
        }
    }
    assert!(
        compared_parts > 2000,
        "only {compared_parts} parts compared"
    );
    assert!(attack_poses > 10, "only {attack_poses} attack poses seen");
}
