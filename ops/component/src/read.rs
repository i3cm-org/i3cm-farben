//! Reading with the access of the handle given, for `check`, `preview`, `clone` and `resolve`:
//! parameters, stored schemes, built-in editions, the tenant's default base scheme and the active
//! modules. Nothing here impersonates the carrier: what the handle's identity may not read, these
//! functions do not see. `check`, `preview` and `clone` pass the caller's handle; `resolve` passes
//! the carrier's for the tenant's choice.

use std::cell::RefCell;
use std::collections::BTreeMap;

use colors_logic::rules::{MAX_MODULE_NAME, MAX_MODULES};
use colors_logic::{BaseScheme, FORMAT, Module, Scheme};
use serde_json::{Map, Value, json};

use crate::error::{error, from_logic, kernel_answer};
use crate::host::Host;
use crate::setup::{
    CONFIG, Edition, PAGE, ROOM_BUILTIN, SCHEME, edition_in, edition_number, object_attributes,
};

/// The kernel itself in the list of `modules()`: no module with a place on the color wheel.
pub const KERNEL: &str = "base";

/// The types of a scheme an object can have.
pub const TYPES: [&str; 2] = ["colors:BaseScheme", "colors:SignalScheme"];

/// The family whose newest edition is the default without a configuration.
pub const DEFAULT_FAMILY: &str = "standard";

/// A stored scheme: its id, its version and its values.
#[derive(Clone, Debug)]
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
/// with `active: true`, `start` from `color.start`, `None` where `color` is `null`. The entry
/// [`KERNEL`] is left out: it is the kernel, not a module with a start number. `Ok(None)` when
/// the host function fails: then the start-number checks are skipped rather than passed. An
/// answer of another form, or a list beyond the limits of a given `modules` (more than 200
/// active modules, a name longer than 64 characters), is `colors.kernel_answer`: the caller
/// did not send it.
pub fn active_modules<H: Host>(conn: &H) -> Result<Option<Vec<Module>>, String> {
    let Ok(text) = conn.modules() else {
        return Ok(None);
    };
    let bad = || kernel_answer("modules");
    let list = parse(&text, "modules")?;
    let mut out = Vec::new();
    for m in list.as_array().ok_or_else(bad)? {
        let name = m.get("name").and_then(Value::as_str).ok_or_else(bad)?;
        if !m.get("active").and_then(Value::as_bool).ok_or_else(bad)? || name == KERNEL {
            continue;
        }
        if name.chars().count() > MAX_MODULE_NAME {
            return Err(bad());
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
    if out.len() > MAX_MODULES {
        return Err(bad());
    }
    Ok(Some(out))
}

/// An answer of the kernel as JSON, or `colors.kernel_answer` naming the host function.
pub fn parse(text: &str, function: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|_| kernel_answer(function))
}

/// A frozen object with `builtin: true`: id, family, edition and its view.
type Candidate = (String, String, u64, Value);

/// The built-in editions a handle may read, asked for once per instance: one pass of `query`
/// over the objects with `builtin: true`, page by page, keeping the frozen ones; what counts as
/// an edition is decided by [`edition_in`], the same rule `setup` follows (`builtin: true`,
/// frozen and in `colors-builtin`), once per object and only when it is needed. Objects that are
/// not frozen are passed over before anything else of them is read, so an incomplete one never
/// stops a flow. Schemes read through it are kept too, so one call reads each at most once.
pub struct Editions<'a, H: Host> {
    conn: &'a H,
    room: String,
    /// the system account, when the handle knows it: only objects it created count
    carrier: Option<String>,
    /// id, family, edition and view of the frozen candidates, once asked for
    list: RefCell<Option<Vec<Candidate>>>,
    told: RefCell<BTreeMap<String, Option<Edition>>>,
    schemes: RefCell<BTreeMap<String, Option<(Value, Stored)>>>,
}

impl<'a, H: Host> Editions<'a, H> {
    /// The editions `conn` may read; `room` is the id of `colors-builtin`.
    pub fn new(conn: &'a H, room: &str) -> Self {
        Editions {
            conn,
            room: room.to_string(),
            carrier: None,
            list: RefCell::new(None),
            told: RefCell::new(BTreeMap::new()),
            schemes: RefCell::new(BTreeMap::new()),
        }
    }

    /// The editions the module's system account may read, `sys` its handle: only objects that
    /// account created count ([`edition_in`] with the creator).
    pub fn of_carrier(sys: &'a H, room: &str) -> Self {
        let mut e = Self::new(sys, room);
        e.carrier = Some(sys.me());
        e
    }

    fn candidates(&self) -> Result<Vec<Candidate>, String> {
        if let Some(l) = self.list.borrow().as_ref() {
            return Ok(l.clone());
        }
        let mut out = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let mut filter = json!({ "where": "builtin = true", "limit": PAGE });
            if let Some(a) = &after {
                filter["after"] = json!(a);
            }
            let page = parse(&self.conn.query(SCHEME, &filter.to_string())?, "query")?;
            let items = page
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| kernel_answer("query"))?;
            for v in items.iter().filter(|v| frozen(v)) {
                let attrs = object_attributes(v);
                if let (Some(id), Some(family), Some(n)) = (
                    v.get("id").and_then(Value::as_str),
                    attrs.get("family").and_then(Value::as_str),
                    edition_number(&attrs),
                ) {
                    out.push((id.to_string(), family.to_string(), n, v.clone()));
                }
            }
            match page.get("next") {
                None | Some(Value::Null) => break,
                Some(Value::String(n)) if after.as_deref() != Some(n) && !items.is_empty() => {
                    after = Some(n.clone());
                }
                _ => return Err(kernel_answer("query")),
            }
        }
        *self.list.borrow_mut() = Some(out.clone());
        Ok(out)
    }

    /// The view of the frozen built-in object `id` from the list, `None` when it is none.
    pub fn candidates_of(&self, id: &str) -> Result<Option<Value>, String> {
        Ok(self
            .candidates()?
            .into_iter()
            .find(|c| c.0 == id)
            .map(|c| c.3))
    }

    /// The edition the object of `view` is, `None` when it is none ([`edition_in`]).
    pub fn edition(&self, view: &Value) -> Result<Option<Edition>, String> {
        if !frozen(view) {
            return Ok(None);
        }
        let id = view.get("id").and_then(Value::as_str).unwrap_or_default();
        if let Some(e) = self.told.borrow().get(id) {
            return Ok(e.clone());
        }
        let e = edition_in(self.conn, view, &self.room, self.carrier.as_deref())?;
        self.told.borrow_mut().insert(id.to_string(), e.clone());
        Ok(e)
    }

    /// The newest edition of `family`: the candidates newest first, until one is an edition.
    pub fn newest(&self, family: &str) -> Result<Option<Edition>, String> {
        let mut candidates: Vec<(u64, Value)> = self
            .candidates()?
            .into_iter()
            .filter(|c| c.1 == family)
            .map(|c| (c.2, c.3))
            .collect();
        candidates.sort_by_key(|a| std::cmp::Reverse(a.0));
        for (_, v) in &candidates {
            if let Some(e) = self.edition(v)? {
                return Ok(Some(e));
            }
        }
        Ok(None)
    }

    /// The ids of every edition of `family`.
    pub fn family(&self, family: &str) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for (id, f, _, v) in self.candidates()? {
            if f == family && self.edition(&v)?.is_some() {
                out.push(id);
            }
        }
        Ok(out)
    }

    /// [`scheme_view`] of `id`, read once.
    pub fn scheme(&self, id: &str) -> Result<Option<(Value, Stored)>, String> {
        if let Some(s) = self.schemes.borrow().get(id) {
            return Ok(s.clone());
        }
        let s = scheme_view(self.conn, id)?;
        self.schemes.borrow_mut().insert(id.to_string(), s.clone());
        Ok(s)
    }

    /// The scheme that applies for a stored scheme (`view` and `scheme` of it): a built-in
    /// edition counts as the newest built-in edition of its family; any other scheme, and an
    /// edition with no newer one readable, is itself.
    pub fn newest_of(&self, view: &Value, scheme: Stored) -> Result<Stored, String> {
        let Some(edition) = self.edition(view)? else {
            return Ok(scheme);
        };
        if let Some(n) = self.newest(&edition.family)?
            && n.id != scheme.id
            && n.edition > edition.edition
            && let Some((_, newer)) = self.scheme(&n.id)?
            && newer.base().is_some() == scheme.base().is_some()
        {
            return Ok(newer);
        }
        Ok(scheme)
    }
}

/// The newest built-in edition of `family` the handle may read ([`Editions::newest`]).
pub fn newest_edition<H: Host>(
    conn: &H,
    room: &str,
    family: &str,
) -> Result<Option<Edition>, String> {
    Editions::new(conn, room).newest(family)
}

/// Whether an object view is frozen.
pub fn frozen(view: &Value) -> bool {
    view.get("frozen").and_then(Value::as_bool) == Some(true)
}

/// The scheme type an object view names explicitly, if it is a scheme.
pub fn scheme_type(view: &Value) -> Option<&'static str> {
    view.get("types")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|t| t.get("implied").and_then(Value::as_bool) != Some(true))
        .filter_map(|t| t.get("type").and_then(Value::as_str))
        .find_map(|t| TYPES.iter().copied().find(|k| *k == t))
}

/// `colors.format` for the object `target`, with the hint of the logic crate.
fn format_error(target: Option<&str>) -> String {
    from_logic(&colors_logic::Error {
        error: "colors.format",
        hint: format!(
            "this module reads data formats 1 to {FORMAT}: a higher format needs a newer version of the module, a format below 1 is invalid"
        ),
        field: Some("format".into()),
        target: target.map(str::to_string),
    })
}

/// The scheme of an object view, `None` when the object is no scheme. `format` is read before
/// any other attribute: a format this module does not read is `colors.format`, whatever else the
/// object carries. Attributes that do not read as a scheme are `colors.kernel_answer`. Both name the
/// object's id as `target` (until the module checks what is stored, an object can carry them);
/// the values are validated where they are used, with the errors of the logic crate.
pub fn from_view(view: &Value) -> Result<Option<Stored>, String> {
    let Some(ty) = scheme_type(view) else {
        return Ok(None);
    };
    let target = view.get("id").and_then(Value::as_str);
    let bad = || {
        let mut params = Map::new();
        params.insert("function".into(), json!("get"));
        error("colors.kernel_answer", None, target, params)
    };
    let mut attrs = object_attributes(view);
    // whole numbers, also where they come as text: the conversion the hook reads them with
    for k in ["format", "edition", "length"] {
        if let Some(n) = attrs
            .get(k)
            .and_then(colors_logic::definition::whole_number)
        {
            attrs.insert(k.into(), json!(n));
        }
    }
    match attrs.get("format").and_then(Value::as_i64) {
        Some(f) if (1..=i64::from(FORMAT)).contains(&f) => {}
        Some(_) => return Err(format_error(target)),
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

/// The stored signal scheme `id`; another kind of object is `colors.params` naming `field`.
pub fn stored_signal<H: Host>(conn: &H, id: &str, field: &str) -> Result<Stored, String> {
    let s = stored(conn, id, field)?;
    if s.base().is_some() {
        return Err(params_error(field));
    }
    Ok(s)
}

/// A base scheme and its view, `None` when the object is another kind.
fn base_view<H: Host>(conn: &H, id: &str) -> Result<Option<(Value, Stored)>, String> {
    Ok(scheme_view(conn, id)?.filter(|(_, s)| s.base().is_some()))
}

/// A scheme of either kind and its view, `None` when the object is no scheme; an error of the
/// kernel (`object.not_found` for an object the identity may not read) passes unchanged.
pub fn scheme_view<H: Host>(conn: &H, id: &str) -> Result<Option<(Value, Stored)>, String> {
    let view = parse(&conn.get(id)?, "get")?;
    Ok(from_view(&view)?.map(|s| (view, s)))
}

/// The scheme that applies for a stored scheme (`view` and `scheme` of it), as
/// [`Editions::newest_of`] tells it; `room` is the id of `colors-builtin`.
pub fn newest_of<H: Host>(
    conn: &H,
    room: &str,
    view: &Value,
    scheme: Stored,
) -> Result<Stored, String> {
    Editions::new(conn, room).newest_of(view, scheme)
}

/// The id of the room `path` of the module, from `rooms()`.
pub fn room<H: Host>(conn: &H, path: &str) -> Result<String, String> {
    parse(&conn.rooms()?, "rooms")?
        .get(path)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| kernel_answer("rooms"))
}

/// The tenant's default base scheme, as far as the caller may read it:
///
/// 1. `colorScheme` of the tenant's configuration; a built-in edition there counts as the newest
///    built-in edition of its family.
/// 2. Without a configuration the caller can read, or without a readable base scheme as its
///    default: the newest built-in edition of `standard`.
///
/// A default the caller may not read is not named in the configuration's view, so the newest
/// `standard` takes its place. Built-in editions are told as `setup` tells them ([`edition_in`]):
/// a built-in scheme that is not frozen is no edition and counts as a custom scheme. `None` when
/// the caller can read none of them.
pub fn tenant_base<H: Host>(conn: &H) -> Result<Option<Stored>, String> {
    let builtin_room = room(conn, ROOM_BUILTIN)?;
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
        return newest_of(conn, &builtin_room, &view, base).map(Some);
    }
    match newest_edition(conn, &builtin_room, DEFAULT_FAMILY)? {
        Some(n) => Ok(base_view(conn, &n.id)?.map(|(_, b)| b)),
        None => Ok(None),
    }
}

/// The base scheme a signal scheme is checked and resolved with: the one named in `base` (read
/// with the caller's access), else the tenant's default; `colors.no_access` when the caller can
/// read none, naming `field: "base"`: a base scheme named there helps.
pub fn base_for_signal<H: Host>(conn: &H, base: Option<&str>) -> Result<Stored, String> {
    match base {
        Some(id) => stored_base(conn, id, "base"),
        None => tenant_base(conn)?
            .ok_or_else(|| error("colors.no_access", Some("base"), None, Map::new())),
    }
}
