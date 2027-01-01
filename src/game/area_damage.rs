use super::health::damage_target;
use super::targets::{distance_between, has_appeared, is_live_unit, target_radius, Point};
use super::types::{GameState, Side};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AreaDamage {
    /// Attacker side; friendly units and towers are never hit.
    pub side: Side,
    pub x: f64,
    pub y: f64,
    /// Reach measured from the impact point to each target's edge.
    pub radius: f64,
    pub unit_damage: f64,
    pub tower_damage: f64,
    /// Melee splash cannot reach flying troops.
    pub skip_air_troops: bool,
    /// When set, surviving units and towers are stunned for this long.
    pub stun_duration: Option<f64>,
}

/// Applies damage to every enemy unit and tower within reach of an impact point.
pub fn apply_area_damage(state: &mut GameState, area: AreaDamage) {
    let AreaDamage {
        side, x, y, radius, ..
    } = area;
    let impact = Point { x, y };

    for index in 0..state.units.len() {
        let unit = &state.units[index];
        if unit.side == side || !is_live_unit(unit) || !has_appeared(unit) {
            continue;
        }
        if area.skip_air_troops && unit.is_air_troop() {
            continue;
        }
        if distance_between(impact, unit.transform) > radius + target_radius(unit) {
            continue;
        }

        let unit_id = unit.id;
        damage_target(state, unit_id, area.unit_damage);
        if let Some(stun_duration) = area.stun_duration {
            let unit = &mut state.units[index];
            if is_live_unit(unit) {
                unit.stun_remaining = Some(unit.stun_remaining.unwrap_or(0.0).max(stun_duration));
            }
        }
    }

    for index in 0..state.towers.len() {
        let tower = &state.towers[index];
        if tower.side == side || tower.hp <= 0.0 {
            continue;
        }
        if distance_between(impact, tower) > radius + tower.radius {
            continue;
        }

        let tower_id = tower.id;
        damage_target(state, tower_id, area.tower_damage);
        if let Some(stun_duration) = area.stun_duration {
            let tower = &mut state.towers[index];
            if tower.hp > 0.0 {
                tower.stun_remaining = Some(tower.stun_remaining.unwrap_or(0.0).max(stun_duration));
            }
        }
    }
}
