//! Own cases without reference file: clipping, lock, lengths, start numbers, determinism, failing
//! searches, every row of the threshold table, the invariant of the text colors, validation
//! errors, cloning and the effective choice.

use crate::base::{Mode, TextChoice, Texts, text_like};
use crate::checks::{Level, Module, classify};
use crate::color::Rgb;
use crate::model::{BaseColor, BaseScheme, Scheme, SignalScheme, builtin_family};
use crate::rules::{self, Kind, PersonChoice, TenantChoice};
use crate::*;

fn standard() -> BaseScheme {
    match builtin_family("standard") {
        Some(Scheme::Base(b)) => b,
        _ => panic!("standard"),
    }
}

fn signal() -> SignalScheme {
    match builtin_family("signal-standard") {
        Some(Scheme::Signal(s)) => s,
        _ => panic!("signal-standard"),
    }
}

fn own(mut s: BaseScheme) -> BaseScheme {
    s.key = "own".into();
    s.family = "own".into();
    s.builtin = false;
    s.edition = 0;
    s
}

fn own_signal() -> SignalScheme {
    let mut s = signal();
    (s.key, s.family, s.builtin, s.edition) = ("sig".into(), "sig".into(), false, 0);
    s
}

fn color(l: f64, c: f64, h: f64) -> BaseColor {
    BaseColor {
        l,
        c,
        h,
        origin: "manual".into(),
        dark_lock: false,
        dark_l: None,
        dark_c: None,
        dark_h: None,
    }
}

fn with_length(n: usize) -> BaseScheme {
    let mut s = own(standard());
    s.colors = (0..n)
        .map(|i| {
            color(
                0.6,
                0.1,
                (i as f64 * 360.0 / n as f64 * 100.0).round() / 100.0,
            )
        })
        .collect();
    s.length = n;
    s
}

fn errors(r: Result<(), rules::Error>) -> &'static str {
    r.err().map(|e| e.error).unwrap_or("ok")
}

fn field(r: Result<(), rules::Error>) -> (&'static str, String) {
    match r {
        Ok(()) => ("ok", String::new()),
        Err(e) => (e.error, e.field.unwrap_or_default()),
    }
}

fn findings<'a>(r: &'a CheckResult, check: &str) -> Vec<&'a Finding> {
    r.findings.iter().filter(|f| f.check == check).collect()
}

fn module(name: &str, start: Option<i64>) -> Module {
    Module {
        name: name.into(),
        start,
    }
}

#[test]
fn builtin_data_is_valid() {
    let all = builtin();
    for s in all {
        validate(s).unwrap_or_else(|e| panic!("{}: {e:?}", s.key()));
        assert!(s.key().ends_with("-1"));
    }
    let families: Vec<_> = all.iter().map(|s| s.family()).collect();
    assert_eq!(
        families,
        [
            "standard",
            "office",
            "contrast",
            "duet",
            "vivid",
            "rubric",
            "signal-standard"
        ]
    );
}

#[test]
fn clipping_is_reported() {
    let mut s = own(standard());
    s.colors[0] = color(0.9, 0.3, 30.0);
    let res = check_base(&s, None).unwrap();
    let clip = res
        .findings
        .iter()
        .find(|f| f.check == "clip.base" && f.place == "0 light base")
        .expect("clip.base");
    assert_eq!((clip.level, clip.mode), (Level::Warning, Some("light")));
    assert!(clip.value > 0.2);
    assert!(
        res.findings
            .iter()
            .any(|f| f.check == "clip.shade" && f.level == Level::Note)
    );
    let r = resolve(&s, None).unwrap();
    let c = r
        .clipped
        .iter()
        .find(|c| c.place == "0 light base")
        .unwrap();
    assert_eq!(c.c_target, 0.3);
    assert!(c.c_actual < 0.1);
}

#[test]
fn clipping_of_the_dark_base_color() {
    // a locked dark color outside sRGB is clipped like any notated base color
    let mut s = own(standard());
    s.colors[2].dark_lock = true;
    (s.colors[2].dark_l, s.colors[2].dark_c, s.colors[2].dark_h) =
        (Some(0.5), Some(0.4), Some(150.0));
    let res = check_base(&s, None).unwrap();
    let f = res
        .findings
        .iter()
        .find(|f| f.check == "clip.base" && f.place == "2 dark base")
        .expect("clip.base dark");
    assert_eq!((f.level, f.mode), (Level::Warning, Some("dark")));
}

#[test]
fn lock_replaces_the_dark_rule() {
    let mut s = own(standard());
    s.colors[3].dark_lock = true;
    (s.colors[3].dark_l, s.colors[3].dark_c, s.colors[3].dark_h) =
        (Some(0.5), Some(0.05), Some(200.0));
    let res = resolve_base(&s).unwrap();
    let e = res.dark.colors[3].base;
    assert_eq!(e.oklch, [0.5, 0.05, 200.0]);
    assert_eq!(
        res.dark.colors[3].base.rgb,
        color::oklch_to_rgb(0.5, 0.05, 200.0).rgb
    );
    let other = res.dark.colors[4].base.oklch[0];
    assert_eq!(other, num::round_to(0.3 + 0.45 * s.colors[4].l, 5));
    // the six dark shades start from the locked values, not from the dark rule
    for (i, r) in s.shade_rules.iter().enumerate() {
        let k = model::SHADE_NAMES
            .iter()
            .position(|n| *n == r.name)
            .unwrap();
        let (l2, c2) = base::apply_rule(r.kind == "lighter", r.amount, r.chroma, 0.5, 0.05);
        let shade = res.dark.colors[3].shades[k];
        assert_eq!(shade.oklch[0], num::round_to(l2, 5), "rule {i}");
        assert_eq!(shade.target[1], num::round_to(c2, 5));
        assert_eq!(shade.oklch[2], 200.0);
        assert_eq!(shade.rgb, color::oklch_to_rgb(l2, c2, 200.0).rgb);
    }
    // the light shades of that number are untouched by the lock
    assert_eq!(
        res.light.colors[3],
        resolve_base(&own(standard())).unwrap().light.colors[3]
    );

    let mut g = signal();
    g.classes[0].dark_lock = true;
    (
        g.classes[0].dark_l,
        g.classes[0].dark_c,
        g.classes[0].dark_h,
    ) = (Some(0.75), Some(0.1), Some(140.0));
    let paper = resolve_base(&standard()).unwrap();
    let r = resolve_signal(&g, paper.light.paper, paper.dark.paper).unwrap();
    assert_eq!(r[0].dark.oklch[0], 0.75);
    assert_eq!(r[0].dark.color, color::oklch_to_rgb(0.75, 0.1, 140.0).rgb);
}

#[test]
fn l_is_limited_to_one_and_hue_stays_below_360() {
    // the dark rule may reach L 2; output and the shades for dark use L 1
    let mut s = own(standard());
    (s.dark_rule.l0, s.dark_rule.l1) = (1.0, 1.0);
    s.colors[0].h = 359.996;
    let res = resolve_base(&s).unwrap();
    for c in &res.dark.colors {
        assert_eq!(c.base.oklch[0], 1.0);
        assert!(c.shades.iter().all(|e| e.oklch[0] <= 1.0));
    }
    assert_eq!(res.light.colors[0].base.oklch[2], 0.0);
    assert_eq!(res.light.colors[0].base.target[2], 0.0);
}

#[test]
fn lengths_and_start_modulo() {
    for n in [6, 48] {
        let s = with_length(n);
        let r = resolve(&s, None).unwrap();
        assert_eq!(r.light.colors.len(), n);
    }
    for n in [5, 49] {
        assert_eq!(
            errors(rules::validate_base(&with_length(n))),
            "colors.length"
        );
    }
    let mut s = with_length(24);
    s.length = 23;
    assert_eq!(errors(rules::validate_base(&s)), "colors.length");
    let s = standard();
    let res = check_base(&s, Some(&[module("a", Some(50)), module("b", Some(2))])).unwrap();
    let same = findings(&res, "start.same");
    assert_eq!(same.len(), 1, "50 counts as 2");
    assert_eq!(same[0].place, "a(2)/b(2)");
    // negative start numbers count from the end
    let res = check_base(&s, Some(&[module("a", Some(-1)), module("b", Some(23))])).unwrap();
    assert_eq!(findings(&res, "start.same")[0].place, "a(23)/b(23)");
}

#[test]
fn start_near_wraps_around_the_wheel() {
    let res = check_base(
        &standard(),
        Some(&[module("a", Some(0)), module("b", Some(23))]),
    )
    .unwrap();
    let near = findings(&res, "start.near");
    assert_eq!(near.len(), 1);
    assert_eq!(
        (near[0].place.as_str(), near[0].value, near[0].mode),
        ("a(0)/b(23)", 1.0, None)
    );
    let res = check_base(
        &standard(),
        Some(&[module("a", Some(0)), module("b", Some(21))]),
    )
    .unwrap();
    assert!(
        findings(&res, "start.near").is_empty(),
        "distance 3 is enough"
    );
}

#[test]
fn deterministic() {
    let (a, b) = (
        resolve_json(&standard(), Some(&signal())).unwrap(),
        resolve_json(&standard(), Some(&signal())).unwrap(),
    );
    assert_eq!(a, b);
    let c1 = serde_json::to_string(&check_base(&standard(), Some(&[])).unwrap()).unwrap();
    let c2 = serde_json::to_string(&check_base(&standard(), Some(&[])).unwrap()).unwrap();
    assert_eq!(c1, c2);
}

#[test]
fn module_text_below_text_contrast() {
    // a base color of medium lightness and a rule muchDarker that hardly darkens: the text in
    // module color fails on surface and paper; the filled roles never do
    let mut s = own(standard());
    for c in s.colors.iter_mut() {
        c.l = 0.67;
    }
    let i = s
        .shade_rules
        .iter()
        .position(|r| r.name == "muchDarker")
        .unwrap();
    s.shade_rules[i].amount = 0.05;
    let res = check_base(&s, None).unwrap();
    let text = findings(&res, "text.contrast");
    for n in 0..24 {
        for ground in ["surface", "paper"] {
            let place = format!("{n} text/{ground}");
            let f = text
                .iter()
                .find(|f| f.place == place && f.mode == Some("light"))
                .unwrap_or_else(|| panic!("{place}"));
            assert_eq!(f.level, Level::Violation);
            assert!(f.value < 4.5);
            assert_eq!(f.limit, Some(4.5));
        }
    }
    for role in ["surface", "selected", "header", "rowHover"] {
        assert!(
            text.iter().all(|f| !f.place.ends_with(&format!(" {role}"))),
            "no finding on {role}"
        );
    }
    assert!(res.worst("text.contrast").unwrap() < 4.5);
}

#[test]
fn rule_fails_on_mid_paper() {
    let mut s = own(standard());
    s.paper_light = model::Lch {
        l: 0.45,
        c: 0.0,
        h: 0.0,
    };
    let res = resolve_base(&s).unwrap();
    let t = &res.light.texts;
    assert_eq!(t.rule_failed, vec!["muted", "disabled"]);
    assert_eq!(t.muted, t.text);
    assert_eq!(t.disabled, t.text);
    let chk = check_base(&s, None).unwrap();
    let f: Vec<_> = findings(&chk, "text.muted")
        .into_iter()
        .filter(|f| f.mode == Some("light"))
        .collect();
    assert_eq!(f.len(), 1, "only the rule failure, no contrast findings");
    assert_eq!((f[0].level, f[0].place.as_str()), (Level::Warning, "rule"));
    assert!(
        chk.findings
            .iter()
            .any(|f| f.check == "text.disabled" && f.place == "rule" && f.level == Level::Note)
    );
    let r = resolve(&s, None).unwrap();
    assert_eq!(r.light.text.rule_failed, vec!["muted", "disabled"]);
}

#[test]
fn signal_text_not_found() {
    let mut g = own_signal();
    // a dark grey paper on which no darker text reaches 4.55:1 on paper and surface
    let mut b = own(standard());
    b.paper_light = model::Lch {
        l: 0.30,
        c: 0.0,
        h: 0.0,
    };
    g.classes[0].l = 0.25;
    let res = check_signal(&g, &b).unwrap();
    let paper = resolve_base(&b).unwrap();
    let r = resolve_signal(&g, paper.light.paper, paper.dark.paper).unwrap();
    assert!(!r[0].light.text_found);
    let ok: Vec<_> = findings(&res, "signal.text")
        .into_iter()
        .filter(|f| f.place.starts_with("ok ") && f.mode == Some("light"))
        .collect();
    assert_eq!(ok.len(), 1, "one finding for the class, not one per ground");
    assert_eq!(ok[0].place, "ok rule");
    // the last candidate is near black on a dark grey paper: far below 4.5:1, a violation
    assert_eq!(ok[0].level, Level::Violation);
    assert!(ok[0].value < 2.0, "{}", ok[0].value);
    assert_eq!(ok[0].limit, Some(4.5));
    assert_eq!(r[0].light.text_l, 0.0, "L limited to 0 after 400 steps");

    // the level from the measured contrast of the last candidate: 4.49 misses the norm, 4.52 only
    // the margin of the search
    let p = resolve_base(&standard()).unwrap();
    let mut classes = resolve_signal(&signal(), p.light.paper, p.dark.paper).unwrap();
    for (paper_c, surface_c, level) in [
        (4.49, 4.8, Level::Violation),
        (4.8, 4.49, Level::Violation),
        (4.52, 4.6, Level::Warning),
    ] {
        let v = &mut classes[3].light;
        (v.text_found, v.text_on_paper, v.text_on_surface) = (false, paper_c, surface_c);
        let res = checks::check_signal(&classes);
        let f = findings(&res, "signal.text");
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(
            (f[0].place.as_str(), f[0].level, f[0].mode, f[0].value),
            ("info rule", level, Some("light"), paper_c.min(surface_c))
        );
    }
}

#[test]
fn neighbor_step() {
    // one jump in the normal view: warning
    let mut s = with_length(12);
    s.colors[5] = color(0.95, 0.02, 150.0);
    let res = check_base(&s, None).unwrap();
    assert!(
        res.findings
            .iter()
            .any(|f| f.check == "neighbor.step" && f.view == "normal" && f.level == Level::Warning)
    );
    // deficiency views give notes only, at most one per mode and view
    let steps = findings(&res, "neighbor.step");
    assert!(
        steps
            .iter()
            .filter(|f| f.view != "normal")
            .all(|f| f.level == Level::Note)
    );
    assert!(steps.len() <= 8);
    // summary: the largest step for each of the eight modes and views
    let worst = &res.summary["neighbor.step"].worst;
    assert_eq!(worst.len(), 8);
    assert_eq!((worst[0].mode, worst[0].view), (Some("light"), "normal"));
    assert_eq!((worst[7].mode, worst[7].view), (Some("dark"), "trit"));
    // the built-in standard wheel has no finding at all
    let res = check_base(&standard(), None).unwrap();
    assert!(res.findings.iter().all(|f| f.check != "neighbor.step"));
    assert!(res.neighbor["light"]["normal"].max <= 12.0);
}

/// A wheel of six colors whose dark values are all locked.
fn locked_wheel(light: [(f64, f64, f64); 6], dark: [(f64, f64, f64); 6]) -> BaseScheme {
    let mut s = with_length(6);
    for (c, (l, d)) in s.colors.iter_mut().zip(light.iter().zip(dark)) {
        *c = color(l.0, l.1, l.2);
        c.dark_lock = true;
        (c.dark_l, c.dark_c, c.dark_h) = (Some(d.0), Some(d.1), Some(d.2));
    }
    s
}

#[test]
fn neighbor_step_only_in_dark() {
    // light: one color all around; dark: one number jumps to near white
    let a = (0.75, 0.1, 240.0);
    let g = (0.5, 0.0, 0.0);
    let s = locked_wheel([a; 6], [g, g, g, (0.95, 0.0, 0.0), g, g]);
    let res = check_base(&s, None).unwrap();
    let f = findings(&res, "neighbor.step");
    let normal: Vec<_> = f.iter().filter(|f| f.view == "normal").collect();
    assert_eq!(normal.len(), 1);
    assert_eq!(
        (normal[0].level, normal[0].mode, normal[0].place.as_str()),
        (Level::Warning, Some("dark"), "2-3")
    );
    assert!(f.iter().all(|f| f.mode == Some("dark")), "{f:?}");
    assert_eq!(res.neighbor["light"]["normal"].max, 0.0);
}

#[test]
fn neighbor_step_only_in_tritanopia_light() {
    // two colors 10.4 apart in the normal view and 14.5 apart for tritanopia; dark all grey
    let (a, b) = ((0.75, 0.1, 240.0), (0.75, 0.05, 320.0));
    let g = (0.5, 0.0, 0.0);
    let s = locked_wheel([a, a, a, b, b, b], [g; 6]);
    let res = check_base(&s, None).unwrap();
    let f = findings(&res, "neighbor.step");
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(
        (f[0].level, f[0].mode, f[0].view),
        (Level::Note, Some("light"), "trit")
    );
    assert!(f[0].value > 12.0);
    let n = &res.neighbor["light"];
    assert!(n["normal"].max < 12.0 && n["deut"].max < 12.0 && n["prot"].max < 12.0);
    // summary names all eight values
    assert_eq!(res.summary["neighbor.step"].worst.len(), 8);
}

#[test]
fn text_contrast_on_hover() {
    // header with white text; hover is slightlyDarker, here a grey of the same lightness, on which
    // white keeps its side and misses 4.5:1
    let mut s = own(standard());
    s.colors[0] = color(0.6, 0.3, 315.0);
    let i = s
        .shade_rules
        .iter()
        .position(|r| r.name == "slightlyDarker")
        .unwrap();
    (s.shade_rules[i].amount, s.shade_rules[i].chroma) = (0.0, 0.0);
    let res = check_base(&s, None).unwrap();
    let f: Vec<_> = findings(&res, "text.contrast")
        .into_iter()
        .filter(|f| f.place == "0 hover" && f.mode == Some("light"))
        .collect();
    assert_eq!(f.len(), 1, "{:?}", res.findings);
    assert_eq!((f[0].level, f[0].text), (Level::Violation, Some("white")));
    assert!(f[0].value < 4.5);
}

#[test]
fn start_numbers() {
    let s = standard();
    let mods = [
        module("a", Some(0)),
        module("b", Some(0)),
        module("c", Some(10)),
        module("d", Some(12)),
        module("e", None),
    ];
    let res = check_base(&s, Some(&mods)).unwrap();
    assert!(
        res.findings
            .iter()
            .any(|f| f.check == "start.same" && f.place == "a(0)/b(0)")
    );
    assert!(
        res.findings
            .iter()
            .any(|f| f.check == "start.near" && f.place == "c(10)/d(12)")
    );
    assert!(res.findings.iter().all(|f| !f.place.contains("e(")));
    assert_eq!(res.modules_without_start, Some(1));
    // the same start number gives start.same only, nothing else for that pair
    let ab: Vec<_> = res
        .findings
        .iter()
        .filter(|f| f.place == "a(0)/b(0)")
        .map(|f| f.check)
        .collect();
    assert_eq!(ab, vec!["start.same"]);
    assert_eq!(res.remark, None);
    // seven modules: the sentence in the summary
    let seven: Vec<_> = (0..7)
        .map(|i| module(&format!("m{i}"), Some(i * 3)))
        .collect();
    let res = check_base(&s, Some(&seven)).unwrap();
    assert!(res.remark.is_some());
    // at most one finding per pair and check, with mode and view of the smallest value
    for check in ["start.distance", "cvd.start"] {
        let f = findings(&res, check);
        let mut places: Vec<_> = f.iter().map(|f| f.place.as_str()).collect();
        places.sort_unstable();
        let n = places.len();
        places.dedup();
        assert_eq!(places.len(), n, "{check}: one finding per pair");
        assert!(n <= 21);
        for x in f {
            assert!(matches!(x.mode, Some("light" | "dark")));
            if check == "start.distance" {
                assert_eq!(x.view, "normal");
            } else {
                assert!(matches!(x.view, "deut" | "prot" | "trit"));
            }
        }
    }
    // the summary names the worst value per mode and view
    let views: Vec<_> = res.summary["cvd.start"]
        .worst
        .iter()
        .map(|w| (w.mode.unwrap(), w.view))
        .collect();
    assert_eq!(
        views,
        [
            ("light", "deut"),
            ("light", "prot"),
            ("light", "trit"),
            ("dark", "deut"),
            ("dark", "prot"),
            ("dark", "trit")
        ]
    );
}

#[test]
fn start_distance_finding_is_the_smallest_value() {
    // two modules whose base colors meet in one mode: the finding carries that mode
    let mut s = own(standard());
    s.colors[5] = s.colors[0].clone();
    s.colors[5].dark_lock = true;
    (s.colors[5].dark_l, s.colors[5].dark_c, s.colors[5].dark_h) =
        (Some(0.9), Some(0.0), Some(0.0));
    let res = check_base(&s, Some(&[module("a", Some(0)), module("b", Some(5))])).unwrap();
    let d = findings(&res, "start.distance");
    assert_eq!(d.len(), 1);
    assert_eq!(
        (d[0].level, d[0].mode, d[0].view, d[0].value),
        (Level::Warning, Some("light"), "normal", 0.0)
    );
    let c = findings(&res, "cvd.start");
    assert_eq!(c.len(), 1);
    assert_eq!(
        (c[0].level, c[0].mode, c[0].value),
        (Level::Warning, Some("light"), 0.0)
    );
    assert_eq!(c[0].view, "deut", "first view on a tie");
}

#[test]
fn without_modules() {
    let res = check_base(&standard(), None).unwrap();
    assert_eq!(res.skipped, vec!["modules"]);
    assert!(!res.summary.contains_key("start.same"));
    assert!(res.summary.contains_key("text.contrast") && res.summary.contains_key("neighbor.step"));
}

#[test]
fn row_hover_and_focus() {
    let r = resolve(&standard(), None).unwrap();
    let c = &r.light.colors[0];
    assert_eq!(c.roles.row_hover.hex(), "#ffdad6");
    assert_eq!(c.roles.focus, c.roles.border);
    assert_eq!(c.on.row_hover, "text");
    assert!(!c.muted_on.row_hover);
    let json = resolve_json(&standard(), Some(&signal())).unwrap();
    assert!(json.contains("\"rowHover\":\"#ffdad6\""));
}

#[test]
fn effective_choice() {
    let t = TenantChoice {
        color_scheme: Some("std".into()),
        allowed: vec!["office".into()],
        signal: Some("sig".into()),
        contrast_scheme: Some("con".into()),
    };
    let p = |s: Option<&str>, hc: bool| PersonChoice {
        scheme: s.map(Into::into),
        high_contrast: hc,
    };
    assert_eq!(
        rules::effective_base(Some(&t), Some(&p(Some("office"), true)), "standard-1"),
        "con"
    );
    assert_eq!(
        rules::effective_base(Some(&t), Some(&p(Some("office"), false)), "standard-1"),
        "office"
    );
    assert_eq!(
        rules::effective_base(Some(&t), Some(&p(Some("duet"), false)), "standard-1"),
        "std"
    );
    assert_eq!(rules::effective_base(Some(&t), None, "standard-1"), "std");
    assert_eq!(
        rules::effective_base(None, Some(&p(Some("office"), true)), "standard-1"),
        "standard-1"
    );
    let all = builtin();
    assert_eq!(
        rules::newest_edition(all, "standard").unwrap().key(),
        "standard-1"
    );
}

fn lock_at(s: &mut BaseScheme, n: usize, (l, c, h): (f64, f64, f64)) {
    let k = &mut s.colors[n];
    (k.dark_lock, k.dark_l, k.dark_c, k.dark_h) = (true, Some(l), Some(c), Some(h));
}

fn lock_signal(s: &mut SignalScheme, (l, c, h): (f64, f64, f64)) {
    let k = &mut s.classes[0];
    (k.dark_lock, k.dark_l, k.dark_c, k.dark_h) = (true, Some(l), Some(c), Some(h));
}

#[test]
fn validation_errors() {
    let b = || own(standard());
    let g = own_signal;
    let vb = |s: BaseScheme| errors(rules::validate_base(&s));
    let vg = |s: SignalScheme| errors(rules::validate_signal(&s));
    let fb = |s: BaseScheme| field(rules::validate_base(&s));
    let fg = |s: SignalScheme| field(rules::validate_signal(&s));
    assert_eq!(vb(b()), "ok");
    assert_eq!(vg(g()), "ok");
    // builtin_readonly: built-in values in the room colors
    assert_eq!(
        errors(rules::validate_room(&Scheme::Base(standard()), "colors")),
        "colors.builtin_readonly"
    );
    assert_eq!(
        errors(rules::validate_room(&Scheme::Base(b()), "colors")),
        "ok"
    );
    assert_eq!(
        errors(rules::validate_room(
            &Scheme::Base(standard()),
            "colors-builtin"
        )),
        "ok"
    );
    // key: pattern, length, and the key of a built-in scheme
    assert_eq!(
        vb(BaseScheme {
            key: "Own".into(),
            ..b()
        }),
        "colors.key"
    );
    assert_eq!(
        vb(BaseScheme {
            family: "x".repeat(65),
            ..b()
        }),
        "colors.key"
    );
    assert_eq!(
        fb(BaseScheme {
            key: "standard-2".into(),
            ..standard()
        }),
        ("colors.key", "key".into())
    );
    let mut s = signal();
    s.edition = 2;
    assert_eq!(fg(s), ("colors.key", "key".into()));
    // length: see lengths_and_start_modulo; value ranges just outside each range, NaN and infinity
    for (l, c, h) in [
        (1.00001, 0.1, 10.0),
        (-0.00001, 0.1, 10.0),
        (0.5, 0.50001, 10.0),
        (0.5, 0.1, 360.0),
        (f64::NAN, 0.1, 10.0),
        (0.5, f64::INFINITY, 10.0),
        (0.5, 0.1, f64::NEG_INFINITY),
    ] {
        let mut s = b();
        s.colors[0] = color(l, c, h);
        assert_eq!(vb(s), "colors.value_range", "{l} {c} {h}");
    }
    let mut s = b();
    s.shade_rules[0].amount = 1.00001;
    assert_eq!(
        fb(s),
        ("colors.value_range", "shadeRules.muchLighter.amount".into())
    );
    let mut s = b();
    s.shade_rules[0].chroma = 2.00001;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = b();
    s.dark_rule.cf = -0.00001;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = b();
    s.dark_rule.l0 = 1.00001;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = b();
    s.paper_dark.l = f64::NAN;
    assert_eq!(fb(s), ("colors.value_range", "paperDark.l".into()));
    let mut s = g();
    s.dark_rule.add = -1.00001;
    assert_eq!(vg(s), "colors.value_range");
    let mut s = g();
    s.dark_rule.min = 0.9;
    assert_eq!(vg(s), "colors.value_range");
    let mut s = g();
    s.surface_light = 1.01;
    assert_eq!(vg(s), "colors.value_range");
    // each remaining range, just outside its bounds, with the field named
    type Bset = fn(&mut BaseScheme, f64);
    let text = |s: &mut BaseScheme, mode: &str, role: &str| {
        s.texts
            .iter()
            .position(|r| r.mode == mode && r.role == role)
            .unwrap()
    };
    let base_cases: [(&str, Bset, f64); 22] = [
        ("darkRule.l0", |s, v| s.dark_rule.l0 = v, -0.00001),
        ("darkRule.l1", |s, v| s.dark_rule.l1 = v, -0.00001),
        ("darkRule.l1", |s, v| s.dark_rule.l1 = v, 1.00001),
        ("darkRule.cf", |s, v| s.dark_rule.cf = v, 2.00001),
        (
            "shadeRules.muchLighter.amount",
            |s, v| s.shade_rules[0].amount = v,
            -0.00001,
        ),
        (
            "shadeRules.muchLighter.chroma",
            |s, v| s.shade_rules[0].chroma = v,
            -0.00001,
        ),
        ("colors[0].l", |s, v| s.colors[0].l = v, -0.00001),
        ("colors[0].c", |s, v| s.colors[0].c = v, -0.00001),
        ("colors[0].h", |s, v| s.colors[0].h = v, -0.01),
        ("paperLight.l", |s, v| s.paper_light.l = v, 1.00001),
        ("paperLight.c", |s, v| s.paper_light.c = v, 0.50001),
        ("paperLight.c", |s, v| s.paper_light.c = v, -0.00001),
        ("paperLight.h", |s, v| s.paper_light.h = v, 360.0),
        ("paperDark.c", |s, v| s.paper_dark.c = v, 0.50001),
        ("paperDark.h", |s, v| s.paper_dark.h = v, -0.01),
        ("texts.light.text.l", |s, v| s.texts[0].l = Some(v), 1.00001),
        ("texts.light.text.c", |s, v| s.texts[0].c = v, 0.50001),
        ("texts.light.text.h", |s, v| s.texts[0].h = v, 360.0),
        ("texts.light.text.c", |s, v| s.texts[0].c = v, -0.00001),
        (
            "colors[0].dark.l",
            |s, v| lock_at(s, 0, (v, 0.1, 10.0)),
            1.00001,
        ),
        (
            "colors[0].dark.c",
            |s, v| lock_at(s, 0, (0.5, v, 10.0)),
            0.50001,
        ),
        (
            "colors[0].dark.h",
            |s, v| lock_at(s, 0, (0.5, 0.1, v)),
            360.0,
        ),
    ];
    for (want, set, v) in base_cases {
        let mut s = b();
        // the text row of light text first, so that index 0 is meant
        let i = text(&mut s, "light", "text");
        s.texts.swap(0, i);
        set(&mut s, v);
        assert_eq!(fb(s), ("colors.value_range", want.into()), "{want} {v}");
    }
    type Gset = fn(&mut SignalScheme, f64);
    let signal_cases: [(&str, Gset, f64); 16] = [
        ("darkRule.add", |s, v| s.dark_rule.add = v, 1.00001),
        ("darkRule.min", |s, v| s.dark_rule.min = v, -0.00001),
        ("darkRule.max", |s, v| s.dark_rule.max = v, 1.00001),
        ("darkRule.max", |s, v| s.dark_rule.max = v, -0.00001),
        ("darkRule.cf", |s, v| s.dark_rule.cf = v, -0.00001),
        ("darkRule.cf", |s, v| s.dark_rule.cf = v, 2.00001),
        ("surfaceLight", |s, v| s.surface_light = v, -0.00001),
        ("surfaceDark", |s, v| s.surface_dark = v, -0.00001),
        ("surfaceDark", |s, v| s.surface_dark = v, 1.00001),
        ("classes.ok.l", |s, v| s.classes[0].l = v, 1.00001),
        ("classes.ok.c", |s, v| s.classes[0].c = v, 0.50001),
        ("classes.ok.h", |s, v| s.classes[0].h = v, 360.0),
        (
            "classes.ok.dark.l",
            |s, v| lock_signal(s, (v, 0.1, 10.0)),
            -0.00001,
        ),
        (
            "classes.ok.dark.c",
            |s, v| lock_signal(s, (0.5, v, 10.0)),
            -0.00001,
        ),
        (
            "classes.ok.dark.h",
            |s, v| lock_signal(s, (0.5, 0.1, v)),
            f64::NAN,
        ),
        ("classes.ok.l", |s, v| s.classes[0].l = v, f64::INFINITY),
    ];
    for (want, set, v) in signal_cases {
        let mut s = g();
        assert_eq!(s.classes[0].key, "ok");
        set(&mut s, v);
        assert_eq!(fg(s), ("colors.value_range", want.into()), "{want} {v}");
    }
    // lower and upper bounds themselves are inside
    let mut s = b();
    (s.dark_rule.l0, s.dark_rule.l1, s.dark_rule.cf) = (0.0, 1.0, 2.0);
    (s.paper_light.c, s.paper_light.h) = (0.5, 359.99);
    assert_eq!(vb(s), "ok");
    let mut s = g();
    (
        s.dark_rule.add,
        s.dark_rule.min,
        s.dark_rule.max,
        s.dark_rule.cf,
    ) = (-1.0, 0.0, 1.0, 0.0);
    (s.surface_light, s.surface_dark) = (0.0, 1.0);
    assert_eq!(vg(s), "ok");
    // a built-in scheme has edition 1 or higher
    let mut s = standard();
    s.edition = 0;
    assert_eq!(fb(s), ("colors.value_range", "edition".into()));
    let mut s = g();
    s.classes[0].icon = "Check".into();
    assert_eq!(fg(s), ("colors.value_range", "classes.ok.icon".into()));
    // enumerations
    let mut s = b();
    s.colors[0].origin = "copied".into();
    assert_eq!(fb(s), ("colors.value_enum", "colors[0].origin".into()));
    let mut s = b();
    s.shade_rules[0].name = "lightest".into();
    assert_eq!(fb(s), ("colors.value_enum", "shadeRules[0].name".into()));
    let mut s = b();
    s.shade_rules[0].kind = "brighter".into();
    assert_eq!(fb(s), ("colors.value_enum", "shadeRules[0].kind".into()));
    let mut s = b();
    s.texts[0].role = "caption".into();
    assert_eq!(fb(s), ("colors.value_enum", "texts[0].role".into()));
    let mut s = b();
    s.texts[0].mode = "dim".into();
    assert_eq!(fb(s), ("colors.value_enum", "texts[0].mode".into()));
    let mut s = b();
    s.texts[0].by = "guess".into();
    assert_eq!(fb(s), ("colors.value_enum", "texts[0].by".into()));
    let mut s = g();
    s.classes[0].group = "pink".into();
    assert_eq!(fg(s), ("colors.value_enum", "classes.ok.group".into()));
    assert_eq!(
        fb(BaseScheme {
            color_model: "srgb".into(),
            ..b()
        }),
        ("colors.value_enum", "colorModel".into())
    );
    assert_eq!(
        fb(BaseScheme {
            derivation: "p3".into(),
            ..b()
        }),
        ("colors.value_enum", "derivation".into())
    );
    // text length
    assert_eq!(
        vb(BaseScheme {
            title: String::new(),
            ..b()
        }),
        "colors.text_length"
    );
    assert_eq!(
        vb(BaseScheme {
            title: "x".repeat(121),
            ..b()
        }),
        "colors.text_length"
    );
    assert_eq!(
        vb(BaseScheme {
            summary: Some("x".repeat(4001)),
            ..b()
        }),
        "colors.text_length"
    );
    let mut s = g();
    s.classes[0].icon = "x".repeat(65);
    assert_eq!(fg(s), ("colors.text_length", "classes.ok.icon".into()));
    // rules
    let mut s = b();
    s.shade_rules.pop();
    assert_eq!(vb(s), "colors.rules");
    let mut s = b();
    s.shade_rules[1].name = "muchLighter".into();
    assert_eq!(vb(s), "colors.rules");
    let mut s = b();
    s.shade_rules[0].kind = "darker".into();
    assert_eq!(vb(s), "colors.rules");
    // texts
    let mut s = b();
    s.texts.pop();
    assert_eq!(vb(s), "colors.texts");
    let mut s = b();
    s.texts[0].by = "rule".into();
    s.texts[0].l = None;
    assert_eq!(vb(s), "colors.texts");
    // lock
    let mut s = b();
    s.colors[0].dark_lock = true;
    assert_eq!(vb(s), "colors.lock");
    let mut s = b();
    s.colors[0].dark_l = Some(0.5);
    assert_eq!(vb(s), "colors.lock");
    // signal classes and icons
    let mut s = g();
    s.classes.pop();
    assert_eq!(vg(s), "colors.signal_classes");
    let mut s = g();
    s.classes[0].key = "fine".into();
    assert_eq!(vg(s), "colors.signal_classes");
    let mut s = g();
    s.classes[1].icon = s.classes[0].icon.clone();
    assert_eq!(vg(s), "colors.signal_icon_duplicate");
    // logo
    assert_eq!(
        errors(rules::validate_logo("image/svg+xml", None, 10)),
        "colors.logo_type"
    );
    assert_eq!(
        errors(rules::validate_logo("image/png", None, 256 * 1024 + 1)),
        "colors.logo_size"
    );
    assert_eq!(
        errors(rules::validate_logo("image/png", None, 256 * 1024)),
        "ok"
    );
    let png = rules::PNG_SIGNATURE;
    assert_eq!(
        errors(rules::validate_logo("image/png", Some(&png), 100)),
        "ok"
    );
    // declared as PNG, but SVG inside
    assert_eq!(
        errors(rules::validate_logo("image/png", Some(b"<svg xmlns"), 100)),
        "colors.logo_type"
    );
    assert_eq!(
        errors(rules::validate_logo("image/png", Some(&png[..4]), 100)),
        "colors.logo_type"
    );
    // in use
    let t = TenantChoice {
        color_scheme: Some("std".into()),
        allowed: vec!["office".into()],
        signal: Some("sig".into()),
        contrast_scheme: None,
    };
    let e = rules::validate_delete("office", Some(&t)).unwrap_err();
    assert_eq!(
        (e.error, e.target.as_deref()),
        ("colors.in_use", Some("office"))
    );
    assert_eq!(errors(rules::validate_delete("other", Some(&t))), "ok");
    // choice
    let kind = |id: &str| match id {
        "std" | "office" => Kind::Base,
        "sig" => Kind::Signal,
        _ => Kind::Other,
    };
    assert_eq!(errors(rules::check_config(&t, kind)), "ok");
    assert_eq!(
        errors(rules::check_config(
            &TenantChoice {
                color_scheme: Some("sig".into()),
                ..t.clone()
            },
            kind
        )),
        "colors.config_scheme"
    );
    assert_eq!(
        errors(rules::check_config(
            &TenantChoice {
                signal: Some("std".into()),
                ..t.clone()
            },
            kind
        )),
        "colors.config_scheme"
    );
    let p = PersonChoice {
        scheme: Some("duet".into()),
        high_contrast: false,
    };
    assert_eq!(errors(rules::check_settings(&p, &t)), "colors.not_allowed");
    // format: newer than the module or below 1 is unknown
    assert_eq!(vb(BaseScheme { format: 2, ..b() }), "colors.format");
    assert_eq!(vb(BaseScheme { format: 0, ..b() }), "colors.format");
    assert_eq!(vb(BaseScheme { format: 1, ..b() }), "ok");
    // size
    assert_eq!(
        errors(rules::validate_size(64 * 1024 + 1, 0)),
        "colors.too_large"
    );
    assert_eq!(errors(rules::validate_size(10, 201)), "colors.too_large");
    assert_eq!(errors(rules::validate_size(64 * 1024, 200)), "ok");
    let many: Vec<_> = (0..201)
        .map(|i| module(&format!("m{i}"), Some(i)))
        .collect();
    assert_eq!(
        check_base(&standard(), Some(&many)).unwrap_err().error,
        "colors.too_large"
    );
    assert!(check_base(&standard(), Some(&many[..200])).is_ok());
    // every error carries a hint
    let e = rules::validate_base(&BaseScheme {
        key: "Own".into(),
        ..b()
    })
    .unwrap_err();
    assert!(!e.hint.is_empty());
}

#[test]
fn invalid_input_gives_an_error_not_a_panic() {
    let mut s = own(standard());
    s.shade_rules.pop();
    assert_eq!(resolve_base(&s).unwrap_err().error, "colors.rules");
    assert_eq!(
        resolve(&s, None).err().map(|e| e.error),
        Some("colors.rules")
    );
    let mut g = own_signal();
    g.classes.pop();
    assert_eq!(
        resolve_signal(&g, Rgb::WHITE, Rgb::BLACK)
            .unwrap_err()
            .error,
        "colors.signal_classes"
    );
}

/// A row of the threshold table: check, view, limit, level below and level above the limit.
type Row = (
    &'static str,
    &'static str,
    f64,
    Option<Level>,
    Option<Level>,
);

/// Every row of the threshold table: just below and just above each limit, and the limit itself.
#[test]
fn threshold_table() {
    use Level::*;
    let e = 1e-9;
    // (check, view, limit, level below the limit, level above the limit)
    let rows: [Row; 18] = [
        ("text.contrast", "normal", 4.5, Some(Violation), None),
        ("text.muted", "normal", 4.5, Some(Violation), None),
        ("text.disabled", "normal", 3.0, Some(Note), None),
        ("surface.paper", "normal", 2.0, Some(Warning), None),
        ("surface.selected", "normal", 5.0, Some(Warning), None),
        ("border.contrast", "normal", 3.0, Some(Violation), None),
        ("neighbor.step", "normal", 12.0, None, Some(Warning)),
        ("neighbor.step", "trit", 12.0, None, Some(Note)),
        ("start.near", "normal", 3.0, Some(Warning), None),
        ("start.distance", "normal", 3.0, Some(Warning), Some(Note)),
        ("cvd.start", "deut", 3.0, Some(Warning), Some(Note)),
        ("clip.base", "normal", 0.002, None, Some(Warning)),
        ("clip.shade", "normal", 0.002, None, Some(Note)),
        ("clip.text", "normal", 0.002, None, Some(Warning)),
        ("clip.signal", "normal", 0.002, None, Some(Warning)),
        ("signal.color", "normal", 3.0, Some(Violation), None),
        ("signal.text", "normal", 4.5, Some(Violation), None),
        ("signal.distance", "normal", 7.0, Some(Warning), None),
    ];
    for (check, view, limit, below, above) in rows {
        let at = |v: f64| classify(check, view, v).map(|x| x.0);
        assert_eq!(at(limit - e), below, "{check} {view} below {limit}");
        assert_eq!(at(limit + e), above, "{check} {view} above {limit}");
        // the limit itself counts as held
        let held = if below.is_some() { above } else { None };
        assert_eq!(at(limit), held, "{check} {view} at {limit}");
    }
    // the second limit of the start distances: 7
    for check in ["start.distance", "cvd.start"] {
        assert_eq!(classify(check, "normal", 7.0 - e), Some((Note, 7.0)));
        assert_eq!(classify(check, "normal", 7.0), None);
        assert_eq!(classify(check, "normal", 2.0), Some((Warning, 3.0)));
    }
    assert_eq!(classify("signal.cvd", "prot", 7.0 - e), Some((Note, 7.0)));
    assert_eq!(classify("signal.cvd", "prot", 7.0), None);
}

/// One case per row of the threshold table from resolved values, where the row is not covered by
/// another test: surface against paper, selected against surface, border, muted, signal color and
/// the distances of signal classes.
#[test]
fn threshold_rows_from_resolved_values() {
    let mut res = resolve_base(&standard()).unwrap();
    let paper = res.light.paper;
    {
        let c = &mut res.light.colors[4];
        c.roles.surface = paper;
        c.roles.selected = paper;
        c.roles.border = Rgb([0xee, 0xee, 0xee]);
        c.roles.focus = c.roles.border;
    }
    res.dark.texts.muted = res.dark.paper;
    let chk = checks::check_base(&res, None);
    let one = |check: &str, place: &str| {
        let f: Vec<_> = chk
            .findings
            .iter()
            .filter(|f| f.check == check && f.place == place)
            .collect();
        assert_eq!(f.len(), 1, "{check} {place}: {f:?}");
        f[0].clone()
    };
    let f = one("surface.paper", "4 surface");
    assert_eq!(
        (f.level, f.value, f.mode),
        (Level::Warning, 0.0, Some("light"))
    );
    let f = one("surface.selected", "4 selected");
    assert_eq!((f.level, f.value), (Level::Warning, 0.0));
    let f = one("border.contrast", "4 border/surface");
    assert_eq!((f.level, f.limit), (Level::Violation, Some(3.0)));
    let f = one("border.contrast", "4 border/paper");
    assert_eq!(f.level, Level::Violation);
    let f = one("text.muted", "paper");
    assert_eq!(
        (f.level, f.mode, f.value),
        (Level::Violation, Some("dark"), 1.0)
    );
    assert_eq!(chk.worst("text.muted"), Some(1.0));

    // signal: a class nearly as light as the paper, and two classes with the same color
    let mut g = own_signal();
    (g.classes[2].l, g.classes[2].c) = (0.97, 0.0);
    (g.classes[5].l, g.classes[5].c, g.classes[5].h) =
        (g.classes[4].l, g.classes[4].c, g.classes[4].h);
    let res = check_signal(&g, &standard()).unwrap();
    let f = findings(&res, "signal.color");
    assert!(
        f.iter()
            .any(|f| f.place == "approved color/paper" && f.level == Level::Violation)
    );
    for (check, level) in [
        ("signal.distance", Level::Warning),
        ("signal.cvd", Level::Note),
    ] {
        let f: Vec<_> = findings(&res, check)
            .into_iter()
            .filter(|f| f.place == "new/progress")
            .collect();
        assert_eq!(f.len(), 1, "{check}: one finding for the pair");
        assert_eq!((f[0].level, f[0].value), (level, 0.0));
    }
}

#[test]
fn views_carry_the_deficiency_colors() {
    let res = resolve_base(&standard()).unwrap();
    let chk = checks::check_base(&res, None);
    for (mode, m) in [("light", &res.light), ("dark", &res.dark)] {
        let v = &chk.views[mode];
        assert_eq!(
            v.keys().copied().collect::<Vec<_>>(),
            ["deut", "prot", "trit"]
        );
        for (i, view) in ["deut", "prot", "trit"].into_iter().enumerate() {
            let want: Vec<Rgb> = m.colors.iter().map(|c| c.sim[i]).collect();
            assert_eq!(v[view], want);
        }
    }
    let json = serde_json::to_value(&chk).unwrap();
    assert_eq!(json["views"]["light"]["deut"].as_array().unwrap().len(), 24);
    let sig = check_signal(&signal(), &standard()).unwrap();
    assert_eq!(sig.views["dark"]["trit"].len(), 16);
}

#[test]
fn hover_side_follows_the_mode() {
    // text colors swapped: `text` light and `inverse` dark in light mode. The side of hover and of
    // the text on it is still taken from the mode, so both agree.
    let mut s = own(standard());
    for r in s.texts.iter_mut().filter(|r| r.mode == "light") {
        match r.role.as_str() {
            "text" => (r.l, r.c) = (Some(0.985), 0.003),
            "inverse" => (r.l, r.c) = (Some(0.22), 0.012),
            _ => {}
        }
    }
    let res = resolve_base(&s).unwrap();
    for c in &res.light.colors {
        let dark_side = Mode::Light.is_dark_side(c.on[2].choice);
        assert_eq!(c.header_text_dark, dark_side);
        for on in [&c.on[3], &c.on[4]] {
            let allowed: &[TextChoice] = if dark_side {
                &[TextChoice::Text, TextChoice::Black]
            } else {
                &[TextChoice::Inverse, TextChoice::White]
            };
            assert!(allowed.contains(&on.choice), "{:?}", on.choice);
        }
        let (hover, pressed) = if dark_side { (2, 1) } else { (3, 4) };
        assert_eq!(c.roles.hover, c.shades[hover].rgb);
        assert_eq!(c.roles.pressed, c.shades[pressed].rgb);
    }
}

#[test]
fn text_like_falls_back_to_black_or_white() {
    let grey = |v: u8| Rgb([v, v, v]);
    let t = Texts {
        text: grey(0x55),
        inverse: grey(0xaa),
        muted: grey(0x55),
        disabled: grey(0x55),
        muted_l: 0.0,
        disabled_l: 0.0,
        rule_failed: Vec::new(),
    };
    let bg = grey(0x80);
    // dark side in light mode: text, too weak on mid grey, then black
    let on = text_like(bg, TextChoice::Text, &t, Mode::Light);
    assert_eq!(on.choice, TextChoice::Black);
    assert!(on.contrast >= 4.5);
    // light side: inverse, too weak, then white (which also misses 4.5:1 on this grey)
    let on = text_like(bg, TextChoice::Inverse, &t, Mode::Light);
    assert_eq!(on.choice, TextChoice::White);
    // in dark mode `inverse` is the dark side: tinted inverse first, then black
    let on = text_like(grey(0x20), TextChoice::Inverse, &t, Mode::Dark);
    assert_eq!(on.choice, TextChoice::Inverse);
    assert_eq!(on.contrast, color::contrast(t.inverse, grey(0x20)));
    let on = text_like(bg, TextChoice::Inverse, &t, Mode::Dark);
    assert_eq!(on.choice, TextChoice::Black);
}

/// Invariant of the text colors: on surface, selected, header and rowHover the text color that
/// applies always reaches 4.5:1 (pure black or white at least 4.58:1), for any base color and
/// rule; and no role is moved: every role is the value of its rule.
#[test]
fn filled_roles_always_carry_text() {
    let base = own(standard());
    let ls = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
    // L of text and inverse: light mode, dark mode
    let texts = [
        ((0.22, 0.985), (0.95, 0.2)),
        ((0.5, 0.9), (0.6, 0.4)),
        ((0.7, 0.3), (0.3, 0.8)),
    ];
    let cs = [0.0, 0.12, 0.3, 0.5];
    let rules = [(0.0, 0.0), (0.3, 1.0), (0.7, 2.0), (1.0, 0.5)];
    let papers = [(1.0, 0.2), (0.93, 0.0)];
    let mut cases = 0;
    for &l in &ls {
        for &c in &cs {
            for &(amount, chroma) in &rules {
                for (&(pl, pd), &(tl, td)) in papers
                    .iter()
                    .flat_map(|p| texts.iter().map(move |t| (p, t)))
                {
                    let mut s = base.clone();
                    for r in s.texts.iter_mut() {
                        let (t, i) = if r.mode == "light" { tl } else { td };
                        match r.role.as_str() {
                            "text" => r.l = Some(t),
                            "inverse" => r.l = Some(i),
                            _ => {}
                        }
                    }
                    s.length = 6;
                    s.colors = (0..6).map(|i| color(l, c, 60.0 * i as f64)).collect();
                    for r in s.shade_rules.iter_mut() {
                        (r.amount, r.chroma) = (amount, chroma);
                    }
                    s.paper_light.l = pl;
                    s.paper_dark.l = pd;
                    let res = resolve_base(&s).unwrap();
                    for m in [&res.light, &res.dark] {
                        let (sf, sel, bd, tx) = match m.mode {
                            Mode::Light => (0, 1, 4, 5),
                            Mode::Dark => (5, 4, 1, 0),
                        };
                        for (n, col) in m.colors.iter().enumerate() {
                            let ro = &col.roles;
                            assert_eq!(ro.surface, col.shades[sf].rgb);
                            assert_eq!(ro.selected, col.shades[sel].rgb);
                            assert_eq!(ro.border, col.shades[bd].rgb);
                            assert_eq!(ro.text, col.shades[tx].rgb);
                            assert_eq!(ro.header, col.base.rgb);
                            assert_eq!(ro.row_hover, col.row_hover.rgb);
                            assert_eq!(ro.focus, ro.border);
                            for i in [0, 1, 2, 5] {
                                let on = &col.on[i];
                                let pure =
                                    matches!(on.choice, TextChoice::Black | TextChoice::White);
                                let min = if pure { 4.58 } else { 4.5 };
                                assert!(
                                    on.contrast >= min,
                                    "L {l} C {c} rule {amount}/{chroma} paper {pl}/{pd} texts {tl:?}/{td:?} {} {n} role {i}: {:?}",
                                    m.mode.name(),
                                    on
                                );
                            }
                        }
                    }
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 576);
}

#[test]
fn summary_names_the_worst_value_per_mode_and_view() {
    let res = check_base(&standard(), None).unwrap();
    let w = &res.summary["text.contrast"].worst;
    assert_eq!(w.len(), 2);
    assert_eq!(
        (w[0].mode, w[0].view, w[0].value),
        (Some("light"), "normal", 4.67)
    );
    assert_eq!(
        (w[1].mode, w[1].view, w[1].value),
        (Some("dark"), "normal", 4.59)
    );
    assert_eq!(res.worst("text.contrast"), Some(4.59));
    let s = &res.summary["clip.shade"];
    assert_eq!(
        s.note,
        res.findings
            .iter()
            .filter(|f| f.check == "clip.shade")
            .count()
    );
}

#[test]
fn decimals_as_strings_and_numbers() {
    let s: model::Lch = serde_json::from_str(r#"{"l":"0.67176","c":0.15,"h":"25.00"}"#).unwrap();
    assert_eq!((s.l, s.c, s.h), (0.67176, 0.15, 25.0));
    assert!(serde_json::from_str::<model::Lch>(r#"{"l":"0.6x","c":0.1,"h":"1"}"#).is_err());
    assert_eq!(
        serde_json::to_string(&s).unwrap(),
        r#"{"l":"0.67176","c":"0.15","h":"25"}"#
    );
}

#[test]
fn clone_base_and_signal() {
    let src = Scheme::Base(standard());
    let c = rules::clone_scheme(&src, "id-1", "Our colors", None, &["standard-copy"]).unwrap();
    let Scheme::Base(b) = &c else { panic!() };
    assert_eq!(
        (b.key.as_str(), b.family.as_str(), b.title.as_str()),
        ("standard-copy-2", "standard-copy-2", "Our colors")
    );
    assert_eq!(
        (b.builtin, b.edition, b.origin.as_deref()),
        (false, 0, Some("id-1"))
    );
    assert_eq!(b.colors, standard().colors);
    assert_eq!(errors(rules::validate_room(&c, "colors")), "ok");
    let g = rules::clone_scheme(
        &Scheme::Signal(signal()),
        "id-2",
        "Signals",
        Some("ours"),
        &[],
    )
    .unwrap();
    let Scheme::Signal(s) = &g else { panic!() };
    assert_eq!(
        (s.key.as_str(), s.family.as_str(), s.builtin),
        ("ours", "ours", false)
    );
    assert_eq!(s.classes, signal().classes);
    validate(&g).unwrap();
    // a given key is checked; so is the copy as a whole
    let e = rules::clone_scheme(&src, "id-1", "Ours", Some("Ours!"), &[]).unwrap_err();
    assert_eq!((e.error, e.field.as_deref()), ("colors.key", Some("key")));
    let e = rules::clone_scheme(&src, "id-1", "", None, &[]).unwrap_err();
    assert_eq!(e.error, "colors.text_length");
}

#[test]
fn muted_is_checked_where_it_applies() {
    // muted by value at L 0.56: on surfaces it falls back to text (mutedOn false) and is not
    // checked there; on paper it is
    let mut s = own(standard());
    for r in s.texts.iter_mut() {
        if r.role == "muted" && r.mode == "light" {
            (r.by, r.l, r.c, r.h) = ("value".into(), Some(0.56), 0.0, 0.0);
        }
    }
    let r = resolve_base(&s).unwrap();
    let chk = check_base(&s, None).unwrap();
    let f: Vec<_> = findings(&chk, "text.muted")
        .into_iter()
        .filter(|f| f.mode == Some("light"))
        .collect();
    for (n, c) in r.light.colors.iter().enumerate() {
        for (i, name) in base::FILLED.iter().enumerate() {
            let place = format!("{n} {name}");
            let found = f.iter().any(|f| f.place == place);
            if !c.on[i].muted_on || ![0, 1, 2, 5].contains(&i) {
                assert!(!found, "{place} is not checked: {f:?}");
            }
        }
    }
    let paper = contrast_of(r.light.texts.muted, r.light.paper);
    assert_eq!(
        f.iter().any(|f| f.place == "paper"),
        checks::level("text.muted", "normal", paper).is_some()
    );
    // the summary counts the grounds checked, and its worst value is one of them
    let w = &chk.summary["text.muted"].worst;
    assert_eq!(w[0].mode, Some("light"));
    assert!(w[0].value <= num::round_to(paper, 2));
}

fn contrast_of(a: color::Rgb, b: color::Rgb) -> f64 {
    color::contrast(a, b)
}

#[test]
fn level_from_the_rounded_value() {
    // 4.4951 is shown as 4.50 and passes; 4.4949 is shown as 4.49 and misses the norm
    assert_eq!(checks::level("text.contrast", "normal", 4.4951), None);
    assert_eq!(
        checks::level("text.contrast", "normal", 4.4949),
        Some((Level::Violation, 4.5)),
        "level and limit"
    );
    assert_eq!(checks::level("neighbor.step", "normal", 12.04), None);
    assert_eq!(
        checks::level("neighbor.step", "normal", 12.05).map(|l| l.0),
        Some(Level::Warning)
    );
}

#[test]
fn builtin_family_takes_the_newest_edition() {
    let all = builtin();
    for s in all {
        let family = match s {
            Scheme::Base(b) => &b.family,
            Scheme::Signal(g) => &g.family,
        };
        let newest = builtin_family(family).unwrap();
        let ed = |s: &Scheme| match s {
            Scheme::Base(b) => b.edition,
            Scheme::Signal(g) => g.edition,
        };
        assert!(ed(&newest) >= ed(s));
        assert_eq!(Some(&newest), rules::newest_edition(all, family));
    }
    // parsed once
    assert!(std::ptr::eq(builtin(), builtin()));
}

fn text_row_mut<'a>(s: &'a mut BaseScheme, role: &str, mode: &str) -> &'a mut model::TextRow {
    s.texts
        .iter_mut()
        .find(|r| r.role == role && r.mode == mode)
        .expect("text row")
}

/// Check and level of a clipping follow its kind: every row of the threshold table for clipping,
/// with both levels of `clip.text`, just below and just above the limit, after rounding.
#[test]
fn clip_levels_by_kind() {
    use crate::base::ClipKind::*;
    use Level::*;
    let rows = [
        (Base, "clip.base", Warning),
        (Shade, "clip.shade", Note),
        (Paper, "clip.text", Warning),
        (Text { by_rule: false }, "clip.text", Warning),
        (Text { by_rule: true }, "clip.text", Note),
        (Signal, "clip.signal", Warning),
    ];
    for (kind, check, level) in rows {
        assert_eq!(checks::clip_check(kind), check);
        assert_eq!(
            checks::clip_level(kind, 0.0020049),
            None,
            "{kind:?} rounds to 0.002"
        );
        assert_eq!(
            checks::clip_level(kind, 0.002),
            None,
            "{kind:?} at the limit"
        );
        assert_eq!(
            checks::clip_level(kind, 0.0020051),
            Some((check, level, 0.002)),
            "{kind:?} above"
        );
    }
}

/// Clipping of signal colors: a notated class outside sRGB and a locked dark value outside sRGB.
#[test]
fn clipping_of_signal_colors() {
    let mut g = own_signal();
    g.classes[0].c = 0.4;
    assert_eq!(g.classes[0].key, "ok");
    lock_signal_at(&mut g, 1, (0.7, 0.4, 150.0));
    assert_eq!(g.classes[1].key, "done");
    let r = resolve(&standard(), Some(&g)).unwrap();
    let place = |c: &ClipOut| c.place.clone();
    let ok = r
        .clipped
        .iter()
        .find(|c| c.place == "ok light signal")
        .expect("ok light");
    assert_eq!(ok.c_target, 0.4);
    assert!(ok.c_actual < 0.4);
    let done = r
        .clipped
        .iter()
        .find(|c| c.place == "done dark signal")
        .expect("done dark");
    assert_eq!(done.c_target, 0.4);
    // base clippings first, then the signal colors per class, light before dark
    let first_signal = r
        .clipped
        .iter()
        .position(|c| c.place.ends_with(" signal"))
        .unwrap();
    assert!(
        r.clipped[first_signal..]
            .iter()
            .all(|c| c.place.ends_with(" signal"))
    );
    assert!(
        r.clipped[..first_signal]
            .iter()
            .all(|c| !c.place.ends_with(" signal"))
    );
    // without a signal scheme, no signal entries
    let plain = resolve(&standard(), None).unwrap();
    assert_eq!(plain.clipped.len(), first_signal);

    let chk = check_signal(&g, &standard()).unwrap();
    let f = findings(&chk, "clip.signal");
    let signal_clips: Vec<_> = r.clipped[first_signal..].iter().map(place).collect();
    // one finding per entry, nothing for the candidates of the signal text and the surface
    assert_eq!(
        f.iter().map(|f| f.place.clone()).collect::<Vec<_>>(),
        signal_clips
    );
    for x in &f {
        assert_eq!(
            (x.level, x.view, x.limit),
            (Level::Warning, "normal", Some(0.002))
        );
        let c = r.clipped.iter().find(|c| c.place == x.place).unwrap();
        assert!((x.value - (c.c_target - c.c_actual)).abs() < 1.1e-5);
        assert_eq!(
            x.mode,
            Some(if x.place.contains(" dark ") {
                "dark"
            } else {
                "light"
            })
        );
    }
    let ok = f.iter().find(|f| f.place == "ok light signal").unwrap();
    assert!(ok.value > 0.1);
    assert!(
        f.iter()
            .any(|f| f.place == "done dark signal" && f.mode == Some("dark"))
    );
    assert_eq!(chk.summary["clip.signal"].warning, f.len());
    // the base scheme reports no clip.signal, the signal scheme no clip.text
    assert!(!chk.summary.contains_key("clip.text"));
    let base = check_base(&standard(), None).unwrap();
    assert!(!base.summary.contains_key("clip.signal"));
}

fn lock_signal_at(s: &mut SignalScheme, i: usize, (l, c, h): (f64, f64, f64)) {
    s.classes[i].dark_lock = true;
    (
        s.classes[i].dark_l,
        s.classes[i].dark_c,
        s.classes[i].dark_h,
    ) = (Some(l), Some(c), Some(h));
}

/// The base scheme with clipped paper and text colors (also used for a snapshot).
fn clipped_texts() -> BaseScheme {
    let mut s = own(standard());
    s.paper_light.c = 0.3;
    text_row_mut(&mut s, "inverse", "dark").c = 0.3;
    text_row_mut(&mut s, "muted", "light").c = 0.5;
    s
}

/// Clipping of paper and text colors: notated values give a warning, a value the rule found a
/// note; where the rule found nothing, the color `text` is not reported again.
#[test]
fn clipping_of_paper_and_texts() {
    let s = clipped_texts();
    let r = resolve(&s, None).unwrap();
    let chk = check_base(&s, None).unwrap();
    let got: Vec<_> = findings(&chk, "clip.text")
        .into_iter()
        .map(|f| (f.place.as_str(), f.level, f.mode, f.limit))
        .collect();
    assert_eq!(
        got,
        [
            ("paper light", Level::Warning, Some("light"), Some(0.002)),
            ("text light muted", Level::Note, Some("light"), Some(0.002)),
            (
                "text dark inverse",
                Level::Warning,
                Some("dark"),
                Some(0.002)
            ),
        ]
    );
    for f in findings(&chk, "clip.text") {
        let c = r
            .clipped
            .iter()
            .find(|c| c.place == f.place)
            .expect("in clipped");
        assert!((f.value - (c.c_target - c.c_actual)).abs() < 1.1e-5);
    }
    let paper = r.clipped.iter().find(|c| c.place == "paper light").unwrap();
    assert_eq!((paper.c_target, paper.c_actual), (0.3, 0.0));
    let sum = &chk.summary["clip.text"];
    assert_eq!((sum.violation, sum.warning, sum.note), (0, 2, 1));
    assert_eq!(chk.count(Level::Violation), 0);
    // the paper and text entries follow the colors, light before dark
    let places: Vec<_> = r.clipped.iter().map(|c| c.place.as_str()).collect();
    let i = places.iter().position(|p| *p == "paper light").unwrap();
    assert_eq!(
        &places[i..],
        ["paper light", "text light muted", "text dark inverse"]
    );

    // the same muted rule on a paper where it finds nothing: no clip.text for muted
    let mut s = clipped_texts();
    s.paper_light = model::Lch {
        l: 0.45,
        c: 0.0,
        h: 0.0,
    };
    let r = resolve(&s, None).unwrap();
    assert_eq!(r.light.text.rule_failed, vec!["muted", "disabled"]);
    let chk = check_base(&s, None).unwrap();
    assert!(
        findings(&chk, "clip.text")
            .iter()
            .all(|f| f.place != "text light muted")
    );
    assert!(r.clipped.iter().all(|c| c.place != "text light muted"));
}

/// The built-in schemes: 13 clippings of signal colors in 9 classes, no clipping of paper or text.
#[test]
fn clipping_of_the_builtin_schemes() {
    let chk = check_signal(&signal(), &standard()).unwrap();
    let got: Vec<_> = findings(&chk, "clip.signal")
        .into_iter()
        .map(|f| (f.place.as_str(), f.value))
        .collect();
    assert_eq!(
        got,
        [
            ("done light signal", 0.03783),
            ("info light signal", 0.0057),
            ("info dark signal", 0.00453),
            ("new light signal", 0.01548),
            ("new dark signal", 0.06565),
            ("progress light signal", 0.05589),
            ("progress dark signal", 0.01461),
            ("warning light signal", 0.0569),
            ("warning dark signal", 0.01073),
            ("hint light signal", 0.04044),
            ("overdue dark signal", 0.00292),
            ("rejected dark signal", 0.01899),
            ("locked light signal", 0.02972),
        ]
    );
    let s = &chk.summary["clip.signal"];
    assert_eq!((s.violation, s.warning, s.note), (0, 13, 0));
    assert_eq!(chk.worst("clip.signal"), Some(0.06565));
    assert_eq!(chk.count(Level::Violation), 0);
    for family in ["standard", "office", "contrast", "duet", "vivid", "rubric"] {
        let Some(Scheme::Base(b)) = builtin_family(family) else {
            panic!("{family}")
        };
        let chk = check_base(&b, None).unwrap();
        let s = &chk.summary["clip.text"];
        assert_eq!((s.violation, s.warning, s.note), (0, 0, 0), "{family}");
        assert!(s.worst.is_empty(), "{family}: no worst without clipping");
        assert_eq!(chk.count(Level::Violation), 0, "{family}");
    }
    // resolve with the signal scheme lists the same 13 entries after those of the base scheme
    let r = resolve(&standard(), Some(&signal())).unwrap();
    let n = r
        .clipped
        .iter()
        .filter(|c| c.place.ends_with(" signal"))
        .count();
    assert_eq!(n, 13);
    assert_eq!(r.calc, 1);
}

fn modules(n: usize, start: impl Fn(usize) -> i64) -> Vec<Module> {
    (0..n)
        .map(|i| module(&format!("m{i:03}"), Some(start(i))))
        .collect()
}

/// Order of listing: level, then rounded value (smallest first), then the order of the pairs.
fn worst_first(all: &[&Finding]) -> Vec<String> {
    let mut v: Vec<(usize, &Finding)> = all.iter().copied().enumerate().collect();
    if all.first().is_some_and(|f| f.check != "start.same") {
        v.sort_by(|a, b| {
            a.1.level
                .cmp(&b.1.level)
                .then(a.1.value.total_cmp(&b.1.value))
        });
    }
    let mut keep: Vec<usize> = v
        .into_iter()
        .take(checks::START_LISTED)
        .map(|x| x.0)
        .collect();
    keep.sort_unstable();
    keep.into_iter()
        .map(|i| format!("{} {}", all[i].check, all[i].place))
        .collect()
}

/// Output size: at most 100 findings per start-number check, the worst ones, in the order of the
/// pairs; the summary counts all and names the rest as omitted.
#[test]
fn start_findings_are_limited() {
    let six = with_length(6);
    let mods = modules(200, |i| i as i64);
    let res = resolve_base(&six).unwrap();
    let all = checks::check_base_listing(&res, Some(&mods), usize::MAX);
    let got = check_base(&six, Some(&mods)).unwrap();
    for check in checks::START_CHECKS {
        let a = findings(&all, check);
        let g = findings(&got, check);
        assert!(g.len() <= 100, "{check}: {}", g.len());
        let (sa, sg) = (&all.summary[check], &got.summary[check]);
        assert_eq!(
            (sa.violation, sa.warning, sa.note),
            (sg.violation, sg.warning, sg.note)
        );
        assert_eq!(
            sa.violation + sa.warning + sa.note,
            a.len(),
            "{check}: all counted"
        );
        assert_eq!(sg.omitted, a.len() - g.len(), "{check}");
        assert_eq!(sa.omitted, 0);
        assert_eq!(sa.worst, sg.worst, "{check}: worst over all pairs");
        let listed: Vec<_> = g
            .iter()
            .map(|f| format!("{} {}", f.check, f.place))
            .collect();
        assert_eq!(listed, worst_first(&a), "{check}");
    }
    assert!(findings(&all, "start.same").len() > 100);
    assert!(findings(&all, "cvd.start").len() > 100);
    // the other checks are not limited
    let rest = |r: &CheckResult| {
        r.findings
            .iter()
            .filter(|f| !checks::START_CHECKS.contains(&f.check))
            .count()
    };
    assert_eq!(rest(&all), rest(&got));
    // size of the JSON, measured; it no longer grows with the square of the modules
    let json = serde_json::to_string(&got).unwrap();
    assert!(json.len() <= START_LIMITED_JSON, "{} bytes", json.len());
    println!(
        "200 modules on six colors: {} findings, {} bytes",
        got.findings.len(),
        json.len()
    );
}

/// Upper bound of the JSON of `check` for 200 modules on a wheel of six colors: measured 36,624
/// bytes on 2026-12-16, with some headroom for harmless changes of names and places.
const START_LIMITED_JSON: usize = 40_000;

#[test]
fn fourteen_modules_are_not_limited() {
    let s = standard();
    let mods = modules(14, |i| i as i64);
    let res = resolve_base(&s).unwrap();
    let all = checks::check_base_listing(&res, Some(&mods), usize::MAX);
    let got = check_base(&s, Some(&mods)).unwrap();
    assert_eq!(
        serde_json::to_string(&got).unwrap(),
        serde_json::to_string(&all).unwrap()
    );
    assert!(got.summary.values().all(|s| s.omitted == 0));
    assert!(!serde_json::to_string(&got).unwrap().contains("omitted"));
}

#[test]
fn fifteen_modules_on_one_number() {
    let mods = modules(15, |_| 5);
    let got = check_base(&standard(), Some(&mods)).unwrap();
    let same = findings(&got, "start.same");
    assert_eq!(same.len(), 100);
    let s = &got.summary["start.same"];
    assert_eq!((s.warning, s.omitted), (105, 5));
    // in the order of the pairs: the last five pairs are left out
    assert_eq!(same[0].place, "m000(5)/m001(5)");
    assert_eq!(same[99].place, "m011(5)/m012(5)");
    for check in ["start.near", "start.distance", "cvd.start"] {
        assert!(findings(&got, check).is_empty());
        assert_eq!(got.summary[check].omitted, 0);
    }
    assert!(got.remark.is_some());
}

#[test]
fn module_names_and_counts() {
    let s = standard();
    let name = |n: usize, c: char| {
        vec![Module {
            name: c.to_string().repeat(n),
            start: Some(1),
        }]
    };
    assert!(check_base(&s, Some(&name(64, 'a'))).is_ok());
    let e = check_base(&s, Some(&name(65, 'a'))).unwrap_err();
    assert_eq!(
        (e.error, e.field.as_deref()),
        ("colors.too_large", Some("modules[0].name"))
    );
    // characters are counted, not bytes: 64 characters of two bytes each
    let wide = name(64, 'ä');
    assert_eq!(wide[0].name.len(), 128);
    assert!(check_base(&s, Some(&wide)).is_ok());
    assert!(check_base(&s, Some(&modules(200, |i| i as i64))).is_ok());
    let e = check_base(&s, Some(&modules(201, |i| i as i64))).unwrap_err();
    assert_eq!(e.error, "colors.too_large");

    // a signal scheme checks the limits but does not evaluate the modules
    let g = Scheme::Signal(signal());
    let e = check(&g, Some(&s), Some(&modules(201, |i| i as i64))).unwrap_err();
    assert_eq!(e.error, "colors.too_large");
    let e = check(&g, Some(&s), Some(&name(65, 'a'))).unwrap_err();
    assert_eq!(e.error, "colors.too_large");
    let two = check(&g, Some(&s), Some(&modules(2, |i| i as i64))).unwrap();
    let none = check(&g, Some(&s), None).unwrap();
    assert_eq!(two, none);
    assert!(two.skipped.is_empty());
    assert_eq!(two.modules_without_start, None);
}

/// The wiring of a text color given by value: `disabled` with `by: "value"` outside sRGB is a
/// notated value and gives a warning, not a note.
#[test]
fn clipping_of_a_text_color_by_value() {
    let mut s = own(standard());
    let row = text_row_mut(&mut s, "disabled", "dark");
    (row.by, row.l, row.c) = ("value".into(), Some(0.5), 0.5);
    let r = resolve(&s, None).unwrap();
    assert!(r.clipped.iter().any(|c| c.place == "text dark disabled"));
    let chk = check_base(&s, None).unwrap();
    let got: Vec<_> = findings(&chk, "clip.text")
        .into_iter()
        .map(|f| (f.place.as_str(), f.level, f.mode))
        .collect();
    assert_eq!(got, [("text dark disabled", Level::Warning, Some("dark"))]);
}

/// An invalid scheme together with too many modules: both kinds report the error of the scheme.
#[test]
fn scheme_errors_come_before_module_errors() {
    let mods = modules(201, |i| i as i64);
    let mut b = own(standard());
    b.shade_rules.pop();
    let e = check(&Scheme::Base(b), None, Some(&mods)).unwrap_err();
    assert_eq!(e.error, "colors.rules");
    let mut g = own_signal();
    g.classes.pop();
    let e = check(&Scheme::Signal(g), Some(&standard()), Some(&mods)).unwrap_err();
    assert_eq!(e.error, "colors.signal_classes");
}

/// The limit itself: exactly 100 findings of a check are all listed, 101 leave one out.
#[test]
fn hundred_and_hundred_and_one() {
    // 14 modules on one number (91 pairs), then groups on other numbers adding 9 or 10 pairs
    let groups = |sizes: &[usize]| {
        let mut v = Vec::new();
        for (g, &n) in sizes.iter().enumerate() {
            for _ in 0..n {
                let i = v.len();
                v.push(module(&format!("m{i:03}"), Some(g as i64 * 6)));
            }
        }
        v
    };
    let hundred = groups(&[14, 4, 3]); // 91 + 6 + 3
    let got = check_base(&standard(), Some(&hundred)).unwrap();
    assert_eq!(findings(&got, "start.same").len(), 100);
    assert_eq!(got.summary["start.same"].warning, 100);
    assert_eq!(got.summary["start.same"].omitted, 0);
    let hundred_one = groups(&[14, 5]); // 91 + 10
    let got = check_base(&standard(), Some(&hundred_one)).unwrap();
    let same = findings(&got, "start.same");
    assert_eq!(same.len(), 100);
    assert_eq!(got.summary["start.same"].warning, 101);
    assert_eq!(got.summary["start.same"].omitted, 1);
    // in the order of the pairs, the last pair m017(6)/m018(6) is the one left out
    assert_eq!(same[99].place, "m016(6)/m018(6)");
    assert!(same.iter().all(|f| f.place != "m017(6)/m018(6)"));
}

/// The selection, checked without repeating its rule: no omitted finding is worse than a listed
/// one, and a small case computed by hand.
#[test]
fn listed_findings_are_the_worst() {
    let six = with_length(6);
    let mods = modules(200, |i| (i * 7 % 11) as i64);
    let res = resolve_base(&six).unwrap();
    let all = checks::check_base_listing(&res, Some(&mods), usize::MAX);
    let got = checks::check_base(&res, Some(&mods));
    for check in ["start.near", "start.distance", "cvd.start"] {
        let listed: Vec<_> = findings(&got, check);
        let key = |f: &Finding| (f.level, f.value);
        let shown: std::collections::BTreeSet<String> =
            listed.iter().map(|f| f.place.clone()).collect();
        let omitted: Vec<_> = findings(&all, check)
            .into_iter()
            .filter(|f| !shown.contains(&f.place))
            .collect();
        assert_eq!(omitted.len(), got.summary[check].omitted, "{check}");
        if let (Some(worst_omitted), Some(best_listed)) = (
            omitted
                .iter()
                .map(|f| key(f))
                .min_by(|a, b| a.partial_cmp(b).unwrap()),
            listed
                .iter()
                .map(|f| key(f))
                .max_by(|a, b| a.partial_cmp(b).unwrap()),
        ) {
            assert!(best_listed <= worst_omitted, "{check}");
        }
    }
    // by hand: three modules at 0, 1, 2; start.near has distances 1, 2, 1. Listing two keeps the
    // pairs at distance 1, in the order of the pairs, and leaves out a(0)/c(2)
    let three = [
        module("a", Some(0)),
        module("b", Some(1)),
        module("c", Some(2)),
    ];
    let res = resolve_base(&standard()).unwrap();
    let r = checks::check_base_listing(&res, Some(&three), 2);
    let near: Vec<_> = findings(&r, "start.near")
        .into_iter()
        .map(|f| (f.place.as_str(), f.value))
        .collect();
    assert_eq!(near, [("a(0)/b(1)", 1.0), ("b(1)/c(2)", 1.0)]);
    assert_eq!(r.summary["start.near"].omitted, 1);
    assert_eq!(r.summary["start.near"].warning, 3);
}
