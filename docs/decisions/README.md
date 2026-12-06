# Architecture decisions

Decisions that shape the module, in the format of MADR (Markdown Architectural Decision
Records). Each record states its context, the decision, the alternatives considered and the
consequences. A record is never rewritten in substance: a later decision supersedes it and the
old record points to its successor. No decision is implemented yet: the module is planned. *Proposed* records are part of the design under review.

New records start from [the template](0000-template.md).

| Record | Decision | Status |
|---|---|---|
| [0001](0001-color-schemes-are-objects.md) | Color schemes are objects; built-in schemes are read-only and are cloned | accepted |
| [0002](0002-oklch-notation-srgb-derived.md) | Colors are notated in OKLCH; sRGB is derived and clipping is reported | accepted |
| [0003](0003-wheel-by-similarity-and-start-numbers.md) | A base scheme is a color wheel ordered by similarity; modules differ by start number | accepted |
| [0004](0004-fixed-roles-from-six-shade-rules.md) | Fixed roles are built from six shade rules | accepted |
| [0005](0005-text-color-by-rule-with-black-and-white.md) | Text colors follow a rule; pure black and white are the fallback | accepted |
| [0006](0006-dark-derived-by-rule-with-lock.md) | Dark mode is derived by rule, with a lock per color | accepted |
| [0007](0007-signal-scheme-with-two-values-and-icons.md) | A signal scheme has 16 classes with two values each and an icon | accepted |
| [0008](0008-checks-are-live-views.md) | Checks are live views and never block saving | proposed |
| [0009](0009-colors-computed-on-the-server.md) | Colors are computed on the server in WebAssembly; the frame only applies them | proposed |
