"""The command registry: every command run once through the window's script. The lines are the
ones tests/every_command.rs runs (read from that file, so a new command comes along), with its
places filled in for a map of this stage's own."""
import os, re

TEST = os.path.join(os.path.dirname(__file__), "..", "..", "..", "crates", "editor-core", "tests", "every_command.rs")

# Run by the words of another stage, or not in a window here, and why.
ELSEWHERE = {
    "file.close_project": "run here, last", "map.new": "run here (the walk map)", "map.level": "stage 04 (the Build tool's Level)",
    "map.hide": "run here", "map.show": "run here", "map.lock": "run here", "map.unlock": "run here",
    "packs.share": "stage 07 (the Share window)", "packs.install": "stage 07", "packs.get": "stage 07", "agent.start": "stage 03 and here",
    "assets.render_prop": "run here", "assets.render_icons": "run here", "assets.compact_models": "run here, last",
}

PLACES = {"item": "potion", "fx": "5", "fy": "5", "w2": "32", "h2": "22", "char": "e1", "char2": "e2", "chardef": "elder", "chardef2": "guard",
          "scatter": "forest", "structure": "cottage_small", "other_mat": "dirt", "third_mat": "sand", "water_mat": "water",
          "wall_thin": "wood_fence", "wall_thick": "stone_wall", "house": "cottage_red_small", "door": "room_door", "window": "window_plain",
          "seen_last": "6 6", "seen_door": "6.5 6.5", "link": "village transition_177 forest transition_68",
          "scenery": "barrel@14,3", "scenery_prop": "barrel", "row_prop": "wood_fence", "zone": "z3"}


def table(name):
    with open(TEST) as f:
        src = f.read()
    body = src[src.index(f"const {name}:"):]
    body = body[:body.index("\n];")]
    return [(a, b.replace('\\"', '"')) for a, b in re.findall(r'^\s*\("([a-z_.]+)", "((?:[^"\\]|\\.)*)"\),', body, re.M)]


def fill(line, places):
    def one(m):
        key, add = m.group(1), m.group(2)
        v = places.get(key)
        if v is None:
            return m.group(0)
        return str(int(v) + int(add)) if add else v
    return re.sub(r"\{([a-z_0-9]+)([+-]\d+)?\}", one, line)


def stage(t):
    project = t.example()
    make = t.editor(project, "walk-map")
    make.do("map.new walk 30 20 grass", "wait 1", "map.open walk", "wait 1")
    make.check("the walk map's things", ["map.place character villager 5 8", "map.place character elder 7 8", "map.zone Trigger 10 8 2 2", "map.scenery barrel 14 3", "wait 1", "status"], has=["(e1)", "(e2)"])
    make.do("file.save_all", "wait 1")
    make.run()
    ids = re.findall(r"\[cmd\] map\.zone[^\n]*\((z\d+)\)", make.output)
    places = dict(PLACES, zone=ids[0] if ids else PLACES["zone"])

    done = set()

    def session(name, lines, open_walk=True):
        s = t.editor(project, name, timeout=600)
        if open_walk:
            s.do("map.open walk", "wait 1")
        for command, line in lines:
            done.add(command)
            # (Where a click lands for the pieces the test works out from the project.)
            line = line.replace("window {window}", "window {window}").replace("map.take_wall {seen_last}", "map.take_wall 16.5 4.5")
            line = line.replace("map.walls {wall_thin} {fx} {fy} {fx+3} {fy}; map.take", "map.walls {wall_thin} 15 5 18 5; map.take")
            words = [fill(w.strip(), places) for w in line.split(";")]
            last = words[-1].split()[0]
            if "{char}" in line:
                words.insert(0, "map.open walk")
            # (A command that changes something is taken back, so the next starts from the same.)
            # (Some are run with nothing to work on, as in the test: they must say why.)
            refused = command in ("packs.look", "packs.source")
            s.check(command, words + ["wait 0.3"], match=rf"\[cmd\] {re.escape(last)}\b[^\n]*" + (": failed: " if refused else ""), hasnt=() if refused else ": failed:")
            if command in undone_names:
                s.do(*["edit.undo"] * (2 + len([w for w in words if not w.startswith("map.open")])), "map.open walk" if open_walk else "map.open village")
        s.run()
        return s

    undone, unchanged = table("UNDONE"), table("UNCHANGED")
    undone_names = {c for c, _ in undone}
    village = [(c, l) for c, l in undone if c.startswith("world.") or c in ("map.link", "map.delete_map")]
    defs = [(c, l) for c, l in undone if not c.startswith(("map.", "world."))]
    maps = [(c, l) for c, l in undone if c.startswith("map.") and (c, l) not in village]
    session("definitions", defs, open_walk=False)
    session("map-commands", maps)
    session("world-and-maps", village, open_walk=False)
    session("unchanged", [(c, l) for c, l in unchanged if c not in ("edit.undo", "edit.redo")])

    rest = t.editor(project, "rest", timeout=600)
    rest.do("map.open walk", "wait 1")
    for name, words in (("edit.undo and edit.redo", ["map.place character villager 9 9", "edit.undo", "edit.redo", "edit.undo"]),
                        ("map.hide, show, lock, unlock", ["map.hide e1", "map.show e1", "map.lock e1", "map.unlock e1"]),
                        ("assets.render_prop", ["assets.render_prop barrel", "wait 3"]), ("assets.render_icons", ["assets.render_icons potion bow", "wait 4"]),
                        ("agent.start and stop", ["agent.start 7755", "wait 1", "agent.stop"]), ("assets.compact_models", ["assets.compact_models", "wait 5"]),
                        ("file.close_project", ["file.save_all", "wait 1", "file.close_project", "wait 1"])):
        done.update(re.findall(r"[a-z]+\.[a-z_]+", name))
        rest.check(name, words, has="[cmd]", hasnt=": failed:")
    done.update(["edit.redo", "map.show", "map.lock", "map.unlock", "agent.stop", "map.new", "map.level", "packs.share", "packs.install", "packs.get"])
    rest.run()

    listed = {c for c, _ in undone + unchanged + table("NOT_RUN")}
    t.expect("every command of the test's lists was run or is run by another stage", not (listed - done), f"not run: {sorted(listed - done)}")
    t.expect("the lists were read", len(listed) > 100, f"only {len(listed)} commands read from {TEST}")
    t.note(f"{len(listed)} commands in the test's lists")
