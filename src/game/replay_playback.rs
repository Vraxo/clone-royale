use serde_json::Value;

use super::replay::{parse_battle_replay, ReplayPlayer};
use super::types::GameState;

/// Swaps a live match for a replay and back again.
#[derive(Clone, Debug, Default)]
pub struct ReplayPlaybackSession {
    player: Option<ReplayPlayer>,
    live_state: Option<GameState>,
}

impl ReplayPlaybackSession {
    #[must_use]
    pub fn new() -> ReplayPlaybackSession {
        ReplayPlaybackSession::default()
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.player.is_some()
    }

    #[must_use]
    pub fn tick(&self) -> u32 {
        self.player.as_ref().map_or(0, ReplayPlayer::tick)
    }

    #[must_use]
    pub fn duration_ticks(&self) -> u32 {
        self.player.as_ref().map_or(0, ReplayPlayer::duration_ticks)
    }

    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.player.as_ref().is_some_and(ReplayPlayer::is_finished)
    }

    /// Starts playing untrusted replay JSON, keeping `live_state` to restore on
    /// exit. Returns the replay's opening state, or `None` when a replay is
    /// already playing or the JSON is not a valid replay.
    pub fn start(&mut self, live_state: GameState, replay: &Value) -> Option<&GameState> {
        if self.player.is_some() {
            return None;
        }
        let replay = parse_battle_replay(replay)?;
        self.live_state = Some(live_state);
        self.player = Some(ReplayPlayer::new(replay));
        self.player.as_ref().map(ReplayPlayer::state)
    }

    pub fn step(&mut self) -> Option<&GameState> {
        self.player.as_mut().map(ReplayPlayer::step)
    }

    pub fn seek(&mut self, tick: f64) -> Option<&GameState> {
        self.player.as_mut().map(|player| player.seek(tick))
    }

    /// Stops playback and hands back the live state saved by `start`.
    pub fn exit(&mut self) -> Option<GameState> {
        if self.player.is_none() || self.live_state.is_none() {
            return None;
        }
        self.player = None;
        self.live_state.take()
    }
}
