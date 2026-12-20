//! A fake kernel for the unit tests of the component's flows: a small store of objects in rooms
//! with references, freezing and the answers of the host functions in the kernel's JSON form.
//!
//! It records every host call with the identity of the handle that made it, so a test can check
//! which function ran in which order and as whom. It emulates what the flows rely on:
//!
//! - `impersonate("system")` gives a handle of the module's carrier `colors:system`, only when the
//!   test allows it (the operation lists the carrier);
//! - `query` with `{"equals": …}` (an array, at most 200) and with `{"limit": …}` (a page),
//!   over a type and its subtypes, readable objects only; views carry `rooms`, `parts` (each
//!   attribute with the type that declares it) and `frozen`;
//! - `order` with `create`, `link`, `freeze`, `update` and `delete`: local names, `@uniqueIn`
//!   of `key` per room (reported as a conflict, noted for the test), one live `colors:Config`
//!   (`config.exists`), writes in `colors-builtin` only by the carrier (`rights.denied`), and
//!   frozen objects: in a lifecycle order (`lifecycle`) a write to one is left out and counted as
//!   `frozen_skipped`, otherwise `object.frozen`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::{Map, Value, json};

use crate::host::Host;

pub const CARRIER: &str = "colors:system";
pub const PERSON: &str = "person:ada";
pub const ROOM_CUSTOM: &str = "00000000-0000-4000-8000-00000000c010";
pub const ROOM_BUILTIN: &str = "00000000-0000-4000-8000-00000000b111";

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

#[derive(Default)]
pub struct State {
    pub objects: BTreeMap<String, Obj>,
    pub calls: Vec<Call>,
    pub may_impersonate: bool,
    pub lifecycle: bool,
    pub frozen_skipped: u32,
    pub not_unique: Vec<String>,
    /// an error the next `order` call answers with
    pub fail_order: Option<String>,
    next: u64,
    txn: u64,
}

impl State {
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

    /// The view of an object, as `get` and `query` answer it.
    pub fn view(&self, id: &str) -> Value {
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
        let references: Map<String, Value> = o
            .links
            .iter()
            .map(|(r, ts)| (end_of(r).to_string(), json!(ts)))
            .collect();
        json!({
            "id": id, "room": o.room, "rooms": [o.room],
            "types": [{ "type": o.ty, "implied": false }],
            "parts": parts, "frozen": o.frozen, "_version": o.version,
            "references": references,
        })
    }
}

/// The end a reference name declares: `colors:Scheme.supersedes` is `supersedes`.
fn end_of(reference: &str) -> &str {
    reference.rsplit('.').next().unwrap_or(reference)
}

/// Whether type `ty` is `of` or one of its subtypes.
pub fn is_a(ty: &str, of: &str) -> bool {
    ty == of
        || (of == "colors:Scheme" && (ty == "colors:BaseScheme" || ty == "colors:SignalScheme"))
        || (of == "base:ModuleConfig" && ty == "colors:Config")
}

fn kernel_error(id: &str, status: u16, params: Value) -> String {
    json!({ "error_id": id, "description": id, "params": params, "status": status }).to_string()
}

#[derive(Clone)]
pub struct Fake {
    pub state: Rc<RefCell<State>>,
    pub me: String,
}

impl Fake {
    /// A tenant with the module's two rooms and nothing in them; the handle acts as `me`.
    pub fn tenant(me: &str) -> Fake {
        Fake {
            state: Rc::new(RefCell::new(State {
                may_impersonate: true,
                lifecycle: true,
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
        let id = s.new_id();
        s.txn += 1;
        let version = s.txn;
        s.objects.insert(
            id.clone(),
            Obj {
                ty: ty.into(),
                room: room.into(),
                attrs: attrs.as_object().cloned().unwrap_or_default(),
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
        let o = s.objects.get_mut(from).expect("object");
        o.links.entry(reference.into()).or_default().push(to.into());
    }

    pub fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }

    fn apply(&self, ops: &[Value]) -> Result<Value, String> {
        let mut s = self.state.borrow_mut();
        s.txn += 1;
        let txn = s.txn;
        let carrier = self.me == CARRIER;
        let mut local: BTreeMap<String, String> = BTreeMap::new();
        let mut freeze = Vec::new();
        let mut conflicts = Vec::new();
        let resolve = |local: &BTreeMap<String, String>, v: &Value| -> String {
            let x = v.as_str().unwrap_or_default();
            local.get(x).cloned().unwrap_or_else(|| x.to_string())
        };
        // a write to a frozen object: left out in a lifecycle order, refused otherwise
        let frozen = |s: &mut State, id: &str| -> Result<bool, String> {
            if s.objects.get(id).is_some_and(|o| o.frozen) {
                if s.lifecycle {
                    s.frozen_skipped += 1;
                    return Ok(true);
                }
                return Err(kernel_error("object.frozen", 409, json!({ "id": id })));
            }
            Ok(false)
        };
        for op in ops {
            match op["op"].as_str().unwrap_or_default() {
                "create" => {
                    let room = resolve(&local, &op["room"]);
                    let types = op["types"].as_object().cloned().unwrap_or_default();
                    let (ty, attrs) = types.into_iter().next().expect("one type");
                    if room == ROOM_BUILTIN && !carrier {
                        return Err(kernel_error(
                            "rights.denied",
                            404,
                            json!({ "type": ty, "room": room }),
                        ));
                    }
                    if ty == "colors:Config" && !s.ids_of("colors:Config").is_empty() {
                        return Err(kernel_error("config.exists", 409, json!({})));
                    }
                    let attrs = attrs.as_object().cloned().unwrap_or_default();
                    if let Some(key) = attrs.get("key").and_then(Value::as_str)
                        && let Some(existing) = s.by_key(&room, key)
                    {
                        conflicts.push(json!({ "error_id": "integrity.not_unique", "id": existing, "attribute": "key", "room": room }));
                        s.not_unique.push(key.to_string());
                    }
                    let id = s.new_id();
                    s.objects.insert(
                        id.clone(),
                        Obj {
                            ty,
                            room,
                            attrs,
                            links: BTreeMap::new(),
                            frozen: false,
                            version: txn,
                        },
                    );
                    local.insert(op["ref"].as_str().unwrap_or_default().into(), id);
                }
                "link" => {
                    let from = resolve(&local, &op["from"]);
                    let to = resolve(&local, &op["to"]);
                    if !s.objects.contains_key(&to) {
                        return Err(kernel_error("object.not_found", 404, json!({ "id": to })));
                    }
                    if frozen(&mut s, &from)? {
                        continue;
                    }
                    let o = s.objects.get_mut(&from).ok_or_else(|| {
                        kernel_error("object.not_found", 404, json!({ "id": from }))
                    })?;
                    o.links
                        .entry(op["reference"].as_str().unwrap_or_default().into())
                        .or_default()
                        .push(to);
                    o.version = txn;
                }
                "update" => {
                    let id = resolve(&local, &op["id"]);
                    if frozen(&mut s, &id)? {
                        continue;
                    }
                    let o = s.objects.get_mut(&id).expect("object");
                    for attrs in op["types"].as_object().into_iter().flat_map(|t| t.values()) {
                        for (k, v) in attrs.as_object().into_iter().flatten() {
                            o.attrs.insert(k.clone(), v.clone());
                        }
                    }
                    o.version = txn;
                }
                "delete" => {
                    let id = resolve(&local, &op["id"]);
                    if frozen(&mut s, &id)? {
                        continue;
                    }
                    s.objects.remove(&id);
                }
                "freeze" => freeze.push(resolve(&local, &op["id"])),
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
        let mut out: Map<String, Value> = local.into_iter().map(|(k, v)| (k, json!(v))).collect();
        out.insert("conflicts".into(), Value::Array(conflicts));
        Ok(Value::Object(out))
    }
}

impl Host for Fake {
    fn me(&self) -> String {
        self.log("me", "");
        self.me.clone()
    }

    fn get(&self, id: &str) -> Result<String, String> {
        self.log("get", id);
        let s = self.state.borrow();
        if s.objects.contains_key(id) {
            Ok(s.view(id).to_string())
        } else {
            Err(kernel_error("object.not_found", 404, json!({ "id": id })))
        }
    }

    fn query(&self, ty: &str, filter: &str) -> Result<String, String> {
        self.log("query", format!("{ty} {filter}"));
        let f: Value = serde_json::from_str(filter).unwrap_or(Value::Null);
        let s = self.state.borrow();
        let ids = s.ids_of(ty);
        if let Some(eq) = f.get("equals").and_then(Value::as_object) {
            let found: Vec<Value> = ids
                .iter()
                .filter(|id| {
                    let o = &s.objects[*id];
                    eq.iter().all(|(k, v)| o.attrs.get(k) == Some(v))
                })
                .take(200)
                .map(|id| s.view(id))
                .collect();
            return Ok(Value::Array(found).to_string());
        }
        let limit = f.get("limit").and_then(Value::as_u64).unwrap_or(100) as usize;
        let items: Vec<Value> = ids.iter().take(limit).map(|id| s.view(id)).collect();
        let next = if ids.len() > limit {
            json!(ids[limit - 1])
        } else {
            Value::Null
        };
        Ok(json!({ "items": items, "next": next }).to_string())
    }

    fn ends(&self, id: &str, end: &str, offset: u32, limit: u32) -> Result<String, String> {
        self.log("ends", format!("{id} {end}"));
        let s = self.state.borrow();
        let mut out = Vec::new();
        for (other, o) in &s.objects {
            for (reference, targets) in &o.links {
                if targets.iter().any(|t| t == id) && reference.ends_with(&format!(".{end}")) {
                    out.push(other.clone());
                }
            }
        }
        if let Some(o) = s.objects.get(id) {
            for (reference, targets) in &o.links {
                if end_of(reference) == end {
                    out.extend(targets.iter().cloned());
                }
            }
        }
        let page: Vec<String> = out
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .collect();
        Ok(json!(page).to_string())
    }

    fn order(&self, ops: &str) -> Result<String, String> {
        self.log("order", ops);
        if let Some(e) = self.state.borrow_mut().fail_order.take() {
            return Err(e);
        }
        let ops: Value = serde_json::from_str(ops).expect("ops are JSON");
        let ops = ops.as_array().cloned().unwrap_or_default();
        self.apply(&ops).map(|v| v.to_string())
    }

    fn impersonate(&self, carrier: &str) -> Result<Self, String> {
        self.log("impersonate", carrier);
        if !self.state.borrow().may_impersonate {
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
        Ok(json!({ "colors": ROOM_CUSTOM, "colors-builtin": ROOM_BUILTIN }).to_string())
    }

    fn content(&self, id: &str) -> Result<Vec<u8>, String> {
        self.log("content", id);
        Err(kernel_error("object.not_found", 404, json!({ "id": id })))
    }

    fn modules(&self) -> Result<String, String> {
        self.log("modules", "");
        Ok("[]".into())
    }

    fn person_settings(&self) -> Result<String, String> {
        self.log("person-settings", "");
        if self.me == CARRIER {
            return Err(kernel_error("settings.not_person", 409, json!({})));
        }
        Ok(json!({ "module": "colors", "type": "colors:Settings", "id": null, "version": 0, "values": {} }).to_string())
    }
}
