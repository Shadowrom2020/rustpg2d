"""sync.py [--built DIR] [--yes] [--all] [--jobs N] [--example DIR] [--library DIR] [--work DIR] [--port N] [--editor EXE] [ID...]:
builds the figure kit and shows what putting it into the example project and the starter library would change; `--yes` does it.

1. Builds everything (or only the IDs, as `build.py` takes them) into WORK/build, or takes the folder `--built DIR` (a `build.py
   --out` folder).
2. Applies it to *copies* of the two targets in WORK/stage, with `apply.py` and an editor without a window (the example with
   `--used-creatures --used-items`, the library without), and checks that the kit's assets came out equal in both.
3. Prints what differs between the copies and the targets: model files, pictures and definitions that would be new, changed or
   removed (`--all`: the unchanged ones too), what the kit no longer builds and applying leaves where it is, and totals.
4. Lists what was changed by hand in the editor on the kit's figures and pieces (`byhand.py`) and says whether the copies still have all of
   it: that is no difference, a build is laid under it; anything lost of it ends the run before a target is written.
5. Only with `--yes`, copies the differences into the targets. Without it nothing outside WORK is written.

The exit code is 0 when the comparison was made (with or without differences) and, with `--yes`, applied; anything else failed.

`build.py` and `apply.py` run from a copy of the kit in WORK/stage, so the manifest they write is the copy's. `--yes` on the
repository's own targets copies it back to scripts/art/kit/manifest.json and notes in built.json what is built now (the last thing it
does: until then the table says what the targets hold); with `--example` or `--library` it is left in
WORK/manifest.json. The targets' `saves/` and `editor/` folders are never read into the copies or written."""
import argparse
import hashlib
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import apply  # noqa: E402  (its client of the agent server)
import build as building  # noqa: E402  (`build` is this script's own step)
import byhand  # noqa: E402
import kitlib  # noqa: E402

REPO = os.path.normpath(f"{HERE}/../../..")
# What of a target is the creator's and the editor's own: neither copied, compared nor written.
OWN = ("saves", "editor")
TARGETS = ("example", "library")
APPLY_FLAGS = {"example": ["--used-creatures", "--used-items"], "library": []}
# `kit_build` runs `build.py` of $RUSTPG_KIT: here it takes the folder that was built already, so the editor takes exactly those
# files and definitions into the project.
SHIM = """import os, shutil, sys
built, out = os.environ["KIT_SYNC_BUILT"], sys.argv[sys.argv.index("--out") + 1]
shutil.copytree(f"{built}/models", f"{out}/models")
for f in ("kit.json", "gear.json"):
    if os.path.exists(f"{built}/{f}"):
        shutil.copyfile(f"{built}/{f}", f"{out}/{f}")
"""


def sha(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def files_of(root):
    """Every file of a target, by its path in it (without `OWN`)."""
    out = {}
    for d, dirs, fs in os.walk(root):
        if d == root:
            dirs[:] = [x for x in dirs if x not in OWN]
        for f in fs:
            path = os.path.join(d, f)
            out[os.path.relpath(path, root).replace(os.sep, "/")] = path
    return out


def copy_target(src, dst):
    """`src` without `OWN` to `dst` (a copy on write where the file system can)."""
    os.makedirs(dst)
    names = [f"{src}/{n}" for n in sorted(os.listdir(src)) if n not in OWN]
    if subprocess.run(["cp", "-a", "--reflink=auto", *names, dst], capture_output=True).returncode == 0:
        return
    shutil.rmtree(dst)
    shutil.copytree(src, dst, ignore=lambda d, ns: [n for n in ns if d == src and n in OWN])


def stage_kit(work, library):
    """A copy of the kit at WORK/stage/scripts/art/kit, the library beside it where the kit's scripts look for it."""
    stage = f"{work}/stage"
    shutil.rmtree(stage, ignore_errors=True)
    kit = f"{stage}/scripts/art/kit"
    shutil.copytree(HERE, kit, ignore=shutil.ignore_patterns("__pycache__"))
    os.makedirs(f"{stage}/assets")
    os.symlink(library, f"{stage}/assets/starter_library")
    return kit


def build(kit, out, ids, jobs=None):
    """`build.py` of the staged kit into `out`; a full build's manifest is kept beside what it built."""
    shutil.rmtree(f"{out}/models", ignore_errors=True)
    # (`--jobs`, else $KIT_JOBS / $KIT_MESH_JOBS, else four Blender processes and four of the mesh bodies', numpy only, where
    # `build.py` alone takes one)
    env = dict(os.environ, KIT_JOBS=str(jobs or os.environ.get("KIT_JOBS") or 4), KIT_MESH_JOBS=str(jobs or os.environ.get("KIT_MESH_JOBS") or 4))
    print(f"building {' '.join(ids) if ids else 'the whole kit'} into {out}", flush=True)
    if subprocess.run([sys.executable, f"{kit}/build.py", "--out", out, *ids], env=env).returncode != 0:
        raise SystemExit("the build failed: nothing was compared or changed")
    if not ids:
        shutil.copyfile(f"{kit}/manifest.json", f"{out}/manifest.json")


def taken(lib, entry, got):
    """Whether the built file (`got`, its hash) is a fitted Meshy piece the build took from the library file `lib` as the manifest's
    `entry` names it: the library's picture put back inside (`kitlib.embedded`), so never the bytes the entry's `sha256` names."""
    if not (entry.get("hair") or entry.get("armour")) or not kitlib.stored_as(lib, entry):
        return False
    return sha(kitlib.embedded(lib) if lib.endswith(".glb") else lib) == got


def stage_manifest(kit, built):
    """The staged manifest made to say what is in `built` (`apply.py` removes a `kit_` piece the manifest doesn't name). Returns
    whether `built` is the whole kit."""
    real = json.load(open(f"{HERE}/manifest.json"))
    theirs = f"{built}/manifest.json"
    made = json.load(open(theirs)) if os.path.exists(theirs) else None
    # (the models and the pictures beside them, e.g. the colour masks: the manifest names both)
    have = {f"models/{f}" for f in os.listdir(f"{built}/models") if os.path.isfile(f"{built}/models/{f}")}
    if not any(rel.endswith(".glb") for rel in have):
        raise SystemExit(f"{built}/models has no model: nothing to compare (an unknown id?)")
    full = set((made or real)["files"]) <= have
    if made and full and made["sources"] != building.source_hash():
        raise SystemExit(f"{built} was built from other sources than the kit's are now: build it again")
    manifest = made if made and full else real
    for rel in sorted(have):
        got = sha(f"{built}/{rel}")
        entry = manifest["files"].get(rel, {})
        if taken(f"{kit}/../../../assets/starter_library/{rel}", entry, got):
            continue        # (a fitted file as the build takes it from the library: its entry names what the fitter made, `build.taken_facts`)
        if entry.get("sha256") != got:
            entry = {k: v for k, v in entry.items() if k != "stored"}
            entry["sha256"] = got
        elif "stored" not in entry and real["files"].get(rel, {}).get("sha256") == got and "stored" in real["files"][rel]:
            entry["stored"] = real["files"][rel]["stored"]
        manifest["files"][rel] = entry
    json.dump(manifest, open(f"{kit}/manifest.json", "w"), indent=1, sort_keys=True)
    return full


def port_open(port):
    """Whether something answers on `port`."""
    with socket.socket() as s:
        s.settimeout(2)
        return s.connect_ex(("127.0.0.1", port)) == 0


def apply_to(name, kit, work, built, editor, port):
    """`apply.py` on the staged copy of `name`, through an editor without a window started for it and stopped afterwards."""
    stage = f"{work}/stage/{name}"
    if port_open(port):
        raise SystemExit(f"port {port} is taken (another editor?): pick one with --port")
    home = f"{work}/editor"
    env = dict(os.environ, HOME=f"{home}/home", RUSTPG_EDITOR_CONFIG=f"{home}/cfg", RUSTPG_LIBRARY=f"{home}/lib", RUSTPG_SETTINGS_DIR=f"{home}/settings",
               RUSTPG_REPO="0", RUSTPG_FOLDER_PROJECTS="1", RUSTPG_MUTE="1", RUSTPG_KIT=f"{work}/stage/shim", RUSTPG_PYTHON=sys.executable,
               KIT_SYNC_BUILT=built, TMPDIR=f"{work}/tmp")
    for k in ("XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
        env.pop(k, None)
    os.makedirs(f"{home}/home", exist_ok=True)
    log = f"{work}/editor-{name}.log"
    print(f"applying to a copy of the {name} (editor log: {log})", flush=True)
    with open(log, "w") as out:
        ed = subprocess.Popen([editor, "--headless", stage, "--mcp", str(port), "--seconds", "14400"], env=env, stdout=out, stderr=subprocess.STDOUT, cwd=work)
    try:
        for _ in range(600):
            if ed.poll() is not None:
                raise SystemExit(f"the editor ended at once, see {log}")
            if port_open(port):
                break
            time.sleep(0.5)
        else:
            raise SystemExit(f"the editor didn't open port {port}, see {log}")
        # (`apply.py` writes into whatever project answers: make sure it is the copy.)
        info = apply.Editor(port).call("project_info")
        if f" at {stage} (engine build" not in info:
            raise SystemExit(f"port {port} answers for another project: {info.splitlines()[0]}")
        applied = f"{work}/apply-{name}.log"
        with open(applied, "w") as out:
            done = subprocess.run([sys.executable, f"{kit}/apply.py", str(port), *APPLY_FLAGS[name]], env=dict(os.environ, TMPDIR=f"{work}/tmp"),
                                  stdout=out, stderr=subprocess.STDOUT)
        if done.returncode != 0:
            raise SystemExit(f"apply.py failed on the copy of the {name}: {open(applied).read()[-1500:]}")
    finally:
        ed.terminate()
        try:
            ed.wait(30)
        except subprocess.TimeoutExpired:
            ed.kill()
            ed.wait()


def definitions(path):
    """A definitions file's entries: {id: text}."""
    parts = re.split(r"(?m)^(?=    \(\n        id: )", open(path, encoding="utf-8").read())[1:]
    out = {}
    for p in parts:
        ident = re.match(r'    \(\n        id: "([^"]*)"', p)
        out[ident.group(1) if ident else p[:40]] = re.sub(r"\n\]\s*$", "\n", p)
    return out


def assets(before, after):
    """{asset: (status, bytes before, bytes after)} of one target: its files, and the entries of the definitions files that differ."""
    a, b = files_of(before), files_of(after)
    out = {}

    def put(key, x, y, sx, sy):
        status = "new" if x is None else "removed" if y is None else "unchanged" if x == y else "changed"
        out[key] = (status, sx, sy)
    for rel in sorted(set(a) | set(b)):
        x, y = (sha(a[rel]) if rel in a else None), (sha(b[rel]) if rel in b else None)
        sx, sy = (os.path.getsize(a[rel]) if rel in a else 0), (os.path.getsize(b[rel]) if rel in b else 0)
        if rel.startswith("defs/") and rel.endswith(".ron"):
            da, db = (definitions(a[rel]) if rel in a else {}), (definitions(b[rel]) if rel in b else {})
            for ident in sorted(set(da) | set(db)):
                put(f"{rel[5:-4]}:{ident}", da.get(ident), db.get(ident), len(da.get(ident, "").encode()), len(db.get(ident, "").encode()))
            if x != y and da == db:
                put(rel, x, y, sx, sy)           # (the file's form alone)
        else:
            put(rel, x, y, sx, sy)
    return out


def unequal(work, manifest_files, ids):
    """The kit's assets that differ between the two staged copies: its model files both hold, and the models' and wares' definitions."""
    ex, lib = f"{work}/stage/example", f"{work}/stage/library"
    out = [rel for rel in sorted(manifest_files) if os.path.exists(f"{ex}/{rel}") and os.path.exists(f"{lib}/{rel}") and sha(f"{ex}/{rel}") != sha(f"{lib}/{rel}")]
    out += [rel for rel in sorted(manifest_files) if os.path.exists(f"{ex}/{rel}") and not os.path.exists(f"{lib}/{rel}")]
    for kind in ("models", "props"):
        a, b = definitions(f"{ex}/defs/{kind}.ron"), definitions(f"{lib}/defs/{kind}.ron")
        out += [f"{kind}:{i}" for i in sorted(ids) if i in a and a.get(i) != b.get(i)]
    return out


def by_hand(work, targets):
    """What was changed by hand in the editor on the kit's models of each target, said under its own heading; returns what of it the
    staged copies no longer have: {target: {model: what}}."""
    out = {}
    for name in TARGETS:
        found, lost = byhand.by_hand(targets[name]), byhand.lost(targets[name], f"{work}/stage/{name}")
        print(f"\nchanged by hand in the editor, {name}: {len(found)} models of the kit" + (", all kept" if found and not lost else ""))
        for i, what in found:
            print(f"  {i}: {what}{'  LOST: ' + lost[i] if i in lost else ''}")
        for i in sorted(set(lost) - {i for i, _ in found}):
            print(f"  {i}  LOST: {lost[i]}")
        if lost:
            out[name] = lost
    return out


def size(n):
    return "-" if not n else f"{n} B" if n < 1024 else f"{n / 1024:.1f} KB" if n < 1024 * 1024 else f"{n / 1024 / 1024:.1f} MB"


def table(found, everything):
    """Prints the rows of the assets that differ (or all), and returns how many are of each status."""
    keys = sorted(set().union(*(found[t] for t in TARGETS)))
    rows, counts = [], {"new": 0, "changed": 0, "removed": 0, "unchanged": 0}
    before = after = 0
    for k in keys:
        per = {t: found[t].get(k) for t in TARGETS}
        states = {v[0] for v in per.values() if v}
        status = next(s for s in ("changed", "new", "removed", "unchanged") if s in states)
        counts[status] += 1
        # (The sizes of the library's file, which holds everything; the example's where the library has none.)
        v = per["library"] or per["example"]
        before, after = before + v[1], after + v[2]
        if everything or status != "unchanged":
            rows.append((k, *[per[t][0] if per[t] else "-" for t in TARGETS], f"{size(v[1])} -> {size(v[2])}"))
    if rows:
        width = max(len("asset"), max(len(r[0]) for r in rows))
        print(f"{'asset':<{width}}  {'example':<9}  {'library':<9}  size before -> after")
        for r in rows:
            print(f"{r[0]:<{width}}  {r[1]:<9}  {r[2]:<9}  {r[3]}")
    else:
        print("no asset differs")
    return counts, before, after


def take(work, targets, found):
    """`--yes`: the differences from the staged copies into the targets, each file put in whole."""
    for name in TARGETS:
        a, b = files_of(targets[name]), files_of(f"{work}/stage/{name}")
        n = 0
        for rel, path in b.items():
            if rel in a and sha(a[rel]) == sha(path):
                continue
            to = f"{targets[name]}/{rel}"
            os.makedirs(os.path.dirname(to), exist_ok=True)
            shutil.copyfile(path, to + ".kit-sync")
            os.replace(to + ".kit-sync", to)
            n += 1
        gone = [rel for rel in a if rel not in b]
        for rel in gone:
            os.remove(a[rel])
        print(f"{name}: {n} files written, {len(gone)} removed in {targets[name]}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("ids", nargs="*", metavar="ID", help="build only these (as build.py takes them)")
    p.add_argument("--jobs", type=int, metavar="N", help="processes side by side while building (default 4; each takes a few GB)")
    p.add_argument("--built", metavar="DIR", help="take this build.py --out folder instead of building")
    p.add_argument("--yes", action="store_true", help="put the differences into both targets")
    p.add_argument("--all", action="store_true", help="list the unchanged assets too")
    p.add_argument("--example", default=f"{REPO}/example_project")
    p.add_argument("--library", default=f"{REPO}/assets/starter_library")
    p.add_argument("--work", default=f"{REPO}/target/kit-sync", help="scratch folder (default target/kit-sync)")
    p.add_argument("--port", type=int, default=7850)
    p.add_argument("--editor", default=f"{REPO}/target/debug/rustpg-editor")
    a = p.parse_args()
    since = time.monotonic()
    if a.built and a.ids:
        p.error("--built takes a folder that is built already: name no IDs")
    targets = {n: os.path.realpath(getattr(a, n)) for n in TARGETS}
    for name, t in targets.items():
        if not os.path.isfile(f"{t}/project.ron"):
            raise SystemExit(f"--{name} {t}: no project.ron there")
    if not os.path.isfile(a.editor):
        raise SystemExit(f"{a.editor} isn't there: cargo build -p rustpg-editor")
    if targets["example"] == os.path.realpath(f"{REPO}/example_project"):
        # (Git has most of the example's files in the starter library only.)
        subprocess.run([f"{REPO}/scripts/fill-example.sh"], check=True)
    work = os.path.abspath(a.work)
    for t in targets.values():
        if os.path.commonpath([t, work]) == t:
            raise SystemExit(f"--work {work} is inside a target")
    os.makedirs(f"{work}/tmp", exist_ok=True)
    kit = stage_kit(work, targets["library"])
    built = os.path.abspath(a.built) if a.built else f"{work}/build"
    if not a.built:
        build(kit, built, a.ids, a.jobs)
    elif not os.path.isfile(f"{built}/kit.json"):
        raise SystemExit(f"--built {built}: no kit.json there (a build.py --out folder)")
    full = stage_manifest(kit, built)
    os.makedirs(f"{work}/stage/shim")
    open(f"{work}/stage/shim/build.py", "w").write(SHIM)
    # (what the kit built last, for the editor's merge: beside the `build.py` it runs)
    shutil.copyfile(byhand.TABLE, f"{work}/stage/shim/built.json")
    for name in TARGETS:
        copy_target(targets[name], f"{work}/stage/{name}")
        apply_to(name, kit, work, built, os.path.abspath(a.editor), a.port)
    manifest = json.load(open(f"{kit}/manifest.json"))
    ids = {d["id"] for d in json.load(open(f"{built}/kit.json"))}
    differ = unequal(work, manifest["files"], ids)
    if differ:
        raise SystemExit(f"applied to copies, the example and the library don't hold the same ({len(differ)} of the kit's assets: {', '.join(differ[:8])}); "
                         f"nothing was changed, the copies are in {work}/stage")
    found = {n: assets(targets[n], f"{work}/stage/{n}") for n in TARGETS}
    print("\nwhat applying changes" + (":" if a.yes else " (nothing is written without --yes):"))
    gone = sorted({k for t in TARGETS for k, v in found[t].items() if v[0] == "removed" and ":" in k})
    if gone:
        print(f"WARNING: applying REMOVES {len(gone)} definition(s): {', '.join(gone)}")
    counts, before, after = table(found, a.all)
    lost = by_hand(work, targets)
    if lost:
        raise SystemExit("applying would lose what was changed by hand in the editor: " + "; ".join(f"{n}: {', '.join(list(l)[:8])}" for n, l in lost.items()) + f"\nnothing was changed, the copies are in {work}/stage")
    if full:
        left = [f"{n}: {rel}" for n in TARGETS for rel in sorted(files_of(f"{work}/stage/{n}"))
                if rel.startswith("models/") and rel.endswith(".glb") and not rel.endswith(byhand.MADE) and rel not in manifest["files"]
                and (os.path.basename(rel).startswith("kit_") or rel in json.load(open(f"{HERE}/manifest.json"))["files"])]
        print(f"no longer built, left where it is: {', '.join(left) if left else 'nothing'}")
    else:
        print("only part of the kit was built: what is no longer built isn't looked for")
    total = (f"total: {counts['new']} new, {counts['changed']} changed, {counts['removed']} removed, {counts['unchanged']} unchanged; "
             f"{size(before)} -> {size(after)}")
    total += f"\ntook {time.monotonic() - since:.0f} s"
    if not a.yes:
        print(total)
        return
    take(work, targets, found)
    real = targets == {"example": os.path.realpath(f"{REPO}/example_project"), "library": os.path.realpath(f"{REPO}/assets/starter_library")}
    to = f"{HERE}/manifest.json" if real else f"{work}/manifest.json"
    shutil.copyfile(f"{kit}/manifest.json", to)
    print(f"manifest written: {to}")
    if real:
        print(f"{byhand.note(built, full)} models noted in {byhand.TABLE}: what the kit built last (build the editor again: it carries the table)")
    if not full:
        print("part of the kit was applied: the kit's test wants a full build when a source changed")
    if real and counts["new"] + counts["changed"] + counts["removed"]:
        print("now: cargo run -p rustpg-editor-core --example starter_history, and cargo xtask fill-example --list (which of the example's files are the library's)")
    for name in TARGETS:
        left = [k for k, v in assets(targets[name], f"{work}/stage/{name}").items() if v[0] != "unchanged"]
        if left:
            raise SystemExit(f"the {name} doesn't hold what was applied to its copy: {', '.join(left[:8])}")
    print("checked: both targets hold what was applied, and the kit's assets are equal in both")
    print(total)


if __name__ == "__main__":
    main()
