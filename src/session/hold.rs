//! Press-and-hold repeat for the step buttons (`src/battle/holdControl.ts`):
//! one action on press, a 300 ms pause, then one action every 34 ms.

pub const INITIAL_DELAY_SECONDS: f64 = 0.3;
pub const REPEAT_INTERVAL_SECONDS: f64 = 0.034;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Idle,
    Delay { remaining: f64 },
    Repeating { accumulated: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoldRepeat {
    phase: Phase,
}

impl Default for HoldRepeat {
    fn default() -> Self {
        HoldRepeat { phase: Phase::Idle }
    }
}

impl HoldRepeat {
    #[must_use]
    pub fn new() -> HoldRepeat {
        HoldRepeat::default()
    }

    #[must_use]
    pub fn is_held(&self) -> bool {
        self.phase != Phase::Idle
    }

    /// Button pressed: returns true because the first action fires immediately.
    pub fn press(&mut self) -> bool {
        self.phase = Phase::Delay {
            remaining: INITIAL_DELAY_SECONDS,
        };
        true
    }

    /// Button released or pointer cancelled.
    pub fn release(&mut self) {
        self.phase = Phase::Idle;
    }

    /// Advances the timers by `dt` seconds and returns how many repeat actions are due.
    pub fn tick(&mut self, dt: f64) -> u32 {
        match self.phase {
            Phase::Idle => 0,
            Phase::Delay { remaining } => {
                let left = remaining - dt;
                if left > 0.0 {
                    self.phase = Phase::Delay { remaining: left };
                    0
                } else {
                    self.phase = Phase::Repeating {
                        accumulated: -left,
                    };
                    self.drain_repeats()
                }
            }
            Phase::Repeating { accumulated } => {
                self.phase = Phase::Repeating {
                    accumulated: accumulated + dt,
                };
                self.drain_repeats()
            }
        }
    }

    fn drain_repeats(&mut self) -> u32 {
        let mut fires = 0;
        if let Phase::Repeating { accumulated } = self.phase {
            let mut remaining = accumulated;
            while remaining >= REPEAT_INTERVAL_SECONDS {
                remaining -= REPEAT_INTERVAL_SECONDS;
                fires += 1;
            }
            self.phase = Phase::Repeating {
                accumulated: remaining,
            };
        }
        fires
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_fires_once_then_waits_for_the_initial_delay() {
        let mut hold = HoldRepeat::new();
        assert!(hold.press());
        assert_eq!(hold.tick(0.2), 0);
        assert!(hold.is_held());
    }

    #[test]
    fn repeats_after_the_delay_at_the_repeat_interval() {
        let mut hold = HoldRepeat::new();
        hold.press();
        assert_eq!(hold.tick(INITIAL_DELAY_SECONDS), 0);
        // Just over one interval after the delay fires once.
        assert_eq!(hold.tick(REPEAT_INTERVAL_SECONDS * 1.5), 1);
        // About 3.5 intervals fires three times, with the remainder carried over.
        assert_eq!(hold.tick(REPEAT_INTERVAL_SECONDS * 3.0), 3);
    }

    #[test]
    fn release_stops_repeats() {
        let mut hold = HoldRepeat::new();
        hold.press();
        hold.tick(1.0);
        hold.release();
        assert!(!hold.is_held());
        assert_eq!(hold.tick(1.0), 0);
    }
}
