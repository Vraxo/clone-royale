use bevy::prelude::*;

use super::{Battle, HAND_PANEL_HEIGHT};
use crate::game::{
    card_def, GameState, MatchPhase, Side, DOUBLE_ELIXIR_STARTS_AT, MAX_ELIXIR,
    OVERTIME_SECONDS, OVERTIME_TRIPLE_ELIXIR_STARTS_AT, REGULATION_SECONDS,
};
use crate::session::hud::PLAY_AGAIN_LABEL;

const PANEL_COLOR: Color = Color::srgb(0.1, 0.12, 0.16);
const BAR_COLOR: Color = Color::srgb(0.16, 0.16, 0.22);
const ELIXIR_COLOR: Color = Color::srgb(0.74, 0.32, 0.95);
const TEXT_COLOR: Color = Color::srgb(0.96, 0.96, 0.98);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Pause,
    Speed,
    NewBattle,
    /// Held: rewinds one step per repeat.
    StepBack,
    /// Held: advances one step per repeat.
    Step,
    WatchReplay,
    ExitReplay,
    ReplayPlayPause,
}

/// When a control is shown. `update_gates` applies this each frame.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Always,
    /// Hidden during a replay.
    NotReplay,
    /// Live battle still in progress.
    Live,
    /// Only during a replay.
    Replay,
    /// After a finished battle that has a replay to watch.
    WatchReplay,
}

#[derive(Component)]
pub struct HandButton(pub usize);

#[derive(Component)]
pub struct ControlButton(pub Control);

#[derive(Component)]
pub struct ElixirFill;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudText {
    Timer,
    Crowns,
    Feed,
    Stats,
    Message,
    Elixir,
    Hand(usize),
    Control(Control),
    ReplayClock,
    Result,
}

fn text_bundle(value: &str, size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (
        Text::new(value),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(color),
    )
}

fn absolute(left: Val, top: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left,
        top,
        ..default()
    }
}

fn visibility_for(show: bool) -> Visibility {
    if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

pub fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            bottom: Val::Px(0.0),
            height: Val::Px(HAND_PANEL_HEIGHT),
            ..default()
        },
        BackgroundColor(PANEL_COLOR),
    ));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                right: Val::Px(12.0),
                bottom: Val::Px(116.0),
                height: Val::Px(24.0),
                ..default()
            },
            BackgroundColor(BAR_COLOR),
        ))
        .with_children(|bar| {
            bar.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    width: Val::Percent(50.0),
                    ..default()
                },
                BackgroundColor(ELIXIR_COLOR),
                ElixirFill,
            ));
            bar.spawn((
                absolute(Val::Px(8.0), Val::Px(3.0)),
                text_bundle("", 16.0, TEXT_COLOR),
                HudText::Elixir,
            ));
        });

    for slot in 0..4 {
        commands
            .spawn((
                Button,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(12.0 + slot as f32 * 131.0),
                    bottom: Val::Px(14.0),
                    width: Val::Px(120.0),
                    height: Val::Px(88.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(BAR_COLOR),
                HandButton(slot),
            ))
            .with_children(|button| {
                button.spawn((
                    text_bundle("", 15.0, TEXT_COLOR),
                    TextLayout {
                        justify: JustifyText::Center,
                        ..default()
                    },
                    HudText::Hand(slot),
                ));
            });
    }

    commands.spawn((
        absolute(Val::Px(12.0), Val::Px(10.0)),
        text_bundle("", 20.0, TEXT_COLOR),
        HudText::Timer,
    ));

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(12.0),
            top: Val::Px(10.0),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: 20.0,
            ..default()
        },
        TextColor(TEXT_COLOR),
        HudText::Crowns,
    ));

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(12.0),
            top: Val::Px(40.0),
            width: Val::Px(300.0),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: 13.0,
            ..default()
        },
        TextColor(TEXT_COLOR),
        TextLayout {
            justify: JustifyText::Right,
            ..default()
        },
        HudText::Feed,
    ));

    commands.spawn((
        absolute(Val::Px(12.0), Val::Px(128.0)),
        text_bundle("", 13.0, TEXT_COLOR),
        HudText::Stats,
    ));

    // Left, width, and gate for each control. Replay and live controls share
    // slots, so only one set is visible at a time.
    let controls = [
        (Control::Pause, 12.0, 96.0, Gate::Live),
        (Control::Speed, 116.0, 96.0, Gate::Always),
        (Control::NewBattle, 220.0, 130.0, Gate::NotReplay),
        (Control::StepBack, 358.0, 80.0, Gate::Live),
        (Control::Step, 446.0, 80.0, Gate::Live),
        (Control::WatchReplay, 358.0, 170.0, Gate::WatchReplay),
        (Control::ReplayPlayPause, 12.0, 96.0, Gate::Replay),
        (Control::ExitReplay, 220.0, 130.0, Gate::Replay),
    ];
    for (control, left, width, gate) in controls {
        commands
            .spawn((
                Button,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(left),
                    top: Val::Px(44.0),
                    width: Val::Px(width),
                    height: Val::Px(30.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(BAR_COLOR),
                ControlButton(control),
                gate,
                Visibility::Inherited,
            ))
            .with_children(|button| {
                button.spawn((
                    text_bundle("", 15.0, TEXT_COLOR),
                    HudText::Control(control),
                ));
            });
    }

    commands.spawn((
        absolute(Val::Px(12.0), Val::Px(152.0)),
        text_bundle("", 15.0, TEXT_COLOR),
        HudText::ReplayClock,
        Gate::Replay,
        Visibility::Inherited,
    ));

    commands.spawn((
        absolute(Val::Px(12.0), Val::Px(84.0)),
        text_bundle("", 15.0, TEXT_COLOR),
        HudText::Message,
    ));

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(10.0),
            right: Val::Percent(10.0),
            top: Val::Px(400.0),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: 42.0,
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.85, 0.3)),
        TextLayout {
            justify: JustifyText::Center,
            ..default()
        },
        HudText::Result,
    ));
}

/// Whole seconds, rounded up, as `m:ss`.
fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).ceil() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

fn timer_text(game: &GameState) -> String {
    match game.phase {
        MatchPhase::Regulation => {
            let label = if game.time >= DOUBLE_ELIXIR_STARTS_AT {
                "Double elixir"
            } else {
                "Regulation"
            };
            format!("{}  {}", clock(REGULATION_SECONDS - game.time), label)
        }
        MatchPhase::Overtime => {
            let overtime_time = game.time - REGULATION_SECONDS;
            let label = if overtime_time >= OVERTIME_TRIPLE_ELIXIR_STARTS_AT {
                "Overtime, triple elixir"
            } else {
                "Overtime"
            };
            format!(
                "{}  {}",
                clock(REGULATION_SECONDS + OVERTIME_SECONDS - game.time),
                label
            )
        }
        MatchPhase::Tiebreaker => "Tiebreaker".to_string(),
        MatchPhase::Finished => "Battle over".to_string(),
    }
}

fn hand_color(battle: &Battle, slot: usize) -> Color {
    let Some(card_id) = battle.hand_card(slot) else {
        return BAR_COLOR;
    };
    if battle.session.selected_card() == Some(card_id) {
        return Color::srgb(0.85, 0.65, 0.15);
    }
    let affordable = card_def(card_id).cost <= battle.game().side(Side::Blue).elixir;
    if affordable {
        Color::srgb(0.18, 0.3, 0.55)
    } else {
        Color::srgb(0.22, 0.22, 0.25)
    }
}

fn set_text(text: &mut Text, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

/// Shows or hides gated controls. Runs every frame so the set matches the
/// battle state (live, finished, or replaying).
pub fn update_gates(battle: Res<Battle>, mut gated: Query<(&mut Visibility, &Gate)>) {
    let replaying = battle.session.is_replaying();
    let game_over = battle.game().game_over;
    let live = !replaying && !game_over;
    let watch = battle.session.last_replay().is_some() && !replaying;

    for (mut visibility, gate) in &mut gated {
        let show = match gate {
            Gate::Always => true,
            Gate::NotReplay => !replaying,
            Gate::Live => live,
            Gate::Replay => replaying,
            Gate::WatchReplay => watch,
        };
        let target = visibility_for(show);
        if *visibility != target {
            *visibility = target;
        }
    }
}

pub fn update_hud(
    battle: Res<Battle>,
    mut texts: Query<(&mut Text, &HudText)>,
    mut hand: Query<(&HandButton, &mut BackgroundColor)>,
    mut fills: Query<&mut Node, With<ElixirFill>>,
) {
    let game = battle.game();
    let snapshot = battle.session.hud_snapshot();
    let elixir = game.side(Side::Blue).elixir;

    for (slot, mut color) in &mut hand {
        color.0 = hand_color(&battle, slot.0);
    }

    for mut fill in &mut fills {
        fill.width = Val::Percent((elixir / MAX_ELIXIR * 100.0).clamp(0.0, 100.0) as f32);
    }

    for (mut text, kind) in &mut texts {
        let value = match *kind {
            HudText::Timer => timer_text(game),
            HudText::Crowns => format!(
                "Crowns  Blue {}  -  {} Red",
                snapshot.crowns_player, snapshot.crowns_opponent
            ),
            HudText::Feed => snapshot.feed.join("\n"),
            HudText::Stats => format!(
                "Blue: {} units, {} towers, {} played     Red: {} units, {} towers, {} played",
                snapshot.player.units,
                snapshot.player.towers,
                snapshot.player.cards_played,
                snapshot.opponent.units,
                snapshot.opponent.towers,
                snapshot.opponent.cards_played,
            ),
            HudText::Message => snapshot.placement.clone(),
            HudText::Elixir => format!("Elixir {}", elixir.floor() as u32),
            HudText::Hand(slot) => match battle.hand_card(slot) {
                Some(card_id) => {
                    let card = card_def(card_id);
                    format!("[{}] {}\n{} elixir", slot + 1, card.name, card.cost as u32)
                }
                None => String::new(),
            },
            HudText::Control(Control::Pause) => {
                (if snapshot.paused { "Resume" } else { "Pause" }).to_string()
            }
            HudText::Control(Control::Speed) => format!("Speed {}x", snapshot.speed),
            HudText::Control(Control::NewBattle) => {
                (if game.game_over { PLAY_AGAIN_LABEL } else { "New battle" }).to_string()
            }
            HudText::Control(Control::StepBack) => "<< Back".to_string(),
            HudText::Control(Control::Step) => ">> Step".to_string(),
            HudText::Control(Control::WatchReplay) => "Watch replay".to_string(),
            HudText::Control(Control::ExitReplay) => "Exit replay".to_string(),
            HudText::Control(Control::ReplayPlayPause) => {
                (if snapshot.paused { "Play" } else { "Pause" }).to_string()
            }
            HudText::ReplayClock => snapshot.replay_clock.clone().unwrap_or_default(),
            HudText::Result => match &snapshot.result {
                Some(result) => format!(
                    "{}  {}\n{}, press N",
                    result.title, result.summary, PLAY_AGAIN_LABEL
                ),
                None => String::new(),
            },
        };
        set_text(&mut text, value);
    }
}
