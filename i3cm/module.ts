import type { ProfileDef, CarrierDef, PageDef } from "@i3cm/lib";

/** Mandatory module: active in every tenant, delivered with the module set of an image. Built and
 * checked against kernel 0.12.6; `version` is the version of the package and equals its tag. */
export const module = { name: "colors", requires: ["base"], mandatory: true, version: "0.6.0", minKernel: "0.12.6" };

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
  /** Reads every scheme, logo and the tenant's configuration. */
  { name: "reader", assign: "person", rights: [
    { sign: "+", art: ["read"], types: ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme", "colors:Config", "base:ModuleConfig"], room: "colors" },
    { sign: "+", art: ["read"], types: ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme"], room: "colors-builtin" } ] },
  /** Also creates, changes and deletes custom schemes and their logos. A logo is created with
   * create on the logo and write on its scheme; changing and deleting it follow the scheme. */
  { name: "designer", assign: "person", includes: ["colors:reader"], rights: [
    { sign: "+", art: ["create", "write", "delete"], types: ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme"], room: "colors" },
    { sign: "+", art: ["create"], types: ["colors:Logo"], room: "colors" } ] },
  /** Also changes the tenant's choice. */
  { name: "admin", assign: "person", includes: ["colors:designer"], rights: [
    { sign: "+", art: ["write"], types: ["colors:Config", "base:ModuleConfig"], room: "colors" } ] },
  /** Only for the module's own account: creates and freezes the built-in schemes and creates the
   * tenant's configuration. */
  { name: "keeper", assign: "account", includes: ["colors:admin"], rights: [
    { sign: "+", art: ["create", "write", "freeze"], types: ["colors:Scheme", "colors:BaseScheme", "colors:SignalScheme"], room: "colors-builtin" },
    { sign: "+", art: ["create"], types: ["colors:Config", "base:ModuleConfig"], room: "colors" } ] },
];

/** The module's own account. */
export const carriers: CarrierDef[] = [ { name: "system", profiles: ["keeper"] } ];

/** Pages of the module, per level, in this order. Their bodies are the templates in ui/colors.html. */
export const pages: PageDef[] = [
  /** The schemes with their checks; for everyone who sees the module. */
  { name: "main", level: "work", title: "Color schemes", titleKey: "colors-page-main" },
  /** A person's own choice: scheme, mode, high contrast. */
  { name: "choice", level: "self", title: "My colors", titleKey: "colors-page-choice",
    requires: { may: { art: "read", type: "colors:BaseScheme", room: "colors-builtin" } } },
  /** The tenant's choice: default scheme, allowed alternatives, signal scheme, contrast scheme. */
  { name: "tenant", level: "moduleadmin", title: "Color schemes of the tenant", titleKey: "colors-page-tenant",
    requires: { may: { art: "write", type: "colors:Config", room: "colors" } } },
];
