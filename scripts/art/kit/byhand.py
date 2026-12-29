"""byhand.py DIR | --list [PROJECT]: what was changed by hand, in the editor, on the figures and pieces the kit built, and how a rebuild
keeps it.

The kit's scripts are the source of its figures; the editor lays a creator's changes over what they build: clips made there
(`models/<file>_made.glb`, in a model's `clip_files`) and the animations' clips (`clips`), pieces moved on their bone (`part.fitted`), a
figure's proportions (`bone_scales`), and builds saved as models of their own (listed by the pieces' `fits` and the races' bodies). A
definition says only what is so now, not who said it, so `built.json` beside this script keeps what the kit built last: per model its
`clip_files`, `clips` and `bone_scales`. Whatever differs from it was changed by hand.

- `byhand.py DIR` writes `built.json` from DIR/kit.json (a `build.py --out` folder; of a part of the kit, only those models change in it).
  Do it LAST, when the build is in both the example and the starter library: until then it says what the projects still hold.
  `sync.py --yes` does it by itself.
- `byhand.py --list [PROJECT]` says what was changed by hand in a project (the starter library).

`merged` lays a definition as it is over the one just built. The editor does the same when it takes a build (`kit_build`:
`crates/editor-core/src/kitmade.rs`); `byhand_cases.json` holds the cases both are tested with (`byhand_test.py`).
Only the standard library is used here, and `build.py` doesn't read this file: it takes no part in what is built."""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TABLE = f"{HERE}/built.json"
MADE = "_made.glb"
# What of a definition is kept in the table, besides the file.
KEPT = ("clip_files", "clips", "bone_scales")


def plain(v):
    """`v` with its numbers as a definition holds them (32-bit: 0.9199999999999999 is 0.92 there), a whole one the same as `12` and `12.0`."""
    if isinstance(v, dict):
        return {k: plain(x) for k, x in v.items() if x is not None and x is not False}
    if isinstance(v, (list, tuple)):
        return [plain(x) for x in v]
    if isinstance(v, float):
        v = round(v, 6)
        return int(v) if v == int(v) else v
    return v


# ---------------------------------------------------------------- the table

def load(path=TABLE):
    """{model id: {file, clip_files, clips, bone_scales}} of what the kit built last."""
    t = json.load(open(path, encoding="utf-8"))
    return {i: dict(file=m.get("file", f"models/{i}.glb"), clip_files=m.get("clip_files", []), clips=t["clips"][m["clips"]] if "clips" in m else [],
                    bone_scales=m.get("bone_scales", [])) for i, m in t["models"].items()}


def write(models, sources, path=TABLE):
    """`models` (as `load` gives them) into the table, a model a line; lists of clips that are alike are written once."""
    lists, rows = [], []
    for i, m in sorted(models.items()):
        row = {} if m["file"] == f"models/{i}.glb" else {"file": m["file"]}
        row.update({k: plain(m[k]) for k in ("clip_files", "bone_scales") if m[k]})
        if m["clips"]:
            c = plain(m["clips"])
            if c not in lists:
                lists.append(c)
            row["clips"] = lists.index(c)
        rows.append(f"  {json.dumps(i)}: {json.dumps(row)}")
    text = '{\n "sources": %s,\n "clips": [\n%s\n ],\n "models": {\n%s\n }\n}\n' % (
        json.dumps(sources), ",\n".join("  [\n" + ",\n".join(f"   {json.dumps(c)}" for c in l) + "\n  ]" for l in lists), ",\n".join(rows))
    with open(path + ".part", "w", encoding="utf-8") as out:
        out.write(text)
    os.replace(path + ".part", path)


def note(built, whole, path=TABLE, sources=None):
    """The table brought up to what `built`/kit.json holds; `whole`: the build was the whole kit, so what it lacks is no longer the kit's."""
    defs = json.load(open(f"{built}/kit.json", encoding="utf-8"))
    models = {} if whole or not os.path.exists(path) else load(path)
    models.update({d["id"]: dict(file=d["file"], **{k: d.get(k) or [] for k in KEPT}) for d in defs})
    write(models, sources or json.load(open(f"{HERE}/manifest.json"))["sources"], path)
    return len(defs)


# ---------------------------------------------------------------- laying what was made by hand over a build

def by_anim(clips):
    return {c["anim"]: c for c in reversed(clips)}


def merged(was, base, fresh, kit_ids):
    """The definition `fresh` a build just made, with what was changed by hand in the one the project holds (`was`) laid over it. `base`:
    what the kit built the last time (the table's entry; None: it doesn't know the model, then only what is surely the editor's stays).
    `kit_ids`: the models the kit makes, now or the last time; other bodies a piece fits are the project's own."""
    out = dict(fresh)
    files = fresh.get("clip_files") or []
    old = base["clip_files"] if base else [f for f in was.get("clip_files", []) if not f.endswith(MADE)]
    files = files + [f for f in was.get("clip_files", []) if f not in files and f not in old]
    if files:
        out["clip_files"] = files
    have, new = was.get("clips", []), fresh.get("clips") or []
    # (Without a base: a clip kept as made is the editor's, the kit never says it.)
    old = base["clips"] if base else [c for c in have if not c.get("as_made")]
    if plain(new) == plain(old):
        clips = have                # (the order too)
    else:
        w, b, n = by_anim(have), by_anim(old), by_anim(new)
        by_hand = {a for a in (*w, *b) if plain(w.get(a)) != plain(b.get(a))}
        clips = [w.get(a) if a in by_hand else c for a, c in ((c["anim"], c) for c in new)] + [c for c in have if c["anim"] in by_hand and c["anim"] not in n]
        clips = [c for c in clips if c]
    out.pop("clips", None)
    if clips:
        out["clips"] = clips
    if base and plain(was.get("bone_scales", [])) != plain(base["bone_scales"]):
        out.pop("bone_scales", None)
        if was.get("bone_scales"):
            out["bone_scales"] = was["bone_scales"]
    if fresh.get("part") and was.get("part"):
        part = dict(fresh["part"])
        if was["part"].get("fitted"):
            part["fitted"] = was["part"]["fitted"]
        fits = part.get("fits", [])
        own = [f for f in was["part"].get("fits", []) if f not in kit_ids and f not in fits]
        # (A piece that fits every figure lists none.)
        if fits and own:
            part["fits"] = fits + own
        out["part"] = part
    return out


def bodies(want, have, kit_ids, exists):
    """A race's bodies: the kit's (`want`), then those listed by hand (`have`) the kit doesn't make and the project still has."""
    return want + [b for b in have if b not in want and b not in kit_ids and exists(b)]


def files_named(texts):
    """How often each model file is named in the definitions, maps and scripts `texts`: one a model still draws is not removed."""
    n = {}
    for t in texts:
        for f in re.findall(r'"(models/[^"]+\.glb)"', t):
            n[f] = n.get(f, 0) + 1
    return n


# ---------------------------------------------------------------- what a project holds, read from its definitions file

def _fields(block):
    """`anim: "walk", fps: 12.0, …` of one entry of a list as a dict."""
    out = {}
    for k, v in re.findall(r"(?m)^\s*(\w+): (.+?),$", block):
        v = re.sub(r"^Some\((.*)\)$", r"\1", v)
        out[k] = v[1:-1] if v.startswith('"') else v == "true" if v in ("true", "false") else float(v)
    return out


def _list(entry, name):
    """The entries of list `name` of a model's definition (its top level)."""
    m = re.search(rf"(?ms)^        {name}: \[\n(.*?)^        \],", entry)
    return [_fields(b) for b in re.findall(r"(?ms)^            \(\n(.*?)^            \)", m.group(1))] if m else []


def held(entry):
    """What of a model's definition (its text in models.ron) the editor's workshop changes."""
    files = re.search(r"(?ms)^        clip_files: \[\n(.*?)^        \],", entry)
    fits = re.search(r"fitted: \[(.*?)\n            \],", entry, re.S)
    return dict(file=re.search(r'(?m)^        file: "([^"]*)"', entry).group(1), clip_files=re.findall(r'"([^"]+)"', files.group(1)) if files else [],
                clips=_list(entry, "clips"), bone_scales=_list(entry, "bone_scales"), fitted=len(re.findall(r"(?m)^                \($", fits.group(1))) if fits else 0)


def entries(text):
    return {re.search(r'id: "([^"]+)"', e).group(1): e for e in re.split(r"(?m)^(?=    \(\n        id: )", text)[1:]}


def changes(have, base):
    """What was changed by hand on a model (`held` of it, the table's entry), in words; empty: nothing."""
    out = []
    files = [f for f in have["clip_files"] if f not in base["clip_files"]]
    if files:
        out.append("clips in " + ", ".join(files))
    w, b = by_anim(have["clips"]), by_anim(base["clips"])
    anims = [a for a in dict.fromkeys((*b, *w)) if plain(w.get(a)) != plain(b.get(a))]
    if anims:
        out.append("clips set for " + ", ".join(anims))
    if plain(have["bone_scales"]) != plain(base["bone_scales"]):
        out.append("its proportions")
    if have["fitted"]:
        out.append(f"moved on its bone ({have['fitted']})")
    return out


def by_hand(project, table=None):
    """[(model id, what)] of every kit model of `project` changed by hand, then the builds of its own on the kit's files."""
    table = table or load()
    have = models_of(project)
    out = [(i, "; ".join(c)) for i, h in have.items() if i in table for c in [changes(h, table[i])] if c]
    files = {m["file"] for m in table.values()}
    return out + [(i, f"a model of its own on {h['file']}") for i, h in have.items() if i not in table and h["file"] in files]


def models_of(project):
    return {i: held(e) for i, e in entries(open(f"{project}/defs/models.ron", encoding="utf-8").read()).items()}


def named(project, ident):
    """How often a project's models and races name `ident` (the pieces that fit it, the races that offer it)."""
    files = [f"{project}/defs/{f}.ron" for f in ("models", "races")]
    return sum(open(f, encoding="utf-8").read().count(f'"{ident}"') for f in files if os.path.exists(f))


def lost(before, after, table=None):
    """{model id: what} of what was changed by hand in project `before` and is not so in `after` (its copy a build was applied to)."""
    table, was, now = table or load(), models_of(before), models_of(after)
    out = {}
    for i, _ in by_hand(before, table):
        w, n, gone = was[i], now.get(i), []
        if n is None:
            gone = ["the model"]
        elif i not in table:
            gone = [k for k in KEPT if plain(w[k]) != plain(n[k])] + (["a piece or a race that named it"] if named(after, i) < named(before, i) else [])
        else:
            base = table[i]
            gone = [f for f in w["clip_files"] if f not in base["clip_files"] and f not in n["clip_files"]]
            a, b, c = by_anim(w["clips"]), by_anim(base["clips"]), by_anim(n["clips"])
            gone += [f"the clip of {k}" for k in dict.fromkeys((*a, *b)) if plain(a.get(k)) != plain(b.get(k)) and plain(c.get(k)) != plain(a.get(k))]
            gone += ["its proportions"] if plain(w["bone_scales"]) != plain(base["bone_scales"]) and plain(n["bone_scales"]) != plain(w["bone_scales"]) else []
            gone += ["how it is moved on its bone"] if n["fitted"] < w["fitted"] else []
        if gone:
            out[i] = ", ".join(gone)
    for f in sorted(os.listdir(f"{before}/models")):
        if f.endswith(MADE) and not os.path.exists(f"{after}/models/{f}"):
            out[f"models/{f}"] = "the file"
    return out


def main():
    args = sys.argv[1:]
    if args[:1] == ["--list"]:
        project = args[1] if len(args) > 1 else os.path.normpath(f"{HERE}/../../../assets/starter_library")
        found = by_hand(project)
        for i, what in found:
            print(f"{i}: {what}")
        print(f"{len(found)} models changed by hand in the editor; a rebuild keeps that")
        return
    if len(args) != 1 or args[0].startswith("-"):
        raise SystemExit(__doc__)
    manifest = json.load(open(f"{HERE}/manifest.json"))
    models = {f for f, v in manifest["files"].items() if f.endswith(".glb")}
    whole = models <= {f"models/{f}" for f in os.listdir(f"{args[0]}/models")}
    print(f"{note(args[0], whole)} models of {'the whole kit' if whole else 'a part of the kit'} noted in {TABLE}")


if __name__ == "__main__":
    main()
