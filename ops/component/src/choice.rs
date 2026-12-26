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
//!   It comes into being in the room `colors` only, where the module looks for it: a `create` or an
//!   attached type anywhere else is `colors.config_room`, with the object as `target`.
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
//! A scheme an order newly names is also one `resolve` can compute with ([`usable`]): what `resolve` would
//! take for it, the newest edition for a built-in one, is read and validated by the same code, and
//! refused as `colors.scheme_unusable` otherwise. A reference that was there before is never looked at that
//! way, so a configuration with a broken scheme can be changed and put right step by step. An object that
//! becomes the module's configuration in the order brings only new ones, also a `colorScheme` it had as the
//! configuration of another module. The orders of
//! the system account are not checked either: `setup` names built-in schemes only, and a module held for
//! one of them would help nobody.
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

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use colors_logic::rules::{Kind, check_color_scheme, check_config, check_settings};
use serde_json::{Map, Value, json};

use crate::error::{error, from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{Editions, Stored, from_view, frozen, params_error, parse, room, scheme_type};
use crate::resolve::{ALLOWED, Tenant, config_of, error_id, find_allowed};
use crate::setup::{CARRIER, CONFIG, PAGE, ROOM_BUILTIN};
use crate::validate::{
    PASSED, at_end, carries, changes, get, has, has_event, part_types, shows_scheme,
};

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
        // the kernel lists an object by the types it had in the order; one that lost `colors:Config` since
        // is no configuration any more
        let Some(view) = get(conn, id)?.filter(|v| carries(v, CONFIG)) else {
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

/// Whether the object became the module's configuration in this order: created as one, or the type
/// attached, an event `create` of it as well.
fn became_config(params: &Value) -> bool {
    has(params, |e| {
        let is = |name: &str, value: &str| e.get(name).and_then(Value::as_str) == Some(value);
        is("type", CONFIG) && is("on", "create")
    })
}

/// A configuration on the end state of the order.
fn configuration<H: Host>(conn: &H, id: &str, params: &Value) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let seen = get(&sys, id)?;
    // the module finds its configuration by the right to read `colors:Config`, which the system
    // account holds in the room `colors` only: where it does not see that part, the object lies
    // elsewhere, whoever may read it. One the same order deleted again, or took the type off, looks
    // the same and is refused too. An existing configuration elsewhere can be changed and put right.
    if became_config(params)
        && conn.me() != sys.me()
        && !seen
            .as_ref()
            .is_some_and(|v| part_types(v).any(|t| t == CONFIG))
    {
        return Err(error("colors.config_room", None, Some(id), Map::new()));
    }
    let (view, reader) = match seen {
        Some(view) => (view, &sys),
        None => match get(conn, id)? {
            Some(view) => (view, conn),
            // gone from the end state: created and deleted in the same order (one that was there before
            // is read as it was, from kernel 0.13.0-beta.2 on)
            None => return Ok(()),
        },
    };
    // the types at the end of the order decide, not the event; a view names a type as soon as its
    // reader may read one part of it, `base:ModuleConfig` here, and references with it
    if carries(&view, CONFIG) {
        own_config(conn, &sys, reader, &view, params)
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
    // an error of the default is one of the tenant's choice, not of the scheme chosen
    tenant.default()?;
    for x in &chosen {
        let applied = tenant.chosen(x).transpose();
        if let Some(applied) = applied {
            usable(conn, CHOSEN, x, applied)?;
        } else {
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

/// The objects of [`linked`] that were not there before the order: a link the order ended first and made
/// again (a form that saves the whole list) is an old one.
fn added(params: &Value, end: &str) -> Vec<String> {
    let events = params.get("triggers").and_then(Value::as_array);
    // what the first event of each object at this end was
    let mut linked_first: BTreeMap<&str, bool> = BTreeMap::new();
    for e in events.into_iter().flatten() {
        let text = |name: &str| e.get(name).and_then(Value::as_str);
        if let (Some(on), Some(other)) = (text("on"), text("other"))
            && text("end") == Some(end)
        {
            linked_first.entry(other).or_insert(on == "link");
        }
    }
    let mut out = linked(params, end);
    out.retain(|x| linked_first.get(x.as_str()) == Some(&true));
    out
}

/// `Ok` when `resolve` can compute with `applied`, the scheme it takes for `target`: it reads as a
/// scheme and holds the rules every computation asks for first. Otherwise `colors.scheme_unusable`:
/// `field` is the reference and `target` the scheme the order names. Only a writer who reads the values
/// of the scheme at fault is told more: the error (`cause`), its place in the scheme (`place`), never a
/// value, and in `applied` that scheme where it is not `target` but the newest edition of its family. An
/// error that is not about the scheme stays as it is.
pub(crate) fn usable<H: Host>(
    conn: &H,
    field: &str,
    target: &str,
    applied: Result<Stored, String>,
) -> Result<(), String> {
    let (at_fault, cause, place) = match applied {
        Ok(s) => match colors_logic::validate(&s.scheme) {
            Ok(()) => return Ok(()),
            Err(e) => (s.id, e.error.to_string(), e.field),
        },
        Err(e) => {
            let id = error_id(&e);
            let v: Value = serde_json::from_str(&e).unwrap_or_default();
            let text = |p: &str| v.pointer(p).and_then(Value::as_str).map(str::to_string);
            // both name the scheme they are about; without one the error is not about a scheme
            let of_scheme = matches!(id.as_str(), "colors.format" | "colors.kernel_answer");
            let Some(at_fault) = text("/params/target").filter(|_| of_scheme) else {
                return Err(e);
            };
            (at_fault, id, text("/params/field"))
        }
    };
    let mut p = Map::new();
    if matches!(get(conn, &at_fault), Ok(Some(v)) if shows_values(&v)) {
        if at_fault != target {
            p.insert("applied".into(), json!(at_fault));
        }
        p.insert("cause".into(), json!(cause));
        if let Some(place) = place {
            p.insert("place".into(), json!(place));
        }
    }
    Err(error(
        "colors.scheme_unusable",
        Some(field),
        Some(target),
        p,
    ))
}

/// Whether a view shows every value of a scheme: the part all schemes share and that of its kind.
fn shows_values(view: &Value) -> bool {
    shows_scheme(view) && scheme_type(view).is_some_and(|ty| part_types(view).any(|t| t == ty))
}

/// The configuration of this module on the end state of the order; `reader` is the handle that
/// answered `view`, `conn` that of the hook.
fn own_config<H: Host>(
    conn: &H,
    sys: &H,
    reader: &H,
    view: &Value,
    params: &Value,
) -> Result<(), String> {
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
    let ends = [COLOR_SCHEME, ALLOWED, "contrastScheme", "signal"];
    // an object that became the configuration in this order (`create`, also for an attached type) may
    // have had a `colorScheme` before, which no event names: all it names is new
    let created = became_config(params);
    let newly = |end: &str| match end {
        _ if !created => added(params, end),
        COLOR_SCHEME => choice.color_scheme.iter().cloned().collect(),
        ALLOWED => choice.allowed.clone(),
        "contrastScheme" => choice.contrast_scheme.iter().cloned().collect(),
        _ => choice.signal.iter().cloned().collect(),
    };
    let new: Vec<(&str, String)> = ends
        .into_iter()
        .flat_map(|end| newly(end).into_iter().map(move |x| (end, x)))
        .collect();
    // the kinds of all schemes named, not one by one: `allowed` can be long
    let single = [
        &choice.color_scheme,
        &choice.contrast_scheme,
        &choice.signal,
    ];
    let mut named: BTreeSet<&str> = single.into_iter().flatten().map(String::as_str).collect();
    named.extend(
        choice
            .allowed
            .iter()
            .chain(new.iter().map(|(_, x)| x))
            .map(String::as_str),
    );
    let base = schemes_of(sys, BASE_SCHEME, &named, &new)?;
    // a base scheme counts as one whatever else it is
    named.retain(|x| !base.contains_key(*x));
    let signal = schemes_of(sys, SIGNAL_SCHEME, &named, &new)?;
    check_config(&choice, |x| {
        if base.contains_key(x) {
            Kind::Base
        } else if signal.contains_key(x) {
            Kind::Signal
        } else {
            Kind::Other
        }
    })
    .map_err(|e| from_logic(&e))?;
    if new.is_empty() || conn.me() == sys.me() {
        return Ok(());
    }
    let editions = OnceCell::new();
    for (end, x) in &new {
        let view = base.get(x).or_else(|| signal.get(x));
        let view = view.and_then(Option::as_ref);
        let view = view.ok_or_else(|| kernel_answer("query"))?;
        let field = match choice.allowed.iter().position(|a| a == x) {
            Some(i) if *end == ALLOWED => format!("{ALLOWED}[{i}]"),
            _ => end.to_string(),
        };
        usable(conn, &field, x, applied(sys, &editions, view))?;
    }
    Ok(())
}

/// The scheme `resolve` takes for the scheme of `view`, as the system account reads it. Only a frozen
/// scheme can be a built-in edition, so only for one the editions are asked for, once per run.
fn applied<'a, H: Host>(
    sys: &'a H,
    editions: &OnceCell<Editions<'a, H>>,
    view: &Value,
) -> Result<Stored, String> {
    let scheme = from_view(view)?.ok_or_else(|| kernel_answer("query"))?;
    if !frozen(view) {
        return Ok(scheme);
    }
    if editions.get().is_none() {
        let of = Editions::of_carrier(sys, &room(sys, ROOM_BUILTIN)?);
        let _ = editions.set(of);
    }
    let editions = editions.get().expect("set above");
    editions.newest_of(view, scheme)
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

/// Those of the objects `named` that `query` on type `ty` answers for the handle, by id; with their view
/// those `new` names. The kernel answers whole views, so a scheme newly named is not read again.
///
/// `query` and not `get`: `query` answers an object only where the handle reads the part `ty`, while a view
/// names a type as soon as one part of the object is readable, and carries every reference besides.
///
/// The kernel orders by id and builds a view for every object it answers, so each page starts right before
/// the first id still open, and its size follows the ids found: all of them at first, then twice what the
/// page before found. That is one page for ids that lie close together and at most four views and one query
/// per id otherwise, however many schemes the tenant has; no object is read twice.
pub(crate) fn schemes_of<H: Host>(
    h: &H,
    ty: &str,
    named: &BTreeSet<&str>,
    new: &[(&str, String)],
) -> Result<BTreeMap<String, Option<Value>>, String> {
    let bad = || kernel_answer("query");
    let mut out = BTreeMap::new();
    // what is no id names no object
    let mut open: BTreeSet<u128> = named.iter().filter_map(|x| number(x)).collect();
    let mut size = open.len();
    while let Some(&first) = open.first() {
        let mut filter = json!({ "limit": size.min(open.len()).clamp(1, PAGE as usize) });
        if let Some(before) = first.checked_sub(1) {
            filter["after"] = json!(uuid(before));
        }
        let page = parse(&h.query(ty, &filter.to_string())?, "query")?;
        let items = page
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(bad)?;
        let mut found = 0;
        for v in items {
            let id = v.get("id").and_then(Value::as_str).ok_or_else(bad)?;
            if named.contains(id) {
                found += 1;
                let is_new = new.iter().any(|(_, x)| x == id);
                out.insert(id.to_string(), is_new.then(|| v.clone()));
            }
        }
        size = 2 * found;
        // the page tells of every id up to `next`, the last one of all
        match page.get("next") {
            None | Some(Value::Null) => break,
            Some(Value::String(n)) => {
                let last = number(n).filter(|l| *l >= first).ok_or_else(bad)?;
                open = open.split_off(&last);
                open.remove(&last);
            }
            _ => return Err(bad()),
        }
    }
    Ok(out)
}

/// An object id as a number; the kernel orders ids by it.
fn number(id: &str) -> Option<u128> {
    let digits = id.replace('-', "");
    let whole = digits.len() == 32 && digits.bytes().all(|b| b.is_ascii_hexdigit());
    u128::from_str_radix(&digits, 16).ok().filter(|_| whole)
}

/// The id of a number, in the kernel's form.
fn uuid(n: u128) -> String {
    let h = format!("{n:032x}");
    let parts = [&h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]];
    parts.join("-")
}

#[cfg(test)]
mod tests {
    use super::{number, uuid};

    /// The id before another one is in the kernel's form too, also where the step reaches into the groups
    /// before.
    #[test]
    fn an_id_and_the_one_before_it_are_in_the_form_of_the_kernel() {
        for id in [
            "00000000-0000-0000-0000-000000000000",
            "0b5e7f31-94c2-4a6d-8e10-3f7a9c5d2b48",
            "ffffffff-ffff-ffff-ffff-ffffffffffff",
        ] {
            assert_eq!(number(id).map(uuid).as_deref(), Some(id));
        }
        for (id, before) in [
            (
                "0b5e7f31-94c2-4a6d-8000-000000000000",
                "0b5e7f31-94c2-4a6d-7fff-ffffffffffff",
            ),
            (
                "0b5e7f31-94c2-4a6d-0000-000000000000",
                "0b5e7f31-94c2-4a6c-ffff-ffffffffffff",
            ),
            (
                "0b5e7f31-0000-0000-0000-000000000000",
                "0b5e7f30-ffff-ffff-ffff-ffffffffffff",
            ),
            (
                "0b5e7f31-94c2-4a6d-8e10-3f7a9c5d2b40",
                "0b5e7f31-94c2-4a6d-8e10-3f7a9c5d2b3f",
            ),
        ] {
            assert_eq!(uuid(number(id).unwrap() - 1), before);
        }
        for text in [
            "",
            "none",
            "0b5e7f31",
            "zb5e7f31-94c2-4a6d-8e10-3f7a9c5d2b48",
        ] {
            assert_eq!(number(text), None);
        }
    }
}
