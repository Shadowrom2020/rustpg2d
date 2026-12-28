"""The Play tab: the game in the editor with every play word, and Own window."""
import os, signal


def running_games(work):
    """The games started from this walk's WORK and still running (only those)."""
    found = []
    for pid in os.listdir("/proc"):
        if not pid.isdigit():
            continue
        try:
            with open(f"/proc/{pid}/cmdline", "rb") as f:
                args = f.read().decode(errors="replace").split("\0")
        except OSError:
            continue
        if args and args[0].endswith("rustpg-game") and any(a.startswith(work + os.sep) for a in args[1:]):
            found.append(int(pid))
    return found


def stage(t):
    project = t.example()

    s = t.editor(project, "play")
    s.check("play start: the title or the first map", ["play title", "wait 3", "status"], match=r"focus=play")
    s.shot("title", 1.0)
    s.check("play start: the start map", ["play start", "wait 3", "status"], match=r"\[game\].* map=village ")
    s.shot("start", 1.0)
    s.check("play a tile of a map", ["play village 30 24", "wait 2", "status"], match=r"\[game\].* map=village ")
    s.check("play here", ["map.open forest", "wait 1", "play here", "wait 2", "status"], match=r"\[game\].* map=forest ")
    s.check("play again", ["play again", "wait 2", "status"], match=r"\[game\].* map=forest ")
    s.check("play.title and play.here as commands", ["play.title", "wait 2", "map.open village", "wait 1", "play.here", "wait 3", "status"], match=r"\[game\].* map=village ")
    s.check("a map with setup", ["play village 30 24 setup", "wait 2", "status"], match=r"\[game\].* map=village ")
    s.run()

    g = t.editor(t.example("running"), "running")
    g.do("play village 30 24", "wait 3")
    g.check("the Messages panel: what the game said", ["playmessages clear", "playconsole modifier(\"no_such_skill\")", "playmessages on", "wait 0.8", "playmessages"], match=r"\[playmessages\] 1: .*village.*modifier: 'no_such_skill' is no ability, skill or tool")
    g.shot("messages", 0.8)
    g.check("one kind of message alone", ["playmessages kind script", "wait 0.3", "playmessages kind events"], match=r"\[playmessages\] script:1[\s\S]*\[playmessages\] events:0")
    g.check("a kind there isn't, a message there isn't", ["playmessages kind gossip", "playmessages 9"], match=r"no kind 'gossip'[\s\S]*no message 9")
    g.check("the messages forgotten, every kind again", ["playmessages kind -", "playmessages clear", "wait 0.3", "playmessages"], has="[playmessages] all:0")
    g.check("the own window's log in its place", ["playmessages ownwindow on", "playmessages ownwindow off", "playmessages off"], match=r"all:\d+:ownwindow[\s\S]*\[playmessages\] all:0")
    g.check("a key tap", ["key e", "wait 1", "status"], has="[game]")
    g.check("walking with a key held", ["status", "keyhold down 1", "wait 0.5", "status"], has="[game]")
    g.check("pause", ["pause", "wait 0.5", "status"], has="frame_ms=0.0/0.0")
    g.check("step, speed, resume", ["playstep", "playspeed 4", "resume", "playspeed 1", "wait 0.5", "status"], has="[game]")
    g.check("a flag and a variable", ["playflag walk_flag on", "playvar walk_var 7", "wait 0.5", "status"], has="walk_flag")
    g.check("the State panel", ["playstate on", "wait 1", "labels"], has="walk_var")
    g.shot("state", 0.8)
    g.do("playstate off")
    g.check("the Console", ["playconsole on", "wait 0.5", "playconsole flag(\"walk_flag\")", "wait 0.8", "playconsole"], has="walk_flag")
    g.check("a console line that fails is a script error", ["playconsole no_such_thing()", "wait 0.8", "playerrors"], has="console no_such_thing()")
    g.shot("console", 0.8)
    g.do("playconsole off")
    g.check("go to the error's script", ["playerrors 1", "wait 0.5", "status"], has="names no place in the scripts")
    g.do("tab play", "wait 0.5")
    g.check("Inspect", ["playinspect on", "wait 0.8", "labels"], has="[labels]")
    g.shot("inspect", 0.8)
    g.do("playinspect off")
    g.check("keep the running game as the test setup", ["playkeep", "wait 0.8", "testsetup"], has="flags2:vars1")
    g.check("Test setup forgotten", ["playkeep -", "wait 0.8", "testsetup"], hasnt="flags2")
    g.run()

    o = t.editor(t.example("own"), "own-window")
    o.check("Own window starts the game beside the editor", ["play window", "wait 8", "status"], has="The game runs in its own window", hasnt="failed")
    o.shot("own-window")
    o.run()
    for pid in running_games(t.work.path):
        os.kill(pid, signal.SIGTERM)
        t.note(f"own window: stopped the game it started (pid {pid})")

    # ---- Play with a change not saved.
    st = t.editor(t.example("noplay"), "no-project-play")
    st.check("Play with changes not saved", ["field item potion /value 9", "wait 1", "play start", "wait 3", "status"], match=r"\[game\].* map=village ")
    st.shot("play-unsaved")
    st.run()
