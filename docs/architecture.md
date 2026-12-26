# Architecture

This page describes the target design. Implemented so far are the logic crate with all color
rules, checks and the built-in schemes, the declarative part (types, manifest, view, texts,
page declarations, operations, hooks), and the runtime component with the operations `resolve`,
`check`, `preview` and `clone`, the hook `nameCopy` on copies, the hook `validate` on schemes and logos, the hook
`checkChoice` on configurations and on a person's choice, and the lifecycle hook `setup`; the content of the pages follows ([status](README.md)). The
sections below say where this matters.

## Parts and who does what

| Part | Provided by |
|---|---|
| Module-tenant configuration (`base:ModuleConfig` with `colorScheme`), settings per person (`base:PersonSettings`, `/v1/settings`), start number `color.start` in the module manifest, pages per level, freezing objects | kernel 0.12 |
| [Types](developer/types.md) of color schemes, [built-in schemes](developer/types.md#built-in-schemes), [color rules](developer/color-rules.md), [checks](developer/checks.md), [resolution](developer/operations.md#resolve) to final values, the module's own pages, [choice per tenant and per person](tenant-admin/README.md) | this module |
| Applying the values as [CSS custom properties](developer/ui.md#values-for-css), the module area of each page, the light/dark switch in the person menu, a fallback look before sign-in or when resolution fails | the UI frame |

Two rules keep the parts apart:

1. **The frame computes no colors.** It does not know the scheme types. It receives final values
   from the module's [`resolve`](developer/operations.md#resolve) operation and sets them.
2. **The browser computes no colors.** All shades, the dark variant, sRGB values and check
   values come from the module's WebAssembly component on the server
   ([decision 0009](decisions/0009-colors-computed-on-the-server.md)).

## One base scheme for the whole frame

The whole frame carries one base scheme at a time. A module is told apart by its
[start number](developer/color-rules.md#start-numbers), not by a scheme of its own. The kernel's module configuration has a `colorScheme` attribute for
every module; this module evaluates it only for itself, as the tenant's default scheme
([decision 0014](decisions/0014-one-base-scheme-per-frame.md), proposed).

## Code layout

```
i3cm/                 declarative part, compiled by typecat
  module.ts           manifest: name, start number, rooms, profiles, carrier, pages
  index.ts            entry, re-exports the types
  types/colors.ts     types (see developer/types.md)
  aspects/colors.ts   the view schemes
  ui/colors.html      templates of the pages main, choice and tenant
  ui/colors.ts        browser code: calls resolve, hands the result to the frame
  ui/resolved.ts      TypeScript types of the resolve, check, preview and clone results
  i18n/de.ftl, en.ftl texts
ops/                  Rust workspace
  logic/              pure Rust, no host calls: all color rules and checks
    data/builtin.json definitions of the built-in schemes
    tests/reference/  reference values for the unit tests
    tests/snapshot/   snapshots of the check and resolve results
  component/          WebAssembly component (wasm32-wasip2) for the kernel's module world
    src/host.rs       the host functions as a trait; the binding to the kernel in src/lib.rs
    src/setup.rs      the lifecycle hook setup
    src/check.rs      the data sources check and preview
    src/clone.rs      the operation clone and the hook nameCopy, which gives a copy its key
    src/resolve.rs    the data source resolve: the person's settings as the caller, the tenant's
                      choice as the module's own account, the logo, the etag; the rule for what a
                      person may choose, which checkChoice shares
    src/validate.rs   the hook validate on schemes and logos
    src/choice.rs     the hook checkChoice on configurations and on a person's choice
    src/read.rs       reading: parameters, stored schemes, editions, the tenant's default, modules
    src/fake.rs       a fake kernel for the unit tests of the flows
    tests/snapshot/   a snapshot of a whole resolve result
  wit/module.wit      the kernel's WIT world i3cm:module@0.12.0, pinned with its checksum
test/ui/              type check of i3cm/ui/resolved.ts against the snapshots (TypeScript)
```

The [`logic`](../ops/logic) crate (`colors-logic`) holds every rule and check. It has no host
calls, so it can be tested on its own. The [`component`](../ops/component) crate
(`colors-component`) connects it to the kernel: [operations](developer/operations.md), hooks and
lifecycle. The kernel calls its export `run(conn, op, params)`, which dispatches by the
operation's name. The flows of the component (which host function runs in which order and as
which account) are written against a trait `Host` with one method per host function. In the
component the WIT binding implements it and does nothing else; natively the unit tests run the
flows against a fake kernel that records every call and the account that made it, and that
fails where the kernel fails (all `order` calls of an operation in one open order, all or
nothing; the checks at the end of the operation's order, with the keys an `order` call shares
with other objects reported as `conflicts`; links checked against the types; rights taken from
the manifest's profiles; reads limited to what the account may read; rooms in views only for an
account that may read the room; no writes in a data source; the module list of `modules()`)
([decision 0023](decisions/0023-pinned-wit-file-and-fake-host.md)). The version of the module is
one value: the Cargo workspace, `version` in `i3cm/module.ts` and the release tag, compared in
CI.

**Built so far:** `ops/logic/` with the built-in schemes, the reference values and the
[SVG logo check](developer/types.md#svg-check), the reading of a `preview` definition
([`read_definition`](developer/operations.md#preview)),
`i3cm/ui/resolved.ts` with its type check in `test/ui/`, the declarative part of `i3cm/`
(manifest, types, view, texts, page templates without content, the operations with the hooks of
`validate`, `checkChoice` and `setup`), checked by `typecat` in CI, and `ops/component/` with the operations
[`resolve`](developer/operations.md#resolve), [`check`](developer/operations.md#check),
[`preview`](developer/operations.md#preview) and [`clone`](developer/operations.md#clone), the
hooks [`validate`](developer/operations.md#validate) and
[`checkChoice`](developer/operations.md#checkchoice), the lifecycle hook
[`setup`](developer/operations.md#setup) and the
[error form](developer/operations.md#error-form).
`i3cm/ui/colors.ts` and the content of the pages follow.

## Data flow

Of this flow, the computations behind steps 1 to 5 (definitions of the built-in schemes,
validation, reading a definition, cloning, resolution, checks) are implemented in the logic crate, and the types the
objects are stored as are declared. Step 1 runs in the component, and so does the check on save in
step 2 (the hook `validate`). The frame and the content of the pages are not built yet.

1. On activation, the module creates the seven [built-in schemes](developer/types.md#built-in-schemes)
   in every tenant and freezes them. It also creates the tenant's configuration with defaults
   ([`setup`](developer/operations.md#setup)).
2. A designer [clones](developer/operations.md#clone) a scheme, changes notated values, and
   saves. The module [validates the structure](developer/operations.md#validate-errors) on save.
   Check results never block a save ([decision 0008](decisions/0008-checks-are-live-views.md)).
3. A person opens the UI. The frame calls the module's browser code
   ([user interface](developer/ui.md)). That code calls `resolve` and gets the final values for light and dark: wheel colors, shades, roles, text colors and
   signals.
   When a person chooses a scheme, the hook [`checkChoice`](developer/operations.md#the-choice-of-a-person)
   lets the choice be saved only if it is the default or allowed, by the rule `resolve` applies. While
   high contrast is on, the tenant's contrast scheme goes before the choice.
4. The frame sets these values as CSS custom properties. Each module area uses the roles of
   its own start number.
5. The `main` page and agents call [`check`](developer/operations.md#check) and see the current
   findings, computed from the current state.

Derived values are never stored. Every resolution computes from the current notated values, so
there is nothing to keep in sync. The browser caches the last result under an `etag`, which
changes when the chosen schemes, their versions, the choice, the logo or the rules change. The
browser code passes its last `etag` to `resolve` when the frame starts and after a change of
the choice; if nothing changed, `resolve` answers `unchanged` without computing
([`resolve`](developer/operations.md#resolve)).

## Determinism

The computation is designed to be deterministic: the same input is meant to give the same
output wherever the module runs. The `logic` crate uses no random numbers, no clock and no
hash-map order, and it takes its mathematical functions (power, sine, cosine, square root) from
a fixed pure-Rust library that is compiled into the crate, and so into the future component,
not from the host. Contrast, ΔE and
the deficiency views are computed from the 8-bit sRGB values, and rounding follows one fixed
rule ([color rules](developer/color-rules.md#foundations)).

What is verified: the reference tests compare every rounded result of the built-in schemes with
reference values produced by an independent implementation of the same rules. That
implementation uses another mathematics library, so agreement is established for the rounded
values, not for the last bit of intermediate results. A difference of one unit at a rounding
boundary on another platform is unlikely but not excluded.

Each result carries `calc`, the version of the color rules. When a module release changes a
rule, `calc` goes up and the release notes name the affected roles. A release that only adds
values (such as the red–yellow–green scale) leaves every existing value and `calc` unchanged; the
release notes name the new fields.

## Multiple tenants

Schemes, configuration and settings are objects of the tenant. A scheme created in one tenant is
not visible in any other. Built-in schemes are created in every tenant as separate objects
(seven in a fresh tenant: six base schemes and the signal scheme; every later edition adds one
object, see [decision 0018](decisions/0018-families-and-editions.md)), so references and clones
are ordinary references.
