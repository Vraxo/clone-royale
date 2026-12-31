# CloneRoyale Rust port: status

Reference: the TypeScript/three.js game at github.com/vraxo/cloneroyale.

## Naming

- Crate: `cloneroyale`. Window title: "Clone Royale — Player vs AI".
- Cards and unit types use the TypeScript names (`Giant`, `Archers`, `MiniPekka`,
  `BabyDragon`, `SkeletonArmy`, `Cannon`, `Fireball`, `Arrows`, `Knight`, `Zap`,
  `Valkyrie`). Display names match `src/cards/*` (for example "Mini P.E.K.K.A").

## Status

**Not compiled in the authoring environment.** The sandbox has no Rust toolchain, crates.io is unreachable, and
the WASI rustc build hangs in its threading layer. A Windows build reported 18 errors, all in the
old front end; those were ported in the follow-up commit. Treat every Rust file as unverified
until `cargo build` and `cargo test` pass on a machine with network access.

| Area | TypeScript source | Rust module | State |
| --- | --- | --- | --- |
| Constants and match rules | `game/matchRules.ts`, `state.ts` | `game/constants.rs`, `game/simulation.rs` | Written, checked against TS |
| Cards and units | `cards/*` | `game/cards.rs` | Written, checked against TS |
| Types | `game/types/*` | `game/types.rs` | Written; flat layout, not the TS nested shape |
| State | `game/state.ts` | `game/state.rs` | Written |
| Deployment | `game/deployment.ts`, `unitDeployment.ts` | `game/deployment.rs` | Written, checked against TS |
| Spells | `game/spells.ts` | `game/deployment.rs` (`resolve_zap`) | Written, checked against TS |
| Placement | `game/placement.ts` | `game/placement.rs` | Written, not checked against TS |
| Bot | `game/bot.ts` | `game/bot.rs` | Written, not checked against TS |
| Combat, movement, collision, projectiles, health, targeting | `game/*.ts` | `game/*.rs` | Written, partly checked |
| Tower fire | `game/towerCombat.ts` | `game/tower_combat.rs` | Checked against TS |
| Replay record and playback | `game/replay*.ts` | `game/replay.rs` | Written, not checked against TS |
| History (step back) | `game/history.ts` | `game/history.rs` | Written |
| Battle session | `app/battleController.ts`, `battle/battleActions.ts` | `session/battle.rs` | Written |
| HUD text | `battle/battleHud.ts`, `battleEventFeed.ts` | `session/hud.rs` | Written |
| Deck screen rules | `decks/deckScreen.ts` | `session/deck.rs` | Written |
| Hold-to-repeat | `battle/holdControl.ts` | `session/hold.rs` | Written |
| Bevy front end (local battle) | `battle/*` | `battle/*` | Ported onto `session::BattleSession`: HUD, stats, step back/forward with hold-to-repeat, watch/exit replay, play-again, result panel, event feed |
| Bevy 3D renderer | `battle/render3d/*`, `render/*` | not started | The Rust front end draws 2D shapes only |

## Not started

Remaining work, grouped as milestones. Each is independent unless noted.

1. Replay timeline scrubbing (`replay-timeline`) and replay library (`replays/*`)
2. Deck screen and card info popup (`decks/*`), navigation and home screen (`app/*`)
3. Emotes (`battle/battleEmotes.ts`)
4. Audio: music (`audio/battleMusic.ts`, `menuAudio.ts`) and volume settings. Sound effects are done (`src/audio`, cues generated from `soundEffects.ts`). `battle.opus` needs converting to a format Bevy decodes
5. 3D rendering parity (`battle/render3d/*`, `render/*`)
6. PWA install and offline (`pwa/*`)
7. Online play: client (`multiplayer/*`), server (`server/*`), accounts, replay archive
8. Scripts and tests (`scripts/*`, `tests/unit/battle/*`) ported to Rust

Items below are the detail for each gap.

- Audio (`src/audio/*`) and music/SFX playback
- Emotes UI
- Multiplayer client and `server/*` (matchmaking, accounts, online battles)
- PWA and offline install (`src/pwa/*`)
- Replay browser UI and archive
- Settings and navigation screens (`src/app/*`)
- TS unit tests (`tests/unit/battle/*`) ported to Rust tests
- Bevy rendering parity with `render3d/*`
