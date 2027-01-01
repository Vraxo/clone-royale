use std::collections::hash_map::RandomState;
use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::cards::deal_opening_hand;
use super::deployment::play_card;
use super::math::{round, to_uint32};
use super::simulation::{create_game, step_game, SIMULATION_STEP};
use super::state::lane_for_point;
use super::targets::Point;
use super::types::{CardId, GameState, Lane, Side, SideRecord, Winner};

const LEGACY_LANE_SPLIT_X: f64 = 360.0;

/// Version 1 replays were recorded with the legacy split and must keep it to play back identically.
fn replay_lane(version: u8, x: f64) -> Lane {
    if version == 1 {
        return if x < LEGACY_LANE_SPLIT_X {
            Lane::Left
        } else {
            Lane::Right
        };
    }
    lane_for_point(x)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayAction {
    pub tick: u32,
    pub side: Side,
    pub card_id: CardId,
    pub x: f64,
    pub y: f64,
}

/// `BattleReplay["mode"]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReplayMode {
    Solo,
    Online,
}

/// A recorded match: the seed, the blue deck and every deployment, which is
/// all the deterministic simulation needs to reproduce it. The JSON form is
/// the same as the TypeScript `BattleReplay`, so files are interchangeable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattleReplay {
    /// 1: lanes were split at x=360 (legacy). 2: lanes split at the bridge midline.
    pub version: u8,
    pub id: String,
    /// Milliseconds since the Unix epoch (`Date.now()`).
    #[serde(default, deserialize_with = "unvalidated_number")]
    pub created_at: f64,
    pub seed: f64,
    pub deck: Vec<CardId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<ReplayMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub players: Option<SideRecord<String>>,
    pub duration_ticks: u32,
    #[serde(default, deserialize_with = "unvalidated_winner")]
    pub winner: Option<Winner>,
    pub actions: Vec<ReplayAction>,
}

// `isBattleReplay` never looks at `createdAt` or `winner`, so files with odd
// values there are valid replays and must still load.

fn unvalidated_number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    Ok(Value::deserialize(deserializer)?.as_f64().unwrap_or(0.0))
}

fn unvalidated_winner<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Winner>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(deserializer)?).ok())
}

/// `Date.now()`: milliseconds since the Unix epoch.
fn date_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_millis() as f64)
}

fn to_base36(mut value: u64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if value == 0 {
        return "0".to_string();
    }
    let mut digits = Vec::new();
    while value > 0 {
        digits.push(DIGITS[(value % 36) as usize]);
        value /= 36;
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

/// The default replay id: `<time in base 36>-<six random base-36 digits>`.
fn generate_replay_id() -> String {
    let random = RandomState::new().build_hasher().finish();
    let mut suffix = to_base36(random);
    suffix.truncate(6);
    format!("{}-{}", to_base36(date_now() as u64), suffix)
}

fn tick_for(state: &GameState) -> u32 {
    round(state.time / SIMULATION_STEP).max(0.0) as u32
}

#[derive(Clone, Debug)]
pub struct ReplayRecorder {
    actions: Vec<ReplayAction>,
    seed: u32,
    deck: Vec<CardId>,
    id: String,
    mode: ReplayMode,
}

impl ReplayRecorder {
    /// `id` defaults to a generated `<time>-<random>` id and `mode` to
    /// [`ReplayMode::Solo`], like the optional constructor parameters of the original.
    #[must_use]
    pub fn new(
        seed: u32,
        deck: &[CardId],
        id: Option<String>,
        mode: Option<ReplayMode>,
    ) -> ReplayRecorder {
        ReplayRecorder {
            actions: Vec::new(),
            seed,
            deck: deck.to_vec(),
            id: id.unwrap_or_else(generate_replay_id),
            mode: mode.unwrap_or(ReplayMode::Solo),
        }
    }

    pub fn record(&mut self, state: &GameState, side: Side, card_id: CardId, x: f64, y: f64) {
        self.actions.push(ReplayAction {
            tick: tick_for(state),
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
            created_at: date_now(),
            seed: f64::from(self.seed),
            deck: self.deck.clone(),
            mode: Some(self.mode),
            players: None,
            duration_ticks: tick_for(state),
            winner: state.winner,
            actions: self.actions.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ReplayPlayer {
    pub replay: BattleReplay,
    current_state: GameState,
    current_tick: u32,
    action_index: usize,
}

impl ReplayPlayer {
    #[must_use]
    pub fn new(replay: BattleReplay) -> ReplayPlayer {
        let current_state = create_initial_state(&replay);
        ReplayPlayer {
            replay,
            current_state,
            current_tick: 0,
            action_index: 0,
        }
    }

    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.current_state
    }

    #[must_use]
    pub fn tick(&self) -> u32 {
        self.current_tick
    }

    #[must_use]
    pub fn duration_ticks(&self) -> u32 {
        self.replay.duration_ticks
    }

    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.current_tick >= self.replay.duration_ticks || self.current_state.game_over
    }

    pub fn step(&mut self) -> &GameState {
        if self.is_finished() {
            return &self.current_state;
        }
        self.current_state.simulation_events = Vec::new();
        while self.action_index < self.replay.actions.len()
            && self.replay.actions[self.action_index].tick <= self.current_tick
        {
            let action = self.replay.actions[self.action_index];
            self.action_index += 1;
            let lane = replay_lane(self.replay.version, action.x);
            play_card(
                &mut self.current_state,
                action.side,
                action.card_id,
                lane,
                Some(action.x),
                Some(action.y),
                Some(Point {
                    x: action.x,
                    y: action.y,
                }),
            );
        }
        let deployment_events = std::mem::take(&mut self.current_state.simulation_events);
        let online = self.replay.mode == Some(ReplayMode::Online);
        step_game(
            &mut self.current_state,
            SIMULATION_STEP,
            if online { None } else { Some(Side::Red) },
            online,
        );
        self.current_state
            .simulation_events
            .splice(0..0, deployment_events);
        self.current_tick += 1;
        &self.current_state
    }

    pub fn seek(&mut self, target_tick: f64) -> &GameState {
        let target = target_tick
            .floor()
            .clamp(0.0, f64::from(self.replay.duration_ticks)) as u32;
        self.current_state = create_initial_state(&self.replay);
        self.current_tick = 0;
        self.action_index = 0;
        while self.current_tick < target && !self.current_state.game_over {
            self.step();
        }
        self.current_state.simulation_events = Vec::new();
        &self.current_state
    }
}

fn create_initial_state(replay: &BattleReplay) -> GameState {
    let mut state = create_game(Some(to_uint32(replay.seed)));
    let opening = deal_opening_hand(&replay.deck);
    state.sides.blue.hand = opening.hand;
    state.sides.blue.draw_pile = opening.draw_pile;
    state
}

fn is_integer(value: &Value) -> bool {
    value
        .as_f64()
        .is_some_and(|number| number.is_finite() && number.fract() == 0.0)
}

fn is_finite_number(value: &Value) -> bool {
    value.as_f64().is_some_and(f64::is_finite)
}

fn is_card_id(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|card_id| CardId::parse(card_id).is_some())
}

/// Validates untrusted JSON as a [`BattleReplay`], with the same rules as the
/// TypeScript type guard.
#[must_use]
pub fn is_battle_replay(value: &Value) -> bool {
    let Some(replay) = value.as_object() else {
        return false;
    };
    let get = |key: &str| replay.get(key).filter(|value| !value.is_null());

    let version_ok = get("version")
        .and_then(Value::as_f64)
        .is_some_and(|version| version == 1.0 || version == 2.0);
    let mode_ok = match replay.get("mode") {
        None => true,
        Some(mode) => mode
            .as_str()
            .is_some_and(|mode| mode == "solo" || mode == "online"),
    };
    let players_ok = match replay.get("players") {
        None => true,
        Some(players) => players.as_object().is_some_and(|players| {
            players.get("blue").is_some_and(Value::is_string)
                && players.get("red").is_some_and(Value::is_string)
        }),
    };
    let id_ok = get("id").is_some_and(Value::is_string);
    let seed_ok = get("seed").is_some_and(is_finite_number);
    let deck_ok = get("deck").and_then(Value::as_array).is_some_and(|deck| {
        deck.len() == 8
            && deck.iter().all(is_card_id)
            && deck
                .iter()
                .filter_map(Value::as_str)
                .collect::<HashSet<_>>()
                .len()
                == 8
    });
    let duration_ticks = get("durationTicks")
        .filter(|value| is_integer(value))
        .and_then(Value::as_f64);
    let Some(duration_ticks) = duration_ticks.filter(|ticks| *ticks >= 0.0) else {
        return false;
    };
    let actions_ok = get("actions")
        .and_then(Value::as_array)
        .is_some_and(|actions| {
            actions.iter().all(|action| {
                let tick = action
                    .get("tick")
                    .filter(|value| is_integer(value))
                    .and_then(Value::as_f64);
                tick.is_some_and(|tick| tick >= 0.0 && tick <= duration_ticks)
                    && action
                        .get("side")
                        .and_then(Value::as_str)
                        .is_some_and(|side| side == "blue" || side == "red")
                    && action.get("cardId").is_some_and(is_card_id)
                    && action.get("x").is_some_and(is_finite_number)
                    && action.get("y").is_some_and(is_finite_number)
            })
        });

    version_ok && mode_ok && players_ok && id_ok && seed_ok && deck_ok && actions_ok
}

/// Parses untrusted JSON into a replay, or `None` when it is not a valid one.
#[must_use]
pub fn parse_battle_replay(value: &Value) -> Option<BattleReplay> {
    if !is_battle_replay(value) {
        return None;
    }
    serde_json::from_value(value.clone()).ok()
}
