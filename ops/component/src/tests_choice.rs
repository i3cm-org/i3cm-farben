//! The hook `checkChoice` against the fake host, which runs the hooks of the manifest as the kernel
//! does: every event it is bound to, the kinds of the schemes the configuration names on the end
//! state, targets nobody of the module can read, configurations of other modules, and who reads. Then
//! the choice of a person: what may be chosen, by the rule `resolve` applies, and that only a new
//! choice is checked.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::choice::schemes_of;
use crate::fake::{
    ADMIN, CARRIER, Call, Fake, GUARDIAN, HookEntry, MODULE_CONFIG, OTHER_CONFIG, OTHER_SETTINGS,
    OUTSIDER, PERSON, READER, REFS_PER_END, ROOM_BUILTIN, ROOM_CUSTOM, ROOM_OTHER, Right, link_id,
    manifest_hooks, personal_room, profile_rights,
};
use crate::host::Host;
use crate::read::TYPES;
use crate::resolve::ALLOWED_PAGES;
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
            HookEntry {
                phase: "transaction".into(),
                ..h("colors:Config", "link", None)
            },
            // of a person's settings only a new choice: no other event of them runs a hook
            h("colors:Settings", "link", Some("scheme")),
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
            json!({ "phase": "commit", "on": "link", "type": "colors:Scheme", "id": "x" }),
            "type",
        ),
        (
            json!({ "phase": "before", "on": "create", "type": "colors:Config", "id": "x" }),
            "phase",
        ),
        (
            json!({ "phase": "after", "on": "link", "type": "colors:Settings", "id": "x" }),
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
    // two of the reads at the end of the transaction, for the default alone
    assert_eq!((of("ends"), of("query"), of("get")), (3, 3, 3));
    // and who writes, to leave out the orders of `setup`
    assert_eq!(of("me"), 2);
    assert_eq!(calls.len(), 12, "{:?}", calls.len());
    let wrong = copy(&f, "signal-standard", "wrong", ROOM_CUSTOM);
    f.put_link(LINK_ALLOWED, &c, &wrong);
    let contrast = builtin(&f, "contrast-1");
    let ops = json!([unlink(&c, "contrastScheme", &contrast)]);
    refused(&f, ADMIN, ops, "allowed[603]", Some(&wrong));
}

/// The schemes the module may read, all of them, page by page: what [`schemes_of`] has to agree with.
fn all_of(h: &Fake, ty: &str) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    let mut after = Value::Null;
    loop {
        let filter = json!({ "limit": setup::PAGE, "after": after });
        let page: Value = serde_json::from_str(&h.query(ty, &filter.to_string()).unwrap()).unwrap();
        for v in page["items"].as_array().unwrap() {
            out.insert(v["id"].as_str().unwrap().to_string(), v.clone());
        }
        after = page["next"].clone();
        if after.is_null() {
            return out;
        }
    }
}

/// How many queries the hooks or the test made, and how many objects they asked for at most.
fn asked(calls: &[Call]) -> (usize, u64) {
    let filters = calls.iter().filter(|c| c.function == "query");
    let limits = filters.map(|c| {
        let filter = c.arg.split_once(' ').expect("type and filter").1;
        serde_json::from_str::<Value>(filter).unwrap()["limit"]
            .as_u64()
            .unwrap()
    });
    let limits: Vec<u64> = limits.collect();
    (limits.len(), limits.iter().sum())
}

/// Asking for the schemes named answers what a pass over all schemes answers, whatever is named: both kinds,
/// an object that is both, schemes out of reach, one the module reads only as a logo, unknown ids and
/// text that is no id, close together and far apart, also with short pages.
#[test]
fn the_kinds_of_the_schemes_named_are_those_of_a_pass_over_all() {
    let f = tenant();
    let mut ids: Vec<String> = Vec::new();
    for i in 0..1100 {
        let (family, room) = match i % 11 {
            3 | 7 => ("signal-standard", ROOM_CUSTOM),
            5 => ("vivid", ROOM_OTHER),
            _ => ("office", ROOM_CUSTOM),
        };
        ids.push(copy(&f, family, &format!("own-{i}"), room));
    }
    let [whole, logo, both] = [0, 5, 1].map(|i: usize| ids[i].clone());
    let (whole, logo, both) = (&whole, &logo, &both);
    {
        let mut s = f.state.borrow_mut();
        let o = s.store.objects.get_mut(logo).unwrap();
        o.also.insert("colors:Logo".into(), Default::default());
        let link = o.links.entry("colors:Logo.scheme".into()).or_default();
        link.push(whole.clone());
        let o = s.store.objects.get_mut(both).unwrap();
        o.also.insert(TYPES[1].into(), Default::default());
    }
    let sys = f.as_(CARRIER);
    // the trap: where the module reads the part all schemes share and no other, a view names the scheme
    // type all the same
    let right = Right::new(&["read"], &["colors:Scheme"], ROOM_OTHER);
    f.state.borrow_mut().extra_rights = vec![(CARRIER.into(), right)];
    let view: Value = serde_json::from_str(&sys.get(&ids[16]).unwrap()).unwrap();
    assert!(crate::validate::carries(&view, TYPES[0]));
    ids.extend(f.store().ids_of("colors:Config"));
    ids.extend(["00000000-0000-0000-0000-000000000000", "none", ""].map(String::from));
    ids.push("ffffffff-ffff-ffff-ffff-ffffffffffff".into());
    // not in the kernel's form: no name of an object in a view
    let upper = ids.iter().map(|x| x.to_uppercase());
    let upper = upper.zip(&ids).find(|(u, x)| u != *x).expect("a letter").0;
    ids.push(upper);
    let all = TYPES.map(|ty| all_of(&sys, ty));
    assert!(
        all.iter()
            .all(|a| a.contains_key(both) && !a.contains_key(logo) && !a.contains_key(&ids[16]))
    );
    for cap in [None, Some(7)] {
        f.state.borrow_mut().page_cap = cap;
        for (step, take) in [
            (1, 1),
            (1, 300),
            (1, 2000),
            (2, 2000),
            (7, 40),
            (97, 2000),
            (400, 3),
        ] {
            for start in [0, 600] {
                let named: BTreeSet<&str> = ids[start..]
                    .iter()
                    .step_by(step)
                    .take(take)
                    .map(String::as_str)
                    .collect();
                let new: Vec<(&str, String)> = named
                    .iter()
                    .step_by(2)
                    .map(|x| ("allowed", x.to_string()))
                    .collect();
                for (ty, all) in TYPES.iter().zip(&all) {
                    quiet(&f);
                    let found = schemes_of(&sys, ty, &named, &new).unwrap();
                    let expected: BTreeMap<String, Option<Value>> = named
                        .iter()
                        .filter_map(|x| all.get_key_value(*x))
                        .map(|(x, v)| {
                            let is_new = new.iter().any(|(_, n)| n == x);
                            (x.clone(), is_new.then(|| v.clone()))
                        })
                        .collect();
                    assert_eq!(found, expected, "{ty} {step} {take} {start} {cap:?}");
                    let (queries, objects) = asked(&f.calls());
                    let n = named.len();
                    assert!(
                        queries <= n && objects <= 4 * n as u64,
                        "{queries} {objects} {n}"
                    );
                }
            }
        }
    }
}

/// An answer of the kernel that leads nowhere is an error, not an endless search.
#[test]
fn a_page_that_does_not_go_on_is_an_answer_of_another_form() {
    let f = tenant();
    let id = builtin(&f, "office-1");
    let named = BTreeSet::from([id.as_str()]);
    for next in [
        json!("00000000-0000-0000-0000-000000000001"),
        json!("x"),
        json!(3),
    ] {
        let page = json!({ "items": [], "next": next }).to_string();
        let key = format!("query {}", TYPES[0]);
        f.state.borrow_mut().answers.insert(key, page);
        let e = schemes_of(&f.as_(CARRIER), TYPES[0], &named, &[]).unwrap_err();
        let e: Value = serde_json::from_str(&e).unwrap();
        assert_eq!(e["error_id"], "colors.kernel_answer", "{next}");
        assert_eq!(e["params"]["function"], "query");
    }
}

/// The kernel leaves an object out of a page when it cannot build its view, and `next` names it all the
/// same: it counts as not found, and the search goes on after `next`.
#[test]
fn an_object_left_out_of_a_page_is_not_found() {
    let f = tenant();
    let ids = f.store().ids_of(TYPES[0]);
    let (first, second, last) = (&ids[0], &ids[1], &ids[2]);
    let sys = f.as_(CARRIER);
    let view: Value = serde_json::from_str(&sys.get(second).unwrap()).unwrap();
    let named = BTreeSet::from([first.as_str(), second.as_str()]);
    for (items, found) in [(json!([]), vec![]), (json!([view]), vec![second.clone()])] {
        for next in [second, last] {
            quiet(&f);
            let page = json!({ "items": items, "next": next }).to_string();
            let key = format!("query {}", TYPES[0]);
            f.state.borrow_mut().answers.insert(key, page);
            let answer = schemes_of(&sys, TYPES[0], &named, &[]).unwrap();
            assert_eq!(answer.into_keys().collect::<Vec<_>>(), found);
            assert_eq!(asked(&f.calls()).0, 1);
        }
    }
}

/// An object stored with both scheme types counts as a base scheme: it can be the default and an
/// alternative, and is no signal scheme.
#[test]
fn an_object_of_both_kinds_is_chosen_as_a_base_scheme() {
    let f = tenant();
    let c = config(&f);
    let both = copy(&f, "office", "both", ROOM_CUSTOM);
    {
        let mut s = f.state.borrow_mut();
        let o = s.store.objects.get_mut(&both).unwrap();
        o.also
            .insert("colors:SignalScheme".into(), Default::default());
    }
    let (std1, sig) = (builtin(&f, "standard-1"), builtin(&f, "signal-standard-2"));
    let ops = json!([unlink(&c, "signal", &sig), link(LINK_SIGNAL, &c, &both)]);
    refused(&f, ADMIN, ops, "signal", Some(&both));
    let ops = json!([
        unlink(&c, "colorScheme", &std1),
        link(LINK_COLOR_SCHEME, &c, &both)
    ]);
    passes(&f, ADMIN, ops);
    passes(&f, ADMIN, json!([link(LINK_ALLOWED, &c, &both)]));
}

/// What a change of the configuration costs follows the schemes it names, not those of the tenant: with
/// 2000 more schemes the hook makes the same calls and asks for as many objects.
#[test]
fn a_change_of_the_configuration_costs_the_same_with_many_schemes() {
    let f = tenant();
    let c = config(&f);
    let (std1, office) = (builtin(&f, "standard-1"), builtin(&f, "office-1"));
    let first = copy(&f, "vivid", "first", ROOM_CUSTOM);
    set_config(&f, LINK_ALLOWED, &[&office]);
    let cost = |ops: Value| {
        quiet(&f);
        passes(&f, ADMIN, ops);
        let calls = f.state.borrow().hook_calls.clone();
        let made: Vec<&str> = calls.iter().map(|c| c.function).collect();
        (made, asked(&calls))
    };
    let default = |from: &str, to: &str| {
        json!([
            unlink(&c, "colorScheme", from),
            link(LINK_COLOR_SCHEME, &c, to)
        ])
    };
    let few = [cost(default(&std1, &first)), cost(default(&first, &std1))];
    for i in 0..2000 {
        let family = if i % 4 == 0 {
            "signal-standard"
        } else {
            "vivid"
        };
        copy(&f, family, &format!("own-{i}"), ROOM_CUSTOM);
    }
    let many = [cost(default(&std1, &first)), cost(default(&first, &std1))];
    assert_eq!(few, many);
    let last = copy(&f, "vivid", "last", ROOM_CUSTOM);
    let (_, (queries, objects)) = cost(default(&std1, &last));
    // four schemes named (default, allowed, contrast, signal), and the one signal scheme
    assert!(queries <= 5 && objects <= 17, "{queries} {objects}");
}

/// The kernel keeps a scheme the configuration names. A default that ended under an earlier kernel (its
/// scheme deleted) has to be chosen again with the next change.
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
    let delete = json!([{ "op": "delete", "id": own }]);
    let e = order(&f, PERSON, delete).unwrap_err();
    assert_eq!(e["error_id"], "object.referenced", "{e}");
    {
        let mut s = f.state.borrow_mut();
        s.store.objects.remove(&own);
        let c = s.store.objects.get_mut(&c).unwrap();
        c.links.remove(LINK_COLOR_SCHEME);
    }
    let contrast = builtin(&f, "contrast-1");
    let off = unlink(&c, "contrastScheme", &contrast);
    refused(&f, ADMIN, json!([off]), "colorScheme", None);
    passes(&f, ADMIN, json!([off, link(LINK_COLOR_SCHEME, &c, &std1)]));
}

#[test]
fn a_deleted_configuration_makes_room_for_a_new_one() {
    let f = tenant();
    let c = config(&f);
    let std1 = builtin(&f, "standard-1");
    let ops = json!([unlink(&c, "colorScheme", &std1), { "op": "delete", "id": c }]);
    passes(&f, GUARDIAN, ops);
    // a new one is checked as any other
    let sig = builtin(&f, "signal-standard-2");
    let ops = json!([
        { "op": "create", "ref": "c", "room": ROOM_CUSTOM, "types": { "colors:Config": {} } },
        link(LINK_COLOR_SCHEME, "c", &std1),
        link(LINK_SIGNAL, "c", &sig),
    ]);
    let bare = json!([ops[0], ops[2]]);
    refused(&f, GUARDIAN, bare, "colorScheme", None);
    passes(&f, GUARDIAN, ops.clone());
    let new = config(&f);
    assert_ne!(new, c);
    // a second live one is still refused, unless the same order deletes the first
    let e = order(&f, GUARDIAN, ops.clone()).unwrap_err();
    assert_eq!(e["error_id"], "config.exists");
    let mut swap = ops.as_array().unwrap().clone();
    swap.insert(0, json!({ "op": "delete", "id": new }));
    passes(&f, GUARDIAN, json!(swap));
    assert_eq!(f.store().ids_of("colors:Config").len(), 1);
    assert_ne!(config(&f), new);
}

/// `colors:Config` attached to an object that has another type already: an event `create` of that
/// type alone, checked like a new configuration.
#[test]
fn an_attached_configuration_is_checked_as_a_new_one() {
    let f = tenant();
    let old = config(&f);
    f.state.borrow_mut().store.objects.remove(&old);
    let other = f.put(OTHER_CONFIG, ROOM_CUSTOM, json!({}), false);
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

/// The configuration of another module that becomes the module's own brings a `colorScheme` no event of
/// the order names: it counts as new, like every other reference.
#[test]
fn an_attached_configuration_brings_no_broken_scheme() {
    let f = tenant();
    let old = config(&f);
    f.state.borrow_mut().store.objects.remove(&old);
    let other = f.put(OTHER_CONFIG, ROOM_CUSTOM, json!({}), false);
    let own = copy(&f, "office", "own", ROOM_CUSTOM);
    passes(&f, GUARDIAN, json!([link(LINK_COLOR_SCHEME, &other, &own)]));
    let length = f.store().objects[&own].attrs["length"].clone();
    break_scheme(&f, &own, "length", json!(3));
    let sig = builtin(&f, "signal-standard-2");
    let attach = json!({ "op": "attach", "id": other, "type": "colors:Config", "values": {} });
    let ops = json!([attach, link(LINK_SIGNAL, &other, &sig)]);
    let e = unusable(
        &f,
        GUARDIAN,
        ops.clone(),
        "colorScheme",
        &own,
        "colors.length",
    );
    assert_eq!(e["params"]["applied"], Value::Null);
    break_scheme(&f, &own, "length", length);
    passes(&f, GUARDIAN, ops);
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

/// Changes stored values past every hook, frozen or not.
fn break_scheme(f: &Fake, id: &str, name: &str, value: Value) {
    let mut s = f.state.borrow_mut();
    let o = s.store.objects.get_mut(id).unwrap();
    o.attrs.insert(name.into(), value);
}

/// The order is refused with `colors.scheme_unusable` for `target` at `field`.
#[track_caller]
fn unusable(f: &Fake, who: &str, ops: Value, field: &str, target: &str, cause: &str) -> Value {
    let e = order(f, who, ops).expect_err("refused");
    assert_eq!(e["error_id"], "colors.scheme_unusable", "{e}");
    assert_eq!(e["status"], 422);
    assert_eq!(e["params"]["hook"], "colors:checkChoice");
    assert_eq!(e["params"]["field"], field, "{e}");
    assert_eq!(e["params"]["target"], target, "{e}");
    assert_eq!(e["params"]["cause"], cause, "{e}");
    assert!(e["hint"].as_str().unwrap().contains("check"), "{e}");
    e
}

/// A scheme stored with values nobody checked can be moved to `colors`, but no reference can newly name
/// it: `resolve` would fail for everyone who gets it. Once it is put right it can be chosen.
#[test]
fn a_broken_scheme_cannot_be_chosen_for_the_tenant() {
    let f = tenant();
    let own = copy(&f, "office", "own", ROOM_OTHER);
    let signal = copy(&f, "signal-standard", "sig", ROOM_CUSTOM);
    let length = f.store().objects[&own].attrs["length"].clone();
    let surface = f.store().objects[&signal].attrs["surfaceLight"].clone();
    break_scheme(&f, &own, "length", json!(3));
    break_scheme(&f, &signal, "surfaceLight", json!("7"));
    // the move
    let moved = |s: &mut crate::fake::State| {
        s.store.objects.get_mut(&own).unwrap().room = ROOM_CUSTOM.into();
    };
    moved(&mut f.state.borrow_mut());
    let c = config(&f);
    let swap = |reference: &str, end: &str, from: &str, to: &str| {
        json!([unlink(&c, end, &builtin(&f, from)), link(reference, &c, to)])
    };
    let orders = [
        (
            "colorScheme",
            swap(LINK_COLOR_SCHEME, "colorScheme", "standard-1", &own),
        ),
        ("allowed[2]", json!([link(LINK_ALLOWED, &c, &own)])),
        (
            "contrastScheme",
            swap(LINK_CONTRAST, "contrastScheme", "contrast-1", &own),
        ),
        (
            "signal",
            swap(LINK_SIGNAL, "signal", "signal-standard-2", &signal),
        ),
    ];
    let before = f.store().objects[&c].links.clone();
    for (field, ops) in &orders {
        let (target, cause) = match *field {
            "signal" => (&signal, "colors.value_range"),
            _ => (&own, "colors.length"),
        };
        let e = unusable(&f, ADMIN, ops.clone(), field, target, cause);
        assert!(e["params"]["place"].is_string(), "{e}");
    }
    assert_eq!(f.store().objects[&c].links, before);
    crate::run(&f.as_(READER), "resolve", "{}").unwrap();
    // attributes that are no scheme, and a format of a newer module
    break_scheme(&f, &own, "colors", json!("none"));
    unusable(
        &f,
        ADMIN,
        orders[0].1.clone(),
        "colorScheme",
        &own,
        "colors.kernel_answer",
    );
    break_scheme(&f, &own, "format", json!(99));
    unusable(
        &f,
        ADMIN,
        orders[0].1.clone(),
        "colorScheme",
        &own,
        "colors.format",
    );
    // put right
    let good = copy(&f, "office", "good", ROOM_CUSTOM);
    let good = f.store().objects[&good].attrs.clone();
    for name in ["colors", "format"] {
        break_scheme(&f, &own, name, good[name].clone());
    }
    break_scheme(&f, &own, "length", length);
    break_scheme(&f, &signal, "surfaceLight", surface);
    for (_, ops) in orders {
        passes(&f, ADMIN, ops);
    }
    assert_eq!(resolved(&f, READER), own);
}

/// A configuration that names broken schemes already, at every reference: whatever else changes passes,
/// also a list saved as a whole, and each broken scheme can be replaced alone, in any order.
#[test]
fn a_configuration_with_broken_schemes_can_be_changed_and_repaired() {
    let names = ["colorScheme", "allowed", "contrastScheme", "signal"];
    for first in 0..names.len() {
        let f = tenant();
        let c = config(&f);
        let own = copy(&f, "office", "own", ROOM_CUSTOM);
        let signal = copy(&f, "signal-standard", "sig", ROOM_CUSTOM);
        break_scheme(&f, &own, "length", json!(3));
        break_scheme(&f, &signal, "surfaceLight", json!("7"));
        for reference in [LINK_COLOR_SCHEME, LINK_ALLOWED, LINK_CONTRAST] {
            set_config(&f, reference, &[&own]);
        }
        set_config(&f, LINK_SIGNAL, &[&signal]);
        assert!(crate::run(&f.as_(READER), "resolve", "{}").is_err());
        let (duet, vivid) = (builtin(&f, "duet-1"), builtin(&f, "vivid-1"));
        passes(&f, ADMIN, json!([link(LINK_ALLOWED, &c, &duet)]));
        passes(&f, ADMIN, json!([unlink(&c, "allowed", &duet)]));
        let whole = json!([
            unlink(&c, "allowed", &own),
            link(LINK_ALLOWED, &c, &own),
            link(LINK_ALLOWED, &c, &vivid),
        ]);
        passes(&f, ADMIN, whole);
        // a second place for the broken scheme is a new choice
        let again = json!([
            unlink(&c, "colorScheme", &own),
            link(LINK_COLOR_SCHEME, &c, &vivid)
        ]);
        let std1 = builtin(&f, "standard-1");
        let sig = builtin(&f, "signal-standard-2");
        for i in 0..names.len() {
            let ops = match names[(first + i) % names.len()] {
                "colorScheme" => again.clone(),
                "allowed" => json!([unlink(&c, "allowed", &own), link(LINK_ALLOWED, &c, &std1)]),
                "contrastScheme" => json!([
                    unlink(&c, "contrastScheme", &own),
                    link(LINK_CONTRAST, &c, &std1)
                ]),
                _ => json!([unlink(&c, "signal", &signal), link(LINK_SIGNAL, &c, &sig)]),
            };
            passes(&f, ADMIN, ops);
        }
        assert_eq!(resolved(&f, READER), vivid);
        unusable(
            &f,
            ADMIN,
            json!([link(LINK_ALLOWED, &c, &own)]),
            "allowed[2]",
            &own,
            "colors.length",
        );
    }
}

/// For a built-in edition the newest of its family is checked, which is what `resolve` applies: an old
/// one that no longer holds today's rules can be chosen, and one whose newest edition is broken cannot.
#[test]
fn a_built_in_scheme_is_checked_as_its_newest_edition() {
    let f = tenant();
    f.state.borrow_mut().lifecycle = true;
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.12.0", "to": "0.13.0" });
    let package = crate::with_second_standard(colors_logic::builtin());
    f.end(setup::setup(&f, &upgrade, &package)).unwrap();
    f.state.borrow_mut().lifecycle = false;
    let (std1, std2) = (builtin(&f, "standard-1"), builtin(&f, "standard-2"));
    let length = f.store().objects[&std1].attrs["length"].clone();
    let c = config(&f);
    let s = settings(&f, READER);
    set_config(&f, LINK_COLOR_SCHEME, &[&builtin(&f, "office-1")]);
    set_config(&f, LINK_ALLOWED, &[]);
    let allow = json!([link(LINK_ALLOWED, &c, &std1)]);
    break_scheme(&f, &std1, "length", json!(3));
    passes(&f, ADMIN, allow.clone());
    passes(&f, READER, choose(&f, &s, &std1));
    assert_eq!(resolved(&f, READER), std2);
    // the other way round
    break_scheme(&f, &std1, "length", length);
    break_scheme(&f, &std2, "length", json!(3));
    assert!(crate::run(&f.as_(READER), "resolve", "{}").is_err());
    // the answer names the edition at fault beside the one chosen
    let e = unusable(
        &f,
        READER,
        choose(&f, &s, &std1),
        "scheme",
        &std1,
        "colors.length",
    );
    assert_eq!(e["params"]["applied"], std2);
    set_config(&f, LINK_ALLOWED, &[]);
    let e = unusable(
        &f,
        ADMIN,
        allow.clone(),
        "allowed[0]",
        &std1,
        "colors.length",
    );
    assert_eq!(e["params"]["applied"], std2);
    // also one that does not read as a scheme of this version
    break_scheme(&f, &std2, "format", json!(99));
    let e = unusable(&f, ADMIN, allow, "allowed[0]", &std1, "colors.format");
    assert_eq!(e["params"]["applied"], std2);
}

/// `setup` never fails for a built-in scheme `resolve` cannot use: a tenant without a configuration gets
/// one all the same, and the module is not held.
#[test]
fn setup_names_built_in_schemes_unchecked() {
    let f = tenant();
    let old = config(&f);
    f.state.borrow_mut().store.objects.remove(&old);
    for key in ["standard-1", "signal-standard-2", "office-1", "contrast-1"] {
        let name = if key.starts_with("signal") {
            "surfaceLight"
        } else {
            "length"
        };
        break_scheme(&f, &builtin(&f, key), name, json!(7));
    }
    f.state.borrow_mut().lifecycle = true;
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.14.1", "to": "0.15.0" });
    f.end(setup::setup(&f, &upgrade, colors_logic::builtin()))
        .unwrap();
    f.state.borrow_mut().lifecycle = false;
    assert_ne!(config(&f), old);
}

/// A person's choice: an allowed scheme and the default are checked, an old choice is not, and a broken
/// default does not keep anyone from an allowed scheme.
#[test]
fn a_person_chooses_no_broken_scheme() {
    let f = tenant();
    let s = settings(&f, READER);
    let own = copy(&f, "office", "own", ROOM_CUSTOM);
    let duet = builtin(&f, "duet-1");
    set_config(&f, LINK_ALLOWED, &[&own, &duet]);
    break_scheme(&f, &own, "length", json!(3));
    unusable(
        &f,
        READER,
        choose(&f, &s, &own),
        "scheme",
        &own,
        "colors.length",
    );
    assert_eq!(chosen(&f, &s), Vec::<String>::new());
    put_choice(&f, &s, &own);
    put_settings(&f, READER, json!({ "mode": "light" })).unwrap();
    passes(&f, READER, choose(&f, &s, &duet));
    set_config(&f, LINK_COLOR_SCHEME, &[&own]);
    set_config(&f, LINK_ALLOWED, &[&duet]);
    unusable(
        &f,
        READER,
        choose(&f, &s, &own),
        "scheme",
        &own,
        "colors.length",
    );
    passes(&f, READER, json!([unlink(&s, "scheme", &duet)]));
    passes(&f, READER, choose(&f, &s, &duet));
    assert_eq!(resolved(&f, READER), duet);
}

/// Who may not read the values of the scheme, or only a part of them, is told the reference and the id the
/// order named, nothing about what is stored. An error that is not about the scheme stays as it is.
#[test]
fn a_refusal_names_the_cause_only_to_who_reads_the_scheme() {
    use crate::{choice::usable, read::stored};
    let f = tenant();
    let own = copy(&f, "office", "own", ROOM_OTHER);
    break_scheme(&f, &own, "length", json!(3));
    let refusal = |who: &str| {
        let scheme = stored(&f.as_(GUARDIAN), &own, "scheme");
        let e = usable(&f.as_(who), "scheme", &own, scheme).unwrap_err();
        serde_json::from_str::<Value>(&e).unwrap()["params"].clone()
    };
    let told = json!({ "field": "scheme", "target": own });
    assert_eq!(refusal(OUTSIDER), told);
    let reads = |types: &[&str]| {
        let right = Right::new(&["read"], types, ROOM_OTHER);
        f.state.borrow_mut().extra_rights = vec![(OUTSIDER.into(), right)];
    };
    for part in ["colors:Scheme", "colors:BaseScheme"] {
        reads(&[part]);
        assert!(f.as_(OUTSIDER).get(&own).is_ok());
        assert_eq!(refusal(OUTSIDER), told, "{part}");
    }
    let mut all = told;
    all["cause"] = json!("colors.length");
    all["place"] = json!("length");
    assert_eq!(refusal(GUARDIAN), all);
    reads(&["colors:Scheme", "colors:BaseScheme"]);
    assert_eq!(refusal(OUTSIDER), all);
    let down = json!({ "error_id": "store.unavailable" }).to_string();
    let e = usable(&f.as_(GUARDIAN), "scheme", &own, Err(down.clone()));
    assert_eq!(e, Err(down));
}

/// What the check of the values costs: nothing per custom scheme, whose view the check of the kind has
/// read already; for built-in ones the room, one query and what tells the editions, once per run.
#[test]
fn the_values_of_many_new_schemes_cost_no_reads() {
    let f = tenant();
    let c = config(&f);
    let own: Vec<String> = (0..600)
        .map(|i| copy(&f, "vivid", &format!("own-{i}"), ROOM_CUSTOM))
        .collect();
    let cost = |ops: Value| {
        quiet(&f);
        passes(&f, ADMIN, ops);
        let mut n = std::collections::BTreeMap::new();
        for c in &f.state.borrow().hook_calls {
            *n.entry(c.function).or_insert(0) += 1;
        }
        n
    };
    let links: Vec<Value> = own.iter().map(|x| link(LINK_ALLOWED, &c, x)).collect();
    let reads = |n: &std::collections::BTreeMap<&'static str, i32>| {
        ["get", "query", "ends", "rooms", "may"].map(|f| n.get(f).copied().unwrap_or(0))
    };
    // two of the three `get` are those at the end of the transaction
    assert_eq!(reads(&cost(json!(links))), [3, 3, 3, 0, 0]);
    let keys = ["duet-1", "vivid-1"];
    let links = keys.map(|key| link(LINK_ALLOWED, &c, &builtin(&f, key)));
    assert_eq!(reads(&cost(json!(links))), [3, 4, 3, 1, 2]);
    let off = keys.map(|key| unlink(&c, "allowed", &builtin(&f, key)));
    assert_eq!(reads(&cost(json!(off)))[3..], [0, 0]);
}

/// The default stays a base scheme: it neither becomes a signal scheme nor stops being a scheme
/// while a configuration names it, although the kernel would let `colorScheme` go on naming it.
#[test]
fn a_default_keeps_its_type() {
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
    let fixed = |who: &str, ops: &Value, field: &str, target: &str| {
        let e = order(&f, who, ops.clone()).unwrap_err();
        assert_eq!(e["error_id"], "colors.kind_fixed", "{e}");
        assert_eq!(e["params"]["field"], field, "{e}");
        assert_eq!(e["params"]["target"], target, "{e}");
        assert_eq!(e["params"]["hook"], "colors:validate");
    };
    // the hook answers before the kernel's check of the typed references, and without them too
    fixed(PERSON, &turn, "type", &own);
    passes(&f, ADMIN, json!([unlink(&c, "allowed", &own)]));
    fixed(PERSON, &turn, "type", &own);

    // the scheme type off, another type left: a configuration of any module holds it
    let other = f.put(OTHER_CONFIG, ROOM_OTHER, json!({}), false);
    f.put_link(LINK_COLOR_SCHEME, &other, &own);
    let foreign = json!({ "op": "attach", "id": own, "type": "colors:Logo", "values": {} });
    let host = copy(&f, "office", "host", ROOM_CUSTOM);
    let logo_of = link("colors:Logo.scheme", &own, &host);
    let off = json!({ "op": "detach", "id": own, "type": "colors:BaseScheme" });
    let away = |config: &str| unlink(config, "colorScheme", &own);
    let new = |config: &str| link(LINK_COLOR_SCHEME, config, &std1);
    let e = order(&f, GUARDIAN, json!([foreign, logo_of, off])).unwrap_err();
    assert_eq!(e["error_id"], "colors.kind_fixed", "{e}");
    assert_eq!(e["params"]["field"], "colorScheme");
    let named = [&c, &other].map(|x| json!(x));
    assert!(named.contains(&e["params"]["target"]), "{e}");
    // one configuration left, then none; the change of the configurations comes first
    let ops = json!([away(&c), new(&c), foreign, off]);
    fixed(GUARDIAN, &ops, "colorScheme", &other);
    passes(
        &f,
        GUARDIAN,
        json!([away(&c), new(&c), away(&other), new(&other)]),
    );
    let png = crate::fake::base64_encode(&colors_logic::rules::PNG_SIGNATURE);
    let content = json!({ "op": "content", "id": own, "mediaType": "image/png", "base64": png });
    passes(&f, GUARDIAN, json!([foreign, logo_of, content, off]));
    assert_eq!(f.store().objects[&own].types(), ["colors:Logo"]);
}

/// An order that ends the reference, changes the kind over a state with a logo type only, and names
/// the same object again: the new reference is checked at the end of the order, whether the object
/// is a signal scheme then or no scheme at all.
#[test]
fn a_default_named_again_after_it_lost_its_kind_is_refused() {
    let f = tenant();
    let c = config(&f);
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    let std1 = builtin(&f, "standard-1");
    let choose = json!([
        unlink(&c, "colorScheme", &std1),
        link(LINK_COLOR_SCHEME, &c, &own)
    ]);
    passes(&f, ADMIN, choose);
    let host = copy(&f, "office", "host", ROOM_CUSTOM);
    let png = crate::fake::base64_encode(&colors_logic::rules::PNG_SIGNATURE);
    let signal = colors_logic::builtin_family("signal-standard").unwrap();
    let signal =
        colors_logic::rules::clone_scheme(&signal, "x", "turned", Some("turned"), &[]).unwrap();
    let (ty, values) = setup::attributes(&signal);
    let off = [
        unlink(&c, "colorScheme", &own),
        json!({ "op": "attach", "id": own, "type": "colors:Logo", "values": {} }),
        link("colors:Logo.scheme", &own, &host),
        json!({ "op": "content", "id": own, "mediaType": "image/png", "base64": png }),
        json!({ "op": "detach", "id": own, "type": "colors:BaseScheme" }),
    ];
    let turned = json!({ "op": "attach", "id": own, "type": ty, "values": values });
    for turn in [vec![], vec![turned]] {
        let chain = |last: &str| {
            let mut ops = off.to_vec();
            ops.extend(turn.clone());
            ops.push(link(LINK_COLOR_SCHEME, &c, last));
            json!(ops)
        };
        refused(&f, GUARDIAN, chain(&own), "colorScheme", Some(&own));
        // nothing of the order stays
        assert_eq!(f.store().objects[&own].types(), ["colors:BaseScheme"]);
        assert_eq!(
            f.store().objects[&c].links[LINK_COLOR_SCHEME],
            [own.as_str()]
        );
        // only the last reference is at fault: with a base scheme there the order passes
        let before = f.store().clone();
        passes(&f, GUARDIAN, chain(&std1));
        f.state.borrow_mut().store = before;
    }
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

/// The order is refused by the hook because a configuration would come into being outside `colors`.
#[track_caller]
fn refused_room(f: &Fake, who: &str, ops: Value, target: Option<&str>) {
    let before = f.store().objects.len();
    let e = order(f, who, ops).expect_err("refused");
    assert_eq!(e["error_id"], "colors.config_room", "{e}");
    assert_eq!(e["status"], 422);
    assert_eq!(e["params"]["hook"], "colors:checkChoice");
    assert_eq!(e["params"]["field"], Value::Null, "{e}");
    match target {
        Some(t) => assert_eq!(e["params"]["target"], t),
        None => assert!(e["params"]["target"].is_string()),
    }
    assert!(e["hint"].as_str().unwrap().contains("room colors"));
    assert_eq!(f.store().objects.len(), before);
}

/// The links a configuration needs, from `c`.
fn needed(f: &Fake, c: &str) -> [Value; 2] {
    [
        link(LINK_COLOR_SCHEME, c, &builtin(f, "standard-1")),
        link(LINK_SIGNAL, c, &builtin(f, "signal-standard-2")),
    ]
}

/// A configuration is created in the room `colors` only: in any other room the module would not find
/// it, whether its system account sees the kernel's part there, or nothing, or the writer neither.
#[test]
fn a_configuration_comes_into_being_only_in_the_room_colors() {
    let f = tenant();
    let old = config(&f);
    f.state.borrow_mut().store.objects.remove(&old);
    let park = personal_room(READER);
    // `create` alone: the writer reads nothing of what it made; links would need more
    let rights =
        |arts: &[&str], room: &str| Right::new(arts, &["colors:Config", MODULE_CONFIG], room);
    let create = |room: &str| {
        let [default, signal] = needed(&f, "c");
        json!([
            { "op": "create", "ref": "c", "room": room, "types": { "colors:Config": {} } },
            default,
            signal,
        ])
    };
    for room in [ROOM_OTHER, ROOM_BUILTIN] {
        refused_room(&f, GUARDIAN, create(room), None);
    }
    f.state.borrow_mut().extra_rights =
        vec![(OUTSIDER.into(), rights(&["create", "read", "write"], &park))];
    let bare = |room: &str| json!([create(room)[0]]);
    refused_room(&f, OUTSIDER, bare(&park), None);
    for room in [ROOM_OTHER, park.as_str()] {
        f.state.borrow_mut().extra_rights = vec![(OUTSIDER.into(), rights(&["create"], room))];
        refused_room(&f, OUTSIDER, bare(room), None);
    }
    passes(&f, GUARDIAN, create(ROOM_CUSTOM));
    assert_eq!(f.store().objects[&config(&f)].room, ROOM_CUSTOM);
}

/// The type attached to an object elsewhere is refused the same way, before its schemes are looked at.
#[test]
fn a_configuration_is_not_attached_outside_the_room_colors() {
    let f = tenant();
    let old = config(&f);
    f.state.borrow_mut().store.objects.remove(&old);
    let other = f.put(OTHER_CONFIG, ROOM_OTHER, json!({}), false);
    let attach = json!({ "op": "attach", "id": other, "type": "colors:Config", "values": {} });
    refused_room(&f, GUARDIAN, json!([attach]), Some(&other));
    let [default, signal] = needed(&f, &other);
    let ops = json!([attach, default, signal]);
    refused_room(&f, GUARDIAN, ops.clone(), Some(&other));
    // moved into the room first, it becomes the configuration
    let move_to = |room: &str| {
        let mut s = f.state.borrow_mut();
        s.store.objects.get_mut(&other).unwrap().room = room.into();
    };
    move_to(ROOM_CUSTOM);
    passes(&f, GUARDIAN, ops);
}

/// A configuration that lies elsewhere already can be changed, put right, taken apart and deleted.
#[test]
fn a_configuration_in_another_room_can_be_put_right() {
    let f = tenant();
    let c = config(&f);
    let moved = |f: &Fake| {
        let mut s = f.state.borrow_mut();
        s.store.objects.get_mut(&c).unwrap().room = ROOM_OTHER.into();
    };
    moved(&f);
    let office = builtin(&f, "office-1");
    let std1 = builtin(&f, "standard-1");
    let swap = [
        unlink(&c, "colorScheme", &std1),
        link(LINK_COLOR_SCHEME, &c, &office),
    ];
    passes(&f, GUARDIAN, json!(swap));
    passes(&f, GUARDIAN, json!([unlink(&c, "allowed", &office)]));
    let before = f.store().clone();
    passes(&f, GUARDIAN, json!([{ "op": "delete", "id": c }]));
    f.state.borrow_mut().store = before;
    // the type of another module on it, and its own taken off
    let detach = json!({ "op": "detach", "id": c, "type": "colors:Config" });
    let types = json!({ "op": "attach", "id": c, "type": OTHER_CONFIG, "values": {} });
    let signal = f.store().objects[&c].links[LINK_SIGNAL][0].clone();
    let contrast = f.store().objects[&c].links[LINK_CONTRAST][0].clone();
    let allowed = f.store().objects[&c].links[LINK_ALLOWED].clone();
    let mut ops = vec![types, unlink(&c, "signal", &signal)];
    ops.push(unlink(&c, "contrastScheme", &contrast));
    ops.extend(allowed.iter().map(|a| unlink(&c, "allowed", a)));
    ops.push(detach);
    passes(&f, GUARDIAN, json!(ops));
    assert!(f.store().ids_of("colors:Config").is_empty());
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
            // the base schemes, whether the signal scheme is one too, and the signal scheme
            (CARRIER, "query"),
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
    // nothing at the end of the transaction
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

const LINK_CHOSEN: &str = "colors:Settings.scheme";

/// What PUT /v1/settings/colors does: one order of the person that creates the settings or updates
/// them. It names attributes only, never the scheme.
fn put_settings(f: &Fake, who: &str, values: Value) -> Result<Value, Value> {
    let op = match settings_of(f, who) {
        Some(id) => json!({ "op": "update", "id": id, "types": { "colors:Settings": values } }),
        None => json!({
            "op": "create", "ref": "settings", "room": personal_room(who),
            "types": { "colors:Settings": values },
        }),
    };
    order(f, who, json!([op]))
}

fn settings_of(f: &Fake, who: &str) -> Option<String> {
    let store = f.store();
    let mut ids = store.ids_of("colors:Settings").into_iter();
    ids.find(|id| store.objects[id].room == personal_room(who))
}

/// The settings of `who`, first written without a scheme.
fn settings(f: &Fake, who: &str) -> String {
    put_settings(f, who, json!({ "mode": "dark" })).unwrap();
    quiet(f);
    settings_of(f, who).unwrap()
}

/// The operations that make `to` the choice in the settings `s`, whatever it was.
fn choose(f: &Fake, s: &str, to: &str) -> Value {
    let mut ops: Vec<Value> = chosen(f, s)
        .iter()
        .map(|old| unlink(s, "scheme", old))
        .collect();
    ops.push(link(LINK_CHOSEN, s, to));
    Value::Array(ops)
}

fn chosen(f: &Fake, s: &str) -> Vec<String> {
    let store = f.store();
    let links = store.objects[s].links.get(LINK_CHOSEN);
    links.cloned().unwrap_or_default()
}

/// Stores a choice past the hook, as one that was allowed when it was made.
fn put_choice(f: &Fake, s: &str, to: &str) {
    let mut st = f.state.borrow_mut();
    let o = st.store.objects.get_mut(s).unwrap();
    o.links.insert(LINK_CHOSEN.into(), vec![to.into()]);
}

fn set_config(f: &Fake, reference: &str, to: &[&str]) {
    let c = config(f);
    let mut st = f.state.borrow_mut();
    let o = st.store.objects.get_mut(&c).unwrap();
    let to = to.iter().map(|t| t.to_string()).collect();
    o.links.insert(reference.into(), to);
}

/// The base scheme `resolve` gives `who`.
fn resolved(f: &Fake, who: &str) -> String {
    let out = crate::run(&f.as_(who), "resolve", "{}").unwrap();
    let out: Value = serde_json::from_str(&out).unwrap();
    out["base"]["id"].as_str().unwrap().to_string()
}

/// The choice is refused with `colors.not_allowed`, naming `target`, and nothing is stored.
#[track_caller]
fn not_allowed(f: &Fake, who: &str, s: &str, to: &str, target: Option<&str>) {
    let before = chosen(f, s);
    let e = order(f, who, choose(f, s, to)).expect_err("refused");
    let mut params = json!({ "field": "scheme", "hook": "colors:checkChoice" });
    if let Some(t) = target {
        params["target"] = json!(t);
    }
    assert_eq!(
        e,
        json!({
            "error_id": "colors.not_allowed",
            "description": crate::error::text("error-not-allowed").unwrap(),
            "hint": "choose the default scheme or one of the allowed schemes",
            "params": params,
            "status": 422,
        })
    );
    assert_eq!(chosen(f, s), before);
}

/// The default and the allowed schemes, nothing else; a contrast scheme is no choice by itself.
#[test]
fn a_person_chooses_the_default_or_an_allowed_scheme() {
    let f = tenant();
    let s = settings(&f, READER);
    let std1 = builtin(&f, "standard-1");
    let (office, contrast) = (builtin(&f, "office-1"), builtin(&f, "contrast-1"));
    for x in [&office, &std1, &contrast] {
        quiet(&f);
        passes(&f, READER, choose(&f, &s, x));
        assert_eq!(hook_runs(&f), 1);
        assert_eq!(chosen(&f, &s), [x.as_str()]);
        assert_eq!(resolved(&f, READER), *x);
    }
    for key in ["duet-1", "vivid-1", "rubric-1"] {
        not_allowed(&f, READER, &s, &builtin(&f, key), Some(&std1));
    }
    // a custom scheme, until the tenant allows it
    let own = copy(&f, "office", "own", ROOM_CUSTOM);
    not_allowed(&f, READER, &s, &own, Some(&std1));
    passes(&f, ADMIN, json!([link(LINK_ALLOWED, &config(&f), &own)]));
    passes(&f, READER, choose(&f, &s, &own));
    assert_eq!(resolved(&f, READER), own);
    // high contrast reaches the contrast scheme, the choice does not
    set_config(&f, LINK_ALLOWED, &[&office]);
    not_allowed(&f, READER, &s, &contrast, Some(&std1));
    // the default is a custom scheme and stands in no list
    set_config(&f, LINK_COLOR_SCHEME, &[&own]);
    passes(&f, READER, choose(&f, &s, &office));
    passes(&f, READER, choose(&f, &s, &own));
    not_allowed(&f, READER, &s, &std1, Some(&own));
    // a signal scheme never reaches the hook
    let sig = builtin(&f, "signal-standard-2");
    let e = order(&f, READER, json!([link(LINK_CHOSEN, &s, &sig)])).unwrap_err();
    assert_eq!(e["error_id"], "reference.wrong_type");
}

/// The hook accepts exactly what `resolve` would apply, for every base scheme and several states of
/// the configuration.
#[test]
fn what_can_be_chosen_is_what_resolve_applies() {
    let f = tenant();
    let s = settings(&f, READER);
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    let far = copy(&f, "vivid", "far", ROOM_OTHER);
    let sig = builtin(&f, "signal-standard-2");
    let keys = ["office-1", "contrast-1", "duet-1", "vivid-1", "rubric-1"];
    let mut schemes = vec![own.clone(), builtin(&f, "standard-1")];
    schemes.extend(keys.map(|k| builtin(&f, k)));
    let (office, duet) = (schemes[2].clone(), schemes[4].clone());
    let states: [(&[&str], &[&str]); 6] = [
        (&[&own], &[&office, &duet]),
        (&[&duet], &[]),
        // a default that ended, is out of reach, or is no base scheme
        (&[], &[&own, &office]),
        (&[&far], &[&own]),
        (&[&sig], &[&own]),
        // an entry out of reach
        (&[&office], &[&far, &duet]),
    ];
    let mut accepted = 0;
    for (default, allowed) in states {
        set_config(&f, LINK_COLOR_SCHEME, default);
        set_config(&f, LINK_ALLOWED, allowed);
        for x in &schemes {
            put_choice(&f, &s, x);
            let applies = resolved(&f, READER) == *x;
            f.state
                .borrow_mut()
                .store
                .objects
                .get_mut(&s)
                .unwrap()
                .links
                .clear();
            let saved = order(&f, READER, choose(&f, &s, x)).is_ok();
            assert_eq!(saved, applies, "{x} with {default:?} and {allowed:?}");
            accepted += usize::from(saved);
        }
    }
    assert_eq!(accepted, 3 + 1 + 3 + 2 + 2 + 2);
}

/// Built-in schemes are compared by their family, in both directions; a custom scheme that names the
/// family is none of its editions.
#[test]
fn an_edition_stands_for_its_family() {
    let f = tenant();
    let s = settings(&f, READER);
    f.state.borrow_mut().lifecycle = true;
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.12.0", "to": "0.13.0" });
    let package = crate::with_second_standard(colors_logic::builtin());
    f.end(setup::setup(&f, &upgrade, &package)).unwrap();
    f.state.borrow_mut().lifecycle = false;
    let (std1, std2) = (builtin(&f, "standard-1"), builtin(&f, "standard-2"));
    let office = builtin(&f, "office-1");
    // the default names the first edition: both can be chosen
    passes(&f, READER, choose(&f, &s, &std2));
    passes(&f, READER, choose(&f, &s, &std1));
    // the target of a refusal is the edition that applies
    not_allowed(&f, READER, &s, &builtin(&f, "duet-1"), Some(&std2));
    set_config(&f, LINK_COLOR_SCHEME, &[&office]);
    for (allowed, choice) in [(&std1, &std2), (&std2, &std1), (&std1, &std1)] {
        set_config(&f, LINK_ALLOWED, &[allowed]);
        passes(&f, READER, choose(&f, &s, choice));
        assert_eq!(resolved(&f, READER), std2);
    }
    let own = copy(&f, "standard", "own", ROOM_CUSTOM);
    not_allowed(&f, READER, &s, &own, Some(&office));
    // beyond what a view names
    for i in 0..=REFS_PER_END {
        let x = copy(&f, "vivid", &format!("own-{i}"), ROOM_CUSTOM);
        f.put_link(LINK_ALLOWED, &config(&f), &x);
    }
    set_config_last(&f, &std1);
    passes(&f, READER, choose(&f, &s, &std2));
}

/// Moves `scheme` to the end of the allowed schemes.
fn set_config_last(f: &Fake, scheme: &str) {
    let c = config(f);
    let mut st = f.state.borrow_mut();
    let links = &mut st.store.objects.get_mut(&c).unwrap().links;
    let allowed = links.get_mut(LINK_ALLOWED).unwrap();
    allowed.retain(|t| t != scheme);
    allowed.push(scheme.into());
}

/// Without a configuration only the default that then applies, the newest `standard`; with a default
/// that ended that one and the allowed schemes.
#[test]
fn without_a_default_the_newest_standard_can_be_chosen() {
    let f = tenant();
    let s = settings(&f, READER);
    let (std1, office) = (builtin(&f, "standard-1"), builtin(&f, "office-1"));
    let duet = builtin(&f, "duet-1");
    set_config(&f, LINK_COLOR_SCHEME, &[]);
    passes(&f, READER, choose(&f, &s, &std1));
    passes(&f, READER, choose(&f, &s, &office));
    assert_eq!(resolved(&f, READER), office);
    not_allowed(&f, READER, &s, &duet, Some(&std1));
    let c = config(&f);
    f.state.borrow_mut().store.objects.remove(&c);
    not_allowed(&f, READER, &s, &duet, Some(&std1));
    put_choice(&f, &s, &duet);
    not_allowed(&f, READER, &s, &office, Some(&std1));
    passes(&f, READER, choose(&f, &s, &std1));
}

/// Long lists: the last of 603 entries is found, a scheme that is not among them refused after the
/// pages `resolve` reads too; a withdrawn permission counts at once.
#[test]
fn a_long_list_is_read_as_resolve_reads_it() {
    let f = tenant();
    let s = settings(&f, READER);
    let c = config(&f);
    let std1 = builtin(&f, "standard-1");
    let all: Vec<String> = (0..601)
        .map(|i| copy(&f, "vivid", &format!("own-{i}"), ROOM_CUSTOM))
        .collect();
    for x in &all {
        f.put_link(LINK_ALLOWED, &c, x);
    }
    let pages = |f: &Fake| -> Vec<String> {
        let calls = f.state.borrow().hook_calls.clone();
        let ends = calls.into_iter().filter(|x| x.function == "ends");
        ends.map(|x| {
            assert_eq!(x.who, CARRIER);
            let rest = x.arg.strip_prefix(&format!("{c} allowed "));
            rest.expect("the configuration").to_string()
        })
        .collect()
    };
    for (entry, asked) in [
        (99, vec![]),
        (100, vec!["100 500"]),
        (602, vec!["100 500", "600 500"]),
    ] {
        quiet(&f);
        passes(&f, READER, choose(&f, &s, &all[entry - 2]));
        assert_eq!(pages(&f), asked, "entry {entry}");
    }
    let other = copy(&f, "vivid", "other", ROOM_CUSTOM);
    quiet(&f);
    not_allowed(&f, READER, &s, &other, Some(&std1));
    assert_eq!(pages(&f), ["100 500", "600 500", "1100 500"]);
    let office = builtin(&f, "office-1");
    passes(&f, READER, choose(&f, &s, &office));
    passes(&f, READER, choose(&f, &s, &std1));
    passes(&f, ADMIN, json!([unlink(&c, "allowed", &office)]));
    not_allowed(&f, READER, &s, &office, Some(&std1));
}

/// Entries past the search count as not allowed, as in `resolve`: too far back in the list, or
/// behind a whole page the system account cannot read.
#[test]
fn a_scheme_past_the_end_of_the_search_is_refused() {
    let f = tenant();
    let s = settings(&f, READER);
    let std1 = builtin(&f, "standard-1");
    let filler = copy(&f, "vivid", "filler", ROOM_CUSTOM);
    let last = copy(&f, "vivid", "last", ROOM_CUSTOM);
    // the search starts after the entries the view names
    let most = REFS_PER_END + (ALLOWED_PAGES * setup::PAGE) as usize;
    let mut links = vec![filler.as_str(); most - 1];
    links.push(&last);
    set_config(&f, LINK_ALLOWED, &links);
    passes(&f, READER, choose(&f, &s, &last));
    links.insert(0, &filler);
    set_config(&f, LINK_ALLOWED, &links);
    assert_eq!(resolved(&f, READER), std1);
    not_allowed(&f, READER, &s, &last, Some(&std1));
    let far = copy(&f, "vivid", "far", ROOM_OTHER);
    for (unreadable, found) in [(499, true), (500, false)] {
        let mut links = vec![far.as_str(); unreadable];
        links.push(&last);
        set_config(&f, LINK_ALLOWED, &links);
        assert_eq!(resolved(&f, READER) == last, found);
        if found {
            passes(&f, READER, choose(&f, &s, &last));
        } else {
            not_allowed(&f, READER, &s, &last, Some(&std1));
        }
    }
}

/// Only a new choice is checked: with an old one that is no longer allowed, every other setting can
/// be changed and the choice ended, without a run of the hook.
#[test]
fn an_old_choice_never_stands_in_the_way() {
    let f = tenant();
    // the first write of the settings, and one with nothing chosen
    put_settings(&f, READER, json!({ "highContrast": true })).unwrap();
    let s = settings_of(&f, READER).unwrap();
    put_settings(&f, READER, json!({ "highContrast": null })).unwrap();
    let duet = builtin(&f, "duet-1");
    put_choice(&f, &s, &duet);
    for values in [
        json!({ "mode": "light" }),
        json!({ "highContrast": true }),
        json!({ "mode": null, "highContrast": false }),
        json!({}),
    ] {
        put_settings(&f, READER, values).unwrap();
    }
    assert_eq!(chosen(&f, &s), [duet.as_str()]);
    // the same through an order, and the choice ended by its end or by the id of the link
    let mode =
        json!({ "op": "update", "id": s, "types": { "colors:Settings": { "mode": "dark" } } });
    passes(&f, READER, json!([mode, unlink(&s, "scheme", &duet)]));
    put_choice(&f, &s, &duet);
    let by_id = json!({ "op": "unlink", "reference": LINK_CHOSEN, "id": link_id(&s, &duet) });
    passes(&f, READER, json!([by_id]));
    assert_eq!(chosen(&f, &s), Vec::<String>::new());
    assert_eq!(hook_runs(&f), 0);
    assert!(f.state.borrow().hook_calls.is_empty());
    // from the old choice to an allowed one; the old one again is a new choice
    put_choice(&f, &s, &duet);
    let std1 = builtin(&f, "standard-1");
    not_allowed(&f, READER, &s, &duet, Some(&std1));
    passes(&f, READER, choose(&f, &s, &builtin(&f, "office-1")));
}

/// The end state of the order counts: a scheme linked and taken off again, a list the same order
/// changes, and a change of mode together with a choice.
#[test]
fn a_choice_is_checked_on_the_end_state() {
    let f = tenant();
    let s = settings(&f, READER);
    let duet = builtin(&f, "duet-1");
    let office = builtin(&f, "office-1");
    let (on, off) = (link(LINK_CHOSEN, &s, &duet), unlink(&s, "scheme", &duet));
    passes(&f, READER, json!([on, off]));
    // gone again: the hook read the settings and nothing else
    let calls = f.state.borrow().hook_calls.clone();
    let made: Vec<(&str, &str)> = calls.iter().map(|c| (c.who.as_str(), c.function)).collect();
    assert_eq!(made, [(READER, "get")]);
    passes(&f, READER, json!([on, off, link(LINK_CHOSEN, &s, &office)]));
    passes(&f, READER, json!([unlink(&s, "scheme", &office)]));
    // the whole order is taken back, the mode with it
    let mode =
        json!({ "op": "update", "id": s, "types": { "colors:Settings": { "mode": "light" } } });
    let e = order(&f, READER, json!([mode, on])).unwrap_err();
    assert_eq!(e["error_id"], "colors.not_allowed");
    assert_eq!(f.store().objects[&s].attrs["mode"], "dark");
    // an administrator allows a scheme and chooses it, or withdraws the one chosen
    let mine = settings(&f, ADMIN);
    let c = config(&f);
    let (allow, choice) = (
        link(LINK_ALLOWED, &c, &duet),
        link(LINK_CHOSEN, &mine, &duet),
    );
    passes(&f, ADMIN, json!([choice, allow]));
    let withdrawn = json!([
        unlink(&mine, "scheme", &duet),
        link(LINK_CHOSEN, &mine, &office),
        unlink(&c, "allowed", &office),
    ]);
    let e = order(&f, ADMIN, withdrawn).unwrap_err();
    assert_eq!(e["error_id"], "colors.not_allowed");
    // two choices: both are checked, and the kernel takes one only
    let two = json!([link(LINK_CHOSEN, &s, &office), link(LINK_CHOSEN, &s, &duet)]);
    let e = order(&f, READER, two).unwrap_err();
    assert_eq!(
        e["params"]["violations"],
        json!([{
            "error_id": "cardinality.violated", "object": s, "end": "scheme",
            "reference": LINK_CHOSEN, "count": 2, "min": 0, "max": 1,
        }])
    );
    // a scheme deleted in the same order is no choice at the end: the hook, which refuses this one as
    // long as it is there, passes, and the link has ended with the scheme
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    let mine = settings(&f, PERSON);
    let (choice, delete) = (
        link(LINK_CHOSEN, &mine, &own),
        json!({ "op": "delete", "id": own }),
    );
    let e = order(&f, PERSON, json!([choice])).unwrap_err();
    assert_eq!(e["error_id"], "colors.not_allowed", "{e}");
    // the link has ended by then: no link to take off after the delete
    let ended = unlink(&mine, "scheme", &own);
    let e = order(&f, PERSON, json!([choice, delete, ended])).unwrap_err();
    assert_eq!(e["error_id"], "reference.not_found", "{e}");
    passes(&f, PERSON, json!([choice, delete]));
    assert_eq!(chosen(&f, &mine), Vec::<String>::new());
}

/// The choice of a person does not keep a scheme from being deleted by someone who cannot read their
/// settings: it ends with the scheme, the mode stays, and the default applies again.
#[test]
fn a_choice_ends_with_its_scheme() {
    let f = tenant();
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    let c = config(&f);
    passes(&f, ADMIN, json!([link(LINK_ALLOWED, &c, &own)]));
    let s = settings(&f, READER);
    let mode =
        json!({ "op": "update", "id": s, "types": { "colors:Settings": { "mode": "dark" } } });
    passes(&f, READER, json!([mode, link(LINK_CHOSEN, &s, &own)]));
    let delete = json!({ "op": "delete", "id": own });
    // the configuration still protects it, and is the only one named
    let e = order(&f, ADMIN, json!([delete])).unwrap_err();
    assert_eq!(e["error_id"], "object.referenced", "{e}");
    let blocker =
        json!({ "object": c, "type": "colors:Config", "field": "allowed", "target": own });
    assert_eq!(e["params"]["blockers"], json!([blocker]));
    assert_eq!(chosen(&f, &s), [own.as_str()]);
    passes(&f, ADMIN, json!([unlink(&c, "allowed", &own)]));
    let before = f.store().objects[&s].version;
    quiet(&f);
    passes(&f, PERSON, json!([delete]));
    // no hook ran on the settings
    let calls = f.state.borrow().hook_calls.clone();
    assert!(!calls.iter().any(|c| c.arg == s), "{calls:?}");
    let store = f.store();
    assert!(!store.objects.contains_key(&own) && store.objects[&s].version > before);
    assert_eq!(store.objects[&s].attrs["mode"], "dark");
    assert_eq!(chosen(&f, &s), Vec::<String>::new());
    let seen = f.as_(READER);
    let r = crate::run(&seen, "resolve", "{}").unwrap();
    let r: Value = serde_json::from_str(&r).unwrap();
    assert_eq!(r["base"]["key"], "standard-1", "{r}");
}

/// A scheme the configuration names is replaced and deleted in one order, the delete first or last. A
/// new default beside the old one does not end the old link.
#[test]
fn a_named_scheme_is_replaced_and_deleted_in_one_order() {
    for first in [true, false] {
        let f = tenant();
        let c = config(&f);
        let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
        let std1 = builtin(&f, "standard-1");
        let to_own = [
            unlink(&c, "colorScheme", &std1),
            link(LINK_COLOR_SCHEME, &c, &own),
        ];
        passes(&f, ADMIN, json!(to_own));
        let delete = json!({ "op": "delete", "id": own });
        let new = link(LINK_COLOR_SCHEME, &c, &std1);
        let e = order(&f, ADMIN, json!([delete, new])).unwrap_err();
        assert_eq!(e["error_id"], "object.referenced", "{e}");
        let mut ops = vec![unlink(&c, "colorScheme", &own), new];
        ops.insert(if first { 0 } else { 2 }, delete);
        passes(&f, ADMIN, json!(ops));
        assert!(!f.store().objects.contains_key(&own));
    }
}

/// The settings are read as the person, whose room the system account does not reach, and the
/// tenant's choice as the system account.
#[test]
fn the_hook_reads_the_settings_as_the_person() {
    let f = tenant();
    let s = settings(&f, READER);
    assert!(f.as_(CARRIER).get(&s).is_err());
    let office = builtin(&f, "office-1");
    passes(&f, READER, choose(&f, &s, &office));
    let calls = f.state.borrow().hook_calls.clone();
    let of = |who: &str| -> Vec<&str> {
        let made = calls.iter().filter(|c| c.who == who);
        made.map(|c| c.function).collect()
    };
    assert_eq!(of(READER), ["get", "impersonate"]);
    assert!(calls.iter().all(|c| c.who == READER || c.who == CARRIER));
    assert!(!calls.iter().any(|c| c.who == CARRIER && c.arg == s));
    assert!(!calls.iter().any(|c| c.function == "order"));
    // what a choice costs: an allowed scheme, the default, a refused one
    assert_eq!(calls.len(), 10);
    let mut costs = Vec::new();
    for key in ["standard-1", "duet-1"] {
        quiet(&f);
        let _ = order(&f, READER, choose(&f, &s, &builtin(&f, key)));
        let calls = f.state.borrow().hook_calls.clone();
        costs.push(calls.iter().map(|c| c.function).collect::<Vec<_>>());
    }
    let common = [
        "get",
        "impersonate",
        "rooms",
        "me",
        "query",
        "get",
        "may",
        "query",
    ];
    assert_eq!(
        costs,
        [common.to_vec(), [&common[..], &["may", "get"]].concat()]
    );
    passes(&f, READER, choose(&f, &s, &office));
    // to everybody else they are not there
    for who in [ADMIN, GUARDIAN, CARRIER] {
        let by_id = json!({ "op": "unlink", "reference": LINK_CHOSEN, "id": link_id(&s, &office) });
        let on = link(LINK_CHOSEN, &s, &office);
        for op in [unlink(&s, "scheme", &office), by_id, on] {
            let e = order(&f, who, json!([op])).unwrap_err();
            assert_eq!(e["error_id"], "object.not_found", "{who}");
            assert_eq!(e["status"], 404);
        }
    }
}

/// An administrator can put settings on the configuration. One run of the hook then answers for the
/// events of both sides: each side is checked, whichever event came first, and only a side the order
/// touched.
#[test]
fn a_configuration_that_is_settings_too_gets_both_checks() {
    let f = tenant();
    let c = config(&f);
    let [std1, office, duet, vivid] =
        ["standard-1", "office-1", "duet-1", "vivid-1"].map(|k| builtin(&f, k));
    let sig = builtin(&f, "signal-standard-2");
    let attach = json!({ "op": "attach", "id": c, "type": "colors:Settings", "values": {} });
    let choose = |x: &str| link(LINK_CHOSEN, &c, x);
    let no_default = unlink(&c, "colorScheme", &std1);
    let both = |a: &Value, b: &Value| [json!([a, b]), json!([b, a])];
    // attached in the same order
    let ops = json!([attach, choose(&office), no_default]);
    refused(&f, GUARDIAN, ops, "colorScheme", None);
    passes(&f, GUARDIAN, json!([attach]));

    // a permitted choice does not cover a wrong configuration
    for ops in both(&choose(&office), &no_default) {
        quiet(&f);
        refused(&f, GUARDIAN, ops, "colorScheme", None);
        assert_eq!(hook_runs(&f), 1);
    }
    let to_signal = link(LINK_COLOR_SCHEME, &c, &sig);
    for ops in [
        json!([choose(&office), no_default, to_signal]),
        json!([no_default, to_signal, choose(&office)]),
    ] {
        refused(&f, GUARDIAN, ops, "colorScheme", Some(&sig));
    }
    // a right configuration does not cover a choice that is not allowed
    for ops in both(&choose(&duet), &link(LINK_ALLOWED, &c, &vivid)) {
        quiet(&f);
        let e = order(&f, GUARDIAN, ops).unwrap_err();
        assert_eq!(e["error_id"], "colors.not_allowed");
        assert_eq!(e["params"]["target"], std1);
        // each check takes the system account once
        assert_eq!(hook_runs(&f), 2);
    }
    assert_eq!(chosen(&f, &c), Vec::<String>::new());
    // both right
    for ops in both(&choose(&duet), &link(LINK_ALLOWED, &c, &duet)) {
        passes(&f, GUARDIAN, ops);
        let back = json!([unlink(&c, "scheme", &duet), unlink(&c, "allowed", &duet)]);
        passes(&f, GUARDIAN, back);
    }

    // only a new choice is checked: an old one does not hinder the configuration
    put_choice(&f, &c, &duet);
    passes(&f, GUARDIAN, json!([link(LINK_ALLOWED, &c, &vivid)]));
    // an ended default does: the end of the order looks at it after any link at the configuration
    set_config(&f, LINK_COLOR_SCHEME, &[]);
    let ops = json!([unlink(&c, "scheme", &duet), choose(&office)]);
    let e = order(&f, GUARDIAN, ops).unwrap_err();
    assert_eq!(e["error_id"], "colors.config_scheme", "{e}");
    assert_eq!(e["params"]["object"], json!(c));
    let mut ops = json!([unlink(&c, "scheme", &duet), choose(&office)]);
    let repair = link(LINK_COLOR_SCHEME, &c, &std1);
    ops.as_array_mut().unwrap().push(repair);
    passes(&f, GUARDIAN, ops);
}

/// The error names the default only to a person who may read it.
#[test]
fn a_refusal_tells_nothing_the_person_cannot_read() {
    let f = tenant();
    let s = settings(&f, OUTSIDER);
    let own = copy(&f, "vivid", "own", ROOM_CUSTOM);
    let types = ["colors:Scheme", "colors:BaseScheme"];
    let right = Right::new(&["read"], &types, ROOM_CUSTOM);
    f.state.borrow_mut().extra_rights = vec![(OUTSIDER.into(), right)];
    let std1 = builtin(&f, "standard-1");
    assert!(f.as_(OUTSIDER).get(&std1).is_err());
    let e = order(&f, OUTSIDER, choose(&f, &s, &own)).unwrap_err();
    for id in [&std1, &config(&f), &builtin(&f, "office-1")] {
        assert!(!e.to_string().contains(id.as_str()), "{e}");
    }
    not_allowed(&f, OUTSIDER, &s, &own, None);
    // the person can read a default in the room of the custom schemes
    let default = copy(&f, "duet", "default", ROOM_CUSTOM);
    set_config(&f, LINK_COLOR_SCHEME, &[&default]);
    not_allowed(&f, OUTSIDER, &s, &own, Some(&default));
}

/// A person who may not read schemes chooses none, the default included: the kernel refuses the link
/// before the hook. Mode and high contrast stay open to them.
#[test]
fn without_the_right_to_read_schemes_only_the_mode_can_be_set() {
    let f = tenant();
    let s = settings(&f, OUTSIDER);
    for key in ["standard-1", "duet-1"] {
        let e = order(&f, OUTSIDER, choose(&f, &s, &builtin(&f, key))).unwrap_err();
        assert_eq!(e["error_id"], "object.not_found");
        assert!(e["params"].get("hook").is_none(), "{e}");
        assert_eq!(e["status"], 404);
    }
    put_settings(
        &f,
        OUTSIDER,
        json!({ "mode": "light", "highContrast": true }),
    )
    .unwrap();
    assert_eq!(hook_runs(&f), 0);
}

/// While the module waits for its lifecycle hook, the kernel refuses a new choice; the other settings
/// can be changed and the choice ended.
#[test]
fn a_held_module_refuses_only_a_new_choice() {
    let f = tenant();
    let s = settings(&f, READER);
    let office = builtin(&f, "office-1");
    put_choice(&f, &s, &builtin(&f, "duet-1"));
    f.state.borrow_mut().held = true;
    let e = order(&f, READER, choose(&f, &s, &office)).unwrap_err();
    assert_eq!(e["error_id"], "module.upgrade_pending");
    assert_eq!(e["params"]["hook"], "colors:checkChoice");
    put_settings(&f, READER, json!({ "mode": "light" })).unwrap();
    put_settings(&f, OUTSIDER, json!({ "mode": "light" })).unwrap();
    passes(
        &f,
        READER,
        json!([unlink(&s, "scheme", &builtin(&f, "duet-1"))]),
    );
    f.state.borrow_mut().held = false;
    passes(&f, READER, choose(&f, &s, &office));
}

/// Where `resolve` finds no default at all, no choice can be checked: the same error, and still
/// nothing in the way of the other settings.
#[test]
fn an_error_of_the_tenants_choice_refuses_a_new_choice() {
    let f = tenant();
    let s = settings(&f, READER);
    set_config(&f, LINK_COLOR_SCHEME, &[]);
    let std1 = builtin(&f, "standard-1");
    f.state
        .borrow_mut()
        .store
        .objects
        .get_mut(&std1)
        .unwrap()
        .room = ROOM_OTHER.into();
    let e = order(&f, READER, choose(&f, &s, &builtin(&f, "office-1"))).unwrap_err();
    assert_eq!(e["error_id"], "colors.no_access");
    let e = crate::run(&f.as_(READER), "resolve", "{}").unwrap_err();
    assert!(e.contains("colors.no_access"));
    put_settings(&f, READER, json!({ "mode": "light" })).unwrap();
}

/// A known gap: a choice may lose its permission later. `resolve` does not apply it then. Settings that
/// also carry another module's settings type are checked like any other.
#[test]
fn what_the_hook_does_not_see_resolve_does_not_apply() {
    let f = tenant();
    let s = settings(&f, READER);
    let (std1, duet) = (builtin(&f, "standard-1"), builtin(&f, "duet-1"));
    let attach = json!({ "op": "attach", "id": s, "type": OTHER_SETTINGS, "values": {} });
    let e = order(&f, READER, json!([attach, link(LINK_CHOSEN, &s, &duet)])).unwrap_err();
    assert_eq!(e["error_id"], "colors.not_allowed", "{e}");
    passes(&f, READER, json!([attach]));
    assert_eq!(resolved(&f, READER), std1);
    // the person has no right to delete there and cannot take the type off again
    let detach = json!({ "op": "detach", "id": s, "type": OTHER_SETTINGS });
    let e = order(&f, READER, json!([detach])).unwrap_err();
    assert_eq!(e["error_id"], "rights.denied");
    let other = settings(&f, PERSON);
    let retype = |op: &str| json!({ "op": op, "id": other, "type": OTHER_SETTINGS, "values": {} });
    let ops = json!([
        retype("attach"),
        link(LINK_CHOSEN, &other, &duet),
        retype("detach")
    ]);
    let e = order(&f, PERSON, ops).unwrap_err();
    assert_eq!(e["error_id"], "rights.denied");
    assert_eq!(chosen(&f, &other), Vec::<String>::new());

    let mine = settings(&f, PERSON);
    let office = builtin(&f, "office-1");
    passes(&f, PERSON, choose(&f, &mine, &office));
    passes(&f, ADMIN, json!([unlink(&config(&f), "allowed", &office)]));
    assert_eq!(chosen(&f, &mine), [office]);
    assert_eq!(resolved(&f, PERSON), std1);
}
