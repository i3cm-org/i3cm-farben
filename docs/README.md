# Documentation

Reference documentation of the `colors` module of i3cm.

**Status.** These pages describe the module as specified. Implemented so far is the
pure logic library, the crate `colors-logic` ([code layout](architecture.md#code-layout)): resolution,
checks, structural validation, the reading of a `preview` definition, cloning and the effective
choice, with reference tests, and the
TypeScript types of the results (`i3cm/ui/resolved.ts`). The declarative module part is in place:
the [types](developer/types.md), the [manifest](developer/types.md#manifest) with start number,
rooms, profiles, carrier and pages, the [view](developer/types.md#view) and the texts. The runtime
component runs:

- the operations [`check`](developer/operations.md#check),
  [`preview`](developer/operations.md#preview) and [`clone`](developer/operations.md#clone);
- the data source [`resolve`](developer/operations.md#resolve);
- the hook [`nameCopy`](developer/operations.md#a-clone-without-this-operation) on the copies a clone makes;
- the lifecycle hook [`setup`](developer/operations.md#setup);
- the hook [`validate`](developer/operations.md#validate) on schemes and logos;
- the hook [`checkChoice`](developer/operations.md#checkchoice) on configurations and on a person's
  choice.

The content of the pages follows.

## Where to start

| You want to | Read |
|---|---|
| Understand what the module does and how its parts fit together | [architecture.md](architecture.md), then [decisions/](decisions/README.md) for why |
| Learn the types and their attributes, and which schemes are built in | [developer/types.md](developer/types.md) |
| Pick a start number for a module | [developer/color-rules.md](developer/color-rules.md#start-numbers) |
| Call the module from a program, an agent or another module | [developer/operations.md](developer/operations.md) |
| Know exactly how colors are computed | [developer/color-rules.md](developer/color-rules.md) |
| Read the results of the checks | [developer/checks.md](developer/checks.md) |
| Apply a scheme in a user interface or write an icon | [developer/ui.md](developer/ui.md) |
| Choose the signal class for a state of your module | [developer/signal-classes.md](developer/signal-classes.md) |
| Run an instance with the module | [operator/README.md](operator/README.md) |
| Choose the schemes of a tenant, grant rights | [tenant-admin/README.md](tenant-admin/README.md) |

## In one paragraph

A **color scheme** is an object with rules ([types](developer/types.md)). Every visible color
value is computed from those rules ([color rules](developer/color-rules.md)): the shades, the
roles such as surface or header, the text colors, the dark variant, the sRGB values and the
check results. There are two kinds of scheme:

- A **base scheme** is a color wheel ordered by similarity. A module is told apart from other
  modules by its [*start number*](developer/color-rules.md#start-numbers), a place on the wheel.
- A **signal scheme** gives 16 signal classes, such as *ok*, *warning* and *error*, a color, a
  text color and an icon each. From *error*, *warning* and *ok* the module derives a
  [red–yellow–green scale](developer/color-rules.md#red-yellow-green-scale) of five steps for
  traffic lights, progress and value scales.

Seven schemes are [built in](developer/types.md#built-in-schemes): six base schemes with 24
colors each and one signal scheme. They are read-only; to change one,
[clone](developer/operations.md#clone) it. The module [checks](developer/checks.md) every scheme
as a live view: text contrast, surfaces that are hard to tell apart, distance between the colors of
the installed modules, appearance under color vision deficiencies, and values clipped to the
sRGB gamut. A tenant chooses a default scheme and the alternatives its people may choose from.
Each person chooses their own scheme, light, dark or system mode, and high contrast
([tenant administration](tenant-admin/README.md)).

## Requirements

- **Kernel:** i3cm kernel 0.12 or later. The module uses three things the 0.12
  kernel brings: module-tenant configuration, settings per person and module, and module start
  numbers in the manifest.
- **Mandatory:** The module is a mandatory module, active in every tenant ([operation](operator/README.md)).

The kernel's documentation explains the concepts these pages build on:
[architecture](https://github.com/i3cm-org/i3cm-base/blob/main/docs/architecture.md),
[type notation and views](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/types.md),
[module repos and WebAssembly code](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/modules.md),
[browser UI](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/ui.md) and the
[REST API](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/api.md).
