# 0021 — The second edition of `signal-standard` notates what the first shows

- Status: accepted
- Date: 2026-12-20

## Context

The notated values of `signal-standard-1` ask for more chroma than sRGB can show in 9 of its 16
classes. The module [clips](../developer/color-rules.md#clipping) them at fixed lightness and hue
and reports each reduction above 0.002 as `clip.signal`: 13 warnings, the largest 0.06565
(`new`, dark). What the screen shows is correct; the notation is not. A built-in scheme is never
changed ([decision 0018](0018-families-and-editions.md)), so the remedy is a new edition.

## Decision

1. `signal-standard-2` is a new built-in object of the family `signal-standard` with `edition` 2. Rules (`darkRule`, `surfaceLight`, `surfaceDark`), class keys, groups and icons, and `l` and `h` of all 16 classes are those of the first edition.
2. **Only the chroma is reduced.** For each class the clipping of the module is applied to the notated value of the first edition (largest chroma in sRGB at fixed L and h, by bisection). Where that reduces the chroma at all, the second edition notates the displayed chroma, rounded down to five decimals so that it does not lie outside sRGB again; otherwise `c` stays. This changes `c` in seven classes: `done`, `info`, `new`, `progress`, `warning`, `hint` and `locked`.
3. **Eight classes carry a dark lock.** Dark mode follows the rule `cf` · `c`, so a smaller `c` would also change dark mode. In `done`, `progress`, `warning`, `hint` and `locked` the dark color would lose visible chroma (ΔE 2.7 to 4.1); in `new`, `overdue` and `rejected` the dark value would still be clipped by more than 0.002. These eight classes lock dark mode at the value the first edition shows: `darkL` is the lightness after the dark rule, `darkH` the hue, `darkC` the displayed dark chroma (rounded down to five decimals where it was clipped). `info` needs no lock: `cf` · `c` lies in sRGB and gives the same 8-bit color. The locks are kept on purpose: the same colors without warnings take priority over dark mode following the rule; what this means for clones is documented below.
4. With this, all 32 signal colors, signal texts and surfaces of the second edition are equal on 8 bit to those of the first. `signal.color`, `signal.text`, `signal.distance` and `signal.cvd` give the same values. There is no `clip.signal`; the largest remaining reduction is 0.00055 (`waiting`, dark), below the threshold.
5. A fresh tenant gets only the second edition. An existing tenant gets it as an additional object on upgrade; its configuration is not rewritten, and a reference to the first edition resolves to the newest edition of the family, as for every family, so the second edition applies by itself. All signal colors, signal texts and signal surfaces stay the same; only the dark red–yellow–green scale moves slightly (see Consequences). The first edition stays unchanged.

## Alternatives considered

- **Gamut mapping after CSS Color 4** (OKLCH, binary search on chroma with a ΔE tolerance, then per-channel clipping): accepts a candidate up to ΔEOK 0.02 outside sRGB and clips it channel by channel at the end. That last step shifts hue and lightness (up to 5.47° in `warning` and 0.0091 in L in `done`, light), lowers the smallest distance between two classes from 8.1 to 7.1 and the reserve of `signal.color` in light mode from 3.05 to 3.01. The clipping of the module already reduces only chroma; it is the gentle mapping that keeps hue, lightness and distances.
- **No dark locks, dark mode follows the rule:** five dark colors would change visibly and three warnings would remain, so the edition would neither keep the colors nor remove the warnings.
- **Changing `signal-standard-1` in place:** a built-in scheme is never changed.

## Consequences

- No new attribute, no new rule; `calc` and the data format stay 1. The package carries eight built-in objects; a fresh tenant still holds seven.
- The red–yellow–green scale is derived from the notated chroma of its anchors. In light mode all five steps stay equal; the reductions of steps 1 to 3 shrink and four `clip.scale` notes remain instead of five. In dark mode the anchor `warning` now carries the chroma of its lock (0.16655 instead of 0.17729): steps 1 to 3 move by ΔE 0.47, 0.10 and 0.52 (`#ef7834`, `#f69906`, `#d8c64f`), not visible to the eye, and the clipping of step 2 disappears. The smallest dark neighbor steps that `scale.step` reports shift accordingly: 8.4, 5.9, 8.6 and 5.3 (`normal`, `deut`, `prot`, `trit`) instead of 8.4, 5.7, 8.4 and 5.0; there is no finding in either edition.
- A clone of the second edition inherits the eight locks. Changing `l`, `c` or `h` of a locked class in the clone changes light mode only; dark mode stays at `darkL`, `darkC` and `darkH`. For `warning` this also holds for the dark scale, whose middle anchor keeps the locked chroma and hue. To let dark mode follow the rule again, switch off `darkLock` for that class. In the first edition every class follows the rule.
