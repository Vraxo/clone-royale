//! A description of 3D objects: what the original builds with three.js
//! (`THREE.Group`, `THREE.Mesh`, geometries and materials), written down as
//! plain data.
//!
//! The ported scene code produces these descriptions and the windowed front
//! end turns them into what the screen shows. Keeping the description apart
//! from the drawing lets tests compare it, object by object, with what the
//! original hands to three.js. The arena scenery and the unit models are
//! stored in this form under `assets/arena/` (written by
//! `tools/golden/scene.mjs` from the original's own builders).
//!
//! Like `platform`, this module has no counterpart in the original: it stands
//! in for the 3D library.

use serde::Deserialize;

fn ones() -> [f64; 3] {
    [1.0, 1.0, 1.0]
}

fn yes() -> bool {
    true
}

/// A `THREE.Object3D`: a transform, optionally a mesh, and children.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SceneNode {
    #[serde(default)]
    pub name: Option<String>,
    /// The part this node plays in a unit's rig (`leftLeg`, `weapon`, `wing0`, ...).
    #[serde(default)]
    pub rig: Option<String>,
    #[serde(default, rename = "p")]
    pub position: [f64; 3],
    /// Euler angles in radians, applied in three.js's default X, Y, Z order.
    #[serde(default, rename = "r")]
    pub rotation: [f64; 3],
    #[serde(default = "ones", rename = "s")]
    pub scale: [f64; 3],
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub mesh: Option<SceneMesh>,
    #[serde(default)]
    pub children: Vec<SceneNode>,
}

impl Default for SceneNode {
    fn default() -> SceneNode {
        SceneNode {
            name: None,
            rig: None,
            position: [0.0; 3],
            rotation: [0.0; 3],
            scale: ones(),
            visible: true,
            mesh: None,
            children: Vec::new(),
        }
    }
}

impl SceneNode {
    /// An empty group.
    #[must_use]
    pub fn group() -> SceneNode {
        SceneNode::default()
    }

    /// A mesh at `position` that casts and receives shadows.
    #[must_use]
    pub fn mesh(geometry: Geometry, material: &str, position: [f64; 3]) -> SceneNode {
        SceneNode {
            position,
            mesh: Some(SceneMesh {
                geometry,
                material: MaterialRef::Shared(material.to_string()),
                cast_shadow: true,
                receive_shadow: true,
                instances: Vec::new(),
            }),
            ..SceneNode::default()
        }
    }

    pub fn add(&mut self, child: SceneNode) -> &mut SceneNode {
        self.children.push(child);
        self.children.last_mut().expect("just pushed")
    }

    /// The number of meshes in this node and below.
    #[must_use]
    pub fn mesh_count(&self) -> usize {
        usize::from(self.mesh.is_some())
            + self
                .children
                .iter()
                .map(SceneNode::mesh_count)
                .sum::<usize>()
    }
}

/// A `THREE.Mesh` (or `THREE.InstancedMesh` when `instances` is not empty).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SceneMesh {
    #[serde(rename = "g")]
    pub geometry: Geometry,
    #[serde(rename = "m")]
    pub material: MaterialRef,
    #[serde(default, rename = "cast")]
    pub cast_shadow: bool,
    #[serde(default, rename = "receive")]
    pub receive_shadow: bool,
    /// One `[x, y, z, rx, ry, rz, sx, sy, sz]` per copy of an instanced mesh.
    #[serde(default)]
    pub instances: Vec<[f64; 9]>,
}

/// The shape of a mesh. Parameter names are three.js's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum Geometry {
    /// `THREE.BoxGeometry`
    Box { width: f64, height: f64, depth: f64 },
    /// `THREE.CylinderGeometry`: a cylinder or truncated cone along the y axis.
    Cylinder {
        radius_top: f64,
        radius_bottom: f64,
        height: f64,
        radial_segments: u32,
    },
    /// `THREE.ConeGeometry`
    Cone {
        radius: f64,
        height: f64,
        radial_segments: u32,
    },
    /// `THREE.SphereGeometry`
    Sphere {
        radius: f64,
        width_segments: u32,
        height_segments: u32,
    },
    /// `THREE.CapsuleGeometry`: `height` is the length of the straight middle part.
    Capsule {
        radius: f64,
        height: f64,
        cap_segments: u32,
        radial_segments: u32,
    },
    /// `THREE.PlaneGeometry`: in the x-y plane, facing +z.
    Plane { width: f64, height: f64 },
    /// `THREE.CircleGeometry`: in the x-y plane, facing +z.
    Circle { radius: f64, segments: u32 },
    /// Any other geometry, as its triangles.
    Triangles {
        positions: Vec<f32>,
        #[serde(default)]
        normals: Vec<f32>,
        #[serde(default)]
        indices: Vec<u32>,
        /// One red, green, blue per vertex, in linear colour (three.js's
        /// `color` attribute). Empty when the mesh has no vertex colours.
        #[serde(default)]
        colors: Vec<f32>,
    },
}

/// One of the scene's shared materials by name, or a material of its own.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum MaterialRef {
    Shared(String),
    Inline(InlineMaterial),
}

/// A material's settings. Field names are three.js's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InlineMaterial {
    /// `Standard`, `Physical` or `Basic` (unlit).
    pub r#type: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub transparent: bool,
    #[serde(default)]
    pub opacity: Option<f64>,
    #[serde(default)]
    pub roughness: Option<f64>,
    #[serde(default)]
    pub metalness: Option<f64>,
    #[serde(default)]
    pub emissive: Option<String>,
    #[serde(default)]
    pub emissive_intensity: Option<f64>,
    #[serde(default)]
    pub double_side: bool,
    #[serde(default)]
    pub additive: bool,
    #[serde(default)]
    pub flat_shading: bool,
    /// The mesh's vertex colours tint the material.
    #[serde(default)]
    pub vertex_colors: bool,
    /// `MeshPhysicalMaterial`'s clear coat layer and its roughness.
    #[serde(default)]
    pub clearcoat: Option<f64>,
    #[serde(default)]
    pub clearcoat_roughness: Option<f64>,
    /// `false` when the material does not write depth.
    #[serde(default)]
    pub depth_write: Option<bool>,
}

/// Triangles ready for a graphics library: one position and normal per vertex.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// The vertices three.js generates for `CylinderGeometry(radiusTop,
/// radiusBottom, height, radialSegments)` (and for `ConeGeometry`, which is a
/// cylinder with no top). The order and placement of the vertices matter for
/// shapes with few sides: an eight-sided roof must have its corners where the
/// original has them.
#[must_use]
pub fn cylinder_geometry(
    radius_top: f64,
    radius_bottom: f64,
    height: f64,
    radial_segments: u32,
) -> MeshData {
    let mut data = MeshData::default();
    let half_height = height / 2.0;
    let slope = (radius_bottom - radius_top) / height;
    let ring_angle =
        |x: u32| f64::from(x) / f64::from(radial_segments) * std::f64::consts::PI * 2.0;

    // The side: a top ring and a bottom ring, each with a duplicated seam vertex.
    for (v, radius) in [(0.0, radius_top), (1.0, radius_bottom)] {
        for x in 0..=radial_segments {
            let theta = ring_angle(x);
            let (sin_theta, cos_theta) = (theta.sin(), theta.cos());
            data.positions.push([
                (radius * sin_theta) as f32,
                (-v * height + half_height) as f32,
                (radius * cos_theta) as f32,
            ]);
            let length = (sin_theta * sin_theta + slope * slope + cos_theta * cos_theta).sqrt();
            data.normals.push([
                (sin_theta / length) as f32,
                (slope / length) as f32,
                (cos_theta / length) as f32,
            ]);
        }
    }
    let row = radial_segments + 1;
    for x in 0..radial_segments {
        let (a, b, c, d) = (x, row + x, row + x + 1, x + 1);
        if radius_top > 0.0 {
            data.indices.extend([a, b, d]);
        }
        if radius_bottom > 0.0 {
            data.indices.extend([b, c, d]);
        }
    }

    // The caps: a fan around one centre vertex per segment.
    for (top, radius) in [(true, radius_top), (false, radius_bottom)] {
        if radius <= 0.0 {
            continue;
        }
        let sign = if top { 1.0 } else { -1.0 };
        let center_index_start = u32::try_from(data.positions.len()).expect("small mesh");
        for _ in 0..radial_segments {
            data.positions.push([0.0, (half_height * sign) as f32, 0.0]);
            data.normals.push([0.0, sign as f32, 0.0]);
        }
        let center_index_end = u32::try_from(data.positions.len()).expect("small mesh");
        for x in 0..=radial_segments {
            let theta = ring_angle(x);
            data.positions.push([
                (radius * theta.sin()) as f32,
                (half_height * sign) as f32,
                (radius * theta.cos()) as f32,
            ]);
            data.normals.push([0.0, sign as f32, 0.0]);
        }
        for x in 0..radial_segments {
            let c = center_index_start + x;
            let i = center_index_end + x;
            if top {
                data.indices.extend([i, i + 1, c]);
            } else {
                data.indices.extend([i + 1, i, c]);
            }
        }
    }
    data
}
