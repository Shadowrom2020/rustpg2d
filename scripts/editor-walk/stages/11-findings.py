"""The smaller findings of Documentation/dev/complete-test-editor.md, each asked for on purpose with
its picture: all were mended on 2026-12-23, and a FAIL line here says one is back."""


def stage(t):
    s = t.editor(t.example(), "findings")
    s.check("E3 the Project browser's filter has a name", "labels Filter", match=r'TextInput "[^"]*[Ff]ilter')
    s.do("clickon Filter the project", "type zzzz", "wait 0.8")
    s.shot("E9-filter-nothing")
    s.check("E9 a filter that finds nothing says so", "labels othing", match=r'\[labels\] (?:\d{1,2}|[12]\d\d),\d+ \S+ Label "[^"]*(?:[Nn]othing|[Nn]o match)')
    s.do("press ctrl+a", "press backspace", "press Escape")
    # (A page's own part of the manual: never the top of chapter 5.)
    for page, chapter in (("hero-party", "06-"), ("rules", "09-"), ("world", "09-"), ("look-feel", "05-"), ("title-menus", "05-"), ("languages", "12-"), ("scripts-plugins", "18-")):
        s.check(f"E10 F1 on settings:{page}", [f"tab settings:{page}", "wait 0.8", "help topic", "wait 0.8"], has=f"chapter={chapter}", hasnt=["at=- ", "at=5-definitions"])
    s.shot("E10-help")
    s.check("E11 History says which definition a tag or a deletion was of", ["meta.tag item potion walk", "defs.delete item apple force", "wait 1", "tab history", "wait 0.8", "labels definitions"], match=r'Label "[^"]*[Aa]pple')
    s.shot("E11-history")
    s.do("edit.undo", "edit.undo")
    s.do("tab kind:model", "wait 3")
    s.shot("E13-model-cards", 1.5)
    s.check("E14 a party member that does not exist is refused", ["testsetup party nobody_at_all on", "wait 0.8", "testsetup"], hasnt="party1")
    s.do("testsetup open", "wait 1")
    s.shot("E14-testsetup")
    s.do("testsetup party nobody_at_all off", "testsetup close")
    s.check("E21 names open of a name that is not there says so", ["names open flag nobody_at_all", "wait 0.8"], has="not opened")
    s.check("E20 help open brings the Help tab in front", ["tab overview", "wait 0.5", "help open 01-getting-started.md", "wait 1", "status"], has="focus=help")
    s.do("tab overview", "size 900 600", "wait 1.5")
    s.shot("E12-overview-small", 1.0)
    s.run()

    n = t.editor(None, "new-project")
    n.check("E15 a new game made with the home screen's defaults has no warning", [f"project new {t.fresh('new')}", "wait 4", "check.problems"], has="0 errors, 0 warnings")
    n.shot("E15-new-project", 1.0)
    n.run()
