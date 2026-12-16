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
5. If resolution fails, the frame keeps its visible fallback look.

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
place in the frame is part of the contract with the frame.

## Colors in icons

SVG icons carry no fixed color values ([decision 0017](../decisions/0017-icon-colors-only-through-variables.md)). They may use only these values:

- `currentColor`,
- `none`,
- `var(--i3cm-…)` with a name from the table above, where `<n>` is at most 47 and `<key>` is one of the 16 [signal class keys](types.md#colorssignalscheme-signal-scheme).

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

## TypeScript types

[`i3cm/ui/resolved.ts`](../../i3cm/ui/resolved.ts) declares the shape of the
[`resolve`](operations.md#resolve) and [`check`](operations.md#check) results, without imports.
The frame and other modules can import these types.

| Type | What |
|---|---|
| `ResolvedValues` | the values the logic library computes: `calc`, `base`, `signal` (absent without a signal scheme), `light`, `dark`, `clipped` |
| `ResolvedScheme` | what `resolve` answers: `ResolvedValues` with `etag`, `mode`, `logo` and `id` and `version` of both schemes |
| `ResolveUnchanged` | the answer `{ etag, unchanged: true }` to a call whose `etag` still holds |
| `ResolveResult` | `ResolvedScheme` or `ResolveUnchanged`; tell them apart by the field `unchanged` |
| `CheckResult` | what `check` answers; `check` in a finding is one of the 19 names of `CheckName` |

The parts are exported too (`Finding`, `CheckSummary`, `CheckName`, `ResolvedMode`,
`ResolvedColor`, `ResolvedSignal`, `ResolvedText`, `ClipEntry`, `ModeSetting` and others). Some
names are short and general (`Mode`, `View`, `Level`, `Hex`); importing the file as a namespace
(`import type * as colors from …`) keeps them apart from your own.

A new check is a new name in `CheckName`: code that switches over the names needs a default
branch. CI checks every snapshot of the library (`ops/logic/tests/snapshot/`, `check-*.json` and
`resolve-*.json`) against these types, and rejects altered copies of them
([`test/ui/`](../../test/ui)). The fields the runtime component adds (`etag`, `mode`, `logo`,
ids and versions in the resolve result, and `scheme`, `version` and `link` in the check result)
are not built yet.
