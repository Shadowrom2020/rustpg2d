//! The rules of a new hero as the creator applies them, on the example's classes, backgrounds and races: no window and nothing
//! drawn (a game needs a graphics device for its models: the tests that make one are skipped without one). What the pages look
//! like and how keys and clicks walk them is `tests/play/creator.rs`.

use super::*;
use crate::project::Project;
use crate::runtime::StartOptions;
use Ability::*;

fn example() -> Project {
    Project::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project")).expect("the example loads")
}

/// The example with the creator open on its first page (without the step *Your party*, so the last page makes the hero);
/// `None` without a graphics device.
fn opened() -> Option<Game> {
    if let Err(e) = gfx::init_headless(320, 180) {
        assert!(std::env::var("RUSTPG_GPU_TESTS").map_or(true, |v| v != "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return None;
    }
    let mut project = example();
    project.config.party_building.enabled = false;
    let mut g = Game::new(project, StartOptions { map: Some("farmhouse_cellar".into()), silent: true, ..Default::default() }).expect("the game starts");
    g.open_creator();
    Some(g)
}

/// What the creator holds.
fn c(g: &Game) -> &Creator {
    g.creator.as_ref().expect("the creator is open")
}

/// The same, changed by `f`.
fn set(g: &mut Game, f: impl FnOnce(&mut Creator)) {
    f(g.creator.as_mut().expect("the creator is open"));
}

/// Steps `row` until `ok` says it is where it should be.
fn step_until(g: &mut Game, row: Row, ok: impl Fn(&Game) -> bool) {
    for _ in 0..60 {
        if ok(g) {
            return;
        }
        g.change_row(row, 1);
    }
    panic!("{row:?} never got there");
}

fn choose_class(g: &mut Game, id: &str) {
    step_until(g, Row::Class, |g| g.creator_class(c(g)).is_some_and(|cl| cl.id == id));
}

fn choose_background(g: &mut Game, id: &str) {
    step_until(g, Row::Background, |g| g.creator_background(c(g)).is_some_and(|b| b.id == id));
}

/// The line under the page, taken away.
fn said(g: &mut Game) -> String {
    g.creator.as_mut().and_then(|c| c.message.take()).map(|(t, _)| t).unwrap_or_default()
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

// ---- scores

/// The SRD 5.2.1's table *Standard Array by Class*, written out here (STR DEX CON INT WIS CHA), so the example's classes are
/// checked against the rules and not against themselves.
const STANDARD_ARRAY_BY_CLASS: [(&str, [i32; 6]); 12] = [
    ("barbarian", [15, 13, 14, 10, 12, 8]),
    ("bard", [8, 14, 12, 13, 10, 15]),
    ("cleric", [14, 8, 13, 10, 15, 12]),
    ("druid", [8, 12, 14, 13, 15, 10]),
    ("fighter", [15, 14, 13, 8, 10, 12]),
    ("monk", [12, 15, 13, 10, 14, 8]),
    ("paladin", [15, 10, 13, 8, 12, 14]),
    ("ranger", [12, 15, 13, 8, 14, 10]),
    ("rogue", [12, 15, 13, 14, 10, 8]),
    ("sorcerer", [10, 13, 14, 8, 12, 15]),
    ("warlock", [8, 14, 13, 12, 10, 15]),
    ("wizard", [8, 12, 13, 15, 14, 10]),
];

/// The SRD's array of a class.
fn srd_array(class: &str) -> Abilities {
    Abilities(STANDARD_ARRAY_BY_CLASS.iter().find(|(id, _)| *id == class).unwrap_or_else(|| panic!("no class {class} in the SRD's table")).1)
}

#[test]
fn the_scores_start_placed_by_the_class() {
    let p = example();
    for (id, _) in STANDARD_ARRAY_BY_CLASS {
        let cl = p.db.class(id).unwrap_or_else(|| panic!("no class {id}"));
        assert_eq!(Game::method_start(AbilityMethod::Standard, Some(cl)), srd_array(id), "{id}: the SRD's array (STR DEX CON INT WIS CHA)");
    }
    assert_eq!(Game::method_start(AbilityMethod::Standard, None), Abilities([15, 14, 13, 12, 10, 8]), "without a class: the usual order");
    crate::srd::dice::seed(3);
    for cl in &p.db.classes {
        let order = ability_order(Some(cl));
        assert_eq!(order.len(), 6, "{}: every ability once: {order:?}", cl.id);
        assert!(Ability::ALL.iter().all(|a| order.contains(a)), "{}: {order:?}", cl.id);
        let scores = |m: AbilityMethod| {
            let s = Game::method_start(m, Some(cl));
            order.iter().map(|a| s.score(*a)).collect::<Vec<_>>()
        };
        assert_eq!(scores(AbilityMethod::Standard), [15, 14, 13, 12, 10, 8], "{}", cl.id);
        assert_eq!(scores(AbilityMethod::PointBuy), [15, 14, 13, 12, 10, 8], "{}: point buy starts from the array", cl.id);
        let rolled = scores(AbilityMethod::Roll);
        assert!(rolled.windows(2).all(|w| w[0] >= w[1]) && rolled.iter().all(|s| (3..=18).contains(s)), "{}: the rolls placed the same way: {rolled:?}", cl.id);
    }
    // An order that names only some: the others follow as usual; a word that is no ability is passed over.
    let cl = ClassDef { ability_order: strings(&["wis", "luck", "con"]), ..Default::default() };
    assert_eq!(ability_order(Some(&cl)), [Wis, Con, Str, Dex, Int, Cha]);
}

#[test]
fn point_buy_keeps_its_27_points_and_the_array_its_values() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    let spent = |g: &Game| abilities::point_buy_spent(&c(g).base);
    step_until(&mut g, Row::Method, |g| g.creator_method(c(g)) == Some(AbilityMethod::PointBuy));
    let start = Abilities([15, 14, 13, 8, 10, 12]);
    assert_eq!(start, srd_array("fighter"));
    assert_eq!((c(&g).base, spent(&g)), (start, Some(27)), "the array costs the whole budget");
    g.change_score(Con as usize, 1);
    assert_eq!(c(&g).base, start, "no point left for CON 14");
    g.change_score(Str as usize, 1);
    g.change_score(Int as usize, -1);
    assert_eq!(c(&g).base, start, "nothing above 15 or below 8");
    // STR 15 -> 14 gives 2 points back (9 - 7), CON 13 -> 14 costs 2 (7 - 5).
    g.change_score(Str as usize, -1);
    assert_eq!(spent(&g), Some(25));
    g.change_score(Con as usize, 1);
    assert_eq!((c(&g).base, spent(&g)), (Abilities([14, 14, 14, 8, 10, 12]), Some(27)));

    // The array and the rolls only change places.
    step_until(&mut g, Row::Method, |g| g.creator_method(c(g)) == Some(AbilityMethod::Standard));
    assert_eq!(c(&g).base, start, "another method starts from its own scores");
    for (i, step) in [(0, -1), (3, 1), (3, 1), (5, -1), (1, 1)] {
        g.change_score(i, step);
        let mut v = c(&g).base.0;
        v.sort_unstable();
        assert_eq!(v, [8, 10, 12, 13, 14, 15], "the six values stay: {:?}", c(&g).base);
    }
    // Another class picked: its order when the page is reached again.
    set(&mut g, |c| c.page = Page::Class);
    choose_class(&mut g, "wizard");
    g.creator_forward();
    assert_eq!((c(&g).page, c(&g).base), (Page::Background, srd_array("wizard")));
}

#[test]
fn an_increase_stops_at_20() {
    // (The rule alone.)
    let before = Abilities([19, 18, 10, 20, 10, 10]);
    assert_eq!(Game::increase_of(&[Str, Str, Dex]), [2, 1, 0, 0, 0, 0]);
    assert_eq!(Game::passes_20(&before, &[Str, Str, Dex]), Some(Str), "19 + 2");
    assert_eq!(Game::passes_20(&before, &[Dex, Dex, Str]), None, "18 + 2 and 19 + 1");
    assert_eq!(Game::passes_20(&before, &[Int]), Some(Int), "20 + 1");
    assert_eq!(Game::passes_20(&before, &[]), None, "a 20 of its own is no increase");

    // A race that gives STR +4: 15 + 4 = 19.
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    for r in &mut g.project.db.races {
        r.ability_bonuses = [("str".to_string(), 4)].into();
    }
    choose_background(&mut g, "soldier");
    assert_eq!(g.creator_before_increase(c(&g)).score(Str), 19);
    assert_eq!(g.creator_points(c(&g)), [Dex, Dex, Str], "the first way that keeps STR within 20");
    // STR's +1 clicked would become the +2: refused, and said.
    g.click_increase(Str);
    assert_eq!((g.creator_points(c(&g)), said(&mut g).as_str()), (vec![Dex, Dex, Str], "STR can't go above 20."));
    // Stepping passes the two ways with STR +2 over.
    let mut seen = Vec::new();
    for _ in 0..5 {
        seen.push(g.creator_points(c(&g)));
        g.step_increase(1);
    }
    assert_eq!(seen, [vec![Dex, Dex, Str], vec![Dex, Dex, Con], vec![Con, Con, Str], vec![Con, Con, Dex], vec![Str, Dex, Con]]);
    assert_eq!(g.creator_points(c(&g)), seen[0], "around again");
    // The hero never has more than 20, whatever is asked of the rule itself.
    let hero = crate::races::build_hero(g.creator_race(c(&g)).as_ref(), &g.project.config.rules, Some(c(&g).base), &[(crate::backgrounds::ABILITY_POINTS.to_string(), strings(&["str", "str", "dex"]))].into(), g.creator_background(c(&g)), None);
    assert_eq!(hero.abilities.score(Str), 20);
}

// ---- the background

#[test]
fn a_background_gives_its_increase_skills_feat_and_things() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    let backgrounds = g.project.db.backgrounds.clone();
    assert!(backgrounds.len() >= 4, "the SRD's four at least");
    let base = c(&g).base;
    for b in &backgrounds {
        choose_background(&mut g, &b.id);
        let said_of = |what: &str| format!("{}: {what}", b.id);
        // +2 to its first ability and +1 to its second as it is picked, nothing else raised.
        assert_eq!(g.creator_points(c(&g)), [b.ability_scores[0], b.ability_scores[0], b.ability_scores[1]], "{}", said_of("its increase"));
        let hero = g.creator_hero(c(&g));
        for a in Ability::ALL {
            let want = base.score(a) + if a == b.ability_scores[0] { 2 } else { i32::from(a == b.ability_scores[1]) };
            assert_eq!(hero.abilities.score(a), want, "{}", said_of(a.id()));
        }
        // Every way: three points on its own abilities, two at most on one.
        let ways = g.creator_increases(c(&g));
        assert_eq!(ways.len(), 7, "{}", said_of("six ways of +2 and +1, one of +1 each"));
        for w in ways {
            assert!(w.len() == 3 && w.iter().all(|a| b.ability_scores.contains(a)) && Game::increase_of(&w).iter().all(|n| *n <= 2), "{}", said_of(&format!("{w:?}")));
        }
        // The SRD's two skills and one tool, one Origin feat.
        for p in &b.proficiencies {
            assert!(hero.proficiencies.contains(&crate::srd::abilities::proficiency_id(p)), "{}", said_of(p));
        }
        let skills = b.proficiencies.iter().filter(|p| crate::srd::abilities::SKILLS.iter().any(|s| s.0 == p.as_str())).count();
        assert_eq!((skills, b.proficiencies.len()), (2, 3), "{}", said_of("two skills and a tool"));
        let feat = &g.creator_feats(c(&g))[0];
        assert_eq!(feat.id, b.feat, "{}", said_of("its feat"));
        assert!(feat.picks.starts_with(&b.feat_picks), "{}", said_of("with the spell list it names"));
        assert_eq!(b.gold, 50, "{}", said_of("or 50 GP"));
        // Common and the two chosen (more with a background that gives some): all different.
        let langs = hero.languages.len();
        assert_eq!(langs, 3 + b.language_choices as usize, "{}", said_of(&format!("{:?}", hero.languages)));
        assert!(hero.languages.contains("common"));
        assert!(g.bg_language_options(c(&g), g.creator_race(c(&g)).as_ref()).iter().all(|l| l != "common"), "{}", said_of("what is known isn't offered"));
    }
    // None chosen: nothing of it.
    step_until(&mut g, Row::Background, |g| g.creator_background(c(g)).is_none());
    assert!(g.creator_points(c(&g)).is_empty());
    assert_eq!(g.creator_hero(c(&g)).abilities, base);
}

#[test]
fn a_click_moves_the_increase() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    choose_background(&mut g, "soldier");
    let mut click = |a: Ability| {
        g.click_increase(a);
        Game::increase_of(&g.creator_points(c(&g)))[..3].to_vec()
    };
    // STR +2, DEX +1, CON +0 at first.
    assert_eq!(click(Dex), [1, 2, 0], "the +1 and the +2 change places");
    assert_eq!(click(Con), [0, 2, 1], "one without takes the +1");
    assert_eq!(click(Dex), [1, 1, 1], "the +2 becomes +1 to each");
    assert_eq!(click(Con), [1, 0, 2], "from +1 each: the +2 here, the +1 on the next");
    assert_eq!(click(Int), [1, 0, 2], "none of the background's three: nothing");
}

// ---- what is picked

#[test]
fn picks_are_as_many_as_asked_and_all_different() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    for id in g.project.db.classes.iter().map(|cl| cl.id.clone()).collect::<Vec<_>>() {
        choose_class(&mut g, &id);
        let cl = g.creator_class(c(&g)).unwrap().clone();
        for slot in 0..cl.skill_choices as usize {
            for _ in 0..cl.skill_options.len() {
                let skills = g.creator_class_skills(c(&g));
                let mut one = skills.clone();
                one.sort();
                one.dedup();
                assert_eq!((skills.len(), one.len()), (cl.skill_choices as usize, cl.skill_choices as usize), "{id}: {skills:?}");
                assert!(skills.iter().all(|s| cl.skill_options.contains(s)), "{id}: {skills:?}");
                g.change_row(Row::ClassSkill(slot), 1);
            }
        }
    }
    // The defaults of a choice: the first ones not taken yet, no more than there are.
    set(&mut g, |c| {
        c.picks = [(0, vec![2]), (1, vec![1, 0, 3])].into();
        c.bg_langs = vec![1];
        c.class_skills = vec![1, 0, 2];
    });
    let c = c(&g);
    assert_eq!(Game::picked(c, 0, 3, 5), [2, 0, 1]);
    assert_eq!(Game::picked(c, 1, 2, 5), [1, 0], "one choice fewer than was picked");
    assert_eq!(Game::picked(c, 7, 4, 2), [0, 1], "only two to choose from");
    assert_eq!(Game::bg_picked(c, 2, 9), [1, 0]);
    assert_eq!(Game::picks_beside(&[1, 0, 2], 4, 9, &[]), [1, 0, 2, 3]);
    // One held from elsewhere is passed over, picked or not, until nothing else is left.
    assert_eq!(Game::picks_beside(&[1, 4, 2], 3, 9, &[0, 1]), [4, 2, 3]);
    assert_eq!(Game::picks_beside(&[], 2, 3, &[0, 1]), [2, 0]);
}

#[test]
fn a_skill_the_hero_has_already_cant_be_picked_again() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    choose_class(&mut g, "fighter");
    step_until(&mut g, Row::Race, |g| g.creator_race(c(g)).is_some_and(|r| r.id == "human"));
    step_until(&mut g, Row::ClassSkill(0), |g| g.creator_class_skills(c(g))[0] == "athletics");
    step_until(&mut g, Row::ClassSkill(1), |g| g.creator_class_skills(c(g))[1] == "perception");
    // The background's page: a soldier has Athletics and Intimidation; the class gives another skill, and that is said.
    set(&mut g, |c| (c.page, c.background_seen) = (Page::Background, true));
    choose_background(&mut g, "soldier");
    let skills = g.creator_class_skills(c(&g));
    assert_eq!(skills.len(), 2);
    assert!(skills.contains(&"perception".to_string()) && !skills.contains(&"athletics".to_string()), "{skills:?}");
    assert!(said(&mut g).starts_with("Athletics is the background's now, the class gives "));
    // Stepping through never reaches one of the background's, and the human's own pick none of all these.
    for _ in 0..12 {
        g.change_row(Row::ClassSkill(0), 1);
        g.change_row(Row::Choice(1, 0), 1);
        let skills = g.creator_class_skills(c(&g));
        let own = g.creator_choices(c(&g))["skillful"].clone();
        for s in ["athletics", "intimidation"] {
            assert!(!skills.iter().chain(&own).any(|x| x == s), "{s} twice: {skills:?} {own:?}");
        }
        assert!(!skills.contains(&own[0]), "{own:?} twice: {skills:?}");
    }
    let held = g.held_for_class(c(&g));
    assert!(held.contains(&("athletics".to_string(), "Soldier".to_string())), "said where it is from: {held:?}");
}

#[test]
fn a_cantrip_the_hero_has_already_cant_be_picked_again() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    // An elf's lineage gives a cantrip, a sage's Magic Initiate two of the wizard's list.
    choose_class(&mut g, "wizard");
    step_until(&mut g, Row::Race, |g| g.creator_race(c(g)).is_some_and(|r| r.id == "high-elf" || r.id == "elf"));
    choose_background(&mut g, "sage");
    set(&mut g, |c| c.page = Page::Spells);
    let held = g.held_cantrips(c(&g));
    let feat = g.feat_cantrips(c(&g), FeatFrom::Background);
    let race = g.own_cantrips(c(&g));
    assert!(!race.is_empty() && feat.len() == 2, "the race's {race:?}, the feat's {feat:?}");
    assert!(feat.iter().all(|(id, _)| !race.iter().any(|(r, _)| r == id)), "the feat offers none of the race's");
    let list = g.creator_spell_list(c(&g));
    let mut tried = 0;
    for (k, (id, _)) in list.iter().enumerate().filter(|(_, (_, cantrip))| *cantrip) {
        let Some((_, whence)) = held.iter().find(|(h, _)| h == id) else { continue };
        g.toggle_spell(k);
        assert!(c(&g).spells.is_empty(), "{id} was picked twice");
        assert!(said(&mut g).ends_with(&format!(": already yours ({whence})")));
        tried += 1;
    }
    assert!(tried >= 2, "the feat's cantrips are in the class's list too");
}

// ---- the starting equipment and gold

#[test]
fn the_kit_always_fits_the_purse() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    // The SRD 5.2.1's starting gold (each class's last starting equipment option), in GP.
    let gold = [("barbarian", 75), ("bard", 90), ("cleric", 110), ("druid", 50), ("fighter", 155), ("monk", 50), ("paladin", 150), ("ranger", 150), ("rogue", 100), ("sorcerer", 50), ("warlock", 100), ("wizard", 55)];
    assert_eq!(g.project.db.classes.len(), gold.len());
    for (id, gp) in gold {
        choose_class(&mut g, id);
        let cl = g.creator_class(c(&g)).unwrap().clone();
        assert_eq!(cl.starting_gold_cp(), gp * 100, "{id}");
        let (kit, value) = g.creator_kit(c(&g));
        // (What the store doesn't sell isn't in the cart.)
        let sold = g.creator_store_all(c(&g));
        let want: BTreeMap<String, u32> = cl.equipment.iter().filter(|s| sold.iter().any(|(i, _)| *i == s.item)).map(|s| (s.item.clone(), s.count)).collect();
        assert_eq!(kit, want, "{id}: its starting equipment as far as the store sells it");
        set(&mut g, |c| c.cart = kit);
        // (The SRD's gold beside the equipment: the kit's price and it are the gold alone, but for the wizard, whose kit is dearer.)
        assert_eq!(g.creator_purse(c(&g)), ((value + cl.equipment_gold * 100).max(gp * 100), value), "{id}: the equipment with its gold, or the gold alone");
    }
    // The wizard: the equipment and 5 GP, or 55 GP.
    choose_class(&mut g, "wizard");
    set(&mut g, |c| c.page = Page::Store);
    let kit = g.creator_kit(c(&g)).0;
    set(&mut g, |c| c.cart = kit);
    let (budget, spent) = g.creator_purse(c(&g));
    assert_eq!(budget - spent, 500, "5 GP beside the whole equipment");
    let robe = g.creator_store(c(&g)).iter().position(|(id, _)| id == "robes").expect("the store sells robes");
    g.change_cart(robe, false);
    assert_eq!(g.creator_purse(c(&g)).0, 5_500, "a part put back: the gold alone");
    assert!(g.creator_page_missing(c(&g)).is_some_and(|t| t.ends_with("too much: put something back.")));
    g.change_cart(robe, true);
    assert_eq!((g.creator_purse(c(&g)), g.creator_page_missing(c(&g))), ((budget, spent), None), "bought again: the equipment with its gold");
    // Dice are their average, a number is itself, nothing is no gold.
    let of = |s: &str| ClassDef { starting_gold: s.into(), ..Default::default() }.starting_gold_cp();
    assert_eq!((of("5d4x10"), of("5d4"), of("155"), of("")), (12_500, 1_250, 15_500, 0));

    // Bought until the purse says no; put back, its price is free again.
    choose_class(&mut g, "fighter");
    set(&mut g, |c| c.page = Page::Store);
    let stock = g.creator_store(c(&g));
    let k = stock.iter().position(|(id, _)| id == "javelin").expect("the store sells javelins");
    let price = stock[k].1;
    let mut n = 0;
    while said(&mut g).is_empty() {
        g.change_cart(k, true);
        n += 1;
        assert!(n < 1000, "the purse never empties");
    }
    let (budget, spent) = g.creator_purse(c(&g));
    assert!(spent <= budget && spent + price > budget, "{spent} of {budget} spent, a javelin costs {price}");
    assert_eq!(c(&g).cart.get("javelin"), Some(&(n - 1)), "the one too many isn't in the cart");
    g.change_cart(k, false);
    assert_eq!(g.creator_purse(c(&g)).1, spent - price);
    for _ in 0..n {
        g.change_cart(k, false);
    }
    assert!(c(&g).cart.is_empty(), "never fewer than none");
}

// ---- what a page refuses

#[test]
fn a_page_isnt_left_before_it_is_done() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    // The hero may go without a name (it gets the default one), a member may not.
    set(&mut g, |c| c.name = "  ".into());
    assert_eq!(g.creator_page_missing(c(&g)), None);
    set(&mut g, |c| c.for_member = true);
    g.creator_forward();
    assert_eq!((c(&g).page, said(&mut g).as_str()), (Page::Who, "Give the new member a name."));
    let mut hero = c(&g).clone();
    (hero.name, hero.for_member) = ("Brannoch".into(), false);
    g.open_party_builder(Some(hero));
    set(&mut g, |c| c.name = " brannoch ".into());
    g.creator_forward();
    assert_eq!((c(&g).page, said(&mut g).as_str()), (Page::Who, "brannoch is taken: choose another name."));
    set(&mut g, |c| c.name = "Ysolde".into());
    g.creator_forward();
    assert_eq!(c(&g).page, Page::Class);

    // A wizard: three cantrips and six spells, no more and no fewer.
    choose_class(&mut g, "wizard");
    set(&mut g, |c| c.page = Page::Spells);
    let list = g.creator_spell_list(c(&g));
    let (nc, ns, _, _) = g.creator_spell_choices(c(&g));
    assert_eq!((nc, ns), (3, 6));
    g.creator_forward();
    assert_eq!((c(&g).page, said(&mut g).as_str()), (Page::Spells, "Still to choose: Cantrips: 3, Spells: 6. Go on again to leave it so."));
    // (Those the background's feat gives can't be picked: `a_cantrip_the_hero_has_already_cant_be_picked_again`.)
    let held = g.held_cantrips(c(&g));
    let of = |cantrip: bool| (0..list.len()).filter(|k| list[*k].1 == cantrip && !held.iter().any(|(h, _)| *h == list[*k].0)).collect::<Vec<_>>();
    let (cantrips, spells) = (of(true), of(false));
    cantrips[..3].iter().for_each(|k| g.toggle_spell(*k));
    g.toggle_spell(cantrips[3]);
    assert_eq!((g.creator_spell_counts(c(&g)), said(&mut g).as_str()), ((3, 0), "You know 3 cantrips: drop one first."));
    spells[..5].iter().for_each(|k| g.toggle_spell(*k));
    g.creator_forward();
    assert_eq!((c(&g).page, said(&mut g).as_str()), (Page::Spells, "Still to choose: Spells: 1. Go on again to leave it so."));
    g.toggle_spell(spells[5]);
    g.toggle_spell(spells[6]);
    assert_eq!((g.creator_spell_counts(c(&g)), said(&mut g).as_str()), ((3, 6), "You know 6 spells: drop one first."));
    g.toggle_spell(spells[0]);
    g.toggle_spell(spells[6]);
    assert_eq!(g.creator_spell_counts(c(&g)), (3, 6), "one dropped, another picked");
    g.creator_forward();
    assert_eq!(c(&g).page, Page::Beliefs);
    // One left out: said once, and the next press goes on.
    set(&mut g, |c| c.page = Page::Spells);
    g.toggle_spell(spells[6]);
    g.creator_forward();
    assert_eq!((c(&g).page, said(&mut g).as_str()), (Page::Spells, "Still to choose: Spells: 1. Go on again to leave it so."));
    g.creator_forward();
    assert_eq!(c(&g).page, Page::Beliefs);

    // A wizard needs no god, a cleric does.
    assert_eq!(g.creator_page_missing(c(&g)), None);
    choose_class(&mut g, "cleric");
    g.creator_forward();
    assert_eq!((c(&g).page, said(&mut g).as_str()), (Page::Beliefs, "Your class needs a god: choose one."));
    g.change_row(Row::God, 1);
    g.creator_forward();
    assert_eq!(c(&g).page, Page::Store);
    // A god chosen, then none again: a fighter may.
    choose_class(&mut g, "fighter");
    set(&mut g, |c| (c.page, c.god) = (Page::Beliefs, 0));
    assert_eq!(g.creator_page_missing(c(&g)), None);
}

#[test]
fn points_not_spent_are_said_before_the_end() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    choose_class(&mut g, "fighter");
    step_until(&mut g, Row::Method, |g| g.creator_method(c(g)) == Some(AbilityMethod::PointBuy));
    // STR 15 -> 13: four points free.
    g.change_score(Str as usize, -1);
    g.change_score(Str as usize, -1);
    assert_eq!(g.points_left(c(&g)), 4);
    set(&mut g, |c| c.page = Page::Store);
    g.creator_forward();
    assert!(g.creator.is_some(), "asked first");
    assert_eq!(said(&mut g), "Still to choose: Ability points: 4. Go on again to leave it so.");
    // Something changed: asked again.
    g.change_row(Row::Ability(Con as usize), 1);
    g.creator_forward();
    assert_eq!(said(&mut g), "Still to choose: Ability points: 2. Go on again to leave it so.");
    g.creator_forward();
    assert!(g.creator.is_none(), "the next press makes the hero, without a name too");
    assert!(!g.world.person.name.is_empty());
}

#[test]
fn what_class_and_background_both_give_is_given_once() {
    let Some(g) = opened() else { return };
    let _in = g.put_in_place();
    let bag = |g: &Game, class: &str, back: &str, item: &str| {
        let mut hero = c(g).clone();
        hero.class = g.project.db.classes.iter().position(|x| x.id == class).unwrap();
        hero.background = g.project.db.backgrounds.iter().position(|x| x.id == back).unwrap();
        hero.cart = g.creator_kit(&hero).0;
        let d = g.creator_member_def(&hero).member.def;
        let worn = crate::defs::EquipSlot::ALL.iter().filter(|s| d.equipment.item(**s) == Some(item)).count() as u32;
        worn + d.inventory.iter().filter(|s| s.item == item).map(|s| s.count).sum::<u32>()
    };
    for (class, back, item, n) in [
        ("wizard", "sage", "robes", 1),
        ("wizard", "sage", "quarterstaff", 1),
        ("warlock", "sage", "book", 1),
        ("rogue", "criminal", "thieves-tools", 1),
        // By number: a wizard's two daggers and a criminal's two.
        ("wizard", "criminal", "dagger", 4),
    ] {
        assert_eq!(bag(&g, class, back, item), n, "{class} and {back}: {item}");
    }
    // Bought twice in the store: meant, and the background's stays too.
    let mut second = g.project.db.background("sage").unwrap().equipment.clone();
    let wizard = g.project.db.class("wizard").unwrap().clone();
    let has = |v: &[crate::inventory::ItemStack]| v.iter().any(|s| s.item == "robes");
    crate::runtime::races::give_once(&g.project.db, &wizard, Some(&[("robes".into(), 2)]), &mut second);
    assert!(has(&second));
    crate::runtime::races::give_once(&g.project.db, &wizard, Some(&[]), &mut second);
    assert!(has(&second), "the class's robe wasn't bought: the background's is the only one");
    crate::runtime::races::give_once(&g.project.db, &wizard, None, &mut second);
    assert!(!has(&second));
}

// ---- the finished character

#[test]
fn the_finished_character_is_what_the_steps_chose() {
    let Some(mut g) = opened() else { return };
    let _in = g.put_in_place();
    // Who: a small human woman, Skillful in arcana.
    set(&mut g, |c| c.name = " Ysolde ".into());
    step_until(&mut g, Row::Race, |g| g.creator_race(c(g)).is_some_and(|r| r.id == "human"));
    g.change_row(Row::Sex, 1);
    g.creator_forward();
    // Class: a fighter; insight for its first skill.
    assert_eq!(c(&g).page, Page::Class);
    choose_class(&mut g, "fighter");
    step_until(&mut g, Row::ClassSkill(0), |g| g.creator_class_skills(c(g))[0] == "insight");
    assert_eq!(g.creator_class_skills(c(&g)), ["insight", "animal-handling"]);
    g.creator_forward();
    // Background: a soldier with +2 CON and +1 STR, its gold; CHA and WIS swapped; Elvish and Orc.
    assert_eq!(c(&g).page, Page::Background);
    choose_background(&mut g, "soldier");
    step_until(&mut g, Row::BgIncrease, |g| g.creator_points(c(g)) == [Con, Con, Str]);
    g.change_row(Row::BgGold, 1);
    g.change_row(Row::Ability(Wis as usize), 1);
    let choice = |g: &Game, id: &str| g.creator_choices(c(g)).get(id).cloned().unwrap_or_default();
    step_until(&mut g, Row::Choice(0, 0), |g| choice(g, "human-size") == ["Small"]);
    step_until(&mut g, Row::Choice(1, 0), |g| choice(g, "skillful") == ["arcana"]);
    let langs = |g: &Game| choice(g, crate::races::CHOSEN_LANGUAGES);
    step_until(&mut g, Row::BgLanguage(0), |g| langs(g)[0] == "elvish");
    step_until(&mut g, Row::BgLanguage(1), |g| langs(g)[1] == "orc");
    g.creator_forward();
    // Feats: Alert for Versatile, beside the soldier's Savage Attacker.
    assert_eq!(c(&g).page, Page::Feats);
    step_until(&mut g, Row::Choice(2, 0), |g| choice(g, "versatile") == ["alert"]);
    g.creator_forward();
    // (No spells for a fighter.) Beliefs: chaotic good, the first god.
    assert_eq!(c(&g).page, Page::Beliefs);
    step_until(&mut g, Row::Alignment, |g| g.creator_alignment(c(g)) == crate::alignment::Alignment::ChaoticGood);
    g.change_row(Row::God, 1);
    let god = crate::gods::in_order(&g.project.db.gods)[0].id.clone();
    g.creator_forward();
    // The store: the kit in the cart; the flail put back.
    assert_eq!(c(&g).page, Page::Store);
    let k = g.creator_store(c(&g)).iter().position(|(id, _)| id == "flail").expect("a flail");
    g.change_cart(k, false);
    let (budget, spent) = g.creator_purse(c(&g));
    // Greatsword 50, chain mail 75, eight javelins at 5 sp, the dungeoneer's pack 12 GP.
    assert_eq!((budget, spent), (15_500, 5_000 + 7_500 + 400 + 1_200));
    let look = g.chosen_appearance(c(&g));
    let as_member = c(&g).clone();
    g.creator_forward();
    assert!(g.creator.is_none(), "the last page makes the hero");

    let (p, h) = (&g.world.person, &g.world.hero);
    assert_eq!((p.name.as_str(), p.race.as_str(), p.sex, p.background.as_str()), ("Ysolde", "human", Sex::Female, "soldier"));
    assert_eq!((p.alignment, p.god.as_str()), (crate::alignment::Alignment::ChaoticGood, god.as_str()));
    // STR 15 + 1, DEX 14, CON 13 + 2, INT 8, WIS 12, CHA 10.
    assert_eq!(p.abilities, Abilities([16, 14, 15, 8, 12, 10]));
    assert_eq!(p.languages.iter().map(String::as_str).collect::<Vec<_>>(), ["common", "elvish", "orc"]);
    for s in ["athletics", "intimidation", "dice-set", "arcana", "insight", "animal-handling", "save:str", "save:con", "all-armor", "martial-weapons"] {
        assert!(g.world.is_proficient(s), "{s}: {:?}", p.proficiencies);
    }
    for s in ["acrobatics", "history", "stealth", "save:dex"] {
        assert!(!g.world.is_proficient(s), "{s} wasn't chosen: {:?}", p.proficiencies);
    }
    assert_eq!(p.choices.get("human-size"), Some(&strings(&["Small"])));
    assert_eq!(p.feats.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["savage-attacker", "alert"]);
    assert_eq!(p.appearance.as_ref(), Some(&look));
    let class = h.class.as_ref().expect("a class");
    assert_eq!((class.class.as_str(), g.world.player_level()), ("fighter", 1));
    assert_eq!(h.hp, Some(12), "a fighter's 10 and CON +2");
    // The armor and the sword are worn, the rest is in the bag, the gold of both in the purse.
    use crate::defs::EquipSlot;
    assert_eq!((h.equipment.item(EquipSlot::Body), h.equipment.item(EquipSlot::Weapon)), (Some("chainmail"), Some("greatsword")));
    assert_eq!((g.world.item_count("javelin"), g.world.item_count("dungeoneers-pack"), g.world.item_count("flail")), (8, 1, 0));
    assert_eq!(g.world.item_count("spear"), 0, "the soldier's gold, not its things");
    assert_eq!(g.world.money_cp(), 15_500 - 14_100 + 5_000);

    // The same choices for a member of the party: the same character.
    let made = g.creator_member_def(&as_member);
    let (d, stats) = (&made.member.def, made.member.def.stats.as_ref().expect("a stat block"));
    assert_eq!((d.name.as_str(), d.race.as_str(), d.sex, d.level), ("Ysolde", "human", Some(Sex::Female), 1));
    assert_eq!((stats.abilities, stats.hp, stats.alignment), (p.abilities, 12, p.alignment));
    assert_eq!((made.member.background.as_str(), made.member.god.as_str(), made.gold), ("soldier", god.as_str(), g.world.money_cp()));
    assert_eq!(stats.languages, "common, elvish, orc");
    for s in ["athletics", "intimidation", "dice-set", "arcana", "insight", "animal-handling"] {
        assert!(stats.proficiencies.iter().any(|p| p == s), "{s}: {:?}", stats.proficiencies);
    }
    assert_eq!(d.class.as_ref().map(|c| c.class.as_str()), Some("fighter"));
    let picks = &d.class.as_ref().unwrap().picks;
    assert_eq!((picks.get("origin-feat-0"), picks.get("origin-feat-1").map(|p| p[0].as_str())), (Some(&strings(&["feat:savage-attacker"])), Some("feat:alert")));
    assert_eq!((d.equipment.item(EquipSlot::Body), d.equipment.item(EquipSlot::Weapon)), (Some("chainmail"), Some("greatsword")));
    assert_eq!(d.appearance, look);
    let mut bag: Vec<(String, u32)> = d.inventory.iter().map(|s| (s.item.clone(), s.count)).collect();
    bag.sort();
    assert_eq!(bag, [("dungeoneers-pack".to_string(), 1), ("javelin".to_string(), 8)]);
}
