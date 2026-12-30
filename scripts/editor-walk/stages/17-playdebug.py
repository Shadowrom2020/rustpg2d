"""The Play tab's Debug panel: the overlays switched on over the game, a quest taken from the elder and a zone's flag, each
with the event that did it, an event gone through action by action, and the way to where it is written."""


def stage(t):
    proj = t.example()
    # (Late in the morning: the village's intro is played on a new game's first hours only.)
    late = ["testsetup hour 10", "wait 0.3"]
    talk = ["play village 34 23 setup", "wait 6", "key up", "wait 0.3"] + ["key e", "wait 1.5"] * 6

    s = t.editor(proj, "quest")
    s.check("without a game", "playdebug", has="no game is running")
    s.do(*late, "play village 34 23 setup", "wait 6")
    s.check("off at first, nothing drawn", "playdebug", has="[playdebug] off overlays=- ")
    s.check("the panel and the overlays by their buttons", ["clickon Debug", "wait 0.6", "clickon Zones and events", "wait 0.3", "clickon Hitboxes", "wait 0.3", "clickon Use spots", "wait 0.6", "playdebug"], has="on overlays=zones,hitboxes,spots ")
    s.shot("1-zones-hitboxes-spots")
    s.check("a name there isn't", "playdebug ghosts on", has="playdebug has no 'ghosts'")
    s.check("the others by words, all off again", ["playdebug senses on", "playdebug paths on", "playdebug all off"], has=["overlays=zones,hitboxes,spots,paths,senses ", "overlays=- "])
    s.do(*talk)
    s.check("the elder's quest is taken, by his event", ["playdebug", "status"], has=["quest strange_lights: not started -> stage 0", "flag quest_accepted: off -> on"], match=r"by event \d+: quest strange_lights[\s\S]*event \d+: [^\n]*village, elder  Quest The Strange Lights: [^\n]*\[quest strange_lights: not started -> stage 0\][\s\S]*\[game\].*strange_lights")
    s.check("the variable his own event changed", "playdebug", match=r"event \d+: [^\n]*village, elder \(elder\)  the player uses it or talks to it: Run friend_chat\(\) \[variable chat_day_elder: 0 -> 1")
    s.run()

    quest, chat = "quest strange_lights: not started -> stage 0", "Run friend_chat() ["
    g = t.editor(proj, "looked-through")
    g.do(*late, *talk, "playdebug on")
    g.check("an event picked", [f"playdebug event {quest}", "wait 0.4"], match=r"event=\d+:1/\d+")
    g.check("forward, back, to an action", ["playdebug forward", "playdebug forward", "playdebug back", "playdebug step 5", "wait 0.4"], match=r"event=\d+:2/[\s\S]*event=\d+:3/[\s\S]*event=\d+:2/[\s\S]*event=\d+:5/")
    g.check("no action before the first", ["playdebug step 1", "playdebug back"], has="there is no action that way")
    g.do("playdebug step 5", "wait 0.3", "hover 1300 480", "wheel -300", "wait 0.6")
    g.shot("2-a-quest-step-changed")
    g.check("the game is as it was", "status", match=r"\[game\].*strange_lights")
    g.check("the quest's event leads to the quest", [f"playdebug goto {quest}", "wait 0.8", "status"], has="gone to", match=r"focus=\S*def:quest:strange_lights")
    g.check("the chat's to the character", ["tab play", "wait 0.4", f"playdebug goto {chat}", "wait 0.8", "status"], match=r"focus=\S*def:character:elder")
    g.check("an event that isn't kept", "playdebug goto 9999", has="no event 9999 is kept")
    g.run()

    z = t.editor(proj, "zone")
    z.do(*late, "play wilds 3 508 setup", "wait 6", "playdebug on", "playdebug zones on", "playdebug hitboxes on", "keyhold down 1", "wait 1.3", "keyhold up 2", "wait 2.6")
    z.check("walking into a zone: its flag and its event", "playdebug", match=r"by event \d+: flag signpost_found_wilds: off -> on[\s\S]*event \d+: [^\n]*wilds, zone \S+  [^\n]*\[flag signpost_found_wilds: off -> on\]")
    z.shot("3-a-zones-event")
    z.check("its place is a link to the zone on its map", ["clickon wilds, zone signpost_near_wilds", "wait 1", "status"], match=r"focus=\S*map:wilds")
    z.check("started again: a new record, the overlays off", ["play again", "wait 6", "playdebug"], has="off overlays=- ", hasnt="signpost_found_wilds")
    z.run()
