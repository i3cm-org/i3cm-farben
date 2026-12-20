//! The JSON forms of `check` and `resolve` pinned by snapshots in `tests/snapshot/`: field names,
//! nesting, the order of findings and summaries, which fields are left out when empty, and how a
//! finding without a mode is written. A change of the form shows up as a difference here.
//!
//! The file name says which form a snapshot has: `check-*.json` is the result of `check`,
//! `resolve-*.json` the values of `resolve`. The type check of the browser code reads them by
//! this name (`test/ui/generate.mjs`).
//!
//! To accept a deliberate change, run the tests with `UPDATE_SNAPSHOTS=1` and review the diff.

use std::fs;
use std::path::PathBuf;

use colors_logic::model::{BaseScheme, Scheme, SignalScheme, builtin, builtin_family};
use colors_logic::{Module, check, resolve};

fn snapshot(name: &str, got: &str) {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshot")
        .join(format!("{name}.json"));
    let got = format!("{got}\n");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        fs::write(&p, &got).expect("write snapshot");
        return;
    }
    let want = fs::read_to_string(&p).expect("snapshot file; create it with UPDATE_SNAPSHOTS=1");
    if got != want {
        let line = got
            .lines()
            .zip(want.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(got.lines().count().min(want.lines().count()));
        panic!(
            "{name}: the JSON form changed at line {}:\n got: {:?}\nwant: {:?}",
            line + 1,
            got.lines().nth(line),
            want.lines().nth(line)
        );
    }
}

fn module(name: &str, start: Option<i64>) -> Module {
    Module {
        name: name.into(),
        start,
    }
}

fn base(family: &str) -> BaseScheme {
    match builtin_family(family) {
        Some(Scheme::Base(b)) => b,
        _ => panic!("{family}"),
    }
}

/// A built-in signal scheme by its key.
fn signal_edition(key: &str) -> SignalScheme {
    match builtin().iter().find(|s| s.key() == key) {
        Some(Scheme::Signal(s)) => s.clone(),
        _ => panic!("{key}"),
    }
}

/// The first edition of the built-in signal scheme; the snapshots below were taken with it.
fn signal() -> SignalScheme {
    signal_edition("signal-standard-1")
}

fn pretty<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).unwrap()
}

#[test]
fn check_of_a_base_scheme_with_modules() {
    let s = builtin_family("office").expect("office");
    // two modules close together, one sharing a start number, one without
    let mods = [
        module("files", Some(22)),
        module("mail", Some(23)),
        module("tasks", Some(22)),
        module("notes", None),
    ];
    let r = check(&s, None, Some(&mods)).expect("check");
    snapshot("check-base-office-modules", &pretty(&r));
}

#[test]
fn check_of_a_base_scheme_without_modules() {
    let s = builtin_family("contrast").expect("contrast");
    let r = check(&s, None, None).expect("check");
    snapshot("check-base-contrast", &pretty(&r));
}

#[test]
fn check_of_a_signal_scheme() {
    let r = check(&Scheme::Signal(signal()), None, None).expect("check");
    snapshot("check-signal-standard", &pretty(&r));
}

/// The second edition: no `clip.signal`, four `clip.scale` in light mode.
#[test]
fn check_of_the_second_signal_edition() {
    let s = builtin_family("signal-standard").expect("signal-standard");
    assert_eq!(s.key(), "signal-standard-2");
    let r = check(&s, None, None).expect("check");
    assert!(!r.findings.iter().any(|f| f.check == "clip.signal"));
    snapshot("check-signal-standard-2", &pretty(&r));
}

#[test]
fn check_with_omitted_findings_and_remark() {
    // 15 modules on one number: 105 pairs, 100 listed, 5 omitted, and the remark
    let s = builtin_family("standard").expect("standard");
    let mods: Vec<Module> = (0..15)
        .map(|i| module(&format!("m{i:03}"), Some(5)))
        .collect();
    let r = check(&s, None, Some(&mods)).expect("check");
    assert_eq!(r.summary["start.same"].omitted, 5);
    assert!(r.remark.is_some());
    snapshot("check-base-same-start", &pretty(&r));
}

#[test]
fn check_with_clipped_paper_and_texts() {
    // light paper with chroma 0.3, dark inverse outside sRGB, light muted found by the rule with
    // chroma 0.5
    let mut s = base("standard");
    (s.key, s.family, s.builtin, s.edition) = ("own".into(), "own".into(), false, 0);
    s.paper_light.c = 0.3;
    for r in s.texts.iter_mut() {
        match (r.role.as_str(), r.mode.as_str()) {
            ("inverse", "dark") => r.c = 0.3,
            ("muted", "light") => r.c = 0.5,
            _ => {}
        }
    }
    let r = check(&Scheme::Base(s), None, None).expect("check");
    assert_eq!(r.summary["clip.text"].warning, 2);
    assert_eq!(r.summary["clip.text"].note, 1);
    snapshot("check-base-clip-text", &pretty(&r));
}

#[test]
fn resolve_with_a_signal_scheme() {
    let r = resolve(&base("standard"), Some(&signal())).expect("resolve");
    snapshot("resolve-standard-signal", &pretty(&r));
}

#[test]
fn resolve_with_the_second_signal_edition() {
    let r = resolve(
        &base("standard"),
        Some(&signal_edition("signal-standard-2")),
    )
    .expect("resolve");
    snapshot("resolve-standard-signal-2", &pretty(&r));
}

#[test]
fn resolve_without_a_signal_scheme() {
    let r = resolve(&base("standard"), None).expect("resolve");
    snapshot("resolve-standard", &pretty(&r));
}

/// An own base scheme whose results carry the fields the built-in schemes never produce: a dark
/// gray light paper (L 0.30) on which the rules for muted and disabled find nothing and no signal
/// text reaches 4.55:1, and a color whose hover misses 4.5:1 with its text color named.
fn mid_paper() -> BaseScheme {
    let mut s = base("standard");
    (s.key, s.family, s.builtin, s.edition) = ("own".into(), "own".into(), false, 0);
    s.paper_light.l = 0.30;
    (s.colors[0].l, s.colors[0].c, s.colors[0].h) = (0.6, 0.3, 315.0);
    let r = s
        .shade_rules
        .iter_mut()
        .find(|r| r.name == "slightlyDarker")
        .expect("rule");
    (r.amount, r.chroma) = (0.0, 0.0);
    s
}

#[test]
fn check_with_text_choice_and_failed_rules() {
    let r = check(&Scheme::Base(mid_paper()), None, None).expect("check");
    assert!(
        r.findings
            .iter()
            .any(|f| f.check == "text.contrast" && f.text.is_some())
    );
    assert!(r.findings.iter().any(|f| f.place == "rule"));
    snapshot("check-base-mid-paper", &pretty(&r));
}

#[test]
fn resolve_with_failed_rules_and_signal_text() {
    let r = resolve(&mid_paper(), Some(&signal())).expect("resolve");
    assert_eq!(r.light.text.rule_failed, vec!["muted", "disabled"]);
    assert!(r.light.signals.iter().any(|k| !k.text_found));
    snapshot("resolve-mid-paper-signal", &pretty(&r));
}

/// The four checks of the red–yellow–green scale with findings: an own signal scheme whose anchors
/// run against the lightness ramp in a deficiency view (`scale.step`, `scale.order` without
/// limit), on an own base scheme with a grey light paper (L 0.90, `#dedede`) on which the lightest
/// step misses 3:1 on its own surface (`scale.color`), and clipped steps (`clip.scale`). The
/// contrasts differ from those of the built-in signal scheme on the same paper because the anchors
/// give step 4 another chroma and hue.
#[test]
fn check_of_the_scale_with_findings() {
    let mut g = signal();
    (g.key, g.family, g.builtin, g.edition) = ("sig".into(), "sig".into(), false, 0);
    for (key, h) in [("error", 120.0), ("warning", 345.0), ("ok", 0.0)] {
        let k = g.classes.iter_mut().find(|k| k.key == key).expect("class");
        (k.c, k.h) = (0.15, h);
    }
    let mut b = base("standard");
    (b.key, b.family, b.builtin, b.edition) = ("own".into(), "own".into(), false, 0);
    b.paper_light.l = 0.90;
    let r = check(&Scheme::Signal(g), Some(&b), None).expect("check");
    for check in ["scale.color", "scale.step", "scale.order", "clip.scale"] {
        assert!(r.findings.iter().any(|f| f.check == check), "{check}");
    }
    assert!(
        r.findings
            .iter()
            .any(|f| f.check == "scale.order" && f.limit.is_none())
    );
    snapshot("check-signal-scale", &pretty(&r));
}
