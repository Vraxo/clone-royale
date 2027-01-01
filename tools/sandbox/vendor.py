#!/usr/bin/env python3
"""Build a cargo "directory source" for Cargo.lock in a sandbox that cannot reach crates.io.

Every package in Cargo.lock ends up as `$TC/vendor/<name>-<version>/`, from the
first of these that works:

  crate-sha256  a `<name>-<version>.crate` file found in a public GitHub repository
                whose SHA-256 equals the checksum in Cargo.lock (bit-identical to
                what crates.io serves);
  vendor-files  a `cargo vendor` directory found in a public GitHub repository whose
                `.cargo-checksum.json` names the Cargo.lock checksum, still contains
                `.cargo_vcs_info.json`, and whose every listed file hashes correctly;
  git           the upstream repository at a release tag (see git-sources.json); the
                manifest is rebuilt from the crates.io index.  NOT checksum-verified;
  stub          an empty crate with the real dependency list.  Only acceptable for
                packages that are never compiled on this platform (cargo still has
                to be able to read a manifest for every package in the lock file).

Where each package came from is written to `provenance.json` next to this script.

usage: vendor.py [--git-only] [--report]
"""
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tomllib

TC = os.environ.get("TC", "/home/user/toolchain")
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))
VENDOR = f"{TC}/vendor"
POOLS = f"{TC}/pools"
INDEX = f"{TC}/index"
GIT = f"{TC}/git"
PROVENANCE = f"{HERE}/provenance.json"

# Repositories that happen to contain committed copies of published crates.
# Nothing is trusted because of where it is: see the verification rules above.
POOL_REPOS = [
    "Bearlyuseful/IoTwin",
    "prasadfirstapp/Prasad-s-first-app",
    "Eldarismailovee/EmulatorGB",
    "RusselUc/axum-example",
    "Fredd1ex/tachyon-dev",
    "peixuanthomas/rustclock",
    "GaoYeGithub/Rust-Help-me",
    "lawfullyillegal-droid/federal-suit-2026",
    "ClickHouse/rust_vendor",
    "CaminoPresley/carGame",
    "gosuda/Crabinary",
    "hee0430/toy-terminal",
    "LunarWingOrg/lunarwing2",
    "satyabondada45/deskstream",
    "irqlevel/nos",
    "The-last-signal-project/The-last-signal-",
    "ellisnet/CodeBrix.WebGpu.VR",
    "ajouatom/openpilot",  # fetched sparsely by bootstrap.sh
]


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def load_lock():
    text = open(f"{REPO}/Cargo.lock").read()
    out = []
    for block in text.split("[[package]]")[1:]:
        name = re.search(r'^name = "([^"]+)"', block, re.M).group(1)
        ver = re.search(r'^version = "([^"]+)"', block, re.M).group(1)
        ck = re.search(r'^checksum = "([^"]+)"', block, re.M)
        if ck:
            out.append({"name": name, "version": ver, "checksum": ck.group(1), "key": f"{name}@{ver}"})
    return out


def dest_of(pkg):
    return f"{VENDOR}/{pkg['name']}-{pkg['version']}"


def write_checksums(dest, checksum):
    files = {}
    for root, _, names in os.walk(dest):
        for fn in names:
            if fn == ".cargo-checksum.json" and root == dest:
                continue
            full = os.path.join(root, fn)
            files[os.path.relpath(full, dest)] = sha256(open(full, "rb").read())
    with open(f"{dest}/.cargo-checksum.json", "w") as f:
        json.dump({"files": files, "package": checksum}, f)


# --------------------------------------------------------------------------- pools


def pool_tarball(repo):
    return f"{POOLS}/{repo.replace('/', '__')}.tar.gz"


def scan_pool(repo, wanted, state):
    """wanted: checksum -> pkg for packages not yet verified. Returns number installed."""
    path = pool_tarball(repo)
    if not os.path.exists(path):
        print(f"  (no tarball for {repo})", flush=True)
        return 0
    by_crate_file = {f"{p['name']}-{p['version']}.crate": p for p in wanted.values()}
    installed = 0
    candidates = {}
    commit = "HEAD"
    with tarfile.open(path, "r|gz") as tf:
        for m in tf:
            if commit == "HEAD":
                top = m.name.split("/", 1)[0]
                commit = (tf.pax_headers.get("comment") or (top[5:] if top.startswith("pool-") else "HEAD"))[:12]
            if not m.isfile():
                continue
            base = m.name.rsplit("/", 1)[-1]
            if base in by_crate_file:
                pkg = by_crate_file[base]
                if pkg["checksum"] not in wanted:
                    continue
                data = tf.extractfile(m).read()
                if sha256(data) != pkg["checksum"]:
                    continue
                if unpack_crate(pkg, data):
                    del wanted[pkg["checksum"]]
                    state[pkg["key"]] = {"kind": "crate-sha256", "from": f"{repo}@{commit}:{m.name.split('/', 1)[1]}"}
                    installed += 1
            elif base == ".cargo-checksum.json":
                try:
                    ck = json.loads(tf.extractfile(m).read())
                except Exception:  # noqa: BLE001
                    continue
                files = ck.get("files") or {}
                if ck.get("package") not in wanted or ".cargo_vcs_info.json" not in files:
                    continue
                if any("PLACEHOLDER" in f.upper() for f in files):
                    continue
                candidates[m.name.rsplit("/", 1)[0]] = (wanted[ck["package"]], files)
    if not candidates:
        return installed
    staged = {d: {} for d in candidates}
    with tarfile.open(path, "r|gz") as tf:
        for m in tf:
            if not m.isfile():
                continue
            parts = m.name.split("/")
            for depth in range(len(parts) - 1, 0, -1):
                d = "/".join(parts[:depth])
                if d in candidates:
                    rel = "/".join(parts[depth:])
                    want = candidates[d][1].get(rel)
                    if want is not None:
                        data = tf.extractfile(m).read()
                        if sha256(data) == want:
                            staged[d][rel] = data
                    break
    for d, (pkg, files) in candidates.items():
        if pkg["checksum"] not in wanted:
            continue
        got = staged[d]
        rust = sum(len(v) for k, v in got.items() if k.endswith(".rs"))
        if len(got) != len(files) or rust < 1000:
            continue
        dest = dest_of(pkg)
        shutil.rmtree(dest, ignore_errors=True)
        for rel, data in got.items():
            full = os.path.join(dest, rel)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(full, "wb") as f:
                f.write(data)
        with open(f"{dest}/.cargo-checksum.json", "w") as f:
            json.dump({"files": files, "package": pkg["checksum"]}, f)
        del wanted[pkg["checksum"]]
        state[pkg["key"]] = {"kind": "vendor-files", "from": f"{repo}@{commit}:{d.split('/', 1)[1] if '/' in d else ''}"}
        installed += 1
    return installed


def unpack_crate(pkg, data):
    prefix = f"{pkg['name']}-{pkg['version']}/"
    dest = dest_of(pkg)
    shutil.rmtree(dest, ignore_errors=True)
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tf:
        members = tf.getmembers()
        for m in members:
            if not m.name.startswith(prefix) or ".." in m.name.split("/") or not (m.isfile() or m.isdir()):
                print(f"  refusing {pkg['key']}: odd member {m.name}", flush=True)
                return False
        # Every member was checked above: regular files and directories under the prefix.
        tf.extractall(VENDOR)
    write_checksums(dest, pkg["checksum"])
    return True


# --------------------------------------------------------------------------- index


def index_entry(name, ver):
    n = name.lower()
    if len(n) <= 2:
        rel = f"{len(n)}/{n}"
    elif len(n) == 3:
        rel = f"3/{n[0]}/{n}"
    else:
        rel = f"{n[:2]}/{n[2:4]}/{n}"
    with open(f"{INDEX}/{rel}") as f:
        for line in f:
            e = json.loads(line)
            if e["vers"] == ver:
                return e
    raise KeyError(f"{name}@{ver} not in index")


def toml_key(k):
    return k if re.fullmatch(r"[A-Za-z0-9_-]+", k) else json.dumps(k, ensure_ascii=False)


def toml_value(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, (int, float)):
        return repr(v)
    if isinstance(v, str):
        return json.dumps(v, ensure_ascii=False)
    if isinstance(v, list):
        return "[" + ", ".join(toml_value(x) for x in v) + "]"
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{toml_key(k)} = {toml_value(x)}" for k, x in v.items()) + " }"
    return json.dumps(str(v))


def toml_dump(doc):
    lines = []

    def table(path, t):
        scalars = [(k, v) for k, v in t.items() if not isinstance(v, dict)]
        tables = [(k, v) for k, v in t.items() if isinstance(v, dict)]
        if path and (scalars or not tables):
            lines.append("")
            lines.append("[" + ".".join(toml_key(p) for p in path) + "]")
        for k, v in scalars:
            lines.append(f"{toml_key(k)} = {toml_value(v)}")
        for k, v in tables:
            table(path + [k], v)

    table([], doc)
    return "\n".join(lines).lstrip("\n") + "\n"


def manifest_from_index(entry, base, workspace):
    """The manifest crates.io would serve, rebuilt from the index entry.

    `base` is the crate's manifest in its repository (empty for stubs); only the
    parts the index does not carry are taken from it.
    """
    base_pkg = base.get("package", {})

    def inherited(field, default=None):
        v = base_pkg.get(field, default)
        if isinstance(v, dict) and v.get("workspace"):
            v = workspace.get("workspace", {}).get("package", {}).get(field, default)
        return v

    pkg = {"name": entry["name"], "version": entry["vers"], "edition": inherited("edition", "2021" if not base else "2015")}
    if entry.get("links"):
        pkg["links"] = entry["links"]
    if isinstance(base_pkg.get("build"), (str, bool)):
        pkg["build"] = base_pkg["build"]
    for auto in ("autobins", "autoexamples", "autotests", "autobenches"):
        pkg[auto] = False
    if "metadata" in base_pkg:
        pkg["metadata"] = base_pkg["metadata"]
    doc = {"package": pkg}
    if "lib" in base:
        doc["lib"] = base["lib"]
    features = dict(entry.get("features") or {})
    features.update(entry.get("features2") or {})
    if features:
        doc["features"] = features
    sections = {"normal": "dependencies", "dev": "dev-dependencies", "build": "build-dependencies"}
    for d in entry["deps"]:
        spec = {"version": d["req"]}
        if d.get("package"):
            spec["package"] = d["package"]
        if d.get("features"):
            spec["features"] = d["features"]
        if d.get("optional"):
            spec["optional"] = True
        if not d.get("default_features", True):
            spec["default-features"] = False
        holder = doc
        if d.get("target"):
            holder = doc.setdefault("target", {}).setdefault(d["target"], {})
        holder.setdefault(sections[d.get("kind") or "normal"], {})[d["name"]] = spec
    return toml_dump(doc)


def write_stub(pkg):
    entry = index_entry(pkg["name"], pkg["version"])
    assert entry["cksum"] == pkg["checksum"], pkg["key"]
    dest = dest_of(pkg)
    shutil.rmtree(dest, ignore_errors=True)
    os.makedirs(f"{dest}/src")
    with open(f"{dest}/Cargo.toml", "w") as f:
        f.write(manifest_from_index(entry, {}, {}))
    with open(f"{dest}/src/lib.rs", "w") as f:
        f.write("// Stub: this package is never compiled on this platform.\n")
    if entry.get("links"):
        with open(f"{dest}/build.rs", "w") as f:
            f.write("fn main() {}\n")
    write_checksums(dest, pkg["checksum"])


# --------------------------------------------------------------------------- git


def git_checkout(repo, ref):
    """Download and unpack a repository at a ref; returns the directory."""
    out = f"{GIT}/{repo.replace('/', '__')}@{ref.replace('/', '_')}"
    if os.path.exists(f"{out}/.done"):
        return out
    os.makedirs(out, exist_ok=True)
    tarball = f"{out}.tar.gz"
    url = f"https://codeload.github.com/{repo}/tar.gz/{ref}"
    p = subprocess.run(["curl", "-sS", "-L", "--fail", "--retry", "3", "--max-time", "600", "-o", tarball, url], capture_output=True)
    if p.returncode != 0:
        shutil.rmtree(out, ignore_errors=True)
        return None
    subprocess.run(["tar", "xzf", tarball, "-C", out, "--strip-components=1"], check=True)
    os.remove(tarball)
    open(f"{out}/.done", "w").close()
    return out


def find_crate(root, name, explicit_dir=None):
    if explicit_dir is not None:
        return os.path.join(root, explicit_dir) if explicit_dir else root
    hits = []
    for d, dirs, files in os.walk(root):
        dirs[:] = [x for x in dirs if x not in (".git", "target", "node_modules")]
        if "Cargo.toml" in files:
            try:
                m = tomllib.load(open(os.path.join(d, "Cargo.toml"), "rb"))
            except Exception:  # noqa: BLE001
                continue
            if m.get("package", {}).get("name") == name:
                hits.append(d)
    hits.sort(key=lambda d: (d.count(os.sep), d))
    return hits[0] if hits else None


def crate_version_at(root, name, explicit_dir=None):
    crate = find_crate(root, name, explicit_dir)
    if crate is None or not os.path.exists(f"{crate}/Cargo.toml"):
        return None, None
    base = tomllib.load(open(f"{crate}/Cargo.toml", "rb"))
    version = base.get("package", {}).get("version")
    if isinstance(version, dict) and os.path.exists(f"{root}/Cargo.toml"):
        workspace = tomllib.load(open(f"{root}/Cargo.toml", "rb"))
        version = workspace.get("workspace", {}).get("package", {}).get("version")
    return crate, version


def history_commit(repo, name, version):
    """The commit that set `name`'s manifest to `version`, for repositories without a usable tag."""
    clone = f"{GIT}/history/{repo.replace('/', '__')}"
    if not os.path.exists(clone):
        os.makedirs(os.path.dirname(clone), exist_ok=True)
        p = subprocess.run(["git", "clone", "-q", "--filter=blob:none", "--no-checkout", f"https://github.com/{repo}.git", clone])
        if p.returncode != 0:
            return None

    def git(*a):
        return subprocess.run(["git", "-C", clone, *a], capture_output=True, text=True).stdout

    for manifest in [m for m in git("ls-tree", "-r", "--name-only", "HEAD").splitlines() if m.endswith("Cargo.toml")]:
        if not re.search(rf'^name = "{re.escape(name)}"', git("show", f"HEAD:{manifest}"), re.M):
            continue
        commits = git("log", "--all", "--format=%H", f"-Sversion = \"{version}\"", "--", manifest).split()
        for commit in reversed(commits):  # oldest first: the commit that introduced the version
            if re.search(rf'^version = "{re.escape(version)}"', git("show", f"{commit}:{manifest}"), re.M):
                return commit
    return None


def resolve_ref(pkg, src):
    """Find the ref of `src["repo"]` that holds exactly this version of the crate."""
    name, version = src.get("name", pkg["name"]), pkg["version"]
    candidates = [src["ref"]] if src.get("ref") else []
    candidates += [f"refs/tags/{t}" for t in (
        f"v{version}", version, f"{name}-v{version}", f"{name}-{version}", f"{name}/v{version}", f"{name}@{version}")]
    seen = []
    for ref in candidates:
        root = git_checkout(src["repo"], ref)
        if root is None:
            continue
        _, found = crate_version_at(root, name, src.get("dir"))
        if found == version or (src.get("allow_version") and ref == src.get("ref")):
            return ref, None
        seen.append(f"{ref} has {found}")
    commit = history_commit(src["repo"], name, version)
    if commit and git_checkout(src["repo"], commit):
        return commit, None
    return None, f"no ref of {src['repo']} holds {name} {version} ({'; '.join(seen) or 'no candidate tag exists'})"


def install_git(pkg, src):
    ref, err = resolve_ref(pkg, src)
    if ref is None:
        return err
    src["ref"] = ref
    root = git_checkout(src["repo"], ref)
    crate = find_crate(root, src.get("name", pkg["name"]), src.get("dir"))
    if crate is None or not os.path.exists(f"{crate}/Cargo.toml"):
        return f"no crate named {pkg['name']} in {src['repo']}@{src['ref']}"
    base = tomllib.load(open(f"{crate}/Cargo.toml", "rb"))
    workspace = {}
    if os.path.exists(f"{root}/Cargo.toml"):
        workspace = tomllib.load(open(f"{root}/Cargo.toml", "rb"))
    entry = index_entry(pkg["name"], pkg["version"])
    assert entry["cksum"] == pkg["checksum"], pkg["key"]
    dest = dest_of(pkg)
    shutil.rmtree(dest, ignore_errors=True)

    def ignore(d, names):
        skip = {n for n in names if n in (".git", "target")}
        if os.path.abspath(d) != os.path.abspath(crate):
            return skip
        # Nested packages are separate crates and are not part of this one.
        for n in names:
            if os.path.isdir(os.path.join(d, n)) and os.path.exists(os.path.join(d, n, "Cargo.toml")):
                skip.add(n)
        return skip

    shutil.copytree(crate, dest, ignore=ignore, symlinks=False, ignore_dangling_symlinks=True)
    # `cargo package` copies a readme / licence that lives outside the crate into its root.
    for field in ("readme", "license-file"):
        v = base.get("package", {}).get(field)
        if isinstance(v, dict) and v.get("workspace"):
            v = workspace.get("workspace", {}).get("package", {}).get(field)
            v = os.path.relpath(os.path.join(root, v), crate) if isinstance(v, str) else None
        if isinstance(v, str) and v.startswith(".."):
            target = os.path.normpath(os.path.join(crate, v))
            if os.path.isfile(target):
                shutil.copy(target, os.path.join(dest, os.path.basename(v)))
    for extra_from, extra_to in (src.get("copy") or {}).items():
        target = os.path.normpath(os.path.join(root, extra_from))
        full = os.path.join(dest, extra_to)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        if os.path.isdir(target):
            shutil.copytree(target, full, dirs_exist_ok=True)
        else:
            shutil.copy(target, full)
    shutil.move(f"{dest}/Cargo.toml", f"{dest}/Cargo.toml.orig")
    with open(f"{dest}/Cargo.toml", "w") as f:
        f.write(manifest_from_index(entry, base, workspace))
    write_checksums(dest, pkg["checksum"])
    return None


# --------------------------------------------------------------------------- driver


def cargo_metadata(filter_platform):
    env = dict(os.environ)
    cmd = [
        "cargo", "metadata", "--format-version", "1", "--locked", "--offline",
        "--config", f"{TC}/vendor-config.toml", "--manifest-path", f"{REPO}/Cargo.toml",
    ]
    if filter_platform:
        cmd += ["--filter-platform", "x86_64-unknown-linux-gnu"]
    p = subprocess.run(cmd, capture_output=True, text=True, env=env)
    if p.returncode != 0:
        print(p.stderr[-3000:])
        return None
    return json.loads(p.stdout)


def needed_on_linux():
    meta = cargo_metadata(True)
    if meta is None:
        return None
    ids = {n["id"] for n in meta["resolve"]["nodes"]}
    return {f"{p['name']}@{p['version']}" for p in meta["packages"] if p["id"] in ids and p.get("source")}


def main():
    args = sys.argv[1:]
    os.makedirs(VENDOR, exist_ok=True)
    lock = load_lock()
    state = json.load(open(PROVENANCE)) if os.path.exists(PROVENANCE) else {}
    # What is recorded only counts if the directory is really there.
    for pkg in lock:
        if not os.path.exists(f"{dest_of(pkg)}/.cargo-checksum.json"):
            state.pop(pkg["key"], None)
    git_sources = json.load(open(f"{HERE}/git-sources.json"))

    def save():
        with open(PROVENANCE, "w") as f:
            json.dump(state, f, indent=1, sort_keys=True)
            f.write("\n")

    verified = ("crate-sha256", "vendor-files")
    if "--git-only" not in args and "--report" not in args:
        wanted = {p["checksum"]: p for p in lock if state.get(p["key"], {}).get("kind") not in verified}
        for repo in POOL_REPOS:
            if not wanted:
                break
            n = scan_pool(repo, wanted, state)
            print(f"pool {repo}: +{n}, {len(wanted)} still unverified", flush=True)
            save()

    if "--report" not in args:
        for pkg in lock:
            kind = state.get(pkg["key"], {}).get("kind")
            if kind in verified:
                continue
            src = git_sources.get(pkg["key"])
            if src is None and pkg["name"].startswith("bevy") and pkg["version"] == git_sources["_bevy"]["version"]:
                src = dict(git_sources["_bevy"])
            if src is not None:
                if kind == "git" and src.get("ref") and state[pkg["key"]].get("from") == f"{src['repo']}@{src['ref']}":
                    continue
                err = install_git(pkg, src)
                if err is None:
                    state[pkg["key"]] = {"kind": "git", "from": f"{src['repo']}@{src['ref']}"}
                    print(f"git  {pkg['key']} <- {src['repo']}@{src['ref']}", flush=True)
                    save()
                    # Remember the ref that was found, so that a rebuild does not search again.
                    if pkg["key"] in git_sources:
                        with open(f"{HERE}/git-sources.json", "w") as f:
                            json.dump(git_sources, f, indent=1, sort_keys=True)
                            f.write("\n")
                    continue
                print(f"git  {pkg['key']} FAILED: {err}", flush=True)
            if kind != "stub":
                write_stub(pkg)
                state[pkg["key"]] = {"kind": "stub"}
        save()

    with open(f"{TC}/vendor-config.toml", "w") as f:
        f.write(f'[source.crates-io]\nreplace-with = "vendored"\n\n[source.vendored]\ndirectory = "{VENDOR}"\n\n[net]\noffline = true\n')

    counts = {}
    for pkg in lock:
        k = state.get(pkg["key"], {}).get("kind", "missing")
        counts[k] = counts.get(k, 0) + 1
    print("all packages in Cargo.lock:", json.dumps(counts, sort_keys=True))
    needed = needed_on_linux()
    if needed is None:
        print("cargo metadata failed: the vendored tree does not satisfy Cargo.lock")
        sys.exit(1)
    counts = {}
    for key in needed:
        k = state.get(key, {}).get("kind", "missing")
        counts[k] = counts.get(k, 0) + 1
    print(f"compiled for x86_64-unknown-linux-gnu ({len(needed)}):", json.dumps(counts, sort_keys=True))
    stubs = sorted(k for k in needed if state.get(k, {}).get("kind") in ("stub", None))
    if stubs:
        print("STILL STUBS BUT NEEDED ON LINUX:", " ".join(stubs))
    with open(f"{TC}/needed-linux.json", "w") as f:
        json.dump(sorted(needed), f, indent=1)
    if stubs:
        # An empty crate in place of one the program is built from would only
        # fail later and less clearly, in the middle of the build.
        sys.exit(2)


if __name__ == "__main__":
    main()
