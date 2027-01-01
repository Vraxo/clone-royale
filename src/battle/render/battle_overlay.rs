//! What is drawn over the arena (`src/battle/render/battleOverlay.ts`): the
//! clock, the elixir bar, the hand of cards and the phase notices.
//!
//! The original builds page elements. [`BattleOverlay`] holds what they show;
//! the windowed front end draws it and reports where the hand cards ended up
//! on screen ([`BattleOverlay::set_hand_card_rect`]).

use std::collections::HashMap;

use crate::format_clock::format_clock;
use crate::game::cards::card_by_id;
use crate::game::match_rules::MATCH_RULES;
use crate::game::math::{number_to_string, to_fixed};
use crate::game::types::{CardDefinitionBase, CardId, GameState, MatchPhase, Side, Winner};

/// `CARD_ART`: the picture of each card.
#[must_use]
pub const fn card_art(card_id: CardId) -> &'static str {
    match card_id {
        CardId::Giant => "/cards/giant.png",
        CardId::Archers => "/cards/archers.png",
        CardId::MiniPekka => "/cards/mini-pekka.png",
        CardId::BabyDragon => "/cards/baby-dragon.png",
        CardId::SkeletonArmy => "/cards/skeleton-army.png",
        CardId::Cannon => "/cards/cannon.png",
        CardId::Fireball => "/cards/fireball.png",
        CardId::Arrows => "/cards/arrows.png",
        CardId::Knight => "/cards/knight.png",
        CardId::Zap => "/cards/zap.png",
        CardId::Valkyrie => "/cards/valkyrie.png",
    }
}

fn clock_text(state: &GameState) -> String {
    let remaining = match state.phase {
        MatchPhase::Regulation => MATCH_RULES.regulation_seconds - state.time,
        MatchPhase::Overtime => {
            MATCH_RULES.regulation_seconds + MATCH_RULES.overtime_seconds - state.time
        }
        _ => 0.0,
    };
    let value = remaining.ceil().max(0.0);
    if state.phase == MatchPhase::Tiebreaker {
        "TIE".to_string()
    } else {
        format_clock(value)
    }
}

/// The clock's colouring (`data-mode` on `.cr3d-clock`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ClockMode {
    #[default]
    Normal,
    Double,
    Overtime,
    Urgent,
}

impl ClockMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            ClockMode::Normal => "normal",
            ClockMode::Double => "double",
            ClockMode::Overtime => "overtime",
            ClockMode::Urgent => "urgent",
        }
    }
}

/// The card that will be drawn next (`.cr3d-next`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextCard {
    pub card_id: CardId,
    /// The picture's path.
    pub image: &'static str,
    pub cost: String,
}

/// One of the four hand slots (`.cr3d-card`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct HandCard {
    pub card_id: Option<CardId>,
    /// `data-selected`
    pub selected: bool,
    /// `data-affordable`
    pub affordable: bool,
    /// `data-just-ready`: the card became playable with this update (it pops once).
    pub just_ready: bool,
    /// `--charge-progress` in turns, `0..=1`: how much of the card's cost is saved up.
    pub charge_progress: Option<f64>,
    /// `aria-label`
    pub label: String,
    /// The picture's path, and its alternative text.
    pub image: Option<&'static str>,
    pub image_alt: String,
    /// `.cr3d-cost`
    pub cost: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CardReadiness {
    card_id: CardId,
    affordable: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct BattleOverlay {
    /// `.cr3d-clock`
    pub clock: String,
    pub clock_mode: ClockMode,
    /// `.cr3d-mode`: the line under the clock.
    pub mode: String,
    /// `.cr3d-hint`
    pub hint: String,
    /// `.cr3d-elixir-fill`'s width, as the original writes it ("53.5%"), and as a number.
    pub elixir_fill_width: String,
    pub elixir_fill_percent: f64,
    /// `.cr3d-elixir-label`
    pub elixir_label: String,
    pub next_card: Option<NextCard>,
    pub hand: [HandCard; 4],
    /// `.cr3d-notice`: the title, the line under it, and whether it is showing.
    pub notice_title: String,
    pub notice_subtitle: String,
    pub notice_visible: bool,
    /// Counts the notices shown. Each one restarts the 2.8 second hiding timer.
    pub notice_serial: u32,
    previous_phase: Option<MatchPhase>,
    previous_card_readiness: HashMap<usize, CardReadiness>,
    hand_card_rects: [Option<[f64; 4]>; 4],
    destroyed: bool,
}

/// How long a notice stays up, in milliseconds.
pub const NOTICE_MILLISECONDS: f64 = 2800.0;

impl BattleOverlay {
    #[must_use]
    pub fn new() -> BattleOverlay {
        BattleOverlay::default()
    }

    /// `side` defaults to blue in the original.
    pub fn update(
        &mut self,
        state: &GameState,
        selected_card: Option<CardId>,
        message: &str,
        side: Side,
    ) {
        let player = &state.sides[side];
        self.clock = clock_text(state);
        let remaining = match state.phase {
            MatchPhase::Regulation => Some(MATCH_RULES.regulation_seconds - state.time),
            MatchPhase::Overtime => {
                Some(MATCH_RULES.regulation_seconds + MATCH_RULES.overtime_seconds - state.time)
            }
            _ => None,
        };
        let urgent = remaining.is_some_and(|remaining| remaining <= 10.0);
        let triple = state.phase == MatchPhase::Overtime
            && state.time
                >= MATCH_RULES.regulation_seconds + MATCH_RULES.overtime_triple_elixir_starts_at;
        let double = if state.phase == MatchPhase::Regulation {
            state.time >= MATCH_RULES.double_elixir_starts_at
        } else {
            state.phase == MatchPhase::Overtime && !triple
        };
        self.clock_mode = if urgent || triple || state.phase == MatchPhase::Tiebreaker {
            ClockMode::Urgent
        } else if state.phase == MatchPhase::Overtime {
            ClockMode::Overtime
        } else if double {
            ClockMode::Double
        } else {
            ClockMode::Normal
        };
        self.mode = if state.phase == MatchPhase::Tiebreaker {
            "TIEBREAKER"
        } else if triple {
            "TRIPLE ELIXIR"
        } else if state.phase == MatchPhase::Overtime {
            "OVERTIME · 2× ELIXIR"
        } else if double {
            "DOUBLE ELIXIR"
        } else {
            ""
        }
        .to_string();
        self.hint = message.to_string();
        self.elixir_fill_percent = (player.elixir * 10.0).clamp(0.0, 100.0);
        self.elixir_fill_width = format!("{}%", number_to_string(self.elixir_fill_percent));
        self.elixir_label = to_fixed(player.elixir, 1);

        self.next_card = player.draw_pile.first().map(|next_id| NextCard {
            card_id: *next_id,
            image: card_art(*next_id),
            cost: card_by_id(*next_id).cost().to_string(),
        });

        for index in 0..4 {
            let card_id = player.hand.get(index).copied();
            let card = card_id.map(card_by_id);
            let affordable = card.is_some_and(|card| player.elixir >= f64::from(card.cost()));
            let previous = self.previous_card_readiness.get(&index);
            let just_ready = affordable
                && previous.is_none_or(|previous| {
                    Some(previous.card_id) != card_id || !previous.affordable
                });
            let mut charge_progress = None;
            if let (Some(card), Some(card_id)) = (card, card_id) {
                charge_progress = Some((player.elixir / f64::from(card.cost())).clamp(0.0, 1.0));
                self.previous_card_readiness.insert(
                    index,
                    CardReadiness {
                        card_id,
                        affordable,
                    },
                );
            } else {
                self.previous_card_readiness.remove(&index);
            }
            self.hand[index] = HandCard {
                card_id,
                selected: card_id.is_some() && card_id == selected_card,
                affordable,
                just_ready,
                charge_progress,
                label: card.map_or_else(
                    || "Empty card slot".to_string(),
                    |card| format!("{}, {} elixir", card.name(), card.cost()),
                ),
                image: card_id.map(card_art),
                image_alt: card.map_or_else(String::new, |card| card.name().to_string()),
                cost: card.map_or_else(String::new, |card| card.cost().to_string()),
            };
        }

        if self
            .previous_phase
            .is_some_and(|previous_phase| previous_phase != state.phase)
        {
            let player_won = match side {
                Side::Blue => state.winner == Some(Winner::Blue),
                Side::Red => state.winner == Some(Winner::Red),
            };
            let title = match state.phase {
                MatchPhase::Overtime => "OVERTIME!",
                MatchPhase::Tiebreaker => "TIEBREAKER!",
                MatchPhase::Finished => {
                    if state.winner == Some(Winner::Draw) {
                        "DRAW!"
                    } else if player_won {
                        "VICTORY!"
                    } else {
                        "DEFEAT!"
                    }
                }
                MatchPhase::Regulation => "",
            };
            if !title.is_empty() {
                self.show_notice(
                    title,
                    if state.phase == MatchPhase::Overtime {
                        "SUDDEN DEATH"
                    } else {
                        "MATCH UPDATE"
                    },
                );
            }
        }
        self.previous_phase = Some(state.phase);
    }

    fn show_notice(&mut self, title: &str, subtitle: &str) {
        self.notice_title = title.to_string();
        self.notice_subtitle = subtitle.to_string();
        self.notice_visible = true;
        self.notice_serial += 1;
    }

    /// The hiding timer ran out ([`NOTICE_MILLISECONDS`] after the latest notice).
    pub fn notice_timeout(&mut self) {
        self.notice_visible = false;
    }

    /// Whether the overlay has been filled in by a first [`update`](Self::update).
    #[must_use]
    pub fn is_populated(&self) -> bool {
        self.previous_phase.is_some()
    }

    #[must_use]
    pub fn is_destroyed(&self) -> bool {
        self.destroyed
    }

    /// Reported by the front end: where hand slot `index` is on screen
    /// (`[min_x, min_y, max_x, max_y]`), or `None` while it is not shown.
    pub fn set_hand_card_rect(&mut self, index: usize, rect: Option<[f64; 4]>) {
        if let Some(slot) = self.hand_card_rects.get_mut(index) {
            *slot = rect;
        }
    }

    /// The hand slot under a screen position, if any.
    #[must_use]
    pub fn hand_card_at(&self, client_x: f64, client_y: f64) -> Option<usize> {
        if self.destroyed {
            return None;
        }
        self.hand_card_rects.iter().position(|rect| {
            rect.is_some_and(|[min_x, min_y, max_x, max_y]| {
                client_x >= min_x && client_x <= max_x && client_y >= min_y && client_y <= max_y
            })
        })
    }

    pub fn destroy(&mut self) {
        self.destroyed = true;
        self.notice_visible = false;
    }
}
