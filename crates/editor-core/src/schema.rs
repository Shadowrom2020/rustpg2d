//! The field schema: what the editor knows about every field of the engine's data.
//!
//! Two sources. The **shape** comes from the engine's own types (`rustpg_engine::schema`, JSON
//! Schemas derived from them): a definition's fields in their order, what each holds, an enum's
//! variants, the value a file may leave out, and the field's doc comment. What only an editor
//! cares about is written here, in small tables: the label a creator reads ([`label`]), the
//! sections of a definition's form and which fields are for advanced use ([`sections`]), and
//! which fields name another definition ([`reference`]), so the form shows a picker there.
//!
//! Forms, pickers, field help and (later) table columns and the manual's reference tables are
//! made from this. A test keeps the tables complete: every field of every definition kind has
//! its section, and every field the engine's renames follow is known as a reference.

use std::collections::HashMap;
use std::sync::OnceLock;

use rustpg_engine::refactor::RefKind;
use serde_json::Value;

struct Store {
    kinds: HashMap<RefKind, Value>,
    project: Value,
    entity: Value,
    zone: Value,
    trigger: Value,
    map_settings: Value,
    map_file: Value,
}

/// A schema as the forms read it: a plain value that may be left out (`"type": ["string",
/// "null"]`, what an `Option<String>` gives) is written like every other optional thing, as
/// one of two (`anyOf`: the value, or nothing), so its control is the value's own with a way
/// to say "none".
fn tidy_schema(mut v: Value) -> Value {
    fn walk(v: &mut Value) {
        match v {
            Value::Object(m) => {
                for x in m.values_mut() {
                    walk(x);
                }
                let optional = m.get("type").and_then(Value::as_array).filter(|t| t.len() == 2 && t.iter().any(|x| x == "null")).and_then(|t| t.iter().find(|x| *x != "null").cloned());
                if let Some(ty) = optional {
                    let mut inner = std::mem::take(m);
                    inner.insert("type".into(), ty);
                    // (What says something about the field stays with the field.)
                    for key in ["description", "default"] {
                        if let Some(x) = inner.remove(key) {
                            m.insert(key.into(), x);
                        }
                    }
                    m.insert("anyOf".into(), Value::Array(vec![Value::Object(inner), serde_json::json!({"type": "null"})]));
                }
            }
            Value::Array(a) => a.iter_mut().for_each(walk),
            _ => {}
        }
    }
    walk(&mut v);
    v
}

/// Defaults the schemas leave out: a field read with a default of its own (`default = "yes"`,
/// a hand-written `Default`, an enum whose `#[default]` isn't its first variant) that is not
/// written while it holds it (`skip_serializing_if`) gets no `default` from schemars, so a form
/// would show it as off, 0 or the first choice while the game takes it as on, 1 or another (a
/// building's walls, a prop's shadow, the title menu's Center). Type, field, the value serde
/// reads when it is left out; the test `a_field_left_out_shows_what_the_game_reads` finds the
/// ones missing here.
const LEFT_OUT_DEFAULTS: &[(&str, &str, Defaulted)] = &[
    ("BuildingShape", "walls", Defaulted::Bool(true)),
    ("BuildingShape", "lit_windows", Defaulted::Bool(true)),
    ("BuildingStyleDef", "uneven", Defaulted::Float(1.0)),
    ("BuildingStyleDef", "lean", Defaulted::Float(1.0)),
    ("BuildingStyleDef", "stains", Defaulted::Float(0.6)),
    ("HookDef", "enabled", Defaulted::Bool(true)),
    ("PropDef", "shadow", Defaulted::Bool(true)),
    ("WaterLook", "surf", Defaulted::Bool(true)),
    ("UseSpot", "long_rest", Defaulted::Bool(true)),
    ("TitleScreen", "panel", Defaulted::Bool(true)),
    ("ProjectConfig", "eight_facings", Defaulted::Bool(true)),
    ("CharacterCreation", "alignment", Defaulted::Bool(true)),
    ("ProjectConfig", "shadow_softness", Defaulted::Float(1.0)),
    ("ProjectConfig", "party_size", Defaulted::Int(4)),
    ("TextureDef", "scale", Defaulted::Int(1)),
    ("TextureRef", "w", Defaulted::Int(1)),
    ("TextureRef", "h", Defaulted::Int(1)),
    ("FontDef", "scale", Defaulted::Float(1.0)),
    ("ModelDef", "held_scale", Defaulted::Float(1.0)),
    ("PartFit", "scale", Defaulted::Float(1.0)),
    ("RaceDef", "size", Defaulted::Float(1.0)),
    // (Moonlight, `MapLighting::MOONLIGHT`: a test keeps the two equal.)
    ("MapLighting", "night_color", Defaulted::Str("#1a2147")),
    // (An enum's default that isn't its first variant: a form would show the first.)
    ("TitleScreen", "align", Defaulted::Str("Center")),
    ("PauseMenu", "align", Defaulted::Str("Center")),
    ("StatBlock", "size", Defaulted::Str("Medium")),
    ("MaterialDef", "frames", Defaulted::Int(1)),
    ("MaterialDef", "texels", Defaulted::Float(1.0)),
    ("MaterialDef", "patch_size", Defaulted::Float(8.0)),
    ("MaterialDef", "second_share", Defaulted::Float(0.5)),
    ("MaterialDef", "detail_size", Defaulted::Float(16.0)),
    ("MaterialDef", "fall_dc", Defaulted::Int(12)),
    // (A summon's creatures more a slot level: none unless said, though a form shows a count as 1.)
    ("SummonScale", "count", Defaulted::Int(0)),
];

#[derive(Clone, Copy, Debug)]
enum Defaulted {
    Bool(bool),
    Int(i64),
    Float(f64),
    /// An enum's variant by its name.
    Str(&'static str),
}

/// [`LEFT_OUT_DEFAULTS`] written into a schema: into the root when it is that type, and into
/// its named types.
fn with_left_out_defaults(mut v: Value) -> Value {
    fn put(ty_schema: Option<&mut Value>, key: &str, value: &Value) {
        if let Some(field) = ty_schema.and_then(|t| t.get_mut("properties")).and_then(|p| p.get_mut(key)).and_then(Value::as_object_mut) {
            field.entry("default").or_insert_with(|| value.clone());
        }
    }
    for (ty, key, value) in LEFT_OUT_DEFAULTS {
        let value = match value {
            Defaulted::Bool(b) => Value::from(*b),
            Defaulted::Int(i) => Value::from(*i),
            Defaulted::Float(f) => Value::from(*f),
            Defaulted::Str(s) => Value::from(*s),
        };
        if v.get("title").and_then(Value::as_str) == Some(*ty) {
            put(Some(&mut v), key, &value);
        }
        put(v.get_mut("$defs").and_then(|d| d.get_mut(*ty)), key, &value);
    }
    v
}

fn store() -> &'static Store {
    static STORE: OnceLock<Store> = OnceLock::new();
    STORE.get_or_init(|| {
        use rustpg_engine::schema;
        let read = |v: Value| tidy_schema(with_left_out_defaults(v));
        Store {
            kinds: RefKind::ALL.iter().filter_map(|k| Some((*k, read(schema::of_kind(*k)?.to_value())))).collect(),
            project: read(schema::project().to_value()),
            entity: read(schema::entity().to_value()),
            zone: read(schema::zone().to_value()),
            trigger: read(schema::trigger().to_value()),
            map_settings: read(schema::map_settings().to_value()),
            map_file: read(schema::map_file().to_value()),
        }
    })
}

fn root(v: &'static Value) -> Node<'static> {
    Node { root: v, at: v, ty: v.get("title").and_then(Value::as_str).unwrap_or(""), variant: "" }
}

/// The schema of a definition of `kind` (`None`: a kind without definitions).
pub fn of_kind(kind: RefKind) -> Option<Node<'static>> {
    store().kinds.get(&kind).map(root)
}

/// The project's settings.
pub fn project() -> Node<'static> {
    root(&store().project)
}

/// A placed object of a map.
pub fn entity() -> Node<'static> {
    root(&store().entity)
}

/// A zone of a map.
pub fn zone() -> Node<'static> {
    root(&store().zone)
}

/// A map's settings.
pub fn map_settings() -> Node<'static> {
    root(&store().map_settings)
}

/// The objects and settings of a map as its file holds them.
pub fn map_file() -> Node<'static> {
    root(&store().map_file)
}

/// A trigger.
pub fn trigger() -> Node<'static> {
    root(&store().trigger)
}

/// A place in a schema: what a value there looks like.
#[derive(Clone, Copy)]
pub struct Node<'a> {
    root: &'a Value,
    at: &'a Value,
    /// The engine type this place is in (`ItemDef`, `Action`), and inside an enum's variant
    /// with fields, the variant (`GiveItem`; else empty).
    pub ty: &'a str,
    pub variant: &'a str,
}

/// What a value is, for a form.
pub enum Shape<'a> {
    Text,
    /// "#rrggbb" or "#rrggbbaa".
    Color,
    Int { min: Option<i64>, max: Option<i64> },
    Float,
    Bool,
    /// One of several variants (an enum): written as the variant's name, or as an object with
    /// the name as its only key when the variant holds data.
    Choice(Vec<Variant<'a>>),
    /// Nothing (null) or a value.
    Optional(Node<'a>),
    List(Node<'a>),
    /// A list with a fixed number of entries (a size's two numbers, a colour's three).
    Fixed(Vec<Node<'a>>),
    /// Named entries (an object with free keys).
    Map(Node<'a>),
    Struct(Vec<Field<'a>>),
    /// Anything (the schema doesn't say more).
    Any,
}

pub struct Variant<'a> {
    pub name: &'a str,
    doc: &'a str,
    /// What the variant holds; `None` = just its name.
    pub data: Option<Node<'a>>,
    /// The enum it is a variant of (`StepGoal`).
    pub of: &'a str,
}

/// Variants that are called otherwise than their names say (`StepGoal.Talk`: a quest step's
/// *Done when*), by `Enum.Variant`. The file keeps the names.
const VARIANT_LABELS: &[(&str, &str)] = &[
    ("StepGoal.Manual", "Triggers or scripts move it on"),
    ("StepGoal.Conditions", "These conditions hold"),
    ("StepGoal.Talk", "The player talks to…"),
    ("StepGoal.Reach", "The player reaches the marker target"),
    ("AuraWhen.Dies", "When it dies"),
    ("AuraWhen.OwnTurnEnd", "As its own turn ends"),
    ("AuraWhen.TurnStart", "As another's turn starts there"),
    ("AuraWhen.TurnEnd", "As another's turn ends there"),
    ("AuraWhen.Enters", "On whoever comes in, once a turn"),
    ("TargetState.GrappledByIt", "Grappled by it"),
    ("TargetState.CharmedByIt", "Charmed by it"),
];

impl Variant<'_> {
    /// What it is called in a form: the table's words, else its name in words.
    pub fn label(&self) -> String {
        let site = format!("{}.{}", self.of, self.name);
        VARIANT_LABELS.iter().find(|(s, _)| *s == site).map_or_else(|| variant_label(self.name), |(_, l)| l.to_string())
    }

    /// The variant's doc comment, tidied; may be empty.
    pub fn help(&self) -> String {
        tidy(self.doc)
    }

    /// The variant with the values it starts with.
    pub fn blank(&self) -> Value {
        match self.data {
            None => Value::String(self.name.to_string()),
            Some(n) => Value::Object([(self.name.to_string(), n.blank())].into_iter().collect()),
        }
    }
}

pub struct Field<'a> {
    pub key: &'a str,
    pub node: Node<'a>,
    /// Always written to the file (others are left out while they hold their default).
    pub required: bool,
}

impl Field<'_> {
    /// Where the field is: `ItemDef.max_stack`, `Action.GiveItem.item`. The tables are keyed by
    /// this.
    pub fn site(&self) -> String {
        site(self.node.ty, self.node.variant, self.key)
    }

    pub fn label(&self) -> String {
        label(&self.site(), self.key)
    }

    /// The kinds of definition the field names (empty: it holds no id).
    pub fn reference(&self) -> &'static [RefKind] {
        reference(&self.site())
    }

    /// The value a new entry starts with here: the node's [`Node::blank`], but a count (of an
    /// item in a chest, a shop, an ingredient) that the file can't leave out starts at 1: an
    /// entry of nothing is no entry.
    pub fn blank(&self) -> Value {
        if self.key == "count" && self.node.default().is_none() && matches!(self.node.shape(), Shape::Int { .. }) {
            return Value::from(1);
        }
        self.node.blank()
    }
}

fn site(ty: &str, variant: &str, key: &str) -> String {
    if variant.is_empty() {
        format!("{ty}.{key}")
    } else {
        format!("{ty}.{variant}.{key}")
    }
}

/// Which variant of `variants` a value is.
pub fn variant_of(variants: &[Variant], v: &Value) -> Option<usize> {
    let name = match v {
        Value::String(s) => s.as_str(),
        Value::Object(m) if m.len() == 1 => m.keys().next()?.as_str(),
        _ => return None,
    };
    variants.iter().position(|x| x.name == name)
}

impl<'a> Node<'a> {
    /// Past the references to named types.
    fn resolved(mut self) -> Node<'a> {
        for _ in 0..16 {
            let Some(r) = self.at.get("$ref").and_then(Value::as_str) else { break };
            let name = r.rsplit('/').next().unwrap_or("");
            let Some((key, target)) = self.root.get("$defs").and_then(Value::as_object).and_then(|d| d.get_key_value(name)) else { break };
            self.at = target;
            self.ty = key.as_str();
            self.variant = "";
        }
        self
    }

    /// The place a JSON pointer leads to from here (`/weapon/damage`, `/on_use/0/actions`, a
    /// variant by its name: `/behavior/Chase/sight`); `None` when the data has no such place.
    pub fn at(self, pointer: &str) -> Option<Node<'a>> {
        let mut node = self;
        for part in pointer.split('/').skip(1) {
            while let Shape::Optional(inner) = node.shape() {
                node = inner;
            }
            node = match node.shape() {
                Shape::Struct(fields) => fields.into_iter().find(|f| f.key == part)?.node,
                Shape::List(inner) | Shape::Map(inner) => inner,
                Shape::Fixed(nodes) => *nodes.get(part.parse::<usize>().ok()?)?,
                Shape::Choice(variants) => variants.into_iter().find(|v| v.name == part)?.data?,
                _ => return None,
            };
        }
        Some(node)
    }

    /// The label of the last field on the way to `pointer` (`/building/ridge`: "Ridge"; an entry
    /// of a list, `/building/openings/0`, has its list's): what a change there is called in the
    /// history. `None` when the data has no such place or the way passes no field.
    pub fn label_at(self, pointer: &str) -> Option<String> {
        let mut node = self;
        let mut label = None;
        for part in pointer.split('/').skip(1) {
            while let Shape::Optional(inner) = node.shape() {
                node = inner;
            }
            node = match node.shape() {
                Shape::Struct(fields) => {
                    let field = fields.into_iter().find(|f| f.key == part)?;
                    label = Some(field.label());
                    field.node
                }
                Shape::List(inner) | Shape::Map(inner) => inner,
                Shape::Fixed(nodes) => *nodes.get(part.parse::<usize>().ok()?)?,
                Shape::Choice(variants) => variants.into_iter().find(|v| v.name == part)?.data?,
                _ => return None,
            };
        }
        label
    }

    /// The doc comment of the field (else of its type), tidied for reading; may be empty.
    pub fn help(self) -> String {
        let text = self.at.get("description").or_else(|| self.resolved().at.get("description")).and_then(Value::as_str).unwrap_or("");
        tidy(text)
    }

    /// The value a file may leave out here.
    pub fn default(self) -> Option<&'a Value> {
        self.at.get("default")
    }

    /// The name of the type here, when the place is a named type's (`TextureRef`, `Trigger`,
    /// the definition itself); empty for a plain value or a list.
    pub fn type_name(self) -> &'a str {
        if self.at.get("$ref").is_some() {
            self.resolved().ty
        } else if std::ptr::eq(self.at, self.root) {
            self.ty
        } else {
            ""
        }
    }

    pub fn shape(self) -> Shape<'a> {
        let n = self.resolved();
        let at = n.at;
        let ty = |v: &'a Value| v.get("type").and_then(Value::as_str);
        if let Some(any) = at.get("anyOf").and_then(Value::as_array) {
            let rest: Vec<&Value> = any.iter().filter(|s| ty(s) != Some("null")).collect();
            return match rest[..] {
                [one] if any.len() == 2 => Shape::Optional(Node { at: one, ..n }),
                _ => Shape::Any,
            };
        }
        if let Some(one) = at.get("oneOf").and_then(Value::as_array) {
            let mut variants = Vec::new();
            for alt in one {
                let doc = alt.get("description").and_then(Value::as_str).unwrap_or("");
                if let Some(names) = alt.get("enum").and_then(Value::as_array) {
                    variants.extend(names.iter().filter_map(Value::as_str).map(|name| Variant { name, doc: "", data: None, of: n.ty }));
                } else if let Some(name) = alt.get("const").and_then(Value::as_str) {
                    variants.push(Variant { name, doc, data: None, of: n.ty });
                } else if let Some((name, data)) = alt.get("properties").and_then(Value::as_object).and_then(|p| p.iter().next()) {
                    variants.push(Variant { name, doc, data: Some(Node { root: n.root, at: data, ty: n.ty, variant: name }), of: n.ty });
                }
            }
            return Shape::Choice(variants);
        }
        if let Some(names) = at.get("enum").and_then(Value::as_array) {
            return Shape::Choice(names.iter().filter_map(Value::as_str).map(|name| Variant { name, doc: "", data: None, of: n.ty }).collect());
        }
        match ty(at) {
            Some("object") => {
                if let Some(props) = at.get("properties").and_then(Value::as_object) {
                    let required: Vec<&str> = at.get("required").and_then(Value::as_array).map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
                    Shape::Struct(props.iter().map(|(key, sub)| Field { key, node: Node { at: sub, ..n }, required: required.contains(&key.as_str()) }).collect())
                } else if let Some(values) = at.get("additionalProperties").filter(|a| a.is_object()) {
                    Shape::Map(Node { at: values, ..n })
                } else {
                    Shape::Any
                }
            }
            Some("array") => {
                let fixed = at.get("minItems").and_then(Value::as_u64).filter(|m| at.get("maxItems").and_then(Value::as_u64) == Some(*m));
                if let Some(items) = at.get("prefixItems").and_then(Value::as_array) {
                    Shape::Fixed(items.iter().map(|i| Node { at: i, ..n }).collect())
                } else if let (Some(items), Some(count)) = (at.get("items"), fixed) {
                    Shape::Fixed((0..count).map(|_| Node { at: items, ..n }).collect())
                } else if let Some(items) = at.get("items") {
                    Shape::List(Node { at: items, ..n })
                } else {
                    Shape::Any
                }
            }
            Some("string") if at.get("format").and_then(Value::as_str) == Some("color") => Shape::Color,
            Some("string") => Shape::Text,
            Some("integer") => Shape::Int { min: at.get("minimum").and_then(Value::as_i64), max: at.get("maximum").and_then(Value::as_i64) },
            Some("number") => Shape::Float,
            Some("boolean") => Shape::Bool,
            _ => Shape::Any,
        }
    }

    /// A value to start with here: the default a file may leave out, else the plainest value
    /// of the shape (empty text, 0, off, nothing, an empty list, an enum's first variant).
    pub fn blank(self) -> Value {
        self.blank_at(0)
    }

    fn blank_at(self, depth: usize) -> Value {
        if let Some(d) = self.default() {
            return d.clone();
        }
        if depth > 8 {
            return Value::Null;
        }
        match self.shape() {
            Shape::Text => Value::String(String::new()),
            Shape::Color => Value::String("#ffffff".into()),
            Shape::Int { min, .. } => Value::from(min.unwrap_or(0).max(0)),
            Shape::Float => Value::from(0.0),
            Shape::Bool => Value::Bool(false),
            Shape::Choice(variants) => match variants.first() {
                Some(Variant { name, data: None, .. }) => Value::String(name.to_string()),
                Some(Variant { name, data: Some(n), .. }) => Value::Object([(name.to_string(), n.blank_at(depth + 1))].into_iter().collect()),
                None => Value::Null,
            },
            Shape::Optional(_) | Shape::Any => Value::Null,
            Shape::List(_) => Value::Array(Vec::new()),
            Shape::Fixed(nodes) => Value::Array(nodes.iter().map(|n| n.blank_at(depth + 1)).collect()),
            Shape::Map(_) => Value::Object(Default::default()),
            Shape::Struct(fields) => Value::Object(fields.iter().map(|f| (f.key.to_string(), if f.key == "count" { f.blank() } else { f.node.blank_at(depth + 1) })).collect()),
        }
    }

    /// What 0 means here, as the help text says it ("0 = never", "(0 = all at once)"): shown
    /// beside a number that is 0. `None`: the help doesn't say.
    pub fn zero_means(self) -> Option<String> {
        let help = self.help();
        let mut from = 0;
        while let Some(k) = help[from..].find("0 = ") {
            let at = from + k;
            from = at + 4;
            // (Not the end of 10 = …, nor of 1.0 = ….)
            if help[..at].ends_with(|c: char| c.is_alphanumeric() || c == '.') {
                continue;
            }
            let rest = &help[at + 4..];
            let end = rest.find([')', ';', ',', '.', ':']).unwrap_or(rest.len());
            let means = rest[..end].trim();
            if !means.is_empty() {
                return Some(means.to_string());
            }
        }
        None
    }
}

/// A doc comment as a help text: without the code marks and links of Rust docs, its lines
/// joined into paragraphs.
fn tidy(doc: &str) -> String {
    let mut out = String::new();
    for (k, para) in doc.split("\n\n").enumerate() {
        if k > 0 {
            out.push_str("\n\n");
        }
        let line = para.split('\n').map(str::trim).collect::<Vec<_>>().join(" ");
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '`' => {}
                // [`Type::field`] and [text](link): the text stays.
                '[' if chars.peek() == Some(&'`') => {}
                ']' if out.ends_with(|p: char| p.is_alphanumeric() || p == ')') && chars.peek() != Some(&'(') => {}
                _ => out.push(c),
            }
        }
    }
    out
}

/// `frame_w` as "Frame w".
pub fn plain_label(key: &str) -> String {
    let mut s = key.replace('_', " ");
    if let Some(f) = s.get(..1) {
        s = format!("{}{}", f.to_uppercase(), &s[1..]);
    }
    s
}

/// `GiveItem` as "Give item".
pub fn variant_label(name: &str) -> String {
    let mut out = String::new();
    for (k, c) in name.chars().enumerate() {
        if c.is_uppercase() && k > 0 {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The label of the field at `site` (see [`Field::site`]): the table's, else the key in words.
pub fn label(site: &str, key: &str) -> String {
    let found = LABELS.iter().find(|(s, _)| *s == site).or_else(|| LABELS.iter().find(|(s, _)| s.strip_prefix("*.") == Some(key)));
    found.map_or_else(|| plain_label(key), |(_, l)| l.to_string())
}

/// Labels that say more than the field's name (`*.key` = that key anywhere).
const LABELS: &[(&str, &str)] = &[
    ("*.id", "Id"),
    ("EntityInstance.text", "What it says here"),
    ("MapLighting.night_color", "Night colour"),
    ("MapLighting.fixed_sun", "The sun stands still"),
    ("BuildingShape.lit_windows", "Windows lit at night"),
    ("BuildingShape.uneven", "How uneven (its style's when off)"),
    ("BuildingShape.without", "Leaves out of its style"),
    ("BuildingStyleDef.uneven", "How uneven"),
    ("BuildingStyleDef.batter", "Walls draw in upwards"),
    ("BuildingStyleDef.bend", "Round roofs bend over"),
    ("BuildingStyleDef.upper_walls", "Upper walls and gables"),
    ("BuildingStyleDef.storey_from", "Upper storey begins at"),
    ("BuildingStyleDef.storey_out", "Upper storey stands out"),
    ("BuildingStyleDef.frame", "Timber frame"),
    ("BuildingStyleDef.timber", "Timbers' picture"),
    ("BuildingStyleDef.trim", "Sills', lintels' and brackets' picture"),
    ("BuildingStyleDef.stone", "Stones' picture"),
    ("BuildingStyleDef.foot_stones", "Stones along the foot"),
    ("BuildingStyleDef.corner_stones", "Large stones at the corners"),
    ("BuildingStyleDef.patches", "Where the plaster fell"),
    ("BuildingStyleDef.stains", "Weathered"),
    ("BuildingStyleDef.framed", "Openings that get a frame"),
    ("BuildingStyleDef.shutters", "Shutters' boards"),
    ("BuildingStyleDef.window", "Window of dormers, turrets and bays"),
    ("BuildingStyleDef.dormers", "A dormer for every"),
    ("BuildingStyleDef.porches", "Porches over doors"),
    ("BuildingStyleDef.chimneys", "Crooked stone chimneys' height"),
    ("BuildingStyleDef.rafters", "Rafters' ends show"),
    ("BuildingShape.round", "Round (a tower)"),
    ("BuildingShape.room_wall", "Round room's wall thickness"),
    ("Opening.angle", "Angle round the wall"),
    ("Opening.depth", "Set into the wall"),
    ("*.hp", "Hit points"),
    ("*.max_hp", "Hit points"),
    ("*.xp", "Experience"),
    ("*.dc", "Difficulty (DC)"),
    ("*.fps", "Frames per second"),
    ("*.frame_w", "Frame width"),
    ("*.frame_h", "Frame height"),
    ("*.w", "Width"),
    ("*.h", "Height"),
    ("*.srd", "SRD name"),
    ("*.cost_cp", "Cost (copper)"),
    ("*.coin_cp", "Coin value (copper)"),
    ("*.walk_ft", "Walking speed (feet)"),
    ("*.speed_ft", "Speed (feet)"),
    ("*.ac", "Armor class"),
    ("*.base_ac", "Base armor class"),
    ("*.cr", "Challenge rating"),
    ("*.dex_max", "Most DEX bonus"),
    ("*.str_min", "STR needed"),
    ("*.darkvision_ft", "Darkvision (feet)"),
    ("*.offset_y", "Line offset"),
    ("PoisonDef.always", "Full damage whatever the save"),
    ("PoisonDef.shaken", "An action wakes a sleeper"),
    ("Aftermath.shaken", "Another's action ends it"),
    ("Aftermath.hurt_ends", "Damage ends it"),
    ("Aftermath.also", "Also gives"),
    ("Aftermath.ongoing", "Damage each turn"),
    ("Aftermath.on_own_turn", "Damage on its own turns"),
    ("Aftermath.repeat", "Save again each turn"),
    ("Aftermath.repeat_hurt", "Save again when hurt"),
    ("Aftermath.then", "Second failure gives"),
    ("Aftermath.then_repeats", "Saves go on after it"),
    ("Aftermath.worse", "Failed by 5 also gives"),
    ("Aftermath.worse_rounds", "Failed by 5: rounds"),
    ("Aftermath.rest_dc", "Save after a long rest (DC)"),
    ("Aftermath.rest_max_hp", "Failed then: off its maximum HP"),
    ("Aftermath.shares_damage", "Shares its damage"),
    ("Aftermath.buffs", "More banes"),
    ("StatAction.no_save", "Without a saving throw"),
    ("StatAction.pull_ft", "Pulls the target closer"),
    ("StatAction.at_will", "As often as it likes"),
    ("StatAction.dashes", "Dash and Disengage for itself"),
    ("StatAction.more_attacks", "Attacks more this turn"),
    ("StatAction.foes_only", "Only its enemies"),
    ("StatAction.only_types", "Only creature types"),
    ("StatAction.not_types", "Not on creature types"),
    ("StatAction.push_ft", "Pushes the target away"),
    ("StatAction.effect_size", "Condition and push up to size"),
    ("StatAction.immune_saved", "Immune after a save"),
    ("StatAction.fling_ft", "Throws whom it holds"),
    ("SpellPart.AreaGrows.per_slot", "Feet more per slot level"),
    ("SpellPart.SaveOf.types", "Creature types"),
    ("SpellPart.SaveOf.from_size", "Or of this size and larger"),
    ("SpellPart.SaveOf.how", "They make the save"),
    ("SpellPart.Repeat.no_save", "Damage only, no save"),
    ("SpellPart.Repeat.by_level", "Its own damage dice"),
    ("ClipMap.as_made", "Keep as made"),
    ("Lasting.opaque", "Nobody sees through it"),
    ("Lasting.damage_limit", "Gone after damage in all"),
    ("Lasting.steered", "Moved (with Again)"),
    ("Lasting.enters", "Acts on whoever comes in"),
    ("Enters.AnyWay", "However they come in"),
    ("Enters.OwnMove", "Only walking in themselves"),
    ("Enters.Never", "Not on coming in"),
    ("StatAction.push_size", "Pull and push up to size"),
    ("StatAction.push_on_save", "Pushes on a successful save"),
    ("StatAction.kill_hp", "Kills at (hit points)"),
    ("StatAction.kill_falls", "To 0 hit points instead of dead"),
    ("SpellPart.Kill.falls", "To 0 hit points instead of dead"),
    ("SpellPart.Attack.miss_half", "Half damage on a miss"),
    ("SpellPart.Again.one_at_a_time", "One thing at a time"),
    ("SpellPart.Again.when_down", "Once its target is down"),
    ("SpellPart.Again.same_turn", "In the turn it fell already"),
    ("SpellPart.NoReturn.types", "Creature types that stay away"),
    ("SpellPart.NoReturn.at_once", "At once"),
    ("SpellPart.Ignites.damage", "Hurts every object in its area"),
    ("Weapon.burst_save", "Bursts, saving throw"),
    ("Weapon.harms", "Harms only creature types"),
    ("SpellPart.Push.per_mod", "Feet more per point of the modifier"),
    ("SpellPart.Mode.from_slot", "From slot level"),
    ("SpellPart.Only.up_to_size", "Up to size"),
    ("SpellPart.Only.held", "Only one it holds"),
    ("SpellPart.Ends.allies_hurt", "Its own side is hurt"),
    ("SpellPart.Leaps.feet", "Within"),
    ("Lasting.section_hp", "Hit points a ten-foot section"),
    ("Lasting.section_ac", "Armor class of a section"),
    ("Lasting.section_immune", "Sections are immune to"),
    ("Lasting.section_weak", "Sections are vulnerable to"),
    ("StatAction.spell_level", "Slot level of the spell"),
    ("StatAction.on_itself", "On itself"),
    ("StatAction.rusts", "Rusts metal"),
    ("StatAction.when_hit", "Also as a reaction when hit"),
    ("StatAction.in_water", "Only in water"),
    ("StatAction.leaps", "Leaps to its target"),
    ("StatAction.whirl_ft", "Its area moves a turn"),
    ("StatAction.darkness", "Darkness that goes with it"),
    ("StatAction.breaks_concentration", "Ends concentration"),
    ("StatAction.swallow", "Swallows whole"),
    ("StatAction.vanishes", "Gone while it holds one"),
    ("Swallow.holds", "Has room for"),
    ("Swallow.damage", "Damage inside"),
    ("Swallow.hurts", "When it comes"),
    ("Swallow.once", "Out after it came once"),
    ("Swallow.throws_up_at", "Throws up at (damage a turn)"),
    ("Swallow.save_dc", "Its save against that (DC)"),
    ("Swallow.no_attacks", "Attacks not made while full"),
    ("SwallowHurts.OwnStart", "As the creature's turn starts"),
    ("SwallowHurts.OwnEnd", "As the creature's turn ends"),
    ("SwallowHurts.TargetStart", "As the swallowed one's turn starts"),
    ("StatBlock.auras", "Bursts and auras"),
    ("StatAura.when", "When it acts"),
    ("StatAura.does", "What it does"),
    ("StatAura.while_able", "Not while incapacitated"),
    ("StatAura.reaction", "Takes its Reaction"),
    ("StatAura.difficult", "Difficult ground"),
    ("StatAura.rallies", "Gives allies heart"),
    ("StatSpell.aid", "Divine Aid"),
    ("SpellPart.InSight", "Only at whom the caster sees"),
    ("SpellPart.PlaceInSight", "Only at a place the caster sees"),
    ("SpellPart.NotCaster", "Not on the caster"),
    ("SpellPart.Lasts", "Lasts longer from a higher slot"),
    ("SpellPart.Lasts.by_slot", "Rounds by slot level"),
    ("SpellPart.Lasts.free_from", "No concentration from slot level"),
    ("SpellPart.Buff.by_slot", "Dice by slot level"),
    ("StatLegendary.once", "Once until its next turn"),
    ("HitRider.holds", "Creatures it holds at once"),
    ("SpellPart.Repeat.skill", "A check instead of a save"),
    ("SpellPart.Repeat.dc", "DC of its own"),
    ("SpellPart.Shape.types", "Creature types"),
    ("SpellPart.Shape.not", "Any type but those"),
    ("Buff.Advantage.only", "Only with these abilities"),
    ("Buff.CheckFloor.at_least", "The d20 counts at least"),
    ("SpellPart.Repeat.kept", "Stays after the full duration"),
    ("SpellPart.ThenSave.lets_go", "Drops the metal it holds"),
    ("FeatureEffect.ConditionImmunity.raging", "Only while raging"),
    ("SpellPart.Ends.hurt", "Damage ends it"),
    ("SpellPart.Ends.shaken", "Another's action ends it"),
    ("SpellPart.Ends.by_caster", "Only from the caster's side"),
    ("SpellPart.Repeat.hurt", "Save again when hurt"),
    ("SpellPart.Heal.divided", "Divided among them"),
    ("SpellPart.Repeat.no_turns", "Not at its turns"),
    ("SpellPart.Save.fought", "Advantage in a fight with the caster"),
    ("SpellPart.Repeat.of", "Saves that decide"),
    ("Lasting.turn_end", "Acts at the end of a turn"),
    ("Lasting.rolls", "Rolls (with Again)"),
    ("StatAction.extra", "More damage"),
    ("*.escape_dc", "Escape DC"),
    ("StatAction.bonus", "Takes its Bonus Action"),
    ("*.max_size", "Largest size"),
    ("StatAction.only_on", "Only on a target that is"),
    ("StatAction.drains", "Regains the damage taken of type"),
    ("StatAction.spell", "Casts the spell"),
    ("StatAction.spares_charm", "Doesn't end its own charm"),
    ("StatBlock.multiattack_of", "Multiattack's parts"),
    ("MultiPart.times", "Times"),
    ("MultiPart.spells", "Spells instead"),
    ("MultiPart.actions", "Actions with a save"),
    ("MultiPart.way", "Way (0 = the only one)"),
    ("HitRider.when_dropped", "Only at 0 hit points"),
    ("HitRider.with_advantage", "Only with advantage"),
    ("HitRider.then_attack", "Then makes the attack"),
    ("*.moved_ft", "After a straight move of"),
    ("FeatureEffect.Act.instead", "Used up: paid from"),
    ("PoisonDef.ammunition", "Pieces of ammunition a dose coats"),
    ("TrapSpec.times", "Damage rolled (times)"),
    ("TrapSpec.scales", "Scales with the hero's level"),
    ("DiseaseDef.ends_with_condition", "Magic that ends its condition ends it"),
    ("DiseaseDef.at_dawn", "Saves daily at dawn (not after long rests)"),
    ("DiseaseDef.immunity_days", "Immune afterwards (days)"),
    ("WhenHurt.exhausted", "Only with exhaustion"),
    ("MagicItem.cursed", "Cursed (binds whoever attunes to it)"),
    ("MagicItem.use_minutes", "Use lasts (minutes, dice)"),
    ("MagicItem.use_feet", "Acts on everyone within"),
    ("MagicItem.use_charges", "Charges a use spends"),
    ("MagicItem.use_worn", "Used while worn"),
    ("MagicItem.use_ends_free", "Ending it is free"),
    ("SpellPart.Cure.contagion", "Ends a magical contagion"),
    ("SpellPart.Cure.curse", "Ends every curse"),
    ("SpellPart.Cure.max_hp", "Gives back lowered maximum HP"),
    ("SpellPart.LowerMaxHp.loss", "Off the maximum HP"),
    ("HitRider.max_hp", "Off the target's maximum HP"),
    ("StatAction.max_hp", "Off the target's maximum HP"),
    ("MaxHpLoss.by_damage", "As much as the damage taken"),
    ("MaxHpLoss.damage_type", "Only damage of type"),
    ("MaxHpLoss.dice", "Dice or a number"),
    ("MaxHpLoss.on_save", "On a successful save too"),
    ("MaxHpLoss.least", "Never below"),
    ("Buff.Curse.does", "What it does"),
    ("CurseDoes.no_healing", "No hit points back"),
    ("CurseDoes.heals_in_water", "But heals in water"),
    ("CurseDoes.keeps_max_hp", "Maximum HP stays lowered after a rest"),
    ("CurseDoes.no_rest", "No benefit from a long rest"),
    ("CurseDoes.max_hp_dice", "Off its maximum HP every 24 hours"),
    ("ItemDef.max_stack", "Stack size"),
    ("ItemDef.on_use", "When used"),
    ("ItemDef.use_on", "Used on"),
    ("ItemDef.use_anim", "Animation when used"),
    ("ItemDef.wear", "Shown as"),
    ("ItemDef.model", "3D model in the hand"),
    ("ItemDef.anims", "Animations"),
    ("ItemDef.bag_slots", "Extra bag slots"),
    ("ItemDef.quest", "Quest item"),
    ("PropDef.texture", "Picture on the map"),
    ("PropDef.picture", "Picture"),
    ("PropDef.map_symbol", "On the map"),
    ("PropDef.walk_on", "Walked on"),
    ("PropDef.window", "Lets in light"),
    ("PropDef.wind", "Sways in the wind"),
    ("WalkOn.step", "Footstep sound"),
    ("MaterialDef.map_kind", "On the map"),
    ("MaterialDef.texels", "Texture pixels per world pixel"),
    ("MaterialDef.second_share", "Second texture's share"),
    ("MaterialDef.detail", "Detail picture"),
    ("MaterialDef.shore", "Shore fade"),
    ("MaterialDef.lies_over", "Lies over its neighbours"),
    ("MaterialDef.water", "Drawn as water"),
    ("MaterialDef.depth", "Chasm depth"),
    ("MaterialDef.floor", "Chasm floor"),
    ("MaterialDef.deadly", "A fall kills"),
    ("MaterialDef.fall_dc", "Save DC to catch the edge"),
    ("MaterialDef.wall_texture", "Wall picture"),
    ("WaterLook.deep", "Deep colour"),
    ("WaterLook.shallow", "Shallow colour"),
    ("WaterLook.bed", "Bed"),
    ("WaterLook.sea", "The sea"),
    ("WaterLook.surf", "Surf on its shores"),
    ("MapSettings.party_level", "Meant for level"),
    ("MapSettings.water_ways", "The water's ways"),
    ("WaterWay.at", "Point in the water (tiles)"),
    ("WaterWay.way", "Runs"),
    ("Wind.toward", "Blows toward"),
    ("SkinDef.map", "Maps on parchment"),
    ("FontRoles.map", "Map lettering"),
    ("FontRoles.number", "Numbers"),
    ("MapLook.symbols", "Map symbols"),
    ("PropDef.default_state", "First state"),
    ("PropDef.use_spot", "Sitting / sleeping spot"),
    ("PropDef.work_spot", "Work spot"),
    ("UseSpot.long_rest", "Long rest (8 hours)"),
    ("PropDef.climb_dc", "Climbing difficulty (DC)"),
    ("PropDef.model", "3D model"),
    ("PropDef.picture_offset", "Picture moved by"),
    ("PropDef.interactive", "Interactive when placed"),
    ("LightSpec.offset", "Its place (east, south)"),
    ("PropState.hours", "By the clock (from, to)"),
    ("CharacterDef.combatant", "Takes part in fights"),
    ("CharacterDef.nerve", "When it turns hostile"),
    ("CharacterDef.speed", "Walking speed outside fights"),
    ("CharacterDef.stats", "Stat block"),
    ("CharacterDef.gear_locked", "Gear can't be changed"),
    ("CharacterDef.weight", "Body weight"),
    // (A quest in the words of the manual's quest chapter, 05-database.md.)
    ("QuestDef.giver_name", "Shown as"),
    ("QuestDef.goes_on_without_giver", "Goes on when its giver dies"),
    ("QuestDef.requires", "Offered when"),
    ("QuestDef.offer", "Offering it"),
    ("QuestDef.stages", "Journal lines"),
    ("QuestDef.targets", "Leads to"),
    ("QuestDef.objects", "Quest objects"),
    ("QuestOffer.lines", "The giver says first"),
    ("QuestOffer.accept", "Answer that accepts"),
    ("QuestOffer.decline", "Answer that declines"),
    ("QuestOffer.accepted", "After accepting"),
    ("QuestOffer.declined", "After declining"),
    ("QuestStep.done", "Done when"),
    ("QuestStep.giver_line", "The giver says meanwhile"),
    ("QuestStep.on_start", "When the step starts"),
    ("QuestStep.on_done", "When it is done"),
    ("QuestStep.first_to", "Until then, leads to"),
    ("StepGoal.Talk.when", "Only when"),
    ("StepGoal.Talk.speaker", "Shown as"),
    ("Condition.cond", "Condition"),
    ("Condition.negate", "Not (true when it doesn't hold)"),
    ("SpellDef.parts", "What it does"),
    ("ModelDef.clip_files", "More animation files"),
    ("ModelDef.shared_clips", "Animations from other models"),
    ("ModelDef.texture", "Shared texture"),
    ("ModelDef.female", "Offered as female"),
    ("ModelDef.playable", "Offered in the character creator"),
    ("ModelDef.bone_scales", "Build: bone scales"),
    ("ModelDef.grip", "Where the hands hold"),
    ("ModelDef.held_scale", "Size of held things"),
    ("ModelDef.sway", "Cloth that swings"),
    ("ModelPart.fitted", "Moved on its bone"),
    ("PartFit.body", "On the figure"),
    ("PartFit.bone", "Set by the bone"),
    ("PartFit.offset", "Moved"),
    ("PartFit.turn", "Turned"),
    ("PartFit.scale", "Size"),
    ("Sway.across", "Held to the chains beside"),
    ("Sway.closed", "Chains close round (a skirt)"),
    ("Sway.form", "Moves as"),
    ("SwayCollider.to", "To bone"),
    ("ColorFeature.mask", "Mask picture"),
    ("ProjectConfig.name", "The game's name"),
    ("ProjectConfig.start_map", "It starts on"),
    ("ProjectConfig.start_spawn", "At the spawn point"),
    ("ProjectConfig.player", "The player's character"),
    ("ProjectConfig.player_portrait", "The player's portrait"),
    ("ProjectConfig.creation", "Character creator"),
    ("ProjectConfig.inventory_size", "Bag slots"),
    ("ProjectConfig.party_size", "The party's size"),
    ("ProjectConfig.party_building", "Building the party"),
    ("PartyBuilding.enabled", "Show the step Your party"),
    ("PartyBuilding.ready_made", "Ready-made characters offered"),
    ("PartyBuilding.own_members", "Players make their own members"),
    ("ProjectConfig.progression", "Experience and levels"),
    ("ProjectConfig.rules", "The SRD's options"),
    ("ProjectConfig.skills", "Magic"),
    ("ProjectConfig.srd", "The SRD's content in the game"),
    ("ProjectConfig.day_minutes", "A day lasts (minutes)"),
    ("ProjectConfig.start_hour", "The game starts at (hour)"),
    ("ProjectConfig.corpse_minutes", "Corpses lie for (minutes)"),
    ("ProjectConfig.kill_standing", "Standing lost for an unseen kill"),
    ("ProjectConfig.kill_standing_seen", "Standing lost for a witnessed kill"),
    ("ProjectConfig.ground_loot_hours", "Loot on the ground lasts (hours)"),
    ("ProjectConfig.map_titles", "Maps' titles"),
    ("ProjectConfig.skin", "UI skin"),
    ("ProjectConfig.fonts", "Fonts"),
    ("ProjectConfig.dialog_portraits", "Portraits in dialogs"),
    ("ProjectConfig.auto_emotions", "Emotions by themselves"),
    ("ProjectConfig.eight_facings", "Characters face eight ways"),
    ("ProjectConfig.shadow_softness", "Shadows' softness"),
    ("ProjectConfig.loading_sign", "Sign on a long map change"),
    ("LoadingSign.after", "After (seconds of black)"),
    ("ProjectConfig.title", "Title screen"),
    ("ProjectConfig.menu", "Pause menu"),
    ("ProjectConfig.sfx", "The game's sounds"),
    ("ProjectConfig.battle_music", "Music of fights"),
    ("ProjectConfig.language", "Written in"),
    ("ProjectConfig.languages", "Translated into"),
    ("ProjectConfig.hooks", "Script hooks"),
    ("Trigger.on", "When"),
    ("Trigger.conditions", "If"),
    ("Trigger.actions", "Do"),
    ("Trigger.once", "Only once"),
    // Spawner and encounter zones.
    ("Respawn.After.minutes", "Back after (minutes of game time)"),
    ("ZoneKind.Encounter.level", "Meant for level"),
    // World maps: what happens on the way.
    ("WorldMapDef.terrains", "Terrains"),
    ("Terrain.terrain", "Terrain (empty: every other)"),
    ("Terrain.spawn", "Party's spawn point"),
    ("Terrain.foes", "Monsters' zone"),
    ("Encounters.every", "A stretch, in hours"),
    ("Encounters.chance", "Chance per stretch"),
    ("When.Chance.every", "A stretch, in hours"),
    ("When.Chance.chance", "Chance per stretch"),
    ("When.Share.share", "Share of the way"),
    ("RouteEvent.common", "Common event"),
    ("RouteEvent.function", "Script function"),
    ("RouteEvent.once", "Once in a game"),
    // Vehicles and passage.
    ("VehicleDef.speed", "Speed (times on foot)"),
    ("VehicleDef.seats", "Seats (0: any)"),
    ("VehicleDef.load", "Load it takes (0: any)"),
    ("VehicleDef.encounters", "Its own encounters"),
    ("FeatDef.repeatable", "Can be taken more than once"),
    ("FeatDef.ability_increase", "Ability score increase"),
    ("FeatDef.proficiencies", "Skills or tools to choose"),
    ("FeatDef.spells", "Spells it teaches"),
    ("FeatSpells.lists", "Spell lists to choose from (classes)"),
    ("FeatSpells.cantrips", "Cantrips"),
    ("FeatSpells.spells", "Level 1 spells (once a long rest)"),
    ("FeatSpells.abilities", "Spellcasting abilities (empty: INT, WIS, CHA)"),
    ("ClassFeature.text_only", "Text only (not played out)"),
    ("RaceTrait.text_only", "Text only (not played out)"),
    ("FeatDef.text_only", "Text only (not played out)"),
    ("ClassFeature.requires", "Features it needs first"),
    ("FeatureChoice.Spells.lists", "Spell lists (classes; empty: its own)"),
    ("FeatureEffect.Act.spend", "Uses it spends (0: one)"),
    ("Spellcasting.swap", "Changing prepared spells"),
    ("BackgroundDef.ability_scores", "Ability scores it raises"),
    ("BackgroundDef.feat", "Origin feat"),
    ("BackgroundDef.feat_picks", "Chosen with the feat"),
    ("BackgroundDef.language_choices", "Languages to choose"),
    ("BackgroundDef.gold", "Or gold instead (gp)"),
    ("RaceTrait.choice", "Only with this pick (choice:option)"),
    ("RaceTrait.level", "From hero level"),
    ("CharacterCreation.languages", "Every hero speaks"),
    ("CharacterCreation.language_choices", "Languages every hero chooses"),
    ("CharacterCreation.alignment", "Ask the hero's alignment"),
    ("CharacterCreation.god_classes", "Classes that must choose a god"),
    ("GodDef.title", "Title"),
    ("GodDef.domains", "Domains it stands for"),
    ("GodDef.icon", "Holy symbol"),
    ("Cond.Alignment.law", "Law (any of these; none: any)"),
    ("Cond.Alignment.morality", "Morality (any of these; none: any)"),
    ("Action.SetAlignment.law", "Law (none: as it is)"),
    ("Action.SetAlignment.morality", "Morality (none: as it is)"),
    ("Prerequisite.level", "Level (0: any)"),
    ("Prerequisite.abilities", "One of these abilities"),
    ("Prerequisite.score", "At least this score"),
    ("Prerequisite.feature", "Needs the feature"),
    ("AbilityIncrease.points", "Points (+1 each)"),
    ("AbilityIncrease.abilities", "To abilities (empty: any)"),
    ("AbilityIncrease.max", "Up to (0: 20)"),
    ("VehicleDef.table", "Its table"),
    ("Upkeep.money", "Money a day"),
    ("Upkeep.items", "Items a day"),
    ("Upkeep.waiting", "Also while it waits"),
    ("Route.from_arrival", "Arriving at its first place"),
    ("Route.to_arrival", "Arriving at its second place"),
    ("Route.vehicles", "Who travels it (empty: on foot, mounted)"),
    ("Place.passage", "Passage and hire sold here"),
    ("Passage.fare", "Fare per hour of the route"),
    ("Passage.routes", "On the routes (empty: all it can travel)"),
    ("Passage.hire", "Hired out (else passage)"),
    ("RulesSettings.upkeep", "Upkeep of vehicles"),
    ("RulesSettings.multiclassing", "Multiclassing"),
    ("ClassDef.build", "Suggested build"),
    ("ClassDef.multiclass", "Prerequisites (ability, score)"),
    ("ClassDef.multiclass_any", "One of them is enough"),
    ("ClassDef.multiclass_proficiencies", "Proficiencies a later class gives"),
    ("ClassDef.multiclass_skills", "Skills a later class gives"),
];

/// The sections of a definition's form: `(title, fields)`, the fields separated by spaces, one
/// with `~` before it for advanced use (shown with *Show all fields*). A type that isn't listed
/// has no sections (its fields in their own order).
pub fn sections(ty: &str) -> &'static [(&'static str, &'static str)] {
    SECTIONS.iter().find(|(t, _)| *t == ty).map_or(&[], |(_, s)| s)
}

pub type Sections = &'static [(&'static str, &'static str)];

/// The Inspector's sections of a placed thing, by what it is (`Prop`, `Character`, `Item`): the
/// fields that mean something for it. The section without a title holds what the Inspector
/// shows itself or what means nothing for that kind.
pub fn entity_sections(kind: &str) -> Sections {
    match kind {
        // A prop whose definition's event reads what it says where it stands (`self_text()`: a
        // sign, a notice board): its text first.
        "Prop that says something" => &[
            ("Placed here", "text name facing active"),
            ("Its own, instead of the definition's", "container lock loot light"),
            ("Events", "triggers"),
            ("", "uid kind def x y angle state count patrol schedule shop appearance equipment inventory portrait activity faction stats behavior carrying"),
        ],
        "Prop" => &[
            ("Placed here", "name facing active ~text"),
            ("Its own, instead of the definition's", "container lock loot light"),
            ("Events", "triggers"),
            // (Its state: picked among the definition's states above the form.)
            ("", "uid kind def x y angle state count patrol schedule shop appearance equipment inventory portrait activity faction stats behavior carrying"),
        ],
        "Character" => &[
            ("Placed here", "name facing active faction"),
            ("Daily life", "patrol schedule activity carrying"),
            ("Their own, instead of the definition's", "behavior appearance equipment inventory portrait shop loot stats light"),
            ("Events", "triggers"),
            ("", "uid kind def x y angle count state container lock text"),
        ],
        _ => &[("Placed here", "name count active light"), ("Events", "triggers"), ("", "uid kind def x y facing angle state container lock loot patrol schedule shop appearance equipment inventory portrait activity faction stats behavior text carrying")],
    }
}

/// The sections of a map's settings.
pub const MAP_SECTIONS: Sections = &[("Light and weather", "lighting weather wind fog background"), ("Water", "water_ways"), ("Sound", "music battle_music"), ("Beyond the edges", "edges parallax"), ("Events", "triggers"), ("Balance", "party_level")];

/// The Inspector's sections of a world map's place (the World map document; its id is in the
/// Inspector's head).
pub const PLACE_SECTIONS: Sections = &[("Place", "name description known"), ("Where it leads", "map spawn"), ("On the picture", "x y"), ("Passage and hire", "passage"), ("", "id")];

/// The Inspector's sections of a world map's route (the World map document).
pub const ROUTE_SECTIONS: Sections = &[("Route", "from to time unit terrain"), ("Who travels it", "vehicles needs"), ("Where it arrives", "from_arrival to_arrival"), ("Encounters", "encounters"), ("Events on the way", "events"), ("Its line", "points"), ("", "id")];

/// A world map's own fields in its document, beside the canvas that holds its places and routes.
pub const WORLD_MAP_OWN_SECTIONS: Sections = &[("Basics", "id name"), ("Picture", "picture width height"), ("Sound", "music"), ("Terrains and their battle maps", "terrains"), ("", "places routes")];

/// The Inspector's sections of a zone.
pub const ZONE_SECTIONS: Sections = &[("Zone", "name kind"), ("Place (tiles)", "x y w h shape"), ("Events", "triggers"), ("Spawned characters", "~loot"), ("", "uid")];

const SECTIONS: &[(&str, Sections)] = &[
    ("TextureDef", &[("Picture", "id image frame_w frame_h scale"), ("Use", "kind ~tags")]),
    (
        "ItemDef",
        &[
            ("Basics", "id name description icon max_stack value quest"),
            ("Using it", "consumable on_use use_on use_anim uses teaches food"),
            ("Equipment", "weapon armor tool bag_slots light wear"),
            ("In the hand", "model anims"),
            ("Rules", "srd cost_cp weight coin_cp magic silvered poison"),
            ("Farming and homes", "crop furniture"),
        ],
    ),
    (
        "PropDef",
        &[
            ("Basics", "id name model texture picture"),
            ("Shape", "hitbox solid low flat block counter shadow wind picture_offset ~snap map_symbol"),
            ("States and events", "default_state states triggers"),
            ("Behaviour", "interactive container lock door window light use_spot work_spot"),
            ("Terrain", "difficult obscures climb climb_dc"),
            ("Gathering and farming", "gather regrow plot"),
            ("Rules", "object trap"),
            ("Building", "building"),
            ("Walked on", "walk_on"),
        ],
    ),
    (
        "CharacterDef",
        &[
            ("Basics", "id name description race sex faction behavior combatant hostile nerve cannot_die speed"),
            ("Look", "appearance portrait moods light hitbox"),
            ("Rules", "stats class level weight"),
            ("Gear", "equipment inventory gear_locked loot shop"),
            ("Events", "triggers"),
        ],
    ),
    ("SoundDef", &[("Sound", "id file volume caption loop_from loop_to")]),
    (
        "QuestDef",
        &[
            ("Basics", "id title description xp"),
            ("Giver", "giver giver_name requires offer goes_on_without_giver"),
            ("Steps", "stages steps objects ~targets"),
            ("Rewards", "rewards"),
        ],
    ),
    ("StructureDef", &[("Basics", "id name category w h"), ("Contents (edited on the map)", "~materials ~ground ~decor_defs ~decor ~clear ~collision ~entities")]),
    (
        "SpellDef",
        &[
            ("Basics", "id name description icon level school classes"),
            ("Casting", "casting range area components material costly ritual concentration duration_rounds duration"),
            ("Effect", "parts visual story_only"),
        ],
    ),
    ("RecipeDef", &[("Basics", "id result count ingredients"), ("Needs", "station station_state tools skill level"), ("Quality", "quality")]),
    ("AchievementDef", &[("Basics", "id name description icon hidden"), ("Unlocked when", "conditions")]),
    (
        "RaceDef",
        &[
            ("Basics", "id name description parent playable faction"),
            ("Look", "bodies_male bodies_female size colors"),
            ("Rules", "ability_bonuses walk_ft size_category darkvision_ft hp_per_level languages resistances skills traits choices"),
        ],
    ),
    (
        "ModelDef",
        &[
            ("Basics", "id name file texture height stand"),
            ("Animations", "clips clip_files shared_clips rig"),
            ("Colours", "features"),
            ("Character creator", "playable female"),
            ("Pieces", "part parts sway"),
            ("Build and hands", "bone_scales grip held_scale"),
        ],
    ),
    (
        "MaterialDef",
        &[("Basics", "id name texture texels priority map_kind"), ("Variety", "second_texture patch_size second_share detail detail_size"), ("Edges", "edge edge_noise rim shore lies_over"), ("Walking", "walk difficult step"), ("Movement", "scroll frames fps"), ("Water", "water"), ("Chasm", "depth floor deadly fall_dc wall_texture")],
    ),
    ("BuildingStyleDef", &[
        ("Basics", "id name description uneven lean batter bend"),
        ("Walls and roof", "walls upper_walls roofs patches stains"),
        ("Upper storey and timbers", "storey_from storey_out frame timber trim rafters"),
        ("Stones", "stone foot_stones corner_stones buttresses chimneys"),
        ("Built onto it", "window dormers turrets bay_windows porches framed shutters ivy_picture ivy"),
    ]),
    ("ScatterDef", &[("Scatter set", "id name props density spacing flip layer against_walls")]),
    ("FontDef", &[("Font", "id name file pixel scale offset_y"), ("Licence", "license credit")]),
    (
        "SkinDef",
        &[
            ("Basics", "id name"),
            ("Windows", "frame section background border dialog name_box hud"),
            ("Buttons", "button button_hover button_fill button_hover_fill cursor cursor_fill"),
            ("Toasts", "toast toast_fill toast_text"),
            ("Text and bars", "text hp mana xp colors"),
            ("Map", "map"),
        ],
    ),
    ("CommonEventDef", &[("Basics", "id name trigger"), ("Actions", "actions")]),
    ("BackgroundDef", &[("Basics", "id name description"), ("Gives", "ability_scores feat feat_picks proficiencies language_choices equipment gold")]),
    (
        "ClassDef",
        &[
            ("Basics", "id name description hit_die ability_order build"),
            ("Training", "saves proficiencies skill_choices skill_options"),
            ("Multiclassing", "multiclass multiclass_any multiclass_proficiencies multiclass_skills"),
            ("Starting gear", "equipment starting_gold equipment_gold"),
            ("Levels", "levels features spellcasting"),
            ("Subclasses", "subclass_level subclass_title subclasses"),
        ],
    ),
    (
        "DiseaseDef",
        &[
            ("Basics", "id name description"),
            ("Catching it", "save dc onset onset_days"),
            ("While sick", "exhaustion keeps_exhaustion no_natural_healing no_rest_healing half_hit_dice max_hp_loss condition ends_with_condition when_hurt"),
            ("Fighting it off", "course at_dawn immunity_days"),
        ],
    ),
    ("CutsceneDef", &[("Basics", "id name map"), ("Timeline", "tracks")]),
    ("AnimationDef", &[("Basics", "id name"), ("Parts", "cels emitters flashes sounds")]),
    ("VisualScript", &[("Basics", "id name description params returns"), ("Graph (edited in the node editor)", "~nodes ~links")]),
    ("WorldMapDef", &[("Basics", "id name"), ("Picture", "picture width height"), ("Sound", "music"), ("Places", "places"), ("Routes", "routes"), ("Terrains and their battle maps", "terrains")]),
    ("VehicleDef", &[("Basics", "id name description kind"), ("Travel", "speed seats load picture"), ("Price and upkeep", "price upkeep"), ("Encounters on its journeys", "encounters table")]),
    ("GodDef", &[("Basics", "id name title pantheon description"), ("Faith", "alignment domains icon")]),
    ("FeatDef", &[("Basics", "id name category description text_only icon"), ("Who can take it", "prerequisite repeatable"), ("What it gives", "ability_increase proficiencies spells effects")]),
];

/// The pages of the game's settings (the *Game* group of the Project browser): `(title, what
/// is on it, fields)`, the fields of the project's settings (`ProjectConfig`) separated by
/// spaces, one with `~` before it for advanced use. Every field is on one page (a test).
pub const PAGES: &[(&str, &str, &str)] = &[
    ("Game", "What the game is called and where it starts.", "name ~start_map ~start_spawn credits ~tile_size ~engine_version ~format ~id"),
    ("Hero & party", "The player's character, the character creator, the bag, the party's size and how it is built, companions, levels.", "player player_portrait creation inventory_size party_size party_building progression"),
    ("Rules", "The SRD's options, magic, and what the game says about the rules it uses.", "rules skills srd"),
    ("World", "The day, how long corpses and the loot left on the ground last, the factions, how they stand to each other and what killing one of theirs costs, the maps' titles.", "day_minutes start_hour corpse_minutes ground_loot_hours ~factions kill_standing kill_standing_seen map_titles"),
    ("Look & feel", "The UI's skin and fonts, portraits and emotions in dialogs, how characters face, how soft shadows are, the sign on a long map change's black.", "skin fonts dialog_portraits auto_emotions eight_facings shadow_softness loading_sign"),
    ("Title & menus", "The title screen, the pause menu, the action bar.", "title menu action_bar"),
    ("Sound", "The sounds the game itself plays, and the music of fights.", "sfx battle_music"),
    ("Languages", "The language the game is written in and the ones it is translated into.", "language languages"),
    ("Scripts & plugins", "Script functions the game calls at its own moments, and plugins.", "~hooks ~plugins"),
];

/// A page's name in scripts and tab names: `Hero & party` -> `hero-party`.
pub fn page_slug(title: &str) -> String {
    title.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

/// The kinds of definition (or `Map`) the field at `site` names, when it holds an id: the form
/// shows a picker there. Empty: no id.
pub fn reference(site: &str) -> &'static [RefKind] {
    REFERENCES.iter().chain(NOT_FOLLOWED).find(|(s, _)| *s == site).map_or(&[], |(_, kinds)| kinds)
}

/// Fields that name a character either by its name on a map (a placed character: *tilda*) or
/// by a character definition's id: the engine takes either (a quest's giver and its talk steps'
/// characters, `runtime/quests.rs`; *Was knocked out*). Their pickers offer the placed
/// characters beside the definitions, and a name is missing only when neither has it. (Renames
/// of definitions still follow them: they stay in [`REFERENCES`].)
pub const PLACED_NAMES: &[&str] = &["QuestDef.giver", "StepGoal.Talk.character", "Cond.KnockedOut.name"];

/// Whether the field at `site` takes a placed character's name as well as a definition's id
/// ([`PLACED_NAMES`]).
pub fn takes_placed_name(site: &str) -> bool {
    PLACED_NAMES.contains(&site)
}

/// Ids the engine's renames don't follow (yet): the form still shows a picker there.
#[rustfmt::skip]
const NOT_FOLLOWED: &[(&str, &[RefKind])] = &[];

/// Fields that hold an id, with the kinds it may name: exactly the fields the engine's renames
/// follow (the test `references_agree_with_renames` renames through made-up values with
/// everything in them and prints the lines this table should have).
#[rustfmt::skip]
const REFERENCES: &[(&str, &[RefKind])] = {
    use RefKind::*;
    &[
        ("ActEffect.Spell.spell", &[Spell]),
        ("Action.CallCommon.id", &[CommonEvent]),
        ("Action.Carry.prop", &[Prop]),
        ("Action.CastSpell.spell", &[Spell]),
        ("Action.ChangeShape.form", &[Character]),
        ("Action.CureDisease.disease", &[Disease]),
        ("Action.Cutscene.function", &[Cutscene]),
        ("Action.Equip.item", &[Item]),
        ("Action.ExposeDisease.disease", &[Disease]),
        ("Action.GiveItem.item", &[Item]),
        ("Action.GiveItemTo.item", &[Item]),
        ("Action.LearnSpell.spell", &[Spell]),
        ("Action.OpenWorldMap.world", &[WorldMap]),
        ("Action.OpenWorldMap.by", &[Vehicle]),
        ("Action.GiveVehicle.vehicle", &[Vehicle]),
        ("Action.GiveVehicle.world", &[WorldMap]),
        ("Action.TakeVehicle.vehicle", &[Vehicle]),
        ("Action.GiveFeat.feat", &[Feat]),
        ("Action.SetGod.god", &[God]),
        ("Action.PlayMusic.sound", &[Sound]),
        ("Action.PlayMusicEffect.sound", &[Sound]),
        ("Action.PlaySound.sound", &[Sound]),
        ("Action.Poison.item", &[Item]),
        ("Action.Quest.quest", &[Quest]),
        ("Action.SetClass.class", &[Class]),
        ("Action.SetSkill.skill", &[Skill]),
        ("Action.SetSpawners.map", &[Map]),
        ("Action.SetWeather.map", &[Map]),
        ("Action.SetWind.map", &[Map]),
        ("Action.ShopStock.item", &[Item]),
        ("Action.ShowImage.texture", &[Texture]),
        ("Action.ShowPicture.texture", &[Texture]),
        ("Action.TakeItem.item", &[Item]),
        ("Action.TakeItemFrom.item", &[Item]),
        ("Action.TeachSpell.spell", &[Spell]),
        ("Action.SendHome.map", &[Map]),
        ("Action.Teleport.map", &[Map]),
        ("Action.UnlockAchievement.id", &[Achievement]),
        ("AnimSound.sound", &[Sound]),
        ("Appearance.model", &[Model]),
        ("Appearance.parts", &[Model]),
        ("Buff.SkillBonus.skill", &[Skill]),
        ("Buff.SkillAdvantage.skill", &[Skill]),
        ("SpellPart.Repeat.skill", &[Skill]),
        ("Cel.texture", &[Texture]),
        ("BackgroundDef.feat", &[Feat]),
        ("CharacterCreation.body_female", &[Model]),
        ("CharacterCreation.god_classes", &[Class]),
        ("CharacterCreation.body_male", &[Model]),
        ("CharacterCreation.store", &[Character]),
        ("CharacterDef.race", &[Race]),
        ("Cond.Attuned.item", &[Item]),
        ("Cond.Class.class", &[Class]),
        ("Cond.Defeated.character", &[Character]),
        ("Cond.HasDisease.disease", &[Disease]),
        ("Cond.HasFeat.feat", &[Feat]),
        ("Cond.Worships.god", &[God]),
        ("Cond.HasItem.item", &[Item]),
        ("Cond.KnockedOut.name", &[Character]),
        ("Cond.KnowsSpell.spell", &[Spell]),
        ("Cond.PlayerRace.race", &[Race]),
        ("Cond.Quest.quest", &[Quest]),
        ("Cond.Skill.skill", &[Skill]),
        ("Costly.item", &[Item]),
        ("CutsceneDef.map", &[Map]),
        ("EdgeLink.target_map", &[Map]),
        ("EncounterEntry.character", &[Character]),
        ("EntityInstance.carrying", &[Prop]),
        ("EntityInstance.def", &[Item, Prop, Character]),
        ("FeatureEffect.Act.anim", &[Animation]),
        ("FeatureEffect.AlwaysPrepared.spells", &[Spell]),
        ("FeatureEffect.CheckAdvantage.skill", &[Skill]),
        ("FeatureEffect.CheckBonus.skill", &[Skill]),
        ("FeatureEffect.SpellDamageBonus.spell", &[Spell]),
        ("FontRoles.dialog", &[Font]),
        ("FontRoles.fallback", &[Font]),
        ("FontRoles.hud", &[Font]),
        ("FontRoles.map", &[Font]),
        ("FontRoles.number", &[Font]),
        ("FontRoles.title", &[Font]),
        ("FontRoles.ui", &[Font]),
        ("FxSprite.texture", &[Texture, Animation]),
        ("GameSfx.attack", &[Sound]),
        ("GameSfx.defeat", &[Sound]),
        ("GameSfx.dialog", &[Sound]),
        ("GameSfx.hit", &[Sound]),
        ("GameSfx.hurt", &[Sound]),
        ("GameSfx.level_up", &[Sound]),
        ("GameSfx.open_container", &[Sound]),
        ("GameSfx.pickup", &[Sound]),
        ("GameSfx.portal", &[Sound]),
        ("GameSfx.unlock", &[Sound]),
        ("GameSfx.victory", &[Sound]),
        ("HeroClass.class", &[Class]),
        ("HitRider.disease", &[Disease]),
        ("ItemDef.furniture", &[Prop]),
        ("ItemDef.teaches", &[Spell]),
        ("ItemDef.use_anim", &[Animation]),
        ("ItemSpell.spell", &[Spell]),
        ("ItemSpell.list", &[Class]),
        ("ItemSpell.check", &[Skill]),
        ("ItemStack.item", &[Item]),
        ("Join.prop", &[Prop]),
        ("Lasting.prop", &[Prop]),
        ("LockSpec.key", &[Item]),
        ("LootEntry.item", &[Item]),
        ("MagicItem.attune_by", &[Race, Class]),
        ("MapSettings.battle_music", &[Sound]),
        ("Mishap.item", &[Item]),
        ("Mishap.spell", &[Spell]),
        ("MapSettings.music", &[Sound]),
        ("MaterialDef.step", &[Sound]),
        ("WalkOn.step", &[Sound]),
        ("ModelDef.parts", &[Model]),
        ("ModelPart.fits", &[Model]),
        ("PartFit.body", &[Model]),
        ("Landing.map", &[Map]),
        ("Needs.item", &[Item]),
        ("NineSlice.texture", &[Texture]),
        ("NodeKind.Call.function", &[VisualScript]),
        ("ParallaxLayer.texture", &[Texture]),
        ("PartyBuilding.ready_made", &[Character]),
        ("Place.map", &[Map]),
        ("WorldMapDef.music", &[Sound]),
        ("Passage.vehicle", &[Vehicle]),
        ("ProjectConfig.battle_music", &[Sound]),
        ("ProjectConfig.map_titles#key", &[Map]),
        ("ProjectConfig.player", &[Character]),
        ("ProjectConfig.skin", &[Skin]),
        ("ProjectConfig.start_map", &[Map]),
        ("PropDef.model", &[Model]),
        ("PropState.model", &[Model]),
        ("QualityStep.result", &[Item]),
        ("QuestDef.giver", &[Character]),
        ("QuestTarget.map", &[Map]),
        ("RaceDef.bodies_female", &[Model]),
        ("RaceDef.bodies_male", &[Model]),
        ("RaceDef.parent", &[Race]),
        ("RaceSkill.skill", &[Skill]),
        ("Ranged.ammo", &[Item]),
        ("RecipeDef.result", &[Item]),
        ("RecipeDef.skill", &[Skill]),
        ("RewardItem.item", &[Item]),
        ("RigFit.template", &[Model]),
        ("RouteEvent.common", &[CommonEvent]),
        ("ShopEntry.vehicle", &[Vehicle]),
        ("Supply.item", &[Item]),
        ("RouteStep.Sound.sound", &[Sound]),
        ("RulesSettings.camp_item", &[Item]),
        ("ScatterDef.props.0", &[Prop]),
        ("BuildingShape.style", &[BuildingStyle]),
        ("ScheduleStop.map", &[Map]),
        ("ShopEntry.item", &[Item]),
        ("ShopSpec.currency", &[Item]),
        ("SpellDef.classes", &[Class]),
        ("SpellPart.Summon.creature", &[Character]),
        ("SpellPlace.map", &[Map]),
        ("SpellVisual.impact", &[Texture, Animation]),
        ("SpellVisual.sound", &[Sound]),
        ("TextureRef.texture", &[Texture]),
        ("StatAttack.anim", &[Animation]),
        ("StatSpell.spell", &[Spell]),
        ("StatAction.spell", &[Spell]),
        ("MultiPart.spells", &[Spell]),
        ("StepGoal.Talk.character", &[Character]),
        ("StructureDef.decor_defs", &[Prop]),
        ("StructureDef.materials", &[Material]),
        ("WaterLook.bed", &[Material]),
        ("Terrain.battle_map", &[Map]),
        ("TitleBackground.Map.map", &[Map]),
        ("TitleBackground.Picture.texture", &[Texture]),
        ("TitleLogo.texture", &[Texture]),
        ("TitleScreen.music", &[Sound]),
        ("TriggerOn.UseItem.item", &[Item]),
        ("Weapon.hit_anim", &[Animation]),
        ("ZoneKind.Ambience.sound", &[Sound]),
        ("ZoneKind.Drop.target_map", &[Map]),
        ("ZoneKind.FishingSpot.rod", &[Item]),
        ("ZoneKind.Portal.target_map", &[Map]),
        ("ZoneKind.Spawner.character", &[Character]),
        ("ZoneKind.Transition.target_map", &[Map]),
        ("ZoneKind.WorldExit.world", &[WorldMap]),
    ]
};

/// Texts the engine's renames follow by what stands around them (a script call's argument),
/// which no picker can know from the field alone.
#[cfg(test)]
const BY_CONTEXT: &[&str] = &["Value.Text"];

/// Texts the engine writes itself whatever they held (the engine's version stamp, the format's number): every probe
/// would see them change.
#[cfg(test)]
const WRITTEN_BY_THE_ENGINE: &[&str] = &["ProjectConfig.engine_version", "ProjectConfig.format"];

/// Names a project makes up as it goes, which a text field takes one of: the form offers the
/// ones in use, and a new one is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Names {
    /// A script function.
    Function,
    Flag,
    Variable,
    Faction,
    /// A prop's state.
    State,
    /// Who an action is about: `self`, `player`, a named object of the map.
    Target,
    /// A crafting station.
    Station,
    Emotion,
    /// A character, prop or zone placed on a map, by its name there (a quest marker's target).
    Placed,
    /// A kind of tool (`ItemDef::tool`: "pickaxe", "fishing rod").
    Tool,
    /// A 3D model piece's style (`ModelPart::style`: "leather_armor", "ponytail").
    Style,
    /// A build the races' bodies come in (`RaceDef::builds`: "strong", "heavy").
    Build,
}

/// Fields of [`NAMES`] that only take one of the names the project has (a recipe's tools are
/// kinds of tool some item is, an item is shown as a style some piece has): the form offers
/// them as a choice instead of a text to type. The fields that make the names up stay typed
/// (an item's *Tool*, a piece's *Style*, a prop's *First state*).
const CHOSEN_NAMES: &[&str] = &["RecipeDef.tools", "Gather.tool", "ItemDef.wear", "ClassDef.build"];

/// Whether the text field at `site` takes only one of the names the project has (see
/// [`CHOSEN_NAMES`]).
pub fn name_is_chosen(site: &str) -> bool {
    CHOSEN_NAMES.contains(&site)
}

/// Whether the field at `site` names a state of the prop whose form it is in (a container's
/// state when opened, what gathering leaves, a lock's state when unlocked…), not a prop
/// elsewhere: the form offers that prop's states. Not the prop's *First state* (which names
/// one), nor actions' and conditions' states (their target may be any prop).
pub fn names_own_state(site: &str) -> bool {
    let key = site.rsplit('.').next().unwrap_or("");
    names(site, key) == Some(Names::State) && site != "PropDef.default_state" && !site.starts_with("Action.") && !site.starts_with("Cond.") && !site.starts_with("EntityInstance.")
}

/// Fields that name a model piece either by its style or by its id (`Appearance.parts`): their
/// picker offers the project's piece styles beside the pieces, and a style isn't missing.
pub const STYLES_TOO: &[&str] = &["Appearance.parts"];

/// The unit of a number field, shown in its control ("12 px", "30 ft"), and the range a creator
/// may give it: `(site, unit, min, max)` (`*.key` = that key anywhere; an empty unit = a range
/// alone; NaN = no bound). A test keeps every exact site a number field.
#[rustfmt::skip]
const UNITS: &[(&str, &str, f64, f64)] = &[
    // Distances of the SRD's rules, in feet.
    ("*.speed_ft", "ft", 0.0, f64::NAN), ("*.walk_ft", "ft", 0.0, f64::NAN), ("*.darkvision_ft", "ft", 0.0, f64::NAN),
    ("*.reach_ft", "ft", 0.0, f64::NAN), ("StatAction.pull_ft", "ft", 0.0, f64::NAN), ("StatAction.whirl_ft", "ft", 0.0, f64::NAN), ("SpellPart.Push.per_mod", "ft", 0.0, f64::NAN), ("StatAction.push_ft", "ft", 0.0, f64::NAN), ("StatAction.fling_ft", "ft", 0.0, f64::NAN), ("SpellPart.AreaGrows.per_slot", "ft", 0.0, f64::NAN), ("Lasting.steered", "ft", 0.0, f64::NAN), ("*.range_ft", "ft", 0.0, f64::NAN), ("*.long_ft", "ft", 0.0, f64::NAN),
    ("*.feet", "ft", 0.0, f64::NAN), ("MagicItem.use_feet", "ft", 0.0, f64::NAN), ("Area.width", "ft", 0.0, 100.0), ("Buff.SomaticFails.percent", "%", 0.0, 100.0), ("*.height_ft", "ft", 0.0, f64::NAN), ("Lasting.rolls", "ft", 0.0, f64::NAN), ("*.fall_ft", "ft", 0.0, f64::NAN), ("*.moved_ft", "ft", 0.0, f64::NAN),
    ("Weapon.thrown_ft", "ft", 0.0, f64::NAN),
    ("Speeds.fly", "ft", 0.0, f64::NAN), ("Speeds.swim", "ft", 0.0, f64::NAN), ("Speeds.climb", "ft", 0.0, f64::NAN), ("Speeds.burrow", "ft", 0.0, f64::NAN),
    // Money and weight.
    ("*.cost_cp", "cp", 0.0, f64::NAN), ("*.coin_cp", "cp", 0.0, f64::NAN), ("*.cp", "cp", 0.0, f64::NAN),
    ("ItemDef.weight", "lb", 0.0, f64::NAN), ("CharacterDef.weight", "lb", 0.0, f64::NAN),
    // Time.
    ("*.seconds", "s", 0.0, f64::NAN), ("PatrolRoute.pause", "s", 0.0, f64::NAN),
    ("SoundDef.loop_from", "s", 0.0, f64::NAN), ("SoundDef.loop_to", "s", 0.0, f64::NAN),
    ("Emitter.duration", "s", 0.0, f64::NAN), ("Emitter.lifetime", "s", 0.0, f64::NAN), ("Cel.at", "s", 0.0, f64::NAN), ("Cue.at", "s", 0.0, f64::NAN),
    ("*.hours", "h", 0.0, f64::NAN), ("SpellPart.Revive.within_hours", "h", 0.0, f64::NAN),
    ("*.hour", "h", 0.0, 24.0), ("ProjectConfig.start_hour", "h", 0.0, 24.0), ("UseSpot.sleep_until", "h", 0.0, 24.0),
    ("Cond.TimeBetween.from", "h", 0.0, 24.0), ("Cond.TimeBetween.to", "h", 0.0, 24.0),
    ("ProjectConfig.day_minutes", "min", 0.0, f64::NAN), ("PoisonDef.minutes", "min", 0.0, f64::NAN), ("Respawn.After.minutes", "min", 0.0, f64::NAN), ("DiseaseDef.immunity_days", "days", 0.0, f64::NAN),
    ("ProjectConfig.corpse_minutes", "min", 0.0, 1440.0), ("ProjectConfig.ground_loot_hours", "h", 0.0, f64::NAN),
    ("ProjectConfig.kill_standing", "", 0.0, 200.0), ("ProjectConfig.kill_standing_seen", "", 0.0, 200.0),
    ("*.rounds", "rounds", 0.0, f64::NAN), ("SpellDef.duration_rounds", "rounds", 0.0, f64::NAN),
    ("*.fps", "per s", 0.0, f64::NAN),
    // Tiles.
    ("LightSpec.radius", "tiles", 0.0, f64::NAN), ("Cel.light", "tiles", 0.0, f64::NAN), ("FxSprite.light", "tiles", 0.0, f64::NAN),
    ("Ranged.range", "tiles", 0.0, f64::NAN), ("Ranged.long_range", "tiles", 0.0, f64::NAN),
    ("Behavior.Chase.alert", "tiles", 0.0, f64::NAN), ("Behavior.Chase.leash", "tiles", 0.0, f64::NAN), ("Behavior.Chase.keep_distance", "tiles", 0.0, f64::NAN),
    ("StructureDef.w", "tiles", 1.0, f64::NAN), ("StructureDef.h", "tiles", 1.0, f64::NAN), ("EdgeLink.depth", "tiles", 0.0, f64::NAN), ("EdgeLink.offset", "tiles", f64::NAN, f64::NAN),
    ("Zone.x", "tiles", 0.0, f64::NAN), ("Zone.y", "tiles", 0.0, f64::NAN), ("Zone.w", "tiles", 1.0, f64::NAN), ("Zone.h", "tiles", 1.0, f64::NAN),
    ("ScheduleStop.x", "tile", 0.0, f64::NAN), ("ScheduleStop.y", "tile", 0.0, f64::NAN), ("CameraAim.Tile.x", "tile", 0.0, f64::NAN), ("CameraAim.Tile.y", "tile", 0.0, f64::NAN),
    // World (and image) pixels.
    ("*.frame_w", "px", 1.0, f64::NAN), ("*.frame_h", "px", 1.0, f64::NAN), ("PropDef.hitbox", "px", 0.0, f64::NAN), ("CharacterDef.hitbox", "px", 0.0, f64::NAN),
    ("PropDef.block", "px", 0.0, f64::NAN), ("PropDef.window", "", 0.0, 4.0), ("PropDef.wind", "px", 0.0, 16.0), ("PropDef.picture_offset", "px", f64::NAN, f64::NAN), ("PropDef.snap", "px", 0.0, 32.0),
    ("WalkOn.height", "px", 0.0, 64.0), ("WalkOn.dip", "px", 0.0, 64.0),
    ("BuildingShape.height", "px", 0.0, f64::NAN), ("BuildingShape.overhang", "px", 0.0, f64::NAN), ("BuildingShape.base_height", "px", 0.0, f64::NAN), ("BuildingShape.room_wall", "px", 0.0, f64::NAN),
    ("BuildingShape.uneven", "", 0.0, 2.0),
    ("BuildingStyleDef.uneven", "", 0.0, 2.0), ("BuildingStyleDef.lean", "x", 0.0, 3.0), ("BuildingStyleDef.batter", "", 0.0, 0.5), ("BuildingStyleDef.bend", "", 0.0, 1.5),
    ("BuildingStyleDef.storey_from", "px", 0.0, f64::NAN), ("BuildingStyleDef.storey_out", "px", 0.0, 16.0), ("BuildingStyleDef.foot_stones", "", 0.0, 1.0), ("BuildingStyleDef.buttresses", "", 0.0, 1.0),
    ("BuildingStyleDef.stains", "", 0.0, 1.0), ("BuildingStyleDef.ivy", "", 0.0, 1.0), ("BuildingStyleDef.dormers", "px", 0.0, f64::NAN), ("BuildingStyleDef.turrets", "", 0.0, 1.0),
    ("BuildingStyleDef.bay_windows", "", 0.0, 1.0), ("BuildingStyleDef.porches", "", 0.0, 1.0), ("BuildingStyleDef.chimneys", "x", 0.0, 6.0),
    ("Opening.at", "px", 0.0, f64::NAN), ("Opening.size", "px", 0.0, f64::NAN), ("Opening.sill", "px", 0.0, f64::NAN), ("Opening.depth", "px", 0.0, f64::NAN),
    ("Chimney.at", "px", f64::NAN, f64::NAN), ("Chimney.size", "px", 0.0, f64::NAN), ("Chimney.rise", "px", 0.0, f64::NAN), ("Join.at", "px", f64::NAN, f64::NAN),
    ("ModelDef.height", "px", 0.0, f64::NAN), ("ModelDef.held_scale", "x", 0.2, 3.0),
    ("Sway.stiffness", "", 0.0, 1.0), ("Sway.damping", "", 0.0, 1.0), ("Sway.gravity", "x", 0.0, 4.0), ("Sway.radius", "x height", 0.0, 0.2), ("Sway.across", "", 0.0, 1.0),
    ("SwayCollider.radius", "x height", 0.0, 0.3),
    ("PartFit.offset", "x height", -5.0, 5.0), ("PartFit.turn", "deg", -180.0, 180.0), ("PartFit.scale", "x", 0.1, 5.0),
    ("BoneScale.width", "x", 0.5, 2.0), ("BoneScale.depth", "x", 0.5, 2.0), ("ItemModel.size", "px", 0.0, f64::NAN), ("ScatterDef.spacing", "px", 0.0, f64::NAN),
    ("MaterialDef.edge_noise", "px", 0.0, 4.0), ("MaterialDef.texels", "per px", 0.25, 8.0), ("Rim.width", "px", 1.0, 8.0),
    ("MaterialDef.patch_size", "tiles", 0.5, 60.0), ("MaterialDef.second_share", "", 0.0, 1.0), ("MaterialDef.detail_size", "tiles", 1.0, 255.0),
    ("Shore.width", "tiles", 0.25, 15.0), ("Shore.strength", "", 0.0, 1.0), ("MaterialDef.depth", "px", 0.0, 4096.0), ("MaterialDef.fall_dc", "DC", 0.0, 99.0),
    ("EntityInstance.x", "px", f64::NAN, f64::NAN), ("EntityInstance.y", "px", f64::NAN, f64::NAN), ("Decor.x", "px", f64::NAN, f64::NAN), ("Decor.y", "px", f64::NAN, f64::NAN),
    ("LightSpec.offset", "px", f64::NAN, f64::NAN), ("PropState.hours", "h", 0.0, 24.0), ("ParallaxLayer.offset", "px", f64::NAN, f64::NAN), ("Emitter.size", "px", 0.0, f64::NAN), ("Emitter.size_end", "px", 0.0, f64::NAN),
    ("NineSlice.corner", "px", 0.0, f64::NAN),
    // Speeds in world pixels a second.
    ("CharacterDef.speed", "px/s", 0.0, f64::NAN), ("PatrolRoute.speed", "px/s", 0.0, f64::NAN), ("MaterialDef.scroll", "px/s", f64::NAN, f64::NAN),
    ("WaterLook.clearness", "px", 0.0, 320.0), ("WaterLook.flow", "px/s", 0.0, 200.0), ("WaterLook.foam", "", 0.0, 1.0), ("WaterLook.reflect", "", 0.0, 1.0),
    ("Wind.toward", "deg", 0.0, 360.0), ("Wind.strength", "", 0.0, 1.0),
    ("Action.ScrollText.speed", "px/s", 0.0, f64::NAN), ("ParallaxLayer.drift", "px/s", f64::NAN, f64::NAN),
    // Percentages and parts of one.
    ("LootEntry.chance", "%", 0.0, 100.0), ("ShopSpec.sell_rate", "%", 0.0, f64::NAN), ("Appearance.size", "%", 0.0, f64::NAN), ("TriggerOn.HpBelow.percent", "%", 0.0, 100.0),
    ("*.opacity", "", 0.0, 1.0), ("*.intensity", "", 0.0, 1.0), ("*.alpha", "", 0.0, 1.0), ("MapLighting.darkness", "", 0.0, 1.0), ("TitleScreen.dim", "", 0.0, 1.0),
    ("ClipMap.hit", "", 0.0, 1.0),
    // Angles.
    ("RigFit.turn", "deg", f64::NAN, f64::NAN), ("Opening.angle", "deg", 0.0, 360.0),
    // Difficulties, scores, levels.
    ("*.dc", "DC", 0.0, 99.0), ("*.pick_dc", "DC", 0.0, 99.0), ("*.detect_dc", "DC", 0.0, 99.0), ("*.disarm_dc", "DC", 0.0, 99.0),
    ("*.force_dc", "DC", 0.0, 99.0), ("*.escape_dc", "DC", 0.0, 99.0), ("Aftermath.rest_dc", "DC", 0.0, 99.0), ("MaxHpLoss.least", "HP", 0.0, 9999.0), ("PropDef.climb_dc", "DC", 0.0, 99.0),
    ("Buff.AbilityScore.score", "", 1.0, 30.0), ("Buff.CheckFloor.at_least", "", 1.0, 20.0), ("Buff.Carries.pounds", "lb", 0.0, f64::NAN), ("FeatureEffect.AbilityScore.score", "", 1.0, 30.0),
    ("SpellDef.level", "", 0.0, 9.0), ("StatSpell.level", "", 0.0, 9.0), ("StatAction.spell_level", "", 0.0, 9.0), ("SpellPart.Mode.from_slot", "", 0.0, 9.0), ("ItemSpell.slot", "", 0.0, 9.0), ("ItemSpell.upcast_to", "", 0.0, 9.0),
    ("Progression.max_level", "", 1.0, 20.0), ("CharacterDef.level", "", 0.0, 20.0), ("ZoneKind.Encounter.level", "", 0.0, 20.0), ("MapSettings.party_level", "", 0.0, 20.0), ("Action.SetClass.level", "", 1.0, 20.0), ("ClassFeature.level", "", 1.0, 20.0), ("ClassDef.multiclass_skills", "", 0.0, 18.0), ("HeroClass.level", "", 0.0, 20.0),
    // The rest.
    ("ProjectConfig.shadow_softness", "", 0.0, 3.0), ("LoadingSign.after", "s", 0.0, 10.0), ("ProjectConfig.inventory_size", "slots", 1.0, f64::NAN), ("ProjectConfig.party_size", "characters", 1.0, 8.0),
    ("ItemDef.bag_slots", "slots", 0.0, f64::NAN), ("ContainerSpec.size", "slots", 0.0, f64::NAN),
    ("ScatterDef.density", "per tile", 0.0, f64::NAN),
    // World maps: points on the world's picture.
    ("WorldMapDef.width", "pt", 1.0, f64::NAN), ("WorldMapDef.height", "pt", 1.0, f64::NAN),
    ("Place.x", "pt", f64::NAN, f64::NAN), ("Place.y", "pt", f64::NAN, f64::NAN), ("Point.x", "pt", f64::NAN, f64::NAN), ("Point.y", "pt", f64::NAN, f64::NAN),
    ("Route.time", "", 0.0, f64::NAN),
    ("Encounters.chance", "%", 0.0, 100.0), ("Encounters.every", "h", 0.1, f64::NAN),
    ("When.Chance.chance", "%", 0.0, 100.0), ("When.Chance.every", "h", 0.1, f64::NAN), ("When.Share.share", "", 0.0, 1.0),
    // Vehicles.
    ("VehicleDef.speed", "x", 0.05, f64::NAN), ("VehicleDef.seats", "", 0.0, f64::NAN), ("VehicleDef.load", "lb", 0.0, f64::NAN), ("VehicleDef.price", "cp", 0.0, f64::NAN),
    ("Upkeep.money", "cp", 0.0, f64::NAN), ("Supply.count", "", 0.0, f64::NAN), ("Passage.fare", "cp/h", 0.0, f64::NAN),
    // Feats.
    ("Prerequisite.level", "", 0.0, 20.0), ("Prerequisite.score", "", 0.0, 30.0), ("AbilityIncrease.points", "", 0.0, 6.0), ("AbilityIncrease.max", "", 0.0, 30.0),
    ("FeatDef.proficiencies", "", 0.0, 10.0), ("FeatSpells.cantrips", "", 0.0, 4.0), ("FeatSpells.spells", "", 0.0, 4.0),
    ("BackgroundDef.gold", "gp", 0.0, 1000.0), ("BackgroundDef.language_choices", "", 0.0, 5.0), ("RaceTrait.level", "", 0.0, 20.0), ("CharacterCreation.language_choices", "", 0.0, 5.0),
    ("FeatureEffect.SlotChance.max_level", "", 1.0, 9.0), ("FeatureEffect.SlotChance.die", "", 2.0, 20.0),
];

/// The unit of the number field at `site`, and its range (`None` where it has no bound).
pub fn unit(site: &str, key: &str) -> Option<(&'static str, Option<f64>, Option<f64>)> {
    let found = UNITS.iter().find(|(s, ..)| *s == site).or_else(|| UNITS.iter().find(|(s, ..)| s.strip_prefix("*.") == Some(key)))?;
    let bound = |b: f64| (!b.is_nan()).then_some(b);
    Some((found.1, bound(found.2), bound(found.3)))
}

/// The kind of name the text field at `site` holds (see [`Names`]); `None`: free text, or a
/// definition's id ([`reference`], which goes first).
/// The fields that name a file of the project: the folder such a file is kept in, what the
/// files are called, and their extensions. A form puts *Browse…* beside them (the file picked
/// is copied into the project).
pub const FILES: &[(&str, &str, &str, &[&str])] = &[
    ("TextureDef.image", "textures", "Pictures", &["png"]),
    ("SoundDef.file", "sounds", "Sounds", &["ogg", "wav"]),
    ("MaterialDef.texture", "materials", "Pictures", &["png"]),
    ("MaterialDef.second_texture", "materials", "Pictures", &["png"]),
    ("MaterialDef.detail", "materials", "Pictures", &["png"]),
    ("MaterialDef.wall_texture", "materials", "Pictures", &["png"]),
    ("FontDef.file", "fonts", "Fonts", &["ttf", "otf"]),
    ("FontDef.license", "fonts", "Texts", &["txt", "md"]),
    ("ModelDef.file", "models", "3D models", &["glb"]),
    ("ModelDef.texture", "models/textures", "Pictures", &["png", "jpg", "jpeg"]),
    ("ColorFeature.mask", "models", "Pictures", &["png"]),
    ("ItemModel.file", "models", "3D models", &["glb"]),
    ("WorldMapDef.picture", "textures", "Pictures", &["png"]),
    ("ItemDef.icon", "icons/items", "Pictures", &["png"]),
    ("Ranged.projectile", "icons/shots", "Pictures", &["png"]),
    ("SpellDef.icon", "icons/spells", "Pictures", &["png"]),
    ("AchievementDef.icon", "icons/achievements", "Pictures", &["png"]),
    ("CharacterDef.portrait", "icons/portraits", "Pictures", &["png"]),
    ("VehicleDef.picture", "icons/vehicles", "Pictures", &["png"]),
    ("FeatDef.icon", "icons/feats", "Pictures", &["png"]),
    ("GodDef.icon", "icons/gods", "Pictures", &["png"]),
    ("PropDef.picture", "icons/props", "Pictures", &["png"]),
    ("ProjectConfig.player_portrait", "icons/portraits", "Pictures", &["png"]),
    ("EntityInstance.portrait", "icons/portraits", "Pictures", &["png"]),
];

/// What a field that names a file takes: its folder in the project, the files' name, their
/// extensions.
pub fn file_field(site: &str) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    FILES.iter().find(|(s, ..)| *s == site).map(|(_, folder, name, exts)| (*folder, *name, *exts))
}

pub fn names(site: &str, key: &str) -> Option<Names> {
    if !reference(site).is_empty() {
        return None;
    }
    NAMES.iter().find(|(s, _)| *s == site).or_else(|| NAMES.iter().find(|(s, _)| s.strip_prefix("*.") == Some(key))).map(|(_, n)| *n)
}

/// (`*.key` = that key anywhere.)
const NAMES: &[(&str, Names)] = &[
    ("*.function", Names::Function),
    ("*.flag", Names::Flag),
    ("Action.SetFlag.name", Names::Flag),
    ("Cond.Flag.name", Names::Flag),
    ("*.var", Names::Variable),
    ("Action.SetVar.name", Names::Variable),
    ("Cond.Var.name", Names::Variable),
    ("Cond.TextVar.name", Names::Variable),
    ("*.faction", Names::Faction),
    ("Relation.a", Names::Faction),
    ("Relation.b", Names::Faction),
    ("*.state", Names::State),
    ("PropDef.default_state", Names::State),
    ("ContainerSpec.open_state", Names::State),
    ("Gather.then_state", Names::State),
    ("RecipeDef.station_state", Names::State),
    ("*.target", Names::Target),
    ("Action.ChangeShape.who", Names::Target),
    ("*.station", Names::Station),
    ("Action.Emote.emotion", Names::Emotion),
    ("QuestTarget.name", Names::Placed),
    ("ItemDef.tool", Names::Tool),
    ("RecipeDef.tools", Names::Tool),
    ("Gather.tool", Names::Tool),
    ("ModelPart.style", Names::Style),
    ("ItemDef.wear", Names::Style),
    ("ClassDef.build", Names::Build),
];

/// What a field holds, in a few words for a reader (an agent, the manual): "a number (px, 0 to
/// 4)", "an id of item", "one of Player, Ally, Choose", "a list of …".
pub fn holds(node: Node, site: &str, key: &str) -> String {
    let mut node = node;
    let mut optional = false;
    while let Shape::Optional(inner) = node.shape() {
        node = inner;
        optional = true;
    }
    let kinds = reference(site);
    let unit_words = |what: &str| match unit(site, key) {
        Some((u, min, max)) => {
            let range = match (min, max) {
                (Some(a), Some(b)) => format!(", {a} to {b}"),
                (Some(a), None) if a != 0.0 => format!(", at least {a}"),
                _ => String::new(),
            };
            if u.is_empty() {
                format!("{what}{range}")
            } else {
                format!("{what} in {u}{range}")
            }
        }
        None => what.to_string(),
    };
    let ids = |kinds: &[RefKind]| kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join(" or ");
    let mut s = match node.shape() {
        Shape::Text if !kinds.is_empty() => format!("the id of {}", a_word(&ids(kinds))),
        Shape::Text => match names(site, key) {
            Some(n) => format!("a {} name", variant_label(&format!("{n:?}")).to_lowercase()),
            None if file_field(site).is_some() => "a file of the project".into(),
            None => "a text".into(),
        },
        Shape::Color => "a colour (#rrggbb)".into(),
        Shape::Int { .. } => unit_words("a whole number"),
        Shape::Float => unit_words("a number"),
        Shape::Bool => "true or false".into(),
        Shape::Choice(variants) => {
            let names: Vec<String> = variants.iter().take(24).map(|v| if v.data.is_some() { format!("{} {{…}}", v.name) } else { v.name.to_string() }).collect();
            let more = if variants.len() > 24 { format!(" and {} more", variants.len() - 24) } else { String::new() };
            format!("one of {}{more}", names.join(", "))
        }
        Shape::List(inner) => {
            let t = inner.type_name();
            if t.is_empty() {
                // ("a text" -> "texts", "the id of a model" -> "ids of models")
                let one = holds(inner, site, key);
                let many = match (one.strip_prefix("the id of a ").or_else(|| one.strip_prefix("the id of an ")), one.strip_prefix("a ")) {
                    (Some(kinds), _) => format!("ids of {}", kinds.split(" or ").map(crate::words::plural).collect::<Vec<_>>().join(" or ")),
                    (None, Some(rest)) => match rest.split_once(' ') {
                        Some((first, more)) if first == "whole" || first == "colour" => format!("{first} {}", plural_words(more)),
                        _ => plural_words(rest),
                    },
                    _ => one,
                };
                format!("a list of {many}")
            } else {
                format!("a list of {t}")
            }
        }
        Shape::Fixed(nodes) => unit_words(&format!("{} numbers", nodes.len())),
        Shape::Map(inner) => format!("named entries of {}", holds(inner, site, key)),
        Shape::Struct(_) => {
            let t = node.type_name();
            if t.is_empty() {
                "a group of fields".into()
            } else {
                a_word(t)
            }
        }
        Shape::Optional(_) | Shape::Any => "any value".into(),
    };
    if optional {
        s += " or null";
    }
    s
}

/// "a sheet", "an item".
pub fn a_word(word: &str) -> String {
    if word.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']) {
        format!("an {word}")
    } else {
        format!("a {word}")
    }
}

/// "text" -> "texts", "number in px" -> "numbers in px", "flag name" -> "flag names".
fn plural_words(phrase: &str) -> String {
    let (head, tail) = match phrase.find(" in ").or_else(|| phrase.find(" (")).or_else(|| phrase.find(", ")) {
        Some(k) => phrase.split_at(k),
        None => (phrase, ""),
    };
    format!("{head}s{tail}")
}

/// The fields of `node` described for an agent, a line each, `depth` levels deep (the fields of
/// a group indented under it): `key` (its label): what it holds; its help; its default.
pub fn describe(node: Node, depth: usize) -> String {
    let mut out = String::new();
    describe_into(node, depth, 0, &mut out, &mut Vec::new());
    out
}

fn describe_into(node: Node, depth: usize, indent: usize, out: &mut String, seen: &mut Vec<String>) {
    let mut node = node;
    while let Shape::Optional(inner) | Shape::List(inner) | Shape::Map(inner) = node.shape() {
        node = inner;
    }
    let Shape::Struct(fields) = node.shape() else { return };
    for f in fields {
        let (site, label) = (f.site(), f.label());
        let mut line = format!("{}- {}", "  ".repeat(indent), f.key);
        if label.to_lowercase() != plain_label(f.key).to_lowercase() {
            line += &format!(" ({label})");
        }
        line += &format!(": {}", holds(f.node, &site, f.key));
        let help = f.node.help();
        if !help.is_empty() {
            line += &format!(". {}", help.trim_end_matches('.'));
        }
        if let Some(d) = f.node.default().filter(|d| !d.is_null() && **d != Value::Array(Vec::new()) && **d != Value::Object(Default::default()) && **d != Value::String(String::new())) {
            line += &format!(" (default {d})");
        }
        out.push_str(&line);
        out.push('\n');
        // The fields of a group, once per type.
        let mut inner = f.node;
        while let Shape::Optional(i) | Shape::List(i) | Shape::Map(i) = inner.shape() {
            inner = i;
        }
        let ty = inner.type_name();
        if indent + 1 < depth && matches!(inner.shape(), Shape::Struct(_)) && !["Trigger", "TextureRef"].contains(&ty) && !seen.iter().any(|s| s == ty) {
            if !ty.is_empty() {
                seen.push(ty.to_string());
            }
            describe_into(inner, depth, indent + 1, out, seen);
        }
    }
}

/// The manual's reference chapter (`Documentation/manual/21-field-reference.md`), made from the
/// schema: every field of every kind of definition, of a placed thing, a zone, a map's settings
/// and the game's settings, as the forms show it. A test keeps the file the same as this.
pub fn reference_markdown() -> String {
    let cell = |s: &str| s.replace('|', "\\|").replace('\n', " ");
    let mut out = String::from(
        "# 21. Field reference\n\n\
         Every field of every kind of definition, of a placed thing, a zone, a map's settings and the game's settings, as the editor's forms show them: \
         its label, the section of the form it is in, what it holds (with its unit) and what it is for. The other chapters tell how the fields work together; \
         this one is the list to look a field up in.\n\n\
         This chapter is made from the editor's field schema, the same one the forms, *Find a setting* and the AI agents' `fields` tool read: \
         a test fails when the two differ (`RUSTPG_BLESS=1 cargo test -p rustpg-editor-core reference_chapter` writes it again).\n\n\
         *(advanced)* fields show with *Show all fields*.\n",
    );
    let table = |out: &mut String, node: Node, sections: &[(&str, &str)]| {
        let Shape::Struct(fields) = node.shape() else { return };
        out.push_str("\n| Field | Section | Holds | What it is for |\n|---|---|---|---|\n");
        let mut rows: Vec<(usize, String)> = Vec::new();
        for f in &fields {
            let found = sections.iter().enumerate().find_map(|(k, (title, list))| list.split_whitespace().find(|x| x.trim_start_matches('~') == f.key).map(|x| (k, *title, x.starts_with('~'))));
            let (order, section, advanced) = found.unwrap_or((usize::MAX, "", false));
            if found.is_some() && section.is_empty() {
                // (What the Inspector shows itself, above its form.)
                continue;
            }
            let section = if advanced { format!("{section} *(advanced)*") } else { section.to_string() };
            let mut what = f.node.help();
            if let Some(d) = f.node.default().filter(|d| !d.is_null() && **d != Value::Array(Vec::new()) && **d != Value::Object(Default::default()) && **d != Value::String(String::new())) {
                what = format!("{} Default: {d}.", what.trim_end()).trim().to_string();
            }
            rows.push((order, format!("| **{}** `{}` | {} | {} | {} |\n", cell(&f.label()), f.key, cell(&section), cell(&holds(f.node, &f.site(), f.key)), cell(&what))));
        }
        // (In the form's order: its sections, the fields in each as listed.)
        rows.sort_by_key(|(order, _)| *order);
        for (_, r) in rows {
            out.push_str(&r);
        }
    };
    out.push_str("\n## Definitions\n");
    let mut kinds: Vec<RefKind> = RefKind::ALL.iter().copied().filter(|k| of_kind(*k).is_some()).collect();
    kinds.sort_by_key(|k| k.label());
    for kind in kinds {
        let node = of_kind(kind).unwrap();
        out.push_str(&format!("\n### {}\n", crate::words::plural(kind.label())));
        table(&mut out, node, sections(node.ty));
    }
    out.push_str("\n## Placed things\n\nA character, prop or item placed on a map (the map's Inspector); what it has of its own instead of its definition's.\n");
    table(&mut out, entity(), entity_sections("Character"));
    out.push_str("\n## Zones\n");
    table(&mut out, zone(), ZONE_SECTIONS);
    out.push_str("\n## A map's settings\n");
    table(&mut out, map_settings(), MAP_SECTIONS);
    out.push_str("\n## The game's settings\n\nThe pages of the *Game* group of the Project browser, each a section here.\n");
    let pages: Vec<(&str, &str)> = PAGES.iter().map(|(t, _, f)| (*t, *f)).collect();
    table(&mut out, project(), &pages);
    out
}

/// Calls `f(site, pointer, text)` for every text in `value`, walking it with its schema: the
/// site is the nearest field's ([`Field::site`]; `#key` after it for a map's key), the pointer
/// the JSON pointer of the text.
pub fn texts(node: Node, value: &Value, f: &mut dyn FnMut(&str, &str, &str)) {
    walk(node, value, &mut String::new(), &mut String::new(), f);
}

fn walk(node: Node, value: &Value, site: &mut String, pointer: &mut String, f: &mut dyn FnMut(&str, &str, &str)) {
    let at = |pointer: &mut String, key: &str, inner: &mut dyn FnMut(&mut String)| {
        let len = pointer.len();
        pointer.push('/');
        pointer.push_str(&key.replace('~', "~0").replace('/', "~1"));
        inner(pointer);
        pointer.truncate(len);
    };
    match (node.shape(), value) {
        (Shape::Optional(inner), v) if !v.is_null() => walk(inner, v, site, pointer, f),
        // (An enum's variant without data is its name, not a text.)
        (Shape::Text | Shape::Any, Value::String(s)) => f(site, pointer, s),
        (Shape::Choice(variants), Value::Object(m)) => {
            if let Some((v, (name, data))) = variant_of(&variants, value).and_then(|k| Some((&variants[k], m.iter().next()?))) {
                if let Some(n) = v.data {
                    // A variant that holds one value (not fields): the value's site is the variant.
                    let old = std::mem::replace(site, format!("{}.{}", n.ty, name));
                    at(pointer, name, &mut |p| walk(n, data, site, p, f));
                    *site = old;
                }
            }
        }
        (Shape::Struct(fields), Value::Object(m)) => {
            for field in &fields {
                if let Some(v) = m.get(field.key) {
                    let old = std::mem::replace(site, field.site());
                    at(pointer, field.key, &mut |p| walk(field.node, v, site, p, f));
                    *site = old;
                }
            }
        }
        (Shape::Map(inner), Value::Object(m)) => {
            for (key, v) in m {
                at(pointer, key, &mut |p| {
                    f(&format!("{site}#key"), &format!("{p}#key"), key);
                    walk(inner, v, site, p, f);
                });
            }
        }
        (Shape::List(inner), Value::Array(list)) => {
            for (k, v) in list.iter().enumerate() {
                at(pointer, &k.to_string(), &mut |p| walk(inner, v, site, p, f));
            }
        }
        (Shape::Fixed(nodes), Value::Array(list)) => {
            for (k, (n, v)) in nodes.iter().zip(list).enumerate() {
                let old = site.clone();
                site.push_str(&format!(".{k}"));
                at(pointer, &k.to_string(), &mut |p| walk(*n, v, site, p, f));
                *site = old;
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::defs::Database;
    use rustpg_engine::project::ProjectConfig;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn defaults_left_out_of_the_schemas_are_put_back() {
        use rustpg_engine::defs::{BuildingShape, PropDef, TextureDef, TextureRef};
        // What serde reads for a field left out of a file is what a form shows for it.
        let prop = of_kind(RefKind::Prop).unwrap();
        assert_eq!(prop.at("/building/walls").unwrap().blank(), Value::Bool(BuildingShape::default().walls));
        assert_eq!(prop.at("/shadow").unwrap().blank(), Value::Bool(PropDef::default().shadow));
        let texture: TextureRef = ron::from_str("(texture: \"a\", frame: 0)").unwrap();
        assert_eq!(prop.at("/texture/w").unwrap().blank(), serde_json::json!(texture.w));
        assert_eq!(of_kind(RefKind::Texture).unwrap().at("/scale").unwrap().blank(), serde_json::json!(TextureDef::default().scale));
        let mut left_out = serde_json::to_value(ProjectConfig::new("probe")).unwrap();
        left_out.as_object_mut().unwrap().remove("eight_facings");
        // (A title screen as it comes: not written at all, its panel read as the default.)
        left_out.as_object_mut().unwrap().remove("title");
        let config: ProjectConfig = serde_json::from_value(left_out).unwrap();
        assert_eq!(project().at("/eight_facings").unwrap().blank(), Value::Bool(config.eight_facings));
        assert_eq!(project().at("/title/panel").unwrap().blank(), Value::Bool(config.title.panel));
        // Every line of the table is a field of some schema.
        let all: Vec<&Value> = store().kinds.values().chain([&store().project, &store().entity, &store().zone, &store().trigger, &store().map_settings]).collect();
        for (ty, key, _) in LEFT_OUT_DEFAULTS {
            let found = all.iter().any(|v| {
                let here = if v.get("title").and_then(Value::as_str) == Some(*ty) { Some(*v) } else { v.get("$defs").and_then(|d| d.get(*ty)) };
                here.and_then(|t| t.get("properties")).and_then(|p| p.get(*key)).is_some_and(|f| f.get("default").is_some())
            });
            assert!(found, "{ty}.{key} is in no schema");
        }
    }

    /// The fields a value of `T` (`root`) leaves out whose form default ([`Field::blank`]) reads
    /// back as something else than what serde reads for them: written into the value, the
    /// value must stay what it was. A struct the value leaves out is looked into when an empty
    /// one is the same as leaving it out.
    fn shown_defaults_that_differ<T: serde::Serialize + serde::de::DeserializeOwned>(node: Node, root: &Value, done: &mut BTreeSet<String>, wrong: &mut BTreeSet<String>) {
        let norm = |v: &Value| serde_json::from_value::<T>(v.clone()).ok().and_then(|t| serde_json::to_value(t).ok());
        let Some(base) = norm(root) else { return };
        fn walk(node: Node, root: &Value, pointer: &str, base: &Value, norm: &dyn Fn(&Value) -> Option<Value>, done: &mut BTreeSet<String>, wrong: &mut BTreeSet<String>) {
            let mut node = node;
            while let Shape::Optional(inner) = node.shape() {
                node = inner;
            }
            let Some(here) = root.pointer(pointer) else { return };
            match (node.shape(), here) {
                (Shape::Struct(fields), Value::Object(map)) => {
                    for field in fields {
                        let at = format!("{pointer}/{}", field.key.replace('~', "~0").replace('/', "~1"));
                        if map.contains_key(field.key) {
                            walk(field.node, root, &at, base, norm, done, wrong);
                            continue;
                        }
                        let with = |v: Value| {
                            let mut probe = root.clone();
                            probe.pointer_mut(pointer).and_then(Value::as_object_mut).unwrap().insert(field.key.to_string(), v);
                            probe
                        };
                        if done.insert(field.site()) && norm(&with(field.blank())).as_ref() != Some(base) {
                            wrong.insert(format!("{} (shown {}{})", field.site(), field.blank(), if norm(&with(field.blank())).is_none() { ", which doesn't read" } else { "" }));
                        }
                        // (A struct left out: its fields, as an empty one leaves them.)
                        let mut inner = field.node;
                        while let Shape::Optional(i) = inner.shape() {
                            inner = i;
                        }
                        if matches!(inner.shape(), Shape::Struct(_)) && !matches!(field.node.shape(), Shape::Optional(_)) {
                            let probe = with(Value::Object(Default::default()));
                            if norm(&probe).as_ref() == Some(base) {
                                walk(field.node, &probe, &at, base, norm, done, wrong);
                            }
                        }
                    }
                }
                (Shape::List(inner), Value::Array(list)) => {
                    for k in 0..list.len().min(4) {
                        walk(inner, root, &format!("{pointer}/{k}"), base, norm, done, wrong);
                    }
                }
                (Shape::Map(inner), Value::Object(map)) => {
                    for key in map.keys().take(4) {
                        walk(inner, root, &format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1")), base, norm, done, wrong);
                    }
                }
                (Shape::Choice(variants), Value::Object(map)) if map.len() == 1 => {
                    let (name, _) = map.iter().next().unwrap();
                    if let Some(data) = variants.iter().find(|v| v.name == name).and_then(|v| v.data) {
                        walk(data, root, &format!("{pointer}/{name}"), base, norm, done, wrong);
                    }
                }
                _ => {}
            }
        }
        walk(node, root, "", &base, &norm, done, wrong);
    }

    #[test]
    fn a_field_left_out_shows_what_the_game_reads() {
        // A form shows a field the file leaves out with the value serde reads for it (the title
        // screen's *Align* is Center, not the first of its choices): every field of the
        // example's definitions, settings and maps, where the example leaves it out.
        use rustpg_engine::defs::Def;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let example = rustpg_engine::project::Project::load(&root).unwrap();
        let (mut done, mut wrong) = (BTreeSet::new(), BTreeSet::new());
        for kind in RefKind::ALL {
            let Some(node) = of_kind(kind) else { continue };
            rustpg_engine::with_def_kind!(kind, |T| {
                for d in T::list(&example.db) {
                    shown_defaults_that_differ::<T>(node, &serde_json::to_value(d).unwrap(), &mut done, &mut wrong);
                }
            }, else => ());
        }
        for config in [example.config.clone(), ProjectConfig::new("probe")] {
            shown_defaults_that_differ::<ProjectConfig>(project(), &serde_json::to_value(&config).unwrap(), &mut done, &mut wrong);
        }
        for entry in std::fs::read_dir(root.join("maps")).unwrap().flatten() {
            let name = entry.path().file_stem().unwrap().to_string_lossy().to_string();
            let Ok(map) = example.load_map(&name) else { continue };
            let settings = rustpg_engine::map::MapSettings::of(&map);
            shown_defaults_that_differ::<rustpg_engine::map::MapSettings>(map_settings(), &serde_json::to_value(&settings).unwrap(), &mut done, &mut wrong);
            for e in &map.entities {
                shown_defaults_that_differ::<rustpg_engine::entity::EntityInstance>(entity(), &serde_json::to_value(e).unwrap(), &mut done, &mut wrong);
            }
            for z in &map.zones {
                shown_defaults_that_differ::<rustpg_engine::map::Zone>(zone(), &serde_json::to_value(z).unwrap(), &mut done, &mut wrong);
            }
        }
        assert!(done.len() > 300, "only {} fields looked at", done.len());
        assert!(wrong.is_empty(), "fields a form shows with another default than the game reads (add them to LEFT_OUT_DEFAULTS):\n{}", wrong.into_iter().collect::<Vec<_>>().join("\n"));
    }

    #[test]
    fn a_quest_is_shown_in_the_words_of_the_manual() {
        let quest = of_kind(RefKind::Quest).unwrap();
        let Shape::Choice(goals) = quest.at("/steps/0/done").unwrap().shape() else { panic!("a step's goal is a choice") };
        let labels: Vec<String> = goals.iter().map(Variant::label).collect();
        assert_eq!(labels, ["Triggers or scripts move it on", "These conditions hold", "The player talks to…", "The player reaches the marker target"]);
        let Shape::Struct(step) = quest.at("/steps/0").unwrap().shape() else { panic!("a step is a struct") };
        let label = |key: &str| step.iter().find(|f| f.key == key).unwrap().label();
        assert_eq!((label("done").as_str(), label("first_to").as_str(), label("giver_line").as_str()), ("Done when", "Until then, leads to", "The giver says meanwhile"));
        let talk = quest.at("/steps/0/done/Talk").unwrap();
        let Shape::Struct(fields) = talk.shape() else { panic!("Talk holds fields") };
        assert_eq!(fields.iter().find(|f| f.key == "when").unwrap().label(), "Only when");
        // A condition opened in a sheet: no "Cond".
        let Shape::Struct(cond) = quest.at("/requires/0").unwrap().shape() else { panic!("a condition is a struct") };
        assert_eq!(cond.iter().find(|f| f.key == "cond").unwrap().label(), "Condition");
        // Other enums keep their names in words.
        let Shape::Choice(conds) = quest.at("/requires/0/cond").unwrap().shape() else { panic!("a condition's kind is a choice") };
        assert!(conds.iter().any(|v| v.label() == "Has item"));
    }

    #[test]
    fn a_new_entry_counts_one_and_what_zero_means_is_said() {
        // *+ Add* in a chest's items, a recipe's ingredients, a shop, a quest's rewards: one of it.
        let entry = |kind: RefKind, list: &str| {
            let node = of_kind(kind).unwrap().at(list).unwrap_or_else(|| panic!("{list}"));
            let Shape::List(inner) = node.shape() else { panic!("{list} is no list") };
            inner.blank()["count"].clone()
        };
        assert_eq!(entry(RefKind::Prop, "/container/items"), serde_json::json!(1), "a chest's item");
        assert_eq!(entry(RefKind::Recipe, "/ingredients"), serde_json::json!(1));
        assert_eq!(entry(RefKind::Character, "/shop/items"), serde_json::json!(1));
        assert_eq!(entry(RefKind::Quest, "/rewards/items"), serde_json::json!(1));
        // What 0 means, from the help text, beside a 0.
        let prop = of_kind(RefKind::Prop).unwrap();
        assert_eq!(prop.at("/container/size").unwrap().zero_means().as_deref(), Some("one slot"));
        assert_eq!(prop.at("/snap").unwrap().zero_means().as_deref(), Some("anywhere"));
        assert_eq!(prop.at("/hitbox").and_then(|n| n.zero_means()), None, "a help that doesn't say says nothing");
    }

    #[test]
    fn labels_and_help() {
        assert_eq!(plain_label("frame_w"), "Frame w");
        assert_eq!(variant_label("GiveItem"), "Give item");
        assert_eq!(label("ItemDef.max_stack", "max_stack"), "Stack size");
        assert_eq!(label("Whatever.frame_w", "frame_w"), "Frame width");
        assert_eq!(label("CharacterDef.speed", "speed"), "Walking speed outside fights", "a field's own label goes before the general one");
        // What a change at a place is called: its field's label, a list's entry its list's.
        let prop = of_kind(RefKind::Prop).unwrap();
        assert_eq!(prop.label_at("/building/ridge").as_deref(), Some("Ridge"));
        assert_eq!(prop.label_at("/building/openings/0").as_deref(), Some("Openings"));
        assert_eq!(prop.label_at("/building/nothing"), None);
        assert_eq!(project().label_at("/start_map").as_deref(), Some("It starts on"));
        assert_eq!(tidy("A seed: what grows\non a farm plot (`PropDef::plot`)."), "A seed: what grows on a farm plot (PropDef::plot).");
        assert_eq!(tidy("names that models map to clips ([`ItemAnims`])."), "names that models map to clips (ItemAnims).");
    }

    #[test]
    fn shapes_of_an_item() {
        let item = of_kind(RefKind::Item).unwrap();
        let Shape::Struct(fields) = item.shape() else { panic!("an item has fields") };
        assert_eq!(fields[0].key, "id", "fields come in the definition's order");
        let get = |k: &str| fields.iter().find(|f| f.key == k).unwrap();
        assert!(matches!(get("max_stack").node.shape(), Shape::Int { min: Some(0), .. }));
        assert_eq!(get("max_stack").node.default(), Some(&Value::from(99)));
        assert!(get("max_stack").node.help().contains("inventory slot"));
        assert!(matches!(get("icon").node.shape(), Shape::Text));
        assert_eq!(file_field("ItemDef.icon"), Some(("icons/items", "Pictures", &["png"][..])));
        assert_eq!(get("max_stack").node.type_name(), "");
        let Shape::Optional(weapon) = get("weapon").node.shape() else { panic!("a weapon or none") };
        assert_eq!(weapon.type_name(), "Weapon");
        assert!(matches!(weapon.shape(), Shape::Struct(_)));
        let Shape::Choice(targets) = get("use_on").node.shape() else { panic!("an enum") };
        assert_eq!(targets.iter().map(|v| v.name).collect::<Vec<_>>(), ["Player", "Ally", "Choose"]);
        assert!(!targets[1].help().is_empty());
        assert!(matches!(item.at("/weapon/ranged/ammo").map(|n| n.shape()), Some(Shape::Text)));
        assert!(item.at("/teaches").is_some() && item.at("/nonsense").is_none() && item.at("/weapon/nonsense").is_none());
        assert!(item.at("/on_use/0/actions/3/GiveItem/count").is_some());
        // A blank weapon is one the engine reads.
        let blank = weapon.blank();
        serde_json::from_value::<rustpg_engine::defs::Weapon>(blank.clone()).unwrap_or_else(|e| panic!("{e}: {blank}"));
    }

    #[test]
    fn every_setting_is_on_one_page() {
        let Shape::Struct(fields) = project().shape() else { panic!("the settings have fields") };
        let listed: Vec<&str> = PAGES.iter().flat_map(|(_, _, f)| f.split_whitespace()).map(|f| f.trim_start_matches('~')).collect();
        for f in &fields {
            assert_eq!(listed.iter().filter(|l| **l == f.key).count(), 1, "ProjectConfig.{} must be on exactly one page of PAGES", f.key);
        }
        for l in &listed {
            assert!(fields.iter().any(|f| f.key == *l), "PAGES names {l}, which isn't a setting");
        }
        assert_eq!(page_slug("Hero & party"), "hero-party");
        let mut slugs: Vec<String> = PAGES.iter().map(|(t, ..)| page_slug(t)).collect();
        slugs.dedup();
        assert_eq!(slugs.len(), PAGES.len());
    }

    #[test]
    fn made_up_names_are_known_where_they_are_typed() {
        assert_eq!(names("Action.RunScript.function", "function"), Some(Names::Function));
        assert_eq!(names("Action.Cutscene.function", "function"), None, "a cut-scene's id: a picker of definitions");
        assert_eq!(names("Cond.Flag.name", "name"), Some(Names::Flag));
        assert_eq!(names("ItemDef.name", "name"), None);
        assert_eq!(names("CharacterDef.faction", "faction"), Some(Names::Faction));
        // Every exact site of the table is a text field of some schema.
        let mut sites = std::collections::BTreeSet::new();
        for sample in made_up() {
            texts(sample.node(), sample.value(), &mut |site, _, _| {
                sites.insert(site.to_string());
            });
        }
        for (site, _) in NAMES.iter().filter(|(s, _)| !s.starts_with("*.")) {
            assert!(sites.contains(*site), "{site} isn't a text field (any more)");
        }
    }

    #[test]
    fn every_field_has_its_section() {
        let mut problems = Vec::new();
        for kind in RefKind::ALL {
            let Some(node) = of_kind(kind) else { continue };
            let Shape::Struct(fields) = node.shape() else { panic!("{kind:?} has fields") };
            let listed: Vec<&str> = sections(node.ty).iter().flat_map(|(_, f)| f.split_whitespace()).map(|f| f.trim_start_matches('~')).collect();
            for f in &fields {
                match listed.iter().filter(|l| **l == f.key).count() {
                    1 => {}
                    0 => problems.push(format!("{}.{} is in no section", node.ty, f.key)),
                    _ => problems.push(format!("{}.{} is in two sections", node.ty, f.key)),
                }
            }
            for l in &listed {
                if !fields.iter().any(|f| f.key == *l) {
                    problems.push(format!("{}: the sections name {l}, which isn't a field", node.ty));
                }
            }
        }
        // The Inspector's tables: every field of a placed thing and of a zone, once.
        let mut tables: Vec<(String, Node, Sections)> = ["Prop", "Prop that says something", "Character", "Item"].iter().map(|k| (format!("entity_sections({k})"), entity(), entity_sections(k))).collect();
        tables.push(("ZONE_SECTIONS".into(), zone(), ZONE_SECTIONS));
        let world = of_kind(RefKind::WorldMap).unwrap();
        tables.push(("PLACE_SECTIONS".into(), world.at("/places/0").unwrap(), PLACE_SECTIONS));
        tables.push(("ROUTE_SECTIONS".into(), world.at("/routes/0").unwrap(), ROUTE_SECTIONS));
        tables.push(("WORLD_MAP_OWN_SECTIONS".into(), world, WORLD_MAP_OWN_SECTIONS));
        for (name, node, table) in tables {
            let Shape::Struct(fields) = node.shape() else { panic!("{name} has fields") };
            let listed: Vec<&str> = table.iter().flat_map(|(_, f)| f.split_whitespace()).map(|f| f.trim_start_matches('~')).collect();
            for f in &fields {
                if listed.iter().filter(|l| **l == f.key).count() != 1 {
                    problems.push(format!("{name}: {} must be in one section (the one without a title: not shown)", f.key));
                }
            }
            for l in &listed {
                if !fields.iter().any(|f| f.key == *l) {
                    problems.push(format!("{name}: {l} isn't a field"));
                }
            }
        }
        assert!(problems.is_empty(), "crates/editor-core/src/schema.rs, SECTIONS:\n{}", problems.join("\n"));
    }

    /// Something the engine's renames reach: a definition, or a placed object, zone or
    /// trigger of a map, or the project's settings.
    #[derive(Clone)]
    enum Sample {
        Def(RefKind, Value),
        Entity(Value),
        Zone(Value),
        Trigger(Value),
        Settings(Value),
        Project(Value),
    }

    impl Sample {
        fn node(&self) -> Node<'static> {
            match self {
                Sample::Def(kind, _) => of_kind(*kind).unwrap(),
                Sample::Entity(_) => entity(),
                Sample::Zone(_) => zone(),
                Sample::Trigger(_) => trigger(),
                Sample::Settings(_) => map_settings(),
                Sample::Project(_) => project(),
            }
        }

        fn value(&self) -> &Value {
            match self {
                Sample::Def(_, v) | Sample::Entity(v) | Sample::Zone(v) | Sample::Trigger(v) | Sample::Settings(v) | Sample::Project(v) => v,
            }
        }

        /// The sample after each kind's id `old` was renamed, for the kinds that changed it.
        fn renamed(&self, old: &str) -> Vec<(RefKind, Value)> {
            use rustpg_engine::defs::Def;
            use rustpg_engine::map::Map;
            use rustpg_engine::refactor::{rename_in_db, rename_in_map};
            let new = "probe__";
            let mut out = Vec::new();
            let (mut db, mut config, mut map) = (Database::default(), ProjectConfig::new("probe"), Map::new("probe", 4, 4));
            let v = self.value();
            let bad = |e: serde_json::Error| -> String { format!("a made-up value the engine doesn't read: {e}\n{v}") };
            match self {
                Sample::Def(of, _) => rustpg_engine::with_def_kind!(*of, |T| T::list_mut(&mut db).push(serde_json::from_value::<T>(v.clone()).unwrap_or_else(|e| panic!("{}", bad(e)))), else => unreachable!()),
                Sample::Project(_) => config = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{}", bad(e))),
                Sample::Entity(_) => map.entities.push(serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{}", bad(e)))),
                Sample::Zone(_) => map.zones.push(serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{}", bad(e)))),
                Sample::Trigger(_) => map.triggers.push(serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{}", bad(e)))),
                Sample::Settings(_) => serde_json::from_value::<rustpg_engine::map::MapSettings>(v.clone()).unwrap_or_else(|e| panic!("{}", bad(e))).apply(&mut map),
            }
            for kind in RefKind::ALL {
                match self {
                    Sample::Def(of, _) => {
                        let mut db = db.clone();
                        if rename_in_db(&mut db, &mut config.clone(), kind, old, new) > 0 {
                            out.push((kind, rustpg_engine::with_def_kind!(*of, |T| serde_json::to_value(&T::list(&db)[0]).unwrap(), else => unreachable!())));
                        }
                    }
                    Sample::Project(_) => {
                        let mut config = config.clone();
                        if rename_in_db(&mut db.clone(), &mut config, kind, old, new) > 0 {
                            out.push((kind, serde_json::to_value(&config).unwrap()));
                        }
                    }
                    Sample::Entity(_) | Sample::Zone(_) | Sample::Trigger(_) | Sample::Settings(_) => {
                        let mut map = map.clone();
                        if rename_in_map(&mut map, kind, old, new) > 0 {
                            out.push((
                                kind,
                                match self {
                                    Sample::Entity(_) => serde_json::to_value(&map.entities[0]),
                                    Sample::Zone(_) => serde_json::to_value(&map.zones[0]),
                                    Sample::Settings(_) => serde_json::to_value(rustpg_engine::map::MapSettings::of(&map)),
                                    _ => serde_json::to_value(&map.triggers[0]),
                                }
                                .unwrap(),
                            ));
                        }
                    }
                }
            }
            out
        }
    }

    /// A value with everything in it: every field set, every list with an entry (a list of an
    /// enum: one per variant), every text "p". Enums that aren't in a list take variant `round`
    /// (modulo their number), so some round shows each. An enum inside itself stays empty.
    fn full(node: Node, round: usize, inside: &mut Vec<String>) -> Value {
        let ty = node.resolved().ty.to_string();
        match node.shape() {
            Shape::Text => Value::String("p".into()),
            Shape::Color => Value::String("#ffffff".into()),
            Shape::Int { min, max } => Value::from(1.clamp(min.unwrap_or(1).min(1), max.unwrap_or(1).max(1))),
            Shape::Float => Value::from(1.0),
            Shape::Bool => Value::Bool(true),
            // One of several forms (an untagged enum): the first.
            Shape::Any => {
                let n = node.resolved();
                n.at.get("anyOf").and_then(Value::as_array).and_then(|a| a.first()).map_or(Value::Null, |first| full(Node { at: first, ..n }, round, inside))
            }
            Shape::Optional(inner) => full(inner, round, inside),
            Shape::Fixed(nodes) => Value::Array(nodes.iter().map(|n| full(*n, round, inside)).collect()),
            Shape::Map(inner) => Value::Object([("p".to_string(), full(inner, round, inside))].into_iter().collect()),
            Shape::Struct(fields) => Value::Object(fields.iter().map(|f| (f.key.to_string(), full(f.node, round, inside))).collect()),
            Shape::Choice(variants) => {
                if inside.contains(&ty) {
                    return node.blank();
                }
                inside.push(ty);
                LONE.set(LONE.get().max(variants.len()));
                let v = &variants[round % variants.len()];
                let out = match v.data {
                    None => Value::String(v.name.to_string()),
                    Some(n) => Value::Object([(v.name.to_string(), full(n, round, inside))].into_iter().collect()),
                };
                inside.pop();
                out
            }
            Shape::List(inner) => {
                let of = inner.resolved().ty.to_string();
                match inner.shape() {
                    Shape::Choice(_) if inside.contains(&of) => Value::Array(Vec::new()),
                    Shape::Choice(variants) => {
                        inside.push(of);
                        let all = variants.iter().map(|v| match v.data {
                            None => Value::String(v.name.to_string()),
                            Some(n) => Value::Object([(v.name.to_string(), full(n, round, inside))].into_iter().collect()),
                        });
                        let all = Value::Array(all.collect());
                        inside.pop();
                        all
                    }
                    _ => Value::Array(vec![full(inner, round, inside)]),
                }
            }
        }
    }

    thread_local! {
        /// The most variants an enum had that [`full`] met standing alone (not in a list).
        static LONE: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
    }

    /// Made-up samples that have every field and every variant of everything ([`full`]): as
    /// many of each kind as its biggest lone enum has variants.
    fn made_up() -> Vec<Sample> {
        let mut out = Vec::new();
        let mut all = |node: Node<'static>, make: &dyn Fn(Value) -> Sample| {
            LONE.set(1);
            let mut round = 0;
            while round < LONE.get() {
                out.push(make(full(node, round, &mut Vec::new())));
                round += 1;
            }
        };
        for kind in RefKind::ALL {
            if let Some(node) = of_kind(kind) {
                all(node, &|v| Sample::Def(kind, v));
            }
        }
        all(project(), &Sample::Project);
        all(entity(), &Sample::Entity);
        all(zone(), &Sample::Zone);
        all(trigger(), &Sample::Trigger);
        all(map_settings(), &Sample::Settings);
        out
    }

    /// The texts of a sample that are ids the engine's renames follow: (site, kind). Found by
    /// renaming: a text that changes when `kind`'s id of that name is renamed names it.
    fn renamed_sites(sample: &Sample) -> BTreeSet<(String, RefKind)> {
        let node = sample.node();
        let mut before: Vec<(String, String, String)> = Vec::new();
        texts(node, sample.value(), &mut |site, pointer, text| before.push((site.to_string(), pointer.to_string(), text.to_string())));
        let ids: BTreeSet<&str> = before.iter().map(|(_, _, t)| t.as_str()).filter(|t| crate::rename::valid_name(t)).collect();
        let mut found = BTreeSet::new();
        for id in ids {
            for (kind, now) in sample.renamed(id) {
                for (site, pointer, text) in &before {
                    // (A text that is gone lies under a renamed key: the key is what changed.)
                    let still = match pointer.strip_suffix("#key") {
                        Some(entry) => now.pointer(entry).is_some(),
                        None => now.pointer(pointer).is_none_or(|t| t.as_str() == Some(id)),
                    };
                    if text == id && !still {
                        found.insert((site.clone(), kind));
                    }
                }
            }
        }
        found
    }

    #[test]
    fn placed_names_are_character_references() {
        // (A field taking a placed character's name also takes a definition's id: its picker is
        // the definitions' with the placed characters beside them.)
        for site in PLACED_NAMES {
            assert_eq!(reference(site), &[RefKind::Character], "{site}");
            assert!(takes_placed_name(site));
        }
        assert!(!takes_placed_name("ProjectConfig.player") && !takes_placed_name("Cond.Defeated.character"));
        assert_eq!(names("QuestTarget.name", "name"), Some(Names::Placed));
    }

    #[test]
    fn references_agree_with_renames() {
        let mut found: BTreeMap<String, BTreeSet<RefKind>> = BTreeMap::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for sample in made_up() {
            for (site, kind) in renamed_sites(&sample) {
                found.entry(site).or_default().insert(kind);
            }
            texts(sample.node(), sample.value(), &mut |site, _, text| {
                if !text.is_empty() {
                    seen.insert(site.to_string());
                }
            });
        }
        let mut problems = Vec::new();
        for site in seen.iter().filter(|s| !BY_CONTEXT.contains(&s.as_str()) && !WRITTEN_BY_THE_ENGINE.contains(&s.as_str())) {
            let table: BTreeSet<RefKind> = REFERENCES.iter().find(|(s, _)| s == site).map(|(_, k)| k.iter().copied().collect()).unwrap_or_default();
            let renames = found.get(site).cloned().unwrap_or_default();
            if renames != table {
                let kinds: Vec<String> = renames.iter().map(|k| format!("{k:?}")).collect();
                problems.push(format!("        (\"{site}\", &[{}]),{}", kinds.join(", "), if table.is_empty() { String::new() } else { format!(" // the table says {table:?}") }));
            }
            if !renames.is_empty() && NOT_FOLLOWED.iter().any(|(s, _)| s == site) {
                problems.push(format!("        {site} is followed by renames now: take it out of NOT_FOLLOWED"));
            }
        }
        for (site, _) in REFERENCES.iter().chain(NOT_FOLLOWED) {
            if !seen.contains(*site) {
                problems.push(format!("        {site} isn't a text field (any more)"));
            }
        }
        assert!(problems.is_empty(), "crates/editor-core/src/schema.rs, REFERENCES should have:\n{}", problems.join("\n"));
    }

    /// Every number field of every schema, by site.
    fn number_sites() -> BTreeSet<String> {
        let mut seen = std::collections::BTreeMap::new();
        fn walk(node: Node<'static>, depth: usize, seen: &mut std::collections::BTreeMap<String, String>) {
            if depth > 7 {
                return;
            }
            match node.shape() {
                Shape::Optional(i) | Shape::List(i) | Shape::Map(i) => walk(i, depth + 1, seen),
                Shape::Fixed(n) => n.into_iter().for_each(|x| walk(x, depth + 1, seen)),
                Shape::Choice(vs) => vs.into_iter().filter_map(|v| v.data).for_each(|d| walk(d, depth + 1, seen)),
                Shape::Struct(fields) => {
                    for f in fields {
                        let mut inner = f.node;
                        while let Shape::Optional(i) = inner.shape() {
                            inner = i;
                        }
                        let num = match inner.shape() {
                            Shape::Int { .. } | Shape::Float => true,
                            Shape::Fixed(n) => n.iter().all(|x| matches!(x.shape(), Shape::Int { .. } | Shape::Float)),
                            _ => false,
                        };
                        if num && !seen.contains_key(&f.site()) {
                            seen.insert(f.site(), f.node.help().chars().take(150).collect());
                        }
                        if let std::collections::btree_map::Entry::Vacant(e) = seen.entry(format!("#{}", f.site())) {
                            e.insert(String::new());
                            walk(f.node, depth + 1, seen);
                        }
                    }
                }
                _ => {}
            }
        }
        for k in RefKind::ALL {
            if let Some(n) = of_kind(k) {
                walk(n, 0, &mut seen);
            }
        }
        for n in [project(), entity(), zone(), map_settings(), trigger()] {
            walk(n, 0, &mut seen);
        }
        seen.into_keys().filter(|s| !s.starts_with('#')).collect()
    }

    #[test]
    fn reference_chapter_is_the_schema() {
        // The manual's field reference is made from the schema: the two can't differ.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Documentation/manual/21-field-reference.md");
        let made = reference_markdown();
        if std::env::var_os("RUSTPG_BLESS").is_some() {
            std::fs::write(&path, &made).unwrap();
        }
        let file = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(file == made, "Documentation/manual/21-field-reference.md differs from the field schema: write it again with RUSTPG_BLESS=1 cargo test -p rustpg-editor-core reference_chapter");
        for title in ["### Items", "### Props", "## Zones", "## The game's settings", "| **Weight** `weight` | Rules | a number in lb |", "| **Parts** `parts` | Pieces | a list of ids of models |"] {
            assert!(made.contains(title), "{title}");
        }
        // What agents get: every field of a kind with what it holds.
        let item = describe(of_kind(RefKind::Item).unwrap(), 2);
        assert!(item.contains("- max_stack (Stack size): a whole number. How many fit in one inventory slot (default 99)"), "{item}");
        assert!(item.contains("- teaches: the id of a spell"), "{item}");
        assert!(item.contains("  - damage_type"), "a weapon's fields under it: {item}");
    }

    #[test]
    fn units_are_on_number_fields() {
        let numbers = number_sites();
        assert!(numbers.len() > 300, "{}", numbers.len());
        for (site, unit, ..) in UNITS {
            match site.strip_prefix("*.") {
                Some(key) => assert!(numbers.iter().any(|s| s.rsplit('.').next() == Some(key)), "UNITS: no number field is called {key}"),
                None => assert!(numbers.contains(*site), "UNITS: {site} is no number field"),
            }
            assert!(unit.is_ascii(), "{unit}: the editor's font draws it");
        }
        assert_eq!(unit("StatBlock.speed_ft", "speed_ft"), Some(("ft", Some(0.0), None)));
        assert_eq!(unit("ScheduleStop.hour", "hour"), Some(("h", Some(0.0), Some(24.0))));
        assert_eq!(unit("ItemDef.value", "value"), None, "a value in the shop's currency has no unit of its own");
    }
}
