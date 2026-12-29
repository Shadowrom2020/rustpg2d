"""apply.py PORT [--library]: puts the kit into the project open in an editor whose AI agent server
listens on 127.0.0.1:PORT (start the editor with `mcp on PORT`).

- the editor builds the kit itself (its `kit_build` tool: it must find the kit's sources, so start
  it in the repository or with RUSTPG_KIT) and takes the model files, the figures' and pieces'
  definitions and how each item model is held;
- the project's armour, clothing, cloaks, helmets and hoods get the style they show when worn
  (`wear`), by the kit's table and, for items without a style, by their slot and name;
- the library's monsters and animals get the kit's models (`MONSTERS` and `MONSTER_CAST` in kit.py);
- the small races and the tiefling are pointed at their bodies, and what the kit retired is removed; the races get their bodies per sex
  (`kit.RACE_BODY`: `bodies_male: [hero, hero_strong, hero_heavy]`, the present body and its builds);
- the wares (`wares.py`: what sellers lay out on counters) get their props, scenery drawn from
  the wares' models;
- every item of `items.py` the project has gets its model (the file, its size, how it is held:
  the families of `gear.py`; a furniture item its prop's 3D model, smaller);
- with `--used-creatures`, the creature models no character of the project uses are removed
  again, with `--used-items` the item models no item uses (a game carries what it shows; the
  asset library keeps them all);
- the kit's pieces the build no longer makes (renamed or retired) are removed with their files when nothing
  else of the project names them;
- with `--gear-only`, the editor builds only the gear (seconds; the figures and creatures stay
  as they are);
- with `--no-build`, the kit was built already (`--build-only` builds it and stops: `kit_build` answers when the build is
  taken, at most `RUSTPG_KIT_TIMEOUT` seconds, an hour by default; a reply that breaks off says to run again with `--no-build`);
- with `--mesh DIR`, only the figures on mesh bodies `build.py --mesh --out DIR` built are applied (`apply_mesh`);
- at the end the kit's model files are stored tightly (`compact_models` with `files`: clips' keys the others give again left out, textures several
  files carry alike shared as one picture under models/textures);
- with `--library`, the models are also sent to the editor's asset library.

What was changed by hand in the editor on the kit's figures and pieces is kept too (`byhand.py`, `built.json`): made clips and the
animations that play them, pieces moved on their bone, proportions (the editor's `kit_build` lays them over the build, `--mesh` here),
the races' bodies saved as new builds, every `models/*_made.glb`, and a file or a model of the kit's a hand-made one still draws.

What is not the kit's is left as it was (`Keep`): the figures a piece also fits that the kit doesn't make (the goliaths, written by hand
on the human's builds), the project's own model files (`compact_models` is given the kit's files only), the definitions files the kit
doesn't write (the editor writes every one again when it saves). What it takes is written to a file before the build
(`target/kit-keep/` in the repository), which a run with `--no-build` after a broken-off reply takes up, and removed when an apply ends."""
import hashlib
import http.client
import json
import os
import re
import shutil
import sys
import tempfile
import urllib.request

# (Lines are written as they are said, also into a file: a run that is broken off keeps its log.)
sys.stdout.reconfigure(line_buffering=True)

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import byhand  # noqa: E402
import gear  # noqa: E402
import items  # noqa: E402
import kit  # noqa: E402
import wares  # noqa: E402
from kitlib import read_glb  # noqa: E402


class Editor:
    """A session with the editor's agent server (MCP over Streamable HTTP)."""

    def __init__(self, port):
        self.url = f"http://127.0.0.1:{port}/mcp"
        self.sid = None
        self.post({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "kit", "version": "1"}}})
        self.post({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def post(self, body, timeout=600):
        h = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        if self.sid:
            h["Mcp-Session-Id"] = self.sid
        req = urllib.request.Request(self.url, data=json.dumps(body).encode(), headers=h, method="POST")
        # (A reply cut off, or none: the caller says so plainly; an empty list is "nothing came back".)
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                self.sid = r.headers.get("Mcp-Session-Id") or self.sid
                raw = r.read().decode(errors="replace")
        except (OSError, http.client.HTTPException) as e:
            raise SystemExit(f"{body.get('method')}: no answer from the editor ({e})")
        msgs = []
        for line in raw.splitlines():
            if line.startswith("data:") and line[5:].strip():
                try:
                    msgs.append(json.loads(line[5:]))
                except ValueError:
                    pass
        if not msgs and raw.strip():
            try:
                msgs = [json.loads(raw)]
            except ValueError:
                pass
        return msgs

    def call(self, tool, timeout=600, **args):
        for m in self.post({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": tool, "arguments": args}}, timeout):
            if "error" in m:
                raise SystemExit(f"{tool}: {m['error']}")
            if "result" in m:
                text = "\n".join(c.get("text", "") for c in m["result"].get("content", []))
                if m["result"].get("isError"):
                    raise SystemExit(f"{tool} {args.get('def', {}).get('id', args.get('path', ''))}: {text}")
                return text
        raise SystemExit(f"{tool}: the editor's reply was empty (the call may have run longer than its session)")


def entries(text):
    """A definitions file's entries: (id, text)."""
    return [(re.search(r'id: "([^"]+)"', e).group(1), e) for e in re.split(r"(?m)^(?=    \(\n        id: )", text)[1:]]


# The definitions files the kit writes (models; items' styles and models; the wares' props; the monsters' models; the races' bodies).
KIT_DEFS = ("models", "items", "props", "characters", "races")


class Keep:
    """What of the project is not the kit's, taken before the kit is applied and put back after, so that applying an unchanged kit
    changes nothing:
    - the figures a kit piece fits that the kit doesn't make (`goliath`, `goliath_heavy`, `goliath_f`, `goliath_f_heavy`: the human's
      strong and heavy builds drawn taller, written by hand in defs/models.ron, kit.py `RACE_BODY`): the kit writes a piece's `fits`
      whole, so they are added to it again, after the kit's own (`fits`);
    - a model of the project's own that names a shared picture on a file the kit writes again (the goliaths on `human_m_strong.glb`…)
      lets go of it while `compact_models` runs: `compact_models` leaves out a file one of whose models names a picture, so the file
      kept its picture inside and the kit's figures on it lost theirs (`texture`); it gets it back from `compact_models` with the rest,
      and the project's own models' `texture` is put back as it was after it;
    - the definitions files the kit doesn't write (`KIT_DEFS`): the editor writes every definitions file again when it saves.
    (`compact_models` is given the kit's files only: the project's own model files and the pictures they share stay as they are.)

    The snapshot is written to a file (`snapshot_path`) as soon as it is taken, before the build: a run whose `kit_build` reply broke
    off leaves it there, and the run with `--no-build` takes it up (`Keep.load`); `done` removes it."""

    def __init__(self, root, kit_files, taken=None):
        self.root = root
        self.kit_ids = {m[0] for m in kit.everything()[0]}
        self.kit_files = set(kit_files)
        if taken:
            self.defs, self.models = taken["defs"], taken["models"]
            return
        self.defs = {}
        for f in sorted(os.listdir(f"{root}/defs")):
            if f.endswith(".ron") and f[:-4] not in KIT_DEFS:
                self.defs[f] = open(f"{root}/defs/{f}", encoding="utf-8", newline="").read()
        self.models = {}
        for ident, e in entries(open(f"{root}/defs/models.ron").read()):
            file = re.search(r'(?m)^        file: "([^"]*)"', e)
            texture = re.search(r'(?m)^        texture: "([^"]*)"', e)
            fits = re.search(r"fits: \[(.*?)\]", e, re.S)
            self.models[ident] = dict(file=file.group(1) if file else "", texture=texture.group(1) if texture else "",
                                      own_fits=[f for f in re.findall(r'"([^"]+)"', fits.group(1)) if f not in self.kit_ids] if fits else [])
        path = snapshot_path(root)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path + ".writing", "w", encoding="utf-8") as out:
            json.dump(dict(root=root, defs=self.defs, models=self.models), out)
        os.replace(path + ".writing", path)
        print(f"what is not the kit's taken: {path}")

    @classmethod
    def load(cls, root, kit_files):
        """The snapshot an earlier run of this project left (its `kit_build` reply broke off), or None."""
        path = snapshot_path(root)
        if not os.path.exists(path):
            return None
        taken = json.load(open(path, encoding="utf-8"))
        print(f"what is not the kit's as an earlier run took it before its build: {path}")
        return cls(root, kit_files, taken)

    def fits(self, ident, want):
        """`want` (a kit piece's fits) and the figures it fits that the kit doesn't make, after them."""
        return want + [f for f in self.models.get(ident, {}).get("own_fits", []) if f not in want]

    def give_fits(self, ed):
        """The kit's pieces fit the figures the kit doesn't make again (what the kit wrote whole left them out)."""
        n = 0
        for ident, m in self.models.items():
            if not m["own_fits"]:
                continue
            try:
                have = json.loads(ed.call("get_def", kind="models", id=ident))
            except (ValueError, SystemExit):
                continue
            if have.get("part") and self.fits(ident, have["part"].get("fits", [])) != have["part"].get("fits", []):
                have["part"]["fits"] = self.fits(ident, have["part"].get("fits", []))
                ed.call("upsert_def", kind="models", **{"def": have})
                n += 1
        print(f"{n} kit pieces fit the project's own figures again")

    def compacted(self):
        """The kit's model files the project holds: what `compact_models` is given."""
        return sorted(f for f in self.kit_files if os.path.isfile(f"{self.root}/{f}"))

    def before_compact(self, ed, written):
        """A model of the project's own that names a picture on a file the kit wrote (`written`) lets go of it (`compact_models` names
        it again, with every model on that file)."""
        for ident, m in self.models.items():
            if ident not in self.kit_ids and m["texture"] and m["file"] in written:
                ed.call("upsert_def", kind="models", merge=True, **{"def": {"id": ident, "texture": ""}})

    def after_compact(self, ed):
        """The project's own models' pictures as they were."""
        put = 0
        for ident, m in self.models.items():
            if ident in self.kit_ids:
                continue
            try:
                have = json.loads(ed.call("get_def", kind="models", id=ident))
            except (ValueError, SystemExit):
                continue
            if have.get("texture", "") != m["texture"]:
                ed.call("upsert_def", kind="models", merge=True, **{"def": {"id": ident, "texture": m["texture"]}})
                put += 1
        print(f"the project's own models name their pictures as they did ({put} put back)")

    def done(self):
        """The definitions files the kit doesn't write, as they were (call it after the last write through the editor); the snapshot
        file removed."""
        put = 0
        for f, b in self.defs.items():
            path = f"{self.root}/defs/{f}"
            if os.path.exists(path) and open(path, encoding="utf-8", newline="").read() != b:
                open(path, "w", encoding="utf-8", newline="").write(b)
                put += 1
        print(f"{put} definitions files the kit doesn't write put back as they were")
        path = snapshot_path(self.root)
        if os.path.exists(path):
            os.remove(path)


def snapshot_path(root):
    """Where `Keep` writes what it took of project `root`: the repository's `target/kit-keep/` (git-ignored, and outside the project, so
    no export or project file carries it), one file per project folder; beside the system's temporary files when the kit's sources are
    not in a repository."""
    repo = os.path.normpath(f"{HERE}/../../..")
    base = f"{repo}/target" if os.path.exists(f"{repo}/Cargo.toml") else tempfile.gettempdir()
    return f"{base}/kit-keep/{hashlib.sha256(os.path.realpath(root).encode()).hexdigest()[:16]}.json"


def wear_of(entry):
    """The style an item shows when worn, from its definition's text (None = nothing)."""
    ident = re.search(r'id: "([^"]+)"', entry).group(1)
    slot = re.search(r"slot: (?:Some\()?([A-Z][a-z]+)", entry)
    slot = slot.group(1) if slot else ""
    cat = re.search(r"category: Some\((Light|Medium|Heavy)\)", entry)
    if slot == "Cloak":
        return ident, "cloak"
    if slot == "Head":
        return ident, "helmet" if "helm" in ident else "hood" if "hood" in ident else None
    if slot not in ("Body", "Clothing"):
        return ident, None
    if "robe" in ident:
        return ident, "robe"
    if slot == "Clothing":
        return ident, "clothes"
    if "plate" in ident or "splint" in ident:
        return ident, "plate_armor"
    if re.search("mail|chain|scale", ident):
        return ident, "chain_mail"
    return ident, {"Light": "leather_armor", "Medium": "chain_mail", "Heavy": "plate_armor"}.get(cat.group(1) if cat else "", None)


def model_spec(name):
    """The model an item gets from a file of the kit's gear: its hold data, its size (half its
    longest side in voxels: world pixels) and hold style."""
    mesh, hold = gear.build(name)
    lo, hi = mesh.bounds()
    size = round(float(max(hi - lo)) / 2, 2)
    return dict(file=f"models/{name}.glb", grip=hold["grip"], axis=hold["axis"], front=hold["front"], size=size, hold=gear.HOLD.get(name, "Grip"))


def prop_spec(root, prop):
    """The model a furniture item gets: its prop's 3D model at about two thirds of its size,
    standing up, held at its middle (None: the prop has no 3D model)."""
    props = open(f"{root}/defs/props.ron").read()
    m = re.search(r'\(\n        id: "%s",(.*?)\n    \),' % re.escape(prop), props, re.S)
    model = m and re.search(r'(?m)^        model: "([^"]+)"', m.group(1))
    if not model:
        return None
    models = open(f"{root}/defs/models.ron").read()
    d = re.search(r'\(\n        id: "%s",(.*?)\n    \),' % re.escape(model.group(1)), models, re.S)
    if not d:
        return None
    file = re.search(r'file: "([^"]+)"', d.group(1)).group(1)
    height = float(re.search(r'height: ([\d.]+)', d.group(1)).group(1))
    j, _ = read_glb(f"{root}/{file}")
    prims = [p for mm in j["meshes"] for p in mm["primitives"]]
    lo = [min(j["accessors"][p["attributes"]["POSITION"]]["min"][k] for p in prims) for k in range(3)]
    hi = [max(j["accessors"][p["attributes"]["POSITION"]]["max"][k] for p in prims) for k in range(3)]
    ext = [h - l for h, l in zip(hi, lo)]
    size = round(height * max(ext) / max(ext[1], 1e-6) * 0.65, 1)
    grip = [round((lo[0] + hi[0]) / 2, 4), round(lo[1], 4), round((lo[2] + hi[2]) / 2, 4)]
    return dict(file=file, grip=grip, axis=[0.0, 1.0, 0.0], front=[0.0, 0.0, 1.0], size=size, hold="Grip")


def give_items(ed, root):
    """Every item of items.py the project has gets its model, unless it has that one already."""
    text = open(f"{root}/defs/items.ron").read()
    n = 0
    for entry in re.split(r"(?m)^(?=    \(\n        id: )", text)[1:]:
        ident = re.search(r'id: "([^"]+)"', entry).group(1)
        want = items.ITEMS.get(ident)
        if not want:
            continue
        spec = prop_spec(root, want[5:]) if want.startswith("prop:") else model_spec(want)
        if not spec:
            continue
        has = re.search(r'model: Some\(\(\s*file: "([^"]*)",(.*?)\n        \)\),', entry, re.S)
        if has and has.group(1) == spec["file"] and f"size: {spec['size']}" in has.group(2) and (spec["hold"] == "Grip" or f"hold: {spec['hold']}" in has.group(2)):
            continue
        # (A furniture item that has its prop's model keeps it as it is: the prop's model isn't the kit's, and its size may change
        # later (the chair's in "People at work as content", 2026-12-09) while the item keeps the size it was played with.)
        if has and has.group(1) == spec["file"] and want.startswith("prop:"):
            continue
        ed.call("upsert_def", kind="items", merge=True, **{"def": {"id": ident, "model": spec}})
        n += 1
    print(f"{n} items got their model")


def give_wares(ed):
    """The wares' props (`wares.py`): scenery drawn from the wares' models. A new one is made
    without a picture (*Render its pictures* in its tab, or the command `assets.render_prop ID`,
    gives it one from its model); one the project has keeps its picture and name."""
    n = 0
    for wid in wares.WARES:
        want = wares.prop(wid)
        try:
            have = json.loads(ed.call("get_def", kind="props", id=wid))
        except (ValueError, SystemExit):
            have = None
        if have is None:
            ed.call("upsert_def", kind="props", **{"def": dict(want, texture={"texture": "", "frame": 0})})
        else:
            want.pop("name")
            # (A field left out of the reply is its default: a stall's snap 0.)
            if all(have.get(k, 0 if k == "snap" else None) == v for k, v in want.items()):
                continue
            ed.call("upsert_def", kind="props", merge=True, **{"def": want})
        n += 1
    print(f"{n} wares props written")


def texts_of(root):
    """The definitions, maps and scripts of a project (not its saves): what may name a model or its file."""
    out = []
    for d, _, fs in os.walk(root):
        if os.sep + "saves" in d or d.endswith(os.sep + "models"):
            continue
        out += [open(os.path.join(d, f), errors="replace").read() for f in fs if f.endswith((".ron", ".rhai", ".json"))]
    return out


def prune(ed, root):
    """The kit's pieces the build no longer makes (renamed or retired: the build-named outfits the per-head ones replaced) go, with
    their files, when nothing of the project names them any more (a project's own figure that wears one keeps it, and so does a model of
    its own on the same file). A file of clips made in the editor is never one of them."""
    built = {os.path.basename(k)[:-4] for k in json.load(open(f"{HERE}/manifest.json"))["files"]}
    old = sorted(f[:-4] for f in os.listdir(f"{root}/models") if f.startswith("kit_") and f.endswith(".glb") and not f.endswith(byhand.MADE) and f[:-4] not in built)
    texts = texts_of(root)
    drawn = byhand.files_named(texts)
    n = 0
    for m in old:
        # (Its own definition names it once.)
        named = sum(t.count(f'"{m}"') for t in texts) - 1
        if named > 0 or drawn.get(f"models/{m}.glb", 0) > 1:
            continue
        try:
            ed.call("delete_def", kind="models", id=m, force=True)
        except SystemExit:
            pass
        path = f"{root}/models/{m}.glb"
        if os.path.exists(path):
            os.remove(path)
        n += 1
    print(f"removed {n} kit pieces the build no longer makes ({len(old) - n} still named, kept)")


def set_races(ed):
    """The races pointed at their bodies (`kit.RACE_BODIES`, `kit.RACE_BODY`: per sex the present body and its builds, `kit.race_bodies`);
    a body listed by hand (*Save as a new build* in the editor) stays after them."""
    races = ed.call("list_defs", kind="races")
    made = set(byhand.load()) | {m[0] for m in kit.everything()[0]} | set(kit.RETIRED)

    def exists(body):
        try:
            return bool(json.loads(ed.call("get_def", kind="models", id=body)))
        except (ValueError, SystemExit):
            return False
    for table, more in ((kit.RACE_BODIES, {"size": 1.0}), (kit.RACE_BODY, {})):
        for race, (m, f) in table.items():
            if not re.search(rf"(?m)^\W*{race}\b", races):
                continue
            have = json.loads(ed.call("get_def", kind="races", id=race))
            both = {k: byhand.bodies(kit.race_bodies(b), have.get(k, []), made, exists) for k, b in (("bodies_male", m), ("bodies_female", f))}
            ed.call("upsert_def", kind="races", merge=True, **{"def": {"id": race, **both, **more}})


def sha(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def apply_mesh(ed, root, built, keep):
    """`--mesh DIR`: the figures on mesh bodies `build.py --mesh --out DIR` built, without the rest of the kit: their files into the project,
    their definitions (the bodies, builds and cast replace the kit's of the same ids), the kit's pieces' `fits` as the kit has them now,
    and the files and definitions of what they replaced (DIR/gone.json) removed when nothing else names them. A file the project holds
    already as this build made it (the manifest's `sha256`, or as `compact_models` stored it, `stored`) is left as it is. Returns the
    files written."""
    defs = json.load(open(f"{built}/kit.json"))
    files = json.load(open(f"{HERE}/manifest.json"))["files"]
    written = set()
    for f in sorted(os.listdir(f"{built}/models")):
        facts = files.get(f"models/{f}", {})
        have = f"{root}/models/{f}"
        if facts and sha(f"{built}/models/{f}") == facts["sha256"] and os.path.exists(have) and sha(have) == facts.get("stored", facts["sha256"]):
            continue
        # (Never written into: the example's file may be a hard link to the starter library's.)
        shutil.copyfile(f"{built}/models/{f}", have + ".writing")
        os.replace(have + ".writing", have)
        written.add(f"models/{f}")
    print(f"{len(written)} files of figures on mesh bodies written ({len(os.listdir(f'{built}/models')) - len(written)} the project has as built)")
    # (the pieces first: a figure's definition names them; what was changed by hand on one is laid over it)
    before = byhand.load()
    made = set(before) | {d["id"] for d in defs}
    for d in sorted(defs, key=lambda d: "part" not in d):
        if "part" in d:
            d = dict(d, part=dict(d["part"], fits=keep.fits(d["id"], d["part"].get("fits", []))))
        try:
            d = byhand.merged(json.loads(ed.call("get_def", kind="models", id=d["id"])), before.get(d["id"]), d, made)
        except (ValueError, SystemExit):
            pass                # (the project has no such model yet)
        ed.call("upsert_def", kind="models", **{"def": d})
    print(f"{len(defs)} definitions of figures on mesh bodies and their pieces")
    # (the kit's pieces whose fits changed: those that no longer fit the figures on mesh bodies)
    n = 0
    for mid, _, d in kit.everything()[0]:
        if "part" not in d or "_mesh" in d:
            continue
        try:
            have = json.loads(ed.call("get_def", kind="models", id=mid))
        except (ValueError, SystemExit):
            continue
        want = keep.fits(mid, d["part"].get("fits", []))
        if have.get("part") and have["part"].get("fits", []) != want:
            have["part"]["fits"] = want
            ed.call("upsert_def", kind="models", **{"def": have})
            n += 1
    print(f"{n} kit pieces fit other figures now")
    gone = [os.path.basename(f)[:-4] for f in json.load(open(f"{built}/gone.json"))]
    texts = texts_of(root)
    drawn = byhand.files_named(texts)
    removed = 0
    for m in gone:
        # (a model of the project's own is still drawn from it)
        own = any(d["id"] == m for d in defs)
        if os.path.exists(f"{root}/models/{m}.glb") and drawn.get(f"models/{m}.glb", 0) > (0 if own else 1):
            print(f"kept {m}: another model is on its file")
            continue
        if os.path.exists(f"{root}/models/{m}.glb") and not any(d["id"] == m for d in defs):
            if sum(t.count(f'"{m}"') for t in texts) > 1:
                print(f"kept {m}: still named")
                continue
            try:
                ed.call("delete_def", kind="models", id=m, force=True)
            except SystemExit:
                pass
            os.remove(f"{root}/models/{m}.glb")
            removed += 1
        elif os.path.exists(f"{root}/models/{m}.glb"):
            os.remove(f"{root}/models/{m}.glb")
            removed += 1
    print(f"removed {removed} files of models the mesh bodies replaced")
    # (a race's bodies may be new ids: the half-orcs')
    set_races(ed)
    return written


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if "--mesh" in sys.argv:
        built = sys.argv[sys.argv.index("--mesh") + 1]
        args = [a for a in args if a != built]
        ed = Editor(args[0])
        root = re.search(r" at (.+?) \(engine build", ed.call("project_info")).group(1).strip()
        keep = Keep(root, json.load(open(f"{HERE}/manifest.json"))["files"])
        written = apply_mesh(ed, root, built, keep)
        compact(ed, keep, written)
        if "--library" in sys.argv:
            defs = json.load(open(f"{built}/kit.json"))
            print(ed.call("library_send", assets=[{"kind": "models", "id": d["id"]} for d in defs], replace=True)[:200])
        keep.done()
        return
    if not args:
        raise SystemExit(__doc__)
    ed = Editor(args[0])
    info = ed.call("project_info")
    root = re.search(r" at (.+?) \(engine build", info)
    # (what is not the kit's, as it is before: the kit's files are those of the manifest before the build and after it)
    # (with --no-build, what an earlier run took before its build when its reply broke off: it is still in a file)
    files = json.load(open(f"{HERE}/manifest.json"))["files"]
    keep = None
    if root and "--no-build" in sys.argv:
        keep = Keep.load(root.group(1).strip(), files)
    if root and not keep:
        keep = Keep(root.group(1).strip(), files)
    # The editor builds the kit itself and takes everything in one go (or only the gear).
    if "--no-build" in sys.argv:
        # (`kit_build` answers once the build is taken into the project. Should its reply break off, the build goes on in the
        # editor: wait for "Saved definitions" in the editor's log, then apply the rest with `--no-build`.)
        print("the kit was built before")
    else:
        try:
            # (waited for as long as the editor lets the build run, and a little more for taking it: what is not the kit's, `keep`, was
            # taken before it and is put back after)
            wait = int(os.environ.get("RUSTPG_KIT_TIMEOUT", 0) or 3600) + 600
            print((ed.call("kit_build", wait, ids=list(gear.GEAR)) if "--gear-only" in sys.argv else ed.call("kit_build", wait)).splitlines()[0][:240])
        except SystemExit as e:
            # (Nothing more now: the rest would be applied before the build is taken. The run with --no-build after it takes up what
            # `keep` took before the build: it is in a file.)
            raise SystemExit(f"{e}\nthe build may go on in the editor: wait for it to say 'Saved definitions', then run again with --no-build")
    kit_files = json.load(open(f"{HERE}/manifest.json"))["files"]
    if keep:
        keep.kit_files |= set(kit_files)
        keep.give_fits(ed)
    if "--build-only" in sys.argv:
        if keep:
            keep.done()
        return
    defs = [dict(id=m[0]) for m in kit.everything()[0]]
    give_wares(ed)
    if root and os.path.exists(f"{root.group(1).strip()}/defs/items.ron"):
        text = open(f"{root.group(1).strip()}/defs/items.ron").read()
        n = 0
        for entry in re.split(r"(?m)^(?=    \(\n        id: )", text)[1:]:
            ident, wear = wear_of(entry)
            has = re.search(r'(?m)^        wear: "([^"]*)"', entry)
            # The kit's own table decides; the rule only fills in items without a style.
            wear = kit.ITEM_WEAR.get(ident, None if has else wear)
            if wear and not (has and has.group(1) == wear):
                ed.call("upsert_def", kind="items", merge=True, **{"def": {"id": ident, "wear": wear}})
                n += 1
        print(f"{n} items show a style when worn")
    else:
        print("the project's folder wasn't found in project_info: items left as they are")
    if root:
        give_items(ed, root.group(1).strip())
    # What the kit replaced without a figure of the same id.
    # (Asked one by one: list_defs comes in pages.)
    for kind in ("characters", "models"):
        for ident in kit.RETIRED:
            try:
                json.loads(ed.call("get_def", kind=kind, id=ident))
            except (ValueError, SystemExit):
                continue
            try:
                ed.call("delete_def", kind=kind, id=ident, force=True)
                print(f"removed {kind[:-1]} {ident}")
            except SystemExit as e:
                print(f"left {kind[:-1]} {ident}: {e}")
    # The library's monsters and animals get their models (those the project has).
    chars = f"{root.group(1).strip()}/defs/characters.ron" if root else ""
    if os.path.exists(chars):
        n = 0
        wanted = {**kit.MONSTERS, **kit.MONSTER_CAST}
        for entry in re.split(r"(?m)^(?=    \(\n        id: )", open(chars).read())[1:]:
            ident = re.search(r'id: "([^"]+)"', entry).group(1)
            has = re.search(r'appearance: \(\s*model: "([^"]*)"', entry)
            # (A character on one of the demo figures, Meshy's models beside the kit, keeps it.)
            if ident in wanted and not (has and (has.group(1) == wanted[ident] or has.group(1).startswith("demo_"))):
                ed.call("upsert_def", kind="characters", merge=True, **{"def": {"id": ident, "appearance": {"model": wanted[ident]}}})
                n += 1
        print(f"{n} monsters and animals got their model")
    # A game carries the creatures it shows: with --used-creatures, those no character uses go
    # (the library keeps them all; `kit_build` brought every one).
    if "--used-creatures" in sys.argv and os.path.exists(chars):
        used = set(re.findall(r'model: "([^"]*)"', open(chars).read()))
        # (One changed by hand in the editor stays, and the file a model of the project's own is on.)
        models = {i: byhand.held(e) for i, e in entries(open(f"{root.group(1).strip()}/defs/models.ron").read())}
        table = byhand.load()
        used |= {m for m in kit.CREATURE_MODELS if m in models and m in table and byhand.changes(models[m], table[m])}
        gone = [m for m in kit.CREATURE_MODELS if m not in used]
        for m in gone:
            # (Gone already when applied before.)
            try:
                ed.call("delete_def", kind="models", id=m, force=True)
            except SystemExit:
                pass
        kept = {kit.CREATURE_MODELS[m]["file"] for m in kit.CREATURE_MODELS if m in used}
        kept |= {os.path.basename(h["file"])[:-4] for i, h in models.items() if i not in kit.CREATURE_MODELS}
        files = {c["file"] for c in kit.CREATURE_MODELS.values()} - kept
        for f in files:
            path = f"{root.group(1).strip()}/models/{f}.glb"
            if os.path.exists(path):
                os.remove(path)
        print(f"removed {len(gone)} creature models no character uses ({len(files)} files)")
    # A game carries the item models it shows: with --used-items, those no item uses go.
    if "--used-items" in sys.argv and root:
        text = open(f"{root.group(1).strip()}/defs/items.ron").read()
        used = set(re.findall(r'file: "models/([^"]*)\.glb"', text))
        gone = [f for f in gear.GEAR if f not in used and os.path.exists(f"{root.group(1).strip()}/models/{f}.glb")]
        for f in gone:
            os.remove(f"{root.group(1).strip()}/models/{f}.glb")
        print(f"removed {len(gone)} item model files no item uses")
    if root:
        prune(ed, root.group(1).strip())
    set_races(ed)
    # (`kit_build` wrote the kit's files: the project's own models on them let go of their pictures for compact_models, which names
    # them again; on a file it didn't write, one that names its picture beside it, as well)
    compact(ed, keep, set(kit_files))
    if "--library" in sys.argv:
        print(ed.call("library_send", assets=[{"kind": "models", "id": d["id"]} for d in defs], replace=True)[:200])
    if keep:
        keep.done()
    print("applied: once the example and the starter library both hold this build, `byhand.py DIR` notes it as the kit's last (sync.py --yes does)")


def compact(ed, keep=None, written=()):
    """The model files stored tightly (`compact_models`): the clips' keys the keys round them give again left out, rotations as 16-bit
    numbers, and a texture several files carry alike (an outfit's painted body in every build) one picture under models/textures that
    their definitions name (`texture`). The kit writes each file whole, with its picture inside; this runs after every build. What is
    not the kit's (`keep`) is left as it was."""
    if keep:
        keep.before_compact(ed, written)
    # (only the kit's files: the project's own stay as they are)
    print((ed.call("compact_models", files=keep.compacted()) if keep else ed.call("compact_models"))[:240])
    if keep:
        keep.after_compact(ed)
    # (The manifest says what the build made and, as `stored`, what the project holds after that: the test compares the files
    # with it. The starter library's and the example's files are the same bytes.)
    info = ed.call("project_info")
    root = re.search(r" at (.+?) \(engine build", info)
    if not root:
        return
    root = root.group(1).strip()
    path = f"{HERE}/manifest.json"
    manifest = json.load(open(path))
    n = 0
    for rel, facts in manifest["files"].items():
        f = f"{root}/{rel}"
        if not os.path.exists(f):
            continue
        got = hashlib.sha256(open(f, "rb").read()).hexdigest()
        if got != facts["sha256"]:
            n += facts.get("stored") != got
            facts["stored"] = got
        else:
            facts.pop("stored", None)
    # (written whole, beside and renamed: a run cut short leaves the manifest as it was)
    with open(path + ".part", "w") as out:
        json.dump(manifest, out, indent=1, sort_keys=True)
    os.replace(path + ".part", path)
    print(f"{n} files stored tightly noted in manifest.json")


if __name__ == "__main__":
    main()
