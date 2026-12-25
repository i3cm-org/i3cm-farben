# 0023 — The component builds against a pinned copy of the kernel's WIT and is tested against a fake host

- Status: accepted
- Date: 2026-12-20

## Context

The module's operations and hooks are a WebAssembly component for the kernel's world
`i3cm:module`. The kernel publishes its WIT interfaces per kernel version and advises module
repositories to pin them by version and SHA-256 instead of copying them unchecked. Its suggested
way to fetch them (`wit-deps` with the WIT archive of a release) has not been tried, and the
kernel's releases carry no WIT archive so far.

The flows of the component (which host function runs in which order, as which account, with
which operations in an order) decide whether built-in schemes stay unchanged and whether a
second run of `setup` writes nothing. Tests run in CI and on a build host, where no kernel is at
hand.

## Decision

1. `ops/wit/module.wit` is the file `wit/module.wit` of the kernel tag whose world the
   component is built against (now v0.12.8, package `i3cm:module@0.12.0`), unchanged, with its SHA-256 in
   `ops/wit/module.wit.sha256`. `wit-bindgen` reads it from there.
2. CI (job `pins`) checks the checksum, that the tag still names the pinned commit, that the file
   equals `wit/module.wit` of that tag, and, once the release carries the WIT archive, that the file
   equals the one in the archive with the published checksum. The kernel the declarative part is
   checked against (`kernel-ref`) can be newer, since a kernel keeps running earlier worlds: CI also
   checks that it carries the file, as `wit/module.wit` or in `wit/compat/`.
3. The component's flows are written against a trait `Host`, one method per host function. The
   binding to the kernel implements it without logic of its own and exists only on `wasm32`.
   The unit tests run the flows natively against a fake host that records every call with the
   account of its handle and fails where the kernel fails: an order is all or nothing and rolls
   back on any refusal; unique keys per room, one configuration per tenant, required references
   and cardinalities are checked at the end of an order; links are checked against the
   references of the types (a test compares the fake's table with `i3cm/types/colors.ts`);
   rights come from the profiles of the manifest; queries and reads answer only what the
   identity may read, and views name an object's rooms only to an identity that may read the
   room itself, as the kernel does; a write to a frozen object is left
   out in a lifecycle order and refused otherwise. Host functions no flow uses yet are not
   modelled and panic, so the step that first needs one models it against the kernel.
4. All color rules and checks stay in the logic crate, which makes no host calls.

## Alternatives considered

- **`wit-deps` with the release archive:** the kernel's preferred form, but untried and without
  an archive to point at. The pinned file gives the same guarantee (a checksum and a comparison
  with the tag) and can move to `wit-deps` later without changes to the code.
- **Tests only at runtime against a kernel:** they remain necessary (they show what the fake
  cannot, such as rights and hooks of the kernel), but they are slow and need an instance. The
  fake host lets a review check the flows with every build.

## Consequences

- Moving to a newer kernel world means replacing the file and its checksum and moving the tag in the
  job `pins`, and `kernel-ref` where that kernel is older than the world.
- The fake host is a model of the kernel, not the kernel: where it differs, the runtime tests
  decide, and the fake is corrected.
