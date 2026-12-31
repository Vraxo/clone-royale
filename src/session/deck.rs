//! Deck building rules (`src/decks/deckScreen.ts`). The deck is eight unique
//! cards. Collection cards swap into the selected slot, and the card they
//! replace goes back to the collection.

use std::path::PathBuf;

use crate::game::{card_def, CardId, STARTER_DECK};

pub const DECK_SIZE: usize = 8;

/// Persistence key from the original (`localStorage["cloneroyale.deck"]`).
pub const DECK_STORAGE_NAME: &str = "cloneroyale.deck";

#[must_use]
pub fn is_valid_deck(deck: &[CardId]) -> bool {
    if deck.len() != DECK_SIZE {
        return false;
    }
    let mut seen = std::collections::HashSet::new();
    deck.iter().all(|card| seen.insert(*card))
}

/// Parses a comma-separated deck such as `giant,archers,...`. Anything
/// invalid falls back to the starter deck, as the original does.
#[must_use]
pub fn parse_deck(text: &str) -> Vec<CardId> {
    let parsed: Option<Vec<CardId>> = text
        .split(',')
        .map(|part| CardId::from_str(part.trim()))
        .collect();
    match parsed {
        Some(deck) if is_valid_deck(&deck) => deck,
        _ => STARTER_DECK.to_vec(),
    }
}

#[must_use]
pub fn serialize_deck(deck: &[CardId]) -> String {
    deck.iter()
        .map(|card| card.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

/// Where the deck is saved between runs: `$XDG_CONFIG_HOME/cloneroyale/` or `~/.config/cloneroyale/`.
#[must_use]
pub fn deck_file_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("cloneroyale").join(format!("{DECK_STORAGE_NAME}.txt")))
}

/// Loads the saved deck, or the starter deck when none exists or it is invalid.
#[must_use]
pub fn load_saved_deck() -> Vec<CardId> {
    deck_file_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map_or_else(|| STARTER_DECK.to_vec(), |text| parse_deck(&text))
}

/// Saves the deck. Failures are ignored: the deck still works for this session.
pub fn save_deck(deck: &[CardId]) {
    if let Some(path) = deck_file_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, serialize_deck(deck));
    }
}

/// Result of a deck-screen action: whether the deck changed, and the feedback line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeckChange {
    pub changed: bool,
    pub feedback: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeckEditor {
    deck: Vec<CardId>,
    selected_slot: usize,
    feedback: String,
}

impl DeckEditor {
    /// Starts from `deck` if it is valid, otherwise from the starter deck.
    #[must_use]
    pub fn new(deck: Vec<CardId>) -> DeckEditor {
        let deck = if is_valid_deck(&deck) {
            deck
        } else {
            STARTER_DECK.to_vec()
        };
        DeckEditor {
            deck,
            selected_slot: 0,
            feedback: String::new(),
        }
    }

    #[must_use]
    pub fn deck(&self) -> &[CardId] {
        &self.deck
    }

    #[must_use]
    pub fn selected_slot(&self) -> usize {
        self.selected_slot
    }

    #[must_use]
    pub fn feedback(&self) -> &str {
        &self.feedback
    }

    /// Cards not in the deck, in catalogue order.
    #[must_use]
    pub fn collection(&self) -> Vec<CardId> {
        CardId::ALL
            .iter()
            .copied()
            .filter(|card| !self.deck.contains(card))
            .collect()
    }

    /// `count/8` label, e.g. `8/8`.
    #[must_use]
    pub fn count_label(&self) -> String {
        format!("{}/{}", self.deck.len(), DECK_SIZE)
    }

    /// Mean elixir cost of the deck, shown with one decimal place.
    #[must_use]
    pub fn average_elixir(&self) -> f64 {
        if self.deck.is_empty() {
            return 0.0;
        }
        let total: f64 = self.deck.iter().map(|card| card_def(*card).cost).sum();
        total / self.deck.len() as f64
    }

    #[must_use]
    pub fn average_elixir_label(&self) -> String {
        format!("{:.1}", self.average_elixir())
    }

    /// Selects a deck slot (tapping a card in the deck).
    pub fn select_slot(&mut self, slot: usize) -> DeckChange {
        if slot >= self.deck.len() {
            return DeckChange {
                changed: false,
                feedback: String::new(),
            };
        }
        self.selected_slot = slot;
        self.feedback = format!(
            "{} selected in slot {}.",
            card_def(self.deck[slot]).name,
            slot + 1
        );
        DeckChange {
            changed: false,
            feedback: self.feedback.clone(),
        }
    }

    /// Puts a collection card into the selected slot. The displaced card returns
    /// to the collection. If the card is already in the deck, the two swap.
    pub fn choose_collection_card(&mut self, card: CardId) -> DeckChange {
        let current_index = self.deck.iter().position(|candidate| *candidate == card);
        if current_index == Some(self.selected_slot) {
            self.feedback = format!("{} is already in that slot.", card_def(card).name);
            return DeckChange {
                changed: false,
                feedback: self.feedback.clone(),
            };
        }

        let displaced = self.deck[self.selected_slot];
        self.deck[self.selected_slot] = card;
        let message = match current_index {
            Some(index) => {
                self.deck[index] = displaced;
                format!(
                    "{} swapped into slot {}.",
                    card_def(card).name,
                    self.selected_slot + 1
                )
            }
            None => format!(
                "{} added to your deck. {} returned to your collection.",
                card_def(card).name,
                card_def(displaced).name
            ),
        };
        self.feedback = message.clone();
        DeckChange {
            changed: true,
            feedback: message,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_deck_is_valid() {
        assert!(is_valid_deck(&STARTER_DECK));
    }

    #[test]
    fn duplicates_and_wrong_sizes_are_invalid() {
        let mut duplicate = STARTER_DECK.to_vec();
        duplicate[1] = duplicate[0];
        assert!(!is_valid_deck(&duplicate));
        assert!(!is_valid_deck(&STARTER_DECK[..7]));
    }

    #[test]
    fn invalid_saved_text_falls_back_to_starter() {
        assert_eq!(parse_deck("giant,giant,zap"), STARTER_DECK.to_vec());
        assert_eq!(parse_deck("not-a-card"), STARTER_DECK.to_vec());
    }

    #[test]
    fn serialization_round_trips() {
        let text = serialize_deck(&STARTER_DECK);
        assert_eq!(text, "giant,archers,mini-pekka,baby-dragon,skeleton-army,cannon,fireball,arrows");
        assert_eq!(parse_deck(&text), STARTER_DECK.to_vec());
    }

    #[test]
    fn collection_holds_cards_not_in_deck() {
        let editor = DeckEditor::new(STARTER_DECK.to_vec());
        assert_eq!(editor.collection(), vec![CardId::Knight, CardId::Zap, CardId::Valkyrie]);
    }

    #[test]
    fn collection_card_replaces_selected_slot_and_returns_the_displaced_card() {
        let mut editor = DeckEditor::new(STARTER_DECK.to_vec());
        editor.select_slot(0);
        let change = editor.choose_collection_card(CardId::Valkyrie);
        assert!(change.changed);
        assert_eq!(editor.deck()[0], CardId::Valkyrie);
        assert!(editor.collection().contains(&CardId::Giant));
        assert!(!editor.collection().contains(&CardId::Valkyrie));
        assert!(is_valid_deck(editor.deck()));
    }

    #[test]
    fn average_elixir_uses_card_costs() {
        let editor = DeckEditor::new(STARTER_DECK.to_vec());
        // giant 5 + archers 3 + mini-pekka 4 + baby-dragon 4 + skeleton-army 3 + cannon 3 + fireball 4 + arrows 3 = 29
        assert_eq!(editor.average_elixir_label(), "3.6");
        assert_eq!(editor.count_label(), "8/8");
    }
}
