//! Clones the kernel makes (`{"op": "clone"}`) and the hook `nameCopy` on them, against the fake host:
//! ordered directly and through the operation `clone`, with logos, given and generated keys, and
//! without the rights they need.

use serde_json::{Map, Value, json};

use crate::fake::{
    CARRIER, CLONED_FROM, Fake, HookEntry, OUTSIDER, PERSON, READER, ROOM_BUILTIN, ROOM_CUSTOM,
    Right, Tx, manifest_hooks,
};
use crate::host::Host;
use crate::setup::{self, LINK_SUPERSEDES};

const ORIGIN: &str = "colors:Scheme.origin";
const LOGO_OF: &str = "colors:Logo.scheme";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n....";

/// A tenant after `setup`; orders are no longer lifecycle orders.
fn tenant() -> Fake {
    let f = Fake::tenant(CARRIER);
    let activate = json!({ "on": "activate", "module": "colors", "version": "0.17.0" });
    f.end(setup::setup(&f, &activate, colors_logic::builtin()))
        .unwrap();
    let mut s = f.state.borrow_mut();
    (s.lifecycle, s.calls) = (false, Vec::new());
    drop(s);
    f
}

fn parsed(r: Result<String, String>) -> Result<Value, Value> {
    let parse = |s: String| serde_json::from_str::<Value>(&s).expect("JSON");
    r.map(parse).map_err(parse)
}

/// An order of `who`, as `POST /v1/orders`.
fn order(f: &Fake, who: &str, ops: Value) -> Result<Value, Value> {
    let h = f.as_(who);
    parsed(h.end(h.order(&ops.to_string())))
}

/// The operation `clone`.
fn copy(f: &Fake, who: &str, params: Value) -> Result<Value, Value> {
    let h = f.as_(who);
    parsed(h.end(crate::run(&h, "clone", &params.to_string())))
}

fn clone_op(source: &str) -> Value {
    json!({ "op": "clone", "id": source, "ref": "c", "room": "colors" })
}

fn builtin(f: &Fake, key: &str) -> String {
    f.store().by_key(ROOM_BUILTIN, key).expect(key)
}

/// A custom base scheme with this key, put into the tenant.
fn custom(f: &Fake, key: &str) -> String {
    let source = colors_logic::builtin_family("standard").expect("standard");
    let copy = colors_logic::rules::clone_scheme(&source, "x", "Own", Some(key), &[]).unwrap();
    let (ty, attrs) = setup::attributes(&copy);
    f.put(&ty, ROOM_CUSTOM, attrs, false)
}

/// A logo of `scheme`, put into the tenant.
fn logo(f: &Fake, scheme: &str, media_type: &str, bytes: &[u8]) -> String {
    let id = f.put("colors:Logo", ROOM_CUSTOM, json!({}), false);
    f.put_link(LOGO_OF, &id, scheme);
    let mut s = f.state.borrow_mut();
    s.store.objects.get_mut(&id).unwrap().content = Some((media_type.into(), bytes.to_vec()));
    drop(s);
    id
}

fn error_id(e: &Value) -> &str {
    e["error_id"].as_str().unwrap_or_default()
}

/// The manifest binds the hook to every `create` of a scheme, after it, and names the kernel's
/// feature; the types mark the references a copy does not take over, and nothing else.
#[test]
fn the_manifest_and_the_types_declare_what_a_clone_needs() {
    let hooks: Vec<HookEntry> = manifest_hooks()
        .into_iter()
        .filter(|h| h.op == "nameCopy")
        .collect();
    assert_eq!(
        hooks,
        [HookEntry {
            ty: "colors:Scheme".into(),
            on: "create".into(),
            phase: "after".into(),
            op: "nameCopy".into(),
            end: None,
        }]
    );
    let manifest = include_str!("../../../i3cm/module.ts");
    assert!(manifest.contains(r#"{ name: "nameCopy", hookOnly: true }"#));
    assert!(manifest.contains(r#"kernelFeatures: ["clone", "weak-references"]"#));
    let types = include_str!("../../../i3cm/types/colors.ts");
    let marked: Vec<&str> = types
        .split("@noClone ")
        .skip(1)
        .filter_map(|r| r.split('?').next())
        .collect();
    assert_eq!(marked, ["origin", "supersedes"]);
    let weak: Vec<&str> = types
        .split("@weak ")
        .skip(1)
        .filter_map(|r| r.split('?').next())
        .collect();
    assert_eq!(weak, ["scheme"]);
    assert_eq!(crate::fake::WEAK, ["colors:Settings.scheme"]);
    assert!(!types.contains("@notClonable"));
}

/// Without `clonedFrom` the hook ends without a call of the kernel, whatever else it gets.
#[test]
fn the_hook_does_nothing_for_an_ordinary_create() {
    let f = tenant();
    for params in [
        json!({ "phase": "after", "on": "create", "type": "colors:Scheme", "id": "x",
            "op": { "op": "create", "types": { "colors:BaseScheme": { "family": "x" } } } }),
        json!({ "clonedFrom": null }),
        json!({}),
    ] {
        assert_eq!(
            crate::run(&f, "nameCopy", &params.to_string()).as_deref(),
            Ok("{}")
        );
    }
    assert!(f.calls().is_empty());
    for (params, field) in [
        (json!({ "clonedFrom": "s" }), "id"),
        (json!({ "clonedFrom": "s", "id": "x" }), "op"),
    ] {
        let e = parsed(crate::run(&f, "nameCopy", &params.to_string())).unwrap_err();
        assert_eq!(
            (error_id(&e), e["params"]["field"].as_str()),
            ("colors.params", Some(field))
        );
    }
    // a scheme created as before keeps what its order gave it
    let own = custom(&f, "own");
    let mut attrs = Value::Object(f.store().objects[&own].attrs.clone());
    (attrs["key"], attrs["family"]) = (json!("mine"), json!("mine"));
    let ops = json!([{ "op": "create", "ref": "n", "room": "colors",
        "types": { "colors:BaseScheme": attrs } }]);
    let out = order(&f, PERSON, ops).unwrap();
    assert!(out.get("cloned").is_none());
    let o = f.store().objects[out["n"].as_str().unwrap()].clone();
    assert_eq!(o.attrs["key"], "mine");
}

/// A clone ordered from the kernel, without the operation: built-in and custom schemes of both kinds
/// give a custom scheme that passes the checks, with a free key.
#[test]
fn a_direct_clone_is_a_custom_scheme() {
    let f = tenant();
    let (std1, signal) = (builtin(&f, "standard-1"), builtin(&f, "signal-standard-2"));
    // references of the source that stay behind
    f.put_link(LINK_SUPERSEDES, &signal, &std1);
    let own = custom(&f, "own");
    f.put_link(ORIGIN, &own, &std1);
    for (source, family) in [
        (&std1, "standard"),
        (&signal, "signal-standard"),
        (&own, "own"),
    ] {
        for key in [format!("{family}-copy"), format!("{family}-copy-2")] {
            let out = order(&f, PERSON, json!([clone_op(source)])).unwrap();
            let report = json!({ "from": source, "parts": 0,
                "omitted": { "unreadable": 0, "deletedLinks": [], "noClone": [] } });
            assert_eq!(out["cloned"], json!({ "c": report }));
            let store = f.store();
            let (from, to) = (
                &store.objects[source],
                &store.objects[out["c"].as_str().unwrap()],
            );
            let mut attrs = from.attrs.clone();
            attrs.insert("key".into(), json!(key));
            attrs.insert("family".into(), json!(key));
            attrs.insert("builtin".into(), json!(false));
            attrs.insert("edition".into(), json!(0));
            assert_eq!(to.attrs, attrs);
            assert_eq!((to.ty.as_str(), to.frozen), (from.ty.as_str(), false));
            assert_eq!(to.room, ROOM_CUSTOM);
            let links = [(CLONED_FROM.to_string(), vec![source.clone()])];
            assert_eq!(to.links, links.into());
        }
    }
    // two in one order
    let mut second = clone_op(&own);
    second["ref"] = json!("d");
    let out = order(&f, PERSON, json!([clone_op(&own), second])).unwrap();
    let key = |name: &str| f.store().objects[out[name].as_str().unwrap()].attrs["key"].clone();
    assert_eq!(
        (key("c"), key("d")),
        (json!("own-copy-3"), json!("own-copy-4"))
    );
    assert_eq!(out["cloned"].as_object().map(Map::len), Some(2));
    // and none without the hook: the kernel asks for the key
    f.state.borrow_mut().hooks = false;
    let e = order(&f, PERSON, json!([clone_op(&own)])).unwrap_err();
    assert_eq!(
        (error_id(&e), e["params"]["attribute"].as_str()),
        ("value.required", Some("key"))
    );
}

/// What a later operation of the order sets stands: a key with its family, a title. A key alone leaves
/// the family of the hook behind, a taken key fails at the end of the order.
#[test]
fn a_later_step_of_the_order_wins() {
    let f = tenant();
    let own = custom(&f, "own");
    let with = |values: Value| {
        let set = json!({ "op": "update", "id": "c", "types": { "colors:Scheme": values } });
        order(&f, PERSON, json!([clone_op(&own), set]))
    };
    let out = with(json!({ "key": "mine", "family": "mine", "title": "Mine" })).unwrap();
    let o = f.store().objects[out["c"].as_str().unwrap()].clone();
    assert_eq!(
        (&o.attrs["key"], &o.attrs["family"], &o.attrs["title"]),
        (&json!("mine"), &json!("mine"), &json!("Mine"))
    );
    let count = f.store().objects.len();
    let e = with(json!({ "key": "other" })).unwrap_err();
    assert_eq!(
        (error_id(&e), e["params"]["field"].as_str()),
        ("colors.builtin_readonly", Some("family"))
    );
    let e = with(json!({ "key": "own", "family": "own" })).unwrap_err();
    assert_eq!(error_id(&e), "integrity.not_unique");
    assert_eq!(f.store().objects.len(), count);
}

/// Values the clone brings itself: a key stays and gives the family, a title stays with a generated key,
/// a family alone is the base of the generated key; the marks of a built-in scheme cannot be given.
#[test]
fn a_clone_with_values_of_its_own() {
    let f = tenant();
    let (std1, own) = (builtin(&f, "standard-1"), custom(&f, "own"));
    let with = |source: &str, ty: &str, values: Value| {
        let mut op = clone_op(source);
        op["types"] = json!({ ty: values });
        order(&f, PERSON, json!([op]))
    };
    for (source, ty, values, key) in [
        (
            &std1,
            "colors:BaseScheme",
            json!({ "key": "a", "title": "T" }),
            "a",
        ),
        (
            &own,
            "colors:BaseScheme",
            json!({ "key": "b", "title": "T" }),
            "b",
        ),
        (
            &own,
            "colors:BaseScheme",
            json!({ "key": "c", "family": "x", "title": "T" }),
            "c",
        ),
        (
            &std1,
            "colors:BaseScheme",
            json!({ "key": "d", "title": "T", "builtin": true, "edition": 7 }),
            "d",
        ),
        (
            &own,
            "colors:BaseScheme",
            json!({ "title": "T" }),
            "own-copy",
        ),
        (
            &own,
            "colors:BaseScheme",
            json!({ "family": "x", "title": "T" }),
            "x-copy",
        ),
    ] {
        let out = with(source, ty, values).unwrap();
        let o = f.store().objects[out["c"].as_str().unwrap()].clone();
        for (name, value) in [
            ("key", json!(key)),
            ("family", json!(key)),
            ("title", json!("T")),
            ("builtin", json!(false)),
            ("edition", json!(0)),
        ] {
            assert_eq!(o.attrs[name], value, "{key}: {name}");
        }
    }
    let count = f.store().objects.len();
    for (ty, values, error) in [
        (
            "colors:BaseScheme",
            json!({ "key": "own" }),
            "integrity.not_unique",
        ),
        (
            "colors:BaseScheme",
            json!({ "key": "No Key" }),
            "colors.key",
        ),
        (
            "colors:BaseScheme",
            json!({ "family": null }),
            "colors.definition",
        ),
        ("colors:SignalScheme", json!({}), "clone.unknown_type"),
        // the type above is none the clone carries by name
        ("colors:Scheme", json!({ "key": "x" }), "clone.unknown_type"),
    ] {
        let e = with(&own, ty, values).unwrap_err();
        assert_eq!(error_id(&e), error, "{e}");
    }
    assert_eq!(f.store().objects.len(), count);
}

/// A type of another module with a `key` and a `family` of its own does not give those of the copy,
/// whether its name comes before or after those of the module.
#[test]
fn values_of_another_type_are_not_the_schemes() {
    for ty in ["a:Tag", "tasks:Note"] {
        let f = tenant();
        let own = custom(&f, "own");
        let theirs = json!({ "key": "theirs", "family": "theirs" });
        let right = Right::new(&["read", "create"], &[ty], "colors");
        let mut s = f.state.borrow_mut();
        s.extra_rights.push((PERSON.into(), right));
        let o = s.store.objects.get_mut(&own).unwrap();
        o.also
            .insert(ty.into(), theirs.as_object().unwrap().clone());
        drop(s);
        let mut named = clone_op(&own);
        named["types"] = json!({ "colors:BaseScheme": { "key": "mine" } });
        for (op, key) in [(clone_op(&own), "own-copy"), (named, "mine")] {
            let out = order(&f, PERSON, json!([op])).unwrap();
            let o = f.store().objects[out["c"].as_str().unwrap()].clone();
            assert_eq!(
                (&o.attrs["key"], &o.attrs["family"]),
                (&json!(key), &json!(key)),
                "{ty}"
            );
            assert_eq!(o.also[ty]["key"], "theirs");
        }
    }
}

/// A clone that empties the family gets key and family from a later step; the marks of the built-in
/// source are gone all the same.
#[test]
fn a_later_step_names_a_clone_without_a_family() {
    let f = tenant();
    let mut op = clone_op(&builtin(&f, "standard-1"));
    op["types"] = json!({ "colors:BaseScheme": { "family": null } });
    let set = json!({ "op": "update", "id": "c",
        "types": { "colors:Scheme": { "key": "mine", "family": "mine" } } });
    let out = order(&f, PERSON, json!([op, set])).unwrap();
    let o = f.store().objects[out["c"].as_str().unwrap()].clone();
    assert_eq!(
        (&o.attrs["key"], &o.attrs["builtin"], &o.attrs["edition"]),
        (&json!("mine"), &json!(false), &json!(0))
    );
}

/// A family that leaves no room for the end of the key is cut in a direct clone.
#[test]
fn a_long_family_is_cut() {
    let f = tenant();
    let own = custom(&f, &"a".repeat(64));
    for (letters, end) in [(59, "-copy"), (57, "-copy-2")] {
        let out = order(&f, PERSON, json!([clone_op(&own)])).unwrap();
        let o = f.store().objects[out["c"].as_str().unwrap()].clone();
        assert_eq!(o.attrs["key"], format!("{}{end}", "a".repeat(letters)));
        assert_eq!(o.attrs["family"], o.attrs["key"]);
    }
}

/// The logo comes along as an object of its own, through the operation and in a direct clone, and is
/// checked like any new logo.
#[test]
fn the_logo_comes_along() {
    let f = tenant();
    let own = custom(&f, "own");
    let first = logo(&f, &own, "image/png", PNG);
    let answer = copy(&f, PERSON, json!({ "source": own, "title": "Ours" })).unwrap();
    assert_eq!(answer["key"], "own-copy");
    assert_eq!(answer.as_object().map(Map::len), Some(3), "{answer}");
    let direct = order(&f, PERSON, json!([clone_op(&own)])).unwrap();
    assert_eq!(direct["cloned"]["c"]["parts"], 1);
    for scheme in [&answer["id"], &direct["c"]] {
        let view = parsed(f.as_(PERSON).get(scheme.as_str().unwrap())).unwrap();
        let logos = view["references"]["logo"].as_array().unwrap();
        assert_eq!(logos.len(), 1);
        assert_ne!(logos[0], json!(first));
        let o = f.store().objects[logos[0].as_str().unwrap()].clone();
        assert_eq!(o.content, Some(("image/png".into(), PNG.to_vec())));
        // only the scheme names its source
        assert!(!o.links.contains_key(CLONED_FROM));
    }
    assert_eq!(f.store().ids_of("colors:Logo").len(), 3);
    // the clone of a logo alone would be a second one at its scheme
    let op = json!([{ "op": "clone", "id": first, "ref": "c" }]);
    let e = order(&f, PERSON, op).unwrap_err();
    assert_eq!(error_id(&e), "integrity.violated");
    // a stored logo that breaks the rules
    let bad = custom(&f, "bad");
    logo(&f, &bad, "image/gif", PNG);
    let count = f.store().objects.len();
    let e = copy(&f, PERSON, json!({ "source": bad, "title": "Ours" })).unwrap_err();
    assert_eq!(error_id(&e), "colors.logo_type");
    assert_eq!(f.store().objects.len(), count);
}

/// Rights: `read` on the source and `create` on every type of the copy, the logo's included, are
/// needed, and with `read` enough: the hook writes an object the order created.
#[test]
fn a_clone_needs_create_on_every_type() {
    let f = tenant();
    let own = custom(&f, "own");
    let clone = |who: &str, id: &str| order(&f, who, json!([clone_op(id)]));
    let refusal = |r: Result<Value, Value>| error_id(&r.unwrap_err()).to_string();
    // the kernel says which of the two by whether the caller reads the room
    let no_create = |r: Result<Value, Value>| {
        let id = refusal(r);
        assert!(
            ["room.unknown", "rights.denied"].contains(&id.as_str()),
            "{id}"
        );
    };
    no_create(clone(READER, &own));
    assert_eq!(refusal(clone(OUTSIDER, &own)), "object.not_found");
    let schemes = ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme"];
    let create = Right::new(&["create"], &schemes, "colors");
    f.state
        .borrow_mut()
        .extra_rights
        .push((READER.into(), create));
    let out = clone(READER, &own).unwrap();
    let o = f.store().objects[out["c"].as_str().unwrap()].clone();
    assert_eq!(
        (&o.attrs["key"], o.created_by.as_str()),
        (&json!("own-copy"), READER)
    );
    copy(&f, READER, json!({ "source": own, "title": "Ours" })).unwrap();
    logo(&f, &own, "image/png", PNG);
    let count = f.store().objects.len();
    no_create(clone(READER, &own));
    no_create(copy(&f, READER, json!({ "source": own, "title": "Ours" })));
    assert_eq!(f.store().objects.len(), count);
}

/// What cannot be cloned: a scheme that is the logo of another one, and one with a type of another
/// module the caller reads but may not create. A type the caller cannot read stays behind.
#[test]
fn schemes_with_other_types() {
    let f = tenant();
    let (own, whole) = (custom(&f, "own"), custom(&f, "whole"));
    let also = |id: &str, ty: &str| {
        let mut s = f.state.borrow_mut();
        let o = s.store.objects.get_mut(id).unwrap();
        o.also.insert(ty.into(), Map::new());
    };
    let copied = |id: &str| copy(&f, PERSON, json!({ "source": id, "title": "Ours" }));
    also(&own, "tasks:Note");
    let out = copied(&own).unwrap();
    // the answer says that something stayed behind
    let left = json!({ "unreadable": 1, "deletedLinks": [], "noClone": [] });
    assert_eq!(out["omitted"], left);
    let o = f.store().objects[out["id"].as_str().unwrap()].clone();
    assert_eq!(o.types(), ["colors:BaseScheme"]);
    let reads = Right::new(&["read"], &["tasks:Note"], "colors");
    f.state
        .borrow_mut()
        .extra_rights
        .push((PERSON.into(), reads));
    let e = copied(&own).unwrap_err();
    assert!(
        ["room.unknown", "rights.denied"].contains(&error_id(&e)),
        "{e}"
    );
    let both = custom(&f, "both");
    also(&both, "colors:Logo");
    f.put_link(LOGO_OF, &both, &whole);
    assert_eq!(error_id(&copied(&both).unwrap_err()), "clone.room_at_part");
}

/// Whoever may create in the room but not read there gets the copy, and its key only when they gave it.
#[test]
fn a_copy_its_maker_cannot_read() {
    let f = tenant();
    let std1 = builtin(&f, "standard-1");
    let schemes = ["colors:Scheme", "colors:BaseScheme"];
    f.state.borrow_mut().extra_rights = vec![
        (
            OUTSIDER.into(),
            Right::new(&["read"], &schemes, "colors-builtin"),
        ),
        (OUTSIDER.into(), Right::new(&["create"], &schemes, "colors")),
    ];
    let out = copy(&f, OUTSIDER, json!({ "source": std1, "title": "Ours" })).unwrap();
    let id = out["id"].as_str().unwrap();
    assert_eq!(out, json!({ "id": id, "link": format!("#a=_id&n=o:{id}") }));
    let o = f.store().objects[id].clone();
    assert_eq!(
        (&o.attrs["key"], &o.attrs["title"]),
        (&json!("standard-copy"), &json!("Ours"))
    );
    let given = json!({ "source": std1, "title": "Ours", "key": "ours" });
    assert_eq!(copy(&f, OUTSIDER, given).unwrap()["key"], "ours");
    // any other error of the kernel is the answer
    let count = f.store().objects.len();
    let last = f.store().objects.keys().last().cloned().unwrap();
    let next = u64::from_str_radix(&last[24..], 16).unwrap() + 1;
    let fault = json!({ "error_id": "store.unavailable", "status": 503, "params": {} });
    f.state
        .borrow_mut()
        .failures
        .insert(format!("get {}{next:012x}", &last[..24]), fault.to_string());
    let e = copy(&f, OUTSIDER, json!({ "source": std1, "title": "Ours" })).unwrap_err();
    assert_eq!(error_id(&e), "store.unavailable");
    assert_eq!(f.store().objects.len(), count);
}

/// A copy keeps its source from being deleted until the link is ended, its logo not the logo of the
/// source. No order makes that link.
#[test]
fn a_copy_protects_its_source() {
    let f = tenant();
    let own = custom(&f, "own");
    let first = logo(&f, &own, "image/png", PNG);
    let copied = copy(&f, PERSON, json!({ "source": own, "title": "Ours" })).unwrap();
    let c = copied["id"].as_str().unwrap();
    let delete = |id: &str| json!({ "op": "delete", "id": id });
    order(&f, PERSON, json!([delete(&first)])).unwrap();
    logo(&f, &own, "image/png", PNG);
    let e = order(&f, PERSON, json!([delete(&own)])).unwrap_err();
    assert_eq!(error_id(&e), "object.referenced");
    let blocker =
        json!({ "object": c, "type": "colors:BaseScheme", "field": "clonedFrom", "target": own });
    assert_eq!(e["params"]["blockers"], json!([blocker]));
    let link = json!({ "op": "link", "reference": CLONED_FROM, "from": own, "to": c });
    let e = order(&f, PERSON, json!([link])).unwrap_err();
    assert_eq!(
        (error_id(&e), &e["status"]),
        ("reference.kernel_managed", &json!(400))
    );
    // the source with its copy, or without it once the link is ended
    let ended = json!({ "op": "unlink", "id": c, "end": "clonedFrom" });
    let mut other = f.clone();
    other.state = std::rc::Rc::new(std::cell::RefCell::new(crate::fake::State {
        store: f.store(),
        may_impersonate: true,
        hooks: true,
        ..Default::default()
    }));
    order(&other, PERSON, json!([delete(&own), delete(c)])).unwrap();
    order(&f, PERSON, json!([ended, delete(&own)])).unwrap();
    assert!(f.store().objects.contains_key(c) && !f.store().objects.contains_key(&own));
}

/// In an explicit transaction the copy has its key from the request that makes it; the end checks it
/// against what others committed.
#[test]
fn a_clone_in_a_transaction() {
    let f = tenant();
    let own = custom(&f, "own");
    let mut tx = Tx::default();
    tx.request(&f, PERSON, json!([clone_op(&own)])).unwrap();
    assert_eq!(f.store().by_key(ROOM_CUSTOM, "own-copy"), None);
    tx.end(&f).unwrap();
    assert!(f.store().by_key(ROOM_CUSTOM, "own-copy").is_some());
    let mut tx = Tx::default();
    tx.request(&f, PERSON, json!([clone_op(&own)])).unwrap();
    custom(&f, "own-copy-2");
    let e = tx.end(&f).unwrap_err();
    assert_eq!(error_id(&e), "integrity.not_unique");
}
