//! The rule about `colorScheme` at the end of a transaction, against the fake host: explicit
//! transactions in which the scheme loses its type and a configuration names it are refused at their
//! end, whichever side the transaction holds. With the cases that pass, schemes that leave the reach
//! of the system account, simple orders, `setup`, `clone`, transactions with many objects, what a
//! refusal tells, and the limits.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::fake::{
    ADMIN, CARRIER, CHANGED_PAGE, Changed, Fake, GUARDIAN, OTHER_CONFIG, PERSON, ROOM_BUILTIN,
    ROOM_CUSTOM, ROOM_OTHER, Right, Tx, base64_encode, manifest_hooks, personal_room,
    transaction_calls,
};
use crate::host::Host;
use crate::setup::{self, LINK_COLOR_SCHEME};

const BASE: &str = "colors:BaseScheme";
const LOGO: &str = "colors:Logo";
/// A type of another module that nobody of this module reads.
const FOREIGN: &str = "notes:Page";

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

fn attach(id: &str, ty: &str) -> Value {
    json!({ "op": "attach", "id": id, "type": ty, "values": {} })
}

/// The scheme `id` as logo of `host`.
fn link_logo(id: &str, host: &str) -> Value {
    json!({ "op": "link", "reference": "colors:Logo.scheme", "from": id, "to": host })
}

/// A base scheme of the tenant and nothing else.
fn plain(f: &Fake, key: &str) -> String {
    let s = both(f, key);
    order(f, GUARDIAN, no_logo(f, &s)).unwrap();
    s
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

// what is left of the scheme is out of the system account's reach

/// The ways one order takes `colors:BaseScheme` off so that the system account cannot read the rest,
/// and that the kernel lets pass: only a type of another module stays, on a scheme or on one that was
/// a logo too, or a logo of a scheme in a room the account does not read.
fn out_of_reach(f: &Fake, way: usize) -> (String, Value) {
    let off = |s: &str| detach(s, BASE)[0].clone();
    match way {
        0 => {
            let s = plain(f, "lone");
            let ops = json!([attach(&s, FOREIGN), off(&s)]);
            (s, ops)
        }
        1 => {
            let s = both(f, "lone");
            let mut ops = foreign_for_logo(f, &s);
            ops.as_array_mut().unwrap().push(off(&s));
            (s, ops)
        }
        _ => {
            let s = plain(f, "lone");
            let far = f.put(BASE, ROOM_OTHER, json!({ "key": "far" }), false);
            let ops = json!([attach(&s, LOGO), link_logo(&s, &far), off(&s)]);
            (s, ops)
        }
    }
}

/// A type of another module in place of the logo type.
fn foreign_for_logo(f: &Fake, id: &str) -> Value {
    let mut ops = no_logo(f, id);
    ops.as_array_mut().unwrap().insert(0, attach(id, FOREIGN));
    ops
}

#[test]
fn a_scheme_that_leaves_the_reach_with_its_type_refuses_the_end() {
    for way in 0..3 {
        for own in [true, false] {
            let (f, _, other) = tenant();
            let c = if own { config(&f) } else { other };
            let (s, ops) = out_of_reach(&f, way);
            let mut tx = Tx::default();
            tx.request(&f, GUARDIAN, ops).unwrap();
            order(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
            refused(&f, tx, "colors.kind_fixed", &s);
            assert!(sound(&f), "{way}");
        }
    }

    // a designer who may also create the other module's type there
    let (f, _, _) = tenant();
    let right = Right::new(&["create"], &[FOREIGN], ROOM_CUSTOM);
    f.state
        .borrow_mut()
        .extra_rights
        .push((PERSON.into(), right));
    let (s, ops) = out_of_reach(&f, 0);
    let mut tx = Tx::default();
    tx.request(&f, PERSON, ops).unwrap();
    order(&f, ADMIN, name(&f, &config(&f), &s)).unwrap();
    refused(&f, tx, "colors.kind_fixed", &s);

    // the type goes in one request, the reach in the next
    let (f, s, _) = tenant();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, detach(&s, BASE)).unwrap();
    tx.request(&f, GUARDIAN, foreign_for_logo(&f, &s)).unwrap();
    order(&f, ADMIN, name(&f, &config(&f), &s)).unwrap();
    refused(&f, tx, "colors.kind_fixed", &s);
    assert!(sound(&f));
}

/// The system account cannot tell whether a configuration names what it cannot read. So the end is
/// refused also when none does, and so is a simple order.
#[test]
fn a_scheme_that_leaves_the_reach_is_refused_without_a_configuration_and_in_a_simple_order() {
    let refused_simple = |f: &Fake, s: &str, ops: Value| {
        let e = order(f, GUARDIAN, ops).unwrap_err();
        assert_eq!(e["error_id"], "colors.kind_fixed", "{e}");
        let params = json!({ "field": "colorScheme", "object": s, "hook": "colors:validate" });
        assert_eq!(e["params"], params);
        assert!(f.store().objects[s].is(BASE));
    };
    for way in 0..3 {
        let (f, _, _) = tenant();
        let (s, ops) = out_of_reach(&f, way);
        let mut tx = Tx::default();
        tx.request(&f, GUARDIAN, ops.clone()).unwrap();
        refused(&f, tx, "colors.kind_fixed", &s);
        refused_simple(&f, &s, ops);
    }
    // a scheme in a room the system account does not read, whatever type stays
    let (f, _, _) = tenant();
    let s = f.put(BASE, ROOM_OTHER, json!({ "key": "far" }), false);
    let ops = json!([attach(&s, FOREIGN), detach(&s, BASE)[0]]);
    refused_simple(&f, &s, ops);
}

/// A logo without a scheme is out of reach too, but the kernel does not keep one: its reference is
/// required at the end. The hook only answers before that check.
#[test]
fn a_scheme_does_not_become_a_logo_without_a_scheme() {
    for hooks in [true, false] {
        let (f, _, _) = tenant();
        let error = if hooks {
            "colors.kind_fixed"
        } else {
            "integrity.violated"
        };
        let s = plain(&f, "lone");
        f.state.borrow_mut().hooks = hooks;
        let ops = json!([attach(&s, LOGO), detach(&s, BASE)[0]]);
        let e = order(&f, GUARDIAN, ops.clone()).unwrap_err();
        assert_eq!(e["error_id"], error, "{e}");
        let mut tx = Tx::default();
        tx.request(&f, GUARDIAN, ops).unwrap();
        let e = tx.end(&f).unwrap_err();
        assert_eq!(e["error_id"], error, "{e}");
        assert!(f.store().objects[&s].is(BASE));
    }
}

#[test]
fn a_scheme_that_stays_in_reach_or_is_deleted_loses_its_type() {
    for requests in [false, true] {
        // one order, or a transaction with a request per operation
        let run = |f: &Fake, ops: Value| {
            if !requests {
                return order(f, GUARDIAN, ops).map(|_| ());
            }
            let mut tx = Tx::default();
            for op in ops.as_array().unwrap() {
                tx.request(f, GUARDIAN, json!([op]))?;
            }
            tx.end(f)
        };
        // a logo of a scheme the system account reads
        let (f, _, _) = tenant();
        let (s, host) = (plain(&f, "lone"), plain(&f, "second"));
        let ops = json!([attach(&s, LOGO), link_logo(&s, &host), detach(&s, BASE)[0]]);
        run(&f, ops).unwrap();
        assert_eq!(f.store().objects[&s].types(), [LOGO]);

        // deleted
        for way in 0..3 {
            let (f, _, _) = tenant();
            let (s, mut ops) = out_of_reach(&f, way);
            let delete = json!({ "op": "delete", "id": s });
            ops.as_array_mut().unwrap().push(delete);
            run(&f, ops).unwrap();
        }

        // it keeps the type, or loses the other kind
        let (f, _, _) = tenant();
        let s = plain(&f, "lone");
        run(&f, json!([attach(&s, FOREIGN)])).unwrap();
        let attrs = json!({ "key": "signal" });
        let t = f.put("colors:SignalScheme", ROOM_CUSTOM, attrs, false);
        let ops = json!([attach(&t, FOREIGN), detach(&t, "colors:SignalScheme")[0]]);
        run(&f, ops).unwrap();
        assert_eq!(f.store().objects[&t].types(), [FOREIGN]);
    }
}

// the configuration is linked in the transaction

#[test]
fn a_scheme_that_lost_its_type_while_a_transaction_names_it_refuses_the_end() {
    let (f, s, _) = tenant();
    let c = config(&f);
    let mut tx = Tx::default();
    // passes: a base scheme now
    tx.request(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
    // passes: nobody else sees that link
    order(&f, PERSON, detach(&s, BASE)).unwrap();
    refused(&f, tx, "colors.config_scheme", &c);
    assert!(sound(&f));
}

#[test]
fn a_configuration_that_names_a_base_scheme_at_the_end_passes() {
    // the scheme lost another type only
    let (f, s, _) = tenant();
    let c = config(&f);
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
    order(&f, GUARDIAN, no_logo(&f, &s)).unwrap();
    tx.end(&f).unwrap();
    assert_eq!(f.store().objects[&c].links[LINK_COLOR_SCHEME], [s]);

    // the transaction chose another scheme before its end
    let (f, s, _) = tenant();
    let c = config(&f);
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
    order(&f, PERSON, detach(&s, BASE)).unwrap();
    let ops = rename(&c, Some(&s), &builtin(&f, "office-1"));
    tx.request(&f, GUARDIAN, ops).unwrap();
    tx.end(&f).unwrap();
    assert!(sound(&f));
}

/// The kernel names no end in phase `transaction`, so the hook is not bound to the configurations of
/// other modules: no link at one starts it, and none waits for this module there.
#[test]
fn a_link_at_the_configuration_of_another_module_starts_no_hook_at_the_end() {
    let calls = |ty: &str| {
        let change = Changed {
            types: [ty.to_string()].into(),
            kinds: ["create", "link", "unlink", "update"].into(),
            ..Changed::default()
        };
        transaction_calls(&manifest_hooks(), &[("x".to_string(), change)].into())
    };
    assert_eq!(calls(OTHER_CONFIG), []);
    assert_eq!(calls("base:ModuleConfig"), []);
    assert_eq!(calls("colors:Config").len(), 1);

    // also for `colorScheme` itself, whose hook of phase `commit` ran with the request
    let (f, s, other) = tenant();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    assert!(!f.state.borrow().hook_calls.is_empty());
    f.state.borrow_mut().hook_calls.clear();
    tx.end(&f).unwrap();
    assert!(f.state.borrow().hook_calls.is_empty());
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
    let (f, s, _) = tenant();
    let c = config(&f);
    order(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
    // the last two calls are the hook's at the end
    let calls = std::mem::take(&mut f.state.borrow_mut().hook_calls);
    let args: Vec<&String> = calls.iter().map(|c| &c.arg).collect();
    assert!(args.ends_with(&[&c, &s]), "{calls:?}");
    let e = order(&f, PERSON, detach(&s, BASE)).unwrap_err();
    assert_eq!(e["params"]["target"], json!(c), "{e}");
    let mut ops = rename(&c, Some(&s), &builtin(&f, "office-1"));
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
    let (f, _, other) = tenant();
    let changed = Changed {
        types: [BASE.to_string()].into(),
        kinds: ["detach"].into(),
        detached: [BASE.to_string()].into(),
        ..Changed::default()
    };
    // objects that are no base scheme any more
    let changes: BTreeMap<String, Changed> = (0..=2 * CHANGED_PAGE)
        .map(|_| f.put("colors:SignalScheme", ROOM_CUSTOM, json!({}), false))
        .map(|id| (id, changed.clone()))
        .collect();
    let calls = transaction_calls(&manifest_hooks(), &changes);
    let pages: Vec<&Value> = calls.iter().map(|(_, p)| &p["page"]).collect();
    assert_eq!(pages, [0, 1, 2]);
    assert!(
        calls
            .iter()
            .all(|(op, p)| op == "validate" && p["pages"] == 3)
    );
    let run = |(op, params): &(String, Value)| {
        crate::run(&f.as_(CARRIER), op, &params.to_string()).is_ok()
    };
    assert_eq!(calls.iter().map(run).collect::<Vec<_>>(), [true; 3]);
    // a configuration names the last one in the order of the ids
    let last = changes.keys().next_back().unwrap();
    f.put_link(LINK_COLOR_SCHEME, &other, last);
    let answers: Vec<bool> = calls.iter().map(run).collect();
    assert_eq!(answers, [true, true, false]);
}

// parameters

#[test]
fn parameters_of_another_hook_are_refused() {
    let (f, s, _) = tenant();
    let entry = json!([{ "id": s, "kinds": ["detach"], "deleted": false, "by": CARRIER }]);
    for (op, ty) in [
        ("validate", "colors:Scheme"),
        ("checkChoice", "colors:Config"),
    ] {
        for (params, field) in [
            (json!({ "type": LOGO, "changed": entry }), "type"),
            (
                json!({ "type": "base:ModuleConfig", "changed": entry }),
                "type",
            ),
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
    let (f, s, _) = tenant();
    let c = config(&f);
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
    tx.request(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
    f.state
        .borrow_mut()
        .failures
        .insert(format!("get {c}"), gone);
    assert_eq!(tx.check(&f).unwrap_err()["error_id"], "server.busy");
}

// limits

/// A known limit: a configuration the system account cannot read (a park room) is not seen.
#[test]
fn known_limit_a_configuration_out_of_reach_is_not_seen() {
    let (f, s, _) = tenant();
    let hidden = f.put(OTHER_CONFIG, &personal_room(PERSON), json!({}), false);
    let mut tx = Tx::default();
    tx.request(&f, PERSON, detach(&s, BASE)).unwrap();
    f.put_link(LINK_COLOR_SCHEME, &hidden, &s);
    tx.end(&f).unwrap();
    assert!(!sound(&f));
}

/// A known limit: the transaction names the scheme in the configuration of another module, while
/// outside the scheme loses its type. Its configuration gets no hook at the end. The other direction
/// is refused there too ([`a_scheme_named_while_a_transaction_takes_its_type_off_refuses_the_end`]).
#[test]
fn known_limit_the_configuration_of_another_module_gets_no_second_look() {
    let (f, s, other) = tenant();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &other, &s)).unwrap();
    order(&f, PERSON, detach(&s, BASE)).unwrap();
    tx.end(&f).unwrap();
    assert!(!sound(&f));
    // the next change of the reference puts it right
    let ops = rename(&other, Some(&s), &builtin(&f, "office-1"));
    order(&f, GUARDIAN, ops).unwrap();
    assert!(sound(&f));
}

/// A scheme that leaves the reach of the system account while the transaction that names it is open
/// looks like an empty `colorScheme`, which the module's own configuration does not have.
#[test]
fn a_scheme_moved_out_of_reach_while_a_transaction_names_it_refuses_the_end() {
    let (f, _, _) = tenant();
    let (s, c) = (plain(&f, "lone"), config(&f));
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
    let move_to = |room: &str| {
        let mut st = f.state.borrow_mut();
        st.store.objects.get_mut(&s).unwrap().room = room.into();
    };
    move_to(ROOM_OTHER);
    assert_eq!(
        tx.check(&f).unwrap_err()["error_id"],
        "colors.config_scheme"
    );
    // back in reach before the end
    move_to(ROOM_CUSTOM);
    tx.check(&f).unwrap();
    move_to(ROOM_OTHER);
    refused(&f, tx, "colors.config_scheme", &c);
    assert!(sound(&f));
}

/// The same in two orders outside: the first takes the type off a linked logo, which the system
/// account reads and lets pass, the second puts a type of another module in place of the logo, which
/// runs no hook on a scheme. One order that does both is refused itself.
#[test]
fn a_scheme_that_leaves_the_reach_in_two_orders_refuses_the_end() {
    let (f, s, _) = tenant();
    let c = config(&f);
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
    let second = foreign_for_logo(&f, &s);
    let mut both = second.clone();
    both.as_array_mut()
        .unwrap()
        .push(detach(&s, BASE)[0].clone());
    let e = order(&f, GUARDIAN, both).unwrap_err();
    assert_eq!(e["error_id"], "colors.kind_fixed", "{e}");
    order(&f, GUARDIAN, detach(&s, BASE)).unwrap();
    order(&f, GUARDIAN, second).unwrap();
    refused(&f, tx, "colors.config_scheme", &c);
    assert!(sound(&f));
}

/// The kernel names the kind of a change, not the end that was linked: any link at the module's
/// configuration whose `colorScheme` was broken before is refused until that is repaired.
#[test]
fn any_link_at_a_configuration_with_a_broken_default_is_refused() {
    let (f, s, _) = tenant();
    let c = config(&f);
    order(&f, PERSON, detach(&s, BASE)).unwrap();
    f.state
        .borrow_mut()
        .store
        .objects
        .get_mut(&c)
        .unwrap()
        .links
        .insert(LINK_COLOR_SCHEME.into(), vec![s.clone()]);
    let entry = json!([{ "id": c, "kinds": ["link"], "deleted": false, "by": GUARDIAN }]);
    let params = json!({ "phase": "transaction", "type": "colors:Config", "changed": entry });
    let run = || crate::run(&f.as_(CARRIER), "checkChoice", &params.to_string());
    assert!(run().unwrap_err().contains("colors.config_scheme"));
    let ops = rename(&c, Some(&s), &builtin(&f, "office-1"));
    order(&f, GUARDIAN, ops).unwrap();
    run().unwrap();
}

/// An empty default counts as broken there too; a deleted configuration, or one out of reach, passes.
#[test]
fn any_link_at_a_configuration_without_a_default_is_refused() {
    let (f, _, other) = tenant();
    let c = config(&f);
    let run = |id: &str, deleted: bool| {
        let entry = json!([{ "id": id, "kinds": ["link"], "deleted": deleted, "by": GUARDIAN }]);
        let params = json!({ "phase": "transaction", "type": "colors:Config", "changed": entry });
        crate::run(&f.as_(CARRIER), "checkChoice", &params.to_string())
    };
    run(&c, false).unwrap();
    {
        let mut st = f.state.borrow_mut();
        let links = &mut st.store.objects.get_mut(&c).unwrap().links;
        links.remove(LINK_COLOR_SCHEME);
    }
    assert!(run(&c, false).unwrap_err().contains("colors.config_scheme"));
    run(&c, true).unwrap();
    let hidden = f.put("colors:Config", &personal_room(PERSON), json!({}), false);
    run(&hidden, false).unwrap();
    // the configuration of another module may be empty: no hook runs there
    assert!(
        !f.store().objects[&other]
            .links
            .contains_key(LINK_COLOR_SCHEME)
    );
}

/// Two transactions, one for each side: the kernel locks what an end wrote and links to before its hooks,
/// so one end follows the other, and the second is refused. An end that ran into a lock
/// (`order.retry`) leaves its transaction open: the repeated end is checked on the state it then meets.
#[test]
fn of_two_ends_on_the_same_scheme_the_second_is_refused() {
    let open = || {
        let (f, s, _) = tenant();
        let c = config(&f);
        let (mut takes_off, mut names) = (Tx::default(), Tx::default());
        takes_off.request(&f, PERSON, detach(&s, BASE)).unwrap();
        names.request(&f, GUARDIAN, name(&f, &c, &s)).unwrap();
        (f, s, c, takes_off, names)
    };
    for first_try in [false, true] {
        let (f, _, c, takes_off, names) = open();
        if first_try {
            names.check(&f).unwrap();
        }
        takes_off.end(&f).unwrap();
        refused(&f, names, "colors.config_scheme", &c);
        assert!(sound(&f));
        let (f, s, _, takes_off, names) = open();
        if first_try {
            takes_off.check(&f).unwrap();
        }
        names.end(&f).unwrap();
        refused(&f, takes_off, "colors.kind_fixed", &s);
        assert!(sound(&f));
    }
}

/// An object that was the module's configuration and lost that type in the order is none at the end: a
/// link the order made there before asks for no default.
#[test]
fn a_former_configuration_needs_no_default_at_the_end() {
    let (f, s, _) = tenant();
    let c = config(&f);
    let links = f.store().objects[&c].links.clone();
    let mut ops = vec![attach(&c, OTHER_CONFIG)];
    ops.extend(name(&f, &c, &s).as_array().unwrap().clone());
    let end = |reference: &str, to: &str| {
        let end = reference.rsplit('.').next().unwrap();
        json!({ "op": "unlink", "id": c, "end": end, "target": to })
    };
    ops.push(end(LINK_COLOR_SCHEME, &s));
    for (reference, targets) in links.iter().filter(|(r, _)| *r != LINK_COLOR_SCHEME) {
        ops.extend(targets.iter().map(|t| end(reference, t)));
    }
    ops.push(detach(&c, "colors:Config")[0].clone());
    f.state.borrow_mut().hook_calls.clear();
    let mut tx = Tx::default();
    tx.request(&f, GUARDIAN, json!(ops)).unwrap();
    f.state.borrow_mut().hook_calls.clear();
    tx.end(&f).unwrap();
    // the hook did run
    assert!(!f.state.borrow().hook_calls.is_empty());
    assert_eq!(f.store().objects[&c].types(), [OTHER_CONFIG]);
}
