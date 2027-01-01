//! Keeps the latest replays in storage (`src/replays/replayStorage.ts`).

use std::collections::BTreeMap;

use serde_json::Value;

use crate::game::replay::{is_battle_replay, parse_battle_replay, BattleReplay};
use crate::platform::storage::Storage;

/// The storage keys, unchanged from the original.
pub const REPLAY_STORAGE_KEY: &str = "cloneroyale.replays";
pub const SHARE_TOKEN_STORAGE_KEY: &str = "cloneroyale.replay-share-tokens";
const MAX_SAVED_REPLAYS: usize = 20;

/// The saved replays, newest first. Entries that are not valid replays are skipped.
#[must_use]
pub fn read_saved_battle_replays(storage: &dyn Storage) -> Vec<BattleReplay> {
    let stored = storage
        .get_item(REPLAY_STORAGE_KEY)
        .unwrap_or_else(|| "[]".to_string());
    match serde_json::from_str::<Value>(&stored) {
        Ok(Value::Array(entries)) => entries.iter().filter_map(parse_battle_replay).collect(),
        _ => Vec::new(),
    }
}

#[must_use]
pub fn read_replay_share_tokens(storage: &dyn Storage) -> BTreeMap<String, String> {
    let stored = storage
        .get_item(SHARE_TOKEN_STORAGE_KEY)
        .unwrap_or_else(|| "{}".to_string());
    match serde_json::from_str::<Value>(&stored) {
        Ok(Value::Object(entries)) => entries
            .into_iter()
            .filter_map(|(replay_id, token)| {
                token.as_str().map(|token| (replay_id, token.to_string()))
            })
            .collect(),
        _ => BTreeMap::new(),
    }
}

#[must_use]
pub fn read_replay_share_token(storage: &dyn Storage, replay_id: &str) -> Option<String> {
    read_replay_share_tokens(storage).remove(replay_id)
}

/// Puts `replay` first in the saved list (replacing an older copy with the same
/// id) and keeps the newest twenty.
pub fn save_battle_replay(storage: &mut dyn Storage, replay: &BattleReplay) {
    let Ok(value) = serde_json::to_value(replay) else {
        return;
    };
    if !is_battle_replay(&value) {
        return;
    }
    let mut replays: Vec<BattleReplay> = read_saved_battle_replays(storage)
        .into_iter()
        .filter(|saved| saved.id != replay.id)
        .collect();
    replays.insert(0, replay.clone());
    replays.truncate(MAX_SAVED_REPLAYS);
    if let Ok(text) = serde_json::to_string(&replays) {
        storage.set_item(REPLAY_STORAGE_KEY, &text);
    }
}

pub fn save_replay_share_token(storage: &mut dyn Storage, replay_id: &str, token: &str) {
    if replay_id.is_empty() || token.is_empty() {
        return;
    }
    let mut tokens = read_replay_share_tokens(storage);
    tokens.insert(replay_id.to_string(), token.to_string());
    if let Ok(text) = serde_json::to_string(&tokens) {
        storage.set_item(SHARE_TOKEN_STORAGE_KEY, &text);
    }
}
