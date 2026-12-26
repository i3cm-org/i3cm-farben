// The fields the component adds around the values of the library: a ResolvedScheme from the
// values of a snapshot, and the short answer to a call with an etag that still holds.
import type {
  CheckResult,
  CloneResult,
  PreviewResult,
  ResolvedScheme,
  ResolveResult,
  ResolveUnchanged,
  SettingsState,
} from "../../i3cm/ui/resolved";
import signalCheck from "./generated/check-signal-standard";
import standard from "./generated/resolve-standard-signal";

export const scheme = {
  ...standard,
  etag: "e1",
  base: { ...standard.base, id: "o1", version: 3 },
  signal: { ...standard.signal, id: "o2", version: 1 },
  mode: "system",
  logo: null,
  settings: { state: "none" },
} satisfies ResolvedScheme;

export const withLogo = { ...scheme, mode: "dark", logo: { id: "o3", version: 2 } } satisfies ResolvedScheme;

// the three states of the settings; `function` only where the kernel refused them
export const withSettings = { ...scheme, settings: { state: "read" } } satisfies ResolvedScheme;
export const refused = {
  ...scheme,
  settings: { state: "refused", function: "person-settings" },
} satisfies ResolvedScheme;
export function refusedIn(s: SettingsState): string | undefined {
  return s.state === "refused" ? s.function : undefined;
}

export const unchanged = { etag: "e1", unchanged: true } satisfies ResolveUnchanged;

// the caller tells the two answers apart by `unchanged`
export function values(r: ResolveResult): ResolvedScheme | undefined {
  return "unchanged" in r ? undefined : r;
}
export const both: ResolveResult[] = [scheme, unchanged];

// check of a stored signal scheme: the checked object and the base scheme it was checked on
export const checked = {
  scheme: "o2",
  version: 1,
  link: "#a=_id&n=o:o2",
  base: { id: "o1", version: 3 },
  ...signalCheck,
} satisfies CheckResult;

// preview of a signal scheme: the values and the findings, without the checked object
export const preview = {
  resolve: standard,
  check: { base: { id: "o1", version: 3 }, ...signalCheck },
} satisfies PreviewResult;

export const copy = { id: "o4", key: "standard-copy-2", link: "#a=_id&n=o:o4" } satisfies CloneResult;

// a copy its maker cannot read, without a logo they cannot read either
export const copyInPart = {
  id: "o4",
  link: "#a=_id&n=o:o4",
  omitted: { unreadable: 1, deletedLinks: [], noClone: [] },
} satisfies CloneResult;
