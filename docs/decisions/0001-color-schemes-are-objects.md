# 0001 — Color schemes are objects; built-in schemes are read-only and are cloned

- Status: accepted
- Date: 2026-12-06

## Context

Colors in business software are usually fixed in style sheets. Then they cannot be versioned, checked or chosen per tenant, and agents cannot read or change them like other data.

## Decision

1. A color scheme is an object of the tenant, with versions like every other object.
2. There are two kinds: a base scheme and a signal scheme. Both are cloned and checked the same way.
3. Built-in schemes are created in every tenant, frozen and read-only. To adapt one, clone it.
4. A built-in scheme is never changed; a new edition is a new object that supersedes the previous one.

## Alternatives considered

- **Colors as module settings of the operator:** no versions, no choice per tenant or person, no checks as data.
- **Editable built-in schemes:** an update of the module would overwrite or conflict with local changes.

## Consequences

Every change is traceable and can be restored. Clones keep their values when a new edition appears; they are not updated automatically. Each tenant holds its own copies of the built-in schemes.
