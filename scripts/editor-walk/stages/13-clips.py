"""Clips made in the model workshop's 3D view: turned, zoomed and panned, a bone picked by a click, a clip begun, posed by the
gimbal (its rings and arrows dragged and by words, local and parent axes, undone) and by numbers, keyed, a pose copied and pasted mirrored, single changes undone and redone (keys over the view, buttons),
saved, given to an animation, the save undone and redone in the history; the wolf's foreleg the same way; a hand and a paw dragged,
the limb after them; the files looked at; a clip kept as made or turned; a gap in what the model lacks made, saved and gone; the wolf's
attack carried over to the cow, a pair of bones set wrong and put right, its head raised through the whole clip; clips carried from a
model of the asset library and from files on the disk; the hero with a crossbow in hand."""
import json, math, os, re, shutil, struct

from walk import ROOT


def clips_of(path):
    """The names of the animations in a .glb and, for each, the nodes with keys."""
    with open(path, "rb") as f:
        b = f.read()
    g = json.loads(b[20:20 + struct.unpack("<I", b[12:16])[0]])
    return {a["name"]: {g["nodes"][c["target"]["node"]]["name"] for c in a["channels"]} for a in g.get("animations", [])}


def made_of(proj, model):
    """What `model` has of clips made in the editor: its file of them, their names, the animations that play one of them."""
    with open(os.path.join(proj, "defs", "models.ron")) as f:
        defs = f.read()
    own = defs[defs.index(f'\n        id: "{model}",'):]
    own = own[:own.index("\n    ),")]
    file = os.path.join(proj, re.search(r'file: "([^"]+)\.glb"', own).group(1) + "_made.glb")
    names = list(clips_of(file)) if os.path.isfile(file) else []
    return file, names, [a for a, c in re.findall(r'anim: "([^"]+)",\s+clip: "([^"]+)"', own) if c in names]


def same_file(defs, file, made):
    """Whether exactly the models drawn from `file` list `made`; what is said when not."""
    own = {re.search(r'\n        id: "([^"]+)"', b).group(1): b for b in defs.split("\n    ),") if '\n        id: "' in b}
    of = {m for m, b in own.items() if f'\n        file: "{file}"' in b}
    has = {m for m, b in own.items() if f'"{made}"' in b}
    return len(of) > 1 and of == has, f"drawn from it: {sorted(of)}; listing it: {sorted(has)}"


def let_go(proj, model):
    """Script words that take `model`'s file of made clips, and what plays a clip of it, off the other models drawn from
    `model`'s file: a clip they play can't be deleted."""
    file, names, _ = made_of(proj, model)
    with open(os.path.join(proj, "defs", "models.ron")) as f:
        own = {re.search(r'\n        id: "([^"]+)"', b).group(1): b for b in f.read().split("\n    ),") if '\n        id: "' in b}
    made = os.path.relpath(file, proj)
    drawn = own[model][own[model].index('\n        file: "'):].split("\n")[1]
    words = []
    for other, b in own.items():
        if other == model or drawn not in b.split("\n") or f'"{made}"' not in b:
            continue
        files = [f for f in re.findall(r'"([^"]+)"', re.search(r"\n        clip_files: \[(.*?)\]", b, re.S).group(1)) if f != made]
        clips = []
        for entry in re.findall(r"\n            \((.*?)\n            \),", re.search(r"\n        clips: \[(.*?)\n        \]", b, re.S).group(1), re.S):
            c = {k: json.loads(re.sub(r"^Some\((.*)\)$", r"\1", v)) for k, v in re.findall(r"(\w+): (.+),", entry)}
            if c["clip"] not in names:
                clips.append(c)
        words += [f"field model {other} /{k} {json.dumps(v, separators=(',', ':'))}" for k, v in (("clip_files", files), ("clips", clips))]
    return words


def places(output, *names):
    """Where the bones and the key asked for were said to be (`model boneat`, `model keyat`: the last answer of each)."""
    found = {n: re.findall(rf"\[model\] {re.escape(n)}@(-?\d+),(-?\d+)", output) for n in names}
    return {n: tuple(map(int, p[-1])) for n, p in found.items() if p}


def handles(output):
    """Where the gimbal's handles were said to be (`where Turn about`, `where Move along`): the middle of each letter, last answer."""
    return {n: (int(x), int(y)) for x, y, n in re.findall(r'\[where\] (-?\d+),(-?\d+) \S+ Button "((?:Turn about|Move along) [XYZ])"', output)}


def round_(c, p, degrees):
    """`p` turned round `c` in the window, clockwise."""
    a = math.radians(degrees)
    dx, dy = p[0] - c[0], p[1] - c[1]
    return round(c[0] + dx * math.cos(a) - dy * math.sin(a)), round(c[1] + dx * math.sin(a) + dy * math.cos(a))


FRONT = ["model turn 0 0", "model zoom 1", "wait 0.3"]


def stage(t):
    proj = t.example()
    hero = ["tab def:model:hero", "wait 3"]
    # The example's hero and cow got made clips of their own (the weapons' poses, the wolf's attack and flinch): taken off this copy by the
    # editor's words, so that there are gaps to list and to close, and a file of made clips that this stage begins.
    gaps = t.editor(proj, "gaps")
    had = {m: made_of(proj, m) for m in ("hero", "cow")}
    for m, (_, names, anims) in had.items():
        # The other models of the same file play the made clips too, which keeps them from being deleted: they let go of them first
        # (`field`, the script's word for a definition's field: the workshop has none that takes a file of clips off a model).
        words = [*let_go(proj, m), f"tab def:model:{m}", "wait 3", *(f"model play {a} -" for a in anims), *(f"model deleteclip {n}" for n in names)]
        gaps.check(f"{m}: its made clips are deleted, none refused", words, hasnt=["is played by", "failed"])
        gaps.check(f"{m}: its made clips taken away leave gaps", ["wait 0.4", "model"], hasnt=[" kept=[", "=wolf_", "failed"], match=r" lacks=[1-9]")
    gaps.do("file.save_all", "wait 0.5")
    gaps.run()
    if not t.expect("the copy has no made clips to begin with", all(made_of(proj, m)[1:] == ([], []) and not os.path.isfile(f) for m, (f, _, _) in had.items()), f"{had}"):
        return
    # Where things are: the window is always as large, so a second start finds them there again.
    ask = t.editor(proj, "where")
    ask.do(*hero, *FRONT, "model newclip salute", "model bone RightArm", "wait 0.5", "model boneat RightArm", "model boneat Head", "model boneat Hips", "model boneat RightHand")
    ask.check("a new clip has a key of every bone at its start", "model", has=[" clip=salute at=0.00/1.00 ", " edit=salute ", " undo=0 redo=0 unsaved"])
    ask.do("model time 0.25", "wait 0.3", "where Turn about", "model bone RightForeArm", "model turn -50 25", "wait 0.4", "model boneat RightForeArm", "where Turn about", "where Move along", "model discardclip")
    ask.run()
    at = places(ask.output, "RightArm", "Head", "Hips", "RightHand", "RightForeArm")
    if not t.expect("the bones say where they are drawn", len(at) == 5, f"{at}"):
        return
    arm, elbow = (handles(part) for part in ask.output.split("bone=RightForeArm", 1))
    if not t.expect("the gimbal's handles are controls with names", "Turn about Z" in arm and len(elbow) == 6, f"{arm} {elbow}"):
        return
    (ax, ay), (hx, hy), (px, py) = at["RightArm"], at["Head"], at["Hips"]
    hand = at["RightHand"]
    side = (px + 150, py + 60)

    s = t.editor(proj, "salute")
    s.do(*hero)
    s.check("the 3D view opens as the game sees the model", "model", has="seen=-45,30x1 bone=- clip=- ")
    s.check("a drag turns the view", [f"drag {side[0]} {side[1]} {side[0] - 90} {side[1] + 20}", "wait 0.3", "model"], match=r"seen=(?!-45,30x)-?\d+,\d+x1 bone=-")
    s.check("the wheel zooms", [f"hover {side[0]} {side[1]}", "wheel 200", "wait 0.4", "model"], match=r"seen=-?\d+,\d+x(1\.[1-9]|[2-9])")
    s.check("panned", ["model pan 0.3 0.2", "model"], has="pan=0.30,0.20")
    s.shot("1-turned-zoomed-panned")
    s.check("As the game sees it goes back", ["clickon As the game sees it", "wait 0.3", "model"], has="seen=-45,30x1 bone=-")
    s.check("a click picks the bone under it", [*FRONT, f"click {ax} {ay}", "wait 0.3", "model"], has="bone=RightArm")
    s.do("clickon Its name", "type salute", "clickon New clip", "wait 0.5")
    s.check("New clip begins one", "model", has=[" clip=salute at=0.00/1.00 ", " edit=salute ", " undo=0 redo=0 unsaved"])
    # The ring about Z dragged the way of the clock round the shoulder: the arm goes up with it.
    (rx, ry), (tx, ty) = arm["Turn about Z"], round_((ax, ay), arm["Turn about Z"], 75)
    s.check("a drag on a ring of the gimbal turns the bone, not the view", ["model time 0.25", "wait 0.3", f"drag {rx} {ry} {tx} {ty}", "wait 0.4", "model"], has=["seen=0,0x1 ", " undo=1 redo=0 ", "posed=RightArm@0.25"])
    s.check("Key keeps it", ["clickon Key #1", "wait 0.3", "model"], has=" undo=2 redo=0 unsaved", hasnt="posed=")
    s.shot("2-right-arm-raised-front")
    s.check("Holds puts an item into its hand", ["model holds crossbow", "wait 0.5", "model"], has=" holds=crossbow", hasnt="[model] no item")
    s.shot("2b-with-a-crossbow")
    s.check("and takes it away", ["model holds -", "wait 0.3", "model"], hasnt="holds=")
    s.check("Copy pose", ["clickon Copy pose", "wait 0.3", "model"], has="copied=salute@0.25")
    s.check("Paste mirrored at a later moment", ["model time 0.75", "clickon Paste mirrored", "wait 0.4", "model"], has=[" at=0.75/1.00", " undo=3 redo=0 "])
    s.shot("3-pasted-mirrored-left-arm-front")
    s.check("Ctrl+Z over the view undoes in the clip", [f"hover {hx} {hy}", "wait 0.3", "press ctrl+z", "wait 0.4", "model"], has=" undo=2 redo=1 ")
    s.shot("4-undone")
    s.check("Ctrl+Y does it again", ["press ctrl+y", "wait 0.4", "model"], has=" undo=3 redo=0 ")
    s.check("the buttons do too", ["clickon Undo in the clip", "wait 0.3", "clickon Undo in the clip", "wait 0.3", "model", "clickon Redo in the clip", "wait 0.3", "clickon Redo in the clip", "wait 0.3", "model"], has=[" undo=1 redo=2 ", " undo=3 redo=0 "])
    s.check("nothing of it is in the project's history", "status", hasnt="salute")
    s.check("a number typed is one step", ["model bone Head", "model time 0.5", "model pose 0 30 0", "model key", "model"], has=" undo=5 redo=0 ")
    s.check("a key moved and moved back", ["model movekey 0.5 0.58", "model", "model undo", "model"], has=[" undo=6 redo=0 ", " undo=5 redo=1 "])
    s.check("Save clip", ["clickon Save clip", "wait 0.6", "model"], has=" redo=1 saved")
    s.check("an animation plays it", ["model plays wave", "wait 0.3", "model"], has=["wave=salute@12", " kept=[wave] "])
    s.check("unticked the game turns it", ["model asmade wave off", "wait 0.2", "model", "model asmade wave on", "wait 0.2", "model"], has=" kept=[wave] ", match=r"anims=\[[^]]*\] missing")
    s.do("edit.undo", "edit.undo", "wait 0.4")
    s.shot("5-saved-and-mapped")
    s.check("the history undoes the mapping, then the clip", ["edit.undo", "wait 0.4", "model", "edit.undo", "wait 0.6", "model"], has=" edit=salute ", hasnt="wave=salute@12\n", match=r"clips=(\d+)")
    s.check("and redoes both", ["edit.redo", "wait 0.6", "edit.redo", "wait 0.4", "model"], has="wave=salute@12")
    s.do("file.save_all", "wait 0.5")
    s.run()
    made = os.path.join(proj, "models", "human_m_made.glb")
    if t.expect("the clip lies beside the model", os.path.isfile(made), made):
        c = clips_of(made)
        t.expect("its file has the clip with keys of both arms", list(c) == ["salute"] and {"LeftArm", "RightArm", "Head"} <= c["salute"], f"{ {k: len(v) for k, v in c.items()} }")
    with open(os.path.join(proj, "defs", "models.ron")) as f:
        defs = f.read()
    t.expect("the definition lists it and plays it", "models/human_m_made.glb" in defs and 'clip: "salute"' in defs)

    # The farmer and the elder (a build with other bone widths) are drawn from the hero's file: the clip is there for them too.
    made = "models/human_m_made.glb"
    t.expect("every model of the file lists it, no other does", *same_file(defs, "models/human_m.glb", made))
    o = t.editor(proj, "shared")
    o.do("tab def:model:farmer", "wait 3")
    o.check("a clip saved on the hero is offered on the farmer", ["model clip salute", "model time 0.25", "model"], has=" clip=salute at=0.25/1.00 ", hasnt=["no clip salute", "=salute@"])
    o.do("model turn 0 0", "wait 0.4")
    o.shot("24-the-heros-clip-on-the-farmer")
    o.check("and played there", ["model play wave salute", "wait 0.4", "model"], has="wave=salute@12")
    o.check("the elder has it too", ["tab def:model:elder", "wait 3", "model clip salute", "model"], has=" clip=salute ", hasnt="no clip salute")
    o.check("a new clip saved on the elder is undone on the farmer too", ["model newclip nod", "model saveclip", "wait 0.6", "tab def:model:farmer", "wait 1", "model clip nod", "edit.undo", "wait 0.6", "model clip nod"],
            has=["Saved the clip nod in models/human_m_made.glb", "farmer: no clip nod"])
    o.check("saved, the button is disabled and says so", ["model editclip salute", "wait 0.4", "clickon Save clip"], has='[clickon] "Save clip" is disabled: not clicked')
    o.do("model discardclip", "tab def:model:hero", "wait 3", "model play wave -", "wait 0.3")
    o.check("not deleted while the farmer plays it", "model deleteclip salute", has="salute is played by wave of farmer")
    o.do("edit.undo", "wait 0.4", "tab def:model:farmer", "model play wave -", "file.save_all", "wait 0.5")
    o.run()

    # The gimbal on an elbow: numbers by words, handles dragged by their places, one axis at a time; the switch; undone.
    (ex, ey), turn, move = at["RightForeArm"], elbow["Turn about X"], elbow["Move along Y"]
    g = t.editor(proj, "gimbal")
    g.do(*hero, "model turn -50 25", "model zoom 1", "model newclip bend", "model bone RightForeArm", "model time 0.25", "wait 0.4")
    g.shot("18-gimbal-on-the-elbow")
    half = round_((ex, ey), turn, -40)
    g.check("a ring held says how far it is turned", [f"draghold {turn[0]} {turn[1]} {half[0]} {half[1]}", "wait 0.3", "model"], has=[" undo=1 redo=0 ", " moved=0.000,0.000,0.000 "], match=r" held=turn:x:-?\d\d")
    g.shot("19-ring-held-with-its-angle")
    g.check("let go of it is one step, undone in one", ["dragrelease", "wait 0.4", "model", "model undo", "wait 0.3", "model"], has=[" undo=1 redo=0 ", " undo=0 redo=1 "])
    g.check("an arrow held says how far it is moved", [f"draghold {move[0]} {move[1]} {move[0] + (ex - move[0]) // 4} {move[1] + (ey - move[1]) // 4}", "wait 0.3", "model"], has=[" undo=1 redo=0 ", "posed=RightForeArm@0.25"], match=r" held=move:y:-0\.\d\d")
    g.shot("20-arrow-held-with-its-way")
    g.do("dragrelease", "wait 0.4", "model undo", "model pose 0 0 0")
    g.check("a ring by its word turns about that axis alone", ["model gimbal turn x 30", "model"], has=["RightForeArm: X +30.0 degrees", " axes=local turned=30.0,0.0,0.0 moved=0.000,0.000,0.000 "])
    g.check("on about another of its own axes", ["model gimbal turn z -20", "model"], hasnt=" turned=30.0,0.0,0.0 ")
    g.check("undo takes each back", ["model undo", "model", "model undo", "model"], has=[" turned=30.0,0.0,0.0 ", " turned=0.0,0.0,0.0 "])
    g.check("an arrow by its word, undone", ["model gimbal move y 0.05", "model", "model undo", "model"], has=["RightForeArm: Y +0.050 of its height", " moved=0.000,0.000,0.000 "], match=r" moved=(?!0\.000,0\.000,0\.000)")
    g.check("its parent's axes", ["model pose 0 0 60", "clickon Its parent's axes", "wait 0.3", "model gimbal turn y 30", "model"], has=" axes=parent ", hasnt=" axes=parent turned=0.0,30.0,60.0")
    g.shot("21-the-parents-axes")
    g.check("a hand's arrow takes the arm along", ["model axes local", "model undo", "model undo", "model bone RightHand", "model gimbal move y -0.08", "model"], has=["RightHand: Y -0.080 of its height", " moved=0.000,0.000,0.000 "], match=r"posed=[^\n]*RightArm")
    g.do("model bone RightForeArm", "model centre", "model zoom 8", "wait 0.4")
    g.shot("22-as-large-from-near")
    g.do("model discardclip", "tab def:model:wolf", "wait 3", "model turn 60 15", "model newclip lift", "model bone frontUpr.R", "wait 0.4")
    g.shot("23-gimbal-on-a-wolfs-leg")
    g.do("model discardclip")
    g.run()

    # The wolf's own skeleton: names and axes unlike the kit's.
    w = t.editor(proj, "wolf")
    w.do("tab def:model:wolf", "wait 3", "model turn 0 0", "model newclip paw", "model bone frontUpr.R", "model time 0.25", "model pose 0 0 -70", "model bone frontLwr.R", "model pose 0 0 20", "model key")
    w.check("two bones posed are one key", "model", has=" edit=paw ", hasnt="posed=")
    w.shot("6-wolf-right-foreleg-front")
    # (Pasted where it is: every bone has a key there, so nothing after it moves the pose.)
    w.do("model copypose", "model paste", "model time 0.75", "model pastemirrored", "wait 0.3")
    w.shot("7-wolf-mirrored-front")
    w.do("model turn 50 15", "wait 0.3")
    w.shot("8-wolf-mirrored-side")
    w.check("a pose out of a clip that came with it", ["model clip wolf_attack", "model time 0.4", "model copypose", "model clip paw", "model time 1", "model paste", "model"], has=[" copied=wolf_attack@0.40 ", " undo=6 redo=0 "])
    w.check("the whole clip mirrored", ["model mirrorclip", "model"], has=["mirrored: left and right changed over", " undo=7 "])
    w.do("model saveclip", "wait 0.5")
    w.run()
    t.expect("the wolf's clip lies beside the wolf", os.path.isfile(os.path.join(proj, "models", "wolf_made.glb")))

    # A hand dragged by the square on it: over the head from the front, the arm follows; then a paw to the front, seen from the side.
    up = (hx - 24, hy - 45)
    r = t.editor(proj, "reach")
    r.do(*hero, *FRONT, "model newclip grab", "model bone RightHand", "model time 0.25", "wait 0.5")
    r.check("a hand dragged over the head takes the arm along, one step", [f"drag {hand[0]} {hand[1]} {up[0]} {up[1]}", "wait 0.4", "model"], has=["seen=0,0x1 bone=RightHand ", " undo=1 redo=0 ", "posed=RightArm,RightForeArm@0.25"], match=r" reach=-0\.\d+,1\.0\d,")
    r.do("model boneat RightHand")
    r.shot("9-hand-over-the-head-front")
    r.check("Key keeps the arm", ["clickon Key #1", "wait 0.3", "model"], has=" undo=2 redo=0 unsaved", hasnt="posed=")
    r.do("model time 0.75")
    r.check("a place in numbers, out of reach said", ["model reach -0.15 0.8 0.25", "model", "model reach -0.15 0.8 2"], has=["[model] RightHand is at -0.15 0.8 0.25, not keyed yet", " reach=-0.15,0.80,0.25 ", "RightHand can't reach -0.15 0.8 2: it is at "])
    r.do("model undo", "model key", "model turn 50 10", "model time 0.5", "wait 0.4")
    r.shot("10-on-the-way-between-two-places")
    r.do("model discardclip", "tab def:model:wolf", "wait 3", "model turn 90 0", "model newclip step", "model bone frontFoot.R", "model time 0.25", "wait 0.5", "model boneat frontFoot.R")
    r.run()
    there = places(r.output, "RightHand", "frontFoot.R")
    x, y = there.get("RightHand", (0, 0))
    t.expect("the hand is where the pointer let go", abs(x - up[0]) <= 2 and abs(y - up[1]) <= 2, f"{x},{y} for {up}")
    if t.expect("the paw says where it is drawn", "frontFoot.R" in there):
        x, y = there["frontFoot.R"]
        f = t.editor(proj, "paw")
        f.do("tab def:model:wolf", "wait 3", "model turn 90 0", "model newclip step", "model bone frontFoot.R", "model time 0.25", "wait 0.5")
        f.check("a paw dragged takes the leg along", [f"drag {x} {y} {x + 40} {y - 30}", "wait 0.4", "model"], has=[" undo=1 redo=0 ", "posed=frontUpr.R,frontLwr.R,frontHorselink.R@0.25"])
        f.do("model boneat frontFoot.R")
        f.shot("11-wolf-paw-to-the-front")
        f.do("model discardclip")
        f.run()
        a, b = places(f.output, "frontFoot.R").get("frontFoot.R", (0, 0))
        t.expect("the paw is where the pointer let go", abs(a - x - 40) <= 2 and abs(b - y + 30) <= 2, f"{a},{b} for {x + 40},{y - 30}")

    # A gap: the wolf's fall taken away, listed, made, saved, gone. (The wolf has a bought one: Use would take it.)
    g = t.editor(proj, "gap")
    g.do("tab def:model:wolf", "wait 3")
    g.check("the wolf lacks nothing", ["model", "model lacks"], has=[" lacks=0 ", "[model] still lacks: nothing", "bone, right hand: none"])
    g.check("without its fall it says so", ["model play die -", "wait 0.4", "model", "model lacks"], has=[" lacks=1 ", "[model] still lacks: 1 of 5 animations", "die: not mapped, the clip wolf_dead is there. Defeated it vanishes"])
    g.do("hover 1200 500", "wheel -420", "wait 0.6")
    g.shot("12-the-wolf-lacks-its-fall")
    g.check("Make it begins a clip", ["clickon Make it: Die", "wait 0.5", "model"], has=[" clip=die ", " edit=die ", " lacks=1 "])
    g.do("model bone Root", "model turn 0 0", "wait 0.3")
    g.shot("13-made-from-the-standing-pose")
    g.check("saved, the animation plays it", ["model saveclip", "wait 0.6", "model"], has=["die plays it", "die=die@12", " kept=[die] ", " lacks=0 "])
    g.check("one step back it is a gap again", ["edit.undo", "wait 0.6", "model"], has=" lacks=1 ", hasnt="die=die@12")
    g.check("the bought one mapped", ["clickon Use its clip: Die", "wait 0.4", "model"], has=["die=wolf_dead@", " lacks=0 "])
    g.do("tab def:model:hero", "wait 3")
    g.check("the hero's list", "model lacks", has=["[model] still lacks: ", "(for "])
    g.run()

    # The cow has no attack: the wolf's carried over to its skeleton.
    c = t.editor(proj, "carry")
    c.do("tab def:model:cow", "wait 3")
    c.check("the cow lacks two", ["model"], has=" lacks=2 ")
    c.do("hover 1200 500", "wheel -420", "wait 0.6")
    c.check("the window opens for the gap", ["clickon Carry over: Attack", "wait 0.4", "model", "model carryfrom wolf", "wait 0.5", "model bonemap"], has=[" carry=- for=attack ", "hips = hips (same name)", "clavicle.L = frontUpr.L (by shape)"])
    c.do("model carryturn 60 10", "model carryclip wolf_attack 0.55", "wait 0.6")
    c.shot("14-carry-the-wolfs-attack-to-the-cow")
    c.check("a pair set wrong by hand", ["model bonemap head tail_01", "wait 0.5", "model bonemap"], has=["head goes by tail_01", "head = tail_01 (by hand)"])
    c.shot("15-the-head-goes-by-the-tail")
    c.check("guessed again", ["model bonemap guess", "wait 0.4", "model bonemap"], has="head = head (same name)")
    c.check("carried over", ["model carryover wolf_attack=attack", "wait 0.8", "model"], has=["Carried over from wolf: wolf_attack, played by attack", "attack=wolf_attack@", " kept=[attack] ", " lacks=1 "], hasnt=" carry=")
    c.do("model clip wolf_attack", "model time 0.55", "model turn 60 10", "wait 0.4")
    c.shot("16-the-cows-own-clip")
    c.do("model editclip wolf_attack", "model time 0.55", "model bone head", "model pose 0 0 30", "hover 1200 500", "wheel 900", "wait 0.6")
    c.check("a pose given to every key is one step", ["clickon Apply to all keys", "wait 0.4", "model"], has=" undo=2 redo=0 unsaved", hasnt="posed=")
    c.shot("17-its-head-turned-through-the-whole-clip")
    c.do("model discardclip", "wait 0.4")
    c.check("one step back it is a gap again", ["edit.undo", "wait 0.8", "model"], has=" lacks=2 ")
    c.do("edit.redo", "wait 0.8")
    c.run()
    t.expect("the carried clip lies beside the cow", list(clips_of(os.path.join(proj, "models", "cow_made.glb"))) == ["wolf_attack"])

    # Clips from outside the project: the library's cat (picked from the cards), files on the disk (the kit's animations: no figure in it).
    away = t.work.dir(t.name, "downloads")
    models = os.path.join(proj, "models")
    kit = os.path.join(away, "kit moves.glb")
    shutil.copyfile(os.path.join(ROOT, "assets", "starter_library", "models", "kit_clips.glb"), kit)
    with open(os.path.join(away, "notes.glb"), "w") as f:
        f.write("no model at all")
    before = set(os.listdir(models))
    o = t.editor(proj, "outside")
    o.do("tab def:model:cow", "wait 3")
    o.check("the library's models as cards", ["model carryfrom library", "wait 1", "model"], has=" carry=- for=- from=library listed=")
    o.do("wait 3")
    o.shot("25-the-librarys-models")
    o.check("one of them taken", ["clickon Find #2", "type cat", "wait 1.5", "clickon Cat", "wait 1", "model", "model bonemap"], has=[" carry=library:cat ", "bones of cow on those of cat of the library: ", "hips = hips (same name)"])
    o.do("model carryturn 60 10", "model carryclip cat_sleep 0.5", "wait 0.8")
    o.shot("26-the-librarys-cat-beside-the-cow")
    o.check("a pair set by hand", ["model bonemap head -", "model bonemap"], has=["head goes by none", "no partner, kept at rest: "])
    o.check("carried from the library", ["model carryover cat_sleep=sleep", "wait 0.8", "model"], has=["Carried over from cat of the library: cat_sleep, played by sleep", "sleep=cat_sleep@"], hasnt=" carry=")
    o.check("the map set by hand is there again", ["model carryfrom library cat", "wait 0.5", "model bonemap", "model bonemap guess", "model carryclose"], has="no partner, kept at rest: ", hasnt="head = head")
    o.do("tab def:model:wolf", "wait 3", "tab def:model:hero", "wait 3")
    o.check("a file that is no model is refused", ["model carryfrom file", "wait 0.5", f"pickanswer {away}/notes.glb", "clickon Browse…", "wait 0.8", "model", "labels notes.glb"], has=[" carry=- for=- from=file", "notes.glb is no .glb file"])
    o.shot("27-refused-in-a-sentence")
    o.check("a file of animations alone", [f"pickanswer {kit}", "clickon Browse…", "wait 1", "model"], has=" carry=file:kit moves.glb:66 ")
    o.do("model carryturn 30 10")
    o.shot("28-a-files-clip-on-the-hero")
    o.do("model carryclose", "file.save_all", "wait 0.5")
    o.run()
    t.expect("nothing of the library or the files came along but the clip", set(os.listdir(models)) - before == set(), f"{set(os.listdir(models)) - before}")
    t.expect("the library's clip lies beside the cow", list(clips_of(os.path.join(models, "cow_made.glb"))) == ["wolf_attack", "cat_sleep"])
    with open(os.path.join(proj, "defs", "models.ron")) as f:
        t.expect("the cat isn't in the project's definitions twice", f.read().count('id: "cat"') <= 1)
