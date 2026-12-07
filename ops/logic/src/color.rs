//! Color arithmetic: OKLab and OKLCH after Björn Ottosson (2020), sRGB, clipping to sRGB by
//! reducing chroma, WCAG 2 contrast, ΔE in OKLab, color vision deficiency views after Machado,
//! Oliveira and Fernandes (2009, severity 1.0) and mixing in linear light.
//!
//! Every operation on a finished color works on its 8-bit sRGB value. The mathematical functions
//! come from the pure Rust crate `libm`, never from the host, so that every build of this crate
//! computes the same bits. The reference values come from another math library; they agree after
//! rounding to 8 bits and to the output decimals. The cube root is taken as a power (|x|^(1/3)
//! with the sign of x), as the reference does.

use crate::num::{modulo, round_int, sum};
use libm::{atan2, cos, hypot, pow, sin, sqrt};

/// An 8-bit sRGB color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const BLACK: Rgb = Rgb([0, 0, 0]);
    pub const WHITE: Rgb = Rgb([255, 255, 255]);

    /// `#rrggbb`, lower case.
    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// Parses `#rrggbb`.
    pub fn parse(s: &str) -> Option<Rgb> {
        let s = s.strip_prefix('#')?;
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        let ch = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
        Some(Rgb([ch(0)?, ch(2)?, ch(4)?]))
    }

    /// Linear RGB of the 8-bit value.
    pub fn linear(self) -> [f64; 3] {
        self.0.map(|v| srgb_to_linear(v as f64 / 255.0))
    }

    /// 8-bit sRGB of a linear RGB value; channels are limited to 0 … 1.
    pub fn from_linear(v: [f64; 3]) -> Rgb {
        Rgb(v.map(|x| {
            let s = linear_to_srgb(x.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            round_int(s * 255.0) as u8
        }))
    }

    pub fn oklab(self) -> [f64; 3] {
        let [r, g, b] = self.linear();
        linear_to_oklab(r, g, b)
    }

    /// OKLCH (L, C, h in degrees 0 … < 360) of the 8-bit value.
    pub fn oklch(self) -> [f64; 3] {
        let [l, a, b] = self.oklab();
        [l, hypot(a, b), modulo(atan2(b, a).to_degrees(), 360.0)]
    }

    /// Relative luminance after WCAG 2.
    pub fn luminance(self) -> f64 {
        let [r, g, b] = self.linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
}

impl serde::Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        pow((c + 0.055) / 1.055, 2.4)
    }
}

pub fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * pow(c, 1.0 / 2.4) - 0.055
    }
}

pub fn oklab_to_linear(l: f64, a: f64, b: f64) -> [f64; 3] {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;
    let (l3, m3, s3) = (pow(l_, 3.0), pow(m_, 3.0), pow(s_, 3.0));
    [
        4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
        -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
        -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3,
    ]
}

fn cbrt_signed(x: f64) -> f64 {
    pow(x.abs(), 1.0 / 3.0).copysign(x)
}

pub fn linear_to_oklab(r: f64, g: f64, b: f64) -> [f64; 3] {
    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;
    let (l_, m_, s_) = (cbrt_signed(l), cbrt_signed(m), cbrt_signed(s));
    [
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    ]
}

const GAMUT_EPS: f64 = 1e-7;
const BISECTION_STEPS: usize = 40;

/// Whether the OKLCH color lies inside sRGB (tolerance 1e-7 per linear channel).
pub fn in_gamut(l: f64, c: f64, h: f64) -> bool {
    let hr = h.to_radians();
    let (a, b) = (c * cos(hr), c * sin(hr));
    oklab_to_linear(l, a, b)
        .iter()
        .all(|&x| (-GAMUT_EPS..=1.0 + GAMUT_EPS).contains(&x))
}

/// The sRGB value of an OKLCH color, and how much chroma it had to give up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapped {
    pub rgb: Rgb,
    /// chroma actually used
    pub c: f64,
    /// reduction of chroma (target − actual)
    pub cut: f64,
}

/// OKLCH to sRGB. L is limited to 0 … 1 and C to ≥ 0; outside sRGB, C is reduced by bisection
/// (40 steps) at fixed L and h.
pub fn oklch_to_rgb(l: f64, c: f64, h: f64) -> Mapped {
    let l = l.clamp(0.0, 1.0);
    let c = c.max(0.0);
    let mut c_ok = c;
    if !in_gamut(l, c, h) {
        let (mut lo, mut hi) = (0.0f64, c);
        for _ in 0..BISECTION_STEPS {
            let mid = (lo + hi) / 2.0;
            if in_gamut(l, mid, h) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        c_ok = lo;
    }
    let hr = h.to_radians();
    let (a, b) = (c_ok * cos(hr), c_ok * sin(hr));
    Mapped {
        rgb: Rgb::from_linear(oklab_to_linear(l, a, b)),
        c: c_ok,
        cut: c - c_ok,
    }
}

/// WCAG 2 contrast ratio.
pub fn contrast(x: Rgb, y: Rgb) -> f64 {
    let (a, b) = (x.luminance(), y.luminance());
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

/// ΔE: Euclidean distance in OKLab, times 100.
pub fn delta_e(x: Rgb, y: Rgb) -> f64 {
    let (p, q) = (x.oklab(), y.oklab());
    let (d0, d1, d2) = (p[0] - q[0], p[1] - q[1], p[2] - q[2]);
    100.0 * sqrt(d0 * d0 + d1 * d1 + d2 * d2)
}

/// Color vision deficiency views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cvd {
    Deut,
    Prot,
    Trit,
}

impl Cvd {
    pub const ALL: [Cvd; 3] = [Cvd::Deut, Cvd::Prot, Cvd::Trit];

    pub fn name(self) -> &'static str {
        match self {
            Cvd::Deut => "deut",
            Cvd::Prot => "prot",
            Cvd::Trit => "trit",
        }
    }

    fn matrix(self) -> [[f64; 3]; 3] {
        match self {
            Cvd::Deut => [
                [0.367322, 0.860646, -0.227968],
                [0.280085, 0.672501, 0.047413],
                [-0.011820, 0.042940, 0.968881],
            ],
            Cvd::Prot => [
                [0.152286, 1.052583, -0.204868],
                [0.114503, 0.786281, 0.099216],
                [-0.003882, -0.048116, 1.051998],
            ],
            Cvd::Trit => [
                [1.255528, -0.076749, -0.178779],
                [-0.078411, 0.930809, 0.147602],
                [0.004733, 0.691367, 0.303900],
            ],
        }
    }
}

/// The color as seen with a color vision deficiency (severity 1.0, on linear RGB).
pub fn simulate(x: Rgb, view: Cvd) -> Rgb {
    let v = x.linear();
    let m = view.matrix();
    Rgb::from_linear([0, 1, 2].map(|i| sum((0..3).map(|j| m[i][j] * v[j]))))
}

/// `t` parts of `a` over `b`, mixed in linear light.
pub fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let (la, lb) = (a.linear(), b.linear());
    Rgb::from_linear([0, 1, 2].map(|i| t * la[i] + (1.0 - t) * lb[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let c = Rgb::parse("#e36c65").unwrap();
        assert_eq!(c.hex(), "#e36c65");
        assert_eq!(Rgb::parse("e36c65"), None);
        assert_eq!(Rgb::parse("#e36c6"), None);
    }

    #[test]
    fn black_and_white() {
        assert!((contrast(Rgb::BLACK, Rgb::WHITE) - 21.0).abs() < 1e-12);
        assert_eq!(oklch_to_rgb(1.0, 0.0, 0.0).rgb, Rgb::WHITE);
        assert_eq!(oklch_to_rgb(0.0, 0.0, 0.0).rgb, Rgb::BLACK);
    }

    #[test]
    fn clipping_reduces_chroma_only() {
        let m = oklch_to_rgb(0.9, 0.3, 30.0);
        assert!(m.cut > 0.2, "cut {}", m.cut);
        assert!(in_gamut(0.9, m.c, 30.0));
        assert!(!in_gamut(0.9, m.c + 0.001, 30.0));
        let back = m.rgb.oklch();
        assert!((back[0] - 0.9).abs() < 0.01);
    }
}
