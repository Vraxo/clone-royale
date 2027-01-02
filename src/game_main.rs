//! Starts the game (`src/gameMain.ts`): builds the battle controller and
//! everything around it, and connects them to the window.
//!
//! The original wires its modules together by handing each the page elements
//! and callbacks it needs. Here [`Game`] holds the modules, and the systems
//! below call them when the page is used, once per display frame.
//!
//! Not started here, because they are not ported: the deck screen, the guest
//! profile, the account panel, battle emotes and everything online (client,
//! session, lobby, match results).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use bevy::app::ScheduleRunnerPlugin;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::camera::RenderTarget;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::render::view::VisibilitySystems;
use bevy::render::RenderPlugin;
use bevy::transform::TransformSystem;
use bevy::ui::update::update_clipping_system;
use bevy::ui::UiSystem;
use bevy::window::{ExitCondition, PrimaryWindow, WindowResolution};
use bevy::winit::WinitPlugin;

use crate::app::battle_controller::BattleController;
use crate::app::game_menu;
use crate::app::game_navigation::{create_game_navigation, GameNavigation, HomeButton};
use crate::audio::audio_settings::{
    load_audio_settings, render_audio_settings, volume_input, AudioSettings,
};
use crate::audio::menu_audio::{create_menu_audio, MenuAudio};
use crate::audio::sound_effects::create_sound_effects;
use crate::battle::battle_hud::create_battle_hud;
use crate::battle::battle_input::BattleInput;
use crate::battle::battle_loop::{start_battle_loop, BattleLoop};
use crate::battle::render::arena_renderer::{ArenaRenderer, RenderRequest};
use crate::battle::render::battle_overlay::{BattleOverlay, NOTICE_MILLISECONDS};
use crate::battle::render3d::battle_scene::{screen_to_world, ViewRect};
use crate::host::audio::{drive_audio, AudioOutputPlugin};
use crate::host::page::{
    attach_gradients, measure_page, scroll_page, setup_page, sync_clamped_fonts, sync_event_feed,
    sync_game_menu, sync_hud, sync_media, sync_readouts, sync_replay_list, sync_shown,
    sync_sized_screens, sync_topbar, Blocker, CardCharge, Control, Gradient, PageFonts, PageRects,
    PageSize, Target,
};
use crate::host::scene::{
    reset_animations, setup_battle_scene, sync_battle_scene, sync_preview, BattleCamera,
    BattleSceneState, RigPart, SceneAssets,
};
use crate::multiplayer::match_lifecycle::return_main_menu_click;
use crate::platform::clock::{Clock, ManualClock, SystemClock};
use crate::platform::document::GameScreen;
use crate::platform::storage::{FileStorage, MemoryStorage, Storage};
use crate::replays::replay_library::{initialize_replay_library, ReplayLibrary};

/// One step of a scripted session (`--screenshot`): what a player would do,
/// fed to the same code that real input reaches.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptAction {
    /// Play this many simulation steps.
    Ticks(u32),
    /// Press and release the pointer at this point of the page.
    Tap(f32, f32),
    /// Press and release the pointer in the middle of a control. The text is
    /// what the command line called it, for messages.
    Press(Control, String),
    /// Press a key (a DOM key name such as `Escape`).
    Key(String),
    /// Let this many frames pass.
    Wait(u32),
    /// Turn the wheel with the pointer at a point of the page: x, y, pixels down.
    Scroll(f32, f32, f32),
    /// From here on a battle that is started stays in its first state, with
    /// the overlay of `#battle-preparation` on the page, so that a picture can
    /// show the overlay. Without this the program is through with it within
    /// the frame of the click.
    HoldPreparation,
}

/// How the program was asked to run.
#[derive(Clone, Debug, Default)]
pub struct GameOptions {
    /// Draw one picture to this file and exit, without opening a window.
    pub screenshot: Option<PathBuf>,
    /// The size of the window or picture in pixels.
    pub size: Option<(u32, u32)>,
    /// With `screenshot`: the battle's seed. Otherwise the clock decides, as in the original.
    pub seed: Option<u32>,
    /// With `screenshot`: what happens before the picture is taken.
    pub script: Vec<ScriptAction>,
    /// With `screenshot`: stay on the home screen instead of starting a battle.
    pub home: bool,
    /// Start with the developer tools enabled, like `?mode=dev`.
    pub developer_mode: bool,
}

/// The game's modules: the constants at the top level of `gameMain.ts`.
#[derive(Resource)]
pub struct Game {
    /// `battle`
    pub battle: BattleController,
    /// `setBattleLoopActive`
    pub battle_loop: BattleLoop,
    /// `menuAudio`
    pub menu_audio: MenuAudio,
    /// `navigation`
    pub navigation: GameNavigation,
    /// What `bindBattleInput` keeps.
    pub input: BattleInput,
    /// What `initializeReplayLibrary` keeps.
    pub replay_library: ReplayLibrary,
    /// What `initializeAudioSettings` keeps.
    pub audio_settings: AudioSettings,
    /// The value of `#replay-speed`.
    pub replay_speed: f64,
    /// For each card of the hand, how long it has been marked as just affordable.
    pub hand_ready_seconds: [f32; 4],
    /// `<details class="debug-controls">` is open. The browser keeps this in
    /// the original: a click on its summary line opens and closes it.
    pub simulation_tools_open: bool,
    /// The notice last seen and when it appeared, in milliseconds.
    notice: (u32, f64),
    /// The page's size, shared with the renderer's screen projection.
    page_size: Arc<RwLock<(f64, f64)>>,
    /// No clock drives the battle: a script does (`--screenshot`).
    scripted: bool,
    /// [`ScriptAction::HoldPreparation`] was done.
    hold_preparation: bool,
}

/// The pointer and the keys, as the page sees them this frame.
#[derive(Resource, Default, Debug)]
pub struct PagePointer {
    /// In CSS pixels from the top left corner; `None` outside the page.
    pub position: Option<Vec2>,
    pub pressed: bool,
    pub just_pressed: bool,
    pub just_released: bool,
    pub moved: bool,
    /// How far the wheel asked to scroll this frame, in CSS pixels downwards.
    pub wheel: f32,
    /// The keys that went down this frame, by DOM key name.
    pub keys: Vec<String>,
}

/// The picture being drawn in screenshot mode.
#[derive(Resource)]
struct ScreenshotJob {
    path: PathBuf,
    image: Handle<Image>,
    script: VecDeque<ScriptAction>,
    /// The pointer is down from a `Tap` and must come up next frame.
    tap_down: bool,
    settled_frames: u32,
    requested: bool,
    started: std::time::Instant,
}

/// The speeds of `#replay-speed`.
const REPLAY_SPEEDS: [f64; 4] = [0.5, 1.0, 2.0, 4.0];

fn new_game(options: &GameOptions, width: f32, height: f32) -> Game {
    let scripted = options.screenshot.is_some();
    let page_size = Arc::new(RwLock::new((f64::from(width), f64::from(height))));

    // const renderer = new ArenaRenderer(); await renderer.initialize(host);
    let mut renderer = ArenaRenderer::new();
    renderer.initialize();
    let shared_size = Arc::clone(&page_size);
    renderer.set_screen_projection(Box::new(move |x, y| {
        let (width, height) = shared_size.read().map_or((0.0, 0.0), |size| *size);
        screen_to_world(
            ViewRect {
                left: 0.0,
                top: 0.0,
                width,
                height,
            },
            x,
            y,
        )
    }));

    // A scripted session must not depend on the time of day or touch the player's files.
    // (One thing still shows the time: the date a finished replay is stamped with,
    // which `ReplayRecorder` reads from the system itself, as the original's does.)
    let (clock, storage): (Box<dyn Clock>, Box<dyn Storage>) = if scripted {
        (
            Box::new(ManualClock::new(f64::from(options.seed.unwrap_or(1)), 0.0)),
            Box::new(MemoryStorage::new()),
        )
    } else {
        (
            Box::new(SystemClock::new()),
            Box::new(FileStorage::open(FileStorage::default_path())),
        )
    };

    // const battleHud = createBattleHud(new BattleOverlay(host));
    // const battle = new BattleController(renderer, battleHud, developerMode);
    let hud = create_battle_hud(BattleOverlay::new());
    let mut battle = BattleController::with_environment(
        renderer,
        hud,
        options.developer_mode,
        clock,
        storage,
        create_sound_effects(),
    );
    // document.body.dataset.mode = developerMode ? "developer" : "player";
    battle.body.developer = options.developer_mode;

    let mut battle_loop = start_battle_loop();
    let mut menu_audio = create_menu_audio();
    let navigation = create_game_navigation(&mut battle, &mut battle_loop);
    menu_audio.start_music();

    // initializeAudioSettings(battle, menuAudio);
    let audio_settings = load_audio_settings(battle.storage_mut());
    render_audio_settings(audio_settings, &mut battle, &mut menu_audio);

    // bindBattleInput(battle); battle.initialize(); battle.setPaused(true);
    let input = BattleInput::new();
    battle.initialize();
    battle.set_paused(true);

    Game {
        battle,
        battle_loop,
        menu_audio,
        navigation,
        input,
        replay_library: initialize_replay_library(),
        audio_settings,
        replay_speed: 1.0,
        hand_ready_seconds: [0.0; 4],
        simulation_tools_open: false,
        notice: (0, 0.0),
        page_size,
        scripted,
        hold_preparation: false,
    }
}

/// A button was clicked: the `click` listeners of the page.
fn click(game: &mut Game, control: Control) {
    // gameNavigation's listener on the whole document runs first.
    let button = match control {
        Control::MenuPlay => HomeButton::Play,
        Control::MenuSettings => HomeButton::Settings,
        _ => HomeButton::Other,
    };
    game.navigation
        .home_button_click(button, &game.battle, &mut game.menu_audio);

    let Game {
        battle,
        battle_loop,
        menu_audio,
        navigation,
        input,
        replay_library,
        replay_speed,
        simulation_tools_open,
        ..
    } = game;
    match control {
        Control::SimulationTools => *simulation_tools_open = !*simulation_tools_open,
        Control::GameMenuToggle => game_menu::toggle_click(&mut battle.body, menu_audio),
        Control::CloseGameMenu => game_menu::close_click(&mut battle.body),
        Control::ReturnMainMenu => {
            return_main_menu_click(battle, navigation, menu_audio, battle_loop);
        }
        Control::NewBattle => input.new_battle_click(battle),
        Control::Pause => input.pause_click(battle),
        Control::Speed => input.speed_click(battle),
        Control::PlayAgain => input.play_again_click(battle),
        Control::WatchReplay => {
            replay_library.watch_replay_click(battle, navigation, menu_audio, battle_loop);
        }
        Control::ReplayExit => {
            replay_library.replay_exit_click(battle, navigation, menu_audio, battle_loop);
        }
        Control::ReplayPlay => replay_library.replay_play_click(battle),
        Control::ReplaySpeed => {
            // A `<select>` in the original; here each click picks the next option.
            let index = REPLAY_SPEEDS
                .iter()
                .position(|speed| speed == replay_speed)
                .map_or(1, |index| (index + 1) % REPLAY_SPEEDS.len());
            *replay_speed = REPLAY_SPEEDS[index];
            replay_library.replay_speed_change(battle, *replay_speed);
        }
        Control::MenuPlay => navigation.start_solo_battle(battle, battle_loop),
        Control::MenuSettings => game_menu::set_game_menu_open(&mut battle.body, true),
        Control::MenuReplays => replay_library.open_replay_library(battle),
        Control::ReplaysBack | Control::ReplaysDone => replay_library.close_replay_library(battle),
        Control::ReplaysRefresh => replay_library.refresh_click(battle),
        Control::WatchLocalReplay(index) => {
            replay_library.watch_local_replay_click(
                index,
                battle,
                navigation,
                menu_audio,
                battle_loop,
            );
        }
        // These act when the pointer goes down or moves, not on a click.
        Control::StepBack
        | Control::Step
        | Control::SoundEffectsVolume
        | Control::MusicVolume
        | Control::ReplayTimeline => {}
    }
}

/// A slider was moved to where the pointer is: its `input` listeners.
fn slide(game: &mut Game, control: Control, rect: Rect, position: Vec2) {
    let fraction = f64::from(((position.x - rect.min.x) / rect.width().max(1.0)).clamp(0.0, 1.0));
    match control {
        Control::SoundEffectsVolume | Control::MusicVolume => {
            // step="0.01"
            let value = (fraction * 100.0).round() / 100.0;
            let sound_effects = control == Control::SoundEffectsVolume;
            // audioSettings' listener was added first, battleInput's second.
            volume_input(
                &mut game.audio_settings,
                sound_effects,
                value,
                &mut game.battle,
                &mut game.menu_audio,
            );
            if sound_effects {
                game.input
                    .sound_effects_volume_input(&mut game.battle, value);
            } else {
                game.input.music_volume_input(&mut game.battle, value);
            }
        }
        Control::ReplayTimeline => {
            let max: f64 = game.battle.hud().replay_timeline_max.parse().unwrap_or(1.0);
            let value = (fraction * max).round();
            game.replay_library
                .replay_timeline_input(&mut game.battle, value);
        }
        _ => {}
    }
}

/// The window's pointer, keys and size.
fn read_window_input(
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: EventReader<MouseWheel>,
    mut pointer: ResMut<PagePointer>,
    mut size: ResMut<PageSize>,
) {
    // A notch of a wheel scrolls three lines in most browsers; a line here is 40 pixels.
    pointer.wheel = wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => -event.y * 40.0,
            MouseScrollUnit::Pixel => -event.y,
        })
        .sum();
    let Ok(window) = windows.single() else {
        return;
    };
    let window_size = Vec2::new(window.width(), window.height());
    if size.0 != window_size {
        size.0 = window_size;
    }
    let position = window.cursor_position();
    pointer.moved = position != pointer.position;
    pointer.position = position;
    pointer.pressed = buttons.pressed(MouseButton::Left);
    pointer.just_pressed = buttons.just_pressed(MouseButton::Left);
    pointer.just_released = buttons.just_released(MouseButton::Left);
    pointer.keys = keys
        .get_just_pressed()
        .map(|key| {
            match key {
                KeyCode::Escape => "Escape",
                _ => "Unidentified",
            }
            .to_string()
        })
        .collect();
}

/// The page's pointer and key listeners.
fn page_input(
    mut game: ResMut<Game>,
    pointer: Res<PagePointer>,
    rects: Res<PageRects>,
    size: Res<PageSize>,
    time: Res<Time<Real>>,
    mut captured: Local<Option<Control>>,
    mut over_battlefield: Local<bool>,
) {
    let game = &mut *game;
    let now = time.elapsed_secs_f64() * 1000.0;
    if let Ok(mut shared) = game.page_size.write() {
        *shared = (f64::from(size.0.x), f64::from(size.0.y));
    }

    for key in &pointer.keys {
        // The first key or press allows sound, as in a browser.
        game.menu_audio.unlock();
        game.battle.unlock_audio();
        game_menu::key_down(&mut game.battle.body, key);
    }

    let target = pointer
        .position
        .and_then(|position| rects.target_at(position));
    let on_battle_screen = game.battle.body.screen == GameScreen::Battle;

    if let (true, Some(position)) = (pointer.just_pressed, pointer.position) {
        game.menu_audio.unlock();
        game.battle.unlock_audio();

        // gameMenu: a press outside the open menu closes it.
        let inside_game_menu = match target {
            Some((Target::Control(control), _)) => control.is_in_game_menu(),
            Some((Target::Blocker(blocker), _)) => blocker == Blocker::GameMenuPanel,
            None => false,
        };
        if !inside_game_menu {
            game_menu::pointer_down_outside(&mut game.battle.body);
        }

        match target {
            Some((Target::Control(control), rect)) => {
                *captured = Some(control);
                match control {
                    Control::Step => game.input.step_pointer_down(&mut game.battle, 0, now),
                    Control::StepBack => {
                        game.input.step_back_pointer_down(&mut game.battle, 0, now);
                    }
                    control if control.is_slider() => slide(game, control, rect, position),
                    _ => {}
                }
            }
            Some((Target::Blocker(_), _)) => {}
            // Nothing in the way: the press reaches the battlefield (or a card of the hand).
            None if on_battle_screen => {
                game.input.pointer_down(
                    &mut game.battle,
                    0,
                    f64::from(position.x),
                    f64::from(position.y),
                );
            }
            None => {}
        }
    }

    if let (true, true, Some(control), Some(position)) =
        (pointer.pressed, pointer.moved, *captured, pointer.position)
    {
        if control.is_slider() {
            if let Some(rect) = rects.rect_of(control) {
                slide(game, control, rect, position);
            }
        }
    }

    if pointer.just_released {
        if let Some(control) = captured.take() {
            let released_on_it =
                matches!(target, Some((Target::Control(over), _)) if over == control);
            if released_on_it && !control.is_slider() {
                click(game, control);
            }
        }
        game.input.pointer_up();
    }

    // `pointermove` and `pointerleave` on the battlefield.
    let free_position = pointer
        .position
        .filter(|_| on_battle_screen && target.is_none());
    match free_position {
        Some(position) => {
            if pointer.moved || !*over_battlefield {
                game.input.pointer_move(
                    &mut game.battle,
                    f64::from(position.x),
                    f64::from(position.y),
                );
            }
        }
        None if *over_battlefield => game.input.pointer_leave(&mut game.battle),
        None => {}
    }
    *over_battlefield = free_position.is_some();

    // The repeat timers of the held step buttons.
    game.input.tick(&mut game.battle, now);
}

/// One display frame: advance the battle and bring the scene up to date.
#[allow(clippy::too_many_arguments)]
fn drive_battle(
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
    mut scene: ResMut<BattleSceneState>,
    mut commands: Commands,
    mut assets: ResMut<SceneAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<(&mut Transform, &mut Visibility)>,
    children: Query<&Children>,
    rig_parts: Query<&RigPart>,
) {
    let game = &mut *game;
    let timestamp = time.elapsed_secs_f64() * 1000.0;

    // requestAnimationFrame: first whoever waits for a frame, then the battle loop.
    if !(game.hold_preparation && game.navigation.is_starting_battle()) {
        game.navigation.animation_frame(
            &mut game.battle,
            &mut game.menu_audio,
            &mut game.battle_loop,
        );
    }
    if game.scripted {
        game.battle.update_hud();
    } else if let Some(elapsed) = game.battle_loop.frame(timestamp) {
        game.battle.update(elapsed);
    }

    // `setTimeout(..., 2800)` in BattleOverlay: a notice goes away by itself.
    let overlay = &mut game.battle.hud_mut().overlay;
    if overlay.notice_serial != game.notice.0 {
        game.notice = (overlay.notice_serial, timestamp);
    } else if overlay.notice_visible && timestamp - game.notice.1 >= NOTICE_MILLISECONDS {
        overlay.notice_timeout();
    }
    for (seconds, card) in game.hand_ready_seconds.iter_mut().zip(&overlay.hand) {
        *seconds = if card.just_ready {
            *seconds + time.delta_secs()
        } else {
            0.0
        };
    }

    for request in game.battle.renderer.take_requests() {
        match request {
            RenderRequest::ConsumeEvents { events, time } => {
                scene.unit_renderer.consume_events(&events, time);
            }
            RenderRequest::ResetAnimations => reset_animations(&mut scene),
            _ => {}
        }
    }
    sync_battle_scene(
        game.battle.state(),
        &mut scene,
        &mut commands,
        &mut assets,
        &mut meshes,
        &mut materials,
        &mut transforms,
        &children,
        &rig_parts,
    );
    sync_preview(
        game.battle.renderer.unit_preview(),
        &mut scene,
        &mut commands,
        &mut assets,
        &mut meshes,
        &mut materials,
    );
}

fn point_camera_at_image(
    job: Res<ScreenshotJob>,
    mut cameras: Query<&mut Camera, With<BattleCamera>>,
) {
    for mut camera in &mut cameras {
        camera.target = RenderTarget::Image(job.image.clone().into());
    }
}

/// Screenshot mode's player: performs the script, one action per frame.
fn run_script(
    mut job: ResMut<ScreenshotJob>,
    mut game: ResMut<Game>,
    mut pointer: ResMut<PagePointer>,
    rects: Res<PageRects>,
) {
    pointer.just_pressed = false;
    pointer.just_released = false;
    pointer.moved = false;
    pointer.wheel = 0.0;
    pointer.keys.clear();

    // Nothing can be pressed before the page has been laid out.
    if rects.is_empty() {
        return;
    }

    if job.tap_down {
        job.tap_down = false;
        pointer.pressed = false;
        pointer.just_released = true;
        return;
    }
    // A battle that is being prepared must be on screen before anything is done to it.
    if game.navigation.is_starting_battle() && !game.hold_preparation {
        return;
    }
    match job.script.pop_front() {
        Some(ScriptAction::Ticks(ticks)) => {
            for _ in 0..ticks {
                game.battle.step_forward();
            }
        }
        Some(ScriptAction::Tap(x, y)) => {
            pointer.position = Some(Vec2::new(x, y));
            pointer.moved = true;
            pointer.pressed = true;
            pointer.just_pressed = true;
            job.tap_down = true;
        }
        Some(ScriptAction::Press(control, name)) => {
            // A script that cannot do what it says must not end in a picture
            // of something else.
            let Some(rect) = rects.rect_of(control) else {
                eprintln!("clone-royale: --press {name}: it is not on the page now");
                std::process::exit(3);
            };
            let middle = rect.center();
            match rects.target_at(middle) {
                Some((Target::Control(on_top), _)) if on_top == control => {}
                on_top => {
                    eprintln!(
                        "clone-royale: --press {name}: at its middle ({:.0},{:.0}) the pointer reaches {on_top:?} instead",
                        middle.x, middle.y
                    );
                    std::process::exit(3);
                }
            }
            pointer.position = Some(middle);
            pointer.moved = true;
            pointer.pressed = true;
            pointer.just_pressed = true;
            job.tap_down = true;
        }
        Some(ScriptAction::Key(key)) => pointer.keys.push(key),
        Some(ScriptAction::Scroll(x, y, down)) => {
            pointer.position = Some(Vec2::new(x, y));
            pointer.moved = true;
            pointer.wheel = down;
        }
        Some(ScriptAction::Wait(frames)) => {
            if frames > 1 {
                job.script.push_front(ScriptAction::Wait(frames - 1));
            }
        }
        Some(ScriptAction::HoldPreparation) => game.hold_preparation = true,
        None => {}
    }
}

fn take_screenshot(
    mut commands: Commands,
    mut job: ResMut<ScreenshotJob>,
    game: Res<Game>,
    fonts: Option<Res<PageFonts>>,
    asset_server: Res<AssetServer>,
    images: Query<&ImageNode>,
    mut exit: EventWriter<AppExit>,
) {
    // The picture waits for the script to end and for everything the page
    // shows to be loaded, and then for a few frames to draw it.
    let loaded = fonts.is_some_and(|fonts| {
        [&fonts.magic, &fonts.sans, &fonts.sans_regular]
            .into_iter()
            .all(|font| asset_server.is_loaded(font))
    }) && images
        .iter()
        .all(|node| node.image == Handle::default() || asset_server.is_loaded(&node.image));
    let busy = !job.script.is_empty()
        || job.tap_down
        || (game.navigation.is_starting_battle() && !game.hold_preparation);
    job.settled_frames = if loaded && !busy {
        job.settled_frames + 1
    } else {
        0
    };

    if job.settled_frames == 8 && !job.requested {
        job.requested = true;
        let _ = std::fs::remove_file(&job.path);
        commands
            .spawn(Screenshot::image(job.image.clone()))
            .observe(save_to_disk(job.path.clone()));
    }
    if job.requested && job.settled_frames >= 12 && job.path.exists() {
        // The picture is on disk (`save_to_disk` writes it before this system
        // can see the file). Leave at once instead of through `AppExit`: under
        // a software renderer the ordinary shutdown does not end cleanly. The
        // graphics library waits six seconds for the last frame, which such a
        // renderer can still be drawing, and then panics; waiting for the
        // renderer first was tried and ends in a crash inside the driver.
        std::process::exit(0);
    }
    if job.started.elapsed().as_secs() > 600 {
        error!("the picture was not written within ten minutes");
        exit.write(AppExit::error());
    }
}

/// Runs the game until the window is closed (or, in screenshot mode, until the picture is written).
pub fn run(options: GameOptions) -> AppExit {
    let (width, height) = options.size.unwrap_or((1280, 720));
    let mut game = new_game(&options, width as f32, height as f32);
    let mut app = App::new();

    if let Some(path) = options.screenshot.clone() {
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                // Finish compiling every shader before the first frame that needs it,
                // so that the picture never shows a half-built scene.
                .set(RenderPlugin {
                    synchronous_pipeline_compilation: true,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(
            std::time::Duration::from_millis(5),
        ));

        if !options.home {
            // What a click on "BATTLE" does.
            game.navigation
                .start_solo_battle(&mut game.battle, &mut game.battle_loop);
        }

        let mut image = Image::new_fill(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[0, 0, 0, 255],
            TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        );
        image.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::COPY_SRC
            | TextureUsages::TEXTURE_BINDING;
        let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.insert_resource(ScreenshotJob {
            path,
            image: handle,
            script: options.script.iter().cloned().collect(),
            tap_down: false,
            settled_frames: 0,
            requested: false,
            started: std::time::Instant::now(),
        })
        .add_systems(PostStartup, point_camera_at_image)
        .add_systems(Update, run_script.before(page_input))
        .add_systems(Last, take_screenshot);
    } else {
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Clone Royale".to_string(),
                resolution: WindowResolution::new(width as f32, height as f32),
                ..default()
            }),
            ..default()
        }))
        .add_systems(Update, read_window_input.before(page_input));
    }

    app.add_plugins((
        AudioOutputPlugin,
        UiMaterialPlugin::<CardCharge>::default(),
        UiMaterialPlugin::<Gradient>::default(),
    ))
    .insert_resource(game)
    .insert_resource(PageSize(Vec2::new(width as f32, height as f32)))
    .init_resource::<PagePointer>()
    .init_resource::<PageRects>()
    .init_resource::<SceneAssets>()
    .init_resource::<BattleSceneState>()
    .add_systems(Startup, (setup_battle_scene, setup_page))
    .add_systems(
        Update,
        (
            page_input,
            drive_battle,
            drive_audio,
            sync_sized_screens,
            (
                sync_shown,
                sync_readouts,
                sync_hud,
                sync_topbar,
                sync_clamped_fonts,
                sync_game_menu,
                sync_replay_list,
                sync_event_feed,
                scroll_page,
            ),
            // After the systems above: `sync_event_feed` makes elements that
            // carry `@media` rules of their own.
            sync_media,
            attach_gradients,
        )
            .chain(),
    )
    .add_systems(
        PostUpdate,
        // After everything `measure_page` reads is final for the frame: where
        // the nodes are, which are visible, what is clipped, what lies on top.
        measure_page
            .after(TransformSystem::TransformPropagate)
            .after(VisibilitySystems::VisibilityPropagate)
            .after(update_clipping_system)
            .after(UiSystem::Stack),
    )
    .run()
}
