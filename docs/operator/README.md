# Operation

## Installation

`colors` is a mandatory module. It is part of the module set of an i3cm image and is active in
every tenant. There is nothing to install separately and nothing to activate. Its checks run only while
it is active: in a tenant where it is not, nothing keeps the built-in schemes from an account that holds
`delete` on them. Since 0.8.0 its
package carries the WebAssembly component with the lifecycle hook `setup`, since 0.9.0 the
operations `check`, `preview` and `clone`, since 0.10.0 `resolve`, since 0.11.0 the hook
`validate`, which checks schemes and logos when they are saved, since 0.12.0 the hook
`checkChoice`, which checks the schemes a configuration names, since 0.13.0 also the scheme a person
chooses, since 0.14.0 `validate` also keeps the kind of a scheme, and since 0.15.0 `validate` for every scheme and
`checkChoice` for the module's own configuration look at `colorScheme` once more when a transaction ends, and since
0.16.0 the hook `nameCopy`, which gives a clone its key; the content of the pages follows (see the [status](../../README.md)). `validate` checks what an order
writes, not what is stored already: schemes and logos saved before 0.11.0 are checked the next time
they are changed. Each check by `validate` takes the module's system account once
(`impersonate`), so the audit trail holds one such line per saved scheme or logo, and two when an order
attaches a scheme type to an object: `validate` then runs before the attach and at the end of the order.
`checkChoice` takes the account once per
configuration whose schemes an order changes and per new choice of a person. The room
`colors-builtin` belongs to the module: `validate` refuses every write there by another account,
a tenant administrator included. Moving an object in or out (`move`, `place`, `remove`) runs no
hook; an object moved in does not count as a built-in edition, because the module did not create
it. Until the pages
have content, the package goes into no image.

| Need | Value |
|---|---|
| Kernel | **0.13.0-beta.2 or later** (`minKernel`), with the features `clone` and `weak-references` (`kernelFeatures`). The same kernel protects a scheme that is in use from being deleted. Older kernels refuse the package with `module.kernel_too_old`, before 0.13.0-alpha.2 with `module.bad_part`, and start without the module if it lies in the modules directory ([on an older kernel](#on-an-older-kernel)) |
| Required modules | `base` |
| Secrets, external services | none |
| Network access | none |
| Storage | ordinary objects of the tenant; seven [built-in scheme](../developer/types.md#built-in-schemes) objects in a fresh tenant (six base schemes and the signal scheme); every later edition of a family adds one object per tenant, earlier editions stay |

## Configuration

The module has no operator settings. All choices are made per tenant (see
[tenant-admin/README.md](../tenant-admin/README.md)) and per person.

## Activation and upgrades

The module declares two lifecycle hooks, `activate` and `upgrade`; both run its operation
[`setup`](../developer/operations.md#setup). The kernel runs them per tenant, as the module's
system account `colors:system`, inside the order of the module sync:

- **`activate`** runs once per tenant: when the tenant is created, and at the first start of a
  kernel with this package for a tenant that has the module without a recorded version. It
  creates the built-in schemes in the room `colors-builtin` (seven in a fresh tenant, the newest
  edition of each family), freezes them, and creates the tenant's configuration in the room
  `colors`: default scheme `standard`, allowed alternatives `office` and `contrast`, signal
  scheme `signal-standard`, contrast scheme `contrast`.
- **`upgrade`** runs when a higher version of the module reaches a tenant (the version in the
  package is compared with the one the tenant recorded). It creates what is missing in the same
  way: a new edition of a built-in scheme and, if the tenant has none, the configuration. It
  changes nothing that exists.

Both are idempotent: a run that finds everything in place writes nothing. Each run is one
transaction; if it fails, the kernel holds the module in that tenant (its operations answer
`module.upgrade_pending`) and tries again at the next start, while the other tenants go on. Each
run is in the audit trail (action `lifecycle`, identity `colors:system`). A sync that reports
`frozenSkipped` for `colors` means the hook tried to write a frozen built-in scheme, which it
never should: report it as a fault of the module.

A successful run answers `{"created": [...], "skipped": [...], "unfrozen": [...], "config": true |
false}` and the kernel records the module's version for the tenant (`GET /v1/modules`).
`created` lists the keys of the new built-in schemes, `config` whether the configuration was
created. `skipped` lists editions not created because another built-in object holds their key,
`unfrozen` built-in schemes that are not frozen; the module repairs neither, and both should be
empty ([`setup`](../developer/operations.md#setup)). `foreign`, present only when there are any,
lists objects in `colors-builtin` that the module did not create (`key`, `id`) and that carry
`builtin: true` or hold the key of an edition to create: moved there, or made by hand before the
module checked writes. None of them counts as an edition. If one holds the key of an edition to
create, that key is also under `skipped`: the edition is not created, and its family keeps its
previous edition; the run itself succeeds. `configElsewhere`, present only then, is the id of a
[configuration outside the room `colors`](#a-configuration-outside-the-room-colors). Remedy for a key that is
taken: [move the object out](#moving-an-object-out-of-colors-builtin);
the next version of the module that reaches the tenant then creates the edition. An answer with `"testPackage": true` comes
from a test build: such a package belongs on throwaway tenants only and is never released; a
tenant that has seen it keeps its test edition and is to be discarded.

### If setup fails

The hooks run once per module version and tenant: after a successful run, `setup` runs again
only when a higher version of the module reaches the tenant, not at every start. A failed run
leaves the module held in that tenant: its operations answer `module.upgrade_pending`, and the
kernel retries the run at the next start (or when the operator syncs the module), until it
succeeds. The error of a failed run is reported by the sync, in the log of the server too. The answer
of a successful run is not: the kernel (0.12.8) discards it. To see whether an edition was left out,
look at the room `colors-builtin`: a scheme there with `builtin: false`, or created by another
account than `colors:system`, is not the module's. Built-in schemes
can be neither renamed nor deleted by any account but the module's own, so no remedy below asks for
that: the kernel keeps the data of a frozen object, and the module's hook refuses the delete.
The usual causes:

- **`config.exists`:** the tenant has a configuration of the module that the module's system
  account cannot see at all, because it is hidden or was made in a park room or a person's own room.
  `setup` then finds none, creates one, and the kernel refuses the second. One that was moved into an ordinary
  room does [not stop the run](#a-configuration-outside-the-room-colors). Remedy: show a hidden one again
  (`{"op": "unhide", "id": "<id>"}`); the next start completes the run. The kernel moves nothing out of a park
  room or a person's own room, so one there has to be deleted.
  Deleting loses the tenant's choice: see [Deleting the configuration](#deleting-the-configuration).
- **`colors.builtin_missing`:** the tenant has no configuration yet, and an object in
  `colors-builtin` that is no edition (not created by the module, or not frozen) holds the key of
  the only edition of a family the configuration needs (`params.family`). Only an account with
  rights beyond the module's profiles can have put it there. While the tenant has a configuration,
  such an object does not stop `setup`: the run succeeds and names it under `skipped`, and under
  `foreign` if the module did not create it. Remedy:
  [move the object out](#moving-an-object-out-of-colors-builtin); the next start completes the run.
- **`integrity.not_unique`:** an object in `colors-builtin` that the module's system account cannot
  see holds the key of an edition `setup` creates. The kernel counts the key of a hidden object,
  but shows the object only to accounts with the right `hide` on it, which the system account does
  not have. Usually it is a built-in scheme of the module itself that someone hid: `setup` then
  takes the edition for missing and tries to create it at every start, and the module stays held in
  that tenant. Remedy: an account that may hide the object shows it again (an order with
  `{"op": "unhide", "id": "<id>"}`; it finds the object with a query on `colors:Scheme` with
  `_hidden = true` and `?hidden=true`, or in the audit trail under `hide`); the next start completes
  the run. If the object shown again is not the module's, that run names it under `foreign` (see
  above). Do not hide built-in schemes: to keep one out of the choice, leave it out of the tenant's
  allowed schemes.
- **`colors.builtin_conflict`:** frozen built-in schemes contradict each other (a key or an
  edition twice), which only a hand-made object frozen in the room `colors-builtin` can cause
  (one in `colors` never counts as built in). Nothing in the tenant can fix
  it: report it to the maintainers of the module with the key and id from the error.
- **`colors.kernel_answer`:** an answer of the kernel the module does not know, or a built-in scheme
  without its key, family or edition. Remedy: check the kernel version against `minKernel`,
  otherwise report it to the maintainers of the module with both versions.

### A configuration outside the room `colors`

The module reads its configuration in the room `colors` only. Creating one elsewhere is refused
(`colors.config_room`), but an account with the rights `place` and `remove` (the guardian role
`base:admin` holds them) can move it out later: the kernel runs no hook for that. Then:

- Everyone gets the newest `standard` and `signal-standard`, and nobody can choose another scheme, as
  without a configuration. Choices people stored stay stored.
- `setup` leaves the configuration alone, creates none and completes; the module is not held.
- A new one cannot be created: the kernel allows one per tenant (`config.exists`).

No error reports this state. To check, read `GET /v1/modules/colors/config` as a tenant administrator: it
gives the id and the `rooms` of the configuration. Remedy: move it back with
`{"op": "move", "id": "<id>", "room": "<id of the room colors>"}`; the tenant's choice applies again at
once. If it lies in several rooms, that is enough as long as `colors` is one of them; otherwise add `"from"`
to the move. If `colors:Config` was attached to another module's configuration (possible before 0.15.0), do
not move that object: end its links at `allowed`, `signal` and `contrastScheme`, detach `colors:Config`, and
[create a new one](#deleting-the-configuration). It keeps `colorScheme`, which the other module's
configuration has as well.

### Deleting the configuration

From kernel 0.13.0-alpha.2 on, a deleted configuration makes room for a new one. **With an earlier
kernel, 0.13.0-alpha.1 included, do not delete it:** its place stays taken, no new one can be created, and the next upgrade of the
module fails with `config.exists`, without a remedy in the tenant. The kernel upgrade frees the
places of configurations deleted before, and so does a restore of a backup taken before the upgrade. The
kernel cannot bring back a single deleted object, so a deleted configuration or scheme never meets the one
that has its place or its `key` by now. The module marks no value as `@identifying`, which would keep it taken
after the delete.

Changing the configuration is still the better way, because deleting it loses the tenant's choice:

- Until there is a new one, everyone gets the newest `standard` and `signal-standard`, and nobody can
  choose another scheme. Choices people stored stay stored.
- `setup` creates a new one with the factory defaults, not with the tenant's earlier choice, and only
  when it runs again: at the next higher version of the module, not at the next start (unless the
  module is held in the tenant because its last run failed).
- To have one sooner, an account with `create` on `colors:Config` in the room `colors` (a tenant
  administrator with `base:admin`) creates it in one order that also links `colorScheme` and
  `signal`, both of which the module asks for. `allowed` (any number of links) and `contrastScheme`
  may follow later. The same order can delete the old one, with `{"op": "delete", "id": "<old one>"}`
  as its first operation:

```json
{"ops": [
  {"op": "create", "ref": "config", "room": "<id of the room colors>", "types": {"colors:Config": {}}},
  {"op": "link", "reference": "base:ModuleConfig.colorScheme", "from": "config", "to": "<id of a base scheme>"},
  {"op": "link", "reference": "colors:Config.signal", "from": "config", "to": "<id of a signal scheme>"},
  {"op": "link", "reference": "colors:Config.allowed", "from": "config", "to": "<id of a base scheme>"},
  {"op": "link", "reference": "colors:Config.contrastScheme", "from": "config", "to": "<id of a base scheme>"}
]}
```

Send it to `POST /v1/orders`, first with `"dry_run": true` beside `ops`. `GET /v1/rooms` gives the id
of the room, `GET /v1/rooms/{id}/objects` of `colors` and `colors-builtin` those of the schemes. The
factory defaults are the newest editions of `standard` (`colorScheme`), `signal-standard` (`signal`),
`office` and `contrast` (`allowed`) and `contrast` (`contrastScheme`).

### If `colors` holds up other modules

Since 0.12.0 the hook `checkChoice` runs for every order that links or unlinks `colorScheme` in the
configuration of any module, since 0.15.0 also for any other new link at the configuration of `colors` itself. While `colors` waits for its lifecycle hook in a tenant, or that hook
failed, the kernel refuses such orders with `module.upgrade_pending`, also those of other modules;
their other orders go on. Remedy: put `colors` right first (see above). `colors.config_scheme` from
such an order means that `colorScheme` names something other than a base scheme in the module's two
rooms, `colors.not_allowed` (since 0.13.0) that a person chose a scheme the tenant does not allow, and
`colors.scheme_unusable` (since 0.15.0) that a newly chosen scheme has to be repaired first.
`colors.no_access` and `colors.format` with this `hook` have the causes they have in
[`resolve`](#if-resolve-answers-colorsno_access); any other error with `hook` `colors:checkChoice` is a
fault of this module or its interplay with the kernel.

The same holds for persons since 0.13.0: while `colors` is held in a tenant, nobody there can choose
another scheme (`module.upgrade_pending`). Mode and high contrast can still be changed and a choice
ended, because neither runs a hook of the module.

### Moving an object out of `colors-builtin`

Inside `colors-builtin` only the module writes: changing the key of an object there or deleting it
answers `colors.builtin_readonly`, for a tenant administrator too. An account with the rights
`place` and `remove` (the guardian role `base:admin` holds them) moves the object into another room
instead, where no scheme has the same key: `{"op": "move", "id": "<id>", "room": "<room>"}`. Moving
works for a frozen object as well, and it is enough for `setup`. Afterwards the object can be deleted
there, unless something still names it ([deleting a scheme in use](../developer/operations.md#deleting-a-scheme-in-use)). If it carries `builtin: true`, the module still refuses that. First take the marks off: end its
`supersedes` link if it has one, before the update or in the same order, and set `builtin` to `false`,
`edition` to 0 and `family` to the value of `key` in one update. That update is checked like any
other, so wrong values in a hand-made object have to be put right in the same order; otherwise it is
refused with the error of the first wrong value. A frozen object with `builtin: true` can be neither
changed (the kernel refuses it) nor deleted (the module does); it stays in the other room, where it counts as no edition. Move only objects named under `foreign` or holding a key
as described above, never an edition of the module.

### An object that is a base scheme and a signal scheme

An object can carry both scheme types only if it was stored before 0.11.0; the module refuses to
save one since. `check` cannot read it and answers `colors.kernel_answer` with its id in `target`,
and as the tenant's default it stops `resolve` the same way for everyone. Remedy: detach the type
that is wrong (`{"op": "detach", "id": "<id>", "type": "colors:SignalScheme"}`), or choose another
scheme in the configuration and delete the object, which the kernel allows once
[nothing names it any more](../developer/operations.md#deleting-a-scheme-in-use). With `builtin: true` the module refuses both
alone; set `builtin` to `false` and detach the type in one order. A frozen object cannot be changed:
choose another scheme in the configuration, then delete the object (from kernel 0.13.0-alpha.2 on; not
with `builtin: true`, which the module refuses). While a configuration names the object
as `colorScheme`, `colors:BaseScheme` cannot be detached (`colors.kind_fixed`): choose another scheme
there first, or detach `colors:SignalScheme`. In a room other than `colors` and `colors-builtin` it
cannot be detached either ([what has to stay readable](../developer/operations.md#what-has-to-stay-readable)):
move the object to `colors` first, in the same order if you like.

### If `resolve` answers `colors.no_access`

`resolve` gives every account the colors of its scheme; it answers `colors.no_access` only when
the module's own account can read neither a scheme the configuration names nor any built-in
edition of `standard` or `signal-standard`. The module lets nobody delete built-in schemes, so they were moved
out of the room `colors-builtin` or hidden, by an account with rights beyond the module's
profiles. Remedy: move them back into `colors-builtin`, or make them visible to the module again;
the next call of `resolve` works. Running `setup` again does not help: it runs only for a higher
version of the module, and it would not find the moved schemes either.

### If a person's own colors do not apply

`resolve` says in the field [`settings`](../developer/operations.md#the-settings-in-the-result) whether
the person's stored settings count. `{"state": "refused", …}` means that the kernel refused a person
their own settings; they see the tenant's default instead. The stored choice is not lost. Causes and
remedies:

| Cause | Remedy |
|---|---|
| the right the person holds in their own room (`base:self`) is missing or blocked there, or the settings object is hidden | none within the tenant, see below |
| the account ended while the call ran | none needed |

The kernel's interfaces let nobody bring about the first cause, and nobody undo it, a tenant administrator
included: rights at the root do not reach a person's own room, and the assignments there are the kernel's. It
therefore points to a change made in the database itself, or to a faulty restore. That is a matter for the
operator of the instance: restore the tenant from a backup taken before, or report it to the maintainers of the
kernel. Saving the settings again does not help; the kernel assigns `base:self` only when it creates the room.

### On an older kernel

The module needs kernel 0.13.0-beta.2 or later. What a kernel that is too old does with the package:

| Kernel | Installing the package | Package in the modules directory at the start, for example from an image |
|---|---|---|
| 0.13.0-alpha.2 to 0.13.0-beta.1 | refused with `module.kernel_too_old` | the server starts **without the module** |
| 0.12.2 to 0.13.0-alpha.1 | refused with `module.bad_part` | the server starts **without the module** |
| before 0.12.2 | not refused for this: it does not know `minKernel` | not left out for this either; the module's code does not fit these kernels, and the start can fail. Do not run the module there |

- **`module.bad_part` means "kernel too old" here.** The kernels that answer it read `minKernel` only as
  `MAJOR.MINOR.PATCH` and cannot read `0.13.0-beta.2`. Their message asks to install the module again; that does
  not help. Upgrade the kernel.
- **The start does not stop, although `colors` is mandatory.** The server leaves the module out, together with
  every module that requires it, and serves all tenants with the others. The log says `module not loaded`
  with `module.bad_part` or `module.kernel_too_old`, and `GET /v1/modules` lists the module with `"loaded": false` and the error. A server
  that runs is therefore no proof that the module does: look there after a change of the image or the
  package. Remedy: upgrade the kernel; the next start loads the module and runs [`setup`](#if-setup-fails).

### Before a kernel upgrade

From 0.13.0-alpha.2 on, the kernel checks at the start whether the code of each module fits its
interfaces. It leaves out a module whose code does not fit, but **not a mandatory one: `colors` is
mandatory, so the start stops** with `module.code_mismatch`. This happens only if a later kernel no longer
offers the module interface this package was built against. Find out before the upgrade: run
`i3cm-server module check` of the new kernel image on the package
(`<modules dir>/.packages/colors.tar.gz`). If it reports `module.code_mismatch`, install a version of
`colors` that fits both kernels first, or upgrade the module together with the kernel. This concerns only a
version of `colors` you installed over the one of the image; otherwise the new image brings its own.

### What an upgrade brings in detail

- **New edition of a built-in scheme:** the newest edition is created as a new object. The previous edition stays, and references to it resolve to the newest edition ([decision 0018](../decisions/0018-families-and-editions.md)). Editions between the one a tenant has and the newest are not created.
- **Fresh tenant:** gets only the newest edition of each family.
- **From 0.5.0:** the package carries `signal-standard-2`, which the upgrade adds to each existing tenant: an edition of the signal scheme with the same signal colors as `signal-standard-1`; only the dark red–yellow–green scale moves, invisibly ([decision 0021](../decisions/0021-second-edition-of-signal-standard.md)). Configurations are not changed.
- **Tenant configuration:** existing configurations are not changed.
- **To 0.12.0, search:** `key`, `family` and `title` of the schemes are searchable; a search across
  all types finds them with `all=true` only, since schemes have no default view. The kernel rebuilds the search index of the module's objects itself, in the background after the upgrade; `reindex-search` is needed only if its log reports that this failed.
- **To 0.12.0, rights:** the module's own account gets one more right, `read` on `base:ModuleConfig` at the root (profile `colors:keeper`). The upgrade itself says only that the profile `keeper` was updated; the kernel (0.12.8) lists rights, with a mark for those beyond the module's rooms, only when a module is activated. The right is named here and in the manifest. It covers the kernel's part of each module's configuration, for the hook [`checkChoice`](../developer/operations.md#checkchoice). Configurations are checked the next time their schemes are changed.
- **To 0.13.0:** a person can choose only the default scheme or an allowed one; any other choice is
  refused with `colors.not_allowed` ([`checkChoice`](../developer/operations.md#the-choice-of-a-person)).
  Until 0.12.0 it was stored without effect. The upgrade changes no settings and needs no preparation:
  choices stored earlier stay as they are, and one that is not allowed still has no effect and
  hinders no other setting. No rights, types or profiles change, and the kernel required stays 0.12.8. A
  client that links `scheme` again with every save has to stop doing so for an unchanged choice, or it
  is refused once the permission is withdrawn.
- **To 0.14.0:** a scheme no longer changes its [kind](../developer/operations.md#the-kind-of-a-scheme):
  attaching the other scheme type is refused, and so is taking `colors:BaseScheme` off a scheme that a
  configuration names as `colorScheme` (`colors.kind_fixed`). Up to 0.13.0 a designer could turn the
  default scheme into a signal scheme, and the default silently gave way to `standard`. The upgrade
  changes nothing stored: if `resolve` shows `standard` although another default was chosen, look at the
  configuration and choose a default again. No rights, types or profiles change, and the kernel
  required stays 0.12.8.
- **To 0.14.1:** attaching a scheme type to an object, or detaching one, needs `read` on the object
  ([what a writer without `read` is told](../developer/operations.md#what-a-writer-without-read-is-told)):
  an account without it gets `object.not_found` and no longer learns that a scheme exists and of which
  kind it is. The module's profiles hold `read` on the scheme types with every other right; look at your own
  profiles only if they grant `create` or `delete` on scheme types without `read`. An order that detaches
  the only type through which its writer reads the object, and then attaches a scheme type to it, is refused as well. Nothing stored
  changes, no rights, types or profiles of the module change, and the kernel required stays 0.12.8.
- **Kernel 0.12.10:** settings of a person lie only in the person's own room. Until then an account with
  far-reaching rights could attach another module's settings type to a scheme, whose changes were then
  not checked. The upgrade notes of kernel 0.12.10 and 0.13.0 contain a query that lists such objects. The kernel
  changes none of them, but the module checks them again from their next change on; detach the settings type.
- **To 0.15.0:** the module needs kernel 0.13.0-alpha.2 or later (as images: 0.13.0-alpha.3 or later). Upgrade the kernel first, or both in one image: kernels from 0.12.2 to
  0.13.0-alpha.1 refuse the package with `module.bad_part`, not with `module.kernel_too_old`, and with the package in
  the modules directory they start without the module ([on an older kernel](#on-an-older-kernel)). With kernel 0.13 a change can span several requests
  ([explicit transactions](../developer/operations.md#explicit-transactions)): the end of such a
  transaction is refused with `colors.kind_fixed` or `colors.config_scheme` if a configuration would then name
  something other than a base scheme as `colorScheme`; for the configuration of another module one of
  the two directions stays open ([limits](../developer/operations.md#explicit-transactions)). One thing is new for
  simple orders too: taking `colors:BaseScheme` off an object is refused with `colors.kind_fixed` if the module's
  system account cannot read what is left, whether a configuration names it or not. That concerns an object
  that keeps only types of other modules, one outside the module's two rooms, a hidden one, and the
  logo of a scheme out of its reach
  ([what has to stay readable](../developer/operations.md#what-has-to-stay-readable)). For this the module declares hooks of phase
  `transaction`. As long as an active module does, the kernel keeps a list of the changed objects for
  every order of the tenant, of all modules; `colors` is active in every tenant. Before the upgrade, look at the
  `colorScheme` of the configuration of `colors`: if it is empty or names no base scheme in the module's two rooms, that configuration takes no new
  link until it is put right. Six things come with kernel 0.13.0-alpha.2 itself:
  - A person's choice of colors also counts when another module calls `resolve` for them. Until then such a
    call answered with the tenant's default.
  - A deleted configuration no longer blocks its place. If a tenant has none because it was deleted under an
    earlier kernel, this upgrade creates one with the factory defaults; look at it afterwards
    ([deleting the configuration](#deleting-the-configuration)). The `key` of a deleted scheme is free for a
    new one, as before.
  - Frozen objects can be deleted. The module still refuses to delete its built-in schemes, for every
    account but its own; schemes a tenant froze itself are no longer protected against deleting.
  - An operation on an object, also deleting a custom scheme in `colors`, needs `read` on the object; without it
    the kernel answers `object.not_found` before any hook. The module's profiles hold `read` with every other
    right. Profiles of your own that grant `create` or `delete` on scheme types alone need it too
    ([order of the checks](../developer/operations.md#what-a-writer-without-read-is-told)).
  - An end of a transaction that runs into a lock answers `order.retry` and leaves the transaction open: repeat
    the end ([explicit transactions](../developer/operations.md#order-retry-at-the-end)).
  - A scheme type taken off and attached again starts empty: give all its values.

  Four more changes come with the module:
  - The result of `resolve` has a new field `settings`, which says whether the person's stored settings
    count ([above](#if-a-persons-own-colors-do-not-apply)).
  - An account that holds `delete` but not `read` on `colors:Scheme` can no longer delete a scheme outside the
    module's two rooms, nor change one there or attach a scheme type (`colors.unreadable`)
    without reading it ([what a writer without `read` is told](../developer/operations.md#what-a-writer-without-read-is-told)).
  - A scheme `resolve` cannot compute with can no longer be chosen, for the tenant or by a person
    (`colors.scheme_unusable`, [new choices](../developer/operations.md#new-choices-and-their-values)). Choices
    stored earlier stay as they are and hinder no other change; the upgrade does not look at them. If `resolve`
    fails for a chosen scheme, repair the scheme or choose another one.
  - The configuration of the module comes into being only in the room `colors` (`colors.config_room`), also when
    its type is attached to an object. One that already lies elsewhere stays, can be changed, and no longer
    stops the upgrade; it still has no effect. Look with `GET /v1/modules/colors/config` whether its `rooms` name
    `colors`, and [move it back](#a-configuration-outside-the-room-colors) if not.

  Apart from a configuration created that way nothing stored changes, and no rights, types or profiles of the module change.
  Upgrading the kernel alone runs no `setup`; the new module version does, and otherwise finds everything in
  place. Back up before you go to kernel 0.13: the way back to 0.12 is the backup.
- **To 0.15.1:** changing the configuration of `colors` takes time by the number of schemes it names, no longer
  by the number of schemes in the tenant. Nothing else changes, and the kernel required stays 0.13.0-alpha.2.
- **To 0.16.0:** the module needs kernel 0.13.0-beta.1 or later. Upgrade the kernel first, or both in one image
  ([on an older kernel](#on-an-older-kernel)). The kernel now makes the copy of a scheme
  ([`clone`](../developer/operations.md#clone)); parameters and generated keys stay as they were. Nothing
  stored changes, and no rights or profiles do. What changes:
  - The logo of a base scheme is copied with it. Whoever clones one needs `create` on `colors:Logo` too
    (`colors:designer` holds it), and a stored logo that breaks the rules stops the copy. The answer has a new field
    `omitted` when something was left out, such as a hidden logo the caller cannot read.
  - Whoever may create in `colors` but not read there gets no `key` in the answer unless they gave one.
  - The source of a new copy stands at the kernel's reference end `clonedFrom`, no longer at `origin`. Copies made
    before keep `origin`. A client that shows the source reads both; the view shows both.
  - The end at the source that lists those earlier copies is called `originOf`, no longer `clones`: `clones` is
    now the kernel's name for the copies it made. Between the two upgrades nothing breaks: 0.15.1 loads on the new
    kernel with a warning about that name, `GET /v1/objects/{id}/ends/clones` at a scheme goes on listing
    the copies `colors:clone` made, and the kernel's own end stays hidden behind it until 0.16.0 is installed.
  - Schemes can also be cloned from the kernel without the module's operation, built-in ones included.
  - A scheme that is also the logo of another one can no longer be cloned, nor one with a type of
    another module that the caller reads but may not create
    ([what cannot be cloned](../developer/operations.md#what-cannot-be-cloned)).
  - The attempt to delete a built-in scheme is refused as before (`colors.builtin_readonly`), now with a hint for
    it: how to stop offering the scheme.
  - With kernel 0.13.0-beta.1, a custom scheme that something still names cannot be deleted: a configuration, a copy,
    or a person who chose it (`object.referenced`). Until then such a reference simply ended, except the
    tenant's signal scheme. See [deleting a scheme in use](../developer/operations.md#deleting-a-scheme-in-use).
  - With the same kernel, `delete` on `*` or on one type the account may read and an object has had since its
    creation, but no facet and no type for errors, deletes the whole object: a custom scheme that was created with a main type of another
    module goes with `delete` on that type. Built-in schemes stay.
- **To 0.17.0:** the module needs kernel 0.13.0-beta.2 or later. Upgrade the kernel first, or both in one image
  ([on an older kernel](#on-an-older-kernel)); in between, 0.16.0 runs on the new kernel, but refuses some orders that change an object and
  delete it as well: a scheme that was invalid before (`colors.definition`, for example), or the module's configuration
  after its default was unlinked (`colors.config_scheme`). Delete it in an order of its own. What changes:
  - The choice of a person no longer keeps a scheme from being deleted. It ends with the scheme, and the default applies
    to the person again. This holds for choices made before the upgrade too, without a migration; the configuration and
    copies protect a scheme as before. See [deleting a scheme in use](../developer/operations.md#deleting-a-scheme-in-use).
  - A client that ends its own choice and deletes the scheme in one order puts the `unlink` first or leaves it out: with a
    `target`, after the `delete`, it fails with `reference.not_found`.
  - Nothing stored changes with the upgrade, and no rights or profiles do.
- **Higher data format:** the hook lifts custom schemes to the new format (`format`). Frozen built-in schemes are skipped and stay in the format they were created in. The module therefore reads every format from 1 up to its current one, permanently. Only a scheme whose format is newer than the module (for example after going back to an older module release) or below 1 is rejected, with `colors.format`. A format change alone needs no new edition of the built-in schemes.
- **Changed color rule:** the result field `calc` goes up ([architecture](../architecture.md#determinism)). The release notes name the roles whose visible values change.

## Packages

CI checks the declarative part with the kernel's `typecat` (against a pinned commit of kernel 0.13), builds and
tests the Rust workspace, and builds the component for `wasm32-wasip2` against the kernel's WIT
world `i3cm:module@0.12.0`, pinned in `ops/wit/` with its checksum and compared in CI with
the kernel tag that has it as its world and with that pinned commit ([decision 0023](../decisions/0023-pinned-wit-file-and-fake-host.md)). On a release tag
`v<x.y.z>` CI checks that the tag, the Cargo version and `version` in `i3cm/module.ts` are equal,
packs the module with the kernel's `pack.mjs` and the component (`--wasm`), and the release job
signs the package and publishes it like other i3cm modules.

The server's own catalog check (`i3cm-server catalog check`) does not run in CI: `typecat` runs
there without a server binary (`--server none`). Run it before installing a new version on a
kernel of the target version, for example with `typecat check` and `--server` pointing to that
kernel's `i3cm-server`.
