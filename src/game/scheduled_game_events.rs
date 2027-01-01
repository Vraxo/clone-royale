use super::types::{GameEvent, GameState, ScheduledGameEvent};

pub fn schedule_game_event(state: &mut GameState, delay: f64, event: GameEvent) {
    state.scheduled_events.push(ScheduledGameEvent {
        time: state.time + delay.max(0.0),
        event,
    });
}

pub fn update_scheduled_game_events(state: &mut GameState) {
    let time = state.time;
    let mut due: Vec<ScheduledGameEvent> = state
        .scheduled_events
        .iter()
        .copied()
        .filter(|scheduled| scheduled.time <= time)
        .collect();
    state
        .scheduled_events
        .retain(|scheduled| scheduled.time > time);

    // Stable, like Array.prototype.sort.
    due.sort_by(|first, second| first.time.total_cmp(&second.time));
    state
        .simulation_events
        .extend(due.into_iter().map(|scheduled| scheduled.event));
}
