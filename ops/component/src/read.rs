//! Reading with the caller's access, for `check`, `preview` and `clone`: parameters, stored
//! schemes, the tenant's default base scheme and the active modules. Nothing here impersonates
//! the carrier: what the caller may not read, these functions do not see.

use colors_logic::{BaseScheme, FORMAT, Module, Scheme};
use serde_json::{Map, Value, json};

use crate::error::{error, from_logic, kernel_answer};
use crate::host::Host;
use crate::setup::{CONFIG, PAGE, ROOM_CUSTOM, SCHEME, object_attributes};

/// The types of a scheme an object can have.
pub const TYPES: [&str; 2] = ["colors:BaseScheme", "colors:SignalScheme"];

/// The family whose newest edition is the default without a configuration.
pub const DEFAULT_FAMILY: &str = "standard";

/// A stored scheme: its id, its version and its values.
#[derive(Debug)]
pub struct Stored {
    pub id: String,
    pub version: u64,
    pub scheme: Scheme,
}

impl Stored {
    /// The values of a base scheme.
    pub fn base(&self) -> Option<&BaseScheme> {
        match &self.scheme {
            Scheme::Base(b) => Some(b),
            Scheme::Signal(_) => None,
        }
    }
}

/// The link to an object, as a page opens it.
pub fn link(id: &str) -> String {
    format!("#a=_id&n=o:{id}")
}

/// A parameter that is missing, has the wrong kind or names an object of the wrong kind.
pub fn params_error(field: &str) -> String {
    error("colors.params", Some(field), None, Map::new())
}

/// A required string parameter.
pub fn text(params: &Value, name: &str) -> Result<String, String> {
    params
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| params_error(name))
}

/// An optional string parameter; `null` counts as absent.
pub fn optional_text(params: &Value, name: &str) -> Result<Option<String>, String> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(params_error(name)),
    }
}

/// The parameter `modules`: `[{ name, start }]`, `start` an integer or `null`; absent or `null`
/// means not given.
pub fn modules_param(params: &Value) -> Result<Option<Vec<Module>>, String> {
    match params.get("modules") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone())
            .map(Some)
            .map_err(|_| params_error("modules")),
    }
}

/// The active modules with their start numbers, from the host function `modules()`: the entries
/// with `active: true`, `start` from `color.start`, `None` where `color` is `null`. `Ok(None)` when
/// the host function fails: then the start-number checks are skipped rather than passed. An
/// answer of another form is `colors.kernel_answer`.
pub fn active_modules<H: Host>(conn: &H) -> Result<Option<Vec<Module>>, String> {
    let Ok(text) = conn.modules() else {
        return Ok(None);
    };
    let bad = || kernel_answer("modules");
    let list = parse(&text, "modules")?;
    let mut out = Vec::new();
    for m in list.as_array().ok_or_else(bad)? {
        let name = m.get("name").and_then(Value::as_str).ok_or_else(bad)?;
        if !m.get("active").and_then(Value::as_bool).ok_or_else(bad)? {
            continue;
        }
        let start = match m.get("color") {
            None | Some(Value::Null) => None,
            Some(c) => Some(c.get("start").and_then(Value::as_i64).ok_or_else(bad)?),
        };
        out.push(Module {
            name: name.to_string(),
            start,
        });
    }
    Ok(Some(out))
}

/// An answer of the kernel as JSON, or `colors.kernel_answer` naming the host function.
pub fn parse(text: &str, function: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|_| kernel_answer(function))
}

/// A built-in edition as the caller sees it: id, family and edition.
#[derive(Debug)]
struct Edition {
    id: String,
    family: String,
    edition: u64,
}

/// The built-in edition an object view shows, `None` when it is not built in: `builtin: true`
/// and frozen. Never read from `rooms`, which the reading account may not be allowed to see. Only
/// the module's own account creates and freezes objects with `builtin: true`, in
/// `colors-builtin`; in `colors` the module refuses them.
fn edition_of(view: &Value) -> Option<Edition> {
    let attrs = object_attributes(view);
    if attrs.get("builtin").and_then(Value::as_bool) != Some(true)
        || view.get("frozen").and_then(Value::as_bool) != Some(true)
    {
        return None;
    }
    let edition = match attrs.get("edition") {
        Some(Value::Number(n)) => n.as_u64(),
        Some(Value::String(t)) => t.parse().ok(),
        _ => None,
    }?;
    Some(Edition {
        id: view.get("id")?.as_str()?.to_string(),
        family: attrs.get("family")?.as_str()?.to_string(),
        edition,
    })
}

/// The built-in editions the caller may read, page by page; the newest of `family`.
fn newest_edition<H: Host>(conn: &H, family: &str) -> Result<Option<Edition>, String> {
    let mut newest: Option<Edition> = None;
    let mut after: Option<String> = None;
    loop {
        let mut filter = json!({ "where": "builtin = true", "limit": PAGE });
        if let Some(a) = &after {
            filter["after"] = json!(a);
        }
        let page = parse(&conn.query(SCHEME, &filter.to_string())?, "query")?;
        let items = page
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(|| kernel_answer("query"))?;
        for e in items.iter().filter_map(edition_of) {
            if e.family == family && newest.as_ref().is_none_or(|n| e.edition > n.edition) {
                newest = Some(e);
            }
        }
        match page.get("next") {
            None | Some(Value::Null) => return Ok(newest),
            Some(Value::String(n)) if after.as_deref() != Some(n) && !items.is_empty() => {
                after = Some(n.clone());
            }
            _ => return Err(kernel_answer("query")),
        }
    }
}

/// The scheme type an object view names explicitly, if it is a scheme.
fn scheme_type(view: &Value) -> Option<&'static str> {
    view.get("types")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|t| t.get("implied").and_then(Value::as_bool) != Some(true))
        .filter_map(|t| t.get("type").and_then(Value::as_str))
        .find_map(|t| TYPES.iter().copied().find(|k| *k == t))
}

/// `colors.format` with the hint of the logic crate.
fn format_error() -> String {
    from_logic(&colors_logic::Error {
        error: "colors.format",
        hint: format!("this module reads data formats 1 to {FORMAT}; update the module"),
        field: Some("format".into()),
        target: None,
    })
}

/// The scheme of an object view, `None` when the object is no scheme. `format` is read before
/// any other attribute: a format this module does not read is `colors.format`, whatever else the
/// object carries. Attributes that do not read as a scheme are `colors.kernel_answer`; the values
/// are validated where they are used, with the errors of the logic crate.
pub fn from_view(view: &Value) -> Result<Option<Stored>, String> {
    let Some(ty) = scheme_type(view) else {
        return Ok(None);
    };
    let bad = || kernel_answer("get");
    let mut attrs = object_attributes(view);
    // whole numbers, also where they come as text
    for k in ["format", "edition", "length"] {
        if let Some(n) = attrs
            .get(k)
            .and_then(Value::as_str)
            .and_then(|t| t.parse::<i64>().ok())
        {
            attrs.insert(k.into(), json!(n));
        }
    }
    match attrs.get("format").and_then(Value::as_i64) {
        Some(f) if (1..=i64::from(FORMAT)).contains(&f) => {}
        Some(_) => return Err(format_error()),
        None => return Err(bad()),
    }
    // references, not attributes: the computation does not read them
    attrs.remove("origin");
    attrs.remove("supersedes");
    attrs.insert("type".into(), json!(ty));
    let scheme: Scheme = serde_json::from_value(Value::Object(attrs)).map_err(|_| bad())?;
    let id = view.get("id").and_then(Value::as_str).ok_or_else(bad)?;
    let version = view
        .get("_version")
        .and_then(Value::as_u64)
        .ok_or_else(bad)?;
    Ok(Some(Stored {
        id: id.to_string(),
        version,
        scheme,
    }))
}

/// The stored scheme `id`, read with the access of `conn`; an error of the kernel (an object the
/// caller may not read is `object.not_found`) passes unchanged, an object that is no scheme is
/// `colors.params` naming `field`.
pub fn stored<H: Host>(conn: &H, id: &str, field: &str) -> Result<Stored, String> {
    let view = parse(&conn.get(id)?, "get")?;
    from_view(&view)?.ok_or_else(|| params_error(field))
}

/// The stored base scheme `id`; another kind of object is `colors.params` naming `field`.
pub fn stored_base<H: Host>(conn: &H, id: &str, field: &str) -> Result<Stored, String> {
    let s = stored(conn, id, field)?;
    if s.base().is_none() {
        return Err(params_error(field));
    }
    Ok(s)
}

/// A base scheme and its view, `None` when the object is another kind.
fn base_view<H: Host>(conn: &H, id: &str) -> Result<Option<(Value, Stored)>, String> {
    let view = parse(&conn.get(id)?, "get")?;
    Ok(from_view(&view)?
        .filter(|s| s.base().is_some())
        .map(|s| (view, s)))
}

/// The id of the room `path` of the module, from `rooms()`.
fn room<H: Host>(conn: &H, path: &str) -> Result<String, String> {
    parse(&conn.rooms()?, "rooms")?
        .get(path)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| kernel_answer("rooms"))
}

/// The id of the room `colors`.
pub fn custom_room<H: Host>(conn: &H) -> Result<String, String> {
    room(conn, ROOM_CUSTOM)
}

/// The tenant's default base scheme, as far as the caller may read it:
///
/// 1. `colorScheme` of the tenant's configuration; a built-in edition there counts as the newest
///    built-in edition of its family.
/// 2. Without a configuration the caller can read, or without a readable base scheme as its
///    default: the newest built-in edition of `standard`.
///
/// Built-in editions are told by `builtin: true` and frozen, not by the rooms in a view. `None` when the caller can read none of them.
pub fn tenant_base<H: Host>(conn: &H) -> Result<Option<Stored>, String> {
    let page = parse(
        &conn.query(
            CONFIG,
            &json!({ "limit": 1, "references": true }).to_string(),
        )?,
        "query",
    )?;
    let items = page
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| kernel_answer("query"))?;
    let default = items
        .first()
        .and_then(|c| c.pointer("/references/colorScheme/0"))
        .and_then(Value::as_str)
        .map(str::to_string);
    if let Some(id) = default
        && let Some((view, base)) = base_view(conn, &id)?
    {
        let Some(edition) = edition_of(&view) else {
            return Ok(Some(base));
        };
        if let Some(n) = newest_edition(conn, &edition.family)?
            && n.id != base.id
            && n.edition > edition.edition
            && let Some((_, b)) = base_view(conn, &n.id)?
        {
            return Ok(Some(b));
        }
        return Ok(Some(base));
    }
    match newest_edition(conn, DEFAULT_FAMILY)? {
        Some(n) => Ok(base_view(conn, &n.id)?.map(|(_, b)| b)),
        None => Ok(None),
    }
}

/// The base scheme a signal scheme is checked and resolved with: the one named in `base` (read
/// with the caller's access), else the tenant's default; `colors.no_access` when the caller can
/// read none.
pub fn base_for_signal<H: Host>(conn: &H, base: Option<&str>) -> Result<Stored, String> {
    match base {
        Some(id) => stored_base(conn, id, "base"),
        None => tenant_base(conn)?.ok_or_else(|| error("colors.no_access", None, None, Map::new())),
    }
}
