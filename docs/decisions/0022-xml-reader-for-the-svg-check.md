# 0022 — The SVG logo check reads XML with roxmltree, without DTD support

- Status: accepted
- Date: 2026-12-20

## Context

The SVG check of a logo ([0019](0019-logos-may-also-be-checked-svg.md)) is a security boundary:
whatever it lets through is stored and shown to other people. It needs an XML reader that

- is pure Rust and builds for the component target `wasm32-wasip2`, with no host calls;
- never expands an entity declared in the document and never loads anything (no external
  entities, no entity expansion attacks such as "billion laughs");
- resolves namespaces, so the check can compare expanded names (namespace and local name)
  instead of prefixes;
- refuses what is not well-formed instead of guessing;
- is small, maintained and has little or no unsafe code, since every line of the reader is part
  of the boundary.

## Decision

1. The check uses the crate `roxmltree`, at least 0.21.2 (the version is pinned in `Cargo.lock`),
   with default features off except `std` and `positions` (byte ranges of nodes, to find CDATA
   sections in text). It is a read-only tree parser with `#![forbid(unsafe_code)]`; its only dependency
   is `memchr`, which the workspace already uses.
2. DTD support stays off (`allow_dtd: false`, the crate's default). Any DOCTYPE, even an empty
   one, is a parse error, which the check reports as `doctype`. Without a DTD the reader expands
   only the five predefined entities and character references; an undeclared entity is a parse
   error (`syntax`).
3. The check decodes UTF-8 itself (one BOM allowed, a second refused) and reads the XML
   declaration itself, strictly (`version="1.0"`, optionally `encoding` UTF-8 and `standalone`,
   in this order, nothing else), because the reader works on a string, skips a BOM of its own
   and does not check the declared encoding or the version.
4. Every error of the reader is a refusal (`syntax` or `doctype`), never a pass.
5. The reader compares each attribute of an element with the others, and each namespace
   declaration with those in scope. Before it runs, the check counts on the text, in one linear
   pass, at most 200 attributes per element and 100 namespace declarations per document.

## Alternatives considered

- **`quick-xml` (streaming reader with namespace support):** well maintained and fast, and a
  stream would let the check stop early. But it checks less of well-formedness on its own
  (several roots, text outside the root, name characters), so the check would have to rebuild
  those rules; and the reference graph needs the whole document anyway. Size and limits keep the
  tree small (at most 256 KiB input).
- **`xml-rs`:** streaming and pure Rust, but slower and with a larger surface; it also handles
  DTDs, which the check does not want at all.
- **A hand-written reader:** least code to trust in theory, but new code at a security boundary;
  a widely used parser with a strict reading of XML is the safer base.

## Consequences

- The check builds into the module's WebAssembly component like the rest of the logic crate.
- Updates of `roxmltree` change the boundary and are reviewed like changes to the check itself;
  `Cargo.lock` pins the version.
- A document is parsed completely before the allow list is applied; the size limit (256 KiB)
  bounds the time and memory this takes, together with the limits counted on the text before
  parsing. From 0.21.2 on the reader parses deep nesting without recursion (earlier versions
  overflow the stack on it), so nesting depth does not matter to it; the check refuses more
  than 64 levels afterwards. The version requirement in `Cargo.toml` is therefore 0.21.2.
