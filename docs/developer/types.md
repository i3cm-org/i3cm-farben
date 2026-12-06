# Types

All types live in the namespace `colors:` and are declared in `i3cm/types/colors.ts`. Value types
use the kernel's notation (`string`, `boolean`, `Int`, `Decimal<P,S>`, `Enum`, `Ref`, `Text`,
`Struct<{…}>`, `T[]`).

Some attributes are lists of records, such as the colors of a wheel, written `Struct<{…}>[]`.
Whether these stay list attributes or become child objects depends on what the 0.12 kernel
allows. The fields stay the same either way.

## `colors:Scheme` (abstract)

A color scheme is either a base scheme or a signal scheme; the kind is the subtype. Shared
attributes, cloning and checking belong to the abstract type.

| Attribute | Type | Meaning |
|---|---|---|
| `key` | `string`, indexed, unique in the room | technical name, `[a-z][a-z0-9-]*`. For a built-in scheme it includes the edition (`standard-1`) |
| `family` | `string`, indexed | name of the scheme family (`standard`); several editions of a built-in scheme share it; for own schemes equal to `key` |
| `title` | `string`, indexed | display name |
| `summary?` | `Text<"MD">` | description |
| `colorModel` | `Enum<"oklch">` | color model of the notated values |
| `derivation` | `Enum<"srgb">` | target space of the derived values |
| `format` | `Int` | version of the data format, currently 1 |
| `builtin` | `boolean`, indexed | built in and read-only |
| `edition` | `Int` | edition of a built-in scheme, from 1; 0 for own schemes |
| `origin?` | `Ref<Scheme, "clones">` | the scheme this one was cloned from |
| `supersedes?` | `Ref<Scheme, "supersededBy", "0..1">` | the previous edition of the same built-in scheme |

Colors are notated only in OKLCH:

- L from 0 to 1, C from 0, h in degrees from 0 to below 360.
- No attribute holds an sRGB value. sRGB is always a result of resolution.

## `colors:BaseScheme` (base scheme)

Extends `colors:Scheme`.

| Attribute | Type | Meaning |
|---|---|---|
| `length` | `Int` | number of colors, 6 to 48 (proposed range); the built-in schemes have 24. After the last color comes color 0 |
| `colors` | `Struct<{ l, c, h, origin, darkLock, darkL?, darkC?, darkH? }>[]` | the colors in wheel order; the index is the color's number |
| `shadeRules` | `Struct<{ name, kind, amount, chroma }>[]` | exactly six shade rules |
| `darkRule` | `Struct<{ l0, l1, cf }>` | derivation of the dark base color |
| `paperLight`, `paperDark` | `Struct<{ l, c, h }>` | paper (page background) per mode |
| `texts` | `Struct<{ role, mode, by, l?, c, h }>[]` | text colors, one row per role and mode |

The fields are filled as follows:

- **`colors`:** Neighboring numbers are similar colors, and the wheel is closed.
  - `origin` says how a color came about: `adopted` (taken over unchanged from the palette the scheme was derived from), `added` (an in-between color), `built` or `manual`.
- **`darkLock`:** If `true`, the color's dark variant is `darkL`, `darkC`, `darkH`, and all three are required. If `false`, all three are empty and `darkRule` applies.
- **`shadeRules`:**
  - `name` is one of `muchLighter`, `lighter`, `slightlyLighter`, `slightlyDarker`, `darker`, `muchDarker`.
  - `kind` is `lighter` or `darker` and must match the name.
  - `amount` is between 0 and 1, `chroma` between 0 and 2.
- **`texts`:**
  - Each mode (`light`, `dark`) has the four roles `text`, `inverse`, `muted` and `disabled`.
  - `by: "value"` requires `l`.
  - `by: "rule"` is allowed only for `muted` and `disabled`; the rule computes `l` (see [color-rules.md](color-rules.md#text-colors)).
- **Pure black and white** are not attributes. They are part of the color rules and serve as the fallback text colors.

The roles and their shade rules are the same for all schemes. They are not an attribute (see
[color-rules.md](color-rules.md#roles)).

## `colors:SignalScheme` (signal scheme)

Extends `colors:Scheme`.

| Attribute | Type | Meaning |
|---|---|---|
| `classes` | `Struct<{ key, group, icon, l, c, h, darkLock, darkL?, darkC?, darkH? }>[]` | the signal classes |
| `darkRule` | `Struct<{ add, min, max, cf }>` | derivation of the dark signal color |
| `surfaceLight`, `surfaceDark` | `Decimal<3,2>` | share of the signal color in the signal surface, mixed in linear light; built in: 0.10 and 0.06 |

The fields are filled as follows:

- **`classes`:** exactly the 16 keys `ok`, `done`, `approved`, `info`, `new`, `progress`, `warning`, `hint`, `overdue`, `error`, `critical`, `rejected`, `draft`, `waiting`, `locked`, `neutral`.
  - A clone may change colors, groups and icons, but not the keys: the classes are the same for all modules.
  - The display names are texts of the module.
- **`icon`:** the name of an icon from the frame's icon set.
  - Two classes with the same icon are an error, because under color vision deficiencies the icon tells the classes apart.
- **`group`:** one of `green`, `blue`, `yellow`, `red`, `violet`, `teal`, `grey`. It is only a preset for sorting and display.
- **The signal text color** is not an attribute. Resolution computes it by rule (see [color-rules.md](color-rules.md#signal-scheme)).

A signal scheme has no paper of its own. It is always resolved and checked together with a base scheme.

## `colors:Logo`

A logo belongs to a base scheme (see [decision 0012](../decisions/0012-logo-as-png-part-of-the-scheme.md)).

| Attribute | Type | Meaning |
|---|---|---|
| content | file (`@hasContent`) | the image |
| `scheme` | `Ref<BaseScheme, "logo", "0..1">`, part of the scheme | the scheme it belongs to; at most one logo per scheme |

- Only `image/png` up to 256 KiB is allowed.
- SVG is not allowed, because a script inside an SVG could run when the file is opened directly.
- The logo takes its rights from its scheme.
- Built-in schemes carry no logo.

## `colors:Config` (choice of the tenant)

```ts
@ns("colors")
export class Config extends ModuleConfig {   // inherits colorScheme: the tenant's default base scheme
  allowed!: Ref<BaseScheme, "allowedIn">[];               // alternatives people may choose
  signal!: Ref<SignalScheme, "signalOf">;                // the tenant's signal scheme
  contrastScheme?: Ref<BaseScheme, "contrastOf">;        // scheme used when a person asks for high contrast
}
```

At most one `colors:Config` exists per tenant, in the room `colors`.

## `colors:Settings` (choice of a person)

```ts
@ns("colors")
export class Settings extends PersonSettings {
  scheme?: Ref<BaseScheme, "chosenBy">;                 // own choice: the default or one of the allowed
  mode!: Enum<"system" | "light" | "dark">;   // default "system"
  highContrast!: boolean;                     // high contrast, default false
}
```

The object lives in the person's own room. Only that person reads or writes it.

## View

The view `schemes` (entry `colors:Scheme`, grouped by `builtin`) shows the schemes in the
object tree and in the file system that agents use.

## Rooms

| Room | Contents |
|---|---|
| `colors` | own schemes, logos, the tenant's configuration |
| `colors-builtin` | built-in schemes, frozen |

## Built-in schemes

| `family` | Kind | Character |
|---|---|---|
| `standard` | base | strong, clear colors, lightness as a wave around the wheel; the default |
| `office` | base | muted, little chroma, calm surfaces |
| `contrast` | base | largest lightness differences around the wheel, for low vision and bright surroundings |
| `duet` | base | warm hues on one side of the wheel, cool hues on the other |
| `vivid` | base | strong working colors whose full tones carry light text at 4.5:1 |
| `signal-standard` | signal | the 16 signal classes |

All built-in base schemes have 24 colors. **Open question:** whether one more base scheme is shipped and whether all built-in schemes keep length 24 is still to be decided; see [decision 0013](../decisions/0013-built-in-schemes.md).
