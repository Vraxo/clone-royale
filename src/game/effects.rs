use super::types::{Effect, EffectStyle, GameState, Side};

/// An effect before it is given an id and an age (`Omit<Effect, "id" | "age">`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewEffect {
    pub x: f64,
    pub y: f64,
    pub lifetime: f64,
    pub radius: f64,
    pub style: EffectStyle,
    pub side: Option<Side>,
}

pub fn spawn_effect(state: &mut GameState, effect: NewEffect) {
    let id = state.next_id;
    state.next_id += 1;
    state.effects.push(Effect {
        id,
        age: 0.0,
        x: effect.x,
        y: effect.y,
        lifetime: effect.lifetime,
        radius: effect.radius,
        style: effect.style,
        side: effect.side,
    });
}

pub fn update_effects(state: &mut GameState, dt: f64) {
    for effect in &mut state.effects {
        effect.age += dt;
    }

    state.effects.retain(|effect| effect.age < effect.lifetime);
}
