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
| `key` | `string`, indexed, searchable, unique in the room (among the schemes that are not deleted: a deleted one frees its key) | technical name, `[a-z][a-z0-9-]*`, at most 64 characters. For a built-in scheme it is `<family>-<edition>` (`standard-1`) |
| `family` | `string`, indexed, searchable | name of the scheme family (`standard`); several editions of a built-in scheme share it; for custom schemes equal to `key` ([decision 0018](../decisions/0018-families-and-editions.md)) |
| `title` | `string`, indexed, searchable | display name, 1 to 120 characters |
| `summary?` | `Text<"MD">` | description, at most 4,000 characters. The kernel answers it as `{"format": "MD", "content"}`; the module reads it as that object or as a plain string (in stored schemes and in definitions sent to [`preview`](operations.md#preview)), refuses another format, and writes it as a plain string, for example in [`clone`](operations.md#clone) |
| `colorModel` | `Enum<"oklch">` | color model of the notated values |
| `derivation` | `Enum<"srgb">` | target space of the derived values |
| `format` | `Int` | version of the data format, currently 1 (see [operation](../operator/README.md#what-an-upgrade-brings-in-detail)) |
| `builtin` | `boolean`, indexed | built in and read-only |
| `edition` | `Int` | edition of a built-in scheme, 1 or higher (`colors.value_range` otherwise); 0 for custom schemes |
| `origin?` | `Ref<Scheme, "originOf">` | the scheme this one was cloned from, for copies made before 0.16.0. No longer written: later copies carry the kernel's `clonedFrom` ([`clone`](operations.md#clone)). Both keep the source from being deleted ([deleting a scheme](operations.md#deleting-a-scheme-in-use)) |
| `supersedes?` | `Ref<Scheme, "supersededBy", "0..1">` | the previous edition of the same built-in scheme |

A clone does not take over `origin` and `supersedes` (`@noClone`), nor the `key`, which is unique in the room.

`key`, `family` and `title` are in the kernel's full-text search (`@searchable`), so a scheme is found
there by its names, by whoever may read it.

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
[`preview`](operations.md#preview) to 64 KiB (bytes of its UTF-8 text), the list `modules` of `check` and `preview` to 200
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
- **Status:** both checks are implemented in the logic crate as pure functions
  (`validate_logo` for media type, size and PNG signature, `validate_logo_svg` for the content
  of an SVG, see [below](#svg-check)). Since 0.11.0 the hook
  [`validate`](operations.md#validate) runs them whenever a logo is created, linked to a scheme
  or its content is written; the kernel runs content hooks on every way of writing (an order,
  `PUT …/content`). The type itself does not restrict the content.
- The logo takes its rights from its scheme (`@partOf` with `@inheritsRights`): whoever may read,
  change or delete the scheme may do so with its logo; creating a logo needs create on
  `colors:Logo`.
- Built-in schemes carry no logo.
- Every change of a logo gives its scheme a new version
  ([what a client does then](operations.md#logos-and-versions)).
- The logo that is shown is that of the effective base scheme; if it has none, that of the
  tenant's default scheme; else none ([`resolve`](operations.md#resolve) names it).

### SVG check

`validate_logo_svg` checks all bytes of an SVG logo against a list of what is allowed; anything
not on the list is refused. Every refusal is the error `colors.logo_svg`; `field` names what was
found, `hint` what to remove. The XML reader is `roxmltree` without DTD support
([decision 0022](../decisions/0022-xml-reader-for-the-svg-check.md)).

`validate_logo(media_type, content, size)` comes first: `image/png` and `image/svg+xml` are the
only media types (compared exactly); content that starts with the PNG signature under
`image/svg+xml`, or that does not under `image/png`, gives `colors.logo_type`; more than 256 KiB
gives `colors.logo_size` before the content is read. For PNG, `content` may be missing and the
media type then decides alone. For SVG there is no such fallback: without content the logo is
refused (`colors.logo_svg`, field `syntax`).

The kernel stores the media type of a content in lower case and without parameters, and the hook
passes the stored value on unchanged. A client that sends `image/svg+xml; charset=utf-8` or
`Image/SVG+XML` therefore stores `image/svg+xml`, and the kernel serves the logo under that type; a
`charset` from the client never reaches a browser. The module's user interface sends
`image/svg+xml` and `image/png` without parameters.

**Accepted:**

- UTF-8, with or without one BOM; an XML declaration of exactly the form
  `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`, where `encoding` (UTF-8 in any
  case) and `standalone` (`yes` or `no`) may be left out, either quote may be used and white
  space may stand between the parts.
- Comments anywhere; CDATA sections only in `<style>`. Their content is text, never an element.
- Elements in the SVG namespace `http://www.w3.org/2000/svg`, under any prefix, with these local
  names (exact case): `svg` (also the root, which must be `svg`), `g`, `defs`, `symbol`, `use`,
  `title`, `desc`, `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `text`,
  `tspan`, `linearGradient`, `radialGradient`, `stop`, `clipPath`, `mask`, `pattern`, `style`.
- Attributes without namespace, and `xml:space`, `xml:lang` and `href` in the XLink namespace
  (under any prefix). There is no list of attribute names; what an attribute may hold is
  checked on its value. Namespace declarations anywhere, at most 100 in the document.
- References to an element of the same file, written in an attribute: `href="#id"` and
  `url(#id)`, with an id of the form `[A-Za-z_][A-Za-z0-9_.-]*` that exactly one element
  carries. Without namespace, `href` and `id` are recognized in any case (`HREF`, `Id`), as an
  HTML parser would read them.
- In values: the functions `url`, `rgb`, `rgba`, `hsl`, `hsla`, `calc`, `matrix`, `translate`,
  `translateX`, `translateY`, `scale`, `scaleX`, `scaleY`, `rotate`, `skewX`, `skewY` (any
  case); in `<style>` also `not`, `nth-child`, `nth-of-type`. A lone `-` or a number before a
  parenthesis (`calc(10 - (2 + 1))`) is no function. CSS comments in `<style>` are skipped. The
  attributes `id`, `class`, `lang`, `role`, `aria-*` and `data-*` (exact names) hold text, so
  parentheses are free there (`aria-label="Logo (new)"`); `url(` is checked there too and counts
  as a reference.
- The scheme's colors by name, in the form icons use. A `<style>` may be exactly one block
  `:root { <name>: <color>; … }` that declares defaults, and attributes may use the colors as
  `var(<name>)` or `var(<name>, <color>)`. `<name>` is one of the 77 names, exactly and in
  lower case: `--i3cm-scheme-00` to `--i3cm-scheme-23`, `--i3cm-paper`, `--i3cm-text`,
  `--i3cm-text-muted`, `--i3cm-text-inverse`, `--i3cm-text-disabled`, and for each of the 16
  signal keys (`ok`, `done`, `approved`, `info`, `new`, `progress`, `warning`, `hint`,
  `overdue`, `error`, `critical`, `rejected`, `draft`, `waiting`, `locked`, `neutral`)
  `--i3cm-signal-<key>`, `--i3cm-signal-<key>-text` and `--i3cm-signal-<key>-surface`.
  `<color>` is a hex value (3, 4, 6 or 8 digits), `rgb()`, `rgba()`, `hsl()` or `hsla()` with
  numbers and percentages only, or a CSS color keyword. `var()` stands only in `fill`,
  `stroke`, `stop-color`, `flood-color`, `lighting-color`, `color` and inline `style`. Without
  a scheme the defaults apply; with one, the frame sets the scheme's values. Free colors stay.
  A `<style>` holds either this block or ordinary rules, never both.

**Refused, with `field`:**

| `field` | What |
|---|---|
| `syntax` | not UTF-8; a second BOM; an XML declaration of any other form or with another encoding; not well-formed XML (also a cut-off file, an empty file, an undeclared entity such as `&nbsp;`, an unbound prefix); any processing instruction other than the XML declaration, such as `<?xml-stylesheet …?>`; outside `<style>` a `<` in text (also written `&lt;`) or a CDATA section; a comment that starts with `>` or `->`; an SVG whose content could not be read |
| `doctype` | any `<!DOCTYPE`, and with it every entity declaration; nothing is ever expanded |
| `element:<name>` | an element outside the list or outside the SVG namespace (`script`, `SCRIPT`, `foreignObject`, `a`, `image`, `filter`, `animate`, `set`, `metadata`, an element moved into another namespace by `xmlns` on a child, …), or a root other than `svg` |
| `attribute:<name>` | an attribute whose local name starts with `on` in any case (`onclick`, `ONLOAD`); any namespaced attribute other than `xml:space`, `xml:lang` and XLink `href` (so also `xml:base`, `xml:id`, `xlink:role`, editor attributes such as `inkscape:label`) |
| `escape` | a backslash in any attribute value or in the text of `<style>`, also written as a character reference |
| `function` | a name before `(` (in CSS also with white space between) that is not on the list above, such as `expression(`, `image-set(`, `src(`, `attr(`, `element(`, `paint(` |
| `style` | an `@` (so every at-rule: `@import`, `@font-face`, `@namespace`) or the sequence `</` in the text of `<style>`; any custom property other than the block of scheme colors above (another name, another value such as `url(` or `var(`, another selector, other rules next to it, a declaration in an inline `style`, any other name starting with `--` in a value read as CSS; `--` inside a name such as `.logo--dark` is fine); any `var(` other than `var(<name>)` or `var(<name>, <color>)` with a scheme color name in a color attribute or `style` (unknown name, nested `var`, a fallback that is not a color, another attribute) |
| `reference` | `href` not exactly `#id` (`https:`, `data:`, `javascript:`, also under another XLink prefix or written `HREF`); two `href` on one element (`href` and `xlink:href`); `url(` in any other form than `url(#id)` (quotes, spaces, other targets, `curl(`), also in the text attributes; **every** `url(` in the text of `<style>`; a reference to an id no element carries; the same id on two elements |
| `count` | more than 5,000 elements, more than 100 `use` elements, more than 200 references (every `href` and every `url(#…)` counted where it is written), more than 200 attributes on one element or more than 100 namespace declarations (both counted on the text before parsing), or more than 300,000 element instances to draw (see below) |
| `depth` | elements nested more than 64 levels deep (the root is level 1) |
| `cycle` | a `use` whose `href` points to a `use` or to an element containing one; any cycle in the reference graph (a reference to the element itself or to an ancestor, also an inherited one such as a group whose `fill` names a pattern, mask or clip path inside it; two patterns whose contents point to each other; the content of a `use` filled with a pattern that uses the same content) |
| `chain` | a path in the reference graph that crosses more than three references |

`<name>` is the local name from the document, cut to 64 characters, with every character outside
`[A-Za-z0-9_.-]` replaced by `?`.

The text of `<style>` is checked as a browser reads it: the text of its direct children joined,
so neither an XML comment nor a child element can split a function name. Attribute values are
checked after the XML reader has replaced entities and character references.

**The reference graph.** A browser draws an element with the references it carries and with
those it inherits: `fill="url(#p)"` on a group applies to every element inside it, also to the
content of a pattern inside that group, and a rule in `<style>` or a custom property may apply
anywhere. The check therefore refuses references in `<style>` outright and allows custom
properties only as the scheme's color names with color values, which never hold a reference;
it counts a reference in an attribute of an element as a reference of that element **and of
every element below it**, whether or not the property is inherited. This is conservative: a
group whose `fill` names a pattern inside the group is a cycle, even where a browser would not
draw it.

The graph is computed in linear time without writing out these edges. Each element `d` gets a
second node "the references in effect at `d`", with an edge from `d` to it, an edge from it to
the same node of the parent, and an edge to the target of every reference `d` carries. A path
from `d` through these nodes to a target exists exactly when `d` or one of its ancestors
references the target. The content a `use` draws inherits from the `use` and its ancestors,
not from the ancestors of its target: for each `use`, the node of its target also leads to the
node of the use's parent and to the other targets of the use (not to its `href`). All instances
of one target share these nodes, so each counts the references of every `use` of that target;
this can report a cycle that only the merged instances form (a group used from one pattern with
`fill="url(#p2)"` and again from inside `p2`). A gradient draws nothing, so its node leads only
to its own references (an `href` to another gradient), not to its stops or to what it inherits:
a group may name a gradient defined inside it, while a pattern, mask or clip path inside the
group that names it stays a cycle. Together with the edges from each element to its children, one
depth-first search finds cycles, the most references on any path (at most three) and the number
of paths from the root (at most 300,000).

**Why drawing stays bounded.** Every element instance a browser draws, also inside a pattern,
mask, clip path or `use`, follows a path from the root through children and references in this
graph; the number of such paths is the number of instances, so at most 300,000. The count is an
upper bound: it also counts content of `<defs>`, which is not drawn directly. What a browser does
per instance is bounded by the file size, and the work of the check itself by the limits on
size, elements, attributes, namespaces and depth. Not bounded are the tiles of a pattern, whose
number follows from sizes in values (see below).

**Order:** the check runs in phases and reports the first finding in document order within the
first phase that has one: form, encoding and the limits counted on the text; then every node in
document order (comments and text, elements, their attributes in order, the text of `<style>`,
duplicate ids, counts and depth); then missing targets; then `use` on `use`; then cycles; then
chains; then the number of instances.

**Not checked:** image size, colors, fonts, how the image looks, the names of attributes without
namespace, and load that comes from values (very fine dash patterns, huge coordinates, the
number of tiles of a pattern). A logo is shown only as an image, never inline, and its file
size is limited.

## `colors:Config` (choice of the tenant)

```ts
@ns("colors")
export class Config extends ModuleConfig {   // inherits colorScheme: the tenant's default base scheme
  allowed!: Ref<BaseScheme, "allowedIn">[];               // alternatives people may choose
  signal!: Ref<SignalScheme, "signalOf">;                // the tenant's signal scheme
  contrastScheme?: Ref<BaseScheme, "contrastOf">;        // scheme used when a person asks for high contrast
}
```

At most one `colors:Config` exists per tenant, in the room `colors`. The hook
[`checkChoice`](operations.md#checkchoice) refuses to create one in another room, keeps its references to schemes of the right kind and
`colorScheme` set, and checks `colorScheme` in the configurations of the other modules. Its meaning and defaults are
in [tenant-admin/README.md](../tenant-admin/README.md#what-a-tenant-decides).

## `colors:Settings` (choice of a person)

```ts
@ns("colors")
export class Settings extends PersonSettings {
  @weak scheme?: Ref<BaseScheme, "chosenBy">; // own choice: the default or one of the allowed
  mode?: Enum<"system" | "light" | "dark">;   // absent means "system"
  highContrast?: boolean;                     // absent means false
}
```

The object lives in the person's own room. Only that person reads or writes it. `mode` and
`highContrast` are optional: if a value or the whole object is missing, `system` and `false`
apply. The default lies in the module, not in the type. How the settings combine with the
tenant's choice is described under [effective choice](../tenant-admin/README.md#effective-choice).
`PUT /v1/settings/colors` writes `mode` and `highContrast`; `scheme` is a reference and is set with an
order (`link` and `unlink`) once the object exists. The hook
[`checkChoice`](operations.md#the-choice-of-a-person) refuses a new `scheme` that is neither the
default nor allowed (`colors.not_allowed`). The reference is `@weak`: it does not keep the scheme from being
deleted, and ends with it ([deleting a scheme in use](operations.md#deleting-a-scheme-in-use)). A choice whose permission is withdrawn later stays stored;
`resolve` does not apply it.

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
  cloned from (`clonedFrom`, for copies made before 0.16.0 `origin`; one of the two stays empty); a base scheme
  also its `length`. The kernel reads these names as the caller sees the object, not for this module: a type of
  another module on the same scheme that brings an end `origin` or `logo` of its own makes the view answer
  `path.ambiguous` (400) for that scheme.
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
| `module` | `{ name: "colors", requires: ["base"], mandatory: true, version, minKernel: "0.13.0-beta.2", kernelFeatures: ["clone", "weak-references"] }`; `version` equals the Cargo workspace version and the release tag. Kernels from 0.12.2 to 0.13.0-alpha.1 cannot read a pre-release in `minKernel` and refuse the package with `module.bad_part` ([operation](../operator/README.md#on-an-older-kernel)) |
| `color` | `{ start: 22 }`, the module's [start number](color-rules.md#start-numbers) |
| `rooms` | `colors` and `colors-builtin` ([rooms](#rooms)) |
| `profiles` | `colors:reader`, `colors:designer`, `colors:admin` (assigned to persons) and `colors:keeper` (for the module's own account only); see [profiles](../tenant-admin/README.md#profiles) |
| `carriers` | `system`, the module's own account, with the profile `colors:keeper` |
| `pages` | `main`, `choice` and `tenant` (below); `main` carries the icon `i3cm/ui/icons/colors.svg`, which the kernel's `typecat` asks of a `work` page from 0.13.0-alpha.2 on; the `typecat` of earlier kernels refuses the field (`page.unknown_field`) |
| `operations` | `resolve` (`dataSource`, `impersonates: ["system"]`: the tenant's choice is read as the module's own account, read only); `check` and `preview` (`dataSource`), `clone` (writing), all three as the caller; `nameCopy` (`hookOnly`), in the identity of the order; `validate`, `checkChoice` and `setup` (`hookOnly`, `impersonates: ["system"]`) ([operations](operations.md)) |
| `hooks` | `nameCopy` on `colors:Scheme` (`create` in phase `after`) ([clone](operations.md#a-clone-without-this-operation)); `validate` on `colors:Scheme` (`create`, `update` and `link` at the end `supersedes` in phase `commit`, `create` (for an attach) and `delete` in phase `before`, `detach` in phase `transaction`) and on `colors:Logo` (`create`, `content` and `link` at the end `scheme` in phase `commit`) ([validate](operations.md#validate)); `checkChoice` on `colors:Config` (`create`, and `link` and `unlink` at the ends `allowed`, `signal` and `contrastScheme`), on `base:ModuleConfig` (`link` and `unlink` at the end `colorScheme`) and on `colors:Settings` (`link` at the end `scheme`), all in phase `commit`, and on `colors:Config` (`link`) in phase `transaction` ([checkChoice](operations.md#checkchoice)); `activate` and `upgrade`, both run `setup` ([setup](operations.md#setup)) |

A right in the kernel covers only the part of a type it names. The profiles therefore name the
abstract `colors:Scheme` beside `colors:BaseScheme` and `colors:SignalScheme`, and
`base:ModuleConfig` beside `colors:Config`, whose `colorScheme` belongs to that part. `colors:keeper`
alone holds a right at the root: `read` on `base:ModuleConfig`, the kernel's part of every module's
configuration.

| Page | Level | Shown to |
|---|---|---|
| `main` | `work` | whoever holds `colors:designer` (also through `colors:admin`), and tenant administrators: the schemes with their checks |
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
