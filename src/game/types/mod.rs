//! Shared data types for the battle core, one file per TypeScript type module
//! (`src/game/types/*.ts`). Field and variant names follow the original; the
//! serde attributes reproduce its JSON shapes exactly.

mod building_card_definition;
mod card_definition;
mod card_definition_base;
mod card_id;
mod effect;
mod game_event;
mod game_log_event;
mod game_state;
mod lane;
mod projectile;
mod projectile_source;
mod scheduled_game_event;
mod side;
mod side_state;
mod spell_card_definition;
mod tower;
mod troop_card_definition;
mod unit;
mod unit_attack;
mod unit_card_definition;
mod unit_definition;

pub use building_card_definition::BuildingCardDefinition;
pub use card_definition::{CardCategory, CardDefinition};
pub use card_definition_base::CardDefinitionBase;
pub use card_id::CardId;
pub use effect::{Effect, EffectStyle};
pub use game_event::{GameEvent, TargetKind};
pub use game_log_event::{GameLogEvent, MatchEndReason};
pub use game_state::{GameState, MatchPhase, Winner};
pub use lane::{Lane, LaneRecord};
pub use projectile::Projectile;
pub use projectile_source::ProjectileSource;
pub use scheduled_game_event::ScheduledGameEvent;
pub use side::{Side, SideRecord};
pub use side_state::SideState;
pub use spell_card_definition::{
    SpellCardDefinition, SpellEffectDefinition, SpellProjectileDefinition,
};
pub use tower::{Tower, TowerKind, TowerLane};
pub use troop_card_definition::TroopCardDefinition;
pub use unit::{
    Unit, UnitCollision, UnitCombat, UnitDeployment, UnitHealth, UnitKind, UnitLifetime,
    UnitMovement, UnitTargeting, UnitTransform, UnitType,
};
pub use unit_attack::UnitAttack;
pub use unit_card_definition::UnitCardDefinition;
pub use unit_definition::{
    FormationPattern, MovableUnitDefinition, StationaryUnitDefinition, UnitCollisionDefinition,
    UnitCombatDefinition, UnitDefinition, UnitFormationDefinition, UnitHealthDefinition,
    UnitIdentityDefinition, UnitLifetimeDefinition, UnitMovementDefinition,
    UnitTargetingDefinition,
};
