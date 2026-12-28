"""Clips made in the model workshop's 3D view: turned, zoomed and panned, a bone picked by a click, a clip begun, posed by the
ring and by numbers, keyed, a pose copied and pasted mirrored, single changes undone and redone (keys over the view, buttons),
saved, given to an animation, the save undone and redone in the history; the wolf's foreleg the same way; a hand and a paw dragged,
the limb after them; the files looked at; a clip kept as made or turned; a gap in what the model lacks made, saved and gone; the wolf's
attack carried over to the cow, a pair of bones set wrong and put right, its head raised through the whole clip; the hero with a crossbow in hand."""
import json, os, re, struct


def clips_of(path):
    """The names of the animations in a .glb and, for each, the nodes with keys."""
    with open(path, "rb") as f:
        b = f.read()
    g = json.loads(b[20:20 + struct.unpack("<I", b[12:16])[0]])
    return {a["name"]: {g["nodes"][c["target"]["node"]]["name"] for c in a["channels"]} for a in g.get("animations", [])}


def places(output, *names):
    """Where the bones and the key asked for were said to be (`model boneat`, `model keyat`: the last answer of each)."""
    found = {n: re.findall(rf"\[model\] {re.escape(n)}@(-?\d+),(-?\d+)", output) for n in names}
    return {n: tuple(map(int, p[-1])) for n, p in found.items() if p}


FRONT = ["model turn 0 0", "model zoom 1", "wait 0.3"]


def stage(t):
    proj = t.example()
    hero = ["tab def:model:hero", "wait 3"]
    # Where things are: the window is always as large, so a second start finds them there again.
    ask = t.editor(proj, "where")
    ask.do(*hero, *FRONT, "model newclip salute", "model bone RightArm", "wait 0.5", "model boneat RightArm", "model boneat Head", "model boneat Hips", "model boneat RightHand")
    ask.check("a new clip has a key of every bone at its start", "model", has=[" clip=salute at=0.00/1.00 ", " edit=salute ", " undo=0 redo=0 unsaved"])
    ask.do("model discardclip")
    ask.run()
    at = places(ask.output, "RightArm", "Head", "Hips", "RightHand")
    if not t.expect("the bones say where they are drawn", len(at) == 4, f"{at}"):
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
    # The ring round the shoulder dragged from below it to the side: the arm goes up with it.
    s.check("a drag on the ring turns the bone, not the view", ["model time 0.25", f"drag {ax} {ay + 46} {ax - 44} {ay - 12}", "wait 0.4", "model"], has=["seen=0,0x1 ", " undo=1 redo=0 ", "posed=RightArm@0.25"])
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
