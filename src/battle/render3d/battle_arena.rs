//! The towers (`src/battle/render3d/battleArena.ts`). The static arena around
//! them (`battleArenaTerrain.ts`, `battleArenaGround.ts`,
//! `battleArenaEnvironment.ts`) is stored as `assets/arena/environment.json`.

use super::battle_scene::{HALF_HEIGHT, HALF_WIDTH};
use super::scene_graph::{Geometry, SceneNode};
use crate::game::types::{Side, Tower, TowerKind};

#[allow(clippy::too_many_arguments)]
fn add_box(
    parent: &mut SceneNode,
    width: f64,
    height: f64,
    depth: f64,
    material: &str,
    x: f64,
    y: f64,
    z: f64,
) -> usize {
    parent.children.push(SceneNode::mesh(
        Geometry::Box {
            width,
            height,
            depth,
        },
        material,
        [x, y, z],
    ));
    parent.children.len() - 1
}

/// `segments` defaults to 12 in the original.
#[allow(clippy::too_many_arguments)]
fn add_cylinder(
    parent: &mut SceneNode,
    top: f64,
    bottom: f64,
    height: f64,
    material: &str,
    x: f64,
    y: f64,
    z: f64,
    segments: u32,
) -> usize {
    parent.children.push(SceneNode::mesh(
        Geometry::Cylinder {
            radius_top: top,
            radius_bottom: bottom,
            height,
            radial_segments: segments,
        },
        material,
        [x, y, z],
    ));
    parent.children.len() - 1
}

/// Builds a tower's model, standing at the tower's place on the arena.
#[must_use]
pub fn create_tower(tower: &Tower) -> SceneNode {
    let mut group = SceneNode::group();
    let team = if tower.side == Side::Blue {
        "blue"
    } else {
        "red"
    };
    let king = tower.kind == TowerKind::King;
    let base = if king { 43.0 } else { 34.0 };
    let width = if king { 67.0 } else { 54.0 };
    let height = if king { 76.0 } else { 62.0 };
    let roof_height = if king { 43.0 } else { 35.0 };

    // Layered stone foundations keep the towers visually anchored to the field.
    add_cylinder(
        &mut group,
        base + 4.0,
        base + 10.0,
        13.0,
        "stoneDark",
        0.0,
        7.0,
        0.0,
        12,
    );
    add_cylinder(
        &mut group,
        base,
        base + 4.0,
        8.0,
        "stone",
        0.0,
        17.0,
        0.0,
        12,
    );
    add_box(
        &mut group,
        width + 6.0,
        8.0,
        width + 6.0,
        "stoneDark",
        0.0,
        22.0,
        0.0,
    );
    add_box(
        &mut group,
        width,
        height,
        width,
        "stone",
        0.0,
        15.0 + height / 2.0,
        0.0,
    );

    // Corner pilasters, inset arrow slits and a broad cap give each tower a
    // readable castle silhouette from the game's near-overhead camera.
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            add_box(
                &mut group,
                9.0,
                height - 10.0,
                9.0,
                "stoneDark",
                x * (width / 2.0 - 4.5),
                15.0 + height / 2.0,
                z * (width / 2.0 - 4.5),
            );
        }
    }

    for z in [-1.0, 1.0] {
        add_box(
            &mut group,
            7.0,
            if king { 19.0 } else { 16.0 },
            2.0,
            "dark",
            0.0,
            43.0,
            z * (width / 2.0 + 1.0),
        );
    }

    add_box(
        &mut group,
        width + 12.0,
        8.0,
        width + 12.0,
        "stoneDark",
        0.0,
        height + 15.0,
        0.0,
    );
    add_box(
        &mut group,
        width + 8.0,
        4.0,
        width + 8.0,
        "stone",
        0.0,
        height + 21.0,
        0.0,
    );

    for index in 0..4 {
        let angle = std::f64::consts::PI / 4.0 + f64::from(index) * std::f64::consts::PI / 2.0;
        let reach = if king { 39.0 } else { 32.0 };
        add_box(
            &mut group,
            14.0,
            18.0,
            14.0,
            "stone",
            angle.cos() * reach,
            height + 34.0,
            angle.sin() * reach,
        );
    }

    add_cylinder(
        &mut group,
        if king { 34.0 } else { 28.0 },
        if king { 38.0 } else { 32.0 },
        10.0,
        team,
        0.0,
        height + 29.0,
        0.0,
        10,
    );
    add_cylinder(
        &mut group,
        if king { 36.0 } else { 30.0 },
        if king { 36.0 } else { 30.0 },
        5.0,
        "gold",
        0.0,
        height + 36.5,
        0.0,
        10,
    );

    let mut roof = SceneNode::mesh(
        Geometry::Cone {
            radius: if king { 39.0 } else { 32.0 },
            height: roof_height,
            radial_segments: 8,
        },
        team,
        [0.0, height + 58.0 + roof_height / 2.0, 0.0],
    );
    roof.rotation[1] = std::f64::consts::PI / 8.0;
    group.children.push(roof);

    let finial = add_cylinder(
        &mut group,
        2.1,
        2.1,
        13.0,
        "gold",
        0.0,
        height + 58.0 + roof_height,
        0.0,
        7,
    );
    set_cast_shadow(&mut group.children[finial], false);

    let pole = add_cylinder(
        &mut group,
        1.8,
        1.8,
        45.0,
        "gold",
        width / 2.0 + 5.0,
        height + 50.0,
        0.0,
        6,
    );
    set_cast_shadow(&mut group.children[pole], false);

    let flag = add_box(
        &mut group,
        2.5,
        17.0,
        25.0,
        team,
        width / 2.0 + 15.0,
        height + 61.0,
        0.0,
    );
    group.children[flag].rotation[0] = 0.12;

    group.position = [tower.x - HALF_WIDTH, 0.0, tower.y - HALF_HEIGHT];
    group
}

fn set_cast_shadow(node: &mut SceneNode, cast_shadow: bool) {
    if let Some(mesh) = node.mesh.as_mut() {
        mesh.cast_shadow = cast_shadow;
    }
}

/// Brings a tower's model up to date (`syncTowers`): a destroyed tower is
/// hidden, a damaged one sinks a little, an activated king tower sways.
pub fn sync_tower(model: &mut SceneNode, tower: &Tower, time: f64) {
    model.visible = tower.hp > 0.0;
    model.position = [tower.x - HALF_WIDTH, 0.0, tower.y - HALF_HEIGHT];
    let ratio = (tower.hp / tower.max_hp).clamp(0.0, 1.0);
    model.scale[1] = 0.72 + ratio * 0.28;
    model.rotation[1] = if tower.activated {
        (time * 2.0).sin() * 0.025
    } else {
        0.0
    };
}
