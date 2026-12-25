# User interface and icons

The final spelling of the CSS custom properties and the exact contract with the UI frame
(function name, change event, place of the logo) are agreed with the frame; this page lists the
values the module provides. The user interface is not built yet (see the
[status](../README.md)).

## How a scheme reaches the page

1. When the frame starts, before the first page, it loads the module's browser code
   (`i3cm/ui/colors.ts`).
2. That code calls [`resolve`](operations.md#resolve) and returns the result.
3. The frame applies the result as CSS custom properties.
4. When the choice changes, the module signals the frame, and the frame applies the new result.
5. If resolution fails, the frame keeps its visible fallback look. If the kernel refuses the person their
   own settings, it does not fail: the result is the tenant's default with `settings.state`
   [`refused`](operations.md#the-settings-in-the-result).

The browser code caches the last result under its `etag`. When the frame starts and after a
change of the choice it calls `resolve` with that `etag`; if nothing has changed, `resolve`
answers `{ "etag": "…", "unchanged": true }` without computing, and the cached result stays in
use.

## Values for CSS

| CSS custom property | Source in the `resolve` result |
|---|---|
| `--i3cm-paper` | `paper` |
| `--i3cm-c<n>` for n = 0 … `length` − 1 | `colors[n].base` |
| `--i3cm-module-surface`, `-selected`, `-header`, `-hover`, `-pressed`, `-border`, `-text` | `colors[s].roles`, s = the module's [start number](color-rules.md#start-numbers) modulo `length` |
| `--i3cm-module-row-hover`, `--i3cm-module-focus` | `colors[s].roles.rowHover`, `.focus` |
| `--i3cm-module-on-surface`, `-on-selected`, `-on-header`, `-on-hover`, `-on-pressed`, `-on-row-hover` | the text color named in `colors[s].on` |
| `--i3cm-module-near-1`, `--i3cm-module-near-2` | `colors[s − 1].base`, `colors[s + 1].base`: gentle variants of the module color |
| `--i3cm-text`, `--i3cm-text-muted`, `--i3cm-text-inverse`, `--i3cm-text-disabled` | `text` |
| `--i3cm-signal-<key>`, `--i3cm-signal-<key>-text`, `--i3cm-signal-<key>-surface` | `signals` |
| `--i3cm-scale-<i>`, `--i3cm-scale-<i>-surface` for i = 0 … 4 (with the browser code) | `scale[i].color`, `scale[i].surface` |
| `--i3cm-scale-<i>-on` (with the browser code) | `text.black` or `text.white` of the mode, as named in `scale[i].on` |

The [roles](color-rules.md#roles) are the same for every scheme. `mutedOn` in the result says on
which roles muted text may be used (on `rowHover` of the built-in `standard` scheme, for
example, it may not).

The values for light and dark are both in the result. The frame chooses based on the person's
`mode`: `system` follows the device setting
([what a person decides](../tenant-admin/README.md#what-a-person-decides)).

**Open question:** how the frame's UI framework theme (brand ramp, neutrals) is fed. The
intention is a pure mapping of each theme token to one of the values above (base color and six
shades of number s for the brand ramp, paper and the text colors for the neutrals), because the
frame computes no colors. Whether that is enough, or whether `resolve` has to provide a ramp of
its own, is still being agreed with the frame.

## Logo

`resolve` names the [logo that applies](types.md#colorslogo) as `{ id, version }` or `null`.
The frame loads the image through the kernel's content path and shows it only as an image. Its
place in the frame is part of the contract with the frame. The module's pages upload a logo with
the media type `image/png` or `image/svg+xml`, without parameters; the hook
[`validate`](operations.md#validate) checks it when it is saved.

## Colors in icons

SVG icons carry no fixed color values ([decision 0017](../decisions/0017-icon-colors-only-through-variables.md)). They may use only these values:

- `currentColor`,
- `none`,
- `var(--i3cm-…)` with a name from the table above, where `<n>` is at most 47 and `<key>` is one of the 16 [signal class keys](types.md#colorssignalscheme-signal-scheme); the names of the scale (`--i3cm-scale-…`) are not for icons.

An icon that names `--i3cm-c<n>` with n at or above the `length` of the effective scheme gets
the value modulo `length`.

**Open questions:**

- `var(--i3cm-…)` only takes effect when the icon is part of the document (inline); an icon
  loaded as an image inherits no custom properties. How the frame embeds icons is still being
  agreed with the frame. Until then the rule above is stated for inline icons and for color
  values in presentation attributes (`fill`, `stroke`); it is not yet a guarantee that every
  icon follows the scheme.
- Whether the kernel's type compiler checks icons against this list, or the module's own check
  does.

## Signals

- A signal always shows its icon together with its color. Color never carries a meaning alone
  ([decision 0007](../decisions/0007-signal-scheme-with-two-values-and-icons.md)).
- Signals are never placed on a module header.
- Which class fits which state: [choosing a signal class for a state](signal-classes.md).

## Red-yellow-green scale

The [scale](color-rules.md#red-yellow-green-scale) gives five steps per mode for traffic lights,
progress and value scales: step 0 is red (bad, empty), step 4 green (good, full); the traffic
light is steps 0, 2 and 4.

- **Use the scale only on paper or on its own `surface`**, like the signals. Never place it on a
  module header or a module surface: even on the lightest module surface (role `surface`) its
  contrast drops to about 2.8:1, on `rowHover` and `selected` to below 2:1.
- The properties `--i3cm-scale-…` will be set by the browser code, which is not built yet; until
  then read the values from `scale` in the `resolve` result.
- Text on a step's `color` uses `--i3cm-scale-<i>-on`; text on its `surface` uses the scheme's
  `--i3cm-text`.
- The steps 0, 2 and 4 have the hue of the signal classes `error`, `warning` and `ok`, but not
  their lightness. Where a state is meant, use the signal class with its icon; the scale is for
  values.
- Without a signal scheme in the result, `scale` is empty.

Mapping a value to a step needs no color computation. The browser code will offer it as
`scaleStep(value, { invert, steps })` (it comes with the browser code, which is not built yet):

- Not a number (`null`, `undefined`, `NaN`, another type): the result is `null`; show the signal
  class `neutral`.
- Otherwise the value is limited to 0 … 1 (also `-Infinity` and `Infinity`), and with n = `steps`
  (5 or 3, default 5) k = min(n − 1, ⌊n · value + 10⁻⁹⌋). The small addition catches rounding at
  the borders (`0.1 * 6`, `1 - 0.8`).
- With `invert: true`, k = n − 1 − k: the way for "high is bad"; do not compute `1 - value`
  yourself.
- With n = 5 the step is k (ranges of 0.2 each, the top one includes 1); with n = 3 the step is
  2k, that is 0, 2 or 4, with ranges of a third each.

## TypeScript types

[`i3cm/ui/resolved.ts`](../../i3cm/ui/resolved.ts) declares the shape of the
[`resolve`](operations.md#resolve), [`check`](operations.md#check),
[`preview`](operations.md#preview) and [`clone`](operations.md#clone) results, without imports.
The frame and other modules can import these types.

| Type | What |
|---|---|
| `ResolvedValues` | the values the logic library computes: `calc`, `base`, `signal` (absent without a signal scheme), `light`, `dark`, `clipped` |
| `ResolvedScheme` | what `resolve` answers: `ResolvedValues` with `etag`, `mode`, `logo`, `settings` (`SettingsState`) and `id` and `version` of both schemes |
| `SettingsState` | whether the person's stored settings count: `state` is `read`, `none` or `refused`, the last with `function` |
| `ResolveUnchanged` | the answer `{ etag, unchanged: true }` to a call whose `etag` still holds |
| `ResolveResult` | `ResolvedScheme` or `ResolveUnchanged`; tell them apart by the field `unchanged` |
| `CheckResult` | what `check` answers; `check` in a finding is one of the 23 names of `CheckName`; a signal scheme's result carries the scale in the deficiency views as `scaleViews`, five colors (`ScaleColors`) per mode and view, and the base scheme it was checked on as `base` (`SchemeRef`, `{ id, version }`) |
| `PreviewResult` | what `preview` answers: `resolve` (`ResolvedValues`) and `check` (`CheckResult` without `scheme`, `version` and `link`) |
| `CloneResult` | what `clone` answers: `id`, `key` and `link` of the copy, and in `omitted` (`CloneOmitted`) what was left out, if anything; `key` is missing when it was generated and the caller may not read the copy |

The parts are exported too (`Finding`, `CheckSummary`, `CheckName`, `ResolvedMode`,
`ResolvedColor`, `ResolvedSignal`, `ResolvedScaleStep`, `ScaleText`, `ScaleColors`, `ResolvedText`, `ClipEntry`,
`ModeSetting` and others). Some
names are short and general (`Mode`, `View`, `Level`, `Hex`); importing the file as a namespace
(`import type * as colors from …`) keeps them apart from your own.

A new check is a new name in `CheckName`: code that switches over the names needs a default
branch. CI checks every snapshot of the library (`ops/logic/tests/snapshot/`, `check-*.json` and
`resolve-*.json`) and of the runtime component (`ops/component/tests/snapshot/`, `scheme-*.json`,
a whole `ResolvedScheme` with a logo) against these types, and rejects altered copies of them
([`test/ui/`](../../test/ui)).

## Pages and operations

The pages call the operations as the person who opens them; their content comes with the
browser code, which is not built yet. What they are to call:

- `main` checks each scheme with [`check`](operations.md#check) and shows the findings with the
  colors of `views` and `scaleViews`. It passes no `modules`: the operation reads the active
  modules itself. It checks the tenant's signal scheme once more against the paper of every
  custom base scheme (`check` with `base`), and links a finding to the scheme in `link` and to
  the paper in `base`. While a scheme is being edited it shows the values and findings of the
  unsaved state with [`preview`](operations.md#preview), for example the derived dark value
  before a lock is set. Its button for a copy calls [`clone`](operations.md#clone) and opens the
  copy through `link`.
- `choice` and `tenant` show the schemes a person or the tenant may choose; they call `check`
  where they show findings, and `resolve` for the colors themselves.
