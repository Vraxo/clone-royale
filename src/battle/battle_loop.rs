//! The frame loop's time keeping (`src/battle/battleLoop.ts`).
//!
//! The original schedules itself with `requestAnimationFrame`. Here the host
//! calls [`BattleLoop::frame`] once per display frame with the frame's
//! timestamp and passes the returned time on to `BattleController::update`.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BattleLoop {
    active: bool,
    previous_time: f64,
}

/// A stopped loop; switch it on with [`BattleLoop::set_active`].
#[must_use]
pub fn start_battle_loop() -> BattleLoop {
    BattleLoop::default()
}

impl BattleLoop {
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Starts or stops the loop. The first frame after a start reports no elapsed time.
    pub fn set_active(&mut self, next_active: bool) {
        if self.active == next_active {
            return;
        }
        self.active = next_active;
        self.previous_time = 0.0;
    }

    /// One display frame at `timestamp` milliseconds. Returns the seconds to
    /// advance by (at most a tenth of a second), or `None` while stopped.
    pub fn frame(&mut self, timestamp: f64) -> Option<f64> {
        if !self.active {
            return None;
        }

        let elapsed = if self.previous_time == 0.0 {
            0.0
        } else {
            ((timestamp - self.previous_time) / 1000.0).min(0.1)
        };
        self.previous_time = timestamp;
        Some(elapsed)
    }
}
