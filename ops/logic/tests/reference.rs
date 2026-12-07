//! Comparison with the reference values in `tests/reference/`: every value of the built-in schemes
//! as computed by the reference implementation. sRGB values must be equal; OKLCH within 0.00001;
//! contrast and ΔE rounded to their output decimals and then equal.
//!
//! All differences of a scheme are collected and reported together.

use std::fs;
use std::path::PathBuf;

use colors_logic::base::{BaseResult, Mode, TextChoice};
use colors_logic::checks::{self, signal_pairs, steps, wheel};
use colors_logic::color::{Rgb, contrast, delta_e};
use colors_logic::model::{Scheme, builtin_family};
use colors_logic::num::round_to;
use colors_logic::{resolve_base, resolve_signal};
use serde_json::Value;

const BASE_FAMILIES: [&str; 5] = ["standard", "office", "contrast", "duet", "vivid"];

fn reference(family: &str) -> Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/reference")
        .join(format!("{family}.json"));
    serde_json::from_str(&fs::read_to_string(&p).expect("reference file")).expect("reference JSON")
}

#[derive(Default)]
struct Diff(Vec<String>);

impl Diff {
    fn hex(&mut self, place: &str, got: Rgb, want: &Value) {
        let w = want.as_str().unwrap_or("?");
        if got.hex() != w {
            self.0.push(format!("{place}: {} != {w}", got.hex()));
        }
    }

    fn num(&mut self, place: &str, got: f64, want: &Value, digits: u32) {
        let w = want.as_f64().unwrap_or(f64::NAN);
        let g = round_to(got, digits);
        if g != w {
            self.0
                .push(format!("{place}: {g} != {w} (unrounded {got})"));
        }
    }

    fn close(&mut self, place: &str, got: f64, want: &Value, tol: f64) {
        let w = want.as_f64().unwrap_or(f64::NAN);
        if (got - w).abs().is_nan() || (got - w).abs() > tol {
            self.0.push(format!("{place}: {got} != {w}"));
        }
    }

    fn lch(&mut self, place: &str, got: [f64; 3], want: &Value) {
        for i in 0..3 {
            self.close(&format!("{place}[{i}]"), got[i], &want[i], 1e-5);
        }
    }

    fn eq<T: PartialEq + std::fmt::Debug>(&mut self, place: &str, got: T, want: T) {
        if got != want {
            self.0.push(format!("{place}: {got:?} != {want:?}"));
        }
    }

    fn report(self, what: &str) {
        if !self.0.is_empty() {
            let shown: Vec<_> = self.0.iter().take(60).cloned().collect();
            panic!("{what}: {} differences\n{}", self.0.len(), shown.join("\n"));
        }
    }
}

fn base(family: &str) -> colors_logic::BaseScheme {
    match builtin_family(family) {
        Some(Scheme::Base(b)) => b,
        _ => panic!("no built-in base scheme {family}"),
    }
}

const SHADES: [&str; 6] = [
    "muchLighter",
    "lighter",
    "slightlyLighter",
    "slightlyDarker",
    "darker",
    "muchDarker",
];
const VIEWS: [&str; 3] = ["deut", "prot", "trit"];

fn compare_values(res: &BaseResult, r: &Value, d: &mut Diff) {
    for mode in Mode::BOTH {
        let m = res.mode(mode);
        let rm = &r["modes"][mode.name()];
        let mn = mode.name();
        d.hex(&format!("{mn} paper"), m.paper, &rm["paper"]);
        let t = &m.texts;
        for (k, v) in [
            ("text", t.text),
            ("inverse", t.inverse),
            ("muted", t.muted),
            ("disabled", t.disabled),
        ] {
            d.hex(&format!("{mn} text.{k}"), v, &rm["text"][k]);
        }
        d.hex(
            &format!("{mn} text.black"),
            t.get(TextChoice::Black),
            &rm["text"]["black"],
        );
        d.hex(
            &format!("{mn} text.white"),
            t.get(TextChoice::White),
            &rm["text"]["white"],
        );
        d.close(
            &format!("{mn} mutedL"),
            round_to(t.muted_l, 5),
            &rm["mutedL"],
            1e-5,
        );
        d.close(
            &format!("{mn} disabledL"),
            round_to(t.disabled_l, 5),
            &rm["disabledL"],
            1e-5,
        );
        let failed: Vec<&str> = rm["ruleFailed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        d.eq(&format!("{mn} ruleFailed"), t.rule_failed.clone(), failed);
        d.num(
            &format!("{mn} textOnPaper"),
            contrast(t.text, m.paper),
            &rm["textOnPaper"],
            2,
        );
        let muted_min = std::iter::once(m.paper)
            .chain(m.colors.iter().map(|c| c.roles.surface))
            .map(|g| contrast(t.muted, g))
            .fold(f64::INFINITY, f64::min);
        d.num(&format!("{mn} mutedMin"), muted_min, &rm["mutedMin"], 2);
        d.num(
            &format!("{mn} disabledOnPaper"),
            contrast(t.disabled, m.paper),
            &rm["disabledOnPaper"],
            2,
        );
        let rc = rm["colors"].as_array().unwrap();
        d.eq(&format!("{mn} length"), m.colors.len(), rc.len());
        for (n, (c, w)) in m.colors.iter().zip(rc).enumerate() {
            let p = |s: &str| format!("{n} {mn} {s}");
            let entry = |d: &mut Diff, name: &str, e: &colors_logic::base::Entry, w: &Value| {
                d.hex(&p(name), e.rgb, &w["srgb"]);
                d.lch(&p(&format!("{name}.oklch")), e.oklch, &w["oklch"]);
                d.lch(
                    &p(&format!("{name}.oklchTarget")),
                    e.target,
                    &w["oklchTarget"],
                );
                d.close(&p(&format!("{name}.clip")), e.clip, &w["clip"], 1e-5);
            };
            entry(d, "base", &c.base, &w["base"]);
            for (i, v) in VIEWS.iter().enumerate() {
                d.hex(&p(&format!("sim.{v}")), c.sim[i], &w["sim"][*v]);
            }
            for (i, s) in SHADES.iter().enumerate() {
                entry(d, s, &c.shades[i], &w["shades"][*s]);
            }
            entry(d, "rowHover", &c.row_hover, &w["rowHover"]);
            let ro = &c.roles;
            for (k, v) in [
                ("surface", ro.surface),
                ("selected", ro.selected),
                ("header", ro.header),
                ("hover", ro.hover),
                ("pressed", ro.pressed),
                ("border", ro.border),
                ("text", ro.text),
                ("rowHover", ro.row_hover),
                ("focus", ro.focus),
            ] {
                d.hex(&p(&format!("roles.{k}")), v, &w["roles"][k]);
            }
            d.eq(
                &p("headerText"),
                if c.header_text_dark { "dark" } else { "light" },
                w["headerText"].as_str().unwrap(),
            );
            for (i, role) in colors_logic::base::FILLED.iter().enumerate() {
                let on = &c.on[i];
                let wo = &w["on"][*role];
                d.eq(
                    &p(&format!("on.{role}")),
                    on.choice.name(),
                    wo["text"].as_str().unwrap(),
                );
                d.num(
                    &p(&format!("on.{role}.contrast")),
                    on.contrast,
                    &wo["contrast"],
                    2,
                );
                d.eq(
                    &p(&format!("on.{role}.ok")),
                    on.ok(),
                    wo["ok"].as_bool().unwrap(),
                );
                match (on.muted_contrast, wo["mutedContrast"].is_null()) {
                    (Some(m), false) => d.num(
                        &p(&format!("on.{role}.mutedContrast")),
                        m,
                        &wo["mutedContrast"],
                        2,
                    ),
                    (None, true) => {}
                    (g, _) => d.0.push(format!(
                        "{}: muted contrast {g:?} != {}",
                        p(role),
                        wo["mutedContrast"]
                    )),
                }
                d.eq(
                    &p(&format!("on.{role}.mutedOn")),
                    on.muted_on,
                    wo["mutedOn"].as_bool().unwrap(),
                );
            }
            d.num(
                &p("moduleTextOnSurface"),
                c.module_text_on_surface,
                &w["moduleTextOnSurface"],
                2,
            );
            d.num(
                &p("moduleTextOnPaper"),
                c.module_text_on_paper,
                &w["moduleTextOnPaper"],
                2,
            );
            let s = &w["surfaces"];
            d.num(
                &p("surfacePaper"),
                delta_e(ro.surface, m.paper),
                &s["surfacePaper"],
                1,
            );
            d.num(
                &p("selectedSurface"),
                delta_e(ro.selected, ro.surface),
                &s["selectedSurface"],
                1,
            );
            d.num(
                &p("borderSurface"),
                contrast(ro.border, ro.surface),
                &s["borderSurface"],
                2,
            );
            d.num(
                &p("headerPaper"),
                contrast(ro.header, m.paper),
                &s["headerPaper"],
                2,
            );
            d.num(
                &p("borderPaper"),
                contrast(ro.border, m.paper),
                &s["borderPaper"],
                2,
            );
        }
    }
    // clipping: same places, same order, same amounts
    let rc = r["clipped"].as_array().unwrap();
    d.eq("clipped count", res.clipped.len(), rc.len());
    for (c, w) in res.clipped.iter().zip(rc) {
        d.eq(
            "clipped where",
            c.place.as_str(),
            w["where"].as_str().unwrap(),
        );
        d.close(
            &format!("{} cTarget", c.place),
            c.c_target,
            &w["cTarget"],
            1e-5,
        );
        d.close(
            &format!("{} cActual", c.place),
            c.c_actual,
            &w["cActual"],
            1e-5,
        );
        d.close(&format!("{} clip", c.place), c.cut, &w["clip"], 1e-5);
    }
}

/// The wheels of the views used by the reference: light, dark, the deficiency views of both modes
/// and the surfaces in light mode.
fn view_wheel(res: &BaseResult, view: &str) -> Vec<Rgb> {
    match view {
        "light" => wheel(&res.light, 0),
        "dark" => wheel(&res.dark, 0),
        "surfaceLight" => res.light.colors.iter().map(|c| c.roles.surface).collect(),
        v => {
            let (cvd, mode) = v.split_once('_').expect("view");
            let i = 1 + VIEWS.iter().position(|x| *x == cvd).expect("cvd view");
            wheel(
                res.mode(if mode == "light" {
                    Mode::Light
                } else {
                    Mode::Dark
                }),
                i,
            )
        }
    }
}

fn compare_checks(res: &BaseResult, r: &Value, d: &mut Diff) {
    let c = &r["checks"];
    let result = checks::check_base(res, None);
    for mode in Mode::BOTH {
        let mn = mode.name();
        let m = res.mode(mode);
        // smallest text contrast over all filled roles and text in module color
        let min = m
            .colors
            .iter()
            .flat_map(|c| {
                c.on.iter()
                    .map(|o| o.contrast)
                    .chain([c.module_text_on_surface, c.module_text_on_paper])
            })
            .fold(f64::INFINITY, f64::min);
        d.num(&format!("textMin {mn}"), min, &c["textMin"][mn], 2);
        let s = &c["surfaces"][mn];
        let fold = |f: &dyn Fn(&colors_logic::base::ModeColor) -> f64| {
            m.colors.iter().map(f).fold(f64::INFINITY, f64::min)
        };
        d.num(
            &format!("surfacePaper {mn}"),
            fold(&|c| delta_e(c.roles.surface, m.paper)),
            &s["surfacePaper"],
            2,
        );
        d.num(
            &format!("selectedSurface {mn}"),
            fold(&|c| delta_e(c.roles.selected, c.roles.surface)),
            &s["selectedSurface"],
            2,
        );
        d.num(
            &format!("borderSurface {mn}"),
            fold(&|c| contrast(c.roles.border, c.roles.surface)),
            &s["borderSurface"],
            2,
        );
    }
    let pure = Mode::BOTH
        .iter()
        .flat_map(|&m| res.mode(m).colors.iter().flat_map(|c| c.on.iter()))
        .filter(|o| matches!(o.choice, TextChoice::Black | TextChoice::White))
        .count();
    d.eq("pureText", pure as u64, c["pureText"].as_u64().unwrap());
    d.eq(
        "text violations",
        result.count(colors_logic::Level::Violation) as u64,
        c["textViolations"].as_u64().unwrap(),
    );
    for (view, want) in c["neighborMean"].as_object().unwrap() {
        let s = steps(&view_wheel(res, view));
        d.num(&format!("neighborMean {view}"), s.mean, want, 1);
        d.num(
            &format!("neighborMax {view}"),
            s.max,
            &c["neighborMax"][view],
            1,
        );
        if view == "light" {
            let at: Vec<usize> = c["neighborMaxAt"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as usize)
                .collect();
            d.eq("neighborMaxAt", s.at.to_vec(), at);
        }
    }
    let grid: Vec<usize> = c["startGrid"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as usize)
        .collect();
    for (view, want) in c["startPairs"].as_object().unwrap() {
        let w = view_wheel(res, view);
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for (i, &a) in grid.iter().enumerate() {
            for &b in &grid[i + 1..] {
                pairs.push((round_to(delta_e(w[a], w[b]), 1), a, b));
            }
        }
        pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        for (k, p) in want.as_array().unwrap().iter().enumerate() {
            let got = pairs[k];
            let wp = (
                p[0].as_f64().unwrap(),
                p[1].as_u64().unwrap() as usize,
                p[2].as_u64().unwrap() as usize,
            );
            d.eq(&format!("startPairs {view} {k}"), got, wp);
        }
    }
    // recommended start sets: smallest ΔE over light, dark and the deficiency views of both modes
    let wheels: Vec<Vec<Rgb>> = [
        "light",
        "dark",
        "deut_light",
        "prot_light",
        "trit_light",
        "deut_dark",
        "prot_dark",
        "trit_dark",
    ]
    .iter()
    .map(|v| view_wheel(res, v))
    .collect();
    for (k, set) in c["startSets"].as_object().unwrap() {
        let starts: Vec<usize> = set["starts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect();
        let mut min = f64::INFINITY;
        for (i, &a) in starts.iter().enumerate() {
            for &b in &starts[i + 1..] {
                min = min.min(checks::pair_distance(&wheels, a, b));
            }
        }
        d.num(&format!("startSets {k}"), min, &set["min"], 1);
    }
}

#[test]
fn base_schemes_match_reference() {
    let mut failures = Vec::new();
    for family in BASE_FAMILIES {
        let r = reference(family);
        let res = resolve_base(&base(family));
        let mut d = Diff::default();
        compare_values(&res, &r, &mut d);
        compare_checks(&res, &r, &mut d);
        if !d.0.is_empty() {
            failures.push(format!(
                "{family}: {} differences\n  {}",
                d.0.len(),
                d.0.iter()
                    .take(40)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n  ")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn signal_scheme_matches_reference() {
    let r = reference("signal-standard");
    let Some(Scheme::Signal(s)) = builtin_family("signal-standard") else {
        panic!("signal-standard")
    };
    let paper = |m: &str| Rgb::parse(r["paper"][m].as_str().unwrap()).unwrap();
    let res = resolve_signal(&s, paper("light"), paper("dark"));
    let mut d = Diff::default();
    let rc = r["classes"].as_array().unwrap();
    d.eq("classes", res.len(), rc.len());
    for (k, w) in res.iter().zip(rc) {
        d.eq("key", k.key.as_str(), w["key"].as_str().unwrap());
        for mode in Mode::BOTH {
            let v = k.mode(mode);
            let wm = &w[mode.name()];
            let p = |s: &str| format!("{} {} {s}", k.key, mode.name());
            d.lch(&p("oklch"), v.oklch, &wm["oklch"]);
            d.hex(&p("color"), v.color, &wm["color"]);
            d.hex(&p("text"), v.text, &wm["text"]);
            d.close(&p("textL"), round_to(v.text_l, 5), &wm["textL"], 1e-5);
            d.eq(
                &p("textFound"),
                v.text_found,
                wm["textFound"].as_bool().unwrap(),
            );
            d.hex(&p("surface"), v.surface, &wm["surface"]);
            d.num(&p("colorOnPaper"), v.color_on_paper, &wm["colorOnPaper"], 2);
            d.num(&p("textOnPaper"), v.text_on_paper, &wm["textOnPaper"], 2);
            d.num(
                &p("textOnSurface"),
                v.text_on_surface,
                &wm["textOnSurface"],
                2,
            );
            for (i, view) in VIEWS.iter().enumerate() {
                d.hex(&p(&format!("sim.{view}")), v.sim[i], &wm["sim"][*view]);
            }
        }
    }
    // nearest pairs and number of pairs below the warning threshold, per view
    let index = |key: &str| res.iter().position(|k| k.key == key).expect("class key");
    for (view, want) in r["nearest"].as_object().unwrap() {
        let (mode, vi) = match view.split_once('_') {
            None => (
                if view == "light" {
                    Mode::Light
                } else {
                    Mode::Dark
                },
                0,
            ),
            Some((cvd, m)) => (
                if m == "light" {
                    Mode::Light
                } else {
                    Mode::Dark
                },
                1 + VIEWS.iter().position(|x| *x == cvd).unwrap(),
            ),
        };
        let pairs = signal_pairs(&res, mode, vi);
        for (k, p) in want.as_array().unwrap().iter().enumerate() {
            // the k-th smallest distance is the same, and the named pair has that distance
            d.num(&format!("nearest {view} {k}"), pairs[k].0, &p[0], 1);
            let (a, b) = (index(p[1].as_str().unwrap()), index(p[2].as_str().unwrap()));
            let col = |i: usize| {
                let v = res[i].mode(mode);
                if vi == 0 { v.color } else { v.sim[vi - 1] }
            };
            d.num(
                &format!("nearest {view} {k} pair"),
                delta_e(col(a), col(b)),
                &p[0],
                1,
            );
        }
        let below = pairs
            .iter()
            .filter(|p| p.0 < colors_logic::signal::SIGNAL_DISTANCE_MIN)
            .count();
        d.eq(
            &format!("belowWarning {view}"),
            below as u64,
            r["belowWarning"][view].as_u64().unwrap(),
        );
    }
    d.report("signal-standard");
}

#[test]
fn builtin_schemes_have_no_violation() {
    let standard = base("standard");
    for family in BASE_FAMILIES {
        let res = colors_logic::check_base(&base(family), None).expect("valid");
        let v: Vec<_> = res
            .findings
            .iter()
            .filter(|f| f.level == colors_logic::Level::Violation)
            .collect();
        assert!(v.is_empty(), "{family}: {v:?}");
        assert_eq!(res.skipped, vec!["modules"]);
    }
    let Some(Scheme::Signal(s)) = builtin_family("signal-standard") else {
        panic!("signal-standard")
    };
    let res = colors_logic::check_signal(&s, &standard).expect("valid");
    assert_eq!(
        res.count(colors_logic::Level::Violation),
        0,
        "{:?}",
        res.findings
    );
    // the smallest text contrasts as in the reference (standard: 4.67 light, 4.59 dark)
    let res = colors_logic::check_base(&standard, None).unwrap();
    assert_eq!(res.summary["text.contrast"].worst, Some(4.59));
}
