//! Step-back history (`src/game/history.ts`): keeps the last 30 seconds of
//! snapshots so the player can rewind a live battle.

use std::collections::VecDeque;

use super::constants::SIMULATION_STEP;
use super::state::GameState;

pub const HISTORY_SECONDS: f64 = 30.0;

#[must_use]
pub fn max_history_steps() -> usize {
    (HISTORY_SECONDS / SIMULATION_STEP).ceil() as usize
}

#[derive(Clone, Debug)]
pub struct GameHistory {
    snapshots: VecDeque<GameState>,
    max_steps: usize,
}

impl GameHistory {
    #[must_use]
    pub fn new(initial: &GameState) -> GameHistory {
        let mut snapshots = VecDeque::new();
        snapshots.push_back(initial.clone());
        GameHistory {
            snapshots,
            max_steps: max_history_steps(),
        }
    }

    #[must_use]
    pub fn can_step_back(&self) -> bool {
        self.snapshots.len() > 1
    }

    pub fn record(&mut self, state: &GameState) {
        self.snapshots.push_back(state.clone());
        while self.snapshots.len() > self.max_steps + 1 {
            self.snapshots.pop_front();
        }
    }

    pub fn reset(&mut self, state: &GameState) {
        self.snapshots.clear();
        self.snapshots.push_back(state.clone());
    }

    /// Drops the newest snapshot and returns a copy of the one before it.
    pub fn step_back(&mut self) -> Option<GameState> {
        if self.snapshots.len() <= 1 {
            return None;
        }
        self.snapshots.pop_back();
        self.snapshots.back().cloned()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }
}
