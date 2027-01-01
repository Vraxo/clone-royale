use super::area_damage::{apply_area_damage, AreaDamage};
use super::effects::{spawn_effect, NewEffect};
use super::math::round;
use super::types::{CardId, EffectStyle, GameEvent, GameState, Side};

#[allow(clippy::too_many_arguments)]
pub fn resolve_zap(
    state: &mut GameState,
    side: Side,
    x: f64,
    y: f64,
    damage: f64,
    radius: f64,
    stun_duration: f64,
    tower_damage_multiplier: f64,
) {
    apply_area_damage(
        state,
        AreaDamage {
            side,
            x,
            y,
            radius,
            unit_damage: damage,
            tower_damage: round(damage * tower_damage_multiplier),
            skip_air_troops: false,
            stun_duration: Some(stun_duration),
        },
    );

    state.simulation_events.push(GameEvent::SpellResolved {
        spell: CardId::Zap,
        side,
    });
    spawn_effect(
        state,
        NewEffect {
            x,
            y,
            lifetime: 0.42,
            radius,
            side: Some(side),
            style: EffectStyle::Zap,
        },
    );
}
