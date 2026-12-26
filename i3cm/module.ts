import type { ProfileDef, CarrierDef, PageDef, OperationDef, HookDef } from "@i3cm/lib";

/** Mandatory module: active in every tenant, delivered with the module set of an image. Its
 * component is built against the module world 0.12.0, which kernel 0.12.7 introduced. `version` is
 * the version of the package: equal to the version of the Cargo workspace in ops/ and to the tag.
 * `minKernel` names the first kernel with all the module needs: hooks of phase `transaction`, the
 * person's settings in calls from other modules, a new configuration after a deleted one, the
 * operation `clone` of an order, and references that end with their target (`@weak`), the last two of
 * which `kernelFeatures` names too. The protection of a scheme by the other
 * references to it comes with this kernel as well; the module runs without it, so it is not named. Kernels
 * from 0.12.2 to 0.13.0-alpha.1 cannot read a pre-release here and refuse the package with
 * `module.bad_part`. */
export const module = { name: "colors", requires: ["base"], mandatory: true, version: "0.17.0", minKernel: "0.13.0-beta.2", kernelFeatures: ["clone", "weak-references"] };

/** The module's place on the color wheel (see docs/developer/color-rules.md, start numbers). */
export const color = { start: 22 };

/**
 * `colors`: custom schemes, their logos and the tenant's configuration. `colors-builtin`: the
 * built-in schemes, created and frozen by the module's own account. Every person reads schemes,
 * so neither lies in the park room.
 */
export const rooms: string[] = ["colors", "colors-builtin"];

// A right covers only the part of a type it names: rights on schemes name the abstract
// `colors:Scheme` beside its subtypes, rights on the configuration name `base:ModuleConfig`
// beside `colors:Config` (its `colorScheme` belongs to that part). A logo is a part of its scheme
// and takes every right on the scheme except create, so only create names `colors:Logo`.
// Profiles carry no conditions.
export const profiles: ProfileDef[] = [
  /** Reads every scheme, logo and the tenant's configuration. `history` on the built-in schemes,
   * and only there, also tells the module code that a scheme lies in colors-builtin: the kernel
   * names rooms in a view only to an account that may read the room, and no profile of the module
   * grants that, nor `history` in colors (all profiles include this one, the module's own account
   * too). Do not grant `history` on schemes in colors without changing how the code tells the room
   * (`lies_in` in ops/component/src/setup.rs); a test of the component guards this. */
  { name: "reader", assign: "person", rights: [
    { sign: "+", art: ["read"], types: ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme", "colors:Config", "base:ModuleConfig"], room: "colors" },
    { sign: "+", art: ["read", "history"], types: ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme"], room: "colors-builtin" } ] },
  /** Also creates, changes and deletes custom schemes and their logos. A logo is created with
   * create on the logo and write on its scheme; changing and deleting it follow the scheme. */
  { name: "designer", assign: "person", includes: ["colors:reader"], rights: [
    { sign: "+", art: ["create", "write", "delete"], types: ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme"], room: "colors" },
    { sign: "+", art: ["create"], types: ["colors:Logo"], room: "colors" } ] },
  /** Also changes the tenant's choice. */
  { name: "admin", assign: "person", includes: ["colors:designer"], rights: [
    { sign: "+", art: ["write"], types: ["colors:Config", "base:ModuleConfig"], room: "colors" } ] },
  /** Only for the module's own account: creates and freezes the built-in schemes and creates the
   * tenant's configuration. The right at the root is read only and covers one part, the kernel's
   * `base:ModuleConfig`: every module keeps its configuration in a room of its own, and the hook
   * `checkChoice` checks their `colorScheme` also when the writer may not read what it created. */
  { name: "keeper", assign: "account", includes: ["colors:admin"], rights: [
    { sign: "+", art: ["create", "write", "freeze"], types: ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme"], room: "colors-builtin" },
    { sign: "+", art: ["create"], types: ["colors:Config", "base:ModuleConfig"], room: "colors" },
    { sign: "+", art: ["read"], types: ["base:ModuleConfig"], room: "root" } ] },
];

/** The module's own account. */
export const carriers: CarrierDef[] = [ { name: "system", profiles: ["keeper"] } ];

/** Pages of the module, per level, in this order. Their bodies are the templates in ui/colors.html. A
 * `work` page has an icon in the sidebar, a file of ui/icons/. */
export const pages: PageDef[] = [
  /** The schemes with their checks; for designers (and admins, whose profile includes it). */
  { name: "main", level: "work", title: "Color schemes", titleKey: "colors-page-main", icon: "colors.svg",
    requires: { profiles: ["designer"] } },
  /** A person's own choice: scheme, mode, high contrast. */
  { name: "choice", level: "self", title: "My colors", titleKey: "colors-page-choice",
    requires: { may: { art: "read", type: "colors:BaseScheme", room: "colors-builtin" } } },
  /** The tenant's choice: default scheme, allowed alternatives, signal scheme, contrast scheme. */
  { name: "tenant", level: "moduleadmin", title: "Color schemes of the tenant", titleKey: "colors-page-tenant",
    requires: { may: { art: "write", type: "colors:Config", room: "colors" } } },
];

/** Operations of the module code (ops/component). `resolve`, `check` and `preview` are data
 * sources: they only read, also through call-data from other modules. `resolve` gives every account
 * the values of the scheme that applies to it: it reads the person's settings and the schemes named
 * in its parameters as the caller, and the tenant's configuration and the schemes chosen there as
 * the module's own account, read only. `check` and `preview` read only as the caller. `clone` writes
 * a copy into the room `colors` as the caller, so it needs create there (colors:designer).
 * `nameCopy` runs only as a hook, in the identity of the order, and gives a copy its key.
 * `validate` runs only as a hook, in the identity of the order; it reads as the module's own
 * account first (with the order's handle where that account cannot read), and compares both
 * identities to tell who writes. `checkChoice` runs only as a hook too, and reads the
 * configurations and the schemes they name as the module's own account, and the settings of a person
 * as that person; it also checks the values of a scheme newly named or chosen. `setup` runs
 * only as the lifecycle hook, as the module's own account. */
export const operations: OperationDef[] = [
  { name: "resolve", dataSource: true, impersonates: ["system"] },
  { name: "check", dataSource: true },
  { name: "preview", dataSource: true },
  { name: "clone" },
  { name: "nameCopy", hookOnly: true },
  { name: "validate", hookOnly: true, impersonates: ["system"] },
  { name: "checkChoice", hookOnly: true, impersonates: ["system"] },
  { name: "setup", hookOnly: true, impersonates: ["system"] },
];

/** Hooks. `nameCopy` runs after a scheme is created and acts only on a clone, also one ordered from the
 * kernel without the operation `clone`: a free key, the family equal to it, not built in, edition 0.
 * `validate` checks every scheme once at the end of an order that created or changed it
 * or linked its `supersedes` (phase commit, on the end state; the hook on `colors:Scheme` holds
 * for both of its subtypes), refuses the deletion of a built-in scheme, and of any scheme in
 * colors-builtin by another account than the module's own, before it happens, refuses in phase
 * `before` to attach the second scheme type to a scheme (an attach runs the create hooks) and to
 * take the type `colors:BaseScheme` off one a configuration names as `colorScheme`, and checks a logo
 * at the end of an order that created it, wrote its content or linked it to a scheme. A link is
 * an event at both of its ends; the end `supersedes` is the holder's, so every link of it runs
 * the hook on the scheme that carries it. `checkChoice` checks at the end of an order that a
 * configuration it created, or linked or unlinked, names schemes of the right kind, and that the
 * module's own comes into being in the room `colors`; the hook on
 * `base:ModuleConfig` holds for the configurations of all modules, so also for `colorScheme` of
 * `colors:Config`. At the end of an order that linked a scheme in a person's settings it checks that
 * the person may choose it. A scheme an order newly names in the module's own configuration or in a
 * person's settings also has to be one `resolve` can compute with; `setup` is exempt. Changing the
 * other settings or ending the link runs no hook, so nothing stands in the way of either. Both run
 * once more in phase `transaction`, as the module's own account on the state a transaction ends with, because an explicit transaction spans several requests and
 * other orders end between them: `validate` for a scheme that lost a type, `checkChoice` for a link at
 * the module's own configuration only (the kernel names no end in this phase, so on
 * `base:ModuleConfig` it would run for every link at any module's configuration). Any such
 * hook makes the kernel record the changes of every order of the tenant, so each names one type and
 * one kind of change. On activation and on every upgrade `setup` creates
 * the built-in schemes the tenant lacks, freezes them, and creates the tenant's configuration if
 * there is none; its writes pass through `validate` too. */
export const hooks: HookDef[] = [
  { type: "colors:Scheme", on: "create", phase: "after", op: "nameCopy" },
  { type: "colors:Scheme", on: "create", phase: "commit", op: "validate" },
  { type: "colors:Scheme", on: "update", phase: "commit", op: "validate" },
  { type: "colors:Scheme", on: "link", end: "supersedes", phase: "commit", op: "validate" },
  { type: "colors:Scheme", on: "create", phase: "before", op: "validate" },
  { type: "colors:Scheme", on: "delete", phase: "before", op: "validate" },
  { type: "colors:Scheme", on: "detach", phase: "transaction", op: "validate" },
  { type: "colors:Logo", on: "create", phase: "commit", op: "validate" },
  { type: "colors:Logo", on: "content", phase: "commit", op: "validate" },
  { type: "colors:Logo", on: "link", end: "scheme", phase: "commit", op: "validate" },
  { type: "colors:Config", on: "create", phase: "commit", op: "checkChoice" },
  { type: "colors:Config", on: "link", end: "allowed", phase: "commit", op: "checkChoice" },
  { type: "colors:Config", on: "unlink", end: "allowed", phase: "commit", op: "checkChoice" },
  { type: "colors:Config", on: "link", end: "signal", phase: "commit", op: "checkChoice" },
  { type: "colors:Config", on: "unlink", end: "signal", phase: "commit", op: "checkChoice" },
  { type: "colors:Config", on: "link", end: "contrastScheme", phase: "commit", op: "checkChoice" },
  { type: "colors:Config", on: "unlink", end: "contrastScheme", phase: "commit", op: "checkChoice" },
  { type: "base:ModuleConfig", on: "link", end: "colorScheme", phase: "commit", op: "checkChoice" },
  { type: "base:ModuleConfig", on: "unlink", end: "colorScheme", phase: "commit", op: "checkChoice" },
  { type: "colors:Config", on: "link", phase: "transaction", op: "checkChoice" },
  { type: "colors:Settings", on: "link", end: "scheme", phase: "commit", op: "checkChoice" },
  { on: "activate", op: "setup" },
  { on: "upgrade", op: "setup" },
];
