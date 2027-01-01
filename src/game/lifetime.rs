use super::types::Unit;

pub fn update_unit_lifetime(unit: &mut Unit, dt: f64) -> bool {
    let Some(lifetime) = unit.lifetime.as_mut() else {
        return false;
    };

    lifetime.elapsed += dt;
    if lifetime.duration <= 0.0 || lifetime.elapsed < lifetime.duration {
        return false;
    }

    unit.health.hp = 0.0;
    true
}
