//! A fake kernel for the unit tests of the component's flows. It fails where the kernel fails, so
//! that a test that passes here does not hide a refusal of the kernel:
//!
//! - **Identities, rights and rooms.** The rights come from the profiles of `i3cm/module.ts`
//!   (with their `includes`): the carrier `colors:system` holds `colors:keeper`, the person
//!   `colors:designer`. A right acts at its room (`colors`, `colors-builtin`, or `root` for all);
//!   nobody of the module reads the room [`ROOM_OTHER`]. `get`, `query` and every operation of an
//!   order check them. As in the kernel, a view names the object's room in `rooms` only when the
//!   identity may read the room itself (`read` on `base:Room` at the root, for the module's rooms
//!   under the root); otherwise `rooms` is empty and `room` null. Further rights of an identity can
//!   be added for a test (`extra_rights`).
//!   The [`READER`] holds `colors:reader`, the [`OUTSIDER`] no profile of the module.
//! - **The open order is all or nothing.** All `order` calls of one operation write into one open
//!   order, which later calls and reads see. A refused call aborts the whole order: what every
//!   call of the operation wrote is rolled back, and the operation fails with that error even if
//!   the module goes on. [`Fake::end`] is the end of the operation: the kernel's checks run on the
//!   objects the operation wrote, `@uniqueIn("room")` of `key` (`integrity.not_unique`), one live
//!   `colors:Config` (`config.exists`), required references and cardinalities
//!   (`integrity.violated`), and only then is the order kept. Each `order` call answers
//!   `conflicts`: keys its objects share with another object in their room now.
//! - **Data sources only read.** With [`State::read_only`] (an operation marked `dataSource`)
//!   `order` is refused with `module.read_only`, which aborts the order.
//! - **Writes name what the object has.** `create` takes the room's id or the name of a room of
//!   the module (`colors`, `colors-builtin`); `update` takes only types the object carries (its
//!   explicit type or `colors:Scheme` above it, `type.not_attached` otherwise), and for
//!   `colors:Scheme` only the attributes that type declares (`attribute.unknown`).
//! - **Values come back in the kernel's forms** ([`kernel_value`]): `Text<"MD">` as
//!   `{"format", "content"}`, `Decimal` as a string (inside structs too), `Int` as a number.
//! - **References** are checked against [`REFERENCES`], which a test compares with
//!   `i3cm/types/colors.ts`: the name, the direction (holder type at `from`), the type of the
//!   target, single or list, and the cardinality of the other end.
//! - **Frozen objects.** A write to one is left out and counted (`frozen_skipped`) in a lifecycle
//!   order, as the kernel does for `activate` and `upgrade`, and refused with `object.frozen`
//!   otherwise.
//! - **Queries** take `{"equals": {…}}` (an array) and `{"where": "<attr> = <value>", "after",
//!   "limit"}` (a page `{"items", "next"}`, `next` set when the page is full, as the kernel
//!   pages by key).
//!
//! - **`may`** answers `read` and `history` from the same rights, at the object's room; an
//!   object the identity cannot read gives `false`. A right names an art or `*` (every art but
//!   `backup`) and a type or `*`; a right on a supertype does not reach its subtypes here, so a
//!   test names the explicit type. An object has one room: a second place, which the kernel
//!   allows, is not modelled; a test that needs one writes the view's `rooms` itself.
//! - **Modules.** `modules()` answers [`State::modules`] in the kernel's form
//!   `[{"name", "active", "mandatory", "color"}]`, for every identity and also on a read-only
//!   handle (it needs no right); [`State::failures`] lets it fail.
//! - **References.** `get` names the filled reference ends of the holder (`references`), readable
//!   targets only; `query` names them only with `"references": true` in a paged filter.
//!
//! Host functions that no flow uses yet (`ends`, `content`, `person_settings`) are not modelled:
//! they panic, so the step that first needs one has to model it against the kernel.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::{Map, Value, json};

use crate::host::Host;

pub const CARRIER: &str = "colors:system";
pub const PERSON: &str = "person:ada";
/// A person with `colors:reader` only.
pub const READER: &str = "person:ben";
/// A person without any profile of the module.
pub const OUTSIDER: &str = "person:cyd";
/// A tenant administrator: the kernel's guardian profile `base:admin`, here as its rights on
/// objects: everything at the root, `history` and reading rooms included, but no `freeze`.
pub const GUARDIAN: &str = "person:gus";
pub const ROOM_CUSTOM: &str = "00000000-0000-4000-8000-00000000c010";
pub const ROOM_BUILTIN: &str = "00000000-0000-4000-8000-00000000b111";
/// A room of the tenant that no identity of the module can read.
pub const ROOM_OTHER: &str = "00000000-0000-4000-8000-0000000000ff";

/// Attributes `colors:Scheme` declares; the rest of a scheme's attributes belong to its subtype.
const SCHEME_ATTRIBUTES: [&str; 9] = [
    "key",
    "family",
    "title",
    "summary",
    "colorModel",
    "derivation",
    "format",
    "builtin",
    "edition",
];

/// A reference of the model: name, type of the holder (the datum end), type of the target, a
/// list, required (exactly one target), and the most holders one target may have (`None`: any).
pub type Reference = (
    &'static str,
    &'static str,
    &'static str,
    bool,
    bool,
    Option<usize>,
);

/// The references of the colors module and the one of `base` it links (`colorScheme`).
pub const REFERENCES: [Reference; 8] = [
    (
        "colors:Scheme.origin",
        "colors:Scheme",
        "colors:Scheme",
        false,
        false,
        None,
    ),
    (
        "colors:Scheme.supersedes",
        "colors:Scheme",
        "colors:Scheme",
        false,
        false,
        Some(1),
    ),
    (
        "colors:Logo.scheme",
        "colors:Logo",
        "colors:BaseScheme",
        false,
        true,
        Some(1),
    ),
    (
        "colors:Config.allowed",
        "colors:Config",
        "colors:BaseScheme",
        true,
        false,
        None,
    ),
    (
        "colors:Config.signal",
        "colors:Config",
        "colors:SignalScheme",
        false,
        true,
        None,
    ),
    (
        "colors:Config.contrastScheme",
        "colors:Config",
        "colors:BaseScheme",
        false,
        false,
        None,
    ),
    (
        "colors:Settings.scheme",
        "colors:Settings",
        "colors:BaseScheme",
        false,
        false,
        None,
    ),
    (
        "base:ModuleConfig.colorScheme",
        "base:ModuleConfig",
        "*",
        false,
        false,
        None,
    ),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub who: String,
    pub function: &'static str,
    pub arg: String,
}

#[derive(Clone, Debug)]
pub struct Obj {
    pub ty: String,
    pub room: String,
    pub attrs: Map<String, Value>,
    /// reference name → target ids
    pub links: BTreeMap<String, Vec<String>>,
    pub frozen: bool,
    pub version: u64,
}

/// What the order calls change; copied for each call and kept only on success.
#[derive(Clone, Default)]
pub struct Store {
    pub objects: BTreeMap<String, Obj>,
    pub frozen_skipped: u32,
    next: u64,
    txn: u64,
}

#[derive(Default)]
pub struct State {
    /// what is committed
    pub store: Store,
    /// the open order of the running operation, once it has written
    pub open: Option<Store>,
    /// the error of a refused `order` call: the operation fails with it
    pub aborted: Option<String>,
    /// the operation is a data source: `order` is refused
    pub read_only: bool,
    /// what `modules()` answers
    pub modules: Value,
    /// host functions that fail with the given error: `"modules"`
    pub failures: BTreeMap<String, String>,
    pub calls: Vec<Call>,
    pub may_impersonate: bool,
    pub lifecycle: bool,
    /// an error the next `order` call answers with
    pub fail_order: Option<String>,
    /// answers given instead of the model's: `"rooms"` or `"query <type>"`
    pub answers: BTreeMap<String, String>,
    /// the most objects a page of `query` holds, below the `limit` asked for
    pub page_cap: Option<usize>,
    /// rights an identity holds beside those of its profile in the manifest
    pub extra_rights: Vec<(String, Right)>,
}

/// A right of a profile: arts on types at a room path (`root`, `colors`, `colors-builtin`).
#[derive(Clone, Debug, PartialEq)]
pub struct Right {
    pub arts: Vec<String>,
    pub types: Vec<String>,
    pub room: String,
}

impl Right {
    pub fn new(arts: &[&str], types: &[&str], room: &str) -> Right {
        Right {
            arts: arts.iter().map(|a| a.to_string()).collect(),
            types: types.iter().map(|t| t.to_string()).collect(),
            room: room.into(),
        }
    }
}

/// The strings of the list `key: [ … ]` in a line of the manifest.
fn list_in(line: &str, key: &str) -> Vec<String> {
    line.split(&format!("{key}: ["))
        .nth(1)
        .and_then(|r| r.split(']').next())
        .map(|l| {
            l.split('"')
                .skip(1)
                .step_by(2)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The profiles of `i3cm/module.ts`: qualified name, included profiles, rights.
pub fn manifest_profiles() -> Vec<(String, Vec<String>, Vec<Right>)> {
    let manifest = include_str!("../../../i3cm/module.ts");
    let section = manifest
        .split("export const profiles")
        .nth(1)
        .and_then(|s| s.split("\n];").next())
        .unwrap_or_default();
    let mut out: Vec<(String, Vec<String>, Vec<Right>)> = Vec::new();
    for line in section.lines() {
        if line.contains("assign:") {
            let name = line
                .split("name: \"")
                .nth(1)
                .and_then(|r| r.split('"').next());
            out.push((
                format!("colors:{}", name.unwrap_or_default()),
                list_in(line, "includes"),
                Vec::new(),
            ));
        }
        if line.contains("sign: \"+\"")
            && let Some(last) = out.last_mut()
        {
            let room = line
                .split("room: \"")
                .nth(1)
                .and_then(|r| r.split('"').next());
            last.2.push(Right {
                arts: list_in(line, "art"),
                types: list_in(line, "types"),
                room: room.unwrap_or_default().to_string(),
            });
        }
    }
    out
}

/// The rights of a profile with those of the profiles it includes; `base:admin` as the kernel
/// declares it (`types/base/module.ts`), without its rights in park rooms.
pub fn profile_rights(profile: &str) -> Vec<Right> {
    if profile == "base:admin" {
        let arts = [
            "read", "write", "create", "place", "remove", "delete", "grant", "history",
        ];
        return vec![Right::new(&arts, &["*"], "root")];
    }
    let profiles = manifest_profiles();
    let mut out = Vec::new();
    let mut todo = vec![profile.to_string()];
    while let Some(p) = todo.pop() {
        if let Some((_, includes, rights)) = profiles.iter().find(|(n, ..)| *n == p) {
            out.extend(rights.iter().cloned());
            todo.extend(includes.iter().cloned());
        }
    }
    out
}

/// The profile an identity of the tests holds: the carrier the one of the manifest's carrier,
/// the person `colors:designer`.
fn profile_of(me: &str) -> &'static str {
    match me {
        CARRIER => "colors:keeper",
        PERSON => "colors:designer",
        READER => "colors:reader",
        GUARDIAN => "base:admin",
        _ => "",
    }
}

/// The path of a room of the fake.
fn path_of(room: &str) -> &'static str {
    match room {
        ROOM_CUSTOM => "colors",
        ROOM_BUILTIN => "colors-builtin",
        _ => "other",
    }
}

/// The id of a room an order names: its id, or the name of a room of the module, as the kernel
/// takes it in `create`.
fn room_id(room: &str) -> String {
    match room {
        "colors" => ROOM_CUSTOM.into(),
        "colors-builtin" => ROOM_BUILTIN.into(),
        other => other.into(),
    }
}

/// Whether `rights` grant `art` on the explicit type `ty` in `room`; the art `*` grants every art
/// but `backup`, as in the kernel.
fn may(rights: &[Right], art: &str, ty: &str, room: &str) -> bool {
    rights.iter().any(|r| {
        r.arts
            .iter()
            .any(|a| a == art || (a == "*" && art != "backup"))
            && r.types.iter().any(|t| t == ty || t == "*")
            && (r.room == "root" || r.room == path_of(room))
    })
}

/// Whether a view names the rooms of the module to the holder of `rights`: the kernel names only
/// rooms the caller may read as objects, by an assignment at the room or `read` on `base:Room` at
/// a room above it. The module's rooms lie under the root, and carriers are assigned at the root
/// and the park room, so only `read` on `base:Room` at `root` names them.
pub fn names_rooms(rights: &[Right]) -> bool {
    rights.iter().any(|r| {
        r.arts.iter().any(|a| a == "read")
            && r.types.iter().any(|t| t == "base:Room" || t == "*")
            && r.room == "root"
    })
}

/// Whether type `ty` is `of` or one of its subtypes.
pub fn is_a(ty: &str, of: &str) -> bool {
    ty == of
        || of == "*"
        || (of == "colors:Scheme" && (ty == "colors:BaseScheme" || ty == "colors:SignalScheme"))
        || (of == "base:ModuleConfig" && ty == "colors:Config")
        || (of == "base:PersonSettings" && ty == "colors:Settings")
}

/// `Decimal` attributes and struct fields of the colors types.
const DECIMALS: [&str; 16] = [
    "l",
    "c",
    "h",
    "darkL",
    "darkC",
    "darkH",
    "amount",
    "chroma",
    "l0",
    "l1",
    "cf",
    "add",
    "min",
    "max",
    "surfaceLight",
    "surfaceDark",
];
/// `Int` attributes.
const INTS: [&str; 3] = ["format", "edition", "length"];

/// A value as the kernel stores and answers it (`normalize` of the kernel's values): `Text<"MD">`
/// as `{"format": "MD", "content"}`, also when written as a string; `Decimal` as a string, also
/// inside structs and when written as a number (the digits as given, as `rust_decimal` keeps
/// them); `Int` as a number; struct fields that are `null` left out.
fn kernel_value(name: &str, v: &Value) -> Value {
    match (name, v) {
        ("summary", Value::String(c)) => json!({ "format": "MD", "content": c }),
        (n, Value::Number(x)) if DECIMALS.contains(&n) => json!(x.to_string()),
        (n, Value::String(t)) if INTS.contains(&n) => {
            t.parse::<i64>().map_or(v.clone(), |i| json!(i))
        }
        (_, Value::Array(a)) => Value::Array(a.iter().map(|x| kernel_value(name, x)).collect()),
        (_, Value::Object(o)) if name != "summary" => Value::Object(
            o.iter()
                .filter(|(_, x)| !x.is_null())
                .map(|(k, x)| (k.clone(), kernel_value(k, x)))
                .collect(),
        ),
        _ => v.clone(),
    }
}

/// The attributes of a write as the kernel stores them; `null` means absent.
pub(crate) fn stored(attrs: &Value) -> Map<String, Value> {
    attrs
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| (k.clone(), kernel_value(k, v)))
        .collect()
}

fn kernel_error(id: &str, status: u16, params: Value) -> String {
    json!({ "error_id": id, "description": id, "params": params, "status": status }).to_string()
}

impl Store {
    fn new_id(&mut self) -> String {
        self.next += 1;
        format!("00000000-0000-4000-8000-{:012x}", self.next)
    }

    /// Ids of live objects of a type, in id order.
    pub fn ids_of(&self, ty: &str) -> Vec<String> {
        self.objects
            .iter()
            .filter(|(_, o)| is_a(&o.ty, ty))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The id of the object with this key in this room.
    pub fn by_key(&self, room: &str, key: &str) -> Option<String> {
        self.objects
            .iter()
            .find(|(_, o)| {
                o.room == room && o.attrs.get("key").and_then(Value::as_str) == Some(key)
            })
            .map(|(id, _)| id.clone())
    }

    /// The view of an object, as `get` and `query` answer it; `rooms` names the object's room only
    /// when the caller may read the room ([`names_rooms`]), as in the kernel. With `references`
    /// (the rights of the caller) the filled ends of the holder whose targets the caller may read,
    /// as `get` names them and `query` with `"references": true`; `None`: no `references`.
    pub fn view(&self, id: &str, rooms: bool, references: Option<&[Right]>) -> Value {
        let o = &self.objects[id];
        let mut parts = Vec::new();
        if is_a(&o.ty, "colors:Scheme") {
            let (mine, rest): (Map<String, Value>, Map<String, Value>) = o
                .attrs
                .clone()
                .into_iter()
                .partition(|(k, _)| SCHEME_ATTRIBUTES.contains(&k.as_str()));
            parts.push(json!({ "type": "colors:Scheme", "attributes": mine }));
            parts.push(json!({ "type": o.ty, "attributes": rest }));
        } else {
            parts.push(json!({ "type": o.ty, "attributes": o.attrs }));
        }
        let mut v = json!({
            "id": id, "room": if rooms { json!(o.room) } else { Value::Null },
            "rooms": if rooms { json!([o.room]) } else { json!([]) },
            "types": [{ "type": o.ty, "implied": false }],
            "parts": parts, "frozen": o.frozen, "_version": o.version,
        });
        if let Some(rights) = references {
            let references: Map<String, Value> = o
                .links
                .iter()
                .map(|(r, ts)| {
                    let seen: Vec<&String> = ts
                        .iter()
                        .filter(|t| {
                            self.objects
                                .get(*t)
                                .is_some_and(|x| may(rights, "read", &x.ty, &x.room))
                        })
                        .collect();
                    (r.rsplit('.').next().unwrap_or(r).to_string(), json!(seen))
                })
                .filter(|(_, ts)| ts.as_array().is_some_and(|a| !a.is_empty()))
                .collect();
            v["references"] = Value::Object(references);
        }
        v
    }

    /// What the objects `written` share in `@uniqueIn("room")` (the `key` of a scheme) with
    /// another object in their room, in the form of the kernel's `conflicts`; `id` only for an
    /// object the caller may read.
    fn conflicts(&self, written: &[String], rights: &[Right]) -> Vec<Value> {
        let mut out = Vec::new();
        for id in written {
            let Some(o) = self.objects.get(id) else {
                continue;
            };
            let Some(k) = o.attrs.get("key").and_then(Value::as_str) else {
                continue;
            };
            for (other, p) in &self.objects {
                if other != id
                    && p.room == o.room
                    && is_a(&p.ty, "colors:Scheme")
                    && p.attrs.get("key").and_then(Value::as_str) == Some(k)
                {
                    let mut c = json!({
                        "error_id": "integrity.not_unique", "object": id, "type": "colors:Scheme",
                        "attribute": "key", "room": o.room,
                    });
                    if may(rights, "read", &p.ty, &p.room) {
                        c["id"] = json!(other);
                    }
                    out.push(c);
                }
            }
        }
        out
    }

    /// A write to `id` that touches a frozen object: `Ok(true)` when it is left out (lifecycle).
    fn frozen(&mut self, id: &str, lifecycle: bool) -> Result<bool, String> {
        if self.objects.get(id).is_some_and(|o| o.frozen) {
            if lifecycle {
                self.frozen_skipped += 1;
                return Ok(true);
            }
            return Err(kernel_error("object.frozen", 409, json!({ "id": id })));
        }
        Ok(false)
    }

    /// The checks the kernel runs at the end of an order, over the objects the order wrote
    /// (`txn`): unique keys per room, one configuration, required references and cardinalities.
    fn check_end(&self, txn: u64) -> Result<(), String> {
        let touched = |o: &Obj| o.version == txn;
        for (id, o) in self.objects.iter().filter(|(_, o)| touched(o)) {
            let Some(k) = o.attrs.get("key").and_then(Value::as_str) else {
                continue;
            };
            if let Some((existing, _)) = self.objects.iter().find(|(other, p)| {
                *other != id
                    && p.room == o.room
                    && is_a(&p.ty, "colors:Scheme")
                    && p.attrs.get("key").and_then(Value::as_str) == Some(k)
            }) {
                return Err(kernel_error(
                    "integrity.not_unique",
                    409,
                    json!({ "existing": existing, "attribute": "key", "value": k }),
                ));
            }
        }
        let configs = self.ids_of("colors:Config");
        if configs.len() > 1 && configs.iter().any(|id| touched(&self.objects[id])) {
            return Err(kernel_error(
                "config.exists",
                409,
                json!({ "type": "colors:Config" }),
            ));
        }
        let violated = |id: &str, name: &str| {
            kernel_error(
                "integrity.violated",
                409,
                json!({ "reason": "cardinality.violated", "id": id, "reference": name }),
            )
        };
        for (name, holder, _, list, required, most) in REFERENCES {
            let mut held: BTreeMap<&String, Vec<&Obj>> = BTreeMap::new();
            for (id, o) in self.objects.iter().filter(|(_, o)| is_a(&o.ty, holder)) {
                let targets = o.links.get(name).map_or(0, Vec::len);
                if touched(o) && ((required && targets == 0) || (!list && targets > 1)) {
                    return Err(violated(id, name));
                }
                for t in o.links.get(name).into_iter().flatten() {
                    held.entry(t).or_default().push(o);
                }
            }
            if let Some(m) = most
                && let Some((t, _)) = held
                    .iter()
                    .find(|(_, hs)| hs.len() > m && hs.iter().any(|h| touched(h)))
            {
                return Err(violated(t, name));
            }
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Fake {
    pub state: Rc<RefCell<State>>,
    pub me: String,
}

impl Fake {
    /// A tenant with the module's rooms and nothing in them; the handle acts as `me`, and its
    /// orders are lifecycle orders.
    pub fn tenant(me: &str) -> Fake {
        Fake {
            state: Rc::new(RefCell::new(State {
                may_impersonate: true,
                lifecycle: true,
                modules: json!([
                    { "name": "base", "active": true, "mandatory": true, "color": null },
                    { "name": "tasks", "active": true, "mandatory": true, "color": { "start": 1 } },
                    { "name": "colors", "active": true, "mandatory": true, "color": { "start": 22 } },
                    { "name": "mail", "active": false, "mandatory": false, "color": { "start": 9 } },
                ]),
                ..State::default()
            })),
            me: me.into(),
        }
    }

    fn log(&self, function: &'static str, arg: impl Into<String>) {
        self.state.borrow_mut().calls.push(Call {
            who: self.me.clone(),
            function,
            arg: arg.into(),
        });
    }

    /// Puts an object into the tenant directly, without hooks or checks.
    pub fn put(&self, ty: &str, room: &str, attrs: Value, frozen: bool) -> String {
        let mut s = self.state.borrow_mut();
        let store = &mut s.store;
        let id = store.new_id();
        store.txn += 1;
        let version = store.txn;
        store.objects.insert(
            id.clone(),
            Obj {
                ty: ty.into(),
                room: room.into(),
                attrs: stored(&attrs),
                links: BTreeMap::new(),
                frozen,
                version,
            },
        );
        id
    }

    /// Links `from` to `to` directly.
    pub fn put_link(&self, reference: &str, from: &str, to: &str) {
        let mut s = self.state.borrow_mut();
        let o = s.store.objects.get_mut(from).expect("object");
        o.links.entry(reference.into()).or_default().push(to.into());
    }

    pub fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }

    /// What is committed.
    pub fn store(&self) -> Store {
        self.state.borrow().store.clone()
    }

    /// A handle on the same tenant acting as `me`.
    pub fn as_(&self, me: &str) -> Fake {
        Fake {
            state: self.state.clone(),
            me: me.into(),
        }
    }

    /// The end of an operation that answered `result`, as the kernel ends its order: an error
    /// discards the open order; after a refused `order` call the operation fails with that
    /// refusal; otherwise the checks at the end of the order run over everything the operation
    /// wrote, and the order is kept only if they pass.
    pub fn end(&self, result: Result<String, String>) -> Result<String, String> {
        let (open, aborted) = {
            let mut s = self.state.borrow_mut();
            (s.open.take(), s.aborted.take())
        };
        let out = result?;
        if let Some(e) = aborted {
            return Err(e);
        }
        if let Some(store) = open {
            store.check_end(store.txn)?;
            self.state.borrow_mut().store = store;
        }
        Ok(out)
    }

    /// Ends an `order` call with an error: the whole open order is gone.
    fn abort(&self, e: String) -> String {
        let mut s = self.state.borrow_mut();
        s.open = None;
        s.aborted = Some(e.clone());
        e
    }

    /// The rights of the handle's identity: its profile in the manifest and any extra ones.
    pub fn rights(&self) -> Vec<Right> {
        let mut rights = profile_rights(profile_of(&self.me));
        let s = self.state.borrow();
        rights.extend(
            s.extra_rights
                .iter()
                .filter(|(who, _)| *who == self.me)
                .map(|(_, r)| r.clone()),
        );
        rights
    }

    /// The view of an object as the handle's identity reads it.
    pub fn view(&self, id: &str) -> Value {
        self.store().view(id, names_rooms(&self.rights()), None)
    }

    fn answer(&self, key: &str) -> Option<String> {
        self.state.borrow().answers.get(key).cloned()
    }

    fn apply(&self, ops: &[Value]) -> Result<Value, String> {
        let lifecycle = self.state.borrow().lifecycle;
        let mut s = {
            let st = self.state.borrow();
            match &st.open {
                Some(open) => open.clone(),
                None => {
                    let mut s = st.store.clone();
                    s.txn += 1;
                    s
                }
            }
        };
        let txn = s.txn;
        let rights = self.rights();
        let mut written: Vec<String> = Vec::new();
        let mut local: BTreeMap<String, String> = BTreeMap::new();
        let mut freeze = Vec::new();
        let resolve = |local: &BTreeMap<String, String>, v: &Value| -> String {
            let x = v.as_str().unwrap_or_default();
            local.get(x).cloned().unwrap_or_else(|| x.to_string())
        };
        let denied = |what: &str, id: &str| {
            kernel_error("rights.denied", 404, json!({ "art": what, "id": id }))
        };
        let not_found = |id: &str| kernel_error("object.not_found", 404, json!({ "id": id }));
        for op in ops {
            match op["op"].as_str().unwrap_or_default() {
                "create" => {
                    let room = room_id(&resolve(&local, &op["room"]));
                    let types = op["types"].as_object().cloned().unwrap_or_default();
                    if types.len() != 1 {
                        return Err(kernel_error("order.bad_op", 400, json!({ "op": "create" })));
                    }
                    let (ty, attrs) = types.into_iter().next().expect("one type");
                    if !may(&rights, "create", &ty, &room) {
                        return Err(denied("create", &room));
                    }
                    let id = s.new_id();
                    s.objects.insert(
                        id.clone(),
                        Obj {
                            ty,
                            room,
                            attrs: stored(&attrs),
                            links: BTreeMap::new(),
                            frozen: false,
                            version: txn,
                        },
                    );
                    written.push(id.clone());
                    local.insert(op["ref"].as_str().unwrap_or_default().into(), id);
                }
                "link" => {
                    let name = op["reference"].as_str().unwrap_or_default();
                    let Some((_, holder, target, ..)) =
                        REFERENCES.iter().find(|r| r.0 == name).copied()
                    else {
                        return Err(kernel_error(
                            "reference.unknown",
                            400,
                            json!({ "reference": name }),
                        ));
                    };
                    let from = resolve(&local, &op["from"]);
                    let to = resolve(&local, &op["to"]);
                    let (Some(f), Some(t)) = (s.objects.get(&from), s.objects.get(&to)) else {
                        return Err(not_found(if s.objects.contains_key(&from) {
                            &to
                        } else {
                            &from
                        }));
                    };
                    if !may(&rights, "read", &t.ty, &t.room) {
                        return Err(not_found(&to));
                    }
                    if !is_a(&f.ty, holder) || !is_a(&t.ty, target) {
                        return Err(kernel_error(
                            "reference.wrong_type",
                            400,
                            json!({ "reference": name, "from": f.ty, "to": t.ty }),
                        ));
                    }
                    if !may(&rights, "write", &f.ty, &f.room) {
                        return Err(denied("write", &from));
                    }
                    if s.frozen(&from, lifecycle)? {
                        continue;
                    }
                    let o = s.objects.get_mut(&from).expect("object");
                    o.links.entry(name.into()).or_default().push(to);
                    o.version = txn;
                }
                "update" => {
                    let id = resolve(&local, &op["id"]);
                    let o = s.objects.get(&id).ok_or_else(|| not_found(&id))?;
                    let (room, ty) = (o.room.clone(), o.ty.clone());
                    if !may(&rights, "write", &ty, &room) {
                        return Err(denied("write", &id));
                    }
                    if s.frozen(&id, lifecycle)? {
                        continue;
                    }
                    for (t, attrs) in op["types"].as_object().into_iter().flatten() {
                        if !is_a(&ty, t) || t == "*" {
                            return Err(kernel_error(
                                "type.not_attached",
                                400,
                                json!({ "type": t, "id": id }),
                            ));
                        }
                        for k in attrs.as_object().into_iter().flatten().map(|(k, _)| k) {
                            if t == "colors:Scheme" && !SCHEME_ATTRIBUTES.contains(&k.as_str()) {
                                return Err(kernel_error(
                                    "attribute.unknown",
                                    400,
                                    json!({ "type": t, "attribute": k }),
                                ));
                            }
                        }
                    }
                    let o = s.objects.get_mut(&id).expect("object");
                    for attrs in op["types"].as_object().into_iter().flat_map(|t| t.values()) {
                        for (k, v) in attrs.as_object().into_iter().flatten() {
                            o.attrs.insert(k.clone(), kernel_value(k, v));
                        }
                    }
                    o.version = txn;
                    written.push(id);
                }
                "delete" => {
                    let id = resolve(&local, &op["id"]);
                    let o = s.objects.get(&id).ok_or_else(|| not_found(&id))?;
                    let (room, ty) = (o.room.clone(), o.ty.clone());
                    if !may(&rights, "delete", &ty, &room) {
                        return Err(denied("delete", &id));
                    }
                    if s.frozen(&id, lifecycle)? {
                        continue;
                    }
                    s.objects.remove(&id);
                    for o in s.objects.values_mut() {
                        for ts in o.links.values_mut() {
                            ts.retain(|t| *t != id);
                        }
                    }
                }
                "freeze" => {
                    let id = resolve(&local, &op["id"]);
                    let o = s.objects.get(&id).ok_or_else(|| not_found(&id))?;
                    let (room, ty) = (o.room.clone(), o.ty.clone());
                    if !may(&rights, "freeze", &ty, &room) {
                        return Err(denied("freeze", &id));
                    }
                    freeze.push(id);
                }
                other => {
                    return Err(kernel_error("order.bad_op", 400, json!({ "op": other })));
                }
            }
        }
        for id in freeze {
            if let Some(o) = s.objects.get_mut(&id)
                && !o.frozen
            {
                o.frozen = true;
                o.version = txn;
            }
        }
        let conflicts = s.conflicts(&written, &rights);
        self.state.borrow_mut().open = Some(s);
        let mut out: Map<String, Value> = local.into_iter().map(|(k, v)| (k, json!(v))).collect();
        out.insert("conflicts".into(), json!(conflicts));
        Ok(Value::Object(out))
    }
}

/// A condition of the form `<attr> = <value>` (`true`, `false`, a number or `'text'`); empty
/// means all.
fn condition(w: &str) -> Result<Option<(String, Value)>, String> {
    if w.trim().is_empty() {
        return Ok(None);
    }
    let bad = || kernel_error("query.bad_filter", 400, json!({ "where": w }));
    let (attr, value) = w.split_once('=').ok_or_else(bad)?;
    let value = value.trim();
    let value = if let Some(t) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        json!(t)
    } else {
        serde_json::from_str(value).map_err(|_| bad())?
    };
    Ok(Some((attr.trim().to_string(), value)))
}

impl Host for Fake {
    fn me(&self) -> String {
        self.log("me", "");
        self.me.clone()
    }

    fn get(&self, id: &str) -> Result<String, String> {
        self.log("get", id);
        let rights = self.rights();
        let s = self.state.borrow();
        let store = s.open.as_ref().unwrap_or(&s.store);
        match store.objects.get(id) {
            Some(o) if may(&rights, "read", &o.ty, &o.room) => Ok(store
                .view(id, names_rooms(&rights), Some(&rights))
                .to_string()),
            _ => Err(kernel_error("object.not_found", 404, json!({ "id": id }))),
        }
    }

    fn query(&self, ty: &str, filter: &str) -> Result<String, String> {
        self.log("query", format!("{ty} {filter}"));
        if let Some(a) = self.answer(&format!("query {ty}")) {
            return Ok(a);
        }
        let f: Value = serde_json::from_str(filter)
            .map_err(|_| kernel_error("query.bad_filter", 400, json!({})))?;
        let rights = self.rights();
        let rooms = names_rooms(&rights);
        let s = self.state.borrow();
        let store = s.open.as_ref().unwrap_or(&s.store);
        let visible: Vec<String> = store
            .ids_of(ty)
            .into_iter()
            .filter(|id| {
                let o = &store.objects[id];
                may(&rights, "read", &o.ty, &o.room)
            })
            .collect();
        if let Some(eq) = f.get("equals").and_then(Value::as_object) {
            let found: Vec<Value> = visible
                .iter()
                .filter(|id| {
                    eq.iter()
                        .all(|(k, v)| store.objects[*id].attrs.get(k) == Some(v))
                })
                .take(200)
                .map(|id| store.view(id, rooms, None))
                .collect();
            return Ok(Value::Array(found).to_string());
        }
        let cond = condition(f.get("where").and_then(Value::as_str).unwrap_or_default())?;
        let after = f.get("after").and_then(Value::as_str).unwrap_or_default();
        let mut limit = f
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(100)
            .clamp(1, 500) as usize;
        if let Some(cap) = s.page_cap {
            limit = limit.min(cap);
        }
        let page: Vec<&String> = visible
            .iter()
            .filter(|id| id.as_str() > after)
            .filter(|id| {
                cond.as_ref()
                    .is_none_or(|(k, v)| store.objects[*id].attrs.get(k) == Some(v))
            })
            .take(limit)
            .collect();
        let next = match page.last() {
            Some(last) if page.len() == limit => json!(last),
            _ => Value::Null,
        };
        let refs = (f.get("references").and_then(Value::as_bool) == Some(true))
            .then_some(rights.as_slice());
        let items: Vec<Value> = page.iter().map(|id| store.view(id, rooms, refs)).collect();
        Ok(json!({ "items": items, "next": next }).to_string())
    }

    fn ends(&self, _id: &str, _end: &str, _offset: u32, _limit: u32) -> Result<String, String> {
        unimplemented!("fake host: ends is not modelled yet")
    }

    fn order(&self, ops: &str) -> Result<String, String> {
        self.log("order", ops);
        let failed = self.state.borrow_mut().fail_order.take();
        if let Some(e) = failed {
            return Err(self.abort(e));
        }
        if self.state.borrow().read_only {
            let e = kernel_error("module.read_only", 400, json!({ "reason": "data source" }));
            return Err(self.abort(e));
        }
        let ops: Value = serde_json::from_str(ops).expect("ops are JSON");
        let ops = ops.as_array().cloned().unwrap_or_default();
        self.apply(&ops)
            .map(|v| v.to_string())
            .map_err(|e| self.abort(e))
    }

    fn impersonate(&self, carrier: &str) -> Result<Self, String> {
        self.log("impersonate", carrier);
        let named = carrier == "system" || carrier == CARRIER;
        if !self.state.borrow().may_impersonate || !named {
            return Err(kernel_error(
                "module.impersonate_denied",
                404,
                json!({ "carrier": carrier }),
            ));
        }
        Ok(Fake {
            state: self.state.clone(),
            me: CARRIER.into(),
        })
    }

    fn rooms(&self) -> Result<String, String> {
        self.log("rooms", "");
        if let Some(a) = self.answer("rooms") {
            return Ok(a);
        }
        Ok(json!({ "colors": ROOM_CUSTOM, "colors-builtin": ROOM_BUILTIN }).to_string())
    }

    fn content(&self, _id: &str) -> Result<Vec<u8>, String> {
        unimplemented!("fake host: content is not modelled yet")
    }

    fn modules(&self) -> Result<String, String> {
        self.log("modules", "");
        let s = self.state.borrow();
        if let Some(e) = s.failures.get("modules") {
            return Err(e.clone());
        }
        Ok(s.modules.to_string())
    }

    fn may(&self, id: &str, art: &str, fallback: Option<&str>) -> Result<bool, String> {
        self.log("may", format!("{id} {art}"));
        assert!(
            (art == "read" || art == "history") && fallback.is_none(),
            "fake host: may is modelled for read and history only"
        );
        let rights = self.rights();
        let s = self.state.borrow();
        let store = s.open.as_ref().unwrap_or(&s.store);
        // `history`, like `read`, on a type of the object in its room; nothing for an object the
        // identity cannot read
        Ok(store.objects.get(id).is_some_and(|o| {
            may(&rights, "read", &o.ty, &o.room) && may(&rights, art, &o.ty, &o.room)
        }))
    }

    fn person_settings(&self) -> Result<String, String> {
        unimplemented!("fake host: person_settings is not modelled yet")
    }
}
