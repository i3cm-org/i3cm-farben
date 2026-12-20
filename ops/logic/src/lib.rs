//! Color rules, resolution and checks of the colors module, free of host bindings.
//!
//! - [`resolve`] computes the final values of a base scheme and, optionally, a signal scheme with
//!   its red–yellow–green scale for light and dark mode, in the form of the operation `resolve`.
//! - [`check_base`] and [`check_signal`] give the findings of the operation `check`.
//! - [`read_definition`] reads the definition of `preview`: strictly, rounded to the precision of
//!   its types, and validated.
//! - [`rules`] holds structural validation, cloning and the effective choice.
//! - [`svg`] checks an SVG logo against an allow list ([`validate_logo_svg`]).
//!
//! Everything is deterministic: the same input gives the same JSON, byte for byte, wherever this
//! crate runs (native or WebAssembly). No randomness, no clock, no hash-table order and no
//! floating-point functions of the host: the math comes from the pure Rust crate `libm`. Against
//! the reference values the results agree after rounding (8-bit sRGB and the output decimals),
//! not bit for bit, since the reference uses another math library.
//!
//! The entry points validate their input first and return [`Error`] instead of panicking.

pub mod base;
pub mod checks;
pub mod color;
pub mod definition;
pub mod model;
pub mod num;
pub mod rules;
pub mod scale;
pub mod signal;
pub mod svg;

use serde::Serialize;

pub use base::{BaseResult, Clip, ClipKind, Mode, resolve_base};
pub use checks::{CheckResult, Finding, Level, Module};
pub use definition::read_definition;
pub use model::{BaseScheme, CALC, FORMAT, Scheme, SignalScheme, builtin, builtin_family};
pub use rules::{Error, validate};
pub use scale::{ScaleResult, resolve_scale};
pub use signal::{SignalResult, resolve_signal};
pub use svg::validate_logo_svg;

use base::{FILLED, ModeResult, TextChoice, resolve_base_unchecked};
use color::Rgb;
use scale::{resolve_scale_unchecked, scale_clips};
use signal::{resolve_signal_unchecked, signal_clips};

#[derive(Serialize)]
pub struct Resolved {
    pub calc: u32,
    pub base: SchemeInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal: Option<SchemeInfo>,
    pub light: ModeOut,
    pub dark: ModeOut,
    pub clipped: Vec<ClipOut>,
}

#[derive(Serialize)]
pub struct SchemeInfo {
    pub key: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<usize>,
}

#[derive(Serialize)]
pub struct ModeOut {
    pub paper: Rgb,
    pub text: TextOut,
    pub colors: Vec<ColorOut>,
    pub signals: Vec<SignalOut>,
    /// the red–yellow–green scale, step 0 (red) to 4 (green); empty without a signal scheme
    pub scale: Vec<ScaleOut>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextOut {
    pub text: Rgb,
    pub inverse: Rgb,
    pub muted: Rgb,
    pub disabled: Rgb,
    pub black: Rgb,
    pub white: Rgb,
    pub rule_failed: Vec<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorOut {
    pub n: usize,
    pub oklch: [f64; 3],
    pub base: Rgb,
    pub shades: Shades,
    pub roles: RolesOut,
    pub on: On,
    pub muted_on: MutedOn,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shades {
    pub much_lighter: Rgb,
    pub lighter: Rgb,
    pub slightly_lighter: Rgb,
    pub slightly_darker: Rgb,
    pub darker: Rgb,
    pub much_darker: Rgb,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RolesOut {
    pub surface: Rgb,
    pub selected: Rgb,
    pub header: Rgb,
    pub hover: Rgb,
    pub pressed: Rgb,
    pub border: Rgb,
    pub text: Rgb,
    pub row_hover: Rgb,
    pub focus: Rgb,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct On {
    pub surface: &'static str,
    pub selected: &'static str,
    pub header: &'static str,
    pub hover: &'static str,
    pub pressed: &'static str,
    pub row_hover: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MutedOn {
    pub surface: bool,
    pub selected: bool,
    pub header: bool,
    pub row_hover: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalOut {
    pub key: String,
    pub icon: String,
    pub color: Rgb,
    pub text: Rgb,
    pub surface: Rgb,
    pub text_found: bool,
}

#[derive(Serialize)]
pub struct ScaleOut {
    pub color: Rgb,
    /// `black` or `white`: the text on `color`
    pub on: &'static str,
    pub surface: Rgb,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipOut {
    #[serde(rename = "where")]
    pub place: String,
    pub c_target: f64,
    pub c_actual: f64,
}

fn mode_out(
    m: &ModeResult,
    signals: Option<&[SignalResult]>,
    scale: Option<&ScaleResult>,
) -> ModeOut {
    let t = &m.texts;
    let colors = m
        .colors
        .iter()
        .enumerate()
        .map(|(n, c)| {
            let s = c.shades.map(|e| e.rgb);
            let name = |i: usize| c.on[i].choice.name();
            debug_assert_eq!(FILLED.len(), c.on.len());
            ColorOut {
                n,
                oklch: c.base.oklch,
                base: c.base.rgb,
                shades: Shades {
                    much_lighter: s[0],
                    lighter: s[1],
                    slightly_lighter: s[2],
                    slightly_darker: s[3],
                    darker: s[4],
                    much_darker: s[5],
                },
                roles: RolesOut {
                    surface: c.roles.surface,
                    selected: c.roles.selected,
                    header: c.roles.header,
                    hover: c.roles.hover,
                    pressed: c.roles.pressed,
                    border: c.roles.border,
                    text: c.roles.text,
                    row_hover: c.roles.row_hover,
                    focus: c.roles.focus,
                },
                on: On {
                    surface: name(0),
                    selected: name(1),
                    header: name(2),
                    hover: name(3),
                    pressed: name(4),
                    row_hover: name(5),
                },
                muted_on: MutedOn {
                    surface: c.on[0].muted_on,
                    selected: c.on[1].muted_on,
                    header: c.on[2].muted_on,
                    row_hover: c.on[5].muted_on,
                },
            }
        })
        .collect();
    let signals = signals
        .unwrap_or_default()
        .iter()
        .map(|k| {
            let v = k.mode(m.mode);
            SignalOut {
                key: k.key.clone(),
                icon: k.icon.clone(),
                color: v.color,
                text: v.text,
                surface: v.surface,
                text_found: v.text_found,
            }
        })
        .collect();
    let scale = scale
        .map(|s| s.mode(m.mode))
        .unwrap_or_default()
        .iter()
        .map(|x| ScaleOut {
            color: x.color,
            on: x.on.name(),
            surface: x.surface,
        })
        .collect();
    ModeOut {
        paper: m.paper,
        text: TextOut {
            text: t.text,
            inverse: t.inverse,
            muted: t.muted,
            disabled: t.disabled,
            black: t.get(TextChoice::Black),
            white: t.get(TextChoice::White),
            rule_failed: t.rule_failed.clone(),
        },
        colors,
        signals,
        scale,
    }
}

/// The values of a base scheme and, optionally, a signal scheme on its paper, for light and dark,
/// in the form of the operation `resolve` (without the kernel's ids, versions and etag).
pub fn resolve(base: &BaseScheme, signal: Option<&SignalScheme>) -> Result<Resolved, Error> {
    rules::validate_base(base)?;
    if let Some(s) = signal {
        rules::validate_signal(s)?;
    }
    let b = resolve_base_unchecked(base);
    let sig = signal.map(|s| resolve_signal_unchecked(s, b.light.paper, b.dark.paper));
    let scale = signal.map(|s| resolve_scale_unchecked(s, b.light.paper, b.dark.paper));
    // in the order of computation: the base scheme, then the signal colors per class, then the
    // steps of the scale
    let mut sig_clips = sig.as_deref().map(signal_clips).unwrap_or_default();
    sig_clips.extend(scale.as_ref().map(scale_clips).unwrap_or_default());
    Ok(Resolved {
        calc: CALC,
        base: SchemeInfo {
            key: base.key.clone(),
            title: base.title.clone(),
            length: Some(base.length),
        },
        signal: signal.map(|s| SchemeInfo {
            key: s.key.clone(),
            title: s.title.clone(),
            length: None,
        }),
        light: mode_out(&b.light, sig.as_deref(), scale.as_ref()),
        dark: mode_out(&b.dark, sig.as_deref(), scale.as_ref()),
        clipped: b
            .clipped
            .iter()
            .chain(&sig_clips)
            .map(|c| ClipOut {
                place: c.place.clone(),
                c_target: c.c_target,
                c_actual: c.c_actual,
            })
            .collect(),
    })
}

/// [`resolve`] as JSON text.
pub fn resolve_json(base: &BaseScheme, signal: Option<&SignalScheme>) -> Result<String, Error> {
    resolve(base, signal).map(|r| serde_json::to_string(&r).expect("serializable"))
}

/// Findings of a base scheme; `modules: None` skips the start-number checks.
///
/// Checks the number of modules and the length of their names. The size of a definition
/// (`preview`) is checked where it is read, by [`read_definition`].
pub fn check_base(base: &BaseScheme, modules: Option<&[Module]>) -> Result<CheckResult, Error> {
    rules::validate_base(base)?;
    if let Some(m) = modules {
        rules::validate_modules(m)?;
    }
    Ok(checks::check_base(&resolve_base_unchecked(base), modules))
}

/// Findings of a signal scheme and its scale on the paper of a base scheme.
pub fn check_signal(signal: &SignalScheme, base: &BaseScheme) -> Result<CheckResult, Error> {
    rules::validate_base(base)?;
    rules::validate_signal(signal)?;
    let b = resolve_base_unchecked(base);
    let (light, dark) = (b.light.paper, b.dark.paper);
    Ok(checks::check_signal(
        &resolve_signal_unchecked(signal, light, dark),
        &resolve_scale_unchecked(signal, light, dark),
    ))
}

/// Findings of either kind; a signal scheme needs a base scheme for its paper.
///
/// `modules` is checked against the input limits for both kinds, but only a base scheme
/// evaluates it: a signal scheme has no start-number checks and reports nothing as skipped.
/// Without `base`, a signal scheme is checked on the paper of the newest built-in `standard`;
/// the operation passes the tenant's default base scheme instead.
pub fn check(
    scheme: &Scheme,
    base: Option<&BaseScheme>,
    modules: Option<&[Module]>,
) -> Result<CheckResult, Error> {
    match scheme {
        Scheme::Base(b) => check_base(b, modules),
        Scheme::Signal(s) => {
            // the same order as for a base scheme: the scheme, then the modules
            rules::validate_signal(s)?;
            if let Some(m) = modules {
                rules::validate_modules(m)?;
            }
            let fallback;
            let base = match base {
                Some(b) => b,
                None => {
                    // always present: the test builtin_data_is_valid guards the shipped data
                    fallback = match builtin_family("standard") {
                        Some(Scheme::Base(b)) => b,
                        _ => unreachable!("built-in standard scheme"),
                    };
                    &fallback
                }
            };
            check_signal(s, base)
        }
    }
}

#[cfg(test)]
mod tests;
