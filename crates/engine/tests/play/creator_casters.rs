//! The character creator walked by its keys to two casters (`runtime/creator/pages.rs`, `rules.rs`): an elf wizard and a
//! human cleric, every ability method (the array placed by the class, point buy, rolled), and every list of choices the
//! pages have (class skills, the Divine Order, a lineage, its casting ability, a skill of the senses, languages, the feats'
//! rows, cantrips and spells, the alignment, the god, the store); what a page won't let go of until it is chosen is said.
//! The hero made is what the pages showed.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};
use crate::creator::{after, click, creator, press, presses, scores, totals_are_the_truth};

/// The class's cantrips and spells of level 1 and the store's goods, in the order the pages list them.
struct Lists {
    cantrips: Vec<String>,
    spells: Vec<String>,
    /// What the starter store sells, in its order.
    store: Vec<String>,
}

impl Lists {
    /// The row of `id` on the spells page: the cantrips, then the spells.
    fn row(&self, id: &str) -> usize {
        let all: Vec<&String> = self.cantrips.iter().chain(&self.spells).collect();
        all.iter().position(|s| *s == id).unwrap_or_else(|| panic!("no {id} in {all:?}"))
    }
}

impl Lists {
    /// The row of item `id` in the store.
    fn goods(&self, id: &str) -> usize {
        self.store.iter().position(|s| s == id).unwrap_or_else(|| panic!("no {id} in {:?}", self.store))
    }
}

/// The creator opened from the title on a copy of the example (without its step *Your party*), and what `class` may learn.
fn open(tmp: &Scratch, class: &str) -> (Game, Lists) {
    example_copy(&tmp.join("proj"));
    rustpg_engine::srd::dice::seed(5);
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.party_building.enabled = false;
    // (Nothing the pages didn't give.)
    project.config.rules.proficiencies.clear();
    let of = |level: u32| project.db.spells.iter().filter(|s| !s.story_only && s.classes.iter().any(|c| c == class) && s.level == level).map(|s| s.id.clone()).collect();
    let shop = project.db.character(&project.config.creation.store).and_then(|d| d.shop.clone()).expect("the starter store");
    let store = shop.items.iter().map(|e| e.item.clone()).filter(|i| project.db.item(i).is_some()).collect();
    let spells = Lists { cantrips: of(0), spells: of(1), store };
    let mut game = Game::new(project, StartOptions { title: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 30);
    press(&mut game, "e");
    frames(&mut game, 20);
    for _ in 0..5 {
        if !creator(&game).is_empty() {
            break;
        }
        press(&mut game, "enter");
        frames(&mut game, 20);
    }
    assert!(creator(&game).contains(" who "), "{}", game.status());
    (game, spells)
}

/// Right on the selected row until the creator's status holds `want`.
fn turn_to(game: &mut Game, want: &str) {
    for _ in 0..24 {
        if creator(game).contains(want) {
            return;
        }
        press(game, "right");
    }
    panic!("never {want}: {}", creator(game));
}

/// Enter: on to the next page, which is `page`.
fn on_to(game: &mut Game, page: &str) {
    press(game, "enter");
    assert!(creator(game).contains(&format!(" {page} ")), "the {page} page: {}", creator(game));
}

/// `[…]` after `key` in the creator's status.
fn listed(game: &Game, key: &str) -> Vec<String> {
    let c = creator(game);
    let at = c.find(&format!("{key}[")).unwrap_or_else(|| panic!("no {key} in {c}")) + key.len() + 1;
    c[at..].split(']').next().unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// Right on this row changes what the page holds under `key`, by one press; the new value.
fn changes(game: &mut Game, key: &str) -> String {
    let before = after(&creator(game), key);
    press(game, "right");
    let now = after(&creator(game), key);
    assert_ne!(now, before, "{key}: {}", creator(game));
    now
}

/// Enter to the end (the store's page takes Start), and the game with its hero.
fn into_the_game(game: &mut Game) {
    assert!(creator(game).contains(" store "), "{}", creator(game));
    presses(game, "up", 2);
    press(game, "enter");
    assert!(creator(game).is_empty(), "the hero is made: {}", creator(game));
    assert!(until(game, 600, |g| !g.fading() && g.status().contains(" abilities=")), "{}", game.status());
}

#[test]
fn an_elf_wizard_bought_by_points_is_what_the_pages_showed() {
    if !crate::common::start("creator_casters::an_elf_wizard_bought_by_points_is_what_the_pages_showed", 1280, 720, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("creator_wizard");
    let (mut game, list) = open(&tmp, "wizard");
    let g = &mut game;

    // Who: an elf.
    press(g, "down");
    turn_to(g, "|elf|");
    // The lineage colours the figure (a drow's skin), so it is a row of this page: after Sex and Body.
    presses(g, "down", 3);
    turn_to(g, "elven-lineage=high-elf");
    on_to(g, "class");
    turn_to(g, "class:wizard(");
    // Two of the class's skills, never the same twice.
    press(g, "down");
    let skills = changes(g, "class:");
    assert_eq!(skills, "wizard(insight+history)[", "past the other row's History");
    press(g, "down");
    changes(g, "class:");
    let skills = after(&creator(g), "class:");
    assert_eq!(skills, "wizard(insight+investigation)[");

    // The background and the scores: the array is placed by the class (INT, WIS, CON, DEX, CHA, STR).
    on_to(g, "background");
    let c = creator(g);
    assert_eq!(scores(&after(&c, " base ")), [8, 12, 13, 15, 14, 10], "the standard array by the class's order: {c}");
    turn_to(g, "bg:sage");
    press(g, "down");
    turn_to(g, " background Point buy ");
    assert_eq!(scores(&after(&creator(g), " base ")), [8, 12, 13, 15, 14, 10], "all 27 points spent: {}", creator(g));
    // Two points of Charisma (10 to 8) are one of Constitution (13 to 14); below 8 and above 15 nothing goes.
    presses(g, "down", 6);
    presses(g, "left", 3);
    presses(g, "up", 3);
    press(g, "right");
    press(g, "right");
    press(g, "down");
    press(g, "right");
    let c = creator(g);
    assert_eq!(scores(&after(&c, " base ")), [8, 12, 14, 15, 14, 8], "{c}");
    // The background's increase: +2 INT, +1 CON.
    presses(g, "down", 3);
    turn_to(g, "background-abilities=int+int+con");
    totals_are_the_truth(&creator(g), [0; 6]);
    // Its money instead of its things; two languages; what the lineage casts with, the senses' skill.
    press(g, "down");
    turn_to(g, "bg:sage(gold)");
    press(g, "down");
    assert_eq!(changes(g, "languages="), "dwarvish+draconic");
    press(g, "down");
    assert_eq!(changes(g, "languages="), "dwarvish+elvish");
    press(g, "down");
    turn_to(g, "elven-spellcasting=cha");
    press(g, "down");
    turn_to(g, "keen-senses=perception");
    let shown = creator(g);
    let total = after(&shown, " total ");
    assert_eq!(scores(&total), [8, 12, 15, 17, 14, 8]);

    // The feat's own rows (Magic Initiate: the background's list is the wizard's): what it casts with, two cantrips and a
    // spell, never the same cantrip twice.
    on_to(g, "feats");
    let feat = |g: &Game| listed(g, "feats").join(",");
    assert_eq!(feat(g), "magic-initiate(list:wizard,casting:int,spell:light,spell:fire-bolt,spell:burning-hands)");
    press(g, "down");
    press(g, "right");
    assert_eq!(feat(g), "magic-initiate(list:wizard,casting:int,spell:acid-splash,spell:fire-bolt,spell:burning-hands)", "past Fire Bolt");
    presses(g, "down", 2);
    press(g, "right");
    assert_eq!(feat(g), "magic-initiate(list:wizard,casting:int,spell:acid-splash,spell:fire-bolt,spell:magic-missile)");

    // The spells: three cantrips and six for the book; more are refused, fewer don't let the page go.
    on_to(g, "spells");
    let mut at = 0;
    let mut tick = |g: &mut Game, id: &str| {
        let to = list.row(id);
        presses(g, if to > at { "down" } else { "up" }, to.abs_diff(at));
        at = to;
        press(g, "right");
    };
    for id in ["light", "ray-of-frost"] {
        tick(g, id);
    }
    // (The page's button: two rows up from the first.)
    let back_and_on = |g: &mut Game, row: usize| {
        presses(g, "up", row + 2);
        press(g, "enter");
        presses(g, "down", row + 2);
    };
    back_and_on(g, list.row("ray-of-frost"));
    assert!(creator(g).contains(" spells Point buy ") && creator(g).contains("msg:Still to choose: Cantrips: 1, Spells: 6. Go on again to leave it so."), "{}", creator(g));
    tick(g, "true-strike");
    tick(g, "chill-touch");
    assert!(creator(g).contains("msg:You know 3 cantrips: drop one first."), "{}", creator(g));
    let book = ["mage-armor", "shield", "sleep", "thunderwave", "detect-magic"];
    for id in book {
        tick(g, id);
    }
    back_and_on(g, list.row("detect-magic"));
    assert!(creator(g).contains("msg:Still to choose: Spells: 1. Go on again to leave it so."), "{}", creator(g));
    tick(g, "find-familiar");
    tick(g, "jump");
    assert!(creator(g).contains("msg:You know 6 spells: drop one first."), "{}", creator(g));
    // One dropped for another.
    presses(g, "up", list.row("jump") - list.row("sleep"));
    press(g, "left");
    presses(g, "down", list.row("jump") - list.row("sleep"));
    press(g, "right");
    let learned = ["light", "ray-of-frost", "true-strike", "mage-armor", "shield", "thunderwave", "detect-magic", "find-familiar", "jump"];
    assert_eq!(listed(g, "spells"), learned);
    presses(g, "up", list.row("jump") + 2);

    // The alignment and the god: a wizard needs none.
    on_to(g, "beliefs");
    turn_to(g, "align:chaotic-good");
    on_to(g, "store");
    // The cart begins with the class's things and the 5 GP that come with them (SRD 5.2.1); a part given back, the choice is
    // the 55 GP alone, which the rest is too dear for.
    let cart = |g: &Game| (listed(g, "cart").join(","), after(&creator(g), "gold:"));
    assert_eq!(cart(g), ("dagger:2 quarterstaff:1 robes:1 scholars-pack:1 spellbook:1".into(), "500/10020".into()));
    let (dagger, torch) = (list.goods("dagger"), list.goods("torch"));
    presses(g, "down", dagger);
    press(g, "left");
    assert_eq!(cart(g), ("dagger:1 quarterstaff:1 robes:1 scholars-pack:1 spellbook:1".into(), "0/5500".into()), "the gold alone");
    // (Start: two rows up from the first.)
    back_and_on(g, dagger);
    assert!(creator(g).contains(" store ") && creator(g).contains("too much: put something back."), "{}", creator(g));
    press(g, "right");
    assert_eq!(cart(g).1, "500/10020", "bought again");
    presses(g, if torch > dagger { "down" } else { "up" }, torch.abs_diff(dagger));
    press(g, "right");
    assert_eq!(cart(g), ("dagger:2 quarterstaff:1 robes:1 scholars-pack:1 spellbook:1 torch:1".into(), "499/10020".into()), "a copper piece's torch");
    presses(g, "up", torch);
    into_the_game(g);

    // The hero: the scores, the proficiencies of class and lineage and background, the languages, the spells of the class and
    // of the feat (its first level spell once for nothing), hit points and armour, and money for the background's things.
    assert_eq!(field(g, "abilities"), total);
    let profs = field(g, "profs");
    for p in ["insight", "investigation", "perception", "arcana", "history", "calligraphers-supplies", "save:int", "save:wis", "simple-weapons"] {
        assert!(profs.split(',').any(|x| x == p), "{p}: {profs}");
    }
    assert_eq!(field(g, "class"), "wizard:1");
    assert_eq!(field(g, "alignment"), "chaotic-good:CG");
    let sheet = field(g, "sheet");
    for part in ["elf|", "|bg:sage|", "|lang:common,dwarvish,elvish|", ";elven-lineage=high-elf;elven-spellcasting=cha;keen-senses=perception;", "|ac:11|", "|hp:8/8|"] {
        assert!(sheet.contains(part), "{part}: {sheet}");
    }
    let mut own: Vec<String> = learned.iter().map(|s| s.to_string()).collect();
    own.sort();
    assert_eq!(g.world.hero.spells.iter().cloned().collect::<Vec<_>>(), own);
    let book = g.status();
    let book = book.split(" spellbook=player[").nth(1).and_then(|b| b.split(']').next()).expect("spellbook=").split(',').map(str::to_string).collect::<Vec<_>>();
    assert!(["acid-splash", "fire-bolt", "magic-missile"].iter().all(|s| book.iter().any(|b| b == s)), "the feat's: {book:?}");
    assert_eq!(field(g, "resources"), "player:arcane-recovery:1/1,player:magic-initiate:magic-missile:1/1");
    assert_eq!(field(g, "money"), (5000 + 499).to_string(), "the background's 50 GP and what the store left of the 5 GP");
    let has = |i: &str| g.world.item_count(i);
    assert_eq!((has("dagger"), has("spellbook"), has("torch"), has("scholars-pack")), (2, 1, 1, 1));
}

#[test]
fn a_human_cleric_rolled_needs_a_god() {
    if !crate::common::start("creator_casters::a_human_cleric_rolled_needs_a_god", 1280, 720, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("creator_cleric");
    let (mut game, list) = open(&tmp, "cleric");
    let g = &mut game;
    // Who: a human woman.
    assert!(creator(g).contains("|human|"), "{}", creator(g));
    presses(g, "down", 2);
    turn_to(g, "|Female|");
    on_to(g, "class");
    turn_to(g, "class:cleric(");
    // Two skills, then the Divine Order.
    presses(g, "down", 3);
    turn_to(g, "divine-order=divine-order-protector");
    turn_to(g, "divine-order=divine-order-thaumaturge");
    turn_to(g, "divine-order=divine-order-protector");
    on_to(g, "background");
    // The array by the cleric's order (WIS, STR, CON, CHA, INT, DEX); rolled: 4d6 each, the highest on Wisdom; again: others.
    turn_to(g, "bg:acolyte");
    press(g, "down");
    turn_to(g, " background Roll 4d6 ");
    let base = |g: &Game| scores(&after(&creator(g), " base "));
    let placed = |b: [i32; 6]| [4, 0, 2, 5, 3, 1].windows(2).all(|w| b[w[0]] >= b[w[1]]) && b.iter().all(|s| (3..=18).contains(s));
    let first = base(g);
    assert!(placed(first), "{first:?}");
    presses(g, "down", 7);
    press(g, "right");
    let again = base(g);
    assert!(again != first && placed(again), "rolled again: {first:?} {again:?}");
    // A rolled score goes to another ability by a swap: the six stay the same.
    presses(g, "up", 6);
    press(g, "right");
    let swapped = base(g);
    let sorted = |mut b: [i32; 6]| {
        b.sort();
        b
    };
    assert!(swapped != again && sorted(swapped) == sorted(again), "{again:?} {swapped:?}");
    totals_are_the_truth(&creator(g), [0; 6]);
    // The increase (+2 WIS, +1 INT), the things kept, the languages, the human's size and skill.
    presses(g, "down", 7);
    turn_to(g, "background-abilities=wis+wis+int");
    totals_are_the_truth(&creator(g), [0; 6]);
    presses(g, "down", 3);
    changes(g, "languages=");
    press(g, "down");
    turn_to(g, "human-size=Small");
    press(g, "down");
    turn_to(g, "skillful=stealth");
    let total = after(&creator(g), " total ");

    // The feats: the background's rows, then the human's own Origin feat, whose rows come with it (Skilled: three skills).
    on_to(g, "feats");
    turn_to(g, "casting:wis");
    presses(g, "down", 4);
    turn_to(g, "versatile=skilled");
    press(g, "down");
    let skilled = |g: &Game| listed(g, "feats").join(",").split("skilled(").nth(1).unwrap_or_default().trim_end_matches(')').to_string();
    let was = skilled(g);
    assert_eq!(was.split(',').count(), 3, "three of them: {was}");
    press(g, "right");
    let three = skilled(g);
    assert_ne!(three, was);
    let mut picked: Vec<String> = three.split(',').map(|s| s.rsplit(':').next().unwrap_or(s).to_string()).collect();
    picked.sort();
    picked.dedup();
    assert_eq!(picked.len(), 3, "never one twice: {three}");

    // The cleric's cantrips; its spells are prepared from its whole list, none learned here. What the acolyte's feat gave
    // already can't be learned again.
    let of_feat = listed(g, "feats").join(",");
    on_to(g, "spells");
    let (had, free): (Vec<String>, Vec<String>) = list.cantrips.iter().cloned().partition(|s| of_feat.contains(&format!("spell:{s}")));
    assert_eq!(had.len(), 2, "Magic Initiate's: {of_feat}");
    let rows = list.row(&free[2]) + 1;
    for cantrip in &list.cantrips[..rows] {
        press(g, "right");
        if had.contains(cantrip) {
            assert!(creator(g).contains("already") && creator(g).contains("(Magic Initiate)"), "{cantrip}: {}", creator(g));
        }
        press(g, "down");
    }
    assert_eq!(listed(g, "spells"), free[..3]);
    presses(g, "up", rows + 2);

    // A cleric worships someone: without a god the page stays.
    on_to(g, "beliefs");
    press(g, "down");
    turn_to(g, " god:-");
    press(g, "enter");
    assert!(creator(g).contains(" beliefs ") && creator(g).contains("msg:Your class needs a god: choose one."), "{}", creator(g));
    press(g, "right");
    let god = after(&creator(g), " god:");
    assert_ne!(god, "-");
    on_to(g, "store");
    // (A click on a tab of the store: only that kind of goods.)
    let armor = g.creator_tab_pos("armor").expect("the store's armour");
    click(g, armor);
    assert!(creator(g).contains(" tab:armor/") && !creator(g).contains(&format!("/{} ", list.store.len())), "{}", creator(g));
    let all = g.creator_tab_pos("all").expect("everything");
    click(g, all);
    assert!(creator(g).contains(&format!(" tab:all/{} ", list.store.len())), "{}", creator(g));
    into_the_game(g);

    // The hero: what was rolled and picked, dressed in the class's things, with the background's in the bag.
    assert_eq!(field(g, "abilities"), total);
    let profs = field(g, "profs");
    for p in ["heavy-armor", "martial-weapons", "stealth", "history", "insight", "religion", "save:wis", "save:cha"].into_iter().chain(picked.iter().map(String::as_str)) {
        assert!(profs.split(',').any(|x| x == p), "{p}: {profs}");
    }
    assert_eq!((field(g, "class"), field(g, "feats")), ("cleric:1".into(), "magic-initiate,skilled".into()));
    assert!(field(g, "god").starts_with(&format!("{god}:")), "{}", field(g, "god"));
    assert!(field(g, "sheet").contains("human-size=Small") && field(g, "sheet").contains("|ac:"), "{}", field(g, "sheet"));
    let mut own = free[..3].to_vec();
    own.sort();
    assert_eq!(g.world.hero.spells.iter().cloned().collect::<Vec<_>>(), own);
    assert_eq!(field(g, "armor"), "medium-armor+shield");
    assert!(field(g, "weapon").starts_with("mace:"), "{}", field(g, "weapon"));
    assert_eq!((g.world.item_count("book"), g.world.item_count("parchment-one-sheet"), g.world.item_count("priests-pack")), (1, 10, 1), "the acolyte's things");
}
