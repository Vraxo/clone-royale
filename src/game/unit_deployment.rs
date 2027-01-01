use super::effects::{spawn_effect, NewEffect};
use super::types::{EffectStyle, GameEvent, GameState, Unit};

/// Advances a unit's deployment. Returns `true` while the unit is still
/// landing or deploying and therefore cannot act this step.
pub fn update_unit_deployment(state: &mut GameState, unit: &mut Unit, dt: f64) -> bool {
    let appearance_delay = unit.deployment.appearance_delay;
    if appearance_delay > 0.0 {
        let remaining = (appearance_delay - dt).max(0.0);
        unit.deployment.appearance_delay = remaining;
        if remaining <= 0.0 {
            state.simulation_events.push(GameEvent::UnitDeployed {
                unit_id: unit.id,
                unit_type: unit.r#type,
                side: unit.side,
            });

            spawn_effect(
                state,
                NewEffect {
                    x: unit.transform.x,
                    y: unit.transform.y,
                    lifetime: 0.62,
                    radius: (unit.collision.radius * 2.2).max(22.0),
                    style: EffectStyle::Deployment,
                    side: Some(unit.side),
                },
            );
        }

        return true;
    }

    let remaining = unit.deployment.remaining;
    if remaining <= 0.0 {
        return false;
    }

    unit.deployment.remaining = (remaining - dt).max(0.0);
    true
}
