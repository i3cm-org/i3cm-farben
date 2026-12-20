//! The data sources `check` and `preview`. Both work only as the caller, read nothing the caller
//! may not read, and write nothing.
//!
//! - `check { scheme, base?, modules? }` reads the scheme `scheme`. A base scheme is checked
//!   with `modules`, or without it with the active modules of the tenant from `modules()` (the
//!   kernel's own entry `base` left out); only when that host function fails are the
//!   start-number checks skipped. A signal scheme is checked on the paper of `base`, or else of
//!   the tenant's default base scheme, and the result names that base scheme
//!   (`base: { id, version }`). The result carries `scheme`, `version` and `link` of the checked
//!   object.
//! - `preview { definition, base?, modules? }` reads the definition with the logic crate's reader
//!   and answers `{ "resolve": …, "check": … }`: the values and the findings, found the same way
//!   as by `check`, without `scheme`, `version` and `link` (nothing is stored), but with `base`
//!   for a signal scheme. The kernel hands the parameters over as compact JSON it has parsed
//!   itself, so the definition is that text: its size is counted there, and a key the request
//!   gave twice has already been reduced to one.
//!
//! Errors come in a fixed order: the scheme (read, format, values), then `modules`, then `base`.
//! `base` is read only for a signal scheme (for a base scheme only its kind is checked) and
//! `modules()` only for a base scheme; a given `modules` is checked against its limits for both
//! kinds, as the logic crate does.

use colors_logic::{CheckResult, Module, Scheme, rules};
use serde_json::{Value, json};

use crate::error::from_logic;
use crate::host::Host;
use crate::read::{self, Stored};

/// The answer of `check`: the result of the logic crate with `scheme`, `version` and `link` of
/// the checked object and `base` of the base scheme a signal scheme was checked with.
pub fn answer(checked: Option<&Stored>, base: Option<&Stored>, r: &CheckResult) -> Value {
    let mut v = serde_json::to_value(r).expect("serializable");
    if let Some(s) = checked {
        v["scheme"] = json!(s.id);
        v["version"] = json!(s.version);
        v["link"] = json!(read::link(&s.id));
    }
    if let Some(b) = base {
        v["base"] = json!({ "id": b.id, "version": b.version });
    }
    v
}

/// The findings of a scheme, as `check` and `preview` compute them, in the order of the errors:
/// the values of the scheme, then `modules`, then `base`; for a signal scheme also the base
/// scheme it was checked with.
fn findings<H: Host>(
    conn: &H,
    scheme: &Scheme,
    params: &Value,
) -> Result<(CheckResult, Option<Stored>), String> {
    let logic = |e: colors_logic::Error| from_logic(&e);
    match scheme {
        Scheme::Base(b) => rules::validate_base(b).map_err(logic)?,
        Scheme::Signal(s) => rules::validate_signal(s).map_err(logic)?,
    }
    let given: Option<Vec<Module>> = read::modules_param(params)?;
    if let Some(m) = &given {
        rules::validate_modules(m).map_err(logic)?;
    }
    let base = read::optional_text(params, "base")?;
    match scheme {
        Scheme::Base(b) => {
            let modules = match given {
                Some(m) => Some(m),
                None => read::active_modules(conn)?,
            };
            let r = colors_logic::check_base(b, modules.as_deref()).map_err(logic)?;
            Ok((r, None))
        }
        Scheme::Signal(_) => {
            let base = read::base_for_signal(conn, base.as_deref())?;
            let r = colors_logic::check(scheme, base.base(), given.as_deref()).map_err(logic)?;
            Ok((r, Some(base)))
        }
    }
}

/// The operation `check`.
pub fn check<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let id = read::text(params, "scheme")?;
    let stored = read::stored(conn, &id, "scheme")?;
    let (r, base) = findings(conn, &stored.scheme, params)?;
    Ok(answer(Some(&stored), base.as_ref(), &r).to_string())
}

/// The operation `preview`.
pub fn preview<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let definition = match params.get("definition") {
        None | Some(Value::Null) => return Err(read::params_error("definition")),
        Some(d) => d.to_string(),
    };
    let scheme = colors_logic::read_definition(&definition).map_err(|e| from_logic(&e))?;
    let (r, base) = findings(conn, &scheme, params)?;
    let resolved = match &scheme {
        Scheme::Base(b) => colors_logic::resolve(b, None),
        Scheme::Signal(s) => {
            let b = base.as_ref().and_then(Stored::base).expect("a base scheme");
            colors_logic::resolve(b, Some(s))
        }
    }
    .map_err(|e| from_logic(&e))?;
    let resolve = serde_json::to_value(&resolved).expect("serializable");
    Ok(json!({ "resolve": resolve, "check": answer(None, base.as_ref(), &r) }).to_string())
}
