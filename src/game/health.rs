use super::effects::{spawn_effect, NewEffect};
use super::state::add_event;
use super::types::{EffectStyle, GameEvent, GameLogEvent, GameState, TowerKind};

pub fn damage_target(state: &mut GameState, target_id: u32, damage: f64) {
    if let Some(index) = state
        .units
        .iter()
        .position(|candidate| candidate.id == target_id)
    {
        let was_alive = state.units[index].health.hp > 0.0;
        state.units[index].health.hp -= damage;
        let unit = state.units[index];
        let died = was_alive && unit.health.hp <= 0.0;
        if died {
            state.simulation_events.push(GameEvent::UnitDied {
                unit_id: unit.id,
                unit_type: unit.r#type,
                side: unit.side,
            });
        }
        spawn_effect(
            state,
            NewEffect {
                x: unit.transform.x,
                y: unit.transform.y,
                lifetime: 0.22,
                radius: 11.0,
                style: EffectStyle::Hit,
                side: None,
            },
        );
        if died {
            spawn_effect(
                state,
                NewEffect {
                    x: unit.transform.x,
                    y: unit.transform.y,
                    lifetime: 0.42,
                    radius: 25.0,
                    style: EffectStyle::Death,
                    side: Some(unit.side),
                },
            );
        }
        return;
    }

    let Some(index) = state
        .towers
        .iter()
        .position(|candidate| candidate.id == target_id)
    else {
        return;
    };
    if state.towers[index].hp <= 0.0 {
        return;
    }

    state.towers[index].hp = (state.towers[index].hp - damage).max(0.0);
    let tower = state.towers[index];
    spawn_effect(
        state,
        NewEffect {
            x: tower.x,
            y: tower.y,
            lifetime: 0.24,
            radius: 30.0,
            style: EffectStyle::Hit,
            side: Some(tower.side),
        },
    );

    if tower.hp == 0.0 {
        spawn_effect(
            state,
            NewEffect {
                x: tower.x,
                y: tower.y,
                lifetime: 0.55,
                radius: 48.0,
                style: EffectStyle::Death,
                side: Some(tower.side),
            },
        );
    }

    if tower.kind == TowerKind::King && !tower.activated {
        state.towers[index].activated = true;
        state.simulation_events.push(GameEvent::TowerActivated {
            tower_id: tower.id,
            side: tower.side,
        });
    }

    if tower.hp == 0.0 {
        add_event(
            state,
            GameLogEvent::TowerDestroyed {
                side: tower.side,
                tower_kind: tower.kind,
            },
        );

        if tower.kind == TowerKind::Princess {
            state.simulation_events.push(GameEvent::TowerDestroyed {
                tower_id: tower.id,
                tower_kind: TowerKind::Princess,
                side: tower.side,
            });
            let king = state.towers.iter_mut().find(|candidate| {
                candidate.side == tower.side && candidate.kind == TowerKind::King
            });
            if let Some(king) = king {
                if !king.activated {
                    king.activated = true;
                    let event = GameEvent::TowerActivated {
                        tower_id: king.id,
                        side: king.side,
                    };
                    state.simulation_events.push(event);
                }
            }
        } else {
            state.simulation_events.push(GameEvent::TowerDestroyed {
                tower_id: tower.id,
                tower_kind: TowerKind::King,
                side: tower.side,
            });
        }
    }
}
