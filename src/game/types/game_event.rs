use serde::{Deserialize, Serialize};

use super::card_id::CardId;
use super::game_state::{MatchPhase, Winner};
use super::side::Side;
use super::tower::TowerKind;
use super::unit::UnitType;

/// `"unit" | "tower"` in the `projectile-hit` event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    Unit,
    Tower,
}

/// Semantic facts emitted during one simulation step. Hosts translate these
/// into sound, animation or HUD feedback; the core never does.
///
/// Variant and field names are the TypeScript `GameEvent` union's `type` tags
/// and properties (`"unit-deployed"` → `UnitDeployed`, `unitId` → `unit_id`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum GameEvent {
    UnitDeployed {
        unit_id: u32,
        unit_type: UnitType,
        side: Side,
    },
    UnitAttacked {
        unit_id: u32,
        unit_type: UnitType,
        side: Side,
    },
    UnitAttackImpact {
        unit_id: u32,
        unit_type: UnitType,
        side: Side,
    },
    UnitDied {
        unit_id: u32,
        unit_type: UnitType,
        side: Side,
    },
    UnitStepped {
        unit_id: u32,
        unit_type: UnitType,
        side: Side,
    },
    SpellCast {
        card_id: CardId,
        side: Side,
    },
    /// `spell` is always `"zap"`.
    SpellResolved {
        spell: CardId,
        side: Side,
    },
    /// `spell` is always `"fireball"`.
    SpellExploded {
        spell: CardId,
        side: Side,
    },
    /// `spell` is always `"arrows"`; `volley_index` is 0, 1 or 2.
    ProjectileVolleyLanded {
        spell: CardId,
        volley_index: u8,
    },
    ProjectileHit {
        target_kind: TargetKind,
        side: Side,
    },
    TowerAttacked {
        tower_id: u32,
        tower_kind: TowerKind,
        side: Side,
    },
    TowerActivated {
        tower_id: u32,
        side: Side,
    },
    TowerDestroyed {
        tower_id: u32,
        tower_kind: TowerKind,
        side: Side,
    },
    /// `phase` is `"overtime"` or `"tiebreaker"`.
    MatchPhaseChanged {
        phase: MatchPhase,
    },
    MatchEnded {
        winner: Winner,
    },
    /// `seconds` counts 10 down to 1.
    CountdownStarted {
        seconds: u8,
    },
    /// `multiplier` is 2 or 3.
    ElixirBoostStarted {
        multiplier: u8,
    },
}
