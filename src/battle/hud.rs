//! Screen-space interface: hand, energy, timer, banners, controls and the result banner.

use bevy::prelude::*;

use super::{Battle, HAND_PANEL_HEIGHT};
use crate::game::{
    card_def, MatchPhase, Outcome, Side, OVERTIME_SECONDS, REGULATION_SECONDS, DOUBLE_ENERGY_AT,
    MAX_ENERGY,
};

const PANEL_COLOR: Color = Color::srgb(0.1, 0.12, 0.16);
const BAR_COLOR: Color = Color::srgb(0.16, 0.16, 0.22);
const ENERGY_COLOR: Color = Color::srgb(0.74, 0.32, 0.95);
const TEXT_COLOR: Color = Color::srgb(0.96, 0.96, 0.98);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Pause,
    Speed,
    NewBattle,
}

#[derive(Component)]
pub struct HandButton(pub usize);

#[derive(Component)]
pub struct ControlButton(pub Control);

#[derive(Component)]
pub struct EnergyFill;

/// Identifies which piece of text a `Text` entity shows, so one query can update them all.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudText {
    Timer,
    Banners,
    Message,
    Banner,
    Energy,
    Hand(usize),
    Control(Control),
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

pub fn spawn_hud(mut commands: Commands) {
    // Bottom panel that holds the hand and energy bar.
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

    // Energy bar with a fill and a label.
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
                BackgroundColor(ENERGY_COLOR),
                EnergyFill,
            ));
            bar.spawn((
                absolute(Val::Px(8.0), Val::Px(3.0)),
                text_bundle("", 16.0, TEXT_COLOR),
                HudText::Energy,
            ));
        });

    // Four-card hand. Key 1-4 and clicks both select.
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

    // Top-left: timer and phase.
    commands.spawn((
        absolute(Val::Px(12.0), Val::Px(10.0)),
        text_bundle("", 20.0, TEXT_COLOR),
        HudText::Timer,
    ));

    // Top-right: banners.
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
        HudText::Banners,
    ));

    // Control buttons under the timer.
    let controls = [
        (Control::Pause, 12.0, 96.0),
        (Control::Speed, 116.0, 96.0),
        (Control::NewBattle, 220.0, 130.0),
    ];
    for (control, left, width) in controls {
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
            ))
            .with_children(|button| {
                button.spawn((
                    text_bundle("", 15.0, TEXT_COLOR),
                    HudText::Control(control),
                ));
            });
    }

    // Status line under the controls.
    commands.spawn((
        absolute(Val::Px(12.0), Val::Px(84.0)),
        text_bundle("", 15.0, TEXT_COLOR),
        HudText::Message,
    ));

    // Result banner in the middle of the arena.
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
        HudText::Banner,
    ));
}

fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).ceil() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

fn timer_text(battle: &Battle) -> String {
    let game = &battle.game;
    match game.phase {
        MatchPhase::Regulation => {
            let label = if game.time >= DOUBLE_ENERGY_AT {
                "Double energy"
            } else {
                "Regulation"
            };
            format!("{}  {}", clock(REGULATION_SECONDS - game.time), label)
        }
        MatchPhase::Overtime => format!(
            "Overtime  {}",
            clock(REGULATION_SECONDS + OVERTIME_SECONDS - game.time)
        ),
        MatchPhase::Tiebreaker => "Tiebreaker".to_string(),
        MatchPhase::Finished => "Battle over".to_string(),
    }
}

fn hand_color(battle: &Battle, slot: usize) -> Color {
    let Some(card_id) = battle.hand_card(slot) else {
        return BAR_COLOR;
    };
    if battle.selected == Some(card_id) {
        return Color::srgb(0.85, 0.65, 0.15);
    }
    let affordable = (card_def(card_id).cost as f64) <= battle.game.side(Side::Blue).energy;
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

pub fn update_hud(
    battle: Res<Battle>,
    mut texts: Query<(&mut Text, &HudText)>,
    mut hand: Query<(&HandButton, &mut BackgroundColor)>,
    mut fills: Query<&mut Node, With<EnergyFill>>,
) {
    let game = &battle.game;
    let energy = game.side(Side::Blue).energy;

    for (slot, mut color) in &mut hand {
        color.0 = hand_color(&battle, slot.0);
    }

    for mut fill in &mut fills {
        fill.width = Val::Percent((energy / MAX_ENERGY * 100.0).clamp(0.0, 100.0) as f32);
    }

    for (mut text, kind) in &mut texts {
        let value = match *kind {
            HudText::Timer => timer_text(&battle),
            HudText::Banners => format!(
                "Blue {}  -  {} Red",
                game.banner_count(Side::Blue),
                game.banner_count(Side::Red)
            ),
            HudText::Message => battle.message.clone(),
            HudText::Energy => format!("Energy {}", energy.floor() as u32),
            HudText::Hand(slot) => match battle.hand_card(slot) {
                Some(card_id) => {
                    let card = card_def(card_id);
                    format!("[{}] {}\n{} energy", slot + 1, card.name, card.cost)
                }
                None => String::new(),
            },
            HudText::Control(Control::Pause) => {
                (if battle.paused { "Resume" } else { "Pause" }).to_string()
            }
            HudText::Control(Control::Speed) => format!("Speed {}x", battle.speed()),
            HudText::Control(Control::NewBattle) => "New battle".to_string(),
            HudText::Banner => match game.winner {
                Some(Outcome::Winner(Side::Blue)) => "Victory!  Press N for a new battle".to_string(),
                Some(Outcome::Winner(Side::Red)) => "Defeat.  Press N for a new battle".to_string(),
                Some(Outcome::Draw) => "Draw!  Press N for a new battle".to_string(),
                None => String::new(),
            },
        };
        set_text(&mut text, value);
    }
}
