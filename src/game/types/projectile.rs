use serde::{Deserialize, Serialize};

use super::projectile_source::ProjectileSource;
use super::side::Side;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Projectile {
    pub id: u32,
    pub side: Side,
    pub source: ProjectileSource,
    pub start_x: f64,
    pub start_y: f64,
    pub target_id: Option<u32>,
    pub target_x: f64,
    pub target_y: f64,
    pub age: f64,
    pub duration: f64,
    pub damage: f64,
    pub splash_radius: f64,
    pub tower_damage_multiplier: f64,
}
