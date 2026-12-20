//! The data model of color schemes (attributes as stored), and the built-in schemes.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Version of the data format this crate reads.
pub const FORMAT: u32 = 1;

/// Version of the color rules; part of every result.
pub const CALC: u32 = 1;

/// A color scheme: base scheme or signal scheme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Scheme {
    #[serde(rename = "colors:BaseScheme")]
    Base(BaseScheme),
    #[serde(rename = "colors:SignalScheme")]
    Signal(SignalScheme),
}

impl Scheme {
    pub fn key(&self) -> &str {
        match self {
            Scheme::Base(s) => &s.key,
            Scheme::Signal(s) => &s.key,
        }
    }

    pub fn family(&self) -> &str {
        match self {
            Scheme::Base(s) => &s.family,
            Scheme::Signal(s) => &s.family,
        }
    }
}

/// An OKLCH value.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lch {
    #[serde(with = "dec")]
    pub l: f64,
    #[serde(with = "dec")]
    pub c: f64,
    #[serde(with = "dec")]
    pub h: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseScheme {
    pub key: String,
    pub family: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "md_text")]
    pub summary: Option<String>,
    pub color_model: String,
    pub derivation: String,
    pub format: u32,
    pub builtin: bool,
    pub edition: u32,
    /// id of the scheme this one was cloned from
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
    pub length: usize,
    pub colors: Vec<BaseColor>,
    pub shade_rules: Vec<ShadeRule>,
    pub dark_rule: DarkRule,
    pub paper_light: Lch,
    pub paper_dark: Lch,
    pub texts: Vec<TextRow>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseColor {
    #[serde(with = "dec")]
    pub l: f64,
    #[serde(with = "dec")]
    pub c: f64,
    #[serde(with = "dec")]
    pub h: f64,
    /// `adopted`, `added`, `built` or `manual`
    pub origin: String,
    pub dark_lock: bool,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "darkL",
        with = "dec_opt"
    )]
    pub dark_l: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "darkC",
        with = "dec_opt"
    )]
    pub dark_c: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "darkH",
        with = "dec_opt"
    )]
    pub dark_h: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadeRule {
    pub name: String,
    /// `lighter` or `darker`
    pub kind: String,
    #[serde(with = "dec")]
    pub amount: f64,
    #[serde(with = "dec")]
    pub chroma: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DarkRule {
    #[serde(with = "dec")]
    pub l0: f64,
    #[serde(with = "dec")]
    pub l1: f64,
    #[serde(with = "dec")]
    pub cf: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextRow {
    /// `text`, `inverse`, `muted` or `disabled`
    pub role: String,
    /// `light` or `dark`
    pub mode: String,
    /// `value` or `rule`
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "dec_opt")]
    pub l: Option<f64>,
    #[serde(with = "dec")]
    pub c: f64,
    #[serde(with = "dec")]
    pub h: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalScheme {
    pub key: String,
    pub family: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "md_text")]
    pub summary: Option<String>,
    pub color_model: String,
    pub derivation: String,
    pub format: u32,
    pub builtin: bool,
    pub edition: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
    pub classes: Vec<SignalClass>,
    pub dark_rule: SignalDarkRule,
    #[serde(with = "dec")]
    pub surface_light: f64,
    #[serde(with = "dec")]
    pub surface_dark: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalClass {
    pub key: String,
    pub group: String,
    pub icon: String,
    #[serde(with = "dec")]
    pub l: f64,
    #[serde(with = "dec")]
    pub c: f64,
    #[serde(with = "dec")]
    pub h: f64,
    pub dark_lock: bool,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "darkL",
        with = "dec_opt"
    )]
    pub dark_l: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "darkC",
        with = "dec_opt"
    )]
    pub dark_c: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "darkH",
        with = "dec_opt"
    )]
    pub dark_h: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignalDarkRule {
    #[serde(with = "dec")]
    pub add: f64,
    #[serde(with = "dec")]
    pub min: f64,
    #[serde(with = "dec")]
    pub max: f64,
    #[serde(with = "dec")]
    pub cf: f64,
}

/// The names of the six shade rules, in this order.
pub const SHADE_NAMES: [&str; 6] = [
    "muchLighter",
    "lighter",
    "slightlyLighter",
    "slightlyDarker",
    "darker",
    "muchDarker",
];

/// The 16 signal class keys.
pub const SIGNAL_KEYS: [&str; 16] = [
    "ok", "done", "approved", "info", "new", "progress", "warning", "hint", "overdue", "error",
    "critical", "rejected", "draft", "waiting", "locked", "neutral",
];

/// Signal groups.
pub const SIGNAL_GROUPS: [&str; 7] = ["green", "blue", "yellow", "red", "violet", "teal", "grey"];

#[derive(Deserialize)]
struct Builtin {
    format: u32,
    schemes: Vec<Scheme>,
}

/// The built-in schemes shipped with the module, parsed once per process (or component instance).
///
/// The data is compiled in; the test `builtin_data_is_valid` guards that it parses and validates,
/// so the `expect` below cannot fire in a tested build.
pub fn builtin() -> &'static [Scheme] {
    static BUILTIN: OnceLock<Vec<Scheme>> = OnceLock::new();
    BUILTIN.get_or_init(|| {
        let b: Builtin =
            serde_json::from_str(include_str!("../data/builtin.json")).expect("data/builtin.json");
        assert_eq!(b.format, FORMAT);
        b.schemes
    })
}

/// The newest built-in edition of a family.
pub fn builtin_family(family: &str) -> Option<Scheme> {
    crate::rules::newest_edition(builtin(), family).cloned()
}

/// `Decimal` values: a string in the object API (`"0.67176"`); a JSON number is accepted too.
/// Written back as the shortest string that reads back to the same double (`"25"`, `"0.15"`),
/// not padded to the precision of the type.
pub mod dec {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Text(String),
        Number(f64),
    }

    pub fn parse(s: &str) -> Option<f64> {
        let t = s.trim();
        let ok = !t.is_empty()
            && t.bytes()
                .all(|b| b.is_ascii_digit() || b == b'.' || b == b'-' || b == b'+')
            && t.bytes().filter(|&b| b == b'.').count() <= 1;
        if !ok {
            return None;
        }
        t.parse::<f64>().ok().filter(|x| x.is_finite())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        match Raw::deserialize(d)? {
            Raw::Number(x) => Ok(x),
            Raw::Text(s) => {
                parse(&s).ok_or_else(|| D::Error::custom(format!("not a decimal: {s:?}")))
            }
        }
    }

    pub fn serialize<S: Serializer>(x: &f64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{x}"))
    }
}

/// `Text<"MD">` values: the kernel answers `{"format": "MD", "content": "…"}` and takes a plain
/// string or that object. Read in either form (only the format `MD`), written as the plain string,
/// which the kernel stores as Markdown.
pub mod md_text {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Plain(String),
        Text {
            content: String,
            #[serde(default)]
            format: Option<String>,
        },
    }

    /// The content of a text value in either form, `None` when it is neither or not Markdown.
    pub fn content(v: &serde_json::Value) -> Option<String> {
        match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Object(o) => {
                let format_ok = match o.get("format") {
                    None => true,
                    Some(f) => f.as_str() == Some("MD"),
                };
                let known = o.keys().all(|k| k == "content" || k == "format");
                match o.get("content") {
                    Some(serde_json::Value::String(c)) if format_ok && known => Some(c.clone()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
        match Option::<Raw>::deserialize(d)? {
            None => Ok(None),
            Some(Raw::Plain(s)) => Ok(Some(s)),
            Some(Raw::Text { content, format }) => match format.as_deref() {
                None | Some("MD") => Ok(Some(content)),
                Some(f) => Err(D::Error::custom(format!("a text in format {f}, not MD"))),
            },
        }
    }

    pub fn serialize<S: Serializer>(x: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
        match x {
            Some(v) => s.serialize_str(v),
            None => s.serialize_none(),
        }
    }
}

pub mod dec_opt {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        #[derive(Deserialize)]
        struct W(#[serde(with = "super::dec")] f64);
        Ok(Option::<W>::deserialize(d)?.map(|w| w.0))
    }

    pub fn serialize<S: Serializer>(x: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
        match x {
            Some(v) => super::dec::serialize(v, s),
            None => s.serialize_none(),
        }
    }
}
