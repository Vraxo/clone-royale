//! Keys under which the renderer reuses meshes (`src/battle/render3d/renderIdentity.ts`).

use crate::game::math::number_to_string;
use crate::game::types::{Effect, Projectile, ProjectileSource, Side, TowerKind, Unit};

#[must_use]
pub fn unit_render_identity(unit: &Unit) -> String {
    format!(
        "{}:{}:{}",
        unit.kind.as_str(),
        unit.r#type.as_str(),
        unit.side.as_str()
    )
}

#[must_use]
pub fn projectile_source_identity(source: &ProjectileSource, side: Side) -> String {
    let source = match *source {
        ProjectileSource::Unit { unit_type } => unit_type.as_str().to_string(),
        ProjectileSource::Spell { card_id } => card_id.as_str().to_string(),
        ProjectileSource::Tower { tower_kind } => {
            format!(
                "tower-{}",
                if tower_kind == TowerKind::King {
                    "king"
                } else {
                    "princess"
                }
            )
        }
    };
    format!("{}:{}", source, side.as_str())
}

#[must_use]
pub fn projectile_render_identity(projectile: &Projectile) -> String {
    projectile_source_identity(&projectile.source, projectile.side)
}

#[must_use]
pub fn effect_render_identity(effect: &Effect) -> String {
    format!(
        "{}:{}:{}",
        effect.style.as_str(),
        effect.side.map_or("none", Side::as_str),
        number_to_string(effect.radius)
    )
}
