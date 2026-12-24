//! The hook `checkChoice` on configurations and on the settings of a person (`hookOnly`,
//! `impersonates: ["system"]`): the tenant's choice names schemes of the right kind, and a person
//! chooses only what the tenant allows. It runs in phase `commit`, once per object at the end of an
//! order, on a read-only handle in the identity of the order, and writes nothing. For `colorScheme` of
//! the module's own configuration it runs once more in phase `transaction` ([`transaction`]).
//!
//! - **The module's own configuration** (`colors:Config`; on `create`, and on `link` and `unlink`
//!   at `colorScheme`, `allowed`, `signal` and `contrastScheme`): the whole end state counts,
//!   whichever event came first. `colorScheme` is a base scheme, every entry of `allowed` and
//!   `contrastScheme` (which may be missing) too, `signal` a signal scheme.
//! - **The configuration of any other module** (a subtype of `base:ModuleConfig`; on `link` and
//!   `unlink` at `colorScheme`): `colorScheme` is empty or a base scheme. Which one has no effect
//!   on the colors.
//! - **The settings of a person** (`colors:Settings`; on `link` at `scheme`): a scheme the order chose
//!   is the default or allowed, by the rule `resolve` applies ([`Tenant::chosen`]).
//!
//! The types of all events of the object decide which check runs. Settings outside a person's own
//! room apply to nobody, but an administrator can create them, also on a configuration: such an
//! object gets both checks when the order touched both sides.
//!
//! A refusal of a configuration is `colors.config_scheme`; `field` names the reference and `target`
//! the object it points to. A refusal of a person's choice is `colors.not_allowed`; `field` is
//! `scheme`, and `target` the default scheme, only if the person may read it.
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
//! Not seen here: a scheme that is deleted or loses its type `colors:BaseScheme` in an order that does
//! not link the configuration. The hook `validate` refuses the second ([`crate::validate`]).
//!
//! The settings are read with the hook's handle, which is the person's own: the system account does
//! not reach the room of a person. Only a scheme that the order linked and that is still linked at its
//! end is a new choice. The hook does not run for `mode`, `highContrast` or an `unlink`, so none of
//! them is ever refused for a choice made earlier, nor while the module waits for its lifecycle hook;
//! `resolve` ignores a choice that is no longer allowed.

use std::collections::BTreeSet;

use colors_logic::rules::{Kind, check_color_scheme, check_config, check_settings};
use serde_json::{Value, json};

use crate::error::{from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{params_error, parse};
use crate::resolve::{ALLOWED, Tenant, config_of, find_allowed};
use crate::setup::{CARRIER, CONFIG, PAGE};
use crate::validate::{PASSED, at_end, carries, changes, get, has_event};

/// The kernel's type every module's configuration extends.
pub const MODULE_CONFIG: &str = "base:ModuleConfig";

/// The type of a person's settings of this module.
pub const SETTINGS: &str = "colors:Settings";

const BASE_SCHEME: &str = "colors:BaseScheme";
const SIGNAL_SCHEME: &str = "colors:SignalScheme";
const COLOR_SCHEME: &str = "colorScheme";
/// The end of a person's settings that names the chosen scheme.
const CHOSEN: &str = "scheme";

/// The hook: `params` are the kernel's (`phase`, `on`, `type`, `id`, for a link `end` and `other`, and
/// `triggers`; in phase `transaction` the list `changed` in place of `on` and `id`).
pub fn check_choice<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let text = |name: &str| params.get(name).and_then(Value::as_str);
    if text("phase") == Some("transaction") {
        if text("type") != Some(CONFIG) {
            return Err(params_error("type"));
        }
        transaction(conn, params)?;
        return Ok(PASSED.into());
    }
    let id = text("id").ok_or_else(|| params_error("id"))?;
    if !matches!(text("type"), Some(CONFIG | MODULE_CONFIG | SETTINGS)) {
        return Err(params_error("type"));
    }
    if text("phase") != Some("commit") {
        return Err(params_error("phase"));
    }
    // one run answers for every event of the object, and only the first stands at the top level: an
    // object that is a configuration and settings at once gets both checks, in either order
    if has_event(params, "type", CONFIG) || has_event(params, "type", MODULE_CONFIG) {
        configuration(conn, id, params)?;
    }
    if has_event(params, "type", SETTINGS) {
        person(conn, id, params)?;
    }
    Ok(PASSED.into())
}

/// The end of a transaction: the `colorScheme` of the module's own configuration, linked in it, is a
/// base scheme then. Phase `commit` saw the state of its own request; the scheme may have lost its type
/// since, in this transaction or in an order that ended while it was open, or left the reach of the
/// system account. The other references need no second
/// look: the kernel holds a target whose type the reference declares.
///
/// The configurations of other modules get no second look: the kernel names no end in this phase, so
/// the hook would run for every link at any of them, and refuse them all while this module waits for
/// its lifecycle hook. What their `colorScheme` names has no effect on the colors.
///
/// `conn` is the module's system account, the only identity the kernel gives here. A configuration it
/// cannot read passes. A target it cannot read is missing in the view and looks like an empty
/// `colorScheme`; both are refused, as in phase `commit`, which asks for a default at every change of
/// the schemes. The refusal names the configuration alone ([`at_end`]).
fn transaction<H: Host>(conn: &H, params: &Value) -> Result<(), String> {
    for (id, _) in changes(params)? {
        let Some(view) = get(conn, id)? else {
            continue;
        };
        let named = targets(&view, COLOR_SCHEME);
        if named.is_empty() {
            return Err(at_end("colors.config_scheme", id));
        }
        for t in &named {
            if !get(conn, t)?.is_some_and(|v| carries(&v, BASE_SCHEME)) {
                return Err(at_end("colors.config_scheme", id));
            }
        }
    }
    Ok(())
}

/// A configuration on the end state of the order.
fn configuration<H: Host>(conn: &H, id: &str, params: &Value) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let (view, reader) = match get(&sys, id)? {
        Some(view) => (view, &sys),
        None => match get(conn, id)? {
            Some(view) => (view, conn),
            // gone from the end state: deleted later in the same order
            None => return Ok(()),
        },
    };
    // the types at the end of the order decide, not the event; a view names a type as soon as its
    // reader may read one part of it, `base:ModuleConfig` here, and references with it
    if carries(&view, CONFIG) {
        own_config(&sys, reader, &view, params)
    } else {
        other_config(&sys, &view, params)
    }
}

/// The settings of a person on the end state of the order: a scheme it newly names is one the person
/// may choose. Settings that are gone, or that the handle cannot read, name none.
fn person<H: Host>(conn: &H, id: &str, params: &Value) -> Result<(), String> {
    let Some(view) = get(conn, id)? else {
        return Ok(());
    };
    // the manifest binds no hook to `unlink` here, so only the end state tells a link taken off again
    let named = targets(&view, CHOSEN);
    let mut chosen = linked(params, CHOSEN);
    chosen.retain(|x| named.contains(x));
    if chosen.is_empty() {
        return Ok(());
    }
    let sys = conn.impersonate(CARRIER)?;
    let mut tenant = Tenant::of(&sys)?;
    for x in &chosen {
        if tenant.chosen(x)?.is_none() {
            // named only to who may read it: the error tells nothing the person cannot see
            let default = tenant.default()?.id;
            let readable = matches!(get(conn, &default), Ok(Some(_)));
            return check_settings(false, readable.then_some(default.as_str()))
                .map_err(|e| from_logic(&e));
        }
    }
    Ok(())
}

/// The objects a view names at `end`.
fn targets(view: &Value, end: &str) -> Vec<String> {
    view.pointer(&format!("/references/{end}"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect()
}

/// The objects the order linked at `end` of the object and, as far as its events tell (the hook has
/// to be bound to `unlink` too), did not unlink again.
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
    let mut named = targets(view, COLOR_SCHEME);
    add(&mut named, linked(params, COLOR_SCHEME));
    for t in &named {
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
