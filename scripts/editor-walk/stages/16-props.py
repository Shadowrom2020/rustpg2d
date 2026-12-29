"""A prop's workshop on the 3D view: a chest's hitbox by its handles, by numbers and in the form, its derived use spot, its states stepped through; a lamp's
light dragged by day and in the dark; a chair's use spot and the way it looks, a workstation's work spot; a tower of the castle ruins made smaller by a drag and
a freely placed barrel's anchor. Then the game itself: the tower blocks as far as its new hitbox and no further, and the lamp shines from its new place."""
import os, re, subprocess


def marks(output):
    """Where the marks were said to be, by their names for scripts, last answer."""
    line = [l for l in output.splitlines() if l.startswith("[prop] ") and " view=any " in l][-1]
    return {m: (int(x), int(y)) for m, x, y in re.findall(r" ([a-z]+)@(-?\d+),(-?\d+)", line)}


def game(t, proj, name, words, *args):
    """The game started on `proj` with `words`; what it printed."""
    env = t.work.env(t.name)
    env.update(RUSTPG_AUTOPLAY="; ".join(["wait 1.5"] + words + ["quit"]), RUSTPG_OFFSCREEN="1280x720")
    p = subprocess.run([os.path.join(os.environ["BIN"], "rustpg-game") if os.environ.get("BIN") else os.path.join(os.path.dirname(__file__), "../../../target/debug/rustpg-game"), proj, "--no-title", *args], env=env, capture_output=True, text=True, timeout=180)
    with open(os.path.join(t.logs, name + ".log"), "w") as f:
        f.write(p.stdout + p.stderr)
    t.expect(f"{name}: the game runs and quits", p.returncode == 0, f"exit {p.returncode}")
    return p.stdout


def tiles(output):
    return [(int(x), int(y)) for x, y in re.findall(r" tile=\((-?\d+),(-?\d+)\)", output)]


def east(t, proj, name, y):
    """How far east (the tile's column) the hero comes from x 528 along the line `y` in three seconds."""
    return tiles(game(t, proj, name, ["hold right+down 3", "status"], "--map", "proof", "--pos", f"528,{y}"))[-1][0]


def stage(t):
    proj = t.example()
    ask = t.editor(proj, "where")
    # (Where the marks are in each view; the drags below begin there. Scrolled down: the page is cut off by the Problems panel.)
    down = ["wait 2.5", "hover 900 130", "wheel -300", "wait 0.8"]
    views = [("chest", "chest", ["prop view turn 0 90"]), ("lamp", "street_lamp", ["prop view turn 0 0"]), ("chair", "chair", ["prop view turn 0 90"]), ("tower", "ruin_tower", ["prop view turn 0 90"])]
    for _, id, words in views:
        ask.check(f"{id} is seen from any side", [f"tab def:prop:{id}", *down, *words, "wait 0.6", "prop"], has=[" view=any ", " anchor=0,", " e@", " ne@"])
    ask.check("the marks are controls with names", ["where Hitbox: east side", "where Hitbox: north-east corner", "where Anchor", "where Model height"], has=['Button "Hitbox: east side"', 'Button "Hitbox: north-east corner"', '"Anchor"', '"Model height"'], hasnt="no control")
    ask.run()
    at = {name: marks(ask.segments[f"{id} is seen from any side"]) for name, id, _ in views}
    if not t.expect("every mark is there", all("e" in m and "ne" in m for m in at.values()) and "light" in at["lamp"] and "usespot" in at["chair"], str(at)):
        return

    def drag(view, mark, dx, dy, word="drag"):
        x, y = at[view][mark]
        return f"{word} {x} {y} {x + dx} {y + dy}"

    s = t.editor(proj, "chest")
    s.do("tab def:prop:chest", "wait 2.5")
    s.check("the game's picture is a click away", ["clickon In the game", "wait 0.6", "prop", "clickon From any side", "wait 0.4", "prop"], has=[" view=game ", " nw@", " view=any "])
    s.do(*down)
    s.shot("1-chest")
    s.check("used from beside it: not a field", ["where Not a field of this prop"], has="Not a field of this prop: the hero uses it from any free tile beside it")
    s.do("prop view turn 0 90", "wait 0.5")
    s.check("a side dragged: wider on both sides", [drag("chest", "e", 40, 15, "draghold"), "wait 0.4", "prop"], match=r"hitbox=(3[2-9]|[4-9]\d)x16 .* dragged=e")
    s.shot("2-chest-side-held")
    s.check("one step", ["dragrelease", "wait 0.4", "edit.undo", "wait 0.3", "prop"], has=" hitbox=28x16 ", hasnt="dragged=")
    s.check("a corner both ways", [drag("chest", "se", 30, 30), "wait 0.4", "prop", "edit.undo", "wait 0.3"], match=r"hitbox=(3[2-9]|[4-9]\d)x(2\d|[3-9]\d) ")
    s.check("by words, and the form shows the same", ["prop view hitbox 40 24", "wait 0.4", "prop", "labels Hitbox"], has=" hitbox=40x24 ")
    s.check("a field of the form is seen in the view", ["field prop chest /hitbox [36.0, 20.0]", "wait 0.4", "prop"], has=" hitbox=36x20 ")
    s.check("a drag by the mark's name", ["prop view drag w 4", "wait 0.3", "prop"], has=" hitbox=44x20 ")
    s.check("its states stepped through", ["prop view state open", "prop view turn 45 35", "wait 1.5", "prop"], has=[" state=open ", " model=chest_open_3d "])
    s.shot("3-chest-open")
    s.check("a state it hasn't got is said", ["prop view state broken_up"], has="it has no state")
    s.check("a model's anchor is derived", ["prop view anchor 4 4"], has="follows from the hitbox")
    s.run()

    s = t.editor(proj, "spots")
    s.do("tab def:prop:chair", *down, "prop view turn 0 90", "wait 0.5")
    s.check("a use spot dragged on the ground", [drag("chair", "usespot", 30, 30), "wait 0.4", "prop", "edit.undo", "wait 0.3"], match=r" spot=[1-9][\d.]*,[1-9]")
    s.check("the way they look", ["prop view usespot 0 -4 left", "wait 0.4", "prop"], has=[" spot=0,-4 ", " uselooks=left"])
    s.shot("4-chair")
    s.check("a work spot", ["tab def:prop:anvil", *down, "prop", "prop view drag workspot 6 0", "wait 0.4", "prop"], has=[" workspot=", " worklooks="])
    s.shot("5-anvil")
    s.check("a barrel is placed anywhere", ["tab def:prop:barrel", *down, "where The middle of the hitbox"], has="placed anywhere, turned by any angle")
    s.shot("6-barrel-anchor")
    s.run()

    # A map of its own to walk on: the tower in its middle, a lamp away from it.
    s = t.editor(proj, "changed")
    s.do("map.new proof 40 30 grass", "wait 0.5", "map.place prop ruin_tower 20 14", "map.place prop street_lamp 8 10", "map.settings /lighting/mode Outdoor", "map.settings /lighting/darkness 0.95", "wait 0.5", "file.save_all", "wait 1")
    s.run()
    # (The tower stands on x 19 to 21, y 11 to 14 or so: walked against from the west. Right and down together go east.)
    walk = ["hold right+down 6", "status"]
    before = game(t, proj, "game-before", walk + ["shot " + os.path.join(t.pictures, "8-game-before.png")], "--map", "proof", "--pos", f"{12 * 32 + 16},{13 * 32 + 16}")
    rows = [392, 400, 408, 448, 456, 520, 524]
    was_in_the_way = [y for y in rows if east(t, proj, f"game-before-{y}", y) < 25]
    night = ["settime 23", "wait 1"]
    game(t, proj, "game-lamp-before", night + ["shot " + os.path.join(t.pictures, "9-lamp-before.png")], "--map", "proof", "--pos", f"{8 * 32 + 16},{14 * 32 + 16}")

    s = t.editor(proj, "lamp-and-tower")
    s.do("tab def:prop:street_lamp", *down, "prop view turn 0 0", "wait 0.5")
    s.check("a light dragged up and to the side", [drag("lamp", "light", 40, -30, "draghold"), "wait 0.4", "prop"], match=r" lightat=[1-9]\d*,-[4-9]\d .* dragged=light")
    s.shot("7-lamp-light-held")
    s.check("one step", ["dragrelease", "wait 0.4", "edit.undo", "wait 0.3", "prop"], match=r" lightat=0,-39\.6")
    s.check("place and reach by words", ["prop view light 64 -40 2.5", "prop view turn 45 35", "prop dark on", "wait 0.6", "prop"], has=[" light=2.5 lightat=64,-40 ", " dark=true "])
    s.shot("7-lamp-in-the-dark")
    s.do("tab def:prop:ruin_tower", *down)
    s.shot("7-tower-as-it-was")
    s.do("prop view turn 0 90", "wait 0.5")
    x, y = at["tower"]["ne"]
    sx, sy = at["tower"]["sw"]
    # (From the corner to a quarter of the way to the opposite one: half as wide and deep.)
    s.check("the tower's hitbox made smaller by a corner", [f"drag {x} {y} {x + (sx - x) // 4} {y + (sy - y) // 4}", "wait 0.4", "prop"], match=r" hitbox=(5[2-9]|6[0-4])x(5[2-9]|6[0-4]) ")
    s.do("prop view turn 45 35", "wait 0.5")
    s.shot("7-tower-smaller")
    s.do("file.save_all", "wait 1")
    s.run()
    with open(os.path.join(proj, "defs", "props.ron")) as f:
        part = f.read().split('id: "ruin_tower"')[1]
    box = [float(v) for v in re.search(r"hitbox: \(([\d.]+), ([\d.]+)\)", part).groups()]
    after = game(t, proj, "game-after", walk + ["shot " + os.path.join(t.pictures, "8-game-after.png")], "--map", "proof", "--pos", f"{12 * 32 + 16},{13 * 32 + 16}")
    a, b = tiles(before), tiles(after)
    t.expect("the smaller tower is walked past where the large one was", bool(a and b) and a[-1][0] == 18 and b[-1][0] > 30, f"stopped at {a} before and {b} after, hitbox {box}")
    # To the pixel: its front edge lies on y 512, so it was in the way from 400 on and is from 456 on (56 px less), and south of it nothing changed.
    large, small = was_in_the_way, [y for y in rows if east(t, proj, f"game-after-{y}", y) < 25]
    t.expect("before: in the way over all its depth", large == [400, 408, 448, 456, 520], f"in the way on y {large} of {rows}")
    t.expect("after: in the way over the new depth only", small == [456, 520], f"in the way on y {small} of {rows}, hitbox {box}")
    t.note(f"walking east past the tower: in the way on y {large} before, on y {small} after, of {rows} (hitbox 112 x 112, then {box})")
    game(t, proj, "game-lamp-after", night + ["shot " + os.path.join(t.pictures, "9-lamp-after.png")], "--map", "proof", "--pos", f"{8 * 32 + 16},{14 * 32 + 16}")
