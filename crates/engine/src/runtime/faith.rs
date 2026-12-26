//! The hero's alignment and god at runtime (0.42; `alignment.rs` and `gods.rs` have the types):
//! the actions *Set alignment* and *Set god*, the autoplay commands `alignment` and `god`, the
//! `alignment=` and `god=` status fields, and the lines the character sheet shows. The creator's
//! step is in `creator/`, a god asked for when a class that must have one is taken later in
//! `levelup.rs`.

use super::Game;
use crate::alignment::{Alignment, Law, Morality};

/// The level-up window's row choosing a god (a class that must have one, taken later).
pub(super) const GOD_PICK: &str = "god";

impl Game {
    /// The action *Set alignment*: an axis left None stays; both None: unaligned.
    pub(super) fn set_alignment_axes(&mut self, law: Option<Law>, morality: Option<Morality>) {
        let a = self.world.person.alignment;
        self.world.person.alignment = match (law, morality) {
            (None, None) => Alignment::Unaligned,
            (Some(l), None) => a.with_law(l),
            (None, Some(m)) => a.with_morality(m),
            (Some(l), Some(m)) => Alignment::of(l, m),
        };
    }

    /// The action *Set god* ("" = none). An id the project doesn't have is refused.
    pub(super) fn set_god(&mut self, id: &str) {
        let id = id.trim();
        if !id.is_empty() && self.project.db.god(id).is_none() {
            crate::say!(Events, "Set god: no god '{id}'");
            return;
        }
        self.world.person.god = id.to_string();
    }

    /// Whether a hero of class `class` must choose a god (`CharacterCreation::god_classes`) in a
    /// project with gods.
    pub(super) fn must_have_god(&self, class: &str) -> bool {
        !self.project.db.gods.is_empty() && self.project.config.creation.god_classes.iter().any(|c| c == class)
    }

    /// The god's line of the character sheet: "Hestra, the Hearthmother" ("" = none).
    pub(super) fn god_shown(&self) -> String {
        match self.project.db.god(&self.world.person.god) {
            Some(g) if g.title.is_empty() => crate::lang::tr(&g.name),
            Some(g) => format!("{}, {}", crate::lang::tr(&g.name), crate::lang::tr(&g.title)),
            None => String::new(),
        }
    }

    /// The autoplay commands: `alignment WORDS` (`lawful good`, `chaotic`, `evil`: one axis,
    /// `none`; alone: the field), `god ID|none` (alone: the field).
    pub fn faith_command(&mut self, cmd: &str, arg: &str) -> String {
        let _in = self.put_in_place();
        let arg = arg.trim();
        match cmd {
            "alignment" if arg.is_empty() => format!("ok {}", self.alignment_status()),
            "alignment" => {
                if let Some(l) = Law::parse(arg).filter(|_| arg != "neutral") {
                    self.set_alignment_axes(Some(l), None);
                } else if let Some(m) = Morality::parse(arg).filter(|_| arg != "neutral") {
                    self.set_alignment_axes(None, Some(m));
                } else {
                    match Alignment::parse(arg) {
                        Some(a) => self.world.person.alignment = a,
                        None => return format!("no alignment '{arg}'"),
                    }
                }
                format!("ok {}", self.alignment_status())
            }
            "god" if arg.is_empty() => format!("ok {}", self.god_status()),
            "god" => {
                let id = if arg == "none" { "" } else { arg };
                if !id.is_empty() && self.project.db.god(id).is_none() {
                    return format!("no god '{id}'");
                }
                self.set_god(id);
                format!("ok {}", self.god_status())
            }
            _ => format!("unknown command {cmd}"),
        }
    }

    /// `alignment=`: the hero's alignment as words with its abbreviation (`lawful good:LG`), `-`
    /// when the hero has none.
    pub(super) fn alignment_status(&self) -> String {
        match self.world.person.alignment {
            Alignment::Unaligned => "-".into(),
            a => format!("{}:{}", a.id().replace(' ', "-"), a.short()),
        }
    }

    /// `god=`: the god the hero worships with the god's alignment (`hestra:LG`), `-` for none.
    pub(super) fn god_status(&self) -> String {
        match self.project.db.god(&self.world.person.god) {
            Some(g) => format!("{}:{}", g.id, g.alignment.short()),
            None if self.world.person.god.is_empty() => "-".into(),
            None => format!("{}:?", self.world.person.god),
        }
    }
}
