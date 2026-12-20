# Architecture decisions

Decisions that shape the module, in the format of MADR (Markdown Architectural Decision
Records). Each record states its context, the decision, the alternatives considered and the
consequences. A record is never rewritten in substance: a later decision supersedes it and the
old record points to its successor. *Proposed* records are still under review.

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
| [0010](0010-choice-per-tenant-and-person.md) | The tenant chooses defaults and alternatives; each person chooses within them | accepted |
| [0011](0011-rights-and-reading-on-behalf.md) | Three profiles; resolved colors are readable for every account of the tenant | proposed |
| [0012](0012-logo-as-png-part-of-the-scheme.md) | A logo is part of a base scheme and is a PNG image | proposed; item 2 superseded by [0019](0019-logos-may-also-be-checked-svg.md) |
| [0013](0013-built-in-schemes.md) | Six base schemes and one signal scheme are built in | accepted |
| [0014](0014-one-base-scheme-per-frame.md) | The whole frame carries one base scheme; modules differ by start number | proposed |
| [0015](0015-selection-by-shade-rule.md) | The selection color comes from a shade rule, not from mixing | accepted |
| [0016](0016-fixed-thresholds.md) | Check thresholds are fixed values of the module | proposed |
| [0017](0017-icon-colors-only-through-variables.md) | Icons use colors only through the scheme's variables | accepted |
| [0018](0018-families-and-editions.md) | Built-in schemes form families of editions | proposed |
| [0019](0019-logos-may-also-be-checked-svg.md) | A logo may also be an SVG image that passes a check | accepted |
| [0020](0020-red-yellow-green-scale.md) | A red–yellow–green scale of five steps with a fixed lightness ramp | accepted |
| [0021](0021-second-edition-of-signal-standard.md) | The second edition of `signal-standard` notates the displayed chroma; signal colors stay the same | accepted |
| [0022](0022-xml-reader-for-the-svg-check.md) | The SVG logo check reads XML with roxmltree, without DTD support | accepted |
| [0023](0023-pinned-wit-file-and-fake-host.md) | The component builds against a pinned copy of the kernel's WIT and is tested against a fake host | accepted |

Records with open points list them under *Open questions*. A record that was completed after its date carries an *Updated* line naming what was added.

Decided on 2026-12-07 and entered in the records above: all built-in base schemes have 24 colors and `rubric` is shipped ([0013](0013-built-in-schemes.md)); the start number is a place on the wheel, the recommended sets and the start numbers of the mandatory modules ([0003](0003-wheel-by-similarity-and-start-numbers.md)); hover and pressed move away from the header text, row hover and focus ([0004](0004-fixed-roles-from-six-shade-rules.md)); paper and neutral text colors belong to the base scheme ([0005](0005-text-color-by-rule-with-black-and-white.md)); adopted colors are notated in OKLCH ([0002](0002-oklch-notation-srgb-derived.md)). Still open: the threshold and a minimum lightness for signal colors ([0007](0007-signal-scheme-with-two-values-and-icons.md)).
