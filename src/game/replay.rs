//! Battle replays (`src/game/replay.ts`, `replayRecording.ts`, `replayPlayback.ts`).
//!
//! A replay is the seed, the deck, and every player deployment with its tick.
//! The bot is recomputed during playback, so replays stay small.

use super::constants::{lane_for_x, SIMULATION_STEP};
use super::deployment::{play_card, Play};
use super::simulation::{create_game, step_game};
use super::state::GameState;
use super::types::{CardId, GameEvent, Lane, Outcome, Side};

/// Version 1 replays were recorded with the legacy lane split and must keep it.
pub const LEGACY_LANE_SPLIT_X: f64 = 360.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReplayAction {
    pub tick: u32,
    pub side: Side,
    pub card_id: CardId,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayMode {
    Solo,
    Online,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BattleReplay {
    /// 1: lanes split at the legacy x=360. 2: lanes split at the bridge midline.
    pub version: u8,
    pub id: String,
    pub seed: u32,
    pub deck: Vec<CardId>,
    pub mode: ReplayMode,
    pub duration_ticks: u32,
    pub winner: Option<Outcome>,
    pub actions: Vec<ReplayAction>,
}

impl BattleReplay {
    /// Checks the same invariants the original enforces before playing a replay.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        if self.version != 1 && self.version != 2 {
            return false;
        }
        if self.id.is_empty() || self.deck.len() != 8 {
            return false;
        }
        let mut unique = self.deck.clone();
        unique.sort_by_key(|card| card.as_str());
        unique.dedup();
        if unique.len() != 8 {
            return false;
        }
        self.actions.iter().all(|action| {
            action.tick <= self.duration_ticks && action.x.is_finite() && action.y.is_finite()
        })
    }
}

/// Collects player deployments while a live battle runs.
#[derive(Clone, Debug)]
pub struct ReplayRecorder {
    seed: u32,
    deck: Vec<CardId>,
    id: String,
    mode: ReplayMode,
    actions: Vec<ReplayAction>,
}

impl ReplayRecorder {
    #[must_use]
    pub fn new(seed: u32, deck: Vec<CardId>, id: String, mode: ReplayMode) -> ReplayRecorder {
        ReplayRecorder {
            seed,
            deck,
            id,
            mode,
            actions: Vec::new(),
        }
    }

    pub fn record(&mut self, state: &GameState, side: Side, card_id: CardId, x: f64, y: f64) {
        let tick = (state.time / SIMULATION_STEP).round().max(0.0) as u32;
        self.actions.push(ReplayAction {
            tick,
            side,
            card_id,
            x,
            y,
        });
    }

    #[must_use]
    pub fn finish(&self, state: &GameState) -> BattleReplay {
        BattleReplay {
            version: 2,
            id: self.id.clone(),
            seed: self.seed,
            deck: self.deck.clone(),
            mode: self.mode,
            duration_ticks: (state.time / SIMULATION_STEP).round().max(0.0) as u32,
            winner: state.winner,
            actions: self.actions.clone(),
        }
    }
}

fn replay_lane(version: u8, x: f64) -> Lane {
    if version == 1 {
        return if x < LEGACY_LANE_SPLIT_X {
            Lane::Left
        } else {
            Lane::Right
        };
    }
    lane_for_x(x)
}

/// Steps a recorded replay forward or seeks to any tick.
#[derive(Clone, Debug)]
pub struct ReplayPlayer {
    replay: BattleReplay,
    state: GameState,
    tick: u32,
    action_index: usize,
}

impl ReplayPlayer {
    /// Returns `None` when the replay fails validation.
    #[must_use]
    pub fn new(replay: BattleReplay) -> Option<ReplayPlayer> {
        if !replay.is_valid() {
            return None;
        }
        let state = initial_state(&replay);
        Some(ReplayPlayer {
            replay,
            state,
            tick: 0,
            action_index: 0,
        })
    }

    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.state
    }

    #[must_use]
    pub fn tick(&self) -> u32 {
        self.tick
    }

    #[must_use]
    pub fn duration_ticks(&self) -> u32 {
        self.replay.duration_ticks
    }

    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.tick >= self.replay.duration_ticks || self.state.game_over
    }

    #[must_use]
    pub fn replay(&self) -> &BattleReplay {
        &self.replay
    }

    /// Plays every deployment due at the current tick, then advances one step.
    /// Events from those deployments are kept in front of the step's events.
    pub fn step(&mut self) -> &GameState {
        if self.is_finished() {
            return &self.state;
        }

        self.state.simulation_events.clear();
        while self.action_index < self.replay.actions.len()
            && self.replay.actions[self.action_index].tick <= self.tick
        {
            let action = self.replay.actions[self.action_index];
            self.action_index += 1;
            let lane = replay_lane(self.replay.version, action.x);
            play_card(
                &mut self.state,
                Play {
                    side: action.side,
                    card_id: action.card_id,
                    lane,
                    target_x: Some(action.x),
                    target_y: Some(action.y),
                    placement: Some((action.x, action.y)),
                },
            );
        }

        let deployment_events: Vec<GameEvent> = std::mem::take(&mut self.state.simulation_events);
        let online = self.replay.mode == ReplayMode::Online;
        let bot_side = if online { None } else { Some(Side::Red) };
        step_game(&mut self.state, SIMULATION_STEP, bot_side, online);

        let mut combined = deployment_events;
        combined.append(&mut self.state.simulation_events);
        self.state.simulation_events = combined;
        self.tick += 1;
        &self.state
    }

    /// Rebuilds the match from the start and runs it to `target_tick`.
    pub fn seek(&mut self, target_tick: u32) -> &GameState {
        let target = target_tick.min(self.replay.duration_ticks);
        self.state = initial_state(&self.replay);
        self.tick = 0;
        self.action_index = 0;
        while self.tick < target && !self.state.game_over {
            self.step();
        }
        self.state.simulation_events.clear();
        &self.state
    }
}

/// Recreates the match a replay was recorded from.
fn initial_state(replay: &BattleReplay) -> GameState {
    let mut state = create_game(replay.seed);
    // Blue plays the recorded deck; red is always the bot with the starter deck.
    let split = 4usize.min(replay.deck.len());
    state.side_mut(Side::Blue).hand = replay.deck[..split].to_vec();
    state.side_mut(Side::Blue).draw_pile = replay.deck[split..].to_vec();
    state
}
