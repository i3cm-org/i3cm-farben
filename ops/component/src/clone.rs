//! The operation `clone { source, title, key? }`: a copy of a scheme in the room `colors`, as
//! the caller, in the open order of the request; and the hook [`name_copy`], which gives every copy
//! its key.
//!
//! The kernel makes the copy (`{"op": "clone"}`): all notated values, the logo of a base scheme as a
//! part of its own, and the link `base:clonedFrom` to the source. It leaves out what the type marks
//! `@noClone` (`origin`, `supersedes`) and the `key`, which is unique in the room, and what the caller
//! cannot read; the answer passes on its account of that (`omitted`).
//!
//! The hook runs after every `create` of a scheme and does nothing but for a copy. There it sets
//! `key` and `family` to `<family>-copy`, `builtin` to false and `edition` to 0, also for a clone the
//! caller orders from the kernel without this operation. When the kernel answers that the key is taken in
//! the room (`conflicts`), the copy gets the next running number (`-copy-2`, `-copy-3`, …) in a
//! further `order` call, at most [`RENUMBER`] times, up to `-copy-101`; if that is taken too, the
//! kernel refuses the order with `integrity.not_unique` at its end. A key the kernel's operation brings
//! itself (`types`) stays, with the family equal to it. What a later operation of the same
//! order sets stands: the operation sets the title and a given key after the clone. A given key is
//! kept as it is: when it is taken, the kernel refuses the same way.
//!
//! The operation checks source, title and key before it writes. A family of 60 or more characters
//! needs a given key there (`colors.key`); the hook, which cannot ask for one, shortens it. A generated
//! key is read back as the caller; one who may create in the room but not read there gets the answer
//! without it.

use serde_json::{Map, Value, json};

use crate::error::{from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{self, params_error, parse};
use crate::resolve::error_id;
use crate::setup::{ROOM_CUSTOM, SCHEME, object_attributes};
use crate::validate::PASSED;

/// The two kinds of schemes: the kernel names them in `op.types`, never the abstract type above.
const SCHEMES: [&str; 2] = ["colors:BaseScheme", "colors:SignalScheme"];

/// The most characters of a key.
const KEY_LENGTH: usize = 64;

/// The most running numbers tried for a key that is taken.
pub const RENUMBER: usize = 100;

/// Whether the kernel names `key` of the object `id` as taken in the answer of an `order` call.
fn key_taken(answer: &Value, id: &str) -> bool {
    answer
        .get("conflicts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|c| {
            c.get("attribute").and_then(Value::as_str) == Some("key")
                && c.get("object").and_then(Value::as_str) == Some(id)
        })
}

/// The key of copy `n` (from 1) of a scheme of `family`: `<family>-copy`, then `<family>-copy-<n>`,
/// the family cut where the key would get too long.
fn key_of(family: &str, n: usize) -> String {
    let suffix = match n {
        1 => "-copy".to_string(),
        _ => format!("-copy-{n}"),
    };
    let family: String = family.chars().take(KEY_LENGTH - suffix.len()).collect();
    family + &suffix
}

/// The hook of phase `after` on the `create` of a scheme. Only a clone has `clonedFrom`; every other
/// `create` (and an `attach`) ends here without a call of the kernel. `op.types` holds the values the
/// kernel took over, with those the clone operation gives (`types`) over them. The kernel never takes
/// `key` over, so a key in it is a given one. Without a key and a family (the operation empties it) only the
/// marks are set: a later step has to give both, or `validate` refuses the order at its end.
pub fn name_copy<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    if params.get("clonedFrom").and_then(Value::as_str).is_none() {
        return Ok(PASSED.into());
    }
    let id = params.get("id").and_then(Value::as_str);
    let id = id.ok_or_else(|| params_error("id"))?;
    let types = params.pointer("/op/types").and_then(Value::as_object);
    let types = types.ok_or_else(|| params_error("op"))?;
    // of a scheme only: a type of another module may have a `key` or a `family` of its own
    let value = |name: &str| {
        let mut all = SCHEMES.iter().filter_map(|ty| types.get(*ty));
        all.find_map(|values| values.get(name).and_then(Value::as_str))
    };
    let (given, family) = (value("key"), value("family"));
    let Some(family) = family.filter(|_| given.is_none()) else {
        let mut values = json!({ "builtin": false, "edition": 0 });
        if let Some(key) = given {
            values["family"] = json!(key);
        }
        let ops = json!([{ "op": "update", "id": id, "types": { SCHEME: values } }]);
        conn.order(&ops.to_string())?;
        return Ok(PASSED.into());
    };
    for n in 1..=RENUMBER + 1 {
        let key = key_of(family, n);
        let mut values = json!({ "key": key, "family": key });
        if n == 1 {
            values["builtin"] = json!(false);
            values["edition"] = json!(0);
        }
        let ops = json!([{ "op": "update", "id": id, "types": { SCHEME: values } }]);
        if !key_taken(&parse(&conn.order(&ops.to_string())?, "order")?, id) {
            break;
        }
    }
    Ok(PASSED.into())
}

/// What the kernel left out of the clone `name`, if anything: `omitted` of its report in the answer of
/// an `order` call, whose values are counts and lists.
fn omitted(answer: &Value, name: &str) -> Option<Value> {
    let omitted = answer.get("cloned")?.get(name)?.get("omitted")?;
    let empty = |v: &Value| match v {
        Value::Null => true,
        Value::Array(list) => list.is_empty(),
        other => other.as_u64() == Some(0),
    };
    let some = omitted.as_object()?.values().any(|v| !empty(v));
    some.then(|| omitted.clone())
}

/// The operation; answers `{"id", "key", "link"}` of the copy, without `key` when it was generated and
/// the caller cannot read the copy, and with `omitted` when the kernel left something out.
pub fn clone<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let source = read::text(params, "source")?;
    let title = read::text(params, "title")?;
    let key = read::optional_text(params, "key")?;
    let stored = read::stored(conn, &source, "source")?;
    // the copy as the logic crate makes it: only its errors count here
    colors_logic::rules::clone_scheme(&stored.scheme, &stored.id, &title, key.as_deref(), &[])
        .map_err(|mut e| {
            if key.is_none() && e.error == "colors.key" {
                // the key comes from the family of the source, not from the caller
                e.hint = format!(
                    "the copy would get the key {}-copy, which is too long; pass a key",
                    stored.scheme.family()
                );
            }
            from_logic(&e)
        })?;
    let mut values = Map::new();
    values.insert("title".into(), json!(title));
    if let Some(key) = &key {
        values.insert("key".into(), json!(key));
        values.insert("family".into(), json!(key));
    }
    let ops = json!([
        { "op": "clone", "id": stored.id, "ref": "copy", "room": ROOM_CUSTOM },
        { "op": "update", "id": "copy", "types": { SCHEME: values } },
    ]);
    let answer = parse(&conn.order(&ops.to_string())?, "order")?;
    let id = answer
        .get("copy")
        .and_then(Value::as_str)
        .ok_or_else(|| kernel_answer("order"))?;
    let mut out = json!({ "id": id, "link": read::link(id) });
    match key {
        Some(key) => out["key"] = json!(key),
        None => match conn.get(id) {
            Ok(copy) => {
                let attributes = object_attributes(&parse(&copy, "get")?);
                let key = attributes.get("key").filter(|k| k.is_string());
                out["key"] = key.cloned().ok_or_else(|| kernel_answer("get"))?;
            }
            Err(e) if error_id(&e) == "object.not_found" => {}
            Err(e) => return Err(e),
        },
    }
    if let Some(omitted) = omitted(&answer, "copy") {
        out["omitted"] = omitted;
    }
    Ok(out.to_string())
}
