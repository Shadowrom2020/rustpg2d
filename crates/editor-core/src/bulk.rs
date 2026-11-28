//! One field of several definitions changed at once (a kind's table, several rows chosen): set
//! to a value, a number added, a percentage added, or a formula of `x` (the 0.35 table's, a Rhai
//! expression). The field is found through the field schema, so any column of numbers, texts,
//! ticks or plain choices works. All of it is one step of the history, named for what was done
//! ("Cost (copper) of 3 items set to 50").

use rustpg2d_engine::refactor::RefKind;
use serde_json::Value;

use crate::schema::{self, Shape};
use crate::workspace::Workspace;

/// What is done to each chosen definition's field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BulkOp {
    #[default]
    Set,
    /// A number added (a negative one takes away).
    Add,
    /// A percentage added (`-25` takes a quarter away).
    Percent,
    /// A Rhai expression of `x`, the field's value: `x * 1.5 + 2`, `(x / 10.0).round() * 10.0`.
    Formula,
}

impl BulkOp {
    pub const ALL: [BulkOp; 4] = [BulkOp::Set, BulkOp::Add, BulkOp::Percent, BulkOp::Formula];

    pub fn label(self) -> &'static str {
        match self {
            BulkOp::Set => "set to",
            BulkOp::Add => "add",
            BulkOp::Percent => "add percent",
            BulkOp::Formula => "by a formula of x",
        }
    }

    /// The script's word.
    pub fn name(self) -> &'static str {
        match self {
            BulkOp::Set => "set",
            BulkOp::Add => "add",
            BulkOp::Percent => "percent",
            BulkOp::Formula => "formula",
        }
    }

    pub fn parse(s: &str) -> Option<BulkOp> {
        match s.trim().to_lowercase().as_str() {
            "set" | "=" => Some(BulkOp::Set),
            "add" | "+" => Some(BulkOp::Add),
            "percent" | "%" | "add%" => Some(BulkOp::Percent),
            "formula" | "fx" => Some(BulkOp::Formula),
            _ => None,
        }
    }

    /// What the value box asks for.
    pub fn hint(self) -> &'static str {
        match self {
            BulkOp::Set => "the new value",
            BulkOp::Add => "10 or -5",
            BulkOp::Percent => "10 or -25",
            BulkOp::Formula => "x * 1.5 + 2",
        }
    }
}

/// What a field holds, as far as a change of many is concerned.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Int { min: Option<i64>, max: Option<i64> },
    Float,
    Text,
    Bool,
    /// One of several names (variants without data).
    Choice,
}

fn kind_of(shape: &Shape) -> Option<Kind> {
    Some(match shape {
        Shape::Int { min, max } => Kind::Int { min: *min, max: *max },
        Shape::Float => Kind::Float,
        Shape::Text | Shape::Color => Kind::Text,
        Shape::Bool => Kind::Bool,
        Shape::Choice(vs) if vs.iter().all(|v| v.data.is_none()) => Kind::Choice,
        Shape::Optional(inner) => return kind_of(&inner.shape()),
        _ => return None,
    })
}

/// The fields of `kind` a change of many can change: (key, label), in the definition's order.
pub fn bulk_fields(kind: RefKind) -> Vec<(String, String)> {
    let Some(node) = schema::of_kind(kind) else { return Vec::new() };
    let Shape::Struct(fields) = node.shape() else { return Vec::new() };
    fields.iter().filter(|f| f.key != "id" && kind_of(&f.node.shape()).is_some()).map(|f| (f.key.to_string(), f.label())).collect()
}

/// Whether field `key` of `kind` holds a number.
pub fn is_number(kind: RefKind, key: &str) -> bool {
    let Some(node) = schema::of_kind(kind) else { return false };
    let Shape::Struct(fields) = node.shape() else { return false };
    fields.iter().find(|f| f.key == key).and_then(|f| kind_of(&f.node.shape())).is_some_and(|k| matches!(k, Kind::Int { .. } | Kind::Float))
}

/// The field `what` names: its key, else its label (case and spaces ignored), else the start
/// of one (`cost` = *Cost (copper)*).
fn field_named(kind: RefKind, what: &str) -> Option<(String, String)> {
    let norm = |s: &str| s.to_lowercase().replace([' ', '_', '(', ')'], "");
    let w = norm(what);
    let all = bulk_fields(kind);
    all.iter()
        .find(|(k, _)| *k == what)
        .or_else(|| all.iter().find(|(k, l)| norm(k) == w || norm(l) == w))
        .or_else(|| all.iter().find(|(k, l)| norm(l).starts_with(&w) || norm(k).starts_with(&w)))
        .cloned()
}

/// A Rhai expression of `x`: `x * 1.1 + 5`, `(x / 10.0).round() * 10.0` (0.35's table's).
pub fn formula(expr: &str, x: f64) -> Result<f64, String> {
    let engine = rhai::Engine::new();
    let mut scope = rhai::Scope::new();
    scope.push("x", x);
    let v: rhai::Dynamic = engine.eval_expression_with_scope(&mut scope, expr).map_err(|e| format!("the formula: {e}"))?;
    if let Ok(f) = v.as_float() {
        Ok(f)
    } else if let Ok(i) = v.as_int() {
        Ok(i as f64)
    } else {
        Err(format!("the formula gave {} instead of a number", v.type_name()))
    }
}

/// `old` (the field's value; `Null` when it has none) changed by `op` with `input`.
fn changed(kind: Kind, choices: &[String], old: &Value, op: BulkOp, input: &str) -> Result<Value, String> {
    let input = input.trim();
    let number = |s: &str| s.trim_end_matches('%').trim().replace(',', ".").parse::<f64>().map_err(|_| format!("\"{s}\" isn't a number"));
    match (kind, op) {
        (Kind::Bool, BulkOp::Set) => match input.to_lowercase().as_str() {
            "yes" | "true" | "on" | "1" | "x" => Ok(Value::Bool(true)),
            "no" | "false" | "off" | "0" | "" => Ok(Value::Bool(false)),
            _ => Err(format!("\"{input}\" isn't yes or no")),
        },
        (Kind::Text, BulkOp::Set) => Ok(Value::String(input.to_string())),
        (Kind::Choice, BulkOp::Set) => choices.iter().find(|c| c.eq_ignore_ascii_case(input) || schema::variant_label(c).eq_ignore_ascii_case(input)).map(|c| Value::String(c.clone())).ok_or_else(|| format!("\"{input}\" isn't one of {}", choices.join(", "))),
        (Kind::Bool | Kind::Text | Kind::Choice, _) => Err("only numbers can be added to or worked out; this field can only be set".into()),
        (Kind::Int { .. } | Kind::Float, op) => {
            let x = old.as_f64().unwrap_or(0.0);
            let y = match op {
                BulkOp::Set => number(input)?,
                BulkOp::Add => x + number(input)?,
                BulkOp::Percent => x * (1.0 + number(input)? / 100.0),
                BulkOp::Formula => formula(input, x)?,
            };
            if !y.is_finite() {
                return Err("the result isn't a number".into());
            }
            Ok(match kind {
                Kind::Int { min, max } => {
                    let n = (y.round() as i64).max(min.unwrap_or(i64::MIN)).min(max.unwrap_or(i64::MAX));
                    Value::from(n)
                }
                _ => Value::from((y * 100.0).round() / 100.0),
            })
        }
    }
}

/// "Items", "Characters", "Classes", "3D models": several of a kind, for the step's name.
fn many(n: usize, label: &str) -> String {
    let lower = match label.chars().nth(1) {
        Some(c) if c.is_lowercase() => label[..1].to_lowercase() + &label[1..],
        _ => label.to_string(),
    };
    if n == 1 {
        return format!("1 {lower}");
    }
    let plural = if lower.ends_with('s') {
        format!("{lower}es")
    } else if lower.ends_with('y') && !lower.ends_with("ey") {
        format!("{}ies", &lower[..lower.len() - 1])
    } else {
        format!("{lower}s")
    };
    format!("{n} {plural}")
}

impl Workspace {
    /// Changes field `field` (its key or label) of the definitions `ids` of `kind` by `op` with
    /// `input`, as one step of the history. Nothing changes when the input doesn't fit (the
    /// error says why). Returns what was done: "Cost (copper) of 3 items set to 50".
    pub fn bulk_change(&mut self, kind: RefKind, ids: &[String], field: &str, op: BulkOp, input: &str) -> Result<String, String> {
        let (key, label) = field_named(kind, field).ok_or_else(|| format!("a {} has no field \"{field}\" that can be changed for many at once", kind.label().to_lowercase()))?;
        let node = schema::of_kind(kind).ok_or("no schema")?;
        let Shape::Struct(fields) = node.shape() else { return Err("no fields".into()) };
        let f = fields.iter().find(|f| f.key == key).ok_or("no such field")?;
        let mut shape = f.node.shape();
        while let Shape::Optional(inner) = shape {
            shape = inner.shape();
        }
        let choices: Vec<String> = match &shape {
            Shape::Choice(vs) => vs.iter().map(|v| v.name.to_string()).collect(),
            _ => Vec::new(),
        };
        let kind_here = kind_of(&shape).ok_or("this field can't be changed for many at once")?;
        if ids.is_empty() {
            return Err("nothing is chosen".into());
        }
        // Worked out for all first: a wrong input changes nothing.
        let mut new = Vec::new();
        for id in ids {
            let value = self.def_value(kind, id).ok_or_else(|| format!("there is no {} {id}", kind.name()))?;
            let old = value.get(&key).cloned().unwrap_or_else(|| f.node.blank());
            let v = changed(kind_here, &choices, &old, op, input)?;
            if v != old {
                new.push((id.clone(), value, v));
            }
        }
        let what = match op {
            BulkOp::Set => format!("set to {}", input.trim()),
            BulkOp::Add if input.trim().starts_with('-') => format!("lowered by {}", input.trim().trim_start_matches('-')),
            BulkOp::Add => format!("raised by {}", input.trim().trim_start_matches('+')),
            BulkOp::Percent => format!("changed by {} %", input.trim().trim_end_matches('%').trim()),
            BulkOp::Formula => format!("changed by {}", input.trim()),
        };
        let said = format!("{label} of {} {what}", many(ids.len(), kind.label()));
        if new.is_empty() {
            return Ok(format!("{said}: nothing changed (they had that already)"));
        }
        self.begin(&said);
        for (id, mut value, v) in new {
            value[key.as_str()] = v;
            self.set_def_value(kind, &id, value)?;
        }
        self.defs_dirty = true;
        Ok(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(test: &str) -> (Workspace, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg2d-bulk-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        for (id, cost) in [("dagger", 200), ("rope", 100), ("lantern", 500)] {
            let mut d = rustpg2d_engine::defs::ItemDef::fresh(id);
            d.cost_cp = cost;
            ws.project.db.items.push(d);
        }
        ws.project.db.reindex();
        ws.history_frame(None);
        (ws, dir)
    }

    fn costs(ws: &Workspace) -> Vec<u32> {
        ["dagger", "rope", "lantern"].iter().map(|id| ws.project.db.item(id).unwrap().cost_cp).collect()
    }

    #[test]
    fn bulk_changes_set_add_percent_and_formula_each_one_step() {
        let (mut ws, dir) = project("ops");
        let two = ["dagger".to_string(), "lantern".to_string()];
        assert_eq!(ws.bulk_change(RefKind::Item, &two, "cost", BulkOp::Set, "300").unwrap(), "Cost (copper) of 2 items set to 300");
        ws.history_frame(None);
        assert_eq!(costs(&ws), [300, 100, 300]);
        assert_eq!(ws.timeline.done.last().unwrap().label, "Cost (copper) of 2 items set to 300");
        assert_eq!(ws.bulk_change(RefKind::Item, &two, "cost_cp", BulkOp::Percent, "-10").unwrap(), "Cost (copper) of 2 items changed by -10 %");
        assert_eq!(costs(&ws), [270, 100, 270]);
        assert_eq!(ws.bulk_change(RefKind::Item, &two, "Cost (copper)", BulkOp::Add, "-70").unwrap(), "Cost (copper) of 2 items lowered by 70");
        assert_eq!(costs(&ws), [200, 100, 200]);
        ws.bulk_change(RefKind::Item, &["rope".to_string()], "cost", BulkOp::Formula, "x * 2.5 + 1").unwrap();
        assert_eq!(costs(&ws), [200, 251, 200]);
        // Never below what the field takes (a cost isn't negative).
        ws.bulk_change(RefKind::Item, &two, "cost", BulkOp::Add, "-1000").unwrap();
        assert_eq!(costs(&ws), [0, 251, 0]);
        // A wrong input changes nothing and says why.
        assert!(ws.bulk_change(RefKind::Item, &two, "cost", BulkOp::Formula, "x *").is_err());
        assert!(ws.bulk_change(RefKind::Item, &two, "cost", BulkOp::Set, "lots").is_err());
        assert!(ws.bulk_change(RefKind::Item, &two, "no_such_field", BulkOp::Set, "1").is_err());
        assert_eq!(costs(&ws), [0, 251, 0]);
        // Texts and ticks are set; numbers only are added to.
        ws.bulk_change(RefKind::Item, &two, "name", BulkOp::Set, "Old thing").unwrap();
        assert!(ws.bulk_change(RefKind::Item, &two, "name", BulkOp::Add, "1").is_err());
        assert_eq!(ws.project.db.item("lantern").unwrap().name, "Old thing");
        let food = bulk_fields(RefKind::Item).into_iter().find(|(k, _)| k == "food").expect("a tick").0;
        ws.history_frame(None);
        ws.bulk_change(RefKind::Item, &two, &food, BulkOp::Set, "yes").unwrap();
        assert!(ws.project.db.item("dagger").unwrap().food && !ws.project.db.item("rope").unwrap().food);
        // Each change is one step: undone one at a time.
        ws.history_frame(None);
        ws.undo();
        assert!(!ws.project.db.item("dagger").unwrap().food);
        assert_eq!(ws.project.db.item("lantern").unwrap().name, "Old thing");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn formulas_and_plurals() {
        assert_eq!(formula("(x / 100.0).round() * 100.0", 270.0).unwrap(), 300.0);
        assert_eq!(formula("x + 1", 2.0).unwrap(), 3.0);
        assert!(formula("\"a\"", 1.0).is_err());
        assert_eq!(many(3, "Item"), "3 items");
        assert_eq!(many(2, "Class"), "2 classes");
        assert_eq!(many(2, "3D model"), "2 3D models");
        assert_eq!(many(1, "Character"), "1 character");
    }
}
