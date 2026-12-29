//! The complete, cloneable state of one match plus small shared helpers.

use super::cards::{deal_opening_hand, STARTER_DECK};
use super::types::{
    CardId, Effect, EffectStyle, EntityId, GameEvent, GameLogEvent, MatchPhase, Outcome,
    Projectile, ScheduledGameEvent, Side, SideState, Tower, Unit,
};

/// Newest-first log length shown in the event feed.
pub const EVENT_LOG_CAPACITY: usize = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct GameState {
    pub time: f64,
    pub phase: MatchPhase,
    /// Crowns each side had when overtime started, indexed by `Side::index`.
    pub overtime_start_crowns: Option<[u32; 2]>,
    pub game_over: bool,
    pub winner: Option<Outcome>,
    pub units: Vec<Unit>,
    pub towers: Vec<Tower>,
    pub projectiles: Vec<Projectile>,
    pub effects: Vec<Effect>,
    pub scheduled_events: Vec<ScheduledGameEvent>,
    /// Blue at index 0, red at index 1.
    pub sides: [SideState; 2],
    pub next_id: u32,
    pub seed: u32,
    /// Newest first; capped at `EVENT_LOG_CAPACITY`.
    pub events: Vec<GameLogEvent>,
    /// Events from the most recent `step_game` call (or replay/deploy action).
    pub simulation_events: Vec<GameEvent>,
}

impl GameState {
    /// An empty match with no towers. Use `simulation::create_game` for a playable match.
    #[must_use]
    pub fn empty(seed: u32) -> GameState {
        let normalized = if seed == 0 { 1 } else { seed };
        GameState {
            time: 0.0,
            phase: MatchPhase::Regulation,
            overtime_start_crowns: None,
            game_over: false,
            winner: None,
            units: Vec::new(),
            towers: Vec::new(),
            projectiles: Vec::new(),
            effects: Vec::new(),
            scheduled_events: Vec::new(),
            sides: [make_side_state(), make_side_state()],
            next_id: 1,
            seed: normalized,
            events: vec![GameLogEvent::BattleStarted],
            simulation_events: Vec::new(),
        }
    }

    #[must_use]
    pub fn side(&self, side: Side) -> &SideState {
        &self.sides[side.index()]
    }

    pub fn side_mut(&mut self, side: Side) -> &mut SideState {
        &mut self.sides[side.index()]
    }

    /// Allocates the next entity id.
    pub fn allocate_id(&mut self) -> EntityId {
        let id = EntityId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Deterministic 0..1 random number (mulberry32 variant from the original).
    /// Matches the TypeScript sequence while the seed stays exact in a double;
    /// arithmetic is done in u32 with wrapping, which is equivalent for u32 bits.
    pub fn next_random(&mut self) -> f64 {
        self.seed = self.seed.wrapping_add(0x6D2B_79F5);
        let mut value = self.seed;
        value = (value ^ (value >> 15)).wrapping_mul(value | 1);
        value ^= value.wrapping_add((value ^ (value >> 7)).wrapping_mul(value | 61));
        f64::from(value ^ (value >> 14)) / 4_294_967_296.0
    }

    /// Prepends an entry to the event feed, keeping only the newest five.
    pub fn add_event(&mut self, event: GameLogEvent) {
        self.events.insert(0, event);
        self.events.truncate(EVENT_LOG_CAPACITY);
    }

    pub fn push_simulation_event(&mut self, event: GameEvent) {
        self.simulation_events.push(event);
    }

    /// Adds a visual effect. Effects are cosmetic and never change outcomes.
    pub fn spawn_effect(
        &mut self,
        x: f64,
        y: f64,
        lifetime: f64,
        radius: f64,
        style: EffectStyle,
        side: Option<Side>,
    ) {
        let id = self.allocate_id();
        self.effects.push(Effect {
            id,
            x,
            y,
            age: 0.0,
            lifetime,
            radius,
            style,
            side,
        });
    }

    /// Queues `event` to be emitted `delay` seconds from now.
    pub fn schedule_event(&mut self, delay: f64, event: GameEvent) {
        self.scheduled_events.push(ScheduledGameEvent {
            time: self.time + delay.max(0.0),
            event,
        });
    }

    #[must_use]
    pub fn unit_index(&self, id: EntityId) -> Option<usize> {
        self.units.iter().position(|unit| unit.id == id)
    }

    #[must_use]
    pub fn tower_index(&self, id: EntityId) -> Option<usize> {
        self.towers.iter().position(|tower| tower.id == id)
    }
}

/// Builds one side's opening state with the starter deck.
#[must_use]
pub fn make_side_state() -> SideState {
    let (hand, draw_pile) = deal_opening_hand(&STARTER_DECK);
    SideState {
        elixir: super::constants::STARTING_ELIXIR,
        hand,
        draw_pile,
        think_in: 0.55,
        cards_played: 0,
    }
}

/// Convenience for building a hand from a deck list.
#[must_use]
pub fn deal(deck: &[CardId]) -> (Vec<CardId>, Vec<CardId>) {
    deal_opening_hand(deck)
}
