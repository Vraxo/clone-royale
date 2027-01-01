//! What happens the moment a battle ends (`src/battle/battleCompletion.ts`).

use super::battle_simulation::BattleSimulationClock;
use super::render::arena_renderer::ArenaRenderer;
use crate::audio::battle_music::BattleMusic;
use crate::game::replay::BattleReplay;
use crate::game::replay_recording::ReplayRecordingSession;
use crate::game::types::{CardId, GameState};
use crate::platform::document::BodyDataset;
use crate::platform::storage::Storage;
use crate::replays::replay_storage::save_battle_replay;

/// The parts of the battle screen that a finished battle touches. The original
/// receives them as callbacks (`setSelectedCard`, `setReplayAvailable`, ...).
pub struct BattleCompletionOptions<'a> {
    pub game: &'a GameState,
    pub replay_recording: &'a ReplayRecordingSession,
    pub renderer: &'a mut ArenaRenderer,
    pub music: &'a mut BattleMusic,
    pub selected_card: &'a mut Option<CardId>,
    pub body: &'a mut BodyDataset,
    pub last_replay: &'a mut Option<BattleReplay>,
    pub previous_game_over: &'a mut bool,
    pub simulation: &'a mut BattleSimulationClock,
    pub storage: &'a mut dyn Storage,
}

/// Finishes the recording, saves the replay and clears the board for the result
/// screen. The caller refreshes the HUD afterwards (the original's `updateHud()`).
pub fn complete_battle(options: BattleCompletionOptions<'_>) -> BattleReplay {
    let BattleCompletionOptions {
        game,
        replay_recording,
        renderer,
        music,
        selected_card,
        body,
        last_replay,
        previous_game_over,
        simulation,
        storage,
    } = options;

    let replay = replay_recording.finish(game);
    *last_replay = Some(replay.clone());
    body.replay_available = true;
    save_battle_replay(storage, &replay);

    *selected_card = None;
    renderer.clear_unit_preview();
    music.stop();

    *previous_game_over = true;
    simulation.reset();
    replay
}
