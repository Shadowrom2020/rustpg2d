"""Projects (new, empty, example) and the library: the Library tab, send to library, a pack written
and installed, sources, the starter update view, and a plugin from a file."""
import os


def stage(t):
    # ---- project words, in a box (home, config, library) of their own
    new, empty = t.fresh("new"), t.fresh("empty")
    p = t.editor(None, "projects")
    p.check("project new with the library's basics", [f"project new {new} sex:female creator:off map:30x24", "wait 4", "status"], match=r"map=\w+")
    p.shot("new-project", 1.5)
    p.check("its check passes", "check.problems", has="check.problems: 0 errors")
    p.check("project close", ["project close", "wait 1", "status"], has="project=-")
    p.shot("home")
    p.check("project empty", [f"project empty {empty}", "wait 2", "status"], has="project=")
    p.check("project open", [f"project open {new}", "wait 2", "status"], has="map=")
    p.check("project example: a build from source has none", ["project example", "wait 1"], has="[")
    p.run()

    # ---- the Library tab
    project = t.example()
    s = t.editor(project, "library")
    s.check("the Library tab opens", ["assets.library", "wait 3", "library"], match=r"\[library\] assets=[1-9]\d+")
    s.shot("library", 1.0)
    s.check("kind, search, filters", ["library kind spell", "library filter level 3", "wait 0.8", "library", "library filter -", "library search fire", "wait 0.8", "library", "library search -"], match=r"shown=[1-9]")
    s.check("look at one, tag it", ["library look spell fireball", "wait 0.8", "library tag spell fireball walk-tag", "library filter tag walk-tag", "wait 0.8", "library"], has="detail=spell:fireball")
    s.shot("library-detail", 1.0)
    s.do("library tag spell fireball walk-tag off", "library filter -", "library kind -")
    s.check("tick, untick, only", ["library kind item", "library tick all", "wait 0.5", "library", "library untick all", "library only on", "wait 0.5", "library", "library only off"], match=r"ticked=\d+")
    s.check("send a definition to the library (same: sent at once)", ["field item potion /value 77", "wait 0.8", "library send item potion", "wait 1", "library"], has="asking=")
    s.shot("send-asks", 1.0)
    s.check("send replace", ["library send replace", "wait 1.5", "library"], has="said=")
    s.run()

    # ---- a pack written from the library and installed into a second library
    out = t.fresh("packout")
    w = t.editor(t.example("share"), "share")
    w.check("Share as a pack", ["packs share", "wait 2", "packs share title Walk pack", "packs share version 1.0.0", "packs share author Walk", "packs share licence CC0", "packs share pick item potion on", "packs share pick spell fireball on",
                                f"packs share out {out}", "wait 0.8", "packs share"], match=r"assets=[1-9]")
    w.check("a plugin goes along", ["clickon Calendar", "wait 0.8", "labels Calendar"], has="(checked)")
    w.shot("share", 1.0)
    w.check("write it", ["packs share write", "wait 5", "packs wait", "wait 2", "packs share"], has="done=")
    w.check("close", ["packs share close", "packs"], has="installed=")
    w.run()
    found = sorted(f for f in os.listdir(out) if f.endswith(".rpgpack")) if os.path.isdir(out) else []
    t.expect("the pack file was written", bool(found), f"nothing in {out}")
    if found:
        pack = os.path.join(out, found[0])
        i = t.editor(t.example("install"), "install")
        i.check("look at a pack file", [f"packs file {pack}", "wait 2", "packs wait", "wait 2", "packs"], has="pending=Walk_pack 1.0.0")
        i.shot("pack-pending", 1.0)
        i.check("install it", ["packs same keep", "packs install", "wait 3", "packs wait", "wait 2", "packs"], match=r"installed=[1-9]")
        i.shot("pack-installed", 1.0)
        i.check("the install says what was there already", "packs", hasnt="0 added, 0 already present", known="E7")
        i.check("packs.list and packs.look", ["packs.list", f"packs.look {pack}", "wait 2", "packs cancel"], has="Walk pack")
        i.check("packs.install by command", [f"packs.install {pack} replace", "wait 3", "packs wait", "wait 2", "packs.list"], has="Walk pack")
        i.check("remove it", ["packs cancel", "packs"], has="installed=")
        i.check("the project's assets older than the packs", ["packs project", "wait 1"], has="[packs]")
        i.check("the starter this editor has, as a pack", ["packs starter", "wait 5", "packs wait", "wait 2", "packs"], match=r"pending=|said=")
        i.shot("starter-pack", 1.0)
        i.do("packs cancel")
        i.check("a source added and removed", ["packs add http://127.0.0.1:9/walk", "wait 2", "packs wait", "wait 2", "packs", "packs.source http://127.0.0.1:9/walk2", "packs remove http://127.0.0.1:9/walk", "packs"], has="sources=")
        i.check("a source that does not answer says so", ["packs.get http://127.0.0.1:9/walk walk", "wait 3", "packs wait", "wait 2", "packs"], match=r"(?i)said=.*\S")
        i.shot("source", 1.0)
        i.check("stop with nothing running", ["packs stop", "packs"], has="installed=")
        i.run()

        u = t.editor(t.example("twice"), "twice")
        u.check("an update of the installed pack shows", [f"packs file {pack}", "wait 2", "packs wait", "wait 2", "packs"], has="pending=Walk_pack")
        u.check("its tick boxes", ["packs take item potion", "packs delete item potion", "packs"], has="pending=Walk_pack")
        u.do("packs cancel")
        u.run()

    # ---- a pack dropped on the window, a missing file
    d = t.editor(t.example("drop"), "drop")
    if found:
        d.check("a pack dropped on the window", [f"dropfile {os.path.join(out, found[0])}", "wait 2", "packs wait", "wait 2", "packs"], has="pending=Walk_pack")
        d.do("packs cancel")
    d.check("a pack file that isn't there", ["packs file /nonexistent/x.rpgpack", "wait 2", "packs"], match=r"(?i)said=.*\S|failed")
    d.check("a pick through Browse", [f"pickanswer {t.work.path}", "toasts"], has="[")
    d.run()

    # ---- the starter update view: a library filled from an older starter is offered the newer one
    plug = t.editor(t.example("plugin"), "plugin")
    plug.check("plugins from the library", ["tab settings:scripts-plugins", "wait 1", "plugins add minimap", "plugins"], has="minimap")
    plug.check("remove it again", ["plugins remove minimap", "plugins"], hasnt="minimap:on")
    if found:
        plug.check("a plugin from a pack file", ["plugins remove calendar", f"plugins file {os.path.join(out, found[0])}", "wait 2", "plugins"], has="calendar:on")
    plug.shot("plugin-file", 1.0)
    plug.run()
