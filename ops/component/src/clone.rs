//! The operation `clone { source, title, key? }`: a copy of a scheme in the room `colors`, as
//! the caller, in the open order of the request.
//!
//! The copy comes from the logic crate (all notated values, not built in, edition 0, `family`
//! equal to the key, `format` of the source, validated as a whole); here it is read, created in
//! the room named `colors` and linked to its source (`origin`). Without a given key the copy is
//! created as `<family>-copy`; when the kernel answers that the key is taken in the room
//! (`conflicts`), the copy gets the next running number (`-copy-2`, `-copy-3`, …) in a further
//! `order` call, at most [`RENUMBER`] times, up to `-copy-101`; if that is taken too, the kernel
//! refuses the order with `integrity.not_unique` at its end. A given key is kept as it is: when
//! it is taken, the kernel refuses the same way. A key the copy would get that breaks the pattern
//! or the length of a key (a family of 60 or more characters) is `colors.key`: then pass a key.
//! A logo is never copied.

use serde_json::{Value, json};

use crate::error::{from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{self, parse};
use crate::setup::{ROOM_CUSTOM, SCHEME, attributes};

/// The reference from a copy to its source.
pub const LINK_ORIGIN: &str = "colors:Scheme.origin";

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

/// The operation; answers `{"id", "key", "link"}` of the copy.
pub fn clone<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let source = read::text(params, "source")?;
    let title = read::text(params, "title")?;
    let key = read::optional_text(params, "key")?;
    let stored = read::stored(conn, &source, "source")?;
    let make = |taken: &[&str]| {
        colors_logic::rules::clone_scheme(&stored.scheme, &stored.id, &title, key.as_deref(), taken)
            .map_err(|mut e| {
                if key.is_none() && e.error == "colors.key" {
                    // the key comes from the family of the source, not from the caller
                    e.hint = format!(
                        "the copy would get the key {}-copy, which is too long; pass a key",
                        stored.scheme.family()
                    );
                }
                from_logic(&e)
            })
    };
    let mut copy = make(&[])?;
    let (ty, attrs) = attributes(&copy);
    let ops = json!([
        { "op": "create", "ref": "copy", "room": ROOM_CUSTOM, "types": { ty: attrs } },
        { "op": "link", "reference": LINK_ORIGIN, "from": "copy", "to": stored.id },
    ]);
    let mut answer = parse(&conn.order(&ops.to_string())?, "order")?;
    let id = answer
        .get("copy")
        .and_then(Value::as_str)
        .ok_or_else(|| kernel_answer("order"))?
        .to_string();
    if key.is_none() {
        let mut taken: Vec<String> = Vec::new();
        for _ in 0..RENUMBER {
            if !key_taken(&answer, &id) {
                break;
            }
            taken.push(copy.key().to_string());
            let refs: Vec<&str> = taken.iter().map(String::as_str).collect();
            copy = make(&refs)?;
            let ops = json!([{ "op": "update", "id": id,
                "types": { SCHEME: { "key": copy.key(), "family": copy.family() } } }]);
            answer = parse(&conn.order(&ops.to_string())?, "order")?;
        }
    }
    Ok(json!({ "id": id, "key": copy.key(), "link": read::link(&id) }).to_string())
}
