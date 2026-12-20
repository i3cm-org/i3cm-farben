//! The hook `validate` against the fake host, which runs the hooks of the manifest as the kernel
//! does: who writes (the module's system account or another), the marks of a built-in scheme by
//! room, the value checks on the end state, deleting built-in schemes, logos as PNG and SVG, and
//! `setup` through the hook.

use colors_logic::rules::PNG_SIGNATURE;
use colors_logic::{BaseScheme, Scheme, SignalScheme};
use serde_json::{Value, json};

use crate::fake::{
    CARRIER, Fake, GUARDIAN, HookEntry, PERSON, READER, ROOM_BUILTIN, ROOM_CUSTOM, ROOM_OTHER,
    base64_encode, manifest_hooks,
};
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
    assert_eq!(
        manifest_hooks(),
        [
            h("colors:Scheme", "create", "commit", None),
            h("colors:Scheme", "update", "commit", None),
            h("colors:Scheme", "link", "commit", Some("supersedes")),
            h("colors:Scheme", "delete", "before", None),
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
    // one run per created scheme, in the identity of the lifecycle order, which is the carrier
    assert_eq!(hook_runs(&f), 7);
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
    refused(&f, GUARDIAN, delete, "colors.builtin_readonly", "builtin");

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
    // as after [update, detach] of a scheme type in one order: the end state carries no scheme
    // type; the fake has no detach, so the hook is called on a logo with the scheme hook's type
    let (f, a) = with_scheme();
    order(&f, PERSON, logo_ops(&a, "image/png", &png(64))).unwrap();
    let logo = logos(&f)[0].clone();
    let params = json!({ "phase": "commit", "on": "update", "type": "colors:Scheme", "id": logo });
    let h = f.as_(PERSON);
    assert_eq!(
        crate::run(&h, "validate", &params.to_string()).unwrap(),
        "{}"
    );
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
    let e = order(&f, READER, logo_ops(&a, "image/png", &png(64))).unwrap_err();
    assert_eq!(e["error_id"], "rights.denied");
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
