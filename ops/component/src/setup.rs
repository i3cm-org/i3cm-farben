//! The lifecycle hook `setup`, on `activate` and `upgrade`: the tenant gets the built-in schemes
//! of the package and, if it has none, its configuration.
//!
//! - Built-in schemes are looked for only in the room `colors-builtin` and only among objects with
//!   `builtin: true`; a custom scheme in `colors` never counts, whatever its key or family.
//! - Per family the newest edition of the package is created when the tenant has no edition of
//!   that family or only older ones. It supersedes the newest edition the tenant had (none in a
//!   fresh tenant); editions in between are not created. Each new edition is frozen in the same
//!   order. An existing scheme is never written: no update, no link at its own ends, no freeze.
//! - Without a live `colors:Config` it creates one: default `standard`, allowed `office` and
//!   `contrast`, signal `signal-standard`, contrast scheme `contrast`, each the newest edition in
//!   the tenant after this run. An existing configuration is left as it is.
//!
//! Everything happens as the module's carrier and in one `order` call; a run that finds nothing
//! to do writes nothing. Running it twice has the effect of running it once.

use std::collections::BTreeMap;

use colors_logic::Scheme;
use serde_json::{Map, Value, json};

use crate::error::{error, kernel_answer};
use crate::host::Host;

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

/// The tenant's configuration from the factory: per reference the family whose newest edition it
/// names, in the order the links are made.
pub const DEFAULTS: [(&str, &str); 5] = [
    (LINK_COLOR_SCHEME, "standard"),
    (LINK_ALLOWED, "office"),
    (LINK_ALLOWED, "contrast"),
    (LINK_SIGNAL, "signal-standard"),
    (LINK_CONTRAST, "contrast"),
];

/// A built-in scheme that lives in the tenant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edition {
    pub id: String,
    pub key: String,
    pub family: String,
    pub edition: u64,
}

/// What a run does: the editions of the package to create, each with the id of the edition it
/// supersedes, and per family the newest edition after the run (an id, or the local name of a
/// scheme created in this run).
#[derive(Debug, PartialEq)]
pub struct Plan<'a> {
    pub create: Vec<(&'a Scheme, Option<String>)>,
    pub newest: BTreeMap<String, String>,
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
    let mut create = Vec::new();
    let mut newest = BTreeMap::new();
    for family in families {
        let Some(offered) = package
            .iter()
            .filter(|s| s.family() == family)
            .max_by_key(|s| edition_of(s))
        else {
            continue;
        };
        let held = tenant
            .iter()
            .filter(|e| e.family == family)
            .max_by_key(|e| e.edition);
        let taken = tenant.iter().any(|e| e.key == offered.key());
        match held {
            Some(h) if h.edition >= edition_of(offered) || taken => {
                newest.insert(family.to_string(), h.id.clone());
            }
            _ if taken => {}
            _ => {
                newest.insert(family.to_string(), local_name(offered));
                create.push((offered, held.map(|h| h.id.clone())));
            }
        }
    }
    Plan { create, newest }
}

/// The operations of the order that carries out a plan; `config` is the id of the room `colors`
/// when the tenant has no configuration yet.
pub fn operations(plan: &Plan, builtin_room: &str, config: Option<&str>) -> Vec<Value> {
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
    if let Some(room) = config {
        ops.push(json!({ "op": "create", "ref": "config", "room": room, "types": { CONFIG: {} } }));
        for (reference, family) in DEFAULTS {
            if let Some(target) = plan.newest.get(family) {
                ops.push(
                    json!({ "op": "link", "reference": reference, "from": "config", "to": target }),
                );
            }
        }
    }
    ops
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

/// A built-in scheme of the tenant from its view, if it lies in `room`.
pub fn edition_in(view: &Value, room: &str) -> Option<Edition> {
    let in_room = view
        .get("rooms")
        .and_then(Value::as_array)
        .is_some_and(|rs| rs.iter().any(|r| r.as_str() == Some(room)));
    if !in_room {
        return None;
    }
    let attrs = object_attributes(view);
    if attrs.get("builtin").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let edition = match attrs.get("edition")? {
        Value::Number(n) => n.as_u64()?,
        Value::String(s) => s.parse().ok()?,
        _ => return None,
    };
    Some(Edition {
        id: view.get("id")?.as_str()?.to_string(),
        key: attrs.get("key")?.as_str()?.to_string(),
        family: attrs.get("family")?.as_str()?.to_string(),
        edition,
    })
}

fn parse(text: &str, function: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|_| kernel_answer(function))
}

/// The hook: `params` are the kernel's (`on`, `module`, `version` or `from` and `to`), `package`
/// the built-in schemes the package carries. Answers `{"created": [keys], "config": bool}`.
pub fn setup<H: Host>(conn: &H, params: &Value, package: &[Scheme]) -> Result<String, String> {
    let on = params.get("on").and_then(Value::as_str).unwrap_or_default();
    if on != "activate" && on != "upgrade" {
        return Err(error(
            "colors.lifecycle_event",
            "setup runs only as the hook of activate and upgrade; nothing to do",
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

    let found = parse(
        &sys.query(
            SCHEME,
            &json!({ "equals": { "builtin": true } }).to_string(),
        )?,
        "query",
    )?;
    let tenant: Vec<Edition> = found
        .as_array()
        .ok_or_else(|| kernel_answer("query"))?
        .iter()
        .filter_map(|v| edition_in(v, &builtin_room))
        .collect();
    let plan = plan(package, &tenant);

    let configs = parse(
        &sys.query(CONFIG, &json!({ "limit": 1 }).to_string())?,
        "query",
    )?;
    let has_config = !configs
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| kernel_answer("query"))?
        .is_empty();

    let ops = operations(
        &plan,
        &builtin_room,
        (!has_config).then_some(custom_room.as_str()),
    );
    if !ops.is_empty() {
        sys.order(&Value::Array(ops).to_string())?;
    }
    let created: Vec<&str> = plan.create.iter().map(|(s, _)| s.key()).collect();
    Ok(json!({ "created": created, "config": !has_config }).to_string())
}
