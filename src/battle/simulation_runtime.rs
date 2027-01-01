//! A battle with nobody watching (`src/battle/simulationRuntime.ts`).

use crate::game::simulation::{create_game, step_game};
use crate::game::state::SIMULATION_STEP;
use crate::game::types::{GameState, Side};

pub struct SimulationRuntime {
    current_state: GameState,
}

impl SimulationRuntime {
    /// `seed` defaults to 20261116.
    #[must_use]
    pub fn new(seed: Option<u32>) -> SimulationRuntime {
        SimulationRuntime {
            current_state: create_game(Some(seed.unwrap_or(20_261_116))),
        }
    }

    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.current_state
    }

    pub fn reset(&mut self, seed: u32) {
        self.current_state = create_game(Some(seed));
    }

    pub fn step(&mut self, delta_seconds: f64, bot_side: Option<Side>) {
        step_game(&mut self.current_state, delta_seconds, bot_side, false);
    }

    /// Steps until the battle ends or `max_steps` (default: 30 minutes of steps)
    /// have run. Returns the number of steps taken.
    pub fn run_to_completion(&mut self, bot_side: Option<Side>, max_steps: Option<u32>) -> u32 {
        let max_steps = max_steps.unwrap_or(60 * 60 * 30);
        let mut steps = 0;
        let step_seconds = SIMULATION_STEP;

        while !self.current_state.game_over && steps < max_steps {
            self.step(step_seconds, bot_side);
            steps += 1;
        }

        steps
    }
}
