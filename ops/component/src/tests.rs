//! The flows of the component against the fake host: `setup` in a fresh tenant, a second run, a
//! tenant with an earlier edition, custom schemes that carry the key of an edition, a clone of a
//! built-in scheme, and the error form.

use colors_logic::Scheme;
use serde_json::{Value, json};

use crate::error;
use crate::fake::{CARRIER, Call, Fake, PERSON, ROOM_BUILTIN, ROOM_CUSTOM};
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
    setup::setup(f, &params, package).map(|s| serde_json::from_str(&s).unwrap())
}

/// Keys in a room, sorted.
fn keys_in(f: &Fake, room: &str) -> Vec<String> {
    let s = f.state.borrow();
    let mut keys: Vec<String> = s
        .objects
        .values()
        .filter(|o| o.room == room && o.attrs.contains_key("key"))
        .map(|o| o.attrs["key"].as_str().unwrap().to_string())
        .collect();
    keys.sort();
    keys
}

fn id(f: &Fake, room: &str, key: &str) -> String {
    f.state.borrow().by_key(room, key).expect(key)
}

fn links(f: &Fake, id: &str, reference: &str) -> Vec<String> {
    f.state.borrow().objects[id]
        .links
        .get(reference)
        .cloned()
        .unwrap_or_default()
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
/// configuration naming the newest editions of the default families.
fn tenant_with(schemes: &[&Scheme]) -> Fake {
    let f = Fake::tenant(PERSON);
    for s in schemes {
        let (ty, attrs) = setup::attributes(s);
        f.put(&ty, ROOM_BUILTIN, attrs, true);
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
    f.state
        .borrow()
        .objects
        .iter()
        .map(|(id, o)| (id.clone(), o.version))
        .collect()
}

#[test]
fn fresh_tenant_gets_the_newest_editions_frozen_and_a_configuration() {
    let f = Fake::tenant(PERSON);
    let out = run_setup(&f, "activate", &package()).unwrap();
    assert_eq!(out["config"], json!(true));
    assert_eq!(out["created"].as_array().unwrap().len(), 7);
    assert_eq!(keys_in(&f, ROOM_BUILTIN), FRESH);
    assert!(keys_in(&f, ROOM_CUSTOM).is_empty());
    let s = f.state.borrow();
    for o in s.objects.values().filter(|o| o.room == ROOM_BUILTIN) {
        assert!(o.frozen);
        assert_eq!(o.attrs["builtin"], json!(true));
        assert!(!o.links.contains_key(LINK_SUPERSEDES));
    }
    drop(s);
    let configs = f.state.borrow().ids_of("colors:Config");
    assert_eq!(configs.len(), 1);
    let config = &configs[0];
    assert_eq!(f.state.borrow().objects[config].room, ROOM_CUSTOM);
    assert!(!f.state.borrow().objects[config].frozen);
    let b = |k: &str| id(&f, ROOM_BUILTIN, k);
    assert_eq!(links(&f, config, LINK_COLOR_SCHEME), [b("standard-1")]);
    assert_eq!(
        links(&f, config, LINK_ALLOWED),
        [b("office-1"), b("contrast-1")]
    );
    assert_eq!(links(&f, config, LINK_SIGNAL), [b("signal-standard-2")]);
    assert_eq!(links(&f, config, LINK_CONTRAST), [b("contrast-1")]);
    assert!(f.state.borrow().not_unique.is_empty());
}

#[test]
fn setup_works_as_the_carrier_in_one_order() {
    let f = Fake::tenant(PERSON);
    run_setup(&f, "activate", &package()).unwrap();
    let calls = f.calls();
    assert_eq!(
        calls[0],
        Call {
            who: PERSON.into(),
            function: "impersonate",
            arg: "system".into()
        }
    );
    assert!(calls[1..].iter().all(|c| c.who == CARRIER));
    let functions: Vec<&str> = calls[1..].iter().map(|c| c.function).collect();
    assert_eq!(functions, ["rooms", "query", "query", "order"]);
    assert!(calls[2].arg.starts_with("colors:Scheme "));
    assert!(calls[2].arg.contains(r#""builtin":true"#));
    assert!(calls[3].arg.starts_with("colors:Config "));
}

#[test]
fn a_second_run_writes_nothing() {
    let f = Fake::tenant(PERSON);
    run_setup(&f, "activate", &package()).unwrap();
    let before = versions(&f);
    f.state.borrow_mut().calls.clear();
    for on in ["activate", "upgrade"] {
        let out = run_setup(&f, on, &package()).unwrap();
        assert_eq!(out, json!({ "created": [], "config": false }));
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
    assert_eq!(
        out,
        json!({ "created": ["signal-standard-2"], "config": false })
    );
    let second = id(&f, ROOM_BUILTIN, "signal-standard-2");
    assert_eq!(links(&f, &second, LINK_SUPERSEDES), [first.as_str()]);
    assert!(f.state.borrow().objects[&second].frozen);
    // every object that existed is unchanged, the configuration still names edition 1
    let after = versions(&f);
    for (id, v) in &before {
        assert!(after.contains(&(id.clone(), *v)), "{id} changed");
    }
    let config = f.state.borrow().ids_of("colors:Config")[0].clone();
    assert_eq!(links(&f, &config, LINK_SIGNAL), [first]);
    assert_eq!(f.state.borrow().frozen_skipped, 0);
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
    assert!(
        f.state
            .borrow()
            .by_key(ROOM_BUILTIN, "standard-2")
            .is_none()
    );
}

#[test]
fn custom_schemes_with_the_key_of_an_edition_never_count() {
    let f = Fake::tenant(PERSON);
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
    assert_eq!(out, json!({ "created": ["standard-2"], "config": false }));
    let second = id(&f, ROOM_BUILTIN, "standard-2");
    assert_eq!(
        links(&f, &second, LINK_SUPERSEDES),
        [id(&f, ROOM_BUILTIN, "standard-1")]
    );
    assert!(f.state.borrow().not_unique.is_empty());
    for c in &customs {
        let v = before.iter().find(|(i, _)| i == c).unwrap().1;
        assert_eq!(f.state.borrow().objects[c].version, v);
        assert!(f.state.borrow().objects[c].links.is_empty());
    }
}

#[test]
fn a_fresh_tenant_with_two_editions_in_the_package_gets_only_the_newest() {
    let f = Fake::tenant(PERSON);
    let out = run_setup(&f, "activate", &test_package()).unwrap();
    assert_eq!(out["created"].as_array().unwrap().len(), 7);
    let keys = keys_in(&f, ROOM_BUILTIN);
    assert!(keys.contains(&"standard-2".to_string()));
    assert!(!keys.contains(&"standard-1".to_string()));
    let second = id(&f, ROOM_BUILTIN, "standard-2");
    assert!(links(&f, &second, LINK_SUPERSEDES).is_empty());
    let config = f.state.borrow().ids_of("colors:Config")[0].clone();
    assert_eq!(links(&f, &config, LINK_COLOR_SCHEME), [second]);
}

#[test]
fn a_clone_keeps_its_values_and_origin() {
    let f = Fake::tenant(PERSON);
    run_setup(&f, "activate", &package()).unwrap();
    let first = id(&f, ROOM_BUILTIN, "standard-1");
    let source = colors_logic::builtin_family("standard").unwrap();
    let copy = colors_logic::rules::clone_scheme(&source, &first, "Ours", None, &[]).unwrap();
    let (ty, attrs) = setup::attributes(&copy);
    let clone = f.put(&ty, ROOM_CUSTOM, attrs.clone(), false);
    f.put_link("colors:Scheme.origin", &clone, &first);
    let version = f.state.borrow().objects[&clone].version;
    run_setup(&f, "upgrade", &test_package()).unwrap();
    let s = f.state.borrow();
    let o = &s.objects[&clone];
    assert_eq!(Value::Object(o.attrs.clone()), attrs);
    assert_eq!(o.version, version);
    assert_eq!(o.links["colors:Scheme.origin"], [first]);
}

#[test]
fn an_older_package_than_the_tenant_writes_nothing() {
    let f = Fake::tenant(PERSON);
    run_setup(&f, "activate", &test_package()).unwrap();
    f.state.borrow_mut().calls.clear();
    let out = run_setup(&f, "upgrade", &package()).unwrap();
    assert_eq!(out, json!({ "created": [], "config": false }));
    assert!(orders(&f).is_empty());
}

#[test]
fn an_existing_configuration_is_left_alone() {
    let f = Fake::tenant(PERSON);
    let config = f.put("colors:Config", ROOM_CUSTOM, json!({}), false);
    let out = run_setup(&f, "activate", &package()).unwrap();
    assert_eq!(out["config"], json!(false));
    assert_eq!(f.state.borrow().ids_of("colors:Config"), [config.as_str()]);
    assert!(f.state.borrow().objects[&config].links.is_empty());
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
    let f = Fake::tenant(PERSON);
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
    let f = Fake::tenant(PERSON);
    let e: Value = serde_json::from_str(&run_setup(&f, "create", &package()).unwrap_err()).unwrap();
    assert_eq!(e["error_id"], "colors.lifecycle_event");
    assert_eq!(e["params"]["field"], "on");
    assert_eq!(e["status"], 400);
    assert!(f.calls().is_empty());
}

#[test]
fn kernel_errors_pass_through_unchanged() {
    let f = Fake::tenant(PERSON);
    f.state.borrow_mut().may_impersonate = false;
    let e = run_setup(&f, "activate", &package()).unwrap_err();
    let v: Value = serde_json::from_str(&e).unwrap();
    assert_eq!(v["error_id"], "module.impersonate_denied");

    let f = Fake::tenant(PERSON);
    let refused =
        json!({ "error_id": "config.exists", "description": "x", "params": {}, "status": 409 })
            .to_string();
    f.state.borrow_mut().fail_order = Some(refused.clone());
    assert_eq!(run_setup(&f, "activate", &package()).unwrap_err(), refused);
}

#[test]
fn run_dispatches_and_refuses_unknown_operations() {
    let f = Fake::tenant(PERSON);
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
    assert_eq!(e["status"], 400);
    assert_eq!(
        e["description"],
        error::text("error-unknown-operation").unwrap()
    );
    assert!(e["hint"].as_str().unwrap().contains("setup"));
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
fn every_error_has_an_english_text_and_hint() {
    let ids = [
        "colors.builtin_readonly",
        "colors.key",
        "colors.length",
        "colors.value_range",
        "colors.value_enum",
        "colors.text_length",
        "colors.rules",
        "colors.texts",
        "colors.lock",
        "colors.signal_classes",
        "colors.signal_icon_duplicate",
        "colors.logo_type",
        "colors.logo_size",
        "colors.logo_svg",
        "colors.in_use",
        "colors.config_scheme",
        "colors.not_allowed",
        "colors.format",
        "colors.definition",
        "colors.too_large",
        "colors.no_access",
        "colors.unknown_operation",
        "colors.lifecycle_event",
        "colors.kernel_answer",
    ];
    for id in ids {
        let key = error::text_key(id);
        assert!(error::text(&key).is_some(), "{key}");
        assert!(error::text(&format!("{key}-hint")).is_some(), "{key}-hint");
    }
    assert_eq!(error::status("colors.no_access"), 404);
    assert_eq!(error::status("colors.definition"), 400);
    assert_eq!(error::status("colors.too_large"), 400);
    assert_eq!(error::status("colors.value_range"), 422);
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
    let f = Fake::tenant(PERSON);
    run_setup(&f, "activate", &package()).unwrap();
    let id = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let view = f.state.borrow().view(&id);
    let e = setup::edition_in(&view, ROOM_BUILTIN).unwrap();
    assert_eq!(
        (e.key.as_str(), e.family.as_str(), e.edition),
        ("signal-standard-2", "signal-standard", 2)
    );
    assert!(setup::edition_in(&view, ROOM_CUSTOM).is_none());
}
