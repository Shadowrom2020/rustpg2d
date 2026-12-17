//! Alignment (0.42): a creature's moral and ethical stance on the SRD 5.2.1's two axes, law
//! (lawful / neutral / chaotic) and morality (good / neutral / evil), or none ("unaligned": beasts,
//! and a hero whose creator had no alignment step). The hero's is chosen in the character creator
//! (`WorldState::alignment`); a stat block's (`StatBlock::alignment`) is a monster's, a
//! companion's or a character's, and a god's (`gods::GodDef::alignment`) its god's. No rule
//! follows from it: what an alignment means is the creator's content (the condition *Alignment
//! is…*, `alignment()` and its fellows in scripts).
//!
//! Stored as one word of nine (`LawfulGood`, `Neutral`, `ChaoticEvil`), `Unaligned` left out
//! where it is the default; until 0.42 a stat block said it as the SRD's text (`"lawful good"`),
//! which still reads.

use serde::{Deserialize, Serialize};

/// The law axis: lawful, neutral, chaotic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Law {
    Lawful,
    Neutral,
    Chaotic,
}

/// The morality axis: good, neutral, evil.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Morality {
    Good,
    Neutral,
    Evil,
}

impl Law {
    pub const ALL: [Law; 3] = [Law::Lawful, Law::Neutral, Law::Chaotic];

    /// Its word in scripts and status lines: `lawful`, `neutral`, `chaotic`.
    pub fn id(self) -> &'static str {
        match self {
            Law::Lawful => "lawful",
            Law::Neutral => "neutral",
            Law::Chaotic => "chaotic",
        }
    }

    pub fn parse(s: &str) -> Option<Law> {
        Law::ALL.into_iter().find(|l| l.id().eq_ignore_ascii_case(s.trim()))
    }
}

impl Morality {
    pub const ALL: [Morality; 3] = [Morality::Good, Morality::Neutral, Morality::Evil];

    /// Its word in scripts and status lines: `good`, `neutral`, `evil`.
    pub fn id(self) -> &'static str {
        match self {
            Morality::Good => "good",
            Morality::Neutral => "neutral",
            Morality::Evil => "evil",
        }
    }

    pub fn parse(s: &str) -> Option<Morality> {
        Morality::ALL.into_iter().find(|m| m.id().eq_ignore_ascii_case(s.trim()))
    }
}

/// An alignment: one of the SRD's nine, or none (Unaligned: a beast, an object, a hero who wasn't
/// asked). Neutral is neutral on both axes. (No doc comments on the variants: the schema would list
/// them apart, out of their order.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Alignment {
    #[default]
    Unaligned,
    LawfulGood,
    NeutralGood,
    ChaoticGood,
    LawfulNeutral,
    Neutral,
    ChaoticNeutral,
    LawfulEvil,
    NeutralEvil,
    ChaoticEvil,
}

impl Alignment {
    /// The nine alignments, in the SRD's order (the creator's).
    pub const NINE: [Alignment; 9] = [
        Alignment::LawfulGood,
        Alignment::NeutralGood,
        Alignment::ChaoticGood,
        Alignment::LawfulNeutral,
        Alignment::Neutral,
        Alignment::ChaoticNeutral,
        Alignment::LawfulEvil,
        Alignment::NeutralEvil,
        Alignment::ChaoticEvil,
    ];

    /// The alignment of these two axes.
    pub fn of(law: Law, morality: Morality) -> Alignment {
        Alignment::NINE[morality as usize * 3 + law as usize]
    }

    /// Its law axis (None: unaligned).
    pub fn law(self) -> Option<Law> {
        let k = Alignment::NINE.iter().position(|a| *a == self)?;
        Some(Law::ALL[k % 3])
    }

    /// Its morality axis (None: unaligned).
    pub fn morality(self) -> Option<Morality> {
        let k = Alignment::NINE.iter().position(|a| *a == self)?;
        Some(Morality::ALL[k / 3])
    }

    pub fn is_unaligned(&self) -> bool {
        *self == Alignment::Unaligned
    }

    /// The same with one axis changed (an unaligned one becomes neutral on the other axis).
    pub fn with_law(self, law: Law) -> Alignment {
        Alignment::of(law, self.morality().unwrap_or(Morality::Neutral))
    }

    pub fn with_morality(self, morality: Morality) -> Alignment {
        Alignment::of(self.law().unwrap_or(Law::Neutral), morality)
    }

    /// Its words in scripts and status lines: `lawful good`, `neutral`, `chaotic evil`; "" when
    /// unaligned.
    pub fn id(self) -> &'static str {
        match self {
            Alignment::Unaligned => "",
            Alignment::LawfulGood => "lawful good",
            Alignment::NeutralGood => "neutral good",
            Alignment::ChaoticGood => "chaotic good",
            Alignment::LawfulNeutral => "lawful neutral",
            Alignment::Neutral => "neutral",
            Alignment::ChaoticNeutral => "chaotic neutral",
            Alignment::LawfulEvil => "lawful evil",
            Alignment::NeutralEvil => "neutral evil",
            Alignment::ChaoticEvil => "chaotic evil",
        }
    }

    /// The SRD's abbreviation: `LG`, `N`, `CE`; "-" when unaligned.
    pub fn short(self) -> &'static str {
        match self {
            Alignment::Unaligned => "-",
            Alignment::LawfulGood => "LG",
            Alignment::NeutralGood => "NG",
            Alignment::ChaoticGood => "CG",
            Alignment::LawfulNeutral => "LN",
            Alignment::Neutral => "N",
            Alignment::ChaoticNeutral => "CN",
            Alignment::LawfulEvil => "LE",
            Alignment::NeutralEvil => "NE",
            Alignment::ChaoticEvil => "CE",
        }
    }

    /// Its English name, the key of its runtime text: "Lawful good", "Unaligned".
    pub fn label(self) -> &'static str {
        match self {
            Alignment::Unaligned => "Unaligned",
            Alignment::LawfulGood => "Lawful good",
            Alignment::NeutralGood => "Neutral good",
            Alignment::ChaoticGood => "Chaotic good",
            Alignment::LawfulNeutral => "Lawful neutral",
            Alignment::Neutral => "Neutral (alignment)",
            Alignment::ChaoticNeutral => "Chaotic neutral",
            Alignment::LawfulEvil => "Lawful evil",
            Alignment::NeutralEvil => "Neutral evil",
            Alignment::ChaoticEvil => "Chaotic evil",
        }
    }

    /// Its name in the player's language.
    pub fn shown(self) -> String {
        match self {
            Alignment::Neutral => crate::lang::tr_ui_in("Neutral (alignment)", "Neutral"),
            a => crate::lang::tr_ui(a.label()).into_owned(),
        }
    }

    /// The id of its text in the SRD's `rules.ron` (`lawful-good`, `neutral`).
    pub fn rules_id(self) -> String {
        self.id().replace(' ', "-")
    }

    /// Reads an alignment as people and the SRD write it: `lawful good`, `Lawful Good`,
    /// `lawful-good`, `LawfulGood`, `LG`, `neutral` / `true neutral` / `N`, `unaligned` / ``
    /// (= [`Alignment::Unaligned`]). None: not an alignment.
    pub fn parse(s: &str) -> Option<Alignment> {
        let t = s.trim().to_ascii_lowercase().replace(['-', '_'], " ");
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() || t == "unaligned" || t == "none" {
            return Some(Alignment::Unaligned);
        }
        if t == "true neutral" || t == "neutral neutral" {
            return Some(Alignment::Neutral);
        }
        std::iter::once(Alignment::Unaligned).chain(Alignment::NINE).find(|a| a.id() == t || a.short().eq_ignore_ascii_case(&t) || format!("{a:?}").eq_ignore_ascii_case(&t.replace(' ', "")))
    }
}

/// Reads the variant's name (`LawfulGood`) or, as stat blocks wrote it until 0.42, the SRD's
/// words (`"lawful good"`, `"unaligned"`, `""`).
impl<'de> Deserialize<'de> for Alignment {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // (Untagged: RON hands serde's buffered content a bare variant's name as a text, so the
        // variant and the SRD's words read alike.)
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Word {
            Text(String),
        }
        let Word::Text(w) = Word::deserialize(d)?;
        Ok(Alignment::parse(&w).unwrap_or_else(|| {
            // (Free text until 0.42: the SRD's "any alignment" of a stat block made from an NPC's,
            // or a creator's own words, reads as none rather than losing the whole stat block.)
            if !w.trim().to_ascii_lowercase().starts_with("any") {
                eprintln!("[defs] alignment {w:?} is none of the nine (LawfulGood, Neutral, …): read as Unaligned");
            }
            Alignment::Unaligned
        }))
    }
}

/// Whether `a` passes a test of its axes: its law one of `law` (empty: any), its morality one of
/// `morality` (empty: any). Both empty: it has an alignment at all. An unaligned one passes no
/// test (the condition *Alignment is…*; negated, "not evil" passes it).
pub fn matches(a: Alignment, law: &[Law], morality: &[Morality]) -> bool {
    let (Some(l), Some(m)) = (a.law(), a.morality()) else { return false };
    (law.is_empty() || law.contains(&l)) && (morality.is_empty() || morality.contains(&m))
}

/// A test as words: "any good", "lawful or neutral, good", "any alignment" (the editor's
/// sentences, scripts' `alignment_is`).
pub fn test_text(law: &[Law], morality: &[Morality]) -> String {
    let join = |v: Vec<&str>| v.join(" or ");
    match (law.is_empty(), morality.is_empty()) {
        (true, true) => "any alignment".into(),
        (true, false) => format!("any {}", join(morality.iter().map(|m| m.id()).collect())),
        (false, true) => format!("any {}", join(law.iter().map(|l| l.id()).collect())),
        (false, false) => format!("{} {}", join(law.iter().map(|l| l.id()).collect()), join(morality.iter().map(|m| m.id()).collect())),
    }
}

/// Reads a test as scripts write it: `"lawful good"`, `"any good"`, `"good"`, `"chaotic"`,
/// `"lawful or neutral good"`, `"any"` (an alignment at all): the law words and the morality words
/// it names. None: a word that is neither.
pub fn parse_test(s: &str) -> Option<(Vec<Law>, Vec<Morality>)> {
    let t = s.trim().to_ascii_lowercase().replace([',', '-', '_'], " ");
    let words: Vec<&str> = t.split_whitespace().filter(|w| !matches!(*w, "any" | "or" | "alignment")).collect();
    if words == ["true", "neutral"] || words == ["neutral"] && t.split_whitespace().count() == 1 {
        return Some((vec![Law::Neutral], vec![Morality::Neutral]));
    }
    let (mut law, mut morality) = (Vec::new(), Vec::new());
    // ("neutral" belongs to the law axis when a morality word follows it, else to morality:
    // "neutral good", "lawful or neutral good", "lawful neutral", "any neutral".)
    for (i, w) in words.iter().enumerate() {
        let later_morality = words[i + 1..].iter().any(|x| matches!(*x, "good" | "evil"));
        match *w {
            "lawful" => law.push(Law::Lawful),
            "chaotic" => law.push(Law::Chaotic),
            "good" => morality.push(Morality::Good),
            "evil" => morality.push(Morality::Evil),
            "neutral" if later_morality => law.push(Law::Neutral),
            "neutral" => morality.push(Morality::Neutral),
            _ => return None,
        }
    }
    law.dedup();
    morality.dedup();
    Some((law, morality))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nine_are_two_axes() {
        for l in Law::ALL {
            for m in Morality::ALL {
                let a = Alignment::of(l, m);
                assert_eq!((a.law(), a.morality()), (Some(l), Some(m)), "{a:?}");
            }
        }
        assert_eq!(Alignment::of(Law::Neutral, Morality::Neutral), Alignment::Neutral);
        assert_eq!((Alignment::Unaligned.law(), Alignment::Unaligned.morality()), (None, None));
        assert_eq!(Alignment::LawfulGood.with_morality(Morality::Evil), Alignment::LawfulEvil);
        assert_eq!(Alignment::Unaligned.with_law(Law::Chaotic), Alignment::ChaoticNeutral);
        assert_eq!(Alignment::ChaoticGood.rules_id(), "chaotic-good");
    }

    #[test]
    fn it_reads_the_ways_it_is_written() {
        for (text, want) in [
            ("lawful good", Alignment::LawfulGood),
            ("Lawful Good", Alignment::LawfulGood),
            ("lawful-good", Alignment::LawfulGood),
            ("LawfulGood", Alignment::LawfulGood),
            ("LG", Alignment::LawfulGood),
            ("neutral", Alignment::Neutral),
            ("true neutral", Alignment::Neutral),
            ("N", Alignment::Neutral),
            ("chaotic evil", Alignment::ChaoticEvil),
            ("unaligned", Alignment::Unaligned),
            ("", Alignment::Unaligned),
        ] {
            assert_eq!(Alignment::parse(text), Some(want), "{text}");
        }
        assert_eq!(Alignment::parse("any alignment"), None);
        // In files: the variant, and the SRD's words of stat blocks before 0.42.
        #[derive(Deserialize, Serialize, PartialEq, Debug)]
        struct S {
            #[serde(default)]
            a: Alignment,
        }
        assert_eq!(ron::from_str::<S>("(a: ChaoticGood)").unwrap().a, Alignment::ChaoticGood);
        assert_eq!(ron::from_str::<S>("(a: \"neutral evil\")").unwrap().a, Alignment::NeutralEvil);
        assert_eq!(ron::from_str::<S>("(a: \"unaligned\")").unwrap().a, Alignment::Unaligned);
        // Free text of old stat blocks that is none of the nine ("any alignment", a placed
        // blacksmith's in the example's village) reads as none: the stat block still loads.
        assert_eq!(ron::from_str::<S>("(a: \"any alignment\")").unwrap().a, Alignment::Unaligned);
        assert_eq!(ron::from_str::<S>("(a: \"mostly grumpy\")").unwrap().a, Alignment::Unaligned);
        assert_eq!(ron::from_str::<S>("()").unwrap().a, Alignment::Unaligned);
        let text = ron::to_string(&S { a: Alignment::LawfulNeutral }).unwrap();
        assert_eq!(text, "(a:LawfulNeutral)");
        assert_eq!(ron::from_str::<S>(&text).unwrap().a, Alignment::LawfulNeutral);
    }

    #[test]
    fn a_test_of_the_whole_one_axis_or_a_set() {
        use Law::*;
        use Morality::*;
        // "lawful good"
        assert!(matches(Alignment::LawfulGood, &[Lawful], &[Good]));
        assert!(!matches(Alignment::NeutralGood, &[Lawful], &[Good]));
        // "any good"
        assert!(Alignment::NINE.iter().filter(|a| matches(**a, &[], &[Good])).count() == 3);
        // "not evil" = "any evil" negated: the unaligned pass it too.
        let not_evil = |a: Alignment| !matches(a, &[], &[Evil]);
        assert!(not_evil(Alignment::ChaoticNeutral) && not_evil(Alignment::Unaligned) && !not_evil(Alignment::LawfulEvil));
        // A set: lawful or neutral, and good.
        assert!(matches(Alignment::NeutralGood, &[Lawful, Law::Neutral], &[Good]) && !matches(Alignment::ChaoticGood, &[Lawful, Law::Neutral], &[Good]));
        // Both empty: aligned at all.
        assert!(matches(Alignment::Neutral, &[], &[]) && !matches(Alignment::Unaligned, &[], &[]));
        assert_eq!(test_text(&[], &[Good]), "any good");
        assert_eq!(test_text(&[Lawful], &[Good]), "lawful good");
        assert_eq!(test_text(&[Lawful, Law::Neutral], &[Good]), "lawful or neutral good");
    }

    #[test]
    fn scripts_write_tests_as_words() {
        use Law::*;
        use Morality::*;
        assert_eq!(parse_test("lawful good"), Some((vec![Lawful], vec![Good])));
        assert_eq!(parse_test("any good"), Some((vec![], vec![Good])));
        assert_eq!(parse_test("evil"), Some((vec![], vec![Evil])));
        assert_eq!(parse_test("chaotic"), Some((vec![Chaotic], vec![])));
        assert_eq!(parse_test("neutral good"), Some((vec![Law::Neutral], vec![Good])));
        assert_eq!(parse_test("lawful neutral"), Some((vec![Lawful], vec![Morality::Neutral])));
        assert_eq!(parse_test("neutral"), Some((vec![Law::Neutral], vec![Morality::Neutral])));
        assert_eq!(parse_test("any neutral"), Some((vec![], vec![Morality::Neutral])));
        assert_eq!(parse_test("lawful or neutral good"), Some((vec![Lawful, Law::Neutral], vec![Good])));
        assert_eq!(parse_test("any"), Some((vec![], vec![])));
        assert_eq!(parse_test("very good"), None);
    }
}
