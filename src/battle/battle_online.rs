//! The online side of a battle (`src/battle/battleOnline.ts`).
//!
//! Online play is not ported yet: there is no multiplayer client or server in
//! this crate. This type keeps the controller's shape (which side the player
//! is on, whether an online match is running) so that every "is this an online
//! match?" branch of the original is in place and reads the same.

use crate::game::types::Side;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleOnline {
    side: Side,
    active: bool,
}

impl Default for BattleOnline {
    fn default() -> BattleOnline {
        BattleOnline::new()
    }
}

impl BattleOnline {
    #[must_use]
    pub fn new() -> BattleOnline {
        BattleOnline {
            side: Side::Blue,
            active: false,
        }
    }

    /// The side the player commands. Blue in every solo battle.
    #[must_use]
    pub fn side(&self) -> Side {
        self.side
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Leaves an online match. Returns false when none was running.
    pub fn leave(&mut self) -> bool {
        if !self.active {
            return false;
        }
        self.active = false;
        self.side = Side::Blue;
        true
    }
}
