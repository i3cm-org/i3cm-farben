//! Comparison with the reference values in `tests/reference/`: every value of the built-in schemes
//! as computed by the reference implementation. Both sides are rounded to the output decimals
//! (L and C 5, h 2, contrast 2, ΔE 1, clipping 5) and must then be equal; sRGB values must be
//! equal. The reference is also checked for completeness: every object has exactly the expected
//! keys, so an entry that no comparison reads cannot slip in.
//!
//! All differences of a scheme are collected and reported together. The field `source` of a
//! reference file identifies the run of the reference implementation that wrote it.

use std::fs;
use std::path::PathBuf;

use colors_logic::base::{BaseResult, Clip, Mode, ModeResult, TextChoice};
use colors_logic::checks::{self, Module};
use colors_logic::color::{Rgb, contrast, delta_e};
use colors_logic::model::{Scheme, builtin_family};
use colors_logic::num::{round_to, sum};
use colors_logic::scale::ScaleResult;
use colors_logic::{Level, resolve_base, resolve_scale, resolve_signal};
use serde_json::Value;

const BASE_FAMILIES: [&str; 6] = ["standard", "office", "contrast", "duet", "vivid", "rubric"];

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

    /// `got` rounded to `digits` decimals must equal the reference value exactly.
    fn num(&mut self, place: &str, got: f64, want: &Value, digits: u32) {
        let w = want.as_f64().unwrap_or(f64::NAN);
        let g = round_to(got, digits);
        if g != w {
            self.0
                .push(format!("{place}: {g} != {w} (unrounded {got})"));
        }
    }

    /// L, C and h with 5, 5 and 2 decimals.
    fn lch(&mut self, place: &str, got: [f64; 3], want: &Value) {
        self.len(place, want, 3);
        for (i, digits) in [5, 5, 2].into_iter().enumerate() {
            self.num(&format!("{place}[{i}]"), got[i], &want[i], digits);
        }
    }

    fn eq<T: PartialEq + std::fmt::Debug>(&mut self, place: &str, got: T, want: T) {
        if got != want {
            self.0.push(format!("{place}: {got:?} != {want:?}"));
        }
    }

    /// The object has exactly these keys.
    fn keys(&mut self, place: &str, v: &Value, want: &[&str]) {
        let Some(o) = v.as_object() else {
            self.0.push(format!("{place}: not an object"));
            return;
        };
        let mut got: Vec<&str> = o.keys().map(String::as_str).collect();
        got.sort_unstable();
        let mut want = want.to_vec();
        want.sort_unstable();
        if got != want {
            self.0.push(format!("{place}: keys {got:?} != {want:?}"));
        }
    }

    /// The array has exactly this length.
    fn len(&mut self, place: &str, v: &Value, n: usize) {
        match v.as_array() {
            Some(a) if a.len() == n => {}
            _ => self.0.push(format!("{place}: not an array of {n}")),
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
const ROLES: [&str; 9] = [
    "surface", "selected", "header", "hover", "pressed", "border", "text", "rowHover", "focus",
];
/// The views of the pair tables: both modes, the deficiency views of both modes, the surfaces in
/// light mode.
const PAIR_VIEWS: [&str; 9] = [
    "light",
    "dark",
    "deut_light",
    "prot_light",
    "trit_light",
    "surfaceLight",
    "deut_dark",
    "prot_dark",
    "trit_dark",
];

fn compare_values(res: &BaseResult, r: &Value, d: &mut Diff) {
    d.keys(
        "top",
        r,
        &[
            "source", "family", "key", "length", "modes", "clipped", "checks",
        ],
    );
    d.keys("modes", &r["modes"], &["light", "dark"]);
    for mode in Mode::BOTH {
        let m = res.mode(mode);
        let rm = &r["modes"][mode.name()];
        let mn = mode.name();
        d.keys(
            mn,
            rm,
            &[
                "paper",
                "text",
                "mutedL",
                "disabledL",
                "ruleFailed",
                "textOnPaper",
                "mutedMin",
                "disabledOnPaper",
                "colors",
            ],
        );
        d.hex(&format!("{mn} paper"), m.paper, &rm["paper"]);
        let t = &m.texts;
        d.keys(
            &format!("{mn} text"),
            &rm["text"],
            &["text", "inverse", "muted", "disabled", "black", "white"],
        );
        for (k, v) in [
            ("text", t.text),
            ("inverse", t.inverse),
            ("muted", t.muted),
            ("disabled", t.disabled),
            ("black", t.get(TextChoice::Black)),
            ("white", t.get(TextChoice::White)),
        ] {
            d.hex(&format!("{mn} text.{k}"), v, &rm["text"][k]);
        }
        d.num(&format!("{mn} mutedL"), t.muted_l, &rm["mutedL"], 5);
        d.num(
            &format!("{mn} disabledL"),
            t.disabled_l,
            &rm["disabledL"],
            5,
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
            d.keys(
                &p("entry"),
                w,
                &[
                    "n",
                    "base",
                    "sim",
                    "shades",
                    "rowHover",
                    "roles",
                    "headerText",
                    "on",
                    "moduleTextOnSurface",
                    "moduleTextOnPaper",
                    "surfaces",
                ],
            );
            d.eq(&p("n"), n as u64, w["n"].as_u64().unwrap_or(u64::MAX));
            let entry = |d: &mut Diff, name: &str, e: &colors_logic::base::Entry, w: &Value| {
                d.keys(&p(name), w, &["oklch", "oklchTarget", "srgb", "clip"]);
                d.hex(&p(name), e.rgb, &w["srgb"]);
                d.lch(&p(&format!("{name}.oklch")), e.oklch, &w["oklch"]);
                d.lch(
                    &p(&format!("{name}.oklchTarget")),
                    e.target,
                    &w["oklchTarget"],
                );
                d.num(&p(&format!("{name}.clip")), e.clip, &w["clip"], 5);
            };
            entry(d, "base", &c.base, &w["base"]);
            d.keys(&p("sim"), &w["sim"], &VIEWS);
            for (i, v) in VIEWS.iter().enumerate() {
                d.hex(&p(&format!("sim.{v}")), c.sim[i], &w["sim"][*v]);
            }
            d.keys(&p("shades"), &w["shades"], &SHADES);
            for (i, s) in SHADES.iter().enumerate() {
                entry(d, s, &c.shades[i], &w["shades"][*s]);
            }
            entry(d, "rowHover", &c.row_hover, &w["rowHover"]);
            let ro = &c.roles;
            d.keys(&p("roles"), &w["roles"], &ROLES);
            for (k, v) in ROLES.iter().zip([
                ro.surface,
                ro.selected,
                ro.header,
                ro.hover,
                ro.pressed,
                ro.border,
                ro.text,
                ro.row_hover,
                ro.focus,
            ]) {
                d.hex(&p(&format!("roles.{k}")), v, &w["roles"][*k]);
            }
            d.eq(
                &p("headerText"),
                if c.header_text_dark { "dark" } else { "light" },
                w["headerText"].as_str().unwrap_or("?"),
            );
            d.keys(&p("on"), &w["on"], &colors_logic::base::FILLED);
            for (i, role) in colors_logic::base::FILLED.iter().enumerate() {
                let on = &c.on[i];
                let wo = &w["on"][*role];
                d.keys(
                    &p(&format!("on.{role}")),
                    wo,
                    &["text", "contrast", "ok", "mutedContrast", "mutedOn"],
                );
                d.eq(
                    &p(&format!("on.{role}")),
                    on.choice.name(),
                    wo["text"].as_str().unwrap_or("?"),
                );
                d.num(
                    &p(&format!("on.{role}.contrast")),
                    on.contrast,
                    &wo["contrast"],
                    2,
                );
                d.eq(&p(&format!("on.{role}.ok")), on.ok(), wo["ok"] == true);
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
                    wo["mutedOn"] == true,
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
            d.keys(
                &p("surfaces"),
                s,
                &[
                    "surfacePaper",
                    "selectedSurface",
                    "borderSurface",
                    "headerPaper",
                    "borderPaper",
                ],
            );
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
    compare_clips(&res.clipped, &r["clipped"], d);
}

/// Clipping: same places, same order, same amounts.
fn compare_clips(clipped: &[Clip], want: &Value, d: &mut Diff) {
    let rc = want.as_array().unwrap();
    d.eq("clipped count", clipped.len(), rc.len());
    for (c, w) in clipped.iter().zip(rc) {
        d.keys(&c.place, w, &["where", "cTarget", "cActual", "clip"]);
        d.eq(
            "clipped where",
            c.place.as_str(),
            w["where"].as_str().unwrap_or("?"),
        );
        d.num(
            &format!("{} cTarget", c.place),
            c.c_target,
            &w["cTarget"],
            5,
        );
        d.num(
            &format!("{} cActual", c.place),
            c.c_actual,
            &w["cActual"],
            5,
        );
        d.num(&format!("{} clip", c.place), c.cut, &w["clip"], 5);
    }
}

/// The base colors of one mode in one view (0 normal, then the deficiency views).
fn wheel(m: &ModeResult, view: usize) -> Vec<Rgb> {
    m.colors
        .iter()
        .map(|c| {
            if view == 0 {
                c.base.rgb
            } else {
                c.sim[view - 1]
            }
        })
        .collect()
}

/// Mean and largest ΔE between neighbors, last to 0 included; the first largest step wins.
fn steps(colors: &[Rgb]) -> (f64, f64, [usize; 2]) {
    let n = colors.len();
    let d: Vec<f64> = (0..n)
        .map(|i| delta_e(colors[i], colors[(i + 1) % n]))
        .collect();
    let mut at = 0;
    for i in 1..n {
        if d[i] > d[at] {
            at = i;
        }
    }
    (sum(d.iter().copied()) / n as f64, d[at], [at, (at + 1) % n])
}

/// Smallest ΔE between two numbers over the given wheels.
fn pair_distance(wheels: &[Vec<Rgb>], a: usize, b: usize) -> f64 {
    wheels
        .iter()
        .map(|w| delta_e(w[a], w[b]))
        .fold(f64::INFINITY, f64::min)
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

fn numbers(v: &Value) -> Vec<usize> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as usize)
        .collect()
}

/// All pairs of a set of start numbers in every view, rounded to one decimal and sorted, against
/// the reference.
fn compare_pairs(res: &BaseResult, place: &str, starts: &[usize], want: &Value, d: &mut Diff) {
    d.keys(place, want, &PAIR_VIEWS);
    for view in PAIR_VIEWS {
        let w = view_wheel(res, view);
        let mut pairs: Vec<(f64, u64, u64)> = Vec::new();
        for (i, &a) in starts.iter().enumerate() {
            for &b in &starts[i + 1..] {
                pairs.push((round_to(delta_e(w[a], w[b]), 1), a as u64, b as u64));
            }
        }
        pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        let wanted: Vec<(f64, u64, u64)> = want[view]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|p| {
                        (
                            p[0].as_f64().unwrap_or(f64::NAN),
                            p[1].as_u64().unwrap_or(u64::MAX),
                            p[2].as_u64().unwrap_or(u64::MAX),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        d.eq(&format!("{place} {view}"), pairs, wanted);
    }
}

/// The findings of start.distance and cvd.start for a set of start numbers: per pair at most one,
/// with the level, mode, view and value of the reference.
fn compare_start_findings(
    res: &BaseResult,
    place: &str,
    starts: &[usize],
    want: &Value,
    d: &mut Diff,
) {
    let mods: Vec<Module> = starts
        .iter()
        .map(|&s| Module {
            name: format!("m{s}"),
            start: Some(s as i64),
        })
        .collect();
    let result = checks::check_base(res, Some(&mods));
    let n = starts.len();
    d.len(place, want, n * (n - 1) / 2);
    for (k, w) in want.as_array().into_iter().flatten().enumerate() {
        d.keys(
            &format!("{place} {k}"),
            w,
            &["a", "b", "start.distance", "cvd.start"],
        );
        let (a, b) = (w["a"].as_u64().unwrap_or(0), w["b"].as_u64().unwrap_or(0));
        let pair = format!("m{a}({a})/m{b}({b})");
        for check in ["start.distance", "cvd.start"] {
            let wc = &w[check];
            d.keys(
                &format!("{place} {pair} {check}"),
                wc,
                &["value", "mode", "view", "level"],
            );
            let got: Vec<_> = result
                .findings
                .iter()
                .filter(|f| f.check == check && f.place == pair)
                .collect();
            let p = format!("{place} {pair} {check}");
            match wc["level"].as_str() {
                None => d.eq(&format!("{p} count"), got.len(), 0),
                Some(level) => {
                    d.eq(&format!("{p} count"), got.len(), 1);
                    if let Some(f) = got.first() {
                        let lv = match f.level {
                            Level::Violation => "violation",
                            Level::Warning => "warning",
                            Level::Note => "note",
                        };
                        d.eq(&format!("{p} level"), lv, level);
                        d.eq(&format!("{p} mode"), f.mode, wc["mode"].as_str());
                        d.eq(&format!("{p} view"), Some(f.view), wc["view"].as_str());
                        d.num(&format!("{p} value"), f.value, &wc["value"], 1);
                    }
                }
            }
        }
    }
}

fn compare_checks(res: &BaseResult, r: &Value, d: &mut Diff) {
    let c = &r["checks"];
    d.keys(
        "checks",
        c,
        &[
            "textMin",
            "textViolations",
            "mutedCheck",
            "surfaces",
            "surfaceFindings",
            "pureText",
            "neighborMean",
            "neighborMax",
            "neighborMaxAt",
            "startGrid",
            "startPairs",
            "startSets",
        ],
    );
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
        d.keys(
            &format!("surfaces {mn}"),
            s,
            &["surfacePaper", "selectedSurface", "borderSurface"],
        );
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
        // text.muted: smallest contrast and violations on paper and the roles with mutedOn
        let w = &c["mutedCheck"][mn];
        d.keys(
            &format!("mutedCheck {mn}"),
            w,
            &["min", "violations", "ruleFailed"],
        );
        let muted: Vec<_> = result
            .findings
            .iter()
            .filter(|f| f.check == "text.muted" && f.mode == Some(mn))
            .collect();
        let failed = muted.iter().any(|f| f.place == "rule");
        d.eq(
            &format!("mutedCheck {mn} ruleFailed"),
            Some(failed),
            w["ruleFailed"].as_bool(),
        );
        d.eq(
            &format!("mutedCheck {mn} violations"),
            muted.iter().filter(|f| f.level == Level::Violation).count() as u64,
            w["violations"].as_u64().unwrap_or(u64::MAX),
        );
        if !failed {
            let worst = result.summary["text.muted"]
                .worst
                .iter()
                .find(|x| x.mode == Some(mn) && x.view == "normal")
                .map_or(f64::NAN, |x| x.value);
            d.num(&format!("mutedCheck {mn} min"), worst, &w["min"], 2);
        }
        // the views of the check result are the deficiency views of the reference
        for (i, v) in VIEWS.iter().enumerate() {
            let want: Vec<Rgb> = m.colors.iter().map(|c| c.sim[i]).collect();
            d.eq(&format!("views {mn} {v}"), &result.views[mn][*v], &want);
        }
    }
    let pure = Mode::BOTH
        .iter()
        .flat_map(|&m| res.mode(m).colors.iter().flat_map(|c| c.on.iter()))
        .filter(|o| matches!(o.choice, TextChoice::Black | TextChoice::White))
        .count();
    d.eq("pureText", pure as u64, c["pureText"].as_u64().unwrap_or(0));
    d.eq(
        "text violations",
        result.count(Level::Violation) as u64,
        c["textViolations"].as_u64().unwrap_or(u64::MAX),
    );
    d.eq(
        "surface findings",
        ["surface.paper", "surface.selected", "border.contrast"]
            .iter()
            .map(|k| result.findings.iter().filter(|f| f.check == *k).count())
            .sum::<usize>() as u64,
        c["surfaceFindings"].as_u64().unwrap_or(u64::MAX),
    );
    d.keys("neighborMean", &c["neighborMean"], &PAIR_VIEWS);
    d.keys("neighborMax", &c["neighborMax"], &PAIR_VIEWS);
    for view in PAIR_VIEWS {
        let (mean, max, at) = steps(&view_wheel(res, view));
        d.num(
            &format!("neighborMean {view}"),
            mean,
            &c["neighborMean"][view],
            1,
        );
        d.num(
            &format!("neighborMax {view}"),
            max,
            &c["neighborMax"][view],
            1,
        );
        if view == "light" {
            d.eq("neighborMaxAt", at.to_vec(), numbers(&c["neighborMaxAt"]));
        }
    }
    // the grid 0, 4, … 20: all pairs in every view
    let grid = numbers(&c["startGrid"]);
    d.eq(
        "startGrid",
        grid.clone(),
        (0..24).step_by(4).collect::<Vec<_>>(),
    );
    compare_pairs(res, "startPairs", &grid, &c["startPairs"], d);
    // the recommended sets: smallest ΔE over light, dark and the deficiency views of both modes,
    // all pairs, and the finding per pair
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
    d.keys("startSets", &c["startSets"], &["4", "5", "6", "8"]);
    for (k, set) in c["startSets"].as_object().into_iter().flatten() {
        d.keys(
            &format!("startSets {k}"),
            set,
            &["starts", "min", "pairs", "findings"],
        );
        let starts = numbers(&set["starts"]);
        d.eq(
            &format!("startSets {k} size"),
            starts.len().to_string(),
            k.clone(),
        );
        let mut min = f64::INFINITY;
        for (i, &a) in starts.iter().enumerate() {
            for &b in &starts[i + 1..] {
                min = min.min(pair_distance(&wheels, a, b));
            }
        }
        d.num(&format!("startSets {k}"), min, &set["min"], 1);
        compare_pairs(
            res,
            &format!("startSets {k} pairs"),
            &starts,
            &set["pairs"],
            d,
        );
        compare_start_findings(
            res,
            &format!("startSets {k} findings"),
            &starts,
            &set["findings"],
            d,
        );
    }
}

#[test]
fn base_schemes_match_reference() {
    let mut failures = Vec::new();
    for family in BASE_FAMILIES {
        let r = reference(family);
        let b = base(family);
        let res = resolve_base(&b).expect("valid");
        let mut d = Diff::default();
        d.eq("family", family, r["family"].as_str().unwrap_or("?"));
        d.eq("key", b.key.as_str(), r["key"].as_str().unwrap_or("?"));
        d.eq("length", b.length as u64, r["length"].as_u64().unwrap_or(0));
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

/// The recommended set for six modules is the start numbers of the required modules.
#[test]
fn recommended_sets() {
    let r = reference("standard");
    let sets = &r["checks"]["startSets"];
    let starts = |k: &str| numbers(&sets[k]["starts"]);
    assert_eq!(starts("4"), [6, 13, 17, 23]);
    assert_eq!(starts("5"), [1, 4, 11, 16, 21]);
    assert_eq!(starts("6"), [1, 4, 9, 12, 17, 22]);
    assert_eq!(starts("8"), [2, 5, 8, 11, 14, 17, 20, 23]);
}

#[test]
fn signal_scheme_matches_reference() {
    let r = reference("signal-standard");
    let Some(Scheme::Signal(s)) = builtin_family("signal-standard") else {
        panic!("signal-standard")
    };
    let mut d = Diff::default();
    d.keys(
        "top",
        &r,
        &[
            "source",
            "family",
            "key",
            "paper",
            "warning",
            "classes",
            "nearest",
            "belowWarning",
            "clipped",
            "scale",
        ],
    );
    d.eq("key", s.key.as_str(), r["key"].as_str().unwrap_or("?"));
    d.num(
        "warning",
        colors_logic::signal::SIGNAL_DISTANCE_MIN,
        &r["warning"],
        1,
    );
    d.keys("paper", &r["paper"], &["light", "dark"]);
    // the papers of the reference are the papers of the standard scheme
    let standard = resolve_base(&base("standard")).expect("valid");
    d.hex("paper light", standard.light.paper, &r["paper"]["light"]);
    d.hex("paper dark", standard.dark.paper, &r["paper"]["dark"]);
    let paper = |m: &str| Rgb::parse(r["paper"][m].as_str().unwrap()).unwrap();
    let res = resolve_signal(&s, paper("light"), paper("dark")).expect("valid");
    let rc = r["classes"].as_array().unwrap();
    d.eq("classes", res.len(), rc.len());
    for (k, w) in res.iter().zip(rc) {
        d.keys(&k.key, w, &["key", "light", "dark"]);
        d.eq("key", k.key.as_str(), w["key"].as_str().unwrap_or("?"));
        for mode in Mode::BOTH {
            let v = k.mode(mode);
            let wm = &w[mode.name()];
            let p = |s: &str| format!("{} {} {s}", k.key, mode.name());
            d.keys(
                &p("value"),
                wm,
                &[
                    "oklch",
                    "color",
                    "text",
                    "textL",
                    "textFound",
                    "surface",
                    "colorOnPaper",
                    "textOnPaper",
                    "textOnSurface",
                    "sim",
                ],
            );
            d.lch(&p("oklch"), v.oklch, &wm["oklch"]);
            d.hex(&p("color"), v.color, &wm["color"]);
            d.hex(&p("text"), v.text, &wm["text"]);
            d.num(&p("textL"), v.text_l, &wm["textL"], 5);
            d.eq(&p("textFound"), v.text_found, wm["textFound"] == true);
            d.hex(&p("surface"), v.surface, &wm["surface"]);
            d.num(&p("colorOnPaper"), v.color_on_paper, &wm["colorOnPaper"], 2);
            d.num(&p("textOnPaper"), v.text_on_paper, &wm["textOnPaper"], 2);
            d.num(
                &p("textOnSurface"),
                v.text_on_surface,
                &wm["textOnSurface"],
                2,
            );
            d.keys(&p("sim"), &wm["sim"], &VIEWS);
            for (i, view) in VIEWS.iter().enumerate() {
                d.hex(&p(&format!("sim.{view}")), v.sim[i], &wm["sim"][*view]);
            }
        }
    }
    // clipping of the signal colors, per class light before dark
    compare_clips(
        &colors_logic::signal::signal_clips(&res),
        &r["clipped"],
        &mut d,
    );
    // the views of the check result are the deficiency views of the reference
    let scale = resolve_scale(&s, paper("light"), paper("dark")).expect("valid");
    compare_scale(&scale, &r["scale"], &mut d);
    let chk = checks::check_signal(&res, &scale);
    for mode in Mode::BOTH {
        for (i, view) in VIEWS.iter().enumerate() {
            let want: Vec<Rgb> = res.iter().map(|k| k.mode(mode).sim[i]).collect();
            d.eq(
                &format!("views {} {view}", mode.name()),
                &chk.views[mode.name()][*view],
                &want,
            );
        }
    }
    // nearest pairs and number of pairs below the warning threshold, per view
    let index = |key: &str| res.iter().position(|k| k.key == key).expect("class key");
    let sig_views = [
        "light",
        "dark",
        "deut_light",
        "prot_light",
        "trit_light",
        "deut_dark",
        "prot_dark",
        "trit_dark",
    ];
    d.keys("nearest", &r["nearest"], &sig_views);
    d.keys("belowWarning", &r["belowWarning"], &sig_views);
    for view in sig_views {
        let want = &r["nearest"][view];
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
        let col = |i: usize| {
            let v = res[i].mode(mode);
            if vi == 0 { v.color } else { v.sim[vi - 1] }
        };
        // all pairs, sorted by distance, then by index
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for i in 0..res.len() {
            for j in i + 1..res.len() {
                pairs.push((delta_e(col(i), col(j)), i, j));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        for (k, p) in want.as_array().into_iter().flatten().enumerate() {
            // the k-th smallest distance is the same, and the named pair has that distance
            d.num(&format!("nearest {view} {k}"), pairs[k].0, &p[0], 1);
            let (a, b) = (index(p[1].as_str().unwrap()), index(p[2].as_str().unwrap()));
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
            r["belowWarning"][view].as_u64().unwrap_or(u64::MAX),
        );
    }
    d.report("signal-standard");
}

/// The red–yellow–green scale: every step of both modes, its clippings, the steps between
/// neighbors and the lightness per mode and view.
fn compare_scale(sc: &ScaleResult, r: &Value, d: &mut Diff) {
    d.keys("scale", r, &["steps", "clipped", "neighbor", "lightness"]);
    for key in ["steps", "neighbor", "lightness"] {
        d.keys(&format!("scale {key}"), &r[key], &["light", "dark"]);
    }
    for mode in Mode::BOTH {
        let mn = mode.name();
        let steps = sc.mode(mode);
        let want = &r["steps"][mn];
        d.len(&format!("scale {mn}"), want, steps.len());
        for (i, (x, w)) in steps
            .iter()
            .zip(want.as_array().into_iter().flatten())
            .enumerate()
        {
            let p = |s: &str| format!("scale {mn} {i} {s}");
            d.keys(
                &p("step"),
                w,
                &[
                    "oklch",
                    "oklchTarget",
                    "color",
                    "on",
                    "onContrast",
                    "surface",
                    "colorOnPaper",
                    "colorOnSurface",
                    "clip",
                    "sim",
                ],
            );
            d.lch(&p("oklch"), x.oklch, &w["oklch"]);
            d.lch(&p("oklchTarget"), x.target, &w["oklchTarget"]);
            d.hex(&p("color"), x.color, &w["color"]);
            d.eq(&p("on"), x.on.name(), w["on"].as_str().unwrap_or("?"));
            d.num(&p("onContrast"), x.on_contrast, &w["onContrast"], 2);
            d.hex(&p("surface"), x.surface, &w["surface"]);
            d.num(&p("colorOnPaper"), x.color_on_paper, &w["colorOnPaper"], 2);
            d.num(
                &p("colorOnSurface"),
                x.color_on_surface,
                &w["colorOnSurface"],
                2,
            );
            let clip = x.clip.as_ref().map_or(0.0, |c| c.cut);
            d.num(&p("clip"), clip, &w["clip"], 5);
            d.keys(&p("sim"), &w["sim"], &VIEWS);
            for (k, view) in VIEWS.iter().enumerate() {
                d.hex(&p(&format!("sim.{view}")), x.sim[k], &w["sim"][*view]);
            }
        }
        let all_views = ["normal", "deut", "prot", "trit"];
        d.keys(
            &format!("scale neighbor {mn}"),
            &r["neighbor"][mn],
            &all_views,
        );
        d.keys(
            &format!("scale lightness {mn}"),
            &r["lightness"][mn],
            &all_views,
        );
        for (vi, view) in all_views.into_iter().enumerate() {
            let shown: Vec<Rgb> = steps.iter().map(|x| x.view(vi)).collect();
            let wn = &r["neighbor"][mn][view];
            d.len(&format!("scale neighbor {mn} {view}"), wn, shown.len() - 1);
            for i in 1..shown.len() {
                d.num(
                    &format!("scale neighbor {mn} {view} {i}"),
                    delta_e(shown[i - 1], shown[i]),
                    &wn[i - 1],
                    1,
                );
            }
            let wl = &r["lightness"][mn][view];
            d.len(&format!("scale lightness {mn} {view}"), wl, shown.len());
            for (i, c) in shown.iter().enumerate() {
                d.num(
                    &format!("scale lightness {mn} {view} {i}"),
                    c.oklab()[0],
                    &wl[i],
                    5,
                );
            }
        }
    }
    // light before dark, each from step 0 to 4
    compare_clips(&colors_logic::scale::scale_clips(sc), &r["clipped"], d);
}

/// The checks of the scale for the built-in signal scheme on the built-in papers: no finding but
/// five clippings as notes; the smallest values as in the reference.
#[test]
fn scale_checks_of_the_builtin_scheme() {
    let Some(Scheme::Signal(s)) = builtin_family("signal-standard") else {
        panic!("signal-standard")
    };
    let r = reference("signal-standard");
    for family in BASE_FAMILIES {
        let chk = colors_logic::check_signal(&s, &base(family)).expect("valid");
        for check in ["scale.color", "scale.step", "scale.order"] {
            let f: Vec<_> = chk.findings.iter().filter(|f| f.check == check).collect();
            assert!(f.is_empty(), "{family} {check}: {f:?}");
            assert!(chk.summary.contains_key(check), "{family} {check}");
        }
        let clips: Vec<_> = chk
            .findings
            .iter()
            .filter(|f| f.check == "clip.scale")
            .map(|f| (f.place.as_str(), f.level, f.value))
            .collect();
        let want: Vec<_> = r["scale"]["clipped"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c["where"].as_str().unwrap(),
                    Level::Note,
                    c["clip"].as_f64().unwrap(),
                )
            })
            .collect();
        assert_eq!(clips, want, "{family}");
        // the smallest step per mode and view is the smallest of the reference
        let worst = &chk.summary["scale.step"].worst;
        assert_eq!(worst.len(), 8, "{family}");
        for w in worst {
            let m = w.mode.unwrap();
            let least = r["scale"]["neighbor"][m][w.view]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .fold(f64::INFINITY, f64::min);
            assert_eq!(w.value, least, "{family} {m} {}", w.view);
        }
    }
}

#[test]
fn builtin_schemes_have_no_violation() {
    let standard = base("standard");
    for family in BASE_FAMILIES {
        let res = colors_logic::check_base(&base(family), None).expect("valid");
        let v: Vec<_> = res
            .findings
            .iter()
            .filter(|f| f.level == Level::Violation)
            .collect();
        assert!(v.is_empty(), "{family}: {v:?}");
        assert_eq!(res.skipped, vec!["modules"]);
    }
    let Some(Scheme::Signal(s)) = builtin_family("signal-standard") else {
        panic!("signal-standard")
    };
    let res = colors_logic::check_signal(&s, &standard).expect("valid");
    assert_eq!(res.count(Level::Violation), 0, "{:?}", res.findings);
    // the smallest text contrasts as in the reference (standard: 4.67 light, 4.59 dark)
    let res = colors_logic::check_base(&standard, None).unwrap();
    assert_eq!(res.worst("text.contrast"), Some(4.59));
}
