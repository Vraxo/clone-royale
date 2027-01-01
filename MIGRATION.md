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
| Drawing, the page, sound output, the program itself | three.js, `index.html`, 17 style sheets, the browser | `src/host`, `src/game_main.rs`, `src/main.rs` | Pictures looked at by eye; style values taken from the original's cascade by a tool. **No comparison with a picture of the original** |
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
- Sizes that depend on the window (`@media` rules) are ported for the home
  screen, the replay library, the top bar and the battle HUD. For the replay
  controls, the result panel and the game menu they are not: see "Unfinished"
  below.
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

Known faults of the page, none of them fixed yet. The values are the ones the
original's style sheets give (`tools/golden/page-styles.mjs`).

- Replay controls. "BATTLE REPLAY" and "SPEED" are drawn in the sans font at
  16 px in `#f5e5bf`. The original has Supercell Magic 10 px in `#f5d77e` for
  the first and sans 9 px, weight 900, in `#9ebbd0` for the second, 6 px from
  the speed button. On pages up to 480 px wide the original moves the panel
  6 px from the edges with 9 px of padding, makes its buttons smaller (9 px
  text, at least 30 px high, padding 4 px 7 px) and puts the bottom row's
  items 7 px apart; the port does not.
- Result panel. On pages up to 640 px wide that are higher than wide the
  original uses 18 px around the panel, corners of 16 px, padding 22 px 19 px,
  a width of at most 320 px and a "Play again" button at least 46 px high.
  The port keeps the wide values (24, 13, 23, 300, 40).
- Game menu. The port keeps the wide values at every size. The original, up
  to 640 px: width `min(430px, 100vw - 24px)` in player mode, height at most
  `100dvh - 28px`, sliders 22 px high in portrait, the feed's lines 5 px
  apart and its section without a minimum height, a 1 px line to the right of
  each statistics section and a 1 px line under the second. Up to 820 px:
  footer padding 11 px 14 px. Up to 420 px: feed text 11 px. Up to 390 px:
  sections padded 10 px, sound controls 11 px apart.

Written and compiled, and never seen in a picture:

- The top bar on pages up to 640 px wide. The original has one set of rules
  for such a page in portrait and another in landscape; the port now has both.
- The battle screen at phone size since the page was reworked, the game menu
  scrolled to its end, the home screen on a low page (1280x650), the replay
  library at 1280x720 and its empty state.
- The overlay shown while a battle starts (`#battle-preparation`): picture
  mode has no step that stops there.

Checks not made: Clippy ran on the library without the `app` feature, never
on `src/host` and `src/game_main.rs`.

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
```

`--press` takes a control's element id in the original and presses the middle
of that control, wherever the layout put it. If the control is not on the page
or something covers it, the program stops with exit code 3 and writes no
picture. `--tap X,Y` presses a point. The program leaves picture mode through
`std::process::exit`: under a software renderer Bevy's ordinary shutdown does
not end cleanly.

## How this was built

`tools/sandbox/README.md` describes the build set-up of the machine this was
written on, which had no Rust toolchain and no access to crates.io. Read it
before trusting a binary from there: the compiler came from an unofficial
mirror, and 86 of the 295 crates compiled for Linux came from Git
repositories without a checksum. `Cargo.lock` is the ordinary one; a normal
`cargo build` on a connected machine uses the published crates.
