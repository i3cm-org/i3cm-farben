//! Resolution of a base scheme: base colors light and dark, six shades, roles, text colors and
//! which text color applies on each filled role.

use crate::color::{Cvd, Mapped, Rgb, contrast, oklch_to_rgb, simulate};
use crate::model::{BaseScheme, SHADE_NAMES};
use crate::num::{round_hue, round_to};
use crate::rules::{Error, validate_base};

/// Minimum contrast of text (WCAG 2, 1.4.3).
pub const TEXT_MIN: f64 = 4.5;
/// Disabled text against paper.
pub const DISABLED_MIN: f64 = 3.0;
/// Reductions of chroma up to this amount are not reported; compared with the reduction rounded to
/// five decimals, as it appears in results.
pub const CLIP_REPORT: f64 = 0.002;

/// Whether a reduction of chroma is reported: rounded to five decimals, above [`CLIP_REPORT`].
/// The same threshold decides `clipped` in `resolve`, the findings and the worst values of `check`.
pub fn clip_reported(cut: f64) -> bool {
    round_to(cut, 5) > CLIP_REPORT
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
}

impl Mode {
    pub const BOTH: [Mode; 2] = [Mode::Light, Mode::Dark];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Light => "light",
            Mode::Dark => "dark",
        }
    }

    /// The text color that counts as dark in this mode: `text` in light mode, `inverse` in dark
    /// mode. Hover, pressed and the text on them follow this side, never the measured lightness.
    pub fn dark_text(self) -> TextChoice {
        match self {
            Mode::Light => TextChoice::Text,
            Mode::Dark => TextChoice::Inverse,
        }
    }

    /// Whether a text color applied on a header is on the dark side in this mode.
    pub fn is_dark_side(self, t: TextChoice) -> bool {
        t == self.dark_text() || t == TextChoice::Black
    }
}

/// A computed color with its notated (target) and actual OKLCH.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// L (limited to 0 … 1), actual C and h (0 to below 360), rounded for output (5, 5, 2
    /// decimals)
    pub oklch: [f64; 3],
    /// L, target C and h, rounded for output
    pub target: [f64; 3],
    pub rgb: Rgb,
    /// reduction of chroma, rounded to 5 decimals; 0 if not above the reporting limit
    pub clip: f64,
}

/// What a clipped color is. The check and the level of a clipping follow from this field, never
/// from the text of the place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKind {
    /// a base color, light or dark (derived or locked)
    Base,
    /// a shade or the row hover
    Shade,
    /// the paper of a mode
    Paper,
    /// a text color; `by_rule`: the value was found by the rule (muted, disabled)
    Text { by_rule: bool },
    /// a signal color, light or dark (derived or locked)
    Signal,
    /// a step of the red–yellow–green scale
    Scale,
}

/// A reported clipping.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// where, for display: the mode is always the second word
    pub place: String,
    pub kind: ClipKind,
    pub mode: Mode,
    pub c_target: f64,
    pub c_actual: f64,
    pub cut: f64,
}

impl Clip {
    /// The clipping of a color, if the reduction of chroma, rounded to five decimals, is above the
    /// reporting limit ([`clip_reported`]).
    pub(crate) fn of(
        kind: ClipKind,
        mode: Mode,
        c: f64,
        m: &Mapped,
        place: impl FnOnce() -> String,
    ) -> Option<Clip> {
        clip_reported(m.cut).then(|| Clip {
            place: place(),
            kind,
            mode,
            c_target: r5(c),
            c_actual: r5(m.c),
            cut: r5(m.cut),
        })
    }
}

/// Index of the shades in [`SHADE_NAMES`] order.
pub const MUCH_LIGHTER: usize = 0;
pub const LIGHTER: usize = 1;
pub const SLIGHTLY_LIGHTER: usize = 2;
pub const SLIGHTLY_DARKER: usize = 3;
pub const DARKER: usize = 4;
pub const MUCH_DARKER: usize = 5;

/// The text colors that can apply on a role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextChoice {
    Text,
    Inverse,
    Black,
    White,
}

impl TextChoice {
    pub fn name(self) -> &'static str {
        match self {
            TextChoice::Text => "text",
            TextChoice::Inverse => "inverse",
            TextChoice::Black => "black",
            TextChoice::White => "white",
        }
    }
}

/// The text colors of one mode.
#[derive(Clone, Debug, PartialEq)]
pub struct Texts {
    pub text: Rgb,
    pub inverse: Rgb,
    pub muted: Rgb,
    pub disabled: Rgb,
    /// L of muted and disabled (as notated or found by the rule)
    pub muted_l: f64,
    pub disabled_l: f64,
    /// roles whose rule found no value (`muted`, `disabled`); they take the color `text`
    pub rule_failed: Vec<&'static str>,
}

impl Texts {
    pub fn get(&self, t: TextChoice) -> Rgb {
        match t {
            TextChoice::Text => self.text,
            TextChoice::Inverse => self.inverse,
            TextChoice::Black => Rgb::BLACK,
            TextChoice::White => Rgb::WHITE,
        }
    }
}

/// Which text color applies on a filled role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextOn {
    pub choice: TextChoice,
    pub contrast: f64,
    /// contrast of muted, where `text` applies
    pub muted_contrast: Option<f64>,
    /// muted may be used: `text` applies and muted reaches 4.5:1
    pub muted_on: bool,
}

impl TextOn {
    pub fn ok(&self) -> bool {
        self.contrast >= TEXT_MIN
    }
}

/// The roles of one number in one mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roles {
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

/// The filled roles, which carry text, in output order.
pub const FILLED: [&str; 6] = [
    "surface", "selected", "header", "hover", "pressed", "rowHover",
];

/// One number of the wheel in one mode.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeColor {
    pub base: Entry,
    pub shades: [Entry; 6],
    pub row_hover: Entry,
    pub roles: Roles,
    /// the header's text is on the dark side (dark text)
    pub header_text_dark: bool,
    /// text on surface, selected, header, hover, pressed, rowHover
    pub on: [TextOn; 6],
    pub module_text_on_surface: f64,
    pub module_text_on_paper: f64,
    /// the base color in the views deut, prot, trit
    pub sim: [Rgb; 3],
}

impl Roles {
    pub fn filled(&self) -> [Rgb; 6] {
        [
            self.surface,
            self.selected,
            self.header,
            self.hover,
            self.pressed,
            self.row_hover,
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModeResult {
    pub mode: Mode,
    pub paper: Rgb,
    pub texts: Texts,
    pub colors: Vec<ModeColor>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BaseResult {
    pub light: ModeResult,
    pub dark: ModeResult,
    pub clipped: Vec<Clip>,
}

impl BaseResult {
    pub fn mode(&self, m: Mode) -> &ModeResult {
        match m {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

fn r5(x: f64) -> f64 {
    round_to(x, 5)
}

fn entry(
    l: f64,
    c: f64,
    h: f64,
    (kind, mode): (ClipKind, Mode),
    clips: &mut Vec<Clip>,
    place: impl FnOnce() -> String,
) -> Entry {
    let l = l.clamp(0.0, 1.0);
    let mapped = oklch_to_rgb(l, c, h);
    let Mapped { rgb, c: c_ok, cut } = mapped;
    let reported = clip_reported(cut);
    clips.extend(Clip::of(kind, mode, c, &mapped, place));
    Entry {
        oklch: [r5(l), r5(c_ok), round_hue(h)],
        target: [r5(l), r5(c), round_hue(h)],
        rgb,
        clip: if reported { r5(cut) } else { 0.0 },
    }
}

/// A shade rule applied to (L, C).
pub fn apply_rule(kind_lighter: bool, amount: f64, chroma: f64, l: f64, c: f64) -> (f64, f64) {
    let l2 = if kind_lighter {
        l + amount * (1.0 - l)
    } else {
        l * (1.0 - amount)
    };
    (l2, c * chroma)
}

/// Text color on a filled role: the higher contrast of `text` and `inverse`; below 4.5:1 pure
/// black or white, whichever gives more contrast.
pub fn text_on(bg: Rgb, t: &Texts) -> TextOn {
    let (ct, ci) = (contrast(t.text, bg), contrast(t.inverse, bg));
    let (mut choice, mut c, mut cm) = if ct >= ci {
        (TextChoice::Text, ct, Some(contrast(t.muted, bg)))
    } else {
        (TextChoice::Inverse, ci, None)
    };
    if c < TEXT_MIN {
        let (cs, cw) = (contrast(Rgb::BLACK, bg), contrast(Rgb::WHITE, bg));
        (choice, c) = if cs >= cw {
            (TextChoice::Black, cs)
        } else {
            (TextChoice::White, cw)
        };
        cm = None;
    }
    TextOn {
        choice,
        contrast: c,
        muted_contrast: cm,
        muted_on: cm.is_some_and(|m| m >= TEXT_MIN),
    }
}

/// Text color on hover and pressed: the side (dark or light) of the header's text; first the tinted
/// text color of that side, then the pure one. The side is taken from the mode (see
/// [`Mode::is_dark_side`]), the same criterion that picks the shade of hover and pressed.
pub fn text_like(bg: Rgb, header: TextChoice, t: &Texts, mode: Mode) -> TextOn {
    let dark_is = mode.dark_text();
    let dark_side = mode.is_dark_side(header);
    let tinted = if dark_side {
        dark_is
    } else if dark_is == TextChoice::Text {
        TextChoice::Inverse
    } else {
        TextChoice::Text
    };
    let pure = if dark_side {
        TextChoice::Black
    } else {
        TextChoice::White
    };
    let mut res = (tinted, contrast(t.get(tinted), bg));
    if res.1 < TEXT_MIN {
        res = (pure, contrast(t.get(pure), bg));
    }
    TextOn {
        choice: res.0,
        contrast: res.1,
        muted_contrast: None,
        muted_on: false,
    }
}

fn text_row<'a>(s: &'a BaseScheme, role: &str, mode: Mode) -> Option<&'a crate::model::TextRow> {
    s.texts
        .iter()
        .find(|r| r.role == role && r.mode == mode.name())
}

/// Search range of the rules for muted and disabled, in thousandths of L: light mode from dark
/// to light, dark mode from light to dark.
fn search(mode: Mode) -> Box<dyn Iterator<Item = f64>> {
    match mode {
        Mode::Light => Box::new((200..900).map(|x| x as f64 / 1000.0)),
        Mode::Dark => Box::new((301..=1000).rev().map(|x| x as f64 / 1000.0)),
    }
}

/// The text colors of a mode. Clippings are added to `clips` in the order text, inverse, muted,
/// disabled; a value the rule did not find (it takes the color `text`) is not reported again.
fn texts(s: &BaseScheme, mode: Mode, paper: Rgb, surfaces: &[Rgb], clips: &mut Vec<Clip>) -> Texts {
    let clip = |role: &str, by_rule: bool, c: f64, m: &Mapped| {
        Clip::of(ClipKind::Text { by_rule }, mode, c, m, || {
            format!("text {} {role}", mode.name())
        })
    };
    let mut fixed = |role: &str| {
        let r = text_row(s, role, mode).expect("validated texts");
        let m = oklch_to_rgb(r.l.unwrap_or(0.0), r.c, r.h);
        clips.extend(clip(role, false, r.c, &m));
        m.rgb
    };
    let text = fixed("text");
    let inverse = fixed("inverse");
    let text_l = text_row(s, "text", mode).and_then(|r| r.l).unwrap_or(0.0);
    // the last candidate before the first that does not hold; none holds: the color `text`
    let by_rule = |role: &str, ok: &dyn Fn(Rgb) -> bool| -> (Rgb, f64, bool, Option<Clip>) {
        let r = text_row(s, role, mode).expect("validated texts");
        if r.by == "value" {
            let l = r.l.unwrap_or(0.0);
            let m = oklch_to_rgb(l, r.c, r.h);
            return (m.rgb, l, true, clip(role, false, r.c, &m));
        }
        let mut found: Option<(Mapped, f64)> = None;
        for l in search(mode) {
            let m = oklch_to_rgb(l, r.c, r.h);
            if ok(m.rgb) {
                found = Some((m, l));
            } else {
                break;
            }
        }
        match found {
            Some((m, l)) => (m.rgb, l, true, clip(role, true, r.c, &m)),
            None => (text, text_l, false, None),
        }
    };
    let muted_limit = TEXT_MIN + 0.02;
    let (muted, muted_l, muted_found, muted_clip) = by_rule("muted", &|c| {
        std::iter::once(paper)
            .chain(surfaces.iter().copied())
            .map(|b| contrast(c, b))
            .fold(f64::INFINITY, f64::min)
            >= muted_limit
    });
    let (disabled, disabled_l, disabled_found, disabled_clip) =
        by_rule("disabled", &|c| contrast(c, paper) >= DISABLED_MIN);
    clips.extend(muted_clip);
    clips.extend(disabled_clip);
    let mut rule_failed = Vec::new();
    if !muted_found {
        rule_failed.push("muted");
    }
    if !disabled_found {
        rule_failed.push("disabled");
    }
    Texts {
        text,
        inverse,
        muted,
        disabled,
        muted_l,
        disabled_l,
        rule_failed,
    }
}

/// Resolves a base scheme, after structural validation.
pub fn resolve_base(s: &BaseScheme) -> Result<BaseResult, Error> {
    validate_base(s)?;
    Ok(resolve_base_unchecked(s))
}

/// [`resolve_base`] for a scheme that is known to be valid; panics on missing rules or texts.
pub(crate) fn resolve_base_unchecked(s: &BaseScheme) -> BaseResult {
    let rule = |name: &str| {
        let r = s
            .shade_rules
            .iter()
            .find(|r| r.name == name)
            .expect("validated rules");
        (r.kind == "lighter", r.amount, r.chroma)
    };
    let rules: [(bool, f64, f64); 6] = SHADE_NAMES.map(rule);
    let mut clips = Vec::new();

    struct Raw {
        base: Entry,
        shades: [Entry; 6],
        row_hover: Entry,
    }
    let mut raw: [Vec<Raw>; 2] = [Vec::new(), Vec::new()];
    for (n, col) in s.colors.iter().enumerate() {
        let (l, c, h) = (col.l, col.c, col.h);
        let light = entry(l, c, h, (ClipKind::Base, Mode::Light), &mut clips, || {
            format!("{n} light base")
        });
        let (ld, cd, hd) = if col.dark_lock {
            (
                col.dark_l.unwrap_or(l),
                col.dark_c.unwrap_or(c),
                col.dark_h.unwrap_or(h),
            )
        } else {
            // L_d unrounded from the rounded notated values; limited to 0 … 1 like every L
            (
                (s.dark_rule.l0 + s.dark_rule.l1 * l).clamp(0.0, 1.0),
                c * s.dark_rule.cf,
                h,
            )
        };
        let dark = entry(ld, cd, hd, (ClipKind::Base, Mode::Dark), &mut clips, || {
            format!("{n} dark base")
        });
        for (mi, (mode, bl, bc, bh, base)) in [
            (Mode::Light, l, light.oklch[1], h, light),
            (Mode::Dark, ld, dark.oklch[1], hd, dark),
        ]
        .into_iter()
        .enumerate()
        {
            let shades: [Entry; 6] = std::array::from_fn(|i| {
                let (lighter, a, f) = rules[i];
                let (l2, c2) = apply_rule(lighter, a, f, bl, bc);
                entry(l2, c2, bh, (ClipKind::Shade, mode), &mut clips, || {
                    format!("{n} {} {}", mode.name(), SHADE_NAMES[i])
                })
            });
            // row hover: midway between surface and selected, in OKLCH (output values), h stays
            let (sf, sel) = match mode {
                Mode::Light => (shades[MUCH_LIGHTER], shades[LIGHTER]),
                Mode::Dark => (shades[MUCH_DARKER], shades[DARKER]),
            };
            let row_hover = entry(
                (sf.oklch[0] + sel.oklch[0]) / 2.0,
                (sf.oklch[1] + sel.oklch[1]) / 2.0,
                bh,
                (ClipKind::Shade, mode),
                &mut clips,
                || format!("{n} {} rowHover", mode.name()),
            );
            raw[mi].push(Raw {
                base,
                shades,
                row_hover,
            });
        }
    }

    let mut out = Vec::new();
    for (mi, mode) in Mode::BOTH.into_iter().enumerate() {
        // the paper of the mode, then its text colors: notated values, reported like base colors
        let p = if mode == Mode::Light {
            &s.paper_light
        } else {
            &s.paper_dark
        };
        let mapped = oklch_to_rgb(p.l, p.c, p.h);
        clips.extend(Clip::of(ClipKind::Paper, mode, p.c, &mapped, || {
            format!("paper {}", mode.name())
        }));
        let paper = mapped.rgb;
        let (i_surface, i_selected, i_border, i_text) = match mode {
            Mode::Light => (MUCH_LIGHTER, LIGHTER, DARKER, MUCH_DARKER),
            Mode::Dark => (MUCH_DARKER, DARKER, LIGHTER, MUCH_LIGHTER),
        };
        let surfaces: Vec<Rgb> = raw[mi].iter().map(|r| r.shades[i_surface].rgb).collect();
        let t = texts(s, mode, paper, &surfaces, &mut clips);
        let colors = raw[mi]
            .iter()
            .map(|r| {
                let header = r.base.rgb;
                let ht = text_on(header, &t);
                let header_text_dark = mode.is_dark_side(ht.choice);
                let (i_hover, i_pressed) = if header_text_dark {
                    (SLIGHTLY_LIGHTER, LIGHTER)
                } else {
                    (SLIGHTLY_DARKER, DARKER)
                };
                let roles = Roles {
                    surface: r.shades[i_surface].rgb,
                    selected: r.shades[i_selected].rgb,
                    header,
                    hover: r.shades[i_hover].rgb,
                    pressed: r.shades[i_pressed].rgb,
                    border: r.shades[i_border].rgb,
                    text: r.shades[i_text].rgb,
                    row_hover: r.row_hover.rgb,
                    focus: r.shades[i_border].rgb,
                };
                let on = [
                    text_on(roles.surface, &t),
                    text_on(roles.selected, &t),
                    ht,
                    text_like(roles.hover, ht.choice, &t, mode),
                    text_like(roles.pressed, ht.choice, &t, mode),
                    text_on(roles.row_hover, &t),
                ];
                ModeColor {
                    base: r.base,
                    shades: r.shades,
                    row_hover: r.row_hover,
                    roles,
                    header_text_dark,
                    on,
                    module_text_on_surface: contrast(roles.text, roles.surface),
                    module_text_on_paper: contrast(roles.text, paper),
                    sim: Cvd::ALL.map(|v| simulate(header, v)),
                }
            })
            .collect();
        out.push(ModeResult {
            mode,
            paper,
            texts: t,
            colors,
        });
    }
    let dark = out.pop().expect("dark");
    let light = out.pop().expect("light");
    BaseResult {
        light,
        dark,
        clipped: clips,
    }
}
