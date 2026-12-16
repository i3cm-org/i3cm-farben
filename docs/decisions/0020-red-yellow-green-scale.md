# 0020 — A red–yellow–green scale with a fixed lightness ramp

- Status: accepted
- Date: 2026-12-16

## Context

Traffic lights, progress bars and value scales need colors from red through yellow to green.
Left to each module, such colors would be computed in the browser, not checked, and would fold
together under color vision deficiencies: red and green differ mainly in hue, which `deut` and
`prot` do not see.

## Decision

1. The module derives a scale of **five steps** per mode from the signal classes `error`, `warning` and `ok` and delivers it in the result of `resolve` as `scale`, each step with `color`, `on` (black or white) and `surface` ([rules](../developer/color-rules.md#red-yellow-green-scale)).
2. The anchors give only chroma and hue, interpolated in OKLCH on the shorter arc. The lightness is a **fixed ramp** of the module (light 0.42 to 0.60, dark 0.64 to 0.88), so the scale is ordered in lightness in every view.
3. Five steps: the largest odd number whose neighbors stay more than ΔE 3 apart in every view; the middle is a step, and the traffic light is steps 0, 2 and 4.
4. Four checks: `scale.color` (3:1 against paper and own surface, `violation`), `scale.step` (ΔE below 3, `warning`), `scale.order` (lightness not strictly rising, `warning`) and `clip.scale` (`note`).
5. The scale is used only on paper and on its own surface, never on module headers or module surfaces.

## Alternatives considered

- **Interpolating L, C and h through the three signal colors:** the middle becomes the lightest step and the ends match in lightness; under `prot` in dark mode two steps lie only ΔE 0.3 apart.
- **A free number of steps or a continuous gradient:** from seven steps the smallest neighbor step falls below 3; a gradient would be computed in the browser or interpolated by CSS between values no check has seen.
- **Red–yellow–blue:** not better in the smallest neighbor step in light mode, and not the red–yellow–green order known from traffic lights; possible later as a second scale.
- **The ramp as an attribute of the signal scheme:** would need a new edition and data format of the built-in scheme, and the order under color vision deficiencies is computed for exactly this ramp.

## Consequences

- No new attribute; the data format and the built-in schemes stay unchanged, and so does `calc`. The result of `resolve` and the list of check names grow.
- A custom signal scheme changes only chroma and hue of the scale. Its contrast against paper depends on the paper of the base scheme: a finding of `scale.color` is fixed only there.
- The steps 0, 2 and 4 have the hue but not the lightness of their signal classes. Where a state is meant, the signal class with its icon is used; the scale is for values.
