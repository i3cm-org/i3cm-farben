# Color rules

These rules are implemented in the crate [`colors-logic`](../../ops/logic); every value of the
built-in schemes is covered by reference tests. The attributes the rules read are described in
[types.md](types.md), the results in [operations.md](operations.md#resolve).

## Foundations

| What | Rule |
|---|---|
| Color model | OKLab and OKLCH after Björn Ottosson (2020) ([decision 0002](../decisions/0002-oklch-notation-srgb-derived.md)) |
| Contrast | WCAG 2 contrast ratio |
| Color distance ΔE | Euclidean distance in OKLab, times 100 (rule of thumb: from about 2 a difference is visible, from about 10 it is clear) |
| Color vision deficiencies | matrices of Machado, Oliveira and Fernandes (2009), severity 1.0, applied to linear RGB of the 8-bit values, per mode |
| Mixing | in linear light |

The arithmetic follows these rules:

- **Precision:** computed in 64-bit floating point. The inputs are the notated values in the [precision of their type](types.md#numbers-and-precision).
- **Rounding:**
  - After clipping, the chroma of a base color (light and dark) is rounded to five decimals before the shades are computed from it. The lightness of the dark base color goes on unrounded and is rounded only in the output.
  - Contrast, ΔE and the deficiency views are computed from the 8-bit sRGB values, not from unrounded values.
  - Output: L and C with five decimals, h with two, contrast with two, ΔE with one. This holds for every field, including the L of `muted`, `disabled` and the signal text.
  - Rounding is to the exact value of the floating-point number; a true half rounds to the even digit.

How far the results are the same on every platform is described under
[determinism](../architecture.md#determinism).

## Clipping

If a color lies outside sRGB:

- L and h stay fixed, and C is reduced by bisection (40 steps).
- Every reduction larger than 0.002 is reported (compared after rounding the reduction to five decimals, as results show it) with its place, the target C and the actual C. This covers every color computed from notated values: base colors, shades and `rowHover` (checks [`clip.base` and `clip.shade`](checks.md#list-of-checks)), the paper and the text colors (`clip.text`), the signal colors, light and dark (`clip.signal`), and the steps of the [red–yellow–green scale](#red-yellow-green-scale) (`clip.scale`). Two values are not reported: the candidates tried while searching for the signal text (steps of a search), and the signal surface (a mix of 8-bit values, which is never clipped).
- L is limited to 0 … 1. This also holds for the dark base color before its shades are computed.
- A hue that would round to 360.00 is given as 0; h is always below 360.

## Shade rules

Each base scheme has six shade rules with an amount *a* and a chroma factor *f*
([decision 0004](../decisions/0004-fixed-roles-from-six-shade-rules.md)):

- **lighter:** L′ = L + a · (1 − L), C′ = C · f, h stays.
- **darker:** L′ = L · (1 − a), C′ = C · f, h stays.

The built-in schemes `standard`, `duet`, `vivid` and `rubric` use:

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

The dark base color is derived by rule ([decision 0006](../decisions/0006-dark-derived-by-rule-with-lock.md)):

- L_d = l0 + l1 · L, C_d = cf · C, h stays.
- Built-in schemes use l0 = 0.30, l1 = 0.45, cf = 0.85. `contrast` uses 0.28, 0.40 and 0.90.
- A color with `darkLock` uses its own dark values instead. A locked dark color outside sRGB is clipped and reported like any notated base color.

The six shades for dark are computed from the dark base color. In dark mode, "lighter" and
"darker" swap their roles (see the table below).

## Roles

The nine roles and their rules are the same for every scheme:

| Role | Light | Dark |
|---|---|---|
| `surface` | `muchLighter` | `muchDarker` |
| `selected` | `lighter` | `darker` (by rule, not by mixing; [decision 0015](../decisions/0015-selection-by-shade-rule.md)) |
| `header` | base color | base color |
| `hover` | away from the header text: `slightlyLighter` if the header text is dark, `slightlyDarker` if it is light | same |
| `pressed` | away from the header text: `lighter` if the header text is dark, `darker` if it is light | same |
| `border` | `darker` | `lighter` |
| `text` (text in module color) | `muchDarker` | `muchLighter` |
| `rowHover` | midpoint of surface and selected (rule below) | same |
| `focus` | as border | as border |

**Hover and pressed** move away from the header's text color
([decision 0004](../decisions/0004-fixed-roles-from-six-shade-rules.md)). The text color therefore
does not change on hover, and contrast rises instead of falling. "The header text is dark" means
that on the header the applying text color (see [text colors](#text-colors)) is the dark one of
the mode or pure black; otherwise it is light.

**Row hover** lies midway between surface and selected:

- It is computed from the reported OKLCH values of `surface` and `selected` of the same mode, that is after clipping and rounded to five decimals, not from their target values: L = (L_surface + L_selected) / 2, C = (C_surface + C_selected) / 2. h is the same in both and stays.
- The result is then clipped and rounded like any shade.
- Example, `standard`, number 0, light: L 0.91794, target C 0.04283, actual C 0.04193, h 25°, `#ffdad6`.
- `rowHover` is a filled role: resolution names its text color (`on.rowHover`, `mutedOn.rowHover`), and the check [`text.contrast`](checks.md#list-of-checks) covers it.

**Focus** is the same value as `border`.

## Text colors

Each base scheme has four text colors per mode: `text`, `inverse`, `muted`, `disabled`. Like the
paper, they belong to the base scheme. Pure black (#000000) and white (#ffffff) are the fallback
text colors ([decision 0005](../decisions/0005-text-color-by-rule-with-black-and-white.md)).

On a filled role (`surface`, `selected`, `header`, `rowHover`):

1. The text color with the higher contrast of `text` and `inverse` applies.
2. If it does not reach 4.5:1, pure black or white applies, whichever gives more contrast.
   The applying text color therefore always reaches at least 4.5:1 on these four roles, pure
   black or white at least 4.58:1, so `text.contrast` can never report there.
3. No color is shifted to reach a contrast.

On `hover` and `pressed`:

- The text keeps the side of the header's text color, dark or light.
- The tinted text color of that side applies first. Pure black or white applies only if the tinted color does not reach 4.5:1.

`muted` applies only where `text` applies and where muted itself reaches 4.5:1; resolution names
this per role (`mutedOn`).

With `by: "rule"` the lightness of `muted` or `disabled` is searched:

- **Candidates:** a grey with the notated chroma and hue of the row (built in: chroma 0.014 for `muted`, 0.008 for `disabled`, hue 265°). Each candidate is clipped and rounded to 8 bits.
- **Range:** in light mode L runs upward from 0.200 to 0.899, in dark mode downward from 1.000 to 0.301, in steps of 0.001. The candidates are the exact thousandths, so the L of the result is exact.
- **`muted`:** the grounds are the paper and the role `surface` of all numbers of the mode (not `selected`, `header`, `hover`, `pressed`). A candidate holds if its smallest contrast over all grounds is at least 4.52:1.
- **`disabled`:** the ground is the paper only; a candidate holds at 3.0:1 or more. Disabled controls are exempt from the 4.5:1 rule, and at 4.5:1 disabled text could not be told from muted text.
- **Result:** the last candidate before the first one that does not hold. In light mode that is the lightest, in dark mode the darkest grey of the unbroken run from the start value.
- **If the start value itself does not hold:** the role takes the color of `text` of the same mode, the result lists the role in `ruleFailed`, and a finding with `where: "rule"` is reported: [`text.muted`](checks.md#list-of-checks) as `warning`, `text.disabled` as `note`. This does not occur in the built-in schemes.

## Signal scheme

Each signal class gives three values per mode ([decision 0007](../decisions/0007-signal-scheme-with-two-values-and-icons.md)).

| Value | Use | Rule |
|---|---|---|
| signal color | icon, border, basis of the surface | notated; at least 3.0:1 against paper (proposed, see the open question below) |
| signal surface | background of a signal | the 8-bit signal color mixed over the 8-bit paper in linear light: 10 % light, 6 % dark in the built-in scheme |
| signal text | text in signal color | by search, see below |

The signal text is searched as follows:

- **Start:** not the notated signal color but its 8-bit sRGB value, converted back to OKLCH (L, C, h), unrounded.
- **Candidates:** for k = 0 … 399, L_k = L − 0.002 · k in light mode or L + 0.002 · k in dark mode, with the same C and h, clipped and rounded to 8 bits. k = 0 is the signal color itself.
- **Result:** the first candidate that holds at least 4.55:1 on paper and on the signal surface. Its L is rounded only in the output, to five decimals.
- **If no candidate holds in 400 steps:** the signal text is the last candidate, the class carries `textFound: false`, and [`signal.text`](checks.md#list-of-checks) reports exactly one finding for the class, with `where: "<class> rule"`: a `violation` if the measured contrast of the last candidate is below 4.5:1 on paper or on the signal surface (the norm is missed), otherwise a `warning` (only the search's safety margin of 4.55 is missed).

The dark signal color is derived as:

- L_d = min(max, max(min, L + add)), C_d = cf · C, h stays.
- The built-in scheme uses add = 0.12, min = 0.68, max = 0.84, cf = 0.90.
- A locked class uses its own dark values.

Signals are never shown on a module header, so no value "signal on header" exists.

The paper belongs to the base scheme, so a signal scheme is always resolved with a base scheme:
the one named in the call, or else the tenant's default.

**Open question:** whether the signal color must hold 3.0:1 against paper for every class, and
whether the light classes `warning`, `hint` and `overdue` additionally get a minimum lightness,
is not yet decided. Until then 3.0:1 is the threshold of the check
[`signal.color`](checks.md#list-of-checks); a minimum lightness is not part of the module's rules.

## Red-yellow-green scale

A scale for traffic lights, progress and value scales: a value from 0 to 1 gets one of **five
steps**. Step 0 is red (bad, empty), step 4 green (good, full); the traffic light is steps 0, 2
and 4. Each step gives three values per mode, computed on the server like every other color and
delivered in the [`resolve`](operations.md#resolve) result as `scale`:

| Value | Use | Rule |
|---|---|---|
| `color` | bar, dot, border, filled cell | see below |
| `on` | text on `color` | `black` or `white`, whichever has more contrast on `color` (black on a tie); at least 4.58:1 |
| `surface` | tinted cell | `color` mixed over the paper in linear light with the signal scheme's surface share (`surfaceLight`, `surfaceDark`), as the signal surface; the base scheme's text color `text` stands on it |

The scale is derived by rule from three classes of the signal scheme; there is no attribute for
it. For step i = 0 … 4, with t = i / 4:

- **Anchors:** the classes `error` (red), `warning` (yellow) and `ok` (green). Only their chroma and hue enter: in light mode the notated `c` and `h`, in dark mode `cf` · `c` and `h` after the dark rule of the signal scheme, or `darkC` and `darkH` of a locked class. The lightness of the anchors does not enter.
- **Chroma and hue:** piecewise linear in OKLCH through the anchors, from `error` to `warning` for t ≤ 0.5 (share 2t) and from `warning` to `ok` after that (share 2t − 1). The hue takes the shorter arc in each half (at exactly 180° apart, downwards). The target chroma of the anchors is interpolated, not the clipped one.
- **Lightness:** a fixed ramp of the module, linear in t: in light mode from L 0.42 (step 0) to 0.60 (step 4), in dark mode from 0.64 to 0.88. Step 4 is the lightest in both modes. The ramp holds the scale in order of lightness in all views, also where hue no longer tells red from green (`deut`, `prot`). The dark ramp lies outside the bounds of the signal scheme's dark rule on purpose: within them, the steps would lie much closer together under color vision deficiencies.
- **Clipping:** each step is [clipped](#clipping) at fixed L and h; a reduction above 0.002 is reported as `clip.scale` with the place `scale <mode> <i>`.

Ramp, number of steps and anchors are fixed values of the module, not attributes, so a custom
signal scheme changes exactly chroma and hue of the three anchors. Whether the hues still run red,
yellow, green is the choice of the scheme: a `warning` whose hue makes the two halves run against
each other (for example `error` 27°, `warning` 300°, `ok` 135°) keeps the lightness order but is
no longer a red–yellow–green scale. The contrast of the scale against paper depends on the paper
of the base scheme, not on the signal scheme.

For the built-in `signal-standard-2` on the paper of the built-in base schemes (light `#ffffff`,
dark `#151619`):

| Step | Light `color` | `on` | `surface` | Dark `color` | `on` | `surface` |
|---|---|---|---|---|---|---|
| 0 | `#94000c` | white | `#f7f3f3` | `#de5c52` | black | `#401f20` |
| 1 | `#903d00` | white | `#f7f4f3` | `#ef7834` | black | `#45251b` |
| 2 | `#905700` | white | `#f7f5f3` | `#f69906` | black | `#472d18` |
| 3 | `#827400` | white | `#f6f6f3` | `#d8c64f` | black | `#3e391f` |
| 4 | `#5f903f` | black | `#f5f7f4` | `#b9e89d` | black | `#354330` |

The first edition, `signal-standard-1`, gives the same light steps. In dark mode its steps 1 to 3
are `#f1772e`, `#f69900` and `#d9c648` (surface of step 3 `#3e391e`), ΔE 0.5, 0.1 and 0.5 from
those above: the anchor `warning` of the second edition carries the dark chroma of its lock,
0.16655, where the first edition derives 0.17729 by the dark rule
([decision 0021](../decisions/0021-second-edition-of-signal-standard.md)).

In light mode the middle step is an ochre rather than a bright yellow: on white paper no yellow
reaches 3:1. In dark mode it is an amber.

**Where the scale may stand:** only on paper and on its own `surface`, like the signals; never on a
module header or a module surface. On the role `surface` of the built-in base schemes its contrast
drops to about 2.8:1 in light mode (step 4), below the 3:1 that [`scale.color`](checks.md#list-of-checks)
asks on paper.

The scale steps have the hue, not the lightness, of the signal colors of their classes. Where a
state is meant (an error, "in order"), use the signal class with its icon; the scale is for values.

## Start numbers

The start number of a module is set by the module developer in the module manifest
(`color.start`). It is a place on the wheel, not a fixed color: the module looks different in
each base scheme but keeps its place
([decision 0003](../decisions/0003-wheel-by-similarity-and-start-numbers.md)). The number is
taken modulo the wheel's length. The neighbors ±1 of the start number serve as gentle variants
of the module color.

Recommended sets of start numbers were computed over the six built-in base schemes. Each set has
a minimum circular distance of 3, so the neighbors ±1 of two modules never meet. The smallest ΔE
is taken over light and dark, each in the normal view and under deuteranopia, protanopia and
tritanopia:

| Modules | Recommended start numbers | Smallest ΔE | For comparison: regular grid | Smallest ΔE |
|---|---|---|---|---|
| 4 | 6, 13, 17, 23 | 3.4 | 0, 6, 12, 18 | 1.7 |
| 5 | 1, 4, 11, 16, 21 | 2.7 | — (24 is not divisible by 5) | — |
| 6 | 1, 4, 9, 12, 17, 22 | 2.3 | 0, 4, 8, 12, 16, 20 | 1.0 |
| 8 | 2, 5, 8, 11, 14, 17, 20, 23 | 0.8 | 0, 3, 6, …, 21 | 0.5 |

The sets are recommendations for module developers; the module only [checks](checks.md#what-each-check-reports)
the modules actually installed. The sets maximize the smallest distance; they can still produce
warnings in the start-number checks.

### Start numbers of the mandatory modules

The set for six modules is the assignment of the mandatory modules and of `projects`:

| Module | `color.start` |
|---|---|
| `tasks` | 1 |
| `dms` | 4 |
| `projects` | 9 |
| `mail` | 12 |
| `text` | 17 |
| `colors` | 22 |

Every pair keeps the circular distance 3, so neither `start.same` nor `start.near` reports. The
smallest ΔE of the set is 2.3; six modules on 24 places cannot do better. It lies below 3, so in
single schemes [`cvd.start`](checks.md#list-of-checks) gives warnings under color vision
deficiencies. The pairs below 3, all in deficiency views:

| Pair | Smallest ΔE | Where |
|---|---|---|
| 1 and 22 | 2.3 | `vivid`, light, `deut` |
| 4 and 22 | 2.4 | `vivid`, dark, `deut` |
| 1 and 9 | 2.5 | `office`, dark, `deut` |
| 9 and 12 | 2.5 | `rubric`, dark, `trit` |
| 1 and 4 | 2.7 | `rubric`, dark, `deut` |
| 1 and 12 | 2.8 | `duet`, dark, `deut` |
| 12 and 22 | 2.9 | `office`, dark, `deut` |

A further module should pick a number that keeps distance from these six; every additional
module lowers the smallest ΔE (best set for eight: 0.8). With six or more modules shown at once,
color alone hardly tells modules apart; icon and name do.
