"""Every settings page and the pages beside them: Flags and variables, Languages, Factions, Hooks,
Start, Plugins, the title preview, find a setting, clean-up, AI agents, tours, the test setup, the
encounter block, files changed on disk, New... and dropped files, Delete / Rename, Generate art."""
import os, shutil, threading, time

from walk import ROOT

# page slug, a setting of it, the new value
SETTINGS = [
    ("game", "/name", '"Walk game"'),
    ("hero-party", "/inventory_size", "30"),
    ("rules", "/srd", "false"),
    ("world", "/day_minutes", "200"),
    ("look-feel", "/dialog_portraits", "false"),
    ("title-menus", "/skin", '"wood"'),
    ("sound", "/battle_music", '"music_boss"'),
    ("languages", "/language", '"en"'),
    ("scripts-plugins", "/skin", None),  # its values are hooks and plugins: below
]


def stage(t):
    s = t.editor(t.example("settings"), name="settings")
    s.do("wait 2")
    for slug, ptr, value in SETTINGS:
        s.check(f"settings page {slug}", [f"tab settings:{slug}", "wait 2", "status"], has=f"focus=settings:{slug}")
        s.shot(f"settings-{slug}", 0.3)
        if value and slug != "languages":
            s.check(f"{slug}: {ptr} changed and undone", [f"setting {ptr} {value}", "wait 0.5", "edit.undo"], has=["[setting]", "Undid"], hasnt="failed")
    s.check("the title screen's preview", ["tab settings:title-menus", "wait 3", "titlepreview"], has="shown")
    s.shot("title-preview", 0.5)
    s.check("a setting that isn't there is refused", "setting /nothing 1", has="failed")
    s.check("find a setting", "findsetting volume", has="hit")
    s.check("find a setting goes there", ["findsetting pick 0", "wait 1.5", "findsetting"], has="marked")
    s.check("settings.find as a command", "settings.find start", has="36 settings")
    s.run()

    n = t.editor(t.example("names"), name="names")
    n.do("wait 2", "tab names", "wait 1")
    n.shot("names")
    n.check("the page's counts", "status", match=r"names=\d+ flags=\d+ variables=\d+")
    n.check("a variable's row opened", ["names open variable cat_clues", "wait 0.5", "status"], has="open=variable:cat_clues")
    n.shot("names-open")
    n.check("a variable renamed everywhere", "names rename variable cat_clues walk_clues", has="walk_clues")
    n.check("the rename is one step", ["wait 1", "status"], has="history=1/0")
    n.check("and undone", ["edit.undo"], has="Undid")
    n.check("a flag that is not there is refused", "names rename flag nope_nope x", has="not renamed")
    n.run()

    lang = t.editor(t.example("lang"), name="lang")
    lang.do("wait 2", "tab settings:languages", "wait 1")
    lang.check("the languages there", "lang", has="own=en langs=[de:")
    lang.check("add French", ["lang add fr", "wait 1", "lang"], has="fr:")
    lang.check("open it", ["lang open fr", "wait 1", "lang"], has="table=fr:missing=")
    lang.check("translate a text", "lang set 0 Bonjour", has="table=fr")
    lang.shot("lang-table", 1.0)
    lang.check("save the table", ["lang save", "wait 1"], has="saved")
    lang.check("update and clean", ["lang update", "lang clean", "lang close"], has="table=-")
    lang.check("play in German", "lang play de", has="play=de")
    lang.check("play in the own language again", "lang play -", has="play=-")
    lang.check("remove French", ["lang remove fr", "wait 1", "lang"], hasnt="fr:")
    lang.run()

    f = t.editor(t.example("factions"), name="factions")
    f.do("wait 2", "tab settings:world", "wait 1")
    f.check("factions listed", "factions", has="player=humans")
    f.check("a faction added", "factions add Walk folk", has="walk_folk:Walk_folk")
    f.check("its id changed", "factions id walk_folk walkers", has="walkers:")
    f.check("its name changed", "factions name walkers Walkers Guild", has="Walkers_Guild")
    f.check("an attitude set", "factions set walkers humans hostile", has="hostile", match=r"(humans/walkers|walkers/humans):hostile")
    f.check("the faction removed", "factions remove walkers", hasnt="walkers:Walkers")
    f.run()

    h = t.editor(t.example("hooks"), name="hooks")
    h.do("wait 2", "tab settings:scripts-plugins", "wait 1")
    h.check("hooks listed", "hooks", has="buy:friend_buy_price:0:on")
    h.check("an unknown hook is refused", "hooks new battle_won", has="isn't a hook")
    h.check("a new function for a hook", ["hooks new xp", "wait 1", "hooks"], has="xp:")
    h.check("off and on", ["hooks off 0", "hooks on 0"], has="buy:friend_buy_price:0:on")
    h.check("priority", "hooks priority 0 5", has="buy:friend_buy_price:5:on")
    h.check("the only function of a hook does not move", ["hooks down 0", "hooks up 1"], has=["last of the hook", "first of the hook"])
    h.check("a function chosen for another entry", "hooks function 0 friend_sell_price", has="friend_sell_price")
    h.check("removed", "hooks remove 5", hasnt="xp:")
    h.check("the start and the spawns", "start", has="start=village@start")
    h.check("another start", "start forest", has="start=forest@")
    h.check("back", "start village start", has="start=village@start")
    h.check("a spawn point added", "start spawn", has="spawns=[")
    h.check("plugins listed", "plugins", has="calendar:on")
    h.check("a plugin off and on", ["plugins off calendar", "plugins on calendar"], has="calendar:on")
    h.check("a plugin down and up", ["plugins down calendar", "plugins up calendar"], has="[calendar:on")
    h.check("a plugin from the library", ["plugins add hard_mode", "wait 1", "plugins"], has="hard_mode:on")
    h.check("an unknown parameter is refused", "plugins set calendar nonsense -", has="no parameter")
    h.check("a parameter set and cleared", ["plugins set calendar days_per_season 12", "plugins set calendar days_per_season -"], has="calendar:on", hasnt="failed")
    h.check("a plugin's key", "plugins key minimap toggle alt+q", has="minimap/toggle:alt+q")
    h.check("its key off", "plugins key minimap toggle off", has="minimap/toggle:off")
    h.check("its key as the plugin's", "plugins key minimap toggle -", has="minimap/toggle:n")
    h.check("removed", ["plugins remove hard_mode", "wait 1", "plugins"], hasnt="hard_mode:")
    h.shot("plugins")
    h.run()

    # (The example has nothing unused: a track of the starter library that nothing plays is put into the copy.)
    unused = t.example("cleanup")
    shutil.copy(os.path.join(ROOT, "assets", "starter_library", "sounds", "music_battle.ogg"), os.path.join(unused, "sounds", "music_battle.ogg"))
    defs = os.path.join(unused, "defs", "sounds.ron")
    with open(defs) as f:
        text = f.read().rstrip()
    assert text.endswith("]"), "sounds.ron ends with its list"
    with open(defs, "w") as f:
        f.write(text[:-1] + '    (\n        id: "music_battle",\n        file: "sounds/music_battle.ogg",\n        volume: 1.0,\n        caption: "Steel in the Woods",\n    ),\n]')
    c = t.editor(unused, name="cleanup")
    c.do("wait 2")
    c.check("nothing shown before", "cleanup", has="closed")
    c.check("the clean-up lists the unused", ["cleanup open", "wait 1", "cleanup"], match=r"\[cleanup\] \d+/\d+")
    c.shot("cleanup")
    c.check("an entry unticked and ticked", ["cleanup pick sound:music_battle off", "cleanup pick sound:music_battle on"], has="x sound:music_battle")
    c.check("cancel closes", ["cleanup cancel", "wait 0.5", "cleanup"], has="closed")
    c.check("delete removes what is ticked", ["cleanup open", "wait 1", "cleanup delete", "wait 2", "cleanup"], has="closed")
    c.check("the check still has nothing to say", ["check.problems", "wait 1"], has="0 errors")
    c.run()
    gone = not os.path.exists(os.path.join(t.work.path, t.name, "cleanup", "sounds", "music_battle.ogg"))
    t.expect("the unused sound's file is gone", gone, "still there")

    a = t.editor(t.example("agents"), name="agents")
    a.do("wait 2", "tab agents", "wait 1")
    a.shot("agents-off")
    a.check("off at first", "agents", has="off calls=0")
    a.check("copy the set-ups", ["agents copy claude", "agents copy cursor", "agents copy desktop", "agents copy ask"], has="copied=")
    a.check("autostart on and off", ["agents autostart on", "agents autostart off"], has="autostart=off")
    a.check("the server starts", ["agents start 7741", "wait 2", "agents"], has="127.0.0.1:7741")
    a.shot("agents-on")
    a.check("and stops", ["agents stop", "wait 1", "agents"], has="off")
    a.check("agent.start / agent.stop", ["agent.start 7741", "wait 2", "agent.stop"], has=["7741"])
    a.run()

    tour = t.editor(t.fresh("tour-none"), name="tour", args=())
    tour.project = t.example("tour")
    tour.do("wait 2")
    for name in ("first-map", "talking-character", "a-quest"):
        tour.check(f"tour {name} starts", [f"tour start {name}", "wait 1.5", "tour"], has=f"{name} 0/")
        tour.shot(f"tour-{name}")
        tour.check(f"tour {name} skips a step", ["tour skip", "wait 1", "tour"], has=f"{name} 0/5 [-")
        tour.check(f"tour {name} ends", ["tour end", "wait 0.5", "tour"], has="[tour] -")
    tour.run()

    ts = t.editor(t.example("testsetup"), name="testsetup")
    ts.do("wait 2")
    ts.check("none at first", "testsetup", has="none")
    ts.check("its window", ["testsetup open", "wait 1"], has="testsetup")
    ts.shot("testsetup")
    for words, has in [("level 3", "L3"), ("class wizard", "wizard"), ("item potion 5", "items1"), ("flag met_elder on", "flags1"),
                       ("var cat_clues 2", "vars1"), ("quest lost_cat 1", "quests1"), ("hour 22", "22"), ("day 4", "4"), ("party dagny on", "party1")]:
        ts.check(f"testsetup {words}", f"testsetup {words}", has=has)
    ts.shot("testsetup-filled")
    ts.do("testsetup item potion 0", "testsetup class -", "testsetup party dagny off")
    ts.check("taken back again", "testsetup", has="L3:items0:", hasnt="wizard")
    ts.check("a party member who is nowhere is refused", "testsetup party nobody_at_all on", has="failed: nobody called", hasnt="party1")
    ts.check("its window closed", "testsetup close", has="testsetup")
    ts.run()

    e = t.editor(t.example("encounter"), name="encounter")
    e.do("wait 2", "goto rat_den", "pick 0", "wait 2")
    e.check("the difficulty of the rat den", "encounter", has="group=[")
    e.shot("encounter")
    e.check("the party asked about", ["encounter size 2", "encounter level 3", "wait 1", "encounter"], has=["size=2", "level=3"])
    e.check("the aim and a proposal", ["encounter aim high", "encounter propose", "wait 1", "encounter"], match=r"proposal=\S+>")
    e.check("cancel", ["encounter cancel", "wait 0.5", "encounter"], has="proposal=-")
    e.check("apply is one step", ["encounter propose", "encounter apply", "wait 1", "status"], has="history=1/0")
    e.check("undone", "edit.undo", has="Undid")
    e.run()

    wp = t.example("watch")
    w = t.editor(wp, name="watch")

    def touch():
        time.sleep(7)
        p = os.path.join(wp, "defs", "quests.ron")
        with open(p) as fh:
            text = fh.read()
        with open(p, "w") as fh:
            fh.write(text.replace('title: "The Lost Cat"', 'title: "The Found Cat"'))
    w.do("wait 2")
    w.check("clean at first", "watch", has="clean")
    w.check("a file changed outside, nothing unsaved: read again", ["wait 8", "watch", "goto The Found Cat"], has=["clean", "The Found Cat"])
    w.do("press Escape")
    threading.Thread(target=touch, daemon=True).start()
    w.run()

    wp2 = t.example("watch2")
    w2 = t.editor(wp2, name="watch-conflict")

    def touch2():
        time.sleep(8)
        p = os.path.join(wp2, "defs", "quests.ron")
        with open(p) as fh:
            text = fh.read()
        with open(p, "w") as fh:
            fh.write(text.replace('title: "The Lost Cat"', 'title: "The Found Cat"'))
    w2.do("wait 2", 'field quest lost_cat /title "My Cat"', "wait 9")
    w2.check("a change outside while this one is unsaved is asked about", "watch", has="changed:")
    w2.shot("watch-conflict")
    w2.check("keep mine", ["watch keep", "wait 1", "watch"], has="clean")
    threading.Thread(target=touch2, daemon=True).start()
    w2.run()

    d = t.editor(t.example("dialogs"), name="dialogs")
    d.do("wait 2")
    d.check("nothing asked", "defask", has="[defask] -")
    d.check("Delete... of an item lists its places", ["defask delete item potion", "wait 1", "defask"], match=r"delete:item:potion:\d+")
    d.shot("delete-window")
    d.check("cancelled", ["defask cancel", "wait 0.5", "defask"], has="[defask] -")
    d.check("Rename... of a character", ["defask rename character elder", "wait 1", "defask"], has="rename:character:elder")
    d.shot("rename-window")
    d.check("Rename... of a map", ["defask cancel", "defask rename map forest", "wait 1", "defask"], has="rename:map:forest")
    d.do("defask cancel", "wait 0.5")
    d.do("new item", "wait 1")
    d.check("the New... gallery", "where Create", has='"Create"')
    d.shot("new-item")
    d.do("press Escape", "wait 0.5", "new map", "wait 1")
    d.shot("new-map")
    d.do("press Escape", "wait 0.5")
    png = os.path.join(ROOT, "example_project/icons/items/potion.png")
    d.check("a dropped picture opens New... with it", [f"dropfile {png}", "wait 1", "where Create"], has='"Create"')
    d.shot("dropped-file")
    d.do("press Escape", "wait 0.5")
    d.check("the gallery without a kind", ["new", "wait 1", "where Create"], has="where")
    d.do("press Escape")
    d.run()

    fake = t.fresh("meshy-fake")
    os.makedirs(fake)
    shutil.copy(png, os.path.join(fake, "picture.png"))
    art = t.editor(t.example("art"), name="art")
    art.do("wait 2", "tab art", "wait 1")
    t.extra_env = {"RUSTPG_MESHY_FAKE": fake}
    art.check("an icon job asked for", ["art kind icon", "art id walk_icon", "art describe a red bottle", "wait 1", "art"], has=["kind=icon", "id=walk_icon"])
    art.shot("art")
    art.check("drawn by the fake", ["art draw", "wait 4", "art"], has="jobs=1")
    art.shot("art-done")
    art.check("drawn again", ["art redo 1 picture", "wait 4", "art"], has="jobs=")
    art.check("added to the project", ["art add 1 walk_icon", "wait 2", "art"], has="art")
    art.check("the item is there", ["goto walk_icon"], has="walk_icon")
    art.do("press Escape")
    art.run()
    t.extra_env = {}
