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
| logo | a PNG logo attached to an own base scheme ([logo](../developer/types.md#colorslogo)) | none |

Seven schemes are [built in](../developer/types.md#built-in-schemes): the base schemes
`standard`, `office`, `contrast`, `duet`, `vivid` and `rubric`, and the signal scheme
`signal-standard`. A new tenant starts with `standard` as the default and `office` and `contrast`
as allowed alternatives. `duet`, `vivid` and `rubric` are present but not allowed by default; add
them to the allowed alternatives to offer them. `contrast` is in addition the contrast scheme, so
every person can reach it through the high-contrast switch even if it is taken out of the allowed
alternatives.

Built-in schemes cannot be changed. To adapt one, [clone](../developer/operations.md#clone) it on
the `main` page and change the copy. Its [checks](../developer/checks.md) show at once whether
text contrast, surfaces and module colors still work. Check results never prevent saving or
choosing a scheme. A scheme the configuration refers to cannot be deleted.

## Profiles

| Profile | Assigned to | Rights |
|---|---|---|
| `colors:reader` | persons | read all schemes |
| `colors:designer` | persons | `reader`, and create, change and delete own schemes and logos |
| `colors:admin` | persons | `designer`, and change the tenant's choice |
| `colors:keeper` | accounts; only the module's own system account | `admin`, and create and freeze the built-in schemes and create the tenant's configuration |

`colors:keeper` is not meant to be assigned to anyone. Through it the module's own system account
creates and freezes the built-in schemes on activation and upgrade
([`setup`](../developer/operations.md#setup)). Nobody else can change them, not even a tenant
administrator.

Every account of the tenant needs the values of the chosen scheme. Until the kernel can give
every account a profile of a mandatory module automatically,
[`resolve`](../developer/operations.md#resolve) reads the tenant's chosen schemes on behalf of
the caller. The color values of the chosen schemes are not secret within
the tenant. This covers only the resolved values: which other actions (choosing among the
alternatives, seeing the logo) a person without `colors:reader` may take is still open.

**Open question:** until that is settled, choosing a scheme on the page `choice` requires
`colors:reader`, and a person without it sees no logo. Mode and high contrast can be set by
every person. See [decision 0011](../decisions/0011-rights-and-reading-on-behalf.md).

## What a person decides

Each person chooses on the page `choice` (level `self`) or through `PUT /v1/settings/colors`
([`colors:Settings`](../developer/types.md#colorssettings-choice-of-a-person)):

| Setting | Values |
|---|---|
| scheme | the default or one of the allowed alternatives |
| mode | `system` (follows the device), `light`, `dark`; without a setting: `system` |
| high contrast (`highContrast`) | on or off; without a setting: off |

The light/dark switch in the person menu writes the same `mode`. Only the person can read and
change their own settings.

## Effective choice

The base scheme that applies to a person is chosen in this order:

1. High contrast is on and the tenant has a contrast scheme: the contrast scheme, even if it
   is not among the allowed alternatives.
2. The person's own scheme, if it is the default or allowed.
3. The tenant's default scheme.
4. Without a tenant configuration: the newest edition of the family `standard`.

The signal scheme is always the tenant's; without a tenant configuration it is the newest
edition of the family `signal-standard`. Agents, drones and system accounts have no settings;
step 3 applies to them.

The full rule is [decision 0010](../decisions/0010-choice-per-tenant-and-person.md). If a reference points to an older edition of a built-in scheme, the newest edition of the same
family applies ([decision 0018](../decisions/0018-families-and-editions.md)). The reference
itself is not rewritten; the `choice` and `tenant` pages show it.

If a person's chosen scheme is deleted or taken out of the allowed alternatives, step 3 (or
step 1) applies to that person by itself; the page `choice` shows that the earlier choice no
longer applies. Nothing is written.
