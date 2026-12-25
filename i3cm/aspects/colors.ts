import { aspect } from "@i3cm/lib";

/** What every scheme shows: its names, its edition and where it came from. A copy names its source at the
 * kernel's `clonedFrom`, one made before 0.16.0 at `origin`; no scheme has both. */
const schemeAttributes = { key: "key", family: "family", title: "title", edition: "edition", builtin: "builtin", clonedFrom: "clonedFrom.key", origin: "origin.key" };

/**
 * The schemes, built-in ones and custom ones apart (grouped by `builtin`), for the object tree and the
 * file system agents use. A base scheme shows its logo as a sub node; the logo is its file.
 */
export const schemes = aspect("schemes", {
  entry: { type: "colors:Scheme", groupBy: ["builtin"] },
  nodes: {
    "colors:BaseScheme": {
      attributes: { ...schemeAttributes, length: "length" },
      subNodes: { logo: { path: "logo" } },
    },
    "colors:SignalScheme": {
      attributes: schemeAttributes,
    },
    "colors:Logo": {
      attributes: { file: "_content.filename", mediaType: "_content.mediaType", size: "_content.size" },
      files: { "{_content.filename}": "_content" },
    },
  },
});
