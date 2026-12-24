//! The rule about `colorScheme` at the end of a transaction, against the fake host: explicit
//! transactions in which the scheme loses its type and a configuration names it are refused at their
//! end, whichever side the transaction holds. With the cases that pass, simple orders, `setup`,
//! `clone`, transactions with many objects, what a refusal tells, and the limits.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::fake::{
    ADMIN, CARRIER, CHANGED_PAGE, Changed, Fake, GUARDIAN, OTHER_CONFIG, PERSON, ROOM_BUILTIN,
    ROOM_CUSTOM, ROOM_OTHER, Tx, base64_encode, manifest_hooks, personal_room, transaction_calls,
};
use crate::host::Host;
use crate::setup::{self, LINK_COLOR_SCHEME};

const BASE: &str = "colors:BaseScheme";
const LOGO: &str = "colors:Logo";

/// A tenant after `setup`, with a base scheme that is also a logo of another scheme (so it can lose
/// its scheme type) and an empty configuration of another module: `(tenant, scheme, configuration)`.
fn tenant() -> (Fake, String, String) {
    let f = Fake::tenant(CARRIER);
    let activate = json!({ "on": "activate", "module": "colors", "version": crate::VERSION });
    f.end(setup::setup(&f, &activate, colors_logic::builtin()))
        .unwrap();
    f.state.borrow_mut().lifecycle = false;
    let s = both(&f, "own");
    let other = f.put(OTHER_CONFIG, ROOM_OTHER, json!({}), false);
    f.state.borrow_mut().hook_calls.clear();
    (f, s, other)
}

/// A base scheme with key `key` that is a logo of `office-1` copied into `colors` too.
fn both(f: &Fake, key: &str) -> String {
    let copy = |family: &str, key: &str| {
        let source = colors_logic::builtin_family(family).expect(family);
        let copy =
            colors_logic::rules::clone_scheme(&source, "x", key, Some(key), &[]).expect("clone");
        setup::attributes(&copy)
    };
    let (ty, attrs) = copy("office", &format!("{key}-host"));
    let host = f.put(&ty, ROOM_CUSTOM, attrs, false);
    let (ty, attrs) = copy("vivid", key);
    let png = base64_encode(&colors_logic::rules::PNG_SIGNATURE);
    let ops = json!([
        { "op": "create", "ref": "s", "room": ROOM_CUSTOM, "types": { ty: attrs, LOGO: {} } },
        { "op": "link", "reference": "colors:Logo.scheme", "from": "s", "to": host },
        { "op": "content", "id": "s", "mediaType": "image/png", "base64": png },
    ]);
    order(f, GUARDIAN, ops).unwrap();
    f.store().by_key(ROOM_CUSTOM, key).expect(key)
}

fn order(f: &Fake, who: &str, ops: Value) -> Result<Value, Value> {
    let h = f.as_(who);
    let parse = |s: String| serde_json::from_str::<Value>(&s).expect("JSON");
    h.end(h.order(&ops.to_string())).map(parse).map_err(parse)
}

fn config(f: &Fake) -> String {
    f.store().ids_of("colors:Config")[0].clone()
}

fn builtin(f: &Fake, key: &str) -> String {
    f.store().by_key(ROOM_BUILTIN, key).expect(key)
}

fn detach(id: &str, ty: &str) -> Value {
    json!([{ "op": "detach", "id": id, "type": ty }])
}

/// The logo type off: the link to the other scheme ends first.
fn no_logo(f: &Fake, id: &str) -> Value {
    let host = f.store().objects[id].links["colors:Logo.scheme"][0].clone();
    json!([
        { "op": "unlink", "id": id, "end": "scheme", "target": host },
        { "op": "detach", "id": id, "type": LOGO },
    ])
}

/// `config` names `to` as `colorScheme` in place of what it names in `s`.
fn name(f: &Fake, config: &str, to: &str) -> Value {
    let s = f.store();
    let named = s.objects[config].links.get(LINK_COLOR_SCHEME);
    let named = named.and_then(|t| t.first()).cloned();
    rename(config, named.as_deref(), to)
}

fn rename(config: &str, from: Option<&str>, to: &str) -> Value {
    let mut ops = Vec::new();
    if let Some(x) = from {
        ops.push(json!({ "op": "unlink", "id": config, "end": "colorScheme", "target": x }));
    }
    ops.push(json!({ "op": "link", "reference": LINK_COLOR_SCHEME, "from": config, "to": to }));
    json!(ops)
}

/// The end is refused with `error`; it names `object` and nothing else, and nothing stays.
#[track_caller]
fn refused(f: &Fake, tx: Tx, error: &str, object: &str) {
    let before = f.store();
    let e = tx.end(f).expect_err("refused");
    let hook = match error {
        "colors.kind_fixed" => "colors:validate",
        _ => "colors:checkChoice",
    };
    assert_eq!(e["error_id"], error, "{e}");
    let params = json!({ "field": "colorScheme", "object": object, "hook": hook });
    assert_eq!(e["params"], params);
    assert!(e["hint"].as_str().is_some_and(|h| !h.is_empty()));
    assert_eq!(f.store().objects, before.objects);
}

/// No configuration names an object that is no base scheme.
fn sound(f: &Fake) -> bool {
    let s = f.store();
    let named = |c: &String| s.objects[c].links.get(LINK_COLOR_SCHEME).cloned();
    let all: Vec<String> = [s.ids_of("colors:Config"), s.ids_of(OTHER_CONFIG)].concat();
    all.iter()
        .filter_map(named)
        .flatten()
        .all(|t| s.objects[&t].is(BASE))
}

// the scheme loses its type in the transaction

#[test]
fn a_scheme_named_while_a_transaction_takes_its_type_off_refuses_the_end() {
    for own in [true, false] {
        let (f, s, other) = tenant();
        let c = if own { config(&f) } else { other };
        let mut tx = Tx::default();
        // passes: nothing names the scheme yet
        tx.request(&f, PERSON, detach(&s, BASE)).unwrap();
        // passes: outside the transaction the scheme has its type
        order(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
        assert!(sound(&f));
        refused(&f, tx, "colors.kind_fixed", &s);
        assert!(sound(&f));
    }
}

#[test]
fn a_scheme_no_configuration_names_at_the_end_loses_its_type() {
    // never named
    let (f, s, _) = tenant();
    let mut tx = Tx::default();
    tx.request(&f, PERSON, detach(&s, BASE)).unwrap();
    tx.end(&f).unwrap();
    assert_eq!(f.store().objects[&s].types(), [LOGO]);

    // named and given up again outside
    let (f, s, _) = tenant();
    let (c, std1) = (config(&f), builtin(&f, "standard-1"));
    let mut tx = Tx::default();
    tx.request(&f, PERSON, detach(&s, BASE)).unwrap();
    order(&f, ADMIN, name(&f, &c, &s)).unwrap();
    order(&f, ADMIN, name(&f, &c, &std1)).unwrap();
    tx.end(&f).unwrap();
    assert!(sound(&f));

    // named outside, and the transaction itself chooses another default
    let (f, s, _) = tenant();
    let (c, std1) = (config(&f), builtin(&f, "standard-1"));
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, detach(&s, BASE)).unwrap();
    order(&f, ADMIN, name(&f, &c, &s)).unwrap();
    tx.request(&f, GUARDIAN, rename(&c, Some(&s), &std1))
        .unwrap();
    tx.end(&f).unwrap();
    assert!(sound(&f));

    // the default changes in one request, the type goes in the next
    let (f, s, _) = tenant();
    let (c, std1) = (config(&f), builtin(&f, "standard-1"));
    order(&f, ADMIN, name(&f, &c, &s)).unwrap();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, rename(&c, Some(&s), &std1))
        .unwrap();
    tx.request(&f, GUARDIAN, detach(&s, BASE)).unwrap();
    tx.end(&f).unwrap();
    assert!(sound(&f));
    assert!(!f.store().objects[&s].is(BASE));
}

/// The end state counts: a scheme that has its type again, or is gone, holds nothing up. A type of
/// another kind taken off asks the kernel nothing.
#[test]
fn only_a_scheme_that_is_none_at_the_end_is_refused() {
    let (f, s, other) = tenant();
    let mut values = f.store().objects[&s].attrs.clone();
    values.retain(|_, v| !v.is_null());
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, detach(&s, BASE)).unwrap();
    order(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    let again = json!([{ "op": "attach", "id": s, "type": BASE, "values": values }]);
    tx.request(&f, GUARDIAN, again).unwrap();
    tx.end(&f).unwrap();
    assert!(sound(&f));

    let mut tx = Tx::default();
    tx.request(
        &f,
        GUARDIAN,
        rename(&other, Some(&s), &builtin(&f, "office-1")),
    )
    .unwrap();
    tx.request(&f, GUARDIAN, detach(&s, BASE)).unwrap();
    tx.request(&f, GUARDIAN, json!([{ "op": "delete", "id": s }]))
        .unwrap();
    f.state.borrow_mut().hook_calls.clear();
    tx.end(&f).unwrap();
    let calls = f.state.borrow().hook_calls.clone();
    assert!(calls.iter().all(|c| c.arg != s), "{calls:?}");

    let s = both(&f, "second");
    order(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, no_logo(&f, &s)).unwrap();
    f.state.borrow_mut().hook_calls.clear();
    tx.end(&f).unwrap();
    assert!(f.state.borrow().hook_calls.is_empty());
}

// the configuration is linked in the transaction

#[test]
fn a_scheme_that_lost_its_type_while_a_transaction_names_it_refuses_the_end() {
    for own in [true, false] {
        let (f, s, other) = tenant();
        let c = if own { config(&f) } else { other };
        let mut tx = Tx::default();
        // passes: a base scheme now
        tx.request(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
        // passes: nobody else sees that link
        order(&f, PERSON, detach(&s, BASE)).unwrap();
        refused(&f, tx, "colors.config_scheme", &c);
        assert!(sound(&f));
    }
}

#[test]
fn a_configuration_that_names_a_base_scheme_at_the_end_passes() {
    // the scheme lost another type only
    let (f, s, other) = tenant();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    order(&f, GUARDIAN, no_logo(&f, &s)).unwrap();
    tx.end(&f).unwrap();
    assert_eq!(f.store().objects[&other].links[LINK_COLOR_SCHEME], [s]);

    // the transaction chose another scheme before its end, or none
    for last in [true, false] {
        let (f, s, other) = tenant();
        let mut tx = Tx::default();
        tx.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
        order(&f, PERSON, detach(&s, BASE)).unwrap();
        let mut ops = rename(&other, Some(&s), &builtin(&f, "office-1"));
        if !last {
            ops.as_array_mut().unwrap().pop();
        }
        tx.request(&f, GUARDIAN, ops).unwrap();
        tx.end(&f).unwrap();
        assert!(sound(&f));
    }
}

/// Both sides in one transaction: the request that would break the rule is refused at once.
#[test]
fn both_sides_in_one_transaction_are_refused_at_the_request() {
    let (f, s, other) = tenant();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    let e = tx.request(&f, GUARDIAN, detach(&s, BASE)).unwrap_err();
    assert_eq!(e["error_id"], "colors.kind_fixed", "{e}");
    assert_eq!(e["params"]["target"], json!(other));
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, detach(&s, BASE)).unwrap();
    let e = tx.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap_err();
    assert_eq!(e["error_id"], "colors.config_scheme", "{e}");
    assert_eq!(e["params"]["target"], json!(s));
    assert!(sound(&f));
}

// simple orders, setup and clone

/// A simple order runs the hooks of phase `transaction` at its end too: what the other phases let
/// through passes, on both sides at once as well.
#[test]
fn simple_orders_pass_the_hooks_at_their_end() {
    let (f, s, other) = tenant();
    let transaction_gets = |f: &Fake| {
        let mut s = f.state.borrow_mut();
        std::mem::take(&mut s.hook_calls).len()
    };
    order(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    assert!(transaction_gets(&f) > 0);
    let e = order(&f, PERSON, detach(&s, BASE)).unwrap_err();
    assert_eq!(e["params"]["target"], Value::Null, "{e}");
    let mut ops = rename(&other, Some(&s), &builtin(&f, "office-1"));
    ops.as_array_mut()
        .unwrap()
        .push(detach(&s, BASE)[0].clone());
    order(&f, GUARDIAN, ops).unwrap();
    assert!(sound(&f));
    assert!(!f.store().objects[&s].is(BASE));
}

/// The calls of the two hooks for what the running operation wrote so far.
fn calls_of_the_open_order(f: &Fake) -> Vec<(String, Value)> {
    let s = f.state.borrow();
    transaction_calls(
        &manifest_hooks(),
        &s.open.as_ref().expect("written").changes,
    )
}

#[test]
fn setup_checks_the_configuration_it_creates_and_clone_nothing() {
    let f = Fake::tenant(CARRIER);
    let activate = json!({ "on": "activate", "module": "colors", "version": crate::VERSION });
    let answer = setup::setup(&f, &activate, colors_logic::builtin());
    let calls = calls_of_the_open_order(&f);
    assert_eq!(calls.len(), 1, "{calls:?}");
    let (op, params) = &calls[0];
    assert_eq!(op, "checkChoice");
    f.end(answer).unwrap();
    let changed = params["changed"].as_array().unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0]["id"], json!(config(&f)));
    assert_eq!(changed[0]["by"], json!(CARRIER));

    f.state.borrow_mut().lifecycle = false;
    let h = f.as_(PERSON);
    let params = json!({ "source": builtin(&f, "vivid-1"), "title": "Mine" });
    let answer = crate::run(&h, "clone", &params.to_string());
    assert_eq!(calls_of_the_open_order(&f), []);
    h.end(answer).unwrap();
}

// many objects

#[test]
fn every_page_of_a_long_transaction_is_checked() {
    let (f, s, _) = tenant();
    let office = builtin(&f, "office-1");
    let n = CHANGED_PAGE + 50;
    let configs: Vec<String> = (0..n)
        .map(|_| f.put(OTHER_CONFIG, ROOM_OTHER, json!({}), false))
        .collect();
    let mut tx = Tx::default();
    for c in &configs[1..] {
        tx.request(&f, GUARDIAN, rename(c, None, &office)).unwrap();
    }
    tx.check(&f).unwrap();
    // the last one in the order of the ids
    let last = configs.iter().max().unwrap();
    tx.request(&f, GUARDIAN, rename(last, Some(&office), &s))
        .unwrap();
    order(&f, PERSON, detach(&s, BASE)).unwrap();
    refused(&f, tx, "colors.config_scheme", last);

    let changed = Changed {
        types: [BASE.to_string()].into(),
        kinds: ["detach"].into(),
        detached: [BASE.to_string()].into(),
        ..Changed::default()
    };
    let changes: BTreeMap<String, Changed> = (0..=2 * CHANGED_PAGE)
        .map(|i| (format!("{i:03}"), changed.clone()))
        .collect();
    let calls = transaction_calls(&manifest_hooks(), &changes);
    let pages: Vec<&Value> = calls.iter().map(|(_, p)| &p["page"]).collect();
    assert_eq!(pages, [0, 1, 2]);
    assert!(
        calls
            .iter()
            .all(|(op, p)| op == "validate" && p["pages"] == 3)
    );
    // objects that are gone, or unreadable, pass
    for (op, params) in &calls {
        assert_eq!(
            crate::run(&f.as_(CARRIER), op, &params.to_string()).unwrap(),
            "{}"
        );
    }
}

// parameters

#[test]
fn parameters_of_another_hook_are_refused() {
    let (f, s, _) = tenant();
    let entry = json!([{ "id": s, "kinds": ["detach"], "deleted": false, "by": CARRIER }]);
    for (op, ty) in [
        ("validate", "colors:Scheme"),
        ("checkChoice", "base:ModuleConfig"),
    ] {
        for (params, field) in [
            (json!({ "type": LOGO, "changed": entry }), "type"),
            (json!({ "changed": entry }), "type"),
            (json!({ "type": ty }), "changed"),
            (json!({ "type": ty, "changed": {} }), "changed"),
            (
                json!({ "type": ty, "changed": [{ "kinds": ["link"] }] }),
                "changed",
            ),
        ] {
            let mut params = params;
            params["phase"] = json!("transaction");
            let e = crate::run(&f.as_(CARRIER), op, &params.to_string()).unwrap_err();
            let e: Value = serde_json::from_str(&e).unwrap();
            assert_eq!(e["error_id"], "colors.params", "{op} {params}");
            assert_eq!(e["params"]["field"], field, "{op} {params}");
        }
    }
}

/// An error of the kernel other than "not found" refuses the end: the hook cannot tell the state.
#[test]
fn an_error_of_the_kernel_is_the_answer() {
    let (f, s, other) = tenant();
    let gone = json!({ "error_id": "server.busy", "status": 409, "params": {} }).to_string();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, detach(&s, BASE)).unwrap();
    f.state
        .borrow_mut()
        .failures
        .insert(format!("get {s}"), gone.clone());
    assert_eq!(tx.check(&f).unwrap_err()["error_id"], "server.busy");
    f.state.borrow_mut().failures.clear();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    f.state
        .borrow_mut()
        .failures
        .insert(format!("get {other}"), gone);
    assert_eq!(tx.check(&f).unwrap_err()["error_id"], "server.busy");
}

// limits

/// A known limit: a configuration the system account cannot read (a park room) is not seen, on
/// either side.
#[test]
fn known_limit_a_configuration_out_of_reach_is_not_seen() {
    let (f, s, _) = tenant();
    let hidden = f.put(OTHER_CONFIG, &personal_room(PERSON), json!({}), false);
    let mut tx = Tx::default();
    tx.request(&f, PERSON, detach(&s, BASE)).unwrap();
    f.put_link(LINK_COLOR_SCHEME, &hidden, &s);
    tx.end(&f).unwrap();
    assert!(!sound(&f));
    let entry = json!([{ "id": hidden, "kinds": ["link"], "deleted": false, "by": GUARDIAN }]);
    let params = json!({ "phase": "transaction", "type": "base:ModuleConfig", "changed": entry });
    crate::run(&f.as_(CARRIER), "checkChoice", &params.to_string()).unwrap();
}

/// A known limit: a scheme that leaves the reach of the system account while the transaction is open
/// looks like an empty `colorScheme`.
#[test]
fn known_limit_a_scheme_moved_out_of_reach_is_not_seen() {
    let (f, s, other) = tenant();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    // with the scheme it is a logo of, which lets the system account read it
    let host = f.store().objects[&s].links["colors:Logo.scheme"][0].clone();
    for id in [&s, &host] {
        let mut st = f.state.borrow_mut();
        st.store.objects.get_mut(id).unwrap().room = ROOM_OTHER.into();
    }
    tx.end(&f).unwrap();
}

/// The kernel names the kind of a change, not the end that was linked: any link at a configuration
/// whose `colorScheme` was broken before is refused until that is repaired.
#[test]
fn any_link_at_a_configuration_with_a_broken_default_is_refused() {
    let (f, s, other) = tenant();
    order(&f, PERSON, detach(&s, BASE)).unwrap();
    f.put_link(LINK_COLOR_SCHEME, &other, &s);
    let entry = json!([{ "id": other, "kinds": ["link"], "deleted": false, "by": GUARDIAN }]);
    let params = json!({ "phase": "transaction", "type": "base:ModuleConfig", "changed": entry });
    let run = || crate::run(&f.as_(CARRIER), "checkChoice", &params.to_string());
    assert!(run().unwrap_err().contains("colors.config_scheme"));
    order(
        &f,
        GUARDIAN,
        rename(&other, Some(&s), &builtin(&f, "office-1")),
    )
    .unwrap();
    run().unwrap();
}

/// A known limit: two ends at the same moment, one for each side. Each runs its hooks before the
/// other commits, so neither sees the other. One after the other, the second is refused.
#[test]
fn known_limit_two_ends_at_the_same_moment_do_not_see_each_other() {
    let open = || {
        let (f, s, other) = tenant();
        let (mut takes_off, mut names) = (Tx::default(), Tx::default());
        takes_off.request(&f, PERSON, detach(&s, BASE)).unwrap();
        names.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
        (f, s, other, takes_off, names)
    };
    let (f, _, _, takes_off, names) = open();
    takes_off.check(&f).unwrap();
    names.check(&f).unwrap();
    takes_off.commit(&f);
    names.commit(&f);
    assert!(!sound(&f));

    let (f, _, other, takes_off, names) = open();
    takes_off.end(&f).unwrap();
    refused(&f, names, "colors.config_scheme", &other);
    assert!(sound(&f));
    let (f, s, _, takes_off, names) = open();
    names.end(&f).unwrap();
    refused(&f, takes_off, "colors.kind_fixed", &s);
    assert!(sound(&f));
}
