# Texts of the colors module (English). Keys:
#   colors-<Type>-name, -description         types (variables: the attributes)
#   colors-<Type>-<attribute>-<value>        values of enumerations
#   colors-schemes--…                        the view `schemes` (labels, names of nodes)
#   colors-page-<page>                       page titles
#   scheme-<family>-title, -summary          built-in schemes
#   signal-<class>, signal-<class>-meaning   signal classes
#   check-<check>                            checks, with "." written as "-" (check-text-contrast)
#   check-<check>-hint                       how to fix a finding of the check, where only one way exists
#   error-<error>, error-<error>-hint        errors colors.<error>, with "_" written as "-"; variables
#                                            $field: the field of the error; $target is not shown in
#                                            a text, the page makes a link of it
#   error-builtin-readonly-delete-hint       the hint of that error for a delete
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
colors-schemes--label-clonedFrom = Cloned from
colors-schemes--label-origin = Cloned from (before 0.16.0)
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

error-builtin-readonly = A built-in scheme cannot be changed or deleted, and a custom scheme cannot carry the marks of a built-in one (field { $field }).
error-builtin-readonly-hint = Clone the scheme and change the copy; in a custom scheme leave builtin false, edition 0 and supersedes empty, and keep family equal to key.
error-builtin-readonly-delete-hint = Built-in schemes stay in the tenant. To stop offering one, take every edition of its family out of the allowed schemes in the configuration of the colors module; if it is the default, the signal or the contrast scheme there, choose another one, and likewise where the configuration of another module names it as colorScheme.
error-key = { $field } does not fit the pattern [a-z][a-z0-9-]* with at most 64 characters, or does not match the edition.
error-key-hint = Choose a key of lower-case letters, digits and hyphens that starts with a letter. A copy without a given key is named after the family of its source; if that is too long, pass a key.
error-length = The number of colors is not between 6 and 48, or not equal to the entries of the wheel.
error-length-hint = Use 6 to 48 colors and set the length to their number.
error-value-range = The value of { $field } lies outside its range.
error-value-range-hint = Correct { $field } so that it lies within the range of the field.
error-value-enum = The field { $field } holds a value that is not allowed.
error-value-enum-hint = Use one of the values { $field } allows.
error-text-length = { $field } is too long, or the title is empty.
error-text-length-hint = Shorten { $field }, or give the scheme a title.
error-rules = The shade rules are not exactly muchLighter, lighter, slightlyLighter, slightlyDarker, darker and muchDarker, each once, or a kind does not fit its name ({ $field }).
error-rules-hint = Keep each of the six shade rules once, with the kind its name says.
error-texts = The text colors are incomplete or repeated, or the role "text" or "inverse" is set to follow the rule instead of a fixed value ({ $field }).
error-texts-hint = Give each mode the roles "text", "inverse", "muted" and "disabled" once; only "muted" and "disabled" may follow the rule.
error-lock = The lock of { $field } is set without the three dark values, or dark values are set without a lock.
error-lock-hint = Set the lock together with all three dark values, or remove both.
error-signal-classes = The signal scheme does not have exactly the 16 signal classes.
error-signal-classes-hint = Keep every class of the scheme you cloned; change colors, groups and icons only.
error-signal-icon-duplicate = Two signal classes have the same icon ({ $field }).
error-signal-icon-duplicate-hint = Give each class its own icon: under color vision deficiencies the icon tells the classes apart.
error-logo-type = The logo is neither a PNG nor an SVG, or its media type does not fit its content.
error-logo-type-hint = Upload a PNG or SVG file with the matching media type.
error-logo-size = The logo is larger than 256 KiB.
error-logo-size-hint = Upload a smaller file.
error-logo-svg = The SVG logo contains something that is not allowed, such as a script, an external reference or an element outside the allowed list.
error-logo-svg-hint = Remove what { $field } names from the logo; with syntax, the file could not be read as SVG: save it again as SVG in UTF-8. Or upload the logo as PNG.
error-in-use = The scheme is still chosen in a configuration ({ $field }) and cannot be deleted.
error-in-use-hint = Choose another scheme for { $field } in the configuration first.
error-kind-fixed = A scheme keeps its kind ({ $field }): a base scheme does not become a signal scheme, nor the other way round, and a scheme that a configuration names as colorScheme stays a base scheme.
error-kind-fixed-hint = Clone a scheme of the kind you need, or create one, and choose that one. If the field is colorScheme, a configuration still names this scheme: choose another scheme there first; in one order, that change comes before the detach. If none names it, the module cannot read what the object would be without its scheme type: link the logo to a scheme of the tenant in the same order, move the object to the room colors, or delete it.
error-config-scheme = A configuration names a scheme of the wrong kind, or lacks a scheme it needs ({ $field }).
error-config-scheme-hint = Use base schemes as default, alternatives and contrast scheme, and a signal scheme as signal scheme. In the configuration of another module, colorScheme names a base scheme or stays empty. If the error names an object, that is the configuration: choose another colorScheme there in the same order.
error-config-room = The configuration of this module comes into being only in the room colors.
error-config-room-hint = Create the configuration in the room colors. If an object of another room is to become the configuration, move it into the room colors first.
error-not-allowed = The chosen scheme is neither the default nor one of the allowed alternatives.
error-not-allowed-hint = Choose the default scheme or one of the allowed alternatives.
error-scheme-unusable = The chosen scheme cannot be used ({ $field }): what is stored in it breaks a rule of the module or cannot be read by this version, so no colors can be computed from it.
error-scheme-unusable-hint = Repair the scheme first, or choose another one. The operation check names what is wrong with it; for a built-in scheme run it on the newest edition. Whoever may not change the scheme asks a tenant administrator.
error-format = The scheme has a data format this version of the module does not read: a newer one, or no valid format.
error-format-hint = A newer format needs a version of the module that reads it; a format below 1 is invalid and has to be corrected in the scheme.
error-definition = The definition, or the stored scheme, cannot be read as a scheme (at { $field }): it is not a JSON object, a field is missing, unknown or has a value of the wrong kind, or the object is a base scheme and a signal scheme at once (type).
error-definition-hint = Check { $field }: a definition is a JSON object with type and the attributes of a base or signal scheme, every required field once, each value of the kind its field takes, and no field the type does not have. A stored object carries one of the two scheme types: detach the other.
error-too-large = The input is too large ({ $field }).
error-too-large-hint = Send a smaller definition, fewer modules or shorter module names.
error-no-access = The color schemes needed here cannot be read.
error-no-access-hint = Ask a tenant administrator for the profile colors:reader. Where the operation takes a base scheme (base), naming one you can read there helps as well. If resolve answers this, the module's own account cannot read the built-in schemes: ask an operator to move them back into the room colors-builtin or to make them visible again.
error-unreadable = The change cannot be checked: neither the module nor you can read whether this object is a color scheme, or what it holds as one.
error-unreadable-hint = The right to read colors:Scheme in the room of the object is missing: ask a tenant administrator for it, or for moving the object to the room colors, and repeat the order. If the order also detaches the scheme type, send the detach in an order of its own.
error-unknown-operation = The module has no operation of this name.
error-unknown-operation-hint = The kernel and the module disagree about the operations of the module: report this to the maintainers of the module together with its version.
error-lifecycle-event = The setup of the module runs only when the module is activated or upgraded.
error-lifecycle-event-hint = Nothing to do: the kernel runs the setup by itself.
error-kernel-answer = An answer of the kernel did not have the form the module expects.
error-kernel-answer-hint = Check that the kernel has at least the version the module requires; otherwise report this to the maintainers of the module with both versions.
error-builtin-missing = The tenant's configuration cannot be created: no built-in scheme for { $field } lives in the room colors-builtin.
error-builtin-missing-hint = An object in colors-builtin that is no edition of the module holds the key of the newest edition for { $field }: move it into another room, and the setup completes at the next start. It cannot be changed or deleted in colors-builtin.
error-builtin-conflict = The built-in schemes of the tenant contradict each other: a key or an edition occurs twice, or a key does not name its family and edition.
error-builtin-conflict-hint = The setup writes nothing in this state. Report it to the maintainers of the module with the key in params; the object was changed by hand by an account with rights beyond the module's profiles.
error-params = A parameter of the operation is missing, has the wrong kind, or names an object of the wrong kind ({ $field }).
error-params-hint = Check { $field }: scheme and source name a color scheme, base a base scheme, signal a signal scheme, each by its id; definition is the definition of a scheme as a JSON object; title is text, and key and etag, if given, too; person is true or false; modules is a list of name and start. For the hook validate, type, on, phase, id and changed come from the kernel: there the module and its manifest disagree, so report this to the maintainers of the module.
