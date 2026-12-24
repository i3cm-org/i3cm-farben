//! The data source `resolve` against the fake host: the effective choice of a person (high
//! contrast, an allowed choice, the default, no configuration), callers without settings, schemes
//! named in the parameters, the newest edition of a built-in scheme, references that ended, the
//! logo rule, the `etag` and the answer `unchanged`, who reads what in which order, and the form
//! of the whole result, and how often it asks the host. Then the host functions the operation is
//! the first to use, modelled after the kernel: `person_settings`, `ends`, both sides of
//! `references`, and a logo that takes the rights of its scheme.

use std::fs;
use std::path::PathBuf;

use colors_logic::Scheme;
use serde_json::{Value, json};

use crate::fake::{
    AGENT, CARRIER, Fake, GUARDIAN, OUTSIDER, PERSON, READER, REFS_PER_END, ROOM_BUILTIN,
    ROOM_CUSTOM, ROOM_OTHER, Right, base64_encode, personal_room,
};
use crate::host::Host;
use crate::read;
use crate::resolve::{Stamp, error_id};
use crate::setup::{self, LINK_ALLOWED, LINK_COLOR_SCHEME, LINK_CONTRAST};

const LINK_SCHEME: &str = "colors:Settings.scheme";
const LINK_LOGO: &str = "colors:Logo.scheme";

/// A tenant after `setup`, with no calls recorded; orders are no longer lifecycle orders.
fn tenant() -> Fake {
    let f = Fake::tenant(CARRIER);
    let activate = json!({ "on": "activate", "module": "colors", "version": crate::VERSION });
    f.end(setup::setup(&f, &activate, colors_logic::builtin()))
        .unwrap();
    quiet(&f);
    f
}

fn quiet(f: &Fake) {
    let mut s = f.state.borrow_mut();
    s.calls.clear();
    s.lifecycle = false;
}

/// Runs `resolve` as `who`, as the kernel runs a data source: read only, the parameters as
/// compact JSON, the order ends with the operation.
fn run(f: &Fake, who: &str, params: Value) -> Result<Value, Value> {
    let h = f.as_(who);
    f.state.borrow_mut().read_only = true;
    let r = h.end(crate::run(&h, "resolve", &params.to_string()));
    f.state.borrow_mut().read_only = false;
    let parse = |s: String| serde_json::from_str::<Value>(&s).expect("JSON");
    r.map(parse).map_err(parse)
}

fn ok(f: &Fake, who: &str, params: Value) -> Value {
    run(f, who, params).unwrap_or_else(|e| panic!("resolve as {who}: {e}"))
}

fn id(f: &Fake, room: &str, key: &str) -> String {
    f.store().by_key(room, key).expect(key)
}

fn builtin_id(f: &Fake, key: &str) -> String {
    id(f, ROOM_BUILTIN, key)
}

fn config(f: &Fake) -> String {
    f.store().ids_of("colors:Config")[0].clone()
}

/// The scheme stored as `id`, as the module reads it.
fn scheme(f: &Fake, id: &str) -> Scheme {
    read::from_view(&f.store().view(id, false, None))
        .unwrap()
        .unwrap()
        .scheme
}

/// The values of the logic crate for the stored base and signal scheme.
fn values(f: &Fake, base: &str, signal: &str) -> Value {
    let (Scheme::Base(b), Scheme::Signal(s)) = (scheme(f, base), scheme(f, signal)) else {
        panic!("a base and a signal scheme");
    };
    serde_json::to_value(colors_logic::resolve(&b, Some(&s)).unwrap()).unwrap()
}

/// A result without what the component adds.
fn values_only(mut v: Value) -> Value {
    for k in ["etag", "mode", "logo", "settings"] {
        v.as_object_mut().unwrap().remove(k);
    }
    for s in ["base", "signal"] {
        for k in ["id", "version"] {
            v[s].as_object_mut().unwrap().remove(k);
        }
    }
    v
}

/// Asserts which schemes a result names, and that its values are theirs.
fn names(f: &Fake, out: &Value, base: &str, signal: &str) {
    assert_eq!(out["base"]["id"], json!(base), "base");
    assert_eq!(out["signal"]["id"], json!(signal), "signal");
    let store = f.store();
    assert_eq!(out["base"]["version"], json!(store.objects[base].version));
    assert_eq!(
        out["signal"]["version"],
        json!(store.objects[signal].version)
    );
    assert_eq!(values_only(out.clone()), values(f, base, signal));
}

/// A custom copy of the built-in `family` in `colors` with key and title `key`.
fn custom(f: &Fake, family: &str, key: &str) -> String {
    let source = colors_logic::builtin_family(family).expect(family);
    let copy = colors_logic::rules::clone_scheme(&source, "x", key, Some(key), &[]).unwrap();
    let (ty, attrs) = setup::attributes(&copy);
    f.put(&ty, ROOM_CUSTOM, attrs, false)
}

/// The settings of `who` in their own room.
fn settings(f: &Fake, who: &str, values: Value, scheme: Option<&str>) -> String {
    let s = f.put("colors:Settings", &personal_room(who), values, false);
    if let Some(t) = scheme {
        f.put_link(LINK_SCHEME, &s, t);
    }
    s
}

/// A logo of base scheme `scheme`.
fn logo(f: &Fake, scheme: &str) -> String {
    let l = f.put("colors:Logo", ROOM_CUSTOM, json!({}), false);
    f.put_link(LINK_LOGO, &l, scheme);
    l
}

fn set_links(f: &Fake, from: &str, reference: &str, to: &[&str]) {
    let mut s = f.state.borrow_mut();
    let o = s.store.objects.get_mut(from).unwrap();
    o.links
        .insert(reference.into(), to.iter().map(|t| t.to_string()).collect());
}

fn allow(f: &Fake, scheme: &str) {
    let c = config(f);
    let mut s = f.state.borrow_mut();
    let o = s.store.objects.get_mut(&c).unwrap();
    o.links
        .entry(LINK_ALLOWED.into())
        .or_default()
        .push(scheme.into());
}

/// Deletes an object as the kernel does: its links end.
fn delete(f: &Fake, id: &str) {
    let mut s = f.state.borrow_mut();
    s.store.objects.remove(id);
    for o in s.store.objects.values_mut() {
        for ts in o.links.values_mut() {
            ts.retain(|t| t != id);
        }
    }
}

/// A new version of an object, as a write gives it.
fn touch(f: &Fake, id: &str, change: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let mut s = f.state.borrow_mut();
    let o = s.store.objects.get_mut(id).unwrap();
    change(&mut o.attrs);
    o.version += 1000;
}

fn calls(f: &Fake) -> Vec<(String, &'static str, String)> {
    f.calls()
        .into_iter()
        .map(|c| (c.who, c.function, c.arg))
        .collect()
}

// the effective choice

/// Without settings the tenant's default and signal scheme, as the factory configured them.
#[test]
fn without_settings_the_tenant_default_applies() {
    let f = tenant();
    let out = ok(&f, READER, json!({}));
    names(
        &f,
        &out,
        &builtin_id(&f, "standard-1"),
        &builtin_id(&f, "signal-standard-2"),
    );
    assert_eq!(out["mode"], "system");
    assert_eq!(out["logo"], Value::Null);
    assert_eq!(out["calc"], 1);
    assert!(out.get("unchanged").is_none());
    assert_eq!(out["etag"].as_str().unwrap().len(), 32);
}

/// The four steps: high contrast, an allowed choice, the default for a choice that is not
/// allowed, and without a configuration the newest built-in editions.
#[test]
fn the_effective_choice_follows_the_four_steps() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    let office = builtin_id(&f, "office-1");
    let contrast = builtin_id(&f, "contrast-1");
    let signal = builtin_id(&f, "signal-standard-2");

    let s = settings(&f, READER, json!({ "mode": "dark" }), Some(&office));
    let out = ok(&f, READER, json!({}));
    names(&f, &out, &office, &signal);
    assert_eq!(out["mode"], "dark");

    // a choice that is not allowed: the default
    let duet = builtin_id(&f, "duet-1");
    set_links(&f, &s, LINK_SCHEME, &[&duet]);
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);

    // high contrast wins over the choice, also when the contrast scheme is not allowed
    set_links(&f, &s, LINK_SCHEME, &[&office]);
    touch(&f, &s, |a| {
        a.insert("highContrast".into(), json!(true));
    });
    set_links(&f, &config(&f), LINK_ALLOWED, &[&office]);
    names(&f, &ok(&f, READER, json!({})), &contrast, &signal);

    // without a contrast scheme the switch does nothing
    set_links(&f, &config(&f), LINK_CONTRAST, &[]);
    names(&f, &ok(&f, READER, json!({})), &office, &signal);

    // `person: false`: the tenant's default and mode `system`
    f.state.borrow_mut().calls.clear();
    let out = ok(&f, READER, json!({ "person": false }));
    names(&f, &out, &std1, &signal);
    assert_eq!(out["mode"], "system");
    assert!(!calls(&f).iter().any(|c| c.1 == "person_settings"));

    // without a configuration: the newest built-in `standard` and `signal-standard`, whatever
    // the person chose
    delete(&f, &config(&f));
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);
}

/// Accounts without settings get the tenant's default: an agent, the module's carrier, and code
/// outside a request of the person, whatever settings the person has.
#[test]
fn callers_without_settings_get_the_default() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    let signal = builtin_id(&f, "signal-standard-2");
    let office = builtin_id(&f, "office-1");
    settings(&f, READER, json!({ "mode": "light" }), Some(&office));
    for who in [AGENT, CARRIER] {
        let out = ok(&f, who, json!({}));
        names(&f, &out, &std1, &signal);
        assert_eq!(out["mode"], "system");
    }
    f.state.borrow_mut().not_requested = true;
    let out = ok(&f, READER, json!({}));
    names(&f, &out, &std1, &signal);
    assert_eq!(out["mode"], "system");
    f.state.borrow_mut().not_requested = false;
    assert_eq!(ok(&f, READER, json!({}))["mode"], "light");
}

/// A person without any profile of the module gets the values of the effective choice, which the
/// carrier reads; the logo stays `null`, and a scheme the person names is not readable.
#[test]
fn a_person_without_a_profile_gets_values_but_no_logo() {
    let f = tenant();
    let own = custom(&f, "standard", "own");
    set_links(&f, &config(&f), LINK_COLOR_SCHEME, &[&own]);
    logo(&f, &own);
    let signal = builtin_id(&f, "signal-standard-2");
    let out = ok(&f, OUTSIDER, json!({}));
    names(&f, &out, &own, &signal);
    assert_eq!(out["logo"], Value::Null);
    let out = ok(&f, READER, json!({}));
    assert!(out["logo"].is_object());

    let e = run(&f, OUTSIDER, json!({ "base": own })).unwrap_err();
    assert_eq!(e["error_id"], "object.not_found");
    let e = run(&f, OUTSIDER, json!({ "signal": signal })).unwrap_err();
    assert_eq!(e["error_id"], "object.not_found");
}

// named schemes

/// `base` and `signal` name exactly the schemes resolved; one alone takes the other from the
/// effective choice: with `base` the tenant's signal scheme, with `signal` the caller's effective
/// base scheme, whose paper the signal values are computed on.
#[test]
fn named_schemes_are_resolved_as_named() {
    let f = tenant();
    let own = custom(&f, "office", "own");
    let own_signal = custom(&f, "signal-standard", "own-signal");
    let out = ok(&f, READER, json!({ "base": own, "signal": own_signal }));
    names(&f, &out, &own, &own_signal);
    assert_eq!(out["base"]["title"], "own");

    let signal = builtin_id(&f, "signal-standard-2");
    names(&f, &ok(&f, READER, json!({ "base": own })), &own, &signal);

    let vivid = builtin_id(&f, "vivid-1");
    allow(&f, &vivid);
    settings(&f, READER, json!({}), Some(&vivid));
    let out = ok(&f, READER, json!({ "signal": own_signal }));
    names(&f, &out, &vivid, &own_signal);
    // `null` counts as not given
    let out = ok(&f, READER, json!({ "base": null, "signal": null }));
    names(&f, &out, &vivid, &signal);

    // a named built-in edition is used as it is
    let std1 = builtin_id(&f, "standard-1");
    names(&f, &ok(&f, READER, json!({ "base": std1 })), &std1, &signal);
}

/// Parameters of the wrong kind, and named objects of the wrong kind, are `colors.params`.
#[test]
fn parameters_of_the_wrong_kind_are_refused() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    let signal = builtin_id(&f, "signal-standard-2");
    for (params, field) in [
        (json!({ "base": 5 }), "base"),
        (json!({ "signal": [] }), "signal"),
        (json!({ "person": "no" }), "person"),
        (json!({ "etag": 1 }), "etag"),
        (json!({ "base": signal }), "base"),
        (json!({ "signal": std1 }), "signal"),
    ] {
        let e = run(&f, READER, params.clone()).unwrap_err();
        assert_eq!(e["error_id"], "colors.params", "{params}");
        assert_eq!(e["params"]["field"], field, "{params}");
        assert_eq!(e["status"], 400);
    }
    let e = run(&f, READER, json!({ "base": "nothing" })).unwrap_err();
    assert_eq!(e["error_id"], "object.not_found");
}

/// A scheme with a format this module does not read gives `colors.format`, whether it is named or
/// chosen.
#[test]
fn an_unknown_format_is_refused() {
    let f = tenant();
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
    attrs["format"] = json!(99);
    attrs["key"] = json!("future");
    attrs["family"] = json!("future");
    attrs["builtin"] = json!(false);
    attrs["edition"] = json!(0);
    let future = f.put_raw(&ty, ROOM_CUSTOM, attrs);
    let e = run(&f, READER, json!({ "base": future })).unwrap_err();
    assert_eq!(e["error_id"], "colors.format");
    set_links(&f, &config(&f), LINK_COLOR_SCHEME, &[&future]);
    let e = run(&f, OUTSIDER, json!({})).unwrap_err();
    assert_eq!(e["error_id"], "colors.format");
    assert_eq!(e["status"], 422);
}

// editions and ended references

/// After an upgrade with a second edition of `standard`, the configuration still names the first,
/// and `resolve` names the second; custom schemes with its key or its family never count.
#[test]
fn a_built_in_edition_counts_as_the_newest_of_its_family() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    custom(&f, "standard", "standard-2");
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
    attrs["key"] = json!("standard");
    attrs["edition"] = json!(0);
    attrs["builtin"] = json!(false);
    f.put(&ty, ROOM_CUSTOM, attrs, false);
    f.state.borrow_mut().lifecycle = true;
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.9.0", "to": "0.10.0" });
    let package = crate::with_second_standard(colors_logic::builtin());
    f.end(setup::setup(&f, &upgrade, &package)).unwrap();
    quiet(&f);
    let std2 = builtin_id(&f, "standard-2");
    assert_eq!(
        f.store().objects[&config(&f)].links[LINK_COLOR_SCHEME],
        std::slice::from_ref(&std1)
    );
    let signal = builtin_id(&f, "signal-standard-2");
    names(&f, &ok(&f, READER, json!({})), &std2, &signal);
    // also as the person's choice of the default, and for a person without a profile
    settings(&f, READER, json!({}), Some(&std1));
    names(&f, &ok(&f, READER, json!({})), &std2, &signal);
    names(&f, &ok(&f, OUTSIDER, json!({})), &std2, &signal);
}

/// An object another account created never counts as an edition for `resolve`, which knows the
/// system account: a frozen `standard-5` with `builtin: true` that a guardian made (before the
/// hook, or with more rights) and placed in `colors-builtin`. `check` in a person's identity
/// cannot tell the system account and still takes it (documented limit).
#[test]
fn an_edition_someone_else_created_does_not_count_for_resolve() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    let signal = builtin_id(&f, "signal-standard-2");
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
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);
    let h = f.as_(READER);
    let out = h
        .end(crate::run(
            &h,
            "check",
            &json!({ "scheme": signal }).to_string(),
        ))
        .unwrap();
    let out: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["base"]["id"], json!(forged), "known limit of check");
}

/// The choice of a person may end: a scheme taken out of the allowed ones or deleted, or one the
/// carrier cannot read, gives the default; nothing is written. A default the carrier cannot read
/// counts as no default: the newest `standard`, and high contrast still applies.
#[test]
fn ended_references_fall_back() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    let signal = builtin_id(&f, "signal-standard-2");
    let own = custom(&f, "office", "own");
    allow(&f, &own);
    let s = settings(&f, READER, json!({}), Some(&own));
    names(&f, &ok(&f, READER, json!({})), &own, &signal);

    let office = builtin_id(&f, "office-1");
    set_links(&f, &config(&f), LINK_ALLOWED, &[&office]);
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);
    allow(&f, &own);
    delete(&f, &own);
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);
    assert!(f.store().objects[&s].links[LINK_SCHEME].is_empty());

    // a scheme in a room of the tenant the carrier cannot read, which the person can
    let (ty, attrs) = setup::attributes(&colors_logic::builtin_family("duet").unwrap());
    let elsewhere = f.put(&ty, ROOM_OTHER, attrs, false);
    f.state.borrow_mut().extra_rights.push((
        READER.into(),
        Right::new(&["read"], &["colors:BaseScheme", "colors:Scheme"], "other"),
    ));
    set_links(&f, &s, LINK_SCHEME, &[&elsewhere]);
    allow(&f, &elsewhere);
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);

    // the tenant's default out of the carrier's reach
    set_links(&f, &config(&f), LINK_COLOR_SCHEME, &[&elsewhere]);
    names(&f, &ok(&f, OUTSIDER, json!({})), &std1, &signal);
    touch(&f, &s, |a| {
        a.insert("highContrast".into(), json!(true));
    });
    let contrast = builtin_id(&f, "contrast-1");
    names(&f, &ok(&f, READER, json!({})), &contrast, &signal);
    assert_eq!(
        f.store().objects[&config(&f)].links[LINK_COLOR_SCHEME],
        [elsewhere]
    );
}

/// A scheme in a room the carrier cannot read.
fn hidden(f: &Fake, key: &str) -> String {
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("duet").unwrap());
    attrs["key"] = json!(key);
    attrs["family"] = json!(key);
    attrs["builtin"] = json!(false);
    attrs["edition"] = json!(0);
    f.put(&ty, ROOM_OTHER, attrs, false)
}

/// The offsets of the pages of `allowed` the carrier asked the configuration for.
fn pages(f: &Fake) -> Vec<String> {
    let c = config(f);
    calls(f)
        .into_iter()
        .filter(|x| x.1 == "ends")
        .map(|x| {
            assert_eq!(x.0, CARRIER);
            let rest = x.2.strip_prefix(&format!("{c} allowed "));
            rest.expect("the end `allowed` of the configuration").into()
        })
        .collect()
}

/// More allowed schemes than the kernel names in a view (603 here): the configuration is asked
/// page by page, never the chosen scheme.
#[test]
fn many_allowed_schemes_are_read_from_the_configuration() {
    let f = tenant();
    let all: Vec<String> = (0..601)
        .map(|i| custom(&f, "office", &format!("own-{i}")))
        .collect();
    for x in &all {
        allow(&f, x);
    }
    let signal = builtin_id(&f, "signal-standard-2");
    let s = settings(&f, READER, json!({}), None);
    // entry 100 of the configuration (after office and contrast) is the first the view leaves
    // out, 599 and 600 stand on both sides of the edge of a page, 602 is the last
    for (entry, asked) in [
        (99, vec![]),
        (100, vec!["100 500"]),
        (599, vec!["100 500"]),
        (600, vec!["100 500", "600 500"]),
        (602, vec!["100 500", "600 500"]),
    ] {
        let own = &all[entry - 2];
        set_links(&f, &s, LINK_SCHEME, &[own]);
        quiet(&f);
        names(&f, &ok(&f, READER, json!({})), own, &signal);
        assert_eq!(pages(&f), asked, "entry {entry}");
    }
    // not allowed: a short page is not the end, the empty one ends the search
    let other = custom(&f, "office", "other");
    set_links(&f, &s, LINK_SCHEME, &[&other]);
    quiet(&f);
    let std1 = builtin_id(&f, "standard-1");
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);
    assert_eq!(pages(&f), ["100 500", "600 500", "1100 500"]);
    // the carrier did not read the scheme it was not allowed to apply
    assert!(!calls(&f).iter().any(|x| x.0 == CARRIER && x.2 == other));
}

/// Permission withdrawn while the scheme still shows the configuration at its end `allowedIn`, as
/// a frozen object may in the state of its freezing: the configuration decides, the default
/// applies.
#[test]
fn a_withdrawn_permission_counts_whatever_the_scheme_shows() {
    let f = tenant();
    let c = config(&f);
    for i in 0..=REFS_PER_END {
        allow(&f, &custom(&f, "vivid", &format!("own-{i}")));
    }
    let office = builtin_id(&f, "office-1");
    settings(&f, READER, json!({}), Some(&office));
    let signal = builtin_id(&f, "signal-standard-2");
    names(&f, &ok(&f, READER, json!({})), &office, &signal);
    // the view of the frozen scheme stays as it was
    let view = f.as_(CARRIER).get(&office).unwrap();
    let shown: Value = serde_json::from_str(&view).unwrap();
    assert_eq!(shown["frozen"], json!(true));
    assert_eq!(shown["references"]["allowedIn"], json!([c]));
    f.state
        .borrow_mut()
        .answers
        .insert(format!("get {office}"), view);
    f.state
        .borrow_mut()
        .store
        .objects
        .get_mut(&c)
        .unwrap()
        .links
        .get_mut(LINK_ALLOWED)
        .unwrap()
        .retain(|t| *t != office);
    let std1 = builtin_id(&f, "standard-1");
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);
}

/// Entries the carrier cannot read: pages with some of them do not end the search; a whole page of
/// them does, and the choice then counts as not allowed.
#[test]
fn unreadable_entries_never_make_a_scheme_allowed() {
    let signal = "signal-standard-2";
    for (unreadable, found) in [(499, true), (500, false)] {
        let f = tenant();
        for i in 0..unreadable {
            allow(&f, &hidden(&f, &format!("hidden-{i}")));
        }
        let own = custom(&f, "office", "own");
        allow(&f, &own);
        settings(&f, READER, json!({}), Some(&own));
        let base = match found {
            true => own,
            false => builtin_id(&f, "standard-1"),
        };
        names(
            &f,
            &ok(&f, READER, json!({})),
            &base,
            &builtin_id(&f, signal),
        );
        assert_eq!(pages(&f), ["2 500"], "{unreadable} unreadable");
    }
}

/// The search ends after the most pages it may read.
#[test]
fn the_search_in_allowed_is_bounded() {
    let f = tenant();
    let own = custom(&f, "office", "own");
    let last = custom(&f, "office", "last");
    let c = config(&f);
    let most = (crate::resolve::ALLOWED_PAGES * setup::PAGE) as usize;
    let mut links = vec![own.as_str(); most];
    links.push(&last);
    set_links(&f, &c, LINK_ALLOWED, &links);
    let find = |from| crate::resolve::find_allowed(&f.as_(CARRIER), &c, from, |x| x == last);
    assert_eq!(find(0), Ok(false));
    assert_eq!(pages(&f).len(), crate::resolve::ALLOWED_PAGES as usize);
    assert_eq!(find(1), Ok(true));
}

/// A contrast scheme that ended (deleted, out of the carrier's reach, refused by `get` although
/// the view named it) or of the wrong kind counts as none: the person's allowed choice applies,
/// without one the default.
#[test]
fn an_ended_contrast_scheme_gives_way_to_the_choice() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    let signal = builtin_id(&f, "signal-standard-2");
    let office = builtin_id(&f, "office-1");
    let contrast = builtin_id(&f, "contrast-1");
    let c = config(&f);
    let s = settings(&f, READER, json!({ "highContrast": true }), Some(&office));
    names(&f, &ok(&f, READER, json!({})), &contrast, &signal);

    // refused by `get`
    f.state.borrow_mut().failures.insert(
        format!("get {contrast}"),
        json!({ "error_id": "object.not_found", "status": 404 }).to_string(),
    );
    names(&f, &ok(&f, READER, json!({})), &office, &signal);
    f.state.borrow_mut().failures.clear();
    // of the wrong kind
    set_links(&f, &c, LINK_CONTRAST, &[&signal]);
    names(&f, &ok(&f, READER, json!({})), &office, &signal);
    // out of the carrier's reach
    let elsewhere = hidden(&f, "elsewhere");
    set_links(&f, &c, LINK_CONTRAST, &[&elsewhere]);
    names(&f, &ok(&f, READER, json!({})), &office, &signal);
    // deleted
    let own = custom(&f, "contrast", "own-contrast");
    set_links(&f, &c, LINK_CONTRAST, &[&own]);
    names(&f, &ok(&f, READER, json!({})), &own, &signal);
    delete(&f, &own);
    names(&f, &ok(&f, READER, json!({})), &office, &signal);
    // without a choice of its own: the default
    set_links(&f, &s, LINK_SCHEME, &[]);
    names(&f, &ok(&f, READER, json!({})), &std1, &signal);
}

/// The choice is compared by family: a person who chose the newest edition while `allowed`
/// names an older one, or the other way round, keeps the choice, also beyond what a view names.
#[test]
fn the_choice_is_compared_by_family() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    let office = builtin_id(&f, "office-1");
    f.state.borrow_mut().lifecycle = true;
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.9.0", "to": "0.10.0" });
    let package = crate::with_second_standard(colors_logic::builtin());
    f.end(setup::setup(&f, &upgrade, &package)).unwrap();
    quiet(&f);
    let std2 = builtin_id(&f, "standard-2");
    let c = config(&f);
    set_links(&f, &c, LINK_COLOR_SCHEME, &[&office]);
    set_links(&f, &c, LINK_ALLOWED, &[&std1]);
    let signal = builtin_id(&f, "signal-standard-2");
    let s = settings(&f, READER, json!({}), Some(&std2));
    names(&f, &ok(&f, READER, json!({})), &std2, &signal);
    set_links(&f, &s, LINK_SCHEME, &[&std1]);
    names(&f, &ok(&f, READER, json!({})), &std2, &signal);
    // the newest edition allowed, the older one chosen
    set_links(&f, &c, LINK_ALLOWED, &[&std2]);
    names(&f, &ok(&f, READER, json!({})), &std2, &signal);
    // beyond what a view names
    set_links(&f, &c, LINK_ALLOWED, &[]);
    for i in 0..=REFS_PER_END {
        allow(&f, &custom(&f, "vivid", &format!("own-{i}")));
    }
    names(&f, &ok(&f, READER, json!({})), &office, &signal);
    allow(&f, &std1);
    set_links(&f, &s, LINK_SCHEME, &[&std2]);
    names(&f, &ok(&f, READER, json!({})), &std2, &signal);
    // a custom scheme of the family is not an edition of it
    let own = custom(&f, "standard", "own");
    set_links(&f, &s, LINK_SCHEME, &[&own]);
    names(&f, &ok(&f, READER, json!({})), &office, &signal);
}

/// With `base` and `signal` named, the default is read only for its logo: an error there gives no
/// logo, not a failed call.
#[test]
fn the_default_for_the_logo_never_fails_the_call() {
    let f = tenant();
    let office = builtin_id(&f, "office-1");
    let signal = builtin_id(&f, "signal-standard-2");
    let (ty, mut attrs) = setup::attributes(&colors_logic::builtin_family("standard").unwrap());
    attrs["format"] = json!(99);
    attrs["key"] = json!("future");
    attrs["family"] = json!("future");
    attrs["builtin"] = json!(false);
    attrs["edition"] = json!(0);
    let future = f.put_raw(&ty, ROOM_CUSTOM, attrs);
    let c = config(&f);
    set_links(&f, &c, LINK_COLOR_SCHEME, &[&future]);
    let both = json!({ "base": office, "signal": signal });
    let out = ok(&f, READER, both.clone());
    names(&f, &out, &office, &signal);
    assert_eq!(out["logo"], Value::Null);
    assert_eq!(
        run(&f, READER, json!({})).unwrap_err()["error_id"],
        "colors.format"
    );
    // no default at all: the module's account reads no built-in standard
    set_links(&f, &c, LINK_COLOR_SCHEME, &[]);
    delete(&f, &builtin_id(&f, "standard-1"));
    let out = ok(&f, READER, both);
    assert_eq!(out["logo"], Value::Null);
    assert_eq!(
        run(&f, READER, json!({})).unwrap_err()["error_id"],
        "colors.no_access"
    );
}

/// A settings object `person_settings` names and `get` refuses: the default applies, with nothing of
/// what was read before, and the result says so.
#[test]
fn a_refused_settings_object_gives_the_default_and_says_so() {
    let f = tenant();
    let office = builtin_id(&f, "office-1");
    let values = json!({ "mode": "dark", "highContrast": true });
    let s = settings(&f, READER, values, Some(&office));
    f.state.borrow_mut().failures.insert(
        format!("get {s}"),
        json!({ "error_id": "object.not_found", "status": 404 }).to_string(),
    );
    let out = ok(&f, READER, json!({}));
    names(
        &f,
        &out,
        &builtin_id(&f, "standard-1"),
        &builtin_id(&f, "signal-standard-2"),
    );
    assert_eq!(out["mode"], "system");
    assert_eq!(
        out["settings"],
        json!({ "state": "refused", "function": "get" })
    );
    // any other error is one of the call
    let other = json!({ "error_id": "store.unavailable", "status": 503 }).to_string();
    f.state
        .borrow_mut()
        .failures
        .insert(format!("get {s}"), other);
    let e = run(&f, READER, json!({})).unwrap_err();
    assert_eq!(e["error_id"], "store.unavailable");
}

/// A person who may not read the scheme chosen (the profile `colors:reader` lost) has no choice:
/// the default, no logo.
#[test]
fn without_the_right_to_read_the_choice_the_default_applies() {
    let f = tenant();
    let own = custom(&f, "office", "own");
    allow(&f, &own);
    logo(&f, &own);
    settings(&f, OUTSIDER, json!({ "mode": "dark" }), Some(&own));
    let out = ok(&f, OUTSIDER, json!({}));
    names(
        &f,
        &out,
        &builtin_id(&f, "standard-1"),
        &builtin_id(&f, "signal-standard-2"),
    );
    assert_eq!(out["logo"], Value::Null);
    assert_eq!(out["mode"], "dark");
}

/// `person: false` with the `etag` of the same caller: unchanged only when the caller has no
/// settings.
#[test]
fn person_false_and_the_etag() {
    let f = tenant();
    let with = ok(&f, READER, json!({}))["etag"].clone();
    let out = ok(&f, READER, json!({ "person": false, "etag": with }));
    assert_eq!(out["unchanged"], true);
    settings(&f, READER, json!({ "mode": "dark" }), None);
    let with = ok(&f, READER, json!({}))["etag"].clone();
    let out = ok(&f, READER, json!({ "person": false, "etag": with }));
    assert!(out.get("unchanged").is_none());
}

/// Every state of the field `settings`: `read` with stored settings; `none` before the person stored
/// any, for a caller who is no person, outside a request and with `person: false`; `refused` when the
/// kernel refuses a person their own settings (`object.*`): the default applies, never told as `none`,
/// and the `etag` of one state does not hold in another. Other errors are errors of the call.
#[test]
fn the_result_tells_whether_the_settings_were_read() {
    let f = tenant();
    let none = json!({ "state": "none" });
    let before = ok(&f, READER, json!({}));
    assert_eq!(before["settings"], none);
    let office = builtin_id(&f, "office-1");
    let values = json!({ "mode": "dark", "highContrast": true });
    settings(&f, READER, values, Some(&office));
    let read = ok(&f, READER, json!({}));
    assert_eq!(read["settings"], json!({ "state": "read" }));
    assert_eq!(read["mode"], "dark");
    let without = ok(&f, READER, json!({ "person": false }));
    assert_eq!(without["settings"], none);
    assert_eq!(ok(&f, AGENT, json!({}))["settings"], none);

    let fail = |id: &str, status: u16| {
        let e = json!({ "error_id": id, "status": status }).to_string();
        let mut s = f.state.borrow_mut();
        s.failures.insert("person_settings".into(), e);
    };
    fail("object.not_found", 404);
    let refused = ok(&f, READER, json!({ "etag": read["etag"] }));
    assert_eq!(
        refused["settings"],
        json!({ "state": "refused", "function": "person-settings" })
    );
    assert_eq!(refused["mode"], "system");
    assert_eq!(refused["base"], before["base"]);
    // the same values as without settings, and still another etag, in both directions
    assert_ne!(refused["etag"], before["etag"]);
    let again = ok(&f, READER, json!({ "etag": refused["etag"] }));
    assert_eq!(again, json!({ "etag": refused["etag"], "unchanged": true }));
    let out = ok(
        &f,
        READER,
        json!({ "person": false, "etag": refused["etag"] }),
    );
    assert_eq!(out["settings"], none);
    assert_eq!(ok(&f, AGENT, json!({}))["settings"], none);

    fail("store.unavailable", 503);
    let e = run(&f, READER, json!({})).unwrap_err();
    assert_eq!(e["error_id"], "store.unavailable");
    f.state.borrow_mut().failures.clear();
    assert_eq!(ok(&f, READER, json!({ "etag": refused["etag"] })), read);
    f.state.borrow_mut().not_requested = true;
    let out = ok(&f, READER, json!({}));
    assert_eq!(out["mode"], "system");
    assert_eq!(out["settings"], none);
}

/// The configuration is deleted: the newest `standard` and `signal-standard` apply, and nothing else
/// can be chosen, until there is a configuration again.
#[test]
fn without_the_deleted_configuration_the_built_in_defaults_apply() {
    let f = tenant();
    let office = builtin_id(&f, "office-1");
    settings(&f, READER, json!({ "mode": "dark" }), Some(&office));
    assert_eq!(ok(&f, READER, json!({}))["base"]["id"], json!(office));
    let h = f.as_(GUARDIAN);
    let delete = json!([{ "op": "delete", "id": config(&f) }]);
    h.end(h.order(&delete.to_string())).unwrap();
    let out = ok(&f, READER, json!({}));
    names(
        &f,
        &out,
        &builtin_id(&f, "standard-1"),
        &builtin_id(&f, "signal-standard-2"),
    );
    // `setup` of the next version makes one with the defaults, and the choice counts again
    f.state.borrow_mut().lifecycle = true;
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.14.1", "to": "0.15.0" });
    f.end(setup::setup(&f, &upgrade, colors_logic::builtin()))
        .unwrap();
    quiet(&f);
    assert_eq!(ok(&f, READER, json!({}))["base"]["id"], json!(office));
}

/// The path for an `allowed` longer than a view: each scheme is read once there too.
#[test]
fn a_long_allowed_reads_each_object_once() {
    let f = tenant();
    let std1 = builtin_id(&f, "standard-1");
    f.state.borrow_mut().lifecycle = true;
    let upgrade = json!({ "on": "upgrade", "module": "colors", "from": "0.9.0", "to": "0.10.0" });
    let package = crate::with_second_standard(colors_logic::builtin());
    f.end(setup::setup(&f, &upgrade, &package)).unwrap();
    quiet(&f);
    let std2 = builtin_id(&f, "standard-2");
    let c = config(&f);
    set_links(&f, &c, LINK_COLOR_SCHEME, &[&builtin_id(&f, "office-1")]);
    set_links(&f, &c, LINK_ALLOWED, &[]);
    for i in 0..=REFS_PER_END {
        allow(&f, &custom(&f, "vivid", &format!("own-{i}")));
    }
    allow(&f, &std1);
    settings(&f, READER, json!({}), Some(&std2));
    names(
        &f,
        &ok(&f, READER, json!({})),
        &std2,
        &builtin_id(&f, "signal-standard-2"),
    );
    let calls = calls(&f);
    assert_eq!(
        calls
            .iter()
            .filter(|x| x.1 == "query" && x.2.contains("builtin"))
            .count(),
        1
    );
    let mut seen = std::collections::BTreeSet::new();
    for x in calls
        .iter()
        .filter(|x| x.0 == CARRIER && (x.1 == "get" || x.1 == "may"))
    {
        assert!(seen.insert((x.1, x.2.clone())), "{} {} twice", x.1, x.2);
    }
}

/// The host calls of a typical call: a person with a built-in choice and no logo. The built-in
/// editions are asked for once; each object is read and its room told once.
#[test]
fn a_typical_call_asks_the_host_little() {
    let f = tenant();
    let office = builtin_id(&f, "office-1");
    settings(&f, READER, json!({ "mode": "dark" }), Some(&office));
    let out = ok(&f, READER, json!({}));
    let c = calls(&f);
    assert_eq!(
        c.iter()
            .filter(|x| x.1 == "query" && x.2.contains("builtin"))
            .count(),
        1
    );
    let mut seen = std::collections::BTreeSet::new();
    for x in c
        .iter()
        .filter(|x| x.0 == CARRIER && (x.1 == "get" || x.1 == "may"))
    {
        assert!(seen.insert((x.1, x.2.clone())), "{} {} twice", x.1, x.2);
    }
    // one `me` of the system account, whose own objects alone count as editions
    assert!(c.len() <= 15, "{}", c.len());
    f.state.borrow_mut().calls.clear();
    ok(&f, READER, json!({ "etag": out["etag"] }));
    assert_eq!(calls(&f).len(), c.len());
}

// the logo

/// The logo of the effective base scheme; without one, that of the tenant's default; else
/// `null`. Read with the caller's right.
#[test]
fn the_logo_rule() {
    let f = tenant();
    let own = custom(&f, "standard", "own");
    let theirs = custom(&f, "office", "theirs");
    set_links(&f, &config(&f), LINK_COLOR_SCHEME, &[&own]);
    allow(&f, &theirs);
    settings(&f, READER, json!({}), Some(&theirs));
    assert_eq!(ok(&f, READER, json!({}))["logo"], Value::Null);

    let default_logo = logo(&f, &own);
    let v = f.store().objects[&default_logo].version;
    assert_eq!(
        ok(&f, READER, json!({}))["logo"],
        json!({ "id": default_logo, "version": v })
    );
    let own_logo = logo(&f, &theirs);
    let v = f.store().objects[&own_logo].version;
    let out = ok(&f, READER, json!({}));
    assert_eq!(out["base"]["id"], json!(theirs));
    assert_eq!(out["logo"], json!({ "id": own_logo, "version": v }));
    // a named base scheme without a logo: the default's
    let office = builtin_id(&f, "office-1");
    let out = ok(&f, READER, json!({ "base": office }));
    assert_eq!(out["logo"]["id"], json!(default_logo));
    // without the right to read it: null
    for who in [OUTSIDER, AGENT] {
        let out = ok(&f, who, json!({}));
        assert_eq!(out["base"]["id"], json!(own));
        if who == OUTSIDER {
            assert_eq!(out["logo"], Value::Null);
        } else {
            assert_eq!(out["logo"]["id"], json!(default_logo), "the agent reads");
        }
    }
}

// etag

/// The `etag` stays while nothing changes; passed in, it gives `{ etag, unchanged: true }` and
/// nothing else. It changes with a scheme, the mode, a new logo, a new version of the logo, the
/// configuration and the person's choice.
#[test]
fn the_etag_changes_exactly_with_what_the_result_depends_on() {
    let f = tenant();
    let own = custom(&f, "office", "own");
    allow(&f, &own);
    let s = settings(&f, READER, json!({ "mode": "light" }), Some(&own));
    let first = ok(&f, READER, json!({}));
    let etag = first["etag"].clone();
    assert_eq!(ok(&f, READER, json!({}))["etag"], etag);
    let same = ok(&f, READER, json!({ "etag": etag }));
    assert_eq!(same, json!({ "etag": etag, "unchanged": true }));
    // an etag that does not hold: the whole result
    let other = ok(&f, READER, json!({ "etag": "0" }));
    assert_eq!(other, first);

    let mut seen = vec![etag.clone()];
    let mut changed = |what: &str| {
        let out = ok(&f, READER, json!({ "etag": seen.last().unwrap() }));
        assert!(out.get("unchanged").is_none(), "{what}");
        let e = out["etag"].clone();
        assert!(!seen.contains(&e), "{what}");
        seen.push(e);
    };
    touch(&f, &own, |a| {
        a.insert("title".into(), json!("changed"));
    });
    changed("scheme");
    touch(&f, &s, |a| {
        a.insert("mode".into(), json!("dark"));
    });
    changed("mode");
    let l = logo(&f, &own);
    changed("new logo");
    touch(&f, &l, |_| {});
    changed("logo content");
    let c = config(&f);
    touch(&f, &c, |_| {});
    changed("configuration");
    set_links(&f, &s, LINK_SCHEME, &[]);
    changed("choice");
    let signal = builtin_id(&f, "signal-standard-2");
    touch(&f, &signal, |_| {});
    changed("signal scheme");
}

/// Changing and deleting a logo through orders changes the `etag`: that of the scheme's own logo, which
/// also gives the scheme a new version, and that of the default's logo shown with a scheme without
/// one, where neither resolved scheme changes and the logo's own entry in the stamp counts.
#[test]
fn a_changed_or_deleted_logo_changes_the_etag() {
    for of_default in [false, true] {
        let f = tenant();
        let chosen = custom(&f, "office", "chosen");
        allow(&f, &chosen);
        settings(&f, READER, json!({}), Some(&chosen));
        let default = custom(&f, "standard", "default");
        set_links(&f, &config(&f), LINK_COLOR_SCHEME, &[&default]);
        let whole = if of_default { &default } else { &chosen };
        let l = logo(&f, whole);
        let write = |op: Value| {
            let h = f.as_(PERSON);
            h.end(h.order(&json!([op]).to_string())).unwrap();
        };
        let mut last = ok(&f, READER, json!({}));
        assert_eq!(last["base"]["id"], json!(chosen));
        assert_eq!(last["logo"]["id"], json!(l));
        let png = base64_encode(&colors_logic::rules::PNG_SIGNATURE);
        let content = json!({ "op": "content", "id": l, "mediaType": "image/png", "base64": png });
        for op in [content, json!({ "op": "delete", "id": l })] {
            let version = f.store().objects[whole].version;
            write(op.clone());
            assert!(f.store().objects[whole].version > version, "{op}");
            let out = ok(&f, READER, json!({ "etag": last["etag"] }));
            assert!(out.get("unchanged").is_none(), "{op}");
            assert_ne!(out["etag"], last["etag"], "{op}");
            assert_eq!(out["base"] == last["base"], of_default, "{op}");
            assert_eq!(out["signal"], last["signal"]);
            last = out;
        }
        assert_eq!(last["logo"], Value::Null);
    }
}

/// Every part of the stamp changes the `etag`, the module's version and `calc` included.
#[test]
fn every_part_of_the_stamp_changes_the_etag() {
    let stamp = Stamp {
        module: "0.10.0".into(),
        calc: 1,
        base: ("b".into(), 1),
        signal: ("s".into(), 1),
        config: Some(("c".into(), 1)),
        state: "read".into(),
        settings: Some(("p".into(), 1)),
        logo: Some(("l".into(), 1)),
    };
    let e = stamp.etag();
    assert_eq!(e.len(), 32);
    assert!(
        e.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    assert_eq!(stamp.clone().etag(), e);
    let changes: [fn(&mut Stamp); 15] = [
        |s| s.module = "0.10.1".into(),
        |s| s.calc = 2,
        |s| s.base.0 = "x".into(),
        |s| s.base.1 = 2,
        |s| s.signal.0 = "x".into(),
        |s| s.signal.1 = 2,
        |s| s.config = None,
        |s| s.config = Some(("c".into(), 2)),
        |s| s.settings = None,
        |s| s.state = "none".into(),
        |s| s.state = "refused".into(),
        |s| s.settings = Some(("p".into(), 2)),
        |s| s.logo = None,
        |s| s.logo = Some(("m".into(), 1)),
        |s| s.logo = Some(("l".into(), 2)),
    ];
    let mut seen = vec![e];
    for change in changes {
        let mut s = stamp.clone();
        change(&mut s);
        let e = s.etag();
        assert!(!seen.contains(&e), "{}", s.text());
        seen.push(e);
    }
}

// who reads what

/// The settings first, as the caller, before the carrier is taken; then the configuration and
/// the chosen schemes as the carrier; the logo as the caller. Nothing is written.
#[test]
fn settings_as_the_caller_then_the_choice_as_the_carrier() {
    let f = tenant();
    let own = custom(&f, "office", "own");
    allow(&f, &own);
    logo(&f, &own);
    let s = settings(&f, READER, json!({ "mode": "dark" }), Some(&own));
    let before = f.store().objects.clone();
    f.state.borrow_mut().calls.clear();
    ok(&f, READER, json!({}));
    let c = calls(&f);
    let at = c.iter().position(|x| x.1 == "impersonate").unwrap();
    assert_eq!(c[0], (READER.into(), "person_settings", String::new()));
    assert_eq!(c[1], (READER.into(), "get", s));
    assert_eq!(at, 2);
    assert_eq!(c[at].0, READER);
    let config_query = c
        .iter()
        .position(|x| x.1 == "query" && x.2.starts_with("colors:Config "))
        .unwrap();
    assert!(config_query > at);
    assert_eq!(c[config_query].0, CARRIER);
    assert!(c[config_query].2.contains("\"references\":true"));
    // after the carrier's part only the caller's reads of the logo
    let last_carrier = c.iter().rposition(|x| x.0 == CARRIER).unwrap();
    assert!(
        c[last_carrier + 1..]
            .iter()
            .all(|x| x.0 == READER && x.1 == "get")
    );
    assert_eq!(c[last_carrier + 1].2, own);
    assert!(
        !c.iter()
            .any(|x| x.1 == "order" || x.1 == "person_settings" && x.0 != READER)
    );
    let after = f.store().objects;
    assert_eq!(before.len(), after.len());
    for (id, o) in before {
        assert_eq!(after[&id].version, o.version);
    }
}

/// The carrier's handle, like the caller's, only reads: in a data source a write is refused.
#[test]
fn the_carrier_only_reads_in_the_data_source() {
    let f = tenant();
    f.state.borrow_mut().read_only = true;
    let sys = f.as_(READER).impersonate("system").unwrap();
    let e = sys.order("[]").unwrap_err();
    assert_eq!(error_id(&e), "module.read_only");
    f.state.borrow_mut().aborted = None;
    f.state.borrow_mut().read_only = false;
}

// the form of the whole result

fn snapshot(name: &str, got: &str) {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshot")
        .join(format!("{name}.json"));
    let got = format!("{got}\n");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, &got).expect("write snapshot");
        return;
    }
    let want = fs::read_to_string(&p).expect("snapshot file; create it with UPDATE_SNAPSHOTS=1");
    assert!(got == want, "{name}: the form of the result changed");
}

/// A whole result of `resolve` with a logo, pinned as a snapshot whose name says its type
/// (`scheme-*.json` is a `ResolvedScheme`); the type check of the browser code reads it. The
/// `etag` depends on the module's version and is replaced by a fixed value.
#[test]
fn the_whole_result_has_its_form() {
    let f = tenant();
    let own = custom(&f, "standard", "own");
    set_links(&f, &config(&f), LINK_COLOR_SCHEME, &[&own]);
    logo(&f, &own);
    let office = builtin_id(&f, "office-1");
    settings(&f, READER, json!({ "mode": "dark" }), Some(&office));
    let mut out = ok(&f, READER, json!({}));
    assert_eq!(out["logo"]["id"].as_str().map(str::len), Some(36));
    out["etag"] = json!("0123456789abcdef0123456789abcdef");
    snapshot(
        "scheme-office-logo",
        &serde_json::to_string_pretty(&out).unwrap(),
    );
}

// the fake kernel's host functions for `resolve`

/// `person_settings` as the kernel's `settings_for_code`: the empty form before the person wrote
/// any, then id, version and the attributes (the reference `scheme` is none of them); errors for
/// accounts that are no person and outside a request of the person.
#[test]
fn the_fake_answers_person_settings_as_the_kernel() {
    let f = tenant();
    let h = f.as_(READER);
    let v: Value = serde_json::from_str(&h.person_settings().unwrap()).unwrap();
    assert_eq!(
        v,
        json!({ "module": "colors", "type": "colors:Settings", "id": null, "version": 0, "values": {} })
    );
    let office = builtin_id(&f, "office-1");
    let s = settings(
        &f,
        READER,
        json!({ "mode": "dark", "highContrast": true }),
        Some(&office),
    );
    let v: Value = serde_json::from_str(&h.person_settings().unwrap()).unwrap();
    assert_eq!(v["id"], json!(s));
    assert_eq!(v["version"], json!(f.store().objects[&s].version));
    assert_eq!(v["values"], json!({ "mode": "dark", "highContrast": true }));
    // another person's settings are not theirs
    let v: Value = serde_json::from_str(&f.as_(PERSON).person_settings().unwrap()).unwrap();
    assert_eq!(v["id"], Value::Null);
    for who in [AGENT, CARRIER] {
        let e = f.as_(who).person_settings().unwrap_err();
        assert_eq!(error_id(&e), "settings.not_person");
    }
    let e = h
        .impersonate("system")
        .unwrap()
        .person_settings()
        .unwrap_err();
    assert_eq!(error_id(&e), "settings.not_person");
    f.state.borrow_mut().not_requested = true;
    assert_eq!(
        error_id(&h.person_settings().unwrap_err()),
        "settings.not_requested"
    );
    f.state.borrow_mut().not_requested = false;
    // the person's room: only the person reads it, not the carrier, not the guardian
    assert!(h.get(&s).is_ok());
    for who in [CARRIER, GUARDIAN, PERSON] {
        assert!(f.as_(who).get(&s).is_err(), "{who}");
    }
    let view: Value = serde_json::from_str(&h.get(&s).unwrap()).unwrap();
    assert_eq!(view["references"]["scheme"], json!([office]));
}

/// `references` names both sides of a reference, only readable objects, at most 100 per end
/// with `referencesTruncated`; `ends` pages the links before it leaves out unreadable objects;
/// a logo is read with the rights of its scheme.
#[test]
fn the_fake_names_references_and_ends_as_the_kernel() {
    let f = tenant();
    let own = custom(&f, "standard", "own");
    let l = logo(&f, &own);
    let reader = f.as_(READER);
    let view: Value = serde_json::from_str(&reader.get(&own).unwrap()).unwrap();
    assert_eq!(view["references"]["logo"], json!([l]));
    let lv: Value = serde_json::from_str(&reader.get(&l).unwrap()).unwrap();
    assert_eq!(lv["references"]["scheme"], json!([own]));
    assert!(f.as_(OUTSIDER).get(&l).is_err());
    assert!(reader.may(&l, "read", None).unwrap());

    let c = config(&f);
    let std1 = builtin_id(&f, "standard-1");
    let view: Value = serde_json::from_str(&reader.get(&std1).unwrap()).unwrap();
    assert_eq!(view["references"]["colorSchemeOf"], json!([c]));
    // the configuration with more than 100 allowed, one of them unreadable
    let (ty, attrs) = setup::attributes(&colors_logic::builtin_family("duet").unwrap());
    let hidden = f.put(&ty, ROOM_OTHER, attrs, false);
    allow(&f, &hidden);
    let mut all = vec![];
    for i in 0..REFS_PER_END {
        let x = custom(&f, "office", &format!("x-{i}"));
        allow(&f, &x);
        all.push(x);
    }
    let view: Value = serde_json::from_str(&reader.get(&c).unwrap()).unwrap();
    assert_eq!(view["references"]["allowed"].as_array().unwrap().len(), 100);
    assert_eq!(view["referencesTruncated"], json!(["allowed"]));
    let page: Value = serde_json::from_str(&reader.ends(&c, "allowed", 0, 3).unwrap()).unwrap();
    let office = builtin_id(&f, "office-1");
    let contrast = builtin_id(&f, "contrast-1");
    // three links, the unreadable one left out
    assert_eq!(page, json!([office, contrast]));
    let page: Value = serde_json::from_str(&reader.ends(&c, "allowed", 3, 500).unwrap()).unwrap();
    assert_eq!(page, json!(all));
    let page: Value = serde_json::from_str(&reader.ends(&c, "allowed", 500, 500).unwrap()).unwrap();
    assert_eq!(page, json!([]));
    let e = reader.ends(&c, "nothing", 0, 1).unwrap_err();
    assert_eq!(error_id(&e), "reference.unknown_end");
    let e = f.as_(OUTSIDER).ends(&c, "allowed", 0, 1).unwrap_err();
    assert_eq!(error_id(&e), "object.not_found");
}
