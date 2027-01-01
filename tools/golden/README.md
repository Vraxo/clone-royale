# Comparing the port with the original

These scripts run the original game's compiled code in Node and write down
what it does. The Rust tests read those files and must produce the same.

## The original, compiled twice

```
git clone https://github.com/Vraxo/cloneroyale.git ref
cd ref && git checkout fb98899
npm install --no-audit --no-fund --ignore-scripts
npx tsc -p tsconfig.tests.json            # -> ref/dist-tests  (game rules and their tests)
```

The front end is not part of that build. A second configuration compiles all
of `src` to CommonJS. Save it as `ref/tsconfig.all.json`:

```json
{
  "extends": "./tsconfig.json",
  "compilerOptions": {
    "module": "CommonJS", "moduleResolution": "Node",
    "noEmit": false, "noEmitOnError": false,
    "rootDir": ".", "outDir": "./dist-all", "skipLibCheck": true
  },
  "include": ["src/**/*.ts"]
}
```

```
npx tsc -p tsconfig.all.json              # -> ref/dist-all/src/...
```

The compiler reports 12 type errors (browser-only imports) and still writes
every file. `rootDir` must be `"."`: the scripts look for `dist-all/src/...`.

## The scripts

| Script | Reads | Writes | Read by |
| --- | --- | --- | --- |
| `generate.mjs <ref>/dist-tests` | game rules | `tests/golden/{scenarios,replays,replay-validation,reference,boundary}.json` | `tests/golden.rs`, `tests/reference.rs`, `tests/boundary.rs` |
| `generate.mjs <ref>/dist-tests --only-boundary` | game rules | `tests/golden/boundary.json` only | `tests/boundary.rs` |
| `trace-unit-tests.mjs <ref>/dist-tests` | the original's own unit tests, run with `trace-hook.cjs` recording every call into the rules | `tests/golden/unit-test-calls.json` | `tests/unit_test_calls.rs` |
| `frontend.mjs <ref>/dist-all` | sound, music, HUD, loop, controller, picking | `tests/golden/frontend.json` | `tests/frontend.rs` |
| `scene.mjs <ref>/dist-all` | the three.js scene, built with a renderer that draws nothing | `tests/golden/scene.json`, `assets/arena/environment.json`, `assets/arena/unit-models.json` | `tests/scene.rs`, and the program itself: the two asset files are the arena and the unit models it draws |
| `page-styles.mjs <ref> ...` | `index.html` and the style sheets | text on the terminal | a person porting the page |

Running a generator again on the same commit of the original gives the same
bytes, so `git diff` after a run shows exactly what changed in the original.

## `page-styles.mjs`

The original's look comes from 17 style sheets that override one another, with
`@media` rules and rules that depend on the page's state. This script lets a
CSS engine decide which declaration wins, for a window width and a page state,
and prints the winners, so that the port takes its numbers from the cascade
and not from the first rule someone happened to read.

```
npm install --prefix /tmp/page-styles happy-dom@15
export NODE_PATH=/tmp/page-styles/node_modules
node tools/golden/page-styles.mjs ref --tree '#game-controls' --set controlsOpen=true
node tools/golden/page-styles.mjs ref --width 540 --height 960 .topbar '#match-status'
node tools/golden/page-styles.mjs ref --screen home --tree '.cr-home-nav'
```

`--tree` prints one line per element with the values that were set for it:
`font` as family, size and weight, `gap`, and the four sides of padding,
margin and border folded into one entry each. To see what an `@media` rule
changes, print the same tree at the widths on either side of its limit and
compare the two files.

Some elements exist only after the page's scripts have run, such as the rows
of the replay library. `--html` puts markup into the page first:

```
node tools/golden/page-styles.mjs ref --screen replays --show replays-page --width 400 \
  --html '#local-replay-list=<article class="replay-row"><div class="replay-row-details"><strong>T</strong><span>D</span></div><div class="replay-row-actions"><button type="button" class="secondary-button">W</button></div></article>' \
  --tree '#local-replay-list'
```

The markup has to be the one the script builds (`replayLibraryView.ts` for
this example): the tool checks nothing about it.

It answers which value applies. It does not lay out or draw anything: sizes
that follow from content, fonts and line breaking are not in its output, and
pseudo-elements (`::before`, `::after`) are not listed.
