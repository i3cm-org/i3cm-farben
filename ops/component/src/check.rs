//! The data sources `check` and `preview`. Both work only as the caller, read nothing the caller
//! may not read, and write nothing.
//!
//! - `check { scheme, base?, modules? }` reads the scheme `scheme`. A base scheme is checked
//!   with `modules`, or without it with the active modules of the tenant from `modules()`; only
//!   when that host function fails are the start-number checks skipped. A signal scheme is
//!   checked on the paper of `base`, or else of the tenant's default base scheme, and the result
//!   names that base scheme (`base: { id, version }`). The result carries `scheme`, `version` and
//!   `link` of the checked object.
//! - `preview { definition, base?, modules? }` reads the definition with the logic crate's reader
//!   and answers `{ "resolve": …, "check": … }`: the values and the findings, found the same way
//!   as by `check`, without `scheme`, `version` and `link` (nothing is stored), but with `base`
//!   for a signal scheme. The definition is read from the raw text of the parameters, so a key
//!   given twice in it is refused as the reader refuses it.
//!
//! `base` is read only for a signal scheme and `modules()` only for a base scheme; `modules` is
//! checked against its limits for both kinds, as the logic crate does.

use std::collections::BTreeMap;

use colors_logic::{CheckResult, Module, Scheme};
use serde_json::Value;
use serde_json::value::RawValue;

use crate::error::from_logic;
use crate::host::Host;
use crate::read::{self, Stored};

/// The answer of `check`: the result of the logic crate with the fields of the stored objects in
/// front, in the order `scheme`, `version`, `link`, `base`.
pub fn answer(checked: Option<&Stored>, base: Option<&Stored>, r: &CheckResult) -> String {
    let mut head: Vec<String> = Vec::new();
    if let Some(s) = checked {
        head.push(format!(
            "\"scheme\":{},\"version\":{},\"link\":{}",
            Value::from(s.id.as_str()),
            s.version,
            Value::from(read::link(&s.id)),
        ));
    }
    if let Some(b) = base {
        head.push(format!(
            "\"base\":{{\"id\":{},\"version\":{}}}",
            Value::from(b.id.as_str()),
            b.version
        ));
    }
    let body = serde_json::to_string(r).expect("serializable");
    if head.is_empty() {
        return body;
    }
    // the result of the logic crate is an object with at least `calc`
    format!("{{{},{}", head.join(","), &body[1..])
}

/// The modules of a check of a base scheme: the given list, else the active modules of the
/// tenant; `None` when neither is available.
fn modules_for<H: Host>(
    conn: &H,
    given: Option<Vec<Module>>,
) -> Result<Option<Vec<Module>>, String> {
    match given {
        Some(m) => Ok(Some(m)),
        None => read::active_modules(conn),
    }
}

/// The findings of a scheme, as `check` and `preview` compute them; for a signal scheme also the
/// base scheme it was checked with.
fn findings<H: Host>(
    conn: &H,
    scheme: &Scheme,
    base: Option<&str>,
    given: Option<Vec<Module>>,
) -> Result<(CheckResult, Option<Stored>), String> {
    match scheme {
        Scheme::Base(b) => {
            let modules = modules_for(conn, given)?;
            let r = colors_logic::check_base(b, modules.as_deref()).map_err(|e| from_logic(&e))?;
            Ok((r, None))
        }
        Scheme::Signal(_) => {
            let base = read::base_for_signal(conn, base)?;
            let r = colors_logic::check(scheme, base.base(), given.as_deref())
                .map_err(|e| from_logic(&e))?;
            Ok((r, Some(base)))
        }
    }
}

/// The operation `check`.
pub fn check<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let id = read::text(params, "scheme")?;
    let base = read::optional_text(params, "base")?;
    let given = read::modules_param(params)?;
    let stored = read::stored(conn, &id, "scheme")?;
    let (r, base) = findings(conn, &stored.scheme, base.as_deref(), given)?;
    Ok(answer(Some(&stored), base.as_ref(), &r))
}

/// The operation `preview`; `raw` is the text of the parameters.
pub fn preview<H: Host>(conn: &H, raw: &str) -> Result<String, String> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(raw).unwrap_or_default();
    let params: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let definition = fields
        .get("definition")
        .filter(|d| d.get() != "null")
        .ok_or_else(|| read::params_error("definition"))?;
    let base = read::optional_text(&params, "base")?;
    let given = read::modules_param(&params)?;
    let scheme = colors_logic::read_definition(definition.get()).map_err(|e| from_logic(&e))?;
    let (r, base) = findings(conn, &scheme, base.as_deref(), given)?;
    let resolved = match &scheme {
        Scheme::Base(b) => colors_logic::resolve_json(b, None),
        Scheme::Signal(s) => {
            let b = base.as_ref().and_then(Stored::base).expect("a base scheme");
            colors_logic::resolve_json(b, Some(s))
        }
    }
    .map_err(|e| from_logic(&e))?;
    Ok(format!(
        "{{\"resolve\":{resolved},\"check\":{}}}",
        answer(None, base.as_ref(), &r)
    ))
}
