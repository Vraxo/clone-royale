use std::collections::VecDeque;

use super::state::SIMULATION_STEP;
use super::types::GameState;

const HISTORY_SECONDS: f64 = 30.0;

fn max_history_steps() -> usize {
    (HISTORY_SECONDS / SIMULATION_STEP).ceil() as usize
}

/// A rolling window of state snapshots that lets the developer tools step the
/// simulation backwards (the last 30 seconds).
#[derive(Clone, Debug)]
pub struct GameHistory {
    snapshots: VecDeque<GameState>,
}

impl GameHistory {
    #[must_use]
    pub fn can_step_back(&self) -> bool {
        self.snapshots.len() > 1
    }

    pub fn record(&mut self, state: &GameState) {
        self.snapshots.push_back(state.clone());

        if self.snapshots.len() > max_history_steps() + 1 {
            self.snapshots.pop_front();
        }
    }

    pub fn reset(&mut self, state: &GameState) {
        self.snapshots.clear();
        self.snapshots.push_back(state.clone());
    }

    pub fn step_back(&mut self) -> Option<GameState> {
        if self.snapshots.len() <= 1 {
            return None;
        }

        self.snapshots.pop_back();
        self.snapshots.back().cloned()
    }
}

#[must_use]
pub fn create_game_history(initial_state: &GameState) -> GameHistory {
    let mut snapshots = VecDeque::new();
    snapshots.push_back(initial_state.clone());
    GameHistory { snapshots }
}
