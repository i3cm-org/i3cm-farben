# Texts of the colors module (English). Keys:
#   colors-<Type>-name, -description         types (variables: the attributes)
#   colors-<Type>-<attribute>-<value>        values of enumerations
#   colors-schemes--…                        the view `schemes` (labels, names of nodes)
#   colors-page-<page>                       page titles
#   scheme-<family>-title, -summary          built-in schemes
#   signal-<class>, signal-<class>-meaning   signal classes
#   check-<check>                            checks, with "." written as "-" (check-text-contrast)
#   check-<check>-hint                       how to fix a finding of the check, where only one way exists
#   error-<error>, error-<error>-hint        errors colors.<error>, with "_" written as "-"
# German texts address the reader with "du", as the frame and the kernel do.

colors-module-title = Colors

## Types

colors-Scheme-name = { $title }
colors-Scheme-description = Color scheme
colors-Scheme-colorModel-oklch = OKLCH
colors-Scheme-derivation-srgb = sRGB
colors-BaseScheme-name = { $title }
colors-BaseScheme-description = Base scheme: a color wheel, shade rules, paper and text colors
colors-SignalScheme-name = { $title }
colors-SignalScheme-description = Signal scheme: the 16 signal classes with color and icon
colors-Logo-name = Logo
colors-Logo-description = Logo of a base scheme
colors-Config-name = Color schemes of the tenant
colors-Config-description = Default scheme, allowed alternatives, signal scheme and contrast scheme of the tenant
colors-Settings-name = Color settings
colors-Settings-description = A person's scheme, mode and high contrast
colors-Settings-mode-system = Follow device
colors-Settings-mode-light = Light
colors-Settings-mode-dark = Dark

## View

colors-schemes--label-_name = Color schemes
colors-schemes--colors-BaseScheme-name = { $title }
    .fallback = { $title } ({ $key })
colors-schemes--colors-SignalScheme-name = { $title }
    .fallback = { $title } ({ $key })
colors-schemes--label-key = Key
colors-schemes--label-family = Family
colors-schemes--label-title = Title
colors-schemes--label-edition = Edition
colors-schemes--label-builtin = Built in
colors-schemes--label-length = Number of colors
colors-schemes--label-origin = Cloned from
colors-schemes--label-logo = Logo
colors-schemes--label-file = File
colors-schemes--label-mediaType = Media type
colors-schemes--label-size = Size

## Pages

colors-page-main = Color schemes
colors-page-choice = My colors
colors-page-tenant = Color schemes of the tenant

## Built-in schemes

scheme-standard-title = Standard
scheme-standard-summary = Strong, clear colors; lightness runs as a wave around the wheel. The default.
scheme-office-title = Office
scheme-office-summary = Muted colors with little chroma and calm surfaces.
scheme-contrast-title = Contrast
scheme-contrast-summary = Largest lightness differences around the wheel, for low vision and bright surroundings.
scheme-duet-title = Duet
scheme-duet-summary = Warm hues on one side of the wheel, cool hues on the other, closed as a wheel.
scheme-vivid-title = Vivid
scheme-vivid-summary = Strong working colors whose full tones carry light text at 4.5:1.
scheme-rubric-title = Rubric
scheme-rubric-summary = Deep, muted print tones; calm and serious.
scheme-signal-standard-title = Signal Standard
scheme-signal-standard-summary = The 16 signal classes, each with its own icon.

## Signal classes

signal-ok = OK
signal-ok-meaning = Succeeded, check passed
signal-done = Done
signal-done-meaning = Finished, nothing left open
signal-approved = Approved
signal-approved-meaning = Approved by a person
signal-info = Info
signal-info-meaning = Neutral information, nothing to do
signal-new = New
signal-new-meaning = New or unread: added since you last looked
signal-progress = In progress
signal-progress-meaning = Running, the result follows
signal-warning = Warning
signal-warning-meaning = Something may go wrong; action recommended
signal-hint = Notice
signal-hint-meaning = Worth attention, not an error
signal-overdue = Overdue
signal-overdue-meaning = A deadline has passed
signal-error = Error
signal-error-meaning = Failed; action needed
signal-critical = Critical
signal-critical-meaning = Danger to data or security; act now
signal-rejected = Rejected
signal-rejected-meaning = Turned down, not pursued further
signal-draft = Draft
signal-draft-meaning = Not valid yet, can be changed
signal-waiting = Waiting
signal-waiting-meaning = Waiting for something or someone
signal-locked = Locked
signal-locked-meaning = Frozen or locked; cannot be changed
signal-neutral = Neutral
signal-neutral-meaning = No particular state, or archived

## Checks

check-text-contrast = Text contrast
check-text-muted = Muted text
check-text-disabled = Disabled text
check-surface-paper = Surface against paper
check-surface-selected = Selection against surface
check-border-contrast = Border and focus contrast
check-neighbor-step = Steps between neighboring colors
check-start-same = Same start number
check-start-near = Start numbers close together
check-start-distance = Distance between module colors
check-cvd-start = Module colors under color vision deficiencies
check-clip-base = Clipped base color
check-clip-shade = Clipped shade
check-clip-text = Clipped paper or text color
check-clip-signal = Clipped signal color
check-signal-color = Signal color against paper
check-signal-text = Signal text contrast
check-signal-distance = Distance between signal colors
check-signal-cvd = Signal colors under color vision deficiencies
check-clip-scale = Clipped step of the red–yellow–green scale
check-scale-color = Red–yellow–green scale against paper and its own surface
check-scale-color-hint = Only the paper of the base scheme can fix this: make it lighter in light mode or darker in dark mode. The signal scheme cannot change the lightness of the red–yellow–green scale.
check-scale-step = Distance between neighboring steps of the red–yellow–green scale
check-scale-order = Lightness order of the red–yellow–green scale

## Errors

error-builtin-readonly = A built-in scheme cannot be changed or deleted, and a custom scheme cannot carry the marks of a built-in one.
error-builtin-readonly-hint = Clone the scheme and change the copy; in a custom scheme leave builtin false, edition 0 and supersedes empty, and keep family equal to key.
error-key = The key or family does not fit the pattern [a-z][a-z0-9-]* with at most 64 characters, or does not match the edition.
error-key-hint = Choose a key of lower-case letters, digits and hyphens that starts with a letter.
error-length = The number of colors is not between 6 and 48, or not equal to the entries of the wheel.
error-length-hint = Use 6 to 48 colors and set the length to their number.
error-value-range = A value lies outside its range.
error-value-range-hint = Correct the value so that it lies within the range of its field.
error-value-enum = A field holds a value that is not allowed.
error-value-enum-hint = Use one of the values the field allows.
error-text-length = A title, description or icon name is too long, or the title is empty.
error-text-length-hint = Shorten the title, the description or the icon name, or give the scheme a title.
error-rules = The shade rules are not exactly muchLighter, lighter, slightlyLighter, slightlyDarker, darker and muchDarker, each once, or a kind does not fit its name.
error-rules-hint = Keep each of the six shade rules once, with the kind its name says.
error-texts = The text colors are incomplete or repeated, or the role "text" or "inverse" is set to follow the rule instead of a fixed value.
error-texts-hint = Give each mode the roles "text", "inverse", "muted" and "disabled" once; only "muted" and "disabled" may follow the rule.
error-lock = A lock is set without the three dark values, or dark values are set without a lock.
error-lock-hint = Set the lock together with all three dark values, or remove both.
error-signal-classes = The signal scheme does not have exactly the 16 signal classes.
error-signal-classes-hint = Keep every class of the scheme you cloned; change colors, groups and icons only.
error-signal-icon-duplicate = Two signal classes have the same icon.
error-signal-icon-duplicate-hint = Give each class its own icon: under color vision deficiencies the icon tells the classes apart.
error-logo-type = The logo is neither a PNG nor an SVG, or its media type does not fit its content.
error-logo-type-hint = Upload a PNG or SVG file with the matching media type.
error-logo-size = The logo is larger than 256 KiB.
error-logo-size-hint = Upload a smaller file.
error-logo-svg = The SVG logo contains something that is not allowed, such as a script, an external reference or an element outside the allowed list.
error-logo-svg-hint = Remove the part the message names, or upload the logo as PNG.
error-in-use = The scheme is still chosen in a configuration and cannot be deleted.
error-in-use-hint = Choose another scheme in that configuration first.
error-config-scheme = The configuration names no base scheme as default, no signal scheme, or a scheme of the wrong kind.
error-config-scheme-hint = Use base schemes as default, alternatives and contrast scheme, and a signal scheme as signal scheme.
error-not-allowed = The chosen scheme is neither the default nor one of the allowed alternatives.
error-not-allowed-hint = Choose the default scheme or one of the allowed alternatives.
error-format = The scheme has a data format newer than this version of the module.
error-format-hint = Update the module to a version that reads this format.
error-too-large = The input is too large.
error-too-large-hint = Send a smaller definition, fewer modules or shorter module names.
error-no-access = The chosen schemes cannot be read.
error-no-access-hint = Ask a tenant administrator for the profile colors:reader.
