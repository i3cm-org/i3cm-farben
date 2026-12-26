# Tenant administration

## What a tenant decides

The tenant's choice is the object [`colors:Config`](../developer/types.md#colorsconfig-choice-of-the-tenant) in the room `colors`. Whoever holds the profile
`colors:admin` edits it on the module's administration page (page `tenant`, level `moduleadmin`).

| Setting | Meaning | Default after activation |
|---|---|---|
| default scheme (`colorScheme`) | base scheme for everyone who has not chosen another | family `standard` |
| allowed alternatives (`allowed`) | base schemes people may choose | families `office` and `contrast` |
| signal scheme (`signal`) | signal scheme of the tenant, for everyone | family `signal-standard` |
| contrast scheme (`contrastScheme`) | base scheme used when a person asks for high contrast | family `contrast` |
| logo | a logo (PNG or checked SVG) attached to a custom base scheme ([logo](../developer/types.md#colorslogo)) | none |

Seven families of schemes are [built in](../developer/types.md#built-in-schemes): the base
schemes `standard`, `office`, `contrast`, `duet`, `vivid` and `rubric`, and the signal scheme
`signal-standard`. A new tenant starts with `standard` as the default and `office` and `contrast`
as allowed alternatives. `duet`, `vivid` and `rubric` are present but not allowed by default; add
them to the allowed alternatives to offer them. `contrast` is in addition the contrast scheme, so
every person can reach it through the high-contrast switch even if it is taken out of the allowed
alternatives.

The package carries a second edition of the signal scheme, `signal-standard-2`. It notates the
chroma the screen already shows, so its colors are the same as those of `signal-standard-1` and
its check `clip.signal` reports nothing ([decision 0021](../decisions/0021-second-edition-of-signal-standard.md)).
A new tenant gets only the second edition. An existing tenant gets it in addition on upgrade; its
configuration is kept, and a reference to the first edition resolves to the second by itself, as
below. All signal colors, texts and surfaces stay the same. Only the dark red–yellow–green scale
moves: its steps 1 to 3 by at most ΔE 0.52, which the eye does not see.

In the second edition eight classes lock their dark value (`done`, `new`, `progress`, `warning`,
`hint`, `overdue`, `rejected`, `locked`). In a clone, changing `l`, `c` or `h` of such a class
changes light mode only; for `warning` the dark red–yellow–green scale keeps its old anchor too.
Switch off `darkLock` for that class to let dark mode follow the rule again.

Built-in schemes cannot be changed. To adapt one, [clone](../developer/operations.md#clone) it on
the `main` page and change the copy; the logo is copied along. Its [checks](../developer/checks.md) show at once whether
text contrast, surfaces and module colors still work. Check results never prevent saving or
choosing a scheme.

The configuration always names a default scheme and a signal scheme, and every setting takes only a
scheme of its kind ([`checkChoice`](../developer/operations.md#checkchoice)). A custom scheme can be
deleted only when no configuration names it any more and no copy made from it is left. Otherwise the kernel
refuses with `object.referenced` and names what is in the way, as far as you may read
it. The choice of a person is not in the way: it ends with the scheme, and the default applies to them again.
The person is not told. The answer to the delete shows how many choices ended, not whose. To only stop offering a scheme, take it out of the allowed
alternatives and leave it ([deleting a scheme in use](../developer/operations.md#deleting-a-scheme-in-use)). A scheme that breaks a rule of the module, for example one moved in from
another room, cannot be newly chosen (`colors.scheme_unusable`): run [`check`](../developer/operations.md#check) on it
and repair it first. Do not delete the configuration itself: until there is a new one
the newest `standard` applies to everyone and nobody can choose another scheme, the tenant's choice is
lost, and with a kernel before 0.13.0-alpha.2 no new one can be created. How to create one is in the operator's
handbook ([deleting the configuration](../operator/README.md#deleting-the-configuration)). A scheme cannot change its kind:
to use a signal scheme in place of a base scheme, create one and choose it as the signal scheme.

## Profiles

| Profile | Assigned to | Rights |
|---|---|---|
| `colors:reader` | persons | read all schemes, logos and the tenant's configuration, and the earlier versions (`history`) of the built-in schemes; [`check`](../developer/operations.md#check), and [`preview`](../developer/operations.md#preview) of a signal scheme, which reads its base scheme |
| `colors:designer` | persons | `reader`, and create, change and delete custom schemes and logos; [`clone`](../developer/operations.md#clone) |
| `colors:admin` | persons | `designer`, and change the tenant's choice |
| `colors:keeper` | accounts; only the module's own system account | `admin`, and create and freeze the built-in schemes and create the tenant's configuration |

`preview` of a base scheme needs no profile: it computes the values and findings of a definition
the caller sends, reads nothing of the tenant but the names and start numbers of the active
modules, which every account may read, and stores nothing.

`colors:keeper` is not meant to be assigned to anyone. Through it the module's own system account
creates and freezes the built-in schemes on activation and upgrade
([`setup`](../developer/operations.md#setup)); it holds no right on rooms (`base:Room`).
Outside the module's two rooms it holds one right, reading only: the part `base:ModuleConfig` of
every module's configuration, for the [check](../developer/operations.md#checkchoice) of its
`colorScheme`. Nobody else can change the
built-in schemes, not even a tenant administrator.

Do not grant `history` on schemes in the room `colors` by other means to anyone who cannot read
the room: the module tells a built-in scheme by that right, and such an account could take a
scheme frozen in `colors` for a built-in one
([what counts as an edition](../developer/operations.md#setup)).

Every account of the tenant needs the values of the chosen scheme. Until the kernel can give
every account a profile of a mandatory module automatically,
[`resolve`](../developer/operations.md#resolve) reads the tenant's chosen schemes on behalf of
the caller. The color values of the chosen schemes are not secret within
the tenant. This covers only the resolved values: choosing a scheme on the page `choice`
requires `colors:reader`, and a person without it sees no logo. Mode and high contrast can be
set by every person. See [decision 0011](../decisions/0011-rights-and-reading-on-behalf.md).

## What a person decides

Each person chooses on the page `choice` (level `self`) or through the kernel's interface
([`colors:Settings`](../developer/types.md#colorssettings-choice-of-a-person)):

| Setting | Values |
|---|---|
| scheme | the default or one of the allowed alternatives; anything else is refused with `colors.not_allowed`, and a broken scheme with `colors.scheme_unusable` (a tenant administrator repairs it) |
| mode | `system` (follows the device), `light`, `dark`; without a setting: `system` |
| high contrast (`highContrast`) | on or off; without a setting: off |

The route `PUT /v1/settings/colors` writes mode and high contrast. The scheme is a reference, set with
an order on the settings object ([`checkChoice`](../developer/operations.md#the-choice-of-a-person)).

What can be chosen is what then applies: built-in schemes count by their family, so any edition of an
allowed family can be chosen. If the default scheme is missing or out of the module's reach, the newest edition of `standard` takes
its place here too, and without a configuration it is the only choice. Only a new choice is checked. When
you take a scheme out of the allowed alternatives, nobody has to act: whoever chose it gets the
default, and can still change mode and high contrast.

The light/dark switch in the person menu writes the same `mode`. Only the person can read and
change their own settings.

## Effective choice

The base scheme that applies to a person is chosen in this order:

1. High contrast is on and the tenant has a contrast scheme: the contrast scheme, even if it
   is not among the allowed alternatives.
2. The person's own scheme, if it is the default or allowed.
3. The tenant's default scheme.
4. Without a tenant configuration, or without a default scheme the module's own account can
   read: the newest edition of the family `standard`.

The signal scheme is always the tenant's; without a tenant configuration, or without a signal
scheme the module's own account can read, it is the newest edition of the family
`signal-standard`. Agents, drones and system accounts have no settings;
step 3 applies to them.

The full rule is [decision 0010](../decisions/0010-choice-per-tenant-and-person.md). If a reference points to an older edition of a built-in scheme, the newest edition of the same
family applies ([decision 0018](../decisions/0018-families-and-editions.md)). This also holds
when a person's choice is compared with the default and the allowed alternatives: a person who
chose one edition of a family while `allowed` names another keeps the choice. The reference
itself is not rewritten; the `choice` and `tenant` pages show it.

If a person's chosen scheme is taken out of the allowed alternatives, step 3 (or
step 1) applies to that person by itself; the page `choice` shows that the earlier choice no
longer applies. Nothing is written: the choice stays stored and applies again once the scheme is allowed again. The same holds for a scheme moved where the module's own
account cannot read it, and for a person who may no longer read the scheme they chose (without
the profile `colors:reader`, for example). A contrast scheme out of the module's reach, or one
that is no base scheme, counts as none: step 2 applies. A default scheme out of its reach counts
as none too: step 4 applies, while high contrast and the person's choice keep working.
