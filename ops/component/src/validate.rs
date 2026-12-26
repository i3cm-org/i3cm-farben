//! The hook `validate` on schemes and logos (`hookOnly`, `impersonates: ["system"]`):
//!
//! The kernel runs the hook once per object at the end of an order, whatever types the object
//! carries: the first event names `type` and `on`, every event stands in `triggers`. An object can
//! carry a scheme type and `colors:Logo` at once (created with both, or one attached later), so
//! phase `commit` does not choose by `type`: the types of the end state decide. An object that
//! carries a scheme type is checked as a scheme, one that carries `colors:Logo` as a logo, one that
//! carries both as both, whichever event came first and whichever side the order touched.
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
//!   5. Both scheme types on one object (`colors.definition`, `field: "type"`), for every account:
//!      no operation can read such an object. Steps 3 and 4 read it as a base scheme. It is not
//!      refused before a delete, so one stored earlier can be deleted or have one type detached.
//!   6. The values ([`colors_logic::validate`]).
//!
//!   An object that carries no scheme type at the end of the order (a type detached after an
//!   update) is no scheme and passes.
//! - **Schemes, phase `before`, on `delete`** (also a `detach` of a scheme type): an object with
//!   `builtin: true`, or any scheme in `colors-builtin`, deleted by any account other than the
//!   system account (`colors.builtin_readonly`, `field: "builtin"`; a delete has a hint of its own). A
//!   `detach` of
//!   `colors:BaseScheme` is also refused for every account while the `colorScheme` of a
//!   configuration names the object, whatever type is left (`colors.kind_fixed`,
//!   `field: "colorScheme"`, the configuration in `target` if the writer may read it): that reference
//!   takes any object, so the kernel would leave it in place. Configurations the reader of the view
//!   cannot read (the system account, for a scheme it reads) are not seen.
//! - **Schemes, phase `before`, on `create`**: only an `attach` is looked at. An object that carries
//!   one scheme type does not get the other one, for every account (`colors.kind_fixed`,
//!   `field: "type"`, the object in `target`; [`attach`]).
//! - **Schemes, phase `transaction`, on `detach`**: the rule about `colorScheme` once more, on the
//!   state a transaction ends with ([`transaction`]). Phase `before` sees one request; an explicit
//!   transaction has several, and other orders end between them. Every order runs it, and an object
//!   the system account cannot read afterwards is refused too.
//! - **What phase `before` tells.** From kernel 0.13.0-alpha.2 on, the kernel first asks every operation on an
//!   existing object for `read` on one of its types and answers `object.not_found` itself, before any
//!   hook. The hook asks again: the kernel keeps its answer for later operations of the order, also
//!   when one of them took the readable type off, and earlier kernels ask for no `read`. An `attach` or
//!   `detach` of a scheme type on an object the writer cannot read gets the kernel's
//!   `object.not_found`, whatever the object is; an object the same order created is exempt
//!   ([`known`]). On a delete the hook leaves an object the writer
//!   may neither read nor delete to the kernel ([`unseen`]). Freezing does not stop a delete from
//!   kernel 0.13.0-alpha.2 on: this hook alone keeps built-in schemes from a writer who holds `delete`.
//! - **A view can show a part of the object only.** The kernel leaves out each type part its reader may
//!   not read, but names a type also to a reader of one of its parts. `builtin`, `key` and `family` lie
//!   in the part `colors:Scheme`. The system account reads that part of every scheme in the module's
//!   rooms; elsewhere the writer's view counts, and one without the part tells nothing about the
//!   marks: phase `before` then refuses the delete ([`untold`]), phase `commit` the change
//!   (`colors.unreadable`, [`cannot_tell`]).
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
//! The logo's side is stricter than the scheme's: once an event named `colors:Logo`, it is checked
//! also when no view shows the type at the end, because "taken off again" and "nobody here may read
//! it" look the same. An order that writes content and then detaches the logo type is refused
//! (`colors.kernel_answer`, or `colors.logo_type` for the content another type left).
//!
//! The object is read as the system account first, which reads every scheme and logo of the
//! module completely, and with the hook's handle where the system account cannot read it (an
//! object in a room outside the module's). A view names only the types its reader may read, so when
//! an event names a side the system account's view does not show, the hook's handle is asked for
//! that side too. Only `object.not_found` from both means the object is
//! gone from the end state (deleted later in the same order); it then passes. So does an object the kernel
//! marks `deleted`: one that was there before the order, shown as it was then ([`get`]). Any other error of
//! the kernel is the hook's answer. The errors are derived from the system account's view of the
//! whole object: their places can name parts the writer's profile does not read (a place and a
//! kind, never a value of them).

use colors_logic::definition::read_stored;
use colors_logic::rules::{MAX_LOGO, validate_logo, validate_room};
use serde_json::{Map, Value, json};

use crate::choice::MODULE_CONFIG;
use crate::error::{error, error_with_hint, from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{TYPES, params_error, parse, room};
use crate::setup::{CARRIER, ROOM_BUILTIN, SCHEME, created_by, lies_in};

/// The logo type.
pub const LOGO: &str = "colors:Logo";

/// The answer of a hook when the object passes.
pub(crate) const PASSED: &str = "{}";

/// The hook: `params` are the kernel's (`phase`, `on`, `type`, `id`, `op` in phase `before` and
/// `triggers` in phase `commit`; in phase `transaction` the list `changed` in place of `on` and `id`).
/// `type` is the type the manifest names in the hook.
pub fn validate<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let text = |name: &str| params.get(name).and_then(Value::as_str);
    if text("phase") == Some("transaction") {
        if text("type") != Some(SCHEME) {
            return Err(params_error("type"));
        }
        transaction(conn, params)?;
        return Ok(PASSED.into());
    }
    let before_create = text("phase") == Some("before") && text("on") == Some("create");
    if before_create && text("type") == Some(SCHEME) && op_text(params, "op") != Some("attach") {
        // a new object: it has no id and no kind yet
        return Ok(PASSED.into());
    }
    let id = text("id").ok_or_else(|| params_error("id"))?;
    match (text("type"), text("phase"), text("on")) {
        (Some(SCHEME | LOGO), Some("commit"), _) => commit(conn, id, params)?,
        (Some(SCHEME), Some("before"), Some("delete")) => delete(conn, id, params)?,
        (Some(SCHEME), Some("before"), Some("create")) => attach(conn, id, params)?,
        (Some(SCHEME), Some("before"), _) => return Err(params_error("on")),
        (Some(SCHEME | LOGO), ..) => return Err(params_error("phase")),
        _ => return Err(params_error("type")),
    }
    Ok(PASSED.into())
}

/// Text `name` of the operation a hook of phase `before` runs for.
fn op_text<'a>(params: &'a Value, name: &str) -> Option<&'a str> {
    params.get("op")?.get(name)?.as_str()
}

/// `Ok` when the writer reads object `id`, else the kernel's own answer (`object.not_found`), which
/// is the same for an id that names nothing. For phase `before` only: the kernel refuses an operation on
/// an object the order deleted before these hooks, so `deleted` ([`get`]) is not looked at.
fn readable<H: Host>(conn: &H, id: &str) -> Result<(), String> {
    conn.get(id).map(|_| ())
}

/// [`readable`], or an object the same order created ([`local`]): its writer knows what it is, and
/// need not read it (a logo not linked to a scheme yet).
fn known<H: Host>(conn: &H, id: &str, params: &Value) -> Result<(), String> {
    if local(id, params) {
        return Ok(());
    }
    readable(conn, id)
}

/// Whether the same order created object `id`: the operation then names it by its local name.
///
/// The kernel takes a name for a local one first and reads it as a UUID only when the order has none
/// of that name. A name that is no form of `id`, the object it stands for, is therefore a local one,
/// also when it looks like the id of another object.
fn local(id: &str, params: &Value) -> bool {
    let digits = |s: &str| -> String {
        let hex = s.chars().filter(char::is_ascii_hexdigit);
        hex.map(|c| c.to_ascii_lowercase()).collect()
    };
    // the end only: the prefix of `urn:uuid:…` has a hexadecimal digit too
    op_text(params, "id").is_some_and(|name| !digits(name).ends_with(&digits(id)))
}

/// `colors.kind_fixed` naming `field` and, where given, `target`.
fn kind_fixed(field: &str, target: Option<&str>) -> String {
    error("colors.kind_fixed", Some(field), target, Map::new())
}

/// Attaching a scheme type to object `id`, on the state before it: an object that carries the other
/// scheme type keeps it. The kernel gives an `attach` in the form of a create, the type as the key
/// of `op.types`. A type the object has already is left to the kernel (`type.already_attached`).
///
/// The writer has to read the object, on the state this operation meets. Kernels before 0.13.0-alpha.2 ask
/// an `attach` for `create` on the type only, and later ones not again in the same order, so an account
/// could attach the second type unseen: leaving the operation to the kernel would let it through, and refusing only the wrong kind would tell the kind.
/// Every object the writer cannot read, and every id that names nothing, gets the same answer
/// ([`known`]).
fn attach<H: Host>(conn: &H, id: &str, params: &Value) -> Result<(), String> {
    let [base, signal] = TYPES;
    let types = params.pointer("/op/types").and_then(Value::as_object);
    let attached = |ty: &str| types.is_some_and(|t| t.contains_key(ty));
    let other = match (attached(base), attached(signal)) {
        (true, _) => signal,
        (_, true) => base,
        // a type another module derived from a scheme type
        _ => return Ok(()),
    };
    known(conn, id, params)?;
    let sys = conn.impersonate(CARRIER)?;
    let Some(view) = view_of(&sys, conn, id)? else {
        return Ok(());
    };
    // a type no view shows passes here; the end of the order refuses what it cannot tell ([`commit`])
    match showing(conn, id, &view, true, |v| carries(v, other))? {
        Some(v) if scheme_types(&v).len() == 1 => Err(kind_fixed("type", Some(id))),
        _ => Ok(()),
    }
}

/// Whether an event of the order carries `value` under `name` (`type` or `on`): at the top level or
/// in any of the `triggers`.
pub(crate) fn has_event(params: &Value, name: &str, value: &str) -> bool {
    has(params, |event| {
        event.get(name).and_then(Value::as_str) == Some(value)
    })
}

/// Whether `is` holds for an event of the order.
pub(crate) fn has(params: &Value, is: impl Fn(&Value) -> bool) -> bool {
    is(params)
        || params
            .get("triggers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(is)
}

/// The end of an order on object `id`: every check whose type the object carries then.
fn commit<H: Host>(conn: &H, id: &str, params: &Value) -> Result<(), String> {
    let sys = conn.impersonate(CARRIER)?;
    let seen = get(&sys, id)?;
    // Whether the system account would see a scheme type: it reads every part of a scheme or of the
    // module's configuration where it reads one of them. Two parts say nothing about the others: the
    // kernel's part of a configuration, which it reads in every room, and a logo, which it reads with
    // the scheme of the logo wherever the logo lies. (The kernel shows it the scheme side of such a logo
    // too, a part lies in every room of its whole; the hook does not count on it.)
    // A logo that got a scheme type in this order is
    // therefore no proof that the type is gone again. One that was changed as a scheme passes: a
    // writer of the part `colors:Scheme` reads it, unless a block takes `read` away.
    let got_scheme = has(params, |e| {
        e.get("type").and_then(Value::as_str) == Some(SCHEME)
            && e.get("on").and_then(Value::as_str) == Some("create")
    });
    let complete = seen
        .as_ref()
        .is_some_and(|v| part_types(v).any(|t| t != MODULE_CONFIG && (t != LOGO || !got_scheme)));
    let Some(view) = seen.map_or_else(|| get(conn, id), |v| Ok(Some(v)))? else {
        return Ok(());
    };
    let writer = Writer::new(conn, &sys);
    let is_scheme = |v: &Value| !scheme_types(v).is_empty();
    let named = has_event(params, "type", SCHEME);
    match showing(conn, id, &view, named, is_scheme)? {
        Some(v) if shows_scheme(&v) => scheme(&writer, &v)?,
        // the type without the part that holds the marks
        Some(_) => return Err(cannot_tell(id)),
        // none is left (detached in the same order), nothing to check
        None if !named || complete => {}
        // or there is one that nobody here may read
        None => return Err(cannot_tell(id)),
    }
    let named = has_event(params, "type", LOGO);
    let shown = showing(conn, id, &view, named, |v| carries(v, LOGO))?;
    if named || shown.is_some() {
        let wrote_content = has_event(params, "on", "content");
        logo(&writer, id, shown.as_ref().unwrap_or(&view), wrote_content)?;
    }
    Ok(())
}

/// Whether a view names type `ty` as one the object carries explicitly. The kernel names the types
/// an object was given, not their supertypes (`colors:Scheme` never stands there); `implied` marks a
/// type another one brought. A subtype another module derives from a scheme type is therefore not
/// taken for that scheme type.
pub(crate) fn carries(view: &Value, ty: &str) -> bool {
    view.get("types")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|t| t.get("implied").and_then(Value::as_bool) != Some(true))
        .any(|t| t.get("type").and_then(Value::as_str) == Some(ty))
}

/// The types of the parts a view shows.
pub(crate) fn part_types(view: &Value) -> impl Iterator<Item = &str> {
    let parts = view.get("parts").and_then(Value::as_array);
    let parts = parts.into_iter().flatten();
    parts.filter_map(|p| p.get("type").and_then(Value::as_str))
}

/// Whether a view shows the part `colors:Scheme`, which holds the marks of a built-in scheme. Its
/// reader sees every scheme type of the object as well.
pub(crate) fn shows_scheme(view: &Value) -> bool {
    part_types(view).any(|t| t == SCHEME)
}

/// The refusal at the end of an order when no view shows what object `id` holds.
fn cannot_tell(id: &str) -> String {
    error("colors.unreadable", None, Some(id), Map::new())
}

/// The scheme types a view names (an object can carry both).
fn scheme_types(view: &Value) -> Vec<&'static str> {
    TYPES.into_iter().filter(|ty| carries(view, ty)).collect()
}

/// The view that shows a side of object `id`: `view` when it does, else, when an event `named` that
/// side, the view of the hook's handle if that one does. A view leaves out the types its reader may
/// not read.
fn showing<H: Host>(
    conn: &H,
    id: &str,
    view: &Value,
    named: bool,
    shows: impl Fn(&Value) -> bool,
) -> Result<Option<Value>, String> {
    if shows(view) {
        return Ok(Some(view.clone()));
    }
    if !named {
        return Ok(None);
    }
    Ok(get(conn, id)?.filter(|v| shows(v)))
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
    match get(sys, id)? {
        Some(view) => Ok(Some(view)),
        None => get(conn, id),
    }
}

/// The view of object `id` for one handle, `None` for `object.not_found` and for an object the order
/// deleted: the kernel shows that one as it was before the order, marked `deleted`.
pub(crate) fn get<H: Host>(h: &H, id: &str) -> Result<Option<Value>, String> {
    match h.get(id) {
        Ok(text) => {
            let view = parse(&text, "get")?;
            let gone = view.get("deleted") == Some(&Value::Bool(true));
            Ok((!gone).then_some(view))
        }
        Err(e) if not_found(&e) => Ok(None),
        Err(e) => Err(e),
    }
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

/// The attributes of the part `colors:Scheme` of a view and of the part of scheme type `own` (the
/// other scheme type and other modules' types on the object left out: two parts can declare an
/// attribute of the same name).
fn scheme_attributes(view: &Value, own: &str) -> Map<String, Value> {
    let mut out = Map::new();
    for part in view
        .get("parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let ty = part.get("type").and_then(Value::as_str).unwrap_or_default();
        if ty != SCHEME && ty != own {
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

/// A scheme on the end state of the order, `view`.
fn scheme<H: Host>(writer: &Writer<H>, view: &Value) -> Result<(), String> {
    let sys = writer.sys;
    if builtin(&scheme_attributes(view, SCHEME)) && !writer.is_carrier() {
        return Err(readonly("builtin"));
    }
    let builtin_room = room(sys, ROOM_BUILTIN)?;
    let in_builtin = lies_in(sys, view, &builtin_room)?;
    if in_builtin && !writer.is_carrier() {
        // colors-builtin belongs to the module
        return Err(readonly("builtin"));
    }
    let types = scheme_types(view);
    let Some(ty) = types.first() else {
        return Ok(());
    };
    let mut attrs = scheme_attributes(view, ty);
    attrs.insert("type".into(), json!(ty));
    for end in ["origin", "supersedes"] {
        if let Some(target) = reference(view, end) {
            attrs.insert(end.into(), target);
        }
    }
    let scheme = read_stored(&attrs).map_err(|e| from_logic(&e))?;
    let own = in_builtin && created_by(view) == Some(writer.carrier());
    if !own {
        // every other scheme is held to the rule of the room `colors`
        validate_room(&scheme, "colors").map_err(|e| from_logic(&e))?;
    }
    if types.len() > 1 {
        return Err(from_logic(&colors_logic::Error {
            error: "colors.definition",
            hint: format!(
                "an object is a base scheme or a signal scheme, not both: detach {} or {}",
                TYPES[0], TYPES[1]
            ),
            field: Some("type".into()),
            target: None,
        }));
    }
    colors_logic::validate(&scheme).map_err(|e| from_logic(&e))
}

/// Delete of a scheme or `detach` of a scheme type (`op` of `params` tells which), on the state
/// before it. A `detach` needs an object the writer reads, as an [`attach`] does, for the same
/// reasons.
fn delete<H: Host>(conn: &H, id: &str, params: &Value) -> Result<(), String> {
    let detach = op_text(params, "op") == Some("detach");
    if detach {
        known(conn, id, params)?;
    }
    let sys = conn.impersonate(CARRIER)?;
    // the view that shows the marks
    let view = match view_of(&sys, conn, id)? {
        Some(view) => showing(conn, id, &view, true, shows_scheme)?,
        None => None,
    };
    let Some(view) = view else {
        // the kernel runs the hook for schemes that exist only: whether this one is built in cannot
        // be told
        return untold(conn, id, params, detach);
    };
    let writer = Writer::new(conn, &sys);
    if builtin(&scheme_attributes(&view, SCHEME)) && !writer.is_carrier() {
        return keep_builtin(conn, id, detach);
    }
    let builtin_room = room(&sys, ROOM_BUILTIN)?;
    if lies_in(&sys, &view, &builtin_room)? && !writer.is_carrier() {
        return keep_builtin(conn, id, detach);
    }
    if detach
        && op_text(params, "type") == Some(TYPES[0])
        && let Some(config) = reference(&view, "colorSchemeOf")
    {
        // `colorScheme` would go on naming what is no base scheme
        let config = config.as_str().ok_or_else(|| kernel_answer("get"))?;
        let readable = matches!(get(conn, config), Ok(Some(_)));
        return Err(kind_fixed("colorScheme", readable.then_some(config)));
    }
    Ok(())
}

/// The end of a transaction: a scheme that lost `colors:BaseScheme` in it is named by no
/// configuration as `colorScheme`. The hook before the `detach` saw the state of its own request
/// only; a configuration may have named the scheme since, in this transaction or in an order that
/// ended while it was open.
///
/// The kernel gives no handle of a writer here: `conn` is the module's system account. So the
/// refusal names neither the configuration nor anything about it, only the scheme that was changed
/// (`object`). An object this account cannot read at the end is refused as well: what is left may be a
/// logo without a scheme or a type of another module, and whether a configuration names it cannot be
/// told. A configuration this account cannot read is not seen.
fn transaction<H: Host>(conn: &H, params: &Value) -> Result<(), String> {
    for (id, change) in changes(params)? {
        let detached = change.get("detached").and_then(Value::as_array);
        let mut detached = detached.into_iter().flatten();
        if !detached.any(|t| t.as_str() == Some(TYPES[0])) {
            continue;
        }
        // `changes` left out what is deleted, so an object without a view exists and is out of reach
        let sound = get(conn, id)?.is_some_and(|view| {
            carries(&view, TYPES[0]) || reference(&view, "colorSchemeOf").is_none()
        });
        if !sound {
            return Err(at_end("colors.kind_fixed", id));
        }
    }
    Ok(())
}

/// The objects a hook of phase `transaction` lists in `changed` that still exist: id and entry.
pub(crate) fn changes(params: &Value) -> Result<Vec<(&str, &Value)>, String> {
    let bad = || params_error("changed");
    let list = params
        .get("changed")
        .and_then(Value::as_array)
        .ok_or_else(bad)?;
    let mut out = Vec::new();
    for change in list {
        let id = change.get("id").and_then(Value::as_str).ok_or_else(bad)?;
        if change.get("deleted").and_then(Value::as_bool) != Some(true) {
            out.push((id, change));
        }
    }
    Ok(out)
}

/// The refusal `error_id` at the end of a transaction for `colorScheme`: `object` is the changed
/// object, which a transaction with many needs to find the place. No `target`: whether the writer
/// may read the other end cannot be told there.
pub(crate) fn at_end(error_id: &str, object: &str) -> String {
    let mut p = Map::new();
    p.insert("object".into(), json!(object));
    error(error_id, Some("colorScheme"), None, p)
}

/// The answer to a delete or `detach` of a built-in scheme: `colors.builtin_readonly` for a writer who
/// reads it, for a delete with the hint for it. Anyone else gets the answer of [`unseen`].
fn keep_builtin<H: Host>(conn: &H, id: &str, detach: bool) -> Result<(), String> {
    match readable(conn, id) {
        Ok(()) if detach => Err(readonly("builtin")),
        Ok(()) => Err(error_with_hint(
            "colors.builtin_readonly",
            "error-builtin-readonly-delete-hint",
            Some("builtin"),
        )),
        Err(e) => unseen(conn, id, e),
    }
}

/// The answer to a delete or `detach` of a scheme whose marks no view shows. An object the same order
/// created passes. Anything else may be a built-in scheme: a `detach` is refused, a delete gets the
/// answer of [`unseen`]. A writer who reads another part of the object is told which one is missing.
fn untold<H: Host>(conn: &H, id: &str, params: &Value, detach: bool) -> Result<(), String> {
    if local(id, params) {
        return Ok(());
    }
    let e = match readable(conn, id) {
        Err(e) => e,
        Ok(()) => json!({
            "error_id": "object.not_found",
            "description": "The part colors:Scheme of this object cannot be read.",
            "params": { "id": id },
            "hint": "Deleting a scheme outside the rooms of the colors module needs the right to read colors:Scheme there.",
            "status": 404,
        })
        .to_string(),
    };
    if detach { Err(e) } else { unseen(conn, id, e) }
}

/// The answer to a delete the hook does not let pass, for a writer to whom the kernel refused the
/// object with `e`. Without the right to delete it the hook says nothing: the kernel then refuses the
/// delete itself, with its answer for an unknown id. With that right the kernel would delete the
/// object, frozen or not, so the hook refuses with `e`.
pub(crate) fn unseen<H: Host>(conn: &H, id: &str, e: String) -> Result<(), String> {
    if not_found(&e) && !conn.may(id, "delete", None)? {
        return Ok(());
    }
    Err(e)
}

/// A logo on the end state of the order, `view`; `wrote_content`: the order wrote content to it.
fn logo<H: Host>(
    writer: &Writer<H>,
    id: &str,
    view: &Value,
    wrote_content: bool,
) -> Result<(), String> {
    let (conn, sys) = (writer.conn, writer.sys);
    // a logo lies where its scheme lies: in colors-builtin only the system account writes (every
    // scheme the view names at the end, should a link add a second one)
    let wholes: Vec<String> = view
        .pointer("/references/scheme")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let mut builtin_room: Option<String> = None;
    for whole in &wholes {
        let Some(scheme) = view_of(sys, conn, whole)? else {
            continue;
        };
        if builtin_room.is_none() {
            builtin_room = Some(room(sys, ROOM_BUILTIN)?);
        }
        let r = builtin_room.as_deref().unwrap_or_default();
        if lies_in(sys, &scheme, r)? && !writer.is_carrier() {
            return Err(readonly("builtin"));
        }
    }
    let shown = |v: &Value| v.get("content").filter(|c| !c.is_null()).cloned();
    let content = match shown(view) {
        Some(c) => c,
        None if !wrote_content => return Ok(()),
        None => {
            // content written, none in the system account's view: the writer's view, else what
            // was stored cannot be told
            let theirs = get(conn, id)?.and_then(|v| shown(&v));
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
