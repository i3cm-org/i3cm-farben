# Types

All types live in the namespace `colors:` and are declared in `i3cm/types/colors.ts`. Value types
use the kernel's notation (`string`, `boolean`, `Int`, `Decimal<P,S>`, `Enum`, `Ref`, `Text`,
`Struct<{…}>`, `T[]`; see the kernel's
[type notation](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/types.md)).

Some attributes are lists of records, such as the colors of a wheel, written `Struct<{…}>[]`.
The kernel stores such a list as one value, checks every element against the fields and replaces
the list as a whole on `update`.

## Numbers and precision

- L, C, `amount`, `chroma` and all factors are `Decimal<6,5>` (five decimals). h is
  `Decimal<5,2>` (two decimals). Shares of the signal surface are `Decimal<3,2>`.
- What an object can hold is what counts: the built-in schemes and their reference values use
  exactly this precision.
- In the object API a `Decimal` travels as a string. The results of
  [`resolve`](operations.md#resolve) and [`check`](operations.md#check) carry numbers as JSON
  numbers and colors as hex strings.
- Fields of a record are simple values; a record inside a record is not possible. Enumerations
  inside records are `Enum<…>`.
- [`preview`](operations.md#preview) accepts unrounded numbers and rounds each to the precision
  of its type before computing, so the preview shows the same values as the saved object.

## `colors:Scheme` (abstract)

A color scheme is either a base scheme or a signal scheme; the kind is the subtype
([decision 0001](../decisions/0001-color-schemes-are-objects.md)). Shared attributes,
[cloning](operations.md#clone) and [checking](checks.md) belong to the abstract type.

| Attribute | Type | Meaning |
|---|---|---|
| `key` | `string`, indexed, unique in the room | technical name, `[a-z][a-z0-9-]*`, at most 64 characters. For a built-in scheme it is `<family>-<edition>` (`standard-1`) |
| `family` | `string`, indexed | name of the scheme family (`standard`); several editions of a built-in scheme share it; for custom schemes equal to `key` ([decision 0018](../decisions/0018-families-and-editions.md)) |
| `title` | `string`, indexed | display name, 1 to 120 characters |
| `summary?` | `Text<"MD">` | description, at most 4,000 characters |
| `colorModel` | `Enum<"oklch">` | color model of the notated values |
| `derivation` | `Enum<"srgb">` | target space of the derived values |
| `format` | `Int` | version of the data format, currently 1 (see [operation](../operator/README.md#upgrades)) |
| `builtin` | `boolean`, indexed | built in and read-only |
| `edition` | `Int` | edition of a built-in scheme, 1 or higher (`colors.value_range` otherwise); 0 for custom schemes |
| `origin?` | `Ref<Scheme, "clones">` | the scheme this one was cloned from |
| `supersedes?` | `Ref<Scheme, "supersededBy", "0..1">` | the previous edition of the same built-in scheme |

Colors are notated only in OKLCH ([decision 0002](../decisions/0002-oklch-notation-srgb-derived.md)):

- L from 0 to 1, C from 0 to 0.5, h in degrees from 0 to below 360.
- No attribute holds an sRGB value. sRGB is always a result of resolution.
- This also holds for colors taken over from an existing palette: they are notated in OKLCH and
  marked `adopted`.

## `colors:BaseScheme` (base scheme)

Extends `colors:Scheme`.

| Attribute | Type | Meaning |
|---|---|---|
| `length` | `Int` | number of colors, 6 to 48; every built-in scheme has 24. After the last color comes color 0 |
| `colors` | `Struct<{…}>[]` | the colors in wheel order; the index is the color's number |
| `shadeRules` | `Struct<{…}>[]` | exactly six [shade rules](color-rules.md#shade-rules) |
| `darkRule` | `Struct<{…}>` | derivation of the [dark base color](color-rules.md#dark-variant) |
| `paperLight`, `paperDark` | `Struct<{…}>` | paper (page background) per mode |
| `texts` | `Struct<{…}>[]` | the neutral [text colors](color-rules.md#text-colors), one row per role and mode |

Paper and the neutral text colors belong to the base scheme; a signal scheme has none of its own.

```ts
@ns("colors")
export class BaseScheme extends Scheme {
  length!: Int;
  colors!: Struct<{
    l: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2>;
    origin: Enum<"adopted" | "added" | "built" | "manual">;
    darkLock: boolean;
    darkL?: Decimal<6,5>; darkC?: Decimal<6,5>; darkH?: Decimal<5,2>;
  }>[];
  shadeRules!: Struct<{
    name: Enum<"muchLighter" | "lighter" | "slightlyLighter" | "slightlyDarker" | "darker" | "muchDarker">;
    kind: Enum<"lighter" | "darker">;
    amount: Decimal<6,5>; chroma: Decimal<6,5>;
  }>[];
  darkRule!: Struct<{ l0: Decimal<6,5>; l1: Decimal<6,5>; cf: Decimal<6,5> }>;
  paperLight!: Struct<{ l: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2> }>;
  paperDark!: Struct<{ l: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2> }>;
  texts!: Struct<{
    role: Enum<"text" | "inverse" | "muted" | "disabled">;
    mode: Enum<"light" | "dark">;
    by: Enum<"value" | "rule">;
    l?: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2>;
  }>[];
}
```

The fields are filled as follows:

- **`colors`:** Neighboring numbers are similar colors, and the wheel is closed
  ([decision 0003](../decisions/0003-wheel-by-similarity-and-start-numbers.md)).
  - `origin` says how a color came about: `adopted` (taken over unchanged from the palette the scheme was derived from), `added` (an in-between color), `built` (newly constructed) or `manual` (set by hand).
- **`darkLock`:** If `true`, the color's dark variant is `darkL`, `darkC`, `darkH`, and all three are required. If `false`, all three are empty and `darkRule` applies ([decision 0006](../decisions/0006-dark-derived-by-rule-with-lock.md)).
- **`shadeRules`:**
  - `name` is one of `muchLighter`, `lighter`, `slightlyLighter`, `slightlyDarker`, `darker`, `muchDarker`; each occurs exactly once.
  - `kind` is `lighter` or `darker` and must match the name.
- **`texts`:**
  - Each mode (`light`, `dark`) has the four roles `text`, `inverse`, `muted` and `disabled`.
  - `by: "value"` requires `l`.
  - `by: "rule"` is allowed only for `muted` and `disabled` and leaves `l` empty; the rule computes it (see [color-rules.md](color-rules.md#text-colors)).
- **Pure black and white** are not attributes. They are part of the color rules and serve as the fallback text colors ([decision 0005](../decisions/0005-text-color-by-rule-with-black-and-white.md)).

The roles and their shade rules are the same for all schemes. They are not an attribute (see
[color-rules.md](color-rules.md#roles)).

## `colors:SignalScheme` (signal scheme)

Extends `colors:Scheme` ([decision 0007](../decisions/0007-signal-scheme-with-two-values-and-icons.md)).

| Attribute | Type | Meaning |
|---|---|---|
| `classes` | `Struct<{…}>[]` | the signal classes |
| `darkRule` | `Struct<{…}>` | derivation of the [dark signal color](color-rules.md#signal-scheme) |
| `surfaceLight`, `surfaceDark` | `Decimal<3,2>` | share of the signal color in the signal surface, mixed in linear light; built in: 0.10 and 0.06 |

```ts
@ns("colors")
export class SignalScheme extends Scheme {
  classes!: Struct<{
    key: string; icon: string;
    group: Enum<"green" | "blue" | "yellow" | "red" | "violet" | "teal" | "grey">;
    l: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2>;
    darkLock: boolean;
    darkL?: Decimal<6,5>; darkC?: Decimal<6,5>; darkH?: Decimal<5,2>;
  }>[];
  darkRule!: Struct<{ add: Decimal<6,5>; min: Decimal<6,5>; max: Decimal<6,5>; cf: Decimal<6,5> }>;
  surfaceLight!: Decimal<3,2>;
  surfaceDark!: Decimal<3,2>;
}
```

The fields are filled as follows:

- **`classes`:** exactly the 16 keys `ok`, `done`, `approved`, `info`, `new`, `progress`, `warning`, `hint`, `overdue`, `error`, `critical`, `rejected`, `draft`, `waiting`, `locked`, `neutral`.
  - A clone may change colors, groups and icons, but not the keys: the classes are the same for all modules.
  - The display names are texts of the module.
- **`icon`:** the name of an icon from the frame's icon set (`[a-z][a-z0-9-]*`, at most 64 characters).
  - Two classes with the same icon are an error, because under color vision deficiencies the icon tells the classes apart.
  - The module does not check whether the frame's icon set contains the name; the frame shows its fallback icon for an unknown name.
- **`group`:** one of `green`, `blue`, `yellow`, `red`, `violet`, `teal`, `grey`. It is only a preset for sorting and display.
- **The signal text color** is not an attribute. Resolution computes it by rule (see [color-rules.md](color-rules.md#signal-scheme)).

A signal scheme has no paper of its own. It is always resolved and checked together with a base scheme.

The classes `error`, `warning` and `ok` also give chroma and hue to the
[red–yellow–green scale](color-rules.md#red-yellow-green-scale); its lightness is fixed by the
module, so the scale needs no attribute of its own.

## Value ranges and sizes

[`validate`](operations.md#validate-errors) rejects values outside these ranges with
`colors.value_range` (naming the field), lengths with `colors.text_length`, and invalid
enumeration values with `colors.value_enum`. The ranges are
limits of the module; those marked *module limit* are not derived from a design decision and may
still be adjusted before 1.0.

| Field | Range |
|---|---|
| L (`l`, `darkL`, paper, texts) | 0 to 1 |
| C (`c`, `darkC`) | 0 to 0.5 (*module limit*; sRGB reaches about 0.32, more is clipped anyway) |
| h (`h`, `darkH`) | 0 to below 360 |
| `amount` | 0 to 1 |
| `chroma`, `cf` (both dark rules) | 0 to 2 |
| `l0`, `l1` | 0 to 1 |
| `add` | −1 to 1 |
| `min`, `max` | 0 to 1, `min` ≤ `max` |
| `surfaceLight`, `surfaceDark` | 0 to 1 |
| `length` | 6 to 48, equal to the number of entries in `colors` (`colors.length`) |
| `key`, `family` | pattern `[a-z][a-z0-9-]*`, at most 64 characters (`colors.key`) |
| `title` | 1 to 120 characters (*module limit*) |
| `summary` | at most 4,000 characters (*module limit*) |
| `icon` | pattern as `key` (`colors.value_range`), at most 64 characters (`colors.text_length`) |

Inputs of operations are limited as well (*module limits*): the `definition` of
[`preview`](operations.md#preview) to 64 KiB, the list `modules` of `check` and `preview` to 200
entries, each module name in it to 64 characters (counted as Unicode characters, not bytes);
beyond that the answer is `colors.too_large`. The limits on `modules` hold for signal schemes
too, although only a base scheme evaluates the list.

## `colors:Logo`

A logo belongs to a base scheme (see [decision 0012](../decisions/0012-logo-as-png-part-of-the-scheme.md);
the allowed formats are those of [decision 0019](../decisions/0019-logos-may-also-be-checked-svg.md)).

| Attribute | Type | Meaning |
|---|---|---|
| content | file (`@hasContent`) | the image |
| `scheme` | `Ref<BaseScheme, "logo", "0..1">`, part of the scheme | the scheme it belongs to; at most one logo per scheme |

- A logo is a PNG image, or an SVG image that passes the module's SVG check; at most 256 KiB
  either way. Media type and content must match: a PNG starts with the PNG signature, a declared
  media type alone is not enough.
- An SVG is accepted only if it contains nothing active: no scripts, no event attributes, no
  references to anything outside the file, no `foreignObject`, and only elements from a fixed
  list. Two more lines stand behind the check: the kernel serves stored content with `nosniff`
  and a sandbox policy, and the user interface shows a logo only as an image.
- **Status:** the PNG check is implemented in the logic crate. The SVG check and the hook that
  runs both checks on upload are not built yet; the type itself does not restrict the content.
- The logo takes its rights from its scheme (`@partOf` with `@inheritsRights`): whoever may read,
  change or delete the scheme may do so with its logo; creating a logo needs create on
  `colors:Logo`.
- Built-in schemes carry no logo.
- The logo that is shown is that of the effective base scheme; if it has none, that of the
  tenant's default scheme; else none ([`resolve`](operations.md#resolve) names it).

## `colors:Config` (choice of the tenant)

```ts
@ns("colors")
export class Config extends ModuleConfig {   // inherits colorScheme: the tenant's default base scheme
  allowed!: Ref<BaseScheme, "allowedIn">[];               // alternatives people may choose
  signal!: Ref<SignalScheme, "signalOf">;                // the tenant's signal scheme
  contrastScheme?: Ref<BaseScheme, "contrastOf">;        // scheme used when a person asks for high contrast
}
```

At most one `colors:Config` exists per tenant, in the room `colors`. Its meaning and defaults are
in [tenant-admin/README.md](../tenant-admin/README.md#what-a-tenant-decides).

## `colors:Settings` (choice of a person)

```ts
@ns("colors")
export class Settings extends PersonSettings {
  scheme?: Ref<BaseScheme, "chosenBy">;       // own choice: the default or one of the allowed
  mode?: Enum<"system" | "light" | "dark">;   // absent means "system"
  highContrast?: boolean;                     // absent means false
}
```

The object lives in the person's own room. Only that person reads or writes it. `mode` and
`highContrast` are optional: if a value or the whole object is missing, `system` and `false`
apply. The default lies in the module, not in the type. How the settings combine with the
tenant's choice is described under [effective choice](../tenant-admin/README.md#effective-choice).

## View

The view `schemes` (entry `colors:Scheme`, grouped by `builtin`) shows the schemes in the
object tree and in the file system that agents use. It is declared in `i3cm/aspects/colors.ts`.

- The two groups are named after the value of `builtin`: `true` holds the built-in schemes,
  `false` the custom ones. This is a known limitation: the kernel offers display texts for group
  keys only for the empty group (`_none`), so the folders cannot yet be labelled "Built in" and
  "Custom".
- A scheme is named by its `title`; where two titles in one folder collide, the name adds the
  `key` (`Standard (standard-1)`).
- A scheme shows `key`, `family`, `title`, `edition`, `builtin` and the `key` of the scheme it was
  cloned from (`origin`); a base scheme also its `length`.
- A base scheme has its logo as a sub node `logo`; the logo node is its file, under its own file
  name.

## Rooms

| Room | Contents |
|---|---|
| `colors` | custom schemes, logos, the tenant's configuration |
| `colors-builtin` | built-in schemes, frozen |

## Manifest

The manifest `i3cm/module.ts` declares:

| Entry | Value |
|---|---|
| `module` | `{ name: "colors", requires: ["base"], mandatory: true }` |
| `color` | `{ start: 22 }`, the module's [start number](color-rules.md#start-numbers) |
| `rooms` | `colors` and `colors-builtin` ([rooms](#rooms)) |
| `profiles` | `colors:reader`, `colors:designer`, `colors:admin` (assigned to persons) and `colors:keeper` (for the module's own account only); see [profiles](../tenant-admin/README.md#profiles) |
| `carriers` | `system`, the module's own account, with the profile `colors:keeper` |
| `pages` | `main`, `choice` and `tenant` (below) |

A right in the kernel covers only the part of a type it names. The profiles therefore name the
abstract `colors:Scheme` beside `colors:BaseScheme` and `colors:SignalScheme`, and
`base:ModuleConfig` beside `colors:Config`, whose `colorScheme` belongs to that part.

| Page | Level | Shown to |
|---|---|---|
| `main` | `work` | everyone who sees the module: the schemes with their checks |
| `choice` | `self` | whoever may read base schemes in `colors-builtin` (`colors:reader`): a person's own scheme, mode and high contrast |
| `tenant` | `moduleadmin` | whoever may write `colors:Config` in `colors` (`colors:admin`): the tenant's choice |

The templates of the pages are in `i3cm/ui/colors.html`; their content comes with the module's
browser code and is not built yet.

## Texts

The texts are in `i3cm/i18n/en.ftl` and `de.ftl`. Besides the names of the types, the view and
the pages they carry the display names of the built-in schemes (`scheme-<family>-title`,
`scheme-<family>-summary`), of the signal classes (`signal-<class>`, `signal-<class>-meaning`), of
the [checks](checks.md) (`check-<check>`, with `.` written as `-`, e.g. `check-text-contrast`,
and `check-<check>-hint` where a finding can be fixed in one way only, so far
`check-scale-color-hint`; the page that shows it comes with the browser code) and
of the [errors](operations.md#validate-errors) (`error-<error>` and `error-<error>-hint` for
`colors.<error>`, with `_` written as `-`, e.g. `error-in-use`). German texts address the reader with *du*, as the frame and the kernel do.

## Built-in schemes

Seven families of schemes are built in: six base schemes and one signal scheme
([decision 0013](../decisions/0013-built-in-schemes.md)). The package carries eight objects,
because the signal scheme ships in two editions; a fresh tenant holds seven. Every built-in base scheme has 24
colors.

| `family` | `key` of the first edition | `title` | Kind | Character | Allowed in a new tenant |
|---|---|---|---|---|---|
| `standard` | `standard-1` | Standard | base | strong, clear colors, lightness as a wave around the wheel | yes, it is the default |
| `office` | `office-1` | Office | base | muted, little chroma, calm surfaces | yes |
| `contrast` | `contrast-1` | Contrast | base | largest lightness differences around the wheel, for low vision and bright surroundings | yes; also the scheme behind each person's high-contrast switch |
| `duet` | `duet-1` | Duet | base | warm hues on one side of the wheel, cool hues on the other | no, the tenant can allow it |
| `vivid` | `vivid-1` | Vivid | base | strong working colors whose full tones carry light text at 4.5:1 | no, the tenant can allow it |
| `rubric` | `rubric-1` | Rubric | base | deep, muted print tones; calm and serious | no, the tenant can allow it |
| `signal-standard` | `signal-standard-1` | Signal Standard | signal | the 16 signal classes | it is the tenant's signal scheme |

Later editions shipped in the package:

| `key` | Follows | What changed |
|---|---|---|
| `signal-standard-2` | `signal-standard-1` | only the chroma: seven classes notate the chroma the first edition shows, eight classes lock dark mode at the value it shows; all 32 signal colors, texts and surfaces stay the same on 8 bit and no `clip.signal` remains; the dark red–yellow–green scale moves by at most ΔE 0.52 in steps 1 to 3 ([decision 0021](../decisions/0021-second-edition-of-signal-standard.md)) |

A fresh tenant gets only the newest edition of each family; an existing tenant gets it on upgrade
as an additional object ([setup](operations.md#setup)). In the package `supersedes` is empty: it
is a reference to an object of the tenant, which `setup` sets on upgrade to the edition the
tenant had.

`standard`, `office` and `contrast` are constructed from scratch (origin `built`). The pages show
the name and description of a built-in scheme in the person's language from the module's texts;
`title` and `summary` on the object carry the English text. The definitions ship in
[`ops/logic/data/builtin.json`](../../ops/logic/data/builtin.json).
