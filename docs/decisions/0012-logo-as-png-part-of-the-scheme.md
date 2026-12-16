# 0012 — A logo is part of a base scheme and is a PNG image

- Status: proposed; item 2 superseded by [0019](0019-logos-may-also-be-checked-svg.md)
- Date: 2026-12-06

## Context

A tenant wants its logo to appear with its colors. Images uploaded by users can carry active content; SVG files can contain scripts that run when the file is opened directly.

## Decision

1. A logo is an object that is part of a base scheme, at most one per scheme, and takes its rights from the scheme.
2. Only PNG up to 256 KiB is accepted.
3. The user interface shows a logo only as an image.
4. The logo shown is the logo of the effective base scheme; if it has none, the logo of the tenant's default scheme.

## Alternatives considered

- **SVG logos:** a script in an SVG would run in the application's origin when the file is opened directly, with the rights of the viewer.

## Consequences

Logos are safe to show to everyone. Vector logos must be converted to PNG. Built-in schemes carry no logo.
