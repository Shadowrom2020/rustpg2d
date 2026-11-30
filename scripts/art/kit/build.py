"""build.py [--out DIR] [--check] [--voxel] [ID...]: builds the kit's models (all, or the named ones).

The models are built from voxels, then smoothed by Blender (`smooth.py`, the painted figures'
shapes; `blender` on the PATH or $BLENDER; `--voxel` leaves them as voxels, for trying things).
Writes DIR/models/<id>.glb, DIR/models/kit_clips.glb, DIR/kit.json (the figures', pieces' and
wares' model definitions) and DIR/gear.json (how each item model is held); the editor's `kit_build` tool
takes all of it into a project. Building everything also writes manifest.json beside this script:
the hash of the kit's sources and of every output, which the repository's test compares.
`--check` builds into a temporary folder and fails when the outputs differ from the manifest.
The same sources always give the same bytes."""
import hashlib
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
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


def smooth(out, files, models):
    """Smooths the built figures, pieces and creatures (not the gear) with Blender: smooth.py."""
    gear_files = {f"models/{g}.glb" for g in gear.GEAR} | {f"models/{w}.glb" for w in wares.WARES}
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
            jobs.append(dict(file=f"{out}/{f}", mode="head_piece" if piece else "body", head=refs["8" if name.endswith("_8.glb") else "10"] if piece else ""))
        json.dump(jobs, open(f"{tmp}/jobs.json", "w"))
        blender = os.environ.get("BLENDER", "blender")
        done = subprocess.run([blender, "-b", "--factory-startup", "-P", f"{HERE}/smooth.py", "--", f"{tmp}/jobs.json"], capture_output=True, text=True)
        how = {}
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


def build(out, only=None, voxel=False):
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
        smooth(out, files, models)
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
        with tempfile.TemporaryDirectory() as tmp:
            _, files = build(tmp)
        old = json.load(open(manifest))
        if old["sources"] != source_hash() or old["files"] != files:
            diff = sorted(k for k in set(files) | set(old["files"]) if files.get(k) != old["files"].get(k))
            raise SystemExit(f"the kit's outputs differ from manifest.json ({len(diff)} files: {', '.join(diff[:6])}…): run build.py and apply.py")
        print("the kit matches its manifest:", len(files), "files")
        return
    if not out:
        raise SystemExit(__doc__)
    defs, files = build(out, only, voxel)
    if not only and not voxel:
        json.dump(dict(sources=source_hash(), source_files=SOURCES, files=files), open(manifest, "w"), indent=1, sort_keys=True)
    size = sum(os.path.getsize(f"{out}/{f}") for f in files)
    print(f"built {len(defs)} figure and piece definitions and {len(files)} files into {out}: {size // 1024} KB, largest {max(v.get('vertices', 0) for v in files.values())} vertices")


if __name__ == "__main__":
    main()
