//! Fields nobody reads in a RON text, by where they are ([`unknown_fields`]): RON passes over a field a type
//! doesn't have, so a mistyped one, or one written into the wrong part, goes unnoticed. The game reads its saves
//! that way on purpose; what tests and scripted runs write is read strictly (`state::WorldState::from_ron`,
//! `RUSTPG_STRICT_SAVES=1`).
//!
//! No schema is needed: the text is read into its type once more through a reader that passes everything on and
//! notes where the type asks for a value to be ignored, which serde's derived types do for fields they don't
//! know. (Inside a flattened field or an untagged enum serde itself holds the fields back: those are not seen.)

use std::cell::RefCell;

use serde::de::{DeserializeOwned, DeserializeSeed, Deserializer, EnumAccess, MapAccess, SeqAccess, VariantAccess, Visitor};

/// The fields of `text` that `T` doesn't have, as paths (`hero.gold`, `party.members[0].helth`). Err: the text is
/// no `T`.
pub fn unknown_fields<T: DeserializeOwned>(text: &str) -> Result<Vec<String>, ron::Error> {
    let notes = Notes::default();
    let mut ron = ron::Deserializer::from_str(text).map_err(|e| e.code)?;
    T::deserialize(Through { inner: &mut ron, notes: &notes })?;
    Ok(notes.found.into_inner())
}

/// Where the reading is, and what it has found.
#[derive(Default)]
struct Notes {
    path: RefCell<Vec<String>>,
    /// The name read last: a map's key or an enum's variant, whose value is read next.
    name: RefCell<String>,
    found: RefCell<Vec<String>>,
}

impl Notes {
    fn within<R>(&self, part: String, read: impl FnOnce() -> R) -> R {
        self.path.borrow_mut().push(part);
        let r = read();
        self.path.borrow_mut().pop();
        r
    }

    fn note(&self) {
        self.found.borrow_mut().push(self.path.borrow().concat().trim_start_matches('.').to_string());
    }
}

/// A part of serde's reading (a deserializer, a visitor, an access…) that passes everything on to `inner`.
struct Through<'n, I> {
    inner: I,
    notes: &'n Notes,
}

macro_rules! pass_on {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {
        $(fn $name<V: Visitor<'de>>(self, $($arg: $ty,)* visitor: V) -> Result<V::Value, D::Error> {
            self.inner.$name($($arg,)* Through { inner: visitor, notes: self.notes })
        })*
    };
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Through<'_, D> {
    type Error = D::Error;

    pass_on! {
        deserialize_any(); deserialize_bool();
        deserialize_i8(); deserialize_i16(); deserialize_i32(); deserialize_i64(); deserialize_i128();
        deserialize_u8(); deserialize_u16(); deserialize_u32(); deserialize_u64(); deserialize_u128();
        deserialize_f32(); deserialize_f64();
        deserialize_char(); deserialize_str(); deserialize_string(); deserialize_bytes(); deserialize_byte_buf();
        deserialize_option(); deserialize_unit(); deserialize_seq(); deserialize_map(); deserialize_identifier();
        deserialize_unit_struct(name: &'static str);
        deserialize_newtype_struct(name: &'static str);
        deserialize_tuple(len: usize);
        deserialize_tuple_struct(name: &'static str, len: usize);
        deserialize_struct(name: &'static str, fields: &'static [&'static str]);
        deserialize_enum(name: &'static str, variants: &'static [&'static str]);
    }

    /// A field the type doesn't have.
    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.notes.note();
        self.inner.deserialize_ignored_any(visitor)
    }

    fn is_human_readable(&self) -> bool {
        self.inner.is_human_readable()
    }
}

macro_rules! visit_on {
    ($($name:ident: $ty:ty;)*) => {
        $(fn $name<E: serde::de::Error>(self, v: $ty) -> Result<V::Value, E> {
            self.inner.$name(v)
        })*
    };
}

/// The names are noted as they pass ([`Notes::name`]).
macro_rules! visit_name {
    ($($name:ident: $ty:ty;)*) => {
        $(fn $name<E: serde::de::Error>(self, v: $ty) -> Result<V::Value, E> {
            *self.notes.name.borrow_mut() = v.to_string();
            self.inner.$name(v)
        })*
    };
}

impl<'de, V: Visitor<'de>> Visitor<'de> for Through<'_, V> {
    type Value = V::Value;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.inner.expecting(f)
    }

    visit_on! {
        visit_bool: bool; visit_i128: i128; visit_u128: u128; visit_f32: f32; visit_f64: f64; visit_char: char;
        visit_bytes: &[u8]; visit_borrowed_bytes: &'de [u8]; visit_byte_buf: Vec<u8>;
    }

    visit_name! {
        visit_i8: i8; visit_i16: i16; visit_i32: i32; visit_i64: i64;
        visit_u8: u8; visit_u16: u16; visit_u32: u32; visit_u64: u64;
        visit_str: &str; visit_borrowed_str: &'de str; visit_string: String;
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<V::Value, E> {
        self.inner.visit_none()
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<V::Value, E> {
        self.inner.visit_unit()
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<V::Value, D::Error> {
        self.inner.visit_some(Through { inner: d, notes: self.notes })
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, d: D) -> Result<V::Value, D::Error> {
        self.inner.visit_newtype_struct(Through { inner: d, notes: self.notes })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, a: A) -> Result<V::Value, A::Error> {
        self.inner.visit_seq(Items { inner: a, notes: self.notes, at: 0 })
    }

    fn visit_map<A: MapAccess<'de>>(self, a: A) -> Result<V::Value, A::Error> {
        self.inner.visit_map(Through { inner: a, notes: self.notes })
    }

    fn visit_enum<A: EnumAccess<'de>>(self, a: A) -> Result<V::Value, A::Error> {
        self.inner.visit_enum(Through { inner: a, notes: self.notes })
    }
}

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Through<'_, S> {
    type Value = S::Value;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<S::Value, D::Error> {
        self.inner.deserialize(Through { inner: d, notes: self.notes })
    }
}

/// A list's items, counted for the path.
struct Items<'n, A> {
    inner: A,
    notes: &'n Notes,
    at: usize,
}

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for Items<'_, A> {
    type Error = A::Error;

    fn next_element_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, A::Error> {
        let part = format!("[{}]", self.at);
        self.at += 1;
        let (inner, notes) = (&mut self.inner, self.notes);
        notes.within(part, || inner.next_element_seed(Through { inner: seed, notes }))
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Through<'_, A> {
    type Error = A::Error;

    fn next_key_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, A::Error> {
        self.inner.next_key_seed(Through { inner: seed, notes: self.notes })
    }

    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, A::Error> {
        let (inner, notes) = (&mut self.inner, self.notes);
        let part = format!(".{}", notes.name.borrow());
        notes.within(part, || inner.next_value_seed(Through { inner: seed, notes }))
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

impl<'de, 'n, A: EnumAccess<'de>> EnumAccess<'de> for Through<'n, A> {
    type Error = A::Error;
    type Variant = Through<'n, A::Variant>;

    fn variant_seed<S: DeserializeSeed<'de>>(self, seed: S) -> Result<(S::Value, Self::Variant), A::Error> {
        let notes = self.notes;
        let (v, inner) = self.inner.variant_seed(Through { inner: seed, notes })?;
        Ok((v, Through { inner, notes }))
    }
}

impl<'de, A: VariantAccess<'de>> VariantAccess<'de> for Through<'_, A> {
    type Error = A::Error;

    fn unit_variant(self) -> Result<(), A::Error> {
        self.inner.unit_variant()
    }

    fn newtype_variant_seed<S: DeserializeSeed<'de>>(self, seed: S) -> Result<S::Value, A::Error> {
        let part = format!(".{}", self.notes.name.borrow());
        self.notes.within(part, || self.inner.newtype_variant_seed(Through { inner: seed, notes: self.notes }))
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, A::Error> {
        let part = format!(".{}", self.notes.name.borrow());
        self.notes.within(part, || self.inner.tuple_variant(len, Through { inner: visitor, notes: self.notes }))
    }

    fn struct_variant<V: Visitor<'de>>(self, fields: &'static [&'static str], visitor: V) -> Result<V::Value, A::Error> {
        let part = format!(".{}", self.notes.name.borrow());
        self.notes.within(part, || self.inner.struct_variant(fields, Through { inner: visitor, notes: self.notes }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::collections::BTreeMap;

    #[derive(Deserialize, Default)]
    #[serde(default)]
    #[allow(dead_code)]
    struct Hero {
        name: String,
        money: i64,
        bag: Vec<Thing>,
        places: BTreeMap<u32, Thing>,
        pet: Option<Box<Hero>>,
    }

    #[derive(Deserialize)]
    #[allow(dead_code)]
    enum Thing {
        Nothing,
        Coins(u32),
        Sword { bonus: i32 },
        Kept(Box<Hero>),
    }

    #[test]
    fn unknown_fields_are_found_where_they_are() {
        let found = |s: &str| unknown_fields::<Hero>(s).unwrap();
        assert!(found("(name: \"A\", money: 3, bag: [Nothing, Coins(2), Sword(bonus: 1)], places: {7: Nothing}, pet: Some((name: \"Rex\")))").is_empty());
        assert_eq!(found("(name: \"A\", mony: 3)"), ["mony"]);
        // (What is inside one is not looked at: it is one field nobody reads.)
        assert_eq!(found("(hero: (name: \"A\", x: [(y: 1)]), money: 3)"), ["hero"]);
        assert_eq!(found("(bag: [Nothing, Sword(bonus: 1, colour: \"red\"), Kept((naem: \"B\"))], places: {7: Sword(bonus: 0, big: true)}, pet: Some((age: 3)))"), ["bag[1].Sword.colour", "bag[2].Kept.naem", "places.7.Sword.big", "pet.age"]);
        assert!(unknown_fields::<Hero>("(name: 3)").is_err());
    }
}
