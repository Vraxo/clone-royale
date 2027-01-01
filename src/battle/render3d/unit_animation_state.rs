//! What the renderer remembers about each unit between frames
//! (`src/battle/render3d/unitAnimationState.ts`): a running attack animation
//! and whether the unit moved a moment ago.

use std::collections::HashMap;

use crate::game::types::{GameEvent, Unit};

const ATTACK_ANIMATION_SECONDS: f64 = 0.32;
const MOVEMENT_ANIMATION_GRACE_SECONDS: f64 = 0.12;
const MOVEMENT_THRESHOLD_SQUARED: f64 = 0.01;
const FULL_TURN: f64 = std::f64::consts::PI * 2.0;

/// The part of a unit this module looks at: its id and position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitPosition {
    pub id: u32,
    pub x: f64,
    pub y: f64,
}

impl From<&Unit> for UnitPosition {
    fn from(unit: &Unit) -> UnitPosition {
        UnitPosition {
            id: unit.id,
            x: unit.transform.x,
            y: unit.transform.y,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct UnitAnimationState {
    attack_ends_at: HashMap<u32, f64>,
    previous_positions: HashMap<u32, (f64, f64)>,
    last_moved_at: HashMap<u32, f64>,
}

impl UnitAnimationState {
    #[must_use]
    pub fn new() -> UnitAnimationState {
        UnitAnimationState::default()
    }

    pub fn consume(&mut self, events: &[GameEvent], time: f64) {
        for event in events {
            if let GameEvent::UnitAttacked { unit_id, .. } = *event {
                self.attack_ends_at
                    .insert(unit_id, time + ATTACK_ANIMATION_SECONDS);
            }
        }
    }

    pub fn sync(&mut self, units: &[UnitPosition], time: f64) {
        for unit in units {
            if let Some(previous) = self.previous_positions.get(&unit.id) {
                let dx = unit.x - previous.0;
                let dy = unit.y - previous.1;
                if dx * dx + dy * dy > MOVEMENT_THRESHOLD_SQUARED {
                    self.last_moved_at.insert(unit.id, time);
                }
            }
            self.previous_positions.insert(unit.id, (unit.x, unit.y));
        }

        let is_active = |unit_id: &u32| units.iter().any(|unit| unit.id == *unit_id);
        self.attack_ends_at
            .retain(|unit_id, end_time| is_active(unit_id) && *end_time > time);
        self.previous_positions
            .retain(|unit_id, _| is_active(unit_id));
        self.last_moved_at.retain(|unit_id, _| is_active(unit_id));
    }

    #[must_use]
    pub fn is_moving(&self, unit_id: u32, time: f64) -> bool {
        self.last_moved_at
            .get(&unit_id)
            .is_some_and(|last_moved| time - last_moved <= MOVEMENT_ANIMATION_GRACE_SECONDS)
    }

    /// A phase offset in `[0, 2π)` that is always the same for the same unit, so
    /// that units of one kind do not bob in step.
    #[must_use]
    pub fn animation_offset(&self, unit_id: u32) -> f64 {
        let mut value = (unit_id ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b);
        value = (value ^ (value >> 13)).wrapping_mul(0xc2b2_ae35);
        value ^= value >> 16;
        f64::from(value) / 4_294_967_296.0 * FULL_TURN
    }

    #[must_use]
    pub fn attack_remaining(&self, unit_id: u32, time: f64) -> f64 {
        (self.attack_ends_at.get(&unit_id).copied().unwrap_or(time) - time).max(0.0)
    }

    pub fn reset(&mut self) {
        self.attack_ends_at.clear();
        self.previous_positions.clear();
        self.last_moved_at.clear();
    }
}
