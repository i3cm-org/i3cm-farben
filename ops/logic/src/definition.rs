//! The input of `preview`: a definition that is not saved, as a flat JSON object of `type` and the
//! attributes of a scheme, read strictly and rounded to the precision of its types.
//!
//! [`read_definition`] works in this order; the first error wins:
//!
//! 1. Size: at most 64 KiB, counted in bytes of the UTF-8 text (`colors.too_large`, field
//!    `definition`).
//! 2. JSON: the text must be a JSON object, each key at most once in an object
//!    (`colors.definition`, field `definition`).
//! 3. `type` must be present as a string (`colors.definition`, field `type`); then `format`, before
//!    any other field and before the value of `type` is judged: an integer (`colors.definition`)
//!    the module reads (`colors.format`). A definition of a newer format is thus refused as such,
//!    not for a type name or fields this module does not know. Then the value of `type`:
//!    `colors:BaseScheme` or `colors:SignalScheme` (`colors.value_enum`).
//! 4. Every field, in the order of the type: a missing required field or a value of the wrong JSON
//!    type gives `colors.definition`, with the place in `field` (`colors[3].l`, `darkRule.cf`).
//!    Unknown fields are checked when an object has been read, so the entries of a list come
//!    before the scheme itself; of several unknown fields of one object, the first in the order
//!    of names (bytes) is named. System fields of the object API (`id`, `room`, …) are unknown.
//!    `null` stands for an absent optional field; `origin` and `supersedes` are ids (strings).
//! 5. Rounding: each number to the precision of its type, as the saved object holds it: L, C,
//!    amounts, chroma factors and the factors of the dark rules to five decimals, hues to two,
//!    the shares of the signal surface to two. `Decimal` values come as strings, as in the object
//!    API, or as JSON numbers.
//! 6. Validation: the rounded scheme is validated like a saved one ([`crate::rules::validate`]),
//!    with the same errors.

use serde::de::{Deserialize, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use crate::model::{
    BaseColor, BaseScheme, DarkRule, FORMAT, Lch, Scheme, ShadeRule, SignalClass, SignalDarkRule,
    SignalScheme, TextRow, dec,
};
use crate::num::round_to;
use crate::rules::{Error, MAX_DEFINITION, err, validate};

/// The type names a definition may carry.
pub const TYPES: [&str; 2] = ["colors:BaseScheme", "colors:SignalScheme"];

/// Reads, rounds and validates the definition of `preview` (JSON text).
pub fn read_definition(text: &str) -> Result<Scheme, Error> {
    if text.len() > MAX_DEFINITION {
        return Err(err(
            "colors.too_large",
            "a definition may have at most 64 KiB",
            Some("definition".into()),
        ));
    }
    let Strict(value) = serde_json::from_str(text).map_err(|_| {
        unreadable(
            "definition",
            "send the definition as a JSON object with the attributes of a scheme, each key once",
        )
    })?;
    let Value::Object(map) = value else {
        return Err(unreadable(
            "definition",
            "send the definition as a JSON object with the attributes of a scheme",
        ));
    };
    let scheme = read_scheme(&map)?;
    validate(&scheme)?;
    Ok(scheme)
}

/// Reads a stored scheme: a flat object of `type` and the attributes as the kernel answers them,
/// without the size limit of [`read_definition`] and without validating. Steps 3 to 5 of
/// [`read_definition`] apply with the same errors, in the forms the kernel gives: a whole number
/// also as an integral string ([`whole_number`]), and a field the module does not read (a system
/// field such as `_version`, a field of a newer version) passes instead of being refused. The hook
/// `validate` reads the end state of an object this way and checks the marks of a built-in scheme
/// before it validates the values.
pub fn read_stored(map: &Map<String, Value>) -> Result<Scheme, Error> {
    read_scheme_as(map, true)
}

/// A whole number as a stored object carries it: a JSON integer, or a string that holds one
/// (surrounding white space allowed). One conversion for every reader of stored objects.
pub fn whole_number(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// A JSON value read like [`serde_json::Value`], except that a key given twice in one object is
/// an error instead of the last one counting. The depth limit of `serde_json` applies.
struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor).map(Strict)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }

    fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Value, E> {
        Ok(Value::from(v))
    }

    fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Value, E> {
        Ok(Value::from(v))
    }

    fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Value, E> {
        Ok(serde_json::Number::from_f64(v).map_or(Value::Null, Value::Number))
    }

    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_string()))
    }

    fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(Strict(v)) = seq.next_element()? {
            items.push(v);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut m = Map::new();
        while let Some(k) = map.next_key::<String>()? {
            if m.contains_key(&k) {
                return Err(A::Error::custom("a key given twice"));
            }
            let Strict(v) = map.next_value()?;
            m.insert(k, v);
        }
        Ok(Value::Object(m))
    }
}

/// A read error: the definition cannot be read as a scheme at `field`.
fn unreadable(field: impl Into<String>, hint: impl Into<String>) -> Error {
    err("colors.definition", hint, Some(field.into()))
}

/// The fields of one JSON object, read once each; what is left at the end is unknown.
struct Fields<'a> {
    /// the place of the object, "" for the scheme itself
    at: String,
    map: &'a Map<String, Value>,
    known: Vec<&'static str>,
    /// a stored object: whole numbers also as text, fields not read pass
    stored: bool,
}

impl<'a> Fields<'a> {
    fn new(at: impl Into<String>, map: &'a Map<String, Value>, stored: bool) -> Self {
        Fields {
            at: at.into(),
            map,
            known: Vec::new(),
            stored,
        }
    }

    fn path(&self, name: &str) -> String {
        if self.at.is_empty() {
            name.to_string()
        } else {
            format!("{}.{name}", self.at)
        }
    }

    /// The value of a field; `null` counts as absent.
    fn get(&mut self, name: &'static str) -> Option<&'a Value> {
        self.known.push(name);
        self.map.get(name).filter(|v| !v.is_null())
    }

    fn required(&mut self, name: &'static str) -> Result<&'a Value, Error> {
        match self.get(name) {
            Some(v) => Ok(v),
            None => Err(unreadable(
                self.path(name),
                format!("give the field {}", self.path(name)),
            )),
        }
    }

    fn wrong(&self, name: &str, what: &str) -> Error {
        unreadable(
            self.path(name),
            format!("give {} as {what}", self.path(name)),
        )
    }

    fn string(&mut self, name: &'static str) -> Result<String, Error> {
        let v = self.required(name)?;
        v.as_str()
            .map(str::to_string)
            .ok_or_else(|| self.wrong(name, "a string"))
    }

    fn string_opt(&mut self, name: &'static str) -> Result<Option<String>, Error> {
        match self.get(name) {
            None => Ok(None),
            Some(v) => v
                .as_str()
                .map(|s| Some(s.to_string()))
                .ok_or_else(|| self.wrong(name, "a string")),
        }
    }

    /// An optional `Text<"MD">`: a string, or `{"content": "…", "format": "MD"}` as the kernel
    /// answers it.
    fn text_opt(&mut self, name: &'static str) -> Result<Option<String>, Error> {
        match self.get(name) {
            None => Ok(None),
            Some(v) => crate::model::md_text::content(v)
                .map(Some)
                .ok_or_else(|| self.wrong(name, "a string or {\"content\", \"format\": \"MD\"}")),
        }
    }

    fn boolean(&mut self, name: &'static str) -> Result<bool, Error> {
        let v = self.required(name)?;
        v.as_bool().ok_or_else(|| self.wrong(name, "true or false"))
    }

    fn integer(&mut self, name: &'static str) -> Result<u64, Error> {
        let v = self.required(name)?;
        let n = if self.stored {
            whole_number(v).and_then(|n| u64::try_from(n).ok())
        } else {
            v.as_u64()
        };
        n.ok_or_else(|| self.wrong(name, "a whole number from 0"))
    }

    fn small(&mut self, name: &'static str) -> Result<u32, Error> {
        let n = self.integer(name)?;
        u32::try_from(n).map_err(|_| self.wrong(name, "a smaller whole number"))
    }

    /// A `Decimal` rounded to `digits` decimals: a string as in the object API, or a JSON number.
    fn decimal(&mut self, name: &'static str, digits: u32) -> Result<f64, Error> {
        let v = self.required(name)?;
        self.decimal_of(name, v, digits)
    }

    fn decimal_opt(&mut self, name: &'static str, digits: u32) -> Result<Option<f64>, Error> {
        match self.get(name) {
            None => Ok(None),
            Some(v) => self.decimal_of(name, v, digits).map(Some),
        }
    }

    fn decimal_of(&self, name: &str, v: &Value, digits: u32) -> Result<f64, Error> {
        let x = match v {
            Value::String(s) => dec::parse(s),
            Value::Number(n) => n.as_f64().filter(|x| x.is_finite()),
            _ => None,
        };
        // `+ 0.0` turns -0.0 into 0.0: a value just below zero gives the result of 0
        x.map(|x| round_to(x, digits) + 0.0)
            .ok_or_else(|| self.wrong(name, "a decimal number"))
    }

    fn object(&mut self, name: &'static str) -> Result<Fields<'a>, Error> {
        let v = self.required(name)?;
        match v {
            Value::Object(m) => Ok(Fields::new(self.path(name), m, self.stored)),
            _ => Err(self.wrong(name, "an object")),
        }
    }

    /// A list of objects, each read by `read` with its place (`colors[3]`).
    fn list<T>(
        &mut self,
        name: &'static str,
        read: impl Fn(Fields<'a>) -> Result<T, Error>,
    ) -> Result<Vec<T>, Error> {
        let v = self.required(name)?;
        let Value::Array(items) = v else {
            return Err(self.wrong(name, "a list"));
        };
        let base = self.path(name);
        let stored = self.stored;
        items
            .iter()
            .enumerate()
            .map(|(i, item)| match item {
                Value::Object(m) => read(Fields::new(format!("{base}[{i}]"), m, stored)),
                _ => Err(unreadable(
                    format!("{base}[{i}]"),
                    format!("give {base}[{i}] as an object"),
                )),
            })
            .collect()
    }

    /// Refuses the first field that was not read, in the order of names (sorted here, whatever
    /// order the JSON map keeps).
    fn done(self) -> Result<(), Error> {
        if self.stored {
            return Ok(());
        }
        match self
            .map
            .keys()
            .filter(|k| !self.known.contains(&k.as_str()))
            .min()
        {
            None => Ok(()),
            Some(k) => {
                let p = self.path(&crate::svg::safe_name(k));
                Err(unreadable(
                    p.clone(),
                    format!("remove the unknown field {p}"),
                ))
            }
        }
    }
}

/// Five decimals: L, C, amounts, chroma factors, the factors of the dark rules.
const D5: u32 = 5;
/// Two decimals: hues and the shares of the signal surface.
const D2: u32 = 2;

fn read_scheme(map: &Map<String, Value>) -> Result<Scheme, Error> {
    read_scheme_as(map, false)
}

fn read_scheme_as(map: &Map<String, Value>, stored: bool) -> Result<Scheme, Error> {
    let mut f = Fields::new("", map, stored);
    let kind = f.string("type")?;
    // the format before the value of type and before any other field: a newer format may have
    // other type names and other fields
    let format = f.integer("format")?;
    if !(1..=u64::from(FORMAT)).contains(&format) {
        return Err(err(
            "colors.format",
            format!(
                "this module reads data formats 1 to {FORMAT}: a higher format needs a newer version of the module, a format below 1 is invalid"
            ),
            Some("format".into()),
        ));
    }
    if !TYPES.contains(&kind.as_str()) {
        return Err(err(
            "colors.value_enum",
            format!("use one of: {}", TYPES.join(", ")),
            Some("type".into()),
        ));
    }
    let format = format as u32;
    let key = f.string("key")?;
    let family = f.string("family")?;
    let title = f.string("title")?;
    let summary = f.text_opt("summary")?;
    let color_model = f.string("colorModel")?;
    let derivation = f.string("derivation")?;
    let builtin = f.boolean("builtin")?;
    let edition = f.small("edition")?;
    let origin = f.string_opt("origin")?;
    let supersedes = f.string_opt("supersedes")?;
    let scheme = if kind == TYPES[0] {
        let length = f.integer("length")?;
        let colors = f.list("colors", read_base_color)?;
        let shade_rules = f.list("shadeRules", read_shade_rule)?;
        let mut d = f.object("darkRule")?;
        let dark_rule = DarkRule {
            l0: d.decimal("l0", D5)?,
            l1: d.decimal("l1", D5)?,
            cf: d.decimal("cf", D5)?,
        };
        d.done()?;
        let paper_light = read_lch(f.object("paperLight")?)?;
        let paper_dark = read_lch(f.object("paperDark")?)?;
        let texts = f.list("texts", read_text_row)?;
        Scheme::Base(BaseScheme {
            key,
            family,
            title,
            summary,
            color_model,
            derivation,
            format,
            builtin,
            edition,
            origin,
            supersedes,
            length: usize::try_from(length).unwrap_or(usize::MAX),
            colors,
            shade_rules,
            dark_rule,
            paper_light,
            paper_dark,
            texts,
        })
    } else {
        let classes = f.list("classes", read_signal_class)?;
        let mut d = f.object("darkRule")?;
        let dark_rule = SignalDarkRule {
            add: d.decimal("add", D5)?,
            min: d.decimal("min", D5)?,
            max: d.decimal("max", D5)?,
            cf: d.decimal("cf", D5)?,
        };
        d.done()?;
        Scheme::Signal(SignalScheme {
            key,
            family,
            title,
            summary,
            color_model,
            derivation,
            format,
            builtin,
            edition,
            origin,
            supersedes,
            classes,
            dark_rule,
            surface_light: f.decimal("surfaceLight", D2)?,
            surface_dark: f.decimal("surfaceDark", D2)?,
        })
    };
    f.done()?;
    Ok(scheme)
}

fn read_lch(mut f: Fields) -> Result<Lch, Error> {
    let v = Lch {
        l: f.decimal("l", D5)?,
        c: f.decimal("c", D5)?,
        h: f.decimal("h", D2)?,
    };
    f.done()?;
    Ok(v)
}

fn read_base_color(mut f: Fields) -> Result<BaseColor, Error> {
    let v = BaseColor {
        l: f.decimal("l", D5)?,
        c: f.decimal("c", D5)?,
        h: f.decimal("h", D2)?,
        origin: f.string("origin")?,
        dark_lock: f.boolean("darkLock")?,
        dark_l: f.decimal_opt("darkL", D5)?,
        dark_c: f.decimal_opt("darkC", D5)?,
        dark_h: f.decimal_opt("darkH", D2)?,
    };
    f.done()?;
    Ok(v)
}

fn read_shade_rule(mut f: Fields) -> Result<ShadeRule, Error> {
    let v = ShadeRule {
        name: f.string("name")?,
        kind: f.string("kind")?,
        amount: f.decimal("amount", D5)?,
        chroma: f.decimal("chroma", D5)?,
    };
    f.done()?;
    Ok(v)
}

fn read_text_row(mut f: Fields) -> Result<TextRow, Error> {
    let v = TextRow {
        role: f.string("role")?,
        mode: f.string("mode")?,
        by: f.string("by")?,
        l: f.decimal_opt("l", D5)?,
        c: f.decimal("c", D5)?,
        h: f.decimal("h", D2)?,
    };
    f.done()?;
    Ok(v)
}

fn read_signal_class(mut f: Fields) -> Result<SignalClass, Error> {
    let v = SignalClass {
        key: f.string("key")?,
        group: f.string("group")?,
        icon: f.string("icon")?,
        l: f.decimal("l", D5)?,
        c: f.decimal("c", D5)?,
        h: f.decimal("h", D2)?,
        dark_lock: f.boolean("darkLock")?,
        dark_l: f.decimal_opt("darkL", D5)?,
        dark_c: f.decimal_opt("darkC", D5)?,
        dark_h: f.decimal_opt("darkH", D2)?,
    };
    f.done()?;
    Ok(v)
}

#[cfg(test)]
mod tests;
