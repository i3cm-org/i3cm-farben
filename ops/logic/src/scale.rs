//! The red–yellow–green color scale: five steps per mode for traffic lights, progress and value
//! scales, derived from the classes `error`, `warning` and `ok` of a signal scheme on the paper of
//! a base scheme.
//!
//! Step 0 is red (bad, empty), step 4 green (good, full). The anchors give only chroma and hue;
//! the lightness of each step is a fixed ramp of the module, so that the scale stays ordered in
//! lightness also where hue no longer tells the steps apart (color vision deficiencies).

use crate::base::{Clip, ClipKind, Mode, TextChoice};
use crate::color::{Cvd, Rgb, contrast, mix, oklch_to_rgb, simulate};
use crate::model::SignalScheme;
use crate::num::{modulo, round_hue, round_to};
use crate::rules::{Error, validate_signal};

/// Number of steps of the scale.
pub const SCALE_STEPS: usize = 5;
/// The classes whose chroma and hue the steps 0, 2 and 4 carry.
pub const SCALE_ANCHORS: [&str; 3] = ["error", "warning", "ok"];
/// Lightness of step 0 and step 4 in light mode.
pub const RAMP_LIGHT: (f64, f64) = (0.42, 0.60);
/// Lightness of step 0 and step 4 in dark mode.
pub const RAMP_DARK: (f64, f64) = (0.64, 0.88);
/// Minimum contrast of a step's color against paper and against its own surface (WCAG 2, 1.4.11).
pub const SCALE_COLOR_MIN: f64 = 3.0;
/// ΔE below which two neighboring steps are reported.
pub const SCALE_STEP_MIN: f64 = 3.0;

/// The fixed lightness ramp of a mode.
pub fn ramp(mode: Mode) -> (f64, f64) {
    match mode {
        Mode::Light => RAMP_LIGHT,
        Mode::Dark => RAMP_DARK,
    }
}

/// Hue from `h1` towards `h2` by the share `t`, on the shorter arc (at exactly 180° apart,
/// downwards); the result lies in 0 … < 360.
pub fn hue_lerp(h1: f64, h2: f64, t: f64) -> f64 {
    let d = modulo(h2 - h1 + 180.0, 360.0) - 180.0;
    modulo(h1 + d * t, 360.0)
}

/// L, target C and h of step `i` from the anchors (C, h) of `error`, `warning` and `ok`: L linear
/// on the ramp; C and h piecewise linear through the anchors, from `error` to `warning` for the
/// first half and from `warning` to `ok` for the second.
pub fn step_lch(anchors: [(f64, f64); 3], i: usize, (l0, l1): (f64, f64)) -> (f64, f64, f64) {
    let t = i as f64 / (SCALE_STEPS - 1) as f64;
    let l = l0 + (l1 - l0) * t;
    let (a, b, u) = if t <= 0.5 {
        (anchors[0], anchors[1], 2.0 * t)
    } else {
        (anchors[1], anchors[2], 2.0 * t - 1.0)
    };
    (l, a.0 + (b.0 - a.0) * u, hue_lerp(a.1, b.1, u))
}

/// One step of the scale in one mode.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleStep {
    /// L (limited to 0 … 1), actual C and h, rounded for output (5, 5, 2 decimals)
    pub oklch: [f64; 3],
    /// L, target C and h, rounded for output
    pub target: [f64; 3],
    /// bar, dot, border, filled cell
    pub color: Rgb,
    /// the text on `color`: black or white, whichever has more contrast (black on a tie, which
    /// no 8-bit color reaches exactly; the rule is that of the text colors)
    pub on: TextChoice,
    pub on_contrast: f64,
    /// `color` over the paper, mixed with the signal scheme's surface share
    pub surface: Rgb,
    pub color_on_paper: f64,
    pub color_on_surface: f64,
    /// `color` in the views deut, prot, trit
    pub sim: [Rgb; 3],
    /// the clipping of `color`, if its chroma was reduced by more than 0.002
    pub clip: Option<Clip>,
}

impl ScaleStep {
    /// The color as seen in a view (0 normal, 1 deut, 2 prot, 3 trit).
    pub fn view(&self, view: usize) -> Rgb {
        if view == 0 {
            self.color
        } else {
            self.sim[view - 1]
        }
    }
}

/// The five steps of both modes.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleResult {
    pub light: Vec<ScaleStep>,
    pub dark: Vec<ScaleStep>,
}

impl ScaleResult {
    pub fn mode(&self, m: Mode) -> &[ScaleStep] {
        match m {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

/// The clippings of the steps, light before dark, each from step 0 to 4.
pub fn scale_clips(s: &ScaleResult) -> Vec<Clip> {
    s.light
        .iter()
        .chain(&s.dark)
        .filter_map(|x| x.clip.clone())
        .collect()
}

/// The anchors (target C, h) of a mode: in light mode the notated `c` and `h`; in dark mode
/// `cf`·`c` and `h` after the dark rule, or `darkC` and `darkH` of a lock. The lightness of the
/// anchors does not enter.
pub fn anchors(s: &SignalScheme, mode: Mode) -> [(f64, f64); 3] {
    SCALE_ANCHORS.map(|key| {
        let k = s
            .classes
            .iter()
            .find(|k| k.key == key)
            .expect("a valid signal scheme has every class");
        match mode {
            Mode::Light => (k.c, k.h),
            // validation rejects a lock without its three dark values; the fallback is never used
            Mode::Dark if k.dark_lock => (k.dark_c.unwrap_or(k.c), k.dark_h.unwrap_or(k.h)),
            Mode::Dark => (k.c * s.dark_rule.cf, k.h),
        }
    })
}

/// Resolves the scale of a signal scheme on the given papers (light, dark), after structural
/// validation.
pub fn resolve_scale(
    s: &SignalScheme,
    paper_light: Rgb,
    paper_dark: Rgb,
) -> Result<ScaleResult, Error> {
    validate_signal(s)?;
    Ok(resolve_scale_unchecked(s, paper_light, paper_dark))
}

/// [`resolve_scale`] for a scheme that is known to be valid.
pub(crate) fn resolve_scale_unchecked(
    s: &SignalScheme,
    paper_light: Rgb,
    paper_dark: Rgb,
) -> ScaleResult {
    let steps = |mode: Mode, paper: Rgb, share: f64| -> Vec<ScaleStep> {
        let a = anchors(s, mode);
        (0..SCALE_STEPS)
            .map(|i| {
                let (l, c, h) = step_lch(a, i, ramp(mode));
                let mapped = oklch_to_rgb(l, c, h);
                let clip = Clip::of(ClipKind::Scale, mode, c, &mapped, || {
                    format!("scale {} {i}", mode.name())
                });
                let color = mapped.rgb;
                let (black, white) = (contrast(Rgb::BLACK, color), contrast(Rgb::WHITE, color));
                let (on, on_contrast) = if black >= white {
                    (TextChoice::Black, black)
                } else {
                    (TextChoice::White, white)
                };
                let surface = mix(color, paper, share);
                let l = l.clamp(0.0, 1.0);
                ScaleStep {
                    oklch: [round_to(l, 5), round_to(mapped.c, 5), round_hue(h)],
                    target: [round_to(l, 5), round_to(c, 5), round_hue(h)],
                    color,
                    on,
                    on_contrast,
                    surface,
                    color_on_paper: contrast(color, paper),
                    color_on_surface: contrast(color, surface),
                    sim: Cvd::ALL.map(|v| simulate(color, v)),
                    clip,
                }
            })
            .collect()
    };
    ScaleResult {
        light: steps(Mode::Light, paper_light, s.surface_light),
        dark: steps(Mode::Dark, paper_dark, s.surface_dark),
    }
}
