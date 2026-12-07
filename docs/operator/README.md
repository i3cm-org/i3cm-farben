# Operation

## Installation

`colors` is a mandatory module. It is part of the module set of an i3cm image and is active in
every tenant. There is nothing to install separately and nothing to activate. The module is not
released as a package yet: so far its logic crate is implemented, the runtime component follows
(see the [status](../README.md)).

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
- **Tenant configuration:** existing configurations are not changed.
- **Higher data format:** the hook lifts own schemes to the new format (`format`). Frozen built-in schemes are skipped and stay in the format they were created in. The module therefore reads every format from 1 up to its current one, permanently. Only a scheme whose format is newer than the module (for example after going back to an older module release) or below 1 is rejected, with `colors.format`. A format change alone needs no new edition of the built-in schemes.
- **Changed color rule:** the result field `calc` goes up ([architecture](../architecture.md#determinism)). The release notes name the roles whose visible values change.

## Packages

Today CI builds and tests the logic crate and also builds it for the component target
`wasm32-wasip2`. Once the runtime component exists, the package will
be built and tested in CI, signed when a release is tagged, and published to the module registry
like other i3cm modules. Signing and publishing are not set up yet.
