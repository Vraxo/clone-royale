use serde::{Deserialize, Serialize};

/// `{ type: "melee" } | { type: "projectile"; speed: number }`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum UnitAttack {
    Melee,
    Projectile { speed: f64 },
}
