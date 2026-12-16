//! Resolution of a signal scheme on the paper of a base scheme: signal color, signal surface and
//! signal text per class and mode.

use crate::base::{Clip, ClipKind, Mode, TEXT_MIN};
use crate::color::{Cvd, Rgb, contrast, mix, oklch_to_rgb, simulate};
use crate::model::SignalScheme;
use crate::num::{round_hue, round_to};
use crate::rules::{Error, validate_signal};

/// Minimum contrast of the signal color against paper (WCAG 2, 1.4.11).
pub const SIGNAL_COLOR_MIN: f64 = 3.0;
/// ΔE below which two signal colors are reported.
pub const SIGNAL_DISTANCE_MIN: f64 = 7.0;
/// The signal text search asks for this contrast: 4.5:1 with a margin of 0.05.
pub const SIGNAL_TEXT_SEARCH: f64 = TEXT_MIN + 0.05;
/// Steps of the signal text search, and their size in L.
const TEXT_STEPS: usize = 400;
const TEXT_STEP: f64 = 0.002;

/// One class in one mode.
#[derive(Clone, Debug, PartialEq)]
pub struct SignalValue {
    /// L (notated or derived), C of the 8-bit color, h; rounded for output
    pub oklch: [f64; 3],
    pub color: Rgb,
    pub text: Rgb,
    /// L of the signal text (unrounded start value ± k·0.002, limited to 0 … 1), rounded to 5
    /// decimals
    pub text_l: f64,
    /// a candidate held 4.55:1 on paper and on the surface within 400 steps
    pub text_found: bool,
    pub surface: Rgb,
    pub color_on_paper: f64,
    pub text_on_paper: f64,
    pub text_on_surface: f64,
    /// the signal color in the views deut, prot, trit
    pub sim: [Rgb; 3],
    /// the clipping of the signal color, if its chroma was reduced by more than 0.002; the
    /// candidates of the signal text and the surface are never reported
    pub clip: Option<Clip>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SignalResult {
    pub key: String,
    pub icon: String,
    pub light: SignalValue,
    pub dark: SignalValue,
}

impl SignalResult {
    pub fn mode(&self, m: Mode) -> &SignalValue {
        match m {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

/// The clippings of the signal colors, per class light before dark.
pub fn signal_clips(classes: &[SignalResult]) -> Vec<Clip> {
    classes
        .iter()
        .flat_map(|k| [&k.light.clip, &k.dark.clip])
        .flatten()
        .cloned()
        .collect()
}

/// Signal text: from the 8-bit signal color back to OKLCH; L moved in steps of 0.002 (darker in
/// light mode, lighter in dark mode) until it holds 4.55:1 on paper and on the signal surface.
fn signal_text(color: Rgb, paper: Rgb, surface: Rgb, lighter: bool) -> (Rgb, f64, bool) {
    let [l, c, h] = color.oklch();
    let out = |l2: f64| round_to(l2.clamp(0.0, 1.0), 5);
    let mut last = (color, l);
    for k in 0..TEXT_STEPS {
        let step = TEXT_STEP * k as f64;
        let l2 = l + if lighter { step } else { -step };
        let t = oklch_to_rgb(l2, c, h).rgb;
        if contrast(t, paper) >= SIGNAL_TEXT_SEARCH && contrast(t, surface) >= SIGNAL_TEXT_SEARCH {
            return (t, out(l2), true);
        }
        last = (t, l2);
    }
    (last.0, out(last.1), false)
}

/// Resolves a signal scheme on the given papers (light, dark), after structural validation.
pub fn resolve_signal(
    s: &SignalScheme,
    paper_light: Rgb,
    paper_dark: Rgb,
) -> Result<Vec<SignalResult>, Error> {
    validate_signal(s)?;
    Ok(resolve_signal_unchecked(s, paper_light, paper_dark))
}

/// [`resolve_signal`] for a scheme that is known to be valid.
pub(crate) fn resolve_signal_unchecked(
    s: &SignalScheme,
    paper_light: Rgb,
    paper_dark: Rgb,
) -> Vec<SignalResult> {
    let r = s.dark_rule;
    s.classes
        .iter()
        .map(|k| {
            let (ld, cd, hd) = if k.dark_lock {
                (
                    k.dark_l.unwrap_or(k.l),
                    k.dark_c.unwrap_or(k.c),
                    k.dark_h.unwrap_or(k.h),
                )
            } else {
                (r.max.min(r.min.max(k.l + r.add)), k.c * r.cf, k.h)
            };
            let value = |mode: Mode, (l, c, h): (f64, f64, f64), paper: Rgb, share: f64| {
                let mapped = oklch_to_rgb(l, c, h);
                let clip = Clip::of(ClipKind::Signal, mode, c, &mapped, || {
                    format!("{} {} signal", k.key, mode.name())
                });
                let color = mapped.rgb;
                let lighter = mode == Mode::Dark;
                let surface = mix(color, paper, share);
                let (text, text_l, text_found) = signal_text(color, paper, surface, lighter);
                SignalValue {
                    oklch: [round_to(l, 5), round_to(color.oklch()[1], 5), round_hue(h)],
                    color,
                    text,
                    text_l,
                    text_found,
                    surface,
                    color_on_paper: contrast(color, paper),
                    text_on_paper: contrast(text, paper),
                    text_on_surface: contrast(text, surface),
                    sim: Cvd::ALL.map(|v| simulate(color, v)),
                    clip,
                }
            };
            SignalResult {
                key: k.key.clone(),
                icon: k.icon.clone(),
                light: value(Mode::Light, (k.l, k.c, k.h), paper_light, s.surface_light),
                dark: value(Mode::Dark, (ld, cd, hd), paper_dark, s.surface_dark),
            }
        })
        .collect()
}
