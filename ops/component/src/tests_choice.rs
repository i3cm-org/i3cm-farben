//! The hook `checkChoice` against the fake host, which runs the hooks of the manifest as the kernel
//! does: every event it is bound to, the kinds of the schemes the configuration names on the end
//! state, targets nobody of the module can read, configurations of other modules, and who reads.

use serde_json::{Value, json};

use crate::fake::{
    ADMIN, CARRIER, Fake, GUARDIAN, HookEntry, MODULE_CONFIG, OTHER_CONFIG, PERSON, READER,
    ROOM_BUILTIN, ROOM_CUSTOM, ROOM_OTHER, Right, link_id, manifest_hooks, personal_room,
    profile_rights,
};
use crate::host::Host;
use crate::setup::{self, LINK_ALLOWED, LINK_COLOR_SCHEME, LINK_CONTRAST, LINK_SIGNAL};

/// A tenant after `setup`; orders are no longer lifecycle orders.
fn tenant() -> Fake {
    let f = Fake::tenant(CARRIER);
    let activate = json!({ "on": "activate", "module": "colors", "version": crate::VERSION });
    f.end(setup::setup(&f, &activate, colors_logic::builtin()))
        .unwrap();
    f.state.borrow_mut().lifecycle = false;
    quiet(&f);
    f
}

fn quiet(f: &Fake) {
    let mut s = f.state.borrow_mut();
    s.calls.clear();
    s.hook_calls.clear();
}

/// One order of `who` with `ops`, ended as the kernel ends it.
fn order(f: &Fake, who: &str, ops: Value) -> Result<Value, Value> {
    let h = f.as_(who);
    let parse = |s: String| serde_json::from_str::<Value>(&s).expect("JSON");
    h.end(h.order(&ops.to_string())).map(parse).map_err(parse)
}

#[track_caller]
fn passes(f: &Fake, who: &str, ops: Value) {
    if let Err(e) = order(f, who, ops) {
        panic!("refused: {e}");
    }
}

/// The order is refused by the hook with `colors.config_scheme`, naming `field` and `target`.
#[track_caller]
fn refused(f: &Fake, who: &str, ops: Value, field: &str, target: Option<&str>) {
    let e = order(f, who, ops).expect_err("refused");
    assert_eq!(e["error_id"], "colors.config_scheme", "{e}");
    assert_eq!(e["status"], 422);
    assert_eq!(e["params"]["hook"], "colors:checkChoice");
    assert_eq!(e["params"]["field"], field, "{e}");
    assert_eq!(e["params"]["target"].as_str(), target, "{e}");
    assert!(e["hint"].as_str().is_some_and(|h| !h.is_empty()));
}

fn builtin(f: &Fake, key: &str) -> String {
    f.store().by_key(ROOM_BUILTIN, key).expect(key)
}

fn config(f: &Fake) -> String {
    f.store().ids_of("colors:Config")[0].clone()
}

/// A custom copy of the built-in `family` in `room`.
fn copy(f: &Fake, family: &str, key: &str, room: &str) -> String {
    let source = colors_logic::builtin_family(family).expect(family);
    let copy = colors_logic::rules::clone_scheme(&source, "x", key, Some(key), &[]).unwrap();
    let (ty, attrs) = setup::attributes(&copy);
    f.put(&ty, room, attrs, false)
}

fn link(reference: &str, from: &str, to: &str) -> Value {
    json!({ "op": "link", "reference": reference, "from": from, "to": to })
}

fn unlink(id: &str, end: &str, target: &str) -> Value {
    json!({ "op": "unlink", "id": id, "end": end, "target": target })
}

/// The runs of the hook, by the number of `impersonate` calls (one per run).
fn hook_runs(f: &Fake) -> usize {
    let s = f.state.borrow();
    let made = s.hook_calls.iter();
    made.filter(|c| c.function == "impersonate").count()
}

// the manifest

#[test]
fn the_manifest_declares_the_hooks_of_check_choice() {
    let h = |ty: &str, on: &str, end: Option<&str>| HookEntry {
        ty: ty.into(),
        on: on.into(),
        phase: "commit".into(),
        op: "checkChoice".into(),
        end: end.map(str::to_string),
    };
    let hooks: Vec<HookEntry> = manifest_hooks()
        .into_iter()
        .filter(|h| h.op == "checkChoice")
        .collect();
    assert_eq!(
        hooks,
        [
            h("colors:Config", "create", None),
            h("colors:Config", "link", Some("allowed")),
            h("colors:Config", "unlink", Some("allowed")),
            h("colors:Config", "link", Some("signal")),
            h("colors:Config", "unlink", Some("signal")),
            h("colors:Config", "link", Some("contrastScheme")),
            h("colors:Config", "unlink", Some("contrastScheme")),
            h(MODULE_CONFIG, "link", Some("colorScheme")),
            h(MODULE_CONFIG, "unlink", Some("colorScheme")),
        ]
    );
    let manifest = include_str!("../../../i3cm/module.ts");
    assert!(
        manifest.contains(r#"{ name: "checkChoice", hookOnly: true, impersonates: ["system"] }"#)
    );
}

/// The system account reads the part `base:ModuleConfig` below the root, and nothing else there; no
/// profile for persons reaches the root.
#[test]
fn only_the_system_account_reads_at_the_root_and_only_configurations() {
    let at_root = |profile: &str| {
        let mut rights = profile_rights(profile);
        rights.retain(|r| r.room == "root");
        rights
    };
    let keeper = at_root("colors:keeper");
    assert_eq!(keeper.len(), 1);
    assert_eq!(keeper[0].arts, ["read"]);
    assert_eq!(keeper[0].types, [MODULE_CONFIG]);
    for p in ["colors:reader", "colors:designer", "colors:admin"] {
        assert!(at_root(p).is_empty(), "{p}");
    }
}

#[test]
fn parameters_of_another_hook_are_refused() {
    let f = tenant();
    for (params, field) in [
        (
            json!({ "phase": "commit", "on": "link", "type": "colors:Settings", "id": "x" }),
            "type",
        ),
        (
            json!({ "phase": "before", "on": "create", "type": "colors:Config", "id": "x" }),
            "phase",
        ),
        (
            json!({ "phase": "commit", "on": "create", "type": "colors:Config" }),
            "id",
        ),
    ] {
        let e = crate::run(&f, "checkChoice", &params.to_string()).unwrap_err();
        let e: Value = serde_json::from_str(&e).unwrap();
        assert_eq!(e["error_id"], "colors.params");
        assert_eq!(e["params"]["field"], field);
    }
}

// the module's own configuration

/// `create`: the end state of the order counts, with all its links.
#[test]
fn a_created_configuration_names_a_default_and_a_signal_scheme() {
    let f = tenant();
    let old = config(&f);
    f.state.borrow_mut().store.objects.remove(&old);
    let std1 = builtin(&f, "standard-1");
    let sig = builtin(&f, "signal-standard-2");
    let create = json!({
        "op": "create", "ref": "c", "room": ROOM_CUSTOM, "types": { "colors:Config": {} }
    });
    let default = link(LINK_COLOR_SCHEME, "c", &std1);
    let signal = link(LINK_SIGNAL, "c", &sig);
    refused(&f, GUARDIAN, json!([create]), "colorScheme", None);
    refused(&f, GUARDIAN, json!([create, signal]), "colorScheme", None);
    refused(&f, GUARDIAN, json!([create, default]), "signal", None);
    let wrong = link(LINK_COLOR_SCHEME, "c", &sig);
    refused(
        &f,
        GUARDIAN,
        json!([create, wrong, signal]),
        "colorScheme",
        Some(&sig),
    );
    quiet(&f);
    // no alternatives and no contrast scheme: both may be missing
    passes(&f, GUARDIAN, json!([create, default, signal]));
    assert_eq!(hook_runs(&f), 1, "one run for three events");
}

/// `link` and `unlink` at `colorScheme`: the hook on the kernel's type, on this configuration.
#[test]
fn the_default_is_a_base_scheme_and_never_empty() {
    let f = tenant();
    let c = config(&f);
    let std1 = builtin(&f, "standard-1");
    let sig = builtin(&f, "signal-standard-2");
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    let off = unlink(&c, "colorScheme", &std1);
    refused(&f, ADMIN, json!([off]), "colorScheme", None);
    let to = |t: &str| link(LINK_COLOR_SCHEME, &c, t);
    refused(&f, ADMIN, json!([off, to(&sig)]), "colorScheme", Some(&sig));
    // the configuration itself is no scheme
    refused(&f, ADMIN, json!([off, to(&c)]), "colorScheme", Some(&c));
    // a base scheme outside the module's rooms, which the system account cannot read
    let far = copy(&f, "vivid", "far", ROOM_OTHER);
    refused(
        &f,
        GUARDIAN,
        json!([off, to(&far)]),
        "colorScheme",
        Some(&far),
    );
    // a new default, in either order of the two operations
    passes(&f, ADMIN, json!([off, to(&own)]));
    passes(
        &f,
        ADMIN,
        json!([to(&std1), unlink(&c, "colorScheme", &own)]),
    );
    // linked and unlinked again: the end state counts
    passes(
        &f,
        ADMIN,
        json!([off, to(&sig), unlink(&c, "colorScheme", &sig), to(&own)]),
    );
    assert_eq!(f.store().objects[&c].links[LINK_COLOR_SCHEME], [own]);
}

/// `link` and `unlink` at `signal`: the hook answers before the kernel's check of the required
/// reference.
#[test]
fn the_signal_scheme_is_never_empty() {
    let f = tenant();
    let c = config(&f);
    let sig = builtin(&f, "signal-standard-2");
    let off = unlink(&c, "signal", &sig);
    refused(&f, ADMIN, json!([off]), "signal", None);
    let own = copy(&f, "signal-standard", "own", ROOM_CUSTOM);
    passes(&f, ADMIN, json!([off, link(LINK_SIGNAL, &c, &own)]));
    let far = copy(&f, "signal-standard", "far", ROOM_OTHER);
    let ops = json!([unlink(&c, "signal", &own), link(LINK_SIGNAL, &c, &far)]);
    refused(&f, GUARDIAN, ops, "signal", Some(&far));
}

/// `link` and `unlink` at `allowed` and `contrastScheme`: both may be empty.
#[test]
fn alternatives_and_contrast_scheme_come_and_go() {
    let f = tenant();
    let c = config(&f);
    let (office, contrast) = (builtin(&f, "office-1"), builtin(&f, "contrast-1"));
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    for ops in [
        json!([unlink(&c, "allowed", &office)]),
        json!([unlink(&c, "allowed", &contrast)]),
        json!([unlink(&c, "contrastScheme", &contrast)]),
        json!([link(LINK_ALLOWED, &c, &own)]),
        json!([link(LINK_CONTRAST, &c, &own)]),
    ] {
        quiet(&f);
        passes(&f, ADMIN, ops);
        assert_eq!(hook_runs(&f), 1);
    }
    let far = copy(&f, "vivid", "far", ROOM_OTHER);
    let ops = json!([link(LINK_ALLOWED, &c, &far)]);
    refused(&f, GUARDIAN, ops, "allowed[1]", Some(&far));
    let ops = json!([
        unlink(&c, "contrastScheme", &own),
        link(LINK_CONTRAST, &c, &far)
    ]);
    refused(&f, GUARDIAN, ops, "contrastScheme", Some(&far));
    // the kernel itself refuses a scheme of the wrong kind at a typed end
    let sig = builtin(&f, "signal-standard-2");
    let e = order(&f, ADMIN, json!([link(LINK_ALLOWED, &c, &sig)])).unwrap_err();
    assert_eq!(e["error_id"], "reference.wrong_type");
}

/// Every reference is checked on the end state, whichever event ran the hook: a reference of the
/// wrong kind that is stored already stops the next change of the configuration.
#[test]
fn each_reference_of_the_wrong_kind_is_named() {
    for (reference, kind, field) in [
        (LINK_COLOR_SCHEME, "signal-standard", "colorScheme"),
        (LINK_ALLOWED, "signal-standard", "allowed[0]"),
        (LINK_SIGNAL, "vivid", "signal"),
        (LINK_CONTRAST, "signal-standard", "contrastScheme"),
    ] {
        let f = tenant();
        let c = config(&f);
        let wrong = copy(&f, kind, "wrong", ROOM_CUSTOM);
        f.state
            .borrow_mut()
            .store
            .objects
            .get_mut(&c)
            .unwrap()
            .links
            .insert(reference.into(), vec![wrong.clone()]);
        let own = copy(&f, "duet", "own", ROOM_CUSTOM);
        let ops = json!([link(LINK_ALLOWED, &c, &own)]);
        refused(&f, ADMIN, ops, field, Some(&wrong));
    }
}

/// More alternatives than a view names (603): all of them are checked, with a few host calls.
#[test]
fn a_long_list_of_alternatives_is_checked_to_its_end() {
    let f = tenant();
    let c = config(&f);
    for i in 0..600 {
        let x = copy(&f, "vivid", &format!("own-{i}"), ROOM_CUSTOM);
        f.put_link(LINK_ALLOWED, &c, &x);
    }
    let last = copy(&f, "vivid", "last", ROOM_CUSTOM);
    quiet(&f);
    passes(&f, ADMIN, json!([link(LINK_ALLOWED, &c, &last)]));
    let calls = f.state.borrow().hook_calls.clone();
    let of = |function: &str| calls.iter().filter(|x| x.function == function).count();
    assert_eq!((of("ends"), of("query"), of("get")), (3, 3, 1));
    assert_eq!(calls.len(), 8, "{:?}", calls.len());
    let wrong = copy(&f, "signal-standard", "wrong", ROOM_CUSTOM);
    f.put_link(LINK_ALLOWED, &c, &wrong);
    let contrast = builtin(&f, "contrast-1");
    let ops = json!([unlink(&c, "contrastScheme", &contrast)]);
    refused(&f, ADMIN, ops, "allowed[603]", Some(&wrong));
}

/// A default that ended (its scheme deleted) has to be chosen again with the next change.
#[test]
fn an_ended_default_is_asked_for_with_the_next_change() {
    let f = tenant();
    let c = config(&f);
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    let std1 = builtin(&f, "standard-1");
    let ops = json!([
        unlink(&c, "colorScheme", &std1),
        link(LINK_COLOR_SCHEME, &c, &own)
    ]);
    passes(&f, ADMIN, ops);
    passes(&f, PERSON, json!([{ "op": "delete", "id": own }]));
    let contrast = builtin(&f, "contrast-1");
    let off = unlink(&c, "contrastScheme", &contrast);
    refused(&f, ADMIN, json!([off]), "colorScheme", None);
    passes(&f, ADMIN, json!([off, link(LINK_COLOR_SCHEME, &c, &std1)]));
}

#[test]
fn a_configuration_deleted_in_the_same_order_passes() {
    let f = tenant();
    let c = config(&f);
    let std1 = builtin(&f, "standard-1");
    let ops = json!([unlink(&c, "colorScheme", &std1), { "op": "delete", "id": c }]);
    passes(&f, GUARDIAN, ops);
    // the kernel keeps its place taken: no new one, whatever it names
    let sig = builtin(&f, "signal-standard-2");
    let ops = json!([
        { "op": "create", "ref": "c", "room": ROOM_CUSTOM, "types": { "colors:Config": {} } },
        link(LINK_COLOR_SCHEME, "c", &std1),
        link(LINK_SIGNAL, "c", &sig),
    ]);
    let e = order(&f, GUARDIAN, ops).unwrap_err();
    assert_eq!(e["error_id"], "config.exists");
}

/// `colors:Config` attached to an object that has another type already: an event `create` of that
/// type alone, checked like a new configuration.
#[test]
fn an_attached_configuration_is_checked_as_a_new_one() {
    let f = tenant();
    let old = config(&f);
    f.state.borrow_mut().store.objects.remove(&old);
    let other = f.put(OTHER_CONFIG, ROOM_OTHER, json!({}), false);
    let std1 = builtin(&f, "standard-1");
    let sig = builtin(&f, "signal-standard-2");
    let attach = json!({ "op": "attach", "id": other, "type": "colors:Config", "values": {} });
    refused(&f, GUARDIAN, json!([attach]), "colorScheme", None);
    let default = link(LINK_COLOR_SCHEME, &other, &std1);
    refused(&f, GUARDIAN, json!([attach, default]), "signal", None);
    let ops = json!([attach, default, link(LINK_SIGNAL, &other, &sig)]);
    quiet(&f);
    passes(&f, GUARDIAN, ops);
    assert_eq!(hook_runs(&f), 1);
    // now it is the module's own: its default can no longer be empty
    let off = unlink(&other, "colorScheme", &std1);
    refused(&f, GUARDIAN, json!([off]), "colorScheme", None);
}

/// `unlink` by the id of the link runs the hook like `unlink` by the end.
#[test]
fn a_link_ended_by_its_id_is_checked() {
    let f = tenant();
    let c = config(&f);
    let by_id = |reference: &str, to: &str| json!({ "op": "unlink", "reference": reference, "id": link_id(&c, to) });
    let std1 = builtin(&f, "standard-1");
    let sig = builtin(&f, "signal-standard-2");
    let office = builtin(&f, "office-1");
    let off = by_id(LINK_COLOR_SCHEME, &std1);
    refused(&f, ADMIN, json!([off]), "colorScheme", None);
    refused(&f, ADMIN, json!([by_id(LINK_SIGNAL, &sig)]), "signal", None);
    let new = link(LINK_COLOR_SCHEME, &c, &office);
    passes(&f, ADMIN, json!([off, new, by_id(LINK_ALLOWED, &office)]));
    assert_eq!(f.store().objects[&c].links[LINK_COLOR_SCHEME], [office]);
}

/// A known gap: a base scheme that becomes a signal scheme (one type attached, the other detached)
/// stays the default. The kernel checks the typed references only, and no event reaches the
/// configuration. The default then counts as none, and the next change asks for a new one.
#[test]
fn a_default_that_loses_its_type_is_not_noticed_before_the_next_change() {
    let f = tenant();
    let c = config(&f);
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    let std1 = builtin(&f, "standard-1");
    let ops = json!([
        unlink(&c, "colorScheme", &std1),
        link(LINK_COLOR_SCHEME, &c, &own),
        link(LINK_ALLOWED, &c, &own)
    ]);
    passes(&f, ADMIN, ops);
    let signal = copy(&f, "signal-standard", "signal", ROOM_CUSTOM);
    let mut values = f.store().objects[&signal].attrs.clone();
    for shared in crate::fake::SCHEME_ATTRIBUTES {
        values.remove(shared);
    }
    let turn = json!([
        { "op": "attach", "id": own, "type": "colors:SignalScheme", "values": values },
        { "op": "detach", "id": own, "type": "colors:BaseScheme" },
    ]);
    // while a typed reference names it, the kernel refuses
    let e = order(&f, PERSON, turn.clone()).unwrap_err();
    assert_eq!(e["error_id"], "integrity.violated");
    assert_eq!(e["params"]["reason"], "reference.type_lost");
    passes(&f, ADMIN, json!([unlink(&c, "allowed", &own)]));
    quiet(&f);
    passes(&f, PERSON, turn);
    let calls = f.state.borrow().hook_calls.clone();
    assert!(
        !calls.iter().any(|x| x.arg == c),
        "no run on the configuration"
    );
    assert_eq!(
        f.store().objects[&c].links[LINK_COLOR_SCHEME],
        [own.as_str()]
    );
    let out = crate::run(&f.as_(READER), "resolve", "{}").unwrap();
    let out: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["base"]["id"], json!(std1));
    let contrast = builtin(&f, "contrast-1");
    let ops = json!([unlink(&c, "contrastScheme", &contrast)]);
    refused(&f, ADMIN, ops, "colorScheme", Some(&own));
}

/// A configuration the system account cannot read at all (a park room; here a room outside the
/// tree) is read with the writer's access, and its schemes still as the system account.
#[test]
fn a_configuration_the_system_account_cannot_read_is_read_as_the_writer() {
    let f = tenant();
    let room = personal_room(READER);
    let other = f.put(OTHER_CONFIG, &room, json!({}), false);
    f.state.borrow_mut().extra_rights = vec![(
        ADMIN.into(),
        Right::new(&["read", "write"], &[MODULE_CONFIG, OTHER_CONFIG], &room),
    )];
    assert!(f.as_(CARRIER).get(&other).is_err());
    let sig = builtin(&f, "signal-standard-2");
    let ops = json!([link(LINK_COLOR_SCHEME, &other, &sig)]);
    refused(&f, ADMIN, ops, "colorScheme", Some(&sig));
    let office = builtin(&f, "office-1");
    passes(&f, ADMIN, json!([link(LINK_COLOR_SCHEME, &other, &office)]));
}

/// The module's configuration in a room where the system account reads only the kernel's part: its
/// view still names the type and the references, and the whole of it is checked.
#[test]
fn a_configuration_in_another_room_is_checked_as_the_modules_own() {
    let f = tenant();
    let c = config(&f);
    f.state.borrow_mut().store.objects.get_mut(&c).unwrap().room = ROOM_OTHER.into();
    let std1 = builtin(&f, "standard-1");
    let off = unlink(&c, "colorScheme", &std1);
    refused(&f, GUARDIAN, json!([off]), "colorScheme", None);
}

/// The hook reads as the system account and writes nothing; the right to change the configuration
/// stays the kernel's.
#[test]
fn the_hook_reads_as_the_system_account() {
    let f = tenant();
    let c = config(&f);
    let off = unlink(&c, "allowed", &builtin(&f, "office-1"));
    for who in [READER, PERSON] {
        let e = order(&f, who, json!([off])).unwrap_err();
        assert_eq!(e["error_id"], "rights.denied");
    }
    quiet(&f);
    passes(&f, ADMIN, json!([off]));
    let calls = f.state.borrow().hook_calls.clone();
    let made: Vec<(&str, &str)> = calls.iter().map(|c| (c.who.as_str(), c.function)).collect();
    assert_eq!(
        made,
        [
            (ADMIN, "impersonate"),
            (CARRIER, "get"),
            (CARRIER, "query"),
            (CARRIER, "query"),
        ]
    );
}

// configurations of other modules

/// `colorScheme` of another module's configuration: empty or a base scheme, in any room of the tenant.
#[test]
fn the_color_scheme_of_another_module_is_a_base_scheme() {
    let f = tenant();
    let other = f.put(OTHER_CONFIG, ROOM_OTHER, json!({}), false);
    // the system account reads the kernel's part of it, and no other object there
    let view: Value = serde_json::from_str(&f.as_(CARRIER).get(&other).unwrap()).unwrap();
    assert_eq!(
        view["types"],
        json!([{ "type": OTHER_CONFIG, "implied": false }])
    );
    assert_eq!(
        view["parts"],
        json!([{ "type": MODULE_CONFIG, "attributes": {} }])
    );
    let to = |t: &str| link(LINK_COLOR_SCHEME, &other, t);
    let sig = builtin(&f, "signal-standard-2");
    refused(&f, GUARDIAN, json!([to(&sig)]), "colorScheme", Some(&sig));
    let far = copy(&f, "vivid", "far", ROOM_OTHER);
    refused(&f, GUARDIAN, json!([to(&far)]), "colorScheme", Some(&far));
    refused(
        &f,
        GUARDIAN,
        json!([to(&other)]),
        "colorScheme",
        Some(&other),
    );
    let office = builtin(&f, "office-1");
    quiet(&f);
    passes(&f, GUARDIAN, json!([to(&office)]));
    let calls = f.state.borrow().hook_calls.clone();
    let made: Vec<&str> = calls.iter().map(|c| c.function).collect();
    assert_eq!(made, ["impersonate", "get", "get"]);
    // the choice of the tenant is not touched by it
    let out = crate::run(&f.as_(READER), "resolve", "{}").unwrap();
    let out: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["base"]["id"], json!(builtin(&f, "standard-1")));
    // linked in one order, the wrong one taken off again; then empty
    passes(
        &f,
        GUARDIAN,
        json!([
            unlink(&other, "colorScheme", &office),
            to(&sig),
            unlink(&other, "colorScheme", &sig),
        ]),
    );
    // and one linked before another was taken off is still seen
    passes(&f, GUARDIAN, json!([to(&office)]));
    let ops = json!([to(&far), unlink(&other, "colorScheme", &office)]);
    refused(&f, GUARDIAN, ops, "colorScheme", Some(&far));
}

// persons

/// The settings of a person run no hook of the module: a scheme that is not allowed can be stored,
/// and `resolve` does not apply it.
#[test]
fn the_settings_of_a_person_are_not_checked() {
    assert!(manifest_hooks().iter().all(|h| h.ty != "colors:Settings"));
    let f = tenant();
    let s = f.put("colors:Settings", &personal_room(READER), json!({}), false);
    let duet = builtin(&f, "duet-1");
    passes(
        &f,
        READER,
        json!([link("colors:Settings.scheme", &s, &duet)]),
    );
    let out = crate::run(&f.as_(READER), "resolve", "{}").unwrap();
    let out: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["base"]["id"], json!(builtin(&f, "standard-1")));
}
