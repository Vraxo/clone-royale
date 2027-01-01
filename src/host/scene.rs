//! Draws the battle scene: turns the scene descriptions of
//! `battle::render3d` into Bevy entities and keeps them in step with the game.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::{
    CascadeShadowConfigBuilder, DistanceFog, FogFalloff, NotShadowCaster, NotShadowReceiver,
};
use bevy::prelude::*;
use bevy::render::camera::Exposure;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

use crate::battle::render3d::battle_arena::{create_tower, sync_tower};
use crate::battle::render3d::battle_arena_materials::{parse_hex_color, BATTLE_MATERIALS};
use crate::battle::render3d::battle_scene::{
    camera_position, world_position, BACKGROUND_COLOR, CAMERA_FAR, CAMERA_FOV_DEGREES, CAMERA_NEAR,
    FILL_LIGHT, FOG_FAR, FOG_NEAR, HALF_HEIGHT, HEMISPHERE_LIGHT, SUN_LIGHT, SUN_SHADOW_BOX,
    TONE_MAPPING_EXPOSURE,
};
use crate::battle::render3d::battle_unit_factory::{BattleUnitFactory, PartTransform};
use crate::battle::render3d::battle_unit_renderer::BattleUnitRenderer;
use crate::battle::render3d::projectile_presentation::spell_preview_color;
use crate::battle::render3d::scene_graph::{
    cylinder_geometry, Geometry, InlineMaterial, MaterialRef, MeshData, SceneNode,
};
use crate::game::cards::card_by_id;
use crate::game::formation::get_formation_offsets;
use crate::game::state::direction_for;
use crate::game::types::{CardDefinition, GameState, Side};

/// The static arena, as stored by `tools/golden/scene.mjs`.
const ENVIRONMENT_JSON: &str = include_str!("../../assets/arena/environment.json");
/// The unit models, likewise.
const UNIT_MODELS_JSON: &str = include_str!("../../assets/arena/unit-models.json");

fn color(hex: &str) -> Color {
    let [red, green, blue] = parse_hex_color(hex);
    Color::srgb(red as f32, green as f32, blue as f32)
}

fn vec3(values: [f64; 3]) -> Vec3 {
    Vec3::new(values[0] as f32, values[1] as f32, values[2] as f32)
}

/// three.js applies Euler angles in X, Y, Z order (intrinsic), which is this rotation.
fn rotation(angles: [f64; 3]) -> Quat {
    Quat::from_euler(
        EulerRot::XYZ,
        angles[0] as f32,
        angles[1] as f32,
        angles[2] as f32,
    )
}

fn transform(position: [f64; 3], angles: [f64; 3], scale: [f64; 3]) -> Transform {
    Transform {
        translation: vec3(position),
        rotation: rotation(angles),
        scale: vec3(scale),
    }
}

/// Marks an entity as the named movable part of a unit's model.
#[derive(Component)]
pub struct RigPart(pub String);

/// Marks everything that belongs to the battle scene.
#[derive(Component)]
pub struct BattleSceneEntity;

/// Shared meshes and materials, so that equal shapes are uploaded once.
#[derive(Resource, Default)]
pub struct SceneAssets {
    meshes: HashMap<String, Handle<Mesh>>,
    shared_materials: HashMap<String, Handle<StandardMaterial>>,
    inline_materials: HashMap<String, Handle<StandardMaterial>>,
}

fn mesh_from_data(data: MeshData) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals)
    .with_inserted_indices(Indices::U32(data.indices))
}

fn build_mesh(geometry: &Geometry) -> Mesh {
    match geometry {
        Geometry::Box {
            width,
            height,
            depth,
        } => Cuboid::new(*width as f32, *height as f32, *depth as f32).into(),
        Geometry::Cylinder {
            radius_top,
            radius_bottom,
            height,
            radial_segments,
        } => mesh_from_data(cylinder_geometry(
            *radius_top,
            *radius_bottom,
            *height,
            *radial_segments,
        )),
        Geometry::Cone {
            radius,
            height,
            radial_segments,
        } => mesh_from_data(cylinder_geometry(0.0, *radius, *height, *radial_segments)),
        Geometry::Sphere {
            radius,
            width_segments,
            height_segments,
        } => Sphere::new(*radius as f32)
            .mesh()
            .uv(*width_segments, *height_segments),
        Geometry::Capsule {
            radius,
            height,
            cap_segments,
            radial_segments,
        } => Capsule3d::new(*radius as f32, *height as f32)
            .mesh()
            .longitudes(*radial_segments)
            .latitudes((*cap_segments).max(2) * 2)
            .build(),
        Geometry::Plane { width, height } => Rectangle::new(*width as f32, *height as f32).into(),
        Geometry::Circle { radius, segments } => Circle::new(*radius as f32)
            .mesh()
            .resolution(*segments)
            .build(),
        Geometry::Triangles {
            positions,
            normals,
            indices,
            colors,
        } => {
            let points: Vec<[f32; 3]> = positions
                .chunks_exact(3)
                .map(|point| [point[0], point[1], point[2]])
                .collect();
            let mut mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points);
            if !indices.is_empty() {
                mesh.insert_indices(Indices::U32(indices.clone()));
            }
            if colors.len() == positions.len() {
                // three.js keeps vertex colours in linear space, and so does Bevy.
                let colors: Vec<[f32; 4]> = colors
                    .chunks_exact(3)
                    .map(|color| [color[0], color[1], color[2], 1.0])
                    .collect();
                mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
            }
            if normals.len() == positions.len() {
                let normals: Vec<[f32; 3]> = normals
                    .chunks_exact(3)
                    .map(|normal| [normal[0], normal[1], normal[2]])
                    .collect();
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            } else {
                mesh.duplicate_vertices();
                mesh.compute_flat_normals();
            }
            mesh
        }
    }
}

/// three.js multiplies every colour by `toneMappingExposure / 0.6` before its
/// ACES curve. Bevy applies its exposure to lit surfaces only, so colours that
/// are shown as they are (unlit materials) are scaled here instead.
fn exposure_factor() -> f32 {
    TONE_MAPPING_EXPOSURE as f32 / 0.6
}

fn unlit_color(color: Color) -> Color {
    let linear = color.to_linear();
    let factor = exposure_factor();
    Color::LinearRgba(LinearRgba::new(
        linear.red * factor,
        linear.green * factor,
        linear.blue * factor,
        linear.alpha,
    ))
}

fn inline_material(description: &InlineMaterial) -> StandardMaterial {
    let mut base = description.color.as_deref().map_or(Color::WHITE, color);
    let opacity = description.opacity.unwrap_or(1.0) as f32;
    let translucent = description.transparent || opacity < 1.0;
    if translucent {
        base = base.with_alpha(opacity);
    }
    let unlit = description.r#type == "Basic";
    if unlit {
        base = unlit_color(base);
    }
    StandardMaterial {
        base_color: base,
        perceptual_roughness: description.roughness.unwrap_or(1.0) as f32,
        metallic: description.metalness.unwrap_or(0.0) as f32,
        emissive: description
            .emissive
            .as_deref()
            .map_or(LinearRgba::BLACK, |hex| {
                color(hex).to_linear() * description.emissive_intensity.unwrap_or(1.0) as f32
            }),
        emissive_exposure_weight: 1.0,
        clearcoat: description.clearcoat.unwrap_or(0.0) as f32,
        clearcoat_perceptual_roughness: description.clearcoat_roughness.unwrap_or(0.0) as f32,
        unlit,
        alpha_mode: if description.additive {
            AlphaMode::Add
        } else if translucent {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        double_sided: description.double_side,
        cull_mode: if description.double_side {
            None
        } else {
            Some(bevy::render::render_resource::Face::Back)
        },
        ..default()
    }
}

impl SceneAssets {
    fn mesh(&mut self, geometry: &Geometry, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        // Raw triangles are unique to their mesh; everything else is keyed by its parameters.
        if let Geometry::Triangles { .. } = geometry {
            return meshes.add(build_mesh(geometry));
        }
        let key = format!("{geometry:?}");
        self.meshes
            .entry(key)
            .or_insert_with(|| meshes.add(build_mesh(geometry)))
            .clone()
    }

    fn material(
        &mut self,
        reference: &MaterialRef,
        materials: &mut Assets<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
        match reference {
            MaterialRef::Shared(name) => self
                .shared_materials
                .entry(name.clone())
                .or_insert_with(|| {
                    let description = BATTLE_MATERIALS
                        .iter()
                        .find(|material| material.name == name);
                    materials.add(description.map_or_else(
                        StandardMaterial::default,
                        |description| StandardMaterial {
                            base_color: color(description.color),
                            perceptual_roughness: description.roughness as f32,
                            metallic: description.metalness as f32,
                            emissive: description.emissive.map_or(LinearRgba::BLACK, |hex| {
                                color(hex).to_linear() * description.emissive_intensity as f32
                            }),
                            emissive_exposure_weight: 1.0,
                            ..default()
                        },
                    ))
                })
                .clone(),
            MaterialRef::Inline(description) => {
                let key = format!("{description:?}");
                self.inline_materials
                    .entry(key)
                    .or_insert_with(|| materials.add(inline_material(description)))
                    .clone()
            }
        }
    }
}

/// Spawns `node` and everything below it. Returns the entity of `node`.
pub fn spawn_node(
    commands: &mut Commands,
    node: &SceneNode,
    assets: &mut SceneAssets,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> Entity {
    let visibility = if node.visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let mut entity = commands.spawn((
        transform(node.position, node.rotation, node.scale),
        visibility,
        BattleSceneEntity,
    ));
    if let Some(role) = &node.rig {
        entity.insert(RigPart(role.clone()));
    }
    let id = entity.id();

    if let Some(mesh) = &node.mesh {
        let mesh_handle = assets.mesh(&mesh.geometry, meshes);
        let material_handle = assets.material(&mesh.material, materials);
        if mesh.instances.is_empty() {
            let mut entity = commands.entity(id);
            entity.insert((Mesh3d(mesh_handle), MeshMaterial3d(material_handle)));
            if !mesh.cast_shadow {
                entity.insert(NotShadowCaster);
            }
            if !mesh.receive_shadow {
                entity.insert(NotShadowReceiver);
            }
        } else {
            // An instanced mesh: one child per copy.
            for instance in &mesh.instances {
                let placement = transform(
                    [instance[0], instance[1], instance[2]],
                    [instance[3], instance[4], instance[5]],
                    [instance[6], instance[7], instance[8]],
                );
                let mut child = commands.spawn((
                    Mesh3d(mesh_handle.clone()),
                    MeshMaterial3d(material_handle.clone()),
                    placement,
                    BattleSceneEntity,
                    ChildOf(id),
                ));
                if !mesh.cast_shadow {
                    child.insert(NotShadowCaster);
                }
                if !mesh.receive_shadow {
                    child.insert(NotShadowReceiver);
                }
            }
        }
    }

    for child in &node.children {
        let child_id = spawn_node(commands, child, assets, meshes, materials);
        commands.entity(child_id).insert(ChildOf(id));
    }
    id
}

/// The camera of the battle scene.
#[derive(Component)]
pub struct BattleCamera;

/// What the scene keeps between frames: the entities of towers and units, and
/// the unit renderer that poses them.
#[derive(Resource)]
pub struct BattleSceneState {
    pub unit_factory: BattleUnitFactory,
    pub unit_renderer: BattleUnitRenderer,
    tower_entities: HashMap<u32, Entity>,
    unit_entities: HashMap<u32, UnitEntities>,
    projectile_entities: HashMap<u32, Entity>,
    effect_entities: HashMap<u32, Entity>,
    preview_entities: Vec<Entity>,
    preview_key: Option<String>,
}

struct UnitEntities {
    identity: String,
    root: Entity,
    parts: HashMap<String, Entity>,
}

impl Default for BattleSceneState {
    fn default() -> BattleSceneState {
        BattleSceneState {
            unit_factory: BattleUnitFactory::from_json(UNIT_MODELS_JSON)
                .expect("assets/arena/unit-models.json is valid"),
            unit_renderer: BattleUnitRenderer::new(),
            tower_entities: HashMap::new(),
            unit_entities: HashMap::new(),
            projectile_entities: HashMap::new(),
            effect_entities: HashMap::new(),
            preview_entities: Vec::new(),
            preview_key: None,
        }
    }
}

/// Builds the camera, the lights and the static arena.
/// A cube map whose colour runs from `ground` straight down to `sky` straight
/// up: `mix(ground, sky, 0.5 * direction.y + 0.5)`, three.js's hemisphere light.
fn hemisphere_cube_map(sky: LinearRgba, ground: LinearRgba) -> Image {
    const SIZE: u32 = 16;
    let mut data = Vec::with_capacity((SIZE * SIZE * 6 * 4) as usize);
    for face in 0..6 {
        for row in 0..SIZE {
            for column in 0..SIZE {
                let u = (column as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                let v = (row as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                // Faces in the order +x, -x, +y, -y, +z, -z.
                let direction = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let weight = 0.5 * direction.y + 0.5;
                let mixed = ground * (1.0 - weight) + sky * weight;
                data.extend(Srgba::from(mixed).with_alpha(1.0).to_u8_array());
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image
}

pub fn setup_battle_scene(
    mut commands: Commands,
    mut assets: ResMut<SceneAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(ClearColor(color(BACKGROUND_COLOR)));

    // three.js multiplies colours by `toneMappingExposure / 0.6` before its ACES
    // curve and has no other exposure step. Bevy multiplies by 1 / (1.2 * 2^ev100).
    // Choosing ev100 so that the two factors are equal lets the light intensities
    // be used as the original states them.
    let exposure = Exposure {
        ev100: -(1.2 * exposure_factor()).log2(),
    };
    let [x, y, z] = camera_position();
    let camera_transform =
        Transform::from_xyz(x as f32, y as f32, z as f32).looking_at(Vec3::ZERO, Vec3::Y);

    // The hemisphere light (sky colour on faces that look up, ground colour on
    // faces that look down) is what an environment map's diffuse part does, so
    // it is handed to Bevy as a small cube map. There is nothing to reflect:
    // the original has no environment map.
    let sky = color(HEMISPHERE_LIGHT.0).to_linear();
    let ground = color(HEMISPHERE_LIGHT.1).to_linear();
    let hemisphere = EnvironmentMapLight {
        diffuse_map: images.add(hemisphere_cube_map(sky, ground)),
        specular_map: images.add(hemisphere_cube_map(LinearRgba::BLACK, LinearRgba::BLACK)),
        // three.js: irradiance * albedo / pi. Bevy: map * intensity * albedo.
        intensity: HEMISPHERE_LIGHT.2 as f32 / std::f32::consts::PI,
        ..default()
    };
    commands.insert_resource(AmbientLight::NONE);

    // three.js's "linear" fog is a smoothstep between near and far, measured
    // along the view direction. Bevy's linear fog is a straight line, so it gets
    // the line that meets the smoothstep at the near and far ends of the field.
    let forward = camera_transform.forward().as_vec3();
    let depth_at = |z: f32| (Vec3::new(0.0, 0.0, z) - camera_transform.translation).dot(forward);
    let fog_at = |depth: f32| {
        let t = ((depth - FOG_NEAR as f32) / (FOG_FAR - FOG_NEAR) as f32).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let (near_depth, far_depth) = (depth_at(HALF_HEIGHT as f32), depth_at(-HALF_HEIGHT as f32));
    let slope = (fog_at(far_depth) - fog_at(near_depth)) / (far_depth - near_depth);
    let fog_start = near_depth - fog_at(near_depth) / slope;
    let fog_end = fog_start + 1.0 / slope;

    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: (CAMERA_FOV_DEGREES as f32).to_radians(),
            near: CAMERA_NEAR as f32,
            far: CAMERA_FAR as f32,
            ..default()
        }),
        camera_transform,
        Tonemapping::AcesFitted,
        exposure,
        hemisphere,
        DistanceFog {
            color: color(BACKGROUND_COLOR),
            falloff: FogFalloff::Linear {
                start: fog_start,
                end: fog_end,
            },
            ..default()
        },
        Msaa::Sample4,
        // The page is drawn over this camera's picture.
        IsDefaultUiCamera,
        BattleCamera,
        BattleSceneEntity,
    ));

    for light in [SUN_LIGHT, FILL_LIGHT] {
        let mut entity = commands.spawn((
            DirectionalLight {
                color: color(light.color),
                illuminance: light.intensity as f32,
                shadows_enabled: light.cast_shadow,
                ..default()
            },
            Transform::from_translation(vec3(light.position)).looking_at(Vec3::ZERO, Vec3::Y),
            BattleSceneEntity,
        ));
        if light.cast_shadow {
            // One cascade covering the arena, like the original's single shadow box.
            entity.insert(
                CascadeShadowConfigBuilder {
                    num_cascades: 1,
                    minimum_distance: 1000.0,
                    maximum_distance: CAMERA_FAR as f32,
                    first_cascade_far_bound: CAMERA_FAR as f32,
                    ..default()
                }
                .build(),
            );
            let _ = SUN_SHADOW_BOX;
        }
    }

    let environment: SceneNode =
        serde_json::from_str(ENVIRONMENT_JSON).expect("assets/arena/environment.json is valid");
    spawn_node(
        &mut commands,
        &environment,
        &mut assets,
        &mut meshes,
        &mut materials,
    );
}

fn apply_part(transform: &mut Transform, visibility: &mut Visibility, part: &PartTransform) {
    *transform = self::transform(part.position, part.rotation, part.scale);
    *visibility = if part.visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
}

fn collect_parts(
    entity: Entity,
    children: &Query<&Children>,
    parts: &Query<&RigPart>,
    out: &mut HashMap<String, Entity>,
) {
    if let Ok(part) = parts.get(entity) {
        out.insert(part.0.clone(), entity);
    }
    if let Ok(list) = children.get(entity) {
        for child in list.iter() {
            collect_parts(child, children, parts, out);
        }
    }
}

/// Shows `state`: towers, units, projectiles and effects (the original's `render(state)`).
#[allow(clippy::too_many_arguments)]
pub fn sync_battle_scene(
    state: &GameState,
    scene: &mut BattleSceneState,
    commands: &mut Commands,
    assets: &mut SceneAssets,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    transforms: &mut Query<(&mut Transform, &mut Visibility)>,
    children: &Query<&Children>,
    rig_parts: &Query<&RigPart>,
) {
    // Towers.
    for tower in &state.towers {
        let mut model = create_tower(tower);
        sync_tower(&mut model, tower, state.time);
        let entity = *scene
            .tower_entities
            .entry(tower.id)
            .or_insert_with(|| spawn_node(commands, &model, assets, meshes, materials));
        if let Ok((mut transform, mut visibility)) = transforms.get_mut(entity) {
            *transform = self::transform(model.position, model.rotation, model.scale);
            *visibility = if model.visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
    let live_towers: Vec<u32> = state.towers.iter().map(|tower| tower.id).collect();
    scene.tower_entities.retain(|id, entity| {
        let keep = live_towers.contains(id);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });

    // Units: pose the rigs, then mirror them onto entities.
    let BattleSceneState {
        unit_factory,
        unit_renderer,
        unit_entities,
        ..
    } = scene;
    unit_renderer.sync(&state.units, state.time, unit_factory);
    unit_entities.retain(|id, entities| {
        let keep = unit_renderer.unit_model_identity(*id) == Some(entities.identity.as_str());
        if !keep {
            commands.entity(entities.root).despawn();
        }
        keep
    });
    for (id, rig) in unit_renderer.unit_models() {
        let identity = unit_renderer.unit_model_identity(*id).unwrap_or_default();
        if !unit_entities.contains_key(id) {
            let Some(model) = unit_factory.model(identity) else {
                continue;
            };
            let root = spawn_node(commands, &model.root, assets, meshes, materials);
            unit_entities.insert(
                *id,
                UnitEntities {
                    identity: identity.to_string(),
                    root,
                    parts: HashMap::new(),
                },
            );
        }
        let Some(entities) = unit_entities.get_mut(id) else {
            continue;
        };
        if entities.parts.is_empty() {
            // The children exist one frame after spawning.
            collect_parts(entities.root, children, rig_parts, &mut entities.parts);
        }
        if let Ok((mut transform, mut visibility)) = transforms.get_mut(entities.root) {
            apply_part(&mut transform, &mut visibility, &rig.root);
        }
        for (name, entity) in &entities.parts {
            let (Some(part), Ok((mut transform, mut visibility))) =
                (rig.part(name), transforms.get_mut(*entity))
            else {
                continue;
            };
            apply_part(&mut transform, &mut visibility, part);
        }
    }

    // Projectiles: a glowing ball along a shallow arc from where it was fired to its target.
    let projectile_material =
        assets.material(&MaterialRef::Shared("projectile".to_string()), materials);
    let ball = assets.mesh(
        &Geometry::Sphere {
            radius: 5.0,
            width_segments: 12,
            height_segments: 8,
        },
        meshes,
    );
    for projectile in &state.projectiles {
        let progress = if projectile.duration > 0.0 {
            (projectile.age / projectile.duration).min(1.0).max(0.0)
        } else {
            1.0
        };
        let x = projectile.start_x + (projectile.target_x - projectile.start_x) * progress;
        let y = projectile.start_y + (projectile.target_y - projectile.start_y) * progress;
        let height = 28.0 + (progress * std::f64::consts::PI).sin() * 34.0;
        let position = vec3(world_position(x, y, height));
        let entity = *scene
            .projectile_entities
            .entry(projectile.id)
            .or_insert_with(|| {
                commands
                    .spawn((
                        Mesh3d(ball.clone()),
                        MeshMaterial3d(projectile_material.clone()),
                        Transform::from_translation(position),
                        NotShadowCaster,
                        BattleSceneEntity,
                    ))
                    .id()
            });
        if let Ok((mut transform, _)) = transforms.get_mut(entity) {
            transform.translation = position;
        }
    }
    let live_projectiles: Vec<u32> = state
        .projectiles
        .iter()
        .map(|projectile| projectile.id)
        .collect();
    scene.projectile_entities.retain(|id, entity| {
        let keep = live_projectiles.contains(id);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });

    // Effects: a translucent disc on the ground that grows and is gone when the effect ends.
    for effect in &state.effects {
        let progress = if effect.lifetime > 0.0 {
            (effect.age / effect.lifetime).min(1.0).max(0.0)
        } else {
            1.0
        };
        let radius = (effect.radius * (0.35 + 0.65 * progress)).max(1.0) as f32;
        let position = vec3(world_position(effect.x, effect.y, 9.5));
        let entity = *scene.effect_entities.entry(effect.id).or_insert_with(|| {
            let tint = match effect.side {
                Some(Side::Blue) => "#9fd0ff",
                Some(Side::Red) => "#ffb0a6",
                None => "#fff2c2",
            };
            let material = materials.add(StandardMaterial {
                base_color: color(tint).with_alpha(0.5),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                ..default()
            });
            let disc = assets.mesh(
                &Geometry::Circle {
                    radius: 1.0,
                    segments: 32,
                },
                meshes,
            );
            commands
                .spawn((
                    Mesh3d(disc),
                    MeshMaterial3d(material),
                    Transform::from_translation(position)
                        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                    NotShadowCaster,
                    NotShadowReceiver,
                    BattleSceneEntity,
                ))
                .id()
        });
        if let Ok((mut transform, _)) = transforms.get_mut(entity) {
            transform.translation = position;
            transform.scale = Vec3::splat(radius);
        }
    }
    let live_effects: Vec<u32> = state.effects.iter().map(|effect| effect.id).collect();
    scene.effect_entities.retain(|id, entity| {
        let keep = live_effects.contains(id);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });
}

/// Shows where the selected card would land (`setPreview` / `clearPreview`).
pub fn sync_preview(
    preview: Option<(
        crate::game::types::CardId,
        crate::game::targets::Point,
        Side,
    )>,
    scene: &mut BattleSceneState,
    commands: &mut Commands,
    assets: &mut SceneAssets,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let key = preview.map(|(card_id, point, side)| {
        format!(
            "{}:{}:{}:{}",
            card_id.as_str(),
            point.x,
            point.y,
            side.as_str()
        )
    });
    if key == scene.preview_key {
        return;
    }
    scene.preview_key = key;
    for entity in scene.preview_entities.drain(..) {
        commands.entity(entity).despawn();
    }
    let Some((card_id, point, side)) = preview else {
        return;
    };

    let mut marker = |x: f64, y: f64, radius: f64, segments: u32, hex: &str, opacity: f64| {
        let node = SceneNode {
            position: world_position(x, y, 9.0),
            rotation: [-std::f64::consts::FRAC_PI_2, 0.0, 0.0],
            mesh: Some(crate::battle::render3d::scene_graph::SceneMesh {
                geometry: Geometry::Circle { radius, segments },
                material: MaterialRef::Inline(InlineMaterial {
                    r#type: "Basic".to_string(),
                    color: Some(hex.to_string()),
                    transparent: true,
                    opacity: Some(opacity),
                    roughness: None,
                    metalness: None,
                    emissive: None,
                    emissive_intensity: None,
                    double_side: true,
                    additive: false,
                    flat_shading: false,
                    vertex_colors: false,
                    clearcoat: None,
                    clearcoat_roughness: None,
                    depth_write: Some(false),
                }),
                cast_shadow: false,
                receive_shadow: false,
                instances: Vec::new(),
            }),
            ..SceneNode::default()
        };
        scene
            .preview_entities
            .push(spawn_node(commands, &node, assets, meshes, materials));
    };

    let card = card_by_id(card_id);
    let tint = if side == Side::Blue {
        "#91c9ff"
    } else {
        "#ff958c"
    };
    match card {
        CardDefinition::Spell(spell) => marker(
            point.x,
            point.y,
            spell.effect.radius,
            48,
            spell_preview_color(card_id),
            0.22,
        ),
        CardDefinition::Troop(troop) => {
            for offset in get_formation_offsets(
                troop.count,
                troop.unit.collision.radius,
                direction_for(side),
            ) {
                marker(
                    point.x + offset.x,
                    point.y + offset.y,
                    troop.unit.collision.radius * 0.8,
                    24,
                    tint,
                    0.45,
                );
            }
        }
        CardDefinition::Building(building) => {
            for offset in get_formation_offsets(
                building.count,
                building.unit.collision.radius,
                direction_for(side),
            ) {
                marker(
                    point.x + offset.x,
                    point.y + offset.y,
                    building.unit.collision.radius * 0.8,
                    24,
                    tint,
                    0.45,
                );
            }
        }
    }
}

/// Forgets every animation in progress (`resetAnimations`).
pub fn reset_animations(scene: &mut BattleSceneState) {
    scene.unit_renderer.reset_animations();
}
