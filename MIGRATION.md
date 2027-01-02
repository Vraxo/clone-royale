# Clone Royale in Rust: what is ported and how it was checked

This repository is a port of the TypeScript and three.js game
<https://github.com/Vraxo/cloneroyale> (commit `fb98899`) to Rust and Bevy 0.16.

The aim is that the two can be read side by side: one Rust file per TypeScript
file, the same names in snake_case, the same steps in the same order. Where the
Rust differs, the reason is in a comment at that place and in the lists below.

## State at a glance

| Part | TypeScript | Rust | How it was checked |
| --- | --- | --- | --- |
| Game rules | `src/game`, `src/cards`, `formatClock.ts` | `src/game`, `src/cards`, `src/format_clock.rs` | Against the original, tick by tick (below) |
| Sound and music logic | `src/audio` | `src/audio` | Against traces of the original |
| Battle front end without drawing | `src/battle` (loop, HUD state, input, overlay, picking), `src/app/battleController.ts` | `src/battle`, `src/app/battle_controller.rs` | Against traces of the original |
| The 3D scene as data | `src/battle/render3d` | `src/battle/render3d` | Against the scene the original builds in three.js |
| Menu, navigation, replay library, developer mode | `src/app/{gameMenu,gameNavigation,developerMode}.ts`, `src/replays/{replayStorage,replayLibrary,replayLibraryView}.ts`, the "Main menu" button of `src/multiplayer/matchLifecycle.ts` | same paths in snake_case | Read against the original; unit tests only for `hold_control` and date formatting |
| Drawing, the page, sound output, the program itself | three.js, `index.html`, 17 style sheets, the browser | `src/host`, `src/game_main.rs`, `src/main.rs` | Pictures looked at by eye; style values taken from the original's cascade by a tool; unit tests for the sizes at which the style sheets change. **No comparison with a picture of the original** |
| Not ported | `src/decks`, `src/profile`, `src/accounts`, `src/pwa`, `src/battle/battleEmotes.ts`, `src/battle/battleOnline.ts` (a placeholder exists), the rest of `src/multiplayer`, `src/replays/{replayLibraryApi,replaySharing}.ts`, `server`, `simulationMain.ts`, `threeArenaPrototype.ts` | | |

The window has never been opened: the machine this was written on has no
display and no sound device. The program was run there only in its picture
mode (`--screenshot`), which drives the same code as the window with scripted
input. Winit, the real pointer, the wheel, keys other than Escape, and audible
sound are compiled and not exercised. Nothing was built for Windows or macOS.

## What was checked against the original

The checks run the original's own compiled code in Node and compare its
results with the Rust's. `tools/golden/README.md` says how to regenerate the
recorded data; `cargo test --no-default-features` runs the comparisons.

- `tests/golden.rs`: 31 matches (about 176,000 ticks) with bots and scripted
  players give the same state digest on every tick. 15 replays with seeks,
  6 recorded replay files and 67 replay-validation verdicts agree.
- `tests/unit_test_calls.rs`: the 253 distinct calls that the original's own
  19 unit-test files make into the game rules return the same values.
- `tests/boundary.rs`: 1530 small cases built around the comparisons in the
  rules (`<` against `<=` and the like), 21,408 operations, a digest after each.
- `tests/frontend.rs`: the sound table (71 events) and the event-to-sound
  mapping; step-by-step traces of the sound effects, the battle music and the
  menu audio; feed texts, projectile styles, animation state, the simulation
  clock and frame loop; two controller sessions of about 500 steps; 40 HUD
  cases; 270 picking samples against three.js.
- `tests/scene.rs`: camera, fog, lights, 15 materials, generated geometry, the
  6 tower models and the unit poses over a 480-tick battle, against the
  objects three.js holds in the original.
- `tests/reference.rs`: the constants, every card definition, a new game's
  state, the random sequence, the number helpers, formation offsets, arena
  helpers, the feed's length and the step-back history, each equal to the
  original's.

Measured limits of these checks:

- The inputs reach 1397 of the 1413 lines of the original's game rules. Lines
  never reached: `bot.js:79,108`, `collision.js:34,40,87,90`, `combat.js:24`,
  `deployment.js:13,17,29,99,100`, `movement.js:129`, `replay.js:67`,
  `towerCombat.js:12`, `unitMovementEvents.js:16`.
- A mutation run that flipped comparison operators in `src/game` was stopped
  after 19 of 159 places. 13 of the 19 changes were caught; the boundary suite
  was written afterwards for the kind that was not, and the run was not
  repeated.
- `transform.facing` is left out of the digests and compared at checkpoints
  with a tolerance of 1e-12: it comes from `atan2`, whose last bit differs
  between V8 and Rust's libm.
- The modules in the fifth row of the table have no trace comparison.

## Known differences from the original

Behaviour:

- Replay dates are printed in UTC in the `en-US` form; a browser prints local
  time in the user's locale.
- `--seed` only has an effect in picture mode. In the window the seed comes
  from the clock, as in the original.
- Music: Bevy's decoder reads Ogg Vorbis only and cannot seek, so `battle.opus`
  and `home-menu-loop.m4a` are stored re-encoded, and a seek skips samples.
  Changing the playback rate changes pitch, as it does in the original.

The page:

- Fonts. The original asks for `"Segoe UI", Arial, sans-serif` and gets
  whatever the system has. This program ships DejaVu Sans (regular and bold)
  for that, so text is a little wider. "Supercell Magic" is the original's
  file. Letter spacing is not applied. Two glyphs no shipped font has are
  replaced or dropped: the fullwidth plus and the trophy emoji.
- Not drawn: inset shadows, backdrop blur, text ellipsis, CSS transitions and
  keyframe animations (the menu and the notice appear at once), hover and
  focus styles.
- The home screen's painted arena lies flat: the original tilts it in
  perspective and adds stripes, glows and blurred cliffs.
- Controls that open unported screens are left out: "DECK" and "ONLINE" on
  the home screen, "Online play" in the game menu, "Copy replay link" on the
  result panel, the "Public replays" section. The profile chip opens nothing.
- The home screen's navigation therefore has three buttons where the original
  has five. Each keeps the width its column has in the original's grid, and
  the three are centred as a group.
- Sizes that depend on the window (`@media` rules) are ported for every part
  of the page the port has. The home screen and the replay library are built
  again when the page crosses one of the original's limits; the parts of the
  battle page (replay controls, result panel, game menu) carry their rules
  with them (`Media`, see the names below). The limits are tested in
  `src/host/page.rs`.
- On pages narrower than about 490 px the top bar's buttons cover the right
  part of the clock. The original's rules give that geometry too: the clock
  is 100 px wide in the middle of the page, and the three controls, about
  180 px, stand at the right edge above it. With this program's wider font
  they reach a few pixels further. Not confirmed with a picture of the
  original.
- `assets/cards/valkyrie.png` is the original's `public/cards/valkyre.png`
  under the name the code asks for (`/cards/valkyrie.png`). The starter deck
  does not hold the card, so neither program draws it in a hand.
- The replay speed `<select>` is a button that goes through its four speeds.
- Range inputs are drawn one way; each browser draws its own.

The 3D scene:

- Projectiles and hit effects are drawn in a simplified way
  (`battleProjectileRenderer.ts`, `battleEffects.ts` and
  `battleImpactEffects.ts` are not ported).
- Light and shadow come from Bevy's renderer with the original's parameters.
  Tone mapping, shadow filtering and the hemisphere light (here a two-colour
  environment map) are close relatives, not the same code.
- The river shows no water, and that is the original's geometry: its water
  plane lies at height 5.4 inside the field's box, whose top is at 8, under
  grass tiles at 8.45 that cover the river rows as well. A ray from the
  original's camera through the river strip meets the grass tiles or the top
  of that box before the water. Not having a picture of the original, this
  was not confirmed by eye.

## Unfinished

The page's known faults against the original's style sheets are fixed: the
replay controls, the result panel and the game menu now follow the original's
`@media` rules (`tools/golden/page-styles.mjs` gave the values), and each was
looked at in a picture at a size on each side of its limits. What is left:

- No part of the page has been compared with a picture of the original. The
  values come from the original's style sheets; how a browser lays them out
  was reasoned, not seen.
- The style-sheet tool knows nothing of a browser's own defaults (`<strong>`
  is bold, a range input's size). Where they matter the port follows them by
  hand.
- One state of the overlay shown while a battle starts was seen (12 %), and
  only because picture mode can hold it there (`--hold-preparation`); the
  program itself is through with the overlay within the frame of the click.
- The game menu's panel has no rule of its own for the replay library, where
  the original hides it (`visibility: hidden`). It cannot be seen there: the
  menu is closed when the library opens (`open_replay_library`, as
  `replayLibrary.ts` does), and nothing under the library can be pressed.
- Picture mode ended once in a segmentation fault after its picture was
  written (see `tools/sandbox/README.md`). Not reproduced, cause not found.

Sizes at which each part was seen in a picture and read against the style
sheets: battle at 1280x720, 540x960, 400x800, 380x700 and 600x400; result
panel at 1280x720 and 540x960; replay controls at 1280x720 and 400x800; game
menu at 1280x720 (both modes, also scrolled to its end), 540x960, 380x700 and
600x400; home at 1280x720, 1280x650, 540x960 and 400x800; replay library at
1280x720 (one row and empty), 540x960 and 400x800; the overlay of a starting
battle at 1280x720 and 400x800. The pictures of the home screen and the
library at 540x960 and 400x800 are older than the last changes to the page,
which do not touch those two screens.

## Names that exist only in Rust

- Modules: `game::math` (JavaScript's number rules), `platform` (clock,
  storage, random numbers, the page's `dataset`: what the browser provides),
  `host` (Bevy: drawing, page, sound output), `render3d::scene_graph`
  (three.js objects as data).
- Types for what TypeScript writes as string unions or inline objects:
  `Winner`, `UnitKind`, `TowerKind`, `TowerLane`, `TargetKind`,
  `MatchEndReason`, `EffectStyle`, `CardCategory`, `ReplayMode`, `ClockMode`,
  `SideRecord`, `LaneRecord`, `MatchRules`, `OpeningHand`, `HandCard`,
  `NextCard`, `SideLabel`, `RenderRequest`, `UnitPosition`, `PartTransform`,
  `BodyDataset`, `GameScreen`.
- Types for what TypeScript keeps in closures or in the page: `BattleLoop`,
  `HoldControl`, `BattleInput`, `GameNavigation`, `HomeButton`,
  `DeveloperMode`, `ReplayLibrary`, `ReplayRow`, `Game`, `GameOptions`,
  `ScriptAction`, `PagePointer`.
- The page (`src/host/page.rs`), which the original writes as HTML and CSS:
  - `Control` names an element that can be pressed, after its id in the
    original; `Control::from_element_id` finds one by that id.
  - `ShownWhen` is an element's `hidden` attribute or `display: none`;
    `Readout` a text the program writes; `HudPart`, `TopbarPart` and
    `MenuPart` elements whose box depends on the game's state.
  - `@media` rules. `PageWidth` (wide, up to 760 px, up to 420 px) with
    `HomeSizes` and `ReplaysSizes` hold the sizes of the home screen and the
    replay library, which `sync_sized_screens` builds again when the page
    crosses a limit. `TopbarWidth` (wide, narrow in landscape, narrow in
    portrait) does the same for the top bar in `sync_topbar`. `Media` is a
    rule written beside the element it belongs to: a function from the
    page's size to the values in `MediaStyle`, which `sync_media` applies.
    `narrow_portrait` is `(max-width: 640px) and (orientation: portrait)`.
  - `z-index`. The layers are the original's numbers, as `GlobalZIndex`:
    result panel 5, top bar 10, the veil under the open game menu 11, the
    game menu 12, home screen 20, replay controls 24, replay library 28, the
    overlay of a starting battle 2000. `GameMenuLayer` marks the game menu,
    which `sync_game_menu` lifts to 24 on the home screen
    (`body[data-screen="home"] .control-panel`): "Main menu" leaves the menu
    open, and it then lies over the home screen without its veil, as in the
    original.
  - `GradientFill` and `Gradient` draw `linear-gradient(...)`, `CardCharge`
    the shade over a card that is not paid for; Bevy's page has neither.
- Picture mode (`src/game_main.rs`, `src/main.rs`): `ScriptAction::Ticks`,
  `Tap`, `Press`, `Key`, `Wait`, `Scroll`, `HoldPreparation`, one per
  command-line step.
- Functions: `parse_battle_replay`, `with_environment`, `unlock_audio`,
  `voice_ended`, `loaded_metadata`, `notice_timeout`, `set_hand_card_rect`,
  `accumulate`, `take_step`, `HoldControl::tick`,
  `GameNavigation::animation_frame`, `to_locale_string`,
  `render_audio_settings`, `volume_input`.
- Conventions: an optional parameter is an `Option`; a bundle of callbacks is a
  struct of `&mut` references; each event listener is a method named after
  the element and the event (`pause_click`, `replay_timeline_input`); an
  element's text or `hidden` flag is a public field.
- Storage keys are unchanged: `cloneroyale.settings`, `cloneroyale.replays`,
  `cloneroyale.replay-share-tokens`.

## Building and running

```
cargo test --no-default-features     # rules and front-end logic, no Bevy
cargo run                            # the game
cargo run -- --help
```

The program looks for `assets/` beside the executable, or under
`BEVY_ASSET_ROOT`. On Linux it needs ALSA (`libasound2-dev`) to build.

Picture mode writes one picture of the page without opening a window. Steps
are performed in the order given:

```
clone-royale --screenshot battle.png --size 540x960 --ticks 300
clone-royale --screenshot menu.png --dev --ticks 90 --press game-menu-toggle --scroll 640,360,400
clone-royale --screenshot replay.png --ticks 1400 --press watch-replay
clone-royale --screenshot home.png --home
clone-royale --screenshot starting.png --home --hold-preparation --press menu-play
```

`--press` takes a control's element id in the original and presses the middle
of that control, wherever the layout put it. If the control is not on the page
or something covers it, the program stops with exit code 3 and writes no
picture. `--tap X,Y` presses a point. `--hold-preparation` keeps a battle that
is started afterwards in its first state, so that the overlay shown meanwhile
can be pictured.

A picture of the replay library shows when it was made: a finished replay is
stamped with the system's time, as in the original, also in picture mode.

The program leaves picture mode through `std::process::exit`: under a software
renderer Bevy's ordinary shutdown does not end cleanly.

## How this was built

`tools/sandbox/README.md` describes the build set-up of the machine this was
written on, which had no Rust toolchain and no access to crates.io. Read it
before trusting a binary from there: the compiler came from an unofficial
mirror, and 86 of the 295 crates compiled for Linux came from Git
repositories without a checksum. `Cargo.lock` is the ordinary one; a normal
`cargo build` on a connected machine uses the published crates.
