// Falsified copies of the snapshots: each literal has exactly one error, and the line after each
// `@ts-expect-error` is where tsc reports it. An unused `@ts-expect-error` is itself an error, so
// `tsc --noEmit` passes only if every falsified copy is rejected.
import type {
  CheckResult,
  CloneResult,
  PreviewResult,
  ResolvedScheme,
  ResolvedValues,
  ResolveUnchanged,
  SettingsState,
} from "../../i3cm/ui/resolved";
import contrast from "./generated/check-base-contrast";
import signal from "./generated/check-signal-standard";
import standard from "./generated/resolve-standard-signal";

// a finding without its view
export const findingWithoutView = {
  ...contrast,
  findings: [
    // @ts-expect-error `view` is required
    { check: "text.contrast", level: "violation", mode: "light", where: "7 hover", value: 4.4, limit: 4.5 },
  ],
} satisfies CheckResult;

// a level that does not exist
export const unknownLevel = {
  ...contrast,
  findings: [
    // @ts-expect-error `level` is violation, warning or note
    { check: "text.contrast", level: "error", mode: "light", view: "normal", where: "7 hover", value: 4.4 },
  ],
} satisfies CheckResult;

// a check that does not exist
export const unknownCheck = {
  ...contrast,
  findings: [
    // @ts-expect-error `check` is one of the check names
    { check: "clip.paper", level: "warning", mode: "light", view: "normal", where: "paper light", value: 0.3 },
  ],
} satisfies CheckResult;

// a step around the wheel without the numbers where it occurs
export const neighborWithoutAt = {
  ...contrast,
  neighbor: {
    ...contrast.neighbor,
    light: {
      ...contrast.neighbor.light,
      // @ts-expect-error `at` is required
      normal: { mean: 4.5, max: 9.0 },
    },
  },
} satisfies CheckResult;

// an unknown key next to summary
export const unknownKey = {
  ...contrast,
  // @ts-expect-error no such field
  summaries: {},
} satisfies CheckResult;

// oklch with two numbers
export const oklchOfTwo = {
  ...standard,
  light: {
    ...standard.light,
    colors: [
      {
        ...standard.light.colors[0],
        // @ts-expect-error oklch is L, C and h
        oklch: [0.67176, 0.15],
      },
    ],
  },
} satisfies ResolvedValues;

// a rule that cannot fail
export const ruleFailedText = {
  ...standard,
  dark: {
    ...standard.dark,
    text: {
      ...standard.dark.text,
      // @ts-expect-error only muted and disabled have a rule
      ruleFailed: ["text"],
    },
  },
} satisfies ResolvedValues;

// a step of the scale with a text color other than black or white
export const scaleOnText = {
  ...standard,
  light: {
    ...standard.light,
    scale: [
      {
        ...standard.light.scale[0],
        // @ts-expect-error `on` is black or white
        on: "text",
      },
    ],
  },
} satisfies ResolvedValues;

// a mode without the scale
const { scale: _scale, ...lightWithoutScale } = standard.light;
export const modeWithoutScale = {
  ...standard,
  // @ts-expect-error `scale` is required in every mode
  light: lightWithoutScale,
} satisfies ResolvedValues;

// the answer of the operation without its etag (a missing field is reported at `satisfies`)
export const schemeWithoutEtag = {
  ...standard,
  base: { ...standard.base, id: "o1", version: 3 },
  signal: { ...standard.signal, id: "o2", version: 1 },
  mode: "system",
  logo: null,
  settings: { state: "none" },
  // @ts-expect-error `etag` is required
} satisfies ResolvedScheme;

// the answer of the operation without the state of the settings
export const schemeWithoutSettings = {
  ...standard,
  etag: "e1",
  base: { ...standard.base, id: "o1", version: 3 },
  signal: { ...standard.signal, id: "o2", version: 1 },
  mode: "system",
  logo: null,
  // @ts-expect-error `settings` is required
} satisfies ResolvedScheme;

// refused settings name the host function
// @ts-expect-error `function` is required with "refused"
export const refusedWithoutFunction = { state: "refused" } satisfies SettingsState;

// "unchanged" is always true
// @ts-expect-error `unchanged` is the literal true
export const changedUnchanged = { etag: "e1", unchanged: false } satisfies ResolveUnchanged;

// the scale in a deficiency view with four colors instead of five
export const scaleViewsWithFourColors = {
  ...signal,
  scaleViews: {
    ...signal.scaleViews,
    light: {
      ...signal.scaleViews.light,
      // @ts-expect-error five colors per mode and view, one per step
      deut: ["#5c5100", "#695d00", "#776903", "#84760f"],
    },
  },
} satisfies CheckResult;

// the base scheme of a signal check without its version
export const baseWithoutVersion = {
  ...signal,
  // @ts-expect-error `version` is required
  base: { id: "o1" },
} satisfies CheckResult;

// a preview without its findings
// @ts-expect-error `check` is required
export const previewWithoutCheck = { resolve: standard } satisfies PreviewResult;

// a copy without its link
// @ts-expect-error `link` is required
export const copyWithoutLink = { id: "o4", key: "standard-copy" } satisfies CloneResult;
