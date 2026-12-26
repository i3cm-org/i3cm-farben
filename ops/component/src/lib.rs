//! The colors module's code as a WebAssembly component (`wasm32-wasip2`, world
//! `i3cm:module@0.12.0` of the kernel, pinned in `ops/wit/`).
//!
//! The kernel calls `run(conn, op, params)`; [`run`] dispatches by the operation's name. The
//! flows (which host function in which order, as which identity) are written against the trait
//! [`host::Host`] and tested natively against a fake host; the binding to the kernel below is a
//! thin layer that exists only on `wasm32`. All color rules and checks are in `colors-logic`,
//! which makes no host calls.
//!
//! Built so far: the data source [`resolve`](resolve::resolve), which reads the person's settings
//! and named schemes as the caller and the tenant's choice as the module's carrier; the data sources
//! [`check`](check::check) and [`preview`](check::preview) and the operation [`clone`](clone::clone),
//! all three only as the caller; the hook [`nameCopy`](clone::name_copy) on the copies a clone makes;
//! the hook [`validate`](validate::validate) on schemes and logos;
//! the hook [`checkChoice`](choice::check_choice) on configurations and persons' choices;
//! and the lifecycle hook [`setup`](setup::setup). Parameters that are not JSON count as none; an
//! unknown operation gives `colors.unknown_operation`.

pub mod check;
pub mod choice;
pub mod clone;
pub mod error;
pub mod host;
pub mod read;
pub mod resolve;
pub mod setup;
pub mod validate;

#[cfg(test)]
mod fake;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_choice;
#[cfg(test)]
mod tests_clone;
#[cfg(test)]
mod tests_ops;
#[cfg(test)]
mod tests_resolve;
#[cfg(test)]
mod tests_transaction;
#[cfg(test)]
mod tests_validate;

use colors_logic::Scheme;
use serde_json::{Map, Value, json};

use crate::host::Host;

/// Every operation `run` dispatches; equal to the operations of `i3cm/module.ts` (a test compares
/// them).
pub const OPERATIONS: [&str; 8] = [
    "resolve",
    "check",
    "preview",
    "clone",
    "nameCopy",
    "validate",
    "checkChoice",
    "setup",
];

/// The operations a request or other module code may call (not `hookOnly`); named in the error of
/// an unknown operation.
pub const CALLABLE: [&str; 4] = ["resolve", "check", "preview", "clone"];

/// The version of the module: the version of the Cargo workspace, equal to `version` in
/// `i3cm/module.ts` and to the release tag (CI compares them).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Runs operation `op` with the JSON text `params`; answers JSON text, or an error in the
/// kernel's form.
pub fn run<H: Host>(conn: &H, op: &str, params: &str) -> Result<String, String> {
    let params: Value = serde_json::from_str(params).unwrap_or(Value::Null);
    match op {
        "resolve" => resolve::resolve(conn, &params),
        "check" => check::check(conn, &params),
        "preview" => check::preview(conn, &params),
        "clone" => clone::clone(conn, &params),
        "nameCopy" => clone::name_copy(conn, &params),
        "validate" => validate::validate(conn, &params),
        "checkChoice" => choice::check_choice(conn, &params),
        "setup" => setup::setup(conn, &params, &package()),
        _ => {
            let mut p = Map::new();
            p.insert("op".into(), json!(op));
            p.insert("operations".into(), json!(CALLABLE));
            Err(error::error("colors.unknown_operation", None, None, p))
        }
    }
}

/// The built-in schemes this package carries. With the feature `test-package` (runtime tests on
/// throwaway tenants only, never released) a second edition of `standard` is added, and `setup`
/// answers with `"testPackage": true`.
pub fn package() -> Vec<Scheme> {
    let schemes = colors_logic::builtin();
    if cfg!(feature = "test-package") {
        with_second_standard(schemes)
    } else {
        schemes.to_vec()
    }
}

/// The schemes of a test package: the given ones and a second edition of `standard`
/// (`standard-2`, the values of the newest edition given, edition one higher).
pub fn with_second_standard(schemes: &[Scheme]) -> Vec<Scheme> {
    let mut out = schemes.to_vec();
    if let Some(Scheme::Base(b)) = colors_logic::rules::newest_edition(schemes, "standard") {
        let mut next = b.clone();
        next.edition += 1;
        next.key = format!("standard-{}", next.edition);
        next.supersedes = None;
        out.push(Scheme::Base(next));
    }
    out
}

// The binding to the kernel: the host functions of `i3cm:module@0.12.0` behind `host::Host`.

#[cfg(target_arch = "wasm32")]
wit_bindgen::generate!({ path: "../wit", world: "module" });

/// The kernel's connection: the one `run` lends, or one `impersonate` gave.
#[cfg(target_arch = "wasm32")]
enum Kernel<'a> {
    Lent(&'a Connection),
    Own(Connection),
}

#[cfg(target_arch = "wasm32")]
impl Kernel<'_> {
    fn c(&self) -> &Connection {
        match self {
            Kernel::Lent(c) => c,
            Kernel::Own(c) => c,
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl Host for Kernel<'_> {
    fn me(&self) -> String {
        self.c().me()
    }
    fn get(&self, id: &str) -> Result<String, String> {
        self.c().get(id)
    }
    fn query(&self, ty: &str, filter: &str) -> Result<String, String> {
        self.c().query(ty, filter)
    }
    fn ends(&self, id: &str, end: &str, offset: u32, limit: u32) -> Result<String, String> {
        self.c().ends(id, end, offset, limit)
    }
    fn order(&self, ops: &str) -> Result<String, String> {
        self.c().order(ops)
    }
    fn impersonate(&self, carrier: &str) -> Result<Self, String> {
        self.c().impersonate(carrier).map(Kernel::Own)
    }
    fn rooms(&self) -> Result<String, String> {
        self.c().rooms()
    }
    fn content(&self, id: &str) -> Result<Vec<u8>, String> {
        self.c().content(id)
    }
    fn modules(&self) -> Result<String, String> {
        self.c().modules()
    }
    fn may(&self, id: &str, art: &str, fallback: Option<&str>) -> Result<bool, String> {
        self.c().may(id, art, fallback)
    }
    fn person_settings(&self) -> Result<String, String> {
        self.c().person_settings()
    }
}

#[cfg(target_arch = "wasm32")]
struct Colors;

#[cfg(target_arch = "wasm32")]
impl Guest for Colors {
    fn run(conn: &Connection, op: String, params: String) -> Result<String, String> {
        run(&Kernel::Lent(conn), &op, &params)
    }
}

#[cfg(target_arch = "wasm32")]
export!(Colors);
