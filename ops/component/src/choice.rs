//! The hook `checkChoice` on configurations (`hookOnly`, `impersonates: ["system"]`): the tenant's
//! choice names schemes of the right kind. It runs in phase `commit`, once per configuration at the
//! end of an order, on a read-only handle in the identity of the order, and writes nothing.
//!
//! - **The module's own configuration** (`colors:Config`; on `create`, and on `link` and `unlink`
//!   at `colorScheme`, `allowed`, `signal` and `contrastScheme`): the whole end state counts,
//!   whichever event came first. `colorScheme` is a base scheme, every entry of `allowed` and
//!   `contrastScheme` (which may be missing) too, `signal` a signal scheme.
//! - **The configuration of any other module** (a subtype of `base:ModuleConfig`; on `link` and
//!   `unlink` at `colorScheme`): `colorScheme` is empty or a base scheme. Which one has no effect
//!   on the colors.
//!
//! Every refusal is `colors.config_scheme`; `field` names the reference and `target` the object it
//! points to.
//!
//! Configuration and schemes are read as the module's system account, which decides what counts as a
//! scheme: it reads the schemes in the module's two rooms. Its profile also reads the part
//! `base:ModuleConfig` of every configuration below the root, and with it the types and references of
//! the configuration. The writer could read them nearly always (a link needs `write`, which covers
//! reading); the right is for an order that creates a configuration with `create` alone, which would
//! otherwise look deleted and pass. A configuration the system account cannot read (in a module's
//! park room) is read with the hook's handle.
//!
//! A view names only targets its reader may read, so a `colorScheme` that points to an object
//! elsewhere would look like an empty one. The events of the order name the target of each link,
//! though: a target the order linked and did not unlink again counts as named, and one the system
//! account cannot read (also a hidden one) is no scheme.
//!
//! Not seen here: a scheme that is deleted or loses its type `colors:BaseScheme` while a
//! configuration names it. Neither is an event of the configuration.
//!
//! The choice of a person (`colors:Settings`) is not checked here; `resolve` ignores a scheme that is
//! not allowed.

use std::collections::BTreeSet;

use colors_logic::rules::{Kind, check_color_scheme, check_config};
use serde_json::{Value, json};

use crate::error::{from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{params_error, parse};
use crate::resolve::{ALLOWED, config_of, find_allowed};
use crate::setup::{CARRIER, CONFIG, PAGE};
use crate::validate::{PASSED, carries, get};

/// The kernel's type every module's configuration extends.
pub const MODULE_CONFIG: &str = "base:ModuleConfig";

const BASE_SCHEME: &str = "colors:BaseScheme";
const SIGNAL_SCHEME: &str = "colors:SignalScheme";
const COLOR_SCHEME: &str = "colorScheme";

/// The hook: `params` are the kernel's (`phase`, `on`, `type`, `id`, for a link `end` and `other`, and
/// `triggers`).
pub fn check_choice<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let text = |name: &str| params.get(name).and_then(Value::as_str);
    let id = text("id").ok_or_else(|| params_error("id"))?;
    if !matches!(text("type"), Some(CONFIG | MODULE_CONFIG)) {
        return Err(params_error("type"));
    }
    if text("phase") != Some("commit") {
        return Err(params_error("phase"));
    }
    let sys = conn.impersonate(CARRIER)?;
    let (view, reader) = match get(&sys, id)? {
        Some(view) => (view, &sys),
        None => match get(conn, id)? {
            Some(view) => (view, conn),
            // gone from the end state: deleted later in the same order
            None => return Ok(PASSED.into()),
        },
    };
    // the types at the end of the order decide, not the event; a view names a type as soon as its
    // reader may read one part of it, `base:ModuleConfig` here, and references with it
    if carries(&view, CONFIG) {
        own_config(&sys, reader, &view, params)?;
    } else {
        other_config(&sys, &view, params)?;
    }
    Ok(PASSED.into())
}

/// The objects the order linked at `end` of the configuration and did not unlink again.
fn linked(params: &Value, end: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let events = params.get("triggers").and_then(Value::as_array);
    for e in events.into_iter().flatten() {
        let text = |name: &str| e.get(name).and_then(Value::as_str);
        let (Some(on), Some(other)) = (text("on"), text("other")) else {
            continue;
        };
        if text("end") != Some(end) {
            continue;
        }
        out.retain(|x| x != other);
        if on == "link" {
            out.push(other.to_string());
        }
    }
    out
}

/// The configuration of this module on the end state of the order; `reader` is the handle that
/// answered `view`.
fn own_config<H: Host>(sys: &H, reader: &H, view: &Value, params: &Value) -> Result<(), String> {
    let config = config_of(view, "get")?;
    let mut choice = config.choice;
    if config.truncated {
        let mut rest = Vec::new();
        find_allowed(reader, &config.id, choice.allowed.len(), |x| {
            rest.push(x.to_string());
            false
        })?;
        add(&mut choice.allowed, rest);
    }
    add(&mut choice.allowed, linked(params, ALLOWED));
    let or_linked = |named: &mut Option<String>, end: &str| {
        if named.is_none() {
            *named = linked(params, end).pop();
        }
    };
    or_linked(&mut choice.color_scheme, COLOR_SCHEME);
    or_linked(&mut choice.signal, "signal");
    or_linked(&mut choice.contrast_scheme, "contrastScheme");
    // both kinds as lists of ids: `allowed` can be long, and one query answers for many entries
    let base = ids_of(sys, BASE_SCHEME)?;
    let signal = ids_of(sys, SIGNAL_SCHEME)?;
    check_config(&choice, |x| {
        if base.contains(x) {
            Kind::Base
        } else if signal.contains(x) {
            Kind::Signal
        } else {
            Kind::Other
        }
    })
    .map_err(|e| from_logic(&e))
}

/// Appends the ids `list` lacks.
fn add(list: &mut Vec<String>, more: Vec<String>) {
    for x in more {
        if !list.contains(&x) {
            list.push(x);
        }
    }
}

/// The configuration of another module on the end state of the order: only `colorScheme`.
fn other_config<H: Host>(sys: &H, view: &Value, params: &Value) -> Result<(), String> {
    let mut targets: Vec<String> = view
        .pointer(&format!("/references/{COLOR_SCHEME}"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect();
    add(&mut targets, linked(params, COLOR_SCHEME));
    for t in &targets {
        let kind = match get(sys, t)? {
            Some(v) if carries(&v, BASE_SCHEME) => Kind::Base,
            _ => Kind::Other,
        };
        check_color_scheme(t, kind).map_err(|e| from_logic(&e))?;
    }
    Ok(())
}

/// The ids of the objects of type `ty` the handle may read, page by page.
fn ids_of<H: Host>(h: &H, ty: &str) -> Result<BTreeSet<String>, String> {
    let bad = || kernel_answer("query");
    let mut out = BTreeSet::new();
    let mut after: Option<String> = None;
    loop {
        let mut filter = json!({ "limit": PAGE });
        if let Some(a) = &after {
            filter["after"] = json!(a);
        }
        let page = parse(&h.query(ty, &filter.to_string())?, "query")?;
        let items = page
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(bad)?;
        for v in items {
            let id = v.get("id").and_then(Value::as_str).ok_or_else(bad)?;
            out.insert(id.to_string());
        }
        match page.get("next") {
            None | Some(Value::Null) => return Ok(out),
            Some(Value::String(n)) if after.as_deref() != Some(n) => after = Some(n.clone()),
            _ => return Err(bad()),
        }
    }
}
