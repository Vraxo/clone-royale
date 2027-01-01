//! The 3D scene of a battle (`src/battle/render3d/battleScene.ts`): the camera,
//! the lights, and which arena point lies under a screen position.

use crate::game::state::{FIELD_HEIGHT, FIELD_WIDTH};
use crate::game::targets::Point;

pub const HALF_WIDTH: f64 = FIELD_WIDTH / 2.0;
pub const HALF_HEIGHT: f64 = FIELD_HEIGHT / 2.0;
pub const CAMERA_DISTANCE: f64 = 1680.0;
/// The camera looks down at 80 degrees: near-vertical framing keeps lanes and
/// troop formations easy to read.
pub const CAMERA_TILT_DEGREES: f64 = 80.0;
/// Vertical field of view, near and far planes of the perspective camera.
pub const CAMERA_FOV_DEGREES: f64 = 34.0;
pub const CAMERA_NEAR: f64 = 1.0;
pub const CAMERA_FAR: f64 = 2600.0;
/// The height of the ground plane that pointer rays are cast against.
pub const GROUND_PLANE_HEIGHT: f64 = 8.0;

/// The sky colour behind the arena, which distant scenery fades into between
/// `FOG_NEAR` and `FOG_FAR` (linear fog).
pub const BACKGROUND_COLOR: &str = "#b8d8d5";
pub const FOG_NEAR: f64 = 1450.0;
pub const FOG_FAR: f64 = 2850.0;
/// Exposure of the ACES filmic tone mapping.
pub const TONE_MAPPING_EXPOSURE: f64 = 1.04;

/// `THREE.HemisphereLight("#f0f8ff", "#617849", 1.55)`: sky colour, ground colour, intensity.
pub const HEMISPHERE_LIGHT: (&str, &str, f64) = ("#f0f8ff", "#617849", 1.55);

/// A `THREE.DirectionalLight` shining from `position` toward the arena's centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectionalLightDescription {
    pub color: &'static str,
    pub intensity: f64,
    pub position: [f64; 3],
    pub cast_shadow: bool,
}

/// The sun: the one light that casts shadows.
pub const SUN_LIGHT: DirectionalLightDescription = DirectionalLightDescription {
    color: "#fff0d7",
    intensity: 2.75,
    position: [-430.0, 850.0, 500.0],
    cast_shadow: true,
};
/// A cool fill light from the opposite side.
pub const FILL_LIGHT: DirectionalLightDescription = DirectionalLightDescription {
    color: "#a9d6f5",
    intensity: 0.7,
    position: [420.0, 380.0, -520.0],
    cast_shadow: false,
};
/// The sun's shadow: map size, the box it covers (left, right, top, bottom), normal bias, bias, blur radius.
pub const SUN_SHADOW_MAP_SIZE: u32 = 2048;
pub const SUN_SHADOW_BOX: [f64; 4] = [-430.0, 430.0, 620.0, -620.0];
pub const SUN_SHADOW_NORMAL_BIAS: f64 = 0.028;
pub const SUN_SHADOW_BIAS: f64 = -0.00012;
pub const SUN_SHADOW_RADIUS: f64 = 4.0;

/// Where the camera stands. The scene's x runs along the arena's width, z along
/// its length (both centred on the arena), and y points up.
#[must_use]
pub fn camera_position() -> [f64; 3] {
    let tilt = CAMERA_TILT_DEGREES.to_radians();
    [
        0.0,
        tilt.sin() * CAMERA_DISTANCE,
        tilt.cos() * CAMERA_DISTANCE,
    ]
}

/// The scene position of an arena point at `height` above the floor.
#[must_use]
pub fn world_position(x: f64, y: f64, height: f64) -> [f64; 3] {
    [x - HALF_WIDTH, height, y - HALF_HEIGHT]
}

/// The rectangle of the screen the scene is drawn into (the canvas's bounding rectangle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewRect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

fn normalize(vector: [f64; 3]) -> [f64; 3] {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    [vector[0] / length, vector[1] / length, vector[2] / length]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The arena point under a screen position, or `None` when the position is off
/// the arena. A ray from the camera through the position is intersected with
/// the ground plane.
#[must_use]
pub fn screen_to_world(rect: ViewRect, client_x: f64, client_y: f64) -> Option<Point> {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return None;
    }
    let pointer_x = ((client_x - rect.left) / rect.width) * 2.0 - 1.0;
    let pointer_y = -((client_y - rect.top) / rect.height) * 2.0 + 1.0;

    let origin = camera_position();
    let forward = normalize([-origin[0], -origin[1], -origin[2]]);
    let right = normalize(cross(forward, [0.0, 1.0, 0.0]));
    let up = cross(right, forward);
    let half_height = (CAMERA_FOV_DEGREES.to_radians() / 2.0).tan();
    let half_width = half_height * (rect.width / rect.height);
    let direction = [
        forward[0] + right[0] * pointer_x * half_width + up[0] * pointer_y * half_height,
        forward[1] + right[1] * pointer_x * half_width + up[1] * pointer_y * half_height,
        forward[2] + right[2] * pointer_x * half_width + up[2] * pointer_y * half_height,
    ];

    if direction[1] == 0.0 {
        return None;
    }
    let distance = (GROUND_PLANE_HEIGHT - origin[1]) / direction[1];
    if distance < 0.0 {
        return None;
    }

    let x = origin[0] + direction[0] * distance + HALF_WIDTH;
    let y = origin[2] + direction[2] * distance + HALF_HEIGHT;
    if !(0.0..=FIELD_WIDTH).contains(&x) || !(0.0..=FIELD_HEIGHT).contains(&y) {
        return None;
    }
    Some(Point { x, y })
}
