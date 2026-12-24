"""build.py [--out DIR] [--check] [--full] [--voxel] [--mesh] [ID...]: builds the kit's models (all, or the named ones).

The models are built from voxels, then smoothed by Blender (`smooth.py`, the painted figures'
shapes; `blender` on the PATH or $BLENDER; `--voxel` leaves them as voxels, for trying things).
Writes DIR/models/<id>.glb, DIR/models/kit_clips.glb, DIR/kit.json (the figures', pieces' and
wares' model definitions) and DIR/gear.json (how each item model is held); the editor's `kit_build` tool
takes all of it into a project. Building everything also writes manifest.json beside this script:
the hash of the kit's sources and of every output, which the repository's test compares (apply.py adds `stored`: a file's
bytes once the editor's `compact_models` stored it tightly, its clips' keys thinned and its texture shared; the build keeps it
while it makes the same bytes).
`--check` builds into a temporary folder, everything smoothed again, and fails when the outputs
differ from the manifest. The same sources always give the same bytes.

Only the smoothing needs Blender (figures, pieces and creatures; the gear, the wares and the clips
are voxels written by Python, about forty seconds for all of them), and it is nearly all of the
time. So a build smooths only what changed: every smoothed file's manifest entry keeps
`smoothed_from`, the hash of what its smoothing depends on (the voxel model's bytes, the mode, the
plain head a piece is smoothed with, smooth.py and Blender's version). A model whose hash is the
manifest's is taken from a file that has the manifest's bytes for it: DIR/.smoothed/ (every
build keeps its results there), $KIT_SMOOTHED (another build's .smoothed/: an editor's `kit_build`
builds into a folder of its own) or the starter library (where apply.py put the last build).
A model the manifest doesn't know is taken from those folders too when one holds its hash (each
smoothed model goes there as it comes out, with its counts beside it), so a build cut short goes
on where it stopped. `--full` smooths everything again.

The heads made from reference busts (`kit.MESHY_HEADS`, `meshyhead.py`: hours of Blender and the busts, which the repository doesn't
carry) and the pieces built round them are not built here: they are taken from $KIT_MESHY (a `meshyhead.py --out` folder) or, without
it, from the starter library when its file is the manifest's (`meshy_file`). Blender runs in $KIT_JOBS processes side
by side (4 by default: each takes a few GB at the kit's grain), the sculpts in as many.

The bodies (every outfit but the goblins', trolls' and skeletons') are light meshes modelled directly (`lowpoly.py`, 0.41), not voxels:
built in Python round the heads' necks, their shade baked by Blender (`lowpoly_ao.py`, two processes, a few minutes for all). Like the
smoothing they are taken as they are when their inputs didn't change: `light_from` in the manifest, DIR/.light/ and $KIT_LIGHT hold them.

The creatures (all but the centaur, the drider, the earth elemental, the worm, the tiger, the snake and the cobra, which stay sculpted
voxels) are light meshes too
(`beasts.py` over `lowbeast.py`, 0.41): sections swept along their bones, subdivided once, their shade baked by Blender
(`lowbeast_ao.py`); kept the same way (`light_from`). Their definitions keep the sculpt's height; the rig is fitted to the new mesh,
the colour feature is `beasts.py`'s (the sculpt's colours, and the slime's mouth).

The playable races (`kit.MESH_BODIES`: `hero`, `heroine`…, their builds `hero_strong`, `hero_heavy`… and the cast on them) are made from
supplied base meshes (`meshfigures.py` over `bodies.py` and `reshape.py`, 0.41; numpy only, minutes a body, `$KIT_MESH_JOBS` side by side):
their bodies, clip files, outfits, cloaks, hair, beards and headwear.
`--mesh` builds only those into DIR and brings the manifest up to date (the files of models the kit no longer makes leave it, listed in
DIR/gone.json), so they can be applied without building the rest (`apply.py --mesh`)."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(f"{HERE}/../../..")
STARTER = "assets/starter_library"
sys.path.insert(0, HERE)
import clips  # noqa: E402
import creatures as C  # noqa: E402
import figure as F  # noqa: E402
import gear  # noqa: E402
import kit  # noqa: E402
import kitlib  # noqa: E402
import wares  # noqa: E402
import lightgear  # noqa: E402

SOURCES = ["kitlib.py", "figure.py", "kit.py", "gear.py", "items.py", "creatures.py", "clips.py", "wares.py", "lightgear.py", "build.py", "smooth.py", "face.py", "rig/human.glb",
           "meshyhead.py", "meshyhead_bl.py", "meshypieces_bl.py", "lowpoly.py", "lowpoly_ao.py",
           "lowbeast.py", "lowbeast_ao.py", "beasts.py",
           "bodies.py", "meshbody.py", "meshclips.py", "meshfigures.py", "garments.py", "headpieces.py", "meshsimplify.py", "meshprep.py",
           "meshyarmour.py", "meshyarmour_bl.py", "meshyhair.py", "meshyhair_bl.py"] + sorted(f"base/{f}" for f in os.listdir(f"{HERE}/base") if f.endswith(".glb")) \
    + sorted(f"heads/{f}" for f in os.listdir(f"{HERE}/heads") if f.endswith(".glb"))

# The animals that are a Meshy model (`meshy_quadruped.py`: the wolf, the cat; the bat `meshy_flyer.py`), not built: their files are the
# starter library's (`meshy_animals`). The kit's own creatures that name one of these files (the bat, the giant bat, the cloaker: `bat`;
# the cat: `cat`) are left out of the build (`kit_models`), their definitions are the library's.
MESHY_ANIMALS = ("models/wolf.glb", "models/bat.glb", "models/cat.glb")
# Pieces smoothed together with a plain head of their size (hair, beards, hats), and the heads.
HEAD_PIECES = ("kit_hair_", "kit_beard_", "kit_chef_hat_", "kit_straw_hat_", "kit_wizard_hat_", "kit_helmet_", "kit_hood_")
REFERENCE_HEADS = {"10": "hero", "8": "halfling"}
# The plain head of each build and sex (no race's ears, horns or tusks where there is one), that
# its outfits, cloaks and wings are shaded against.
PLAIN_HEADS = {f"{build}_{s}": plain for build in kit.BUILDS for s, plain in zip("mf", dict(medium=("hero", "heroine"), dwarf=("dwarf", "dwarf_f"), small=("halfling", "halfling_f"), large=("giant", "orc_f"))[kit.family(build)])}
# How many faces each kind of smoothed model keeps, and a creature's; how far a creature's vertex
# looks for its shade (its voxels; a figure's is smooth.REACH).
FACES = dict(head=int(os.environ.get("KIT_HEAD_FACES", 1800)), outfit=8000, head_piece=5000, cloak=5000)
CREATURE_FACES = 8000
CREATURE_REACH = 7.0
# The light creatures' shade reaches as far as a voxel creature's at the wolf's height, further on bigger ones.
BEAST_REACH = 7.0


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


def glb_colours(path):
    """The colours a kit model has (its materials are named by them; a Blender import may add a `.001` to a name: the Meshy heads' hair,
    beards and hats came with `#5a3a22.001`, which matched no feature's shade, so a chosen hair colour never reached them)."""
    j, _ = kitlib.read_glb(path)
    return [re.sub(r"\.\d+$", "", m["name"]) for m in j.get("materials", [])]


def meshy_file(path, rel, previous):
    """Puts a Meshy head's (or its piece's, or its outfit's) file at `path`: from $KIT_MESHY, else the starter library's when it has the
    bytes the manifest names (`previous`, the manifest's files)."""
    store = os.environ.get("KIT_MESHY")
    if store:
        if not os.path.exists(f"{store}/{rel}"):
            raise SystemExit(f"{rel} isn't in KIT_MESHY ({store}): build it with meshyhead.py (scripts/art/kit/README.md)")
        shutil.copyfile(f"{store}/{rel}", path)
        return
    was = previous.get(rel, {})
    for c in (f"{REPO}/{STARTER}/{rel}",):
        if was.get("meshy") and kitlib.stored_as(c, was):
            shutil.copyfile(kitlib.embedded(c), path)
            return
    raise SystemExit(f"{rel} comes from the Meshy heads (meshyhead.py), and the starter library's file isn't the manifest's: set KIT_MESHY to the folder meshyhead.py built")


def template_clips(name):
    """The clip names of a rig template of the starter library (`models/<name>.glb`)."""
    j, _ = kitlib.read_glb(f"{REPO}/{STARTER}/models/{name}.glb")
    return [a.get("name", "") for a in j.get("animations", [])]


def blender_version(blender):
    """Blender's version line (`Blender 5.3.0`): another Blender may smooth differently."""
    done = subprocess.run([blender, "--version"], capture_output=True, text=True)
    return next((line.strip() for line in done.stdout.splitlines() if line.startswith("Blender")), "unknown")


def faces_of(name, creature):
    """How many faces a smoothed model keeps (`smooth.py` decimates to it): what it needs for its
    size at the kit's grain, the files' size and the engine's limit in mind."""
    if creature:
        return CREATURE_FACES
    if name.startswith(HEAD_PIECES):
        return FACES["head_piece"]
    if name in kit.HEADS:
        return FACES["head"]
    if name.startswith(("kit_cloak_", "kit_wings_")):
        return FACES["cloak"]
    return FACES["outfit"]


def face_colours(face):
    """The colours face.py draws on a head (smooth.py `face_paint`): a person's eyes, brows and lips; a goblin's, a troll's, a skull's and a dragon's own."""
    F = kit.F
    return {"goblin": [F.EYE, F.MOUTH, F.DRAGON_EYE, F.IVORY], "troll": [F.EYE, F.EYE_WHITE, F.MOUTH], "skull": [F.EYE], "dragon": [F.EYE, F.MOUTH, F.DRAGON_EYE]}.get(
        face.get("race"), [F.MOUTH, F.LIP, F.EYE, F.EYE_WHITE, F.HAIR]) + [c["color"] for c in face.get("cones", [])]


def tag_of(name):
    """A piece's build and sex from its name (`kit_dress_medium_f` -> medium_f), or None."""
    for build in sorted(kit.BUILDS, key=len, reverse=True):
        for s in ("m", "f"):
            if name.endswith(f"_{build}_{s}"):
                return f"{build}_{s}"
    return None


def context_of(name):
    """The models a piece is worn with, for its shade (as voxels, rest pose): a head with its
    outfit, an outfit with its build's plain head, a cloak or wings with both. Model ids."""
    if name in kit.HEADS:
        h = kit.HEADS[name]
        return [f"kit_{h['outfit']}_{kit.tag(h['build'], h['female'])}"]
    t = tag_of(name)
    if t is None or name.startswith(HEAD_PIECES):
        return []
    if name.startswith(("kit_cloak_", "kit_wings_")):
        return [PLAIN_HEADS[t], f"kit_clothes_{t}"]
    return [PLAIN_HEADS[t]]


def run_blender(blender, jobs, tmp, n, done_one):
    """Runs smooth.py on `jobs` in `n` Blender processes side by side (each a share of the jobs),
    calling `done_one(file, mode)` as each model comes out (so a build cut short keeps what was
    smoothed). Returns {file: mode}."""
    import threading
    shares = [jobs[k::n] for k in range(n)]
    how, errors, lock = {}, [], threading.Lock()

    def run(k, share):
        path = f"{tmp}/jobs{k}.json"
        json.dump(share, open(path, "w"))
        with open(f"{tmp}/err{k}.txt", "w") as err:
            p = subprocess.Popen([blender, "-b", "--factory-startup", "-P", f"{HERE}/smooth.py", "--", path], stdout=subprocess.PIPE, stderr=err, text=True)
            done = 0
            for line in p.stdout:
                if line.startswith("SMOOTHED "):
                    _, file, mode, *_ = line.split()
                    with lock:
                        how[file] = mode
                        done_one(file, mode)
                        done += 1
            p.wait()
        if p.returncode != 0 or done != len(share):
            with lock:
                errors.append(f"{done} of {len(share)} models:\n{open(f'{tmp}/err{k}.txt').read()[-2000:]}")
    threads = [threading.Thread(target=run, args=(k, s)) for k, s in enumerate(s for s in shares if s)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    if errors:
        raise SystemExit("smoothing with Blender failed: " + "\n".join(errors))
    return how


def smooth(out, files, models, previous=None, full=False):
    """Smooths the built figures, pieces and creatures (not the gear) with Blender (`smooth.py`,
    several Blender processes side by side), bakes their shade and packs the files
    (`kitlib.pack`). `previous` = the manifest's files: what was smoothed from the same inputs is
    taken as it is."""
    previous = previous or {}
    gear_files = {f"models/{g}.glb" for g in gear.GEAR} | {f"models/{w}.glb" for w in wares.WARES}
    blender = os.environ.get("BLENDER", "blender")
    version = blender_version(blender)
    cache = f"{out}/.smoothed"
    os.makedirs(cache, exist_ok=True)
    smoother = sha(f"{HERE}/smooth.py")
    makers = {mid: make for mid, make, _ in models if make}
    reused = 0
    with tempfile.TemporaryDirectory() as tmp:
        # Every model a smoothing reads besides its own, as voxels: the plain heads hair and hats
        # are smoothed with, and the pieces each is shaded against.
        os.makedirs(f"{tmp}/vox")

        def voxels(mid):
            path = f"{tmp}/vox/{mid}.glb"
            if not os.path.exists(path):
                make = makers.get(mid)
                if make is None and mid.startswith("kit_clothes_") and tag_of(mid):
                    # (a build's voxel clothes, which cloaks and wings are shaded against: no longer a model of the kit where only Meshy
                    # heads wear that build, whose outfits are light meshes of their own)
                    t = tag_of(mid)
                    make = lambda b=t[:-2], s=t.endswith("_f"): kit.F.Figure(kit.build_of(b, s)).outfit("clothes")  # noqa: E731
                make().export(path, check=False)
            return path
        jobs = []
        for f in sorted(files):
            if f in gear_files or f == kit.CLIP_FILE or files[f].get("meshy") or files[f].get("light") or files[f].get("mesh"):
                continue                # (the mesh bodies' files, `mesh_defs`, come finished: nothing to smooth)
            name = os.path.basename(f)[:-4]
            piece = name.startswith(HEAD_PIECES)
            creature = bool(files[f].get("creature"))
            job = dict(file=f"{out}/{f}", mode="head_piece" if piece else "body", head=voxels(REFERENCE_HEADS["8" if name.endswith("_8") else "10"]) if piece else "",
                       scale=float(C.GRAIN if creature else F.R / F.R0), faces=faces_of(name, creature), context=[voxels(c) for c in context_of(name)],
                       reach=CREATURE_REACH if creature else None, coarse=float(C.GRAIN) if creature else 1.0)
            if job["reach"] is None:
                del job["reach"]
            if os.environ.get("KIT_LOD") == "1":
                job["lod"] = 1 / 8                               # (an option, off by default: a second, lighter mesh `<name>.lod` in the same file)
            if os.path.exists(f"{out}/.face/{name}.json"):
                job["face"] = json.load(open(f"{out}/.face/{name}.json"))
                job["face_min"] = float(os.environ.get("KIT_FACE_MIN", 0.22))
            inputs = ([sha(f"{HERE}/face.py")] if job.get("face") else []) + [sha(job["file"]), job["mode"], sha(job["head"]) if job["head"] else "-", smoother, version, json.dumps({k: job[k] for k in ("scale", "faces", "coarse")} | {"reach": job.get("reach"), "face": job.get("face"), "face_min": job.get("face_min"), "lod": job.get("lod")}, sort_keys=True)]
            key = hashlib.sha256(" ".join(inputs + [sha(c) for c in job["context"]]).encode()).hexdigest()
            files[f]["smoothed_from"] = key
            was = previous.get(f, {})
            caches = (cache, os.environ.get("KIT_SMOOTHED", cache))
            if was.get("smoothed_from") == key:
                # Smoothed from these very inputs before: a file with the bytes the manifest names.
                for c in [f"{d}/{key}.glb" for d in caches] + [f"{REPO}/{STARTER}/{f}"]:
                    if os.path.exists(c) and sha(c) == was["sha256"]:
                        shutil.copyfile(c, job["file"])
                        files[f].update(sha256=was["sha256"], vertices=was["vertices"], triangles=was["triangles"], shape=was["shape"])
                        reused += 1
                        break
                else:
                    jobs.append(job)
            else:
                # Not in the manifest: a cache's file from these inputs (an earlier build's, with
                # what it counted beside it) is taken as it is.
                for d in () if full else caches:
                    if os.path.exists(f"{d}/{key}.glb") and os.path.exists(f"{d}/{key}.json"):
                        shutil.copyfile(f"{d}/{key}.glb", job["file"])
                        files[f].update(sha256=sha(job["file"]), **json.load(open(f"{d}/{key}.json")))
                        reused += 1
                        break
                else:
                    jobs.append(job)
        # (A Blender process smoothing the finer models takes some GB: four at most by default.)
        n = max(1, min(int(os.environ.get("KIT_JOBS", 0)) or 4, 16, len(jobs)))
        print(f"smoothing {len(jobs)} models with {version} in {n} processes ({reused} smoothed before from the same inputs)", flush=True)
        # (The biggest first, so the processes end together.)
        jobs.sort(key=lambda j: -os.path.getsize(j["file"]))
        too_big = []

        def done_one(file, mode):
            f = os.path.relpath(file, out)
            v, t = kitlib.pack(file) if mode != "voxel" else glb_counts(file)
            if v > kitlib.MAX_VERTICES or t > kitlib.MAX_TRIANGLES:
                too_big.append(f"{f}: {v} vertices and {t} triangles ({mode}), more than the engine draws in one piece")
                return
            files[f].update(sha256=sha(file), vertices=v, triangles=t, shape=mode)
            shutil.copyfile(file, f"{cache}/{files[f]['smoothed_from']}.glb")
            json.dump(dict(vertices=v, triangles=t, shape=mode), open(f"{cache}/{files[f]['smoothed_from']}.json", "w"))
            print(f"  {f}: {mode}, {v} vertices, {os.path.getsize(file) // 1024} KB", flush=True)
        if jobs:
            run_blender(blender, jobs, tmp, n, done_one)
        if too_big:
            raise SystemExit("\n".join(too_big))


def light(out, files, jobs, previous, full=False):
    """Builds the light meshes (`lowpoly.py`): `jobs` [(file, style, build, female)]. One whose inputs (the light route's sources, the head it
    is built round, Blender's version) are the manifest's is taken from a file with the manifest's bytes (DIR/.light/, $KIT_LIGHT or the
    starter library), one a cache holds from those inputs as it is; the rest are built. Returns {file: its colours}."""
    import lowpoly
    if not jobs:
        return {}
    blender = os.environ.get("BLENDER", "blender")
    version = blender_version(blender)
    cache = f"{out}/.light"
    os.makedirs(cache, exist_ok=True)
    caches = (cache, os.environ.get("KIT_LIGHT", cache))
    common = [sha(f"{HERE}/{f}") for f in ("lowpoly.py", "lowpoly_ao.py", "smooth.py", "figure.py", "kit.py", "meshyhead.py", "kitlib.py", "rig/human.glb")] + [version]
    colours, todo = {}, []
    for rel, style, build, female, *own in jobs:
        head = own[0] if own and own[0] else lowpoly.REPRESENTATIVE[kit.family(build)][int(bool(female))]
        key = hashlib.sha256(" ".join(common + [sha(lowpoly.head_file(head)), style, build, str(bool(female))]).encode()).hexdigest()
        files[rel] = dict(light=True, light_from=key)
        was = previous.get(rel, {})
        got = None
        if was.get("light_from") == key:
            got = next((c for c in [f"{d}/{key}.glb" for d in caches] + [f"{REPO}/{STARTER}/{rel}"] if os.path.exists(c) and sha(c) == was["sha256"]), None)
        if got is None and not full:
            got = next((f"{d}/{key}.glb" for d in caches if os.path.exists(f"{d}/{key}.glb")), None)
        if got:
            shutil.copyfile(got, f"{out}/{rel}")
            v, t = glb_counts(f"{out}/{rel}")
            colours[rel] = glb_colours(f"{out}/{rel}")
            files[rel].update(sha256=sha(f"{out}/{rel}"), vertices=v, triangles=t, colors=len(colours[rel]))
        else:
            todo.append((f"{out}/{rel}", style, build, female, head))
    print(f"building {len(todo)} light meshes ({len(jobs) - len(todo)} built before from the same inputs)", flush=True)

    def done(path, c):
        rel = os.path.relpath(path, out)
        if c["vertices"] > kitlib.MAX_VERTICES or c["triangles"] > kitlib.MAX_TRIANGLES:
            raise SystemExit(f"{rel}: {c['vertices']} vertices and {c['triangles']} triangles, more than the engine draws in one piece")
        colours[rel] = c["colors"]
        files[rel].update(sha256=sha(path), vertices=c["vertices"], triangles=c["triangles"], colors=len(c["colors"]))
        shutil.copyfile(path, f"{cache}/{files[rel]['light_from']}.glb")
        print(f"  {rel}: {c['vertices']} vertices, {c['triangles']} triangles, {os.path.getsize(path) // 1024} KB", flush=True)
    if todo:
        with tempfile.TemporaryDirectory() as tmp:
            lowpoly.build_files(todo, blender, tmp, procs=min(2, int(os.environ.get("KIT_JOBS", 0)) or 2), done=done)
    return colours


def light_creatures(out, files, made, previous, full=False):
    """Writes the light creatures (`beasts.py`): `made` {file: (beasts.make's result, its bounds)}. One whose inputs are the manifest's
    is taken from a file with the manifest's bytes (DIR/.light/, $KIT_LIGHT or the starter library), one a cache holds as it is; the
    rest are baked (one Blender process) and written."""
    import lowbeast
    if not made:
        return
    blender = os.environ.get("BLENDER", "blender")
    version = blender_version(blender)
    cache = f"{out}/.light"
    os.makedirs(cache, exist_ok=True)
    caches = (cache, os.environ.get("KIT_LIGHT", cache))
    common = [sha(f"{HERE}/{f}") for f in ("lowbeast.py", "lowbeast_ao.py", "beasts.py", "lowpoly.py", "smooth.py", "kitlib.py", "creatures.py")] + [version]
    todo = []
    for name, (b, lo, hi) in sorted(made.items()):
        rel = f"models/{name}.glb"
        key = hashlib.sha256(" ".join(common + [name]).encode()).hexdigest()
        files[rel] = dict(light=True, light_from=key, creature=True)
        was = previous.get(rel, {})
        got = None
        if was.get("light_from") == key:
            got = next((c for c in [f"{d}/{key}.glb" for d in caches] + [f"{REPO}/{STARTER}/{rel}"] if os.path.exists(c) and sha(c) == was["sha256"]), None)
        if got is None and not full:
            got = next((f"{d}/{key}.glb" for d in caches if os.path.exists(f"{d}/{key}.glb")), None)
        if got:
            shutil.copyfile(got, f"{out}/{rel}")
            v, t = glb_counts(f"{out}/{rel}")
            files[rel].update(sha256=sha(f"{out}/{rel}"), vertices=v, triangles=t, colors=len(glb_colours(f"{out}/{rel}")))
        else:
            todo.append((rel, b, lo, hi))
    print(f"baking {len(todo)} light creatures ({len(made) - len(todo)} built before from the same inputs)", flush=True)
    if not todo:
        return
    with tempfile.TemporaryDirectory() as tmp:
        ao = lowbeast.bake([b["mesh"] for _, b, _, _ in todo], blender, tmp, [BEAST_REACH * max(.5, (hi[1] - lo[1]) / 47) ** .5 for _, _, lo, hi in todo])
    for (rel, b, lo, hi), a in zip(todo, ao):
        st = lowbeast.write(b["mesh"], f"{out}/{rel}", a)
        files[rel].update(sha256=sha(f"{out}/{rel}"), vertices=st["vertices"], triangles=st["triangles"], colors=len(st["colors"]))
        shutil.copyfile(f"{out}/{rel}", f"{cache}/{files[rel]['light_from']}.glb")
        print(f"  {rel}: {st['vertices']} vertices, {st['triangles']} triangles, {os.path.getsize(f'{out}/{rel}') // 1024} KB", flush=True)


def light_creature(made, file):
    """A light creature's mesh and bounds, made once (`made` keeps them for `light_creatures`)."""
    import beasts
    import lowbeast
    if file not in made:
        b = beasts.make(file)
        lo, hi = lowbeast.bounds(b["mesh"])
        made[file] = (b, lo, hi)
    return made[file]


def sculpt_all(only=None):
    """Sculpts the creatures' files side by side (each takes seconds at the kit's grain), into
    kit.sculpt's cache: the ones `only` names, or all."""
    import multiprocessing
    wanted = sorted({c["file"] for cid, c in kit.CREATURE_MODELS.items() if not only or cid in only} - set(kit._SCULPTS))
    if len(wanted) < 2:
        return
    with multiprocessing.get_context("fork").Pool(min(len(wanted), int(os.environ.get("KIT_JOBS", 0)) or 4)) as pool:
        for file, made in zip(wanted, pool.map(C.build, wanted)):
            kit._SCULPTS[file] = made


def kit_models():
    """`kit.everything()` without the models whose file is a Meshy animal's (`MESHY_ANIMALS`)."""
    models, fig = kit.everything()
    return [m for m in models if f"models/{m[2].get('_file', m[0])}.glb" not in MESHY_ANIMALS], fig


def unknown_ids(only, more=()):
    """The ids of `only` that name nothing the kit builds. One that starts like a mesh body's piece is left to the build, which knows
    those (`more`: what it made)."""
    known = {m[0] for m in kit_models()[0]} | set(gear.GEAR) | set(wares.WARES) | set(more)
    return [o for o in only if o not in known and (more or not o.startswith(MESH_PREFIXES))]


def no_such(ids):
    if ids:
        raise SystemExit(f"build.py: the kit has no model named {', '.join(ids)}")


def build(out, only=None, voxel=False, previous=None, full=False):
    os.makedirs(f"{out}/models", exist_ok=True)
    models, fig = kit_models()
    sculpt_all(only)
    defs, files = [], {}
    lights, later = [], []          # (the light meshes, built together after the loop; their definitions' features wait for their colours)
    import beasts
    beast_made = {}                 # (the light creatures, their shade baked together after the loop)
    # (what the Meshy files were the last time: the manifest's, also when everything is smoothed again)
    known = previous if previous is not None else (json.load(open(f"{HERE}/manifest.json"))["files"] if os.path.exists(f"{HERE}/manifest.json") else {})
    mesh_at = []                    # (the figures on mesh bodies: their definitions wait for meshfigures.py, after the loop)
    for mid, make, d in models:
        if only and mid not in only:
            continue
        if "_mesh" in d:
            mesh_at.append((len(defs), d["_mesh"]))
            defs.append(None)
            continue
        base = d.pop("_file", mid)
        d = dict(d, file=f"models/{base}.glb")
        head = d.pop("_head", None)
        beast = d.pop("_creature", None)
        meshy = d.pop("_meshy", False)
        light_spec = d.pop("_light", None)
        if light_spec:
            lights.append((f"models/{base}.glb", *light_spec))
            later.append((len(defs), f"models/{base}.glb", d))
            defs.append(None)
            continue
        if meshy:
            path = f"{out}/models/{base}.glb"
            meshy_file(path, f"models/{base}.glb", known)
            used = glb_colours(path)
            v, tr = glb_counts(path)
            if v > kitlib.MAX_VERTICES or tr > kitlib.MAX_TRIANGLES:
                raise SystemExit(f"models/{base}.glb: {v} vertices and {tr} triangles, more than the engine draws in one piece")
            files[f"models/{base}.glb"] = dict(sha256=sha(path), vertices=v, triangles=tr, colors=len(used), meshy=True)
        elif make and base.startswith(HEAD_PIECES):
            # (the voxel heads' hair, beards and headwear: on the light route, their voxels a smooth surface, lightgear.py)
            path = f"{out}/models/{base}.glb"
            st = lightgear.piece_light(make, path)
            used = st["colors"]
            files[f"models/{base}.glb"] = dict(sha256=sha(path), vertices=st["vertices"], triangles=st["triangles"], colors=len(used), light=True)
        elif make and beast and base in beasts.BEASTS:
            light_creature(beast_made, base)
        elif make:
            # (A creature's file is named after its sculpt, which the first model that uses it builds.)
            path = f"{out}/models/{base}.glb"
            mesh = make()
            st = mesh.export(path, check=voxel)
            used = st["colors"]
            face = getattr(mesh, "face", None)
            os.makedirs(f"{out}/.face", exist_ok=True)
            if face:
                json.dump(face, open(f"{out}/.face/{base}.json", "w"))
                used = used + face_colours(face)     # (what face.py draws on the smoothed head)
            files[f"models/{base}.glb"] = dict(sha256=sha(path), vertices=st["vertices"], triangles=st["triangles"], colors=len(used), **({"creature": True} if beast else {}))
        elif head:
            # A figure of the cast: it reuses a head's file, so that head's colours are its own.
            b, female, race = head
            if f"models/{base}.glb" in files and files[f"models/{base}.glb"].get("meshy"):
                used = glb_colours(f"{out}/models/{base}.glb")
            else:
                body = fig(b, female).body(**race)
                used = ["#%02x%02x%02x" % c for c in body.prims] + face_colours(body.face)
        if beast:
            # A creature: its sculpt's rig fit, its size, and its colour as the feature's default.
            file, size, colors = beast
            _, fit, px, feat = kit.sculpt(file)
            if file in beasts.BEASTS:
                # (A light creature: the sculpt's height, its own colour feature, the rig fitted to the new mesh's bounds.)
                lb, lo, hi = light_creature(beast_made, file)
                fit, feat = dict(template=lb["rig"], joints=C.nudges(lb["rig"], lo, hi, lb["want"])), lb["feature"]
            # (The template's clips: a `die` where it has one, so the creature falls when defeated.)
            anims = ("walk", "idle", "attack", "hurt") + (("die",) if "Die" in template_clips(fit["template"]) else ())
            d.update(height=round(px * size * 2) / 2, rig=fit, features=[], clips=[dict(anim=a, clip=a.capitalize(), fps=8.0 if a == "idle" else 12.0) for a in anims])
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
        # (On the light route: `lightgear.py`, the voxels' surface with modelled handles and blades.)
        mesh, hold, _ = lightgear.build(name)
        path = f"{out}/models/{name}.glb"
        st = mesh.export(path)
        files[f"models/{name}.glb"] = dict(sha256=sha(path), vertices=st["vertices"], triangles=st["triangles"], colors=len(st["colors"]), gear=True, light=True)
        holds.append(dict(file=f"models/{name}.glb", **hold))
    json.dump(holds, open(f"{out}/gear.json", "w"), indent=1)
    # The wares: the gear laid out on counters, one still model each (voxels, like the gear).
    for wid in wares.WARES:
        if only and wid not in only:
            continue
        mesh, d = wares.build(wid)
        path = f"{out}/models/{wid}.glb"
        st = mesh.export(path)
        files[f"models/{wid}.glb"] = dict(sha256=sha(path), vertices=st["vertices"], triangles=st["triangles"], colors=len(st["colors"]), light=True)
        defs.append(d)
    if mesh_at or not only or any(o.startswith(MESH_PREFIXES) for o in only):
        mesh_defs(out, files, defs, mesh_at, models, known)
    colours = light(out, files, lights, known, full)
    light_creatures(out, files, beast_made, known, full)
    for at, rel, d in later:
        feats = [kit.feature(name, shades, colours[rel], colors, default) for name, shades, colors, default in d.pop("_features")]
        defs[at] = dict(d, features=[f for f in feats if f])
    defs = [d for d in defs if d is not None]
    if only:
        no_such(unknown_ids(only, [d["id"] for d in defs] + [os.path.basename(f).split(".")[0] for f in files]))
    if not voxel:
        smooth(out, files, models, previous, full)
    if not only:
        meshy_animals(out, files, known)
        clips.write(f"{out}/{kit.CLIP_FILE}")
        files[kit.CLIP_FILE] = dict(sha256=sha(f"{out}/{kit.CLIP_FILE}"))
    json.dump(defs, open(f"{out}/kit.json", "w"), indent=1)
    return defs, files


import bodies  # noqa: E402
MESH_PREFIXES = tuple(f"{bodies.BODIES[b]['ids'][1]}_" for b in kit.MESH_BODIES.values())


def taken_facts(rel, facts, known):
    """A fitted Meshy piece (hair, beard, headwear, plate armour: `meshyhair.take`, `meshyarmour.take`) is not built here: the build takes the
    starter library's file, through `kitlib.embedded` when `compact_models` moved its picture beside it, and those bytes are a copy with the
    picture inside again, never the bytes the manifest names (the `sha256` of the fitter's file, `stored` the library's). Where the library's
    file is the manifest's the entry stays as it is (it names what the fitter made), so a rebuild no longer changes its `sha256` and loses
    its `stored`."""
    was = known.get(rel, {})
    if (was.get("hair") or was.get("armour")) and kitlib.stored_as(f"{REPO}/{STARTER}/{rel}", was):
        facts["sha256"] = was["sha256"]
    return facts


def meshy_animals(out, files, known):
    """The animals that are a Meshy model made ready by `meshy_quadruped.py` (`MESHY_ANIMALS`): not built, taken from the starter library as
    the Meshy heads are (`meshy_file`), their entry `meshy`. An entry the manifest has, whose file the library still holds, stays as it is;
    a first one is written from the file: `sha256` of the build's bytes (the picture inside the file), `stored` of the library's when
    `compact_models` moved the picture beside it."""
    for rel in MESHY_ANIMALS:
        lib = f"{REPO}/{STARTER}/{rel}"
        if not os.path.exists(lib):
            raise SystemExit(f"{rel} is a Meshy animal (meshy_quadruped.py): the starter library has no such file")
        path = f"{out}/{rel}"
        shutil.copyfile(kitlib.embedded(lib), path)
        v, t = glb_counts(path)
        facts = dict(sha256=sha(path), vertices=v, triangles=t, colors=len(kitlib.read_glb(path)[0].get("materials", [])), meshy=True)
        was = known.get(rel, {})
        if was.get("meshy") and kitlib.stored_as(lib, was):
            facts = dict(was)
        elif sha(lib) != facts["sha256"]:
            facts["stored"] = sha(lib)
        files[rel] = facts


def mesh_defs(out, files, defs, mesh_at, models, known=None):
    """The figures on mesh bodies (`meshfigures.py`: the bodies, their clips, outfits, cloaks, hair, beards and headwear, seconds in
    numpy): their files into `out` and `files`, their definitions into `defs` at the places kept for them, the pieces after."""
    import garments
    import meshfigures
    import meshyhair
    state = meshfigures.build_into(out, list(kit.MESH_BODIES.values()))
    # (the Meshy pieces' hair masks, one a piece, shared by every head)
    for f in sorted(os.listdir(f"{out}/models")):
        if f.startswith("meshy_") and f in meshyhair.TAKEN:
            files[f"models/{f}"] = taken_facts(f"models/{f}", dict(sha256=sha(f"{out}/models/{f}"), mesh=True, hair=True), known or {})
    prefixes = [meshfigures.B.BODIES[b]["ids"][1] for b in state]
    for bid in state:
        p = meshfigures.B.BODIES[bid]["ids"][1]
        for f in sorted(os.listdir(f"{out}/models")):
            # (a build's files start with its body's prefix too: `human_m_strong_clothes`; each file is its longest prefix's)
            if f.startswith((p + ".", p + "_")) and max((q for q in prefixes if f.startswith((q + ".", q + "_"))), key=len) == p:
                path = f"{out}/models/{f}"
                facts = dict(sha256=sha(path), mesh=True)
                if any(f == f"{p}_{st}.glb" for st in garments.FITTED):
                    facts["armour"] = True
                if f in meshyhair.TAKEN:
                    facts["hair"] = True
                if f.endswith(".glb") and not f.endswith("_clips.glb"):
                    facts["vertices"], facts["triangles"] = glb_counts(path)
                taken_facts(f"models/{f}", facts, known or {})
                files[f"models/{f}"] = facts
    people = {}
    for at, spec in mesh_at:
        defs[at] = meshfigures.figure_def(state, **spec)
        people[spec["fid"]] = spec["bid"]
    # (the pieces fit every figure on their body, also those not built this time)
    for _, _, d in models:
        if "_mesh" in d:
            people[d["_mesh"]["fid"]] = d["_mesh"]["bid"]
    defs += meshfigures.piece_defs(state, people)


def keep_stored(old, files):
    """`stored` of the manifest's entries (the bytes the project holds once `compact_models` stored a file tightly: apply.py writes it)
    kept where the build made the same bytes as before."""
    for k, v in files.items():
        was = old.get(k, {})
        if "stored" in was and was.get("sha256") == v.get("sha256"):
            v["stored"] = was["stored"]
    return files


def mesh_only(out):
    """`--mesh`: only the figures on mesh bodies, into `out` (kit.json holds their definitions and their pieces'), and the manifest
    brought up to date without building the rest again: the files of models the kit no longer makes leave it, the mesh bodies' files
    come in. The rest of the manifest stays as the last full build wrote it."""
    os.makedirs(f"{out}/models", exist_ok=True)
    models, _ = kit_models()
    defs, files = [], {}
    mesh_at = []
    for mid, _, d in models:
        if "_mesh" in d:
            mesh_at.append((len(defs), d["_mesh"]))
            defs.append(None)
    old = json.load(open(f"{HERE}/manifest.json"))
    mesh_defs(out, files, defs, mesh_at, models, old["files"])
    json.dump(defs, open(f"{out}/kit.json", "w"), indent=1)
    made = {f"models/{d.get('_file', mid)}.glb" for mid, _, d in models if "_mesh" not in d} | {f"models/{g}.glb" for g in gear.GEAR} | {f"models/{w}.glb" for w in wares.WARES} | {kit.CLIP_FILE} | set(MESHY_ANIMALS)
    manifest = f"{HERE}/manifest.json"
    kept = {k: v for k, v in old["files"].items() if k in made and not v.get("mesh")}
    gone = sorted(k for k in old["files"] if k not in kept and k not in files)
    kept.update(keep_stored(old["files"], files))
    json.dump(dict(sources=source_hash(), source_files=SOURCES, files=kept), open(manifest, "w"), indent=1, sort_keys=True)
    print(f"mesh bodies: {len(defs)} definitions, {len(files)} files into {out}; {len(gone)} files the kit no longer makes left the manifest")
    return gone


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
            _, files = build(tmp, full=True)
        old = json.load(open(manifest))

        def outputs(fs):
            return {k: {a: b for a, b in v.items() if a not in ("smoothed_from", "stored")} for k, v in fs.items()}

        if old["sources"] != source_hash() or outputs(old["files"]) != outputs(files):
            diff = sorted(k for k in set(files) | set(old["files"]) if outputs(files).get(k) != outputs(old["files"]).get(k))
            raise SystemExit(f"the kit's outputs differ from manifest.json ({len(diff)} files: {', '.join(diff[:6])}…): run build.py and apply.py")
        print("the kit matches its manifest:", len(files), "files")
        return
    if not out:
        raise SystemExit(__doc__)
    if "--mesh" in args:
        gone = mesh_only(out)
        json.dump(gone, open(f"{out}/gone.json", "w"), indent=1)
        return
    no_such(unknown_ids(only))
    previous = None if "--full" in args or not os.path.exists(manifest) else json.load(open(manifest))["files"]
    defs, files = build(out, only, voxel, previous, "--full" in args)
    if not only and not voxel:
        keep_stored(json.load(open(manifest))["files"] if os.path.exists(manifest) else {}, files)
        json.dump(dict(sources=source_hash(), source_files=SOURCES, files=files), open(manifest, "w"), indent=1, sort_keys=True)
    size = sum(os.path.getsize(f"{out}/{f}") for f in files)
    print(f"built {len(defs)} figure and piece definitions and {len(files)} files into {out}: {size // 1024} KB, largest {max(v.get('vertices', 0) for v in files.values())} vertices")


if __name__ == "__main__":
    main()
