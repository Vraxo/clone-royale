//! Turns frame time into fixed simulation steps (`src/battle/battleSimulation.ts`).

use crate::game::state::SIMULATION_STEP;

const MAX_FRAME_SECONDS: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BattleSimulationClock {
    accumulator: f64,
    speed: f64,
}

impl Default for BattleSimulationClock {
    fn default() -> BattleSimulationClock {
        BattleSimulationClock::new()
    }
}

impl BattleSimulationClock {
    #[must_use]
    pub fn new() -> BattleSimulationClock {
        BattleSimulationClock {
            accumulator: 0.0,
            speed: 1.0,
        }
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
    }

    pub fn reset(&mut self) {
        self.accumulator = 0.0;
    }

    /// Adds the frame's time: at most a tenth of a second, times the speed.
    /// Nothing is added while `should_advance` is false.
    pub fn accumulate(&mut self, elapsed_seconds: f64, should_advance: bool) {
        if should_advance {
            self.accumulator += elapsed_seconds.min(MAX_FRAME_SECONDS) * self.speed;
        }
    }

    /// Takes one whole simulation step out of the accumulated time, if there is one.
    pub fn take_step(&mut self) -> bool {
        if self.accumulator >= SIMULATION_STEP {
            self.accumulator -= SIMULATION_STEP;
            true
        } else {
            false
        }
    }

    /// The original's `advance(elapsedSeconds, shouldAdvance, step, isComplete)`:
    /// adds the frame's time and runs `step` once per whole simulation step,
    /// stopping early when `step` returns true (the battle is complete).
    ///
    /// A caller whose step needs the clock itself (to reset it) uses
    /// [`accumulate`](Self::accumulate) and [`take_step`](Self::take_step) in a loop instead.
    pub fn advance(
        &mut self,
        elapsed_seconds: f64,
        should_advance: bool,
        mut step: impl FnMut() -> bool,
    ) {
        if !should_advance {
            return;
        }

        self.accumulate(elapsed_seconds, should_advance);

        while self.take_step() {
            if step() {
                break;
            }
        }
    }
}
