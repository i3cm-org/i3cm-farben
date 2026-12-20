//! Checks as live views: findings with level, computed from the resolved values and, for start
//! numbers, from the modules passed in. Nothing is stored and nothing blocks a save.
//!
//! Thresholds live in one place, [`classify`]. The level of a finding follows the value as
//! reported, rounded to the output decimals of the check ([`level`]): a contrast of 4.497 is
//! reported as 4.5 and is no finding. Checks per number or class report one finding per
//! number or class, role, ground and mode. Checks per pair (`start.distance`, `cvd.start`,
//! `signal.distance`, `signal.cvd`) report at most one finding per pair and check: the smallest
//! value over the modes and views of the check, with the mode and view where it occurs. The
//! checks of the scale's order (`scale.step`, `scale.order`) report at most one finding per mode
//! and view.
//!
//! The four start-number checks list at most [`START_LISTED`] findings each, the worst ones; the
//! summary still counts all of them and names the rest as `omitted`. They are chosen while the
//! pairs are computed, so at most that many candidates per check are held at any time.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::base::{
    BaseResult, CLIP_REPORT, Clip, ClipKind, DISABLED_MIN, FILLED, Mode, ModeResult, TEXT_MIN,
};
use crate::color::{Rgb, contrast, delta_e};
use crate::num::{round_to, sum};
use crate::scale::{SCALE_COLOR_MIN, SCALE_STEP_MIN, ScaleResult, scale_clips};
use crate::signal::{
    SIGNAL_COLOR_MIN, SIGNAL_DISTANCE_MIN, SIGNAL_TEXT_SEARCH, SignalResult, signal_clips,
};

pub const SURFACE_PAPER_MIN: f64 = 2.0;
pub const SELECTED_SURFACE_MIN: f64 = 5.0;
pub const BORDER_MIN: f64 = 3.0;
pub const NEIGHBOR_MAX: f64 = 12.0;
pub const START_NEAR_MIN: usize = 3;
pub const START_WARNING: f64 = 3.0;
pub const START_NOTE: f64 = 7.0;
/// With more active modules than this, color alone may no longer tell them apart.
pub const MODULES_BY_COLOR: usize = 6;
/// Most findings listed per start-number check; the summary counts all.
pub const START_LISTED: usize = 100;
/// The checks per pair of modules, whose findings grow with the square of the modules.
pub const START_CHECKS: [&str; 4] = ["start.same", "start.near", "start.distance", "cvd.start"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Violation,
    Warning,
    Note,
}

/// The views of a color: normal and the three color vision deficiencies.
pub const VIEWS: [&str; 4] = ["normal", "deut", "prot", "trit"];

/// Level and limit of a finding for the value of a check in a view; `None`: no finding.
///
/// This is the threshold table of the module, the same for every scheme. The cases without a
/// value (a rule found nothing, two modules share a start number, the scale is not ordered in
/// lightness) are decided where they occur.
pub fn classify(check: &str, view: &str, value: f64) -> Option<(Level, f64)> {
    let below = |limit: f64, level: Level| (value < limit).then_some((level, limit));
    let above = |limit: f64, level: Level| (value > limit).then_some((level, limit));
    match check {
        "text.contrast" | "text.muted" | "signal.text" => below(TEXT_MIN, Level::Violation),
        "text.disabled" => below(DISABLED_MIN, Level::Note),
        "surface.paper" => below(SURFACE_PAPER_MIN, Level::Warning),
        "surface.selected" => below(SELECTED_SURFACE_MIN, Level::Warning),
        "border.contrast" => below(BORDER_MIN, Level::Violation),
        "neighbor.step" if view == "normal" => above(NEIGHBOR_MAX, Level::Warning),
        "neighbor.step" => above(NEIGHBOR_MAX, Level::Note),
        "start.near" => below(START_NEAR_MIN as f64, Level::Warning),
        "start.distance" | "cvd.start" => {
            below(START_WARNING, Level::Warning).or_else(|| below(START_NOTE, Level::Note))
        }
        // clip.text gives a note instead where the rule found the value (see clip_level)
        "clip.base" | "clip.text" | "clip.signal" => above(CLIP_REPORT, Level::Warning),
        "clip.shade" | "clip.scale" => above(CLIP_REPORT, Level::Note),
        "signal.color" => below(SIGNAL_COLOR_MIN, Level::Violation),
        "signal.distance" => below(SIGNAL_DISTANCE_MIN, Level::Warning),
        "signal.cvd" => below(SIGNAL_DISTANCE_MIN, Level::Note),
        "scale.color" => below(SCALE_COLOR_MIN, Level::Violation),
        // also in the deficiency views: unlike the signal classes, no icon tells the steps apart
        "scale.step" => below(SCALE_STEP_MIN, Level::Warning),
        _ => None,
    }
}

/// Level and limit of a finding for an unrounded value: the value is first rounded to the output
/// decimals of the check, as it appears in the finding, then classified.
pub fn level(check: &str, view: &str, value: f64) -> Option<(Level, f64)> {
    classify(check, view, round_to(value, digits(check)))
}

/// Whether a higher value is worse (steps, clipping); for all other checks a lower one is.
fn higher_is_worse(check: &str) -> bool {
    matches!(
        check,
        "neighbor.step" | "clip.base" | "clip.shade" | "clip.text" | "clip.signal" | "clip.scale"
    )
}

/// The check of a clipping, from its kind (never from the text of the place).
pub fn clip_check(kind: ClipKind) -> &'static str {
    match kind {
        ClipKind::Base => "clip.base",
        ClipKind::Shade => "clip.shade",
        ClipKind::Paper | ClipKind::Text { .. } => "clip.text",
        ClipKind::Signal => "clip.signal",
        ClipKind::Scale => "clip.scale",
    }
}

/// Check, level and limit of a finding for a clipping of `cut`; `None`: no finding. Notated
/// colors give a warning; a shade, the row hover, a text color the rule found and a step of the
/// scale give a note.
pub fn clip_level(kind: ClipKind, cut: f64) -> Option<(&'static str, Level, f64)> {
    let check = clip_check(kind);
    let (level, limit) = level(check, "normal", cut)?;
    let level = match kind {
        ClipKind::Text { by_rule: true } => Level::Note,
        _ => level,
    };
    Some((check, level, limit))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    pub check: &'static str,
    pub level: Level,
    /// `light` or `dark`; absent for checks that do not depend on the mode (`start.same`,
    /// `start.near`)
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

/// The worst value of a check in one mode and view.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Worst {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<&'static str>,
    pub view: &'static str,
    pub value: f64,
}

/// Per check: the worst value per mode and view, and the number of findings per level.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    pub violation: usize,
    pub warning: usize,
    pub note: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub worst: Vec<Worst>,
    /// findings counted here but not listed (start-number checks only)
    #[serde(skip_serializing_if = "is_zero")]
    pub omitted: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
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

/// mode → view → colors in the order of the numbers (base scheme) or classes (signal scheme)
pub type Views = BTreeMap<&'static str, BTreeMap<&'static str, Vec<Rgb>>>;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CheckResult {
    pub calc: u32,
    pub findings: Vec<Finding>,
    pub summary: BTreeMap<&'static str, Summary>,
    /// the colors in the views `deut`, `prot` and `trit`, per mode; `normal` is in `resolve`
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub views: Views,
    /// the steps of the red–yellow–green scale in the views `deut`, `prot` and `trit`, per mode,
    /// five each from step 0 to 4 (signal schemes); `normal` is `scale[i].color` in `resolve`
    #[serde(rename = "scaleViews", skip_serializing_if = "BTreeMap::is_empty")]
    pub scale_views: Views,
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

fn mode_rank(m: Option<&str>) -> usize {
    match m {
        None => 0,
        Some("light") => 1,
        _ => 2,
    }
}

fn view_rank(v: &str) -> usize {
    VIEWS.iter().position(|x| *x == v).unwrap_or(VIEWS.len())
}

impl CheckResult {
    fn new() -> Self {
        CheckResult {
            calc: crate::model::CALC,
            ..Default::default()
        }
    }

    fn observe(&mut self, check: &'static str, mode: Option<Mode>, view: &'static str, value: f64) {
        let mode = mode.map(Mode::name);
        let higher = higher_is_worse(check);
        let s = self.summary.entry(check).or_default();
        match s
            .worst
            .iter_mut()
            .find(|w| w.mode == mode && w.view == view)
        {
            Some(w) => {
                if (higher && value > w.value) || (!higher && value < w.value) {
                    w.value = value;
                }
            }
            None => s.worst.push(Worst { mode, view, value }),
        }
    }

    fn touch(&mut self, check: &'static str) {
        self.summary.entry(check).or_default();
    }

    fn add(&mut self, f: Finding) {
        self.tally(&f);
        self.findings.push(f);
    }

    /// Counts a finding in the summary without listing it.
    fn tally(&mut self, f: &Finding) {
        let s = self.summary.entry(f.check).or_default();
        match f.level {
            Level::Violation => s.violation += 1,
            Level::Warning => s.warning += 1,
            Level::Note => s.note += 1,
        }
    }

    /// Observes a value and adds the finding the threshold table gives for it.
    fn measure(
        &mut self,
        check: &'static str,
        mode: Option<Mode>,
        view: &'static str,
        place: impl FnOnce() -> String,
        value: f64,
        text: Option<&'static str>,
    ) {
        self.observe(check, mode, view, value);
        if let Some((level, limit)) = level(check, view, value) {
            self.add(finding(
                check,
                level,
                mode,
                view,
                place(),
                value,
                Some(limit),
                text,
            ));
        }
    }

    fn finish(mut self) -> Self {
        // rounded worst values, as given in findings, in the order light, dark and normal … trit
        for (check, s) in self.summary.iter_mut() {
            for w in s.worst.iter_mut() {
                w.value = round_to(w.value, digits(check));
            }
            s.worst
                .sort_by_key(|w| (mode_rank(w.mode), view_rank(w.view)));
        }
        self
    }

    /// Number of findings of a level.
    pub fn count(&self, level: Level) -> usize {
        self.findings.iter().filter(|f| f.level == level).count()
    }

    /// The worst value of a check over all modes and views (rounded as in findings).
    pub fn worst(&self, check: &str) -> Option<f64> {
        let higher = higher_is_worse(check);
        self.summary
            .get(check)?
            .worst
            .iter()
            .map(|w| w.value)
            .reduce(|a, b| if higher { a.max(b) } else { a.min(b) })
    }
}

/// Output decimals of a check's value: contrast 2, ΔE 1, clipping 5, start distance and step
/// number 0.
fn digits(check: &str) -> u32 {
    match check {
        "surface.paper" | "surface.selected" | "neighbor.step" | "start.distance" | "cvd.start"
        | "signal.distance" | "signal.cvd" | "scale.step" => 1,
        "clip.base" | "clip.shade" | "clip.text" | "clip.signal" | "clip.scale" => 5,
        "start.near" | "start.same" | "scale.order" => 0,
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
pub(crate) fn wheel(m: &ModeResult, view: usize) -> Vec<Rgb> {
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

/// Mean and largest ΔE between neighbors, including last to 0 (at least one color).
pub(crate) fn steps(colors: &[Rgb]) -> Steps {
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

fn circular(a: usize, b: usize, len: usize) -> usize {
    let d = a.abs_diff(b) % len;
    d.min(len - d)
}

/// One finding per pair: observes every (mode, view, value) and reports the smallest value, the
/// first in the given order on a tie.
fn pair_finding(
    r: &mut CheckResult,
    check: &'static str,
    place: impl FnOnce() -> String,
    values: impl IntoIterator<Item = (Mode, &'static str, f64)>,
) {
    let mut best: Option<(Mode, &'static str, f64)> = None;
    for (mode, view, v) in values {
        r.observe(check, Some(mode), view, v);
        if best.is_none_or(|b| v < b.2) {
            best = Some((mode, view, v));
        }
    }
    if let Some((mode, view, v)) = best
        && let Some((level, limit)) = level(check, view, v)
    {
        r.add(finding(
            check,
            level,
            Some(mode),
            view,
            place(),
            v,
            Some(limit),
            None,
        ));
    }
}

/// Checks a resolved base scheme. `modules: None` skips the start-number checks.
pub fn check_base(res: &BaseResult, modules: Option<&[Module]>) -> CheckResult {
    check_base_listing(res, modules, START_LISTED)
}

/// [`check_base`] with another limit of listed findings per start-number check (`usize::MAX`
/// lists all).
pub(crate) fn check_base_listing(
    res: &BaseResult,
    modules: Option<&[Module]>,
    listed: usize,
) -> CheckResult {
    let mut r = CheckResult::new();
    let len = res.light.colors.len();
    for m in [&res.light, &res.dark] {
        let mode = Some(m.mode);
        let paper = m.paper;
        let t = &m.texts;
        r.touch("text.contrast");
        for (n, c) in m.colors.iter().enumerate() {
            for (i, on) in c.on.iter().enumerate() {
                r.measure(
                    "text.contrast",
                    mode,
                    "normal",
                    || format!("{n} {}", FILLED[i]),
                    on.contrast,
                    Some(on.choice.name()),
                );
            }
            for (place, v) in [
                ("text/surface", c.module_text_on_surface),
                ("text/paper", c.module_text_on_paper),
            ] {
                r.measure(
                    "text.contrast",
                    mode,
                    "normal",
                    || format!("{n} {place}"),
                    v,
                    None,
                );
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
                contrast(t.muted, paper),
                None,
                None,
            ));
        } else {
            // paper, and each filled role on which muted applies as resolved (mutedOn)
            let mut grounds = vec![("paper".to_string(), paper)];
            for (n, c) in m.colors.iter().enumerate() {
                let roles = c.roles.filled();
                for i in [0, 1, 2, 5] {
                    if c.on[i].muted_on {
                        grounds.push((format!("{n} {}", FILLED[i]), roles[i]));
                    }
                }
            }
            for (place, g) in grounds {
                r.measure(
                    "text.muted",
                    mode,
                    "normal",
                    || place,
                    contrast(t.muted, g),
                    None,
                );
            }
        }
        // disabled: the value is always shown
        let v = contrast(t.disabled, paper);
        if t.rule_failed.contains(&"disabled") {
            r.observe("text.disabled", mode, "normal", v);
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
        } else {
            r.measure("text.disabled", mode, "normal", || "paper".into(), v, None);
        }
        // surfaces and borders
        for check in ["surface.paper", "surface.selected", "border.contrast"] {
            r.touch(check);
        }
        for (n, c) in m.colors.iter().enumerate() {
            let ro = &c.roles;
            r.measure(
                "surface.paper",
                mode,
                "normal",
                || format!("{n} surface"),
                delta_e(ro.surface, paper),
                None,
            );
            r.measure(
                "surface.selected",
                mode,
                "normal",
                || format!("{n} selected"),
                delta_e(ro.selected, ro.surface),
                None,
            );
            let mut lines = vec![("border", ro.border)];
            if ro.focus != ro.border {
                lines.push(("focus", ro.focus));
            }
            for (role, col) in lines {
                for (ground, g) in [("surface", ro.surface), ("paper", paper)] {
                    r.measure(
                        "border.contrast",
                        mode,
                        "normal",
                        || format!("{n} {role}/{ground}"),
                        contrast(col, g),
                        None,
                    );
                }
            }
        }
        // neighbor step: warning in the normal view, note in the deficiency views
        r.touch("neighbor.step");
        let mut per_view = BTreeMap::new();
        let mut sims = BTreeMap::new();
        for (vi, view) in VIEWS.into_iter().enumerate() {
            let w = wheel(m, vi);
            let s = steps(&w);
            r.measure(
                "neighbor.step",
                mode,
                view,
                || format!("{}-{}", s.at[0], s.at[1]),
                s.max,
                None,
            );
            per_view.insert(
                view,
                Steps {
                    mean: round_to(s.mean, 1),
                    max: round_to(s.max, 1),
                    at: s.at,
                },
            );
            if vi > 0 {
                sims.insert(view, w);
            }
        }
        r.neighbor.insert(m.mode.name(), per_view);
        r.views.insert(m.mode.name(), sims);
    }
    // clipping
    for check in ["clip.base", "clip.shade", "clip.text"] {
        r.touch(check);
    }
    clip_findings(&mut r, &res.clipped);
    // start numbers of the installed modules
    match modules {
        None => r.skipped.push("modules"),
        Some(mods) => start_checks(&mut r, res, mods, len, listed),
    }
    r.finish()
}

/// One finding per reported clipping; check and level follow the kind of the entry.
fn clip_findings(r: &mut CheckResult, clips: &[Clip]) {
    for c in clips {
        let check = clip_check(c.kind);
        r.observe(check, Some(c.mode), "normal", c.cut);
        if let Some((check, level, limit)) = clip_level(c.kind, c.cut) {
            r.add(finding(
                check,
                level,
                Some(c.mode),
                "normal",
                c.place.clone(),
                c.cut,
                Some(limit),
                None,
            ));
        }
    }
}

fn start_checks(r: &mut CheckResult, res: &BaseResult, mods: &[Module], len: usize, listed: usize) {
    for check in START_CHECKS {
        r.touch(check);
    }
    // the values of all pairs go into `all` (counts and worst values per mode and view); the
    // findings of a pair are handed to the selection right after the pair, which keeps at most
    // `listed` candidates per check
    let mut all = CheckResult::new();
    let mut chosen = StartSelection::new(listed);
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
    let wheels: Vec<Vec<Vec<Rgb>>> = Mode::BOTH
        .iter()
        .map(|&m| (0..4).map(|v| wheel(res.mode(m), v)).collect())
        .collect();
    // a candidate names its pair by index; only the listed findings get their place, with the
    // module names, so the intermediate state stays small whatever the number and length of names
    for (i, &(_, a)) in with.iter().enumerate() {
        for (j, &(_, b)) in with.iter().enumerate().skip(i + 1) {
            if a == b {
                // the same number: start.same only, the other three checks drop out for the pair
                all.add(finding(
                    "start.same",
                    Level::Warning,
                    None,
                    "normal",
                    String::new(),
                    a as f64,
                    None,
                    None,
                ));
            } else {
                let d = circular(a, b, len);
                all.measure("start.near", None, "normal", String::new, d as f64, None);
                let normal = Mode::BOTH
                    .into_iter()
                    .zip(&wheels)
                    .map(|(m, w)| (m, VIEWS[0], delta_e(w[0][a], w[0][b])));
                pair_finding(&mut all, "start.distance", String::new, normal);
                let cvd = Mode::BOTH.into_iter().zip(&wheels).flat_map(|(m, w)| {
                    (1..4).map(move |v| (m, VIEWS[v], delta_e(w[v][a], w[v][b])))
                });
                pair_finding(&mut all, "cvd.start", String::new, cvd);
            }
            for f in all.findings.drain(..) {
                chosen.offer(f, (i, j));
            }
        }
    }
    let name = |(i, j): (usize, usize)| {
        let ((na, a), (nb, b)) = (with[i], with[j]);
        format!("{na}({a})/{nb}({b})")
    };
    list_start_findings(r, all, chosen, name);
}

/// A finding of a start-number check that may be listed: the finding without its place, the pair
/// by index and the running number of the finding over all pairs and checks.
pub(crate) struct Candidate {
    pub(crate) finding: Finding,
    pub(crate) pair: (usize, usize),
    pub(crate) seq: usize,
}

impl Candidate {
    /// The order of listing within one check: by level, then by the rounded value (the smallest
    /// first), then by the order of the pairs; `start.same`, which has no measured value, by the
    /// order of the pairs only. The smaller key is the worse finding.
    fn key(&self) -> (Level, f64, usize) {
        let f = &self.finding;
        let value = if f.check == "start.same" {
            0.0
        } else {
            f.value
        };
        (f.level, value, self.seq)
    }

    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let (a, b) = (self.key(), other.key());
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2))
    }
}

/// The worst findings per start-number check, at most `listed` each, chosen while the pairs are
/// computed: a new candidate replaces the least bad one kept once the check has `listed`. The
/// result is the same as sorting all findings of the check and taking the first `listed`.
pub(crate) struct StartSelection {
    listed: usize,
    /// per check in the order of [`START_CHECKS`]
    pub(crate) kept: [Vec<Candidate>; 4],
    seq: usize,
}

impl StartSelection {
    pub(crate) fn new(listed: usize) -> Self {
        StartSelection {
            listed,
            kept: Default::default(),
            seq: 0,
        }
    }

    pub(crate) fn offer(&mut self, finding: Finding, pair: (usize, usize)) {
        let c = Candidate {
            finding,
            pair,
            seq: self.seq,
        };
        self.seq += 1;
        let i = START_CHECKS
            .iter()
            .position(|x| *x == c.finding.check)
            .expect("a start-number check");
        let kept = &mut self.kept[i];
        if kept.len() < self.listed {
            kept.push(c);
            return;
        }
        // the least bad candidate kept; a later candidate never ties with it (its seq is larger)
        if let Some(least) = kept
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.cmp(b))
            .map(|(i, _)| i)
            && c.cmp(&kept[least]).is_lt()
        {
            kept[least] = c;
        }
    }
}

/// Moves the start-number findings into the result: summary and worst values over all of them,
/// in `findings` the chosen ones with their place, in the order of the pairs.
fn list_start_findings(
    r: &mut CheckResult,
    all: CheckResult,
    chosen: StartSelection,
    name: impl Fn((usize, usize)) -> String,
) {
    for (check, s) in all.summary {
        let into = r.summary.entry(check).or_default();
        into.violation += s.violation;
        into.warning += s.warning;
        into.note += s.note;
        into.worst.extend(s.worst);
    }
    let mut listed: Vec<Candidate> = Vec::new();
    for (check, kept) in START_CHECKS.into_iter().zip(chosen.kept) {
        let s = r.summary.entry(check).or_default();
        s.omitted = s.violation + s.warning + s.note - kept.len();
        listed.extend(kept);
    }
    listed.sort_by_key(|c| c.seq);
    for c in listed {
        let mut f = c.finding;
        f.place = name(c.pair);
        r.findings.push(f);
    }
}

fn signal_view(k: &SignalResult, mode: Mode, view: usize) -> Rgb {
    let v = k.mode(mode);
    if view == 0 { v.color } else { v.sim[view - 1] }
}

/// Checks a resolved signal scheme and its scale (on the paper of its base scheme).
pub fn check_signal(classes: &[SignalResult], scale: &ScaleResult) -> CheckResult {
    let mut r = CheckResult::new();
    for check in [
        "clip.signal",
        "clip.scale",
        "signal.color",
        "signal.text",
        "signal.distance",
        "signal.cvd",
    ] {
        r.touch(check);
    }
    for mode in Mode::BOTH {
        let mode_s = Some(mode);
        for k in classes {
            let v = k.mode(mode);
            r.measure(
                "signal.color",
                mode_s,
                "normal",
                || format!("{} color/paper", k.key),
                v.color_on_paper,
                None,
            );
            let grounds = [("paper", v.text_on_paper), ("surface", v.text_on_surface)];
            if v.text_found {
                for (ground, x) in grounds {
                    r.measure(
                        "signal.text",
                        mode_s,
                        "normal",
                        || format!("{} text/{ground}", k.key),
                        x,
                        None,
                    );
                }
            } else {
                // no candidate in 400 steps: one finding for the class, a violation only where the
                // last candidate misses 4.5:1 as measured, else a warning (only the margin is missed)
                for (_, x) in grounds {
                    r.observe("signal.text", mode_s, "normal", x);
                }
                let x = v.text_on_paper.min(v.text_on_surface);
                let (level, limit) = match level("signal.text", "normal", x) {
                    Some(found) => found,
                    None => (Level::Warning, SIGNAL_TEXT_SEARCH),
                };
                r.add(finding(
                    "signal.text",
                    level,
                    mode_s,
                    "normal",
                    format!("{} rule", k.key),
                    x,
                    Some(limit),
                    None,
                ));
            }
        }
        let mut sims = BTreeMap::new();
        for (vi, view) in VIEWS.into_iter().enumerate().skip(1) {
            sims.insert(
                view,
                classes.iter().map(|k| signal_view(k, mode, vi)).collect(),
            );
        }
        r.views.insert(mode.name(), sims);
    }
    for i in 0..classes.len() {
        for j in i + 1..classes.len() {
            let (a, b) = (&classes[i], &classes[j]);
            let place = || format!("{}/{}", a.key, b.key);
            let d = |m: Mode, v: usize| delta_e(signal_view(a, m, v), signal_view(b, m, v));
            let normal = Mode::BOTH.into_iter().map(|m| (m, VIEWS[0], d(m, 0)));
            pair_finding(&mut r, "signal.distance", place, normal);
            let cvd = Mode::BOTH
                .into_iter()
                .flat_map(|m| (1..4).map(move |v| (m, v)))
                .map(|(m, v)| (m, VIEWS[v], d(m, v)));
            pair_finding(&mut r, "signal.cvd", place, cvd);
        }
    }
    scale_checks(&mut r, scale);
    // the signal colors per class, then the steps of the scale; light before dark in each
    let mut clips = signal_clips(classes);
    clips.extend(scale_clips(scale));
    clip_findings(&mut r, &clips);
    r.finish()
}

/// The checks of the scale per mode: the color of each step against paper and against its own
/// surface; per view the smallest ΔE between neighboring steps, and whether the lightness of the
/// shown color (OKLab L of the 8-bit value, in a deficiency view of the simulated one) rises
/// strictly from step 0 to the last.
fn scale_checks(r: &mut CheckResult, scale: &ScaleResult) {
    for check in ["scale.color", "scale.step", "scale.order"] {
        r.touch(check);
    }
    for mode in Mode::BOTH {
        let mode_s = Some(mode);
        let steps = scale.mode(mode);
        for (i, x) in steps.iter().enumerate() {
            for (ground, v) in [("paper", x.color_on_paper), ("surface", x.color_on_surface)] {
                r.measure(
                    "scale.color",
                    mode_s,
                    "normal",
                    || format!("scale {i} color/{ground}"),
                    v,
                    None,
                );
            }
        }
        let mut sims = BTreeMap::new();
        for (vi, view) in VIEWS.into_iter().enumerate() {
            let shown: Vec<Rgb> = steps.iter().map(|x| x.view(vi)).collect();
            if vi > 0 {
                // the colors the two checks below measure in this view
                sims.insert(view, shown.clone());
            }
            // the smallest step between neighbors, the first on a tie
            let mut least: Option<(usize, f64)> = None;
            for i in 1..shown.len() {
                let d = delta_e(shown[i - 1], shown[i]);
                if least.is_none_or(|(_, m)| d < m) {
                    least = Some((i - 1, d));
                }
            }
            if let Some((i, d)) = least {
                r.measure(
                    "scale.step",
                    mode_s,
                    view,
                    || format!("scale {i}-{}", i + 1),
                    d,
                    None,
                );
            }
            // the first step that is not lighter than the one before; no limit and no worst value
            let l: Vec<f64> = shown.iter().map(|c| c.oklab()[0]).collect();
            if let Some(i) = (1..l.len()).find(|&i| l[i] <= l[i - 1]) {
                r.add(finding(
                    "scale.order",
                    Level::Warning,
                    mode_s,
                    view,
                    format!("scale {i}"),
                    i as f64,
                    None,
                    None,
                ));
            }
        }
        r.scale_views.insert(mode.name(), sims);
    }
}
