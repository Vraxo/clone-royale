use super::replay::{BattleReplay, ReplayRecorder};
use super::types::{CardId, GameState, Side};

#[derive(Clone, Debug)]
pub struct ReplayRecordingSession {
    recorder: ReplayRecorder,
}

impl ReplayRecordingSession {
    #[must_use]
    pub fn new(seed: u32, deck: &[CardId]) -> ReplayRecordingSession {
        ReplayRecordingSession {
            recorder: ReplayRecorder::new(seed, deck, None, None),
        }
    }

    pub fn reset(&mut self, seed: u32, deck: &[CardId]) {
        self.recorder = ReplayRecorder::new(seed, deck, None, None);
    }

    pub fn record_deployment(
        &mut self,
        state: &GameState,
        side: Side,
        card_id: CardId,
        x: f64,
        y: f64,
    ) {
        self.recorder.record(state, side, card_id, x, y);
    }

    #[must_use]
    pub fn finish(&self, state: &GameState) -> BattleReplay {
        self.recorder.finish(state)
    }
}
