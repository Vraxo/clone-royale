//! Deterministic battle core. No rendering, input, or I/O lives here: the
//! front end reads `GameState` and forwards player intent through `play_card`.
//!
//! Module map (TypeScript original in parentheses):
//! - `types`, `constants`, `cards`, `formation`: data and rules (`types/*`, `state.ts`, `cards.ts`, `formation.ts`)
//! - `targeting`, `movement`, `collision`: spatial queries and motion (`targeting.ts`, `movement.ts`, `collision.ts`)
//! - `combat`, `tower_combat`, `health`, `projectiles`: fighting (`combat.ts`, `towerCombat.ts`, `health.ts`, `projectiles.ts`)
//! - `deployment`, `placement`: playing cards (`deployment.ts`, `placement.ts`)
//! - `bot`: the AI opponent (`bot.ts`)
//! - `simulation`: match loop, phases, and win conditions (`simulation.ts`)
//! - `history`, `replay`: rewind and replays (`history.ts`, `replay*.ts`)

pub mod bot;
pub mod cards;
pub mod collision;
pub mod combat;
pub mod constants;
pub mod deployment;
pub mod formation;
pub mod health;
pub mod history;
pub mod movement;
pub mod placement;
pub mod projectiles;
pub mod replay;
pub mod simulation;
pub mod state;
pub mod targeting;
pub mod tower_combat;
pub mod types;

pub use bot::{choose_bot_action, BotDecision};
pub use cards::{card_def, CardDef, CardKind, SpellEffect, UnitDef, STARTER_DECK};
pub use constants::*;
pub use deployment::{play_card, Play};
pub use formation::{formation_offsets, FormationOffset};
pub use history::GameHistory;
pub use placement::{can_place_card, ground_deployment_zones, DeploymentZone};
pub use replay::{BattleReplay, ReplayAction, ReplayMode, ReplayPlayer, ReplayRecorder};
pub use simulation::{create_game, crown_count, hud_crown_count, step_game, DEFAULT_SEED};
pub use state::GameState;
pub use types::*;
