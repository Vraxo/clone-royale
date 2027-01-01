//! How a projectile looks, from where it came (`src/battle/render3d/projectilePresentation.ts`).

use crate::game::types::{CardId, ProjectileSource, UnitType};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProjectileVisualStyle {
    Arrow,
    Fire,
    Cannon,
    Fireball,
    Arrows,
}

impl ProjectileVisualStyle {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            ProjectileVisualStyle::Arrow => "arrow",
            ProjectileVisualStyle::Fire => "fire",
            ProjectileVisualStyle::Cannon => "cannon",
            ProjectileVisualStyle::Fireball => "fireball",
            ProjectileVisualStyle::Arrows => "arrows",
        }
    }
}

#[must_use]
pub fn projectile_visual_style(source: &ProjectileSource) -> ProjectileVisualStyle {
    match *source {
        ProjectileSource::Tower { .. } => ProjectileVisualStyle::Arrow,
        ProjectileSource::Spell { card_id } => match card_id {
            CardId::Fireball => ProjectileVisualStyle::Fireball,
            CardId::Arrows => ProjectileVisualStyle::Arrows,
            _ => ProjectileVisualStyle::Arrow,
        },
        ProjectileSource::Unit { unit_type } => match unit_type {
            UnitType::BabyDragon => ProjectileVisualStyle::Fire,
            UnitType::Cannon => ProjectileVisualStyle::Cannon,
            _ => ProjectileVisualStyle::Arrow,
        },
    }
}

#[must_use]
pub fn spell_preview_color(card_id: CardId) -> &'static str {
    if card_id == CardId::Arrows {
        "#e5c47f"
    } else {
        "#ff8b3d"
    }
}
