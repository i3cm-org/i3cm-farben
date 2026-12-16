// The fields the component adds around the values of the library: a ResolvedScheme from the
// values of a snapshot, and the short answer to a call with an etag that still holds.
import type { ResolvedScheme, ResolveResult, ResolveUnchanged } from "../../i3cm/ui/resolved";
import standard from "./generated/resolve-standard-signal";

export const scheme = {
  ...standard,
  etag: "e1",
  base: { ...standard.base, id: "o1", version: 3 },
  signal: { ...standard.signal, id: "o2", version: 1 },
  mode: "system",
  logo: null,
} satisfies ResolvedScheme;

export const withLogo = { ...scheme, mode: "dark", logo: { id: "o3", version: 2 } } satisfies ResolvedScheme;

export const unchanged = { etag: "e1", unchanged: true } satisfies ResolveUnchanged;

// the caller tells the two answers apart by `unchanged`
export function values(r: ResolveResult): ResolvedScheme | undefined {
  return "unchanged" in r ? undefined : r;
}
export const both: ResolveResult[] = [scheme, unchanged];
