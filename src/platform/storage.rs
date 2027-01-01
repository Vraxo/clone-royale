//! `localStorage`: a small persistent map from string keys to string values.
//!
//! The ported modules keep the original's keys (`cloneroyale.replays`,
//! `cloneroyale.settings`, ...) and the original's JSON values.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub trait Storage: Send + Sync {
    /// `localStorage.getItem(key)`.
    fn get_item(&self, key: &str) -> Option<String>;
    /// `localStorage.setItem(key, value)`. Returns false when the value could not be stored.
    fn set_item(&mut self, key: &str, value: &str) -> bool;
    /// `localStorage.removeItem(key)`.
    fn remove_item(&mut self, key: &str);
}

/// Storage that lives as long as the program. Clones share the same contents.
#[derive(Clone, Debug, Default)]
pub struct MemoryStorage {
    items: Arc<Mutex<BTreeMap<String, String>>>,
}

impl MemoryStorage {
    #[must_use]
    pub fn new() -> MemoryStorage {
        MemoryStorage::default()
    }
}

impl Storage for MemoryStorage {
    fn get_item(&self, key: &str) -> Option<String> {
        self.items.lock().ok()?.get(key).cloned()
    }

    fn set_item(&mut self, key: &str, value: &str) -> bool {
        match self.items.lock() {
            Ok(mut items) => {
                items.insert(key.to_string(), value.to_string());
                true
            }
            Err(_) => false,
        }
    }

    fn remove_item(&mut self, key: &str) {
        if let Ok(mut items) = self.items.lock() {
            items.remove(key);
        }
    }
}

/// Storage kept in one JSON file (an object of string values), rewritten on every change.
#[derive(Debug)]
pub struct FileStorage {
    path: PathBuf,
    items: BTreeMap<String, String>,
}

impl FileStorage {
    /// Opens (or starts) the storage file at `path`. An unreadable file counts as empty.
    #[must_use]
    pub fn open(path: PathBuf) -> FileStorage {
        let items = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<BTreeMap<String, String>>(&text).ok())
            .unwrap_or_default();
        FileStorage { path, items }
    }

    /// The per-user storage file: `clone-royale/storage.json` under the platform's data directory.
    #[must_use]
    pub fn default_path() -> PathBuf {
        let base = if cfg!(target_os = "windows") {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join("Library/Application Support"))
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
                })
        };
        base.unwrap_or_else(|| PathBuf::from("."))
            .join("clone-royale")
            .join("storage.json")
    }

    fn flush(&self) -> bool {
        if let Some(parent) = self.path.parent() {
            if fs::create_dir_all(parent).is_err() {
                return false;
            }
        }
        match serde_json::to_string(&self.items) {
            Ok(text) => fs::write(&self.path, text).is_ok(),
            Err(_) => false,
        }
    }
}

impl Storage for FileStorage {
    fn get_item(&self, key: &str) -> Option<String> {
        self.items.get(key).cloned()
    }

    fn set_item(&mut self, key: &str, value: &str) -> bool {
        self.items.insert(key.to_string(), value.to_string());
        self.flush()
    }

    fn remove_item(&mut self, key: &str) {
        if self.items.remove(key).is_some() {
            self.flush();
        }
    }
}
