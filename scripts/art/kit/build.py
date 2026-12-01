"""build.py [--out DIR] [--check] [--full] [--voxel] [ID...]: builds the kit's models (all, or the named ones).

The models are built from voxels, then smoothed by Blender (`smooth.py`, the painted figures'
shapes; `blender` on the PATH or $BLENDER; `--voxel` leaves them as voxels, for trying things).
Writes DIR/models/<id>.glb, DIR/models/kit_clips.glb, DIR/kit.json (the figures', pieces' and
wares' model definitions) and DIR/gear.json (how each item model is held); the editor's `kit_build` tool
takes all of it into a project. Building everything also writes manifest.json beside this script:
the hash of the kit's sources and of every output, which the repository's test compares.
`--check` builds into a temporary folder, everything smoothed again, and fails when the outputs
differ from the manifest. The same sources always give the same bytes.

Only the smoothing needs Blender (figures, pieces and creatures; the gear, the wares and the clips
are voxels written by Python, about forty seconds for all of them), and it is nearly all of the
time. So a build smooths only what changed: every smoothed file's manifest entry keeps
`smoothed_from`, the hash of what its smoothing depends on (the voxel model's bytes, the mode, the
plain head a piece is smoothed with, smooth.py and Blender's version). A model whose hash is the
manifest's is taken from a file that has the manifest's bytes for it: DIR/.smoothed/ (every
build keeps its results there) or the starter library (where apply.py put the last build).
`--full` smooths everything again."""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(f"{HERE}/../../..")
STARTER = "assets/starter_library"
sys.path.insert(0, HERE)
import clips  # noqa: E402
import gear  # noqa: E402
import kit  # noqa: E402
import wares  # noqa: E402

SOURCES = ["kitlib.py", "figure.py", "kit.py", "gear.py", "items.py", "creatures.py", "clips.py", "wares.py", "build.py", "smooth.py", "rig/human.glb"]

# Pieces smoothed together with a plain head of their size (hair, beards, hats), and the heads.
HEAD_PIECES = ("kit_hair_", "kit_beard_", "kit_chef_hat_", "kit_straw_hat_", "kit_wizard_hat_", "kit_helmet_", "kit_hood_")
REFERENCE_HEADS = {"10": "hero", "8": "halfling"}


def sha(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def source_hash():
    h = hashlib.sha256()
    for f in SOURCES:
        h.update(f.encode() + b"\0" + open(f"{HERE}/{f}", "rb").read())
    return h.hexdigest()


def glb_counts(path):
    """Vertices and triangles of a .glb (its meshes' primitives)."""
    data = open(path, "rb").read()
    n = int.from_bytes(data[12:16], "little")
    doc = json.loads(data[20:20 + n])
    acc = doc["accessors"]
    verts = tris = 0
    for m in doc["meshes"]:
        for p in m["primitives"]:
            verts += acc[p["attributes"]["POSITION"]]["count"]
            tris += acc[p["indices"]]["count"] // 3 if "indices" in p else acc[p["attributes"]["POSITION"]]["count"] // 3
    return verts, tris


def blender_version(blender):
    """Blender's version line (`Blender 5.3.0`): another Blender may smooth differently."""
    done = subprocess.run([blender, "--version"], capture_output=True, text=True)
    return next((line.strip() for line in done.stdout.splitlines() if line.startswith("Blender")), "unknown")


def smooth(out, files, models, previous=None):
    """Smooths the built figures, pieces and creatures (not the gear) with Blender: smooth.py.
    `previous` = the manifest's files: what was smoothed from the same inputs is taken as it is."""
    previous = previous or {}
    gear_files = {f"models/{g}.glb" for g in gear.GEAR} | {f"models/{w}.glb" for w in wares.WARES}
    blender = os.environ.get("BLENDER", "blender")
    version = blender_version(blender)
    cache = f"{out}/.smoothed"
    os.makedirs(cache, exist_ok=True)
    smoother = sha(f"{HERE}/smooth.py")
    reused = 0
    with tempfile.TemporaryDirectory() as tmp:
        # The plain heads hair and hats are smoothed with, as voxels.
        refs = {}
        for size, mid in REFERENCE_HEADS.items():
            make = next(m for i, m, _ in models if i == mid)
            refs[size] = f"{tmp}/head_{size}.glb"
            make().export(refs[size])
        jobs = []
        for f in sorted(files):
            if f in gear_files or f == kit.CLIP_FILE:
                continue
            name = os.path.basename(f)
            piece = name.startswith(HEAD_PIECES)
            job = dict(file=f"{out}/{f}", mode="head_piece" if piece else "body", head=refs["8" if name.endswith("_8.glb") else "10"] if piece else "")
            key = hashlib.sha256(" ".join([sha(job["file"]), job["mode"], sha(job["head"]) if job["head"] else "-", smoother, version]).encode()).hexdigest()
            files[f]["smoothed_from"] = key
            was = previous.get(f, {})
            if was.get("smoothed_from") == key:
                # Smoothed from these very inputs before: a file with the bytes the manifest names.
                for c in (f"{cache}/{key}.glb", f"{REPO}/{STARTER}/{f}"):
                    if os.path.exists(c) and sha(c) == was["sha256"]:
                        shutil.copyfile(c, job["file"])
                        files[f].update(sha256=was["sha256"], vertices=was["vertices"], triangles=was["triangles"], shape=was["shape"])
                        reused += 1
                        break
                else:
                    jobs.append(job)
            else:
                jobs.append(job)
        print(f"smoothing {len(jobs)} models with {version} ({reused} smoothed before from the same inputs)", flush=True)
        how = {}
        if jobs:
            json.dump(jobs, open(f"{tmp}/jobs.json", "w"))
            done = subprocess.run([blender, "-b", "--factory-startup", "-P", f"{HERE}/smooth.py", "--", f"{tmp}/jobs.json"], capture_output=True, text=True)
            for line in done.stdout.splitlines():
                if line.startswith("SMOOTHED "):
                    _, path, mode, *_ = line.split()
                    how[path] = mode
            if done.returncode != 0 or len(how) != len(jobs):
                raise SystemExit(f"smoothing with Blender failed ({len(how)} of {len(jobs)} models):\n{done.stderr[-2000:]}")
    for job in jobs:
        f = os.path.relpath(job["file"], out)
        v, t = glb_counts(job["file"])
        files[f].update(sha256=sha(job["file"]), vertices=v, triangles=t, shape=how[job["file"]])
        shutil.copyfile(job["file"], f"{cache}/{files[f]['smoothed_from']}.glb")


def build(out, only=None, voxel=False, previous=None):
    os.makedirs(f"{out}/models", exist_ok=True)
    models, fig = kit.everything()
    defs, files = [], {}
    for mid, make, d in models:
        if only and mid not in only:
            continue
        base = d.pop("_file", mid)
        d = dict(d, file=f"models/{base}.glb")
        head = d.pop("_head", None)
        beast = d.pop("_creature", None)
        if make:
            # (A creature's file is named after its sculpt, which the first model that uses it builds.)
            path = f"{out}/models/{base}.glb"
            st = make().export(path)
            used = st["colors"]
            files[f"models/{base}.glb"] = dict(sha256=sha(path), vertices=st["vertices"], triangles=st["triangles"], colors=len(used), **({"creature": True} if beast else {}))
        elif head:
            # A figure of the cast: it reuses a head's file, so that head's colours are its own.
            b, female, race = head
            used = ["#%02x%02x%02x" % c for c in fig(b, female).body(**race).prims]
        if beast:
            # A creature: its sculpt's rig fit, its size, and its colour as the feature's default.
            file, size, colors = beast
            _, fit, px, feat = kit.sculpt(file)
            d.update(height=round(px * size * 2) / 2, rig=fit, features=[], clips=[dict(anim=a, clip=a.capitalize(), fps=8.0 if a == "idle" else 12.0) for a in ("walk", "idle", "attack", "hurt")])
            if feat:
                f = {"name": feat[0], "shades": [list(kit.F.rgb(c)) for c in dict.fromkeys(feat[1])]}
                if colors.get(feat[0]):
                    f["default"] = list(kit.F.rgb(colors[feat[0]]))
                d["features"] = [f]
            defs.append(d)
            continue
        feats = [kit.feature(name, shades, used, colors, default) for name, shades, colors, default in d.pop("_features")]
        d["features"] = [f for f in feats if f]
        if "_stand" in d:
            stand = fig(*d.pop("_stand")).stand()
            d["stand"] = round(stand, 4)
            d["height"] = round(40 * stand / 1.70 * d.pop("_scale", 1.0) * 2) / 2
        defs.append(d)
    # The gear: item models and how each is held (the items that use a file take these).
    holds = []
    for name in gear.GEAR:
        if only and name not in only:
            continue
        mesh, hold = gear.build(name)
        path = f"{out}/models/{name}.glb"
        st = mesh.export(path)
        files[f"models/{name}.glb"] = dict(sha256=sha(path), vertices=st["vertices"], triangles=st["triangles"], colors=len(st["colors"]), gear=True)
        holds.append(dict(file=f"models/{name}.glb", **hold))
    json.dump(holds, open(f"{out}/gear.json", "w"), indent=1)
    # The wares: the gear laid out on counters, one still model each (voxels, like the gear).
    for wid in wares.WARES:
        if only and wid not in only:
            continue
        mesh, d = wares.build(wid)
        path = f"{out}/models/{wid}.glb"
        st = mesh.export(path)
        files[f"models/{wid}.glb"] = dict(sha256=sha(path), vertices=st["vertices"], triangles=st["triangles"], colors=len(st["colors"]))
        defs.append(d)
    if not voxel:
        smooth(out, files, models, previous)
    if not only:
        clips.write(f"{out}/{kit.CLIP_FILE}")
        files[kit.CLIP_FILE] = dict(sha256=sha(f"{out}/{kit.CLIP_FILE}"))
    json.dump(defs, open(f"{out}/kit.json", "w"), indent=1)
    return defs, files


def main():
    args = sys.argv[1:]
    check = "--check" in args
    voxel = "--voxel" in args
    out = args[args.index("--out") + 1] if "--out" in args else None
    only = [a for k, a in enumerate(args) if not a.startswith("--") and (k == 0 or args[k - 1] != "--out")]
    manifest = f"{HERE}/manifest.json"
    if check:
        # (Everything built and smoothed again; what the smoothing was keyed by isn't compared,
        # only what came out.)
        with tempfile.TemporaryDirectory() as tmp:
            _, files = build(tmp)
        old = json.load(open(manifest))

        def outputs(fs):
            return {k: {a: b for a, b in v.items() if a != "smoothed_from"} for k, v in fs.items()}

        if old["sources"] != source_hash() or outputs(old["files"]) != outputs(files):
            diff = sorted(k for k in set(files) | set(old["files"]) if outputs(files).get(k) != outputs(old["files"]).get(k))
            raise SystemExit(f"the kit's outputs differ from manifest.json ({len(diff)} files: {', '.join(diff[:6])}…): run build.py and apply.py")
        print("the kit matches its manifest:", len(files), "files")
        return
    if not out:
        raise SystemExit(__doc__)
    previous = None if "--full" in args or not os.path.exists(manifest) else json.load(open(manifest))["files"]
    defs, files = build(out, only, voxel, previous)
    if not only and not voxel:
        json.dump(dict(sources=source_hash(), source_files=SOURCES, files=files), open(manifest, "w"), indent=1, sort_keys=True)
    size = sum(os.path.getsize(f"{out}/{f}") for f in files)
    print(f"built {len(defs)} figure and piece definitions and {len(files)} files into {out}: {size // 1024} KB, largest {max(v.get('vertices', 0) for v in files.values())} vertices")


if __name__ == "__main__":
    main()
