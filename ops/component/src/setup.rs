//! The lifecycle hook `setup`, on `activate` and `upgrade`: the tenant gets the built-in schemes
//! of the package and, if it has none, its configuration.
//!
//! - An edition of a built-in scheme is an object of `colors:Scheme` with `builtin: true` that is
//!   frozen, lies in `colors-builtin` and was created by the module's system account
//!   ([`edition_in`]; the kernel records who created an object, `created_by` of its view, and
//!   nobody can change it). The kernel names an object's rooms in a
//!   view only to a caller who may read the room itself, which the carrier and the module's
//!   persons may not; then the room is told by the right `history`, which the module's profiles
//!   grant on schemes in `colors-builtin` only (`may(id, "history")`). As long as no other right
//!   grants `history` on schemes in `colors` to such a caller, an object in `colors` never counts,
//!   whatever its key, family, `builtin` or freezing. The search pages through all objects with
//!   `builtin: true`. An edition without a readable `key`, `family` or `edition` stops the run
//!   with `colors.kernel_answer`; two editions with the same key or the same family and edition,
//!   or one whose key is not `<family>-<edition>`, stop it with `colors.builtin_conflict`.
//!   Contradictory data never leads to a second object.
//! - Per family the newest edition of the package is created when the tenant has no edition of
//!   that family or only older ones. It supersedes the newest edition the tenant had (none in a
//!   fresh tenant); editions in between are not created. Each new edition is frozen in the same
//!   order. An existing scheme is never written: no update, no link at its own ends, no freeze.
//!   If another built-in object already holds the key of the new edition, the edition is not
//!   created and the answer names it under `skipped`. The same holds for any object in
//!   `colors-builtin` with that key that the system account did not create (moved there, or made
//!   before the hook `validate`), whatever its `builtin`: it is no edition, but its key is taken
//!   (`@uniqueIn("room")`), so the edition is not created, the family keeps its newest edition,
//!   and the answer names the object under `foreign`. `foreign` also names every other object in
//!   `colors-builtin` with `builtin: true` that the system account did not create: it holds no key
//!   `setup` needs, but nothing else reports it.
//! - `setup` sees what the system account sees. An object hidden from it (`hide`; the account holds
//!   no such right) still holds its key: `setup` then plans the edition, and the kernel refuses the
//!   order at its end with `integrity.not_unique`.
//! - Without a live `colors:Config` it creates one: default `standard`, allowed `office` and
//!   `contrast`, signal `signal-standard`, contrast scheme `contrast`, each the newest edition in
//!   the tenant after this run. If one of them has no edition, it refuses with
//!   `colors.builtin_missing` rather than create a configuration with a reference missing. An
//!   existing configuration is left as it is.
//! - A configuration outside the room `colors` (moved there, or made before the hook `checkChoice`
//!   looked at the room) is not the one `resolve` reads, but holds the one place the kernel has: a
//!   second one would be `config.exists` and keep the module held in the tenant. `setup` leaves it
//!   alone, creates none and names it under `configElsewhere`. It finds it by the part
//!   `base:ModuleConfig`, which the system account reads in every room below the root; one that is
//!   hidden, or lies in a park room or a person's own, it cannot see.
//!
//! Everything happens as the module's carrier and in one `order` call; a run that finds nothing
//! to do writes nothing. Running it twice has the effect of running it once.

use std::collections::BTreeMap;

use colors_logic::Scheme;
use serde_json::{Map, Value, json};

use crate::choice::MODULE_CONFIG;
use crate::error::{error, kernel_answer};
use crate::host::Host;
use crate::validate::carries;

/// The module's carrier, as `impersonate` takes it.
pub const CARRIER: &str = "system";
/// Rooms of the module, as `rooms()` names them.
pub const ROOM_CUSTOM: &str = "colors";
pub const ROOM_BUILTIN: &str = "colors-builtin";
/// Types and references.
pub const SCHEME: &str = "colors:Scheme";
pub const CONFIG: &str = "colors:Config";
pub const LINK_SUPERSEDES: &str = "colors:Scheme.supersedes";
pub const LINK_COLOR_SCHEME: &str = "base:ModuleConfig.colorScheme";
pub const LINK_ALLOWED: &str = "colors:Config.allowed";
pub const LINK_SIGNAL: &str = "colors:Config.signal";
pub const LINK_CONTRAST: &str = "colors:Config.contrastScheme";
/// Objects per page of a query, and links per page of `ends`: the kernel's most for both. The search
/// in `allowed` moves on by this number of links, and `ends` does not tell how many it read: a kernel
/// that cut a page shorter would make it skip links (a permission is then missed, never invented).
/// Check it against the kernel when `minKernel` goes up.
pub const PAGE: u32 = 500;

/// The tenant's configuration from the factory: per reference the family whose newest edition it
/// names, in the order the links are made.
pub const DEFAULTS: [(&str, &str); 5] = [
    (LINK_COLOR_SCHEME, "standard"),
    (LINK_ALLOWED, "office"),
    (LINK_ALLOWED, "contrast"),
    (LINK_SIGNAL, "signal-standard"),
    (LINK_CONTRAST, "contrast"),
];

/// Why an edition of the package was not created.
pub const KEY_TAKEN: &str = "key taken";

/// Why an object in `colors-builtin` is foreign: the system account did not create it.
pub const NOT_THE_MODULES: &str = "not created by the module";

/// A built-in scheme that lives in the tenant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edition {
    pub id: String,
    pub key: String,
    pub family: String,
    pub edition: u64,
    pub frozen: bool,
}

/// What a run does: the editions of the package to create, each with the id of the edition it
/// supersedes; per family the newest edition after the run (an id, or the local name of a scheme
/// created in this run); and the editions not created because their key is taken.
#[derive(Debug, PartialEq)]
pub struct Plan<'a> {
    pub create: Vec<(&'a Scheme, Option<String>)>,
    pub newest: BTreeMap<String, String>,
    pub skipped: Vec<String>,
}

/// The edition of a scheme of the package.
fn edition_of(s: &Scheme) -> u64 {
    u64::from(match s {
        Scheme::Base(b) => b.edition,
        Scheme::Signal(g) => g.edition,
    })
}

/// The local name of a scheme created in this run.
pub fn local_name(s: &Scheme) -> String {
    format!("new-{}", s.key())
}

/// The plan of a run, from the package and the built-in schemes the tenant holds.
pub fn plan<'a>(package: &'a [Scheme], tenant: &[Edition]) -> Plan<'a> {
    let mut families: Vec<&str> = Vec::new();
    for s in package {
        if !families.contains(&s.family()) {
            families.push(s.family());
        }
    }
    let editions: Vec<&Edition> = tenant.iter().filter(|e| e.frozen).collect();
    let mut plan = Plan {
        create: Vec::new(),
        newest: BTreeMap::new(),
        skipped: Vec::new(),
    };
    for family in families {
        let Some(offered) = package
            .iter()
            .filter(|s| s.family() == family)
            .max_by_key(|s| edition_of(s))
        else {
            continue;
        };
        let held = editions
            .iter()
            .filter(|e| e.family == family)
            .max_by_key(|e| e.edition);
        if let Some(h) = held {
            plan.newest.insert(family.to_string(), h.id.clone());
            if h.edition >= edition_of(offered) {
                continue;
            }
        }
        if tenant.iter().any(|e| e.key == offered.key()) {
            plan.skipped.push(offered.key().to_string());
            continue;
        }
        plan.newest.insert(family.to_string(), local_name(offered));
        plan.create.push((offered, held.map(|h| h.id.clone())));
    }
    plan
}

/// The operations of the order that carries out a plan; `config` is the id of the room `colors`
/// and the links of a new configuration, when the tenant has none yet.
pub fn operations(
    plan: &Plan,
    builtin_room: &str,
    config: Option<(&str, &[(&str, String)])>,
) -> Vec<Value> {
    let mut ops = Vec::new();
    for (scheme, supersedes) in &plan.create {
        let name = local_name(scheme);
        let (ty, attrs) = attributes(scheme);
        ops.push(
            json!({ "op": "create", "ref": name, "room": builtin_room, "types": { ty: attrs } }),
        );
        if let Some(previous) = supersedes {
            ops.push(
                json!({ "op": "link", "reference": LINK_SUPERSEDES, "from": name, "to": previous }),
            );
        }
        ops.push(json!({ "op": "freeze", "id": name }));
    }
    if let Some((room, links)) = config {
        ops.push(json!({ "op": "create", "ref": "config", "room": room, "types": { CONFIG: {} } }));
        for (reference, target) in links {
            ops.push(
                json!({ "op": "link", "reference": reference, "from": "config", "to": target }),
            );
        }
    }
    ops
}

/// The links of a new configuration, or `colors.builtin_missing` naming the first reference
/// that has no edition to point to.
pub fn config_links(plan: &Plan) -> Result<Vec<(&'static str, String)>, String> {
    DEFAULTS
        .iter()
        .map(|(reference, family)| match plan.newest.get(*family) {
            Some(target) => Ok((*reference, target.clone())),
            None => {
                let field = reference.rsplit('.').next().unwrap_or(reference);
                let mut params = Map::new();
                params.insert("family".into(), json!(family));
                Err(error("colors.builtin_missing", Some(field), None, params))
            }
        })
        .collect()
}

/// The explicit type and the attributes of a scheme of the package, as an order creates it. The
/// references `origin` and `supersedes` are links, not attributes.
pub fn attributes(scheme: &Scheme) -> (String, Value) {
    let mut v = serde_json::to_value(scheme).unwrap_or(Value::Null);
    let ty = v
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if let Some(m) = v.as_object_mut() {
        for k in ["type", "origin", "supersedes"] {
            m.remove(k);
        }
    }
    (ty, v)
}

/// The attributes of an object as `get` and `query` show it, over all its readable parts (the
/// kernel keeps each attribute with the type that declares it: `key` lies in `colors:Scheme`).
pub fn object_attributes(view: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    for part in view
        .get("parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(attrs) = part.get("attributes").and_then(Value::as_object) {
            for (k, v) in attrs {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

/// Whether the object of `view` lies in the room `room` (the id of `colors-builtin`): by the rooms
/// the view names, else, for a caller the kernel names no rooms to, by `may(id, "history")`. The
/// module's profiles grant `history` on schemes only in `colors-builtin`, so for the carrier and
/// the module's persons it holds exactly there, without a right on rooms.
pub fn lies_in<H: Host>(conn: &H, view: &Value, room: &str) -> Result<bool, String> {
    let rooms: Vec<&str> = view
        .get("rooms")
        .and_then(Value::as_array)
        .map(|rs| rs.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if !rooms.is_empty() {
        return Ok(rooms.contains(&room));
    }
    match view.get("id").and_then(Value::as_str) {
        Some(id) => conn.may(id, "history", None),
        None => Ok(false),
    }
}

/// A built-in object of the tenant in `colors-builtin` (`room` is its id) from its view, or
/// `None` when it is none:
///
/// - not `builtin: true`, or not in `colors-builtin` ([`lies_in`]): `None`;
/// - with `carrier` given (the account of the module's system account, `me()` of the handle
///   `impersonate("system")` gives): created by another account (`created_by` of the view), or
///   without a creator: `None`. An object someone else marked and placed there never counts.
///   Without `carrier` (the operations in a person's identity, which cannot tell the system
///   account) this test is left out;
/// - frozen: an edition (`frozen: true`);
/// - not frozen: a built-in object that is no edition (`frozen: false`), which `setup` names
///   under `unfrozen`.
///
/// `colors.kernel_answer` when an object it returns lacks a readable `key`, `family` or `edition`.
pub fn edition_in<H: Host>(
    conn: &H,
    view: &Value,
    room: &str,
    carrier: Option<&str>,
) -> Result<Option<Edition>, String> {
    let attrs = object_attributes(view);
    if attrs.get("builtin").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    if let Some(c) = carrier
        && created_by(view) != Some(c)
    {
        return Ok(None);
    }
    if !lies_in(conn, view, room)? {
        return Ok(None);
    }
    let frozen = view.get("frozen").and_then(Value::as_bool) == Some(true);
    let edition = edition_number(&attrs);
    let text = |k: &str| attrs.get(k).and_then(Value::as_str).map(str::to_string);
    let id = view.get("id").and_then(Value::as_str).map(str::to_string);
    match (id, text("key"), text("family"), edition) {
        (Some(id), Some(key), Some(family), Some(edition)) => Ok(Some(Edition {
            id,
            key,
            family,
            edition,
            frozen,
        })),
        _ => Err(kernel_answer("query")),
    }
}

/// The account that created the object of `view` (`created_by`), if the view names one.
pub fn created_by(view: &Value) -> Option<&str> {
    view.get("created_by").and_then(Value::as_str)
}

/// The attribute `edition` of a scheme, as a number or, as a fallback, a string of digits
/// ([`colors_logic::definition::whole_number`], the one conversion of stored whole numbers).
pub fn edition_number(attrs: &Map<String, Value>) -> Option<u64> {
    attrs
        .get("edition")
        .and_then(colors_logic::definition::whole_number)
        .and_then(|n| u64::try_from(n).ok())
}

/// `colors.builtin_conflict` when the editions contradict each other: a key twice, a family and
/// edition twice, or a key that is not `<family>-<edition>`.
pub fn consistent(tenant: &[Edition]) -> Result<(), String> {
    let editions: Vec<&Edition> = tenant.iter().filter(|e| e.frozen).collect();
    for (i, e) in editions.iter().enumerate() {
        let twice = editions[..i]
            .iter()
            .any(|o| o.key == e.key || (o.family == e.family && o.edition == e.edition));
        if twice || e.key != format!("{}-{}", e.family, e.edition) {
            let mut params = Map::new();
            params.insert("key".into(), json!(e.key));
            params.insert("id".into(), json!(e.id));
            return Err(error("colors.builtin_conflict", None, None, params));
        }
    }
    Ok(())
}

fn parse(text: &str, function: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|_| kernel_answer(function))
}

/// The objects in `colors-builtin` (`room`) that hold the key of an edition the plan would create,
/// asked for per key; such a key is taken. An object the system account cannot see (hidden) is
/// missing here, and the kernel refuses the order then. Answers `(key, id, created by the system account)`.
fn holders<H: Host>(
    sys: &H,
    room: &str,
    carrier: &str,
    plan: &Plan,
) -> Result<Vec<(String, String, bool)>, String> {
    let mut out = Vec::new();
    for (s, _) in &plan.create {
        // no escaping: the keys come from the package, whose schemes follow the key pattern; the
        // kernel reads `'` and `\` in a filter as syntax, so a key from a request must not come here
        let filter = json!({ "where": format!("key = '{}'", s.key()), "limit": PAGE });
        let page = parse(&sys.query(SCHEME, &filter.to_string())?, "query")?;
        let items = page
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(|| kernel_answer("query"))?;
        for v in items {
            if lies_in(sys, v, room)? {
                let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
                out.push((
                    s.key().to_string(),
                    id.to_string(),
                    created_by(v) == Some(carrier),
                ));
            }
        }
    }
    Ok(out)
}

/// Takes the editions whose key is held out of the plan: they go to `skipped`, and their family
/// keeps the newest edition it had (none in a fresh tenant).
fn drop_taken(plan: &mut Plan, taken: &[String]) {
    let mut keep = Vec::new();
    for (s, held) in std::mem::take(&mut plan.create) {
        if taken.iter().any(|k| k == s.key()) {
            match &held {
                Some(h) => plan.newest.insert(s.family().to_string(), h.clone()),
                None => plan.newest.remove(s.family()),
            };
            plan.skipped.push(s.key().to_string());
        } else {
            keep.push((s, held));
        }
    }
    plan.create = keep;
}

/// The key and the id of an object in `colors-builtin` that the system account did not create.
type Foreign = (String, String);

/// All built-in objects of the tenant that [`edition_in`] returns, page by page, and the
/// objects with `builtin: true` in `room` that another account than `carrier` created.
fn builtins<H: Host>(
    sys: &H,
    room: &str,
    carrier: &str,
) -> Result<(Vec<Edition>, Vec<Foreign>), String> {
    let mut out = Vec::new();
    let mut foreign = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let mut filter = json!({ "where": "builtin = true", "limit": PAGE });
        if let Some(a) = &after {
            filter["after"] = json!(a);
        }
        let page = parse(&sys.query(SCHEME, &filter.to_string())?, "query")?;
        let items = page
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(|| kernel_answer("query"))?;
        for v in items {
            if let Some(e) = edition_in(sys, v, room, Some(carrier))? {
                out.push(e);
            } else if created_by(v) != Some(carrier) && lies_in(sys, v, room)? {
                let attrs = object_attributes(v);
                let text =
                    |x: Option<&Value>| x.and_then(Value::as_str).unwrap_or_default().to_string();
                foreign.push((text(attrs.get("key")), text(v.get("id"))));
            }
        }
        match page.get("next") {
            None | Some(Value::Null) => return Ok((out, foreign)),
            Some(Value::String(n)) if after.as_deref() != Some(n) && !items.is_empty() => {
                after = Some(n.clone());
            }
            _ => return Err(kernel_answer("query")),
        }
    }
}

/// The configuration of this module among those of all modules, for a tenant with none in the room
/// `colors`: the system account reads the part `base:ModuleConfig` of each, and with it the types.
fn config_elsewhere<H: Host>(sys: &H) -> Result<Option<String>, String> {
    let bad = || kernel_answer("query");
    let mut after: Option<String> = None;
    loop {
        let mut filter = json!({ "limit": PAGE });
        if let Some(a) = &after {
            filter["after"] = json!(a);
        }
        let page = parse(&sys.query(MODULE_CONFIG, &filter.to_string())?, "query")?;
        let items = page
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(bad)?;
        if let Some(v) = items.iter().find(|v| carries(v, CONFIG)) {
            let id = v.get("id").and_then(Value::as_str).ok_or_else(bad)?;
            return Ok(Some(id.to_string()));
        }
        match page.get("next") {
            None | Some(Value::Null) => return Ok(None),
            Some(Value::String(n)) if after.as_deref() != Some(n) => after = Some(n.clone()),
            _ => return Err(bad()),
        }
    }
}

/// The hook: `params` are the kernel's (`on`, `module`, `version` or `from` and `to`), `package`
/// the built-in schemes the package carries. Answers
/// `{"created": [keys], "skipped": [{"key", "reason"}], "unfrozen": [keys], "config": bool}`, and
/// `foreign: [{"key", "id", "reason"}]` when objects in `colors-builtin` that the system account did
/// not create carry `builtin: true` or hold the key of an edition to create, and
/// `configElsewhere: id` when the configuration lies outside the room `colors`.
pub fn setup<H: Host>(conn: &H, params: &Value, package: &[Scheme]) -> Result<String, String> {
    let on = params.get("on").and_then(Value::as_str).unwrap_or_default();
    if on != "activate" && on != "upgrade" {
        return Err(error(
            "colors.lifecycle_event",
            Some("on"),
            None,
            Map::new(),
        ));
    }
    let sys = conn.impersonate(CARRIER)?;
    let rooms = parse(&sys.rooms()?, "rooms")?;
    let room = |path: &str| {
        rooms
            .get(path)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| kernel_answer("rooms"))
    };
    let builtin_room = room(ROOM_BUILTIN)?;
    let custom_room = room(ROOM_CUSTOM)?;

    let carrier = sys.me();
    let (tenant, mut others) = builtins(&sys, &builtin_room, &carrier)?;
    consistent(&tenant)?;
    let mut plan = plan(package, &tenant);
    let held = holders(&sys, &builtin_room, &carrier, &plan)?;
    let taken: Vec<String> = held.iter().map(|h| h.0.clone()).collect();
    drop_taken(&mut plan, &taken);
    for (key, id, _) in held.into_iter().filter(|h| !h.2) {
        if !others.iter().any(|(_, o)| *o == id) {
            others.push((key, id));
        }
    }
    let foreign: Vec<Value> = others
        .iter()
        .map(|(k, id)| json!({ "key": k, "id": id, "reason": NOT_THE_MODULES }))
        .collect();

    let configs = parse(
        &sys.query(CONFIG, &json!({ "limit": 1 }).to_string())?,
        "query",
    )?;
    let has_config = !configs
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| kernel_answer("query"))?
        .is_empty();
    let elsewhere = if has_config {
        None
    } else {
        config_elsewhere(&sys)?
    };
    let create_config = !has_config && elsewhere.is_none();
    let links = if !create_config {
        None
    } else {
        Some(config_links(&plan)?)
    };

    let ops = operations(
        &plan,
        &builtin_room,
        links.as_deref().map(|l| (custom_room.as_str(), l)),
    );
    if !ops.is_empty() {
        sys.order(&Value::Array(ops).to_string())?;
    }
    let created: Vec<&str> = plan.create.iter().map(|(s, _)| s.key()).collect();
    let skipped: Vec<Value> = plan
        .skipped
        .iter()
        .map(|k| json!({ "key": k, "reason": KEY_TAKEN }))
        .collect();
    let unfrozen: Vec<&str> = tenant
        .iter()
        .filter(|e| !e.frozen)
        .map(|e| e.key.as_str())
        .collect();
    let mut out = json!({
        "created": created, "skipped": skipped, "unfrozen": unfrozen, "config": create_config,
    });
    if let Some(id) = elsewhere {
        out["configElsewhere"] = json!(id);
    }
    if !foreign.is_empty() {
        out["foreign"] = json!(foreign);
    }
    #[cfg(feature = "test-package")]
    {
        out["testPackage"] = json!(true);
    }
    Ok(out.to_string())
}
