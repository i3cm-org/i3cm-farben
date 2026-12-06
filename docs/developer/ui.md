# User interface and icons

The final spelling of the CSS custom properties and the exact contract with the UI frame
(function name, change event, caching) are agreed with the frame; this page lists the values the
module provides.

## How a scheme reaches the page

1. When the frame starts, before the first page, it loads the module's browser code
   (`i3cm/ui/colors.ts`).
2. That code calls `resolve` and returns the result.
3. The frame applies the result as CSS custom properties.
4. When the choice changes, the module signals the frame, and the frame applies the new result.
5. If resolution fails, the frame keeps its visible fallback look.

The browser code caches the last result under its `etag`. How it learns that the choice or a
version has changed is still open.

## Values for CSS

| CSS custom property | Source in the `resolve` result |
|---|---|
| `--i3cm-paper` | `paper` |
| `--i3cm-c<n>` for n = 0 … `length` − 1 | `colors[n].base` |
| `--i3cm-module-surface`, `-selected`, `-header`, `-hover`, `-pressed`, `-border`, `-text` | `colors[s].roles`, s = the module's start number modulo `length` |
| `--i3cm-module-row-hover`, `--i3cm-module-focus` (not yet fixed) | `colors[s].roles.rowHover`, `.focus` |
| `--i3cm-module-on-surface`, `-on-selected`, `-on-header`, `-on-hover`, `-on-pressed` | the text color named in `colors[s].on` |
| `--i3cm-module-near-1`, `--i3cm-module-near-2` | `colors[s − 1].base`, `colors[s + 1].base`: gentle variants of the module color |
| `--i3cm-text`, `--i3cm-text-muted`, `--i3cm-text-inverse`, `--i3cm-text-disabled` | `text` |
| `--i3cm-signal-<key>`, `--i3cm-signal-<key>-text`, `--i3cm-signal-<key>-surface` | `signals` |

The values for light and dark are both in the result. The frame chooses based on the person's
`mode`: `system` follows the device setting.

## Colors in icons

SVG icons carry no fixed color values ([decision 0017](../decisions/0017-icon-colors-only-through-variables.md)). They may use only these values:

- `currentColor`,
- `none`,
- `var(--i3cm-…)` with a name from the table above, where `<n>` is at most 47 and `<key>` is one of the 16 signal class keys.

**Open question:** whether the kernel's type compiler checks icons against this list, or the
module's own check does.

## Signals

- A signal always shows its icon together with its color. Color never carries a meaning alone.
- Signals are never placed on a module header.

## TypeScript types

`i3cm/ui/resolved.ts` declares the shape of the `resolve` and `check` results (`ResolvedScheme`,
`CheckResult`). The frame and other modules can import these types.
