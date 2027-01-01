use serde::{Deserialize, Serialize};

use super::game_event::GameEvent;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScheduledGameEvent {
    pub time: f64,
    pub event: GameEvent,
}
