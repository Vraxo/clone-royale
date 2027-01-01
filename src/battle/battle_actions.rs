//! The player's moves: picking a card and placing it (`src/battle/battleActions.ts`).

use super::render::arena_renderer::ArenaRenderer;
use crate::audio::audio_event::AudioEvent;
use crate::audio::game_audio::play_game_events;
use crate::audio::sound_effects::SoundEffects;
use crate::game::cards::card_by_id;
use crate::game::deployment::play_card;
use crate::game::history::GameHistory;
use crate::game::placement::{can_place_card, snap_to_arena_tile};
use crate::game::replay_recording::ReplayRecordingSession;
use crate::game::state::lane_for_point;
use crate::game::types::{CardCategory, CardDefinitionBase, CardId, GameState, Side};

const DEFAULT_PLACEMENT_MESSAGE: &str = "Choose a card, then deploy on your side.";

/// The parts of the battle screen a move touches. The original receives them
/// as callbacks (`getGame`, `getSide`, `setSelectedCard`, ...).
pub struct BattleActionsOptions<'a> {
    pub renderer: &'a mut ArenaRenderer,
    pub sound_effects: &'a mut SoundEffects,
    pub replay_recording: &'a mut ReplayRecordingSession,
    pub game: &'a mut GameState,
    pub side: Side,
    pub selected_card: &'a mut Option<CardId>,
    pub is_paused: bool,
    pub is_replay_active: bool,
    pub history: Option<&'a mut GameHistory>,
}

/// Whether the HUD needs refreshing after a move (the original calls `updateHud()`).
pub type UpdateHud = bool;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleActions {
    placement_message: String,
}

impl Default for BattleActions {
    fn default() -> BattleActions {
        BattleActions::new()
    }
}

impl BattleActions {
    #[must_use]
    pub fn new() -> BattleActions {
        BattleActions {
            placement_message: DEFAULT_PLACEMENT_MESSAGE.to_string(),
        }
    }

    #[must_use]
    pub fn current_placement_message(&self) -> &str {
        &self.placement_message
    }

    pub fn set_notice(&mut self, message: &str) {
        self.placement_message = message.to_string();
    }

    pub fn reset(&mut self, selected_card: &mut Option<CardId>, renderer: &mut ArenaRenderer) {
        self.placement_message = DEFAULT_PLACEMENT_MESSAGE.to_string();
        self.clear_selection(selected_card, renderer);
    }

    pub fn select_card(
        &mut self,
        options: &mut BattleActionsOptions<'_>,
        card_id: CardId,
    ) -> UpdateHud {
        if options.is_paused || options.game.game_over || options.is_replay_active {
            return false;
        }

        if *options.selected_card == Some(card_id) {
            options.sound_effects.play(AudioEvent::UiClick);
            *options.selected_card = None;
            self.placement_message = DEFAULT_PLACEMENT_MESSAGE.to_string();
        } else {
            let card = card_by_id(card_id);
            if options.game.sides[options.side].elixir < f64::from(card.cost()) {
                options.sound_effects.play(AudioEvent::UiInvalid);
                self.placement_message =
                    format!("You need {} elixir to play {}.", card.cost(), card.name());
                return true;
            }

            options.sound_effects.play(AudioEvent::UiClick);
            *options.selected_card = Some(card_id);
            self.placement_message = if card.category() == CardCategory::Spell {
                format!("Click anywhere on the arena to cast {}.", card.name())
            } else {
                format!("Place {} in your deployment area.", card.name())
            };
        }

        options.renderer.clear_unit_preview();
        true
    }

    pub fn play_selected_card_at(
        &mut self,
        options: &mut BattleActionsOptions<'_>,
        client_x: f64,
        client_y: f64,
    ) -> UpdateHud {
        if options.is_paused || options.game.game_over {
            return false;
        }

        let Some(world_point) = options.renderer.screen_to_world(client_x, client_y) else {
            return false;
        };
        let point = snap_to_arena_tile(world_point);

        let Some(selected_card) = *options.selected_card else {
            options.sound_effects.play(AudioEvent::UiInvalid);
            self.placement_message = "Select a card first.".to_string();
            return true;
        };

        let side = options.side;
        if !can_place_card(options.game, side, selected_card, point.x, point.y) {
            options.sound_effects.play(AudioEvent::UiInvalid);
            self.placement_message = if card_by_id(selected_card).category() == CardCategory::Spell
            {
                "That spell target is outside the arena or the card is unavailable."
            } else {
                "Invalid deployment. Place troops and buildings in an unlocked deployment area."
            }
            .to_string();
            return true;
        }

        let card = card_by_id(selected_card);
        // An online match would send the card to the server here (`onlineClient.playCard`).

        let lane = lane_for_point(point.x);
        if !play_card(
            options.game,
            side,
            selected_card,
            lane,
            Some(point.x),
            Some(point.y),
            Some(point),
        ) {
            options.sound_effects.play(AudioEvent::UiInvalid);
            self.placement_message = "That card can no longer be played.".to_string();
            return true;
        }

        play_game_events(&options.game.simulation_events, options.sound_effects);
        options.game.simulation_events = Vec::new();
        options.replay_recording.record_deployment(
            options.game,
            side,
            selected_card,
            point.x,
            point.y,
        );
        if let Some(history) = options.history.as_deref_mut() {
            history.record(options.game);
        }
        *options.selected_card = None;
        self.placement_message = format!("{} deployed.", card.name());
        options.renderer.clear_unit_preview();
        options.renderer.render();
        true
    }

    /// The pointer moved to a screen position: show where the selected card would land.
    pub fn update_placement_preview(
        &mut self,
        options: &mut BattleActionsOptions<'_>,
        client_x: f64,
        client_y: f64,
    ) {
        let Some(selected_card) = *options.selected_card else {
            options.renderer.clear_unit_preview();
            return;
        };
        if options.is_paused || options.game.game_over || options.is_replay_active {
            options.renderer.clear_unit_preview();
            return;
        }
        let Some(point) = options.renderer.screen_to_world(client_x, client_y) else {
            options.renderer.clear_unit_preview();
            return;
        };

        options.renderer.set_unit_preview(
            Some(selected_card),
            Some(snap_to_arena_tile(point)),
            options.side,
        );
    }

    pub fn clear_pointer_preview(&mut self, renderer: &mut ArenaRenderer) {
        renderer.clear_unit_preview();
    }

    pub fn clear_selection(
        &mut self,
        selected_card: &mut Option<CardId>,
        renderer: &mut ArenaRenderer,
    ) {
        *selected_card = None;
        renderer.clear_unit_preview();
    }
}
