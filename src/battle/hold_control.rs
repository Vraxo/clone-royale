//! A button that repeats its action while it is held down
//! (`src/battle/holdControl.ts`).
//!
//! The original starts a timer on `pointerdown`: after [`INITIAL_DELAY`]
//! milliseconds the action repeats every [`REPEAT_INTERVAL`] milliseconds until
//! the pointer is released or the action can no longer repeat. Here the host
//! reports presses and releases and calls [`HoldControl::tick`] once per
//! display frame in place of the timers.

/// `initialDelay`
pub const INITIAL_DELAY: f64 = 300.0;
/// `repeatInterval`
pub const REPEAT_INTERVAL: f64 = 34.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldControl {
    /// `activePointer !== null`
    holding: bool,
    /// When the next repeat is due, in milliseconds.
    next_repeat: f64,
}

impl HoldControl {
    #[must_use]
    pub fn new() -> HoldControl {
        HoldControl::default()
    }

    #[must_use]
    pub fn is_holding(&self) -> bool {
        self.holding
    }

    /// `pointerdown` at `now` milliseconds. Returns `true` when the press
    /// counts: the caller then plays the click sound and performs the action
    /// once, as the original's listener does.
    pub fn pointer_down(&mut self, button: u8, disabled: bool, now: f64) -> bool {
        if button != 0 || disabled || self.holding {
            return false;
        }
        self.holding = true;
        // The interval timer starts when the delay runs out; its first call
        // comes one interval later.
        self.next_repeat = now + INITIAL_DELAY + REPEAT_INTERVAL;
        true
    }

    /// `pointerup`, `pointercancel`, `lostpointercapture`, a window losing
    /// focus or a page being hidden.
    pub fn stop_holding(&mut self) {
        self.holding = false;
        self.next_repeat = 0.0;
    }

    /// One look at the clock (`repeatAction` when the interval timer fires).
    /// Returns `true` when the action should run now. At most one repeat is
    /// reported per call: timers that fall behind do not pile up.
    pub fn tick(&mut self, now: f64, can_repeat: bool) -> bool {
        if !self.holding || now < self.next_repeat {
            return false;
        }
        if !can_repeat {
            self.stop_holding();
            return false;
        }
        self.next_repeat = (self.next_repeat + REPEAT_INTERVAL).max(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_after_the_delay_until_released() {
        let mut hold = HoldControl::new();
        assert!(hold.pointer_down(0, false, 1000.0));
        assert!(!hold.pointer_down(0, false, 1001.0), "already held");
        assert!(!hold.tick(1299.0, true));
        assert!(!hold.tick(1333.0, true));
        assert!(hold.tick(1334.0, true));
        assert!(!hold.tick(1335.0, true));
        assert!(hold.tick(1368.0, true));
        hold.stop_holding();
        assert!(!hold.tick(5000.0, true));
    }

    #[test]
    fn ignores_other_buttons_and_disabled_buttons() {
        let mut hold = HoldControl::new();
        assert!(!hold.pointer_down(1, false, 0.0));
        assert!(!hold.pointer_down(0, true, 0.0));
        assert!(!hold.is_holding());
    }

    #[test]
    fn stops_when_the_action_cannot_repeat() {
        let mut hold = HoldControl::new();
        assert!(hold.pointer_down(0, false, 0.0));
        assert!(!hold.tick(400.0, false));
        assert!(!hold.is_holding());
    }
}
