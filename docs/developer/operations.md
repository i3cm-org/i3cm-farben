# Operations

The operations are called like the operations of any other module: `POST /v1/modules/colors/ops/{op}`
with the parameters as a JSON body, for example `POST /v1/modules/colors/ops/clone` with
`{"source": "<id>", "title": "Our colors"}`. Ids are object ids. Errors have the kernel's form,
with `hint` naming the next step. `dataSource` operations only read data. They return a result and write nothing.

| Operation | Kind | Parameters | Effect |
|---|---|---|---|
| `resolve` | data source | `{ base?, signal?, person? }` | final values for light and dark |
| `check` | data source | `{ scheme, base?, modules? }` | check results |
| `preview` | data source | `{ definition, base?, modules? }` | resolution and check results for a definition that is not saved; writes nothing |
| `clone` | writing | `{ source, title, key? }` | creates a copy in the room `colors` |
| `validate` | hook only, phase `commit` | — | structural validation on create, update and delete of schemes and logos |
| `checkChoice` | hook only, phase `commit` | — | validation of the tenant's and a person's choice |
| `setup` | lifecycle | — | hooks `activate` and `upgrade` |

Changing a scheme is an ordinary kernel `update`. There is no separate operation for it, and no
separate "recompute" either: derived values are never stored.

## `resolve`

| Call | Result |
|---|---|
| without parameters | resolves the caller's effective choice (see [tenant-admin/README.md](../tenant-admin/README.md#effective-choice)) |
| with `base` and/or `signal` | resolves exactly these schemes, if the caller may read them |
| with `person: false` | ignores the person's settings and uses the tenant default |

Result (shortened; the values are those of the built-in `standard` scheme, color 0, and of the
class `ok`):

```json
{
  "calc": 1,
  "etag": "<hash of ids, versions, choice and calc>",
  "base":   { "id": "…", "version": 3, "key": "standard-1", "title": "Standard", "length": 24 },
  "signal": { "id": "…", "version": 1, "key": "signal-standard-1" },
  "mode": "system",
  "logo": null,
  "light": {
    "paper": "#ffffff",
    "text": { "text": "#181b20", "inverse": "#f9fafc", "muted": "#646870", "disabled": "#92959a",
              "black": "#000000", "white": "#ffffff" },
    "colors": [
      { "n": 0, "oklch": [0.67176, 0.15, 25.0], "base": "#e36c65",
        "shades": { "muchLighter": "#ffedeb", "lighter": "#ffc6c0", "slightlyLighter": "#f4817a",
                    "slightlyDarker": "#cc5752", "darker": "#a03433", "muchDarker": "#630b10" },
        "roles": { "surface": "#ffedeb", "selected": "#ffc6c0", "header": "#e36c65",
                   "hover": "#f4817a", "pressed": "#ffc6c0", "border": "#a03433", "text": "#630b10",
                   "rowHover": "…", "focus": "#a03433" },   // rowHover and focus: not yet fixed
        "on": { "surface": "text", "selected": "text", "header": "text", "hover": "text", "pressed": "text" },
        "mutedOn": { "surface": true, "selected": false, "header": false } }
    ],
    "signals": [
      { "key": "ok", "icon": "checkmark", "color": "#487726", "text": "#487726", "surface": "#f4f6f4" }
    ]
  },
  "dark": { "…": "same shape as light" },
  "clipped": [ { "where": "0 light muchLighter", "cTarget": 0.033, "cActual": 0.0194 } ]
}
```

What the result contains:

- **For each mode:** paper, the text colors, and for every wheel number the base color, six shades and all roles.
- **`on`:** for each filled role, which text color applies. It is one of `text`, `inverse`, `black`, `white`.
- **`mutedOn`:** whether muted text may be used on that role.
- **Signals:** each signal class gives three values: signal color, signal text and signal surface.
- **`clipped`:** lists every value that had to be clipped to sRGB.
- **`etag`:** changes exactly when the chosen schemes, their versions, the choice or `calc` change.

## `check`

`check` returns the findings for one scheme. Base schemes are checked together with the
installed modules; signal schemes together with a base scheme.

```json
{ "scheme": "…", "version": 3, "calc": 1,
  "findings": [ { "check": "text.contrast", "level": "violation", "mode": "dark", "view": "normal",
                  "where": "7 header", "value": 4.31, "limit": 4.5 } ],
  "summary": { "text.contrast": { "worst": 4.31, "violation": 1, "warning": 0, "note": 0 } } }
```

- **`level`:** `violation` (a fixed norm is missed), `warning` or `note`.
- **`mode`:** `light` or `dark`.
- **`view`:** `normal`, `deut`, `prot` or `trit`.
- **`modules`:** the list `[{ name, start }]` of installed modules. If it is not passed and the kernel does not expose start numbers to module code, the start-number checks answer `skipped: "modules"` rather than pass.

The checks and their thresholds are in [checks.md](checks.md).

## `clone`

- **Requires:** read access to the source and `create` in the room `colors`.
- **What the copy takes over:** all notated values.
- **What changes:** `builtin` becomes `false` and `edition` becomes `0`. `origin` points to the source, and `family` is set to the new key.
- **`key`:** the given key, or `<family of the source>-copy`. If that key is taken, a running number is added.
- **Logos:** a logo is not copied.

Base and signal schemes are cloned the same way.

## `validate` errors

Check results never block a save. `validate` only rejects broken structure:

| Error | When |
|---|---|
| `colors.builtin_readonly` | writing or deleting a built-in scheme, or setting `builtin`, `edition`, `family` or `supersedes`, by anyone other than the module |
| `colors.length` | `length` below 6 or above 48, or not equal to the number of colors |
| `colors.value_range` | L, C, h, `amount`, `chroma` or a share out of range |
| `colors.rules` | not exactly the six shade rules, or `kind` does not match the name |
| `colors.texts` | text rows missing or duplicated, or `by: "rule"` on `text` or `inverse` |
| `colors.lock` | `darkLock` without the three dark values, or dark values without the lock |
| `colors.signal_classes` | not exactly the 16 class keys |
| `colors.signal_icon_duplicate` | two classes with the same icon |
| `colors.logo_type`, `colors.logo_size` | logo not PNG, or larger than 256 KiB |
| `colors.in_use` | deleting a scheme the tenant's configuration refers to |

`checkChoice` rejects:

| Error | When |
|---|---|
| `colors.config_scheme` | the tenant's `colorScheme` is empty or not a base scheme; an entry of `allowed` or `contrastScheme` that is not a base scheme; a `signal` that is not a signal scheme |
| `colors.not_allowed` | a person's `scheme` that is neither the default nor in `allowed` |

`resolve` and `check` reject a scheme of an unknown data format with `colors.format`. Every
error carries a `hint` with the next step.

## `setup`

`setup` runs on activation and on every upgrade. Running it twice has the same effect as running it once. It does the following:

- **Missing built-in schemes:** creates them in `colors-builtin` and freezes them.
- **New edition of a built-in scheme:** creates it as a new object. Its `key` names the new edition, it shares the `family`, and `supersedes` points to the previous edition. The previous edition stays.
- **Tenant configuration:** if none exists, it creates one with these defaults:
  - default scheme: family `standard`,
  - allowed alternatives: families `office`, `contrast`, `duet` and `vivid` (proposed default),
  - signal scheme: family `signal-standard`,
  - contrast scheme: family `contrast`.
- **Existing configuration:** never changed.
