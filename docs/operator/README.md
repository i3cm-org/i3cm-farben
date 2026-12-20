# Operation

## Installation

`colors` is a mandatory module. It is part of the module set of an i3cm image and is active in
every tenant. There is nothing to install separately and nothing to activate. The module is not
released as a package with code yet: so far its logic crate and its declarative part (types,
manifest, view, texts, page declarations) are implemented, the runtime component follows (see the
[status](../README.md)).

| Need | Value |
|---|---|
| Kernel | 0.12 or later ([requirements](../README.md#requirements)) |
| Required modules | `base` |
| Secrets, external services | none |
| Network access | none |
| Storage | ordinary objects of the tenant; seven [built-in scheme](../developer/types.md#built-in-schemes) objects in a fresh tenant (six base schemes and the signal scheme); every later edition of a family adds one object per tenant, earlier editions stay |

## Configuration

The module has no operator settings. All choices are made per tenant (see
[tenant-admin/README.md](../tenant-admin/README.md)) and per person.

## Upgrades

On every upgrade the module's [`setup`](../developer/operations.md#setup) hook runs in each tenant:

- **New edition of a built-in scheme:** the newest edition is created as a new object. The previous edition stays, and references to it resolve to the newest edition ([decision 0018](../decisions/0018-families-and-editions.md)). Editions between the one a tenant has and the newest are not created.
- **Fresh tenant:** gets only the newest edition of each family.
- **From 0.5.0:** the package carries `signal-standard-2`, which the upgrade adds to each existing tenant: an edition of the signal scheme with the same signal colors as `signal-standard-1`; only the dark red–yellow–green scale moves, invisibly ([decision 0021](../decisions/0021-second-edition-of-signal-standard.md)). Configurations are not changed.
- **Tenant configuration:** existing configurations are not changed.
- **Higher data format:** the hook lifts custom schemes to the new format (`format`). Frozen built-in schemes are skipped and stay in the format they were created in. The module therefore reads every format from 1 up to its current one, permanently. Only a scheme whose format is newer than the module (for example after going back to an older module release) or below 1 is rejected, with `colors.format`. A format change alone needs no new edition of the built-in schemes.
- **Changed color rule:** the result field `calc` goes up ([architecture](../architecture.md#determinism)). The release notes name the roles whose visible values change.

## Packages

CI checks the declarative part with the kernel's `typecat` (against kernel 0.12.6), builds and
tests the logic crate and also builds it for the component target `wasm32-wasip2`. On a release
tag `v<x.y.z>` CI packs the module with the kernel's `pack.mjs`; the release job then signs the
package and publishes it like other i3cm modules. Until the runtime component exists the package
holds the declarative part only (types, manifest, view, texts, page templates) and no WebAssembly
code; its version is the tag's and equals `version` in `i3cm/module.ts`. The module declares
`minKernel` 0.12.6.
