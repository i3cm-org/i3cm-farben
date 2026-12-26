# Operations

The operations are called like the operations of any other module: `POST /v1/modules/colors/ops/{op}`
with the parameters as a JSON body, for example `POST /v1/modules/colors/ops/clone` with
`{"source": "<id>", "title": "Our colors"}` (see the kernel's
[REST API](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/api.md) and
[module operations](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/modules.md)).
Ids are object ids. Errors have the kernel's form `{"error_id", "description", "params", "hint",
"status"}`, with `hint` naming the next step ([error form](#error-form)). Every error
that concerns a field names it in `field` (`colors[3].l`, `modules[2].name`); where the next step
concerns another object, `target` carries its id, which a page turns into a link. Both are fields
of their own, not only part of the hint; the module's texts use them as the variables `$field` and
`$target` (a text shows `$field`; `$target` is the link). Only `colors.logo_type` and
`colors.logo_size`, which concern the file as a whole, `colors.no_access` of `resolve`, and the
component's own errors `colors.unreadable`, `colors.unknown_operation` and `colors.kernel_answer` have no `field`.

`field` names a place in two notations. Reading a [`preview`](#preview) definition names entries
of a list by their index (`colors[3].l`, `classes[0].darkLock`, `shadeRules[1].chroma`), because
an entry that cannot be read has no name yet. Validation, which runs on entries that were read,
names the colors and the modules by index as well (`colors[3]`, `modules[2].name`), but shade
rules, text rows and signal classes by their name (`shadeRules.muchLighter.amount`,
`texts.light.muted`, `classes.ok.icon`), and references of the configuration by attribute
(`colorScheme`, `allowed[1]`).
`dataSource` operations only read data. They return a result and write nothing; the kernel runs
them on a read-only handle, also when another module calls them with `call-data`.

**Built so far:** the WebAssembly component with [`resolve`](#resolve), [`check`](#check),
[`preview`](#preview), [`clone`](#clone) with its hook `nameCopy`, the hook [`validate`](#validate) on schemes and logos,
the hook [`checkChoice`](#checkchoice) on configurations and on a person's choice, the lifecycle hook
[`setup`](#setup) and the [error form](#error-form).

`check`, `preview` and `clone` work only as the caller: they read what the caller may read and
`clone` writes with the caller's rights. None of them acts as the module's system account. What
they need follows from what they read and write: `check` reads a stored scheme and needs
`colors:reader`; `preview` of a signal scheme reads its base scheme and needs it too; `preview` of
a base scheme reads nothing of the tenant (only the names of the active modules, which every
account may read) and needs no profile; creating the copy of `clone` needs `colors:designer`
([profiles](../tenant-admin/README.md#profiles)). Without the right the kernel's own error comes
back unchanged (`object.not_found` for a scheme the caller may not read, `rights.denied` for a
create the caller may not make, or `room.unknown` where the caller cannot read the room `colors` either). An id the kernel cannot read as an id at all gives its
`object.bad_id`.

`resolve` is the one operation that also reads as the module's system account: it reads the
person's settings and the schemes named in its parameters as the caller, and the tenant's
configuration and the schemes chosen there as the system account, so that every account gets the
values of the scheme that applies to it ([`resolve`](#resolve)).

Errors come in a fixed order in `check` and `preview`: first the scheme (reading it, its
`format`, its values), then `modules`, then `base`.

| Operation | Kind in the manifest | Works as | Parameters | Effect |
|---|---|---|---|---|
| [`resolve`](#resolve) | `dataSource`, `impersonates: ["system"]` | the person's settings: the caller. The tenant's configuration and the chosen schemes: the module's system account (see below). Schemes named explicitly: the caller | `{ base?, signal?, person?, etag? }` | final values for light and dark |
| [`check`](#check) | `dataSource` | the caller | `{ scheme, base?, modules? }` | check results |
| [`preview`](#preview) | `dataSource` | the caller | `{ definition, base?, modules? }` | resolution and check results for a definition that is not saved; writes nothing |
| [`clone`](#clone) | writing | the caller | `{ source, title, key? }` | creates a copy in the room `colors` |
| [`nameCopy`](#a-clone-without-this-operation) | `hookOnly`; phase `after` on create of schemes | the identity of the order | the kernel's hook parameters | gives a clone its key, its family and the marks of a custom scheme; does nothing for any other create |
| [`validate`](#validate) | `hookOnly`, `impersonates: ["system"]`; phase `commit` on create and update of schemes and on create and content of logos, phase `before` on attaching a scheme type and on delete of schemes, phase `transaction` on detaching one | the identity of the order; reads as the system account where the writer cannot, and tells the room of a scheme as the system account; in phase `transaction` the system account | the kernel's hook parameters | structural validation of schemes and logos, built-in schemes only by the system account |
| [`checkChoice`](#checkchoice) | `hookOnly`, `impersonates: ["system"]`; phase `commit` on create of `colors:Config`, and on link and unlink of the references to schemes in `colors:Config` and of `colorScheme` in every module's configuration, and on link of `scheme` in `colors:Settings`; phase `transaction` on a link of `colors:Config` | the identity of the order, with which it reads a person's settings; reads the configuration and the referenced schemes as the system account; in phase `transaction` the system account | the kernel's hook parameters | validation of the tenant's choice and of a person's new choice |
| [`setup`](#setup) | `hookOnly`, `impersonates: ["system"]` | the system account | — | lifecycle hooks `activate` and `upgrade` |

Changing a scheme is an ordinary kernel `update`. There is no separate operation for it, and no
separate "recompute" either: derived values are never stored
([decision 0009](../decisions/0009-colors-computed-on-the-server.md)).

A `dataSource` operation may act as the module's system account when the manifest lists it in
`impersonates`; the kernel keeps that handle read-only, like the caller's. `resolve` reads as the
system account this way until the kernel can give every account a profile of a mandatory module
([decision 0011](../decisions/0011-rights-and-reading-on-behalf.md)).

## `resolve`

| Call | Result |
|---|---|
| without parameters | resolves the caller's effective choice (see [tenant-admin/README.md](../tenant-admin/README.md#effective-choice)) |
| with `base` and/or `signal` | resolves exactly these schemes, if the caller may read them; with `base` alone, together with the tenant's signal scheme; with `signal` alone, on the paper of the caller's effective base scheme |
| with `person: false` | ignores the person's settings and uses the tenant default (`person` defaults to `true`) |
| with `etag` | if the caller's last result is still valid, answers only `{ "etag": "…", "unchanged": true }` without computing |

All parameters are optional; `null` counts as not given. `base` and `signal` are ids, `person` is
`true` or `false`, `etag` is the text of an earlier result. A parameter of another kind, a `base`
that names no base scheme and a `signal` that names no signal scheme give `colors.params`.

Who reads what, in this order:

1. **The person's settings**, with the caller's own access, before anything else: `mode`,
   `highContrast` and the chosen `scheme`
   ([`colors:Settings`](types.md#colorssettings-choice-of-a-person)). The system account does not
   reach a person's own room. An agent, a drone or the system account has no settings, nor has
   code that does not run in a request of the person (the kernel's `settings.not_person` and
   `settings.not_requested`): for them the tenant's default applies, and `mode` is `system`.
   `person: false` skips this step. The chosen `scheme` is a reference, which the settings view
   names only when the person may read the scheme: a person who may not (or no longer) read it,
   for example after losing `colors:reader`, has no choice, and the default applies. The settings
   count in the same way when another module's code calls `resolve` in a request of the person
   (`call-data`, a hook): from kernel 0.13.0-alpha.2 on, the kernel gives each module the person's
   settings of that module there too. If it refuses a person their own settings all the same,
   the tenant's default applies, with `mode` `system` and without high contrast, and the result says
   so ([`settings`](#the-settings-in-the-result)). Any other error of the kernel is the answer of the call.
2. **Schemes named in `base` and `signal`**, with the caller's access: a scheme the caller may not
   read gives the kernel's `object.not_found`. A named scheme is used as it is, also an older
   edition of a built-in scheme: naming a scheme asks for exactly that one, while the newest
   edition stands in only for references of the choice.
3. **The tenant's choice**, as the module's system account: the configuration and the schemes it
   and the person chose, for the [effective choice](../tenant-admin/README.md#effective-choice)
   and the tenant's signal scheme. A reference whose scheme the system account cannot read
   (moved out of the module's rooms, hidden, or deleted under a kernel before 0.13.0-beta.1) counts as ended: a person's choice then gives
   way to the default, and a tenant default that cannot be read to the newest edition of
   `standard`; a contrast scheme that cannot be read, or that is no base scheme, counts as none,
   and the person's choice applies. A reference to an older edition of a built-in scheme resolves
   to the newest edition of its family ([decision 0018](../decisions/0018-families-and-editions.md)),
   and the person's choice is compared with the default and `allowed` by family: a person who
   chose `standard-2` while `allowed` names `standard-1` keeps the choice. A custom scheme never
   counts as an edition, whatever its key or family. Whether `allowed` names the
   chosen scheme is asked of the configuration, which holds the reference, never of the scheme
   ([long lists](#long-lists-of-allowed-schemes)). The built-in editions are asked for once per call.
4. **The logo**, with the caller's access: the logo of the resolved base scheme, else the logo of
   the tenant's default scheme, else none; `null` also when the caller may not read it. A logo
   takes the rights of its scheme (`@partOf`, `@inheritsRights`), so an unreadable logo of a
   readable scheme does not occur; if it ever did, the default's logo would be shown, because the
   kernel's views leave out what cannot be read. When `base` is named, the default is read only for its
   logo, and an error there (`colors.format`, `colors.no_access`) gives no logo, not a failed call.

Errors come in this order: the parameters (`colors.params`), the person's settings, the named
schemes (`object.not_found`, `colors.params`, `colors.format`), the tenant's choice
(`colors.format`, `colors.no_access`), then the computation. With an `etag` that still holds,
nothing is computed, so errors of the computation do not occur; errors of reading
(`colors.format`) still do.

Nothing is written. Who may call it: every account of the tenant, also without a profile of the
module, for the values of its effective choice; naming `base` or `signal` needs the right to read
them (`colors:reader`), and so does seeing a logo.

Result (shortened: `colors` has `length` entries, `signals` has 16, `scale` has 5; the values are
those of the built-in `standard` scheme, color 0, of the class `ok` and of step 0 of the scale):

```json
{
  "calc": 1,
  "etag": "<hash of ids, versions, choice and calc>",
  "base":   { "id": "…", "version": 3, "key": "standard-1", "title": "Standard", "length": 24 },
  "signal": { "id": "…", "version": 1, "key": "signal-standard-2", "title": "Signal Standard" },
  "mode": "system",
  "logo": null,
  "settings": { "state": "read" },
  "light": {
    "paper": "#ffffff",
    "text": { "text": "#181b20", "inverse": "#f9fafc", "muted": "#646870", "disabled": "#92959a",
              "black": "#000000", "white": "#ffffff", "ruleFailed": [] },
    "colors": [
      { "n": 0, "oklch": [0.67176, 0.15, 25.0], "base": "#e36c65",
        "shades": { "muchLighter": "#ffedeb", "lighter": "#ffc6c0", "slightlyLighter": "#f4817a",
                    "slightlyDarker": "#cc5752", "darker": "#a03433", "muchDarker": "#630b10" },
        "roles": { "surface": "#ffedeb", "selected": "#ffc6c0", "header": "#e36c65",
                   "hover": "#f4817a", "pressed": "#ffc6c0", "border": "#a03433", "text": "#630b10",
                   "rowHover": "#ffdad6", "focus": "#a03433" },
        "on": { "surface": "text", "selected": "text", "header": "text", "hover": "text",
                "pressed": "text", "rowHover": "text" },
        "mutedOn": { "surface": true, "selected": false, "header": false, "rowHover": false } }
    ],
    "signals": [
      { "key": "ok", "icon": "checkmark", "color": "#487726", "text": "#487726", "surface": "#f4f6f4",
        "textFound": true }
    ],
    "scale": [
      { "color": "#94000c", "on": "white", "surface": "#f7f3f3" }
    ]
  },
  "dark": { "…": "same shape as light" },
  "clipped": [ { "where": "0 light muchLighter", "cTarget": 0.033, "cActual": 0.0194 } ]
}
```

What the result contains:

- **For each mode:** paper, the text colors, and for every wheel number the base color, six shades and all nine [roles](color-rules.md#roles).
- **`on`:** for each filled role (`surface`, `selected`, `header`, `hover`, `pressed`, `rowHover`), which [text color](color-rules.md#text-colors) applies. It is one of `text`, `inverse`, `black`, `white`.
- **`mutedOn`:** whether muted text may be used on that role. The check `text.muted` measures exactly the roles marked `true` here.
- **`ruleFailed`:** the text roles (`muted`, `disabled`) whose rule found no value; such a role then carries the color of `text` (see [text colors](color-rules.md#text-colors)). Empty for all built-in schemes.
- **Signals:** each signal class gives three values: signal color, signal text and signal surface. `textFound` is `false` if the [search for the signal text](color-rules.md#signal-scheme) found no candidate; `text` is then the last candidate.
- **`scale`:** the five steps of the [red–yellow–green scale](color-rules.md#red-yellow-green-scale), step 0 (red) to 4 (green), each with `color`, `on` (`black` or `white`, the text on `color`) and `surface`. Empty when no signal scheme is resolved. Use it only on paper or on its own surface ([user interface](ui.md#red-yellow-green-scale)).
- **`logo`:** `{ "id": "…", "version": 1 }` for the [logo that applies](types.md#colorslogo), or `null`. The frame loads the image through the kernel's content path with the person's own read right; for a caller without `colors:reader` the value is therefore `null`.
- **`clipped`:** lists every value whose chroma was [clipped](color-rules.md#clipping) to sRGB by more than 0.002 (the reduction rounded to five decimals, as in the findings), with its place (`where`), the target C (`cTarget`) and the actual C (`cActual`), in the order of computation: base colors, shades and `rowHover` per number, then per mode the paper and the text colors, then the signal colors per class, light before dark, then the steps of the scale, light before dark, each from step 0 to 4 (both only when a signal scheme is resolved). The places have the mode as second word: `0 light muchLighter`, `3 dark base`, `paper light`, `text dark muted`, `new dark signal`, `scale light 2`. Smaller reductions are not listed. The size of the reduction is not a field here; it is the `value` of the finding `clip.base`, `clip.shade`, `clip.text`, `clip.signal` or `clip.scale` in the [`check`](#check) result.
- **`calc`:** the version of the color rules ([architecture](../architecture.md#determinism)).
- **`etag`:** changes whenever one of the two scheme versions, the choice (tenant configuration, the person's settings and their [state](#the-settings-in-the-result)), the logo, `calc` or the version of the module changes. The module version is part of it because a new version may add fields to the result (such as `scale`) without changing `calc`. It may also change when the answer stays the same, for example after a change of the person's settings or the configuration that does not change the scheme. It is a hash (32 hexadecimal digits) of the version of the module, `calc`, and the id and version of the base scheme, the signal scheme, the configuration, the person's settings and the logo, and the state of the settings; a choice that leads to another scheme changes the id in it. Compare it only for equality. The `etag` is a cache key, not a security feature: it protects nothing, anyone who knows what it hashes can compute it, and a client must draw no conclusion about rights from it (the answer `unchanged` says only that the result would be the same, never that the caller may read anything). A conditional HTTP request (`If-None-Match`) does not exist for operations; pass the `etag` as a parameter instead: if it still holds, the answer is only `{ "etag": "…", "unchanged": true }` (TypeScript `ResolveUnchanged`), and nothing is computed (the reading above still takes place: the `etag` is compared with what was read).
- **`base`, `signal`:** id and version of the two schemes, with `key`, `title` and, for the base scheme, `length`. `signal` is always there: `resolve` always resolves a signal scheme. A caller without `colors:reader` sees these too for the schemes of its effective choice ([decision 0011](../decisions/0011-rights-and-reading-on-behalf.md)).
- **`mode`:** the person's setting (`system`, `light` or `dark`), `system` without one; the frame decides the mode that is shown.
- **`settings`:** whether the person's stored settings count in this result ([below](#the-settings-in-the-result)).

### The settings in the result

The field `settings` is in every whole result, also when `base` and `signal` are named:

| Value | Meaning |
|---|---|
| `{ "state": "read" }` | the person's stored settings were read and count. A stored scheme that is no longer allowed or that the person may not read still gives way to the default |
| `{ "state": "none" }` | there are none: the person never stored any, the caller is no person, the code does not run in a request of a person, or the call said `person: false`. The tenant's default is the right answer |
| `{ "state": "refused", "function": "person-settings" }` | the kernel refused the person their own settings (an error `object.*`). The tenant's default is shown, and the person may have chosen something else |
| `{ "state": "refused", "function": "get" }` | the same, when the settings object was read; nothing of what was read before counts |

`refused` is no error: the person can mend none of its [causes](../operator/README.md#if-a-persons-own-colors-do-not-apply),
and colors are needed all the same. A caller that shows or stores a result as the person's choice looks
at the field first. The state is part of the `etag`, so a result with refused settings never passes for
one without settings, and the choice shows as soon as the kernel gives the settings again. The short
answer `unchanged` does not carry it: it is that of the result the `etag` came with.

### Long lists of allowed schemes

The view of the configuration names at most 100 entries of `allowed`. With more, `resolve` reads
the rest from the end `allowed` of the configuration, page by page (`ends`, 500 links per page),
until it finds the chosen scheme (any edition of its family for a built-in one). The kernel cuts a
page before it leaves out what the reader may not read, and names no end of the list, so a short
page does not end the search. An empty page does, and so does the fifth page: what was not found by
then counts as not allowed, and the tenant's default applies. This fails closed on purpose. It
matters only for lists with 500 unreadable entries in a row or with more than about 2,500 entries.
The page of 500 is the kernel's most (0.12.8); the search counts on it.

With 603 entries, all readable, a person's choice among the first 100 costs no further host call,
one among the others one or two, and a choice that is not allowed three. Without a chosen scheme,
or with the default as the choice, the list is not read at all.

A call is not free inside the kernel: it builds a view of the configuration and of every scheme on
the page. A choice that is not allowed costs about 500 views at 603 entries and up to 2,500 at the
limit, in every `resolve` of that person, and the kernel ends a call after 10 seconds
(`module.timeout`). Measured on a test host with kernel 0.12.8, for a choice that is not allowed
(median): 0.4 s at 603 entries, 1.6 s at 2,602. Keep the list to the schemes people are really to
choose from.

## `check`

`check { scheme, base?, modules? }` returns the findings for the stored scheme `scheme` (its id),
read with the caller's access.

- **Base scheme:** checked together with the modules active in the tenant. Without `modules` the
  operation reads them from the kernel (the host function `modules()`): every module with
  `active: true`, its start number from `color.start`, and `start: null` where the module declares
  no start number. A module installed but switched off in the tenant does not count, and neither
  does the kernel's own entry `base`: it is the kernel, not a module with a place on the color
  wheel. Only if the kernel cannot give the list are the start-number checks skipped
  (`skipped`); a list from the kernel beyond the limits of `modules` (more than 200 active
  modules, a name longer than 64 characters) is `colors.kernel_answer`. With `modules` the given
  list is used as it is, without asking the kernel; an empty list is a given list. Of `base` only
  the kind is checked (a string or absent); the object is not read.
- **Signal scheme:** checked on the paper of a base scheme ([checks](checks.md)): the one named in `base` (its id), or
  else the tenant's default base scheme as the caller can read it, that is the `colorScheme` of
  the tenant's configuration, where a built-in edition counts as the newest edition of its
  family ([decision 0018](../decisions/0018-families-and-editions.md)); without a configuration
  the newest edition of `standard`. A default the caller may not read is not named to the caller,
  so the newest `standard` takes its place; the result says which base scheme was used. A
  built-in edition is told as `setup` tells it ([what counts as an edition](#setup)): an object
  with `builtin: true` that is frozen and lies in `colors-builtin`. A built-in scheme that is not
  frozen is no edition and counts as a custom scheme; it is passed over before anything else of it
  is read. In the search for the newest edition, family and edition are read from the
  attributes before the kernel is asked for the room, newest first; a frozen object with
  `builtin: true` whose family or edition cannot be read is no candidate and is passed over,
  where `setup` stops with `colors.kernel_answer`. The result names that base scheme as `base: { id, version }`. If the caller
  can read no base scheme, `colors.no_access` with `field: "base"`: naming a readable base
  scheme in `base` helps. `modules` is checked against its limits but not evaluated, and
  `modules()` is not called.
- A `format` the module does not read is refused with `colors.format` before anything else of the
  scheme is read. A stored object whose attributes do not read as a scheme gives
  `colors.kernel_answer` with its id in `target`.
- A parameter of the wrong kind (`scheme` missing or not a string, `modules` not a list of
  `{ name, start }`), or an id that names no scheme (`scheme`) or no base scheme (`base`), gives
  `colors.params` with the parameter as `field`.

```json
{ "scheme": "…", "version": 1, "link": "…", "calc": 1,
  "findings": [
    { "check": "cvd.start", "level": "warning", "mode": "light", "view": "deut",
      "where": "tasks(1)/colors(22)", "value": 2.3, "limit": 3.0 },
    "…"
  ],
  "summary": {
    "text.contrast": { "violation": 0, "warning": 0, "note": 0,
                       "worst": [ { "mode": "light", "view": "normal", "value": 4.53 },
                                  { "mode": "dark", "view": "normal", "value": 4.52 } ] },
    "start.near":    { "violation": 0, "warning": 0, "note": 0,
                       "worst": [ { "view": "normal", "value": 3.0 } ] },
    "cvd.start":     { "violation": 0, "warning": 3, "note": 6,
                       "worst": [ { "mode": "light", "view": "deut", "value": 2.3 }, "…" ] }
  },
  "views": { "light": { "deut": ["…"], "prot": ["…"], "trit": ["…"] },
             "dark":  { "deut": ["…"], "prot": ["…"], "trit": ["…"] } },
  "neighbor": { "light": { "normal": { "mean": 4.3, "max": 5.8, "at": [13, 14] }, "…": {} },
                "dark": { "…": {} } },
  "modulesWithoutStart": 0 }
```

The shape of the result is pinned by snapshot tests
([`ops/logic/tests/snapshot/`](../../ops/logic/tests/snapshot)). The example is shortened (`"…"` stands for left-out entries: eight more findings of `cvd.start`,
further checks in `summary`, further modes and views). Its values are those of the built-in
`vivid` scheme with the six
[start numbers of the mandatory modules](color-rules.md#start-numbers-of-the-mandatory-modules),
taken from the reference values of the tests. `scheme`, `version` and `link` name the checked
object (`link` has the form `#a=_id&n=o:<id>`, the link a page opens); they are absent in
`preview`. A signal scheme's result also carries `base`. The order of the fields in the answer is
not part of it: the kernel passes the answer on as JSON it has read.

- **`level`:** `violation` (a fixed norm is missed), `warning` or `note` ([levels](checks.md#levels)).
- **`mode`:** `light` or `dark`. It is absent for checks that do not depend on the mode (`start.same`, `start.near`).
- **`view`:** `normal`, `deut`, `prot` or `trit`. The deficiency views are computed per mode, so with `normal` there are eight combinations of mode and view.
- **`where`:** the place, in these forms:

  | Check | `where` | Example |
  |---|---|---|
  | `text.contrast` on a filled role | number and role | `7 hover` |
  | `text.contrast`, text in module color | number and `text/surface` or `text/paper` | `7 text/paper` |
  | `text.muted` | `paper`, or number and role | `3 surface`, `3 rowHover` |
  | `text.disabled` | `paper` | `paper` |
  | `text.muted`, `text.disabled` when the rule found no value | `rule` | `rule` |
  | `surface.paper`, `surface.selected` | number and role | `3 surface`, `3 selected` |
  | `border.contrast` | number, `border` and ground (focus is the same value and is not reported separately) | `3 border/surface`, `3 border/paper` |
  | `neighbor.step` | the two numbers of the largest step | `23-0` |
  | `start.*`, `cvd.start` | the two modules with their numbers | `tasks(1)/colors(22)` |
  | `clip.base`, `clip.shade` | number, mode and what was clipped | `0 light muchLighter`, `3 dark base` |
  | `clip.text` | `paper` and mode, or `text`, mode and role | `paper light`, `text dark muted` |
  | `clip.signal` | class, mode and `signal` | `new dark signal` |
  | `signal.color` | class and `color/paper` | `warning color/paper` |
  | `signal.text` | class and `text/paper` or `text/surface` | `ok text/surface` |
  | `signal.text` when the search found no candidate | class and `rule` | `ok rule` |
  | `signal.distance`, `signal.cvd` | the two classes | `ok/done` |
  | `scale.color` | `scale`, the step and `color/paper` or `color/surface` | `scale 4 color/surface` |
  | `scale.step` | `scale` and the two steps of the smallest step | `scale 0-1` |
  | `scale.order` | `scale` and the first step that is not lighter than the one before | `scale 3` |
  | `clip.scale` | `scale`, mode and step | `scale light 3` |

- **`value`, `limit`:** the measured value and the threshold it missed; `scale.order` gives the number of the step and no `limit`. A finding of a text check also names the applying text color in `text`.
- **How many findings:**
  - Checks per number or class report one finding per number or class, role, ground and mode.
  - `neighbor.step` reports at most one finding per mode and view: the largest step with its place. Likewise `scale.step` (the smallest step between neighbors) and `scale.order`.
  - Checks per pair (`start.distance`, `cvd.start`, `signal.distance`, `signal.cvd`) report **at most one finding per pair and check**: the smallest value over the modes and views of that check, with the `mode` and `view` in which it occurs. If several are equally small, light comes before dark, then `deut`, `prot`, `trit`. With eight modules that is at most 28 findings per check.
  - If two modules have the same start number, only `start.same` reports for that pair.
  - The four start-number checks list at most 100 findings each, the worst ones, in the order of the pairs ([details](checks.md#how-findings-are-counted)).
- **`summary`:** for each check that was computed, the number of findings per level and `worst`, a list with the worst value per mode and view (for `start.near`, which has no mode, one entry with the view `normal`). The values are named even where no finding is reported; `scale.order` has no value and no `worst`. The counts include findings that are not listed; `omitted`, present only when it is not 0, says how many of them a start-number check left out of `findings`.
- **`neighbor`:** for a base scheme, per mode and view the mean step, the largest step and the two numbers between which it lies.
- **`base`:** signal schemes only: `{ id, version }` of the base scheme whose paper the signal scheme was checked on, so that a finding and its paper belong together without the calling page.
- **`modulesWithoutStart`:** the number of modules that name no start number.
- **`remark`:** present with more than six active modules: color alone may no longer tell them apart; icon and name do.
- **`scaleViews`:** signal schemes only: the five steps of the red–yellow–green scale as seen under color vision deficiencies, per mode and view (`deut`, `prot`, `trit`), step 0 to 4, for example `scaleViews.light.prot[3]`. These are the colors `scale.step` and `scale.order` measure; the `normal` view is `scale[i].color` in the `resolve` result. Absent for a base scheme.
- **`views`:** the colors as seen under color vision deficiencies, because the browser computes nothing: per mode and view (`deut`, `prot`, `trit`) the sRGB values of the base colors in number order (base scheme) or of the signal colors in class order (signal scheme), for example `views.light.deut[0]`. The `normal` view is in the `resolve` result.
- **`modules`:** the list `[{ name, start }]` of installed modules, at most 200 entries, each `name` at most 64 characters. Every module sets its own start number in its manifest ([start numbers](color-rules.md#start-numbers)); it is taken modulo `length`. An entry with `start: null` means "this module names no start number"; it is left out of the four start-number checks. For a signal scheme the list is checked against these limits but not evaluated; the result then has no start-number checks and no `skipped`.
- **`skipped`:** a list, present only when something was skipped. If `modules` is not passed and the kernel's host function `modules()` fails, the checks `start.same`, `start.near`, `start.distance` and `cvd.start` are not computed and the answer carries `"skipped": ["modules"]` rather than a false pass. An answer of `modules()` in another form is `colors.kernel_answer`.

The checks and their thresholds are in [checks.md](checks.md). The TypeScript type of the result
is `CheckResult` in [`i3cm/ui/resolved.ts`](../../i3cm/ui/resolved.ts) ([user interface](ui.md#typescript-types)).

## `preview`

`preview { definition, base?, modules? }` resolves and checks a definition that is not saved, for
example to show the derived dark value before a lock is set. It writes nothing and works as the
caller. The base scheme of a signal scheme and the modules of a base scheme are found as in
[`check`](#check).

- **`definition`:** a flat JSON object: `type` (`colors:BaseScheme` or `colors:SignalScheme`) and the attributes of the scheme, as the [types](types.md) name them, at most 64 KiB. The kernel reads the request and hands the parameters to the module as compact JSON; the limit counts the bytes of the UTF-8 text of the definition in that form (without the white space of the request), not characters; above it, `colors.too_large` with the field `definition`. A shortened example:

  ```json
  { "type": "colors:SignalScheme", "format": 1, "key": "my-signals", "family": "my-signals",
    "title": "My signals", "colorModel": "oklch", "derivation": "srgb", "builtin": false,
    "edition": 0, "origin": "<id of the source>",
    "classes": [ { "key": "ok", "group": "green", "icon": "check", "l": "0.62",
                   "c": "0.15", "h": "145", "darkLock": false }, "…" ],
    "darkRule": { "add": "0.1", "min": "0.6", "max": "0.85", "cf": "0.9" },
    "surfaceLight": "0.10", "surfaceDark": "0.06" }
  ```

  It is not the object as `GET` returns it: system fields such as `id`, `room` or a version, and nested parts, are unknown fields and refused. `origin` and `supersedes` are optional ids (strings) and do not change the computation; `null` means absent for every optional field.
- **Reading:** the definition is read strictly. The first error wins, in this order:
  1. Size, as above.
  2. It must be a JSON object; otherwise `colors.definition` with the field `definition`. A number beyond the range of a double, or nesting deeper than the JSON reader allows, is the same error. A key given twice in the request never reaches the module: the kernel has read the request already, and the last value counts.
  3. `type` must be present as a string; a missing `type` gives `colors.definition` with the field `type`.
  4. `format` is read before any other field and before the value of `type` is judged: a format newer than the module gives `colors.format`, even if the definition has a type name or fields this version does not know.
  5. The value of `type`: another value than the two type names gives `colors.value_enum`.
  6. The fields, in the order of the type: a missing required field or a value of the wrong kind (a string where a number belongs, a list where a record belongs) gives `colors.definition`, and `field` names the place, for example `shadeRules[1].chroma`. A `Decimal` may come as a string, as in the object API (digits, one point, a sign; no exponent), or as a JSON number (an exponent is allowed there). `summary` may come as a plain string or as the kernel answers it, `{"content", "format": "MD"}` (`format` may be left out; another format or another key gives `colors.definition`).
  7. Unknown fields are checked once an object has been read, so an unknown field in an entry of a list (`colors[3].alpha`) is reported before one on the scheme itself. Of several unknown fields of one object, the first by name is reported (`alpha` before `zeta`).
- **Rounding:** each number is rounded to the [precision of its type](types.md#numbers-and-precision) before it is validated or computed with: L, C, amounts, chroma factors and the factors of the dark rules to five decimals, hues and the shares of the signal surface to two (halves to even, on the exact binary value). A lightness of `0.671764321` gives the result of `0.67176`. A hue that rounds to 360.00 is out of range. A value that rounds to zero is 0, never -0.
- **Validation:** the rounded definition is validated like a saved object and rejected with the same [errors](#validate-errors). An invalid enumeration value reaches the module here, because the definition does not pass through the kernel; it gives `colors.value_enum` with the name of the field.
- **Parameters:** a missing `definition` (or `null`) gives `colors.params`; any other value that is
  not an object (a list, a number, a string) gives `colors.definition`. `base` and `modules` as in
  `check`.
- **Rights:** a base scheme definition is computed without reading anything of the tenant, so
  every account may preview it. A signal scheme definition reads its base scheme as the caller:
  `base`, or the tenant's default, needs `colors:reader` ([`check`](#check)).
- **Result:** `{ "resolve": …, "check": … }`. `resolve` holds the values as the logic library
  computes them (`calc`, `base` and `signal` with `key` and `title`, `light`, `dark`, `clipped`;
  the shape `ResolvedValues`): a base scheme alone, without signals and scale; a signal scheme on
  the paper of its base scheme. `check` is the `check` result of the definition without `scheme`,
  `version` and `link`; for a signal scheme it names the base scheme in `base`. The TypeScript
  type is `PreviewResult`.

## `clone`

`clone { source, title, key? }` creates a copy of the scheme `source` (its id) in the room
`colors`, as the caller, in one order of the request. The kernel makes the copy (its operation `clone` of an
order); this operation adds the title and a given key. A clone ordered
[from the kernel directly](#a-clone-without-this-operation) gives a valid custom scheme as well.

- **Requires:** read access to the source and `create` in the room `colors` on the types the copy gets, for a
  scheme with a logo also on `colors:Logo` (`colors:designer` has both).
  Without them the kernel's error comes back unchanged and nothing is created.
- **Errors:** a given `key` that violates the key pattern is rejected with `colors.key`; so is a source whose family is too long for `<family>-copy` (60 characters or more), with a hint to pass a key. Source, title and key are checked before anything is written, so `clone` can answer with any of the [`validate` errors](#validate-errors) (a `title` longer than 120 characters gives `colors.text_length`). A missing `source` or `title`, a `key` that is not a string, or a `source` that is no scheme gives `colors.params`.
- **What the copy takes over:** all notated values, also `format`. With data format 1, the only one so far, this has no effect. From a frozen source, a built-in scheme for example, everything comes as it was when it was frozen, the `summary` too.
- **What changes:** `builtin` becomes `false` and `edition` becomes `0`. `family` is set to the new key, and `supersedes` is cleared.
- **The source:** the copy names it at the kernel's reference end `clonedFrom`; from the source, `clones` lists the copies. Copies made before 0.16.0 name it at `origin` instead (from the source: `originOf`), which is no longer written. A client that shows the source reads both; no scheme has both. Only the kernel sets `clonedFrom`: an order that links `base:clonedFrom` is refused (`reference.kernel_managed`, 400), ending the link is allowed.
- **Room:** the copy is created in the room named `colors`; the kernel takes the name of a room of the module in place of its id.
- **`key`:** the given key, or `<family of the source>-copy`. If that key is taken in the room `colors`, the copy gets a running number (`-copy-2`, `-copy-3`, …), at most 100 times, so the last key tried is `-copy-101`. If that is taken too, the kernel refuses the request with `integrity.not_unique` and nothing is created. A given key is kept as it is: if it is taken, the kernel refuses the request the same way.
- **Deleting the source later:** the copy's reference to it [stands in the way](#deleting-a-scheme-in-use) until it is ended.
- **Logos:** the logo of a base scheme is copied with it, as an object of its own: a change of one does not touch the other. It is checked like a new logo, so a stored one that breaks the [rules](types.md#colorslogo) stops the copy with the error of the logo: replace or delete it first. A logo the caller cannot read, because it is hidden for example, is left out (`omitted`); without that it is read like its scheme. Only the scheme names its source, the copied logo does not name the logo it came from.
- **Result:** `{ "id": "<id of the copy>", "key": "<its key>", "link": "#a=_id&n=o:<id>" }` (TypeScript `CloneResult`).
  - `key` is missing when it was generated and the caller may create in `colors` but not read there.
  - `omitted` is there only when the kernel left something out, as it reports it: `{ "unreadable": 1, "deletedLinks": [], "noClone": [] }`,
    the number of types, parts and link targets the caller cannot read (the logo, a type of another module), ends
    whose target is deleted, and types their module keeps out of clones.

Base and signal schemes are cloned the same way.

### A clone without this operation

`{"op": "clone", "id": "<source>", "ref": "c", "room": "<id of the room colors>"}` in an order, a transaction or
the `order()` of another module does the same but for the title, which stays that of the source. The hook
`nameCopy` runs right after each scheme is created and acts only on a clone: it sets `key` and `family` as
above, `builtin` to `false` and `edition` to `0`. So a built-in scheme can be cloned this way too. It runs in
the identity of the order and needs no right beyond the `create` of the clone.

- **The clone can bring values itself:** with `"types": {"colors:BaseScheme": {"key": "ours", "title": "Ours"}}` in the
  operation (`colors:SignalScheme` for a signal scheme; the kernel refuses `colors:Scheme` with
  `clone.unknown_type`, 400) the copy keeps this key, `family` is set to it, and the title is the given one. A key that is
  taken is refused (`integrity.not_unique`), not numbered. A given `family` without a key is the base of the
  generated key. `builtin` and `edition` cannot be given: the hook sets them.
- **A later operation of the same order wins**, for example an `update` of the title. Set `key` and `family`
  together, to the same value: with `key` alone the family of the hook stays, and the order is refused with
  `colors.builtin_readonly` (`field: "family"`).
- **A long family is cut** so that the key keeps to 64 characters; only the operation asks for a key instead.
- **The room has to be named.** Without `room` the kernel puts a clone into the root room.
- **Only the two kinds of schemes** get a generated key. The clone of an object of a type that another module derives
  from one of them is refused unless a later operation of the order sets `key` and `family`.

### A source that changes meanwhile

The kernel holds the source, its logo included, until the order ends. When the source keeps changing while it is
read, or a later step of the same order meets an object another order has changed, the answer is `order.retry`
(409), also from the operation: send the request again.

### What cannot be cloned

Neither way copies

- a scheme that is at the same time the logo of another scheme: it is a part of that scheme, and the
  kernel puts the clone of a part only beside it (`clone.room_at_part`);
- a scheme that also carries a type of another module, if the caller can read that type but not create it
  in `colors` (`rights.denied`, or `room.unknown` where the caller cannot read the room). A type the caller
  cannot read is left out, and so is one its module leaves out of clones; one its module forbids to clone
  refuses the clone (`object.no_clone`).

## `validate`

`validate` is the handler of the module's hooks on schemes and logos (`hookOnly`); the kernel runs
it, nobody calls it. It runs in the identity of the order, on a read-only handle, and writes
nothing. It reads an object as the module's system account, which reads every scheme and logo of
the module completely, and with the hook's handle where the system account cannot read it (a room
outside the module's). Only when both answer `object.not_found` is the object gone from the end
state (deleted later in the same order), and it passes; any other error of the kernel is the
hook's answer. The errors are derived from the system account's full view of the object: their
places can name parts the writer's profile does not read (a place and a kind, never a value of
them). Each run takes the system account's handle once (`impersonate`, one line in the
audit trail per run); reading as that account first needs it in every run.

The kernel runs the hook once per object at the end of an order, whatever types the object carries
and however many events named it. An object can be a scheme and a logo at once (created with both
types, or one attached later), so the hook in phase `commit` does not go by the event: the types of
the object at the end of the order decide. A scheme type brings the scheme's checks, `colors:Logo`
the logo's, both types both, whichever event came first and also when the order touched only one
side. An object that carries both scheme types at the end of the order is refused for every account
(`colors.definition`, `field: "type"`, after the checks for `colors.builtin_readonly` and before
the values), because `check` and `resolve` cannot read it; one stored earlier is put right by
detaching one of the two types or deleting it (with `builtin: true` only by an update that takes the
mark off and the detach in one order; a frozen one can only be deleted, from kernel 0.13.0-alpha.2 on, and with `builtin: true` not
even that, [operation](../operator/README.md#an-object-that-is-a-base-scheme-and-a-signal-scheme)). A view
names only the types its reader may read: where an event names a side the system account's view does not show, the hook's handle is
asked for it. The marks of a built-in scheme lie in the part `colors:Scheme`, which a right on
`colors:BaseScheme` alone does not show: where an event names a scheme and neither view shows that part,
the order is refused with [`colors.unreadable`](#validate-errors) (the object in `target`).

| Hook | Phase | What it checks |
|---|---|---|
| `colors:Scheme` (both subtypes), `create`, `update`, and `link` at the end `supersedes` | `commit`: once per scheme at the end of the order, on its end state; `triggers` lists every event | an object that carries no scheme type at the end (a type detached later in the order) passes; otherwise, in this order: `builtin: true` written by any account other than the system account (`colors.builtin_readonly`, `field: "builtin"`); any write to a scheme in `colors-builtin` by another account (the same error and field); attributes that do not read as a scheme (`colors.definition` with the place, `colors.format`); on every scheme but one the system account created in `colors-builtin`, the marks of a built-in scheme (`colors.builtin_readonly`, `field` the first of `builtin`, `edition`, `supersedes`, `family`); both scheme types on one object (`colors.definition`, `field: "type"`); the values (the other [errors](#validate-errors)) |
| `colors:Scheme`, `create`, looked at only when it is an `attach` | `before`: on the state before the attach | an object that carries one scheme type gets the other one, for every account that reads the object or created it in the same order (`colors.kind_fixed`, `field: "type"`, the object in `target`; [the kind of a scheme](#the-kind-of-a-scheme)); [what a writer without `read` is told](#what-a-writer-without-read-is-told) |
| `colors:Scheme`, `delete` (also detaching a scheme type) | `before`: on the state before the delete | an object with `builtin: true`, or any scheme in `colors-builtin`, deleted by any account other than the system account (`colors.builtin_readonly`, `field: "builtin"`; [for a writer who reads the object](#what-a-writer-without-read-is-told); the `hint` for a delete says how to stop offering the scheme). Then, only for a detach of `colors:BaseScheme` and for every account: an object that the `colorScheme` of a configuration names, of this module or another, as far as the account that reads the scheme (the system account, or else the writer) can read the configuration (`colors.kind_fixed`, `field: "colorScheme"`, the configuration in `target` if the writer may read it) |
| `colors:Scheme`, `detach` | `transaction`: once at the end of a transaction, on its end state, for all schemes that lost a type in it | an object that lost `colors:BaseScheme`, does not have it at the end and is named as `colorScheme` by a configuration the system account can read; also one that lost it, still exists and that the system account cannot read at the end ([what has to stay readable](#what-has-to-stay-readable)). Both `colors.kind_fixed`, `field: "colorScheme"`, the object in `object` ([explicit transactions](#explicit-transactions)) |
| `colors:Logo`, `create`, `content`, and `link` at the end `scheme` | `commit`: at the end of the order, on its end state | a logo whose scheme lies in `colors-builtin`, written by any account other than the system account (`colors.builtin_readonly`, `field: "builtin"`; built-in schemes carry no logo); then the media type and the size of the stored content; more than 256 KiB is refused before the bytes are read (`colors.logo_size`, or `colors.logo_type` for a media type other than PNG and SVG); then the bytes, read with `content(id)`: PNG signature, size, and the [SVG check](types.md#svg-check) for `image/svg+xml`. Bytes that cannot be read: a PNG is judged by its media type, an SVG is refused (`colors.logo_svg`, `field: "syntax"`). A logo without content passes when the order wrote none, and writing its content runs the hook again; when the order wrote content and neither the system account's view nor the writer's shows any, what was stored cannot be told, and the hook refuses with `colors.kernel_answer` (`function: "get"`, the object's id in `target`) |

- **Who writes.** The hook compares `me()` of its handle with `me()` of the handle it gets from
  `impersonate("system")`; when both are the same account, the system account writes. The kernel
  runs lifecycle hooks, and the hooks of their orders, as the system account, so
  [`setup`](#setup) passes. A `commit` hook runs in the identity of the order as a whole: in an
  order a person started, the person writes, also where module code wrote through the system
  account.
- **Rooms.** `colors-builtin` belongs to the module: only the system account creates, changes,
  links or deletes schemes there, or adds a logo to one, also against accounts with more rights
  than the module's profiles (a tenant administrator). The field is `builtin`, the mark that makes
  a scheme one of that room, and the hint (clone the scheme, change the copy) is the way out.
  Every other room is held to the rule of the room `colors`, and so is an object in
  `colors-builtin` that another account created. The room is told as `setup` tells it: by the
  rooms the view names, else by `may(id, "history")` as the system account, which the module's
  profiles grant on schemes in `colors-builtin` only. A logo lies where its scheme lies; its room
  is told by the room of its scheme.
- **Links.** A link is an event at both of its ends. The hook sits at the end `supersedes`, the
  end of the scheme that carries the reference, so every link of it runs the hook on that scheme,
  in an order of its own too; the other end (`supersededBy`) adds nothing. A logo's link to its
  scheme runs the logo's hook at the end `scheme`.
- **Before or at the end.** The checks of values run in phase `commit`, on the end state, not in `before`:
  only the end state shows what several operations, an `attach` and the links of one order make
  together. A refusal in `commit` undoes the whole order, so nothing of it is written either way.
- **Media type.** The kernel stores the media type of a content in lower case and without
  parameters, and the hook compares that stored value exactly: `image/png` or `image/svg+xml`. A
  client that sends `image/svg+xml; charset=utf-8` stores `image/svg+xml`, which passes when the
  content is a clean SVG. The module's user interface sends `image/svg+xml` and `image/png` without
  parameters.
- **Rights.** Phase `before` runs before the kernel checks the right of the operation, but from 0.13.0-alpha.2
  on after its check that the writer reads the object:
  [what a writer without `read` is told](#what-a-writer-without-read-is-told).
- **Errors of the interplay.** Hook parameters of another type, phase or without `id` (in phase
  `transaction` without a list `changed`) give `colors.params` (`field`: `type`, `phase`, `on`, `id`
  or `changed`): the manifest and the component disagree. A
  logo's `content` without `mediaType` or `size` gives `colors.kernel_answer` (`function: "get"`).
- **A logo taken off again.** Once an event of the order named `colors:Logo`, the logo side is checked
  even when no view shows the type at the end: the hook cannot tell a detached type from one nobody
  here may read. An order that writes content and then detaches `colors:Logo` is therefore refused
  with `colors.kernel_answer` (or `colors.logo_type`, if another type of the object keeps the
  content). Detach the type in an order of its own.
- **What is stored already.** The hook checks what an order writes. Objects saved before the hook
  existed are checked the next time they are changed; a frozen built-in scheme is never changed.
- **Not covered by the hook.**
  - The end of an account deletes the objects in its person's own room without a hook. No scheme is
    among them: from kernel 0.12.10 on, the kernel lets none be moved, placed, created or attached there.
  - Placing, removing and moving an object (`place`, `remove`, `move`) run no hook in the kernel;
    a module cannot hook them. No profile of the module grants `place` or `remove`; the kernel's
    profiles `base:admin` (the guardian role) and `base:person-clerk` hold both on every type at
    the root, so their holders can move a scheme into or out of `colors-builtin`. An object moved
    in does not count as an edition: no other account can give it `builtin: true` while the hook
    runs, and for `setup`, `resolve` and `validate` an edition must also have been created by the
    system account. Any later write to it there by another account is refused. A built-in edition
    moved out is no longer found ([`colors.no_access`](#validate-errors) for `resolve`). This
    closes once the kernel offers a hook on placing.
  - Ending a link (`unlink`) runs no hook of the module: taking `supersedes` off sets no mark.
  - A logo not yet linked to a scheme has no room rule of its own; linking it runs the hook with
    the rule of its scheme.
  - The kernel's redaction writes new content without a hook; a redacted logo is not checked
    again. Redaction is an administrative function with its own right, which no profile of the
    module grants.
  - An object, or a side of it (scheme or logo), that neither the system account nor the hook's
    handle can read (an object an account creates with `create` but without `read` in a room outside
    the module's) passes unchecked; only a logo whose content the order wrote is refused then. The
    module's profiles do not reach the case.
  - A type another module derives from `colors:BaseScheme` or `colors:SignalScheme` is not taken for
    a scheme: the kernel runs the hook for it, but a view names only the derived type, and the
    object passes unchecked, also with `builtin: true`. `resolve` and `check` do not read it as a
    scheme either. No module derives from these types today.
  - A `supersedes` reference to a scheme the system account cannot read (in a room outside the
    module's) does not show in its view, so a custom scheme can carry one unnoticed. Built-in
    schemes in `colors-builtin` it always reads, unless they are hidden.
  - Hiding an object (`hide`) runs no hook of the module. No profile of the module or the kernel
    grants it on schemes; an account that holds it can hide a built-in scheme, which is then
    missing for `setup` and `resolve` until it is shown again.
  - `check`, `preview` and `clone` tell editions without the creator ([what counts as an
    edition](#setup)).
  - An object that got the settings type of another module from a kernel before 0.12.10 keeps it, and
    what was written then went unchecked. The hooks run for it again: it is checked at its next change.
    The [operator](../operator/README.md#what-an-upgrade-brings-in-detail) can list such objects.

### The kind of a scheme

A base scheme stays a base scheme and a signal scheme a signal scheme. References that name a scheme
rely on it, and one of them, `colorScheme` of a module's configuration, takes any object, so the kernel
does not protect it. The rule holds for every account, the system account included:

- **Attaching the second scheme type is refused** (`colors.kind_fixed`, 409, `field: "type"`), whatever
  the rest of the order does: also when it detaches one of the two types afterwards, and when it
  created the object itself. An attach runs the kernel's `create` hooks, in phase `before` with the id of
  the object, so the hook sees the types it has.
- **Detaching `colors:BaseScheme` is refused while a configuration names the object as `colorScheme`**
  (`field: "colorScheme"`), whatever type is left. The order may end that reference first, but only
  by an operation that comes before the `detach`. The rule holds for the end of an
  [explicit transaction](#explicit-transactions) too.
- **Allowed:** detaching one type of an object stored with both
  ([operation](../operator/README.md#an-object-that-is-a-base-scheme-and-a-signal-scheme)), but for the
  case above; taking the scheme type off an object that also has a type of another kind and that no
  configuration names, as long as [it stays readable](#what-has-to-stay-readable) (a logo of a scheme
  of the tenant does); deleting.

Creating an object with both types at once is refused at the end of the order
(`colors.definition`). To get a scheme of the other kind, [clone](#clone) or create one and choose it.

Limits:

- Whether a configuration names the object is decided by the view of the account that reads the scheme:
  the system account, or the writer where the system account cannot read the scheme (a room outside
  the module's). A configuration that account cannot read (in a park room of its module, hidden, or, for
  the writer, of a module they have no access to) is not seen: an object it names can lose
  `colors:BaseScheme`.
- An object that also has a type of another kind can lose its scheme type and then get the other one.
  No configuration that account can read names it as `colorScheme` at that point, and a new reference
  is checked by [`checkChoice`](#checkchoice), also when the same order ended the old one before.
- An object the order itself created, and that neither the system account nor the writer can read, is
  not checked.
- The configuration of another module is not looked at again when a transaction ends: [explicit transactions](#explicit-transactions).

#### What has to stay readable

Whether a configuration names an object is told by the view of the object. When `colors:BaseScheme` goes
and the module's system account cannot read what is left, nobody can tell at the end. So every order and
every transaction that leaves such an object is refused, since 0.15.0, whether a configuration names
it or not: `colors.kind_fixed`, `field: "colorScheme"`, the object in `object`. The end state counts.
Refused is taking `colors:BaseScheme` off

- an object that keeps only types of other modules, which the system account has no right to read (a
  configuration of a module is readable);
- an object that stays the logo of a scheme the system account cannot read;
- an object that lies in a room other than `colors` and `colors-builtin` at the end and is no logo of
  a scheme that account reads, whatever type stays;
- a hidden object.

An object the same order or transaction created is no exception. The kernel itself refuses a logo without
a scheme (`integrity.violated`), at the end of an order or of a transaction, not at its requests; as the
hook runs before that check, `colors.kind_fixed` is the answer
when an order turns a scheme into one. The way out: link the logo to a scheme of the tenant in the same
order, move the object to `colors` first if a scheme type or such a logo stays, or delete the object. To
keep content of another module, create a new object for it.

#### What a writer without `read` is told

From kernel 0.13.0-alpha.2 on, the kernel itself asks for `read` first. Every operation on an existing object
(`attach`, `detach`, `delete`, `update`, a link at both of its ends) needs `read` on one of the object's types,
whatever other rights the writer holds. Without it the answer is `object.not_found`, the same as for an
unknown id. It comes before the right of the operation, before the state of the object and before the
hooks of phase `before`, so no hook of this module runs and the answer has no `params.hook`. An object the
same order created counts as readable. The order in which the checks come is therefore: the kernel's
`read`, this module's hook, the kernel's right (`rights.denied`) and the state of the object.

The hook still asks for `read` itself, because the kernel's check leaves two things open: one readable type
is enough for it, and it keeps its answer for later operations of the same order. A refusal
of the hook is the same `object.not_found`, with `params.hook`.

- **Attaching or detaching a scheme type** on an object the writer cannot read gives `object.not_found`,
  whatever the object is, whether it exists and whatever rights the writer
  holds. The answer does not tell a base scheme from a signal scheme, from another object or from an
  unknown id. An account that is to attach or detach scheme types needs `read` on them
  too, as in the module's profiles. An object the same order created, named by its local name, is
  exempt: its writer knows what it is. For an existing object the hook asks for `read` on the state
  the operation meets, so the order of the operations counts: one that makes the object readable for
  the writer comes before the `attach` or `detach`, one that takes `read` away after it. Example:
  `[detach colors:BaseScheme, attach colors:SignalScheme]` on an object whose remaining type the
  writer cannot read is refused at the `attach`, by the hook.
- **Deleting a built-in scheme** gives `colors.builtin_readonly` to a writer who reads it, with or without the
  right to delete it, and `object.not_found` from the kernel to one who does not. Freezing is no second
  protection here: from 0.13.0-alpha.2 on the kernel deletes
  frozen objects too, so this hook alone keeps built-in schemes from an account that holds `delete`.
- **`delete` on one type is enough.** From kernel 0.13.0-beta.1 on, the whole object is deleted with `delete` on
  `*`, or on one type it has had without a break since its creation and that the account may read, whatever other
  types it carries. A facet (a type that is only attached to objects of other types) and a type for errors do not
  count for this. So a scheme created
  together with a main type of another module can be deleted by an account that holds `delete` on that type
  only, and the other way round; `delete` on a facet or on a type attached later is not enough. The hook runs
  for the scheme type all the same: a built-in scheme stays.
- **Deleting a scheme that neither the writer nor the system account can read** (moved to a room
  outside the module's, for example) is refused as well: nobody can tell whether it is a
  built-in one, so the right to delete it is not enough. What counts is
  `read` on `colors:Scheme`, the part with the mark: a writer who reads the object through
  `colors:BaseScheme` or another type alone passes the kernel's check and gets the hook's `object.not_found`
  with a `hint` that says so, for a delete
  and for a `detach` of a scheme type. An object the same order created is exempt.
- **Changing such a scheme, or attaching a scheme type there,** is refused at the end of the order with
  `colors.unreadable`, which names only the id the writer sent. This concerns a writer who reads the object
  through another of its types; one who reads none gets the kernel's `object.not_found`. A `write` covers `read`: a change is refused
  to a writer who holds `write` on a subtype alone, or whose `read` on `colors:Scheme` a block takes away. An order that attaches a scheme type to a logo and detaches it again is refused the
  same way, and so is one that updates a scheme outside the module's rooms and then detaches its scheme type:
  the hook cannot tell a type that is gone from one nobody here may read.
- **A gap that stays:** an object, new or changed, that neither its writer nor the system account may read at
  the end of the order, in a room outside the module's, passes unchecked, because for the hook it is the same
  as an object deleted in the same order. It never counts as an edition, and `colors-builtin` is not affected.
  An object that is a scheme and a logo at once is no such case as long as the scheme it is the logo of lies in
  a room of the module: a part lies in every room of its whole, so the system account reads its scheme side too.
  The consequence: such a scheme can hold values that were never checked, and moving it to `colors` runs no
  hook. [`checkChoice`](#checkchoice) then refuses to choose it (`colors.scheme_unusable`). What stays is a scheme a
  configuration names already: moved out, changed there unchecked and moved back, it makes `resolve`
  fail for everyone whose colors come from it, until it is repaired or another scheme is chosen.
- A writer who reads the object only through another type it carries gets the module's answer and so
  learns the scheme type. That takes no right of this module: `read` on the other type, which may come
  from another module's profile, is enough.

## `checkChoice`

`checkChoice` keeps the references of configurations to schemes in order, and lets a person choose
only what the tenant allows. It runs in phase `commit`, once per configuration or settings object at
the end of an order, in the identity of the order, and writes nothing; for `colorScheme` of the module's
own configuration it runs once more at the end of a transaction. A refusal is
`colors.config_scheme` for a configuration, `colors.config_room` for one that comes into being
[outside the room `colors`](#the-room-of-the-configuration), `colors.not_allowed` for a person's choice and
`colors.scheme_unusable` for a new choice of either that [cannot be computed](#new-choices-and-their-values)
([below](#validate-errors)); it takes the whole order back.

| Hook on | Event | Checks |
|---|---|---|
| `colors:Config` | `create`, also for an attached type; `link` and `unlink` at `allowed`, `signal` and `contrastScheme` | the module's own configuration; on `create` also its room |
| `base:ModuleConfig` | `link` and `unlink` at `colorScheme` | the configuration of any module, this one included |
| `colors:Config` | `link`, phase `transaction` | `colorScheme` of the module's own configuration, if the transaction linked it, on the end state ([explicit transactions](#explicit-transactions)) |
| `colors:Settings` | `link` at `scheme` | a person's new choice ([below](#the-choice-of-a-person)) |

- **The module's own configuration** is checked as a whole on the end state of the order, whichever
  event came first: `colorScheme` names a base scheme, `signal` a signal scheme, every entry of
  `allowed` a base scheme, and `contrastScheme` one too, if it is set. To replace a scheme, end the
  old link and make the new one in the same order.
- <a id="the-room-of-the-configuration"></a>**The room of the configuration.** The module's own configuration
  comes into being only in the room `colors`. The system account reads `colors:Config` there and nowhere
  else, so `resolve` would not find one in another room, and the tenant could make no second one
  (`config.exists`). A `create` elsewhere, and `colors:Config` attached to an object elsewhere, for example to
  another module's configuration, is refused with `colors.config_room`. What counts is whether the system
  account sees the part `colors:Config` at the end of the order. So an object made elsewhere may be moved into
  the room in the same order, a hidden one is refused, and so is a configuration the same order deletes again.
  Only the beginning is checked: `move`, `place` and `remove` run no hook, so an account with `place` and
  `remove` can still move the configuration out. One that lies elsewhere can be changed, taken apart, deleted and
  [moved back](../operator/README.md#a-configuration-outside-the-room-colors).
- **The configuration of another module** may leave `colorScheme` empty; what it names is a base
  scheme. Which one has no effect on the colors
  ([decision 0014](../decisions/0014-one-base-scheme-per-frame.md)): `resolve` never reads it, so its values are
  not checked either.
- **An object that is a configuration and a person's settings.** The kernel refuses to attach
  `colors:Settings` outside a person's own room (`settings.not_personal`), but kernels before 0.12.10
  did not, and an object stored that way stays. The hook runs once for such an object, and the types of all events decide what
  it checks: the configuration, the choice, or both, in either order. The choice of settings outside a
  person's own room applies to nobody.
- **A default that ended.** Before kernel 0.13.0-beta.1, deleting a scheme ended the links to it without an event
  of the configuration. Since then the kernel refuses to delete a scheme a configuration names
  ([deleting a scheme](#deleting-a-scheme-in-use)). A configuration that lost its default earlier
  stays as it is, and [`resolve`](#resolve) takes the newest built-in `standard`. The next change of
  the configuration is refused until the same order also names a default.

<a id="new-choices-and-their-values"></a>**New choices and their values.** A scheme an order newly names, at `colorScheme`, `allowed`,
`contrastScheme` or `signal` of the module's own configuration or as the choice of a person, has to be one
`resolve` can compute with. The hook takes the scheme `resolve` would take, for a built-in edition the newest of
its family, reads it with the same code and applies the rules every computation begins with, the same as
`validate`. An older edition can therefore always be chosen while the newest holds. Otherwise the order is
refused with `colors.scheme_unusable`: repair the scheme first ([`check`](#check) names what is wrong) or choose
another one. `target` is always the scheme the order named. If the fault lies in the newest edition of its
family instead, `applied` names that one: run `check` on it. `applied`, `cause` and `place` are given only to a
writer who may read all values of the scheme at fault, the part `colors:Scheme` and the part of its kind
(`colors:BaseScheme` or `colors:SignalScheme`).

- **What was there before is not checked.** A configuration that names a broken scheme can be changed at
  every other reference, and each broken scheme can be ended or replaced alone, in any order. A link the order
  ends first and makes again counts as an old one in a configuration, so a client may save a list as a whole.
  Naming the same scheme at a second reference is a new choice. In a person's settings a link ended and made
  again in one order is a new choice too, so a broken scheme chosen earlier is refused then
  ([below](#the-choice-of-a-person)).
- **A configuration that is new is checked at every reference.** This includes an object that was the
  configuration of another module and gets `colors:Config` attached: the `colorScheme` it already had counts as
  newly named.
- **`setup` is not checked.** It names built-in schemes only, and an upgrade never fails for this reason.

**Who reads.** The hook reads the configuration and the schemes as the module's system account (a
person's settings [as that person](#the-choice-of-a-person)). What counts as a scheme is what that
account can read, so a scheme has to lie in one of the module's two
rooms. For the configurations of other modules, each in a room of its own, the profile
`colors:keeper` holds `read` on `base:ModuleConfig` at the root: only that part of a configuration,
with the object's types and references, never the attributes the other module adds. The writer could
read the same nearly always, since linking `colorScheme` takes `write` on that part. The right is for
an order that creates a configuration with `create` alone and may not read it: without the right the
new configuration would look deleted and pass unchecked. A configuration in a park room of a module,
which no right at the root reaches, is read with the writer's access. A view leaves out a target its
reader may not read; the hook therefore also takes the targets of the links the order made, which
the kernel names in the events.

**Host calls.** At least four for the module's own configuration: the identity, the configuration and one
query per kind, which tell which of the schemes it names are base schemes and which signal schemes; five in
a fresh tenant. The kernel
builds the full view of every scheme a query answers, so the hook asks for pages of the size of the choice
that start at the schemes named. Schemes that lie far apart among many others take more queries: at most one
query and four views per scheme named and kind. The cost follows the choice, not the schemes of the tenant (up to 0.15.0
every change read them all). The values of newly named schemes cost no further read, however many
there are: these queries have answered them already. A frozen one among them, also one
the tenant froze, adds the room, once per run; a built-in one also the list of built-in schemes, one `may` per
edition looked at, and the newest edition where another one was named. A refusal reads the scheme at fault once
more, as the writer. With more than 100 entries in `allowed` the rest is read as
in `resolve` ([long lists](#long-lists-of-allowed-schemes)). For another module's configuration
three: the identity, the configuration and the scheme. An order that adds a link to the module's own
configuration reads it and its `colorScheme` once more at the end of the transaction: two.

**Orders of other modules.** Since the hook sits on `base:ModuleConfig`, an order that links or
unlinks `colorScheme` in any module's configuration depends on this module. Other links at the
configuration of another module do not. The kernel refuses it with
`module.upgrade_pending` while the lifecycle hook of `colors` has not run or has failed, an error of
the hook refuses it, and the hook's time counts against the 10 seconds of that order. A module that
sets `colorScheme` in its own lifecycle hook names `colors` in `requires`, so that `colors` is ready
first.

**Not covered:**

- A scheme that loses its type gives the configuration no event, so this hook does not see it, unless
  the same transaction linked the module's own configuration. [`validate`](#the-kind-of-a-scheme) refuses the change
  instead. A configuration whose default was
  turned into a signal scheme before 0.14.0 stays as it is: `resolve` takes the newest built-in
  `standard`, and the next change of the module's configuration is refused until it names a base
  scheme.
- Deleting a scheme a configuration names is refused by the kernel, not by this hook
  ([deleting a scheme](#deleting-a-scheme-in-use)).
- A reference that was there before the order and whose target the system account cannot read is
  not told from an empty one: `colorScheme` and `signal` are then refused as missing, an entry of
  `allowed` or `contrastScheme` passes. `resolve` ignores such a scheme.
- A hidden scheme (`hide`) is one the system account cannot read, in the module's own configuration
  and in any other: linking it is refused. A reference from before counts as above in the
  module's own configuration; in another module's it looks empty and passes.
- A configuration that neither the system account nor the writer can read passes unchecked, for
  example one in a park room, created by an account that holds `create` there but not `read`.
- An order that links a scheme and deletes the same scheme is refused, by this hook or by the kernel
  (`object.deleted`, `object.referenced`): leave the link out.
- Moving a scheme or a configuration (`move`, `place`, `remove`) runs no hook. A scheme moved out of the
  module's rooms no longer applies. One that is also the logo of a scheme in them cannot be moved out
  entirely: a part keeps lying in every room of its whole, so the system account still reads it and
  `resolve` still uses it.
- For a person's choice, see [the end of the next section](#the-choice-of-a-person).

### The choice of a person

A person may choose the tenant's default scheme and the schemes in `allowed`; any other scheme is
refused with `colors.not_allowed`. The rule is the one [`resolve`](#resolve) applies, in the same
code. An accepted choice takes effect, except while high contrast is on and the tenant has a contrast
scheme, which then goes first ([effective choice](../tenant-admin/README.md#effective-choice)); a
choice that is refused would have no effect.

| State of the tenant | A person may choose |
|---|---|
| a configuration with a default | the default, and every scheme `allowed` names |
| a configuration whose default ended or cannot be read by the system account | the newest built-in `standard`, which then is the default, and every scheme `allowed` names |
| no configuration | the newest built-in `standard` only |

- **Editions.** A built-in scheme is compared by its family: with `office-1` in `allowed` a person may
  choose `office-2`, and the other way round; for `standard` as the default the same holds. A custom
  scheme stands for itself.
- **The contrast scheme** is no choice by itself. A person reaches it through `highContrast`, or
  chooses it when `allowed` names it too.
- **Long lists** are read as in `resolve` ([above](#long-lists-of-allowed-schemes)), with the same
  limits: an entry the search does not reach counts as not allowed, and choosing it is refused.
- **Only a new choice is checked:** a scheme the order linked at `scheme` and that is still linked at
  its end. The hook does not run for the first write of the settings, for `mode` and
  `highContrast` (`PUT /v1/settings/colors` writes only these) or when the choice is ended
  (`unlink`). An old choice that is no longer allowed therefore never stands in the way of another
  setting. To link the same scheme again is a new choice: a client that saves a form leaves the
  link alone when the person did not change it.
- **The order as a whole counts.** An administrator may allow a scheme and choose it in one order. To
  replace a choice, end the old link and make the new one in the same order.

**Who reads.** The hook runs in the identity of the order, here the person: only the person writes
their settings. With that handle it reads the settings, because the system account does not reach
the room of a person. The configuration and the schemes it reads as the system account, so the answer
does not depend on what the person may read. To link a scheme at all, the person needs to read it: without
`colors:reader` the kernel refuses the link first (`object.not_found`; before 0.13.0-alpha.2 `rights.denied`),
for the default too.

**What a refusal tells.** `field` is `scheme`. `target` is the default scheme that applies, only if the
person may read it, and missing otherwise. The error names no entry of `allowed` and nothing else of the
configuration. An error of the tenant's choice itself refuses a new choice as it stops `resolve` for
the same person (`colors.no_access`, `colors.format`, `colors.kernel_answer`).

**While the module is held.** Until the lifecycle hook of `colors` has run in a tenant, the kernel
refuses a new choice with `module.upgrade_pending`. The other settings can be changed and a choice
ended, since neither runs a hook.

**Host calls.** The check of the values adds none: the scheme that applies has been read. With a built-in default eight when the default is chosen and ten for any other scheme,
allowed or refused; long lists add up to five. One when the order also ended the new link.

**Not covered:**

- A choice is checked when it is made. If the tenant later withdraws the permission, or another default
  takes the place of the chosen one, the choice stays stored and `resolve` no longer applies it. The same
  holds for choices stored before 0.13.0.
- A scheme the order links and the person cannot read at its end, because the order also hid
  or moved it, does not show in the settings and passes. `resolve` does not apply it.
- Settings that got the settings type of another module from a kernel before 0.12.10 were not checked
  then. The next new choice is.

## Explicit transactions

The kernel lets a client or a module spread one change over several requests
(`POST /v1/transactions`). The hooks of phases `before` and `commit` run for each request, on what is
committed plus what the transaction has written so far. Other orders do not see that work until the
transaction ends, and they end in between. A refusal in any request, and one at the end, aborts the
whole transaction. Only an end that runs into a lock leaves it open ([`order.retry`](#order-retry-at-the-end)).

Most rules hold per request, because the kernel keeps what they rest on: nobody else writes an object
the transaction wrote, and an end with a missing target, or one without the type its reference
declares, is refused. `colorScheme` declares no type. So the two sides of its rule are checked
once more, by hooks of phase `transaction`, on the state the end leaves, with everything other orders
committed until then:

| In the transaction | Outside, before it ends | The end answers |
|---|---|---|
| a scheme with a further type (a logo) loses `colors:BaseScheme` | a configuration names it as `colorScheme` | `colors.kind_fixed`, `object` the scheme |
| the module's own configuration names a scheme as `colorScheme` | the scheme loses `colors:BaseScheme`, or the system account cannot read it any more (moved out of the module's rooms or hidden) | `colors.config_scheme`, `object` the configuration |
| the configuration of another module names a scheme as `colorScheme` | the scheme loses `colors:BaseScheme` | nothing: it passes (see the limits) |

In the first row the configuration may be that of any module.

- **What counts is the end.** A scheme that has its type again or is deleted, and a configuration that
  names another base scheme by then, hold nothing up. An object that lost `colors:Config` in the transaction
  is no configuration any more and is not looked at. A dry run of the end
  (`{"dry_run": true}`) shows the answer without aborting.
- **Ends on the same objects follow each other.** From kernel 0.13.0-alpha.2 on, an end first locks the
  objects the transaction wrote and those it links to, and holds them through its checks and hooks until it
  commits. Of two transactions, one that takes the type off and one that names the scheme, the
  second end waits for the first, its hooks see what the first one left, and it is refused, whichever
  of the two it is. The same holds for an end and a simple order on the scheme. A client needs no lock of its own for this.
- <a id="order-retry-at-the-end"></a>**`order.retry` at the end** (409) is no refusal by this module: the end ran into a lock. Everything the end did is
  undone, the transaction is still open, and the client repeats the end, with the same `expect` if it gave one. The
  hooks then run again on the state of that moment, so a repeated end can be refused although the first try
  would not have been. The one exception: if module code committed something of its own during the end (a request of
  another transaction, or `fail`), `order.retry` aborts the transaction. The hooks of this module only read; those
  of another module may do it. The state of the transaction (`GET /v1/transactions/{id}`: `open` or `aborted`)
  tells which it was. The kernel waits up to 5 seconds for each object, not for the end as a whole: an end that
  meets several busy objects can take a multiple of that before it answers.
- **Every order runs these hooks at its end**, also a simple one without a transaction, where they
  repeat what the other phases found, but for one thing: a scheme that lost its type has to
  [stay readable](#what-has-to-stay-readable). The kernel lists the changed objects in pages of 100; the
  hooks read each object that lost `colors:BaseScheme`, and the module's configuration with the scheme
  it names: one host call and two. At the end of an explicit transaction each page has the kernel's
  10 seconds of its own, but all hooks of the end together have at most 30 times that.
- **Who reads.** The kernel runs phase `transaction` as the module's system account and gives no
  handle of the writer. The hooks cannot tell what the writer may read, so a refusal
  names only the object the transaction changed, in `object`, not the one at the other end of the
  reference. The refusal tells three things: that some configuration names the scheme, or that the system
  account cannot read what is left of it, without saying which; the id of an object the order changed
  through another account (module code that writes as its carrier), even if the caller cannot read it; and, for
  a link at the module's configuration made by someone who cannot read it, that its `colorScheme` names
  no base scheme the system account can read.
- **Deleting a scheme an open transaction has linked** is refused with `object.referenced` (before kernel
  0.13.0-beta.1 `lock.held`). The entry carries the id of the `transaction`, if the caller may read what holds the
  link. It is possible again when the transaction ended
  without the link or was rolled back. The choice of a person does not count here either, but the delete is refused with `lock.held`
  while an open transaction of the person has linked the scheme as their choice (`holders` then names their
  account), and while one has written the settings of a person whose stored choice is this scheme. The other way
  round, a delete pending in an open transaction keeps everyone who chose the scheme from writing their color
  settings (`lock.held`) until that transaction ends: do not leave it open.
- **A person's choice** is not checked again: if the tenant withdraws a permission while the choice is
  pending, the choice is stored, and `resolve` does not apply it.

Limits:

- **The configuration of another module gets no second look.** If a transaction names a scheme there and
  the scheme loses `colors:BaseScheme` outside before the end, the end passes, and `colorScheme` names what is
  no base scheme until the reference changes. It has no effect on the colors. The kernel names no
  end in phase `transaction`: a hook there would run for every link at every module's configuration, and
  while `colors` waits for its lifecycle hook the kernel would refuse them all. The other direction holds
  there too: a transaction that takes the type off is refused if any such configuration names the scheme by then.
- **A configuration the system account cannot read** (in the park room of a module, or hidden) is not seen
  when a scheme it names loses its type.
- **Any link counts.** The kernel says that the module's configuration was linked, not at which end. If its
  `colorScheme` is empty from before, or names something other than a base scheme the system account can
  read, every order that adds a link to it is refused until it is put right, in the same order at the latest.
  A change of the schemes there was refused already in phase `commit`; this adds links at its other ends.

## Logos and versions

A change of a logo is a change of its scheme: creating, changing or deleting a logo gives the scheme a
new version, and moving it to another scheme gives both one; the version list names the kind `part`.
A client that saves a scheme with `expectVersions` or `If-Match` reads the scheme again after a change
of its logo; with the old version it gets `version.changed`. While someone else holds a write lock on the
scheme, its logo cannot be written either (`lock.held`). No hook of the module runs on the scheme for such
a change, only on the logo.

## `validate` errors

Check results never block a save ([decision 0008](../decisions/0008-checks-are-live-views.md)).
`validate` only rejects broken structure:

| Error | When |
|---|---|
| `colors.builtin_readonly` | writing or deleting an object with `builtin: true` by any account other than the module's system account (`field: "builtin"`); any write to a scheme in `colors-builtin`, or to a logo of one, by another account (`field: "builtin"`); and on every other scheme (any room but `colors-builtin`, and an object there another account created), `builtin: true`, an `edition` other than 0, a `supersedes` reference or a `family` different from its `key` (`field` names the first of these four) |
| `colors.kind_fixed` | attaching the other scheme type to a scheme (`field: "type"`, `target` the scheme), or detaching `colors:BaseScheme` from an object a configuration names as `colorScheme` (`field: "colorScheme"`, `target` the configuration if the writer may read it; at the end of a transaction `object`, the scheme, and no `target`), or so that the system account [cannot read what is left](#what-has-to-stay-readable) (`field: "colorScheme"`, `object`). At the end of an order or a transaction the refusal does not say which of the two `colorScheme` causes applies; [the kind of a scheme](#the-kind-of-a-scheme) |
| `colors.definition`, `colors.format` | the stored attributes of a scheme do not read as a scheme, or a `format` newer than the module or below 1; `field` names the place, as for a [`preview`](#preview) definition. Also an object that carries both scheme types at the end of the order (`field: "type"`; the `hint` says to detach one). The kernel refuses a missing required attribute itself (`value.required`), so `colors.definition` comes from a form inside a value the kernel lets through. Whole numbers also as text, and fields the module does not read, pass, as in the forms the kernel answers with. The status stays 400, as for a definition: one status per error, and the kernel's own `value.invalid` is 400 too |
| `colors.key` | `key` or `family` violates the pattern `[a-z][a-z0-9-]*` or is longer than 64 characters; for a built-in scheme, `key` is not `<family>-<edition>` |
| `colors.length` | `length` below 6 or above 48, or not equal to the number of colors |
| `colors.value_range` | a value outside its [range](types.md#value-ranges-and-sizes), also `min` above `max`; a built-in scheme with an `edition` below 1 (field `edition`); an `icon` that violates the pattern `[a-z][a-z0-9-]*` |
| `colors.value_enum` | an enumeration field carries an invalid value: `origin`, `name`, `kind`, `role`, `mode`, `by`, `group`, `colorModel` or `derivation`. The error names the field. When writing through the object API the kernel itself usually rejects such a value first (`value.invalid`) |
| `colors.text_length` | `title` empty or longer than 120 characters, `summary` longer than 4,000, `icon` longer than 64 |
| `colors.rules` | not exactly the six shade rules, or `kind` does not match the name |
| `colors.texts` | text rows missing or duplicated, or `by: "rule"` on `text` or `inverse` |
| `colors.lock` | `darkLock` without the three dark values, or dark values without the lock |
| `colors.signal_classes` | not exactly the 16 class keys |
| `colors.signal_icon_duplicate` | two classes with the same icon |
| `colors.logo_type`, `colors.logo_size` | logo neither PNG nor SVG (the media type as the kernel stores it: `image/png` or `image/svg+xml`), or media type and content do not match (a PNG is recognized by the signature of its first eight bytes, whatever the media type says); or larger than 256 KiB |
| `colors.logo_svg` | an SVG logo fails the module's [SVG check](types.md#svg-check), or its content cannot be read in the hook (`field: "syntax"`); `field` names the first finding: `syntax`, `doctype`, `element:<name>`, `attribute:<name>`, `escape`, `function`, `style`, `reference`, `count`, `depth`, `cycle` or `chain`. References in `<style>` are refused; custom properties and `var()` only in the form of the scheme's color names; a reference in an attribute counts for every element below it |

`checkChoice` rejects:

| Error | When |
|---|---|
| `colors.config_scheme` | the tenant's `colorScheme` is empty or not a base scheme; an entry of `allowed` or `contrastScheme` that is not a base scheme; a `signal` that is empty or not a signal scheme. `field` names the reference (`allowed[<i>]` with the index of the entry), `target` the object of the wrong kind where there is one, also one the system account cannot read. For the configuration of another module: a `colorScheme` that is not a base scheme. At the end of a transaction, only for the module's own configuration and also when the system account can no longer read the scheme it names, `field` is `colorScheme` and `object` the configuration, without `target` |
| `colors.config_room` | `colors:Config` was created or attached [outside the room `colors`](#the-room-of-the-configuration). `target` is the object; there is no `field` |
| `colors.not_allowed` | a person's new `scheme` is neither the default that applies nor allowed. `field` is `scheme`, `target` the default scheme if the person may read it |
| `colors.scheme_unusable` | a scheme newly named in the module's own configuration, or newly chosen by a person, [breaks a rule or does not read as a scheme](#new-choices-and-their-values), so `resolve` would fail with it. `field` names the reference (`allowed[<i>]`, `scheme`), `target` the scheme the order named. A writer who may read all values of the scheme at fault also gets `cause`, the error `resolve` would give, `place`, the field in the scheme, where there is one, and `applied`, the scheme at fault, where that is the newest edition of the family and not `target`; never a value |

A link of `signal`, `contrastScheme` or `allowed` to a scheme of the wrong kind never reaches the
hook: the kernel refuses it first with `reference.wrong_type` (400, without `field`). There the hook
answers for schemes of the right kind that do not count, for example one outside the module's rooms,
and for a missing `signal`. `colorScheme` takes any object, so the hook alone decides on it. The
same holds for a person's `scheme`: a signal scheme gives `reference.wrong_type`.

The texts of the module also hold `colors.in_use` (a scheme still chosen in a configuration). No
operation answers it: the kernel refuses such a delete with [`object.referenced`](#deleting-a-scheme-in-use).

The data-source operations reject:

| Error | Operation | When |
|---|---|---|
| `colors.format` | `resolve`, `check`, `preview`, `validate`, `checkChoice` (a person's choice) | a scheme whose `format` is newer than the module, or below 1; `target` names the scheme when it is a stored one read by the module; every format from 1 up to the module's current one is valid (see [upgrades](../operator/README.md#what-an-upgrade-brings-in-detail)). `check` reads `format` before any other attribute of the stored scheme |
| `colors.definition` | `preview`, `validate` | the definition cannot be read: not a JSON object, a missing `type` or other missing or unknown field, or a value of the wrong kind; `field` names the place ([`preview`](#preview)). From `validate` with `field: "type"`: the stored object is a base scheme and a signal scheme at once |
| `colors.too_large` | `check`, `preview` | `definition` above 64 KiB (bytes of the UTF-8 text as the module receives it), more than 200 entries in a given `modules`, or a module name in it longer than 64 characters (Unicode characters, not bytes; the field names the entry) |
| `colors.no_access` | `resolve`, `check`, `preview`, `checkChoice` (a person's choice) | `resolve` and `checkChoice`: the module's own account can read neither a configured scheme nor a built-in edition of `standard` (or `signal-standard`): the built-in schemes were moved out of `colors-builtin` or hidden ([operation](../operator/README.md#if-resolve-answers-colorsno_access)); no `field`. `check` and `preview` of a signal scheme without `base`: the caller can read no base scheme to check it on (neither the tenant's default nor a built-in `standard`); `field` is `base`, and the hint says that naming a readable base scheme there helps |
| `colors.params` | `resolve`, `check`, `preview`, `clone`, `nameCopy`, `validate`, `checkChoice` | a parameter is missing or of the wrong kind, or its id names an object of the wrong kind; `field` names the parameter (`scheme`, `base`, `signal`, `person`, `etag`, `modules`, `definition`, `source`, `title`, `key`; for the hooks `nameCopy`, `validate` and `checkChoice`, `type`, `phase`, `on`, `id` or `op`, set by the kernel: the manifest and the component disagree) |

The component itself rejects:

| Error | When |
|---|---|
| `colors.unreadable` | `validate`: an order changed a scheme or attached a scheme type, and neither the system account nor the writer reads the part `colors:Scheme` of the object at the end (`target`: the object; no `field`), so the change cannot be checked. Remedy: `read` on `colors:Scheme` in the room of the object, or move it to `colors` first ([what a writer without `read` is told](#what-a-writer-without-read-is-told)) |
| `colors.unknown_operation` | an operation name the module does not have (`params.op`; `params.operations` lists the operations a request may call: `resolve`, `check`, `preview` and `clone`). The kernel refuses an operation the manifest does not declare itself, so this error means the manifest and the component disagree |
| `colors.lifecycle_event` | `setup` called for another event than `activate` or `upgrade` (`field: "on"`); the kernel runs it only as the lifecycle hook |
| `colors.kernel_answer` | `resolve`, `check`, `preview`, `clone`, `nameCopy`, `setup`, `validate`, `checkChoice`: an answer of the kernel without the form the module expects (`params.function`: `rooms`, `query`, `get`, `ends`, `modules`, `person-settings` or `order`), also an object with `builtin: true` in `colors-builtin` without a readable `key`, `family` or `edition`, a stored scheme whose attributes do not read as a scheme (its id in `target`), and a list from `modules()` beyond the limits of a given `modules` |
| `colors.builtin_conflict` | `setup` found built-in editions that contradict each other: two with the same key, two with the same family and edition, or one whose key is not `<family>-<edition>` (`params.key`, `params.id`). It writes nothing rather than create a second object ([`setup`](#setup)) |
| `colors.builtin_missing` | `setup` would have to create the tenant's configuration, but for one of its references no built-in scheme of the family lives in `colors-builtin` (`field`: `colorScheme`, `allowed`, `signal` or `contrastScheme`; `params.family`), because an object that is no edition holds the key of the edition ([`setup`](#setup)) |

In addition the kernel's own errors apply: `config.exists` (a second `colors:Config`),
`settings.exists` and `object.frozen` (a frozen built-in scheme). Every error carries a `hint`
with the next step.

A person's choice may stop to apply: if the chosen scheme is taken out of
`allowed`, the tenant default applies to that person again
([effective choice](../tenant-admin/README.md#effective-choice)). Nothing is rewritten, and the old
choice stands in the way of no other setting ([`checkChoice`](#the-choice-of-a-person)), nor of deleting the
scheme.

## Deleting a scheme in use

From kernel 0.13.0-beta.1 on, a reference protects its target: at the end of an order the kernel refuses to
delete an object that a live reference from outside still names, with `object.referenced` (409). For a custom
scheme these are

| Reference | Held by | Way out |
|---|---|---|
| `colorScheme`, `allowed`, `signal`, `contrastScheme` | the configuration of this module; `colorScheme` that of any module | choose another scheme: end the link to this one and make the new one, in the same order if you like. `allowed`, `contrastScheme` and the `colorScheme` of another module can also just be ended; this module's `colorScheme` and `signal` need a scheme |
| `clonedFrom`, for copies made before 0.16.0 `origin` | each copy of the scheme | end the link at the copy (`{"op": "unlink", "id": "<copy>", "end": "clonedFrom"}`, needs `write` on it), or delete the copy in the same order |

- **The choice of a person does not count.** The reference `scheme` in `colors:Settings` is `@weak`: when the scheme
  is deleted, the choice ends in the same order, whoever deletes it, and the default applies to the person again.
  `mode` and `highContrast` stay. The settings get a version, no hook runs on them, and the person is not told. A
  refusal does not mention such choices. The answer to the delete lists the ended links in `_written.unlinked`,
  one per person, without the settings that held them: how many had chosen the scheme, not who. An `unlink` of the
  choice with its `target` after the `delete` in the same order finds no link any more (`reference.not_found`).
- **The answer** lists the references in `params.blockers` (`object`, `type`, `field`, `target`), as far as the caller
  may read their holders. `more_hidden` says that there are others.
  `GET /v1/objects/{id}/blockers` gives the same list without a delete, to an account that may delete the
  scheme; so does the delete with `dry_run`. The first runs no hooks of a module: for a built-in scheme it
  can answer an empty list although the delete is always refused. The dry run says so.
- **To stop offering a scheme there is no need to delete it:** take it out of `allowed`. Whoever chose it gets the
  default.
- **A logo does not count.** It goes with its scheme, and the logo of a copy does not name the one it was cloned
  from: the logo of the source can be deleted while there are copies.
- **References held by frozen or deleted objects** do not count.
- **Built-in schemes** cannot be deleted at all ([`validate`](#validate)).
- References that ended because an earlier kernel deleted the scheme stay ended.

## Error form

Every error of the module is a JSON object in the kernel's form:

```json
{"error_id": "colors.config_scheme", "description": "A configuration names a scheme of the wrong kind, or lacks a scheme it needs (allowed[1]).",
 "params": {"field": "allowed[1]", "target": "<id of the scheme>"},
 "hint": "allow only base schemes", "status": 422}
```

- `description` is the English text of the error from the module's texts (`error-<name>` in
  `i3cm/i18n/en.ftl`, `colors.config_scheme` is `error-config-scheme`), with the field put in. Descriptions
  and hints are English until the kernel translates the errors of module code (operations and
  hooks do not know the caller's language); the German texts in `de.ftl` are for the module's
  pages, which show the text of the person's language.
- `params` carries `field` and `target` where the error has them, and further values such as `op`.
- `hint` names the next step in English. An error of a computation carries the concrete step the
  computation names; the component's own errors carry the text `error-<name>-hint` (the delete of a built-in
  scheme `error-builtin-readonly-delete-hint`), so each hint has one source.
- `status` is the HTTP status the request answers with: 409 when other objects stand in the way
  (`colors.builtin_readonly`, `colors.in_use`, `colors.builtin_missing`,
  `colors.builtin_conflict`), 404 when something
  cannot be found or read (`colors.no_access`, `colors.unreadable`, `colors.unknown_operation`, as the kernel answers
  an unknown operation), 422 for values that break a rule (every other validation error,
  `colors.config_scheme`, `colors.config_room`, `colors.not_allowed`, `colors.scheme_unusable`, `colors.format`), and 400, the kernel's default,
  for everything else: a definition that cannot be read or is too large (`colors.definition`,
  `colors.too_large`), a parameter of the wrong kind (`colors.params`) and a fault in the
  interplay with the kernel (`colors.lifecycle_event`, `colors.kernel_answer`). A test keeps
  every error of the texts in this table.

An error of the kernel that stops a flow (a refused order, a missing right) is returned
unchanged and keeps its status.

## `setup`

`setup` is the handler of the lifecycle hooks `activate` and `upgrade` (`hookOnly`): the kernel runs
it once per tenant when the module is activated there, which for a mandatory module is the
creation of the tenant or the first start with the module, and again whenever a higher module
version reaches the tenant. It works as the module's system account (`colors:system`, by
`impersonate`; the kernel runs lifecycle hooks as that account already, and `setup` names it
explicitly so that it does not depend on that), the only account the module's profiles let create
and freeze schemes in `colors-builtin`, and it writes
everything in one order: either all of it lands or nothing. Running it twice has the same effect
as running it once. The kernel runs it once per module version and tenant: after a successful
run, it runs again only when a higher version of the module reaches the tenant; after a failed
run, the kernel retries it at the next start. The sync reports the error of a failed run; the answer
of a successful run the kernel (0.12.8) discards, so it is seen by tests only.

**What counts as an edition.** An edition of a built-in scheme is a scheme with `builtin: true`
that is frozen and lies in the room `colors-builtin`. The same rule holds for `setup`, which reads
as the system account, and for `check` and `preview`, which read as the caller. Where the module
works as its system account (`setup`, the tenant's choice in `resolve`, and the hook
[`validate`](#validate)), an edition must also have been created by that account: the kernel
records who created an object (`created_by` of its view), and nobody can change it. A scheme
another account marked and placed in `colors-builtin` is then no edition, however it got there.
`check`, `preview` and `clone`, in the caller's identity, cannot tell the system account and keep
the rule without the creator; they only show something to the person who asks, and write and
resolve nothing for others. The kernel names
an object's rooms in a view only to a caller who may read the room itself (by an assignment there
or `read` on `base:Room` above it); the system account and the persons of the module hold
neither, so their views come with `rooms` empty. The room is then told by a right: the profile
`colors:reader`, which every profile of the module includes, grants `history` (reading earlier
versions) on the schemes in `colors-builtin` and nowhere else, so the kernel's answer to
`may(id, "history")` says whether a scheme lies there. Where a view does name rooms, they decide,
also over `may`: a tenant administrator reads rooms and holds `history` everywhere.

The rule rests on one invariant: no profile grants `history` on a scheme type (or on `*`) in the
room `colors` to an account that cannot read the room itself. The module's profiles keep it (no
profile grants `history` on a scheme type or `*` outside `colors-builtin`, directly or through
`includes`, and none grants a right on `base:Room`; a test of the component guards both), and so
does every profile of the kernel (the guardian role holds `history` everywhere, and is always told
the rooms). A profile of another module, or a right a tenant grants by other means, that broke it
would make a scheme frozen in `colors` with `builtin: true` count as an edition for its holders:
their `check` and `preview` could take it as the newest edition of its family, and, held by the
system account, `setup` would name unfrozen built-in schemes in `colors` under `unfrozen`. For
accounts that read rooms, the rooms still decide. Under the invariant a scheme in `colors` never
counts, whatever its key, family, `builtin` or freezing: not one a designer made, and not one an
account with rights beyond the module's profiles froze there.

Two further limits, both failing closed (a built-in scheme then counts as a custom one, or the
check answers `colors.no_access`):

- A view names only the rooms the caller may read, and a list that is not empty is taken as
  complete. A built-in scheme that is also placed in another room is told only by callers who can
  read `colors-builtin` or none of its rooms.
- A `block` on `history` (or on `*`) for an account makes `may` answer `false` everywhere: no
  edition is recognised for it. The hint of `colors.no_access` (ask for `colors:reader`) does not
  help then; the block has to be lifted.

The system account works with the profile `colors:keeper` and what it includes: `create`,
`write` and `freeze` on `colors:Scheme`, `colors:BaseScheme` and `colors:SignalScheme` in
`colors-builtin`; `create` on `colors:Config` and `base:ModuleConfig` in `colors`; through
`colors:admin` `write` on the configuration (for its links); and through `colors:reader` `read`
on the schemes in both rooms and on the configuration in `colors`, and `history` on the schemes in
`colors-builtin`. At the root it holds one right: `read` on `base:ModuleConfig`, for
[`checkChoice`](#checkchoice). It holds no right on `base:Room`, and needs none. What remains:

- An account with rights beyond the module's profiles (the guardian role, rights at the root)
  cannot write schemes in `colors-builtin` past the hook [`validate`](#validate), but can move
  objects there and freeze them. Such an object was not created by the system account and is no
  edition for `setup`. If editions the system account created contradict each other (a key or a
  family and edition twice, a key that is not `<family>-<edition>`), `setup` stops with
  `colors.builtin_conflict` and writes nothing.
- A scheme with `builtin: true` in `colors-builtin` that is not frozen is no edition. `setup`
  names it under `unfrozen`. If it holds the key of an edition to create, the edition is not
  created (see below).

It does the following:

- **Fresh tenant:** for each [built-in family](types.md#built-in-schemes) it creates only the newest edition the package carries, with an empty `supersedes`, and freezes it. Earlier editions are not created there. A fresh tenant thus holds seven built-in objects.
- **New edition of a built-in scheme in an existing tenant:** creates the newest edition of the package as a new object. Its `key` names the new edition, it shares the `family`, and `supersedes` points to the newest edition the tenant had. The previous edition stays; editions in between are not created ([decision 0018](../decisions/0018-families-and-editions.md)).
- **Tenant configuration:** if none exists, also because it was deleted (from kernel 0.13.0-alpha.2 on; earlier kernels kept the place of a deleted one taken), it creates one with these defaults:
  - default scheme: the newest edition of `standard` in the tenant,
  - allowed alternatives: the newest editions of `office` and `contrast`,
  - signal scheme: the newest edition of `signal-standard`,
  - contrast scheme: the newest edition of `contrast`.
  - `duet`, `vivid` and `rubric` are built in but not allowed by default; the tenant can allow them ([tenant administration](../tenant-admin/README.md#what-a-tenant-decides)).
- **Existing configuration:** never changed.

How it runs, in this order:

1. `rooms()` gives the ids of the rooms `colors` and `colors-builtin`.
2. A paged query (`where: "builtin = true"`, following `next` to the last page) reads the schemes
   with `builtin: true`, and for each one whose view names no rooms `may(id, "history")` tells
   whether it lies in `colors-builtin`; the frozen ones there are the editions, per family the
   one with the highest `edition` is the tenant's newest. (The filter could also ask for
   `_frozen = true`; it does not, so that unfrozen built-in objects in `colors-builtin` can be
   named.) An edition without a readable `key`, `family` or `edition` stops the run with
   `colors.kernel_answer`, contradictory editions with `colors.builtin_conflict`, instead of
   being passed over.
3. One query asks whether a `colors:Config` lives in `colors`. If none does, a paged query on
   `base:ModuleConfig` looks for one among the configurations of all modules in other rooms.
4. If anything is missing, one order creates each missing edition in `colors-builtin` with the
   attributes of the package unchanged, links `supersedes` where the tenant had an earlier
   edition, freezes it, and creates the configuration with its links (`colorScheme`, `allowed`,
   `signal`, `contrastScheme`) to the newest editions after this run. If nothing is missing, it
   writes nothing.

States it does not repair, and says so:

- **Configuration elsewhere.** A configuration outside the room `colors` is neither used by `resolve` nor
  replaced: the kernel allows one per tenant. The run succeeds, creates no configuration and names it under
  `configElsewhere`. The way out is to
  [move it back](../operator/README.md#a-configuration-outside-the-room-colors). One the system account cannot
  see at all (hidden, or in a park room or a person's own room) is not found; the kernel then refuses the
  order with `config.exists`.
- **Key taken.** If an unfrozen built-in object in `colors-builtin` already holds the key of the
  edition to create, the edition is not created and the answer names it under `skipped` with the
  reason `key taken`. The same holds for any object in `colors-builtin` with that key that the
  system account did not create, with or without `builtin` (moved there, or made before the hook
  existed): it is no edition, but the key is taken in the room. `setup` asks for each key it
  would create; the answer names such an object under `foreign` (`key`, `id`, reason `not
  created by the module`). The family keeps the newest edition it had, so nothing supersedes it.
  `setup` sees only what the system account sees: an object hidden from it (`hide`; the account
  holds no such right) is missing from both searches, but the kernel still counts its key. The run
  then plans the edition, and the kernel refuses the order with `integrity.not_unique`; the same
  happens when an edition of the module itself is hidden. The way out is to show the object again
  ([operation](../operator/README.md#if-setup-fails)).
  The run itself succeeds. If that leaves a family of the configuration without any edition and the
  tenant has no configuration yet, `setup` refuses with `colors.builtin_missing` rather than
  create a configuration with a reference missing.
- **Not frozen.** A built-in scheme in `colors-builtin` that is not frozen (no version of the
  module leaves one so; it can only come from a hand-made change) is no edition and stays as it
  is: freezing is a write to an existing object and cannot be undone. The answer names it under
  `unfrozen`, if the system account created it.
- **Foreign.** Any other object in `colors-builtin` with `builtin: true` that the system account did
  not create, frozen or not, is no edition. The answer names it under `foreign` too, also when it
  holds no key `setup` needs.

It never writes an existing object: no update, no link that starts at it, no freeze. Frozen
built-in schemes keep their data in any case: the kernel leaves out every write a lifecycle hook
tries on a frozen object and reports it as `frozenSkipped` in the answer of the sync, so a sync
that reports `frozenSkipped` for `colors` points to a fault of the module. The answer of the hook
always has the same form, empty lists included:
`{"created": ["<key>", …], "skipped": [{"key": "<key>", "reason": "key taken"}, …],
"unfrozen": ["<key>", …], "config": true | false}`, and `"foreign": [{"key", "id", "reason"}, …]`
only when there are foreign objects, and `"configElsewhere": "<id>"` only when the configuration lies
outside the room `colors`. The kernel reads only `more` and `state` from
a hook's answer and discards the rest. A package built with the feature
`test-package` (runtime tests on throwaway tenants only, never released) adds
`"testPackage": true`.
