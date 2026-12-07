//! Own cases without reference file: clipping, lock, lengths, start numbers, determinism, failing
//! searches, validation errors, cloning and the effective choice.

use crate::checks::{Level, Module};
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

#[test]
fn builtin_data_is_valid() {
    for s in builtin() {
        validate(&s).unwrap_or_else(|e| panic!("{}: {e:?}", s.key()));
        assert!(s.key().ends_with("-1"));
    }
    assert_eq!(builtin().len(), 6);
}

#[test]
fn t05_clipping_is_reported() {
    let mut s = own(standard());
    s.colors[0] = color(0.9, 0.3, 30.0);
    let res = check_base(&s, None).unwrap();
    let clip = res
        .findings
        .iter()
        .find(|f| f.check == "clip.base" && f.place == "0 light base")
        .expect("clip.base");
    assert_eq!(clip.level, Level::Warning);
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
fn t06_lock_replaces_the_dark_rule() {
    let mut s = own(standard());
    s.colors[3].dark_lock = true;
    (s.colors[3].dark_l, s.colors[3].dark_c, s.colors[3].dark_h) =
        (Some(0.5), Some(0.05), Some(200.0));
    let res = resolve_base(&s);
    let e = res.dark.colors[3].base;
    assert_eq!(e.oklch, [0.5, 0.05, 200.0]);
    assert_eq!(
        res.dark.colors[3].base.rgb,
        color::oklch_to_rgb(0.5, 0.05, 200.0).rgb
    );
    let other = res.dark.colors[4].base.oklch[0];
    assert!((other - (0.3 + 0.45 * s.colors[4].l)).abs() < 1e-5);

    let mut g = signal();
    g.classes[0].dark_lock = true;
    (
        g.classes[0].dark_l,
        g.classes[0].dark_c,
        g.classes[0].dark_h,
    ) = (Some(0.75), Some(0.1), Some(140.0));
    let paper = resolve_base(&standard());
    let r = resolve_signal(&g, paper.light.paper, paper.dark.paper);
    assert_eq!(r[0].dark.oklch[0], 0.75);
    assert_eq!(r[0].dark.color, color::oklch_to_rgb(0.75, 0.1, 140.0).rgb);
}

#[test]
fn t07_lengths_and_start_modulo() {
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
    let mods = [
        Module {
            name: "a".into(),
            start: Some(50),
        },
        Module {
            name: "b".into(),
            start: Some(2),
        },
    ];
    let res = check_base(&s, Some(&mods)).unwrap();
    let same = res
        .findings
        .iter()
        .find(|f| f.check == "start.same")
        .expect("50 counts as 2");
    assert_eq!(same.place, "a(2)/b(2)");
}

#[test]
fn t08_deterministic() {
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
fn t09_header_below_text_contrast() {
    // pure black or white always reach 4.58:1, so a header of 4.3:1 is built into the resolved values
    let mut res = resolve_base(&standard());
    res.light.colors[7].on[2].contrast = 4.3;
    let chk = checks::check_base(&res, None);
    let f: Vec<_> = chk
        .findings
        .iter()
        .filter(|f| f.check == "text.contrast")
        .collect();
    assert_eq!(f.len(), 1);
    assert_eq!(
        (f[0].level, f[0].place.as_str(), f[0].value, f[0].mode),
        (Level::Violation, "7 header", 4.3, Some("light"))
    );
    assert_eq!(f[0].text, Some("text"));
    assert_eq!(chk.summary["text.contrast"].worst, Some(4.3));
}

#[test]
fn t10_rule_fails_on_mid_paper() {
    let mut s = own(standard());
    s.paper_light = model::Lch {
        l: 0.45,
        c: 0.0,
        h: 0.0,
    };
    let res = resolve_base(&s);
    let t = &res.light.texts;
    assert_eq!(t.rule_failed, vec!["muted", "disabled"]);
    assert_eq!(t.muted, t.text);
    assert_eq!(t.disabled, t.text);
    let chk = check_base(&s, None).unwrap();
    let f = chk
        .findings
        .iter()
        .find(|f| f.check == "text.muted" && f.place == "rule")
        .unwrap();
    assert_eq!(f.level, Level::Warning);
    assert!(
        chk.findings
            .iter()
            .any(|f| f.check == "text.disabled" && f.place == "rule" && f.level == Level::Note)
    );
    let r = resolve(&s, None).unwrap();
    assert_eq!(r.light.text.rule_failed, vec!["muted", "disabled"]);
}

#[test]
fn t11_signal_text_not_found() {
    let mut g = signal();
    // a mid grey paper on which no darker text reaches 4.55:1 on paper and surface
    let mut b = own(standard());
    b.paper_light = model::Lch {
        l: 0.30,
        c: 0.0,
        h: 0.0,
    };
    g.classes[0].l = 0.25;
    let res = check_signal(&g, &b).unwrap();
    let paper = resolve_base(&b);
    let r = resolve_signal(&g, paper.light.paper, paper.dark.paper);
    assert!(!r[0].light.text_found);
    assert!(res.findings.iter().any(|f| f.check == "signal.text"
        && f.place == "ok search"
        && f.level == Level::Violation));
}

#[test]
fn t12_neighbor_step() {
    // one jump in the normal view: warning
    let mut s = with_length(12);
    s.colors[5] = color(0.95, 0.02, 150.0);
    let res = check_base(&s, None).unwrap();
    assert!(
        res.findings
            .iter()
            .any(|f| f.check == "neighbor.step" && f.view == "normal" && f.level == Level::Warning)
    );
    // deficiency views give notes only
    let notes = res
        .findings
        .iter()
        .filter(|f| f.check == "neighbor.step" && f.view != "normal");
    assert!(notes.clone().all(|f| f.level == Level::Note));
    // the built-in standard wheel has no finding at all
    let res = check_base(&standard(), None).unwrap();
    assert!(res.findings.iter().all(|f| f.check != "neighbor.step"));
    assert!(res.neighbor["light"]["normal"].max <= 12.0);
}

#[test]
fn t13_start_numbers() {
    let s = standard();
    let m = |n: &str, s: Option<i64>| Module {
        name: n.into(),
        start: s,
    };
    let mods = [
        m("a", Some(0)),
        m("b", Some(0)),
        m("c", Some(10)),
        m("d", Some(12)),
        m("e", None),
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
    // distance checks are per mode
    assert!(res.summary.contains_key("cvd.start"));
    let modes: Vec<_> = res
        .findings
        .iter()
        .filter(|f| f.check == "start.distance" || f.check == "cvd.start")
        .filter_map(|f| f.mode)
        .collect();
    assert!(modes.iter().all(|m| *m == "light" || *m == "dark"));
    assert_eq!(res.remark, None);
    let seven: Vec<_> = (0..7).map(|i| m(&format!("m{i}"), Some(i * 3))).collect();
    let res = check_base(&s, Some(&seven)).unwrap();
    assert!(res.remark.is_some());
}

#[test]
fn t14_without_modules() {
    let res = check_base(&standard(), None).unwrap();
    assert_eq!(res.skipped, vec!["modules"]);
    assert!(!res.summary.contains_key("start.same"));
    assert!(res.summary.contains_key("text.contrast") && res.summary.contains_key("neighbor.step"));
}

#[test]
fn t15_row_hover_and_focus() {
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
fn t16_effective_choice() {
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
        rules::newest_edition(&all, "standard").unwrap().key(),
        "standard-1"
    );
}

#[test]
fn t17_validation_errors() {
    let b = || own(standard());
    let g = || {
        let mut s = signal();
        (s.key, s.family, s.builtin, s.edition) = ("sig".into(), "sig".into(), false, 0);
        s
    };
    let vb = |s: BaseScheme| errors(rules::validate_base(&s));
    let vg = |s: SignalScheme| errors(rules::validate_signal(&s));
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
    // key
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
    // length: see t07; value ranges just outside each range
    let mut s = b();
    s.colors[0].l = 1.00001;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = b();
    s.colors[0].c = 0.50001;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = b();
    s.colors[0].h = 360.0;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = b();
    s.shade_rules[0].amount = 1.00001;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = b();
    s.shade_rules[0].chroma = 2.00001;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = b();
    s.dark_rule.cf = -0.00001;
    assert_eq!(vb(s), "colors.value_range");
    let mut s = g();
    s.dark_rule.add = -1.00001;
    assert_eq!(vg(s), "colors.value_range");
    let mut s = g();
    s.dark_rule.min = 0.9;
    assert_eq!(vg(s), "colors.value_range");
    let mut s = g();
    s.surface_light = 1.01;
    assert_eq!(vg(s), "colors.value_range");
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
    // rules
    let mut s = b();
    s.shade_rules.pop();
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
    s.classes[0].group = "pink".into();
    assert_eq!(vg(s), "colors.signal_classes");
    let mut s = g();
    s.classes[1].icon = s.classes[0].icon.clone();
    assert_eq!(vg(s), "colors.signal_icon_duplicate");
    // logo
    assert_eq!(
        errors(rules::validate_logo("image/svg+xml", 10)),
        "colors.logo_type"
    );
    assert_eq!(
        errors(rules::validate_logo("image/png", 256 * 1024 + 1)),
        "colors.logo_size"
    );
    assert_eq!(errors(rules::validate_logo("image/png", 256 * 1024)), "ok");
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
    // format and size
    assert_eq!(vb(BaseScheme { format: 2, ..b() }), "colors.format");
    assert_eq!(
        errors(rules::validate_size(64 * 1024 + 1, 0)),
        "colors.too_large"
    );
    assert_eq!(errors(rules::validate_size(10, 201)), "colors.too_large");
    // every error carries a hint
    let e = rules::validate_base(&BaseScheme {
        key: "Own".into(),
        ..b()
    })
    .unwrap_err();
    assert!(!e.hint.is_empty());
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
    let c = rules::clone_scheme(&src, "id-1", "Our colors", None, &["standard-copy"]);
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
    );
    let Scheme::Signal(s) = &g else { panic!() };
    assert_eq!(
        (s.key.as_str(), s.family.as_str(), s.builtin),
        ("ours", "ours", false)
    );
    assert_eq!(s.classes, signal().classes);
    validate(&g).unwrap();
}
