# 0019 — A logo may also be an SVG image that passes a check

- Status: accepted
- Date: 2026-12-16
- Supersedes: item 2 of [0012](0012-logo-as-png-part-of-the-scheme.md)
- Updated: 2026-12-20, a logo names the scheme's colors as icons do: a `<style>` may be
  exactly `:root { <name>: <color>; … }` with the 77 color names of the scheme, and color
  attributes and `style` may use them as `var(<name>)` or `var(<name>, <color>)`; values are
  colors only, never references. Any other custom property or `var()` is refused; see the
  [SVG check](../developer/types.md#svg-check)

## Context

[0012](0012-logo-as-png-part-of-the-scheme.md) allowed only PNG logos, because a script in an SVG
would run in the application's origin with the viewer's session when the stored file is opened
directly, and every holder of `colors:designer` may upload a logo. Many organizations keep their
logo as a vector file; converting it to PNG loses sharpness and its colors cannot follow the
scheme.

## Decision

1. A logo is a PNG image or an SVG image, at most 256 KiB either way. Media type and content
   must match.
2. An SVG logo is checked on upload against a list of what is allowed; anything not on the list
   is refused (`colors.logo_svg`). Refused are, among others: a DOCTYPE and entity declarations,
   processing instructions, elements outside a fixed list of drawing elements (so `script`,
   `foreignObject`, `a`, `image`, filters and animations), attributes starting with `on`,
   attributes in foreign namespaces, references other than to an element of the same file
   (`#id`, `url(#id)`), CSS escapes, `@` rules in `<style>`, functions outside a fixed list, and
   documents beyond fixed limits of size, depth and `use` references.
3. Two further lines stand behind the check: the kernel serves stored content with `nosniff` and
   a sandbox policy, and the user interface shows a logo only as an image (`<img>`), never inline
   or in a frame.
4. Items 1, 3 and 4 of [0012](0012-logo-as-png-part-of-the-scheme.md) stand.

## Alternatives considered

- **PNG only (0012):** safe, but vector logos must be converted and lose sharpness.
- **SVG with a deny list (remove `script` and event attributes):** every new way to run code or
  load content would pass until it is added to the list.

## Consequences

Vector logos can be used as they are and may name the scheme's colors as icons do. The check is a
pure function of the module with its own tests; until it and the upload hook are built, the type
does not restrict the content of a logo.
