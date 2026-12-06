# Architecture

## Parts and who does what

| Part | Provided by |
|---|---|
| Module-tenant configuration (`base:ModuleConfig` with `colorScheme`), settings per person (`base:PersonSettings`, `/v1/settings`), start number `color.start` in the module manifest, pages per level, freezing objects | kernel 0.12 |
| Types of color schemes, built-in schemes, color rules, checks, resolution to final values, the module's own pages, choice per tenant and per person | this module |
| Applying the values as CSS custom properties, the module area of each page, the light/dark switch in the person menu, a fallback look before sign-in or when resolution fails | the UI frame |

Two rules keep the parts apart:

1. **The frame computes no colors.** It does not know the scheme types. It receives final values
   from the module's `resolve` operation and sets them.
2. **The browser computes no colors.** All shades, the dark variant, sRGB values and check
   values come from the module's WebAssembly component on the server.

## One base scheme for the whole frame

The whole frame carries one base scheme at a time. A module is told apart by its start number,
not by a scheme of its own. The kernel's module configuration has a `colorScheme` attribute for
every module; this module evaluates it only for itself, as the tenant's default scheme
([decision 0014](decisions/0014-one-base-scheme-per-frame.md), proposed).

## Code layout

```
i3cm/                 declarative part, compiled by typecat
  index.ts            entry, re-exports the types
  types/colors.ts     types (see developer/types.md)
  ui/colors.ts        browser code: calls resolve, hands the result to the frame
  ui/resolved.ts      TypeScript types of the resolve and check results
  i18n/de.ftl, en.ftl texts
ops/                  Rust workspace
  logic/              pure Rust, no host calls: all color rules and checks
    data/builtin.json definitions of the built-in schemes
    tests/reference/  reference values for the unit tests
  component/          WebAssembly component (wasm32-wasip2) for the kernel's module world
```

The `logic` crate holds every rule and check. It has no host calls, so it can be tested on its
own. The `component` crate connects it to the kernel: operations, hooks and lifecycle.

## Data flow

1. On activation, the module creates the built-in schemes in every tenant and freezes them.
   It also creates the tenant's configuration with defaults.
2. A designer clones a scheme, changes notated values, and saves. The module validates the
   structure on save. Check results never block a save.
3. A person opens the UI. The frame calls the module's browser code. That code calls `resolve`
   and gets the final values for light and dark: wheel colors, shades, roles, text colors and
   signals.
4. The frame sets these values as CSS custom properties. Each module area uses the roles of
   its own start number.
5. The `main` page and agents call `check` and see the current findings, computed from the
   current state.

Derived values are never stored. Every resolution computes from the current notated values, so
there is nothing to keep in sync. The browser caches the last result under an `etag`, which
changes when the chosen schemes, their versions or the rules change; how the browser learns of
a change is still open.

## Determinism

The computation is designed so that the same input gives the same output on every host, byte for byte. The `logic` crate uses no
random numbers, no clock, no host floating-point functions and no hash-map order. Each result
carries `calc`, the version of the color rules. When a module release changes a rule, `calc`
goes up and the release notes name the affected roles.

## Multiple tenants

Schemes, configuration and settings are objects of the tenant. A scheme created in one tenant is
not visible in any other. Built-in schemes are created in every tenant as separate objects, so
references and clones are ordinary references.
