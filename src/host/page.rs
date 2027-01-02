//! The page: what `index.html` and the style sheets are to the original.
//!
//! The ported modules keep the text and state of page elements as plain data
//! (`BattleHud`, `BattleOverlay`, `GameNavigation`, ...). This module draws
//! that data with Bevy UI and lays it out the way the style sheets do.
//!
//! The battle HUD (`HUD_CSS` in `battleOverlay.ts`) is followed rule by rule.
//! The rest of the page (top bar, game menu, result panel, replay controls,
//! home screen) keeps the original's texts, sizes and colours but not every
//! decoration: the original has some 4500 lines of CSS with gradients, inset
//! shadows and blurs that Bevy UI does not draw.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::ui::RelativeCursorPosition;

use crate::audio::audio_settings::volume_label;
use crate::battle::battle_input::speed_label;
use crate::battle::render::battle_overlay::ClockMode;
use crate::game_main::Game;
use crate::platform::document::GameScreen;

// ------------------------------------------------------------------ colours

/// A CSS colour, `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, as the numbers written.
#[must_use]
pub fn css_srgba(hex: &str) -> Srgba {
    let digits: Vec<u8> = hex
        .trim_start_matches('#')
        .chars()
        .filter_map(|digit| digit.to_digit(16).map(|value| value as u8))
        .collect();
    let (red, green, blue, alpha) = match digits.len() {
        3 | 4 => (
            digits[0] * 17,
            digits[1] * 17,
            digits[2] * 17,
            digits.get(3).map_or(255, |value| value * 17),
        ),
        6 | 8 => (
            digits[0] * 16 + digits[1],
            digits[2] * 16 + digits[3],
            digits[4] * 16 + digits[5],
            if digits.len() == 8 {
                digits[6] * 16 + digits[7]
            } else {
                255
            },
        ),
        _ => (255, 0, 255, 255),
    };
    Srgba::rgba_u8(red, green, blue, alpha)
}

/// `rgba(red, green, blue, alpha)` as the numbers written.
#[must_use]
pub fn rgba_srgba(red: u8, green: u8, blue: u8, alpha: f32) -> Srgba {
    Srgba::new(
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
        alpha,
    )
}

/// A translucent colour that looks here as it does in a browser.
///
/// A browser mixes a translucent colour with what is behind it in sRGB
/// numbers; Bevy mixes light intensities. For the same alpha a dark veil
/// therefore darkens less here. For a black veil the alpha that gives the
/// browser's result is `1 - (1 - alpha)^2.2` whatever is behind it, and for
/// the dark blues of this page that is close. Light and mid colours are left
/// alone: no single alpha is right for them.
fn browser_alpha(color: Srgba) -> Color {
    let brightest = color.red.max(color.green).max(color.blue);
    if color.alpha < 1.0 && brightest <= 0.376 {
        Color::Srgba(color.with_alpha(1.0 - (1.0 - color.alpha).powf(2.2)))
    } else {
        Color::Srgba(color)
    }
}

/// A CSS colour, `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, for drawing.
#[must_use]
pub fn css(hex: &str) -> Color {
    browser_alpha(css_srgba(hex))
}

fn rgba(red: u8, green: u8, blue: u8, alpha: f32) -> Color {
    browser_alpha(rgba_srgba(red, green, blue, alpha))
}

/// The fonts of the page.
#[derive(Resource, Clone)]
pub struct PageFonts {
    /// "Supercell Magic": headings and the battle HUD.
    pub magic: Handle<Font>,
    /// The page's own font, `"Segoe UI", Arial, sans-serif`, at its bold
    /// weights (`font-weight` 700 to 900). The program cannot count on a
    /// system font, so it brings DejaVu Sans for the `sans-serif` at the end
    /// of that list; letters are a little wider than in Segoe UI.
    pub sans: Handle<Font>,
    /// The same at normal weight.
    pub sans_regular: Handle<Font>,
}

/// The size of the page in CSS pixels.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct PageSize(pub Vec2);

/// An element that reacts to the pointer, named after the original's element ids.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// `#game-menu-toggle`
    GameMenuToggle,
    /// `#close-game-menu`
    CloseGameMenu,
    /// `#return-main-menu`
    ReturnMainMenu,
    /// The `<summary>` of `details.debug-controls`: opens and closes the simulation tools.
    SimulationTools,
    /// `#new-battle`
    NewBattle,
    /// `#pause`
    Pause,
    /// `#step-back`
    StepBack,
    /// `#step`
    Step,
    /// `#speed`
    Speed,
    /// `#sound-effects-volume`
    SoundEffectsVolume,
    /// `#music-volume`
    MusicVolume,
    /// `#play-again`
    PlayAgain,
    /// `#watch-replay`
    WatchReplay,
    /// `#replay-exit`
    ReplayExit,
    /// `#replay-play`
    ReplayPlay,
    /// `#replay-speed`
    ReplaySpeed,
    /// `#replay-timeline`
    ReplayTimeline,
    /// `#menu-play`
    MenuPlay,
    /// `#menu-settings`
    MenuSettings,
    /// `#menu-replays`
    MenuReplays,
    /// `#replays-back`
    ReplaysBack,
    /// `#replays-done`
    ReplaysDone,
    /// `#replays-refresh`
    ReplaysRefresh,
    /// The "WATCH" button of a row of `#local-replay-list`.
    WatchLocalReplay(usize),
}

impl Control {
    /// The control with this element id in the original's page, for example
    /// `menu-play`. Two have no id there: `simulation-tools` (the `<summary>`
    /// of the simulation tools) and `local-replay-<N>` (the button of row N,
    /// counted from 0, of the replays saved on this device).
    #[must_use]
    pub fn from_element_id(id: &str) -> Option<Self> {
        Some(match id {
            "game-menu-toggle" => Control::GameMenuToggle,
            "close-game-menu" => Control::CloseGameMenu,
            "return-main-menu" => Control::ReturnMainMenu,
            "simulation-tools" => Control::SimulationTools,
            "new-battle" => Control::NewBattle,
            "pause" => Control::Pause,
            "step-back" => Control::StepBack,
            "step" => Control::Step,
            "speed" => Control::Speed,
            "sound-effects-volume" => Control::SoundEffectsVolume,
            "music-volume" => Control::MusicVolume,
            "play-again" => Control::PlayAgain,
            "watch-replay" => Control::WatchReplay,
            "replay-exit" => Control::ReplayExit,
            "replay-play" => Control::ReplayPlay,
            "replay-speed" => Control::ReplaySpeed,
            "replay-timeline" => Control::ReplayTimeline,
            "menu-play" => Control::MenuPlay,
            "menu-settings" => Control::MenuSettings,
            "menu-replays" => Control::MenuReplays,
            "replays-back" => Control::ReplaysBack,
            "replays-done" => Control::ReplaysDone,
            "replays-refresh" => Control::ReplaysRefresh,
            other => Control::WatchLocalReplay(other.strip_prefix("local-replay-")?.parse().ok()?),
        })
    }

    /// `<input type="range">` rather than a button.
    #[must_use]
    pub fn is_slider(self) -> bool {
        matches!(
            self,
            Control::SoundEffectsVolume | Control::MusicVolume | Control::ReplayTimeline
        )
    }

    /// Inside `.control-panel` (or its toggle): a press here does not close the game menu.
    #[must_use]
    pub fn is_in_game_menu(self) -> bool {
        matches!(
            self,
            Control::GameMenuToggle
                | Control::CloseGameMenu
                | Control::ReturnMainMenu
                | Control::SimulationTools
                | Control::NewBattle
                | Control::Pause
                | Control::StepBack
                | Control::Step
                | Control::Speed
                | Control::SoundEffectsVolume
                | Control::MusicVolume
        )
    }
}

/// An element that takes pointer events without doing anything with them: it
/// covers the battlefield, so presses on it are not orders to deploy.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    /// `.control-panel`
    GameMenuPanel,
    /// Anything else.
    Other,
}

/// What the pointer is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Control(Control),
    Blocker(Blocker),
}

/// Where the page's reactive elements are on screen, in CSS pixels, topmost last.
#[derive(Resource, Default)]
pub struct PageRects {
    rects: Vec<(Target, Rect, u32)>,
}

impl PageRects {
    /// Nothing has been measured yet: the page is not laid out.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    /// Where `control` is, if it is on screen.
    #[must_use]
    pub fn rect_of(&self, control: Control) -> Option<Rect> {
        self.rects
            .iter()
            .find(|(target, _, _)| *target == Target::Control(control))
            .map(|(_, rect, _)| *rect)
    }

    /// The topmost element at `point`.
    #[must_use]
    pub fn target_at(&self, point: Vec2) -> Option<(Target, Rect)> {
        self.rects
            .iter()
            .filter(|(_, rect, _)| rect.contains(point))
            .max_by_key(|(_, _, order)| *order)
            .map(|(target, rect, _)| (*target, *rect))
    }
}

/// A text of the page that follows the game's state.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readout {
    Clock,
    Mode,
    Hint,
    ElixirLabel,
    NoticeTitle,
    NoticeSubtitle,
    NextCost,
    HandCost(usize),
    MatchStatus,
    PauseButton,
    SpeedButton,
    SoundEffectsValue,
    MusicValue,
    ResultTitle,
    ResultSummary,
    PlayAgainButton,
    ReplayTime,
    ReplayPlayButton,
    ReplaySpeed,
    ReplayLibraryStatus,
    PreparationStatus,
    PreparationPercent,
    BlueUnits,
    BlueTowers,
    BluePlayed,
    RedUnits,
    RedTowers,
    RedPlayed,
    YourSide,
    OpponentSide,
    /// The triangle in front of "Simulation tools": it points down when they are open.
    SimulationToolsMarker,
}

/// An element that is only there under a condition (`hidden`, `display: none`).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownWhen {
    /// `body[data-screen="battle"]`: top bar and workspace.
    BattleScreen,
    /// `.main-menu`
    HomeScreen,
    /// `#replays-page`
    ReplaysPage,
    /// `body[data-controls-open="true"]`
    GameMenu,
    /// `#match-result`
    MatchResult,
    /// `#watch-replay`
    WatchReplayButton,
    /// `#replay-controls`
    ReplayControls,
    /// `#battle-preparation`
    Preparation,
    /// `.cr3d-notice[data-visible="true"]`
    Notice,
    /// `details.debug-controls` is open.
    SimulationTools,
}

/// Parts of the battle HUD that the layout and the game state reach for.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudPart {
    ClockRow,
    ClockBox,
    ModeRow,
    HintRow,
    ElixirRow,
    ElixirBar,
    ElixirFill,
    ElixirLabel,
    HandRow,
    Hand,
    Next,
    NextImage,
    Card(usize),
    CardImage(usize),
    CardCharge(usize),
    NoticeBox,
    GameMenuPanel,
    ResultPanel,
    PreparationFill,
    SliderFill(Control),
    ReplayList,
    /// `#event-feed`
    EventFeed,
    /// The thumb of a slider.
    SliderThumb(Control),
}

/// The shade over a card that is not paid for yet (`assets/shaders/card_charge.wgsl`).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct CardCharge {
    /// x: the paid part of the card's cost, from 0 to 1.
    #[uniform(0)]
    pub values: Vec4,
}

impl UiMaterial for CardCharge {
    fn fragment_shader() -> ShaderRef {
        "shaders/card_charge.wgsl".into()
    }
}

/// A `linear-gradient(...)` background with the element's border, drawn by
/// `assets/shaders/gradient.wgsl`. Bevy UI has no gradients of its own.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Gradient {
    #[uniform(0)]
    pub from: Vec4,
    #[uniform(0)]
    pub middle: Vec4,
    #[uniform(0)]
    pub second_middle: Vec4,
    #[uniform(0)]
    pub to: Vec4,
    #[uniform(0)]
    pub border: Vec4,
    /// x: the angle in radians, y: where the first middle stop is (0 for none),
    /// z: the border's width, w: the element's opacity.
    #[uniform(0)]
    pub values: Vec4,
    /// x: where the second middle stop is (0 for none).
    #[uniform(0)]
    pub more_values: Vec4,
}

impl UiMaterial for Gradient {
    fn fragment_shader() -> ShaderRef {
        "shaders/gradient.wgsl".into()
    }
}

/// The gradient an element is filled with: the data of its [`Gradient`] material.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct GradientFill {
    /// The CSS angle in degrees: 180 runs from the top edge to the bottom edge.
    pub angle: f32,
    pub from: Srgba,
    /// Up to two colour stops between the ends, each with its place (0 to 1), in order.
    pub middle: Vec<(Srgba, f32)>,
    pub to: Srgba,
    /// The border's width in pixels and its colour.
    pub border: Option<(f32, Srgba)>,
    /// `opacity`
    pub opacity: f32,
}

impl GradientFill {
    fn new(angle: f32, from: Srgba, to: Srgba) -> GradientFill {
        GradientFill {
            angle,
            from,
            middle: Vec::new(),
            to,
            border: None,
            opacity: 1.0,
        }
    }

    /// Adds a colour stop between the ends. The shader takes two.
    fn middle(mut self, color: Srgba, at: f32) -> GradientFill {
        debug_assert!(
            self.middle.len() < 2,
            "the gradient shader takes two middle stops"
        );
        self.middle.push((color, at));
        self
    }

    fn border(mut self, width: f32, color: Srgba) -> GradientFill {
        self.border = Some((width, color));
        self
    }

    fn material(&self) -> Gradient {
        let (middle, at) = self.middle.first().copied().unwrap_or((self.from, 0.0));
        let (second_middle, second_at) = self.middle.get(1).copied().unwrap_or((self.to, 0.0));
        let (width, border) = self.border.unwrap_or((0.0, self.from));
        Gradient {
            from: self.from.to_vec4(),
            middle: middle.to_vec4(),
            second_middle: second_middle.to_vec4(),
            to: self.to.to_vec4(),
            border: border.to_vec4(),
            values: Vec4::new(self.angle.to_radians(), at, width, self.opacity),
            more_values: Vec4::new(second_at, 0.0, 0.0, 0.0),
        }
    }
}

/// Gives every element with a [`GradientFill`] its material, and keeps it up to date.
#[allow(clippy::type_complexity)]
pub fn attach_gradients(
    mut commands: Commands,
    mut gradients: ResMut<Assets<Gradient>>,
    changed: Query<(Entity, &GradientFill, Option<&MaterialNode<Gradient>>), Changed<GradientFill>>,
) {
    for (entity, fill, material) in &changed {
        match material.and_then(|material| gradients.get_mut(&material.0)) {
            Some(existing) => *existing = fill.material(),
            None => {
                commands
                    .entity(entity)
                    .insert(MaterialNode(gradients.add(fill.material())));
            }
        }
    }
}

// ------------------------------------------------------------------ building blocks

fn label(value: &str, font: &Handle<Font>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont {
            font: font.clone(),
            font_size: size,
            ..default()
        },
        TextColor(color),
    )
}

/// One layer of a `box-shadow` (not `inset`): colour, offset downwards, blur, spread.
fn drop_shadow(color: Color, y: f32, blur: f32, spread: f32) -> ShadowStyle {
    ShadowStyle {
        color,
        x_offset: Val::Px(0.0),
        y_offset: Val::Px(y),
        spread_radius: Val::Px(spread),
        blur_radius: Val::Px(blur),
    }
}

/// A `box-shadow` from its layers in the order CSS lists them, nearest first.
/// Inset layers (highlights along an edge) are not drawn.
fn shadows(nearest_first: Vec<ShadowStyle>) -> BoxShadow {
    BoxShadow(nearest_first.into_iter().rev().collect())
}

/// `font-size: clamp(<min>px, <vw>vw, <max>px)`
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ClampedFont {
    pub min: f32,
    pub vw: f32,
    pub max: f32,
}

/// Keeps every [`ClampedFont`] text at the size the page's width gives it.
pub fn sync_clamped_fonts(size: Res<PageSize>, mut texts: Query<(&ClampedFont, &mut TextFont)>) {
    for (clamp, mut font) in &mut texts {
        let wanted = (size.0.x * clamp.vw / 100.0).clamp(clamp.min, clamp.max);
        if font.font_size != wanted {
            font.font_size = wanted;
        }
    }
}

/// The values of an element that an `@media` rule of the original can change.
pub struct MediaStyle {
    /// The element's box.
    pub node: Node,
    /// `font-size`, when the element is a text.
    pub font_size: Option<f32>,
    /// `border-radius`
    pub radius: Option<f32>,
    /// `border-color`. Bevy has one colour for the four sides.
    pub border_color: Option<Color>,
}

/// What the original's `@media` rules give one element. The function gets the
/// page's size and sets the values for it, with and without the rule. It is
/// written where the element is made. [`sync_media`] calls it.
///
/// The screens that [`sync_sized_screens`] builds do not need this: they are
/// built again for the new size.
#[derive(Component, Clone, Copy)]
pub struct Media(pub fn(Vec2, &mut MediaStyle));

/// Gives every element with a [`Media`] the values for the page's size.
#[allow(clippy::type_complexity)]
pub fn sync_media(
    size: Res<PageSize>,
    mut elements: Query<(
        &Media,
        &mut Node,
        Option<&mut TextFont>,
        Option<&mut BorderRadius>,
        Option<&mut BorderColor>,
    )>,
) {
    for (media, mut node, font, radius, border) in &mut elements {
        let mut style = MediaStyle {
            node: node.clone(),
            font_size: None,
            radius: None,
            border_color: None,
        };
        (media.0)(size.0, &mut style);
        if *node != style.node {
            *node = style.node;
        }
        if let (Some(wanted), Some(mut font)) = (style.font_size, font) {
            if font.font_size != wanted {
                font.font_size = wanted;
            }
        }
        if let (Some(wanted), Some(mut radius)) = (style.radius, radius) {
            let corners = BorderRadius::all(Val::Px(wanted));
            if *radius != corners {
                *radius = corners;
            }
        }
        if let (Some(wanted), Some(mut border)) = (style.border_color, border) {
            if border.0 != wanted {
                border.0 = wanted;
            }
        }
    }
}

/// `@media (max-width: 640px) and (orientation: portrait)`
fn narrow_portrait(page: Vec2) -> bool {
    page.x <= 640.0 && page.y >= page.x
}

/// `text-shadow: 0 <y>px ... <color>`
fn shadow(y: f32, color: &str) -> TextShadow {
    TextShadow {
        offset: Vec2::new(0.0, y),
        color: css(color),
    }
}

fn fill_parent() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        top: Val::Px(0.0),
        bottom: Val::Px(0.0),
        ..default()
    }
}

/// A full-width strip whose only job is to centre its child horizontally
/// (`left: 50%; transform: translateX(-50%)`).
fn centered_row() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

#[derive(Clone)]
struct ButtonStyle {
    background: Color,
    border: Color,
    text: Color,
    font_size: f32,
    min_height: f32,
    padding: f32,
    radius: f32,
    /// A gradient (with the border) in place of `background` and `border`.
    fill: Option<GradientFill>,
    shadow: Option<BoxShadow>,
    /// What `@media` rules change about the button's box.
    media: Option<Media>,
    /// What `@media` rules change about the button's text.
    text_media: Option<Media>,
}

/// `.replay-controls button`
fn replay_button() -> ButtonStyle {
    ButtonStyle {
        background: css("#193d5c"),
        border: rgba(167, 198, 221, 0.35),
        text: css("#f4f0e7"),
        font_size: 10.0,
        min_height: 32.0,
        padding: 10.0,
        radius: 6.0,
        fill: None,
        shadow: None,
        // @media (max-width: 480px) { min-height: 30px; padding: 4px 7px; font-size: 9px }
        // (A button's padding above and below never shows: its text is lower
        // than the least height leaves room for.)
        media: Some(Media(|page, style| {
            let small = page.x <= 480.0;
            style.node.min_height = Val::Px(if small { 30.0 } else { 32.0 });
            style.node.padding = UiRect::horizontal(Val::Px(if small { 7.0 } else { 10.0 }));
        })),
        text_media: Some(Media(|page, style| {
            style.font_size = Some(if page.x <= 480.0 { 9.0 } else { 10.0 });
        })),
    }
}

fn spawn_button(
    parent: &mut ChildSpawnerCommands,
    control: Control,
    text: &str,
    readout: Option<Readout>,
    style: &ButtonStyle,
    fonts: &PageFonts,
    node: Node,
) -> Entity {
    let mut button = parent.spawn((
        Node {
            min_height: Val::Px(style.min_height),
            padding: UiRect::horizontal(Val::Px(style.padding)),
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..node
        },
        BorderRadius::all(Val::Px(style.radius)),
        control,
    ));
    match &style.fill {
        Some(fill) => {
            button.insert(fill.clone());
        }
        None => {
            button.insert((BackgroundColor(style.background), BorderColor(style.border)));
        }
    }
    if let Some(shadow) = &style.shadow {
        button.insert(shadow.clone());
    }
    if let Some(media) = style.media {
        button.insert(media);
    }
    button
        .with_children(|button| {
            let mut text = button.spawn(label(text, &fonts.sans, style.font_size, style.text));
            if let Some(readout) = readout {
                text.insert(readout);
            }
            if let Some(media) = style.text_media {
                text.insert(media);
            }
        })
        .id()
}

/// `<input type="range">` as a browser draws it under the page's
/// `color-scheme: dark`: a grey track, filled in the accent colour up to a
/// round thumb of that colour. (Each browser has its own drawing.)
///
/// The box can be made higher than the thumb, as a `height` in the original's
/// style sheets does: the track and the thumb stay in the middle of it.
fn spawn_slider(parent: &mut ChildSpawnerCommands, control: Control, accent: Color) -> Entity {
    const THUMB: f32 = 16.0;
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(THUMB),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                ..default()
            },
            control,
            RelativeCursorPosition::default(),
        ))
        .with_children(|slider| {
            slider
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(6.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(css("#3b3b3b")),
                    BorderColor(css("#858585")),
                    BorderRadius::MAX,
                ))
                .with_children(|track| {
                    track.spawn((
                        Node {
                            width: Val::Percent(0.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(accent),
                        BorderRadius::MAX,
                        HudPart::SliderFill(control),
                    ));
                });
            // The thumb's centre travels from half a thumb inside one end to half a thumb inside the other.
            slider
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(THUMB / 2.0),
                    right: Val::Px(THUMB / 2.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    ..default()
                })
                .with_children(|travel| {
                    travel.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(0.0),
                            top: Val::Percent(50.0),
                            width: Val::Px(THUMB),
                            height: Val::Px(THUMB),
                            margin: UiRect {
                                left: Val::Px(-THUMB / 2.0),
                                top: Val::Px(-THUMB / 2.0),
                                ..default()
                            },
                            ..default()
                        },
                        BackgroundColor(accent),
                        BorderRadius::MAX,
                        HudPart::SliderThumb(control),
                    ));
                });
        })
        .id()
}

/// `.cr3d-cost`
fn spawn_cost(parent: &mut ChildSpawnerCommands, readout: Readout, fonts: &PageFonts, alpha: f32) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(2.0),
                bottom: Val::Px(2.0),
                min_width: Val::Px(19.0),
                height: Val::Px(19.0),
                padding: UiRect::horizontal(Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(css("#76569a").with_alpha(alpha)),
            BorderColor(css("#c2a4df").with_alpha(alpha)),
            BorderRadius::all(Val::Px(10.0)),
        ))
        .with_children(|cost| {
            cost.spawn((
                label("", &fonts.magic, 11.0, Color::WHITE.with_alpha(alpha)),
                shadow(1.0, "#000"),
                readout,
            ));
        });
}

// ------------------------------------------------------------------ the page

/// Builds the page (`index.html`).
pub fn setup_page(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut charges: ResMut<Assets<CardCharge>>,
) {
    let fonts = PageFonts {
        magic: asset_server.load("fonts/Supercell-Magic.ttf"),
        sans: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
        sans_regular: asset_server.load("fonts/DejaVuSans.ttf"),
    };
    commands.insert_resource(fonts.clone());
    let fonts = &fonts;

    // The home screen and the replay library are added by `sync_sized_screens`.
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            PageRoot,
        ))
        .with_children(|page| {
            spawn_battle_screen(page, fonts, &mut charges);
            spawn_game_menu(page, fonts);
            spawn_preparation(page, fonts);
        });
}

fn spawn_battle_screen(
    page: &mut ChildSpawnerCommands,
    fonts: &PageFonts,
    charges: &mut Assets<CardCharge>,
) {
    page.spawn((fill_parent(), ShownWhen::BattleScreen))
        .with_children(|screen| {
            spawn_hud(screen, fonts, charges);
            // `.topbar` has `z-index: 10`: above the match result (5), below the
            // game menu (12).
            screen
                .spawn((fill_parent(), GlobalZIndex(10)))
                .with_children(|bar| spawn_topbar(bar, fonts));
            spawn_replay_controls(screen, fonts);
            spawn_match_result(screen, fonts);
        });
}

/// `.cr3d-hud`, as `BattleOverlay`'s constructor builds it.
fn spawn_hud(
    screen: &mut ChildSpawnerCommands,
    fonts: &PageFonts,
    charges: &mut Assets<CardCharge>,
) {
    screen.spawn(fill_parent()).with_children(|hud| {
        // .cr3d-clock
        hud.spawn((centered_row(), HudPart::ClockRow))
            .with_children(|row| {
                row.spawn((
                    Node {
                        min_width: Val::Px(100.0),
                        padding: UiRect::axes(Val::Px(13.0), Val::Px(7.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(css("#102d50ed")),
                    BorderColor(css("#d7b66e")),
                    BorderRadius::all(Val::Px(10.0)),
                    BoxShadow::new(
                        css("#0005"),
                        Val::Px(0.0),
                        Val::Px(3.0),
                        Val::Px(0.0),
                        Val::Px(12.0),
                    ),
                    HudPart::ClockBox,
                ))
                .with_children(|clock| {
                    clock.spawn((
                        label("", &fonts.magic, 19.0, Color::WHITE),
                        shadow(2.0, "#0008"),
                        Readout::Clock,
                    ));
                });
            });

        // .cr3d-mode
        hud.spawn((
            Node {
                top: Val::Px(47.0),
                ..centered_row()
            },
            HudPart::ModeRow,
        ))
        .with_children(|row| {
            row.spawn((
                label("", &fonts.magic, 9.0, css("#f4d8ff")),
                shadow(1.0, "#000"),
                Readout::Mode,
            ));
        });

        // .cr3d-notice
        hud.spawn(Node {
            top: Val::Percent(27.0),
            ..centered_row()
        })
        .with_children(|row| {
            row.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(20.0), Val::Px(13.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(css("#102d50f2")),
                BorderColor(css("#ffd16a")),
                BorderRadius::all(Val::Px(12.0)),
                BoxShadow::new(
                    css("#0008"),
                    Val::Px(0.0),
                    Val::Px(5.0),
                    Val::Px(0.0),
                    Val::Px(20.0),
                ),
                HudPart::NoticeBox,
                ShownWhen::Notice,
            ))
            .with_children(|notice| {
                notice.spawn((
                    label("", &fonts.magic, 19.0, css("#ffe6a0")),
                    Readout::NoticeTitle,
                ));
                notice.spawn((
                    label("", &fonts.magic, 9.0, css("#f4d8ff")),
                    Node {
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    },
                    Readout::NoticeSubtitle,
                ));
            });
        });

        // .cr3d-hint
        hud.spawn((centered_row(), HudPart::HintRow))
            .with_children(|row| {
                row.spawn((
                    label("", &fonts.magic, 10.0, css("#e2edf7")),
                    TextLayout::new(JustifyText::Center, LineBreak::NoWrap),
                    shadow(2.0, "#000"),
                    Readout::Hint,
                ));
            });

        // .cr3d-elixir
        hud.spawn((centered_row(), HudPart::ElixirRow))
            .with_children(|row| {
                row.spawn((
                    Node {
                        height: Val::Px(12.0),
                        border: UiRect::all(Val::Px(1.0)),
                        overflow: Overflow::clip(),
                        overflow_clip_margin: OverflowClipMargin::padding_box(),
                        ..default()
                    },
                    BackgroundColor(css("#21172f")),
                    BorderColor(css("#b89ad7")),
                    BorderRadius::all(Val::Px(8.0)),
                    BoxShadow::new(
                        css("#0008"),
                        Val::Px(0.0),
                        Val::Px(2.0),
                        Val::Px(0.0),
                        Val::Px(5.0),
                    ),
                    HudPart::ElixirBar,
                ))
                .with_children(|bar| {
                    // .cr3d-elixir-fill: linear-gradient(90deg, #8652b9, #d5a3ff)
                    bar.spawn((
                        Node {
                            width: Val::Percent(0.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(css("#ae7bdc")),
                        HudPart::ElixirFill,
                    ));
                });
            });

        // .cr3d-elixir-label
        hud.spawn((
            label("", &fonts.magic, 11.0, css("#f1d8ff")),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            shadow(1.0, "#000"),
            Readout::ElixirLabel,
            HudPart::ElixirLabel,
        ));

        // .cr3d-hand
        hud.spawn((centered_row(), HudPart::HandRow))
            .with_children(|row| {
                row.spawn((
                    Node {
                        align_items: AlignItems::FlexEnd,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    HudPart::Hand,
                ))
                .with_children(|hand| {
                    // .cr3d-next
                    hand.spawn((
                        Node {
                            flex_shrink: 0.0,
                            margin: UiRect::right(Val::Px(3.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        HudPart::Next,
                    ))
                    .with_children(|next| {
                        next.spawn((
                            ImageNode {
                                color: Color::WHITE.with_alpha(NEXT_OPACITY),
                                ..default()
                            },
                            Node::default(),
                            HudPart::NextImage,
                        ));
                        spawn_cost(next, Readout::NextCost, fonts, NEXT_OPACITY);
                    });

                    // .cr3d-card, four of them
                    for index in 0..4 {
                        hand.spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_shrink: 1.0,
                                flex_basis: Val::Px(0.0),
                                min_width: Val::Px(0.0),
                                max_width: Val::Px(116.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            HudPart::Card(index),
                        ))
                        .with_children(|card| {
                            card.spawn((
                                ImageNode::default(),
                                Node::default(),
                                HudPart::CardImage(index),
                            ));
                            card.spawn((
                                fill_parent(),
                                BorderRadius::all(Val::Px(7.0)),
                                MaterialNode(charges.add(CardCharge { values: Vec4::ZERO })),
                                HudPart::CardCharge(index),
                            ));
                            spawn_cost(card, Readout::HandCost(index), fonts, 1.0);
                        });
                    }
                });
            });
    });
}

/// `.cr3d-next { opacity: .78 }`
const NEXT_OPACITY: f32 = 0.78;

/// `.topbar`
/// A part of the top bar whose style follows the window's width: the style
/// sheets' `@media (max-width: 640px)` and `(max-width: 380px)` rules.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopbarPart {
    Shade,
    Bar,
    Brand,
    BrandMark,
    BrandName,
    BrandDetail,
    Actions,
    MenuToggle,
    MenuToggleIcon,
    MenuToggleText,
    Summary,
    LiveDot,
    Profile,
    ProfileAvatar,
    ProfileName,
}

/// `.topbar`: the brand on the left; the menu button, the match status and
/// the player on the right. Values are those the style sheets end up with
/// (`tools/golden/page-styles.mjs`); [`sync_topbar`] applies the ones that
/// change with the window's width.
fn spawn_topbar(screen: &mut ChildSpawnerCommands, fonts: &PageFonts) {
    let text = css("#f3f7ff");
    let muted = css("#b5cbe5");

    // The bar's background, which fades out downwards.
    screen.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            height: Val::Px(66.0),
            ..default()
        },
        GradientFill::new(
            180.0,
            rgba_srgba(5, 20, 42, 0.88),
            rgba_srgba(5, 20, 42, 0.0),
        ),
        TopbarPart::Shade,
    ));

    screen
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                min_height: Val::Px(66.0),
                padding: UiRect::horizontal(Val::Px(22.0)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(18.0),
                ..default()
            },
            TopbarPart::Bar,
        ))
        .with_children(|topbar| {
            // .brand
            topbar
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(12.0),
                        ..default()
                    },
                    Blocker::Other,
                    TopbarPart::Brand,
                ))
                .with_children(|brand| {
                    // .brand-mark: three bars on a tile turned by -7 degrees
                    brand
                        .spawn((
                            Node {
                                width: Val::Px(34.0),
                                height: Val::Px(34.0),
                                flex_shrink: 0.0,
                                border: UiRect::all(Val::Px(1.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(3.0),
                                ..default()
                            },
                            BorderRadius::all(Val::Px(10.0)),
                            GradientFill::new(145.0, css_srgba("#28649b"), css_srgba("#12365f"))
                                .border(1.0, css_srgba("#5595cf")),
                            Transform::from_rotation(Quat::from_rotation_z((-7.0f32).to_radians())),
                            TopbarPart::BrandMark,
                        ))
                        .with_children(|mark| {
                            for height in [12.0, 19.0, 9.0] {
                                mark.spawn((
                                    Node {
                                        width: Val::Px(5.0),
                                        height: Val::Px(height),
                                        ..default()
                                    },
                                    BackgroundColor(css("#ffd45e")),
                                    BorderRadius::all(Val::Px(4.0)),
                                ));
                            }
                        });
                    // .brand-copy
                    brand
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(2.0),
                            ..default()
                        })
                        .with_children(|copy| {
                            copy.spawn((
                                label("Clone Royale", &fonts.magic, 13.0, text),
                                TopbarPart::BrandName,
                            ));
                            // <small id="mode-description">Player vs AI <i></i> Live match</small>,
                            // in capitals, the <i> a small gold dot.
                            copy.spawn((
                                Node {
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                TopbarPart::BrandDetail,
                            ))
                            .with_children(|detail| {
                                detail.spawn(label(
                                    "PLAYER VS AI",
                                    &fonts.sans_regular,
                                    12.0,
                                    muted,
                                ));
                                detail.spawn((
                                    Node {
                                        width: Val::Px(3.0),
                                        height: Val::Px(3.0),
                                        margin: UiRect {
                                            left: Val::Px(9.0),
                                            right: Val::Px(9.0),
                                            top: Val::Px(0.0),
                                            bottom: Val::Px(2.0),
                                        },
                                        ..default()
                                    },
                                    BackgroundColor(css("#ffc94a")),
                                    BorderRadius::MAX,
                                ));
                                detail.spawn(label("LIVE MATCH", &fonts.sans_regular, 12.0, muted));
                            });
                        });
                });

            // .topbar-actions
            topbar
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(12.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    TopbarPart::Actions,
                ))
                .with_children(|actions| {
                    // #game-menu-toggle
                    actions
                        .spawn((
                            Node {
                                min_height: Val::Px(34.0),
                                padding: UiRect::horizontal(Val::Px(11.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(7.0),
                                ..default()
                            },
                            BackgroundColor(rgba(9, 35, 63, 0.9)),
                            BorderColor(rgba(116, 179, 232, 0.5)),
                            BorderRadius::all(Val::Px(8.0)),
                            Control::GameMenuToggle,
                            TopbarPart::MenuToggle,
                        ))
                        .with_children(|toggle| {
                            toggle.spawn((
                                label("☰", &fonts.sans, 10.0, text),
                                TopbarPart::MenuToggleIcon,
                            ));
                            toggle.spawn((
                                label("Menu", &fonts.sans, 10.0, text),
                                TopbarPart::MenuToggleText,
                            ));
                        });

                    // .match-summary
                    actions
                        .spawn((
                            Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(9.0),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor(Color::NONE),
                            BorderRadius::all(Val::Px(8.0)),
                            TopbarPart::Summary,
                        ))
                        .with_children(|summary| {
                            // .live-dot, with its faint ring
                            summary.spawn((
                                Node {
                                    width: Val::Px(7.0),
                                    height: Val::Px(7.0),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                                BackgroundColor(css("#65dc9a")),
                                BorderRadius::MAX,
                                BoxShadow::new(
                                    rgba(101, 220, 154, 0.12),
                                    Val::Px(0.0),
                                    Val::Px(0.0),
                                    Val::Px(3.0),
                                    Val::Px(0.0),
                                ),
                                TopbarPart::LiveDot,
                            ));
                            summary.spawn((
                                label("Regulation", &fonts.sans_regular, 13.0, muted),
                                Readout::MatchStatus,
                            ));
                        });

                    // #profile-button. The profile module is not ported: this is
                    // the page as it starts, a guest.
                    actions
                        .spawn((
                            Node {
                                min_height: Val::Px(36.0),
                                max_width: Val::Px(190.0),
                                padding: UiRect {
                                    left: Val::Px(5.0),
                                    right: Val::Px(10.0),
                                    top: Val::Px(4.0),
                                    bottom: Val::Px(4.0),
                                },
                                border: UiRect::all(Val::Px(1.0)),
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0),
                                ..default()
                            },
                            BackgroundColor(rgba(17, 53, 91, 0.88)),
                            BorderColor(css("#3a6b9a")),
                            BorderRadius::all(Val::Px(8.0)),
                            Blocker::Other,
                            TopbarPart::Profile,
                        ))
                        .with_children(|profile| {
                            profile
                                .spawn((
                                    Node {
                                        width: Val::Px(25.0),
                                        height: Val::Px(25.0),
                                        flex_shrink: 0.0,
                                        border: UiRect::all(Val::Px(1.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BorderRadius::all(Val::Px(7.0)),
                                    GradientFill::new(
                                        145.0,
                                        css_srgba("#f5c84d"),
                                        css_srgba("#bd8428"),
                                    )
                                    .border(1.0, css_srgba("#d3a63f")),
                                    TopbarPart::ProfileAvatar,
                                ))
                                .with_children(|avatar| {
                                    avatar.spawn(label("G", &fonts.magic, 12.0, css("#173657")));
                                });
                            profile.spawn((
                                label("Guest", &fonts.sans, 13.0, text),
                                TopbarPart::ProfileName,
                            ));
                        });
                });
        });
}

/// Which of the top bar's `@media` rules apply to a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopbarWidth {
    /// Wider than 640 px.
    Wide,
    /// `(max-width: 640px)` on a page wider than it is high: a smaller bar of
    /// the same kind.
    Landscape,
    /// `(max-width: 640px) and (orientation: portrait)`: square buttons, the
    /// match status in a box.
    Portrait,
}

impl TopbarWidth {
    fn of(page: Vec2) -> Self {
        if page.x > 640.0 {
            Self::Wide
        } else if page.y >= page.x {
            Self::Portrait
        } else {
            Self::Landscape
        }
    }

    /// One of three values: above 640 px, up to 640 px in landscape, up to
    /// 640 px in portrait.
    fn pick<T>(self, wide: T, landscape: T, portrait: T) -> T {
        match self {
            Self::Wide => wide,
            Self::Landscape => landscape,
            Self::Portrait => portrait,
        }
    }
}

/// The top bar's `@media` rules and the menu button's open state.
#[allow(clippy::type_complexity)]
pub fn sync_topbar(
    size: Res<PageSize>,
    game: Res<Game>,
    mut parts: Query<(
        &TopbarPart,
        &mut Node,
        Option<&mut TextFont>,
        Option<&mut GradientFill>,
        Option<&mut BackgroundColor>,
        Option<&mut BorderColor>,
        Option<&mut BorderRadius>,
    )>,
) {
    let bar = TopbarWidth::of(size.0);
    let portrait = bar == TopbarWidth::Portrait;
    // `(max-width: 380px) and (orientation: portrait)`
    let tiny = portrait && size.0.x <= 380.0;
    // `(max-width: 390px)`, whose rules the portrait ones replace
    let small_landscape = bar == TopbarWidth::Landscape && size.0.x <= 390.0;
    let menu_open = game.battle.body.controls_open;
    let px = Val::Px;
    let shown = |visible: bool| {
        if visible {
            Display::Flex
        } else {
            Display::None
        }
    };

    for (part, mut node, font, fill, background, border, radius) in &mut parts {
        let mut wanted = node.clone();
        let mut font_size = None;
        let mut colours = None;
        let mut corner = None;
        match part {
            TopbarPart::Shade => {
                wanted.height = px(bar.pick(66.0, 58.0, 58.0));
                if let Some(mut fill) = fill {
                    let gradient = if portrait {
                        GradientFill::new(
                            180.0,
                            rgba_srgba(5, 20, 42, 0.94),
                            rgba_srgba(5, 20, 42, 0.0),
                        )
                        .middle(rgba_srgba(5, 20, 42, 0.72), 0.76)
                    } else {
                        GradientFill::new(
                            180.0,
                            rgba_srgba(5, 20, 42, 0.88),
                            rgba_srgba(5, 20, 42, 0.0),
                        )
                    };
                    if *fill != gradient {
                        *fill = gradient;
                    }
                }
            }
            TopbarPart::Bar => {
                wanted.height = if portrait { px(58.0) } else { Val::Auto };
                wanted.min_height = px(bar.pick(66.0, 58.0, 58.0));
                wanted.padding = UiRect::horizontal(px(if tiny {
                    8.0
                } else if small_landscape {
                    7.0
                } else {
                    bar.pick(22.0, 10.0, 12.0)
                }));
            }
            TopbarPart::Brand => {
                wanted.column_gap = px(bar.pick(12.0, 7.0, 8.0));
                wanted.flex_grow = if portrait { 1.0 } else { 0.0 };
                wanted.min_width = if portrait { px(0.0) } else { Val::Auto };
            }
            TopbarPart::BrandMark => {
                let side = px(bar.pick(34.0, 28.0, 28.0));
                wanted.width = side;
                wanted.height = side;
            }
            TopbarPart::BrandName => {
                font_size = Some(if tiny {
                    11.0
                } else if small_landscape {
                    10.0
                } else {
                    bar.pick(13.0, 11.0, 12.0)
                });
            }
            TopbarPart::BrandDetail => wanted.display = shown(bar == TopbarWidth::Wide),
            TopbarPart::Actions => {
                wanted.column_gap = px(if tiny { 5.0 } else { bar.pick(12.0, 7.0, 7.0) });
            }
            TopbarPart::MenuToggle => {
                if portrait {
                    wanted.width = px(38.0);
                    wanted.height = px(38.0);
                    wanted.min_height = px(38.0);
                    wanted.padding = UiRect::ZERO;
                } else {
                    wanted.width = Val::Auto;
                    wanted.height = Val::Auto;
                    wanted.min_height = px(bar.pick(34.0, 32.0, 32.0));
                    wanted.padding = UiRect::horizontal(px(bar.pick(11.0, 9.0, 9.0)));
                }
                corner = Some(if portrait { 10.0 } else { 8.0 });
                // .game-menu-toggle[aria-expanded="true"]
                colours = Some(if menu_open {
                    (css("#1b4b78"), css("#ffc94a"))
                } else {
                    (rgba(9, 35, 63, 0.9), rgba(116, 179, 232, 0.5))
                });
            }
            TopbarPart::MenuToggleIcon => font_size = Some(bar.pick(10.0, 9.0, 15.0)),
            TopbarPart::MenuToggleText => {
                font_size = Some(bar.pick(10.0, 9.0, 9.0));
                wanted.display = shown(!portrait && !small_landscape);
            }
            TopbarPart::Summary => {
                wanted.column_gap = px(bar.pick(9.0, 6.0, 5.0));
                if portrait {
                    wanted.padding = if tiny {
                        UiRect::axes(px(6.0), px(5.0))
                    } else {
                        UiRect::axes(px(8.0), px(6.0))
                    };
                    wanted.border = UiRect::all(px(1.0));
                    colours = Some((rgba(8, 31, 56, 0.8), rgba(116, 179, 232, 0.28)));
                } else {
                    wanted.padding = UiRect::ZERO;
                    wanted.border = UiRect::ZERO;
                    colours = Some((Color::NONE, Color::NONE));
                }
            }
            TopbarPart::LiveDot => {
                let side = px(bar.pick(7.0, 7.0, 6.0));
                wanted.width = side;
                wanted.height = side;
            }
            TopbarPart::Profile => {
                if portrait {
                    wanted.width = px(38.0);
                    wanted.height = px(38.0);
                    wanted.min_height = px(38.0);
                    wanted.padding = UiRect::all(px(4.0));
                    wanted.justify_content = JustifyContent::Center;
                } else {
                    wanted.width = Val::Auto;
                    wanted.height = Val::Auto;
                    wanted.min_height = px(36.0);
                    wanted.padding = UiRect {
                        left: px(5.0),
                        right: px(bar.pick(10.0, 7.0, 7.0)),
                        top: px(4.0),
                        bottom: px(4.0),
                    };
                    wanted.justify_content = JustifyContent::FlexStart;
                }
                wanted.column_gap = px(bar.pick(8.0, 5.0, 5.0));
                // max-width: 190px; 104px up to 640 px; 86px up to 390 px
                wanted.max_width = px(if size.0.x <= 390.0 {
                    86.0
                } else {
                    bar.pick(190.0, 104.0, 104.0)
                });
                corner = Some(if portrait { 10.0 } else { 8.0 });
            }
            TopbarPart::ProfileAvatar => {
                let side = px(bar.pick(25.0, 25.0, 27.0));
                wanted.width = side;
                wanted.height = side;
                corner = Some(if portrait { 8.0 } else { 7.0 });
            }
            TopbarPart::ProfileName => wanted.display = shown(!portrait),
        }
        if *node != wanted {
            *node = wanted;
        }
        if let (Some(size), Some(mut font)) = (font_size, font) {
            if font.font_size != size {
                font.font_size = size;
            }
        }
        if let Some((fill_colour, border_colour)) = colours {
            if let Some(mut background) = background {
                if background.0 != fill_colour {
                    background.0 = fill_colour;
                }
            }
            if let Some(mut border) = border {
                if border.0 != border_colour {
                    border.0 = border_colour;
                }
            }
        }
        if let (Some(corner), Some(mut radius)) = (corner, radius) {
            let corners = BorderRadius::all(px(corner));
            if *radius != corners {
                *radius = corners;
            }
        }
    }
}

/// `#replay-controls`: shown while a replay plays.
fn spawn_replay_controls(screen: &mut ChildSpawnerCommands, fonts: &PageFonts) {
    // #replay-controls
    screen
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                right: Val::Px(12.0),
                bottom: Val::Px(12.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(9.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderRadius::all(Val::Px(10.0)),
            GradientFill::new(
                145.0,
                rgba_srgba(15, 37, 61, 0.97),
                rgba_srgba(5, 18, 33, 0.97),
            )
            .border(1.0, rgba_srgba(232, 198, 126, 0.72)),
            shadows(vec![drop_shadow(rgba(0, 0, 0, 0.4), 8.0, 28.0, 0.0)]),
            GlobalZIndex(24),
            Blocker::Other,
            ShownWhen::ReplayControls,
            // @media (max-width: 480px) { right: 6px; bottom: 6px; left: 6px; padding: 9px }
            Media(|page, style| {
                let small = page.x <= 480.0;
                let edge = Val::Px(if small { 6.0 } else { 12.0 });
                style.node.left = edge;
                style.node.right = edge;
                style.node.bottom = edge;
                style.node.padding = if small {
                    UiRect::all(Val::Px(9.0))
                } else {
                    UiRect::axes(Val::Px(14.0), Val::Px(12.0))
                };
            }),
        ))
        .with_children(|controls| {
            let row = || Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                ..default()
            };
            // .replay-controls-top
            controls.spawn(row()).with_children(|top| {
                // .replay-controls-top strong
                top.spawn(label("BATTLE REPLAY", &fonts.magic, 10.0, css("#f5d77e")));
                spawn_button(
                    top,
                    Control::ReplayExit,
                    "EXIT REPLAY",
                    None,
                    &replay_button(),
                    fonts,
                    Node::default(),
                );
            });
            // #replay-timeline
            spawn_slider(controls, Control::ReplayTimeline, css("#f2c65d"));
            // .replay-controls-bottom
            controls
                .spawn((
                    row(),
                    // @media (max-width: 480px) { gap: 7px }
                    Media(|page, style| {
                        style.node.column_gap = Val::Px(if page.x <= 480.0 { 7.0 } else { 12.0 });
                    }),
                ))
                .with_children(|bottom| {
                    spawn_button(
                        bottom,
                        Control::ReplayPlay,
                        "Ⅱ PAUSE",
                        Some(Readout::ReplayPlayButton),
                        &replay_button(),
                        fonts,
                        Node::default(),
                    );
                    // <label> SPEED <select id="replay-speed">: a button here, which goes
                    // through the select's four speeds.
                    // .replay-controls-bottom label
                    bottom
                        .spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|speed| {
                            speed.spawn(label("SPEED", &fonts.sans, 9.0, css("#9ebbd0")));
                            spawn_button(
                                speed,
                                Control::ReplaySpeed,
                                "1×",
                                Some(Readout::ReplaySpeed),
                                &replay_button(),
                                fonts,
                                Node::default(),
                            );
                        });
                    bottom.spawn((
                        label("00:00 / 00:00", &fonts.sans_regular, 10.0, css("#d8e6f1")),
                        Readout::ReplayTime,
                    ));
                });
        });
}

/// `.match-result-panel .primary-button, .match-result-panel .secondary-button`:
/// `min-height: 46px` on a narrow page in portrait.
fn result_button_height(page: Vec2, style: &mut MediaStyle) {
    style.node.min_height = Val::Px(if narrow_portrait(page) { 46.0 } else { 40.0 });
}

/// `#match-result`: the panel over a finished match.
fn spawn_match_result(screen: &mut ChildSpawnerCommands, fonts: &PageFonts) {
    // .match-result .secondary-button
    let secondary = ButtonStyle {
        background: css("#1d4d78"),
        border: css("#3c6f9d"),
        text: css("#edf6ff"),
        font_size: 13.0,
        min_height: 40.0,
        padding: 6.0,
        radius: 8.0,
        fill: Some(
            GradientFill::new(180.0, css_srgba("#245783"), css_srgba("#17436d"))
                .border(1.0, css_srgba("#3c6f9d")),
        ),
        shadow: None,
        media: Some(Media(result_button_height)),
        text_media: None,
    };
    // .match-result .primary-button
    let primary = ButtonStyle {
        background: css("#f8c44d"),
        border: css("#ffdc78"),
        text: css("#193553"),
        font_size: 14.0,
        min_height: 40.0,
        padding: 6.0,
        radius: 8.0,
        fill: Some(
            GradientFill::new(180.0, css_srgba("#ffdc68"), css_srgba("#f1ad32"))
                .border(1.0, css_srgba("#ffdc78")),
        ),
        shadow: Some(shadows(vec![drop_shadow(
            rgba(0, 0, 0, 0.16),
            3.0,
            10.0,
            0.0,
        )])),
        media: Some(Media(result_button_height)),
        text_media: None,
    };

    screen
        .spawn((
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(24.0)),
                ..fill_parent()
            },
            BackgroundColor(rgba(3, 13, 28, 0.76)),
            GlobalZIndex(5),
            Blocker::Other,
            ShownWhen::MatchResult,
            // On a narrow page in portrait: padding: 18px
            Media(|page, style| {
                style.node.padding =
                    UiRect::all(Val::Px(if narrow_portrait(page) { 18.0 } else { 24.0 }));
            }),
        ))
        .with_children(|overlay| {
            // .match-result-panel
            overlay
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        max_width: Val::Px(300.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        padding: UiRect::all(Val::Px(23.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(13.0)),
                    GradientFill::new(
                        155.0,
                        rgba_srgba(24, 68, 109, 0.99),
                        rgba_srgba(9, 31, 55, 0.99),
                    )
                    .border(1.0, css_srgba("#d4a83e")),
                    shadows(vec![drop_shadow(rgba(0, 0, 0, 0.4), 20.0, 70.0, 0.0)]),
                    HudPart::ResultPanel,
                    // On a narrow page in portrait: width: min(100%, 320px);
                    // padding: 22px 19px; border-radius: 16px
                    Media(|page, style| {
                        let narrow = narrow_portrait(page);
                        style.node.max_width = Val::Px(if narrow { 320.0 } else { 300.0 });
                        style.node.padding = if narrow {
                            UiRect::axes(Val::Px(19.0), Val::Px(22.0))
                        } else {
                            UiRect::all(Val::Px(23.0))
                        };
                        style.radius = Some(if narrow { 16.0 } else { 13.0 });
                    }),
                ))
                .with_children(|panel| {
                    panel.spawn(label("MATCH COMPLETE", &fonts.sans, 11.0, css("#b7d0ed")));
                    panel.spawn((
                        label("Victory", &fonts.magic, 24.0, css("#ffdc78")),
                        Node {
                            margin: UiRect {
                                top: Val::Px(10.0),
                                bottom: Val::Px(5.0),
                                ..default()
                            },
                            ..default()
                        },
                        Readout::ResultTitle,
                    ));
                    panel.spawn((
                        label("Crowns 1 – 0", &fonts.sans_regular, 12.0, css("#c1d5eb")),
                        Node {
                            margin: UiRect::bottom(Val::Px(18.0)),
                            ..default()
                        },
                        Readout::ResultSummary,
                    ));
                    // #watch-replay: as wide as its text
                    let watch = spawn_button(
                        panel,
                        Control::WatchReplay,
                        "▶ Watch replay",
                        None,
                        &secondary,
                        fonts,
                        Node::default(),
                    );
                    panel
                        .commands()
                        .entity(watch)
                        .insert(ShownWhen::WatchReplayButton);
                    // #share-replay-status: an empty line that keeps its place
                    // (`min-height: 12px; margin: 0 0 18px`). Sharing is not ported.
                    panel.spawn(Node {
                        height: Val::Px(12.0),
                        margin: UiRect::bottom(Val::Px(18.0)),
                        ..default()
                    });
                    spawn_button(
                        panel,
                        Control::PlayAgain,
                        "Play again",
                        Some(Readout::PlayAgainButton),
                        &primary,
                        fonts,
                        Node {
                            width: Val::Percent(100.0),
                            ..default()
                        },
                    );
                });
        });
}

/// A chip of the home screen: a rounded, bordered, shaded box with a vertical gradient.
fn chip(from: &str, to: &str, border: Srgba, radius: f32, depth: f32, ground: &str) -> impl Bundle {
    (
        BorderRadius::all(Val::Px(radius)),
        GradientFill::new(180.0, css_srgba(from), css_srgba(to)).border(1.0, border),
        shadows(vec![
            drop_shadow(css(ground), depth, 0.0, 0.0),
            drop_shadow(rgba(0, 0, 0, 0.27), depth * 2.0, 13.0, 0.0),
        ]),
    )
}

/// Which `@media (max-width: ...)` rules of the home screen and the replay
/// library apply to a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageWidth {
    /// Wider than 760 px.
    Wide,
    /// `@media (max-width: 760px)`
    Narrow,
    /// `@media (max-width: 420px)`
    Small,
}

impl PageWidth {
    #[must_use]
    pub fn of(page: Vec2) -> Self {
        if page.x <= 420.0 {
            Self::Small
        } else if page.x <= 760.0 {
            Self::Narrow
        } else {
            Self::Wide
        }
    }

    /// One of three values: above 760 px, up to 760 px, up to 420 px.
    fn pick<T>(self, wide: T, narrow: T, small: T) -> T {
        match self {
            Self::Wide => wide,
            Self::Narrow => narrow,
            Self::Small => small,
        }
    }
}

/// Which of the style sheets' rules for the home screen apply to the page: the
/// three widths, and the rules for low pages (`(max-height: 650px) and
/// (min-width: 761px)`, `(max-height: 720px) and (max-width: 760px)`). The
/// home screen is built again when this changes.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeSizes {
    width: PageWidth,
    low: bool,
}

impl HomeSizes {
    #[must_use]
    pub fn for_page(page: Vec2) -> Self {
        let width = PageWidth::of(page);
        Self {
            width,
            low: page.y <= width.pick(650.0, 720.0, 720.0),
        }
    }
}

/// Which of the style sheets' rules for the replay library apply to the page:
/// the three widths, and `(max-height: 680px) and (min-width: 761px)`. The
/// replay library is built again when this changes.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplaysSizes {
    width: PageWidth,
    low: bool,
}

impl ReplaysSizes {
    #[must_use]
    pub fn for_page(page: Vec2) -> Self {
        let width = PageWidth::of(page);
        Self {
            width,
            low: width == PageWidth::Wide && page.y <= 680.0,
        }
    }
}

/// The node that holds every screen of the page.
#[derive(Component)]
pub struct PageRoot;

/// Builds the home screen and the replay library for the page's size, and
/// builds them again when the size crosses one of the limits in the style
/// sheets' `@media` rules. (Most of what those rules change is sizes of text,
/// boxes and gaps all over both screens; the top bar and the battle's controls,
/// where a few nodes change, are adjusted in place by `sync_topbar` and
/// `sync_hud`.)
pub fn sync_sized_screens(
    size: Res<PageSize>,
    fonts: Option<Res<PageFonts>>,
    roots: Query<Entity, With<PageRoot>>,
    homes: Query<(Entity, &HomeSizes)>,
    libraries: Query<(Entity, &ReplaysSizes)>,
    mut commands: Commands,
) {
    let (Some(fonts), Ok(root)) = (fonts, roots.single()) else {
        return;
    };
    let home = HomeSizes::for_page(size.0);
    if homes.iter().all(|(_, built)| *built != home) {
        for (entity, _) in &homes {
            commands.entity(entity).despawn();
        }
        commands
            .entity(root)
            .with_children(|page| spawn_home_screen(page, &fonts, home));
    }
    let library = ReplaysSizes::for_page(size.0);
    if libraries.iter().all(|(_, built)| *built != library) {
        for (entity, _) in &libraries {
            commands.entity(entity).despawn();
        }
        commands
            .entity(root)
            .with_children(|page| spawn_replays_page(page, &fonts, library));
    }
}

/// `#main-menu`: the home screen.
///
/// The header, the arena's name plate and the navigation follow the style
/// sheets at the page's size (see [`HomeSizes`]). The painted arena behind them
/// is simplified: the original tilts its field in perspective and paints
/// stripes, glows and blurred cliffs with CSS that Bevy UI has no counterpart
/// for; here the same pieces lie flat.
///
/// Not here: "DECK" (`#menu-decks`) and "ONLINE" (`#menu-online`), whose
/// screens are not ported. The player chip opens nothing for the same reason.
fn spawn_home_screen(page: &mut ChildSpawnerCommands, fonts: &PageFonts, sizes: HomeSizes) {
    let gold_edge = rgba_srgba(255, 224, 154, 0.92);
    let pale = css("#b9d8ed");
    let w = sizes.width;
    let px = Val::Px;

    page.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect {
                left: px(w.pick(22.0, 10.0, 10.0)),
                right: px(w.pick(22.0, 10.0, 10.0)),
                top: px(w.pick(14.0, 14.0, 8.0)),
                bottom: px(w.pick(16.0, 16.0, 9.0)),
            },
            overflow: Overflow::clip(),
            overflow_clip_margin: OverflowClipMargin::padding_box(),
            ..fill_parent()
        },
        // linear-gradient(180deg, #1b5b91 0%, #124879 43%, #0a2e55 76%, #071e39 100%)
        GradientFill::new(180.0, css_srgba("#1b5b91"), css_srgba("#071e39"))
            .middle(css_srgba("#124879"), 0.43)
            .middle(css_srgba("#0a2e55"), 0.76),
        GlobalZIndex(20),
        Blocker::Other,
        ShownWhen::HomeScreen,
        sizes,
    ))
    .with_children(|home| {
        spawn_home_backdrop(home, fonts, sizes);

        // .cr-home-header
        home.spawn(Node {
            width: Val::Percent(100.0),
            max_width: px(1180.0),
            min_height: px(w.pick(58.0, 48.0, 48.0)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::FlexStart,
            column_gap: px(w.pick(14.0, 7.0, 7.0)),
            ..default()
        })
        .with_children(|header| {
            // .cr-home-player-group
            header
                .spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(w.pick(9.0, 5.0, 5.0)),
                    ..default()
                })
                .with_children(|group| {
                    // #menu-profile.cr-player-chip
                    group
                        .spawn((
                            Node {
                                min_height: px(w.pick(48.0, 40.0, 40.0)),
                                padding: UiRect {
                                    left: px(w.pick(5.0, 5.0, 4.0)),
                                    right: px(w.pick(10.0, 10.0, 6.0)),
                                    top: px(w.pick(4.0, 4.0, 3.0)),
                                    bottom: px(w.pick(4.0, 4.0, 3.0)),
                                },
                                border: UiRect::all(px(1.0)),
                                align_items: AlignItems::Center,
                                column_gap: px(8.0),
                                ..default()
                            },
                            chip("#347eaf", "#164c78", gold_edge, 8.0, 3.0, "#704725"),
                        ))
                        .with_children(|player| {
                            let avatar = w.pick(36.0, 30.0, 28.0);
                            player
                                .spawn((
                                    Node {
                                        width: px(avatar),
                                        height: px(avatar),
                                        border: UiRect::all(px(1.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BorderRadius::all(px(6.0)),
                                    GradientFill::new(
                                        145.0,
                                        css_srgba("#79c6f0"),
                                        css_srgba("#205c91"),
                                    )
                                    .border(1.0, css_srgba("#ffe3a0")),
                                ))
                                .with_children(|avatar| {
                                    avatar.spawn(label(
                                        "♙",
                                        &fonts.sans_regular,
                                        w.pick(23.0, 23.0, 17.0),
                                        css("#ffe18a"),
                                    ));
                                });
                            player
                                .spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(2.0),
                                    ..default()
                                })
                                .with_children(|copy| {
                                    copy.spawn(label(
                                        "PLAYER",
                                        &fonts.sans,
                                        w.pick(8.0, 8.0, 7.0),
                                        pale,
                                    ));
                                    copy.spawn(label(
                                        "Guest",
                                        &fonts.magic,
                                        w.pick(12.0, 10.0, 9.0),
                                        Color::WHITE,
                                    ));
                                });
                            player.spawn((
                                label("⌄", &fonts.sans_regular, 16.0, css("#ffdb77")),
                                Node {
                                    margin: UiRect::left(px(5.0)),
                                    ..default()
                                },
                            ));
                        });
                    // .cr-trophy-chip (the trophy picture is an emoji in the original;
                    // no font here has it, so the chip starts at the number)
                    group
                        .spawn((
                            Node {
                                min_height: px(w.pick(38.0, 40.0, 40.0)),
                                padding: UiRect::axes(
                                    px(w.pick(9.0, 6.0, 6.0)),
                                    px(w.pick(5.0, 4.0, 4.0)),
                                ),
                                border: UiRect::all(px(1.0)),
                                align_items: AlignItems::Center,
                                column_gap: px(w.pick(6.0, 4.0, 4.0)),
                                ..default()
                            },
                            chip("#266d9e", "#12446e", gold_edge, 8.0, 3.0, "#704725"),
                        ))
                        .with_children(|trophies| {
                            trophies.spawn(label(
                                "0",
                                &fonts.magic,
                                w.pick(12.0, 12.0, 10.0),
                                css("#ffe18a"),
                            ));
                            // `display: none` up to 420 px
                            if w != PageWidth::Small {
                                trophies.spawn(label(
                                    "TROPHIES",
                                    &fonts.sans,
                                    w.pick(7.0, 6.0, 6.0),
                                    pale,
                                ));
                            }
                        });
                });

            // .cr-resource-group
            header
                .spawn(Node {
                    align_items: AlignItems::FlexStart,
                    column_gap: px(w.pick(7.0, 4.0, 4.0)),
                    ..default()
                })
                .with_children(|resources| {
                    for (icon, colour) in [("●", "#ffd75d"), ("◆", "#74d9ff")] {
                        resources
                            .spawn((
                                Node {
                                    height: px(w.pick(34.0, 29.0, 29.0)),
                                    min_width: px(w.pick(104.0, 67.0, 58.0)),
                                    padding: UiRect {
                                        left: px(w.pick(10.0, 6.0, 6.0)),
                                        right: px(4.0),
                                        top: px(3.0),
                                        bottom: px(3.0),
                                    },
                                    border: UiRect::all(px(1.0)),
                                    align_items: AlignItems::Center,
                                    column_gap: px(w.pick(7.0, 4.0, 4.0)),
                                    ..default()
                                },
                                chip(
                                    "#285e87",
                                    "#123c63",
                                    rgba_srgba(255, 226, 158, 0.9),
                                    7.0,
                                    2.0,
                                    "#704725",
                                ),
                            ))
                            .with_children(|resource| {
                                resource.spawn(label(
                                    icon,
                                    &fonts.sans_regular,
                                    w.pick(15.0, 15.0, 12.0),
                                    css(colour),
                                ));
                                resource
                                    .spawn(Node {
                                        flex_grow: 1.0,
                                        justify_content: JustifyContent::FlexEnd,
                                        ..default()
                                    })
                                    .with_children(|amount| {
                                        amount.spawn(label(
                                            "0",
                                            &fonts.magic,
                                            w.pick(11.0, 9.0, 9.0),
                                            css("#fff4d2"),
                                        ));
                                    });
                                let plus = w.pick(25.0, 20.0, 20.0);
                                resource
                                    .spawn((
                                        Node {
                                            width: px(plus),
                                            height: px(plus),
                                            border: UiRect::all(px(1.0)),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        BorderRadius::all(px(5.0)),
                                        GradientFill::new(
                                            180.0,
                                            css_srgba("#a5d94b"),
                                            css_srgba("#55982d"),
                                        )
                                        .border(1.0, css_srgba("#e8f7a5")),
                                        shadows(vec![drop_shadow(css("#356c24"), 2.0, 0.0, 0.0)]),
                                    ))
                                    .with_children(|button| {
                                        // font: 900 18px/1
                                        button.spawn(label(
                                            "+",
                                            &fonts.sans,
                                            w.pick(18.0, 15.0, 15.0),
                                            Color::WHITE,
                                        ));
                                    });
                            });
                    }
                });
        });

        // .cr-home-center: the arena's name plate
        let title_top = match (w, sizes.low) {
            (PageWidth::Wide, true) => 12.0,
            (PageWidth::Narrow, _) => 15.0,
            _ => 14.0,
        };
        home.spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Percent(title_top),
            left: px(0.0),
            right: px(0.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|center| {
            center
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(3.0),
                        padding: UiRect {
                            left: px(w.pick(17.0, 17.0, 11.0)),
                            right: px(w.pick(17.0, 17.0, 11.0)),
                            top: px(w.pick(7.0, 7.0, 5.0)),
                            bottom: px(w.pick(8.0, 8.0, 6.0)),
                        },
                        border: UiRect::all(px(1.0)),
                        ..default()
                    },
                    BorderRadius::all(px(7.0)),
                    GradientFill::new(
                        180.0,
                        rgba_srgba(25, 86, 132, 0.94),
                        rgba_srgba(11, 48, 82, 0.94),
                    )
                    .border(1.0, rgba_srgba(255, 229, 169, 0.82)),
                    shadows(vec![
                        drop_shadow(css("#704725"), 3.0, 0.0, 0.0),
                        drop_shadow(rgba(0, 0, 0, 0.26), 6.0, 12.0, 0.0),
                    ]),
                ))
                .with_children(|title| {
                    title.spawn(label("TROPHY ROAD", &fonts.sans, 9.0, pale));
                    // <h1>TRAINING <span>CAMP</span></h1>; the span is a line of its own.
                    // clamp(17px, 2.2vw, 23px), and 16px up to 420 px.
                    let size = w.pick(
                        ClampedFont {
                            min: 17.0,
                            vw: 2.2,
                            max: 23.0,
                        },
                        ClampedFont {
                            min: 17.0,
                            vw: 2.2,
                            max: 23.0,
                        },
                        ClampedFont {
                            min: 16.0,
                            vw: 0.0,
                            max: 16.0,
                        },
                    );
                    for (word, colour) in [("TRAINING", "#fff1bd"), ("CAMP", "#ffce52")] {
                        title.spawn((
                            label(word, &fonts.magic, size.max, css(colour)),
                            shadow(3.0, "#784b27"),
                            size,
                        ));
                    }
                    title
                        .spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: px(9.0),
                            ..default()
                        })
                        .with_children(|subtitle| {
                            let rule = || {
                                (
                                    Node {
                                        width: px(18.0),
                                        height: px(1.0),
                                        ..default()
                                    },
                                    BackgroundColor(css("#e9c77d")),
                                )
                            };
                            subtitle.spawn(rule());
                            subtitle.spawn(label("ARENA 1", &fonts.sans, 9.0, css("#ffdf8a")));
                            subtitle.spawn(rule());
                        });
                });
        });

        // .cr-home-lower > .cr-home-nav: a grid of five columns in the original,
        // four of `small` fr for "DECK", "SETTINGS", "REPLAYS" and "ONLINE" and
        // one of `battle` fr, `gap` apart, in min(590px, 100%) (500px up to
        // 760 px). The three buttons that are here keep the widths that grid
        // gives them: together they take `share` of the grid's width, less
        // what the two missing gaps change.
        let (small, battle) = w.pick((0.82, 2.0), (0.72, 1.8), (0.58, 1.65));
        let gap = w.pick(8.0, 5.0, 4.0);
        let share = (2.0 * small + battle) / (4.0 * small + battle);
        let min_height = match (w, sizes.low) {
            (PageWidth::Wide, false) => 57.0,
            (PageWidth::Wide, true) | (PageWidth::Narrow, false) => 52.0,
            (PageWidth::Small, false) => 48.0,
            (PageWidth::Narrow | PageWidth::Small, true) => 49.0,
        };
        home.spawn(Node {
            width: Val::Percent(100.0 * share),
            max_width: px(w.pick(590.0, 500.0, 500.0) * share),
            ..default()
        })
        .with_children(|lower| {
            lower
                .spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: px(0.0),
                    margin: UiRect::horizontal(px(gap * (2.0 * share - 1.0))),
                    align_items: AlignItems::Stretch,
                    column_gap: px(gap),
                    ..default()
                })
                .with_children(|nav| {
                    for (control, icon, name) in [
                        (Control::MenuSettings, "⚙", "SETTINGS"),
                        (Control::MenuReplays, "▶", "REPLAYS"),
                    ] {
                        // .cr-nav-button
                        nav.spawn((
                            Node {
                                flex_grow: small,
                                flex_basis: px(0.0),
                                min_width: px(0.0),
                                min_height: px(min_height),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                row_gap: px(1.0),
                                border: UiRect::all(px(1.0)),
                                ..default()
                            },
                            BorderRadius::all(px(7.0)),
                            GradientFill::new(180.0, css_srgba("#3a89bb"), css_srgba("#1a5686"))
                                .border(1.0, rgba_srgba(188, 222, 246, 0.7)),
                            shadows(vec![
                                drop_shadow(css("#123d63"), 3.0, 0.0, 0.0),
                                drop_shadow(rgba(0, 0, 0, 0.25), 6.0, 12.0, 0.0),
                            ]),
                            control,
                        ))
                        .with_children(|button| {
                            button.spawn(label(
                                icon,
                                &fonts.sans_regular,
                                w.pick(21.0, 21.0, 17.0),
                                css("#ffe18a"),
                            ));
                            button.spawn(label(
                                name,
                                &fonts.sans,
                                w.pick(9.0, 9.0, 7.0),
                                css("#f5f9ff"),
                            ));
                        });
                    }
                    // #menu-play.cr-battle-button
                    let ink = css("#684018");
                    nav.spawn((
                        Node {
                            flex_grow: battle,
                            flex_basis: px(0.0),
                            min_width: px(0.0),
                            min_height: px(min_height),
                            justify_content: JustifyContent::SpaceAround,
                            align_items: AlignItems::Center,
                            column_gap: px(8.0),
                            padding: UiRect::axes(
                                px(w.pick(18.0, 9.0, 9.0)),
                                px(w.pick(7.0, 6.0, 6.0)),
                            ),
                            border: UiRect::all(px(1.0)),
                            ..default()
                        },
                        BorderRadius::all(px(7.0)),
                        GradientFill::new(180.0, css_srgba("#ffe879"), css_srgba("#ed9f27"))
                            .middle(css_srgba("#ffc644"), 0.56)
                            .border(1.0, css_srgba("#fff0ae")),
                        shadows(vec![
                            drop_shadow(css("#92551e"), 4.0, 0.0, 0.0),
                            drop_shadow(rgba(0, 0, 0, 0.28), 7.0, 14.0, 0.0),
                        ]),
                        Control::MenuPlay,
                    ))
                    .with_children(|button| {
                        button.spawn(label(
                            "⚔",
                            &fonts.sans_regular,
                            w.pick(25.0, 25.0, 20.0),
                            ink,
                        ));
                        button
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: px(3.0),
                                ..default()
                            })
                            .with_children(|copy| {
                                copy.spawn(label(
                                    "BATTLE",
                                    &fonts.sans,
                                    w.pick(17.0, 17.0, 13.0),
                                    ink,
                                ));
                                copy.spawn(label(
                                    "PLAY VS AI",
                                    &fonts.sans,
                                    w.pick(9.0, 9.0, 7.0),
                                    css("#80501e"),
                                ));
                            });
                        button.spawn(label("›", &fonts.sans_regular, 23.0, ink));
                    });
                });
        });
    });
}

/// `.cr-home-backdrop`: the painted arena behind the home screen, lying flat.
fn spawn_home_backdrop(home: &mut ChildSpawnerCommands, fonts: &PageFonts, sizes: HomeSizes) {
    let absolute = |left: Val, right: Val, top: Val, bottom: Val| Node {
        position_type: PositionType::Absolute,
        left,
        right,
        top,
        bottom,
        ..default()
    };
    let percent = Val::Percent;

    // .cr-arena-scene, centred (`left: 50%; transform: translateX(-50%)`):
    // top 14%, 61% high, min(760px, 78vw) wide; on a low page top 12%, 54% high;
    // up to 760 px top 17%, 49% high, 112vw wide; up to 420 px top 18%, 43% high,
    // 132vw wide. Wider than the page, it is cut off at the page's edges.
    let (top, height) = match (sizes.width, sizes.low) {
        (PageWidth::Wide, false) => (14.0, 61.0),
        (PageWidth::Wide, true) => (12.0, 54.0),
        (PageWidth::Narrow, _) => (17.0, 49.0),
        (PageWidth::Small, _) => (18.0, 43.0),
    };
    home.spawn(Node {
        position_type: PositionType::Absolute,
        top: percent(top),
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        height: percent(height),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn(Node {
            width: Val::Vw(sizes.width.pick(78.0, 112.0, 132.0)),
            max_width: sizes.width.pick(Val::Px(760.0), Val::Auto, Val::Auto),
            height: percent(100.0),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|scene| {
            // .cr-arena-cliff, left and right
            for (left, right, turn) in [
                (percent(-5.0), Val::Auto, 8.0f32),
                (Val::Auto, percent(-5.0), -8.0),
            ] {
                scene.spawn((
                    Node {
                        width: percent(19.0),
                        height: percent(90.0),
                        ..absolute(left, right, Val::Auto, percent(-4.0))
                    },
                    BorderRadius::all(percent(45.0)),
                    GradientFill::new(90.0, css_srgba("#5c442c"), css_srgba("#6e5032"))
                        .middle(css_srgba("#a17b4a"), 0.42)
                        .middle(css_srgba("#d1a866"), 0.52),
                    Transform::from_rotation(Quat::from_rotation_z(turn.to_radians())),
                ));
            }

            // .cr-arena-field: rotateX(19deg) seen without perspective shortens it
            // to cos 19 degrees of its height; rotateZ(-1.5deg) turns it slightly.
            scene
                .spawn((
                    Node {
                        border: UiRect::all(Val::Px(7.0)),
                        overflow: Overflow::clip(),
                        overflow_clip_margin: OverflowClipMargin::padding_box(),
                        ..absolute(percent(8.0), percent(8.0), percent(3.0), percent(14.0))
                    },
                    BorderRadius::all(Val::Px(20.0)),
                    GradientFill::new(135.0, css_srgba("#7fc65d"), css_srgba("#86c963"))
                        .middle(css_srgba("#4eaa50"), 0.5)
                        .border(7.0, css_srgba("#a97942")),
                    shadows(vec![
                        drop_shadow(css("#71482a"), 8.0, 0.0, 0.0),
                        drop_shadow(rgba(0, 0, 0, 0.3), 16.0, 28.0, 0.0),
                    ]),
                    Transform {
                        rotation: Quat::from_rotation_z((-1.5f32).to_radians()),
                        scale: Vec3::new(1.0, 19.0f32.to_radians().cos(), 1.0),
                        ..default()
                    },
                ))
                .with_children(|field| {
                    // .cr-lane
                    for (left, right) in [(percent(30.0), Val::Auto), (Val::Auto, percent(30.0))] {
                        field.spawn((
                            Node {
                                width: Val::Px(2.0),
                                ..absolute(left, right, Val::Px(0.0), Val::Px(0.0))
                            },
                            BackgroundColor(rgba(230, 245, 176, 0.18)),
                        ));
                    }
                    // .cr-river: striped water between two sandy banks
                    field.spawn((
                        Node {
                            height: percent(13.0),
                            border: UiRect::vertical(Val::Px(4.0)),
                            ..absolute(Val::Px(0.0), Val::Px(0.0), percent(46.0), Val::Auto)
                        },
                        BackgroundColor(css("#4cbde4")),
                        BorderColor(css("#d9b56d")),
                    ));
                    // .cr-bridge
                    for (left, right) in [(percent(24.0), Val::Auto), (Val::Auto, percent(24.0))] {
                        field.spawn((
                            Node {
                                width: percent(13.0),
                                height: percent(21.0),
                                border: UiRect::all(Val::Px(4.0)),
                                ..absolute(left, right, percent(42.0), Val::Auto)
                            },
                            BackgroundColor(css("#e4bd78")),
                            BorderColor(css("#80522e")),
                            BorderRadius::all(Val::Px(5.0)),
                        ));
                    }
                    // .cr-tower: blue near, red far
                    for (left, right, top, bottom, colours, edge) in [
                        (
                            percent(17.0),
                            Val::Auto,
                            Val::Auto,
                            percent(7.0),
                            ["#246ba8", "#59b8e8", "#205d9b"],
                            "#b5e6ff",
                        ),
                        (
                            Val::Auto,
                            percent(17.0),
                            Val::Auto,
                            percent(7.0),
                            ["#246ba8", "#59b8e8", "#205d9b"],
                            "#b5e6ff",
                        ),
                        (
                            percent(17.0),
                            Val::Auto,
                            percent(7.0),
                            Val::Auto,
                            ["#a95e31", "#e3a14f", "#99512c"],
                            "#f3d18b",
                        ),
                        (
                            Val::Auto,
                            percent(17.0),
                            percent(7.0),
                            Val::Auto,
                            ["#a95e31", "#e3a14f", "#99512c"],
                            "#f3d18b",
                        ),
                    ] {
                        field
                            .spawn((
                                Node {
                                    width: percent(10.0),
                                    height: percent(24.0),
                                    border: UiRect::all(Val::Px(4.0)),
                                    ..absolute(left, right, top, bottom)
                                },
                                BorderRadius::all(Val::Px(7.0)),
                                GradientFill::new(
                                    90.0,
                                    css_srgba(colours[0]),
                                    css_srgba(colours[2]),
                                )
                                .middle(css_srgba(colours[1]), 0.48)
                                .border(4.0, css_srgba(edge)),
                                shadows(vec![drop_shadow(css("#744326"), 6.0, 0.0, 0.0)]),
                            ))
                            .with_children(|tower| {
                                // <i>: the gate
                                tower.spawn((
                                    Node {
                                        height: percent(45.0),
                                        ..absolute(
                                            percent(34.0),
                                            percent(34.0),
                                            Val::Auto,
                                            Val::Px(0.0),
                                        )
                                    },
                                    BackgroundColor(rgba(91, 49, 32, 0.62)),
                                    BorderRadius::top(Val::Px(5.0)),
                                ));
                            });
                    }
                    // .cr-arena-crest (a shield cut with clip-path in the original)
                    field
                        .spawn(Node {
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..absolute(Val::Px(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0))
                        })
                        .with_children(|centre| {
                            centre
                                .spawn((
                                    Node {
                                        width: Val::Px(66.0),
                                        height: Val::Px(66.0),
                                        border: UiRect::all(Val::Px(4.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BorderRadius::all(Val::Px(14.0)),
                                    GradientFill::new(
                                        145.0,
                                        css_srgba("#4a9bd1"),
                                        css_srgba("#124b7b"),
                                    )
                                    .border(4.0, css_srgba("#eacb7b")),
                                    shadows(vec![drop_shadow(css("#704725"), 5.0, 0.0, 0.0)]),
                                ))
                                .with_children(|crest| {
                                    crest.spawn((
                                        label("♛", &fonts.sans_regular, 43.0, css("#ffe28a")),
                                        shadow(3.0, "#693f20"),
                                    ));
                                });
                        });
                });
        });
    });

    // .cr-backdrop-vignette
    home.spawn((
        absolute(Val::Px(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0)),
        GradientFill::new(
            180.0,
            rgba_srgba(7, 31, 58, 0.34),
            rgba_srgba(4, 20, 39, 0.82),
        )
        .middle(rgba_srgba(7, 31, 58, 0.0), 0.18)
        .middle(rgba_srgba(4, 20, 39, 0.0), 0.55),
    ));
}

/// `#replays-page`: the replay library.
///
/// Only the replays saved on this device are listed. The original's second
/// section, "Public replays", reads them from the game's server, which is not
/// ported; the section is left out rather than shown empty.
///
/// The sizes follow the style sheets at the page's size (see [`ReplaysSizes`]).
fn spawn_replays_page(page: &mut ChildSpawnerCommands, fonts: &PageFonts, sizes: ReplaysSizes) {
    let w = sizes.width;
    let column = || Node {
        width: Val::Percent(100.0),
        max_width: Val::Px(920.0),
        ..default()
    };
    let eyebrow = css("#9ec9e7");
    let title = css("#fff0c1");
    let soft = css("#a8c6dd");

    page.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect {
                left: Val::Px(w.pick(22.0, 12.0, 12.0)),
                right: Val::Px(w.pick(22.0, 12.0, 12.0)),
                top: Val::Px(18.0),
                bottom: Val::Px(16.0),
            },
            overflow: Overflow::scroll_y(),
            overflow_clip_margin: OverflowClipMargin::padding_box(),
            ..fill_parent()
        },
        // linear-gradient(180deg, #123f68 0%, #0c3154 52%, #081f39 100%)
        GradientFill::new(180.0, css_srgba("#123f68"), css_srgba("#081f39"))
            .middle(css_srgba("#0c3154"), 0.52),
        ScrollPosition::default(),
        Scrollable,
        GlobalZIndex(28),
        Blocker::Other,
        ShownWhen::ReplaysPage,
        sizes,
    ))
    .with_children(|replays| {
        // .decks-header
        replays
            .spawn((
                // `gap: 15px` (10px up to 420 px) is written as a margin of the
                // heading: the layout engine drops the gaps of a row that holds
                // an `auto` margin.
                Node {
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    padding: UiRect::bottom(Val::Px(w.pick(17.0, 17.0, 11.0))),
                    border: UiRect::bottom(Val::Px(1.0)),
                    ..column()
                },
                BorderColor(rgba(212, 181, 119, 0.38)),
            ))
            .with_children(|header| {
                // #replays-back
                header
                    .spawn((
                        Node {
                            width: Val::Px(w.pick(45.0, 45.0, 39.0)),
                            height: Val::Px(w.pick(45.0, 45.0, 39.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BorderRadius::all(Val::Px(8.0)),
                        GradientFill::new(180.0, css_srgba("#397eac"), css_srgba("#164b75"))
                            .border(1.0, css_srgba("#e2c17a")),
                        shadows(vec![drop_shadow(css("#603e25"), 3.0, 0.0, 0.0)]),
                        Control::ReplaysBack,
                    ))
                    .with_children(|back| {
                        // font: 400 36px/1
                        back.spawn(label(
                            "‹",
                            &fonts.sans_regular,
                            w.pick(36.0, 36.0, 31.0),
                            css("#fff0c4"),
                        ));
                    });
                header
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(2.0),
                        margin: UiRect::left(Val::Px(w.pick(15.0, 15.0, 10.0))),
                        ..default()
                    })
                    .with_children(|heading| {
                        heading.spawn(label("MATCH ARCHIVE", &fonts.sans, 9.0, eyebrow));
                        // clamp(17px, 2.4vw, 23px), and 16px up to 420 px
                        let size = w.pick(
                            ClampedFont {
                                min: 17.0,
                                vw: 2.4,
                                max: 23.0,
                            },
                            ClampedFont {
                                min: 17.0,
                                vw: 2.4,
                                max: 23.0,
                            },
                            ClampedFont {
                                min: 16.0,
                                vw: 0.0,
                                max: 16.0,
                            },
                        );
                        heading.spawn((
                            label("Replay Library", &fonts.magic, size.max, title),
                            shadow(2.0, "#704725"),
                            size,
                        ));
                    });
                // #replays-refresh
                spawn_button(
                    header,
                    Control::ReplaysRefresh,
                    "↻ Refresh",
                    None,
                    &ButtonStyle {
                        background: css("#1d4d78"),
                        border: css("#3c6f9d"),
                        text: css("#edf6ff"),
                        font_size: 13.0,
                        min_height: 38.0,
                        padding: 6.0,
                        radius: 8.0,
                        fill: Some(
                            GradientFill::new(180.0, css_srgba("#245783"), css_srgba("#17436d"))
                                .border(1.0, css_srgba("#3c6f9d")),
                        ),
                        shadow: None,
                        media: None,
                        text_media: None,
                    },
                    fonts,
                    Node {
                        margin: UiRect::left(Val::Auto),
                        ..default()
                    },
                );
            });

        // .replays-content > .decks-active-section
        replays
            .spawn((
                Node {
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    margin: UiRect {
                        top: Val::Px(w.pick(17.0, 12.0, 12.0)),
                        bottom: Val::Px(14.0),
                        ..default()
                    },
                    // 14px; 10px up to 760 px and on a low page
                    padding: UiRect::all(Val::Px(if sizes.low {
                        10.0
                    } else {
                        w.pick(14.0, 10.0, 10.0)
                    })),
                    border: UiRect::all(Val::Px(1.0)),
                    ..column()
                },
                BorderRadius::all(Val::Px(10.0)),
                GradientFill::new(
                    180.0,
                    rgba_srgba(24, 72, 108, 0.94),
                    rgba_srgba(9, 37, 64, 0.97),
                )
                .border(1.0, rgba_srgba(222, 188, 119, 0.72)),
                shadows(vec![
                    drop_shadow(rgba(65, 43, 27, 0.8), 4.0, 0.0, 0.0),
                    drop_shadow(rgba(0, 0, 0, 0.22), 10.0, 24.0, 0.0),
                ]),
            ))
            .with_children(|section| {
                // .decks-section-heading
                section
                    .spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: w.pick(
                            AlignItems::FlexEnd,
                            AlignItems::FlexEnd,
                            AlignItems::FlexStart,
                        ),
                        column_gap: Val::Px(12.0),
                        margin: UiRect::bottom(Val::Px(12.0)),
                        ..default()
                    })
                    .with_children(|heading| {
                        heading
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(2.0),
                                ..default()
                            })
                            .with_children(|names| {
                                names.spawn(label(
                                    "SAVED ON THIS DEVICE",
                                    &fonts.sans,
                                    9.0,
                                    eyebrow,
                                ));
                                names.spawn((
                                    label(
                                        "Your replays",
                                        &fonts.magic,
                                        w.pick(14.0, 14.0, 12.0),
                                        title,
                                    ),
                                    shadow(2.0, "#704725"),
                                ));
                            });
                        // .decks-hint: `text-align: right`, and up to 420 px
                        // `max-width: 125px`
                        heading.spawn((
                            label(
                                "Solo and multiplayer matches",
                                &fonts.sans_regular,
                                w.pick(10.0, 10.0, 8.0),
                                soft,
                            ),
                            TextLayout::new_with_justify(JustifyText::Right),
                            Node {
                                max_width: w.pick(Val::Auto, Val::Auto, Val::Px(125.0)),
                                ..default()
                            },
                        ));
                    });
                // #local-replay-list: `display: grid; gap: 8px`
                section.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        ..default()
                    },
                    HudPart::ReplayList,
                ));
            });

        // .decks-footer
        replays
            .spawn((
                Node {
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(12.0),
                    margin: UiRect::top(Val::Auto),
                    padding: UiRect::top(Val::Px(13.0)),
                    border: UiRect::top(Val::Px(1.0)),
                    ..column()
                },
                BorderColor(rgba(212, 181, 119, 0.32)),
            ))
            .with_children(|footer| {
                // #replay-library-status: up to 420 px `max-width: 180px`
                footer.spawn((
                    label("", &fonts.sans_regular, w.pick(10.0, 10.0, 9.0), soft),
                    Node {
                        flex_shrink: 1.0,
                        max_width: w.pick(Val::Auto, Val::Auto, Val::Px(180.0)),
                        ..default()
                    },
                    Readout::ReplayLibraryStatus,
                ));
                // #replays-done
                footer
                    .spawn((
                        Node {
                            min_width: Val::Px(w.pick(112.0, 112.0, 88.0)),
                            min_height: Val::Px(w.pick(42.0, 42.0, 38.0)),
                            padding: UiRect::axes(Val::Px(22.0), Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BorderRadius::all(Val::Px(7.0)),
                        GradientFill::new(180.0, css_srgba("#ffe879"), css_srgba("#ed9f27"))
                            .border(1.0, css_srgba("#fff0a4")),
                        shadows(vec![
                            drop_shadow(css("#92551e"), 4.0, 0.0, 0.0),
                            drop_shadow(rgba(0, 0, 0, 0.25), 7.0, 12.0, 0.0),
                        ]),
                        Control::ReplaysDone,
                    ))
                    .with_children(|done| {
                        done.spawn(label("DONE", &fonts.magic, 12.0, css("#713d17")));
                    });
            });
    });
}

/// `.control-panel { z-index: 12 }`
const GAME_MENU_LAYER: i32 = 12;
/// `body[data-screen="home"] .control-panel { z-index: 24 }`: above the home
/// screen (20).
const GAME_MENU_LAYER_AT_HOME: i32 = 24;

/// The node that holds the game menu's panel; its `GlobalZIndex` is the panel's
/// `z-index`.
#[derive(Component)]
pub struct GameMenuLayer;

/// A part of the game menu that follows the game's state.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPart {
    /// `#step-back`, which is disabled while there is nothing to step back to.
    StepBack,
}

/// `.control-panel .secondary-button`
fn secondary_button() -> ButtonStyle {
    ButtonStyle {
        background: css("#2e75aa"),
        border: css("#79b7df"),
        text: css("#f5f9ff"),
        font_size: 13.0,
        min_height: 38.0,
        // A button's own padding: no rule sets one.
        padding: 6.0,
        radius: 7.0,
        fill: Some(
            GradientFill::new(180.0, css_srgba("#347fb5"), css_srgba("#286b9e"))
                .border(1.0, css_srgba("#79b7df")),
        ),
        shadow: Some(menu_button_shadow()),
        media: None,
        text_media: None,
    }
}

/// `.control-panel .primary-button`
fn primary_button() -> ButtonStyle {
    ButtonStyle {
        background: css("#fbcc57"),
        border: css("#ffe69a"),
        text: css("#674018"),
        font_size: 13.0,
        min_height: 40.0,
        padding: 6.0,
        radius: 7.0,
        fill: Some(
            GradientFill::new(180.0, css_srgba("#ffdf70"), css_srgba("#f5b83e"))
                .border(1.0, css_srgba("#ffe69a")),
        ),
        shadow: Some(menu_button_shadow()),
        media: None,
        text_media: None,
    }
}

/// `box-shadow: 0 2px 0 #164c83, 0 3px 5px rgba(20,48,73,.16)` (the inset highlight is not drawn).
fn menu_button_shadow() -> BoxShadow {
    shadows(vec![
        drop_shadow(css("#164c83"), 2.0, 0.0, 0.0),
        drop_shadow(rgba(20, 48, 73, 0.16), 3.0, 5.0, 0.0),
    ])
}

/// `#game-controls`: the game menu, a centred popup over a dimmed page.
///
/// Sizes and colours are those the style sheets end up giving each element
/// (`tools/golden/page-styles.mjs`). Three things follow from the sheets that
/// one might not expect. "Main menu" is only as wide as its text: no rule
/// stretches it. The simulation tools and the statistics show in player mode
/// too: the rule that opens the menu outranks the one that hides them. And
/// the three simulation buttons stand in one column: the rule for a control
/// row inside the match section outranks the one that puts them side by side.
///
/// Not here: "Online play" (`#online-play`), which opens the unported lobby.
fn spawn_game_menu(page: &mut ChildSpawnerCommands, fonts: &PageFonts) {
    let heading_ink = css("#315575");
    let soft = css("#385671");
    let strong = css("#173f65");
    let line = rgba(111, 169, 222, 0.2);
    let rule = rgba(68, 101, 131, 0.2);
    // .section-heading
    let heading = || Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        column_gap: Val::Px(8.0),
        ..default()
    };
    // .panel-section
    let section = |bottom: f32| Node {
        flex_direction: FlexDirection::Column,
        flex_shrink: 0.0,
        padding: UiRect::all(Val::Px(16.0)),
        border: UiRect::bottom(Val::Px(bottom)),
        ..default()
    };
    // @media (max-width: 390px) { .panel-section { padding: 10px !important } }
    fn section_padding(page: Vec2) -> UiRect {
        UiRect::all(Val::Px(if page.x <= 390.0 { 10.0 } else { 16.0 }))
    }
    // @media (max-width: 640px) { .team-section { border-right: 1px solid
    // rgba(112,129,112,.17) } }. (The two are the halves of a two-column grid
    // there, which the open menu's `display: block` undoes; the line stays.) A
    // Bevy border has one colour for its four sides, so a child draws this
    // line, and its pixel is part of the section's right padding.
    fn team_section_padding(page: Vec2) -> UiRect {
        let line = if page.x <= 640.0 { 1.0 } else { 0.0 };
        let padding = if page.x <= 390.0 { 10.0 } else { 16.0 };
        UiRect {
            right: Val::Px(padding + line),
            ..UiRect::all(Val::Px(padding))
        }
    }
    let column_line = rgba(112, 129, 112, 0.17);

    // body[data-controls-open="true"]::before: the veil under the open menu, with
    // `z-index: 11`. The top bar (10) is under it; the home screen (20) is above
    // it, so a menu opened there ("SETTINGS") darkens nothing.
    page.spawn((
        fill_parent(),
        BackgroundColor(rgba(2, 10, 22, 0.68)),
        GlobalZIndex(11),
        Blocker::Other,
        ShownWhen::GameMenu,
    ));
    // #game-controls in the middle of the page (`position: fixed; left: 50%;
    // top: 50%; transform: translate(-50%, -50%)`). `sync_game_menu` keeps its
    // layer. The node that centres it catches no presses: what is pressed
    // beside the panel is whatever lies there.
    page.spawn((
        Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..fill_parent()
        },
        GlobalZIndex(GAME_MENU_LAYER),
        GameMenuLayer,
        ShownWhen::GameMenu,
    ))
    .with_children(|backdrop| {
        backdrop
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(Val::Px(4.0)),
                    // overflow: auto
                    overflow: Overflow::scroll_y(),
                    overflow_clip_margin: OverflowClipMargin::padding_box(),
                    ..default()
                },
                BorderRadius::all(Val::Px(10.0)),
                GradientFill::new(180.0, css_srgba("#e8f1f6"), css_srgba("#cbdde8"))
                    .border(4.0, css_srgba("#718ba4")),
                // 0 0 0 2px #263f5b, 0 7px 0 #203a57, 0 16px 36px rgba(0,8,24,.58)
                shadows(vec![
                    drop_shadow(css("#263f5b"), 0.0, 0.0, 2.0),
                    drop_shadow(css("#203a57"), 7.0, 0.0, 0.0),
                    drop_shadow(rgba(0, 8, 24, 0.58), 16.0, 36.0, 0.0),
                ]),
                ScrollPosition::default(),
                Scrollable,
                Blocker::GameMenuPanel,
                HudPart::GameMenuPanel,
            ))
            .with_children(|panel| {
                // .match-control-section
                panel
                    .spawn((
                        section(1.0),
                        BorderColor(line),
                        Media(|page, style| style.node.padding = section_padding(page)),
                    ))
                    .with_children(|controls| {
                        controls
                            .spawn(Node {
                                margin: UiRect::bottom(Val::Px(12.0)),
                                // The close button's `auto` margin takes all the free
                                // space; the layout engine would take the gap off it.
                                column_gap: Val::Px(0.0),
                                ..heading()
                            })
                            .with_children(|row| {
                                row.spawn(label("GAME MENU", &fonts.magic, 11.0, heading_ink));
                                // #close-game-menu
                                row.spawn((
                                    Node {
                                        width: Val::Px(34.0),
                                        height: Val::Px(28.0),
                                        flex_shrink: 0.0,
                                        margin: UiRect {
                                            left: Val::Auto,
                                            right: Val::Px(-5.0),
                                            top: Val::Px(-5.0),
                                            bottom: Val::Px(-5.0),
                                        },
                                        border: UiRect::all(Val::Px(2.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BorderRadius::all(Val::Px(7.0)),
                                    GradientFill::new(
                                        180.0,
                                        css_srgba("#ff7770"),
                                        css_srgba("#a91f2a"),
                                    )
                                    .middle(css_srgba("#d82d36"), 0.72)
                                    .border(2.0, css_srgba("#ffffff")),
                                    BoxShadow::new(
                                        css("#81212c"),
                                        Val::Px(0.0),
                                        Val::Px(2.0),
                                        Val::Px(0.0),
                                        Val::Px(0.0),
                                    ),
                                    Control::CloseGameMenu,
                                ))
                                .with_children(|close| {
                                    close.spawn((
                                        label("×", &fonts.sans, 21.0, Color::WHITE),
                                        TextShadow {
                                            offset: Vec2::new(0.0, 1.0),
                                            color: rgba(0, 0, 0, 0.45),
                                        },
                                    ));
                                });
                            });

                        // #return-main-menu
                        spawn_button(
                            controls,
                            Control::ReturnMainMenu,
                            "⌂ \u{a0} Main menu",
                            None,
                            &secondary_button(),
                            fonts,
                            Node {
                                align_self: AlignSelf::FlexStart,
                                ..default()
                            },
                        );

                        // #new-battle: <span>↻</span> New match
                        let style = primary_button();
                        controls
                            .spawn((
                                Node {
                                    min_height: Val::Px(style.min_height),
                                    border: UiRect::all(Val::Px(1.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BorderRadius::all(Val::Px(style.radius)),
                                style
                                    .fill
                                    .clone()
                                    .expect("the primary button has a gradient"),
                                menu_button_shadow(),
                                Control::NewBattle,
                            ))
                            .with_children(|button| {
                                button.spawn((
                                    label("↻", &fonts.sans, 15.0, style.text),
                                    Node {
                                        margin: UiRect::right(Val::Px(7.0)),
                                        ..default()
                                    },
                                ));
                                button.spawn(label("New match", &fonts.sans, 13.0, style.text));
                            });

                        // .control-row > #pause
                        spawn_button(
                            controls,
                            Control::Pause,
                            "Ⅱ \u{a0} Pause",
                            Some(Readout::PauseButton),
                            &secondary_button(),
                            fonts,
                            Node {
                                margin: UiRect::top(Val::Px(9.0)),
                                ..default()
                            },
                        );

                        // .sound-controls
                        controls
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(13.0),
                                    margin: UiRect::top(Val::Px(13.0)),
                                    ..default()
                                },
                                // @media (max-width: 390px) { gap: 11px }
                                Media(|page, style| {
                                    style.node.row_gap =
                                        Val::Px(if page.x <= 390.0 { 11.0 } else { 13.0 });
                                }),
                            ))
                            .with_children(|sound| {
                                for (name, value, control) in [
                                    (
                                        "Sound effects",
                                        Readout::SoundEffectsValue,
                                        Control::SoundEffectsVolume,
                                    ),
                                    ("Music", Readout::MusicValue, Control::MusicVolume),
                                ] {
                                    // .volume-control
                                    sound
                                        .spawn(Node {
                                            flex_direction: FlexDirection::Column,
                                            row_gap: Val::Px(7.0),
                                            ..default()
                                        })
                                        .with_children(|volume| {
                                            volume
                                                .spawn(Node {
                                                    justify_content: JustifyContent::SpaceBetween,
                                                    align_items: AlignItems::Center,
                                                    ..default()
                                                })
                                                .with_children(|caption| {
                                                    caption.spawn(label(
                                                        name,
                                                        &fonts.sans_regular,
                                                        10.0,
                                                        css("#34536f"),
                                                    ));
                                                    caption.spawn((
                                                        label(
                                                            "100%",
                                                            &fonts.sans_regular,
                                                            9.0,
                                                            strong,
                                                        ),
                                                        value,
                                                    ));
                                                });
                                            // .volume-control input: `height: 16px`; on a
                                            // narrow page in portrait `height: 22px`
                                            let slider =
                                                spawn_slider(volume, control, css("#ffca4f"));
                                            volume.commands().entity(slider).insert(Media(
                                                |page, style| {
                                                    style.node.height =
                                                        Val::Px(if narrow_portrait(page) {
                                                            22.0
                                                        } else {
                                                            16.0
                                                        });
                                                },
                                            ));
                                        });
                                }
                            });

                        // details.debug-controls
                        controls
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    margin: UiRect::top(Val::Px(12.0)),
                                    padding: UiRect::top(Val::Px(9.0)),
                                    border: UiRect::top(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderColor(line),
                            ))
                            .with_children(|tools| {
                                // <summary>: the line that opens and closes the tools
                                tools
                                    .spawn((
                                        Node {
                                            align_items: AlignItems::Center,
                                            column_gap: Val::Px(5.0),
                                            ..default()
                                        },
                                        Control::SimulationTools,
                                    ))
                                    .with_children(|summary| {
                                        summary.spawn((
                                            label("▸", &fonts.sans, 9.0, heading_ink),
                                            Readout::SimulationToolsMarker,
                                        ));
                                        summary.spawn(label(
                                            "Simulation tools",
                                            &fonts.sans,
                                            9.0,
                                            heading_ink,
                                        ));
                                    });
                                // .debug-step-row
                                tools
                                    .spawn((
                                        Node {
                                            flex_direction: FlexDirection::Column,
                                            row_gap: Val::Px(8.0),
                                            margin: UiRect::top(Val::Px(9.0)),
                                            ..default()
                                        },
                                        ShownWhen::SimulationTools,
                                    ))
                                    .with_children(|row| {
                                        let step_back = spawn_button(
                                            row,
                                            Control::StepBack,
                                            "|◂",
                                            None,
                                            &secondary_button(),
                                            fonts,
                                            Node::default(),
                                        );
                                        row.commands().entity(step_back).insert(MenuPart::StepBack);
                                        spawn_button(
                                            row,
                                            Control::Step,
                                            "▸|",
                                            None,
                                            &secondary_button(),
                                            fonts,
                                            Node::default(),
                                        );
                                        // #speed.speed-button
                                        spawn_button(
                                            row,
                                            Control::Speed,
                                            "1×",
                                            Some(Readout::SpeedButton),
                                            &ButtonStyle {
                                                padding: 9.0,
                                                ..secondary_button()
                                            },
                                            fonts,
                                            Node {
                                                min_width: Val::Px(45.0),
                                                ..default()
                                            },
                                        );
                                    });
                            });
                    });

                // .team-section, twice
                for (second, title, side, readouts) in [
                    (
                        false,
                        "YOUR SIDE",
                        Readout::YourSide,
                        [Readout::BlueUnits, Readout::BlueTowers, Readout::BluePlayed],
                    ),
                    (
                        true,
                        "OPPONENT",
                        Readout::OpponentSide,
                        [Readout::RedUnits, Readout::RedTowers, Readout::RedPlayed],
                    ),
                ] {
                    let media: fn(Vec2, &mut MediaStyle) = if second {
                        // @media (max-width: 640px) { .control-panel
                        // .panel-section:nth-child(3) { border-bottom: 1px solid
                        // rgba(112,129,112,.17) } }
                        |page, style| {
                            let thin = page.x <= 640.0;
                            style.node.padding = team_section_padding(page);
                            style.node.border =
                                UiRect::bottom(Val::Px(if thin { 1.0 } else { 2.0 }));
                            style.border_color = Some(if thin {
                                rgba(112, 129, 112, 0.17)
                            } else {
                                rgba(68, 101, 131, 0.2)
                            });
                        }
                    } else {
                        |page, style| style.node.padding = team_section_padding(page)
                    };
                    panel
                        .spawn((section(2.0), BorderColor(rule), Media(media)))
                        .with_children(|team| {
                            // The `border-right` of pages up to 640px wide (see
                            // `team_section_padding`).
                            team.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    right: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    bottom: Val::Px(0.0),
                                    width: Val::Px(1.0),
                                    ..default()
                                },
                                BackgroundColor(column_line),
                                Media(|page, style| {
                                    style.node.display = if page.x <= 640.0 {
                                        Display::Flex
                                    } else {
                                        Display::None
                                    };
                                }),
                            ));
                            team.spawn(heading()).with_children(|row| {
                                row.spawn(label(title, &fonts.magic, 11.0, heading_ink));
                                // .team-label
                                row.spawn((label("", &fonts.sans, 10.0, soft), side));
                            });
                            // .team-stats: three equal columns
                            team.spawn(Node {
                                display: Display::Grid,
                                grid_template_columns: RepeatedGridTrack::fr(3, 1.0),
                                column_gap: Val::Px(8.0),
                                row_gap: Val::Px(8.0),
                                margin: UiRect::top(Val::Px(14.0)),
                                ..default()
                            })
                            .with_children(|stats| {
                                for (readout, caption) in
                                    readouts.into_iter().zip(["UNITS", "TOWERS", "PLAYED"])
                                {
                                    stats
                                        .spawn((
                                            Node {
                                                flex_direction: FlexDirection::Column,
                                                row_gap: Val::Px(3.0),
                                                border: UiRect::all(Val::Px(1.0)),
                                                ..default()
                                            },
                                            BackgroundColor(rgba(255, 255, 255, 0.5)),
                                            BorderColor(rgba(65, 101, 132, 0.22)),
                                            BorderRadius::all(Val::Px(6.0)),
                                        ))
                                        .with_children(|stat| {
                                            stat.spawn((
                                                label("0", &fonts.sans, 14.0, strong),
                                                readout,
                                            ));
                                            stat.spawn(label(caption, &fonts.sans, 10.0, soft));
                                        });
                                }
                            });
                        });
                }

                // .event-section: `min-height: 143px`; none on pages up to 640px wide
                panel
                    .spawn((
                        Node {
                            min_height: Val::Px(143.0),
                            ..section(2.0)
                        },
                        BorderColor(rule),
                        Media(|page, style| {
                            style.node.padding = section_padding(page);
                            style.node.min_height =
                                Val::Px(if page.x <= 640.0 { 0.0 } else { 143.0 });
                        }),
                    ))
                    .with_children(|events| {
                        events
                            .spawn(Node {
                                margin: UiRect::bottom(Val::Px(12.0)),
                                ..heading()
                            })
                            .with_children(|row| {
                                row.spawn(label("BATTLE FEED", &fonts.magic, 11.0, heading_ink));
                                // .feed-indicator
                                row.spawn((
                                    Node {
                                        width: Val::Px(5.0),
                                        height: Val::Px(5.0),
                                        ..default()
                                    },
                                    BackgroundColor(css("#65dc9a")),
                                    BorderRadius::MAX,
                                    BoxShadow::new(
                                        rgba(101, 220, 154, 0.12),
                                        Val::Px(0.0),
                                        Val::Px(0.0),
                                        Val::Px(3.0),
                                        Val::Px(0.0),
                                    ),
                                ));
                            });
                        // #event-feed: `display: grid; gap: 8px`; `gap: 5px` on pages
                        // up to 640px wide
                        events.spawn((
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(8.0),
                                ..default()
                            },
                            HudPart::EventFeed,
                            Media(|page, style| {
                                style.node.row_gap =
                                    Val::Px(if page.x <= 640.0 { 5.0 } else { 8.0 });
                            }),
                        ));
                    });

                // .panel-footer: `padding: 12px 18px`; `11px 14px` on pages up to
                // 820px wide
                panel
                    .spawn((
                        Node {
                            flex_shrink: 0.0,
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: Val::Px(8.0),
                            padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                            ..default()
                        },
                        Media(|page, style| {
                            style.node.padding = if page.x <= 820.0 {
                                UiRect::axes(Val::Px(14.0), Val::Px(11.0))
                            } else {
                                UiRect::axes(Val::Px(18.0), Val::Px(12.0))
                            };
                        }),
                    ))
                    .with_children(|footer| {
                        footer.spawn(label("PROTOTYPE 0.2", &fonts.sans, 10.0, soft));
                        footer.spawn(label("LOCAL PLAYER MATCH", &fonts.sans, 10.0, soft));
                    });
            });
    });
}

/// `#game-controls`: its `width` and its `max-height` on a page of this size.
fn game_menu_panel_size(page: Vec2, developer: bool) -> (f32, f32) {
    let small = page.x <= 640.0;
    // width: min(430px, 100vw - 28px), and min(430px, 100vw - 24px) on pages up
    // to 640px wide. In developer mode min(360px, 100vw - 28px) at every width.
    let width = if developer {
        (page.x - 28.0).min(360.0)
    } else if small {
        (page.x - 24.0).min(430.0)
    } else {
        (page.x - 28.0).min(430.0)
    };
    // max-height: min(820px, 100dvh - 32px, 92dvh), and 100dvh - 28px on pages up
    // to 640px wide.
    let highest = if small {
        page.y - 28.0
    } else {
        820.0f32.min(page.y - 32.0).min(page.y * 0.92)
    };
    (width, highest)
}

/// The game menu's layer (above the home screen when opened there), and
/// `.secondary-button:disabled { opacity: .35 }` for the step-back button.
pub fn sync_game_menu(
    game: Res<Game>,
    mut buttons: Query<(&MenuPart, &mut GradientFill, &Children)>,
    mut texts: Query<&mut TextColor>,
    mut layers: Query<&mut GlobalZIndex, With<GameMenuLayer>>,
) {
    let layer = if game.battle.body.screen == GameScreen::Home {
        GAME_MENU_LAYER_AT_HOME
    } else {
        GAME_MENU_LAYER
    };
    for mut z_index in &mut layers {
        if z_index.0 != layer {
            z_index.0 = layer;
        }
    }
    for (part, mut fill, children) in &mut buttons {
        let MenuPart::StepBack = part;
        let opacity = if game.battle.hud().step_back_button_disabled {
            0.35
        } else {
            1.0
        };
        if fill.opacity != opacity {
            fill.opacity = opacity;
        }
        for child in children.iter() {
            if let Ok(mut color) = texts.get_mut(child) {
                let wanted = color.0.with_alpha(opacity);
                if color.0 != wanted {
                    color.0 = wanted;
                }
            }
        }
    }
}

/// `#battle-preparation`: shown while a battle is being set up.
fn spawn_preparation(page: &mut ChildSpawnerCommands, fonts: &PageFonts) {
    page.spawn((
        Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(20.0), Val::Px(24.0)),
            ..fill_parent()
        },
        BackgroundColor(rgba(4, 13, 27, 0.82)),
        GlobalZIndex(2000),
        Blocker::Other,
        ShownWhen::Preparation,
    ))
    .with_children(|overlay| {
        // .battle-preparation-panel
        overlay
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    max_width: Val::Px(390.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect {
                        left: Val::Px(30.0),
                        right: Val::Px(30.0),
                        top: Val::Px(34.0),
                        bottom: Val::Px(26.0),
                    },
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BorderRadius::all(Val::Px(22.0)),
                GradientFill::new(
                    155.0,
                    rgba_srgba(24, 49, 78, 0.98),
                    rgba_srgba(10, 25, 46, 0.99),
                )
                .border(1.0, rgba_srgba(167, 204, 236, 0.2)),
                shadows(vec![drop_shadow(rgba(0, 0, 0, 0.48), 28.0, 90.0, 0.0)]),
            ))
            .with_children(|panel| {
                // .battle-preparation-mark
                panel
                    .spawn((
                        Node {
                            width: Val::Px(58.0),
                            height: Val::Px(58.0),
                            margin: UiRect::bottom(Val::Px(17.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BorderRadius::all(Val::Px(18.0)),
                        GradientFill::new(
                            145.0,
                            rgba_srgba(255, 205, 100, 0.2),
                            rgba_srgba(255, 160, 67, 0.08),
                        )
                        .border(1.0, rgba_srgba(255, 211, 116, 0.35)),
                    ))
                    .with_children(|mark| {
                        mark.spawn(label("⚔", &fonts.sans_regular, 29.0, css("#ffd27a")));
                    });
                panel.spawn(label("CLONE ROYALE", &fonts.sans, 10.0, css("#a9c7e6")));
                // font-size: clamp(21px, 5vw, 25px)
                panel.spawn((
                    label("Preparing battle", &fonts.sans, 25.0, Color::WHITE),
                    Node {
                        margin: UiRect {
                            top: Val::Px(9.0),
                            bottom: Val::Px(7.0),
                            ..default()
                        },
                        ..default()
                    },
                    ClampedFont {
                        min: 21.0,
                        vw: 5.0,
                        max: 25.0,
                    },
                ));
                panel
                    .spawn(Node {
                        min_height: Val::Px(22.0),
                        ..default()
                    })
                    .with_children(|status| {
                        status.spawn((
                            label("", &fonts.sans_regular, 13.0, css("#b9c9dc")),
                            Readout::PreparationStatus,
                        ));
                    });
                // .battle-preparation-track
                panel
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(8.0),
                            margin: UiRect::top(Val::Px(25.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            overflow: Overflow::clip(),
                            overflow_clip_margin: OverflowClipMargin::padding_box(),
                            ..default()
                        },
                        BackgroundColor(rgba(2, 10, 22, 0.75)),
                        BorderColor(rgba(255, 255, 255, 0.08)),
                        BorderRadius::MAX,
                    ))
                    .with_children(|track| {
                        track.spawn((
                            Node {
                                width: Val::Percent(0.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BorderRadius::MAX,
                            GradientFill::new(90.0, css_srgba("#65b8e8"), css_srgba("#9fe4ff")),
                            HudPart::PreparationFill,
                        ));
                    });
                // .battle-preparation-meta
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        margin: UiRect::top(Val::Px(11.0)),
                        ..default()
                    })
                    .with_children(|meta| {
                        meta.spawn((
                            label("0%", &fonts.sans, 10.0, css("#e8f5ff")),
                            Readout::PreparationPercent,
                        ));
                        meta.spawn(label("PLEASE WAIT", &fonts.sans, 10.0, css("#91a9c3")));
                    });
            });
    });
}

// ------------------------------------------------------------------ keeping the page up to date

fn is_shown(condition: ShownWhen, game: &Game) -> bool {
    let battle = &game.battle;
    let screen = battle.body.screen;
    match condition {
        ShownWhen::BattleScreen => screen == GameScreen::Battle,
        ShownWhen::HomeScreen => screen == GameScreen::Home,
        ShownWhen::ReplaysPage => !game.replay_library.replay_library_page_hidden,
        ShownWhen::GameMenu => battle.body.controls_open,
        ShownWhen::MatchResult => !battle.hud().match_result_hidden,
        ShownWhen::WatchReplayButton => !battle.hud().watch_replay_button_hidden,
        ShownWhen::ReplayControls => !game.replay_library.replay_controls_hidden,
        ShownWhen::Preparation => !game.navigation.preparation_hidden,
        ShownWhen::SimulationTools => game.simulation_tools_open,
        ShownWhen::Notice => battle.hud().overlay.notice_visible,
    }
}

/// `hidden` attributes and `display: none` rules.
pub fn sync_shown(game: Res<Game>, mut nodes: Query<(&ShownWhen, &mut Node, &mut Visibility)>) {
    for (condition, mut node, mut visibility) in &mut nodes {
        let shown = is_shown(*condition, &game);
        let (display, visible) = if shown {
            (Display::Flex, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        if node.display != display {
            node.display = display;
        }
        if *visibility != visible {
            *visibility = visible;
        }
    }
}

fn readout_text(readout: Readout, game: &Game) -> String {
    let battle = &game.battle;
    let hud = battle.hud();
    let overlay = &hud.overlay;
    match readout {
        Readout::Clock => overlay.clock.clone(),
        Readout::Mode => overlay.mode.clone(),
        Readout::Hint => overlay.hint.clone(),
        Readout::ElixirLabel => overlay.elixir_label.clone(),
        Readout::NoticeTitle => overlay.notice_title.clone(),
        Readout::NoticeSubtitle => overlay.notice_subtitle.clone(),
        Readout::NextCost => overlay
            .next_card
            .as_ref()
            .map(|next| next.cost.clone())
            .unwrap_or_default(),
        Readout::HandCost(index) => overlay.hand[index].cost.clone(),
        Readout::MatchStatus => hud.status_label.clone(),
        // `innerHTML` with `&nbsp;` in the original.
        Readout::PauseButton => hud.pause_button.replace("&nbsp;", "\u{a0}"),
        Readout::SpeedButton => game.input.speed_button.clone(),
        Readout::SoundEffectsValue => volume_label(game.audio_settings.sound_effects_volume),
        Readout::MusicValue => volume_label(game.audio_settings.music_volume),
        Readout::ResultTitle => hud.result_title.clone(),
        Readout::ResultSummary => hud.result_summary.clone(),
        Readout::PlayAgainButton => hud.play_again_button.clone(),
        Readout::ReplayTime => hud.replay_time.clone(),
        Readout::ReplayPlayButton => hud.replay_play_button.clone(),
        Readout::ReplaySpeed => speed_label(game.replay_speed),
        Readout::ReplayLibraryStatus => game.replay_library.replay_library_status.clone(),
        Readout::PreparationStatus => game.navigation.preparation_status.clone(),
        Readout::PreparationPercent => format!("{}%", game.navigation.preparation_progress),
        Readout::BlueUnits => hud.blue_units_label.clone(),
        Readout::BlueTowers => hud.blue_towers_label.clone(),
        Readout::BluePlayed => hud.blue_played_label.clone(),
        Readout::RedUnits => hud.red_units_label.clone(),
        Readout::RedTowers => hud.red_towers_label.clone(),
        Readout::RedPlayed => hud.red_played_label.clone(),
        Readout::YourSide => hud.your_side_label.text.clone(),
        Readout::OpponentSide => hud.opponent_side_label.text.clone(),
        Readout::SimulationToolsMarker => if game.simulation_tools_open {
            "▾"
        } else {
            "▸"
        }
        .to_string(),
    }
}

/// `textContent`
pub fn sync_readouts(game: Res<Game>, mut texts: Query<(&Readout, &mut Text)>) {
    for (readout, mut text) in &mut texts {
        let value = readout_text(*readout, &game);
        if text.0 != value {
            text.0 = value;
        }
    }
}

/// The size an image takes in a box under `object-fit: contain`.
fn contain(bounds: Vec2, image: Vec2) -> Vec2 {
    if image.x <= 0.0 || image.y <= 0.0 {
        return bounds;
    }
    let scale = (bounds.x / image.x).min(bounds.y / image.y);
    image * scale
}

/// The HUD's style rules that depend on the size of the page and on the
/// state of the game: `HUD_CSS`, including its `@media (max-width: 520px)` part.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync_hud(
    game: Res<Game>,
    size: Res<PageSize>,
    time: Res<Time>,
    asset_server: Res<AssetServer>,
    images: Res<Assets<Image>>,
    mut charges: ResMut<Assets<CardCharge>>,
    mut parts: Query<(
        &HudPart,
        &mut Node,
        Option<&mut ImageNode>,
        Option<&mut BackgroundColor>,
        Option<&mut BorderColor>,
        Option<&mut Transform>,
        Option<&MaterialNode<CardCharge>>,
    )>,
    mut texts: Query<(&Readout, &mut TextFont, &mut TextColor)>,
    mut elixir_width: Local<f32>,
) {
    let overlay = &game.battle.hud().overlay;
    let width = size.0.x;
    let narrow = width <= 520.0;
    let px = Val::Px;

    let card_height = if narrow {
        (0.18 * width).clamp(64.0, 84.0)
    } else {
        90.0
    };
    let next_size = Vec2::new(
        (0.08 * width).clamp(43.0, 62.0),
        if narrow { 70.0 } else { 82.0 },
    );
    // `.cr3d-hand`: the next card, then four cards sharing what is left.
    let hand_width = (width - 18.0).min(570.0);
    let hand_gap = if narrow {
        3.0
    } else {
        (0.01 * width).clamp(4.0, 9.0)
    };
    let card_width = ((hand_width - next_size.x - 3.0 - 4.0 * hand_gap) / 4.0).clamp(0.0, 116.0);
    let image_size = |path: Option<&str>| -> Option<(Handle<Image>, Vec2)> {
        let handle: Handle<Image> = asset_server.load(path?.trim_start_matches('/').to_string());
        let natural = images
            .get(&handle)
            .map_or(Vec2::new(285.0, 420.0), |image| image.size_f32());
        Some((handle, natural))
    };

    // `.cr3d-elixir-fill { transition: width .12s }`
    let target = overlay.elixir_fill_percent as f32;
    let step = (time.delta_secs() / 0.12).clamp(0.0, 1.0);
    *elixir_width += (target - *elixir_width) * step;

    let (clock_border, clock_background, clock_text) = match overlay.clock_mode {
        ClockMode::Urgent | ClockMode::Overtime => ("#f07855", "#482522ed", "#ffc0a6"),
        ClockMode::Double => ("#c78aff", "#102d50ed", "#e5c5ff"),
        ClockMode::Normal => ("#d7b66e", "#102d50ed", "#ffffff"),
    };

    for (part, mut node, image, background, border, transform, material) in &mut parts {
        match *part {
            HudPart::ClockRow => node.top = px(if narrow { 8.0 } else { 10.0 }),
            HudPart::ClockBox => {
                if let Some(mut background) = background {
                    background.0 = css(clock_background);
                }
                if let Some(mut border) = border {
                    border.0 = css(clock_border);
                }
            }
            HudPart::ModeRow => {}
            HudPart::HintRow => {
                node.bottom = px(if narrow { 111.0 } else { 124.0 });
                node.padding = UiRect::horizontal(px(14.0));
            }
            HudPart::ElixirRow => node.bottom = px(if narrow { 88.0 } else { 103.0 }),
            HudPart::ElixirBar => node.width = px((0.52 * width).min(250.0)),
            HudPart::ElixirFill => node.width = Val::Percent(*elixir_width),
            HudPart::ElixirLabel => {
                node.left = px(width / 2.0 + (0.27 * width).min(130.0));
                node.bottom = px(if narrow { 84.0 } else { 99.0 });
            }
            HudPart::HandRow => node.bottom = px(if narrow { 5.0 } else { 8.0 }),
            HudPart::Hand => {
                node.width = px(hand_width);
                node.column_gap = px(hand_gap);
            }
            HudPart::Next => {
                node.width = px(next_size.x);
                node.height = px(next_size.y);
            }
            HudPart::NextImage => {
                let Some(mut image) = image else { continue };
                let art = overlay.next_card.as_ref().map(|next| next.image);
                match image_size(art) {
                    Some((handle, natural)) => {
                        let fitted = contain(next_size, natural);
                        node.width = px(fitted.x);
                        node.height = px(fitted.y);
                        node.display = Display::Flex;
                        if image.image != handle {
                            image.image = handle;
                        }
                    }
                    None => node.display = Display::None,
                }
            }
            HudPart::Card(index) => {
                node.height = px(card_height);
                // `.cr3d-card[data-selected="true"] { transform: translateY(-9px) }`
                node.top = px(if overlay.hand[index].selected {
                    -9.0
                } else {
                    0.0
                });
                // `.cr3d-card[data-just-ready="true"]`: the card pops once (0.34 s,
                // largest at 42%). The original rebuilds the hand on every HUD
                // update, which cuts the animation short; so does clearing the flag here.
                if let Some(mut transform) = transform {
                    let scale = if overlay.hand[index].just_ready {
                        let elapsed = game.hand_ready_seconds[index];
                        let progress = (elapsed / 0.34).clamp(0.0, 1.0);
                        if progress < 0.42 {
                            1.0 + 0.09 * (progress / 0.42)
                        } else {
                            1.09 - 0.09 * ((progress - 0.42) / 0.58)
                        }
                    } else {
                        1.0
                    };
                    transform.scale = Vec3::splat(scale);
                }
            }
            HudPart::CardImage(index) => {
                let Some(mut image) = image else { continue };
                match image_size(overlay.hand[index].image) {
                    Some((handle, natural)) => {
                        let fitted = contain(Vec2::new(card_width, card_height), natural);
                        node.width = px(fitted.x);
                        node.height = px(fitted.y);
                        node.display = Display::Flex;
                        if image.image != handle {
                            image.image = handle;
                        }
                    }
                    None => node.display = Display::None,
                }
            }
            HudPart::CardCharge(index) => {
                let progress = overlay.hand[index].charge_progress.unwrap_or(0.0) as f32;
                if let Some(charge) = material.and_then(|material| charges.get_mut(&material.0)) {
                    if charge.values.x != progress {
                        charge.values.x = progress;
                    }
                }
            }
            HudPart::NoticeBox => node.min_width = px((width - 36.0).min(280.0)),
            HudPart::GameMenuPanel => {
                let (panel_width, highest) =
                    game_menu_panel_size(size.0, game.battle.body.developer);
                node.width = px(panel_width);
                node.max_height = px(highest);
            }
            HudPart::PreparationFill => {
                node.width = Val::Percent(game.navigation.preparation_progress as f32);
            }
            HudPart::SliderFill(control) | HudPart::SliderThumb(control) => {
                let thumb = matches!(part, HudPart::SliderThumb(_));
                let value = match control {
                    Control::SoundEffectsVolume => game.audio_settings.sound_effects_volume,
                    Control::MusicVolume => game.audio_settings.music_volume,
                    Control::ReplayTimeline => {
                        let hud = game.battle.hud();
                        let max: f64 = hud.replay_timeline_max.parse().unwrap_or(1.0);
                        let value: f64 = hud.replay_timeline_value.parse().unwrap_or(0.0);
                        if max > 0.0 {
                            value / max
                        } else {
                            0.0
                        }
                    }
                    _ => 0.0,
                };
                let percent = Val::Percent((value.clamp(0.0, 1.0) * 100.0) as f32);
                if thumb {
                    node.left = percent;
                } else {
                    node.width = percent;
                }
            }
            HudPart::ResultPanel | HudPart::ReplayList | HudPart::EventFeed => {}
        }
    }

    for (readout, mut font, mut color) in &mut texts {
        match readout {
            Readout::Clock => {
                font.font_size = if narrow { 16.0 } else { 19.0 };
                color.0 = css(clock_text);
            }
            Readout::Hint => font.font_size = if narrow { 9.0 } else { 10.0 },
            _ => {}
        }
    }
}

/// What [`sync_replay_list`] last drew: into which list, at which width, which
/// rows and which message.
type DrawnReplayList = (Entity, PageWidth, Vec<String>, Option<String>);

/// The rows of `#local-replay-list`, rebuilt when the list changes, when the
/// page's width crosses a limit of the style sheets, and when the replay
/// library itself has been built again.
pub fn sync_replay_list(
    game: Res<Game>,
    size: Res<PageSize>,
    fonts: Option<Res<PageFonts>>,
    lists: Query<(Entity, &HudPart)>,
    mut commands: Commands,
    mut drawn: Local<Option<DrawnReplayList>>,
) {
    let Some(fonts) = fonts else { return };
    let Some((list, _)) = lists.iter().find(|(_, part)| **part == HudPart::ReplayList) else {
        return;
    };
    let library = &game.replay_library;
    let w = PageWidth::of(size.0);
    let wanted = (
        list,
        w,
        library
            .local_replay_list
            .iter()
            .map(|row| format!("{}\n{}", row.title, row.subtitle))
            .collect::<Vec<_>>(),
        library.local_replay_empty.clone(),
    );
    if drawn.as_ref() == Some(&wanted) {
        return;
    }
    *drawn = Some(wanted);

    commands.entity(list).despawn_related::<Children>();
    commands.entity(list).with_children(|list| {
        if let Some(message) = &library.local_replay_empty {
            // .replay-empty
            list.spawn((
                label(message, &fonts.sans_regular, 10.0, css("#a8c6dd")),
                Node {
                    margin: UiRect::axes(Val::Px(8.0), Val::Px(14.0)),
                    ..default()
                },
            ));
        }
        // .replay-row-actions button.secondary-button: `padding: 5px 9px`, 9px
        // text; up to 420 px `padding: 4px 6px`, 8px text
        let action_button = ButtonStyle {
            background: css("#1d4d78"),
            border: css("#3c6f9d"),
            text: css("#edf6ff"),
            font_size: w.pick(9.0, 9.0, 8.0),
            min_height: 32.0,
            padding: w.pick(9.0, 9.0, 6.0),
            radius: 8.0,
            fill: Some(
                GradientFill::new(180.0, css_srgba("#245783"), css_srgba("#17436d"))
                    .border(1.0, css_srgba("#3c6f9d")),
            ),
            shadow: None,
            media: None,
            text_media: None,
        };
        for (index, row) in library.local_replay_list.iter().enumerate() {
            // .replay-row: a row with the buttons at its right end; up to
            // 760 px a column with the buttons below, as wide as the row
            let narrow = w != PageWidth::Wide;
            list.spawn((
                Node {
                    flex_direction: if narrow {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    },
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: if narrow {
                        AlignItems::FlexStart
                    } else {
                        AlignItems::Center
                    },
                    column_gap: Val::Px(12.0),
                    row_gap: Val::Px(8.0),
                    padding: if narrow {
                        UiRect::all(Val::Px(9.0))
                    } else {
                        UiRect::axes(Val::Px(12.0), Val::Px(10.0))
                    },
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(rgba(5, 25, 45, 0.42)),
                BorderColor(rgba(178, 206, 225, 0.22)),
                BorderRadius::all(Val::Px(7.0)),
            ))
            .with_children(|entry| {
                // .replay-row-details
                entry
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 1.0,
                        row_gap: Val::Px(4.0),
                        ..default()
                    })
                    .with_children(|details| {
                        details.spawn(label(&row.title, &fonts.magic, 10.0, css("#ffe18a")));
                        details.spawn(label(
                            &row.subtitle,
                            &fonts.sans_regular,
                            w.pick(9.0, 9.0, 8.0),
                            css("#b7ccdc"),
                        ));
                    });
                // .replay-row-actions (`width: 100%` up to 760 px, where each
                // button has `flex: 1`)
                entry
                    .spawn(Node {
                        flex_shrink: 0.0,
                        column_gap: Val::Px(6.0),
                        width: if narrow {
                            Val::Percent(100.0)
                        } else {
                            Val::Auto
                        },
                        ..default()
                    })
                    .with_children(|actions| {
                        for action in &row.actions {
                            spawn_button(
                                actions,
                                Control::WatchLocalReplay(index),
                                action,
                                None,
                                &action_button,
                                &fonts,
                                if narrow {
                                    Node {
                                        flex_grow: 1.0,
                                        flex_basis: Val::Px(0.0),
                                        ..default()
                                    }
                                } else {
                                    Node::default()
                                },
                            );
                        }
                    });
            });
        }
    });
}

/// The items of `#event-feed`, rebuilt when the feed changes.
pub fn sync_event_feed(
    game: Res<Game>,
    fonts: Option<Res<PageFonts>>,
    lists: Query<(Entity, &HudPart)>,
    mut commands: Commands,
    mut drawn: Local<Option<Vec<String>>>,
) {
    let Some(fonts) = fonts else { return };
    let feed = &game.battle.hud().event_feed;
    if drawn.as_ref() == Some(feed) {
        return;
    }
    let Some((list, _)) = lists.iter().find(|(_, part)| **part == HudPart::EventFeed) else {
        return;
    };
    *drawn = Some(feed.clone());

    commands.entity(list).despawn_related::<Children>();
    commands.entity(list).with_children(|list| {
        for line in feed {
            // .event-feed li, with the dot of li::before
            list.spawn(Node {
                padding: UiRect::left(Val::Px(12.0)),
                ..default()
            })
            .with_children(|item| {
                item.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(4.0),
                        width: Val::Px(4.0),
                        height: Val::Px(4.0),
                        ..default()
                    },
                    BackgroundColor(css("#65dc9a")),
                    BorderRadius::MAX,
                ));
                // `font-size: 12px`; `11px` on pages up to 420px wide
                item.spawn((
                    label(line, &fonts.sans_regular, 12.0, css("#47627a")),
                    Media(|page, style| {
                        style.font_size = Some(if page.x <= 420.0 { 11.0 } else { 12.0 });
                    }),
                ));
            });
        }
    });
}

/// An element with `overflow: auto`: the wheel moves its content.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Scrollable;

/// The wheel: scrolls the topmost scrollable element under the pointer.
pub fn scroll_page(
    pointer: Res<crate::game_main::PagePointer>,
    mut scrollables: Query<
        (
            &ComputedNode,
            &GlobalTransform,
            &InheritedVisibility,
            &mut ScrollPosition,
        ),
        With<Scrollable>,
    >,
) {
    let (Some(position), true) = (pointer.position, pointer.wheel != 0.0) else {
        return;
    };
    let mut best: Option<(u32, Mut<ScrollPosition>)> = None;
    for (computed, transform, visibility, scroll) in &mut scrollables {
        let scale = computed.inverse_scale_factor();
        let rect = Rect::from_center_size(
            transform.translation().truncate() * scale,
            computed.size() * scale,
        );
        if !visibility.get() || !rect.contains(position) {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(order, _)| computed.stack_index > *order)
        {
            best = Some((computed.stack_index, scroll));
        }
    }
    if let Some((_, mut scroll)) = best {
        // Bevy's layout keeps the offset inside the content.
        scroll.offset_y = (scroll.offset_y + pointer.wheel).max(0.0);
    }
}

/// After layout: where everything ended up. The game needs the boxes of the
/// hand's cards (`getBoundingClientRect` in `handCardAt`), and the input
/// needs those of the buttons.
#[allow(clippy::type_complexity)]
pub fn measure_page(
    mut game: ResMut<Game>,
    mut rects: ResMut<PageRects>,
    nodes: Query<(
        &ComputedNode,
        &GlobalTransform,
        &InheritedVisibility,
        Option<&CalculatedClip>,
        Option<&HudPart>,
        Option<&Control>,
        Option<&Blocker>,
    )>,
) {
    rects.rects.clear();
    let mut hand = [None; 4];
    for (computed, transform, visibility, clip, part, control, blocker) in &nodes {
        if !visibility.get() || computed.size().x <= 0.0 || computed.size().y <= 0.0 {
            continue;
        }
        let scale = computed.inverse_scale_factor();
        let mut rect = Rect::from_center_size(
            transform.translation().truncate() * scale,
            computed.size() * scale,
        );
        // What a scrolling parent hides cannot be pressed.
        if let Some(clip) = clip {
            rect = rect.intersect(Rect {
                min: clip.clip.min * scale,
                max: clip.clip.max * scale,
            });
            if rect.is_empty() {
                continue;
            }
        }
        if let Some(HudPart::Card(index)) = part {
            hand[*index] = Some([
                f64::from(rect.min.x),
                f64::from(rect.min.y),
                f64::from(rect.max.x),
                f64::from(rect.max.y),
            ]);
        }
        let target = match (control, blocker) {
            (Some(control), _) => Target::Control(*control),
            (None, Some(blocker)) => Target::Blocker(*blocker),
            (None, None) => continue,
        };
        rects.rects.push((target, rect, computed.stack_index));
    }
    let overlay = &mut game.bypass_change_detection().battle.hud_mut().overlay;
    for (index, rect) in hand.into_iter().enumerate() {
        overlay.set_hand_card_rect(index, rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn reads_css_colours() {
        assert_eq!(css_srgba("#fff"), Srgba::rgba_u8(255, 255, 255, 255));
        assert_eq!(css_srgba("#0008"), Srgba::rgba_u8(0, 0, 0, 136));
        assert_eq!(css_srgba("#102d50"), Srgba::rgba_u8(16, 45, 80, 255));
        assert_eq!(css_srgba("#102d50ed"), Srgba::rgba_u8(16, 45, 80, 237));
    }

    #[test]
    fn gives_dark_veils_the_alpha_that_looks_as_in_a_browser() {
        // Opaque colours and light ones keep the numbers written.
        assert_eq!(css("#102d50"), Color::srgba_u8(16, 45, 80, 255));
        assert_eq!(rgba(255, 255, 255, 0.5), Color::srgba(1.0, 1.0, 1.0, 0.5));
        // A dark translucent colour covers more: 1 - (1 - alpha)^2.2.
        let Color::Srgba(veil) = rgba(0, 0, 0, 0.5) else {
            panic!("the page's colours are sRGB");
        };
        assert!((veil.alpha - (1.0 - 0.5f32.powf(2.2))).abs() < 1e-6);
        assert_eq!((veil.red, veil.green, veil.blue), (0.0, 0.0, 0.0));
    }

    #[test]
    fn finds_controls_by_element_id() {
        assert_eq!(
            Control::from_element_id("menu-play"),
            Some(Control::MenuPlay)
        );
        assert_eq!(
            Control::from_element_id("local-replay-2"),
            Some(Control::WatchLocalReplay(2))
        );
        assert_eq!(Control::from_element_id("local-replay-"), None);
        assert_eq!(Control::from_element_id("menu-decks"), None);
    }

    #[test]
    fn fits_images_like_object_fit_contain() {
        // A card's art in a wide box is limited by the height.
        assert_eq!(
            contain(Vec2::new(116.0, 84.0), Vec2::new(285.0, 420.0)),
            Vec2::new(57.0, 84.0)
        );
        // The next card's narrow box limits the width.
        assert_eq!(
            contain(Vec2::new(57.0, 420.0), Vec2::new(285.0, 420.0)),
            Vec2::new(57.0, 84.0)
        );
    }

    /// The limits are the ones `tools/golden/page-styles.mjs` reports for the
    /// original: each pair of sizes below lies on the two sides of one.
    #[test]
    fn page_sizes_change_at_the_style_sheets_limits() {
        let width = |x: f32| PageWidth::of(Vec2::new(x, 800.0));
        assert_eq!(width(761.0), PageWidth::Wide);
        assert_eq!(width(760.0), PageWidth::Narrow);
        assert_eq!(width(421.0), PageWidth::Narrow);
        assert_eq!(width(420.0), PageWidth::Small);

        let home = |x: f32, y: f32| HomeSizes::for_page(Vec2::new(x, y));
        assert!(!home(1280.0, 651.0).low);
        assert!(home(1280.0, 650.0).low);
        assert!(!home(760.0, 721.0).low);
        assert!(home(760.0, 720.0).low);
        assert!(!home(420.0, 721.0).low);
        assert!(home(420.0, 720.0).low);
        assert_ne!(home(761.0, 800.0), home(760.0, 800.0));
        assert_eq!(home(760.0, 800.0), home(421.0, 960.0));

        let library = |x: f32, y: f32| ReplaysSizes::for_page(Vec2::new(x, y));
        assert!(!library(1280.0, 681.0).low);
        assert!(library(1280.0, 680.0).low);
        // Below 761 px the height changes nothing.
        assert_eq!(library(540.0, 960.0), library(540.0, 600.0));
        assert_eq!(library(400.0, 800.0), library(400.0, 600.0));
        assert_ne!(library(421.0, 800.0), library(420.0, 800.0));
    }

    /// The parts of the battle page that have `@media` rules, as `setup_page`
    /// makes them, in a world without a renderer.
    struct MediaPage(World);

    impl MediaPage {
        fn new() -> MediaPage {
            let mut world = World::new();
            world.insert_resource(PageSize(Vec2::new(1280.0, 720.0)));
            let fonts = PageFonts {
                magic: Handle::default(),
                sans: Handle::default(),
                sans_regular: Handle::default(),
            };
            world
                .commands()
                .spawn(Node::default())
                .with_children(|page| {
                    spawn_replay_controls(page, &fonts);
                    spawn_match_result(page, &fonts);
                    spawn_game_menu(page, &fonts);
                });
            world.flush();
            MediaPage(world)
        }

        /// Gives the page this size, as a resized window does.
        fn resize(&mut self, width: f32, height: f32) -> &mut MediaPage {
            self.0.resource_mut::<PageSize>().0 = Vec2::new(width, height);
            self.0.run_system_once(sync_media).expect("sync_media runs");
            self
        }

        /// The one element that carries this component.
        fn find<C: Component + PartialEq + std::fmt::Debug>(&mut self, wanted: C) -> Entity {
            let mut query = self.0.query::<(Entity, &C)>();
            let found: Vec<Entity> = query
                .iter(&self.0)
                .filter(|(_, component)| **component == wanted)
                .map(|(entity, _)| entity)
                .collect();
            assert_eq!(found.len(), 1, "elements with {wanted:?}");
            found[0]
        }

        fn node(&self, element: Entity) -> &Node {
            self.0.get::<Node>(element).expect("an element has a box")
        }

        fn parent(&self, element: Entity) -> Entity {
            self.0
                .get::<ChildOf>(element)
                .expect("it has a parent")
                .parent()
        }

        fn child(&self, element: Entity, index: usize) -> Entity {
            self.0.get::<Children>(element).expect("it has children")[index]
        }

        fn font_size(&self, text: Entity) -> f32 {
            self.0.get::<TextFont>(text).expect("a text").font_size
        }
    }

    fn all(value: f32) -> UiRect {
        UiRect::all(Val::Px(value))
    }

    /// `padding: <vertical>px <horizontal>px`
    fn sides(vertical: f32, horizontal: f32) -> UiRect {
        UiRect::axes(Val::Px(horizontal), Val::Px(vertical))
    }

    /// `.replay-controls` and what is in it: `@media (max-width: 480px)` of
    /// the original's `src/decks/decks.css`.
    #[test]
    fn replay_controls_shrink_on_pages_up_to_480_wide() {
        let mut page = MediaPage::new();
        let controls = page.find(ShownWhen::ReplayControls);
        let exit = page.find(Control::ReplayExit);
        let exit_text = page.child(exit, 0);
        let play = page.find(Control::ReplayPlay);
        let bottom_row = page.parent(play);

        for height in [300.0, 800.0] {
            page.resize(481.0, height);
            let node = page.node(controls);
            assert_eq!(
                (node.left, node.right, node.bottom),
                (Val::Px(12.0), Val::Px(12.0), Val::Px(12.0))
            );
            assert_eq!(node.padding, sides(12.0, 14.0));
            assert_eq!(page.node(bottom_row).column_gap, Val::Px(12.0));
            assert_eq!(page.node(exit).min_height, Val::Px(32.0));
            assert_eq!(page.node(exit).padding, UiRect::horizontal(Val::Px(10.0)));
            assert_eq!(page.font_size(exit_text), 10.0);

            page.resize(480.0, height);
            let node = page.node(controls);
            assert_eq!(
                (node.left, node.right, node.bottom),
                (Val::Px(6.0), Val::Px(6.0), Val::Px(6.0))
            );
            assert_eq!(node.padding, all(9.0));
            assert_eq!(page.node(bottom_row).column_gap, Val::Px(7.0));
            assert_eq!(page.node(exit).min_height, Val::Px(30.0));
            assert_eq!(page.node(exit).padding, UiRect::horizontal(Val::Px(7.0)));
            assert_eq!(page.font_size(exit_text), 9.0);
        }
    }

    /// `.match-result` and what is in it: `@media (max-width: 640px) and
    /// (orientation: portrait)` of the original's `src/app/home-mobile.css`.
    #[test]
    fn the_result_panel_changes_on_narrow_pages_in_portrait() {
        let mut page = MediaPage::new();
        let overlay = page.find(ShownWhen::MatchResult);
        let panel = page.find(HudPart::ResultPanel);
        let buttons = [
            page.find(Control::PlayAgain),
            page.find(Control::WatchReplay),
        ];

        // Wider than 640px, and up to 640px wide but wider than high.
        for (width, height) in [(1280.0, 720.0), (641.0, 960.0), (640.0, 639.0)] {
            page.resize(width, height);
            assert_eq!(page.node(overlay).padding, all(24.0), "{width}x{height}");
            assert_eq!(page.node(panel).max_width, Val::Px(300.0));
            assert_eq!(page.node(panel).padding, all(23.0));
            assert_eq!(
                page.0.get::<BorderRadius>(panel),
                Some(&BorderRadius::all(Val::Px(13.0)))
            );
            for button in buttons {
                assert_eq!(page.node(button).min_height, Val::Px(40.0));
            }
        }
        // A square page counts as portrait.
        for (width, height) in [(640.0, 960.0), (640.0, 640.0), (380.0, 700.0)] {
            page.resize(width, height);
            assert_eq!(page.node(overlay).padding, all(18.0), "{width}x{height}");
            assert_eq!(page.node(panel).max_width, Val::Px(320.0));
            assert_eq!(page.node(panel).padding, sides(22.0, 19.0));
            assert_eq!(
                page.0.get::<BorderRadius>(panel),
                Some(&BorderRadius::all(Val::Px(16.0)))
            );
            for button in buttons {
                assert_eq!(page.node(button).min_height, Val::Px(46.0));
            }
        }
    }

    /// `#game-controls` and what is in it. The limits, from the original's
    /// style sheets: 820px (`battle.css`), 640px (`battle.css`, `overlays.css`),
    /// 640px in portrait (`home-mobile.css`), 390px (`battle.css`).
    #[test]
    fn the_game_menu_changes_at_the_style_sheets_limits() {
        let mut page = MediaPage::new();
        let panel = page.find(HudPart::GameMenuPanel);
        let sections: Vec<Entity> = (0..5).map(|index| page.child(panel, index)).collect();
        let [controls, first_team, second_team, events, footer] = sections[..] else {
            panic!("the game menu has four sections and a footer");
        };
        let feed = page.find(HudPart::EventFeed);
        assert_eq!(page.parent(feed), events);
        let sliders = [
            page.find(Control::SoundEffectsVolume),
            page.find(Control::MusicVolume),
        ];
        let sound_controls = page.parent(page.parent(sliders[0]));
        assert_eq!(page.parent(sound_controls), controls);
        let timeline = page.find(Control::ReplayTimeline);
        let rule = rgba(68, 101, 131, 0.2);
        let column_line = rgba(112, 129, 112, 0.17);

        // .panel-footer { padding: 12px 18px }, and 11px 14px up to 820px.
        assert_eq!(
            page.resize(821.0, 600.0).node(footer).padding,
            sides(12.0, 18.0)
        );
        assert_eq!(
            page.resize(820.0, 600.0).node(footer).padding,
            sides(11.0, 14.0)
        );

        // Up to 640px wide, whichever way the page is turned.
        for height in [400.0, 960.0] {
            page.resize(641.0, height);
            assert_eq!(page.node(events).min_height, Val::Px(143.0));
            assert_eq!(page.node(feed).row_gap, Val::Px(8.0));
            for team in [first_team, second_team] {
                assert_eq!(page.node(team).padding, all(16.0));
                assert_eq!(page.node(team).border, UiRect::bottom(Val::Px(2.0)));
                assert_eq!(
                    page.0.get::<BorderColor>(team).map(|color| color.0),
                    Some(rule)
                );
                assert_eq!(page.node(page.child(team, 0)).display, Display::None);
            }

            page.resize(640.0, height);
            assert_eq!(page.node(events).min_height, Val::Px(0.0));
            assert_eq!(page.node(feed).row_gap, Val::Px(5.0));
            for team in [first_team, second_team] {
                // `border-right: 1px solid`: a line of its own, its pixel in the padding.
                let line = page.child(team, 0);
                assert_eq!(page.node(line).display, Display::Flex);
                assert_eq!(page.node(line).width, Val::Px(1.0));
                assert_eq!(
                    page.0.get::<BackgroundColor>(line).map(|color| color.0),
                    Some(column_line)
                );
                assert_eq!(
                    page.node(team).padding,
                    UiRect {
                        right: Val::Px(17.0),
                        ..all(16.0)
                    }
                );
            }
            // The first keeps its line below; the second gets the thin one.
            assert_eq!(page.node(first_team).border, UiRect::bottom(Val::Px(2.0)));
            assert_eq!(
                page.0.get::<BorderColor>(first_team).map(|color| color.0),
                Some(rule)
            );
            assert_eq!(page.node(second_team).border, UiRect::bottom(Val::Px(1.0)));
            assert_eq!(
                page.0.get::<BorderColor>(second_team).map(|color| color.0),
                Some(column_line)
            );
        }

        // .volume-control input { height: 16px }, and 22px on a narrow page in
        // portrait. The replay's timeline has no such rule.
        for (width, height, high) in [
            (641.0, 960.0, 16.0),
            (640.0, 639.0, 16.0),
            (640.0, 640.0, 22.0),
            (380.0, 700.0, 22.0),
        ] {
            page.resize(width, height);
            for slider in sliders {
                assert_eq!(page.node(slider).height, Val::Px(high), "{width}x{height}");
            }
            assert_eq!(page.node(timeline).height, Val::Px(16.0));
        }

        // .panel-section { padding: 10px !important } and .sound-controls
        // { gap: 11px } up to 390px.
        page.resize(391.0, 700.0);
        assert_eq!(page.node(controls).padding, all(16.0));
        assert_eq!(page.node(events).padding, all(16.0));
        assert_eq!(page.node(sound_controls).row_gap, Val::Px(13.0));
        page.resize(390.0, 700.0);
        assert_eq!(page.node(controls).padding, all(10.0));
        assert_eq!(page.node(events).padding, all(10.0));
        assert_eq!(
            page.node(first_team).padding,
            UiRect {
                right: Val::Px(11.0),
                ..all(10.0)
            }
        );
        assert_eq!(page.node(sound_controls).row_gap, Val::Px(11.0));
    }

    /// `#game-controls`: `width` and `max-height`.
    #[test]
    fn the_game_menu_s_panel_follows_the_page() {
        let size =
            |x: f32, y: f32, developer: bool| game_menu_panel_size(Vec2::new(x, y), developer);
        // min(430px, 100vw - 28px); min(820px, 100dvh - 32px, 92dvh)
        assert_eq!(size(1280.0, 720.0, false), (430.0, 720.0 * 0.92));
        assert_eq!(size(1280.0, 1000.0, false), (430.0, 820.0));
        assert_eq!(size(1280.0, 300.0, false), (430.0, 268.0));
        assert_eq!(size(641.0, 400.0, false), (430.0, 368.0));
        // Up to 640px: min(430px, 100vw - 24px); 100dvh - 28px
        assert_eq!(size(640.0, 400.0, false), (430.0, 372.0));
        assert_eq!(size(400.0, 800.0, false), (376.0, 772.0));
        // Developer mode: min(360px, 100vw - 28px) at every width.
        assert_eq!(size(1280.0, 720.0, true), (360.0, 720.0 * 0.92));
        assert_eq!(size(400.0, 800.0, true), (360.0, 772.0));
        assert_eq!(size(380.0, 700.0, true), (352.0, 672.0));
    }
}
