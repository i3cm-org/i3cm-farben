# Checks

Every check is a live view. It computes from the current state of the scheme and, where named,
from the modules installed in the tenant. Nothing is stored. The `main` page shows the results
for each scheme; agents and other modules read them through the operation
[`check`](operations.md#check).

Check results never block saving or choosing a scheme
([decision 0008](../decisions/0008-checks-are-live-views.md)). A finding is information for the
designer. Only structural errors are rejected (see [operations.md](operations.md#validate-errors)).

The thresholds are fixed values of the module and the same for all schemes, so results can be
compared ([decision 0016](../decisions/0016-fixed-thresholds.md), proposed).

## Levels

| Level | Meaning |
|---|---|
| `violation` | a fixed norm is missed (for example WCAG 4.5:1 for text) |
| `warning` | a value is outside the recommended range |
| `note` | worth knowing, no action required |

The level of a finding follows the rounded value, the one shown in the finding (contrast with two
decimals, ΔE with one, a reduction of C with five): a contrast that rounds to 4.50 is not below
4.5:1.

## List of checks

The column "Finding if" names the condition under which a finding is reported.

| Check | What | Finding if | Level |
|---|---|---|---|
| `text.contrast` | applying [text color](color-rules.md#text-colors) on `surface`, `selected`, `header`, `hover`, `pressed`, `rowHover`; text in module color on surface and on paper | below 4.5:1 | `violation` |
| `text.muted` | `muted` on paper and on the roles `surface`, `selected`, `header` and `rowHover` of every number, there only where resolution says `mutedOn: true` (not on `hover` and `pressed`) | below 4.5:1 | `violation` |
| `text.muted` | the rule for `muted` found no value | — | `warning`, `where: "rule"`, no `limit` |
| `text.disabled` | `disabled` on paper; the value is always named in the summary | below 3.0:1, or the rule found no value (`where: "rule"`) | `note` |
| `surface.paper` | surface against paper | ΔE below 2 | `warning` |
| `surface.selected` | selected against surface | ΔE below 5 | `warning` |
| `border.contrast` | border against surface and against paper; likewise focus | below 3.0:1 (WCAG 1.4.11) | `violation` |
| `neighbor.step` | ΔE between number n and n + 1 around the whole wheel, including last to 0; normal view, per mode | largest step of the mode above 12 | `warning` |
| `neighbor.step` | the same in the views `deut`, `prot`, `trit`, per mode and view (six values) | largest step above 12 | `note` |
| `start.same` | two active modules with the same start number (modulo `length`); no `mode` | equal | `warning`; the three following checks are dropped for this pair |
| `start.near` | circular distance of two different start numbers (the neighbors ±1 would meet); no `mode` | below 3 | `warning` |
| `start.distance` | per pair of start numbers, the smallest ΔE of the base colors over light and dark, normal view (two values) | below 3 | `warning` |
| `start.distance` | the same | 3 to below 7 | `note` |
| `cvd.start` | per pair, the smallest ΔE over light and dark in the views `deut`, `prot`, `trit` (six values) | below 3 | `warning` |
| `cvd.start` | the same | 3 to below 7 | `note` |
| `clip.base` | [clipping](color-rules.md#clipping) of a notated base color (light or dark) | reduction above 0.002 | `warning` |
| `clip.shade` | clipping of a shade or of `rowHover` | reduction above 0.002 | `note` |
| `clip.text` | clipping of the paper or of a notated text color (`text`, `inverse`; `muted` and `disabled` with `by: "value"`), per mode | reduction above 0.002 | `warning` |
| `clip.text` | clipping of `muted` or `disabled` found by the rule (`by: "rule"`) | reduction above 0.002 | `note` |
| `clip.signal` | clipping of a signal color, light or dark (derived or locked); signal schemes only | reduction above 0.002 | `warning` |
| `signal.color` | signal color against paper | below 3.0:1 (WCAG 1.4.11; proposed, see [the open question](color-rules.md#signal-scheme)) | `violation` |
| `signal.text` | signal text on paper and on signal surface | below 4.5:1 | `violation` |
| `signal.text` | the search found no candidate and the last one is below 4.5:1 on paper or on the signal surface | `limit` 4.5 | `violation`, `where: "<class> rule"` |
| `signal.text` | the search found no candidate, but the last one holds 4.5:1 | `limit` 4.55 | `warning`, `where: "<class> rule"` |
| `signal.distance` | per pair of signal colors, the smallest ΔE over light and dark, normal view | below 7 | `warning` |
| `signal.cvd` | per pair, the smallest ΔE over light and dark in the views `deut`, `prot`, `trit` | below 7 | `note`: the icon tells classes apart |
| `scale.color` | the color of each step of the [red–yellow–green scale](color-rules.md#red-yellow-green-scale) against paper and against its own surface, per mode; signal schemes only | below 3.0:1 (WCAG 1.4.11) | `violation` |
| `scale.step` | the smallest ΔE between neighboring steps of the scale, per mode and view (eight values) | below 3 | `warning`, also in the deficiency views: unlike the signal classes, no icon tells the steps apart |
| `scale.order` | whether the lightness of the shown color (OKLab L of the 8-bit value; in a deficiency view of the simulated value) rises strictly from step 0 to 4, per mode and view | not strictly rising; `value` is the first step that is not lighter than the one before | `warning`, no `limit` |
| `clip.scale` | clipping of a step of the scale | reduction above 0.002 | `note` |

If the search for the signal text finds no candidate, `signal.text` reports exactly one finding
for the class, with `where: "<class> rule"` (for example `ok rule`) and the smaller of the two
measured contrasts as value; the findings per ground are not reported in addition
([signal scheme](color-rules.md#signal-scheme)).

## How findings are counted

The deficiency views are computed per mode, light and dark separately. With the normal view that
gives eight combinations of mode and view.

- **Checks per number or class** (`text.*`, `surface.*`, `border.contrast`, `clip.*`, `signal.color`, `signal.text`): one finding per number or class, role, ground and mode.
- **`neighbor.step`:** at most one finding per mode and view, the largest step with its place.
- **`scale.step`, `scale.order`:** at most one finding per mode and view: the smallest step between neighbors with its place, or the first step that is not lighter than its predecessor. `scale.color` reports per step, ground and mode.
- **Checks per pair** (`start.distance`, `cvd.start`, `signal.distance`, `signal.cvd`): at most one finding per pair and check. It carries the smallest value over the modes and views of the row above, together with the `mode` and `view` in which it occurs; if several are equally small, light comes before dark, then `deut`, `prot`, `trit`. With eight modules that is at most 28 findings per check, not 28 per mode and view.
- **Same start number:** only `start.same` reports for that pair; `start.near`, `start.distance` and `cvd.start` are dropped for it.
- **At most 100 per start-number check:** `start.same`, `start.near`, `start.distance` and `cvd.start` list at most 100 findings each, the worst ones: by level (`violation`, `warning`, `note`), then by the value as shown in the finding (smallest first), then in the order of the pairs; for `start.same` the order of the pairs alone decides. The listed findings keep the order of the pairs. The summary still counts all findings and computes `worst` over all pairs; `omitted` names how many are not listed. 100 covers every pair of 14 modules. The 100 are chosen while the pairs are computed, so at no time are more than 100 candidates per check held, whatever the number of modules; a candidate gets its place with the module names only once it is listed. All other checks are bounded by the 48 numbers and 16 classes and are not limited.
- **`summary`:** names per check the number of findings per level and, in the list `worst`, the worst value per mode and view. `start.same` and `start.near` do not depend on the mode; `start.near` appears there with the view `normal` and without a mode. Values are named even when they cause no finding. `scale.order` has no measured value and therefore no `worst`, only the counts.

The shape of the result and the forms of `where` are described in [operations.md](operations.md#check).

## What each check reports

- **Text and surfaces:** each finding names the number, the mode, the role, the applying text color and the value. On `surface`, `selected`, `header` and `rowHover` `text.contrast` can never report, because the applying text color always reaches 4.5:1 there (pure black or white at least 4.58:1); a finding can only come from text in module color and, in custom schemes with unusual values, from `hover` and `pressed`.
- **Neighbor step:** shows whether the wheel is ordered by similarity and closed. The result always names the mean step and the largest step with its place, per mode and view (field `neighbor`). A finding is reported only for a largest step above 12: as `warning` in the normal view, as `note` in a deficiency view.
- **Start numbers:**
  - Each module's start number comes from its manifest, never from the scheme. Every module sets its own number; the mandatory modules use an [agreed assignment](color-rules.md#start-numbers-of-the-mandatory-modules).
  - Checked are the modules actually active in the tenant, against the checked base scheme.
  - Each pair finding names the two modules, their numbers, the smallest ΔE and the mode and view in which it occurs.
  - A module that names no start number (`start: null`) is left out of the four start-number checks; the result counts such modules (`modulesWithoutStart`). If the source of the module list cannot tell such a module from one with start number 0, `start.same` reports it.
  - Without a list from the caller, [`check`](operations.md#check) reads the active modules from the kernel; a module switched off in the tenant does not count, and neither does the kernel itself, which the kernel lists as the module `base` without a start number: it has no place on the color wheel, so it is neither checked nor counted in `modulesWithoutStart` or towards the six modules of `remark`. Only if the kernel cannot give the list are the four checks `skipped` rather than passed.
  - With more than six active modules, the result says in `remark` that color alone may no longer tell them apart and that icon and name do.
- **Red–yellow–green scale:** checked with every signal scheme, against the paper of the base scheme it is checked with.
  - The lightness of each step is fixed by the module; a signal scheme changes only chroma and hue of the scale ([rules](color-rules.md#red-yellow-green-scale)). On the paper of the built-in base schemes `scale.color` therefore never reports, whatever the signal scheme: over every hue and a chroma of 0.05 to 0.5 the smallest contrast is 3.39:1 on the own surface and 3.66:1 on paper in light mode, 3.75:1 and 4.55:1 in dark mode.
  - A finding of `scale.color` comes from the paper of a custom base scheme: in light mode a paper darker than about `#ededed`, in dark mode one lighter than about `#333333`. Only the base scheme can fix it, with a lighter paper in light mode or a darker one in dark mode; the signal scheme cannot. The finding itself carries no hint and no link: the module's text `check-scale-color-hint` names the paper as the only fix. The `main` page, which comes with the browser code, is to show the checks of the tenant's signal scheme against the paper of every custom base scheme for this reason, with that text and a link to the base scheme it checked against.
  - In the normal view `scale.order` cannot report, because the ramp sets the lightness. `scale.step` and `scale.order` catch custom signal schemes whose anchors run against the ramp under a color vision deficiency, for example `error` at hue 120, `warning` at 345 and `ok` at 0, where the order breaks in `prot` (light mode).
- **Color vision deficiencies:** the `main` page shows the wheel and the signal classes in all four views. The colors of the deficiency views come from the field `views` of the check result, because the browser computes nothing; for the red–yellow–green scale, the result of a signal scheme carries them in `scaleViews`, so a finding of `scale.step` or `scale.order` can be shown with the colors it was measured on.
- **Clipping:** every value clipped by more than 0.002 gives a finding; its `value` is the reduction of C, rounded to five decimals, and the threshold applies to that rounded value: a reduction just above 0.002 that rounds to 0.002 gives no finding, is not listed in `clipped` and is not counted in `worst`. The [`resolve`](operations.md#resolve) result lists the same values in `clipped` with their place, the target C and the actual C. The page marks clipped fields.
  - Base colors and signal colors give a `warning`, also where they are derived for dark mode: they are the colors that make up the scheme.
  - A step of the red–yellow–green scale gives a `note` (`clip.scale`), like a shade: it is a derived value whose lightness the module fixes.
  - The paper and the notated text colors give a `warning` too (`clip.text`). A gray that the rule for `muted` or `disabled` found gives only a `note`: the rule picked it among clipped 8-bit candidates for its contrast, so the reduction changes nothing the rule promises. If the rule found no value, the role takes the color `text`, which is not reported again.

A signal scheme is checked on the paper of a base scheme: the one the caller names, or else the
tenant's default base scheme, which the result names in `base` ([`check`](operations.md#check)).
The logic library on its own, which knows no tenant, falls back to the newest built-in `standard`
scheme; the operation always passes a base scheme.

## Built-in schemes

None of the built-in schemes has a finding of level `violation`; this is part of the acceptance
tests. The smallest text contrasts of the base schemes lie between 4.52:1 and 4.67:1. Their
largest neighbor step in the normal view is 11.0 (`duet`, light); under color vision
deficiencies it stays below 12 as well (`duet`, light: 11.2, 11.9 and 11.5).

Paper and text colors of the built-in base schemes are not clipped. The second edition of the
signal scheme, `signal-standard-2`, has no finding `clip.signal`; its largest reduction is 0.00055
(`waiting`, dark), below the threshold. The first edition, `signal-standard-1`, has 13 findings
`clip.signal` (`warning`) in 9 of its 16 classes, the largest a reduction of 0.06565 (`new`,
dark): its notated values ask for more chroma than sRGB shows. Both editions show the same colors
and give the same values in `signal.color`, `signal.text`, `signal.distance` and `signal.cvd`
([decision 0021](../decisions/0021-second-edition-of-signal-standard.md)).

The red–yellow–green scale of both editions has no finding `scale.color`, `scale.step` or
`scale.order` on the paper of any built-in base scheme: the smallest contrast is 3.51:1 in light
mode and 4.01:1 in dark mode (each against the step's own surface), the smallest step between
neighbors 4.1 (`trit`, light). In dark mode the smallest neighbor steps differ slightly between
the editions because the dark anchor `warning` differs: 8.4, 5.9, 8.6 and 5.3 (`normal`, `deut`,
`prot`, `trit`) for `signal-standard-2`, 8.4, 5.7, 8.4 and 5.0 for `signal-standard-1`.
`signal-standard-2` has four findings `clip.scale` (`note`), steps
0 to 3 in light mode (0.01221, 0.03346, 0.02761, 0.01606). `signal-standard-1` has five: steps 0
to 3 in light mode (0.01221, 0.06191, 0.08451, 0.04451) and step 2 in dark mode (0.00968).

With the agreed start numbers of the mandatory modules, `cvd.start` reports warnings in single
built-in schemes ([details](color-rules.md#start-numbers-of-the-mandatory-modules)).
