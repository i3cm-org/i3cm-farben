# 0018 — Built-in schemes form families of editions

- Status: proposed
- Date: 2026-12-06

## Context

A built-in scheme may need corrected values in a later release. Changing it in place would silently change what tenants chose; keeping the old object under the same key would break the key's uniqueness.

## Decision

1. Each scheme has a family and a key; the key is unique in its room, the family groups editions. The key of a built-in scheme is its family and edition (`standard-1`).
2. A new edition of a built-in scheme is a new object with its own key, the same family and a reference to the edition it supersedes.
3. References to an older edition resolve to the newest edition of the family; they are not rewritten. Only built-in objects in the room of the built-in schemes count; a clone with the same family does not.
4. For own schemes the family equals the key.
5. A fresh tenant gets only the newest edition of each family. On upgrade an existing tenant gets the newest edition as a new object; editions in between are not created ([setup](../developer/operations.md#setup)).

## Alternatives considered

- **One object per built-in scheme, updated in place:** silent changes for every tenant.
- **Same key for all editions:** the key would not be unique.

## Consequences

Old editions stay readable and restorable. Because built-in schemes are frozen in the data format they were created in, the module must keep reading every earlier data format. Clones keep their values when a new edition appears.
