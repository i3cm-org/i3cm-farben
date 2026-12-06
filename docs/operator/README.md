# Operation

> **Status: planned.** No package is published yet.

## Installation

`colors` is a mandatory module. It is part of the module set of an i3cm image and is active in
every tenant. There is nothing to install separately and nothing to activate.

| Need | Value |
|---|---|
| Kernel | 0.12 or later (*planned*) |
| Required modules | `base` |
| Secrets, external services | none |
| Network access | none |
| Storage | ordinary objects of the tenant; six built-in scheme objects per tenant and edition |

## Configuration

The module has no operator settings. All choices are made per tenant (see
[tenant-admin/README.md](../tenant-admin/README.md)) and per person.

## Upgrades

On every upgrade the module's `setup` hook runs in each tenant:

- **New edition of a built-in scheme:** created as a new object. The previous edition stays, and references to it resolve to the newest edition.
- **Tenant configuration:** existing configurations are not changed.
- **Higher data format:** the hook lifts own schemes to the new format. Frozen built-in schemes are skipped.
- **Changed color rule:** the result field `calc` goes up. The release notes name the roles whose visible values change.

## Packages

The package is built and tested in CI, signed when a release is tagged, and published to the
module registry like other i3cm modules.
