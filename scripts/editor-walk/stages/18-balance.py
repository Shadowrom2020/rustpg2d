"""The Balance page: the example's fights listed with their difficulty for the party and a lone hero, one made too hard by more foes placed beside
it and marked, its row followed to its map; the party asked about, a map's own level, the tables of creatures and items sorted."""

def stage(t):
    proj = t.example()
    s = t.editor(proj, "fights")
    s.do("tab balance", "wait 1")
    s.check("the example's fights are listed", ["balance list"], has=["forest | rat_den | - | 1 | 75 | Low | ", "forest | wolf_hollow | - | 1 | 350 | High | ", "wilds | orc_camp_m + orc_camp_f and 2 beside | - | 3 | 700 | Moderate | "])
    s.check("none is above High at the level it is meant for", "balance", has=["view=fights size=4 level=own accept=high ", " marked=0 "])
    s.shot("1-fights")
    s.check("a lower limit marks more", ["balance accept moderate", "balance", "balance marked on", "balance list", "balance marked off", "balance accept high"], has=["forest | wolf_hollow | Too hard | 1 | 350 | High "], hasnt=["rat_den"])
    # Three dire wolves (200 XP each) beside the wolves' hollow: 950 XP, past High (400) for four of level 1.
    s.do("map.open forest", "wait 1", "map.place character dire-wolf 45 7", "map.place character dire-wolf 48 7", "map.place character dire-wolf 50 8", "wait 0.3", "tab balance", "wait 0.6")
    s.check("made too hard it is marked", ["balance", "balance marked on", "balance list"], has=[" marked=1 ", "1: forest | wolf_hollow and 3 beside | Too hard | 1 | 950 | Deadly | "])
    s.do("balance marked off", "wait 0.3")
    s.shot("2-one-too-hard")
    s.check("Undo takes the mark away", ["edit.undo", "edit.undo", "edit.undo", "wait 0.4", "balance", "edit.redo", "edit.redo", "edit.redo", "wait 0.4", "balance"], has=[" marked=0 ", " marked=1 "])
    s.check("a click on the row goes to its map", ["clickon wolf_hollow and 3 beside", "wait 1", "status"], has="[mapview] map=forest ", match=r"sel=\[z(one)?:?61")
    s.shot("3-its-place")
    s.do("tab balance", "wait 0.4")
    s.check("a party of another size and level", ["balance size 1", "balance level 5", "balance size own", "balance level own"], has=["size=1 level=5 ", "size=4 level=own "])
    s.check("a map's own level counts where a zone says none", ["map.open mine_depths", "wait 1", "map.settings /party_level 5", "wait 0.3", "tab balance", "wait 0.4", "balance find mine_depths", "balance list", "balance find -"],
            has=["mine_depths | spider_lair and 1 beside | - | 2 | ", "mine_depths | pool_magmin at 36, 7 | - | 5 | 100 | Low | "])
    s.check("creatures sorted by challenge, as numbers", ["balance view creatures", "balance sort challenge down", "wait 0.4", "balance list"], has=["[balance] 1: Troll | 5 | 1800 | 94 | 15 | "])
    s.shot("4-creatures")
    s.check("a click on a head sorts by it", ["clickon Hit points", "wait 0.4", "balance"], has=["view=creatures ", " sort=hit-points"])
    s.check("items sorted by price", ["balance view items", "balance sort price down", "wait 0.4", "balance"], has=["view=items ", " sort=price:down"])
    s.shot("5-items")
    s.check("a row's definition is opened", ["balance find longsword", "balance go 1", "wait 0.6", "status"], has=["[balance] went to ", "def:item:"])
    s.run()
