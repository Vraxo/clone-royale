# Building without crates.io

Nothing here is needed on a normal machine: `cargo build` and `cargo test` work
as usual there.

These scripts exist because the port was developed in a sandbox that can reach
GitHub, npm and PyPI but not crates.io, rustup, a GPU or a sound card. They
rebuild that environment from nothing in about ten minutes, so that the checks
in `MIGRATION.md` can be repeated there. The first build of the Bevy binary
takes about as long again.

```sh
tools/sandbox/bootstrap.sh          # compiler, crate sources, run-time libraries
. tools/sandbox/env.sh
cargov test --no-default-features   # the game core and the battle screen's logic
cargob build -j 2                   # the Bevy binary
LD_LIBRARY_PATH=$TC/syslib cargob test -j 2   # every test, the Bevy parts included
env $CR_RUN_ENV "$TC/target-build/debug/clone-royale" --screenshot /tmp/battle.png --ticks 600
```

The test programs built with Bevy load `libasound` when they start. Here that
library is not installed but unpacked under `$TC/syslib`, hence the
`LD_LIBRARY_PATH`; without it they end with exit code 127.

With `-j 2` two of these programs can be linked at the same moment, and 4 GB
of memory is not always enough for that: the build then stops with `ld
terminated with signal 9`. No test has failed when that happens. Run the
command again, or with `-j 1`.

## Taking pictures

There is no display here, so the page is looked at in pictures the program
draws with a software renderer (one to two minutes each):

```sh
tools/sandbox/shot.sh battle --ticks 600                 # -> /tmp/shots/battle.png and battle.log
tools/sandbox/shot.sh menu --dev --ticks 90 --press game-menu-toggle
tools/sandbox/shot.sh home540 --size 540x960 --home
tools/sandbox/shot.sh starting --home --hold-preparation --press menu-play
tools/sandbox/crop.py /tmp/shots/menu.png /tmp/shots/menu-top.png 400,0,480,120 4
tools/sandbox/crop.py /tmp/shots/home540.png --pixel 270,900
```

One run so far ended with a segmentation fault after its picture was written
(a battle at 600x400, one of eighteen pictures taken in a row; `shot.sh`
printed `exit 139` and `picture written`, and the picture was whole). The
cause was not found. A likely one is the exit handlers of the software
renderer running while its threads still work: the program leaves picture mode
through `std::process::exit`. Leaving through `_exit` instead was tried: 30
runs in a row ended cleanly, which proves nothing for a fault that rare, and
it needs `unsafe` and a direct dependency on `libc`, so it was not kept.

`shot.sh NAME` passes everything after the name to the program
(`clone-royale --help` lists the steps), prints how the program ended and
whether the picture was written, and repeats what the program complained
about. `SHOTS` names another directory. `crop.py` cuts out a rectangle and
enlarges it without smoothing, or prints the colour of single pixels; it needs
Pillow (`python3 -m pip install --user --break-system-packages pillow`).

## Where things come from

| What | Source | Verified how |
| --- | --- | --- |
| `rustc`/`cargo` 1.88.0 | `Crosvm-Android/prebuilts-rust` (a mirror of the Android prebuilts) | not verified; it only has to compile |
| crate sources | `vendor.py`, see below | see `provenance.json` |
| `libasound` (link only) | the `pygame` wheel on PyPI | not verified; never shipped |
| SwiftShader (software Vulkan) | `@sparticuz/chromium` on npm | not verified; only used to take pictures |

`vendor.py` fills a cargo directory source with every package in `Cargo.lock`
and records where each one came from in `provenance.json`:

- `crate-sha256`: a `.crate` file found in some public repository whose SHA-256
  equals the checksum in `Cargo.lock`. Bit-identical to what crates.io serves.
- `vendor-files`: a `cargo vendor` directory found in some public repository.
  Its `.cargo-checksum.json` names the `Cargo.lock` checksum and every file it
  lists was hashed and matches. Weaker than the first kind: the list itself is
  taken on trust.
- `git`: the upstream repository at the release tag named in `git-sources.json`
  (at a commit found by searching history where there is no tag), with the
  manifest rebuilt from the crates.io index. **Not verified against the
  checksum.** Bevy's own crates and wgpu are in this group.
- `stub`: an empty crate that carries the real dependency list. Cargo must be
  able to read a manifest for every package in the lock file, including the
  ones only built on Windows, macOS, Android or the web. None of the packages
  compiled for Linux is a stub; `vendor.py` fails loudly if one would be.

`Cargo.lock` itself was resolved against the real crates.io index (over its git
mirror) and is used with `--locked` throughout.

`provenance.json` describes the last bootstrap. A `vendor-files` entry names
the repository, the commit and the directory the files were found at; when
such a repository has moved on, the next bootstrap finds the same directory
at the newer commit, hashes the files again and records that commit. The file
then shows as changed although no crate did.
