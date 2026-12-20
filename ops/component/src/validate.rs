//! The hook `validate` on schemes and logos (`hookOnly`, `impersonates: ["system"]`):
//!
//! - **Schemes, phase `commit`, on `create` and `update`.** The kernel runs it once per scheme at
//!   the end of the order, on a read-only handle in the identity of the order, with every event
//!   in `triggers`. It reads the end state of the object and refuses, in this order:
//!   1. `builtin: true` written by any account other than the module's system account
//!      (`colors.builtin_readonly`, `field: "builtin"`). Who writes is told by comparing `me()`
//!      of the hook's handle with `me()` of the handle `impersonate("system")` gives.
//!   2. Attributes that do not read as a scheme (`colors.definition` with the place,
//!      `colors.format`), read as the logic crate reads a definition.
//!   3. Outside the room `colors-builtin`, the marks of a built-in scheme: `builtin: true`, an
//!      `edition` other than 0, a `supersedes` reference, a `family` other than `key`
//!      (`colors.builtin_readonly`, `field` the first of them). The room is told as `setup` tells
//!      it ([`lies_in`]): by the rooms the view names, else by `may(id, "history")` as the system
//!      account, which holds for schemes in `colors-builtin` only.
//!   4. The values ([`colors_logic::validate`]).
//! - **Schemes, phase `before`, on `delete`** (also a `detach` of a scheme type): an object with
//!   `builtin: true` deleted by any account other than the system account
//!   (`colors.builtin_readonly`, `field: "builtin"`). The protection of schemes in use follows with
//!   `checkChoice`.
//! - **Logos, phase `commit`, on `create` and `content`.** Media type and size come from the
//!   object's `content` as the kernel stores it (lower case, without parameters); a logo larger
//!   than 256 KiB is refused before its bytes are read (`colors.logo_size`, or `colors.logo_type`
//!   for another media type). Then the bytes are read with `content(id)` and checked by
//!   [`colors_logic::rules::validate_logo`] with the media type unchanged: PNG signature, size,
//!   and for SVG the module's SVG check. When the bytes cannot be read, a PNG is judged by its
//!   media type and an SVG is refused (`colors.logo_svg`, `field: "syntax"`). A logo without
//!   content yet passes; its content runs the hook again.
//!
//! The object is read with the hook's handle and, where that cannot read it, as the system
//! account. An object neither can read is gone from the end state (deleted later in the same
//! order) and passes.

use colors_logic::definition::read_stored;
use colors_logic::rules::{MAX_LOGO, validate_logo, validate_room};
use serde_json::{Map, Value, json};

use crate::error::{error, from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{TYPES, params_error, parse, room, scheme_type};
use crate::setup::{CARRIER, ROOM_BUILTIN, SCHEME, lies_in};

/// The logo type.
pub const LOGO: &str = "colors:Logo";

/// The answer of the hook when the object passes.
const PASSED: &str = "{}";

/// The hook: `params` are the kernel's (`phase`, `on`, `type`, `id`, and `triggers` in phase
/// `commit`). `type` is the type the manifest names in the hook.
pub fn validate<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let text = |name: &str| params.get(name).and_then(Value::as_str);
    let id = text("id").ok_or_else(|| params_error("id"))?;
    match (text("type"), text("phase"), text("on")) {
        (Some(SCHEME), Some("commit"), _) => scheme(conn, id)?,
        (Some(SCHEME), Some("before"), Some("delete")) => delete(conn, id)?,
        (Some(LOGO), Some("commit"), _) => logo(conn, id)?,
        (Some(SCHEME | LOGO), ..) => return Err(params_error("phase")),
        _ => return Err(params_error("type")),
    }
    Ok(PASSED.into())
}

/// `colors.builtin_readonly` naming `field`.
fn readonly(field: &str) -> String {
    error("colors.builtin_readonly", Some(field), None, Map::new())
}

/// The view of object `id`, read with the hook's handle, else as the system account; `None` when
/// neither can read it.
fn view_of<H: Host>(conn: &H, sys: &H, id: &str) -> Result<Option<Value>, String> {
    for h in [conn, sys] {
        if let Ok(text) = h.get(id) {
            return parse(&text, "get").map(Some);
        }
    }
    Ok(None)
}

/// Whether the hook runs in the identity of the module's system account.
fn by_carrier<H: Host>(conn: &H, sys: &H) -> bool {
    conn.me() == sys.me()
}

/// The attributes of the scheme parts of a view (other modules' types on the object left out).
fn scheme_attributes(view: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    for part in view
        .get("parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let ty = part.get("type").and_then(Value::as_str).unwrap_or_default();
        if ty != SCHEME && !TYPES.contains(&ty) {
            continue;
        }
        if let Some(attrs) = part.get("attributes").and_then(Value::as_object) {
            for (k, v) in attrs {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

/// Whether the attributes carry `builtin: true`.
fn builtin(attrs: &Map<String, Value>) -> bool {
    attrs.get("builtin").and_then(Value::as_bool) == Some(true)
}

/// The first target of reference end `end` in a view.
fn reference(view: &Value, end: &str) -> Option<Value> {
    view.pointer(&format!("/references/{end}/0")).cloned()
}

/// Create and update of a scheme, on the end state of the order.
fn scheme<H: Host>(conn: &H, id: &str) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let Some(view) = view_of(conn, &sys, id)? else {
        return Ok(());
    };
    let mut attrs = scheme_attributes(&view);
    if builtin(&attrs) && !by_carrier(conn, &sys) {
        return Err(readonly("builtin"));
    }
    let ty = scheme_type(&view).ok_or_else(|| {
        let mut p = Map::new();
        p.insert("function".into(), json!("get"));
        error("colors.kernel_answer", None, Some(id), p)
    })?;
    attrs.insert("type".into(), json!(ty));
    for end in ["origin", "supersedes"] {
        if let Some(target) = reference(&view, end) {
            attrs.insert(end.into(), target);
        }
    }
    let scheme = read_stored(&attrs).map_err(|e| from_logic(&e))?;
    let builtin_room = room(&sys, ROOM_BUILTIN)?;
    if !lies_in(&sys, &view, &builtin_room)? {
        // every room but colors-builtin is held to the rule of the room `colors`
        validate_room(&scheme, "colors").map_err(|e| from_logic(&e))?;
    }
    colors_logic::validate(&scheme).map_err(|e| from_logic(&e))
}

/// Delete of a scheme, on the state before it.
fn delete<H: Host>(conn: &H, id: &str) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let Some(view) = view_of(conn, &sys, id)? else {
        return Ok(());
    };
    if builtin(&scheme_attributes(&view)) && !by_carrier(conn, &sys) {
        return Err(readonly("builtin"));
    }
    Ok(())
}

/// Create and content of a logo, on the end state of the order.
fn logo<H: Host>(conn: &H, id: &str) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let Some(view) = view_of(conn, &sys, id)? else {
        return Ok(());
    };
    let content = match view.get("content") {
        None | Some(Value::Null) => return Ok(()),
        Some(c) => c,
    };
    let media_type = content
        .get("mediaType")
        .and_then(Value::as_str)
        .ok_or_else(|| kernel_answer("get"))?;
    let size = content
        .get("size")
        .and_then(Value::as_u64)
        .ok_or_else(|| kernel_answer("get"))?;
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    if size > MAX_LOGO {
        // not read: the media type and the size decide
        return validate_logo(media_type, None, size).map_err(|e| from_logic(&e));
    }
    let bytes = conn.content(id).or_else(|_| sys.content(id)).ok();
    let size = bytes.as_ref().map_or(size, Vec::len);
    validate_logo(media_type, bytes.as_deref(), size).map_err(|e| from_logic(&e))
}
