/**
 * Shapes of the results of the operations `resolve`, `check`, `preview` and `clone` of the colors
 * module.
 *
 * Pure types without imports: the frame and other modules can import them. Values are computed
 * on the server; the browser only applies them. See docs/developer/operations.md.
 *
 * Some names are short and general (Mode, View, Level, Hex); import the file as a namespace to
 * keep them apart from your own: `import type * as colors from ".../resolved"`.
 */

/** A color as "#rrggbb", lower case. */
export type Hex = string;
/** A mode of the values: every result carries both. */
export type Mode = "light" | "dark";
/** A person's setting of the mode; "system" follows the device. */
export type ModeSetting = "system" | Mode;
export type View = "normal" | "deut" | "prot" | "trit";
export type DeficiencyView = "deut" | "prot" | "trit";
export type Level = "violation" | "warning" | "note";

export type TextChoice = "text" | "inverse" | "black" | "white";
export type ShadeName =
  | "muchLighter" | "lighter" | "slightlyLighter"
  | "slightlyDarker" | "darker" | "muchDarker";
export type RoleName =
  | "surface" | "selected" | "header" | "hover" | "pressed"
  | "border" | "text" | "rowHover" | "focus";
/** The roles that carry text. */
export type FilledRole = "surface" | "selected" | "header" | "hover" | "pressed" | "rowHover";
/** The roles on which muted text may apply. */
export type MutedRole = "surface" | "selected" | "header" | "rowHover";

// ------------------------------------------------------------------ resolve

export interface ResolvedText {
  text: Hex;
  inverse: Hex;
  muted: Hex;
  disabled: Hex;
  black: Hex;
  white: Hex;
  /** the rules that found no value, in the order muted, disabled; [] when both held */
  ruleFailed: ("muted" | "disabled")[];
}

export interface ResolvedColor {
  /** the number, 0 … length − 1 */
  n: number;
  /** L, C, h of the base color of this mode as shown (after limiting and clipping) */
  oklch: [number, number, number];
  base: Hex;
  shades: Record<ShadeName, Hex>;
  roles: Record<RoleName, Hex>;
  /** the text color that applies on each filled role */
  on: Record<FilledRole, TextChoice>;
  mutedOn: Record<MutedRole, boolean>;
}

export interface ResolvedSignal {
  /** one of the 16 class keys */
  key: string;
  icon: string;
  color: Hex;
  text: Hex;
  surface: Hex;
  /** false: the search for the signal text found no candidate; `text` is the last one tried */
  textFound: boolean;
}

/** The text on a step of the red–yellow–green scale: the mode's `text.black` or `text.white`. */
export type ScaleText = "black" | "white";

/**
 * One step of the red–yellow–green scale. Use it on paper or on its own `surface` only, never on
 * a module's header or surfaces.
 */
export interface ResolvedScaleStep {
  /** bar, dot, border, filled cell */
  color: Hex;
  /** the text on `color`: the mode's `text.black` or `text.white` */
  on: ScaleText;
  /** tinted cell; the mode's `text.text` stands on it */
  surface: Hex;
}

export interface ResolvedMode {
  paper: Hex;
  text: ResolvedText;
  /** `length` entries, in the order of the numbers */
  colors: ResolvedColor[];
  /** 16 entries; [] when no signal scheme is resolved */
  signals: ResolvedSignal[];
  /** 5 entries, step 0 (red, bad, empty) to 4 (green, good, full); [] without a signal scheme */
  scale: ResolvedScaleStep[];
}

/** A color whose chroma was reduced by more than 0.002 to fit into sRGB. */
export interface ClipEntry {
  /**
   * for display, e.g. "0 light muchLighter", "paper light", "text dark muted", "new dark signal",
   * "scale light 2"
   */
  where: string;
  cTarget: number;
  cActual: number;
}

/** The computed values of a base scheme and, optionally, a signal scheme. */
export interface ResolvedValues {
  calc: number;
  base: { key: string; title: string; length: number };
  /** absent when no signal scheme is resolved */
  signal?: { key: string; title: string };
  light: ResolvedMode;
  dark: ResolvedMode;
  /** in the order of computation; may be [] */
  clipped: ClipEntry[];
}

/**
 * Whether the person's stored settings went into a result of `resolve`:
 * - `read`: they were read and count;
 * - `none`: there are none: the person never stored any, the caller is no person or runs outside a
 *   request of one, or the call said `person: false`;
 * - `refused`: the kernel refused the person their own settings, in the host function `function`; the
 *   result is the tenant's default, not the person's choice.
 */
export type SettingsState =
  | { state: "read" }
  | { state: "none" }
  | { state: "refused"; function: "person-settings" | "get" };

/** What the operation `resolve` answers: the values, with ids, versions, etag, mode, logo and settings. */
export interface ResolvedScheme extends ResolvedValues {
  etag: string;
  base: { id: string; version: number; key: string; title: string; length: number };
  signal: { id: string; version: number; key: string; title: string };
  /** the person's setting, "system" without one; the frame decides the effective mode */
  mode: ModeSetting;
  /** null without a logo or without the right to read it */
  logo: { id: string; version: number } | null;
  /** whether the person's stored settings count in this result */
  settings: SettingsState;
}

/** The answer to a call with an `etag` that still holds. */
export interface ResolveUnchanged {
  etag: string;
  unchanged: true;
}

export type ResolveResult = ResolvedScheme | ResolveUnchanged;

// ------------------------------------------------------------------ check

/**
 * The checks of a base scheme (14) and of a signal scheme with its scale (9). A new check is a new
 * name here: code that switches over the names needs a default branch.
 */
export type CheckName =
  | "border.contrast" | "clip.base" | "clip.shade" | "clip.text" | "cvd.start"
  | "neighbor.step" | "start.distance" | "start.near" | "start.same"
  | "surface.paper" | "surface.selected" | "text.contrast" | "text.disabled" | "text.muted"
  | "clip.signal" | "signal.color" | "signal.cvd" | "signal.distance" | "signal.text"
  | "clip.scale" | "scale.color" | "scale.order" | "scale.step";

export interface Finding {
  check: CheckName;
  level: Level;
  /** absent for start.same and start.near */
  mode?: Mode;
  /** "normal" where the check has no view */
  view: View;
  /** the place, e.g. "7 hover", "files(22)/mail(23)", "ok text/surface", "scale 4 color/paper" */
  where: string;
  /** rounded to the output decimals of the check */
  value: number;
  /** absent where no threshold applies (scale.order, rule failures) */
  limit?: number;
  /** text.contrast on a filled role: the text color that applies */
  text?: TextChoice;
}

export interface CheckSummary {
  violation: number;
  warning: number;
  note: number;
  /** the worst value per mode and view in which the check measures; none for scale.order */
  worst?: { mode?: Mode; view: View; value: number }[];
  /** findings counted here but not listed (start-number checks, more than 100 findings) */
  omitted?: number;
}

export interface NeighborSteps {
  mean: number;
  max: number;
  /** the two numbers of the largest step */
  at: [number, number];
}

/** The five steps of the red–yellow–green scale, step 0 (red) to 4 (green). */
export type ScaleColors = [Hex, Hex, Hex, Hex, Hex];

/** A stored object at a version. */
export interface SchemeRef {
  id: string;
  version: number;
}

export interface CheckResult {
  /** id of the checked object; absent in preview */
  scheme?: string;
  /** absent in preview */
  version?: number;
  /** link to the checked scheme; absent in preview */
  link?: string;
  /**
   * signal schemes only: the base scheme whose paper the signal scheme was checked on, the one
   * named in `base` or else the tenant's default; also in preview
   */
  base?: SchemeRef;
  calc: number;
  findings: Finding[];
  /** one entry per check that ran, also without findings */
  summary: Partial<Record<CheckName, CheckSummary>>;
  /** the colors in the deficiency views, per mode: base colors or signal colors */
  views: Record<Mode, Record<DeficiencyView, Hex[]>>;
  /**
   * signal schemes only: the five steps of the red–yellow–green scale (step 0 to 4) as seen
   * under color vision deficiencies, per mode, the colors `scale.step` and `scale.order` measure;
   * the normal view is `scale[i].color` of `resolve`
   */
  scaleViews?: Record<Mode, Record<DeficiencyView, ScaleColors>>;
  /** base schemes only */
  neighbor?: Record<Mode, Record<View, NeighborSteps>>;
  /** only when modules were passed */
  modulesWithoutStart?: number;
  /** only with more than six modules */
  remark?: string;
  /** only when something was skipped; then the start-number checks are missing in summary */
  skipped?: "modules"[];
}

// ------------------------------------------------------------------ preview and clone

/**
 * What `preview` answers for a definition that is not saved: its values as the logic library
 * computes them (a signal scheme on the paper of the base scheme it was checked on) and its
 * findings, without `scheme`, `version` and `link`.
 */
export interface PreviewResult {
  resolve: ResolvedValues;
  check: CheckResult;
}

/** What `clone` answers: the copy, its key (with a running number where the plain one was taken) and a link to it. */
export interface CloneResult {
  id: string;
  /** Missing only when the key was generated and the caller may not read the copy. */
  key?: string;
  link: string;
  /** What the kernel left out of the copy; missing when that is nothing. */
  omitted?: CloneOmitted;
}

/** The kernel's account of what a clone did not take over. */
export interface CloneOmitted {
  /** Types, parts (the logo) and link targets the caller cannot read. */
  unreadable: number;
  /** Ends whose target is deleted. */
  deletedLinks: string[];
  /** Types their module keeps out of clones. */
  noClone: string[];
}
