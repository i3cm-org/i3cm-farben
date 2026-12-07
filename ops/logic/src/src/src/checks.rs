//! Checks as live views: findings with level, computed from the resolved values and, for start
//! numbers, from the modules passed in. Nothing is stored and nothing blocks a save.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::base::{BaseResult, DISABLED_MIN, FILLED, Mode, ModeResult, TEXT_MIN, TextChoice};
use crate::color::{Rgb, contrast, delta_e};
use crate::num::{round_to, sum};
use crate::signal::{SIGNAL_COLOR_MIN, SIGNAL_DISTANCE_MIN, SignalResult};

pub const SURFACE_PAPER_MIN: f64 = 2.0;
pub const SELECTED_SURFACE_MIN: f64 = 5.0;
pub const BORDER_MIN: f64 = 3.0;
pub const NEIGHBOR_MAX: f64 = 12.0;
pub const START_NEAR_MIN: usize = 3;
pub const START_WARNING: f64 = 3.0;
pub const START_NOTE: f64 = 7.0;
/// With more active modules than this, color alone may no longer tell them apart.
pub const MODULES_BY_COLOR: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Violation,
    Warning,
    Note,
}

/// The views of a color: normal and the three color vision deficiencies.
pub const VIEWS: [&str; 4] = ["normal", "deut", "prot", "trit"];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    pub check: &'static str,
    pub level: Level,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<&'static str>,
    pub view: &'static str,
    #[serde(rename = "where")]
    pub place: String,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    /// the text color that applies (text checks)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<&'static str>,
}

/// Per check: the worst value and the number of findings per level.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worst: Option<f64>,
    pub violation: usize,
    pub warning: usize,
    pub note: usize,
}

/// Mean and largest step around the wheel in one mode and view.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Steps {
    pub mean: f64,
    pub max: f64,
    /// the numbers of the largest step
    pub at: [usize; 2],
}

/// An installed module with its start number (`None`: the module names none).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Module {
    pub name: String,
    pub start: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CheckResult {
    pub calc: u32,
    pub findings: Vec<Finding>,
    pub summary: BTreeMap<&'static str, Summary>,
    /// mode → view → steps around the wheel (base schemes)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub neighbor: BTreeMap<&'static str, BTreeMap<&'static str, Steps>>,
    /// modules without a start number, excluded from the start-number checks
    #[serde(
        rename = "modulesWithoutStart",
        skip_serializing_if = "Option::is_none"
    )]
    pub modules_without_start: Option<usize>,
    /// sentence for more than six active modules
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remark: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<&'static str>,
}

/// Whether a lower value or a higher value is worse.
#[derive(Clone, Copy)]
enum Worse {
    Lower,
    Higher,
}

impl CheckResult {
    fn observe(&mut self, check: &'static str, value: f64, worse: Worse) {
        let s = self.summary.entry(check).or_default();
        s.worst = Some(match (s.worst, worse) {
            (None, _) => value,
            (Some(w), Worse::Lower) => w.min(value),
            (Some(w), Worse::Higher) => w.max(value),
        });
    }

    fn touch(&mut self, check: &'static str) {
        self.summary.entry(check).or_default();
    }

    fn add(&mut self, f: Finding) {
        let s = self.summary.entry(f.check).or_default();
        match f.level {
            Level::Violation => s.violation += 1,
            Level::Warning => s.warning += 1,
            Level::Note => s.note += 1,
        }
        self.findings.push(f);
    }

    fn finish(mut self) -> Self {
        // rounded worst values, as given in findings
        for (check, s) in self.summary.iter_mut() {
            if let Some(w) = s.worst {
                s.worst = Some(round_to(w, digits(check)));
            }
        }
        self
    }

    /// Number of findings of a level.
    pub fn count(&self, level: Level) -> usize {
        self.findings.iter().filter(|f| f.level == level).count()
    }
}

/// Output decimals of a check's value: contrast 2, ΔE 1, clipping 5, start distance 0.
fn digits(check: &str) -> u32 {
    match check {
        "surface.paper" | "surface.selected" | "neighbor.step" | "start.distance" | "cvd.start"
        | "signal.distance" | "signal.cvd" => 1,
        "clip.base" | "clip.shade" => 5,
        "start.near" | "start.same" => 0,
        _ => 2,
    }
}

#[allow(clippy::too_many_arguments)]
fn finding(
    check: &'static str,
    level: Level,
    mode: Option<Mode>,
    view: &'static str,
    place: String,
    value: f64,
    limit: Option<f64>,
    text: Option<&'static str>,
) -> Finding {
    Finding {
        check,
        level,
        mode: mode.map(Mode::name),
        view,
        place,
        value: round_to(value, digits(check)),
        limit,
        text,
    }
}

/// The base colors of a mode in a view (0 normal, 1 deut, 2 prot, 3 trit).
pub fn wheel(m: &ModeResult, view: usize) -> Vec<Rgb> {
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

/// Mean and largest ΔE between neighbors, including last to 0.
pub fn steps(colors: &[Rgb]) -> Steps {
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
    Steps {
        mean: sum(d.iter().copied()) / n as f64,
        max: d[at],
        at: [at, (at + 1) % n],
    }
}

/// Smallest ΔE between two numbers over the given wheels.
pub fn pair_distance(wheels: &[Vec<Rgb>], a: usize, b: usize) -> f64 {
    wheels
        .iter()
        .map(|w| delta_e(w[a], w[b]))
        .fold(f64::INFINITY, f64::min)
}

fn circular(a: usize, b: usize, len: usize) -> usize {
    let d = a.abs_diff(b) % len;
    d.min(len - d)
}

/// Checks a resolved base scheme. `modules: None` skips the start-number checks.
pub fn check_base(res: &BaseResult, modules: Option<&[Module]>) -> CheckResult {
    let mut r = CheckResult {
        calc: crate::model::CALC,
        ..Default::default()
    };
    let len = res.light.colors.len();
    for m in [&res.light, &res.dark] {
        let mode = Some(m.mode);
        let paper = m.paper;
        let t = &m.texts;
        r.touch("text.contrast");
        for (n, c) in m.colors.iter().enumerate() {
            for (i, on) in c.on.iter().enumerate() {
                r.observe("text.contrast", on.contrast, Worse::Lower);
                if on.contrast < TEXT_MIN {
                    r.add(finding(
                        "text.contrast",
                        Level::Violation,
                        mode,
                        "normal",
                        format!("{n} {}", FILLED[i]),
                        on.contrast,
                        Some(TEXT_MIN),
                        Some(on.choice.name()),
                    ));
                }
            }
            for (place, v) in [
                ("text/surface", c.module_text_on_surface),
                ("text/paper", c.module_text_on_paper),
            ] {
                r.observe("text.contrast", v, Worse::Lower);
                if v < TEXT_MIN {
                    r.add(finding(
                        "text.contrast",
                        Level::Violation,
                        mode,
                        "normal",
                        format!("{n} {place}"),
                        v,
                        Some(TEXT_MIN),
                        None,
                    ));
                }
            }
        }
        // muted: rule failure, on paper, on each surface where `text` applies
        r.touch("text.muted");
        if t.rule_failed.contains(&"muted") {
            r.add(finding(
                "text.muted",
                Level::Warning,
                mode,
                "normal",
                "rule".into(),
                0.0,
                None,
                None,
            ));
        } else {
            let mut grounds = vec![("paper".to_string(), paper)];
            for (n, c) in m.colors.iter().enumerate() {
                if c.on[0].choice == TextChoice::Text {
                    grounds.push((format!("{n} surface"), c.roles.surface));
                }
            }
            for (place, g) in grounds {
                let v = contrast(t.muted, g);
                r.observe("text.muted", v, Worse::Lower);
                if v < TEXT_MIN {
                    r.add(finding(
                        "text.muted",
                        Level::Violation,
                        mode,
                        "normal",
                        place,
                        v,
                        Some(TEXT_MIN),
                        None,
                    ));
                }
            }
        }
        // disabled: the value is always shown
        let v = contrast(t.disabled, paper);
        r.observe("text.disabled", v, Worse::Lower);
        if t.rule_failed.contains(&"disabled") {
            r.add(finding(
                "text.disabled",
                Level::Note,
                mode,
                "normal",
                "rule".into(),
                v,
                None,
                None,
            ));
        } else if v < DISABLED_MIN {
            r.add(finding(
                "text.disabled",
                Level::Note,
                mode,
                "normal",
                "paper".into(),
                v,
                Some(DISABLED_MIN),
                None,
            ));
        }
        // surfaces and borders
        for check in ["surface.paper", "surface.selected", "border.contrast"] {
            r.touch(check);
        }
        for (n, c) in m.colors.iter().enumerate() {
            let ro = &c.roles;
            let v = delta_e(ro.surface, paper);
            r.observe("surface.paper", v, Worse::Lower);
            if v < SURFACE_PAPER_MIN {
                let f = finding(
                    "surface.paper",
                    Level::Warning,
                    mode,
                    "normal",
                    format!("{n} surface"),
                    v,
                    Some(2.0),
                    None,
                );
                r.add(f);
            }
            let v = delta_e(ro.selected, ro.surface);
            r.observe("surface.selected", v, Worse::Lower);
            if v < SELECTED_SURFACE_MIN {
                let f = finding(
                    "surface.selected",
                    Level::Warning,
                    mode,
                    "normal",
                    format!("{n} selected"),
                    v,
                    Some(5.0),
                    None,
                );
                r.add(f);
            }
            let mut lines = vec![("border", ro.border)];
            if ro.focus != ro.border {
                lines.push(("focus", ro.focus));
            }
            for (role, col) in lines {
                for (ground, g) in [("surface", ro.surface), ("paper", paper)] {
                    let v = contrast(col, g);
                    r.observe("border.contrast", v, Worse::Lower);
                    if v < BORDER_MIN {
                        r.add(finding(
                            "border.contrast",
                            Level::Violation,
                            mode,
                            "normal",
                            format!("{n} {role}/{ground}"),
                            v,
                            Some(BORDER_MIN),
                            None,
                        ));
                    }
                }
            }
        }
        // neighbor step: warning in the normal view, note in the deficiency views
        r.touch("neighbor.step");
        let mut per_view = BTreeMap::new();
        for (vi, view) in VIEWS.into_iter().enumerate() {
            let s = steps(&wheel(m, vi));
            r.observe("neighbor.step", s.max, Worse::Higher);
            if s.max > NEIGHBOR_MAX {
                let level = if vi == 0 { Level::Warning } else { Level::Note };
                r.add(finding(
                    "neighbor.step",
                    level,
                    mode,
                    view,
                    format!("{}-{}", s.at[0], s.at[1]),
                    s.max,
                    Some(NEIGHBOR_MAX),
                    None,
                ));
            }
            per_view.insert(
                view,
                Steps {
                    mean: round_to(s.mean, 1),
                    max: round_to(s.max, 1),
                    at: s.at,
                },
            );
        }
        r.neighbor.insert(m.mode.name(), per_view);
    }
    // clipping
    r.touch("clip.base");
    r.touch("clip.shade");
    for c in &res.clipped {
        let mut parts = c.place.splitn(3, ' ');
        let (_, mode_name, what) = (
            parts.next(),
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
        );
        let mode = if mode_name == "dark" {
            Mode::Dark
        } else {
            Mode::Light
        };
        let (check, level) = if what == "base" {
            ("clip.base", Level::Warning)
        } else {
            ("clip.shade", Level::Note)
        };
        r.observe(check, c.cut, Worse::Higher);
        r.add(finding(
            check,
            level,
            Some(mode),
            "normal",
            c.place.clone(),
            c.cut,
            Some(crate::base::CLIP_REPORT),
            None,
        ));
    }
    // start numbers of the installed modules
    match modules {
        None => r.skipped.push("modules"),
        Some(mods) => start_checks(&mut r, res, mods, len),
    }
    r.finish()
}

fn start_checks(r: &mut CheckResult, res: &BaseResult, mods: &[Module], len: usize) {
    for check in ["start.same", "start.near", "start.distance", "cvd.start"] {
        r.touch(check);
    }
    let with: Vec<(&str, usize)> = mods
        .iter()
        .filter_map(|m| {
            m.start
                .map(|s| (m.name.as_str(), s.rem_euclid(len as i64) as usize))
        })
        .collect();
    r.modules_without_start = Some(mods.len() - with.len());
    if mods.len() > MODULES_BY_COLOR {
        r.remark = Some(
            "more than six active modules: color alone may no longer tell them apart; icon and name do",
        );
    }
    let normal: Vec<(Mode, Vec<Rgb>)> = Mode::BOTH
        .iter()
        .map(|&m| (m, wheel(res.mode(m), 0)))
        .collect();
    let cvd: Vec<(Mode, usize, Vec<Rgb>)> = Mode::BOTH
        .iter()
        .flat_map(|&m| (1..4).map(move |v| (m, v, wheel(res.mode(m), v))))
        .collect();
    for (i, &(na, a)) in with.iter().enumerate() {
        for &(nb, b) in &with[i + 1..] {
            let place = format!("{na}({a})/{nb}({b})");
            if a == b {
                r.add(finding(
                    "start.same",
                    Level::Warning,
                    None,
                    "normal",
                    place,
                    a as f64,
                    None,
                    None,
                ));
                continue;
            }
            let d = circular(a, b, len);
            r.observe("start.near", d as f64, Worse::Lower);
            if d < START_NEAR_MIN {
                let f = finding(
                    "start.near",
                    Level::Warning,
                    None,
                    "normal",
                    place.clone(),
                    d as f64,
                    Some(3.0),
                    None,
                );
                r.add(f);
            }
            // smallest ΔE with the mode (and view) where it occurs
            let (mut best, mut bm) = (f64::INFINITY, Mode::Light);
            for (m, w) in &normal {
                let v = delta_e(w[a], w[b]);
                if v < best {
                    (best, bm) = (v, *m);
                }
            }
            r.observe("start.distance", best, Worse::Lower);
            if best < START_NOTE {
                let level = if best < START_WARNING {
                    Level::Warning
                } else {
                    Level::Note
                };
                let limit = if best < START_WARNING {
                    START_WARNING
                } else {
                    START_NOTE
                };
                r.add(finding(
                    "start.distance",
                    level,
                    Some(bm),
                    "normal",
                    place.clone(),
                    best,
                    Some(limit),
                    None,
                ));
            }
            let (mut best, mut bm, mut bv) = (f64::INFINITY, Mode::Light, 1);
            for (m, v, w) in &cvd {
                let x = delta_e(w[a], w[b]);
                if x < best {
                    (best, bm, bv) = (x, *m, *v);
                }
            }
            r.observe("cvd.start", best, Worse::Lower);
            if best < START_NOTE {
                let level = if best < START_WARNING {
                    Level::Warning
                } else {
                    Level::Note
                };
                let limit = if best < START_WARNING {
                    START_WARNING
                } else {
                    START_NOTE
                };
                r.add(finding(
                    "cvd.start",
                    level,
                    Some(bm),
                    VIEWS[bv],
                    place,
                    best,
                    Some(limit),
                    None,
                ));
            }
        }
    }
}

/// All pairs of signal classes in a mode and view (0 normal, 1 deut, 2 prot, 3 trit), sorted by
/// ΔE, then by class keys.
pub fn signal_pairs(classes: &[SignalResult], mode: Mode, view: usize) -> Vec<(f64, usize, usize)> {
    let col = |k: &SignalResult| {
        let v = k.mode(mode);
        if view == 0 { v.color } else { v.sim[view - 1] }
    };
    let mut out = Vec::new();
    for i in 0..classes.len() {
        for j in i + 1..classes.len() {
            out.push((delta_e(col(&classes[i]), col(&classes[j])), i, j));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    out
}

/// Checks a resolved signal scheme (on the paper of its base scheme).
pub fn check_signal(classes: &[SignalResult]) -> CheckResult {
    let mut r = CheckResult {
        calc: crate::model::CALC,
        ..Default::default()
    };
    for check in [
        "signal.color",
        "signal.text",
        "signal.distance",
        "signal.cvd",
    ] {
        r.touch(check);
    }
    for mode in Mode::BOTH {
        for k in classes {
            let v = k.mode(mode);
            r.observe("signal.color", v.color_on_paper, Worse::Lower);
            if v.color_on_paper < SIGNAL_COLOR_MIN {
                r.add(finding(
                    "signal.color",
                    Level::Violation,
                    Some(mode),
                    "normal",
                    format!("{} color/paper", k.key),
                    v.color_on_paper,
                    Some(SIGNAL_COLOR_MIN),
                    None,
                ));
            }
            for (ground, x) in [("paper", v.text_on_paper), ("surface", v.text_on_surface)] {
                r.observe("signal.text", x, Worse::Lower);
                if x < TEXT_MIN {
                    r.add(finding(
                        "signal.text",
                        Level::Violation,
                        Some(mode),
                        "normal",
                        format!("{} text/{ground}", k.key),
                        x,
                        Some(TEXT_MIN),
                        None,
                    ));
                }
            }
            if !v.text_found {
                let x = v.text_on_paper.min(v.text_on_surface);
                r.add(finding(
                    "signal.text",
                    Level::Violation,
                    Some(mode),
                    "normal",
                    format!("{} search", k.key),
                    x,
                    None,
                    None,
                ));
            }
        }
        for (vi, view) in VIEWS.into_iter().enumerate() {
            let (check, level) = if vi == 0 {
                ("signal.distance", Level::Warning)
            } else {
                ("signal.cvd", Level::Note)
            };
            for (d, i, j) in signal_pairs(classes, mode, vi) {
                r.observe(check, d, Worse::Lower);
                if d < SIGNAL_DISTANCE_MIN {
                    let place = format!("{}/{}", classes[i].key, classes[j].key);
                    r.add(finding(
                        check,
                        level,
                        Some(mode),
                        view,
                        place,
                        d,
                        Some(SIGNAL_DISTANCE_MIN),
                        None,
                    ));
                }
            }
        }
    }
    r.finish()
}
