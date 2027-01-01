//! `Math.random()`.
//!
//! Only presentation uses it (which of several samples to play, a slight pitch
//! change). The simulation has its own seeded generator in `game::state`.

use std::time::{SystemTime, UNIX_EPOCH};

/// A source of numbers in `[0, 1)`.
pub trait Random: Send + Sync {
    fn next(&mut self) -> f64;
}

/// A small generator seeded from the wall clock.
#[derive(Debug)]
pub struct SystemRandom {
    state: u32,
}

impl SystemRandom {
    #[must_use]
    pub fn new() -> SystemRandom {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0x9e37_79b9, |elapsed| elapsed.subsec_nanos());
        SystemRandom::seeded(nanos ^ 0x85eb_ca6b)
    }

    #[must_use]
    pub fn seeded(seed: u32) -> SystemRandom {
        SystemRandom { state: seed }
    }
}

impl Default for SystemRandom {
    fn default() -> SystemRandom {
        SystemRandom::new()
    }
}

impl Random for SystemRandom {
    fn next(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9e37_79b9);
        let mut z = self.state;
        z = (z ^ (z >> 16)).wrapping_mul(0x85eb_ca6b);
        z = (z ^ (z >> 13)).wrapping_mul(0xc2b2_ae35);
        f64::from(z ^ (z >> 16)) / 4_294_967_296.0
    }
}
