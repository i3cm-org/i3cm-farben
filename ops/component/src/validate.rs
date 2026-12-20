//! The hook `validate` on schemes and logos (`hookOnly`, `impersonates: ["system"]`):
//!
//! - **Schemes, phase `commit`, on `create`, `update` and `link` at the end `supersedes`.** The
//!   kernel runs it once per scheme at the end of the order, on a read-only handle in the
//!   identity of the order, with every event in `triggers`. It reads the end state of the object
//!   and refuses, in this order:
//!   1. `builtin: true` written by any account other than the module's system account
//!      (`colors.builtin_readonly`, `field: "builtin"`). Who writes is told by comparing `me()`
//!      of the hook's handle with `me()` of the handle `impersonate("system")` gives.
//!   2. Any write to a scheme in the room `colors-builtin` by another account: the room belongs
//!      to the module (`colors.builtin_readonly`, `field: "builtin"`, the mark that makes a scheme
//!      one of that room).
//!   3. Attributes that do not read as a scheme (`colors.definition` with the place,
//!      `colors.format`), read as the logic crate reads a stored scheme.
//!   4. The marks of a built-in scheme (`builtin: true`, an `edition` other than 0, a
//!      `supersedes` reference, a `family` other than `key`; `colors.builtin_readonly`, `field`
//!      the first of them) on every scheme but one the system account created in
//!      `colors-builtin`. The room is told as `setup` tells it ([`lies_in`]): by the rooms the
//!      view names, else by `may(id, "history")` as the system account, which holds for schemes
//!      in `colors-builtin` only. The creator is `created_by` of the view.
//!   5. The values ([`colors_logic::validate`]).
//!
//!   An object that carries no scheme type at the end of the order (a type detached after an
//!   update) is no scheme and passes.
//! - **Schemes, phase `before`, on `delete`** (also a `detach` of a scheme type): an object with
//!   `builtin: true`, or any scheme in `colors-builtin`, deleted by any account other than the
//!   system account (`colors.builtin_readonly`, `field: "builtin"`). The protection of schemes in
//!   use follows with `checkChoice`.
//! - **Logos, phase `commit`, on `create`, `content` and `link` at the end `scheme`.** A logo
//!   whose scheme lies in `colors-builtin` is refused for every account but the system account
//!   (`colors.builtin_readonly`, `field: "builtin"`; built-in schemes carry no logo). Media type
//!   and size come from the object's `content` as the kernel stores it (lower case, without
//!   parameters); a logo larger than 256 KiB is refused before its bytes are read
//!   (`colors.logo_size`, or `colors.logo_type` for another media type). Then the bytes are read
//!   with `content(id)` and checked by [`colors_logic::rules::validate_logo`] with the media type
//!   unchanged: PNG signature, size, and for SVG the module's SVG check. When the bytes cannot be
//!   read, a PNG is judged by its media type and an SVG is refused (`colors.logo_svg`,
//!   `field: "syntax"`). A logo without content passes when the order wrote none; when it wrote
//!   content and neither the system account's view nor the writer's shows any, the hook cannot
//!   tell what was stored and refuses (`colors.kernel_answer`, `function: "get"`, the logo's id
//!   in `target`).
//!
//! The object is read as the system account first, which reads every scheme and logo of the
//! module completely, and with the hook's handle where the system account cannot read it (an
//! object in a room outside the module's). Only `object.not_found` from both means the object is
//! gone from the end state (deleted later in the same order); it then passes. Any other error of
//! the kernel is the hook's answer. The errors are derived from the system account's view of the
//! whole object: their places can name parts the writer's profile does not read (a place and a
//! kind, never a value of them).

use colors_logic::definition::read_stored;
use colors_logic::rules::{MAX_LOGO, validate_logo, validate_room};
use serde_json::{Map, Value, json};

use crate::error::{error, from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{TYPES, params_error, parse, room, scheme_type};
use crate::setup::{CARRIER, ROOM_BUILTIN, SCHEME, created_by, lies_in};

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
        (Some(SCHEME), Some("before"), _) => return Err(params_error("on")),
        (Some(LOGO), Some("commit"), _) => logo(conn, id, wrote_content(params))?,
        (Some(SCHEME | LOGO), ..) => return Err(params_error("phase")),
        _ => return Err(params_error("type")),
    }
    Ok(PASSED.into())
}

/// Whether the order wrote content: an event `content` among the `triggers` (or as `on`).
fn wrote_content(params: &Value) -> bool {
    params.get("on").and_then(Value::as_str) == Some("content")
        || params
            .get("triggers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|t| t.get("on").and_then(Value::as_str) == Some("content"))
}

/// `colors.builtin_readonly` naming `field`.
fn readonly(field: &str) -> String {
    error("colors.builtin_readonly", Some(field), None, Map::new())
}

/// Whether an error of the kernel is `object.not_found`.
fn not_found(e: &str) -> bool {
    serde_json::from_str::<Value>(e)
        .ok()
        .and_then(|v| {
            v.get("error_id")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .as_deref()
        == Some("object.not_found")
}

/// The view of object `id`, read as the system account, else with the hook's handle; `None` when
/// both answer `object.not_found`. Any other error is returned.
fn view_of<H: Host>(sys: &H, conn: &H, id: &str) -> Result<Option<Value>, String> {
    for h in [sys, conn] {
        match h.get(id) {
            Ok(text) => return parse(&text, "get").map(Some),
            Err(e) if not_found(&e) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// Who writes: the account of the hook's handle and that of the system account, each asked for
/// once and only when needed.
struct Writer<'a, H: Host> {
    conn: &'a H,
    sys: &'a H,
    me: std::cell::OnceCell<String>,
    carrier: std::cell::OnceCell<String>,
}

impl<'a, H: Host> Writer<'a, H> {
    fn new(conn: &'a H, sys: &'a H) -> Self {
        Writer {
            conn,
            sys,
            me: std::cell::OnceCell::new(),
            carrier: std::cell::OnceCell::new(),
        }
    }

    /// The account of the module's system account.
    fn carrier(&self) -> &str {
        self.carrier.get_or_init(|| self.sys.me())
    }

    /// Whether the hook runs in the identity of the module's system account.
    fn is_carrier(&self) -> bool {
        let me = self.me.get_or_init(|| self.conn.me()).clone();
        me == self.carrier()
    }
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

/// Create, update and `supersedes` link of a scheme, on the end state of the order.
fn scheme<H: Host>(conn: &H, id: &str) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let Some(view) = view_of(&sys, conn, id)? else {
        return Ok(());
    };
    // no scheme any more (a scheme type detached in the same order): nothing to check
    let Some(ty) = scheme_type(&view) else {
        return Ok(());
    };
    let writer = Writer::new(conn, &sys);
    let mut attrs = scheme_attributes(&view);
    if builtin(&attrs) && !writer.is_carrier() {
        return Err(readonly("builtin"));
    }
    let builtin_room = room(&sys, ROOM_BUILTIN)?;
    let in_builtin = lies_in(&sys, &view, &builtin_room)?;
    if in_builtin && !writer.is_carrier() {
        // colors-builtin belongs to the module
        return Err(readonly("builtin"));
    }
    attrs.insert("type".into(), json!(ty));
    for end in ["origin", "supersedes"] {
        if let Some(target) = reference(&view, end) {
            attrs.insert(end.into(), target);
        }
    }
    let scheme = read_stored(&attrs).map_err(|e| from_logic(&e))?;
    let own = in_builtin && created_by(&view) == Some(writer.carrier());
    if !own {
        // every other scheme is held to the rule of the room `colors`
        validate_room(&scheme, "colors").map_err(|e| from_logic(&e))?;
    }
    colors_logic::validate(&scheme).map_err(|e| from_logic(&e))
}

/// Delete of a scheme, on the state before it.
fn delete<H: Host>(conn: &H, id: &str) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let Some(view) = view_of(&sys, conn, id)? else {
        return Ok(());
    };
    let writer = Writer::new(conn, &sys);
    if builtin(&scheme_attributes(&view)) && !writer.is_carrier() {
        return Err(readonly("builtin"));
    }
    let builtin_room = room(&sys, ROOM_BUILTIN)?;
    if lies_in(&sys, &view, &builtin_room)? && !writer.is_carrier() {
        return Err(readonly("builtin"));
    }
    Ok(())
}

/// Create, content and `scheme` link of a logo, on the end state of the order.
fn logo<H: Host>(conn: &H, id: &str, wrote_content: bool) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let Some(view) = view_of(&sys, conn, id)? else {
        return Ok(());
    };
    // a logo lies where its scheme lies: in colors-builtin only the system account writes (every
    // scheme the view names at the end, should a link add a second one)
    let wholes: Vec<String> = view
        .pointer("/references/scheme")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let writer = Writer::new(conn, &sys);
    let mut builtin_room: Option<String> = None;
    for whole in &wholes {
        let Some(scheme) = view_of(&sys, conn, whole)? else {
            continue;
        };
        if builtin_room.is_none() {
            builtin_room = Some(room(&sys, ROOM_BUILTIN)?);
        }
        let r = builtin_room.as_deref().unwrap_or_default();
        if lies_in(&sys, &scheme, r)? && !writer.is_carrier() {
            return Err(readonly("builtin"));
        }
    }
    let shown = |v: &Value| v.get("content").filter(|c| !c.is_null()).cloned();
    let content = match shown(&view) {
        Some(c) => c,
        None if !wrote_content => return Ok(()),
        None => {
            // content written, none in the system account's view: the writer's view, else what
            // was stored cannot be told
            let theirs = match conn.get(id) {
                Ok(text) => shown(&parse(&text, "get")?),
                Err(e) if not_found(&e) => None,
                Err(e) => return Err(e),
            };
            theirs.ok_or_else(|| {
                let mut p = Map::new();
                p.insert("function".into(), json!("get"));
                error("colors.kernel_answer", None, Some(id), p)
            })?
        }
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
    let bytes = sys.content(id).or_else(|_| conn.content(id)).ok();
    let size = bytes.as_ref().map_or(size, Vec::len);
    validate_logo(media_type, bytes.as_deref(), size).map_err(|e| from_logic(&e))
}
