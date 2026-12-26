//! The hook `validate` against the fake host, which runs the hooks of the manifest as the kernel
//! does: who writes (the module's system account or another), the marks of a built-in scheme by
//! room, the value checks on the end state, deleting built-in schemes, logos as PNG and SVG, and
//! `setup` through the hook.

use colors_logic::rules::PNG_SIGNATURE;
use colors_logic::{BaseScheme, Scheme, SignalScheme};
use serde_json::{Value, json};

use crate::fake::{
    CARRIER, FACET, Fake, GUARDIAN, HookEntry, OTHER_SETTINGS, OUTSIDER, PERSON, READER,
    ROOM_BUILTIN, ROOM_CUSTOM, ROOM_OTHER, Right, base64_encode, manifest_hooks,
};
use crate::host::Host;
use crate::setup::{self, LINK_SUPERSEDES};

const LINK_LOGO: &str = "colors:Logo.scheme";

fn activate() -> Value {
    json!({ "on": "activate", "module": "colors", "version": "0.11.0" })
}

/// A tenant after `setup`, no calls recorded; orders are no longer lifecycle orders.
fn tenant() -> Fake {
    let f = Fake::tenant(CARRIER);
    f.end(setup::setup(&f, &activate(), colors_logic::builtin()))
        .unwrap();
    {
        let mut s = f.state.borrow_mut();
        s.calls.clear();
        s.hook_calls.clear();
        s.lifecycle = false;
    }
    f
}

/// One order of `who` with `ops`, ended as the kernel ends it.
fn order(f: &Fake, who: &str, ops: Value) -> Result<Value, Value> {
    let h = f.as_(who);
    let parse = |s: String| serde_json::from_str::<Value>(&s).expect("JSON");
    h.end(crate::host::Host::order(&h, &ops.to_string()))
        .map(parse)
        .map_err(parse)
}

/// `(error_id, field)` of a refusal.
fn refusal(e: &Value) -> (&str, &str) {
    (
        e["error_id"].as_str().unwrap_or_default(),
        e["params"]["field"].as_str().unwrap_or_default(),
    )
}

#[track_caller]
fn refused(f: &Fake, who: &str, ops: Value, error: &str, field: &str) -> Value {
    let before = f.store().objects.len();
    let versions: Vec<u64> = f.store().objects.values().map(|o| o.version).collect();
    let e = order(f, who, ops).expect_err("refused");
    assert_eq!(refusal(&e), (error, field), "{e}");
    assert_eq!(f.store().objects.len(), before, "nothing created");
    let after: Vec<u64> = f.store().objects.values().map(|o| o.version).collect();
    assert_eq!(after, versions, "nothing changed");
    e
}

fn id(f: &Fake, room: &str, key: &str) -> String {
    f.store().by_key(room, key).expect(key)
}

fn custom(family: &str, key: &str) -> Scheme {
    let source = colors_logic::builtin_family(family).expect(family);
    let mut copy = colors_logic::rules::clone_scheme(&source, "x", "Own", Some(key), &[]).unwrap();
    match &mut copy {
        Scheme::Base(b) => b.origin = None,
        Scheme::Signal(g) => g.origin = None,
    }
    copy
}

fn base(key: &str, change: impl Fn(&mut BaseScheme)) -> Scheme {
    let Scheme::Base(mut b) = custom("standard", key) else {
        panic!("base scheme")
    };
    change(&mut b);
    Scheme::Base(b)
}

fn signal(key: &str, change: impl Fn(&mut SignalScheme)) -> Scheme {
    let Scheme::Signal(mut g) = custom("signal-standard", key) else {
        panic!("signal scheme")
    };
    change(&mut g);
    Scheme::Signal(g)
}

/// The create operation of a scheme in `room`, local name `name`.
fn create(name: &str, scheme: &Scheme, room: &str) -> Value {
    let (ty, attrs) = setup::attributes(scheme);
    json!({ "op": "create", "ref": name, "room": room, "types": { ty: attrs } })
}

fn create_with(name: &str, scheme: &Scheme, room: &str, change: impl Fn(&mut Value)) -> Value {
    let mut op = create(name, scheme, room);
    let ty = op["types"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    change(&mut op["types"][ty]);
    op
}

/// The validate runs the hooks made, by the number of `impersonate` calls (one per run).
fn hook_runs(f: &Fake) -> usize {
    f.state
        .borrow()
        .hook_calls
        .iter()
        .filter(|c| c.function == "impersonate")
        .count()
}

// the manifest

#[test]
fn the_manifest_declares_the_hooks_of_validate() {
    let h = |ty: &str, on: &str, phase: &str, end: Option<&str>| HookEntry {
        ty: ty.into(),
        on: on.into(),
        phase: phase.into(),
        op: "validate".into(),
        end: end.map(str::to_string),
    };
    let hooks: Vec<HookEntry> = manifest_hooks()
        .into_iter()
        .filter(|h| h.op == "validate")
        .collect();
    assert_eq!(
        hooks,
        [
            h("colors:Scheme", "create", "commit", None),
            h("colors:Scheme", "update", "commit", None),
            h("colors:Scheme", "link", "commit", Some("supersedes")),
            h("colors:Scheme", "create", "before", None),
            h("colors:Scheme", "delete", "before", None),
            h("colors:Scheme", "detach", "transaction", None),
            h("colors:Logo", "create", "commit", None),
            h("colors:Logo", "content", "commit", None),
            h("colors:Logo", "link", "commit", Some("scheme")),
        ]
    );
    let manifest = include_str!("../../../i3cm/module.ts");
    assert!(manifest.contains(r#"{ name: "validate", hookOnly: true, impersonates: ["system"] }"#));
}

#[test]
fn validate_refuses_parameters_of_another_hook() {
    let f = tenant();
    for (params, field) in [
        (
            json!({ "phase": "commit", "on": "create", "type": "colors:Config", "id": "x" }),
            "type",
        ),
        (
            json!({ "phase": "after", "on": "create", "type": "colors:Scheme", "id": "x" }),
            "phase",
        ),
        (
            json!({ "phase": "before", "on": "update", "type": "colors:Scheme", "id": "x" }),
            "on",
        ),
        (
            json!({ "phase": "commit", "on": "create", "type": "colors:Scheme" }),
            "id",
        ),
        (
            json!({
                "phase": "before", "on": "create", "type": "colors:Scheme",
                "op": { "op": "attach", "types": { "colors:BaseScheme": {} } },
            }),
            "id",
        ),
        (
            json!({ "phase": "before", "on": "create", "type": "colors:Logo", "id": "x" }),
            "phase",
        ),
    ] {
        let e: Value =
            serde_json::from_str(&crate::run(&f, "validate", &params.to_string()).unwrap_err())
                .unwrap();
        assert_eq!(refusal(&e), ("colors.params", field));
    }
}

// setup through the hook

#[test]
fn setup_passes_through_the_hook_as_the_carrier() {
    let f = Fake::tenant(CARRIER);
    let out = f
        .end(setup::setup(&f, &activate(), colors_logic::builtin()))
        .unwrap();
    assert!(out.contains("\"config\":true"));
    assert_eq!(f.store().ids_of("colors:Scheme").len(), 7);
    // one run per created scheme and one of `checkChoice` for the configuration, in the identity of
    // the lifecycle order, which is the carrier
    assert_eq!(hook_runs(&f), 8);
    let calls = f.state.borrow().hook_calls.clone();
    assert!(calls.iter().all(|c| c.who == CARRIER));
    assert!(calls.iter().any(|c| c.function == "me"));
    assert!(calls.iter().all(|c| c.function != "order"));

    // the upgrade to a test package: the new edition supersedes the first, through the hook too
    f.state.borrow_mut().hook_calls.clear();
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.11.0", "to": "0.11.1" });
    let package = crate::with_second_standard(colors_logic::builtin());
    f.end(setup::setup(&f, &upgrade, &package)).unwrap();
    let second = id(&f, ROOM_BUILTIN, "standard-2");
    let first = id(&f, ROOM_BUILTIN, "standard-1");
    assert_eq!(
        f.store().objects[&second].links[LINK_SUPERSEDES],
        vec![first]
    );
    assert!(f.store().objects[&second].frozen);
    assert_eq!(hook_runs(&f), 1);
}

#[test]
fn setup_in_another_identity_is_refused_by_the_hook() {
    // the kernel runs lifecycle hooks as the carrier; an order of a person that wrote built-in
    // schemes, even through the carrier's handle, ends in the person's identity
    let f = Fake::tenant(PERSON);
    let e: Value = serde_json::from_str(
        &f.end(setup::setup(&f, &activate(), colors_logic::builtin()))
            .unwrap_err(),
    )
    .unwrap();
    assert_eq!(refusal(&e), ("colors.builtin_readonly", "builtin"));
    assert_eq!(e["params"]["hook"], "colors:validate");
    assert!(f.store().objects.is_empty());
}

// who writes, built-in schemes

#[test]
fn a_person_creates_and_changes_a_custom_scheme() {
    let f = tenant();
    let own = base("ours", |_| {});
    order(&f, PERSON, json!([create("a", &own, ROOM_CUSTOM)])).unwrap();
    let a = id(&f, ROOM_CUSTOM, "ours");
    // a create and an update of one object in one order: one run with both triggers
    f.state.borrow_mut().hook_calls.clear();
    let ops = json!([
        create("b", &base("theirs", |_| {}), ROOM_CUSTOM),
        { "op": "update", "id": "b", "types": { "colors:Scheme": { "title": "Theirs" } } },
        { "op": "update", "id": a, "types": { "colors:Scheme": { "title": "Ours" } } },
    ]);
    order(&f, PERSON, ops).unwrap();
    assert_eq!(hook_runs(&f), 2);
    // who writes is asked only of an object with builtin true or in colors-builtin
    let hook_calls = f.state.borrow().hook_calls.clone();
    assert!(hook_calls.iter().all(|c| c.function != "me"));
    // a clone passes too
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let out = crate::run(
        &f.as_(PERSON),
        "clone",
        &json!({ "source": std1, "title": "Copy" }).to_string(),
    );
    f.as_(PERSON).end(out).unwrap();
}

#[test]
fn a_person_cannot_create_a_built_in_scheme() {
    let f = tenant();
    // builtin true in colors, even with the key of an edition
    let mut b = base("mine-1", |b| {
        b.builtin = true;
        b.edition = 1;
        b.family = "mine".into();
    });
    let e = refused(
        &f,
        PERSON,
        json!([create("a", &b, ROOM_CUSTOM)]),
        "colors.builtin_readonly",
        "builtin",
    );
    // who writes: me() of the hook's handle against me() of the carrier's
    let hook_calls = f.state.borrow().hook_calls.clone();
    let me: Vec<&str> = hook_calls
        .iter()
        .filter(|c| c.function == "me")
        .map(|c| c.who.as_str())
        .collect();
    assert_eq!(me, [PERSON, CARRIER]);
    // with a hint and the status of a conflict
    assert!(!e["hint"].as_str().unwrap().is_empty());
    assert_eq!(e["status"], 409);
    // before the values: a broken key does not come first
    if let Scheme::Base(x) = &mut b {
        x.key = "wrong".into();
    }
    refused(
        &f,
        PERSON,
        json!([create("a", &b, ROOM_CUSTOM)]),
        "colors.builtin_readonly",
        "builtin",
    );
}

#[test]
fn a_custom_scheme_carries_no_mark_of_a_built_in_one() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let edition = base("ours", |b| b.edition = 2);
    refused(
        &f,
        PERSON,
        json!([create("a", &edition, ROOM_CUSTOM)]),
        "colors.builtin_readonly",
        "edition",
    );
    let family = base("ours", |b| b.family = "standard".into());
    refused(
        &f,
        PERSON,
        json!([create("a", &family, ROOM_CUSTOM)]),
        "colors.builtin_readonly",
        "family",
    );
    let ops = json!([
        create("a", &base("ours", |_| {}), ROOM_CUSTOM),
        { "op": "link", "reference": LINK_SUPERSEDES, "from": "a", "to": std1 },
    ]);
    refused(&f, PERSON, ops, "colors.builtin_readonly", "supersedes");
    // an update that adds a mark
    order(
        &f,
        PERSON,
        json!([create("a", &base("ours", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
    let a = id(&f, ROOM_CUSTOM, "ours");
    let update =
        json!([{ "op": "update", "id": a, "types": { "colors:Scheme": { "edition": 3 } } }]);
    refused(&f, PERSON, update, "colors.builtin_readonly", "edition");
}

#[test]
fn the_carrier_writes_built_in_schemes_only_in_colors_builtin() {
    let f = tenant();
    let b = base("mine-1", |b| {
        b.builtin = true;
        b.edition = 1;
        b.family = "mine".into();
    });
    // in colors the room rule refuses the carrier as well
    refused(
        &f,
        CARRIER,
        json!([create("a", &b, ROOM_CUSTOM)]),
        "colors.builtin_readonly",
        "builtin",
    );
    // in colors-builtin it passes, and the values are checked
    order(&f, CARRIER, json!([create("a", &b, ROOM_BUILTIN)])).unwrap();
    let wrong = base("mine-2", |b| {
        b.builtin = true;
        b.edition = 3;
        b.family = "mine".into();
    });
    refused(
        &f,
        CARRIER,
        json!([create("a", &wrong, ROOM_BUILTIN)]),
        "colors.key",
        "key",
    );
}

#[test]
fn a_guardian_writes_and_deletes_no_built_in_scheme() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    // a frozen edition: the kernel refuses the write; the delete is refused by the hook
    // before the operation
    let update =
        json!([{ "op": "update", "id": std1, "types": { "colors:Scheme": { "title": "X" } } }]);
    let e = order(&f, GUARDIAN, update).unwrap_err();
    assert_eq!(e["error_id"], "object.frozen");
    let delete = json!([{ "op": "delete", "id": std1 }]);
    let e = refused(&f, GUARDIAN, delete, "colors.builtin_readonly", "builtin");
    // a delete has a hint of its own, any change the one of the error
    let hint = |name: &str| crate::error::text(&format!("error-builtin-readonly-{name}")).unwrap();
    assert_eq!(e["hint"], hint("delete-hint"));
    let taken_off = json!([detach(&std1, BASE)]);
    let e = refused(
        &f,
        GUARDIAN,
        taken_off,
        "colors.builtin_readonly",
        "builtin",
    );
    assert_eq!(e["hint"], hint("hint"));

    // a built-in object that is not frozen: the hook refuses writing and deleting it
    let (ty, attrs) = setup::attributes(&colors_logic::builtin_family("office").unwrap());
    let loose = f.put(&ty, ROOM_BUILTIN, attrs, false);
    let update =
        json!([{ "op": "update", "id": loose, "types": { "colors:Scheme": { "title": "X" } } }]);
    refused(&f, GUARDIAN, update, "colors.builtin_readonly", "builtin");
    refused(
        &f,
        GUARDIAN,
        json!([{ "op": "delete", "id": loose }]),
        "colors.builtin_readonly",
        "builtin",
    );
    // in a room of its own, with builtin true or with an edition
    let b = base("mine-1", |b| {
        b.builtin = true;
        b.edition = 1;
        b.family = "mine".into();
    });
    refused(
        &f,
        GUARDIAN,
        json!([create("a", &b, ROOM_OTHER)]),
        "colors.builtin_readonly",
        "builtin",
    );
    let edition = base("ours", |b| b.edition = 1);
    refused(
        &f,
        GUARDIAN,
        json!([create("a", &edition, ROOM_OTHER)]),
        "colors.builtin_readonly",
        "edition",
    );
    // colors-builtin belongs to the module: no custom scheme there either
    refused(
        &f,
        GUARDIAN,
        json!([create("a", &base("ours", |_| {}), ROOM_BUILTIN)]),
        "colors.builtin_readonly",
        "builtin",
    );
    // nor taking the mark off a built-in object that is not frozen
    let unmark = json!([{ "op": "update", "id": loose, "types": { "colors:Scheme": { "builtin": false } } }]);
    refused(&f, GUARDIAN, unmark, "colors.builtin_readonly", "builtin");
}

#[test]
fn colors_builtin_belongs_to_the_module() {
    let f = tenant();
    let (ty, attrs) = setup::attributes(&base("spare", |_| {}));
    let spare = f.put(&ty, ROOM_BUILTIN, attrs, false);
    for who in [GUARDIAN, PERSON] {
        let update = json!([{ "op": "update", "id": spare, "types": { "colors:Scheme": { "title": "X" } } }]);
        let e = order(&f, who, update).unwrap_err();
        // the hook, or for a designer the kernel's rights first
        assert!(
            e["error_id"] == "colors.builtin_readonly" || e["error_id"] == "rights.denied",
            "{e}"
        );
    }
    refused(
        &f,
        GUARDIAN,
        json!([{ "op": "delete", "id": spare }]),
        "colors.builtin_readonly",
        "builtin",
    );
    // a logo of a scheme there
    let e = order(&f, GUARDIAN, logo_ops(&spare, "image/png", &png(64))).unwrap_err();
    assert_eq!(refusal(&e), ("colors.builtin_readonly", "builtin"), "{e}");
    assert!(logos(&f).is_empty());
}

/// An object in `colors-builtin` that another account created is held to the room rule, also
/// when the system account writes it: only what the module created there may carry the marks.
#[test]
fn only_what_the_module_created_in_colors_builtin_may_carry_the_marks() {
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
    attrs["key"] = json!("standard-5");
    attrs["edition"] = json!(5);
    let forged = f.put(&ty, ROOM_BUILTIN, attrs, false);
    f.state
        .borrow_mut()
        .store
        .objects
        .get_mut(&forged)
        .unwrap()
        .created_by = GUARDIAN.into();
    let update =
        json!([{ "op": "update", "id": forged, "types": { "colors:Scheme": { "title": "X" } } }]);
    refused(&f, CARRIER, update, "colors.builtin_readonly", "builtin");
}

/// Linking `supersedes` is no update: its own hook at the end `supersedes` checks the scheme
/// that carries it, in an order of its own too.
#[test]
fn linking_supersedes_later_is_checked() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    order(
        &f,
        PERSON,
        json!([create("a", &base("ours", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
    let a = id(&f, ROOM_CUSTOM, "ours");
    f.state.borrow_mut().hook_calls.clear();
    let link = json!([{ "op": "link", "reference": LINK_SUPERSEDES, "from": a, "to": std1 }]);
    refused(&f, PERSON, link, "colors.builtin_readonly", "supersedes");
    assert_eq!(hook_runs(&f), 1, "the holder's end only");
    // an origin link runs no hook
    f.state.borrow_mut().hook_calls.clear();
    let origin =
        json!([{ "op": "link", "reference": "colors:Scheme.origin", "from": a, "to": std1 }]);
    order(&f, PERSON, origin).unwrap();
    assert_eq!(hook_runs(&f), 0);
}

#[test]
fn a_kernel_error_other_than_not_found_is_the_answer() {
    let f = tenant();
    order(
        &f,
        PERSON,
        json!([create("a", &base("ours", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
    let a = id(&f, ROOM_CUSTOM, "ours");
    let fail = json!({ "error_id": "module.timeout", "status": 503 }).to_string();
    f.state
        .borrow_mut()
        .failures
        .insert(format!("get {a}"), fail);
    let update =
        json!([{ "op": "update", "id": a, "types": { "colors:Scheme": { "title": "X" } } }]);
    let e = order(&f, PERSON, update).unwrap_err();
    assert_eq!(e["error_id"], "module.timeout");
}

#[test]
fn an_object_that_is_no_scheme_at_the_end_passes() {
    // [update, detach] of a scheme type in one order: the end state carries no scheme type, so a
    // value that would be refused does not matter any more; the logo that is left is checked
    let (f, _, x) = with_both();
    let ops = json!([
        { "op": "update", "id": x, "types": { "colors:Scheme": { "edition": 3 } } },
        { "op": "detach", "id": x, "type": "colors:BaseScheme" },
    ]);
    order(&f, PERSON, ops).unwrap();
    assert_eq!(f.store().objects[&x].types(), ["colors:Logo"]);
    assert_eq!(hook_runs(&f), 2, "before the detach and at the end");
    assert!(content_read(&f));
}

// an object that is a scheme and a logo

/// A tenant with a custom base scheme and, as a logo of it with a PNG, an object that is a base
/// scheme itself; the ids of both, no hook calls recorded.
fn with_both() -> (Fake, String, String) {
    let (f, a) = with_scheme();
    order(&f, PERSON, both_ops(&a, "image/png", &png(64), false)).unwrap();
    let x = logos(&f)[0].clone();
    f.state.borrow_mut().hook_calls.clear();
    (f, a, x)
}

/// The order that creates one object as base scheme `both` and as logo of `scheme` with content:
/// with both types at once, or (`attach`) as a logo the scheme type is attached to at the end.
fn both_ops(scheme: &str, media_type: &str, bytes: &[u8], attach: bool) -> Value {
    let (ty, attrs) = setup::attributes(&base("both", |_| {}));
    let mut ops = logo_ops(scheme, media_type, bytes);
    if attach {
        let op = json!({ "op": "attach", "id": "logo", "type": ty, "values": attrs });
        ops.as_array_mut().unwrap().push(op);
    } else {
        ops[0]["types"][ty] = attrs;
    }
    ops
}

/// `attach` of a base scheme with the marks of a built-in one and broken values.
fn attach_forged(id: &str) -> Value {
    let (ty, mut attrs) = setup::attributes(&base("standard-7", |_| {}));
    attrs["builtin"] = json!(true);
    attrs["edition"] = json!(7);
    attrs["family"] = json!("standard");
    attrs["length"] = json!(3);
    json!({ "op": "attach", "id": id, "type": ty, "values": attrs })
}

/// The type the kernel names at the top level when an order's first event is of a logo: the scheme
/// attached after it is checked all the same.
#[test]
fn a_scheme_attached_to_a_logo_is_checked() {
    let (f, a) = with_scheme();
    // a new logo without content, linked, then the scheme type
    let mut ops = logo_ops(&a, "image/png", &png(64));
    ops.as_array_mut().unwrap().remove(2);
    ops.as_array_mut().unwrap().push(attach_forged("logo"));
    refused(&f, PERSON, ops, "colors.builtin_readonly", "builtin");
    // the scheme type before the link
    let mut ops = logo_ops(&a, "image/png", &png(64));
    ops[1] = attach_forged("logo");
    ops[2] = json!({ "op": "link", "reference": LINK_LOGO, "from": "logo", "to": a });
    refused(&f, PERSON, ops, "colors.builtin_readonly", "builtin");

    // a logo that is there: with new content first, with new content after, and alone
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    let content = json!({ "op": "content", "id": logo, "mediaType": "image/png",
        "base64": base64_encode(&png(64)) });
    for ops in [
        json!([content, attach_forged(&logo)]),
        json!([attach_forged(&logo), content]),
        json!([attach_forged(&logo)]),
    ] {
        refused(&f, PERSON, ops, "colors.builtin_readonly", "builtin");
    }
    // without the mark builtin the other marks and the values are checked too
    let mut op = attach_forged(&logo);
    op["values"]["builtin"] = json!(false);
    let ops = json!([content, op]);
    refused(&f, PERSON, ops, "colors.builtin_readonly", "edition");
    op["values"]["edition"] = json!(0);
    op["values"]["family"] = op["values"]["key"].clone();
    let ops = json!([content, op]);
    refused(&f, PERSON, ops, "colors.length", "length");
}

/// The other way round: the first event names the scheme type, the content is checked all the same.
#[test]
fn the_content_of_a_logo_that_is_a_scheme_is_checked() {
    for attach in [false, true] {
        let (f, a) = with_scheme();
        let ops = both_ops(&a, "image/svg+xml", onload_svg(), attach);
        refused(&f, PERSON, ops, "colors.logo_svg", "attribute:onload");
        let ops = both_ops(&a, "image/png", &png(300 * 1024), attach);
        refused(&f, PERSON, ops, "colors.logo_size", "");
        // what is right on both sides passes, in one run
        f.state.borrow_mut().hook_calls.clear();
        order(&f, PERSON, both_ops(&a, "image/svg+xml", &svg(512), attach)).unwrap();
        // at the end, and before the attach
        assert_eq!(hook_runs(&f), 1 + usize::from(attach));
    }
    // later: an update of the scheme before or after the content
    let (f, _, x) = with_both();
    let title =
        json!({ "op": "update", "id": x, "types": { "colors:Scheme": { "title": "Both" } } });
    let content = json!({ "op": "content", "id": x, "mediaType": "image/svg+xml",
        "base64": base64_encode(onload_svg()) });
    for ops in [json!([title, content]), json!([content, title])] {
        refused(&f, PERSON, ops, "colors.logo_svg", "attribute:onload");
    }
}

/// An order that touches one side of such an object has both checked: the end state counts, not
/// the event.
#[test]
fn both_sides_are_checked_when_the_order_touches_one() {
    let (f, _, x) = with_both();
    let edit = |change: &dyn Fn(&mut crate::fake::Obj)| {
        change(f.state.borrow_mut().store.objects.get_mut(&x).unwrap())
    };
    let title =
        json!([{ "op": "update", "id": x, "types": { "colors:Scheme": { "title": "Both" } } }]);
    let content = json!([{ "op": "content", "id": x, "mediaType": "image/png",
        "base64": base64_encode(&png(64)) }]);
    order(&f, PERSON, title.clone()).unwrap();
    // content stored before the hook existed
    edit(&|o| o.content = Some(("image/svg+xml".into(), onload_svg().to_vec())));
    refused(&f, PERSON, title, "colors.logo_svg", "attribute:onload");
    // a scheme stored before the hook existed
    edit(&|o| {
        o.attrs.insert("edition".into(), json!(4));
    });
    refused(&f, PERSON, content, "colors.builtin_readonly", "edition");
}

/// `attach` of a valid signal scheme `ours` to object `id`.
fn attach_signal(id: &str) -> Value {
    let (ty, attrs) = setup::attributes(&signal("ours", |_| {}));
    json!({ "op": "attach", "id": id, "type": ty, "values": attrs })
}

/// A tenant with a custom object that carries both scheme types, stored without the hook.
fn with_both_schemes() -> (Fake, String) {
    let (f, a) = with_scheme();
    f.state.borrow_mut().hooks = false;
    order(&f, PERSON, json!([attach_signal(&a)])).unwrap();
    f.state.borrow_mut().hooks = true;
    (f, a)
}

/// Why both scheme types on one object are refused: both declare `darkRule`, so the operations
/// cannot read it, and as the tenant's default it stops `resolve` for everyone.
#[test]
fn an_object_with_both_scheme_types_cannot_be_read() {
    let (f, a) = with_both_schemes();
    let fails = |op: &str, params: Value| {
        let e = crate::run(&f.as_(READER), op, &params.to_string()).unwrap_err();
        let e: Value = serde_json::from_str(&e).unwrap();
        assert_eq!(e["error_id"], "colors.kernel_answer", "{op}: {e}");
        assert_eq!(e["params"]["target"], json!(a), "{op}: {e}");
    };
    fails("check", json!({ "scheme": a }));
    fails("resolve", json!({ "base": a }));
    fails("resolve", json!({ "signal": a }));
    crate::run(&f.as_(READER), "resolve", "{}").unwrap();
    let config = f.store().ids_of("colors:Config")[0].clone();
    let mut s = f.state.borrow_mut();
    let links = &mut s.store.objects.get_mut(&config).unwrap().links;
    links.insert(setup::LINK_COLOR_SCHEME.into(), vec![a.clone()]);
    drop(s);
    fails("resolve", json!({}));
}

#[test]
fn an_object_with_both_scheme_types_is_refused() {
    // attached: before it happens (`a_scheme_keeps_its_kind`); created with both: at the end
    let f = tenant();
    let mut both = create("b", &base("both", |_| {}), ROOM_CUSTOM);
    let (ty, attrs) = setup::attributes(&signal("both", |_| {}));
    both["types"][ty] = attrs;
    let ops = json!([both]);
    let e = refused(&f, PERSON, ops, "colors.definition", "type");
    assert!(e["hint"].as_str().unwrap().contains("detach"), "{e}");
    // the marks of a built-in scheme come first, the values after
    for (name, value, error, field) in [
        ("builtin", json!(true), "colors.builtin_readonly", "builtin"),
        ("edition", json!(2), "colors.builtin_readonly", "edition"),
        ("title", json!(""), "colors.definition", "type"),
    ] {
        let mut op = both.clone();
        for ty in [BASE, SIGNAL] {
            op["types"][ty][name] = value.clone();
        }
        refused(&f, PERSON, json!([op]), error, field);
    }
    // the module's own account as well
    let mut op = create("b", &base("both", |_| {}), ROOM_BUILTIN);
    let (ty, attrs) = setup::attributes(&signal("both", |_| {}));
    op["types"][ty] = attrs;
    refused(&f, CARRIER, json!([op]), "colors.definition", "type");
}

/// An object stored with both scheme types can be put right: one type detached, or deleted.
#[test]
fn a_stored_object_with_both_scheme_types_can_be_cleaned_up() {
    let detach = |id: &str, ty: &str| json!({ "op": "detach", "id": id, "type": ty });
    let title = |id: &str| json!({ "op": "update", "id": id, "types": { "colors:Scheme": { "title": "Ours" } } });
    for (gone, left) in [
        ("colors:BaseScheme", "colors:SignalScheme"),
        ("colors:SignalScheme", "colors:BaseScheme"),
    ] {
        // the detach alone, and with a change in the same order
        for change in [false, true] {
            let (f, a) = with_both_schemes();
            // a change that leaves both types is refused
            let ops = json!([title(&a)]);
            refused(&f, PERSON, ops, "colors.definition", "type");
            let ops = match change {
                true => json!([title(&a), detach(&a, gone)]),
                false => json!([detach(&a, gone)]),
            };
            order(&f, PERSON, ops).unwrap();
            assert_eq!(f.store().objects[&a].types(), [left]);
            // it reads and can be changed again
            let params = json!({ "scheme": a }).to_string();
            crate::run(&f.as_(READER), "check", &params).unwrap();
            order(&f, PERSON, json!([title(&a)])).unwrap();
        }
    }
    let (f, a) = with_both_schemes();
    order(&f, PERSON, json!([{ "op": "delete", "id": a }])).unwrap();
    assert!(!f.store().objects.contains_key(&a));

    // with the mark of a built-in scheme: taking the mark off and one type in one order
    let (f, a) = with_both_schemes();
    let mut s = f.state.borrow_mut();
    let o = s.store.objects.get_mut(&a).unwrap();
    o.attrs.insert("builtin".into(), json!(true));
    drop(s);
    let off = detach(&a, "colors:SignalScheme");
    refused(
        &f,
        PERSON,
        json!([off]),
        "colors.builtin_readonly",
        "builtin",
    );
    let unmark =
        json!({ "op": "update", "id": a, "types": { "colors:Scheme": { "builtin": false } } });
    order(&f, PERSON, json!([unmark, off])).unwrap();
    assert_eq!(f.store().objects[&a].types(), ["colors:BaseScheme"]);
}

// the kind of a scheme

const BASE: &str = "colors:BaseScheme";
const SIGNAL: &str = "colors:SignalScheme";

fn attach(id: &str, scheme: &Scheme) -> Value {
    let (ty, attrs) = setup::attributes(scheme);
    json!({ "op": "attach", "id": id, "type": ty, "values": attrs })
}

fn detach(id: &str, ty: &str) -> Value {
    json!({ "op": "detach", "id": id, "type": ty })
}

/// The second scheme type is refused before it is attached: in both directions, for every account,
/// whatever follows in the order, in a room the system account does not read, and on an object the
/// same order created.
#[test]
fn a_scheme_keeps_its_kind() {
    let f = tenant();
    let kinds = [
        (BASE, SIGNAL, base("k", |_| {}), signal("k", |_| {})),
        (SIGNAL, BASE, signal("k", |_| {}), base("k", |_| {})),
    ];
    for (who, room) in [
        (PERSON, ROOM_CUSTOM),
        (GUARDIAN, ROOM_CUSTOM),
        (CARRIER, ROOM_CUSTOM),
        (GUARDIAN, ROOM_OTHER),
    ] {
        for (from, to, first, then) in &kinds {
            order(&f, who, json!([create("a", first, room)])).unwrap();
            let a = id(&f, room, "k");
            let add = attach(&a, then);
            for ops in [
                json!([add]),
                json!([add, detach(&a, from)]),
                json!([add, detach(&a, to)]),
            ] {
                let e = refused(&f, who, ops, "colors.kind_fixed", "type");
                assert_eq!(e["status"], 409);
                assert_eq!(e["params"]["target"], json!(a));
                assert_eq!(e["params"]["hook"], "colors:validate");
            }
            // its own type again, and the only type taken off first: the kernel refuses
            let e = order(&f, who, json!([attach(&a, first)])).unwrap_err();
            assert_eq!(e["error_id"], "type.already_attached");
            let e = order(&f, who, json!([detach(&a, from), add])).unwrap_err();
            assert_eq!(e["error_id"], "type.last");
            order(&f, who, json!([{ "op": "delete", "id": a }])).unwrap();
        }
    }
    for (from, _, first, then) in &kinds {
        let ops = json!([
            create("a", first, ROOM_CUSTOM),
            attach("a", then),
            detach("a", from)
        ]);
        refused(&f, PERSON, ops, "colors.kind_fixed", "type");
    }
}

/// Rights of [`OUTSIDER`] on schemes and logos in `room`, never `read` (nor `write`, which covers it).
fn blind(f: &Fake, arts: &[&str], room: &str) {
    let types = ["colors:Scheme", BASE, SIGNAL, "colors:Logo"];
    let right = Right::new(arts, &types, room);
    f.state.borrow_mut().extra_rights = vec![(OUTSIDER.into(), right)];
}

/// An id that names nothing.
const NOTHING: &str = "00000000-0000-4000-8000-00000000dead";

/// The refusal of `ops` for [`OUTSIDER`], the id `a` in it left out.
#[track_caller]
fn unseen(f: &Fake, a: &str, ops: Value) -> String {
    refused(f, OUTSIDER, ops, "object.not_found", "")
        .to_string()
        .replace(a, "ID")
}

/// A writer who cannot read an object learns nothing from `attach` and `detach` of a scheme type:
/// a base scheme, a signal scheme, a built-in one, a default, one with a logo type and an id that
/// names nothing all give the same answer, for each operation, with and without the right to do it. The
/// kernel gives it before the hook; before 0.13.0-alpha.2 the hook does.
#[test]
fn an_attach_or_detach_tells_nothing_about_an_unreadable_object() {
    let (f, _, both) = with_both();
    order(
        &f,
        PERSON,
        json!([create("s", &signal("sig", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
    let ids = [
        NOTHING.to_string(),
        both,
        id(&f, ROOM_CUSTOM, "sig"),
        id(&f, ROOM_BUILTIN, "standard-1"),
        id(&f, ROOM_BUILTIN, "signal-standard-2"),
    ];
    let place: &[&str] = &["place"];
    let change: &[&str] = &["create", "delete"];
    for (arts, late) in [
        (place, false),
        (change, false),
        (place, true),
        (change, true),
    ] {
        blind(&f, arts, "root");
        f.state.borrow_mut().read_late = late;
        for op in [
            |a: &str| json!([attach(a, &base("k", |_| {}))]),
            |a: &str| json!([attach(a, &signal("k", |_| {}))]),
            |a: &str| json!([detach(a, BASE)]),
            |a: &str| json!([detach(a, SIGNAL)]),
        ] {
            let answers = ids.each_ref().map(|a| unseen(&f, a, op(a)));
            assert!(answers.iter().all(|e| *e == answers[0]), "{answers:?}");
            assert!(!answers[0].contains("colors."), "{}", answers[0]);
            assert_eq!(answers[0].contains("hook"), late, "{}", answers[0]);
        }
    }
}

/// Before 0.13.0-alpha.2 the kernel asks for `create` and `delete` on the type, not for `read`: without the hook an account
/// that holds only these turns a base scheme into a signal scheme. The hook stops it, and an attach to an
/// object the same order created as well. A logo a designer creates and has not linked yet, which they
/// cannot read, takes a scheme type.
#[test]
fn rights_to_attach_without_read_do_not_change_the_kind() {
    let (f, a) = with_scheme();
    f.state.borrow_mut().read_late = true;
    blind(&f, &["create", "delete"], ROOM_CUSTOM);
    let turn = json!([attach_signal(&a), detach(&a, BASE)]);
    f.state.borrow_mut().hooks = false;
    let before = f.store().clone();
    order(&f, OUTSIDER, turn.clone()).unwrap();
    assert_eq!(f.store().objects[&a].types(), [SIGNAL]);
    f.state.borrow_mut().store = before;
    f.state.borrow_mut().hooks = true;
    refused(&f, OUTSIDER, turn, "object.not_found", "");
    let mut ops = logo_ops(&a, "image/png", &png(64));
    let link = json!({ "op": "link", "reference": LINK_LOGO, "from": "logo", "to": a });
    ops[1] = attach("logo", &base("both", |_| {}));
    ops[2] = link;
    order(&f, PERSON, ops).unwrap();
    let ops = json!([
        create("n", &base("new", |_| {}), ROOM_CUSTOM),
        attach("n", &signal("new", |_| {})),
        detach("n", BASE)
    ]);
    // what the order itself created is no secret to its writer
    refused(&f, OUTSIDER, ops, "colors.kind_fixed", "type");
    // the other forms in which the kernel takes an id are no local names
    for form in [
        a.to_uppercase(),
        a.replace('-', ""),
        format!("{{{a}}}"),
        format!("urn:uuid:{a}"),
    ] {
        for (on, op) in [
            (
                "create",
                json!({ "op": "attach", "id": form, "types": { SIGNAL: {} } }),
            ),
            (
                "delete",
                json!({ "op": "detach", "id": form, "type": BASE }),
            ),
        ] {
            let params = json!({ "phase": "before", "on": on, "type": "colors:Scheme", "id": a,
                "op": op });
            let e = crate::run(&f.as_(OUTSIDER), "validate", &params.to_string()).unwrap_err();
            assert!(e.contains("object.not_found"), "{on} {form}: {e}");
        }
    }
    // creating alone needs no `read`
    let ops = json!([create("n", &base("new", |_| {}), ROOM_CUSTOM)]);
    order(&f, OUTSIDER, ops).unwrap();
}

/// The kernel asks for `read` once per object and order. The hook asks on the state each operation meets: once
/// the only type the writer reads is off, a scheme type is not attached any more.
#[test]
fn the_hook_asks_for_read_again_within_the_order() {
    let (f, a) = with_scheme();
    {
        let mut s = f.state.borrow_mut();
        let o = s.store.objects.get_mut(&a).unwrap();
        o.also.insert(OTHER_SETTINGS.into(), Default::default());
    }
    let types = ["colors:Scheme", BASE, SIGNAL];
    let mut rights = vec![Right::new(&["read"], &[OTHER_SETTINGS], ROOM_CUSTOM)];
    rights.push(Right::new(
        &["create", "delete"],
        &[types[0], BASE, SIGNAL, OTHER_SETTINGS],
        ROOM_CUSTOM,
    ));
    let rights = rights.into_iter().map(|r| (OUTSIDER.to_string(), r));
    f.state.borrow_mut().extra_rights = rights.collect();
    let ops = json!([detach(&a, OTHER_SETTINGS), attach_signal(&a)]);
    let e = refused(&f, OUTSIDER, ops, "object.not_found", "");
    assert_eq!(e["params"]["hook"], "colors:validate", "{e}");
}

/// A local name may look like an id. The kernel takes it for the object the order created, also when an
/// object with that id exists: the writer need not read the new one, and the other stays untouched.
/// Without such a local name the same text is the existing object, which the writer has to read.
#[test]
fn a_local_name_in_the_form_of_an_id_is_the_new_object() {
    let (f, a) = with_scheme();
    order(
        &f,
        PERSON,
        json!([create("o", &base("other", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
    let other = id(&f, ROOM_CUSTOM, "other");
    let kept = f.store();
    // a designer does not read a logo before it is linked
    for name in [NOTHING, other.as_str()] {
        let ops = json!([
            { "op": "create", "ref": name, "room": ROOM_CUSTOM, "types": { "colors:Logo": {} } },
            attach(name, &base("both", |_| {})),
            { "op": "link", "reference": LINK_LOGO, "from": name, "to": a },
        ]);
        order(&f, PERSON, ops).unwrap();
        let both = id(&f, ROOM_CUSTOM, "both");
        assert_ne!(both, other);
        assert_eq!(f.store().objects[&both].types().len(), 2);
        assert_eq!(f.store().objects[&other].types(), [BASE]);
        f.state.borrow_mut().store = kept.clone();
    }
    blind(&f, &["create", "delete"], ROOM_CUSTOM);
    let turn = [
        attach(&other, &signal("turned", |_| {})),
        detach(&other, BASE),
    ];
    for op in &turn {
        unseen(&f, &other, json!([op]));
    }
    // the new object has a kind of its own to keep
    let new = create(&other, &base("new", |_| {}), ROOM_CUSTOM);
    let ops = json!([new, turn[0], turn[1]]);
    refused(&f, OUTSIDER, ops, "colors.kind_fixed", "type");
}

/// Who reads the scheme gets the module's answer: also without any right to change it, in a room only
/// the writer reads, and as the system account.
#[test]
fn a_writer_who_reads_the_scheme_is_told_its_kind() {
    let (f, a) = with_scheme();
    let there = {
        let attrs = f.store().objects[&a].attrs.clone();
        f.put(BASE, ROOM_OTHER, Value::Object(attrs), false)
    };
    let types = ["colors:Scheme", BASE, SIGNAL];
    let right = Right::new(&["read"], &types, ROOM_OTHER);
    f.state.borrow_mut().extra_rights = vec![(OUTSIDER.into(), right)];
    assert!(f.as_(CARRIER).get(&there).is_err());
    for (who, at) in [
        (READER, &a),
        (PERSON, &a),
        (CARRIER, &a),
        (OUTSIDER, &there),
    ] {
        let e = refused(
            &f,
            who,
            json!([attach_signal(at)]),
            "colors.kind_fixed",
            "type",
        );
        assert_eq!(e["params"]["target"], json!(at), "{who}");
    }
    // the others do not read it there
    for who in [READER, PERSON, CARRIER] {
        let ops = json!([attach_signal(&there)]);
        refused(&f, who, ops, "object.not_found", "");
    }
}

/// Deleting a built-in scheme: who reads it gets `colors.builtin_readonly`; who can neither read nor
/// delete it gets the kernel's answer, the same as for an id that names nothing, and the hook none.
/// Neither the right to delete nor a scheme that is not frozen opens a way around the hook. The kernel
/// deletes frozen objects too: the hook alone protects them.
#[test]
fn deleting_an_unreadable_built_in_scheme_is_refused_and_told_nothing() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let delete = |a: &str| json!([{ "op": "delete", "id": a }]);
    let ours = |ops: Value| {
        for who in [READER, GUARDIAN] {
            refused(&f, who, ops.clone(), "colors.builtin_readonly", "builtin");
        }
    };
    ours(delete(&std1));
    let nothing = unseen(&f, NOTHING, delete(NOTHING));
    assert!(!nothing.contains("hook"), "{nothing}");
    assert_eq!(unseen(&f, &std1, delete(&std1)), nothing);

    blind(&f, &["delete"], "root");
    unseen(&f, &std1, delete(&std1));
    let thaw = |a: &str| {
        let mut s = f.state.borrow_mut();
        s.store.objects.get_mut(a).unwrap().frozen = false;
    };
    thaw(&std1);
    unseen(&f, &std1, delete(&std1));
    f.state.borrow_mut().extra_rights.clear();
    unseen(&f, &std1, delete(&std1));
    ours(delete(&std1));
    // a custom scheme is the kernel's to decide: without `read` it is not there, before 0.13.0-alpha.2 the
    // right to delete it was enough
    let a = {
        order(
            &f,
            PERSON,
            json!([create("a", &base("a", |_| {}), ROOM_CUSTOM)]),
        )
        .unwrap();
        id(&f, ROOM_CUSTOM, "a")
    };
    unseen(&f, &a, delete(&a));
    blind(&f, &["delete"], ROOM_CUSTOM);
    let e = unseen(&f, &a, delete(&a));
    assert_eq!(e, nothing);
    f.state.borrow_mut().read_late = true;
    order(&f, OUTSIDER, delete(&a)).unwrap();
    // there the hook refuses for a built-in one
    blind(&f, &["delete"], "root");
    let e = unseen(&f, &std1, delete(&std1));
    assert!(e.contains("colors:validate"), "{e}");
    // the fake deletes frozen objects as the kernel does from 0.13.0-alpha.2 on, so the refusals above
    // are the hook's
    f.state.borrow_mut().hooks = false;
    let config = f.store().ids_of("colors:Config")[0].clone();
    f.state.borrow_mut().store.objects.remove(&config);
    order(&f, GUARDIAN, delete(&std1)).unwrap();
    assert!(f.store().by_key(ROOM_BUILTIN, "standard-1").is_none());
}

/// An order that changes a scheme and then deletes it: the hook at the end reads the scheme as it was
/// before the order, marked as deleted, and leaves it alone, also when it was invalid before.
#[test]
fn a_scheme_changed_and_deleted_in_one_order_is_gone() {
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&base("bad", |_| {}));
    attrs["length"] = json!(7);
    let bad = f.put(&ty, ROOM_CUSTOM, attrs, false);
    let update =
        json!({ "op": "update", "id": bad, "types": { "colors:Scheme": { "title": "X" } } });
    let e = order(&f, PERSON, json!([update])).unwrap_err();
    assert_eq!(e["params"]["hook"], "colors:validate", "{e}");
    let delete = json!({ "op": "delete", "id": bad });
    order(&f, PERSON, json!([update, delete])).unwrap();
    assert!(!f.store().objects.contains_key(&bad));

    // a logo stored before the hook existed, given content the hook refuses and deleted
    let (f, a) = with_scheme();
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    let unsafe_svg = Some(("image/svg+xml".into(), onload_svg().to_vec()));
    let mut s = f.state.borrow_mut();
    s.store.objects.get_mut(&logo).unwrap().content = unsafe_svg;
    drop(s);
    let content = json!({ "op": "content", "id": logo, "mediaType": "image/svg+xml",
        "base64": base64_encode(onload_svg()) });
    refused(
        &f,
        PERSON,
        json!([content]),
        "colors.logo_svg",
        "attribute:onload",
    );
    order(&f, PERSON, json!([content, { "op": "delete", "id": logo }])).unwrap();
    assert!(logos(&f).is_empty());
}

/// A scheme moved to a room where neither the system account nor the writer reads it: the hook cannot
/// tell a built-in one, so the right to delete there is not enough. What the same order created is
/// its writer's own.
#[test]
fn a_scheme_out_of_reach_for_both_is_not_deleted() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    {
        let mut s = f.state.borrow_mut();
        s.store.objects.get_mut(&std1).unwrap().room = ROOM_OTHER.into();
    }
    let delete = json!([{ "op": "delete", "id": std1 }]);
    // without the right the kernel answers, as for an unknown id
    let theirs = unseen(&f, &std1, delete.clone());
    assert!(!theirs.contains("hook"), "{theirs}");
    blind(&f, &["create", "delete"], ROOM_OTHER);
    assert_eq!(unseen(&f, &std1, delete.clone()), theirs);
    // before 0.13.0-alpha.2 the hook answers
    f.state.borrow_mut().read_late = true;
    let ours = unseen(&f, &std1, delete.clone());
    assert!(ours.contains("colors:validate"), "{ours}");
    f.state.borrow_mut().read_late = false;
    // who reads it is told why
    refused(&f, GUARDIAN, delete, "colors.builtin_readonly", "builtin");
    let ops = json!([create("b", &base("own", |_| {}), ROOM_OTHER), { "op": "delete", "id": "b" }]);
    order(&f, OUTSIDER, ops).unwrap();
}

/// A writer whose rights name a scheme type but not `colors:Scheme` sees the object without the part
/// that holds `builtin`, and one who reads another type of it sees no scheme at all. Where the system
/// account does not read the object either, the hook cannot tell a built-in scheme and refuses to
/// delete it, to take the type off and to change it. With `read` on `colors:Scheme` it can tell.
#[test]
fn a_view_without_the_marks_does_not_open_a_built_in_scheme() {
    let (f, a) = with_scheme();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    {
        let mut s = f.state.borrow_mut();
        for x in [&std1, &a] {
            s.store.objects.get_mut(x).unwrap().room = ROOM_OTHER.into();
        }
        // a second type, which its reader sees without the scheme's
        let o = s.store.objects.get_mut(&std1).unwrap();
        o.also.insert(OTHER_SETTINGS.into(), Default::default());
    }
    let rights = |list: &[(&[&str], &[&str])]| {
        let rights = list.iter().map(|(arts, types)| {
            let right = Right::new(arts, types, ROOM_OTHER);
            (OUTSIDER.to_string(), right)
        });
        f.state.borrow_mut().extra_rights = rights.collect();
    };
    let delete = |x: &str| json!([{ "op": "delete", "id": x }]);
    let every: &[&str] = &["colors:Scheme", BASE, OTHER_SETTINGS];
    for seen in [BASE, OTHER_SETTINGS] {
        // without the right to delete the kernel refuses itself
        rights(&[(&["read"], &[seen])]);
        let e = order(&f, OUTSIDER, delete(&std1)).unwrap_err();
        assert!(!e.to_string().contains("colors:validate"), "{e}");
        rights(&[(&["read"], &[seen]), (&["delete"], every)]);
        for ops in [delete(&std1), json!([detach(&std1, BASE)])] {
            let e = refused(&f, OUTSIDER, ops, "object.not_found", "");
            assert_eq!(e["params"]["id"], json!(std1), "{e}");
            assert_eq!(e["params"]["hook"], "colors:validate", "{e}");
            assert!(e["hint"].as_str().unwrap().contains("colors:Scheme"), "{e}");
        }
    }
    rights(&[(&["write"], &[BASE]), (&["delete"], every)]);
    // a custom scheme there looks the same
    refused(&f, OUTSIDER, delete(&a), "object.not_found", "");
    let paper = json!([{ "op": "update", "id": a, "types": { BASE: { "paperLight": { "l": 1, "c": 0, "h": 0 } } } }]);
    let e = refused(&f, OUTSIDER, paper, "colors.unreadable", "");
    assert_eq!(e["params"]["target"], json!(a));

    // `write` covers `read`
    rights(&[(&["write", "delete"], every)]);
    let title =
        json!([{ "op": "update", "id": a, "types": { "colors:Scheme": { "title": "T" } } }]);
    refused(
        &f,
        OUTSIDER,
        delete(&std1),
        "colors.builtin_readonly",
        "builtin",
    );
    order(&f, OUTSIDER, title).unwrap();
    order(&f, OUTSIDER, delete(&a)).unwrap();
}

/// From kernel 0.13.0-beta.1 on, `delete` on one type an object has had since its creation, but no facet,
/// deletes all of it. The hook runs for the scheme type whatever type the right names, so a built-in scheme stays.
#[test]
fn the_right_to_delete_another_type_does_not_reach_a_built_in_scheme() {
    let (f, a) = with_scheme();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let give = |x: &str, room: &str, later: bool| {
        let mut s = f.state.borrow_mut();
        let o = s.store.objects.get_mut(x).unwrap();
        o.also.insert(OTHER_SETTINGS.into(), Default::default());
        o.room = room.into();
        o.later = later
            .then(|| OTHER_SETTINGS.to_string())
            .into_iter()
            .collect();
    };
    let rights = |arts: &[&str], room: &str| {
        let right = Right::new(arts, &[OTHER_SETTINGS], room);
        f.state.borrow_mut().extra_rights = vec![(OUTSIDER.to_string(), right)];
    };
    let delete = |x: &str| json!([{ "op": "delete", "id": x }]);

    give(&std1, ROOM_BUILTIN, false);
    rights(&["read", "delete"], ROOM_BUILTIN);
    let readonly = "colors.builtin_readonly";
    refused(&f, OUTSIDER, delete(&std1), readonly, "builtin");
    // the readable type taken off first: nothing is left the writer reads or may delete
    f.state
        .borrow_mut()
        .store
        .objects
        .get_mut(&std1)
        .unwrap()
        .frozen = false;
    let both = json!([detach(&std1, OTHER_SETTINGS), { "op": "delete", "id": std1 }]);
    let e = order(&f, OUTSIDER, both).unwrap_err();
    assert_eq!(e["error_id"], "object.not_found", "{e}");
    assert!(f.store().objects.contains_key(&std1));
    // where the system account does not read it, the writer is told what is missing
    give(&std1, ROOM_OTHER, false);
    rights(&["read", "delete"], ROOM_OTHER);
    refused(&f, OUTSIDER, delete(&std1), "object.not_found", "");

    // a custom scheme: not with a facet or a type attached later, but with one it was created with
    f.state.borrow_mut().store.objects.get_mut(&a).unwrap().also =
        [(FACET.to_string(), Default::default())].into();
    let facet = Right::new(&["read", "delete"], &[FACET], ROOM_CUSTOM);
    f.state.borrow_mut().extra_rights = vec![(OUTSIDER.to_string(), facet)];
    let e = order(&f, OUTSIDER, delete(&a)).unwrap_err();
    assert_eq!(e["error_id"], "rights.denied", "{e}");
    give(&a, ROOM_CUSTOM, true);
    rights(&["read", "delete"], ROOM_CUSTOM);
    let e = order(&f, OUTSIDER, delete(&a)).unwrap_err();
    assert_eq!(e["error_id"], "rights.denied", "{e}");
    give(&a, ROOM_CUSTOM, false);
    order(&f, OUTSIDER, delete(&a)).unwrap();
}

/// A scheme type attached to an object whose scheme side neither the system account nor the writer
/// reads: the order is refused at its end, whether the system account sees nothing of the object or
/// its logo side only. Otherwise a mark of a built-in scheme could be written unseen.
#[test]
fn a_scheme_type_attached_out_of_sight_is_refused() {
    let (f, a) = with_scheme();
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    let other = f.put(OTHER_SETTINGS, ROOM_OTHER, json!({}), false);
    {
        let mut s = f.state.borrow_mut();
        s.store.objects.get_mut(&logo).unwrap().room = ROOM_OTHER.into();
        s.extra_rights = vec![
            (
                OUTSIDER.into(),
                Right::new(&["read"], &["colors:Logo", OTHER_SETTINGS], ROOM_OTHER),
            ),
            (
                OUTSIDER.into(),
                Right::new(&["create"], &["colors:Scheme", BASE], ROOM_OTHER),
            ),
        ];
    }
    for x in [&logo, &other] {
        let ops = json!([attach_forged(x)]);
        let e = refused(&f, OUTSIDER, ops, "colors.unreadable", "");
        // the id the writer named, and nothing about the object
        assert_eq!(
            e["params"],
            json!({ "target": x, "hook": "colors:validate" })
        );
    }
}

/// The answer of the kernel counts as "cannot read" only when it is `object.not_found`: any other
/// error refuses the delete, whatever rights the writer holds.
#[test]
fn an_error_that_is_no_refusal_stops_a_delete() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let h = f.as_(OUTSIDER);
    let error = |id: &str| json!({ "error_id": id }).to_string();
    let answer = |e: &str| crate::validate::unseen(&h, &std1, error(e));
    assert_eq!(answer("object.not_found"), Ok(()));
    let down = error("store.unavailable");
    assert_eq!(answer("store.unavailable"), Err(down.clone()));
    assert_eq!(
        crate::validate::unseen(&h, &std1, "no JSON".into()),
        Err("no JSON".into())
    );
    // through the hook: the order fails and the scheme stays
    f.state
        .borrow_mut()
        .failures
        .insert(format!("get {std1}"), down);
    let delete = json!([{ "op": "delete", "id": std1 }]);
    refused(&f, GUARDIAN, delete, "store.unavailable", "");
}

/// `clone` takes a key again once its scheme is deleted, also a frozen one, which the hook lets go.
#[test]
fn clone_takes_the_key_of_a_deleted_scheme() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let clone = || {
        let h = f.as_(PERSON);
        let params = json!({ "source": std1, "title": "Ours", "key": "ours" });
        let out = h.end(crate::run(&h, "clone", &params.to_string()));
        let parse = |s: String| serde_json::from_str::<Value>(&s).expect("JSON");
        out.map(parse).map_err(parse)
    };
    let mut last = clone().unwrap()["id"].clone();
    assert_eq!(clone().unwrap_err()["error_id"], "integrity.not_unique");
    for frozen in [false, true] {
        let old = last.as_str().unwrap().to_string();
        f.state
            .borrow_mut()
            .store
            .objects
            .get_mut(&old)
            .unwrap()
            .frozen = frozen;
        order(&f, PERSON, json!([{ "op": "delete", "id": old }])).unwrap();
        let copy = clone().unwrap();
        assert_eq!(copy["key"], "ours");
        assert_ne!(copy["id"], last);
        last = copy["id"].clone();
    }
}

/// The fake keeps a logo of a frozen scheme as the kernel does: it goes only with the scheme. The
/// module has no part in this refusal.
#[test]
fn the_fake_keeps_a_logo_of_a_frozen_scheme() {
    let (f, a) = with_scheme();
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    let freeze = |on: bool| {
        let mut s = f.state.borrow_mut();
        s.store.objects.get_mut(&a).unwrap().frozen = on;
    };
    freeze(true);
    let delete = json!([{ "op": "delete", "id": logo }]);
    let e = order(&f, PERSON, delete.clone()).unwrap_err();
    assert_eq!(e["error_id"], "object.frozen");
    assert_eq!(e["params"]["id"], json!(a));
    freeze(false);
    order(&f, PERSON, delete).unwrap();
}

/// An object stored with both types: the kernel refuses to attach one it has; one taken off does
/// not come back.
#[test]
fn a_type_taken_off_a_stored_object_with_both_does_not_come_back() {
    let (f, a) = with_both_schemes();
    let e = order(&f, PERSON, json!([attach_signal(&a)])).unwrap_err();
    assert_eq!(e["error_id"], "type.already_attached");
    let ops = json!([detach(&a, SIGNAL), attach_signal(&a)]);
    refused(&f, PERSON, ops, "colors.kind_fixed", "type");
}

/// `colorScheme` needs a base scheme: an object stored with both types and named there keeps
/// `colors:BaseScheme` and can lose `colors:SignalScheme`. The hook does not refuse to delete it; the kernel does
/// while it is named.
#[test]
fn a_named_object_with_both_scheme_types_stays_a_base_scheme() {
    let (f, a) = with_both_schemes();
    let config = f.store().ids_of("colors:Config")[0].clone();
    let mut s = f.state.borrow_mut();
    let links = &mut s.store.objects.get_mut(&config).unwrap().links;
    links.insert(setup::LINK_COLOR_SCHEME.into(), vec![a.clone()]);
    drop(s);
    for who in [PERSON, GUARDIAN, CARRIER] {
        let ops = json!([detach(&a, BASE)]);
        let e = refused(&f, who, ops, "colors.kind_fixed", "colorScheme");
        assert_eq!(e["params"]["target"], json!(config));
    }
    order(&f, PERSON, json!([detach(&a, SIGNAL)])).unwrap();
    assert_eq!(f.store().objects[&a].types(), [BASE]);
    let delete = json!([{ "op": "delete", "id": a }]);
    let e = order(&f, PERSON, delete).unwrap_err();
    assert_eq!(e["error_id"], "object.referenced", "{e}");
}

/// A known limit: an object with a type of another kind can lose its scheme type and get the other
/// one afterwards. No configuration names it as `colorScheme` then.
#[test]
fn a_kind_can_change_over_a_state_without_a_scheme_type() {
    let (f, _, x) = with_both();
    let ops = json!([detach(&x, BASE), attach(&x, &signal("both", |_| {}))]);
    order(&f, PERSON, ops).unwrap();
    assert!(!f.store().objects[&x].is(BASE));
    assert!(f.store().objects[&x].is(SIGNAL));
}

/// Another module's settings type on an object (one an earlier kernel let through) takes nothing
/// from the checks of its scheme type.
#[test]
fn a_foreign_settings_type_does_not_stop_the_checks() {
    let (f, a) = with_scheme();
    let foreign = json!({ "op": "attach", "id": a, "type": OTHER_SETTINGS, "values": {} });
    let ops = json!([foreign, attach_signal(&a), detach(&a, BASE)]);
    refused(&f, GUARDIAN, ops, "colors.kind_fixed", "type");
    order(&f, GUARDIAN, json!([foreign])).unwrap();
    refused(
        &f,
        PERSON,
        json!([attach_signal(&a)]),
        "colors.kind_fixed",
        "type",
    );
    let bad = json!([{ "op": "update", "id": a, "types": { "colors:Scheme": { "title": "" } } }]);
    refused(&f, PERSON, bad.clone(), "colors.text_length", "title");
    order(&f, GUARDIAN, json!([detach(&a, OTHER_SETTINGS)])).unwrap();
    refused(&f, PERSON, bad, "colors.text_length", "title");
}

/// The hook before a delete runs for the scheme types: deleting the object and taking the scheme
/// type off are refused for a built-in mark, whatever else the object is.
#[test]
fn a_marked_scheme_that_is_a_logo_too_is_neither_deleted_nor_detached() {
    let (f, _, x) = with_both();
    let mark = |v: bool| {
        let mut s = f.state.borrow_mut();
        let o = s.store.objects.get_mut(&x).unwrap();
        o.attrs.insert("builtin".into(), json!(v));
    };
    mark(true);
    let delete = json!([{ "op": "delete", "id": x }]);
    let detach = |ty: &str| json!([{ "op": "detach", "id": x, "type": ty }]);
    refused(
        &f,
        PERSON,
        delete.clone(),
        "colors.builtin_readonly",
        "builtin",
    );
    let ops = detach("colors:BaseScheme");
    refused(&f, PERSON, ops, "colors.builtin_readonly", "builtin");
    mark(false);
    order(&f, PERSON, detach("colors:BaseScheme")).unwrap();
    order(&f, PERSON, delete).unwrap();
    assert!(logos(&f).is_empty());
}

/// Where the system account reads the logo side only, the writer's view shows the scheme side. The fake
/// host gives a part no room of its whole; the kernel does, and shows the system account both sides here.
#[test]
fn a_side_the_system_account_cannot_read_is_checked_in_the_writers_view() {
    let (f, a) = with_scheme();
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    let room = |r: &str| {
        let mut s = f.state.borrow_mut();
        s.store.objects.get_mut(&logo).unwrap().room = r.into();
    };
    room(ROOM_OTHER);
    let ops = json!([attach_forged(&logo)]);
    refused(&f, GUARDIAN, ops, "colors.builtin_readonly", "builtin");
    // before a delete as well
    let (ty, attrs) = setup::attributes(&base("both", |_| {}));
    let attach = json!([{ "op": "attach", "id": logo, "type": ty, "values": attrs }]);
    order(&f, GUARDIAN, attach).unwrap();
    {
        let mut s = f.state.borrow_mut();
        let o = s.store.objects.get_mut(&logo).unwrap();
        o.attrs.insert("builtin".into(), json!(true));
    }
    let delete = json!([{ "op": "delete", "id": logo }]);
    refused(&f, GUARDIAN, delete, "colors.builtin_readonly", "builtin");
}

#[test]
fn stored_values_in_the_forms_of_the_kernel_pass() {
    // whole numbers as text and fields the module does not read, as a view may carry them
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&base("ours", |_| {}));
    let length = attrs["length"].as_u64().unwrap();
    attrs["length"] = json!(length.to_string());
    attrs["format"] = json!("1");
    attrs["edition"] = json!(" 0");
    attrs["_extra"] = json!(true);
    let a = f.put_raw(&ty, ROOM_CUSTOM, attrs);
    let update =
        json!([{ "op": "update", "id": a, "types": { "colors:Scheme": { "title": "Ours" } } }]);
    order(&f, PERSON, update).unwrap();
}

#[test]
fn a_write_left_out_at_a_frozen_object_runs_no_hook() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    f.state.borrow_mut().lifecycle = true;
    f.state.borrow_mut().hook_calls.clear();
    let update =
        json!([{ "op": "update", "id": std1, "types": { "colors:Scheme": { "title": "X" } } }]);
    order(&f, CARRIER, update).unwrap();
    assert_eq!(hook_runs(&f), 0);
    assert_eq!(f.store().frozen_skipped, 1);
}

#[test]
fn setup_counts_only_editions_the_module_created() {
    // a frozen `standard-5` with builtin true that a guardian made and placed in colors-builtin
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
    attrs["key"] = json!("standard-5");
    attrs["edition"] = json!(5);
    let forged = f.put(&ty, ROOM_BUILTIN, attrs, true);
    f.state
        .borrow_mut()
        .store
        .objects
        .get_mut(&forged)
        .unwrap()
        .created_by = GUARDIAN.into();
    let view = f.view(&forged);
    assert!(
        setup::edition_in(&f, &view, ROOM_BUILTIN, None)
            .unwrap()
            .is_some()
    );
    assert!(
        setup::edition_in(&f, &view, ROOM_BUILTIN, Some(CARRIER))
            .unwrap()
            .is_none()
    );
    // the upgrade still finds its own editions and adds standard-2 after standard-1
    f.state.borrow_mut().lifecycle = true;
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.11.0", "to": "0.11.1" });
    let package = crate::with_second_standard(colors_logic::builtin());
    f.end(setup::setup(&f, &upgrade, &package)).unwrap();
    let first = id(&f, ROOM_BUILTIN, "standard-1");
    let second = id(&f, ROOM_BUILTIN, "standard-2");
    assert_eq!(
        f.store().objects[&second].links[LINK_SUPERSEDES],
        vec![first]
    );
}

#[test]
fn deleting_custom_schemes_passes() {
    let f = tenant();
    order(
        &f,
        PERSON,
        json!([create("a", &base("ours", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
    let a = id(&f, ROOM_CUSTOM, "ours");
    order(&f, PERSON, json!([{ "op": "delete", "id": a }])).unwrap();
    assert!(f.store().by_key(ROOM_CUSTOM, "ours").is_none());
    // the carrier may delete what carries builtin true (setup never does); the hook lets it
    let (ty, attrs) = setup::attributes(&colors_logic::builtin_family("office").unwrap());
    let stray = f.put(&ty, ROOM_CUSTOM, attrs, false);
    order(&f, CARRIER, json!([{ "op": "delete", "id": stray }])).unwrap();
    // created and deleted in one order: the commit run finds nothing and passes
    let ops =
        json!([create("b", &base("gone", |_| {}), ROOM_CUSTOM), { "op": "delete", "id": "b" }]);
    order(&f, PERSON, ops).unwrap();
}

#[test]
fn the_room_is_told_by_history_without_a_right_on_rooms() {
    let f = tenant();
    let b = base("mine-1", |b| {
        b.builtin = true;
        b.edition = 1;
        b.family = "mine".into();
    });
    f.state.borrow_mut().hook_calls.clear();
    order(&f, CARRIER, json!([create("a", &b, ROOM_BUILTIN)])).unwrap();
    let calls = f.state.borrow().hook_calls.clone();
    assert!(
        calls
            .iter()
            .any(|c| c.who == CARRIER && c.function == "may" && c.arg.ends_with(" history"))
    );
}

// the values

#[test]
fn the_values_are_checked_on_the_end_state() {
    let f = tenant();
    let cases: Vec<(Value, &str, &str)> = vec![
        (
            create_with("a", &base("ours", |_| {}), ROOM_CUSTOM, |a| {
                a["length"] = json!(7)
            }),
            "colors.length",
            "length",
        ),
        (
            create("a", &base("ours", |b| b.title = String::new()), ROOM_CUSTOM),
            "colors.text_length",
            "title",
        ),
        (
            create(
                "a",
                &base("ours", |b| {
                    b.key = "Ours".into();
                    b.family = "Ours".into();
                }),
                ROOM_CUSTOM,
            ),
            "colors.key",
            "key",
        ),
        (
            create(
                "a",
                &base("ours", |b| b.colors[0].dark_lock = true),
                ROOM_CUSTOM,
            ),
            "colors.lock",
            "colors[0]",
        ),
        (
            create(
                "a",
                &base("ours", |b| {
                    b.shade_rules.pop();
                }),
                ROOM_CUSTOM,
            ),
            "colors.rules",
            "shadeRules",
        ),
        (
            create(
                "a",
                &base("ours", |b| {
                    b.texts.pop();
                }),
                ROOM_CUSTOM,
            ),
            "colors.texts",
            "texts",
        ),
        // a required attribute missing: the kernel does not refuse it at create
        (
            create_with("a", &base("ours", |_| {}), ROOM_CUSTOM, |a| {
                a.as_object_mut().unwrap().remove("colors");
            }),
            "colors.definition",
            "colors",
        ),
        // a newer format of the data
        (
            create_with("a", &base("ours", |_| {}), ROOM_CUSTOM, |a| {
                a["format"] = json!(99)
            }),
            "colors.format",
            "format",
        ),
    ];
    for (op, error, field) in cases {
        refused(&f, PERSON, json!([op]), error, field);
    }
    // an update that breaks the values is refused and rolled back
    order(
        &f,
        PERSON,
        json!([create("a", &base("ours", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
    let a = id(&f, ROOM_CUSTOM, "ours");
    let update =
        json!([{ "op": "update", "id": a, "types": { "colors:BaseScheme": { "length": 9 } } }]);
    refused(&f, PERSON, update, "colors.length", "length");
}

#[test]
fn signal_schemes_with_a_duplicate_icon_or_fifteen_classes_are_refused() {
    let f = tenant();
    // two classes with one icon, and a class missing
    let twice = signal("alarm", |g| g.classes[1].icon = g.classes[0].icon.clone());
    let key = match &twice {
        Scheme::Signal(g) => g.classes[1].key.clone(),
        Scheme::Base(_) => unreachable!(),
    };
    refused(
        &f,
        PERSON,
        json!([create("a", &twice, ROOM_CUSTOM)]),
        "colors.signal_icon_duplicate",
        &format!("classes.{key}.icon"),
    );
    let fifteen = signal("alarm", |g| {
        g.classes.pop();
    });
    refused(
        &f,
        PERSON,
        json!([create("a", &fifteen, ROOM_CUSTOM)]),
        "colors.signal_classes",
        "classes",
    );
    order(
        &f,
        PERSON,
        json!([create("a", &signal("alarm", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
}

// logos

/// A tenant with a custom base scheme in `colors`; its id.
fn with_scheme() -> (Fake, String) {
    let f = tenant();
    order(
        &f,
        PERSON,
        json!([create("a", &base("ours", |_| {}), ROOM_CUSTOM)]),
    )
    .unwrap();
    let a = id(&f, ROOM_CUSTOM, "ours");
    f.state.borrow_mut().hook_calls.clear();
    (f, a)
}

/// The order that creates a logo of `scheme` with content.
fn logo_ops(scheme: &str, media_type: &str, bytes: &[u8]) -> Value {
    json!([
        { "op": "create", "ref": "logo", "room": ROOM_CUSTOM, "types": { "colors:Logo": {} } },
        { "op": "link", "reference": LINK_LOGO, "from": "logo", "to": scheme },
        { "op": "content", "id": "logo", "mediaType": media_type, "base64": base64_encode(bytes) },
    ])
}

fn png(size: usize) -> Vec<u8> {
    let mut out = PNG_SIGNATURE.to_vec();
    out.resize(size, 0);
    out
}

/// A clean SVG of about `size` bytes.
fn svg(size: usize) -> Vec<u8> {
    let open = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">"#;
    let rect = r##"<rect width="10" height="10" fill="#336"/>"##;
    let mut out = String::from(open);
    while out.len() + rect.len() + 6 < size {
        out.push_str(rect);
    }
    out.push_str("</svg>");
    out.into_bytes()
}

fn logos(f: &Fake) -> Vec<String> {
    f.store().ids_of("colors:Logo")
}

fn content_read(f: &Fake) -> bool {
    f.state
        .borrow()
        .hook_calls
        .iter()
        .any(|c| c.function == "content")
}

#[test]
fn logos_as_png_and_svg() {
    let k = 1024;
    // PNG of 100 KiB, clean SVG of 20 KiB
    for (media_type, bytes) in [("image/png", png(100 * k)), ("image/svg+xml", svg(20 * k))] {
        let (f, a) = with_scheme();
        order(&f, PERSON, logo_ops(&a, media_type, &bytes)).unwrap();
        assert_eq!(logos(&f).len(), 1);
        assert!(content_read(&f));
        let logo = &f.store().objects[&logos(&f)[0]];
        assert_eq!(logo.content.as_ref().unwrap().0, media_type);
    }
    // PNG and SVG of 300 KiB: refused before the bytes are read
    for (media_type, bytes) in [("image/png", png(300 * k)), ("image/svg+xml", svg(300 * k))] {
        let (f, a) = with_scheme();
        refused(
            &f,
            PERSON,
            logo_ops(&a, media_type, &bytes),
            "colors.logo_size",
            "",
        );
        assert!(!content_read(&f));
    }
}

#[test]
fn logos_with_unsafe_content_or_the_wrong_media_type_are_refused() {
    let (f, a) = with_scheme();
    let script = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    let onload = br#"<svg xmlns="http://www.w3.org/2000/svg" onload="x()"/>"#;
    let cases: Vec<(&str, Vec<u8>, &str, &str)> = vec![
        (
            "image/svg+xml",
            script.to_vec(),
            "colors.logo_svg",
            "element:script",
        ),
        (
            "image/svg+xml",
            onload.to_vec(),
            "colors.logo_svg",
            "attribute:onload",
        ),
        ("image/png", svg(1024), "colors.logo_type", ""),
        ("image/svg+xml", png(1024), "colors.logo_type", ""),
        ("image/gif", b"GIF89a".to_vec(), "colors.logo_type", ""),
        ("image/gif", vec![0; 300 * 1024], "colors.logo_type", ""),
    ];
    for (media_type, bytes, error, field) in cases {
        refused(&f, PERSON, logo_ops(&a, media_type, &bytes), error, field);
    }
    assert!(logos(&f).is_empty());
}

#[test]
fn the_media_type_arrives_as_the_kernel_stores_it() {
    // the kernel stores the media type in lower case and without parameters, so a parameter or
    // another spelling sent by a client never reaches the hook (nor a browser)
    for media_type in ["image/svg+xml; charset=utf-8", "Image/SVG+XML"] {
        let (f, a) = with_scheme();
        order(&f, PERSON, logo_ops(&a, media_type, &svg(2048))).unwrap();
        let logo = &f.store().objects[&logos(&f)[0]];
        assert_eq!(logo.content.as_ref().unwrap().0, "image/svg+xml");
    }
}

#[test]
fn a_second_logo_on_one_scheme_is_refused_by_the_kernel() {
    let (f, a) = with_scheme();
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let e = order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap_err();
    assert_eq!(e["error_id"], "integrity.violated");
    assert_eq!(logos(&f).len(), 1);
}

#[test]
fn new_content_of_a_logo_runs_the_hook_again() {
    let (f, a) = with_scheme();
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    // as `PUT …/content` does: only the content
    let content = |media_type: &str, bytes: &[u8]| {
        json!([{ "op": "content", "id": logo, "mediaType": media_type,
            "base64": base64_encode(bytes) }])
    };
    refused(
        &f,
        PERSON,
        content("image/svg+xml", onload_svg()),
        "colors.logo_svg",
        "attribute:onload",
    );
    order(&f, PERSON, content("image/svg+xml", &svg(512))).unwrap();
    assert_eq!(
        f.store().objects[&logo].content.as_ref().unwrap().0,
        "image/svg+xml"
    );
}

fn onload_svg() -> &'static [u8] {
    br#"<svg xmlns="http://www.w3.org/2000/svg" onload="x()"/>"#
}

#[test]
fn a_logo_without_content_passes_until_its_content_comes() {
    let (f, a) = with_scheme();
    let ops = json!([
        { "op": "create", "ref": "logo", "room": ROOM_CUSTOM, "types": { "colors:Logo": {} } },
        { "op": "link", "reference": LINK_LOGO, "from": "logo", "to": a },
    ]);
    order(&f, PERSON, ops).unwrap();
    assert_eq!(logos(&f).len(), 1);
    assert!(!content_read(&f));
    // a run that names content while none is to be seen cannot tell what was stored
    let logo = logos(&f)[0].clone();
    let params = json!({ "phase": "commit", "on": "create", "type": "colors:Logo", "id": logo,
        "triggers": [{ "on": "create" }, { "on": "content" }] });
    let e: Value = serde_json::from_str(
        &crate::run(&f.as_(PERSON), "validate", &params.to_string()).unwrap_err(),
    )
    .unwrap();
    assert_eq!(refusal(&e), ("colors.kernel_answer", ""));
    assert_eq!(e["params"]["function"], "get");
    assert_eq!(e["params"]["target"], json!(logo));
}

#[test]
fn a_later_logo_link_to_a_scheme_in_colors_builtin_is_refused() {
    let (f, a) = with_scheme();
    order(&f, GUARDIAN, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    let (ty, attrs) = setup::attributes(&base("spare", |_| {}));
    let spare = f.put(&ty, ROOM_BUILTIN, attrs, false);
    f.state.borrow_mut().hook_calls.clear();
    let link = json!([{ "op": "link", "reference": LINK_LOGO, "from": logo, "to": spare }]);
    let e = order(&f, GUARDIAN, link).unwrap_err();
    assert_eq!(refusal(&e), ("colors.builtin_readonly", "builtin"), "{e}");
    assert_eq!(hook_runs(&f), 1, "the logo's end only");
}

#[test]
fn a_view_without_a_creator_is_no_edition_of_the_module() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let mut view = f.view(&std1);
    assert!(
        setup::edition_in(&f, &view, ROOM_BUILTIN, Some(CARRIER))
            .unwrap()
            .is_some()
    );
    for creator in [Value::Null, json!("")] {
        view["created_by"] = creator;
        assert!(
            setup::edition_in(&f, &view, ROOM_BUILTIN, Some(CARRIER))
                .unwrap()
                .is_none()
        );
    }
    view.as_object_mut().unwrap().remove("created_by");
    assert!(
        setup::edition_in(&f, &view, ROOM_BUILTIN, Some(CARRIER))
            .unwrap()
            .is_none()
    );
}

/// A logo that names two schemes, the second in `colors-builtin`: every scheme it names is asked.
#[test]
fn a_logo_with_a_second_scheme_in_colors_builtin_is_refused() {
    let (f, a) = with_scheme();
    order(&f, GUARDIAN, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    let (ty, attrs) = setup::attributes(&base("spare", |_| {}));
    let spare = f.put(&ty, ROOM_BUILTIN, attrs, false);
    f.put_link(LINK_LOGO, &logo, &spare);
    let view: Value = serde_json::from_str(&crate::host::Host::get(&f, &logo).unwrap()).unwrap();
    assert_eq!(view["references"]["scheme"], json!([a, spare]));
    let content = json!([{ "op": "content", "id": logo, "mediaType": "image/png",
        "base64": base64_encode(&png(64)) }]);
    refused(&f, GUARDIAN, content, "colors.builtin_readonly", "builtin");
}

/// Sets who created an object.
fn created_by(f: &Fake, id: &str, who: &str) {
    let mut s = f.state.borrow_mut();
    s.store.objects.get_mut(id).unwrap().created_by = who.into();
}

/// The first activation finds the key of a scheme the configuration needs held by an object the
/// module did not create: no configuration without it, and nothing is written.
#[test]
fn a_fresh_tenant_with_a_held_key_is_refused_whole() {
    let f = Fake::tenant(CARRIER);
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("office").unwrap());
    attrs["builtin"] = json!(false);
    let foreign = f.put(&ty, ROOM_BUILTIN, attrs, false);
    created_by(&f, &foreign, GUARDIAN);
    let run = || f.end(setup::setup(&f, &activate(), colors_logic::builtin()));
    let e: Value = serde_json::from_str(&run().unwrap_err()).unwrap();
    assert_eq!(refusal(&e), ("colors.builtin_missing", "allowed"));
    assert_eq!(e["params"]["family"], "office");
    assert_eq!(f.store().objects.len(), 1, "nothing written");
    assert!(f.calls().iter().all(|c| c.function != "order"));
    // once it is out of the room, the next run completes
    let mut s = f.state.borrow_mut();
    s.store.objects.get_mut(&foreign).unwrap().room = ROOM_OTHER.into();
    drop(s);
    let out: Value = serde_json::from_str(&run().unwrap()).unwrap();
    assert_eq!(out["config"], true);
    assert_eq!(out["created"].as_array().unwrap().len(), 7);
}

/// An object the system account created that holds the key without `builtin`: the key is taken, but
/// the object is not foreign.
#[test]
fn a_key_held_by_an_object_of_the_module_is_skipped_only() {
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
    attrs["key"] = json!("standard-2");
    attrs["builtin"] = json!(false);
    f.put(&ty, ROOM_BUILTIN, attrs, false);
    let out = upgrade(&f);
    assert_eq!(out["created"], json!([]), "{out}");
    assert_eq!(
        out["skipped"],
        json!([{ "key": "standard-2", "reason": "key taken" }])
    );
    assert!(out.get("foreign").is_none(), "{out}");
}

/// The answer of `setup` on the upgrade to a package with a second edition of `standard`.
fn upgrade(f: &Fake) -> Value {
    f.state.borrow_mut().lifecycle = true;
    let params = json!({ "on": "upgrade", "module": "colors", "from": "0.11.0", "to": "0.11.1" });
    let package = crate::with_second_standard(colors_logic::builtin());
    serde_json::from_str(&f.end(setup::setup(f, &params, &package)).unwrap()).unwrap()
}

/// An object with `builtin: true` in `colors-builtin` that the module did not create is named under
/// `foreign` also when it holds no key `setup` needs; one in `colors` is not.
#[test]
fn setup_names_every_foreign_object_with_the_mark() {
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
    attrs["key"] = json!("standard-9");
    attrs["edition"] = json!(9);
    let foreign = f.put(&ty, ROOM_BUILTIN, attrs.clone(), false);
    let elsewhere = f.put(&ty, ROOM_CUSTOM, attrs, false);
    created_by(&f, &foreign, GUARDIAN);
    created_by(&f, &elsewhere, GUARDIAN);
    let out = upgrade(&f);
    assert_eq!(out["created"], json!(["standard-2"]), "{out}");
    assert_eq!(out["skipped"], json!([]));
    assert_eq!(out["unfrozen"], json!([]));
    assert_eq!(
        out["foreign"],
        json!([{ "key": "standard-9", "id": foreign, "reason": "not created by the module" }])
    );
}

/// The way out the operator documentation names for a foreign object: in `colors-builtin` nobody
/// else changes or deletes it; moved out, one update takes the marks off, then it can go.
#[test]
fn a_foreign_object_moved_out_can_be_unmarked_and_deleted() {
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
    attrs["key"] = json!("standard-9");
    attrs["edition"] = json!(9);
    let x = f.put(&ty, ROOM_BUILTIN, attrs, false);
    created_by(&f, &x, GUARDIAN);
    let unmark = json!([{ "op": "update", "id": x, "types": { "colors:Scheme":
        { "builtin": false, "edition": 0, "family": "standard-9" } } }]);
    let delete = json!([{ "op": "delete", "id": x }]);
    for ops in [&unmark, &delete] {
        refused(
            &f,
            GUARDIAN,
            ops.clone(),
            "colors.builtin_readonly",
            "builtin",
        );
    }
    let mut s = f.state.borrow_mut();
    s.store.objects.get_mut(&x).unwrap().room = ROOM_CUSTOM.into();
    drop(s);
    // the mark still protects it
    refused(
        &f,
        GUARDIAN,
        delete.clone(),
        "colors.builtin_readonly",
        "builtin",
    );
    order(&f, GUARDIAN, unmark).unwrap();
    order(&f, GUARDIAN, delete).unwrap();
}

/// An object the module did not create holds the key of the next edition in `colors-builtin`
/// (moved there, or made before the hook): `setup` does not create over it, the family keeps
/// its newest edition, and the answer names the object under `foreign`.
#[test]
fn setup_leaves_a_key_held_by_a_foreign_object() {
    for (builtin, frozen) in [(true, true), (true, false), (false, false)] {
        let f = tenant();
        let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
        attrs["key"] = json!("standard-2");
        attrs["edition"] = json!(2);
        attrs["builtin"] = json!(builtin);
        let foreign = f.put(&ty, ROOM_BUILTIN, attrs, frozen);
        f.state
            .borrow_mut()
            .store
            .objects
            .get_mut(&foreign)
            .unwrap()
            .created_by = GUARDIAN.into();
        let before = f.store().objects.len();
        f.state.borrow_mut().lifecycle = true;
        let upgrade =
            json!({ "on": "upgrade", "module": "colors", "from": "0.11.0", "to": "0.11.1" });
        let package = crate::with_second_standard(colors_logic::builtin());
        let out: Value =
            serde_json::from_str(&f.end(setup::setup(&f, &upgrade, &package)).unwrap()).unwrap();
        assert_eq!(out["created"], json!([]), "{out}");
        assert_eq!(
            out["skipped"],
            json!([{ "key": "standard-2", "reason": "key taken" }])
        );
        assert_eq!(
            out["foreign"],
            json!([{ "key": "standard-2", "id": foreign, "reason": "not created by the module" }])
        );
        assert_eq!(f.store().objects.len(), before, "nothing created");
        // standard-1 stays the newest edition: nothing supersedes it
        let std1 = id(&f, ROOM_BUILTIN, "standard-1");
        assert!(f.store().objects.values().all(|o| {
            o.links
                .get(LINK_SUPERSEDES)
                .is_none_or(|t| !t.contains(&std1))
        }));
    }
}

#[test]
fn a_logo_of_256_kib_passes_and_one_byte_more_does_not() {
    let (f, a) = with_scheme();
    order(&f, PERSON, logo_ops(&a, "image/png", &png(256 * 1024))).unwrap();
    let (f, a) = with_scheme();
    refused(
        &f,
        PERSON,
        logo_ops(&a, "image/png", &png(256 * 1024 + 1)),
        "colors.logo_size",
        "",
    );
    assert!(!content_read(&f));
}

#[test]
fn unreadable_content_passes_a_png_by_its_media_type_and_refuses_an_svg() {
    // `content(id)` fails for the writer and for the carrier
    let (f, a) = with_scheme();
    let fail = json!({ "error_id": "content.none", "status": 404 }).to_string();
    f.state.borrow_mut().failures.insert("content".into(), fail);
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let calls = f.state.borrow().hook_calls.clone();
    let reads: Vec<&str> = calls
        .iter()
        .filter(|c| c.function == "content")
        .map(|c| c.who.as_str())
        .collect();
    assert_eq!(reads, [CARRIER, PERSON]);

    let (f, a) = with_scheme();
    let fail = json!({ "error_id": "content.none", "status": 404 }).to_string();
    f.state.borrow_mut().failures.insert("content".into(), fail);
    refused(
        &f,
        PERSON,
        logo_ops(&a, "image/svg+xml", &svg(512)),
        "colors.logo_svg",
        "syntax",
    );
}

#[test]
fn a_person_without_write_on_the_scheme_adds_no_logo() {
    let (f, a) = with_scheme();
    // the logo is created in a room the profiles of the module do not read
    let e = order(&f, READER, logo_ops(&a, "image/png", &png(64))).unwrap_err();
    assert_eq!(e["error_id"], "room.unknown");
    // nor to a built-in scheme, which a designer may not write
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let e = order(&f, PERSON, logo_ops(&std1, "image/png", &png(64))).unwrap_err();
    assert_eq!(e["error_id"], "rights.denied");
}

#[test]
fn base64_of_the_fake_round_trips() {
    for n in 0..9 {
        let bytes: Vec<u8> = (0..n).map(|i| (i * 37 + 5) as u8).collect();
        let text = base64_encode(&bytes);
        assert_eq!(text.len() % 4, 0);
        assert_eq!(crate::fake::base64_decode(&text).unwrap(), bytes);
    }
    assert_eq!(base64_encode(b"Man"), "TWFu");
    assert_eq!(base64_encode(b"Ma"), "TWE=");
    assert!(crate::fake::base64_decode("TW=u").is_none());
}
