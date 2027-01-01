use super::types::{GameEvent, Unit, UnitType};

fn step_interval(unit_type: UnitType) -> Option<f64> {
    match unit_type {
        UnitType::Knight => Some(0.56),
        UnitType::Valkyrie => Some(0.58),
        UnitType::MiniPekka => Some(0.42),
        UnitType::Giant => Some(0.62),
        UnitType::Skeleton => Some(0.5),
        UnitType::Archer => Some(0.48),
        UnitType::BabyDragon => Some(0.58),
        UnitType::Cannon => None,
    }
}

pub fn update_unit_movement_events(
    unit: &mut Unit,
    is_moving: bool,
    events: &mut Vec<GameEvent>,
    dt: f64,
) {
    let Some(interval) = step_interval(unit.r#type) else {
        return;
    };
    let (unit_id, unit_type, side) = (unit.id, unit.r#type, unit.side);
    let Some(movement) = unit.movement.as_mut() else {
        return;
    };

    if is_moving {
        let step_cooldown = movement.step_cooldown.unwrap_or(0.0) - dt;
        movement.step_cooldown = Some(step_cooldown);
        if step_cooldown <= 0.0 {
            events.push(GameEvent::UnitStepped {
                unit_id,
                unit_type,
                side,
            });
            movement.step_cooldown = Some(interval);
        }
    } else {
        movement.step_cooldown = Some(movement.step_cooldown.unwrap_or(0.12).min(0.12));
    }
}
