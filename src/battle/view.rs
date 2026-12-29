//! Field rendering. Each frame the battlefield is redrawn from `GameState`:
//! the view owns visual resources and transforms, and never decides outcomes.
//! Shapes use shared unit meshes scaled per entity, and materials are cached per colour.

use std::collections::HashMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::sprite::{ColorMaterial, Mesh2d, MeshMaterial2d};
use bevy::window::PrimaryWindow;

use super::input::pointer_field_point;
use super::{field_to_world, Battle};
use crate::game::{
    card_def, formation_offsets, lane_x, snap_to_arena_tile, BRIDGE_HALF_WIDTH, CardId, CardKind,
    CardDef, Effect, EffectStyle, Lane, Projectile, ProjectileSource, Side, Tower, TowerKind, Unit,
    UnitType, FIELD_HEIGHT, FIELD_WIDTH, RIVER_BOTTOM, RIVER_TOP,
};

type Rgba = [f32; 4];

const Z_GRASS: f32 = 0.0;
const Z_RIVER: f32 = 1.0;
const Z_BRIDGE: f32 = 2.0;
const Z_TOWER: f32 = 3.0;
const Z_BUILDING: f32 = 4.0;
const Z_UNIT: f32 = 5.0;
const Z_PROJECTILE: f32 = 6.0;
const Z_EFFECT: f32 = 7.0;
const Z_PREVIEW: f32 = 8.0;
const Z_BAR: f32 = 0.3;

const GRASS: Rgba = [0.33, 0.58, 0.28, 1.0];
const RIVER: Rgba = [0.2, 0.5, 0.86, 1.0];
const BRIDGE: Rgba = [0.55, 0.4, 0.25, 1.0];
const RUBBLE: Rgba = [0.35, 0.35, 0.36, 0.6];
const KEEP_ACCENT: Rgba = [1.0, 0.82, 0.3, 1.0];
const WATCHTOWER_ACCENT: Rgba = [0.92, 0.92, 0.94, 1.0];
const STUNNED: Rgba = [1.0, 0.95, 0.35, 1.0];
const PREVIEW_OK: Rgba = [0.3, 1.0, 0.4, 0.35];
const PREVIEW_BAD: Rgba = [1.0, 0.3, 0.3, 0.35];

/// Shared unit circle and unit square; entities scale these to their size.
#[derive(Resource)]
pub struct ShapeMeshes {
    circle: Handle<Mesh>,
    square: Handle<Mesh>,
}

/// One material per distinct colour, reused across frames.
#[derive(Resource, Default)]
pub struct ColorCache {
    materials: HashMap<[u8; 4], Handle<ColorMaterial>>,
}

impl ColorCache {
    fn get(&mut self, materials: &mut Assets<ColorMaterial>, color: Rgba) -> Handle<ColorMaterial> {
        let key = color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        self.materials
            .entry(key)
            .or_insert_with(|| materials.add(ColorMaterial::from_color(Color::srgba(
                color[0], color[1], color[2], color[3],
            ))))
            .clone()
    }
}

/// Marks entities that are rebuilt every frame.
#[derive(Component)]
pub struct Visual;

#[derive(SystemParam)]
pub struct Painter<'w, 's> {
    commands: Commands<'w, 's>,
    old: Query<'w, 's, Entity, With<Visual>>,
    shapes: Res<'w, ShapeMeshes>,
    cache: ResMut<'w, ColorCache>,
    materials: ResMut<'w, Assets<ColorMaterial>>,
}

impl Painter<'_, '_> {
    fn clear(&mut self) {
        for entity in self.old.iter() {
            self.commands.entity(entity).despawn();
        }
    }

    fn spawn_shape(&mut self, mesh: Handle<Mesh>, center: Vec2, scale: Vec2, z: f32, color: Rgba) {
        let material = self.cache.get(&mut self.materials, color);
        self.commands.spawn((
            Visual,
            Mesh2d(mesh),
            MeshMaterial2d(material),
            Transform::from_xyz(center.x, center.y, z).with_scale(scale.extend(1.0)),
        ));
    }

    /// Filled circle at field coordinates.
    fn circle(&mut self, x: f64, y: f64, radius: f64, z: f32, color: Rgba) {
        let mesh = self.shapes.circle.clone();
        let size = radius.max(0.5) as f32;
        self.spawn_shape(mesh, field_to_world(x, y), Vec2::splat(size), z, color);
    }

    /// Filled rectangle centred on field coordinates.
    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64, z: f32, color: Rgba) {
        let mesh = self.shapes.square.clone();
        self.spawn_shape(
            mesh,
            field_to_world(x, y),
            Vec2::new(width as f32, height as f32),
            z,
            color,
        );
    }

    fn health_bar(&mut self, x: f64, y: f64, width: f64, fraction: f64) {
        let fraction = fraction.clamp(0.0, 1.0);
        self.rect(x, y, width, 4.0, Z_BAR, [0.12, 0.02, 0.02, 0.9]);
        if fraction > 0.0 {
            let fill_width = width * fraction;
            let center_x = x - width / 2.0 + fill_width / 2.0;
            let color = if fraction > 0.5 {
                [0.3, 0.9, 0.3, 1.0]
            } else if fraction > 0.25 {
                [0.95, 0.8, 0.2, 1.0]
            } else {
                [0.95, 0.25, 0.2, 1.0]
            };
            self.rect(center_x, y, fill_width, 4.0, Z_BAR + 0.01, color);
        }
    }
}

pub fn setup_shapes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(ShapeMeshes {
        circle: meshes.add(Circle::new(1.0)),
        square: meshes.add(Rectangle::new(1.0, 1.0)),
    });
}

pub fn draw_field(
    mut painter: Painter<'_, '_>,
    battle: Res<Battle>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
) {
    painter.clear();
    draw_arena(&mut painter);

    let game = &battle.game;
    for tower in &game.towers {
        draw_tower(&mut painter, tower);
    }
    for unit in &game.units {
        if unit.hp > 0.0 {
            draw_unit(&mut painter, unit);
        }
    }
    for projectile in &game.projectiles {
        draw_projectile(&mut painter, projectile);
    }
    for effect in &game.effects {
        draw_effect(&mut painter, effect);
    }

    if let Some(card_id) = battle.selected {
        if battle.is_live() {
            if let Some((x, y)) = pointer_field_point(&windows, &cameras) {
                draw_placement_preview(&mut painter, &battle, card_id, x, y);
            }
        }
    }
}

fn draw_arena(painter: &mut Painter<'_, '_>) {
    let river_center = (RIVER_TOP + RIVER_BOTTOM) / 2.0;
    let river_height = RIVER_BOTTOM - RIVER_TOP;

    painter.rect(FIELD_WIDTH / 2.0, FIELD_HEIGHT / 2.0, FIELD_WIDTH, FIELD_HEIGHT, Z_GRASS, GRASS);
    painter.rect(FIELD_WIDTH / 2.0, river_center, FIELD_WIDTH, river_height, Z_RIVER, RIVER);
    for lane in [Lane::Left, Lane::Right] {
        painter.rect(
            lane_x(lane),
            river_center,
            BRIDGE_HALF_WIDTH * 2.0,
            river_height,
            Z_BRIDGE,
            BRIDGE,
        );
    }
}

fn team_color(side: Side) -> Rgba {
    match side {
        Side::Blue => [0.2, 0.5, 1.0, 1.0],
        Side::Red => [1.0, 0.33, 0.28, 1.0],
    }
}

fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
    [color[0], color[1], color[2], color[3] * alpha]
}

fn unit_color(unit_type: UnitType) -> Rgba {
    match unit_type {
        UnitType::Bulwark => [0.95, 0.75, 0.35, 1.0],
        UnitType::Slinger => [0.85, 0.95, 0.55, 1.0],
        UnitType::Hammerwright => [0.6, 0.85, 1.0, 1.0],
        UnitType::Wyrmling => [0.95, 0.55, 0.95, 1.0],
        UnitType::Boneling => [0.92, 0.92, 0.92, 1.0],
        UnitType::Turret => [0.4, 0.4, 0.45, 1.0],
        UnitType::Vanguard => [0.72, 0.78, 0.85, 1.0],
        UnitType::Whirlblade => [1.0, 0.62, 0.35, 1.0],
    }
}

fn effect_color(style: EffectStyle) -> Rgba {
    match style {
        EffectStyle::Hit | EffectStyle::Slash => [1.0, 1.0, 1.0, 1.0],
        EffectStyle::Blunt => [0.9, 0.6, 0.3, 1.0],
        EffectStyle::Spin => [1.0, 0.8, 0.3, 1.0],
        EffectStyle::ArrowImpact => [1.0, 1.0, 0.6, 1.0],
        EffectStyle::TurretImpact => [0.6, 0.6, 0.6, 1.0],
        EffectStyle::Explosion => [1.0, 0.5, 0.1, 1.0],
        EffectStyle::Blaze => [1.0, 0.45, 0.1, 1.0],
        EffectStyle::Darts => [0.9, 0.9, 0.5, 1.0],
        EffectStyle::Deployment => [0.6, 1.0, 0.8, 1.0],
        EffectStyle::Jolt => [0.7, 0.9, 1.0, 1.0],
        EffectStyle::Death => [0.2, 0.2, 0.2, 1.0],
    }
}

fn draw_tower(painter: &mut Painter<'_, '_>, tower: &Tower) {
    let size = tower.radius * 2.0;
    if tower.hp <= 0.0 {
        painter.rect(tower.x, tower.y, size, size, Z_TOWER, RUBBLE);
        return;
    }

    painter.rect(tower.x, tower.y, size, size, Z_TOWER, team_color(tower.side));
    let accent = if tower.kind == TowerKind::Keep {
        KEEP_ACCENT
    } else {
        WATCHTOWER_ACCENT
    };
    painter.rect(tower.x, tower.y, size * 0.5, size * 0.5, Z_TOWER + 0.1, accent);

    if tower.hp < tower.max_hp {
        painter.health_bar(
            tower.x,
            tower.y - tower.radius - 10.0,
            size + 10.0,
            tower.hp / tower.max_hp,
        );
    }
}

fn draw_unit(painter: &mut Painter<'_, '_>, unit: &Unit) {
    let spawning = unit.appearance_delay > 0.0 || unit.deploy_remaining > 0.0;
    let alpha = if spawning { 0.45 } else { 1.0 };
    let z = if unit.is_building { Z_BUILDING } else { Z_UNIT };
    let inner = if unit.stun_remaining > 0.0 {
        STUNNED
    } else {
        unit_color(unit.unit_type)
    };

    painter.circle(unit.x, unit.y, unit.radius, z, with_alpha(team_color(unit.side), alpha));
    painter.circle(unit.x, unit.y, unit.radius * 0.6, z + 0.1, with_alpha(inner, alpha));

    if !spawning && unit.hp < unit.max_hp {
        painter.health_bar(
            unit.x,
            unit.y - unit.radius - 6.0,
            (unit.radius * 2.2).max(16.0),
            unit.hp / unit.max_hp,
        );
    }
}

fn draw_projectile(painter: &mut Painter<'_, '_>, projectile: &Projectile) {
    let progress = (projectile.age / projectile.duration.max(1e-9)).clamp(0.0, 1.0);
    let x = projectile.start_x + (projectile.target_x - projectile.start_x) * progress;
    let y = projectile.start_y + (projectile.target_y - projectile.start_y) * progress;

    let (color, size) = match projectile.source {
        ProjectileSource::Unit(unit_type) => (unit_color(unit_type), 4.0),
        ProjectileSource::Spell(CardId::BlazeOrb) => ([1.0, 0.5, 0.15, 1.0], 8.0),
        ProjectileSource::Spell(CardId::RainOfDarts) => ([0.95, 0.9, 0.5, 1.0], 8.0),
        ProjectileSource::Spell(_) => ([0.8, 0.9, 1.0, 1.0], 8.0),
        ProjectileSource::Tower(_) => ([1.0, 1.0, 1.0, 1.0], 4.5),
    };
    painter.circle(x, y, size, Z_PROJECTILE, color);
}

fn draw_effect(painter: &mut Painter<'_, '_>, effect: &Effect) {
    let progress = (effect.age / effect.lifetime.max(1e-9)).clamp(0.0, 1.0);
    let alpha = ((1.0 - progress) * 0.5) as f32;
    let radius = effect.radius * (0.55 + 0.45 * progress);
    painter.circle(
        effect.x,
        effect.y,
        radius,
        Z_EFFECT,
        with_alpha(effect_color(effect.style), alpha),
    );
}

/// Ghost of the card under the cursor, snapped to the arena grid and tinted by legality.
/// Uses the same formation layout as the simulation's spawns.
fn draw_placement_preview(
    painter: &mut Painter<'_, '_>,
    battle: &Battle,
    card_id: CardId,
    cursor_x: f64,
    cursor_y: f64,
) {
    let (x, y) = snap_to_arena_tile(cursor_x, cursor_y);
    let valid = battle.game.can_place_card(Side::Blue, card_id, x, y);
    let tint = if valid { PREVIEW_OK } else { PREVIEW_BAD };
    let card: CardDef = card_def(card_id);

    match card.kind {
        CardKind::Spell(spell) => painter.circle(x, y, spell.radius, Z_PREVIEW, tint),
        CardKind::Troop(unit) | CardKind::Building(unit) => {
            for (offset_x, offset_y) in formation_offsets(card.count, unit.radius, Side::Blue.direction()) {
                painter.circle(x + offset_x, y + offset_y, unit.radius, Z_PREVIEW, tint);
            }
        }
    }
}
