# i3cm-farben

**Status.** Implemented so far: the pure logic library, the crate `colors-logic`. It resolves schemes to final values, checks them, validates their structure, clones them and determines the effective choice, with reference tests for every computed value. The TypeScript types of its results are checked against its snapshots. The declarative module part is in place and checked with the kernel's `typecat`: the types, the manifest with start number, rooms, profiles, pages, operations and hooks, the view `schemes`, and English and German texts. The runtime component (WebAssembly, crate `colors-component`) runs the lifecycle hook `setup` (on activation and upgrade it creates and freezes the built-in schemes and creates the tenant's configuration); the operations `check`, `preview` and `clone`, which work only as the caller (the kernel makes the copy of `clone`, and the hook `nameCopy` gives it its key; `check` reads the active modules and the tenant's default base scheme itself); the data source `resolve`, which gives every account the final values of the scheme that applies to it, with an `etag` for the answer `unchanged`; the hook `validate`, which checks schemes and logos when they are saved and keeps built-in schemes to the module's own account and every scheme to its kind; and the hook `checkChoice`, which checks the schemes a configuration names and lets a person choose only the default or an allowed scheme. The content of the pages follows. See [Building](#building).

**i3cm brings agentic work to systems of record.** AI agents are fast, flexible and productive. Business software has to be traceable, true to its data and reliable. i3cm joins the two. Every change is a transaction and creates a new version, nothing is overwritten, and every state can be traced and restored. That makes it safe to let agents work directly on the data a business depends on. The same base scales from one person's knowledge store to replacing an ERP.

**Agents work the way they already do.** Today's agents are at home with Unix tools and file systems: `ls`, `cat`, `grep`, `find`, editors and pipes. i3cm meets them there instead of inventing a protocol of their own. The data appears as a file system, and Unix tools read and write it, with the same rights and the same versioning as the API. Agents need no adapter and no training on a new interface, so they work at full speed; our current tests confirm this.

**From notes to an application — if you want one.** Agents like to work in plain Markdown files: notes, decisions, task lists. In i3cm such a working folder is data from the first line — every file is an object with a type and a history — and it can stay that way: flexible, changed by agents and people as the work requires. When a way of working has proven itself, it can be turned into an application with rights, checks and a user interface, while the files remain the same objects. An existing wiki is brought in with one tool, and a mere pile of documents is first turned into such a wiki the way agents already do well.

**Quickstart.** One command starts i3cm on your machine: `podman run --rm -it -v $XDG_RUNTIME_DIR/podman/podman.sock:/run/podman.sock ghcr.io/i3cm-org/i3cm-start:<version> up single`. Details, Docker, macOS and Windows, and the start prompts for agents are in [i3cm-start](https://github.com/i3cm-org/i3cm-start) ([start prompts](https://github.com/i3cm-org/i3cm-start/tree/main/prompts)).

**Under heavy development.** i3cm is young and moves fast. Interfaces, data formats and module contracts are not stable yet, and by design they will change until 1.0. Pin exact versions and expect breaking changes.

**Built with agentic software engineering.** Agents write most of the code, tests and documentation. People set the direction, make the decisions and are responsible for the result. Agents built on other models than the one that wrote a change review it, and every design decision is recorded.

**Free as a base, open for business.** We believe that base software like this should be free: it opens up many possibilities and leaves users in control of their own systems. That is why i3cm is open source under Apache-2.0. We invite everyone to contribute general-purpose modules as open source too, and we also want specialised software on top of i3cm to be offered under commercial licenses. Apache-2.0 allows both, and its explicit patent grant protects everyone who uses or contributes to i3cm.

**Contributions welcome.** Ideas, questions, bug reports and code are all welcome. Topics where help is especially wanted are collected in the [Discussions](https://github.com/i3cm-org/i3cm-base/discussions). The [documentation](https://github.com/i3cm-org/i3cm-base/tree/main/docs) explains the concepts.

**This repository** is the `colors` module of [i3cm](https://github.com/i3cm-org/i3cm-base). Modules bring the business functions, such as tasks, documents and mail. The kernel provides objects, versions, rights and the interfaces for people and agents.

## The color schemes module

Color schemes module for [i3cm](https://github.com/i3cm-org/i3cm-base). It defines how modules, surfaces, text and signals are colored, and makes that choice checkable.

It provides:

- the **color scheme** type, either a *base scheme* or a *signal scheme*; both are objects, can be cloned and are checked the same way;
- a **base scheme** is an ordered color wheel (24 colors in every built-in scheme) in which neighboring numbers are similar; a module is told apart by its [start number](docs/developer/color-rules.md#start-numbers), a place on the wheel far from those of other modules; colors are declared in OKLCH, sRGB is derived;
- six **shade rules** per base scheme (much lighter to much darker, in OKLCH), fixed [roles](docs/developer/color-rules.md#roles) built from them (surface, selection, header, hover, pressed, border, text in module color, row hover, focus), four **text colors** with a rule for which applies on which surface, and a **light and a dark variant** derived by rule, with a per-color lock;
- a **signal scheme** with 16 classes, the same for all modules, each with its own color and icon, and a [red–yellow–green scale](docs/developer/color-rules.md#red-yellow-green-scale) of five steps derived from three of them, for traffic lights, progress and value scales;
- seven [built-in schemes](docs/developer/types.md#built-in-schemes) (read-only) that can be cloned and adapted: the base schemes `standard`, `office`, `contrast`, `duet`, `vivid` and `rubric`, and the signal scheme `signal-standard` (editions 1 and 2; the second notates the chroma the screen shows);
- [**checks shown as live views**](docs/developer/checks.md): text contrast, distance between module start numbers, surfaces that are hard to tell apart, appearance under color vision deficiencies, and values that had to be clipped to the sRGB gamut.

## Building

The code lives in [`ops/`](ops), a Rust workspace with two crates. The crate
[`colors-logic`](ops/logic) holds the [color rules](docs/developer/color-rules.md), resolution,
[checks](docs/developer/checks.md), structural validation (including the
[SVG logo check](docs/developer/types.md#svg-check)), cloning and the
[effective choice](docs/tenant-admin/README.md#effective-choice), free of host bindings, with the
built-in schemes in [`ops/logic/data/builtin.json`](ops/logic/data/builtin.json). In `ops/`,
`cargo test -p colors-logic` compares every computed value with the reference values in
[`ops/logic/tests/reference/`](ops/logic/tests/reference), and snapshot tests in
[`ops/logic/tests/snapshot/`](ops/logic/tests/snapshot) pin the shape of the check and resolve
results. CI also builds the crate for the component target `wasm32-wasip2`, and checks the
TypeScript result types in [`i3cm/ui/resolved.ts`](i3cm/ui/resolved.ts) against these snapshots
([`test/ui/`](test/ui): `npm ci`, `node generate.mjs`, `npx tsc --noEmit -p .`).

The crate [`colors-component`](ops/component) is the WebAssembly component the kernel runs, built
against the kernel's WIT world `i3cm:module@0.12.0` in [`ops/wit/`](ops/wit) (pinned with its
checksum; CI compares it with the kernel tag v0.12.8, whose world it is; kernel 0.13 runs it as a
compatible one):
`cargo build --release --target wasm32-wasip2 -p colors-component` gives
`target/wasm32-wasip2/release/colors_component.wasm`, which the package carries as its module code.
`cargo test -p colors-component` runs its flows natively against a fake kernel, and pins the
form of a whole `resolve` result in [`ops/component/tests/snapshot/`](ops/component/tests/snapshot),
which the TypeScript type check reads too;
`--features test-package` adds a second edition of `standard` to the built-in schemes, for
runtime tests of upgrades on throwaway tenants only; it is never released, CI never packs with
it, and `setup` answers `"testPackage": true` with it. A tenant that has seen a test package keeps
its test edition and is to be discarded. The module needs kernel 0.13.0-alpha.5 or later.

The declarative part lives in [`i3cm/`](i3cm): the manifest [`module.ts`](i3cm/module.ts), the
types in [`types/colors.ts`](i3cm/types/colors.ts), the view in
[`aspects/colors.ts`](i3cm/aspects/colors.ts), the texts in [`i18n/`](i3cm/i18n) and the page
templates in [`ui/colors.html`](i3cm/ui/colors.html). CI checks it with the kernel's `typecat`
against the kernel commit pinned as `kernel-ref` in [`ci.yml`](.github/workflows/ci.yml) (`node tools/typecat/typecat.mjs check types --module <this repo> --server none` in a
checkout of the kernel; see the kernel's
[module repos](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/modules.md#building-against-the-kernel)).
The server's own catalog check needs an `i3cm-server` binary (`--server`) and does not run in
CI. The content of the pages follows;
the pages under [docs/](docs/README.md) describe the module as specified, including these parts.

## Documentation

Start at [docs/README.md](docs/README.md): [architecture](docs/architecture.md), [types](docs/developer/types.md), [operations](docs/developer/operations.md), [color rules](docs/developer/color-rules.md), [checks](docs/developer/checks.md), [user interface and icons](docs/developer/ui.md), [operation](docs/operator/README.md), [tenant administration](docs/tenant-admin/README.md) and the [architecture decisions](docs/decisions/README.md).

## License

Apache-2.0; see [LICENSE](LICENSE).
