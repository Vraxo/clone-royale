use serde::{Deserialize, Serialize};

use super::card_id::CardId;
use super::tower::TowerKind;
use super::unit::UnitType;

/// What launched a projectile. Renderers map this to a visual; the core never does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum ProjectileSource {
    Unit { unit_type: UnitType },
    Spell { card_id: CardId },
    Tower { tower_kind: TowerKind },
}
