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

/// The first edition of the built-in signal scheme: the cases below pin its values (its
/// clippings among them), which the second edition no longer has.
fn signal() -> SignalScheme {
    signal_edition("signal-standard-1")
}

fn signal_edition(key: &str) -> SignalScheme {
    match builtin().iter().find(|s| s.key() == key) {
        Some(Scheme::Signal(s)) => s.clone(),
        _ => panic!("{key}"),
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
        let edition = match s {
            Scheme::Base(b) => b.edition,
            Scheme::Signal(g) => g.edition,
        };
        assert_eq!(s.key(), format!("{}-{edition}", s.family()));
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
            "signal-standard",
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
    let scale = resolve_scale(&signal(), p.light.paper, p.dark.paper).unwrap();
    for (paper_c, surface_c, level) in [
        (4.49, 4.8, Level::Violation),
        (4.8, 4.49, Level::Violation),
        (4.52, 4.6, Level::Warning),
    ] {
        let v = &mut classes[3].light;
        (v.text_found, v.text_on_paper, v.text_on_surface) = (false, paper_c, surface_c);
        let res = checks::check_signal(&classes, &scale);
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
    // logo: an SVG whose content cannot be read is refused, no fallback to the media type
    assert_eq!(
        field(rules::validate_logo("image/svg+xml", None, 10)),
        ("colors.logo_svg", "syntax".into())
    );
    // declared as SVG, but a PNG inside
    assert_eq!(
        errors(rules::validate_logo(
            "image/svg+xml",
            Some(&rules::PNG_SIGNATURE),
            100
        )),
        "colors.logo_type"
    );
    assert_eq!(
        errors(rules::validate_logo("image/gif", None, 100)),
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
    let e = rules::validate_delete("office", Some(("cfg", &t))).unwrap_err();
    assert_eq!(
        (e.error, e.target.as_deref()),
        ("colors.in_use", Some("cfg"))
    );
    assert_eq!(
        errors(rules::validate_delete("other", Some(("cfg", &t)))),
        "ok"
    );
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
    let rows: [Row; 22] = [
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
        ("scale.color", "normal", 3.0, Some(Violation), None),
        ("scale.step", "normal", 3.0, Some(Warning), None),
        ("scale.step", "trit", 3.0, Some(Warning), None),
        ("clip.scale", "normal", 0.002, None, Some(Note)),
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
        (Scale, "clip.scale", Note),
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
    // base clippings first, then the signal colors per class, light before dark, then the steps
    // of the scale
    let first_signal = r
        .clipped
        .iter()
        .position(|c| c.place.ends_with(" signal"))
        .unwrap();
    let first_scale = r
        .clipped
        .iter()
        .position(|c| c.place.starts_with("scale "))
        .unwrap();
    assert!(
        r.clipped[first_signal..first_scale]
            .iter()
            .all(|c| c.place.ends_with(" signal"))
    );
    assert!(
        r.clipped[first_scale..]
            .iter()
            .all(|c| c.place.starts_with("scale "))
    );
    assert!(
        r.clipped[..first_signal]
            .iter()
            .all(|c| !c.place.ends_with(" signal"))
    );
    // without a signal scheme, no signal entries and no scale
    let plain = resolve(&standard(), None).unwrap();
    assert_eq!(plain.clipped.len(), first_signal);

    let chk = check_signal(&g, &standard()).unwrap();
    let f = findings(&chk, "clip.signal");
    let signal_clips: Vec<_> = r.clipped[first_signal..first_scale]
        .iter()
        .map(place)
        .collect();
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

// ------------------------------------------------------------------ red–yellow–green scale

fn class_index(s: &SignalScheme, key: &str) -> usize {
    s.classes.iter().position(|k| k.key == key).unwrap()
}

/// The scale of the built-in signal scheme on the paper of the standard scheme, and `resolve`
/// without a signal scheme.
#[test]
fn scale_of_the_builtin_signal_scheme() {
    let r = resolve(&standard(), Some(&signal())).unwrap();
    let colors = |m: &ModeOut| m.scale.iter().map(|x| x.color.hex()).collect::<Vec<_>>();
    let on = |m: &ModeOut| m.scale.iter().map(|x| x.on).collect::<Vec<_>>();
    let surfaces = |m: &ModeOut| m.scale.iter().map(|x| x.surface.hex()).collect::<Vec<_>>();
    assert_eq!(
        colors(&r.light),
        ["#94000c", "#903d00", "#905700", "#827400", "#5f903f"]
    );
    assert_eq!(on(&r.light), ["white", "white", "white", "white", "black"]);
    assert_eq!(
        surfaces(&r.light),
        ["#f7f3f3", "#f7f4f3", "#f7f5f3", "#f6f6f3", "#f5f7f4"]
    );
    assert_eq!(
        colors(&r.dark),
        ["#de5c52", "#f1772e", "#f69900", "#d9c648", "#b9e89d"]
    );
    assert_eq!(on(&r.dark), ["black"; 5]);
    assert_eq!(
        surfaces(&r.dark),
        ["#401f20", "#45251b", "#472d18", "#3e391e", "#354330"]
    );
    // the scale's clippings come last, light before dark
    let places: Vec<_> = r
        .clipped
        .iter()
        .filter(|c| c.place.starts_with("scale "))
        .map(|c| (c.place.as_str(), c.c_target, c.c_actual))
        .collect();
    assert_eq!(
        places,
        [
            ("scale light 0", 0.1834, 0.17119),
            ("scale light 1", 0.1902, 0.12828),
            ("scale light 2", 0.19699, 0.11248),
            ("scale light 3", 0.16024, 0.11574),
            ("scale dark 2", 0.17729, 0.16761),
        ]
    );
    assert!(r.clipped.last().unwrap().place == "scale dark 2");
    assert_eq!(r.calc, 1);

    // L on the ramp, the hue of the anchors on steps 0, 2 and 4, the contrasts of the table
    let g = signal();
    let p = resolve_base(&standard()).unwrap();
    let sc = resolve_scale(&g, p.light.paper, p.dark.paper).unwrap();
    let l: Vec<f64> = sc.light.iter().map(|x| x.oklch[0]).collect();
    assert_eq!(l, [0.42, 0.465, 0.51, 0.555, 0.6]);
    let l: Vec<f64> = sc.dark.iter().map(|x| x.oklch[0]).collect();
    assert_eq!(l, [0.64, 0.7, 0.76, 0.82, 0.88]);
    for (step, key) in [(0, "error"), (2, "warning"), (4, "ok")] {
        let k = &g.classes[class_index(&g, key)];
        for m in [&sc.light, &sc.dark] {
            assert_eq!(m[step].oklch[2], k.h, "{key}");
        }
        assert_eq!(sc.light[step].target[1], k.c, "{key}");
        assert_eq!(
            sc.dark[step].target[1],
            num::round_to(k.c * g.dark_rule.cf, 5),
            "{key}"
        );
    }
    let r2 = |v: f64| num::round_to(v, 2);
    let table = |m: &[scale::ScaleStep]| {
        m.iter()
            .map(|x| {
                (
                    r2(x.color_on_paper),
                    r2(x.color_on_surface),
                    r2(x.on_contrast),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        table(&sc.light),
        [
            (9.27, 8.42, 9.27),
            (7.36, 6.73, 7.36),
            (5.92, 5.44, 5.92),
            (4.72, 4.36, 4.72),
            (3.79, 3.51, 5.55)
        ]
    );
    assert_eq!(
        table(&sc.dark),
        [
            (4.96, 4.01, 5.76),
            (6.39, 4.84, 7.42),
            (8.16, 5.72, 9.48),
            (10.44, 6.7, 12.12),
            (13.0, 7.56, 15.09)
        ]
    );

    // the JSON form: three fields per step; without a signal scheme an empty list
    let json = serde_json::to_value(&r).unwrap();
    let step = json["light"]["scale"][0].as_object().unwrap();
    assert_eq!(
        step.keys().map(String::as_str).collect::<Vec<_>>(),
        ["color", "on", "surface"]
    );
    let plain = serde_json::to_value(resolve(&standard(), None).unwrap()).unwrap();
    for m in ["light", "dark"] {
        assert_eq!(plain[m]["scale"], serde_json::json!([]));
    }
}

/// The checks of the scale for the built-in signal scheme: five clippings as notes, nothing else.
#[test]
fn scale_checks_of_the_builtin_signal_scheme() {
    let chk = check_signal(&signal(), &standard()).unwrap();
    let got: Vec<_> = findings(&chk, "clip.scale")
        .into_iter()
        .map(|f| (f.place.as_str(), f.level, f.mode, f.value))
        .collect();
    use Level::Note;
    assert_eq!(
        got,
        [
            ("scale light 0", Note, Some("light"), 0.01221),
            ("scale light 1", Note, Some("light"), 0.06191),
            ("scale light 2", Note, Some("light"), 0.08451),
            ("scale light 3", Note, Some("light"), 0.04451),
            ("scale dark 2", Note, Some("dark"), 0.00968),
        ]
    );
    for check in ["scale.color", "scale.step", "scale.order"] {
        assert!(findings(&chk, check).is_empty(), "{check}");
        assert!(chk.summary.contains_key(check), "{check} ran");
    }
    // the smallest contrast per mode, on the own surface
    let worst = |check: &str, mode: &str, view: &str| {
        chk.summary[check]
            .worst
            .iter()
            .find(|w| w.mode == Some(mode) && w.view == view)
            .map(|w| w.value)
    };
    assert_eq!(worst("scale.color", "light", "normal"), Some(3.51));
    assert_eq!(worst("scale.color", "dark", "normal"), Some(4.01));
    // the smallest step between neighbors per mode and view
    let steps: Vec<_> = ["normal", "deut", "prot", "trit"]
        .into_iter()
        .flat_map(|v| {
            [
                worst("scale.step", "light", v),
                worst("scale.step", "dark", v),
            ]
        })
        .collect();
    assert_eq!(
        steps,
        [
            Some(6.3),
            Some(8.4),
            Some(4.4),
            Some(5.7),
            Some(6.8),
            Some(8.4),
            Some(4.1),
            Some(5.0)
        ]
    );
    // no threshold and no worst value for the order
    assert!(chk.summary["scale.order"].worst.is_empty());
    assert_eq!(chk.worst("clip.scale"), Some(0.08451));
    assert_eq!(chk.count(Level::Violation), 0);
}

/// scale.color depends on the paper of the base scheme: grey papers in light mode.
#[test]
fn scale_color_on_darker_paper() {
    let on_paper = |l: f64| {
        let mut b = own(standard());
        b.paper_light = model::Lch { l, c: 0.0, h: 0.0 };
        assert_eq!(resolve_base(&b).unwrap().dark.paper.hex(), "#151619");
        let chk = check_signal(&signal(), &b).unwrap();
        let paper = resolve_base(&b).unwrap().light.paper.hex();
        let f: Vec<_> = findings(&chk, "scale.color")
            .into_iter()
            .map(|f| (f.place.clone(), f.level, f.mode, f.value, f.limit))
            .collect();
        let s3: Vec<f64> = {
            let p = resolve_base(&b).unwrap();
            let sc = resolve_scale(&signal(), p.light.paper, p.dark.paper).unwrap();
            let x = &sc.light[3];
            vec![
                num::round_to(x.color_on_paper, 2),
                num::round_to(x.color_on_surface, 2),
            ]
        };
        (paper, f, s3)
    };
    let v = |place: &str, value: f64| {
        (
            place.to_string(),
            Level::Violation,
            Some("light"),
            value,
            Some(3.0),
        )
    };
    // L 0.90: step 4 against paper and its own surface; step 3 holds
    let (paper, f, s3) = on_paper(0.90);
    assert_eq!(paper, "#dedede");
    assert_eq!(
        f,
        [
            v("scale 4 color/paper", 2.81),
            v("scale 4 color/surface", 2.63)
        ]
    );
    assert_eq!(s3, [3.51, 3.25]);
    // the limit: #ededed holds, #ececec loses the own surface, #e4e4e4 also the paper
    let (paper, f, _) = on_paper(0.94611);
    assert_eq!(paper, "#ededed");
    assert!(f.is_empty(), "{f:?}");
    let (paper, f, _) = on_paper(0.94309);
    assert_eq!(paper, "#ececec");
    assert_eq!(f, [v("scale 4 color/surface", 2.99)]);
    let (paper, f, _) = on_paper(0.91887);
    assert_eq!(paper, "#e4e4e4");
    assert_eq!(
        f.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        ["scale 4 color/paper", "scale 4 color/surface"]
    );
    assert_eq!(f[0].3, 2.98);
}

/// Anchors whose hues run against the ramp in a deficiency view: the order breaks in prot light.
#[test]
fn scale_order_in_a_deficiency_view() {
    let mut g = own_signal();
    for (key, h) in [("error", 120.0), ("warning", 345.0), ("ok", 0.0)] {
        let i = class_index(&g, key);
        (g.classes[i].c, g.classes[i].h) = (0.15, h);
    }
    let chk = check_signal(&g, &standard()).unwrap();
    let order: Vec<_> = findings(&chk, "scale.order")
        .into_iter()
        .map(|f| (f.mode, f.view, f.place.as_str(), f.value, f.limit, f.level))
        .collect();
    assert_eq!(
        order,
        [(Some("light"), "prot", "scale 1", 1.0, None, Level::Warning)]
    );
    let step: Vec<_> = findings(&chk, "scale.step")
        .into_iter()
        .map(|f| (f.mode, f.view, f.place.as_str(), f.value, f.level))
        .collect();
    assert_eq!(
        step,
        [
            (Some("light"), "prot", "scale 0-1", 0.7, Level::Warning),
            (Some("dark"), "prot", "scale 0-1", 2.9, Level::Warning)
        ]
    );
}

/// The level of a value as reported, and findings from given values.
#[test]
fn scale_levels_from_given_values() {
    use checks::level;
    assert_eq!(
        level("scale.step", "deut", 2.9),
        Some((Level::Warning, 3.0))
    );
    assert_eq!(level("scale.step", "deut", 3.0), None);
    assert_eq!(level("scale.step", "normal", 2.96), None, "reported as 3.0");
    assert_eq!(
        level("scale.color", "normal", 2.99),
        Some((Level::Violation, 3.0))
    );
    assert_eq!(level("scale.color", "normal", 3.0), None);
    assert_eq!(
        level("scale.color", "normal", 2.996),
        None,
        "reported as 3.0"
    );

    let p = resolve_base(&standard()).unwrap();
    let classes = resolve_signal(&signal(), p.light.paper, p.dark.paper).unwrap();
    let mut sc = resolve_scale(&signal(), p.light.paper, p.dark.paper).unwrap();
    sc.light[3].color_on_paper = 2.99;
    sc.dark[1].color_on_surface = 3.0;
    // step 2 in dark mode shown like step 1: no step between them, and not lighter
    sc.dark[2].color = sc.dark[1].color;
    sc.dark[2].sim = sc.dark[1].sim;
    let chk = checks::check_signal(&classes, &sc);
    let color: Vec<_> = findings(&chk, "scale.color")
        .into_iter()
        .map(|f| (f.place.as_str(), f.mode, f.value, f.level))
        .collect();
    assert_eq!(
        color,
        [("scale 3 color/paper", Some("light"), 2.99, Level::Violation)]
    );
    for check in ["scale.step", "scale.order"] {
        let f = findings(&chk, check);
        let views: Vec<_> = f.iter().map(|f| (f.mode, f.view)).collect();
        assert_eq!(
            views,
            ["normal", "deut", "prot", "trit"].map(|v| (Some("dark"), v)),
            "{check}"
        );
        for x in f {
            assert_eq!(x.level, Level::Warning);
            if check == "scale.step" {
                assert_eq!(
                    (x.place.as_str(), x.value, x.limit),
                    ("scale 1-2", 0.0, Some(3.0))
                );
            } else {
                assert_eq!((x.place.as_str(), x.value, x.limit), ("scale 2", 2.0, None));
            }
        }
    }
    let s = &chk.summary["scale.order"];
    assert_eq!((s.violation, s.warning, s.note), (0, 4, 0));
}

/// A lock on `warning` gives step 2 in dark mode the locked chroma and hue; the lightness stays
/// on the ramp.
#[test]
fn scale_follows_the_lock_of_an_anchor() {
    let mut g = own_signal();
    let i = class_index(&g, "warning");
    lock_signal_at(&mut g, i, (0.5, 0.1, 80.0));
    let sc = resolve_scale(&g, Rgb::WHITE, Rgb([0x15, 0x16, 0x19])).unwrap();
    assert_eq!(sc.dark[2].target, [0.76, 0.1, 80.0]);
    let plain = resolve_scale(&signal(), Rgb::WHITE, Rgb([0x15, 0x16, 0x19])).unwrap();
    assert_eq!(sc.light, plain.light, "the lock touches dark mode only");
    assert_eq!(sc.dark[0], plain.dark[0]);
    assert_eq!(sc.dark[4], plain.dark[4]);
    assert_ne!(sc.dark[1].target, plain.dark[1].target);
}

/// The hue takes the shorter arc in each half, downwards at exactly 180°.
#[test]
fn scale_hue_takes_the_shorter_arc() {
    use scale::hue_lerp;
    assert_eq!(hue_lerp(350.0, 10.0, 0.5), 0.0);
    assert_eq!(hue_lerp(10.0, 350.0, 0.5), 0.0);
    assert_eq!(hue_lerp(27.0, 135.0, 0.5), 81.0);
    assert_eq!(hue_lerp(0.0, 180.0, 0.5), 270.0);
    assert_eq!(hue_lerp(90.0, 270.0, 0.5), 0.0);
    // exactly 180° apart goes downwards in both directions
    assert_eq!(hue_lerp(180.0, 0.0, 0.5), 90.0);
    assert_eq!(hue_lerp(270.0, 90.0, 0.5), 180.0);
    // just below 180° apart the shorter arc goes up, just above it goes down
    assert_eq!(num::round_to(hue_lerp(0.0, 179.999999, 0.5), 2), 90.0);
    assert_eq!(num::round_to(hue_lerp(0.0, 180.000001, 0.5), 2), 270.0);
    let r5 = |(l, c, h): (f64, f64, f64)| (num::round_to(l, 5), num::round_to(c, 5), h);
    let anchors = [(0.1, 20.0), (0.2, 80.0), (0.3, 140.0)];
    let at = |i| r5(scale::step_lch(anchors, i, (0.4, 0.6)));
    assert_eq!(at(0), (0.4, 0.1, 20.0));
    assert_eq!(at(1), (0.45, 0.15, 50.0));
    assert_eq!(at(2), (0.5, 0.2, 80.0));
    assert_eq!(at(3), (0.55, 0.25, 110.0));
    assert_eq!(at(4), (0.6, 0.3, 140.0));
}

/// Invariants over a grid of anchors: lightness rises strictly in the normal view, the colors
/// hold 3:1 on the built-in papers and their own surfaces, the text on a step holds 4.58:1; and
/// over the grid of single steps the smallest contrasts.
///
/// The anchor sets use three chromas (0, 0.15 and 0.5, the same for all three anchors) with every
/// hue 15° apart. That is enough: each invariant depends only on L, C and h of the single step,
/// and the second grid covers every step with every hue 5° apart and every chroma from 0.05 to
/// 0.5 in steps of 0.05.
#[test]
fn scale_invariants_over_a_grid() {
    let papers = [(Rgb::WHITE, 0.10), (Rgb([0x15, 0x16, 0x19]), 0.06)];
    let mut g = own_signal();
    let idx = scale::SCALE_ANCHORS.map(|k| class_index(&g, k));
    let mut sets = 0;
    for c in [0.0, 0.15, 0.5] {
        let hues: Vec<f64> = if c == 0.0 {
            vec![0.0]
        } else {
            (0..24).map(|i| i as f64 * 15.0).collect()
        };
        for &h0 in &hues {
            for &h1 in &hues {
                for &h2 in &hues {
                    for (k, h) in idx.iter().zip([h0, h1, h2]) {
                        (g.classes[*k].c, g.classes[*k].h) = (c, h);
                    }
                    let sc = scale::resolve_scale_unchecked(&g, papers[0].0, papers[1].0);
                    sets += 1;
                    for steps in [&sc.light, &sc.dark] {
                        let l: Vec<f64> = steps.iter().map(|x| x.color.oklab()[0]).collect();
                        assert!(
                            l.windows(2).all(|w| w[1] > w[0]),
                            "c {c} h {h0} {h1} {h2}: {l:?}"
                        );
                        for x in steps.iter() {
                            assert!(num::round_to(x.color_on_paper, 2) >= 3.0);
                            assert!(num::round_to(x.color_on_surface, 2) >= 3.0);
                            assert!(x.on_contrast >= 4.58, "{}", x.on_contrast);
                        }
                    }
                }
            }
        }
    }
    assert_eq!(sets, 1 + 2 * 24 * 24 * 24);
    // every step with every hue (5° apart) and chroma 0.05 … 0.5: the smallest contrasts
    for (mode, (paper, share), want) in [
        (Mode::Light, papers[0], (3.66, 3.39)),
        (Mode::Dark, papers[1], (4.55, 3.75)),
    ] {
        let (mut on_paper, mut on_surface) = (f64::INFINITY, f64::INFINITY);
        for i in 0..scale::SCALE_STEPS {
            let (l0, l1) = scale::ramp(mode);
            let l = l0 + (l1 - l0) * (i as f64 / 4.0);
            for h in (0..72).map(|k| k as f64 * 5.0) {
                for c in (1..=10).map(|k| k as f64 * 0.05) {
                    let col = color::oklch_to_rgb(l, c, h).rgb;
                    let surface = color::mix(col, paper, share);
                    on_paper = on_paper.min(color::contrast(col, paper));
                    on_surface = on_surface.min(color::contrast(col, surface));
                }
            }
        }
        assert_eq!(
            (num::round_to(on_paper, 2), num::round_to(on_surface, 2)),
            want,
            "{mode:?}"
        );
    }
}

/// Two runs give the same JSON, with the scale.
#[test]
fn scale_is_deterministic() {
    let a = resolve_json(&standard(), Some(&signal())).unwrap();
    let b = resolve_json(&standard(), Some(&signal())).unwrap();
    assert_eq!(a, b);
    assert!(a.contains("\"scale\":[{\"color\":\"#94000c\",\"on\":\"white\""));
}

/// On equal smallest steps, scale.step names the first; the order breaks at the first step that
/// is not lighter.
#[test]
fn scale_step_names_the_first_of_equal_steps() {
    let p = resolve_base(&standard()).unwrap();
    let classes = resolve_signal(&signal(), p.light.paper, p.dark.paper).unwrap();
    let mut sc = resolve_scale(&signal(), p.light.paper, p.dark.paper).unwrap();
    // steps 1 and 3 shown like steps 0 and 2: two steps of ΔE 0
    for (to, from) in [(1, 0), (3, 2)] {
        sc.light[to].color = sc.light[from].color;
        sc.light[to].sim = sc.light[from].sim;
    }
    let chk = checks::check_signal(&classes, &sc);
    for (check, place) in [("scale.step", "scale 0-1"), ("scale.order", "scale 1")] {
        let f = findings(&chk, check);
        assert_eq!(f.len(), 4, "{check}: one per view, light only");
        assert!(
            f.iter()
                .all(|f| f.place == place && f.mode == Some("light")),
            "{f:?}"
        );
    }
}

/// A locked anchor always has its dark values: a lock without them is rejected before the scale
/// is computed, so the scale never falls back to the light chroma and hue.
#[test]
fn scale_of_a_lock_without_dark_values_is_rejected() {
    let mut g = own_signal();
    let i = class_index(&g, "ok");
    g.classes[i].dark_lock = true;
    let e = resolve_scale(&g, Rgb::WHITE, Rgb::BLACK).unwrap_err();
    assert_eq!(e.error, "colors.lock");
    g.classes[i].dark_l = Some(0.7);
    g.classes[i].dark_c = Some(0.1);
    assert_eq!(
        resolve_scale(&g, Rgb::WHITE, Rgb::BLACK).unwrap_err().error,
        "colors.lock"
    );
}

// ------------------------------------------------------------------ clipping threshold, start
// selection, scaleViews, error fields

/// A clipping just above 0.002 that rounds to 0.002 is not reported anywhere: not in `clipped`,
/// not as a finding and not in `worst` (the threshold is the rounded value). Just above the band
/// it is reported in all three.
#[test]
fn clipping_band_just_above_the_limit() {
    let (l, h) = (0.7, 150.0);
    let edge = color::oklch_to_rgb(l, 0.5, h).c;
    for (extra, reported) in [(0.0020025, false), (0.0020075, true)] {
        let cut = color::oklch_to_rgb(l, edge + extra, h).cut;
        assert!(cut > 0.002, "{cut}");
        assert_eq!(num::round_to(cut, 5) > 0.002, reported, "{cut}");
        assert_eq!(base::clip_reported(cut), reported, "{cut}");
        // a wheel of grays but color 0, so that only color 0 can give clip.base
        let mut s = with_length(6);
        for c in s.colors.iter_mut() {
            c.c = 0.0;
        }
        s.colors[0] = color(l, edge + extra, h);
        let r = resolve(&s, None).unwrap();
        let listed = r.clipped.iter().find(|c| c.place == "0 light base");
        assert_eq!(listed.is_some(), reported, "clipped, {extra}");
        if let Some(c) = listed {
            assert_eq!(c.c_target, num::round_to(edge + extra, 5));
        }
        let chk = check_base(&s, None).unwrap();
        let found = chk
            .findings
            .iter()
            .any(|f| f.check == "clip.base" && f.place == "0 light base");
        assert_eq!(found, reported, "finding, {extra}");
        let light = chk.summary["clip.base"]
            .worst
            .iter()
            .find(|w| w.mode == Some("light"))
            .map(|w| w.value);
        assert_eq!(light, reported.then_some(0.00201), "worst, {extra}");
        // no clipping check names 0.002 as its worst value
        for (check, s) in &chk.summary {
            if check.starts_with("clip.") {
                assert!(s.worst.iter().all(|w| w.value > 0.002), "{check}");
            }
        }
    }
}

/// The same band for a shade (`clip.shade`, a note) and a signal color (`clip.signal`, a warning):
/// reported exactly where the rounded reduction is above 0.002, in `clipped` and as a finding.
#[test]
fn clipping_band_for_shades_and_signal_colors() {
    let (l, h) = (0.7, 150.0);
    let edge = color::oklch_to_rgb(l, 0.5, h).c;
    for (extra, reported) in [(0.0020025, false), (0.0020075, true)] {
        // shade: color 0 inside sRGB, the rule slightlyDarker keeps L and asks for edge + extra
        let mut s = with_length(6);
        for c in s.colors.iter_mut() {
            c.c = 0.0;
        }
        let c0 = edge / 1.5;
        s.colors[0] = color(l, c0, h);
        let rule = s
            .shade_rules
            .iter_mut()
            .find(|r| r.name == "slightlyDarker")
            .expect("rule");
        (rule.amount, rule.chroma) = (0.0, (edge + extra) / num::round_to(c0, 5));
        let place = "0 light slightlyDarker";
        let r = resolve(&s, None).unwrap();
        assert_eq!(
            r.clipped.iter().any(|c| c.place == place),
            reported,
            "shade clipped, {extra}"
        );
        let chk = check_base(&s, None).unwrap();
        let f: Vec<_> = findings(&chk, "clip.shade")
            .into_iter()
            .filter(|f| f.place == place)
            .map(|f| (f.level, f.value))
            .collect();
        let want: Vec<(Level, f64)> = if reported {
            vec![(Level::Note, 0.00201)]
        } else {
            vec![]
        };
        assert_eq!(f, want, "shade finding, {extra}");
        // signal color: the class ok notated just outside sRGB in light mode
        let mut g = own_signal();
        let i = class_index(&g, "ok");
        (g.classes[i].l, g.classes[i].c, g.classes[i].h) = (l, edge + extra, h);
        let place = "ok light signal";
        let r = resolve(&standard(), Some(&g)).unwrap();
        assert_eq!(
            r.clipped.iter().any(|c| c.place == place),
            reported,
            "signal clipped, {extra}"
        );
        let chk = check_signal(&g, &standard()).unwrap();
        let f: Vec<_> = findings(&chk, "clip.signal")
            .into_iter()
            .filter(|f| f.place == place)
            .map(|f| (f.level, f.value))
            .collect();
        let want: Vec<(Level, f64)> = if reported {
            vec![(Level::Warning, 0.00201)]
        } else {
            vec![]
        };
        assert_eq!(f, want, "signal finding, {extra}");
        for (check, s) in &chk.summary {
            if check.starts_with("clip.") {
                assert!(s.worst.iter().all(|w| w.value > 0.002), "{check}");
            }
        }
    }
}

/// The listed start-number findings through `check_base`, byte for byte: the result equals the
/// one built from all findings by sorting each check (level, rounded value, order of the pairs;
/// `start.same` by order only), taking the first 100 and counting the rest as omitted.
#[test]
fn start_selection_through_check_base_is_byte_identical() {
    let six = with_length(6);
    for mods in [
        modules(40, |i| (i % 6) as i64),
        modules(60, |i| (i * 7 % 11) as i64),
        modules(200, |i| i as i64),
    ] {
        let res = resolve_base(&six).unwrap();
        let all = checks::check_base_listing(&res, Some(&mods), usize::MAX);
        let mut want = all.clone();
        let mut keep = vec![true; all.findings.len()];
        for check in checks::START_CHECKS {
            let mut idx: Vec<usize> = (0..all.findings.len())
                .filter(|&i| all.findings[i].check == check)
                .collect();
            if check != "start.same" {
                idx.sort_by(|&a, &b| {
                    let (fa, fb) = (&all.findings[a], &all.findings[b]);
                    fa.level.cmp(&fb.level).then(fa.value.total_cmp(&fb.value))
                });
            }
            for &i in idx.iter().skip(checks::START_LISTED) {
                keep[i] = false;
            }
            want.summary.get_mut(check).unwrap().omitted =
                idx.len().saturating_sub(checks::START_LISTED);
        }
        let mut k = keep.iter();
        want.findings.retain(|_| *k.next().unwrap());
        let got = check_base(&six, Some(&mods)).unwrap();
        assert_eq!(
            serde_json::to_string(&got).unwrap(),
            serde_json::to_string(&want).unwrap(),
            "{} modules",
            mods.len()
        );
    }
}

/// The selection of the start-number findings holds at most `listed` candidates per check at any
/// time and keeps the same findings as sorting all of them (level, rounded value, order).
#[test]
fn start_selection_is_bounded() {
    use checks::{START_CHECKS, StartSelection};
    let listed = 7;
    let mut sel = StartSelection::new(listed);
    let mut offered: Vec<Vec<(Level, f64, usize)>> = vec![Vec::new(); 4];
    let mut seq = 0;
    for i in 0..60usize {
        for (ci, check) in START_CHECKS.into_iter().enumerate() {
            // values with many ties, levels mixed
            let value = ((i * 7 + ci * 3) % 5) as f64 * 0.5;
            let level = if (i + ci) % 3 == 0 {
                Level::Warning
            } else {
                Level::Note
            };
            let f = Finding {
                check,
                level,
                mode: None,
                view: "normal",
                place: String::new(),
                value,
                limit: None,
                text: None,
            };
            sel.offer(f, (i, i + 1));
            offered[ci].push((level, if check == "start.same" { 0.0 } else { value }, seq));
            seq += 1;
            for kept in &sel.kept {
                assert!(kept.len() <= listed);
            }
        }
    }
    for ci in 0..4 {
        let mut want = offered[ci].clone();
        want.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut want: Vec<usize> = want.into_iter().take(listed).map(|x| x.2).collect();
        want.sort_unstable();
        let mut got: Vec<usize> = sel.kept[ci].iter().map(|c| c.seq).collect();
        got.sort_unstable();
        assert_eq!(got, want, "{}", START_CHECKS[ci]);
        // candidates carry the pair, not a place
        assert!(sel.kept[ci].iter().all(|c| c.finding.place.is_empty()));
    }
}

/// `scaleViews`: per mode and deficiency view the five colors of the scale as simulated, the
/// colors `scale.step` and `scale.order` measure; absent for a base scheme.
#[test]
fn scale_views_in_the_check_of_a_signal_scheme() {
    for key in ["signal-standard-1", "signal-standard-2"] {
        let g = signal_edition(key);
        let b = standard();
        let chk = check_signal(&g, &b).unwrap();
        let res = resolve_base(&b).unwrap();
        let sc = resolve_scale(&g, res.light.paper, res.dark.paper).unwrap();
        assert_eq!(
            chk.scale_views.keys().copied().collect::<Vec<_>>(),
            ["dark", "light"]
        );
        for mode in Mode::BOTH {
            let views = &chk.scale_views[mode.name()];
            assert_eq!(
                views.keys().copied().collect::<Vec<_>>(),
                ["deut", "prot", "trit"]
            );
            for (vi, view) in ["deut", "prot", "trit"].into_iter().enumerate() {
                let want: Vec<Rgb> = sc.mode(mode).iter().map(|x| x.sim[vi]).collect();
                assert_eq!(views[view].len(), 5);
                assert_eq!(views[view], want, "{key} {} {view}", mode.name());
            }
        }
        let json = serde_json::to_value(&chk).unwrap();
        assert_eq!(
            json["scaleViews"]["light"]["deut"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
    }
    let base_check = check_base(&standard(), None).unwrap();
    assert!(base_check.scale_views.is_empty());
    assert!(
        serde_json::to_value(&base_check)
            .unwrap()
            .get("scaleViews")
            .is_none()
    );
}

/// The anchors of the scale snapshot (hues 120, 345 and 0): the order breaks in `prot` (light),
/// and `scaleViews` shows why: the lightness of the simulated colors does not rise there.
#[test]
fn scale_views_show_the_broken_order() {
    let mut g = own_signal();
    for (key, h) in [("error", 120.0), ("warning", 345.0), ("ok", 0.0)] {
        let i = class_index(&g, key);
        (g.classes[i].c, g.classes[i].h) = (0.15, h);
    }
    let chk = check_signal(&g, &standard()).unwrap();
    for f in findings(&chk, "scale.order") {
        let shown = &chk.scale_views[f.mode.unwrap()][f.view];
        let i = f.value as usize;
        assert!(shown[i].oklab()[0] <= shown[i - 1].oklab()[0], "{f:?}");
    }
    assert!(
        findings(&chk, "scale.order")
            .iter()
            .any(|f| f.mode == Some("light") && f.view == "prot")
    );
}

/// Every error of the table names its field; `target` where there is an object to link.
#[test]
fn every_error_names_its_field() {
    let b = || own(standard());
    let g = own_signal;
    let fb = |s: BaseScheme| field(rules::validate_base(&s));
    let fg = |s: SignalScheme| field(rules::validate_signal(&s));
    // builtin_readonly: the first mark of a built-in scheme in the room colors
    let room = |s: BaseScheme| field(rules::validate_room(&Scheme::Base(s), "colors"));
    assert_eq!(
        room(standard()),
        ("colors.builtin_readonly", "builtin".into())
    );
    assert_eq!(
        room(BaseScheme { edition: 2, ..b() }),
        ("colors.builtin_readonly", "edition".into())
    );
    assert_eq!(
        room(BaseScheme {
            supersedes: Some("x".into()),
            ..b()
        }),
        ("colors.builtin_readonly", "supersedes".into())
    );
    assert_eq!(
        room(BaseScheme {
            family: "other".into(),
            ..b()
        }),
        ("colors.builtin_readonly", "family".into())
    );
    assert_eq!(
        fb(BaseScheme {
            key: "Own".into(),
            ..b()
        }),
        ("colors.key", "key".into())
    );
    assert_eq!(
        fb(BaseScheme { length: 5, ..b() }),
        ("colors.length", "length".into())
    );
    let mut s = b();
    s.colors[1].c = 0.50001;
    assert_eq!(fb(s), ("colors.value_range", "colors[1].c".into()));
    let mut s = b();
    s.texts[0].mode = "dim".into();
    assert_eq!(fb(s), ("colors.value_enum", "texts[0].mode".into()));
    assert_eq!(
        fb(BaseScheme {
            color_model: "lab".into(),
            ..b()
        }),
        ("colors.value_enum", "colorModel".into())
    );
    assert_eq!(
        fb(BaseScheme {
            title: String::new(),
            ..b()
        }),
        ("colors.text_length", "title".into())
    );
    let mut s = b();
    s.shade_rules.pop();
    assert_eq!(fb(s), ("colors.rules", "shadeRules".into()));
    let mut s = b();
    s.texts.pop();
    assert_eq!(fb(s), ("colors.texts", "texts".into()));
    let mut s = b();
    let n = s
        .colors
        .iter()
        .position(|c| !c.dark_lock)
        .expect("an unlocked color");
    s.colors[n].dark_lock = true;
    assert_eq!(fb(s), ("colors.lock", format!("colors[{n}]")));
    let mut s = g();
    s.classes.pop();
    assert_eq!(fg(s), ("colors.signal_classes", "classes".into()));
    let mut s = g();
    s.classes[1].icon = s.classes[0].icon.clone();
    let key = s.classes[1].key.clone();
    assert_eq!(
        fg(s),
        (
            "colors.signal_icon_duplicate",
            format!("classes.{key}.icon")
        )
    );
    assert_eq!(
        fb(BaseScheme { format: 2, ..b() }),
        ("colors.format", "format".into())
    );
    // too_large: definition, modules, the entry with the long name
    assert_eq!(
        field(rules::validate_size(64 * 1024 + 1, 0)),
        ("colors.too_large", "definition".into())
    );
    let mut mods: Vec<_> = (0..3).map(|i| module(&format!("m{i}"), Some(i))).collect();
    mods[2].name = "x".repeat(65);
    assert_eq!(
        field(rules::validate_modules(&mods)),
        ("colors.too_large", "modules[2].name".into())
    );
    // in_use: the field of the configuration that names the scheme, the configuration as target
    let t = TenantChoice {
        color_scheme: Some("a".into()),
        allowed: vec!["b".into()],
        signal: Some("s".into()),
        contrast_scheme: Some("c".into()),
    };
    for (id, f) in [
        ("a", "colorScheme"),
        ("b", "allowed[0]"),
        ("s", "signal"),
        ("c", "contrastScheme"),
    ] {
        let e = rules::validate_delete(id, Some(("cfg", &t))).unwrap_err();
        assert_eq!(
            (e.error, e.field.as_deref(), e.target.as_deref()),
            ("colors.in_use", Some(f), Some("cfg"))
        );
    }
    // config_scheme and not_allowed name the field; target where an object is meant
    let kind = |id: &str| if id == "s" { Kind::Signal } else { Kind::Base };
    let config = |t: TenantChoice| {
        let e = rules::check_config(&t, kind).unwrap_err();
        (e.error, e.field, e.target)
    };
    let some = |s: &str| Some(s.to_string());
    let wrong = |f: &str, t: Option<String>| ("colors.config_scheme", some(f), t);
    assert_eq!(
        config(TenantChoice {
            allowed: vec!["b".into(), "s".into()],
            ..t.clone()
        }),
        wrong("allowed[1]", some("s"))
    );
    assert_eq!(
        config(TenantChoice {
            color_scheme: some("s"),
            ..t.clone()
        }),
        wrong("colorScheme", some("s"))
    );
    assert_eq!(
        config(TenantChoice {
            color_scheme: None,
            ..t.clone()
        }),
        wrong("colorScheme", None)
    );
    assert_eq!(
        config(TenantChoice {
            contrast_scheme: some("s"),
            ..t.clone()
        }),
        wrong("contrastScheme", some("s"))
    );
    assert_eq!(
        config(TenantChoice {
            signal: some("a"),
            ..t.clone()
        }),
        wrong("signal", some("a"))
    );
    // the configuration of another module: any base scheme, nothing else
    assert!(rules::check_color_scheme("b", Kind::Base).is_ok());
    for k in [Kind::Signal, Kind::Other] {
        let e = rules::check_color_scheme("s", k).unwrap_err();
        assert_eq!(
            (e.error, e.field, e.target),
            wrong("colorScheme", some("s"))
        );
    }
    let p = PersonChoice {
        scheme: Some("z".into()),
        high_contrast: false,
    };
    let e = rules::check_settings(&p, &t).unwrap_err();
    assert_eq!(
        (e.error, e.field.as_deref(), e.target.as_deref()),
        ("colors.not_allowed", Some("scheme"), Some("a"))
    );
    // without a default scheme the error has no target, and the texts never show one
    let e = rules::check_settings(
        &p,
        &TenantChoice {
            color_scheme: None,
            ..t.clone()
        },
    )
    .unwrap_err();
    assert_eq!((e.error, e.target.as_deref()), ("colors.not_allowed", None));
    // the error serializes field and target as fields of their own, target only where set
    let v =
        serde_json::to_value(rules::validate_delete("a", Some(("cfg", &t))).unwrap_err()).unwrap();
    assert_eq!(v["field"], "colorScheme");
    assert_eq!(v["target"], "cfg");
    assert!(serde_json::to_value(&e).unwrap().get("target").is_none());
}

/// `summary` is read by the same rule on both paths: through serde (a stored scheme) and in a
/// definition (`md_text::content`).
#[test]
fn a_markdown_text_reads_the_same_on_both_paths() {
    #[derive(serde::Deserialize)]
    struct T {
        #[serde(default, with = "crate::model::md_text")]
        summary: Option<String>,
    }
    let cases = [
        serde_json::json!("x"),
        serde_json::json!({ "content": "x" }),
        serde_json::json!({ "content": "x", "format": "MD" }),
        serde_json::json!({ "content": "x", "format": "HTML" }),
        serde_json::json!({ "content": "x", "foo": 1 }),
        serde_json::json!({ "format": "MD" }),
        serde_json::json!(5),
    ];
    for v in cases {
        let by_serde = serde_json::from_value::<T>(serde_json::json!({ "summary": v.clone() }))
            .ok()
            .and_then(|t| t.summary);
        assert_eq!(by_serde, crate::model::md_text::content(&v), "{v}");
    }
    let none = serde_json::from_value::<T>(serde_json::json!({ "summary": null })).unwrap();
    assert_eq!(none.summary, None);
}
