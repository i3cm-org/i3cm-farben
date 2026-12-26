import { ns, abstractType, hasContent, indexed, searchable, uniqueIn, noClone, weak, partOf, inheritsRights, Ref, Int, Decimal, Enum, Text, Struct } from "@i3cm/lib";
import { ModuleConfig, PersonSettings } from "@i3cm/base";

/**
 * A color scheme: either a base scheme or a signal scheme (the subtype says which). Colors are
 * notated in OKLCH only; sRGB values are always results of resolution, never attributes. Built-in
 * schemes lie in the room `colors-builtin` and are frozen; custom schemes lie in `colors` and come
 * from cloning. See docs/developer/types.md.
 */
@ns("colors")
@abstractType
export abstract class Scheme {
  /** Technical name, `[a-z][a-z0-9-]*`, at most 64 characters; `<family>-<edition>` for a built-in scheme. */
  @indexed @searchable @uniqueIn("room") key!: string;
  /** Family of the scheme; the editions of a built-in scheme share it; equal to `key` for custom schemes. */
  @indexed @searchable family!: string;
  /** Display name, 1 to 120 characters. */
  @indexed @searchable title!: string;
  /** Description, at most 4,000 characters. */
  summary?: Text<"MD">;
  /** Color model of the notated values. */
  colorModel!: Enum<"oklch">;
  /** Target space of the derived values. */
  derivation!: Enum<"srgb">;
  /** Version of the data format, currently 1. */
  format!: Int;
  /** Built in and read-only. */
  @indexed builtin!: boolean;
  /** Edition of a built-in scheme, from 1; 0 for custom schemes. */
  edition!: Int;
  /** The scheme this one was cloned from, for copies made before 0.16.0; later ones carry the kernel's
   * `clonedFrom`. No longer written. */
  @noClone origin?: Ref<Scheme, "originOf">;
  /** The previous edition of the same built-in scheme. */
  @noClone supersedes?: Ref<Scheme, "supersededBy", "0..1">;
}

/**
 * A base scheme: a color wheel ordered by similarity (the index of `colors` is the number; after
 * the last number comes 0), six shade rules, the rule for the dark variant, paper and the neutral
 * text colors per mode.
 */
@ns("colors")
export class BaseScheme extends Scheme {
  /** Number of colors, 6 to 48, equal to the number of entries in `colors`. */
  length!: Int;
  colors!: Struct<{
    l: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2>;
    origin: Enum<"adopted" | "added" | "built" | "manual">;
    darkLock: boolean;
    darkL?: Decimal<6,5>; darkC?: Decimal<6,5>; darkH?: Decimal<5,2>;
  }>[];
  /** Exactly the six shade rules. */
  shadeRules!: Struct<{
    name: Enum<"muchLighter" | "lighter" | "slightlyLighter" | "slightlyDarker" | "darker" | "muchDarker">;
    kind: Enum<"lighter" | "darker">;
    amount: Decimal<6,5>; chroma: Decimal<6,5>;
  }>[];
  /** Dark base color: L = l0 + l1 · L, C = cf · C, h stays. */
  darkRule!: Struct<{ l0: Decimal<6,5>; l1: Decimal<6,5>; cf: Decimal<6,5> }>;
  paperLight!: Struct<{ l: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2> }>;
  paperDark!: Struct<{ l: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2> }>;
  /** The neutral text colors: per mode the roles text, inverse, muted and disabled. */
  texts!: Struct<{
    role: Enum<"text" | "inverse" | "muted" | "disabled">;
    mode: Enum<"light" | "dark">;
    by: Enum<"value" | "rule">;
    l?: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2>;
  }>[];
}

/**
 * A signal scheme: the 16 signal classes, the same for all modules, each with a color, a group
 * and an icon of the frame's icon set. The signal text and the signal surface are computed by rule.
 */
@ns("colors")
export class SignalScheme extends Scheme {
  classes!: Struct<{
    key: string; icon: string;
    group: Enum<"green" | "blue" | "yellow" | "red" | "violet" | "teal" | "grey">;
    l: Decimal<6,5>; c: Decimal<6,5>; h: Decimal<5,2>;
    darkLock: boolean;
    darkL?: Decimal<6,5>; darkC?: Decimal<6,5>; darkH?: Decimal<5,2>;
  }>[];
  /** Dark signal color: L = L + add, kept within min and max, C = cf · C, h stays. */
  darkRule!: Struct<{ add: Decimal<6,5>; min: Decimal<6,5>; max: Decimal<6,5>; cf: Decimal<6,5> }>;
  /** Share of the signal color in the signal surface, mixed in linear light. */
  surfaceLight!: Decimal<3,2>;
  surfaceDark!: Decimal<3,2>;
}

/**
 * The logo of a base scheme, a part of it: at most one per scheme, taking the rights of its
 * scheme. Allowed are PNG and SVG that passes the module's check, at most 256 KiB: the module's
 * hook `validate` checks media type, size and content when a logo is created, linked to a scheme
 * or its content is written; the type itself names no media type. Built-in schemes carry no logo.
 */
@ns("colors")
@hasContent()
export class Logo {
  @partOf @inheritsRights scheme!: Ref<BaseScheme, "logo", "0..1">;
}

/**
 * The tenant's choice: one object in the room `colors`. `colorScheme` (inherited) is the tenant's
 * default base scheme.
 */
@ns("colors")
export class Config extends ModuleConfig {
  /** Alternatives people may choose. */
  allowed!: Ref<BaseScheme, "allowedIn">[];
  /** The tenant's signal scheme. */
  signal!: Ref<SignalScheme, "signalOf">;
  /** The base scheme used when a person asks for high contrast. */
  contrastScheme?: Ref<BaseScheme, "contrastOf">;
}

/** A person's choice, in the person's own room (`PUT /v1/settings/colors`). */
@ns("colors")
export class Settings extends PersonSettings {
  /** The default scheme of the tenant or one of the allowed alternatives. The choice does not keep the
   * scheme from being deleted: it ends with it. */
  @weak scheme?: Ref<BaseScheme, "chosenBy">;
  /** Absent means "system": follow the device. */
  mode?: Enum<"system" | "light" | "dark">;
  /** Absent means false. */
  highContrast?: boolean;
}
