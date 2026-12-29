"""A figure's build made by hand in the model workshop: the two bars on an upper arm dragged (both arms, a drag is one step of the project's history), by words
and from the list, put back; saved as a new build,
the first left as it was, the pieces and the race taking the new one too."""
import os, re


def bars(output):
    """Where the bars' letters were said to be, last answer."""
    return {n: (int(x), int(y)) for x, y, n in re.findall(r'\[where\] (-?\d+),(-?\d+) \S+ Button "((?:Width|Depth) of the bone)"', output)}


def own(proj, model):
    """The saved definition of `model`."""
    defs = open(os.path.join(proj, "defs", "models.ron")).read()
    part = defs[defs.index(f'\n        id: "{model}",'):]
    return part[:part.index("\n    ),")]


def stage(t):
    proj = t.example()
    before = open(os.path.join(proj, "defs", "models.ron")).read()
    hero = ["tab def:model:hero", "wait 3", "model bone LeftArm", "model turn 30 15", "model centre", "model zoom 2.5", "wait 0.6"]
    ask = t.editor(proj, "where")
    ask.do(*hero)
    ask.check("a figure's picked bone has a build", "model", has=[" bone=LeftArm ", " build=0 width=1 depth=1 seen="])
    ask.do("where Width of the bone", "where Depth of the bone", "model boneat LeftArm", "model boneat LeftForeArm")
    ask.run()
    at, ends = bars(ask.output), re.findall(r"\[model\] \w+@(-?\d+),(-?\d+)", ask.output)
    if not t.expect("the two bars are controls with names", len(at) == 2 and len(ends) == 2, f"{at} {ends}"):
        return
    # (The bars' middle: half way along the bone, near enough for a drag outwards.)
    cx, cy = (sum(int(e[k]) for e in ends) // 2 for k in (0, 1))
    (wx, wy), (dx, dy) = at["Width of the bone"], at["Depth of the bone"]

    s = t.editor(proj, "arms")
    s.do(*hero)
    s.shot("1-as-built")
    s.check("a bar dragged outwards makes the bone wider", [f"draghold {wx} {wy} {wx + (wx - cx) // 3} {wy + (wy - cy) // 3}", "wait 0.4", "model"], match=r" build=2 width=1\.[1-6]\d? depth=1 stretched=width:1\.[1-6]")
    s.shot("2-bar-held")
    s.check("both arms, one step of the history", ["dragrelease", "wait 0.5", "model", "edit.undo", "wait 0.4", "model"], has=" build=0 width=1 depth=1", match=r" build=2 width=1\.[1-6]\d? depth=1")
    s.check("the other bar its depth", [f"drag {dx} {dy} {dx + (dx - cx) // 3} {dy + (dy - cy) // 3}", "wait 0.5", "model"], match=r" build=2 width=1 depth=1\.[1-6]")
    s.do("model build reset all", "wait 0.3")
    s.do("model turn 0 5", "model zoom 1", "model pan 0 0", "wait 0.4")
    s.shot("3-whole-as-built")
    s.check("by words, both arms and the chest", ["model build width LeftArm 1.45", "model build depth 1.45", "model build width LeftForeArm 1.3", "model build depth 1.3", "model build width Spine02 1.25", "model build depth 1.2", "model build width Spine01 1.2", "wait 0.5", "model"], has=[" bone=Spine01 ", " build=6 width=1.2 depth=1 "])
    s.shot("4-arms-and-chest-wider")
    s.check("one arm alone", ["model build mirror off", "model build width RightArm 1", "model bone LeftArm", "wait 0.3", "model"], has=" build=6 width=1.45 depth=1.45 mirror=off")
    s.do("edit.undo", "model build mirror on", "wait 0.3")
    s.check("the list picks a bone", ["clickon Changed bone RightForeArm", "wait 0.4", "model"], has=[" bone=RightForeArm ", " build=6 width=1.3 depth=1.3 "])
    s.check("what can't be is said", ["model build width LeftArm 7"], has="a number from 0.5 to 2")
    s.check("it follows in a clip", ["model clip Walking", "model time 0.4", "model turn 40 15", "wait 0.4", "model"], has=" clip=Walking at=0.40/")
    s.shot("5-in-the-walk")
    s.do("clickon Save as a new build…", "wait 0.4", "clickon Name of the build", "type Smithy", "wait 0.3")
    s.shot("6-saving")
    s.check("a new build of its own, the first as it was", ["clickon Save the build", "wait 1", "model"], has=" build=0 ")
    s.check("one step", ["edit.undo", "wait 0.5", "model", "edit.redo", "wait 0.5", "model"], has=[" build=6 ", " build=0 "])
    s.check("the new one has them", ["tab def:model:hero_smithy", "wait 2", "model"], has="hero_smithy ok", match=r" build=6")
    s.shot("7-the-new-build")
    s.do("file.save_all", "wait 0.5")
    s.run()
    defs = open(os.path.join(proj, "defs", "models.ron")).read()
    new = own(proj, "hero_smithy")
    t.expect("saved with its proportions, on the same file", new.count("bone: ") == 6 and 'file: "models/human_m.glb"' in new and 'name: "Smithy"' in new, new[:300])
    t.expect("the first is as it was", own(proj, "hero") == before[before.index('\n        id: "hero",'):][:len(own(proj, "hero"))])
    t.expect("what fits the first fits it", defs.count('"hero_smithy",') == before.count('"hero",') > 5)

    with open(os.path.join(proj, "defs", "races.ron")) as f:
        t.expect("the race lists it, so the character creator offers it", '"hero_smithy"' in f.read())
