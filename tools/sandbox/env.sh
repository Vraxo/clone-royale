# Source this file to get the sandbox toolchain on PATH (see README.md here).
export TC="${TC:-/home/user/toolchain}"
export PATH="$TC/prebuilts-rust/linux-x86/1.88.0/bin:$TC/bin:$PATH"
export CARGO_HOME="$TC/cargo-home"
export CARGO_NET_OFFLINE=true
# cargo with the vendored sources (tests, clippy, check of the library).
cargov() { local sub="$1"; shift; cargo "$sub" --config "$TC/vendor-config.toml" --locked "$@"; }
# cargo for the Bevy binary: dependencies unoptimised and linked with gold so a
# two-core sandbox finishes in minutes.
cargob() { local sub="$1"; shift; cargo "$sub" --config "$TC/vendor-config.toml" --config "$TC/build-config.toml" --locked --target-dir "$TC/target-build" "$@"; }
# Environment for running the binary without a GPU or a sound card.
export CR_RUN_ENV="LD_LIBRARY_PATH=$TC/swiftshader:$TC/syslib VK_ICD_FILENAMES=$TC/swiftshader/vk_swiftshader_icd.json"
