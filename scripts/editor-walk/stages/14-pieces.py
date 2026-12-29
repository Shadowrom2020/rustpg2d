"""A piece moved, turned and sized on its bone in the model workshop: a helmet seen on two bodies, an arrow and a ring of the gimbal dragged (a drag
is one step of the project's history), by words and numbers; every figure's fit and one of a single figure; put back, undone, saved and read again;
a cloak and long hair, which are cloth, fitted while they are seen walking."""
import os, re

HELM = "human_m_helmet"


def handles(output):
    """Where the gimbal's handles were said to be: the middle of each letter, last answer."""
    return {n: (int(x), int(y)) for x, y, n in re.findall(r'\[where\] (-?\d+),(-?\d+) \S+ Button "((?:Turn about|Move along) [XYZ])"', output)}


def fitted(proj, model):
    """What the saved definition of `model` says of its fits (None: nothing)."""
    with open(os.path.join(proj, "defs", "models.ron")) as f:
        defs = f.read()
    own = defs[defs.index(f'\n        id: "{model}",'):]
    m = re.search(r"\n            fitted: \[(.*?)\n            \],", own[:own.index("\n    ),")], re.S)
    return m and re.sub(r"\s+", " ", m.group(1)).strip()


def stage(t):
    proj = t.example()
    before = open(os.path.join(proj, "defs", "models.ron")).read()
    helm = [f"tab def:model:{HELM}", "wait 3", "model fit body hero", "model turn 40 10", "wait 0.6"]
    ask = t.editor(proj, "where")
    ask.do(*helm)
    ask.check("a piece is seen on a figure with the gimbal on the bone it hangs from", "model", has=" on=hero fit=none by=Head moved=0.000,0.000,0.000 turned=0.0,0.0,0.0 size=1")
    ask.do("where Turn about", "where Move along", "model boneat Head")
    ask.run()
    at, head = handles(ask.output), re.findall(r"\[model\] Head@(-?\d+),(-?\d+)", ask.output)
    if not t.expect("the gimbal's handles are controls with names", len(at) >= 5 and "Move along Y" in at and head, f"{at} {head}"):
        return
    (hx, hy), (yx, yy), (zx, zy) = map(int, head[-1]), at["Move along Y"], at["Turn about Z"]

    s = t.editor(proj, "helmet")
    s.do(*helm)
    s.shot("1-as-built")
    s.check("an arrow dragged moves it along that axis", [f"draghold {yx} {yy} {yx + (yx - hx) // 3} {yy + (yy - hy) // 3}", "wait 0.4", "model"], has=" fit=every by=Head moved=0.000,0.0", match=r" held=move:y:0\.0[1-9]")
    s.shot("2-arrow-held")
    s.check("the drag is one step of the history", ["dragrelease", "wait 0.5", "model", "edit.undo", "wait 0.4", "model"], has=" fit=none by=Head moved=0.000,0.000,0.000 ", match=r" moved=0\.000,0\.0[1-9]\d,0\.000 turned=0\.0,0\.0,0\.0 ")
    s.check("a ring dragged turns it", [f"drag {zx} {zy} {zx + 22} {zy + 14}", "wait 0.5", "model"], match=r" moved=0\.000,0\.000,0\.000 turned=(?!0\.0,0\.0,0\.0 )")
    s.do("edit.undo", "wait 0.3")
    s.check("by words: numbers are set, the gimbal goes on from there", ["model fit move y 0.04", "model fit turn z 20", "model fit size 1.2", "model gimbal turn z 5", "wait 0.4", "model"], has=" fit=every by=Head moved=0.000,0.040,0.000 turned=0.0,0.0,25.0 size=1.2")
    s.shot("3-moved-turned-and-larger")
    s.check("another figure has it too", ["model fit body hero_strong", "wait 0.6", "model"], has=" on=hero_strong fit=every by=Head moved=0.000,0.040,0.000 turned=0.0,0.0,25.0 size=1.2")
    s.check("and then one of its own", ["clickon Fitted for this figure alone", "wait 0.4", "model fit move y 0", "model fit turn z 0", "model fit size 1", "wait 0.4", "model"], has=" on=hero_strong fit=own by=Head moved=0.000,0.000,0.000 turned=0.0,0.0,0.0 size=1")
    s.shot("4-one-figures-own-as-built")
    s.check("the first keeps every figure's", ["model fit body hero", "wait 0.6", "model"], has=" on=hero fit=every by=Head moved=0.000,0.040,0.000 turned=0.0,0.0,25.0 size=1.2")
    s.check("it follows the head in a clip", ["model clip Walking", "model time 0.4", "wait 0.4", "model"], has=" clip=Walking at=0.40/")
    s.shot("5-in-the-walk")
    s.check("a figure it doesn't fit is said", ["model fit body wolf"], has="doesn't fit wolf")
    s.check("the check says the fits", ["model check"], has=["fitted on every figure by Head: moved 0, 0.04, 0 of its height, turned 0, 0, 25 degrees, size 1.2", "fitted on hero_strong by Head"])
    s.do("file.save_all", "wait 0.5")
    s.run()
    t.expect("the definition says only what was changed", fitted(proj, HELM) is not None and "hero_strong" in fitted(proj, HELM) and "turn: (0.0, 0.0, 25.0)" in fitted(proj, HELM), f"{fitted(proj, HELM)}")

    r = t.editor(proj, "again")
    r.do(*helm)
    r.check("read again it sits the same", "model", has=" on=hero fit=every by=Head moved=0.000,0.040,0.000 turned=0.0,0.0,25.0 size=1.2")
    r.check("Reset puts back one figure's own, then every figure's", ["model fit body hero_strong", "wait 0.4", "clickon Reset the fit", "wait 0.4", "model", "clickon Reset the fit", "wait 0.4", "model"], has=[" on=hero_strong fit=every ", " on=hero_strong fit=none "])
    for piece, words, said in [("human_m_cloak", ["model fit move z -0.05"], " moved=0.000,0.000,-0.050 "), ("human_m_hair_long", ["model fit size 1.15"], " size=1.15")]:
        r.do(f"tab def:model:{piece}", "wait 3", "model fit body hero", "model turn 140 10", "model clip Walking", "model time 0.4", "wait 0.5")
        r.shot(f"6-{piece}-as-built")
        r.check(f"{piece}: cloth is fitted too", [*words, "wait 0.5", "model"], has=[" on=hero fit=every by=", said])
        r.shot(f"7-{piece}-fitted")
        r.do("model fit reset")
    r.do("file.save_all", "wait 0.5")
    r.run()
    t.expect("put back, the file is as it was, byte for byte", open(os.path.join(proj, "defs", "models.ron")).read() == before)
