//! The operations `check`, `preview` and `clone` against the fake host: the active modules from
//! `modules()`, a signal scheme on the paper of the tenant's default, the definition of `preview`
//! through the operation, copies with running numbers, and that all three work only as the
//! caller and the two data sources write nothing.

use colors_logic::{BaseScheme, Module, Scheme};
use serde_json::{Value, json};

use crate::fake::{
    CARRIER, CLONED_FROM, Fake, GUARDIAN, OUTSIDER, PERSON, READER, ROOM_BUILTIN, ROOM_CUSTOM,
    ROOM_OTHER, Right,
};
use crate::setup::{self, LINK_COLOR_SCHEME};

fn activate() -> Value {
    json!({ "on": "activate", "module": "colors", "version": "0.9.0" })
}

/// A tenant after `setup`, with no calls recorded; orders are no longer lifecycle orders.
fn tenant() -> Fake {
    let f = Fake::tenant(CARRIER);
    f.end(setup::setup(&f, &activate(), colors_logic::builtin()))
        .unwrap();
    {
        let mut s = f.state.borrow_mut();
        s.calls.clear();
        s.lifecycle = false;
    }
    f
}

/// Runs `op` as `who` with the text of a request, as the kernel does: it parses the request and
/// hands the parameters over as compact JSON (a key given twice is then given once, the last
/// value); `check` and `preview` as data sources, and the order ends with the operation.
fn raw(f: &Fake, who: &str, op: &str, request: &str) -> Result<Value, Value> {
    let params = serde_json::from_str::<Value>(request)
        .map(|v| v.to_string())
        .unwrap_or_else(|_| request.to_string());
    let h = f.as_(who);
    f.state.borrow_mut().read_only = op != "clone";
    let r = h.end(crate::run(&h, op, &params));
    f.state.borrow_mut().read_only = false;
    let parse = |s: String| serde_json::from_str::<Value>(&s).expect("JSON");
    r.map(parse).map_err(parse)
}

fn run(f: &Fake, who: &str, op: &str, params: Value) -> Result<Value, Value> {
    raw(f, who, op, &params.to_string())
}

fn id(f: &Fake, room: &str, key: &str) -> String {
    f.store().by_key(room, key).expect(key)
}

fn builtin(family: &str) -> Scheme {
    colors_logic::builtin_family(family).expect(family)
}

fn base_of(s: Scheme) -> BaseScheme {
    match s {
        Scheme::Base(b) => b,
        Scheme::Signal(_) => panic!("base scheme"),
    }
}

fn module(name: &str, start: Option<i64>) -> Module {
    Module {
        name: name.into(),
        start,
    }
}

/// The JSON of a result of the logic crate.
fn value(r: &colors_logic::CheckResult) -> Value {
    serde_json::to_value(r).unwrap()
}

/// A check result without the fields of the stored objects.
fn findings_only(mut v: Value) -> Value {
    for k in ["scheme", "version", "link", "base"] {
        v.as_object_mut().unwrap().remove(k);
    }
    v
}

/// Puts a custom copy of a built-in base scheme into `colors`, with `change` applied.
fn custom_base(f: &Fake, key: &str, change: impl Fn(&mut BaseScheme)) -> String {
    let source = builtin("standard");
    let copy = colors_logic::rules::clone_scheme(&source, "x", "Own", Some(key), &[]).unwrap();
    let mut b = base_of(copy);
    b.origin = None;
    change(&mut b);
    let (ty, attrs) = setup::attributes(&Scheme::Base(b));
    f.put(&ty, ROOM_CUSTOM, attrs, false)
}

/// Points the tenant's default (`colorScheme` of the configuration) at `target`.
fn set_default(f: &Fake, target: &str) {
    let mut s = f.state.borrow_mut();
    let config = s.store.ids_of("colors:Config")[0].clone();
    let o = s.store.objects.get_mut(&config).unwrap();
    o.links
        .insert(LINK_COLOR_SCHEME.into(), vec![target.into()]);
}

fn functions(f: &Fake) -> Vec<(String, &'static str)> {
    f.calls().into_iter().map(|c| (c.who, c.function)).collect()
}

// check

/// Without `modules`, the active modules of the tenant from `modules()`, as the kernel lists them:
/// an inactive module does not count, one without `color` counts as without start, and the
/// kernel's own entry `base` (without `color`) is left out.
#[test]
fn check_reads_the_active_modules_from_the_host() {
    let f = tenant();
    f.state.borrow_mut().modules = json!([
        { "name": "base", "active": true, "mandatory": true, "color": null },
        { "name": "tasks", "active": true, "mandatory": true, "color": { "start": 1 } },
        { "name": "old", "active": false, "mandatory": false, "color": { "start": 5 } },
        { "name": "probe", "active": true, "mandatory": false, "color": null },
        { "name": "colors", "active": true, "mandatory": true, "color": { "start": 22 } },
    ]);
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let out = run(&f, READER, "check", json!({ "scheme": std1 })).unwrap();
    assert_eq!(out["modulesWithoutStart"], 1);
    assert!(out.get("skipped").is_none());
    for c in ["start.same", "start.near", "start.distance", "cvd.start"] {
        assert!(out["summary"].get(c).is_some(), "{c}");
    }
    let modules = [
        module("tasks", Some(1)),
        module("probe", None),
        module("colors", Some(22)),
    ];
    let expected = colors_logic::check_base(&base_of(builtin("standard")), Some(&modules)).unwrap();
    assert_eq!(findings_only(out.clone()), value(&expected));
    assert_eq!(out["scheme"], json!(std1));
    assert_eq!(out["version"], json!(f.store().objects[&std1].version));
    assert_eq!(out["link"], json!(format!("#a=_id&n=o:{std1}")));
    assert!(out.get("base").is_none());

    // the probe module switched off: no module without a start number
    f.state.borrow_mut().modules[3]["active"] = json!(false);
    let out = run(&f, READER, "check", json!({ "scheme": std1 })).unwrap();
    assert_eq!(out["modulesWithoutStart"], 0);
    assert!(out.get("skipped").is_none());
}

/// Given modules are used as they are; `modules()` is not called.
#[test]
fn check_takes_given_modules_without_asking_the_host() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let given = json!([{ "name": "tasks", "start": 1 }, { "name": "mail", "start": null }]);
    let out = run(
        &f,
        READER,
        "check",
        json!({ "scheme": std1, "modules": given }),
    )
    .unwrap();
    assert_eq!(out["modulesWithoutStart"], 1);
    assert!(!functions(&f).iter().any(|(_, func)| *func == "modules"));
    let expected = colors_logic::check_base(
        &base_of(builtin("standard")),
        Some(&[module("tasks", Some(1)), module("mail", None)]),
    )
    .unwrap();
    assert_eq!(findings_only(out), value(&expected));
}

/// Only when `modules()` fails are the start-number checks skipped; an answer of another form
/// stops the check.
#[test]
fn check_skips_the_start_numbers_only_when_modules_fails() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    f.state
        .borrow_mut()
        .failures
        .insert("modules".into(), json!({ "error_id": "x" }).to_string());
    let out = run(&f, READER, "check", json!({ "scheme": std1 })).unwrap();
    assert_eq!(out["skipped"], json!(["modules"]));
    assert!(out.get("modulesWithoutStart").is_none());
    assert!(out["summary"].get("start.same").is_none());

    f.state.borrow_mut().failures.clear();
    f.state.borrow_mut().modules = json!({ "name": "tasks" });
    let e = run(&f, READER, "check", json!({ "scheme": std1 })).unwrap_err();
    assert_eq!(e["error_id"], "colors.kernel_answer");
    assert_eq!(e["params"]["function"], "modules");
    f.state.borrow_mut().modules =
        json!([{ "name": "tasks", "active": true, "color": { "start": "1" } }]);
    let e = run(&f, READER, "check", json!({ "scheme": std1 })).unwrap_err();
    assert_eq!(e["error_id"], "colors.kernel_answer");
}

/// A signal scheme without `base` is checked on the paper of the
/// tenant's default base scheme, not on the built-in `standard`, and the result names it; the same
/// result as with that scheme named.
#[test]
fn a_signal_scheme_is_checked_on_the_paper_of_the_tenants_default() {
    let f = tenant();
    let own = custom_base(&f, "grey-paper", |b| b.paper_light.l = 0.90);
    set_default(&f, &own);
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let implicit = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    let explicit = run(
        &f,
        READER,
        "check",
        json!({ "scheme": signal, "base": own }),
    )
    .unwrap();
    assert_eq!(implicit, explicit);
    let version = f.store().objects[&own].version;
    assert_eq!(implicit["base"], json!({ "id": own, "version": version }));

    let Scheme::Signal(sig) = builtin("signal-standard") else {
        panic!()
    };
    let paper = base_of(builtin("standard"));
    let mut grey = paper.clone();
    grey.paper_light.l = 0.90;
    let on_grey = colors_logic::check_signal(&sig, &grey).unwrap();
    let on_standard = colors_logic::check_signal(&sig, &paper).unwrap();
    assert_eq!(findings_only(implicit.clone()), value(&on_grey));
    assert_ne!(value(&on_grey), value(&on_standard));
    assert_ne!(
        implicit["summary"]["signal.color"]["worst"],
        value(&on_standard)["summary"]["signal.color"]["worst"]
    );
}

/// The default as the reader sees it: without a configuration the newest `standard` in
/// `colors-builtin`; a superseded built-in edition as default counts as the newest edition of
/// its family.
#[test]
fn the_default_without_configuration_and_with_a_superseded_edition() {
    let f = tenant();
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    // a second edition of standard, as an upgrade with the test package creates it
    {
        f.state.borrow_mut().lifecycle = true;
        let upgrade =
            json!({ "on": "upgrade", "module": "colors", "from": "0.8.0", "to": "0.9.0" });
        f.end(setup::setup(
            &f,
            &upgrade,
            &crate::with_second_standard(colors_logic::builtin()),
        ))
        .unwrap();
        f.state.borrow_mut().lifecycle = false;
    }
    let std2 = id(&f, ROOM_BUILTIN, "standard-2");
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(
        out["base"]["id"],
        json!(std2),
        "the configuration names standard-1"
    );

    // a custom scheme in colors with the family standard does not count
    custom_base(&f, "standard-9", |b| b.family = "standard".into());
    // an object with builtin true that is not frozen is no built-in edition
    let (ty, mut attrs) = setup::attributes(
        &crate::with_second_standard(colors_logic::builtin())
            .into_iter()
            .find(|s| s.key() == "standard-2")
            .unwrap(),
    );
    attrs["key"] = json!("standard-3");
    attrs["edition"] = json!(3);
    f.put(&ty, ROOM_BUILTIN, attrs, false);
    f.state
        .borrow_mut()
        .store
        .objects
        .retain(|_, o| o.ty != "colors:Config");
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(
        out["base"]["id"],
        json!(std2),
        "no configuration: newest standard"
    );
}

/// A caller who can read the signal scheme but no base scheme: `colors.no_access`.
#[test]
fn no_readable_base_scheme_is_no_access() {
    let f = Fake::tenant(CARRIER);
    let (ty, attrs) = setup::attributes(&builtin("signal-standard"));
    let signal = f.put(&ty, ROOM_BUILTIN, attrs, true);
    let e = run(&f, READER, "check", json!({ "scheme": signal })).unwrap_err();
    assert_eq!(e["error_id"], "colors.no_access");
    assert_eq!(e["status"], 404);
}

/// A caller without `colors:reader` cannot check; the kernel's error passes
/// unchanged.
#[test]
fn check_without_read_access_is_refused_by_the_kernel() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let e = run(&f, OUTSIDER, "check", json!({ "scheme": std1 })).unwrap_err();
    assert_eq!(e["error_id"], "object.not_found");
    assert_eq!(e["status"], 404);
}

/// Parameters of the wrong kind, and objects of the wrong kind.
#[test]
fn check_refuses_wrong_parameters() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let config = f.store().ids_of("colors:Config")[0].clone();
    let field = |params: Value| {
        let e = run(&f, READER, "check", params).unwrap_err();
        assert_eq!(e["error_id"], "colors.params");
        assert_eq!(e["status"], 400);
        e["params"]["field"].as_str().unwrap().to_string()
    };
    assert_eq!(field(json!({})), "scheme");
    assert_eq!(field(json!({ "scheme": 3 })), "scheme");
    assert_eq!(field(json!({ "scheme": config })), "scheme");
    assert_eq!(field(json!({ "scheme": signal, "base": signal })), "base");
    assert_eq!(field(json!({ "scheme": signal, "base": [std1] })), "base");
    assert_eq!(
        field(json!({ "scheme": std1, "modules": [{ "start": 1 }] })),
        "modules"
    );
    assert_eq!(
        field(json!({ "scheme": std1, "modules": "tasks" })),
        "modules"
    );
    // too many modules: the limit of the logic crate, also for a signal scheme
    let many: Vec<Value> = (0..201)
        .map(|i| json!({ "name": format!("m{i}"), "start": i }))
        .collect();
    for s in [&std1, &signal] {
        let e = run(&f, READER, "check", json!({ "scheme": s, "modules": many })).unwrap_err();
        assert_eq!(e["error_id"], "colors.too_large");
        assert_eq!(e["params"]["field"], "modules");
    }
    let e = run(
        &f,
        READER,
        "check",
        json!({ "scheme": std1, "modules": many[..200] }),
    )
    .unwrap();
    assert_eq!(e["modulesWithoutStart"], 0);
}

/// A stored scheme with a format this module does not read; `format` comes
/// before everything else, also before attributes this version does not know.
#[test]
fn check_refuses_an_unknown_format() {
    let f = tenant();
    for format in [json!(99), json!(0), json!("99")] {
        let (ty, mut attrs) = setup::attributes(&builtin("standard"));
        attrs["format"] = format;
        attrs["key"] = json!("future");
        attrs["family"] = json!("future");
        attrs["builtin"] = json!(false);
        attrs["edition"] = json!(0);
        attrs["newAttribute"] = json!(true);
        attrs.as_object_mut().unwrap().remove("colors");
        // a scheme of a newer catalog, which this version's types would refuse
        let x = f.put_raw(&ty, ROOM_CUSTOM, attrs);
        let e = run(&f, READER, "check", json!({ "scheme": x })).unwrap_err();
        assert_eq!(e["error_id"], "colors.format");
        assert_eq!(e["params"]["field"], "format");
        assert_eq!(e["status"], 422);
    }
}

/// `check` and `preview` work only as the caller and never write: no `impersonate`, no
/// `order`, and they run on a read-only handle.
#[test]
fn the_data_sources_read_only_as_the_caller() {
    let f = tenant();
    let own = custom_base(&f, "own", |_| {});
    set_default(&f, &own);
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let before = f.store().objects.len();
    run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    run(&f, READER, "check", json!({ "scheme": own })).unwrap();
    let definition = serde_json::to_value(builtin("signal-standard")).unwrap();
    run(&f, READER, "preview", json!({ "definition": definition })).unwrap();
    let calls = functions(&f);
    assert!(calls.iter().all(|(who, _)| who == READER), "{calls:?}");
    assert!(
        !calls
            .iter()
            .any(|(_, func)| *func == "impersonate" || *func == "order")
    );
    assert_eq!(f.store().objects.len(), before);
}

/// The answer carries the fields of the checked object beside the result of the logic crate (the
/// kernel passes the answer on as parsed JSON, so their order is not part of it).
#[test]
fn the_answer_names_the_checked_object() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let out = run(&f, READER, "check", json!({ "scheme": std1 })).unwrap();
    assert_eq!(out["scheme"], json!(std1));
    assert!(out["version"].is_u64());
    assert_eq!(out["link"], json!(format!("#a=_id&n=o:{std1}")));
    assert!(out.get("calc").is_some());
}

// preview

/// A base scheme definition: the values and the findings of the logic crate, with the active
/// modules from the host; nothing stored, so no `scheme`, `version` or `link`.
#[test]
fn preview_of_a_base_scheme() {
    let f = tenant();
    let mut definition = serde_json::to_value(builtin("standard")).unwrap();
    definition["key"] = json!("draft");
    definition["family"] = json!("draft");
    definition["builtin"] = json!(false);
    definition["edition"] = json!(0);
    let out = run(&f, READER, "preview", json!({ "definition": definition })).unwrap();
    let mut b = base_of(builtin("standard"));
    (b.key, b.family, b.builtin, b.edition) = ("draft".into(), "draft".into(), false, 0);
    let resolved: Value =
        serde_json::from_str(&colors_logic::resolve_json(&b, None).unwrap()).unwrap();
    assert_eq!(out["resolve"], resolved);
    let modules = [module("tasks", Some(1)), module("colors", Some(22))];
    let expected = colors_logic::check_base(&b, Some(&modules)).unwrap();
    assert_eq!(out["check"], value(&expected));
    for k in ["scheme", "version", "link", "base"] {
        assert!(out["check"].get(k).is_none(), "{k}");
    }
}

/// A signal scheme definition: resolved and checked on the tenant's default, or on `base`; the
/// check names the base scheme.
#[test]
fn preview_of_a_signal_scheme() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let own = custom_base(&f, "dark-paper", |b| b.paper_dark.l = 0.30);
    let definition = serde_json::to_value(builtin("signal-standard")).unwrap();
    let Scheme::Signal(sig) = builtin("signal-standard") else {
        panic!()
    };
    let out = run(&f, READER, "preview", json!({ "definition": definition })).unwrap();
    let version = f.store().objects[&std1].version;
    assert_eq!(
        out["check"]["base"],
        json!({ "id": std1, "version": version })
    );
    let standard = base_of(builtin("standard"));
    let resolved: Value =
        serde_json::from_str(&colors_logic::resolve_json(&standard, Some(&sig)).unwrap()).unwrap();
    assert_eq!(out["resolve"], resolved);
    assert!(out["check"].get("scheme").is_none());

    let out = run(
        &f,
        READER,
        "preview",
        json!({ "definition": definition, "base": own }),
    )
    .unwrap();
    assert_eq!(out["check"]["base"]["id"], json!(own));
    assert_ne!(out["resolve"]["dark"]["paper"], resolved["dark"]["paper"]);
}

/// The definition through the operation: rounding, an invalid enumeration value, the size limits,
/// a key given twice in the request (reduced to one by the kernel), and a missing definition.
#[test]
fn preview_reads_its_definition_strictly() {
    let f = tenant();
    let mut definition = serde_json::to_value(builtin("standard")).unwrap();
    definition["key"] = json!("draft");
    definition["family"] = json!("draft");
    definition["builtin"] = json!(false);
    definition["edition"] = json!(0);
    let short = {
        let mut d = definition.clone();
        d["colors"][0]["l"] = json!("0.67176");
        d
    };
    let long = {
        let mut d = definition.clone();
        d["colors"][0]["l"] = json!("0.671764321");
        d
    };
    let a = run(&f, READER, "preview", json!({ "definition": short })).unwrap();
    let b = run(&f, READER, "preview", json!({ "definition": long })).unwrap();
    assert_eq!(a, b);

    let error = |params: &str| {
        let e = raw(&f, READER, "preview", params).unwrap_err();
        (
            e["error_id"].as_str().unwrap().to_string(),
            e["params"]["field"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    };
    let mut copied = definition.clone();
    copied["colors"][0]["origin"] = json!("copied");
    assert_eq!(
        error(&json!({ "definition": copied }).to_string()),
        ("colors.value_enum".into(), "colors[0].origin".into())
    );
    // a key given twice in the request: the kernel has parsed it, the last value counts
    let text = definition.to_string();
    let twice = format!(
        "{{\"definition\":{},\"x\":1}}",
        text.replacen("{", "{\"title\":\"a\",", 1)
    );
    let once = raw(&f, READER, "preview", &twice).unwrap();
    let plain = run(&f, READER, "preview", json!({ "definition": definition })).unwrap();
    assert_eq!(once, plain);
    // more than 64 KiB, counted in bytes of the definition
    let mut big = definition.clone();
    big["summary"] = json!("x".repeat(64 * 1024));
    assert_eq!(
        error(&json!({ "definition": big }).to_string()),
        ("colors.too_large".into(), "definition".into())
    );
    let many: Vec<Value> = (0..201)
        .map(|i| json!({ "name": format!("m{i}"), "start": i }))
        .collect();
    assert_eq!(
        error(&json!({ "definition": definition, "modules": many }).to_string()),
        ("colors.too_large".into(), "modules".into())
    );
    let ok = run(
        &f,
        READER,
        "preview",
        json!({ "definition": definition, "modules": many[..200] }),
    );
    assert!(ok.is_ok());
    // a newer format, also with unknown fields
    let mut newer = definition.clone();
    newer["format"] = json!(2);
    newer["unknown"] = json!(1);
    assert_eq!(
        error(&json!({ "definition": newer }).to_string()),
        ("colors.format".into(), "format".into())
    );
    assert_eq!(error("{}"), ("colors.params".into(), "definition".into()));
    assert_eq!(
        error("{\"definition\": null}"),
        ("colors.params".into(), "definition".into())
    );
    assert_eq!(
        error("not json"),
        ("colors.params".into(), "definition".into())
    );
    assert_eq!(
        error("{\"definition\": [1]}"),
        ("colors.definition".into(), "definition".into())
    );
}

// clone

fn clone(f: &Fake, who: &str, params: Value) -> Result<Value, Value> {
    run(f, who, "clone", params)
}

/// Copies of a base and a signal scheme, twice each with the same title:
/// `<family>-copy`, then `-copy-2`; `family` equal to the key, `clonedFrom` on the source, not built
/// in, edition 0, no `origin`, no `supersedes`, no logo where the source has none.
#[test]
fn clone_copies_with_running_numbers() {
    let f = tenant();
    for (source_key, family) in [
        ("standard-1", "standard"),
        ("signal-standard-2", "signal-standard"),
    ] {
        let source = id(&f, ROOM_BUILTIN, source_key);
        let mut keys = Vec::new();
        for _ in 0..3 {
            let out = clone(&f, PERSON, json!({ "source": source, "title": "Ours" })).unwrap();
            let copy = out["id"].as_str().unwrap().to_string();
            assert_eq!(out["link"], json!(format!("#a=_id&n=o:{copy}")));
            let o = f.store().objects[&copy].clone();
            assert_eq!(o.room, ROOM_CUSTOM);
            assert!(!o.frozen);
            assert_eq!(o.attrs["key"], out["key"]);
            assert_eq!(o.attrs["family"], out["key"]);
            assert_eq!(o.attrs["title"], "Ours");
            assert_eq!(o.attrs["builtin"], false);
            assert_eq!(o.attrs["edition"], 0);
            assert_eq!(o.links.get(CLONED_FROM), Some(&vec![source.clone()]));
            assert_eq!(o.links.len(), 1, "only clonedFrom");
            // all notated values of the source
            let src = f.store().objects[&source].clone();
            for (k, v) in &src.attrs {
                if !["key", "family", "title", "builtin", "edition"].contains(&k.as_str()) {
                    assert_eq!(o.attrs.get(k), Some(v), "{k}");
                }
            }
            keys.push(out["key"].as_str().unwrap().to_string());
        }
        assert_eq!(
            keys,
            [
                format!("{family}-copy"),
                format!("{family}-copy-2"),
                format!("{family}-copy-3")
            ]
        );
    }
    assert!(f.store().ids_of("colors:Logo").is_empty());
}

/// A given key is taken over; a key against the pattern is `colors.key`; a key that is taken
/// leaves the order to fail at its end, and nothing is created.
#[test]
fn clone_with_a_given_key() {
    let f = tenant();
    let source = id(&f, ROOM_BUILTIN, "office-1");
    let out = clone(
        &f,
        PERSON,
        json!({ "source": source, "title": "Ours", "key": "ours" }),
    )
    .unwrap();
    assert_eq!(out["key"], "ours");
    let count = f.store().objects.len();
    let e = clone(
        &f,
        PERSON,
        json!({ "source": source, "title": "Ours", "key": "Ours" }),
    )
    .unwrap_err();
    assert_eq!(
        (e["error_id"].as_str(), e["params"]["field"].as_str()),
        (Some("colors.key"), Some("key"))
    );
    assert_eq!(e["status"], 422);
    let e = clone(
        &f,
        PERSON,
        json!({ "source": source, "title": "Ours", "key": "ours" }),
    )
    .unwrap_err();
    assert_eq!(e["error_id"], "integrity.not_unique");
    let e = clone(
        &f,
        PERSON,
        json!({ "source": source, "title": "x".repeat(121) }),
    )
    .unwrap_err();
    assert_eq!(e["error_id"], "colors.text_length");
    assert_eq!(f.store().objects.len(), count);
}

/// The copy of a custom scheme points to it; the running number skips keys taken by other
/// schemes too.
#[test]
fn clone_of_a_custom_scheme() {
    let f = tenant();
    let own = custom_base(&f, "own", |_| {});
    custom_base(&f, "own-copy", |_| {});
    let out = clone(&f, PERSON, json!({ "source": own, "title": "Again" })).unwrap();
    assert_eq!(out["key"], "own-copy-2");
    let copy = out["id"].as_str().unwrap();
    assert_eq!(f.store().objects[copy].links[CLONED_FROM], vec![own]);
}

/// Only as the caller: a reader may not create in `colors`, an outsider cannot read the source;
/// the kernel's errors pass unchanged and nothing is created. The module's profiles do
/// not read the room, so the refused create says `room.unknown`. Parameters of the wrong kind.
#[test]
fn clone_works_only_as_the_caller() {
    let f = tenant();
    let source = id(&f, ROOM_BUILTIN, "standard-1");
    let count = f.store().objects.len();
    let e = clone(&f, READER, json!({ "source": source, "title": "Ours" })).unwrap_err();
    assert_eq!(e["error_id"], "room.unknown");
    let e = clone(&f, OUTSIDER, json!({ "source": source, "title": "Ours" })).unwrap_err();
    assert_eq!(e["error_id"], "object.not_found");
    assert_eq!(f.store().objects.len(), count);
    let config = f.store().ids_of("colors:Config")[0].clone();
    let field = |params: Value| {
        let e = clone(&f, PERSON, params).unwrap_err();
        assert_eq!(e["error_id"], "colors.params");
        e["params"]["field"].as_str().unwrap().to_string()
    };
    assert_eq!(field(json!({ "title": "Ours" })), "source");
    assert_eq!(field(json!({ "source": source })), "title");
    assert_eq!(
        field(json!({ "source": source, "title": "Ours", "key": 7 })),
        "key"
    );
    assert_eq!(
        field(json!({ "source": config, "title": "Ours" })),
        "source"
    );

    clone(&f, PERSON, json!({ "source": source, "title": "Ours" })).unwrap();
    let calls = functions(&f);
    assert!(!calls.iter().any(|(_, func)| *func == "impersonate"));
    assert!(calls.iter().all(|(who, _)| who != CARRIER));
}

// after the reviews

/// The order of the errors: the scheme first (read, then its values), then `modules`, then
/// `base`.
#[test]
fn errors_come_scheme_first_then_modules_then_base() {
    let f = tenant();
    let hidden = f.put("colors:BaseScheme", ROOM_OTHER, json!({}), false);
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let error = |op: &str, params: Value| {
        let e = run(&f, READER, op, params).unwrap_err();
        (
            e["error_id"].as_str().unwrap().to_string(),
            e["params"]["field"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    };
    // an unreadable scheme before a malformed modules
    assert_eq!(
        error("check", json!({ "scheme": hidden, "modules": "x" })),
        ("object.not_found".into(), String::new())
    );
    // a broken definition before a malformed modules
    assert_eq!(
        error("preview", json!({ "definition": [1], "modules": "x" })),
        ("colors.definition".into(), "definition".into())
    );
    // an invalid stored signal scheme before an unreadable base
    let (ty, mut attrs) = setup::attributes(&builtin("signal-standard"));
    attrs["key"] = json!("bad");
    attrs["family"] = json!("bad");
    attrs["builtin"] = json!(false);
    attrs["edition"] = json!(0);
    attrs["title"] = json!("");
    let bad = f.put(&ty, ROOM_CUSTOM, attrs, false);
    assert_eq!(
        error("check", json!({ "scheme": bad, "base": hidden })),
        ("colors.text_length".into(), "title".into())
    );
    // modules before base
    assert_eq!(
        error(
            "check",
            json!({ "scheme": signal, "modules": "x", "base": hidden })
        ),
        ("colors.params".into(), "modules".into())
    );
    assert_eq!(
        error(
            "check",
            json!({ "scheme": signal, "modules": [], "base": 5 })
        ),
        ("colors.params".into(), "base".into())
    );
    assert_eq!(
        error("check", json!({ "scheme": signal, "base": hidden })),
        ("object.not_found".into(), String::new())
    );
    // for a base scheme only the kind of `base` is checked, the object is not read
    run(
        &f,
        READER,
        "check",
        json!({ "scheme": std1, "base": hidden }),
    )
    .unwrap();
    assert_eq!(
        error("check", json!({ "scheme": std1, "base": 5 })),
        ("colors.params".into(), "base".into())
    );
}

/// `colors.no_access` names `base` and says that a base scheme named there helps.
#[test]
fn no_access_names_base_and_how_it_helps() {
    let f = Fake::tenant(CARRIER);
    let (ty, attrs) = setup::attributes(&builtin("signal-standard"));
    let signal = f.put(&ty, ROOM_BUILTIN, attrs, true);
    let e = run(&f, READER, "check", json!({ "scheme": signal })).unwrap_err();
    assert_eq!(e["error_id"], "colors.no_access");
    assert_eq!(e["params"]["field"], "base");
    assert!(e["hint"].as_str().unwrap().contains("base"), "{e}");
    let (ty, attrs) = setup::attributes(&builtin("standard"));
    let std1 = f.put(&ty, ROOM_BUILTIN, attrs, true);
    let out = run(
        &f,
        READER,
        "check",
        json!({ "scheme": signal, "base": std1 }),
    )
    .unwrap();
    assert_eq!(out["base"]["id"], json!(std1));
}

/// `preview` of a base scheme definition reads nothing of the tenant and needs no profile; a
/// signal scheme definition reads its base scheme as the caller.
#[test]
fn preview_rights_follow_what_it_reads() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let mut base = serde_json::to_value(builtin("standard")).unwrap();
    base["key"] = json!("draft");
    base["family"] = json!("draft");
    base["builtin"] = json!(false);
    base["edition"] = json!(0);
    let out = run(&f, OUTSIDER, "preview", json!({ "definition": base })).unwrap();
    assert!(out["check"].get("modulesWithoutStart").is_some());
    let calls = functions(&f);
    assert!(
        calls
            .iter()
            .all(|(_, func)| *func == "modules" || *func == "me"),
        "{calls:?}"
    );

    let signal = serde_json::to_value(builtin("signal-standard")).unwrap();
    let e = run(&f, OUTSIDER, "preview", json!({ "definition": signal })).unwrap_err();
    assert_eq!(e["error_id"], "colors.no_access");
    let e = run(
        &f,
        OUTSIDER,
        "preview",
        json!({ "definition": signal, "base": std1 }),
    )
    .unwrap_err();
    assert_eq!(e["error_id"], "object.not_found");
    let out = run(
        &f,
        READER,
        "preview",
        json!({ "definition": signal, "base": std1 }),
    )
    .unwrap();
    assert_eq!(out["check"]["base"]["id"], json!(std1));
}

/// A default the caller may not read: the configuration's view does not name it, and the newest
/// `standard` takes its place.
#[test]
fn an_unreadable_default_falls_back_to_standard() {
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&builtin("standard"));
    attrs["key"] = json!("elsewhere");
    attrs["family"] = json!("elsewhere");
    attrs["builtin"] = json!(false);
    attrs["edition"] = json!(0);
    let hidden = f.put(&ty, ROOM_OTHER, attrs, false);
    set_default(&f, &hidden);
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std1));
}

/// A built-in scheme that is not frozen is no edition: as the default it counts as a custom
/// scheme, and it never becomes the newest edition of its family. A frozen built-in scheme
/// outside `colors-builtin` does not count either, whether the view names rooms or not: the same
/// rule as in `setup`.
#[test]
fn editions_are_told_as_setup_tells_them() {
    let f = tenant();
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let (ty, mut attrs) = setup::attributes(&builtin("standard"));
    attrs["key"] = json!("standard-5");
    attrs["edition"] = json!(5);
    let unfrozen = f.put(&ty, ROOM_CUSTOM, attrs.clone(), false);
    set_default(&f, &unfrozen);
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(unfrozen), "used as it is");
    set_default(&f, &std1);
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std1), "not the newest edition");

    // frozen in colors, by an account with rights beyond the module's profiles
    attrs["key"] = json!("standard-6");
    attrs["edition"] = json!(6);
    let frozen = f.put(&ty, ROOM_CUSTOM, attrs, true);
    f.state
        .borrow_mut()
        .extra_rights
        .push((READER.into(), Right::new(&["read"], &["base:Room"], "root")));
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std1), "rooms named: outside");
    f.state.borrow_mut().extra_rights.clear();
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(
        out["base"]["id"],
        json!(std1),
        "rooms not named: the right history tells the room"
    );
    assert_ne!(json!(frozen), json!(std1));
}

/// The guardian case: a frozen, consistent `standard-5` with `builtin: true` in `colors` is no
/// edition, for a reader as for the carrier, also as the tenant's default; a built-in object in
/// `colors-builtin` that is not frozen and lacks key, family and edition does not stop the check.
#[test]
fn a_frozen_built_in_scheme_in_colors_never_counts() {
    let f = tenant();
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let (ty, mut attrs) = setup::attributes(&builtin("standard"));
    attrs["key"] = json!("standard-5");
    attrs["edition"] = json!(5);
    let forged = f.put(&ty, ROOM_CUSTOM, attrs, true);
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std1));
    // as the default it is used as it is, as a custom scheme, not as an edition of standard
    set_default(&f, &forged);
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(forged));
    set_default(&f, &std1);

    let incomplete = f.put(
        "colors:BaseScheme",
        ROOM_BUILTIN,
        json!({ "builtin": true }),
        false,
    );
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std1));
    assert!(
        !f.calls()
            .iter()
            .any(|c| c.function == "may" && c.arg.starts_with(&incomplete)),
        "not frozen: passed over before it is read"
    );
}

/// A signal scheme definition with `modules`: checked against the limits, not evaluated, nothing
/// skipped.
#[test]
fn preview_of_a_signal_scheme_with_modules() {
    let f = tenant();
    let signal = serde_json::to_value(builtin("signal-standard")).unwrap();
    let out = run(
        &f,
        READER,
        "preview",
        json!({ "definition": signal, "modules": [{ "name": "tasks", "start": 1 }] }),
    )
    .unwrap();
    assert!(out["check"].get("skipped").is_none());
    assert!(out["check"].get("modulesWithoutStart").is_none());
    assert!(!functions(&f).iter().any(|(_, func)| *func == "modules"));
}

/// An empty `modules` is given: `modules()` is not asked, and no module lacks a start number.
#[test]
fn check_with_an_empty_module_list() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let out = run(
        &f,
        READER,
        "check",
        json!({ "scheme": std1, "modules": [] }),
    )
    .unwrap();
    assert_eq!(out["modulesWithoutStart"], 0);
    assert!(out.get("skipped").is_none());
    assert!(!functions(&f).iter().any(|(_, func)| *func == "modules"));
    let expected = colors_logic::check_base(&base_of(builtin("standard")), Some(&[])).unwrap();
    assert_eq!(findings_only(out), value(&expected));
}

/// A list from `modules()` beyond the limits of a given list is an answer of the kernel the
/// module does not expect, not a parameter of the caller; 200 active modules beside `base` pass.
#[test]
fn modules_from_the_host_beyond_the_limits() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let list = |n: usize| {
        let mut l =
            vec![json!({ "name": "base", "active": true, "mandatory": true, "color": null })];
        l.extend((0..n).map(|i| {
            json!({ "name": format!("m{i}"), "active": true, "mandatory": false,
                "color": { "start": i % 24 + 1 } })
        }));
        Value::Array(l)
    };
    f.state.borrow_mut().modules = list(200);
    run(&f, READER, "check", json!({ "scheme": std1 })).unwrap();
    f.state.borrow_mut().modules = list(201);
    let e = run(&f, READER, "check", json!({ "scheme": std1 })).unwrap_err();
    assert_eq!(e["error_id"], "colors.kernel_answer");
    assert_eq!(e["params"]["function"], "modules");
    assert!(e["params"].get("field").is_none());
    f.state.borrow_mut().modules = json!([
        { "name": "x".repeat(65), "active": true, "mandatory": false, "color": null },
    ]);
    let e = run(&f, READER, "check", json!({ "scheme": std1 })).unwrap_err();
    assert_eq!(e["error_id"], "colors.kernel_answer");
    // an inactive module is not counted against the limits
    f.state.borrow_mut().modules = json!([
        { "name": "x".repeat(65), "active": false, "mandatory": false, "color": null },
    ]);
    run(&f, READER, "check", json!({ "scheme": std1 })).unwrap();
}

/// A stored scheme whose attributes do not read as a scheme: `colors.kernel_answer` naming the
/// object.
#[test]
fn an_unreadable_stored_scheme_names_the_object() {
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&builtin("standard"));
    attrs["key"] = json!("broken");
    attrs["colors"] = json!("none");
    // a state the kernel's types would refuse on a write
    let broken = f.put_raw(&ty, ROOM_CUSTOM, attrs);
    let e = run(&f, READER, "check", json!({ "scheme": broken })).unwrap_err();
    assert_eq!(e["error_id"], "colors.kernel_answer");
    assert_eq!(e["params"]["function"], "get");
    assert_eq!(e["params"]["target"], json!(broken));
}

/// The running numbers end at `-copy-101`: with `-copy` to `-copy-100` taken the copy gets
/// `-copy-101`; with that taken too, the kernel refuses the order at its end and nothing is
/// created.
#[test]
fn clone_tries_a_hundred_running_numbers() {
    let f = tenant();
    let own = custom_base(&f, "own", |_| {});
    custom_base(&f, "own-copy", |_| {});
    for n in 2..=100 {
        custom_base(&f, &format!("own-copy-{n}"), |_| {});
    }
    let out = clone(&f, PERSON, json!({ "source": own, "title": "Again" })).unwrap();
    assert_eq!(out["key"], "own-copy-101");
    let count = f.store().objects.len();
    let e = clone(&f, PERSON, json!({ "source": own, "title": "Again" })).unwrap_err();
    assert_eq!(e["error_id"], "integrity.not_unique");
    assert_eq!(f.store().objects.len(), count);
}

/// A family too long for `<family>-copy`: `colors.key`, and a given key helps; an empty title.
#[test]
fn clone_of_a_long_family_needs_a_key() {
    let f = tenant();
    let long = "a".repeat(60);
    let own = custom_base(&f, &long, |_| {});
    let e = clone(&f, PERSON, json!({ "source": own, "title": "Ours" })).unwrap_err();
    assert_eq!(e["error_id"], "colors.key");
    assert_eq!(e["params"]["field"], "key");
    assert!(e["hint"].as_str().unwrap().contains("pass a key"), "{e}");
    let out = clone(
        &f,
        PERSON,
        json!({ "source": own, "title": "Ours", "key": "short" }),
    )
    .unwrap();
    assert_eq!(out["key"], "short");
    let source = id(&f, ROOM_BUILTIN, "standard-1");
    let e = clone(&f, PERSON, json!({ "source": source, "title": "" })).unwrap_err();
    assert_eq!(e["error_id"], "colors.text_length");
    assert_eq!(e["params"]["field"], "title");
}

/// `clone` is one order of two operations: the clone into the room named `colors`, without asking
/// `rooms()`, and the title at the part `colors:Scheme`, which the fake accepts only for attributes that
/// type declares. The key is the hook's.
#[test]
fn clone_names_the_room_and_writes_through_the_scheme_part() {
    let f = tenant();
    let source = id(&f, ROOM_BUILTIN, "standard-1");
    clone(&f, PERSON, json!({ "source": source, "title": "One" })).unwrap();
    let out = clone(&f, PERSON, json!({ "source": source, "title": "Two" })).unwrap();
    assert_eq!(out["key"], "standard-copy-2");
    let calls = f.calls();
    assert!(!calls.iter().any(|c| c.function == "rooms"));
    let orders: Vec<&str> = calls
        .iter()
        .filter(|c| c.function == "order")
        .map(|c| c.arg.as_str())
        .collect();
    assert_eq!(orders.len(), 2, "one for each copy");
    let ops: Value = serde_json::from_str(orders[1]).unwrap();
    assert_eq!(
        ops,
        json!([
            { "op": "clone", "id": source, "ref": "copy", "room": "colors" },
            { "op": "update", "id": "copy", "types": { "colors:Scheme": { "title": "Two" } } },
        ])
    );
    // the fake refuses an update of a type the object does not carry, as the kernel does
    let copy = out["id"].as_str().unwrap();
    let bad = json!([{ "op": "update", "id": copy,
        "types": { "colors:SignalScheme": { "key": "x" } } }]);
    let p = f.as_(PERSON);
    let e: Value = serde_json::from_str(
        &p.end(crate::host::Host::order(&p, &bad.to_string()))
            .unwrap_err(),
    )
    .unwrap();
    assert_eq!(e["error_id"], "type.not_attached");
}

// after the runtime probe

/// A stored scheme as the kernel answers it: `summary` (`Text<"MD">`) as `{"format", "content"}`,
/// decimals as strings, also inside structs, whole numbers as numbers. `check` reads it, `clone`
/// writes the summary back in a form the kernel takes, and `preview` takes the definition in the
/// form `get` gives it.
#[test]
fn stored_schemes_read_in_the_kernels_value_forms() {
    let f = tenant();
    let own = custom_base(&f, "with-summary", |b| {
        b.summary = Some("Our **house** colors".into())
    });
    let view = f.as_(READER).view(&own);
    let attrs = setup::object_attributes(&view);
    assert_eq!(
        attrs["summary"],
        json!({ "format": "MD", "content": "Our **house** colors" })
    );
    assert!(attrs["colors"][0]["l"].is_string());
    assert!(attrs["paperLight"]["l"].is_string());
    assert!(attrs["format"].is_u64() && attrs["length"].is_u64());

    let out = run(&f, READER, "check", json!({ "scheme": own })).unwrap();
    assert_eq!(out["scheme"], json!(own));
    let copy = clone(&f, PERSON, json!({ "source": own, "title": "Copy" })).unwrap();
    let copy = copy["id"].as_str().unwrap();
    assert_eq!(f.store().objects[copy].attrs["summary"], attrs["summary"]);

    // the definition in the form `get` gives it, without what is no attribute of a definition
    let mut definition = Value::Object(attrs.clone());
    definition["type"] = json!("colors:BaseScheme");
    let from_view = run(&f, READER, "preview", json!({ "definition": definition })).unwrap();
    let stored = run(&f, READER, "check", json!({ "scheme": own })).unwrap();
    assert_eq!(from_view["check"], findings_only(stored));

    // a signal scheme as stored: surfaces as decimal strings
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let s = setup::object_attributes(&f.as_(READER).view(&signal));
    assert!(s["surfaceLight"].is_string());
    run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
}

/// Rounding comes first: the whole answers of `preview` for L `0.671764321` and `0.67176` are the
/// same text, whether the values come as strings or as JSON numbers.
#[test]
fn preview_answers_are_identical_after_rounding() {
    let f = tenant();
    let mut definition = serde_json::to_value(builtin("standard")).unwrap();
    definition["key"] = json!("draft");
    definition["family"] = json!("draft");
    definition["builtin"] = json!(false);
    definition["edition"] = json!(0);
    let text = |l: Value| {
        let mut d = definition.clone();
        d["colors"][0]["l"] = l;
        let request = json!({ "definition": d }).to_string();
        let params = serde_json::from_str::<Value>(&request).unwrap().to_string();
        let h = f.as_(READER);
        h.end(crate::run(&h, "preview", &params)).unwrap()
    };
    let short = text(json!("0.67176"));
    assert_eq!(text(json!("0.671764321")), short);
    assert_eq!(text(json!(0.671764321)), short);
    assert_eq!(text(json!(0.67176)), short);
}

/// The guardian (`base:admin`: `history` everywhere, reads rooms) calls `check` without `base`
/// while a frozen, consistent `standard-5` lies in `colors`: its views name the rooms, and the
/// rooms decide over `may`.
#[test]
fn for_a_guardian_the_rooms_decide() {
    let f = tenant();
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let (ty, mut attrs) = setup::attributes(&builtin("standard"));
    attrs["key"] = json!("standard-5");
    attrs["edition"] = json!(5);
    let forged = f.put(&ty, ROOM_CUSTOM, attrs, true);
    let g = f.as_(GUARDIAN);
    assert_eq!(g.view(&forged)["rooms"], json!([ROOM_CUSTOM]));
    assert!(crate::host::Host::may(&g, &forged, "history", None).unwrap());
    let out = run(&f, GUARDIAN, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std1));
}

/// Known limit, documented in operations.md: an account that holds `history` on schemes in
/// `colors` by a right beyond the module's profiles, and is told no rooms, counts a frozen scheme
/// with `builtin: true` in `colors` as an edition. Both a named art and every art (`*`). A later
/// safeguard at run time would turn this test round.
#[test]
fn known_limit_history_in_colors_makes_a_scheme_there_count() {
    let f = tenant();
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let (ty, mut attrs) = setup::attributes(&builtin("standard"));
    attrs["key"] = json!("standard-5");
    attrs["edition"] = json!(5);
    let forged = f.put(&ty, ROOM_CUSTOM, attrs, true);
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std1));
    for art in ["history", "*"] {
        f.state.borrow_mut().extra_rights = vec![(
            READER.into(),
            Right::new(&[art], &["colors:BaseScheme"], "colors"),
        )];
        assert_eq!(f.as_(READER).view(&forged)["rooms"], json!([]));
        let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
        assert_eq!(out["base"]["id"], json!(forged), "known limit, art {art}");
    }
    f.state.borrow_mut().extra_rights.clear();
}

/// A view that names rooms names only those the caller may read; a non-empty list is taken as
/// complete. An edition that is also placed in a room the caller reads, while `colors-builtin` is
/// not named, does not count for that caller, and `may` is not asked (documented limit; it fails
/// closed).
#[test]
fn a_partial_list_of_rooms_counts_as_complete() {
    let f = tenant();
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let r = f.as_(READER);
    let mut view = r.view(&std1);
    assert!(
        setup::edition_in(&r, &view, ROOM_BUILTIN, None)
            .unwrap()
            .is_some()
    );
    view["rooms"] = json!([ROOM_OTHER]);
    let before = f.calls().iter().filter(|c| c.function == "may").count();
    assert!(!setup::lies_in(&r, &view, ROOM_BUILTIN).unwrap());
    assert!(
        setup::edition_in(&r, &view, ROOM_BUILTIN, None)
            .unwrap()
            .is_none()
    );
    let after = f.calls().iter().filter(|c| c.function == "may").count();
    assert_eq!(before, after, "rooms named: may is not asked");
}

/// `check` without `base` asks the kernel for the room of the default once and, in the search for
/// the newest edition, of one edition only: family and edition are read from the attributes
/// first, the newest is asked first, the older one not at all.
#[test]
fn the_newest_edition_is_asked_for_first() {
    let f = tenant();
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let (ty, mut attrs) = setup::attributes(&builtin("standard"));
    attrs["key"] = json!("standard-2");
    attrs["edition"] = json!(2);
    let std2 = f.put(&ty, ROOM_BUILTIN, attrs, true);
    let before = f.calls().iter().filter(|c| c.function == "may").count();
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std2));
    let asked: Vec<String> = f
        .calls()
        .iter()
        .filter(|c| c.function == "may")
        .skip(before)
        .map(|c| c.arg.clone())
        .collect();
    assert_eq!(
        asked,
        [format!("{std1} history"), format!("{std2} history")],
        "the default, then only the newest edition"
    );
}

/// A frozen object with `builtin: true` whose family or edition cannot be read is passed over by
/// `check` and `preview` (it is no candidate of the family), where `setup` stops with
/// `colors.kernel_answer`. Pinned as it is; documented in operations.md.
#[test]
fn a_malformed_frozen_built_in_object_is_passed_over_by_check() {
    let f = tenant();
    let signal = id(&f, ROOM_BUILTIN, "signal-standard-2");
    let std1 = id(&f, ROOM_BUILTIN, "standard-1");
    let (ty, mut attrs) = setup::attributes(&builtin("standard"));
    attrs["key"] = json!("standard-3");
    attrs["edition"] = json!(3);
    let no_family = f.put(&ty, ROOM_BUILTIN, attrs.clone(), true);
    f.state
        .borrow_mut()
        .store
        .objects
        .get_mut(&no_family)
        .unwrap()
        .attrs
        .remove("family");
    let out = run(&f, READER, "check", json!({ "scheme": signal })).unwrap();
    assert_eq!(out["base"]["id"], json!(std1));
    assert!(
        !f.calls()
            .iter()
            .any(|c| c.function == "may" && c.arg.starts_with(&no_family)),
        "not asked for: no candidate"
    );
    let err =
        crate::setup::setup(&f.as_(CARRIER), &activate(), colors_logic::builtin()).unwrap_err();
    assert!(err.contains("colors.kernel_answer"), "{err}");
}
