"""Events and scripts (an event sheet, a script with its check, a visual script, a cut-scene's
timeline, the dialog-box preview), then every workshop's words on one definition each."""


def stage(t):
    project = t.example()

    s = t.editor(project, "sheet")
    s.do("tab def:prop:chest", "wait 1.5", "hover 800 450", "wheel -900", "wait 1")
    s.check("add an event to a prop", ["clickon + Add an event…", "wait 0.8", "clickon When the player uses it or talks to it", "wait 0.8", "status"], has="history=1/")
    s.check("add a line to it", ["clickon + Line", "wait 0.8", "labels", "status"], has="history=")
    s.check("the line's text", ["clickon Line #1", "type Hello from the walk", "press Escape", "wait 1", "status"], has="[dialog]")
    s.shot("event-sheet", 1.0)
    s.check("add a condition", ["clickon + Add a condition…", "wait 0.8", "labels"], has="[labels]")
    s.shot("condition-menu")
    s.do("press Escape", "wait 0.5")
    s.check("add an action from the list", ["clickon + Add an action…", "wait 0.8", "type flag", "wait 0.5", "labels"], has="flag")
    s.shot("action-menu")
    s.do("press Escape", "wait 0.5")
    s.check("save and check the project", ["file.save_all", "wait 1", "check.problems", "status"], has="check.problems: 0 errors")
    s.check("Try it of the new event", ["clickon Try it #1", "wait 4", "status"], has=["[try]", "tabs=[project,overview,def:prop:chest,play"])
    s.shot("try-it", 1.5)
    s.run()

    c = t.editor(t.example("script"), "script")
    c.check("the script's tab", ["tab script:main.rhai", "wait 1", "status"], match=r"\[script\] main\.rhai:saved:problems0:functions\d+")
    c.check("typing a mistake is found by the check", ["clickon The script", "press ctrl+end", "press enter", "type fn walk_broken() { let a = (", "wait 2", "status"], match=r"\[script\] main\.rhai:changed:problems[1-9]")
    c.check("Ctrl+Z in the text", ["press ctrl+z", "wait 1", "status"], match=r"\[script\] main\.rhai:saved:problems0")
    c.check("Ctrl+Y in the text", ["press ctrl+y", "wait 1", "status"], match=r"\[script\] main\.rhai:changed:problems[1-9]")
    c.shot("script-broken")
    c.check("the find bar", ["find open walk_broken", "find next", "status"], match=r"find=walk_broken:1/1")
    c.check("find: all, case, hit, close", ["find all", "find case on", "find hit 1", "find prev", "find close", "status"], has="[script]")
    c.do("clickon The script", "press ctrl+z", "press ctrl+z", "wait 1")
    c.check("Ctrl+Z still takes the typing back after the find bar", "status", match=r"\[script\] main\.rhai:saved:problems0", known="E4")
    c.shot("script-undo-after-find")
    c.run()

    c = t.editor(t.example("script-call"), "script-call")
    c.do("tab script:main.rhai", "wait 1", "clickon The script")
    c.check("a call of a function nothing has is saved", ["press ctrl+end", "press enter", "type fn walk_calls() { no_such_function() }", "wait 2", "file.save_all", "wait 1", "status"], match=r"\[script\] main\.rhai:saved")
    c.check("the script's check says so", "status", match=r"saved:problems[1-9]", known="E5")
    c.shot("script-unknown-call")
    c.check("the project check says so", "check.problems", has="no_such_function", known="E5")
    c.run()

    n = t.editor(t.example("nodes"), "nodes")
    n.check("a visual script's tab", ["tab def:visual_script:ansel_blessing", "wait 1", "nodes"], match=r"\[nodes\] ansel_blessing:\d+/\d+:0")
    n.check("its code", "nodes code", has="fn ansel_blessing")
    n.check("add a node", ["nodes add value:num 0 400", "wait 0.8", "status"], has="history=1/")
    n.check("select, copy, paste, group", ["nodes box -100 -100 2000 1000", "nodes copy", "nodes paste 100 500", "wait 0.8", "nodes"], match=r"\[nodes\] ansel_blessing:\d+/\d+")
    n.check("fit", ["nodes fit", "nodes"], has="view=")
    n.shot("nodes", 1.0)
    n.check("delete the pasted ones", ["nodes delete", "wait 0.8", "status"], has="history=")
    n.check("a new node linked, then the code", ["nodes add call:say 200 600", "wait 0.8", "nodes code", "status"], has="[nodes]")
    n.do("edit.undo", "edit.undo", "edit.undo", "edit.undo", "wait 0.8")
    n.check("undone", ["status"], has="history=0/")
    n.run()

    l = t.editor(t.example("timeline"), "timeline")
    l.check("the cut-scene's timeline", ["tab def:cutscene:intro", "wait 1.5", "timeline"], match=r"\[timeline\] intro@")
    l.check("scrub", ["timeline time 5", "wait 1", "timeline"], has="intro@5")
    l.check("add a cue", ["timeline add 0 Face face", "wait 0.8", "status"], has="history=")
    l.check("its map above and play", ["timeline map", "wait 1", "timeline play", "wait 2", "timeline"], has="[timeline]")
    l.shot("timeline", 1.0)
    l.run()

    # ---- the workshops, one definition each
    w = t.editor(t.example("workshops"), "workshops")

    def shop(tab, word, expect, *changes, shot=None):
        w.check(f"{word}: {tab}", [f"tab def:{tab}", "wait 1.2", word], match=rf"\[{word}\] {expect}")
        for name, words, has in changes:
            w.check(f"{word}: {name}", words + ["wait 0.8", word, "status"], has=has)
        if shot:
            w.shot(shot, 1.2)

    shop("animation:slash", "anim", "slash length=",
         ("play and loop", ["anim loop on", "anim play"], "playing"), ("pause at a time", ["anim pause", "anim time 0.1"], "paused"), shot="anim")
    shop("character:villager", "char", "villager model=",
         ("turn, anim", ["char face left", "char anim walk"], "facing="), ("random look", ["char random"], "history="), ("a part", ["char part Outfit -"], "[char]"),
         ("a colour", ["char color Skin aa8866"], "Skin:aa8866"), ("wear", ["char wear Head -"], "[char]"), ("build", ["char build heavy"], "build="), ("start from", ["char from elder"], "[char]"),
         ("the whole character", ["char doc"], "[char]"), shot="char")
    w.check("char: its placed one", ["tab def:character:elder", "wait 1", "char goto 0", "wait 1.5", "status"], has=["map=village", "sel=[e"])
    shop("item:potion", "icon", "item potion icon=",
         ("draw opens the pixel editor", ["icon draw"], "pixels:"), ("a dot and save", ["icon pixels dot 3 4", "icon pixels save"], "[icon]"), shot="icon")
    shop("item:bow", "itemshop", "bow model=",
         ("hold and face", ["itemshop hold estimate", "itemshop face left", "itemshop anim walk"], "[itemshop]"), ("flip", ["itemshop hold flip"], "[itemshop]"),
         ("render the icon", ["itemshop icon"], "icon="), shot="itemshop")
    shop("model:hero", "model", "hero ok",
         ("play, face, view", ["model play walk Walk", "model face front", "model view side", "model anim idle"], "view="), ("check", ["model check"], "[model]"),
         ("mirror and hit", ["model mirror", "model hit attack 0.5"], "[model]"), shot="model")
    shop("prop:chest", "prop", "chest state=",
         ("state, turn, dark", ["prop state open", "prop turn", "prop dark on"], "state=open"), ("size", ["prop size 40"], "[prop]"), ("footprint", ["prop footprint 2 1"], "[prop]"),
         ("user", ["prop user on"], "[prop]"), shot="prop")
    shop("quest:lost_cat", "quest", "lost_cat giver=",
         ("add a step", ["quest add Walk step"], "Step 4 added"), ("move and remove it", ["quest up 2", "quest remove 1"], "[quest]"), shot="quest")
    shop("sound:chime", "sound", "chime file=",
         ("play, loop, stop", ["sound play", "sound loop", "sound stop"], "stopped"), ("volume and loop points", ["sound volume 50", "sound loopfrom 0.1", "sound loopto end"], "volume="), shot="sound")
    shop("spell:fireball", "spell", "fireball shape=sphere",
         ("aim", ["spell aim 3 2"], "aim=3,2"), ("aim straight", ["spell aim -"], "[spell]"), shot="spell")
    shop("texture:fireball", "texture", "fireball picture=",
         ("cut into frames", ["texture cut 4 2", "texture frame 3"], "frames=4x2"), shot="texture")
    w.check("pixels: opened on a texture", ["pixels open", "wait 1", "pixels"], match=r"\[pixels\] fireball frame=")
    tools = ["pixels tool pencil", "pixels color ff0000", "pixels dot 2 2", "pixels line 3 3 8 8", "pixels rect 10 10 14 14", "pixels fill 12 12", "pixels select 2 2 8 8", "pixels copy", "pixels paste", "pixels nudge 2 0",
             "pixels select -", "pixels flip", "pixels replace ff0000 00ff00", "pixels addframe", "pixels dupframe", "pixels frame 1", "pixels zoom 6", "pixels fit", "pixels cut", "pixels clear", "pixels undo", "pixels redo"]
    w.check("pixels: every tool", tools + ["wait 0.8", "pixels"], match=r"\[pixels\] fireball .*changed")
    w.shot("pixels", 1.0)
    w.check("pixels: save and close", ["pixels save", "wait 0.8", "pixels", "pixels close", "pixels"], has=["saved", "closed"])
    w.check("pixels: a material's ground", ["tab def:material:grass", "wait 1.2", "pixels open", "pixels ground on", "wait 0.8", "pixels"], has="ground=on")
    w.shot("pixels-ground", 1.0)
    w.do("pixels ground off", "pixels close")
    w.run()
