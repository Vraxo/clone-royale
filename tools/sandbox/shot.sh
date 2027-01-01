#!/usr/bin/env bash
# Draws one picture of the page with the debug binary and reports how the program ended.
#
#   tools/sandbox/shot.sh NAME [--size WxH] [--home] [--dev] [--ticks N] [--press ID] ...
#
# The picture goes to ${SHOTS:-/tmp/shots}/NAME.png. The options after NAME are the program's
# own (see `clone-royale --help`). Build first: `. tools/sandbox/env.sh; cargob build -j 2`.
set -u
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
# shellcheck source=tools/sandbox/env.sh
. "$here/env.sh"

name="${1:?usage: shot.sh NAME [options of clone-royale]}"
shift
out="${SHOTS:-/tmp/shots}"
mkdir -p "$out"
rm -f "$out/$name.png"

start=$(date +%s)
# shellcheck disable=SC2086  # CR_RUN_ENV is a list of NAME=value words.
timeout "${SHOT_TIMEOUT:-600}" env $CR_RUN_ENV BEVY_ASSET_ROOT="$root" \
    "$TC/target-build/debug/clone-royale" --screenshot "$out/$name.png" "$@" \
    > "$out/$name.log" 2>&1
code=$?
seconds=$(( $(date +%s) - start ))
if [ -s "$out/$name.png" ]; then picture="written"; else picture="MISSING"; fi
echo "shot $name: exit $code, ${seconds}s, picture $picture"
# Anything the program said beyond the sound device it cannot find here and the
# software renderer it is warned about; a step of the script that could not be
# done (`--press`) is among it.
grep -vE 'ALSA|alsa|snd_|No audio device|audio output|only supports software rendering|^$' "$out/$name.log" \
    | grep -E 'ERROR|WARN|panicked|error|^clone-royale:' | head -5
exit $code
