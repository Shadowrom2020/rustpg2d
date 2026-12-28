"""Every kind of definition: its tab as cards and as a list, one definition opened, one field
changed, saved, undone (the files then as before)."""
import filecmp, os, shutil

# kind, an id of the example, the file of the kind, the field changed, its new value
KINDS = [
    ("texture", "cloud_shadows", "textures", "/frame_w", "96"),
    ("item", "potion", "items", "/name", '"Walk item"'),
    ("prop", "chest", "props", "/name", '"Walk prop"'),
    ("character", "elder", "characters", "/name", '"Walk character"'),
    ("sound", "chime", "sounds", "/volume", "0.35"),
    ("quest", "lost_cat", "quests", "/title", '"Walk quest"'),
    ("structure", "cottage", "structures", "/name", '"Walk structure"'),
    ("spell", "light", "spells", "/name", '"Walk spell"'),
    ("recipe", "brew_potion", "recipes", "/count", "3"),
    ("achievement", "first_blood", "achievements", "/name", '"Walk achievement"'),
    ("race", "human", "races", "/name", '"Walk race"'),
    ("model", "rig_quadruped", "models", "/name", '"Walk model"'),
    ("material", "grass", "materials", "/name", '"Walk material"'),
    ("scatter", "forest", "scatter", "/name", '"Walk scatter"'),
    ("font", None, "fonts", None, None),  # the example has no font definition
    ("skin", "wood", "skins", "/name", '"Walk skin"'),
    ("common_event", "quest_reward", "common_events", "/name", '"Walk common event"'),
    ("background", "acolyte", "backgrounds", "/name", '"Walk background"'),
    ("class", "bard", "classes", "/name", '"Walk class"'),
    ("disease", "rat_bite_fever", "diseases", "/name", '"Walk disease"'),
    ("cutscene", "intro", "cutscenes", "/name", '"Walk cutscene"'),
    ("animation", "slash", "animations", "/name", '"Walk animation"'),
    ("visual_script", "ansel_blessing", "visual_scripts", "/name", '"Walk visual"'),
    ("world_map", "emberbrook_region", "world_maps", "/name", '"Walk world"'),
    ("vehicle", "horse", "vehicles", "/name", '"Walk vehicle"'),
    ("feat", "alert", "feats", "/name", '"Walk feat"'),
    ("god", "solenna", "gods", "/name", '"Walk god"'),
]


def stage(t):
    proj = t.example()
    s = t.editor(proj, name="views", timeout=600)
    s.do("wait 2")
    for kind, ident, _file, _ptr, _value in KINDS:
        s.check(f"{kind}: the kind's tab", [f"tab kind:{kind}", "wait 1.5", "status"], has=f"focus=kind:{kind}")
        s.shot(f"{kind}-cards", 0.3)
        s.check(f"{kind}: as a list", ["clickon List", "wait 1", "labels List"], has='"List" (checked)')
        s.shot(f"{kind}-list", 0.3)
        s.do("clickon Pictures", "wait 0.3")
        if ident:
            s.check(f"{kind}: {ident} opened", [f"tab def:{kind}:{ident}", "wait 2", "status"], has=f"focus=def:{kind}:{ident}")
            s.shot(f"{kind}-def", 0.3)
        s.do(f"closetab kind:{kind}")
    for kind in ("item", "character", "spell", "sound"):
        s.check(f"{kind}: as a table", [f"tab kind:{kind}", "wait 1", "clickon Table", "wait 1.5", "labels Table"], has='"Table" (checked)')
        s.shot(f"{kind}-table", 0.3)
        s.do("clickon Pictures", "wait 0.3") if kind != "sound" else s.do("clickon List", "wait 0.3")
    s.check("no skill tab (skills are no definitions)", "tab kind:skill", has="no tab 'kind:skill'")
    s.run()

    # One field each, saved.
    e = t.editor(t.example("edit"), name="edit", timeout=600)
    e.do("wait 2")
    for kind, ident, _file, ptr, value in KINDS:
        if not ident:
            continue
        e.check(f"{kind}: {ptr} changed", [f"tab def:{kind}:{ident}", "wait 0.5", f"field {kind} {ident} {ptr} {value}"], has=f"{kind} {ident}{ptr} =")
    e.check("saved", ["file.save_all", "wait 2", "status"], has="dirty=false")
    e.check("nothing broke that the check sees", ["check.problems", "wait 1"], has="0 errors")
    e.run()
    defs = os.path.join(t.work.path, t.name, "edit", "defs")
    for kind, ident, file, _ptr, value in KINDS:
        if ident:
            with open(os.path.join(defs, f"{file}.ron"), errors="replace") as f:
                t.expect(f"{kind}: the change is in defs/{file}.ron", value.strip('"') in f.read(), "not in the file")

    # The same, then every step taken back and saved: the files hold what they held.
    base = t.example("base")
    b = t.editor(base, name="base")
    # (A save of an untouched project may write files in the editor's own form: one change and its
    # undo, saved, is the baseline.)
    b.do("wait 2", "meta.favorite item potion on", "edit.undo", "file.save_all", "wait 2")
    b.run()
    u = t.editor(t.example("undo"), name="undo", timeout=600)
    u.do("wait 2")
    changed = [k for k in KINDS if k[1]]
    for kind, ident, _file, ptr, value in changed:
        u.do(f"field {kind} {ident} {ptr} {value}", "wait 0.2")
    u.check("as many history steps as changes", "status", has=f"history={len(changed)}/0")
    u.do("file.save_all", "wait 1")
    u.do(*["edit.undo"] * len(changed))
    u.check("all taken back", "status", has=f"history=0/{len(changed)}")
    u.check("saved again", ["file.save_all", "wait 2", "status"], has="dirty=false")
    u.run()
    back = os.path.join(t.work.path, t.name, "undo", "defs")
    orig = os.path.join(t.work.path, t.name, "base", "defs")
    for kind, ident, file, _ptr, _value in changed:
        same = filecmp.cmp(os.path.join(back, f"{file}.ron"), os.path.join(orig, f"{file}.ron"), shallow=False)
        t.expect(f"{kind}: change + undo + save leaves defs/{file}.ron as it was", same, f"differs: {back}/{file}.ron vs {orig}/{file}.ron")
