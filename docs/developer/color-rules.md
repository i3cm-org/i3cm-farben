# Color rules

## Foundations

| What | Rule |
|---|---|
| Color model | OKLab and OKLCH after Björn Ottosson (2020) |
| Contrast | WCAG 2 contrast ratio |
| Color distance ΔE | Euclidean distance in OKLab, times 100 (rule of thumb: from about 2 a difference is visible, from about 10 it is clear) |
| Color vision deficiencies | matrices of Machado, Oliveira and Fernandes (2009), severity 1.0, applied to linear RGB |
| Mixing | in linear light |

The arithmetic follows these rules:

- **Precision:** computed in 64-bit floating point.
- **Rounding:**
  - After clipping, the chroma of a base color is rounded to five decimals before the shades are computed from it.
  - Contrast, ΔE and the deficiency views are computed from the 8-bit sRGB values, not from unrounded values.
  - OKLCH is given with five decimals (h with two), contrast with two, ΔE with one.
  - Halves round to the even digit.

## Clipping

If a color lies outside sRGB:

- L and h stay fixed, and C is reduced by bisection (40 steps).
- Every reduction larger than 0.002 is reported with its place, the target C and the actual C.
- L is limited to 0 … 1.

## Shade rules

Each base scheme has six shade rules with an amount *a* and a chroma factor *f*:

- **lighter:** L′ = L + a · (1 − L), C′ = C · f, h stays.
- **darker:** L′ = L · (1 − a), C′ = C · f, h stays.

The built-in `standard` scheme uses:

| Rule | kind | a | f |
|---|---|---|---|
| `muchLighter` | lighter | 0.88 | 0.22 |
| `lighter` | lighter | 0.62 | 0.50 |
| `slightlyLighter` | lighter | 0.18 | 0.95 |
| `slightlyDarker` | darker | 0.10 | 1.00 |
| `darker` | darker | 0.28 | 0.95 |
| `muchDarker` | darker | 0.52 | 0.80 |

`office` has softer rules, and `contrast` has stronger ones.

## Dark variant

The dark base color is derived by rule:

- L_d = l0 + l1 · L, C_d = cf · C, h stays.
- Built-in schemes use l0 = 0.30, l1 = 0.45, cf = 0.85. `contrast` uses 0.28, 0.40 and 0.90.
- A color with `darkLock` uses its own dark values instead.

The six shades for dark are computed from the dark base color. In dark mode, "lighter" and
"darker" swap their roles (see the table below).

## Roles

The roles and their rules are the same for every scheme:

| Role | Light | Dark |
|---|---|---|
| `surface` | `muchLighter` | `muchDarker` |
| `selected` | `lighter` | `darker` (by rule, not by mixing; [decision 0015](../decisions/0015-selection-by-shade-rule.md)) |
| `header` | base color | base color |
| `hover` (proposed) | away from the header text: `slightlyLighter` if the header text is dark, `slightlyDarker` if it is light | same |
| `pressed` (proposed) | away from the header text: `lighter` or `darker` | same |
| `border` | `darker` | `lighter` |
| `text` (text in module color) | `muchDarker` | `muchLighter` |
| `rowHover` (not yet fixed) | midway between surface and selected, in OKLCH | same |
| `focus` (not yet fixed) | as border | as border |

Hover and pressed move away from the header's text color (proposed, see [decision 0004](../decisions/0004-fixed-roles-from-six-shade-rules.md)). The text color therefore does not
change on hover, and contrast rises instead of falling.

## Text colors

Each base scheme has four text colors per mode: `text`, `inverse`, `muted`, `disabled`. Pure
black (#000000) and white (#ffffff) are the fallback text colors.

On a filled role (`surface`, `selected`, `header`):

1. The text color with the higher contrast of `text` and `inverse` applies.
2. If it does not reach 4.5:1, pure black or white applies, whichever gives more contrast.
   Pure black or white always reaches at least 4.58:1 there.
3. No color is shifted to reach a contrast.

On `hover` and `pressed`:

- The text keeps the side of the header's text color, dark or light.
- The tinted text color of that side applies first. Pure black or white applies only if the tinted color does not reach 4.5:1.

`muted` applies only where `text` applies and where muted itself reaches 4.5:1.

With `by: "rule"`:

- **`muted`:** In light mode it is the lightest grey of the notated hue that holds at least 4.52:1 on paper and on the surfaces of all numbers; in dark mode, the darkest such grey. The search moves in steps of 0.001 in L.
- **`disabled`:** the grey that holds at least 3.0:1 on paper. Disabled controls are exempt from the 4.5:1 rule, and at 4.5:1 disabled text could not be told from muted text.

## Signal scheme

Each signal class gives three values per mode.

| Value | Use | Rule |
|---|---|---|
| signal color | icon, border, basis of the surface | notated; at least 3.0:1 against paper |
| signal surface | background of a signal | signal color mixed over paper in linear light: 10 % light, 6 % dark |
| signal text | text in signal color | same hue and chroma as the signal color, starting from the signal color's 8-bit sRGB value; L moved in steps of 0.002 (darker in light mode, lighter in dark mode) until it holds at least 4.55:1 on paper and on the signal surface; if 400 steps do not reach it, the check `signal.text` reports a violation |

The dark signal color is derived as:

- L_d = min(max, max(min, L + add)), C_d = cf · C, h stays.
- The built-in scheme uses add = 0.12, min = 0.68, max = 0.84, cf = 0.90.
- A locked class uses its own dark values.

Signals are never shown on a module header, so no value "signal on header" exists.

The paper belongs to the base scheme, so a signal scheme is always resolved with a base scheme:
the one named in the call, or else the tenant's default.

## Start numbers

The start number of a module is set by the module developer in the module manifest
(`color.start`). It is a place on the wheel, not a fixed color: the module looks different in
each base scheme but keeps its place. The number is taken modulo the wheel's length.

Recommended start numbers were computed over the five built-in base schemes. Each set has a
minimum circular distance of 3, so the neighbors ±1 of two modules never meet. The smallest ΔE
is taken over light and dark and over deuteranopia, protanopia and tritanopia in both modes:

| Modules | Recommended start numbers | Smallest ΔE |
|---|---|---|
| 4 | 0, 5, 13, 18 | 4.3 |
| 6 | 1, 4, 9, 12, 17, 22 | 2.3 |
| 8 | 2, 5, 8, 11, 14, 17, 20, 23 | 0.8 |

The sets maximize the smallest distance; they can still produce warnings in the start-number
checks. A regular grid is worse: for six modules (0, 4, 8 … 20) its smallest ΔE is 1.6. With
more than six modules shown at once, color alone may no longer tell modules apart; icon and
name do.

**Open question:** which start numbers the mandatory modules use. As long as several of them
use the same number, the start-number checks report it in every tenant.
