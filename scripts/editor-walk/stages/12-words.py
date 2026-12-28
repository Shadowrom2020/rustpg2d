"""The script words no other stage uses: all fields, a bulk change, the pointer held and dragged."""


def stage(t):
    s = t.editor(t.example(), "words")
    s.check("all fields", ["tab def:item:potion", "wait 1", "allfields on", "wait 0.8", "labels", "allfields off"], has="[labels]")
    s.check("a change of many at once is one step", ["tab kind:item", "wait 2", "bulk item potion,apple value set 33", "wait 1", "status"], has="history=1/")
    s.check("its values, then taken back", ["field item potion /value 33", "edit.undo", "wait 0.8", "status"], has="status")
    s.check("the pointer over a control, F1 about its field", ["tab def:item:potion", "wait 1", "hoveron Value label", "press F1", "wait 1", "help topic"], has="[help]")
    s.check("a drag held and let go", ["map.open village", "wait 2", "maptool select", "mapdrag 30 20 33 23 alt hold", "wait 0.8", "maprelease", "wait 0.8", "status"], match=r"sel=\[r")
    s.check("a panel dragged by hand", ["draghold 298 400 340 400", "wait 0.5", "dragrelease", "drag 340 400 298 400", "wait 0.5", "status"], has="[status]")
    s.shot("dragged", 1.0)
    s.run()
