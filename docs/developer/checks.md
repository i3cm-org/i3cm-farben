# Checks

Every check is a live view. It computes from the current state of the scheme and, where named,
from the modules installed in the tenant. Nothing is stored. The `main` page shows the results
for each scheme; agents and other modules read them through the operation `check`.

Check results never block saving or choosing a scheme. A finding is information for the
designer. Only structural errors are rejected (see [operations.md](operations.md#validate-errors)).

The thresholds are fixed values of the module and the same for all schemes, so results can be
compared ([decision 0016](../decisions/0016-fixed-thresholds.md), proposed).

## Levels

| Level | Meaning |
|---|---|
| `violation` | a fixed norm is missed (for example WCAG 4.5:1 for text) |
| `warning` | a value is outside the recommended range |
| `note` | worth knowing, no action required |

## List of checks

| Check | What | Threshold | Level |
|---|---|---|---|
| `text.contrast` | applying text color on `surface`, `selected`, `header`, `hover`, `pressed`; text in module color on surface and on paper | ≥ 4.5:1 | `violation` |
| `text.muted` | `muted` on paper and on every surface where it applies | ≥ 4.5:1 | `violation` |
| `text.disabled` | `disabled` on paper | ≥ 3.0:1 | `note` |
| `surface.paper` | surface against paper | ΔE ≥ 2 | `warning` |
| `surface.selected` | selected against surface | ΔE ≥ 5 | `warning` |
| `border.contrast` | border and focus against surface and against paper | ≥ 3.0:1 (WCAG 1.4.11) | `violation` |
| `neighbor.step` | ΔE between number n and n + 1 around the whole wheel, including last to 0; light and dark, normal view | largest step ≤ 12 | `warning`; in the views `deut`, `prot`, `trit` the largest step is reported as `note` |
| `start.same` | two installed modules with the same start number (modulo `length`) | — | `warning` |
| `start.near` | circular distance of two start numbers | ≥ 3 | `warning` |
| `start.distance` | smallest ΔE per pair of start numbers, base color light and dark | < 3 warning, < 7 note | `warning` / `note` |
| `cvd.start` | the same in the views `deut`, `prot`, `trit` | < 3 warning, < 7 note | `warning` / `note` |
| `clip.base` | clipping of a notated base color (light or dark) | reduction > 0.002 | `warning` |
| `clip.shade` | clipping of a shade | reduction > 0.002 | `note` |
| `signal.color` | signal color against paper | ≥ 3.0:1 | `violation` |
| `signal.text` | signal text on paper and on signal surface | ≥ 4.5:1 | `violation` |
| `signal.distance` | ΔE between any two signal colors, light and dark | ≥ 7 | `warning` |
| `signal.cvd` | the same in the views `deut`, `prot`, `trit` | < 7 | `note`: the icon tells classes apart |

## What each check reports

- **Text and surfaces:** each finding names the number, the mode, the role, the colors and the value.
- **Neighbor step:** shows whether the wheel is ordered by similarity and closed. It reports the mean step and the largest step with its place, per mode; the threshold applies to the normal view.
- **Start numbers:**
  - Each module's start number comes from its manifest, never from the scheme.
  - Each pair finding names the two modules, their numbers, the smallest ΔE and the view in which it occurs.
  - As long as several mandatory modules use the same start number, `start.same` reports it in every tenant (open question: start numbers of the mandatory modules).
  - With more than six active modules, the summary says that color alone may no longer tell them apart and that icon and name do.
- **Color vision deficiencies:** the `main` page shows the wheel and the signal classes in all four views.
- **Clipping:** every clipped value is listed with its place, the target C and the actual C. The page marks clipped fields.

## Built-in schemes

None of the built-in schemes has a finding of level `violation`. This is part of the acceptance tests. Their smallest text contrasts lie between 4.52:1 and 4.67:1.
