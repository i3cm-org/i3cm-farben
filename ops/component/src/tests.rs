//! The flows of the component against the fake host: `setup` in a fresh tenant, a second run, a
//! tenant with an earlier edition, custom schemes that carry the key of an edition, a clone of a
//! built-in scheme, a taken key, a missing configuration, unfrozen built-in schemes, answers of
//! the kernel in the wrong form, and the error form; and that the fake fails where the kernel
//! fails.

use colors_logic::Scheme;
use serde_json::{Value, json};

use crate::error;
use crate::fake::{
    CARRIER, Call, Fake, GUARDIAN, Obj, PERSON, REFERENCES, ROOM_BUILTIN, ROOM_CUSTOM, ROOM_OTHER,
    Right, names_rooms, profile_rights,
};
use crate::host::Host;
use crate::setup::{
    self, LINK_ALLOWED, LINK_COLOR_SCHEME, LINK_CONTRAST, LINK_SIGNAL, LINK_SUPERSEDES,
};

const FRESH: [&str; 7] = [
    "contrast-1",
    "duet-1",
    "office-1",
    "rubric-1",
    "signal-standard-2",
    "standard-1",
    "vivid-1",
];

fn package() -> Vec<Scheme> {
    colors_logic::builtin().to_vec()
}

fn test_package() -> Vec<Scheme> {
    crate::with_second_standard(colors_logic::builtin())
}

fn run_setup(f: &Fake, on: &str, package: &[Scheme]) -> Result<Value, String> {
    let params = match on {
        "upgrade" => json!({ "on": on, "module": "colors", "from": "0.7.0", "to": "0.8.0" }),
        _ => json!({ "on": on, "module": "colors", "version": "0.8.0" }),
    };
    f.end(setup::setup(f, &params, package)).map(|s| {
        let mut v: Value = serde_json::from_str(&s).unwrap();
        let flag = v.as_object_mut().unwrap().remove("testPackage");
        assert_eq!(flag, cfg!(feature = "test-package").then_some(json!(true)));
        v
    })
}

/// The answer of a run that created `created` and nothing else of note.
fn answer(created: &[&str], config: bool) -> Value {
    json!({ "created": created, "skipped": [], "unfrozen": [], "config": config })
}

fn obj(f: &Fake, id: &str) -> Obj {
    f.store().objects[id].clone()
}

fn configs(f: &Fake) -> Vec<String> {
    f.store().ids_of("colors:Config")
}

/// Keys in a room, sorted.
fn keys_in(f: &Fake, room: &str) -> Vec<String> {
    let mut keys: Vec<String> = f
        .store()
        .objects
        .values()
        .filter(|o| o.room == room && o.attrs.contains_key("key"))
        .map(|o| o.attrs["key"].as_str().unwrap().to_string())
        .collect();
    keys.sort();
    keys
}

fn id(f: &Fake, room: &str, key: &str) -> String {
    f.store().by_key(room, key).expect(key)
}

fn links(f: &Fake, id: &str, reference: &str) -> Vec<String> {
    obj(f, id).links.get(reference).cloned().unwrap_or_default()
}

fn orders(f: &Fake) -> Vec<Vec<Value>> {
    f.calls()
        .iter()
        .filter(|c| c.function == "order")
        .map(|c| {
            serde_json::from_str::<Value>(&c.arg)
                .unwrap()
                .as_array()
                .unwrap()
                .clone()
        })
        .collect()
}

/// A tenant as an earlier module version left it: the given built-in schemes, frozen, and a
/// configuration naming the newest editions of the default families. The handle is the carrier,
/// as the kernel runs lifecycle hooks.
fn tenant_with(schemes: &[&Scheme]) -> Fake {
    tenant_with_frozen(schemes, |_| true)
}

fn tenant_with_frozen(schemes: &[&Scheme], frozen: impl Fn(&str) -> bool) -> Fake {
    let f = Fake::tenant(CARRIER);
    for s in schemes {
        let (ty, attrs) = setup::attributes(s);
        f.put(&ty, ROOM_BUILTIN, attrs, frozen(s.key()));
    }
    let config = f.put("colors:Config", ROOM_CUSTOM, json!({}), false);
    for (reference, family) in setup::DEFAULTS {
        let newest = schemes
            .iter()
            .filter(|s| s.family() == family)
            .map(|s| s.key().to_string())
            .max()
            .unwrap();
        let target = id(&f, ROOM_BUILTIN, &newest);
        f.put_link(reference, &config, &target);
    }
    f.state.borrow_mut().calls.clear();
    f
}

fn first_editions() -> Vec<Scheme> {
    package()
        .into_iter()
        .filter(|s| s.key().ends_with("-1"))
        .collect()
}

/// Versions of every object, to show that nothing existing was written.
fn versions(f: &Fake) -> Vec<(String, u64)> {
    f.store()
        .objects
        .iter()
        .map(|(id, o)| (id.clone(), o.version))
        .collect()
}

#[test]
fn fresh_tenant_gets_the_newest_editions_frozen_and_a_configuration() {
    let f = Fake::tenant(CARRIER);
    let out = run_setup(&f, "activate", &package()).unwrap();
    assert_eq!(out["config"], json!(true));
    assert_eq!(out["created"].as_array().unwrap().len(), 7);
    assert_eq!(keys_in(&f, ROOM_BUILTIN), FRESH);
    assert!(keys_in(&f, ROOM_CUSTOM).is_empty());
    let store = f.store();
    for o in store.objects.values().filter(|o| o.room == ROOM_BUILTIN) {
        assert!(o.frozen);
        assert_eq!(o.attrs["builtin"], json!(true));
        assert!(!o.links.contains_key(LINK_SUPERSEDES));
    }
    let configs = configs(&f);
    assert_eq!(configs.len(), 1);
    let config = &configs[0];
    assert_eq!(obj(&f, config).room, ROOM_CUSTOM);
    assert!(!obj(&f, config).frozen);
    let b = |k: &str| id(&f, ROOM_BUILTIN, k);
    assert_eq!(links(&f, config, LINK_COLOR_SCHEME), [b("standard-1")]);
    assert_eq!(
        links(&f, config, LINK_ALLOWED),
        [b("office-1"), b("contrast-1")]
    );
    assert_eq!(links(&f, config, LINK_SIGNAL), [b("signal-standard-2")]);
    assert_eq!(links(&f, config, LINK_CONTRAST), [b("contrast-1")]);
    assert_eq!(f.store().frozen_skipped, 0);
}

#[test]
fn setup_works_as_the_carrier_in_one_order() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let calls = f.calls();
    // the kernel lends the carrier already; setup still names it explicitly
    assert_eq!(
        calls[0],
        Call {
            who: CARRIER.into(),
            function: "impersonate",
            arg: "system".into()
        }
    );
    assert!(calls.iter().all(|c| c.who == CARRIER));
    let functions: Vec<&str> = calls[1..].iter().map(|c| c.function).collect();
    // `me` tells the system account, whose own objects alone count as editions; then the
    // built-in objects, one query per key to create (is it held in colors-builtin?), the
    // configuration, and as there is none, those of all modules
    let p = package();
    let mut families: Vec<&str> = p.iter().map(|s| s.family()).collect();
    families.sort_unstable();
    families.dedup();
    let keys = families.len();
    let mut expected = vec!["rooms", "me", "query"];
    expected.extend(std::iter::repeat_n("query", keys));
    expected.extend(["query", "query", "order"]);
    assert_eq!(functions, expected);
    assert!(calls[3].arg.starts_with("colors:Scheme "));
    assert!(calls[3].arg.contains(r#""where":"builtin = true""#));
    assert!(calls[4].arg.contains(r#""where":"key = '"#));
    assert!(calls[4 + keys].arg.starts_with("colors:Config "));
    assert!(calls[5 + keys].arg.starts_with("base:ModuleConfig "));
}

#[test]
fn setup_called_with_another_identity_still_works_as_the_carrier() {
    let f = Fake::tenant(PERSON);
    // the kernel runs lifecycle hooks as the carrier, so `validate` at the end of the order runs
    // as the carrier too; in a person's order it would refuse the built-in schemes
    // (`tests_validate`), so this test of `setup` alone runs without the hooks
    f.state.borrow_mut().hooks = false;
    run_setup(&f, "activate", &package()).unwrap();
    let calls = f.calls();
    assert_eq!(
        (calls[0].who.as_str(), calls[0].function),
        (PERSON, "impersonate")
    );
    assert!(calls[1..].iter().all(|c| c.who == CARRIER));
    assert_eq!(keys_in(&f, ROOM_BUILTIN), FRESH);
}

#[test]
fn a_second_run_writes_nothing() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let before = versions(&f);
    f.state.borrow_mut().calls.clear();
    for on in ["activate", "upgrade"] {
        let out = run_setup(&f, on, &package()).unwrap();
        assert_eq!(out, answer(&[], false));
    }
    assert!(orders(&f).is_empty());
    assert_eq!(versions(&f), before);
}

#[test]
fn an_earlier_edition_is_superseded_and_stays() {
    let firsts = first_editions();
    let f = tenant_with(&firsts.iter().collect::<Vec<_>>());
    let before = versions(&f);
    let first = id(&f, ROOM_BUILTIN, "signal-standard-1");
    let out = run_setup(&f, "upgrade", &package()).unwrap();
    assert_eq!(out, answer(&["signal-standard-2"], false));
    let second = id(&f, ROOM_BUILTIN, "signal-standard-2");
    assert_eq!(links(&f, &second, LINK_SUPERSEDES), [first.as_str()]);
    assert!(obj(&f, &second).frozen);
    // every object that existed is unchanged, the configuration still names edition 1
    let after = versions(&f);
    for (id, v) in &before {
        assert!(after.contains(&(id.clone(), *v)), "{id} changed");
    }
    let config = configs(&f)[0].clone();
    assert_eq!(links(&f, &config, LINK_SIGNAL), [first]);
    assert_eq!(f.store().frozen_skipped, 0);
}

#[test]
fn editions_in_between_are_not_created() {
    let mut pkg = test_package();
    pkg = crate::with_second_standard(&pkg);
    let firsts = first_editions();
    let f = tenant_with(&firsts.iter().collect::<Vec<_>>());
    let out = run_setup(&f, "upgrade", &pkg).unwrap();
    assert_eq!(out["created"], json!(["standard-3", "signal-standard-2"]));
    let third = id(&f, ROOM_BUILTIN, "standard-3");
    assert_eq!(
        links(&f, &third, LINK_SUPERSEDES),
        [id(&f, ROOM_BUILTIN, "standard-1")]
    );
    assert!(f.store().by_key(ROOM_BUILTIN, "standard-2").is_none());
}

#[test]
fn custom_schemes_with_the_key_of_an_edition_never_count() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    // a designer's schemes in `colors`: one with the key of the coming edition, one with the
    // family `standard`, and one that wrongly claims to be built in
    let standard = colors_logic::builtin_family("standard").unwrap();
    let custom = |key: &str, family: &str, builtin: bool| {
        let (ty, mut attrs) = setup::attributes(&standard);
        attrs["key"] = json!(key);
        attrs["family"] = json!(family);
        attrs["builtin"] = json!(builtin);
        attrs["edition"] = json!(if builtin { 5 } else { 0 });
        f.put(&ty, ROOM_CUSTOM, attrs, false)
    };
    let customs = [
        custom("standard-2", "standard-2", false),
        custom("standard", "standard", false),
        custom("standard-5", "standard", true),
    ];
    let before = versions(&f);
    f.state.borrow_mut().calls.clear();
    let out = run_setup(&f, "upgrade", &test_package()).unwrap();
    assert_eq!(out, answer(&["standard-2"], false));
    let second = id(&f, ROOM_BUILTIN, "standard-2");
    assert_eq!(
        links(&f, &second, LINK_SUPERSEDES),
        [id(&f, ROOM_BUILTIN, "standard-1")]
    );
    for c in &customs {
        let v = before.iter().find(|(i, _)| i == c).unwrap().1;
        assert_eq!(obj(&f, c).version, v);
        assert!(obj(&f, c).links.is_empty());
    }
}

#[test]
fn a_fresh_tenant_with_two_editions_in_the_package_gets_only_the_newest() {
    let f = Fake::tenant(CARRIER);
    let out = run_setup(&f, "activate", &test_package()).unwrap();
    assert_eq!(out["created"].as_array().unwrap().len(), 7);
    let keys = keys_in(&f, ROOM_BUILTIN);
    assert!(keys.contains(&"standard-2".to_string()));
    assert!(!keys.contains(&"standard-1".to_string()));
    let second = id(&f, ROOM_BUILTIN, "standard-2");
    assert!(links(&f, &second, LINK_SUPERSEDES).is_empty());
    let config = configs(&f)[0].clone();
    assert_eq!(links(&f, &config, LINK_COLOR_SCHEME), [second]);
}

#[test]
fn a_clone_keeps_its_values_and_origin() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let first = id(&f, ROOM_BUILTIN, "standard-1");
    let source = colors_logic::builtin_family("standard").unwrap();
    let copy = colors_logic::rules::clone_scheme(&source, &first, "Ours", None, &[]).unwrap();
    let (ty, attrs) = setup::attributes(&copy);
    let clone = f.put(&ty, ROOM_CUSTOM, attrs.clone(), false);
    f.put_link("colors:Scheme.origin", &clone, &first);
    let version = obj(&f, &clone).version;
    run_setup(&f, "upgrade", &test_package()).unwrap();
    let o = obj(&f, &clone);
    assert_eq!(o.attrs, crate::fake::stored(&ty, &attrs).unwrap());
    assert_eq!(o.version, version);
    assert_eq!(o.links["colors:Scheme.origin"], [first]);
}

#[test]
fn an_older_package_than_the_tenant_writes_nothing() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &test_package()).unwrap();
    f.state.borrow_mut().calls.clear();
    let out = run_setup(&f, "upgrade", &package()).unwrap();
    assert_eq!(out, answer(&[], false));
    assert!(orders(&f).is_empty());
}

#[test]
fn an_existing_configuration_is_left_alone() {
    let f = Fake::tenant(CARRIER);
    let config = f.put("colors:Config", ROOM_CUSTOM, json!({}), false);
    let out = run_setup(&f, "activate", &package()).unwrap();
    assert_eq!(out["config"], json!(false));
    assert_eq!(configs(&f), [config.as_str()]);
    assert!(obj(&f, &config).links.is_empty());
}

#[test]
fn the_order_writes_only_new_editions_and_the_new_configuration() {
    let firsts = first_editions();
    let f = tenant_with(&firsts.iter().collect::<Vec<_>>());
    run_setup(&f, "upgrade", &test_package()).unwrap();
    let ops = &orders(&f)[0];
    let new: Vec<String> = ops
        .iter()
        .filter(|o| o["op"] == "create")
        .map(|o| o["ref"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(new, ["new-standard-2", "new-signal-standard-2"]);
    for op in ops {
        match op["op"].as_str().unwrap() {
            "create" => assert_eq!(op["room"], ROOM_BUILTIN),
            "link" => assert!(new.contains(&op["from"].as_str().unwrap().to_string())),
            "freeze" => assert!(new.contains(&op["id"].as_str().unwrap().to_string())),
            other => panic!("unexpected operation {other}"),
        }
    }
}

#[test]
fn created_schemes_carry_exactly_the_values_of_the_package() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &test_package()).unwrap();
    for op in orders(&f)[0].iter().filter(|o| o["op"] == "create") {
        let types = op["types"].as_object().unwrap();
        let (ty, attrs) = types.iter().next().unwrap();
        if ty == "colors:Config" {
            continue;
        }
        let mut back = attrs.clone();
        back["type"] = json!(ty);
        let scheme: Scheme = serde_json::from_value(back).unwrap();
        assert!(test_package().contains(&scheme), "{}", scheme.key());
        colors_logic::validate(&scheme).unwrap();
        colors_logic::rules::validate_room(&scheme, "colors-builtin").unwrap();
    }
}

#[test]
fn setup_refuses_other_events() {
    let f = Fake::tenant(CARRIER);
    let e: Value = serde_json::from_str(&run_setup(&f, "create", &package()).unwrap_err()).unwrap();
    assert_eq!(e["error_id"], "colors.lifecycle_event");
    assert_eq!(e["params"]["field"], "on");
    assert_eq!(e["status"], 400);
    assert!(f.calls().is_empty());
}

#[test]
fn kernel_errors_pass_through_unchanged() {
    let f = Fake::tenant(CARRIER);
    f.state.borrow_mut().may_impersonate = false;
    let e = run_setup(&f, "activate", &package()).unwrap_err();
    let v: Value = serde_json::from_str(&e).unwrap();
    assert_eq!(v["error_id"], "module.impersonate_denied");

    let f = Fake::tenant(CARRIER);
    let refused =
        json!({ "error_id": "config.exists", "description": "x", "params": {}, "status": 409 })
            .to_string();
    f.state.borrow_mut().fail_order = Some(refused.clone());
    assert_eq!(run_setup(&f, "activate", &package()).unwrap_err(), refused);
}

#[test]
fn run_dispatches_and_refuses_unknown_operations() {
    let f = Fake::tenant(CARRIER);
    let out: Value = serde_json::from_str(
        &crate::run(
            &f,
            "setup",
            r#"{"on":"activate","module":"colors","version":"0.8.0"}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(out["config"], json!(true));

    let e: Value =
        serde_json::from_str(&crate::run(&f, "nothing", "not json").unwrap_err()).unwrap();
    assert_eq!(e["error_id"], "colors.unknown_operation");
    assert_eq!(e["params"]["op"], "nothing");
    assert_eq!(e["params"]["operations"], json!(crate::CALLABLE));
    assert_eq!(e["status"], 404);
    assert_eq!(
        e["description"],
        error::text("error-unknown-operation").unwrap()
    );
    assert_eq!(
        e["hint"],
        error::text("error-unknown-operation-hint").unwrap()
    );
    assert!(!e["hint"].as_str().unwrap().contains("setup"));
}

#[test]
fn errors_of_the_logic_crate_keep_field_and_target() {
    let e = colors_logic::Error {
        error: "colors.in_use",
        hint: "choose another scheme first".into(),
        field: Some("allowed[1]".into()),
        target: Some("cfg-1".into()),
    };
    let v: Value = serde_json::from_str(&error::from_logic(&e)).unwrap();
    assert_eq!(v["error_id"], "colors.in_use");
    assert_eq!(
        v["params"],
        json!({ "field": "allowed[1]", "target": "cfg-1" })
    );
    assert_eq!(v["hint"], "choose another scheme first");
    assert_eq!(v["status"], 409);
    assert!(v["description"].as_str().unwrap().contains("(allowed[1])"));
    assert!(!v["description"].as_str().unwrap().contains('$'));

    let e = colors_logic::Error {
        error: "colors.logo_size",
        hint: "upload a smaller file".into(),
        field: None,
        target: None,
    };
    let v: Value = serde_json::from_str(&error::from_logic(&e)).unwrap();
    assert_eq!(v["params"], json!({}));
    assert_eq!(v["status"], 422);
}

#[test]
fn every_error_has_an_english_text_hint_and_status() {
    let texts: Vec<&str> = error::EN
        .lines()
        .filter_map(|l| l.split_once(" = ").map(|(k, _)| k))
        .filter(|k| k.starts_with("error-") && !k.ends_with("-hint"))
        .collect();
    let table: Vec<String> = error::ERRORS
        .iter()
        .map(|(id, _)| error::text_key(id))
        .collect();
    assert_eq!(
        texts, table,
        "every error text has a line in ERRORS, in the same order"
    );
    let expected = |id: &str| match id {
        "colors.builtin_readonly"
        | "colors.in_use"
        | "colors.kind_fixed"
        | "colors.builtin_missing"
        | "colors.builtin_conflict" => 409,
        "colors.no_access" | "colors.unreadable" | "colors.unknown_operation" => 404,
        "colors.definition"
        | "colors.too_large"
        | "colors.lifecycle_event"
        | "colors.kernel_answer"
        | "colors.params" => 400,
        _ => 422,
    };
    for (id, status) in error::ERRORS {
        let key = error::text_key(id);
        assert!(error::text(&format!("{key}-hint")).is_some(), "{key}-hint");
        assert_eq!(status, expected(id), "{id}");
        assert_eq!(error::status(id), status);
        for field in [None, Some("colors[3]")] {
            let d = error::description(id, field);
            assert!(!d.contains('$') && !d.contains('{'), "{id}: {d}");
            assert!(!error::hint(id, field).contains('$'), "{id}");
        }
    }
    assert_eq!(error::status("colors.not_an_error"), 400);
}

#[test]
fn the_operations_are_those_of_the_manifest() {
    let manifest = include_str!("../../../i3cm/module.ts");
    let section = manifest
        .split("export const operations")
        .nth(1)
        .and_then(|s| s.split("];").next())
        .unwrap();
    let names: Vec<&str> = section
        .split("name: \"")
        .skip(1)
        .filter_map(|s| s.split('"').next())
        .collect();
    assert_eq!(names, crate::OPERATIONS);
    let callable: Vec<&str> = section
        .lines()
        .filter(|l| l.contains("name: \"") && !l.contains("hookOnly: true"))
        .filter_map(|l| l.split("name: \"").nth(1)?.split('"').next())
        .collect();
    assert_eq!(callable, crate::CALLABLE);
}

#[test]
fn the_package_is_the_built_in_schemes() {
    let pkg = crate::package();
    if cfg!(feature = "test-package") {
        assert_eq!(pkg, test_package());
    } else {
        assert_eq!(pkg, package());
    }
    let test = test_package();
    assert_eq!(test.len(), package().len() + 1);
    let Some(Scheme::Base(second)) = test.last() else {
        panic!("base scheme")
    };
    let Some(Scheme::Base(first)) = colors_logic::builtin_family("standard") else {
        panic!()
    };
    assert_eq!((second.key.as_str(), second.edition), ("standard-2", 2));
    assert_eq!(second.colors, first.colors);
    assert_eq!(second.family, "standard");
}

#[test]
fn edition_views_are_read_over_all_parts() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let id = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let e = setup::edition_in(&f, &f.view(&id), ROOM_BUILTIN, None)
        .unwrap()
        .unwrap();
    assert_eq!(
        (e.key.as_str(), e.family.as_str(), e.edition),
        ("signal-standard-2", "signal-standard", 2)
    );
    assert!(e.frozen);
    // without rooms in the view the room is told by `may(id, "history")`; with rooms by them
    assert!(f.calls().iter().any(|c| c.function == "may"));
    rooms_named(&f);
    assert!(
        setup::edition_in(&f, &f.view(&id), ROOM_BUILTIN, None)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        setup::edition_in(&f, &f.view(&id), ROOM_CUSTOM, None).unwrap(),
        None
    );
}

/// An account with rights beyond the module's profiles freezes a consistent built-in scheme in
/// `colors` (`standard-5`): it is no edition, so `setup` neither counts it as the newest
/// `standard` nor stops at it.
#[test]
fn a_frozen_built_in_scheme_in_colors_is_no_edition() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let standard = colors_logic::builtin_family("standard").unwrap();
    let (ty, mut attrs) = setup::attributes(&standard);
    attrs["key"] = json!("standard-5");
    attrs["edition"] = json!(5);
    let forged = f.put(&ty, ROOM_CUSTOM, attrs, true);
    assert_eq!(
        setup::edition_in(&f, &f.view(&forged), ROOM_BUILTIN, None).unwrap(),
        None
    );
    let before = f.store().objects.len();
    let out = run_setup(&f, "upgrade", &test_package()).unwrap();
    assert_eq!(out["created"], json!(["standard-2"]));
    let std2 = id(&f, ROOM_BUILTIN, "standard-2");
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    assert_eq!(
        f.store().objects[&std2].links["colors:Scheme.supersedes"],
        vec![std1]
    );
    assert_eq!(f.store().objects.len(), before + 1);
}

/// The carrier may also read the module's rooms as objects (as from kernel 0.12.9 on), so views
/// name the rooms.
fn rooms_named(f: &Fake) {
    f.state.borrow_mut().extra_rights.push((
        CARRIER.into(),
        Right::new(&["read"], &["base:Room"], "root"),
    ));
}

/// A built-in object that holds the key of the coming signal edition.
fn squatter(f: &Fake, frozen: bool, family: &str) -> String {
    let (ty, mut attrs) = setup::attributes(&package()[0]);
    attrs["key"] = json!("signal-standard-2");
    attrs["family"] = json!(family);
    attrs["edition"] = json!(2);
    f.put(&ty, ROOM_BUILTIN, attrs, frozen)
}

#[test]
fn a_taken_key_is_reported_and_nothing_else_is_written() {
    for named in [true, false] {
        a_taken_key_is_reported(named);
    }
}

/// With rooms named in the views or without (then `may(id, "history")` tells the room), the
/// same answer.
fn a_taken_key_is_reported(named: bool) {
    let firsts = first_editions();
    let f = tenant_with(&firsts.iter().collect::<Vec<_>>());
    if named {
        rooms_named(&f);
    }
    let squatter = squatter(&f, false, "other");
    let before = versions(&f);
    let out = run_setup(&f, "upgrade", &package()).unwrap();
    assert_eq!(
        out,
        json!({
            "created": [], "skipped": [{ "key": "signal-standard-2", "reason": setup::KEY_TAKEN }],
            "unfrozen": ["signal-standard-2"], "config": false,
        })
    );
    assert!(orders(&f).is_empty());
    assert_eq!(versions(&f), before);
    assert!(obj(&f, &squatter).links.is_empty());
}

#[test]
fn a_taken_key_without_an_edition_of_the_family_refuses_an_incomplete_configuration() {
    let f = Fake::tenant(CARRIER);
    rooms_named(&f);
    squatter(&f, false, "other");
    let before = versions(&f);
    let e: Value =
        serde_json::from_str(&run_setup(&f, "activate", &package()).unwrap_err()).unwrap();
    assert_eq!(e["error_id"], "colors.builtin_missing");
    assert_eq!(e["params"]["field"], "signal");
    assert_eq!(e["params"]["family"], "signal-standard");
    assert_eq!(e["status"], 409);
    assert!(e["hint"].as_str().unwrap().contains("signal"));
    assert!(orders(&f).is_empty());
    assert_eq!(versions(&f), before);
}

#[test]
fn contradictory_editions_stop_the_run() {
    // in colors-builtin: a frozen built-in object whose key is not <family>-<edition>; a key
    // twice; a family and edition twice under another key
    for case in 0..3 {
        let f = Fake::tenant(CARRIER);
        run_setup(&f, "activate", &package()).unwrap();
        match case {
            0 => {
                squatter(&f, true, "other");
            }
            1 => {
                let (ty, attrs) = setup::attributes(&package()[0]);
                f.put(&ty, ROOM_BUILTIN, attrs, true);
            }
            _ => {
                let (ty, mut attrs) = setup::attributes(&package()[0]);
                attrs["key"] = json!("x-1");
                f.put(&ty, ROOM_BUILTIN, attrs, true);
            }
        }
        f.state.borrow_mut().calls.clear();
        let before = versions(&f);
        let e: Value =
            serde_json::from_str(&run_setup(&f, "upgrade", &test_package()).unwrap_err()).unwrap();
        assert_eq!(e["error_id"], "colors.builtin_conflict", "case {case}");
        assert_eq!(e["status"], 409);
        assert!(e["params"]["key"].is_string());
        assert!(orders(&f).is_empty());
        assert_eq!(versions(&f), before);
    }
    // the same objects frozen in colors are no editions and stop nothing
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let (ty, attrs) = setup::attributes(&package()[0]);
    f.put(&ty, ROOM_CUSTOM, attrs.clone(), true);
    let mut other = attrs;
    other["key"] = json!("x-1");
    f.put(&ty, ROOM_CUSTOM, other, true);
    let out = run_setup(&f, "upgrade", &test_package()).unwrap();
    assert_eq!(out["created"], json!(["standard-2"]));
}

#[test]
fn a_missing_configuration_is_created_with_the_existing_schemes() {
    let firsts = first_editions();
    let f = tenant_with(&firsts.iter().collect::<Vec<_>>());
    let old = configs(&f)[0].clone();
    f.state.borrow_mut().store.objects.remove(&old);
    let before = versions(&f);
    let out = run_setup(&f, "upgrade", &firsts).unwrap();
    assert_eq!(out, answer(&[], true));
    let ops = &orders(&f)[0];
    assert_eq!(ops.len(), 6);
    assert_eq!(ops[0]["op"], "create");
    assert_eq!(ops[0]["room"], ROOM_CUSTOM);
    let config = configs(&f)[0].clone();
    let b = |k: &str| id(&f, ROOM_BUILTIN, k);
    assert_eq!(links(&f, &config, LINK_COLOR_SCHEME), [b("standard-1")]);
    assert_eq!(
        links(&f, &config, LINK_ALLOWED),
        [b("office-1"), b("contrast-1")]
    );
    assert_eq!(links(&f, &config, LINK_SIGNAL), [b("signal-standard-1")]);
    assert_eq!(links(&f, &config, LINK_CONTRAST), [b("contrast-1")]);
    for (id, v) in &before {
        assert_eq!(obj(&f, id).version, *v, "{id} changed");
    }
}

/// The configuration is deleted by an order: a run for a new version makes one with the defaults and
/// leaves the schemes alone; the next run writes nothing.
#[test]
fn a_deleted_configuration_is_created_again_by_the_next_run() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let old = configs(&f)[0].clone();
    f.state.borrow_mut().lifecycle = false;
    let h = f.as_(GUARDIAN);
    h.end(h.order(&json!([{ "op": "delete", "id": old }]).to_string()))
        .unwrap();
    assert!(configs(&f).is_empty());
    f.state.borrow_mut().lifecycle = true;
    let before = versions(&f);
    assert_eq!(
        run_setup(&f, "upgrade", &package()).unwrap(),
        answer(&[], true)
    );
    let new = configs(&f);
    assert_eq!(new.len(), 1);
    assert_ne!(new[0], old);
    assert_eq!(
        links(&f, &new[0], LINK_COLOR_SCHEME),
        [id(&f, ROOM_BUILTIN, "standard-1")]
    );
    for (id, v) in &before {
        assert_eq!(obj(&f, id).version, *v, "{id} changed");
    }
    assert_eq!(
        run_setup(&f, "upgrade", &package()).unwrap(),
        answer(&[], false)
    );
}

/// A configuration that lies outside the room `colors` is left alone and named, and the run goes on:
/// a new edition is created all the same. Back in the room, it is the tenant's choice again.
#[test]
fn a_configuration_in_another_room_does_not_stop_the_run() {
    let firsts = first_editions();
    let f = tenant_with(&firsts.iter().collect::<Vec<_>>());
    run_setup(&f, "upgrade", &firsts).unwrap();
    let c = configs(&f)[0].clone();
    let move_to = |room: &str| {
        let mut s = f.state.borrow_mut();
        s.store.objects.get_mut(&c).unwrap().room = room.into();
    };
    move_to(ROOM_OTHER);
    let version = obj(&f, &c).version;
    let mut expected = answer(&["signal-standard-2"], false);
    expected["configElsewhere"] = json!(c);
    assert_eq!(run_setup(&f, "upgrade", &package()).unwrap(), expected);
    expected["created"] = json!([]);
    assert_eq!(run_setup(&f, "upgrade", &package()).unwrap(), expected);
    assert_eq!(configs(&f), [c.as_str()]);
    assert_eq!(obj(&f, &c).version, version);
    // the tenant's choice is not found there, and is again once it lies in `colors`
    let sys = f.as_(CARRIER);
    assert!(crate::resolve::config(&sys).unwrap().is_none());
    move_to(ROOM_CUSTOM);
    assert_eq!(crate::resolve::config(&sys).unwrap().unwrap().id, c);
    assert_eq!(
        run_setup(&f, "upgrade", &package()).unwrap(),
        answer(&[], false)
    );
    // where the system account sees nothing of it, the kernel refuses the second one
    move_to(&crate::fake::personal_room(crate::fake::READER));
    let e = run_setup(&f, "upgrade", &package()).unwrap_err();
    assert!(e.contains("config.exists"), "{e}");
}

/// The configuration of another module is none of this module's, however many there are.
#[test]
fn configurations_of_other_modules_do_not_count_as_the_modules_own() {
    let f = Fake::tenant(CARRIER);
    for _ in 0..3 {
        f.put(crate::fake::OTHER_CONFIG, ROOM_OTHER, json!({}), false);
    }
    f.state.borrow_mut().page_cap = Some(2);
    let out = run_setup(&f, "activate", &package()).unwrap();
    assert_eq!(out["config"], json!(true));
    assert_eq!(out["configElsewhere"], Value::Null);
}

#[test]
fn unfrozen_built_in_schemes_are_no_editions_and_are_named_where_the_room_is_known() {
    let firsts = first_editions();
    let f = tenant_with_frozen(&firsts.iter().collect::<Vec<_>>(), |k| k != "office-1");
    rooms_named(&f);
    let office = id(&f, ROOM_BUILTIN, "office-1");
    let version = obj(&f, &office).version;
    let out = run_setup(&f, "upgrade", &package()).unwrap();
    assert_eq!(out["unfrozen"], json!(["office-1"]));
    // not an edition: office has none, and its key is taken by the unfrozen object
    assert_eq!(
        out["skipped"],
        json!([{ "key": "office-1", "reason": setup::KEY_TAKEN }])
    );
    assert_eq!(out["created"], json!(["signal-standard-2"]));
    for op in &orders(&f)[0] {
        assert_ne!(op["id"], json!(office));
        assert_ne!(op["from"], json!(office));
    }
    assert!(!obj(&f, &office).frozen);
    assert_eq!(obj(&f, &office).version, version);
}

#[test]
fn an_unfrozen_built_in_object_in_an_unknown_room_is_passed_over() {
    // the probe's case: a designer's scheme in `colors` with builtin true, family standard,
    // edition 9, not frozen; the carrier's views name no rooms
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let standard = colors_logic::builtin_family("standard").unwrap();
    let (ty, mut attrs) = setup::attributes(&standard);
    attrs["key"] = json!("standard-9");
    attrs["edition"] = json!(9);
    let l4x = f.put(&ty, ROOM_CUSTOM, attrs, false);
    assert_eq!(f.view(&l4x)["rooms"], json!([]));
    let version = obj(&f, &l4x).version;
    let out = run_setup(&f, "upgrade", &test_package()).unwrap();
    assert_eq!(out, answer(&["standard-2"], false));
    let second = id(&f, ROOM_BUILTIN, "standard-2");
    assert_eq!(
        links(&f, &second, LINK_SUPERSEDES),
        [id(&f, ROOM_BUILTIN, "standard-1")]
    );
    assert_eq!(obj(&f, &l4x).version, version);
}

#[test]
fn the_carrier_reads_no_rooms_and_an_upgrade_with_every_edition_writes_nothing() {
    // the carrier's profile in the manifest grants no read on rooms: views name none
    let keeper = profile_rights("colors:keeper");
    assert!(!keeper.is_empty());
    assert!(!names_rooms(&keeper));
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    assert_eq!(f.view(&std1)["rooms"], json!([]));
    assert_eq!(f.view(&std1)["room"], Value::Null);
    let before = versions(&f);
    f.state.borrow_mut().calls.clear();
    for package in [package(), first_editions()] {
        assert_eq!(
            run_setup(&f, "upgrade", &package).unwrap(),
            answer(&[], false)
        );
    }
    assert!(orders(&f).is_empty());
    assert_eq!(versions(&f), before);
    // and the same where the views do name the rooms
    rooms_named(&f);
    assert_eq!(f.view(&std1)["rooms"], json!([ROOM_BUILTIN]));
    assert_eq!(
        run_setup(&f, "upgrade", &package()).unwrap(),
        answer(&[], false)
    );
    assert_eq!(versions(&f), before);
}

#[test]
fn the_fake_takes_its_rights_from_the_manifest() {
    let keeper = profile_rights("colors:keeper");
    let has = |rights: &[Right], art: &str, ty: &str, room: &str| {
        rights.iter().any(|r| {
            r.arts.iter().any(|a| a == art) && r.types.iter().any(|t| t == ty) && r.room == room
        })
    };
    assert!(has(
        &keeper,
        "freeze",
        "colors:BaseScheme",
        "colors-builtin"
    ));
    assert!(has(&keeper, "create", "colors:Config", "colors"));
    // through includes: admin, designer, reader
    assert!(has(&keeper, "write", "colors:Config", "colors"));
    assert!(has(
        &keeper,
        "read",
        "colors:SignalScheme",
        "colors-builtin"
    ));
    let designer = profile_rights("colors:designer");
    assert!(
        !designer
            .iter()
            .any(|r| r.arts.iter().any(|a| a == "freeze"))
    );
    assert!(!has(
        &designer,
        "create",
        "colors:BaseScheme",
        "colors-builtin"
    ));
}

#[test]
fn answers_of_the_kernel_in_another_form_stop_the_run() {
    let cases: [(&str, &str, &str); 5] = [
        ("rooms", r#"{"colors":"r1"}"#, "rooms"),
        ("rooms", "not json", "rooms"),
        ("query colors:Scheme", "[]", "query"),
        ("query colors:Scheme", r#"{"items":[],"next":7}"#, "query"),
        ("query colors:Config", r#"{"objects":[]}"#, "query"),
    ];
    for (key, answer, function) in cases {
        let f = Fake::tenant(CARRIER);
        f.state
            .borrow_mut()
            .answers
            .insert(key.into(), answer.into());
        let e: Value =
            serde_json::from_str(&run_setup(&f, "activate", &package()).unwrap_err()).unwrap();
        assert_eq!(e["error_id"], "colors.kernel_answer", "{key} {answer}");
        assert_eq!(e["params"]["function"], function);
        assert_eq!(e["hint"], error::text("error-kernel-answer-hint").unwrap());
        assert!(orders(&f).is_empty());
    }
}

#[test]
fn a_built_in_object_without_its_edition_stops_the_run() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let id = id(&f, ROOM_BUILTIN, "standard-1");
    f.state
        .borrow_mut()
        .store
        .objects
        .get_mut(&id)
        .unwrap()
        .attrs
        .remove("edition");
    f.state.borrow_mut().calls.clear();
    let e: Value =
        serde_json::from_str(&run_setup(&f, "upgrade", &test_package()).unwrap_err()).unwrap();
    assert_eq!(e["error_id"], "colors.kernel_answer");
    assert_eq!(e["params"]["function"], "query");
    assert!(orders(&f).is_empty());
}

#[test]
fn the_search_for_built_in_schemes_follows_every_page() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    f.state.borrow_mut().page_cap = Some(2);
    f.state.borrow_mut().calls.clear();
    let out = run_setup(&f, "upgrade", &package()).unwrap();
    assert_eq!(out, answer(&[], false));
    let scheme_pages = f
        .calls()
        .iter()
        .filter(|c| c.function == "query" && c.arg.starts_with("colors:Scheme "))
        .count();
    assert_eq!(scheme_pages, 4);
    assert!(orders(&f).is_empty());
}

#[test]
fn the_answer_marks_a_test_package() {
    let f = Fake::tenant(CARRIER);
    let params = json!({ "on": "activate", "module": "colors", "version": "0.8.0" });
    let out: Value = serde_json::from_str(&setup::setup(&f, &params, &package()).unwrap()).unwrap();
    assert_eq!(
        out.get("testPackage").is_some(),
        cfg!(feature = "test-package")
    );
}

// The fake fails where the kernel fails.

fn refused(f: &Fake, ops: Value) -> String {
    let before = versions(f);
    let count = f.store().objects.len();
    let e: Value = serde_json::from_str(&f.end(f.order(&ops.to_string())).unwrap_err()).unwrap();
    assert_eq!(versions(f), before, "the order is rolled back");
    assert_eq!(f.store().objects.len(), count);
    e["error_id"].as_str().unwrap().to_string()
}

/// A built-in scheme with key `key` (`<family>-<edition>`), valid for the hook `validate`.
fn scheme_create(name: &str, key: &str, room: &str) -> Value {
    let (ty, mut attrs) = setup::attributes(&package()[0]);
    let (family, edition) = key.rsplit_once('-').expect("<family>-<edition>");
    attrs["key"] = json!(key);
    attrs["family"] = json!(family);
    attrs["edition"] = json!(edition.parse::<u32>().expect("edition"));
    json!({ "op": "create", "ref": name, "room": room, "types": { ty: attrs } })
}

#[test]
fn the_fake_kernel_refuses_and_rolls_back_like_the_kernel() {
    let f = Fake::tenant(CARRIER);
    run_setup(&f, "activate", &package()).unwrap();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let sig = id(&f, ROOM_BUILTIN, "signal-standard-2");
    // a key twice in a room
    assert_eq!(
        refused(&f, json!([scheme_create("a", "standard-1", ROOM_BUILTIN)])),
        "integrity.not_unique"
    );
    // a second configuration, even with complete links
    assert_eq!(
        refused(
            &f,
            json!([
                { "op": "create", "ref": "c", "room": ROOM_CUSTOM, "types": { "colors:Config": {} } },
                { "op": "link", "reference": LINK_SIGNAL, "from": "c", "to": sig },
            ])
        ),
        "config.exists"
    );
    // what the kernel itself refuses at the end of an order: `checkChoice` would answer first
    f.state.borrow_mut().hooks = false;
    // a reference unknown, of the wrong direction, to the wrong type, or a required one missing
    let unknown = json!([scheme_create("a", "x-1", ROOM_BUILTIN),
        { "op": "link", "reference": "colors:Scheme.supersede", "from": "a", "to": std1 }]);
    assert_eq!(refused(&f, unknown), "reference.unknown");
    let reversed = json!([scheme_create("a", "x-1", ROOM_BUILTIN),
        { "op": "link", "reference": LINK_SIGNAL, "from": "a", "to": sig }]);
    assert_eq!(refused(&f, reversed), "reference.wrong_type");
    f.state
        .borrow_mut()
        .store
        .objects
        .retain(|_, o| o.ty != "colors:Config");
    let wrong = json!([
        { "op": "create", "ref": "c", "room": ROOM_CUSTOM, "types": { "colors:Config": {} } },
        { "op": "link", "reference": LINK_SIGNAL, "from": "c", "to": std1 },
    ]);
    assert_eq!(refused(&f, wrong), "reference.wrong_type");
    let no_signal = json!([
        { "op": "create", "ref": "c", "room": ROOM_CUSTOM, "types": { "colors:Config": {} } },
        { "op": "link", "reference": LINK_ALLOWED, "from": "c", "to": std1 },
    ]);
    assert_eq!(refused(&f, no_signal), "integrity.violated");
    // two signal schemes, and an edition superseded twice
    let two = json!([
        { "op": "create", "ref": "c", "room": ROOM_CUSTOM, "types": { "colors:Config": {} } },
        { "op": "link", "reference": LINK_SIGNAL, "from": "c", "to": sig },
        { "op": "link", "reference": LINK_SIGNAL, "from": "c", "to": sig },
    ]);
    assert_eq!(refused(&f, two), "integrity.violated");
    let twice = json!([
        scheme_create("a", "x-1", ROOM_BUILTIN), scheme_create("b", "x-2", ROOM_BUILTIN),
        { "op": "link", "reference": LINK_SUPERSEDES, "from": "a", "to": std1 },
        { "op": "link", "reference": LINK_SUPERSEDES, "from": "b", "to": std1 },
    ]);
    assert_eq!(refused(&f, twice), "integrity.violated");
    // a person neither creates nor freezes in colors-builtin
    let person = Fake {
        state: f.state.clone(),
        me: PERSON.into(),
    };
    assert_eq!(
        refused(&person, json!([scheme_create("a", "x-1", ROOM_BUILTIN)])),
        "rights.denied"
    );
    let freeze = json!([scheme_create("a", "x-1", ROOM_CUSTOM), { "op": "freeze", "id": "a" }]);
    assert_eq!(refused(&person, freeze), "rights.denied");
    // outside a lifecycle order a write to a frozen object is refused, inside it is left out
    f.state.borrow_mut().lifecycle = false;
    let update =
        json!([{ "op": "update", "id": std1, "types": { "colors:Scheme": { "title": "X" } } }]);
    assert_eq!(refused(&f, update.clone()), "object.frozen");
    f.state.borrow_mut().lifecycle = true;
    f.end(f.order(&update.to_string())).unwrap();
    assert_eq!(f.store().frozen_skipped, 1);
    assert_ne!(obj(&f, &std1).attrs["title"], "X");
}

#[test]
fn the_fake_kernel_answers_only_what_the_identity_may_read() {
    let f = Fake::tenant(CARRIER);
    let (ty, attrs) = setup::attributes(&package()[0]);
    let hidden = f.put(&ty, ROOM_OTHER, attrs, false);
    // in the room of a person, which no right at the root reaches
    let room = crate::fake::personal_room(crate::fake::READER);
    let config = f.put("colors:Config", &room, json!({}), false);
    for who in [CARRIER, PERSON] {
        let h = Fake {
            state: f.state.clone(),
            me: who.into(),
        };
        assert!(h.get(&hidden).is_err());
        let page: Value =
            serde_json::from_str(&h.query("colors:Config", r#"{"limit":1}"#).unwrap()).unwrap();
        assert_eq!(page["items"], json!([]));
        let all: Value =
            serde_json::from_str(&h.query("colors:Scheme", r#"{"equals":{}}"#).unwrap()).unwrap();
        assert_eq!(all, json!([]));
    }
    // a configuration the carrier cannot see: setup creates one, the kernel refuses
    let e: Value =
        serde_json::from_str(&run_setup(&f, "upgrade", &package()).unwrap_err()).unwrap();
    assert_eq!(e["error_id"], "config.exists");
    assert_eq!(configs(&f), [config]);
}

#[test]
#[should_panic(expected = "modelled for read, history and delete only")]
fn host_functions_the_flows_do_not_use_are_not_modelled() {
    let _ = Fake::tenant(CARRIER).may("x", "write", None);
}

/// The references of the fake are those of `i3cm/types/colors.ts`: name, holder, target, list,
/// required, the cardinality of the opposite end, and the name of the end at the target.
/// The fake checks values by the attribute types it reads from `i3cm/types/colors.ts`: every
/// `Decimal`, `Int`, `Enum`, `Text`, `boolean` and `Struct` there is read, and the names of the
/// decimal, integer and text attributes and fields are the known ones.
#[test]
fn the_fake_reads_the_value_types_of_colors_ts() {
    use crate::fake::{Field, Vt, colors_types};
    let body = crate::fake::without_comments(include_str!("../../../i3cm/types/colors.ts"));
    fn walk<'a>(fields: &'a [Field], out: &mut Vec<(&'a str, &'a Vt)>) {
        for f in fields {
            out.push((&f.name, &f.vt));
            if let Vt::Struct(inner) = &f.vt {
                walk(inner, out);
            }
        }
    }
    let mut all = Vec::new();
    for t in colors_types() {
        walk(&t.fields, &mut all);
    }
    let count = |p: fn(&Vt) -> bool| all.iter().filter(|(_, v)| p(v)).count();
    assert_eq!(
        count(|v| matches!(v, Vt::Dec(_))),
        body.matches("Decimal<").count()
    );
    assert_eq!(
        count(|v| matches!(v, Vt::Int)),
        body.matches(": Int;").count()
    );
    assert_eq!(
        count(|v| matches!(v, Vt::Enum(_))),
        body.matches("Enum<").count()
    );
    assert_eq!(
        count(|v| matches!(v, Vt::Text(_))),
        body.matches("Text<").count()
    );
    assert_eq!(
        count(|v| matches!(v, Vt::Bool)),
        body.matches(": boolean").count()
    );
    assert_eq!(
        count(|v| matches!(v, Vt::Struct(_))),
        body.matches("Struct<").count()
    );
    let names = |p: fn(&Vt) -> bool| {
        let mut n: Vec<&str> = all.iter().filter(|(_, v)| p(v)).map(|(n, _)| *n).collect();
        n.sort();
        n.dedup();
        n
    };
    let mut decimals = vec![
        "l",
        "c",
        "h",
        "darkL",
        "darkC",
        "darkH",
        "amount",
        "chroma",
        "l0",
        "l1",
        "cf",
        "add",
        "min",
        "max",
        "surfaceLight",
        "surfaceDark",
    ];
    decimals.sort();
    assert_eq!(names(|v| matches!(v, Vt::Dec(_))), decimals);
    assert_eq!(
        names(|v| matches!(v, Vt::Int)),
        ["edition", "format", "length"]
    );
    assert_eq!(names(|v| matches!(v, Vt::Text(_))), ["summary"]);
    let scales: Vec<(&str, u32)> = all
        .iter()
        .filter_map(|(n, v)| match v {
            Vt::Dec(s) if ["h", "darkH", "surfaceLight", "surfaceDark"].contains(n) => {
                Some((*n, *s))
            }
            Vt::Dec(s) => {
                assert_eq!(*s, 5, "{n}");
                None
            }
            _ => None,
        })
        .collect();
    assert!(scales.iter().all(|(_, s)| *s == 2), "{scales:?}");
    let names_of = |t: &str| -> Vec<String> {
        colors_types()
            .iter()
            .find(|d| d.name == t)
            .unwrap()
            .fields
            .iter()
            .map(|f| f.name.clone())
            .collect()
    };
    assert_eq!(
        names_of("colors:Scheme"),
        [
            "key",
            "family",
            "title",
            "summary",
            "colorModel",
            "derivation",
            "format",
            "builtin",
            "edition"
        ]
    );
    assert_eq!(
        names_of("colors:SignalScheme"),
        ["classes", "darkRule", "surfaceLight", "surfaceDark"]
    );
}

/// The fake answers values as the kernel's `normalize` does.
#[test]
fn the_fake_normalizes_values_as_the_kernel() {
    use crate::fake::{Vt, normalize};
    let ok = |vt: &Vt, v: Value| normalize(vt, "x", &v).unwrap();
    let reason = |vt: &Vt, v: Value| {
        let e: Value = serde_json::from_str(&normalize(vt, "x", &v).unwrap_err()).unwrap();
        assert_eq!(e["error_id"], "value.invalid");
        e["params"]["reason"].as_str().unwrap().to_string()
    };
    assert_eq!(ok(&Vt::Int, json!(5)), json!(5));
    assert_eq!(reason(&Vt::Int, json!("5")), "integer expected");
    assert_eq!(reason(&Vt::Int, json!(5.0)), "integer expected");
    let d = Vt::Dec(5);
    assert_eq!(ok(&d, json!(0.67176)), json!("0.67176"));
    assert_eq!(ok(&d, json!("0.50")), json!("0.50"));
    assert_eq!(ok(&d, json!(".5")), json!("0.5"));
    assert_eq!(ok(&d, json!(1)), json!("1"));
    assert_eq!(reason(&d, json!(0.671764321)), "too many decimal places");
    assert_eq!(
        reason(&Vt::Dec(2), json!("25.125")),
        "too many decimal places"
    );
    assert_eq!(reason(&d, json!("abc")), "decimal expected");
    assert_eq!(reason(&d, json!(true)), "decimal expected");
    let e = Vt::Enum(vec!["light".into(), "dark".into()]);
    assert_eq!(ok(&e, json!("dark")), json!("dark"));
    assert_eq!(reason(&e, json!("grey")), "value not in enum");
    let t = Vt::Text(vec!["MD".into()]);
    let md = json!({ "format": "MD", "content": "x" });
    assert_eq!(ok(&t, json!("x")), md);
    assert_eq!(ok(&t, json!({ "content": "x" })), md);
    assert_eq!(ok(&t, md.clone()), md);
    assert_eq!(
        reason(&t, json!({ "format": "HTML", "content": "x" })),
        "text format not allowed"
    );
    assert_eq!(reason(&t, json!({ "format": "MD" })), "content missing");
    let s = Vt::Struct(vec![
        crate::fake::Field {
            name: "l".into(),
            required: true,
            list: false,
            vt: Vt::Dec(5),
        },
        crate::fake::Field {
            name: "darkL".into(),
            required: false,
            list: false,
            vt: Vt::Dec(5),
        },
    ]);
    assert_eq!(
        ok(&s, json!({ "l": 0.5, "darkL": null })),
        json!({ "l": "0.5" })
    );
    assert_eq!(reason(&s, json!({ "darkL": 0.5 })), "struct field missing");
    assert_eq!(reason(&s, json!({ "l": null })), "struct field missing");
    assert_eq!(
        reason(&s, json!({ "l": 0.5, "foo": 1 })),
        "unknown struct field"
    );
}

#[test]
fn the_fake_knows_the_references_of_the_types() {
    let source = include_str!("../../../i3cm/types/colors.ts");
    let mut found = Vec::new();
    let mut class = "";
    for line in source.lines() {
        let line = line.trim();
        if let Some(rest) = line
            .split("class ")
            .nth(1)
            .filter(|_| line.starts_with("export"))
        {
            class = rest.split_whitespace().next().unwrap();
            continue;
        }
        let Some((left, right)) = line.split_once(": Ref<") else {
            continue;
        };
        let field = left.split_whitespace().last().unwrap();
        let name = field.trim_end_matches(['!', '?']);
        let required = !field.ends_with('?') && !right.trim_end_matches(';').ends_with("[]");
        let args: Vec<&str> = right
            .split('>')
            .next()
            .unwrap()
            .split(',')
            .map(str::trim)
            .collect();
        let most = match args.get(2).map(|c| c.trim_matches('"')) {
            Some("0..1") | Some("1") => Some(1),
            _ => None,
        };
        found.push((
            format!("colors:{class}.{name}"),
            format!("colors:{class}"),
            format!("colors:{}", args[0]),
            right.trim_end_matches(';').ends_with("[]"),
            required,
            most,
            args[1].trim_matches('"').to_string(),
        ));
    }
    let known: Vec<_> = REFERENCES
        .iter()
        .filter(|r| r.0.starts_with("colors:"))
        .map(|r| {
            (
                r.0.to_string(),
                r.1.to_string(),
                r.2.to_string(),
                r.3,
                r.4,
                r.5,
                r.6.to_string(),
            )
        })
        .collect();
    assert_eq!(found, known);
    // the links setup makes are references of the model
    for (reference, _) in setup::DEFAULTS {
        assert!(REFERENCES.iter().any(|r| r.0 == reference), "{reference}");
    }
    assert!(REFERENCES.iter().any(|r| r.0 == LINK_SUPERSEDES));
}

/// The guard test below rests on the line parser of the fake: it must have read every profile and
/// every right of the manifest, each right whole, and every `includes` must name a profile it read.
#[test]
fn the_manifest_parser_reads_every_profile_and_right() {
    let section = crate::fake::profiles_section();
    let profiles = crate::fake::manifest_profiles();
    assert_eq!(profiles.len(), section.matches("assign:").count());
    let parsed: usize = profiles.iter().map(|(_, _, r)| r.len()).sum();
    let plus = section.matches("sign: \"+\"").count();
    assert_eq!(parsed, plus, "rights with sign +");
    // `assign:` contains `sign:`
    let signs = section.matches("sign:").count() - section.matches("assign:").count();
    assert_eq!(
        signs,
        plus + section.matches("sign: \"-\"").count(),
        "every sign is + or -"
    );
    for (name, includes, rights) in &profiles {
        for r in rights {
            assert!(
                !r.arts.is_empty() && !r.types.is_empty() && !r.room.is_empty(),
                "{name}: a right not read whole: {r:?}"
            );
        }
        for i in includes {
            assert!(
                profiles.iter().any(|(n, ..)| n == i),
                "{name} includes {i}, which was not read"
            );
        }
    }
}

/// The module tells that a scheme lies in `colors-builtin` by `may(id, "history")` when a view
/// names no rooms. That holds only while no profile grants `history` (or every art, `*`) on a
/// scheme type (or every type, `*`) anywhere else, directly or through `includes`, and while the
/// module grants no right on `base:Room`. Do not loosen this test to give designers `history` on
/// their own schemes in `colors`: change how the room is told first (`setup::lies_in`).
#[test]
fn history_on_schemes_only_in_colors_builtin() {
    let schemes = [
        "colors:Scheme",
        "colors:BaseScheme",
        "colors:SignalScheme",
        "*",
    ];
    let profiles = crate::fake::manifest_profiles();
    assert!(profiles.len() >= 4);
    for (name, ..) in &profiles {
        for r in profile_rights(name) {
            let history = r.arts.iter().any(|a| a == "history" || a == "*");
            let on_schemes = r.types.iter().any(|t| schemes.contains(&t.as_str()));
            assert!(
                !(history && on_schemes && r.room != "colors-builtin"),
                "{name} grants history on schemes in {}",
                r.room
            );
            assert!(
                !r.types.iter().any(|t| t == "base:Room"),
                "{name} grants a right on base:Room"
            );
        }
    }
    let keeper = profile_rights("colors:keeper");
    for ty in &schemes[..3] {
        assert!(
            keeper.iter().any(|r| r.arts.iter().any(|a| a == "history")
                && r.types.iter().any(|t| t == ty)
                && r.room == "colors-builtin"),
            "keeper: history on {ty} in colors-builtin"
        );
    }
}
