#!/usr/bin/env bash
# Rebuilds, from nothing, the toolchain this port was compiled with inside the
# Arena sandbox (no crates.io, no rustup, no GPU).  See README.md.
set -euo pipefail
export TC="${TC:-/home/user/toolchain}"
HERE="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$TC/pools" "$TC/bin" "$TC/syslib" "$TC/swiftshader"

step() { printf '\n== %s\n' "$*"; }

if [ ! -x "$TC/prebuilts-rust/linux-x86/1.88.0/bin/rustc" ]; then
  step "compiler: rustc 1.88.0 from the Android prebuilts mirror"
  cd "$TC"
  git clone -q --filter=blob:none --no-checkout --depth 1 --branch android16-qpr2-release \
    https://github.com/Crosvm-Android/prebuilts-rust.git
  cd prebuilts-rust
  git sparse-checkout init --no-cone
  printf '%s\n' /.gitattributes \
    /linux-x86/1.88.0/bin/ '/linux-x86/1.88.0/lib/*.so*' /linux-x86/1.88.0/lib/rustlib/components \
    /linux-x86/1.88.0/lib/rustlib/etc/ /linux-x86/1.88.0/lib/rustlib/x86_64-unknown-linux-gnu/ \
    /linux-x86/1.88.0/lib64/ /linux-x86/1.88.0/libexec/ > .git/info/sparse-checkout
  git config core.sparseCheckout true
  git checkout -q android16-qpr2-release
fi

if [ ! -d "$TC/index/.git" ]; then
  step "crates.io index (git mirror)"
  git clone -q --depth 1 https://github.com/rust-lang/crates.io-index.git "$TC/index"
fi

step "pools of published crates"
python3 - "$HERE/vendor.py" <<'PY'
import re, subprocess, sys, os
src = open(sys.argv[1]).read()
repos = re.findall(r'^    "([^"]+/[^"]+)",$', src, re.M)
pools = os.environ["TC"] + "/pools"
for r in repos:
    out = f"{pools}/{r.replace('/', '__')}.tar.gz"
    if os.path.exists(out):
        continue
    p = subprocess.run(["curl", "-sS", "-L", "--fail", "--retry", "3", "--max-time", "900", "-o", out + ".part",
                        f"https://codeload.github.com/{r}/tar.gz/HEAD"])
    if p.returncode == 0:
        os.replace(out + ".part", out)
        print("  ", r, os.path.getsize(out) // (1 << 20), "MB", flush=True)
    else:
        print("  ", r, "UNAVAILABLE", flush=True)
PY

# Too large to download whole: fetch only the directory that holds crates.
sparse_pool() { # repo path
  local out="$TC/pools/$(echo "$1" | sed 's#/#__#').tar.gz" tmp
  [ -e "$out" ] && return 0
  tmp="$(mktemp -d)"
  git clone -q --filter=blob:none --no-checkout --depth 1 "https://github.com/$1.git" "$tmp/repo"
  (cd "$tmp/repo" && git sparse-checkout init --no-cone && echo "/$2/" > .git/info/sparse-checkout \
    && git config core.sparseCheckout true && git checkout -q HEAD \
    && sha="$(git rev-parse --short=12 HEAD)" && mkdir "../pool-$sha" && mv "${2%%/*}" "../pool-$sha/" \
    && tar czf "$out" -C .. "pool-$sha")
  rm -rf "$tmp"
  echo "   $1 (sparse: $2)"
}
sparse_pool ajouatom/openpilot openpilot/selfdrive/ui/onroad_native/vendor

step "linker glue: pkg-config stand-in, libasound, SwiftShader"
cat > "$TC/bin/pkg-config" <<PC
#!/bin/sh
# Stand-in: the sandbox has no pkg-config.  Only alsa is ever asked for.
case "\$*" in
  *--version*) echo 0.29.2; exit 0 ;;
esac
for a in "\$@"; do case "\$a" in alsa) found=1 ;; esac; done
[ -n "\$found" ] || exit 1
case "\$*" in
  *--modversion*) echo 1.2.9 ;;
  *--libs*|*--cflags*) echo "-L$TC/syslib -lasound" ;;
esac
exit 0
PC
chmod +x "$TC/bin/pkg-config"
if [ ! -e "$TC/syslib/libasound.so" ]; then
  tmp="$(mktemp -d)"
  (cd "$tmp" && pip download -q pygame==2.6.1 --no-deps --only-binary=:all: \
      --platform manylinux2014_x86_64 --python-version 311 --implementation cp -d . \
    && unzip -q -o pygame-*.whl 'pygame.libs/libasound*' && cp pygame.libs/libasound* "$TC/syslib/")
  (cd "$TC/syslib" && ln -sf libasound-*.so.2.0.0 libasound.so && ln -sf libasound-*.so.2.0.0 libasound.so.2)
  rm -rf "$tmp"
fi
if [ ! -e "$TC/swiftshader/libvk_swiftshader.so" ]; then
  tmp="$(mktemp -d)"
  (cd "$tmp" && npm pack --silent @sparticuz/chromium@158.0.1 >/dev/null && tar xzf sparticuz-chromium-*.tgz \
    && pip install -q --break-system-packages brotli \
    && python3 -c "import brotli,sys;open('s.tar','wb').write(brotli.decompress(open('package/bin/swiftshader.tar.br','rb').read()))" \
    && tar xf s.tar -C "$TC/swiftshader")
  python3 - <<PY
import json
p = "$TC/swiftshader/vk_swiftshader_icd.json"
d = json.load(open(p)); d["ICD"]["library_path"] = "$TC/swiftshader/libvk_swiftshader.so"; json.dump(d, open(p, "w"))
PY
  rm -rf "$tmp"
fi

cat > "$TC/build-config.toml" <<'CFG'
[profile.dev]
debug = 0
opt-level = 1

[profile.dev.package."*"]
opt-level = 0

[profile.dev.build-override]
opt-level = 0

[target.x86_64-unknown-linux-gnu]
rustflags = ["-C", "link-arg=-fuse-ld=gold"]
CFG

step "vendored sources"
. "$HERE/env.sh"
python3 "$HERE/vendor.py"
