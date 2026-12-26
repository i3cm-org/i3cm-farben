//! A fake kernel for the unit tests of the component's flows. It fails where the kernel fails, so
//! that a test that passes here does not hide a refusal of the kernel:
//!
//! - **Identities, rights and rooms.** The rights come from the profiles of `i3cm/module.ts`
//!   (with their `includes`): the carrier `colors:system` holds `colors:keeper`, the person
//!   `colors:designer`. A right acts at its room (`colors`, `colors-builtin`, or `root` for all);
//!   nobody of the module reads the room [`ROOM_OTHER`]. `get`, `query` and every operation of an
//!   order check them. As in the kernel, a view names the object's room in `rooms` only when the
//!   identity may read the room itself (`read` on `base:Room` at the root, for the module's rooms
//!   under the root); otherwise `rooms` is empty and `room` null. Further rights of an identity can
//!   be added for a test (`extra_rights`).
//!   The [`READER`] holds `colors:reader`, the [`OUTSIDER`] no profile of the module.
//! - **The open order is all or nothing.** All `order` calls of one operation write into one open
//!   order, which later calls and reads see. A refused call aborts the whole order: what every
//!   call of the operation wrote is rolled back, and the operation fails with that error even if
//!   the module goes on. [`Fake::end`] is the end of the operation: the kernel's checks run on the
//!   objects the operation wrote, `@uniqueIn("room")` of `key` (`integrity.not_unique`), required
//!   references and cardinalities (`integrity.violated`, every one of them in `params.violations` as
//!   the kernel lists them), and only then is the order kept. A second
//!   live `colors:Config` is refused at once (`config.exists`); a deleted one leaves its place to a
//!   new one, and a deleted scheme its `key`, also in the order that deletes it. Each `order` call answers
//!   `conflicts`: keys its objects share with another object in their room now.
//! - **Data sources only read.** With [`State::read_only`] (an operation marked `dataSource`)
//!   `order` is refused with `module.read_only`, which aborts the order.
//! - **Writes name what the object has.** `create` takes the room's id or the name of a room of
//!   the module (`colors`, `colors-builtin`); `update` takes only types the object carries (its
//!   explicit type or `colors:Scheme` above it, `type.not_attached` otherwise), and for
//!   `colors:Scheme` only the attributes that type declares (`attribute.unknown`).
//! - **Values are checked and stored as the kernel does** ([`normalize`], after the kernel's
//!   `values.rs`), by the attribute types read from `i3cm/types/colors.ts` ([`colors_types`]):
//!   `Int` only as a JSON integer; `Decimal` as a number or a string of digits, at most as many
//!   places after the point as its scale, stored as a string with the digits as given; `Enum`
//!   only its values; `Text<"MD">` as a string or `{content, format}` (format `MD` by default),
//!   stored as `{"format", "content"}`; structs with their required fields and no others, `null`
//!   fields left out. A wrong value is `value.invalid`, `null` in a required attribute
//!   `value.required`, a name the type does not declare `attribute.unknown`. `null` in an
//!   `update` removes the attribute. Not checked: required attributes missing at `create`.
//! - **References** are checked against [`REFERENCES`], which a test compares with
//!   `i3cm/types/colors.ts`: the name, the direction (holder type at `from`), the type of the
//!   target, single or list, and the cardinality of the other end. To link takes `write` on the
//!   holder (`create` is enough on one the order created) and `read` on the target
//!   (`rights.denied`), to unlink only `write` on the holder; a holder the identity cannot read is
//!   `object.not_found` for both.
//! - **Frozen objects.** A write to one is left out and counted (`frozen_skipped`) in a lifecycle
//!   order, as the kernel does for `activate` and `upgrade`, and refused with `object.frozen`
//!   otherwise. Deleting is no such write (kernel 0.13.0-alpha.2): a frozen object is deleted like any
//!   other, and only a part of a frozen whole (a logo) is not deleted on its own.
//! - **Queries** take `{"equals": {…}}` (an array) and `{"where": "<attr> = <value>", "after",
//!   "limit"}` (a page `{"items", "next"}`, `next` set when the page is full, as the kernel
//!   pages by key).
//!
//! - **`may`** answers `read` and `history` from the same rights, at the object's room; an
//!   object the identity cannot read gives `false`. `delete` asks for the right on `*` or on one
//!   explicit type the object has had since its creation, a facet ([`FACET`]) not counted (kernel
//!   0.13.0-beta.1), and not for `read`, as the delete itself; types of errors are not modelled. A right names an art or `*` (every art but
//!   `backup`) and a type or `*`; `write` covers `read`; blocks are not modelled; a right on a supertype does not reach its subtypes here, so a
//!   test names the explicit type. An object has one room: a second place, which the kernel
//!   allows, is not modelled; a test that needs one writes the view's `rooms` itself.
//! - **Modules.** `modules()` answers [`State::modules`] in the kernel's form
//!   `[{"name", "active", "mandatory", "color"}]`, for every identity and also on a read-only
//!   handle (it needs no right); [`State::failures`] lets it fail.
//! - **References.** `get` names the filled reference ends of an object (`references`), on both
//!   sides: the ends it holds (`allowed`) and the ends where it is the target (`logo` of a scheme
//!   a logo names, `chosenBy`), readable objects only, at most 100 per end; an end with more
//!   readable ones is named in `referencesTruncated`, and so is one with more than
//!   [`REFS_SCANNED`] links, of which the kernel looks at no more (the kernel's `references_in`).
//!   `query` names them only with `"references": true` in a paged filter. `ends(id, end, offset, limit)` reads one end as
//!   the kernel's `end_ids_in` does: `object.not_found` for an object the identity cannot read,
//!   `reference.unknown_end` for an end its type does not have, and `offset` and `limit` (1 to 500)
//!   count the links before the unreadable ones are left out, so a page can be short or empty
//!   with more to come. The links of an end come in the order they were made.
//! - **A change of a part is a change of its whole** (kernel 0.13): creating a logo's link, changing,
//!   deleting or unlinking the logo gives its scheme a new version, unless it is frozen, and the kind
//!   `part`. Hooks of other phases do not run on the scheme for it. Write locks are not modelled.
//! - **Deleting an object** something else still names is refused at the end of the order or transaction, after
//!   the hooks of phase `commit`, with `object.referenced` (kernel 0.13.0-beta.1): every reference but the
//!   [`WEAK`] ones counts that is held by an object neither frozen nor deleted by then, and not ended in the order, before the `delete` or
//!   after it. A new link beside it does not end it. Its parts go with it. A link of a `@weak` reference ends
//!   with the `delete` (kernel 0.13.0-beta.2), whoever may write its holder and without a hook of its own.
//!   Module code still reads an object its order deleted with `get`, as it was before the order, marked
//!   `"deleted": true` (kernel 0.13.0-beta.2), one the order created not. Differences: it has no `references`
//!   here, its `ends` are `object.not_found`, and one an earlier request of the transaction created is read too.
//!   `blockers` names every holder here, whoever asks. Differences: views and hooks see the links gone from the
//!   delete on, their holders get a version, and a link pending in another transaction is not seen.
//! - **Parts inherit rights.** A `colors:Logo` (`@partOf @inheritsRights`) may be read by whoever
//!   may read the scheme it belongs to, as the kernel lets a part take the rights of its whole. Not
//!   modelled: a part also lies in every room of its whole, so rights in those rooms reach its other types.
//! - **Personal rooms and settings.** Each person ([`is_person`]) has a room of their own
//!   ([`personal_room`]) where `base:self` lets only them read, write and create settings
//!   (`base:PersonSettings` and its subtypes); rights at the root, the guardian's included, do not
//!   reach it, and neither does the carrier. `person_settings()` answers as the kernel's
//!   `settings_for_code`: `{"module", "type", "id", "version", "values"}` with `id` null, `version` 0
//!   and `values` `{}` before the person first wrote them, else the attributes of the settings as
//!   stored (`mode` a string, `highContrast` a boolean; the reference `scheme` is no attribute and
//!   not among them), read in the open order, and the same when another module's code made the call
//!   (kernel 0.13.0-alpha.2: every module's code reads the settings of its own module, however it was
//!   reached), so a nested call needs no model of its own; `settings.not_person` (409) for an identity that is
//!   no person (the carrier after `impersonate`, the [`AGENT`]), `settings.not_requested` (409) with
//!   [`State::not_requested`] (code outside a request of the person). `PUT /v1/settings/colors` is an
//!   order of the person with one `create` or `update` of the settings; the link to the person it
//!   also makes (`base:PersonSettings.person`), a second settings object in the room
//!   (`settings.exists`) and the types the room refuses (`personal.type_not_allowed`) are not
//!   modelled. An object that also carries the settings type of another module ([`OTHER_SETTINGS`])
//!   runs the hooks of its other types, as in kernel 0.13, which refuses to attach such a type
//!   outside a personal room (`settings.not_personal`, not modelled).
//! - **Explicit transactions** ([`Tx`]). Each request runs its hooks of phases `before` and `commit`
//!   on what is committed with the transaction's own work over it; nobody else sees that work. The
//!   end puts it over what is committed by then and runs the hooks of phase `transaction` on the
//!   changes of all requests; the checks at the end of an order run there too, after the hooks, and
//!   not at a request. Locks are not modelled: an order that writes an object the open
//!   transaction wrote, which the kernel refuses with `lock.held`, makes the fake panic. The end is one
//!   step ([`Tx::end`]): the kernel (0.13.0-alpha.2) locks what the transaction wrote and what it links
//!   to before the hooks and holds it until the commit, so ends and orders on the same objects follow
//!   each other. An end that runs into a lock (`order.retry`) is rolled back and leaves the
//!   transaction open; [`Tx::check`] followed by [`Tx::end`] stands for the repeated end.
//!
//! - **Objects with several types.** An object carries one or more explicit types ([`Obj::ty`], and
//!   [`Obj::also`] for the others with the attributes they declare): `create` with several types,
//!   `attach` and `detach`, as the kernel's order. Every operation on an
//!   existing object asks for `read` on it first (one readable type is enough), before the hooks, the
//!   rights and the state: `object.not_found` as for an id that names nothing, without `params.hook`;
//!   `link` asks at both ends, `unlink` by the link's id at one of them (`reference.not_found`). What
//!   the order created counts as readable, and an answer is kept until an operation that can change it,
//!   not asked again after a `detach`. Here these are `delete` and `unlink`; the kernel also asks again after
//!   `move`, `place`, `remove`, `hide`, `unhide` and operations on rooms, groups and assignments, none of
//!   which the fake has. With [`State::read_late`] the fake is a
//!   kernel before 0.13.0-alpha.2: hooks run first, also for an id that names nothing, and only where the right
//!   itself is missing does an identity that cannot read the object get `object.not_found`. `attach` needs `create` on the type, refuses one
//!   the object has (`type.already_attached`), the abstract `colors:Scheme` (`type.abstract`) and a
//!   frozen object, and is an event `create` of the attached type alone, in phase `before` with the
//!   id of the object and `op` as `{"op": "attach", "id", "types": {type: values}}`. `detach` needs `delete` on
//!   the type, refuses one the object does not have (`type.not_attached`) and the last one
//!   (`type.last`), and is an event `delete` of that type alone; a link that needs the type gone is
//!   `integrity.violated` at the end of the order (`reference.type_lost`), but for
//!   `colorScheme`, whose target the kernel lets be any object. `attach` also needs `create` on
//!   `colors:Scheme` when it gives values of that part. `types` of a view names the types the object
//!   was given and never a supertype, as the kernel; its `implied` types (brought by another type)
//!   and `type.implied` are not modelled, no type of the module brings another. Every other event of an object names all of its
//!   types. An object can be read when one of its types can; its view names only the types and
//!   parts the identity may read, and `content` only with `read` on `colors:Logo`.
//! - **Configurations of other modules** ([`OTHER_CONFIG`], a subtype of `base:ModuleConfig` with no
//!   attributes known here). A right on `base:ModuleConfig` reaches that part of every configuration:
//!   who holds only it reads a view with that part alone, which still names the types of the object
//!   and its references, as the kernel's; `query` finds an object only by a type its reader may read.
//! - **Not modelled: `move`, `place` and `remove`** (no hook runs for them; a test sets the room of an
//!   object itself), hiding (a test puts an object where the identity cannot read it), and the park
//!   rooms of modules.
//! - **Clones** (`{"op": "clone", "id", "ref", "room"?, "types"?}`, kernel 0.13.0-beta.1). The object without its
//!   `key` (unique in the room) and with the logo as a part of its own, open. `types` gives values of the
//!   object itself before the hooks (`clone.unknown_type` for a type it does not carry by name, a supertype too); `null`
//!   empties a required value too. Only the object
//!   itself is linked to its source ([`CLONED_FROM`]), not its parts; an order can end that link, not make it
//!   (`reference.kernel_managed`). The references of a scheme stay behind (`@noClone`, a test compares this with
//!   `colors.ts`); no other type that can be cloned here holds one but the logo. `create` is needed on every
//!   type taken over, the part `colors:Scheme` included, after the hooks of phase `before`; a type the caller cannot
//!   read stays behind and is counted. The clone of a part hangs at the same whole and takes no `room`
//!   (`clone.room_at_part`). Configurations and settings are `object.no_clone`. Each object is an event
//!   `create`, with `clonedFrom` in the parameters of the hooks; links and content taken over are none. The
//!   answer reports in `cloned`; a required value still missing at the end of the order is
//!   `value.required`. Not modelled: `sameRoomsAs`, texts, deleted link targets, the limit of parts.
//! - **Hooks.** The hooks of `i3cm/module.ts` on types (`create`, `update`, `delete`, `content`,
//!   and `link` and `unlink` at an `end`: a link made or ended is an event at both of its ends, as the
//!   kernel's link events, with `end`, `other` and `reference`; `unlink` from the holder's end, by
//!   `id`, `end` and `target`, or by `reference` and the id of the link, here [`link_id`]) run as the kernel runs them ([`manifest_hooks`]; [`State::hooks`] switches them off for a
//!   test). Phase `before` runs inside the `order` call before the operation, before its rights
//!   and frozen checks, in the identity of the writing handle, on the state the call has reached.
//!   Phase `after` (on `create` only) runs right after the operation in the same identity and writes
//!   into the same order; an object the order created needs no `write` for an `update`.
//!   Phase `commit` runs in [`Fake::end`], once per operation and object, whatever types its events
//!   name (the first event gives `type` and `on`), in the identity of the
//!   handle the operation ended on (the identity of the order), on the end state, before the checks
//!   at the end of the order; `triggers` lists every event. The handle of every other hook only reads (`order` is
//!   refused with `module.read_only`, reason `hook`); its calls are logged in
//!   [`State::hook_calls`], apart from the operation's own. A refusing hook aborts the order, with
//!   `params.hook` added as the kernel adds it. A write left out at a frozen object in a lifecycle
//!   order runs no hook. Phase `transaction` runs after phase `commit`, once per hook with the list of
//!   the objects the order changed ([`transaction_calls`]), as the module's first carrier, on the end
//!   state with what the order froze: the kinds of change, the types attached and detached, and in
//!   `by` the identities that wrote, a carrier's handle as the carrier. With
//!   [`State::held`] an order that would run a hook is refused with `module.upgrade_pending`, every
//!   other order goes on. A view names `created_by`: the identity of the order that created the
//!   object, the system account for objects put in directly.
//! - **Content.** An order writes content with `{"op": "content", "id", "mediaType", "filename"?,
//!   "base64"}` (the kernel's inline form; tickets are not modelled), with `write` on the object
//!   (a logo takes it from its scheme). The media type is stored as the kernel stores it (lower
//!   case, without parameters, empty as `application/octet-stream`). A view of a `colors:Logo`
//!   names `content` as `{"mediaType", "size", "filename"}` or `null` (no `sha256`); `content(id)`
//!   answers the bytes with `read` on the object, `rights.denied` (404) without, `content.none`
//!   (404) for an object without content, `module.content_too_large` above 16 MiB, and fails as
//!   [`State::failures`] says under `"content"`. Linking a logo to its scheme needs `write` on the
//!   scheme, not on the logo (the manifest's reading of `@partOf @inheritsRights`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use serde_json::{Map, Value, json};

use crate::host::Host;

pub const CARRIER: &str = "colors:system";
pub const PERSON: &str = "person:ada";
/// A person with `colors:reader` only.
pub const READER: &str = "person:ben";
/// A person without any profile of the module.
pub const OUTSIDER: &str = "person:cyd";
/// An agent account with `colors:reader`: no person, so it has no settings.
pub const AGENT: &str = "agent:ida";
/// A person with `colors:admin`.
pub const ADMIN: &str = "person:dot";
/// A tenant administrator: the kernel's guardian profile `base:admin`, here as its rights on
/// objects: everything at the root, `history` and reading rooms included, but no `freeze`.
pub const GUARDIAN: &str = "person:gus";
pub const ROOM_CUSTOM: &str = "00000000-0000-4000-8000-00000000c010";
pub const ROOM_BUILTIN: &str = "00000000-0000-4000-8000-00000000b111";
/// A room of the tenant that no identity of the module can read.
pub const ROOM_OTHER: &str = "00000000-0000-4000-8000-0000000000ff";

/// The kernel's type of a module's configuration, and the subtype of another module.
pub const MODULE_CONFIG: &str = "base:ModuleConfig";
pub const OTHER_CONFIG: &str = "tasks:Config";
/// The settings of a person for another module.
pub const OTHER_SETTINGS: &str = "mail:Settings";

/// Attributes `colors:Scheme` declares; the rest of a scheme's attributes belong to its subtype.
pub const SCHEME_ATTRIBUTES: [&str; 9] = [
    "key",
    "family",
    "title",
    "summary",
    "colorModel",
    "derivation",
    "format",
    "builtin",
    "edition",
];

/// A reference of the model: name, type of the holder (the datum end), type of the target, a
/// list, required (exactly one target), the most holders one target may have (`None`: any), and
/// the name of the end at the target.
pub type Reference = (
    &'static str,
    &'static str,
    &'static str,
    bool,
    bool,
    Option<usize>,
    &'static str,
);

/// The references of the colors module and the one of `base` it links (`colorScheme`).
pub const REFERENCES: [Reference; 8] = [
    (
        "colors:Scheme.origin",
        "colors:Scheme",
        "colors:Scheme",
        false,
        false,
        None,
        "originOf",
    ),
    (
        "colors:Scheme.supersedes",
        "colors:Scheme",
        "colors:Scheme",
        false,
        false,
        Some(1),
        "supersededBy",
    ),
    (
        "colors:Logo.scheme",
        "colors:Logo",
        "colors:BaseScheme",
        false,
        true,
        Some(1),
        "logo",
    ),
    (
        "colors:Config.allowed",
        "colors:Config",
        "colors:BaseScheme",
        true,
        false,
        None,
        "allowedIn",
    ),
    (
        "colors:Config.signal",
        "colors:Config",
        "colors:SignalScheme",
        false,
        true,
        None,
        "signalOf",
    ),
    (
        "colors:Config.contrastScheme",
        "colors:Config",
        "colors:BaseScheme",
        false,
        false,
        None,
        "contrastOf",
    ),
    (
        "colors:Settings.scheme",
        "colors:Settings",
        "colors:BaseScheme",
        false,
        false,
        None,
        "chosenBy",
    ),
    (
        "base:ModuleConfig.colorScheme",
        "base:ModuleConfig",
        "*",
        false,
        false,
        None,
        "colorSchemeOf",
    ),
];

/// The references marked `@weak`: they protect no target, and their links end when it is deleted.
pub const WEAK: [&str; 1] = ["colors:Settings.scheme"];

/// The kernel's reference from a clone to its source (ends `clonedFrom` and `clones`), held by any
/// object; no order links it, one may end it.
pub const CLONED_FROM: &str = "base:clonedFrom";

/// A facet of another module: a type that is no reason for the object to exist, so `delete` on it does not
/// delete the object.
pub const FACET: &str = "tasks:Reminder";

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub who: String,
    pub function: &'static str,
    pub arg: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Obj {
    /// the first explicit type
    pub ty: String,
    /// further explicit types, each with the attributes it declares itself; what `colors:Scheme`
    /// declares lies in `attrs`
    pub also: BTreeMap<String, Map<String, Value>>,
    pub room: String,
    pub attrs: Map<String, Value>,
    /// reference name → target ids
    pub links: BTreeMap<String, Vec<String>>,
    pub frozen: bool,
    pub version: u64,
    /// media type (stored form) and bytes of the content
    pub content: Option<(String, Vec<u8>)>,
    /// the account whose order created the object (`created_by` of its view)
    pub created_by: String,
    /// explicit types attached after the creation
    pub later: BTreeSet<String>,
}

impl Obj {
    /// The explicit types.
    pub fn types(&self) -> Vec<String> {
        std::iter::once(&self.ty)
            .chain(self.also.keys())
            .cloned()
            .collect()
    }

    /// Whether one of the types is `of` or a subtype of it.
    pub fn is(&self, of: &str) -> bool {
        is_a(&self.ty, of) || self.also.keys().any(|t| is_a(t, of))
    }

    /// Writes attributes given for the explicit type `ty` (`None` removes one).
    fn set(&mut self, ty: &str, values: Vec<(String, Option<Value>)>) {
        for (k, v) in values {
            let own = ty != self.ty && !SCHEME_ATTRIBUTES.contains(&k.as_str());
            let attrs = match self.also.get_mut(ty) {
                Some(a) if own => a,
                _ => &mut self.attrs,
            };
            match v {
                Some(v) => attrs.insert(k, v),
                None => attrs.remove(&k),
            };
        }
    }

    /// Takes the explicit type `ty` off, with the attributes only it declares.
    fn drop_type(&mut self, ty: &str) {
        if ty == self.ty {
            let (next, own) = self.also.pop_first().expect("another type");
            self.attrs
                .retain(|k, _| SCHEME_ATTRIBUTES.contains(&k.as_str()));
            self.attrs.extend(own);
            self.ty = next;
        } else {
            self.also.remove(ty);
        }
        if !self.is("colors:Scheme") {
            self.attrs
                .retain(|k, _| !SCHEME_ATTRIBUTES.contains(&k.as_str()));
        }
    }
}

/// An event of an order for hooks of phase `commit`: object, event, the types it names, and for
/// `link` and `unlink` the end of the object, the object at the other end and the reference.
pub type Event = (
    String,
    String,
    Vec<String>,
    Option<(String, String, String)>,
);

/// What the open order did to one object, as the kernel records it for hooks of phase `transaction`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changed {
    /// the types it carried before or after a change
    pub types: BTreeSet<String>,
    pub kinds: BTreeSet<&'static str>,
    pub deleted: bool,
    pub attached: BTreeSet<String>,
    pub detached: BTreeSet<String>,
    /// the identities that wrote
    pub by: BTreeSet<String>,
}

/// Objects per call of a hook of phase `transaction` (the kernel's `PAGE`).
pub const CHANGED_PAGE: usize = 100;

/// What the order calls change; copied for each call and kept only on success.
#[derive(Clone, Default)]
pub struct Store {
    pub objects: BTreeMap<String, Obj>,
    pub frozen_skipped: u32,
    next: u64,
    txn: u64,
    /// objects the open order created: a link at one of them needs only `create`
    created: BTreeSet<String>,
    /// objects of clones the open order made, each with its source
    cloned: BTreeMap<String, String>,
    /// objects the open order took a type off
    detached: BTreeSet<String>,
    /// references to objects the open order deleted, held when it did: holder, reference, target
    cut: Vec<(String, String, String)>,
    /// events of the open order for hooks of phase `commit`
    pub events: Vec<Event>,
    /// what the open order changed, for hooks of phase `transaction`
    pub changes: BTreeMap<String, Changed>,
}

#[derive(Default)]
pub struct State {
    /// what is committed
    pub store: Store,
    /// the open order of the running operation, once it has written
    pub open: Option<Store>,
    /// the error of a refused `order` call: the operation fails with it
    pub aborted: Option<String>,
    /// the operation is a data source: `order` is refused
    pub read_only: bool,
    /// what `modules()` answers
    pub modules: Value,
    /// host functions that fail with the given error: `"modules"`, `"person_settings"` (after the
    /// checks for a person and a request), or `"get <id>"` for a `get`
    /// of one object the kernel refuses although a list named it (a case the kernel's own checks
    /// should never give; it stands for any refusal between listing and reading)
    pub failures: BTreeMap<String, String>,
    pub calls: Vec<Call>,
    pub may_impersonate: bool,
    pub lifecycle: bool,
    /// an error the next `order` call answers with
    pub fail_order: Option<String>,
    /// answers given instead of the model's: `"rooms"`, `"query <type>"` or `"get <id>"`
    pub answers: BTreeMap<String, String>,
    /// the most objects a page of `query` holds, below the `limit` asked for
    pub page_cap: Option<usize>,
    /// rights an identity holds beside those of its profile in the manifest
    pub extra_rights: Vec<(String, Right)>,
    /// the code runs outside a request of the person (a schedule, a generator)
    pub not_requested: bool,
    /// the hooks of the manifest run (on in [`Fake::tenant`])
    pub hooks: bool,
    /// a hook runs: its handle only reads, and its calls go to `hook_calls`
    pub in_hook: bool,
    /// the running hook is one of phase `after`, whose handle may write
    pub hook_writes: bool,
    /// the module waits for its lifecycle hook in this tenant (or that hook failed): the kernel
    /// refuses every order that would run one of its hooks
    pub held: bool,
    /// the calls hooks made
    pub hook_calls: Vec<Call>,
    /// the running request belongs to an open transaction: its hooks of phase `transaction` wait
    pub in_tx: bool,
    /// a kernel before 0.13.0-alpha.2, which does not ask for `read` before the hooks and the rights
    pub read_late: bool,
}

/// A hook of the manifest on a type: type, event (in phase `transaction` its kinds of change,
/// separated by commas, `""` for all), phase, operation, and for `link` and `unlink` the end.
#[derive(Clone, Debug, PartialEq)]
pub struct HookEntry {
    pub ty: String,
    pub on: String,
    pub phase: String,
    pub op: String,
    pub end: Option<String>,
}

/// The value of `key: "…"` in a line of the manifest.
fn string_in(line: &str, key: &str) -> Option<String> {
    line.split(&format!("{key}: \""))
        .nth(1)
        .and_then(|r| r.split('"').next())
        .map(str::to_string)
}

/// The hooks on types of `i3cm/module.ts` (lines with `type:`), comments ignored; a hook is read
/// from one line, its phase `after` when none is given.
pub fn manifest_hooks() -> Vec<HookEntry> {
    let manifest = without_comments(include_str!("../../../i3cm/module.ts"));
    let section = manifest
        .split("export const hooks")
        .nth(1)
        .and_then(|s| s.split("\n];").next())
        .unwrap_or_default()
        .to_string();
    section
        .lines()
        .filter_map(|l| {
            let phase = string_in(l, "phase").unwrap_or_else(|| "after".into());
            let on = match string_in(l, "on") {
                Some(on) => on,
                None if phase == "transaction" => list_in(l, "on").join(","),
                None => return None,
            };
            Some(HookEntry {
                ty: string_in(l, "type")?,
                on,
                phase,
                op: string_in(l, "op")?,
                end: string_in(l, "end"),
            })
        })
        .collect()
}

/// The hooks of the manifest for event `on` in `phase` that names `types`; for `link` and
/// `unlink` only those on `end`, the end of the object (the kernel's `hooks_for_link`).
pub fn hooks_for(on: &str, phase: &str, types: &[String], end: Option<&str>) -> Vec<HookEntry> {
    manifest_hooks()
        .into_iter()
        .filter(|h| h.on == on && h.phase == phase && h.end.as_deref() == end)
        .filter(|h| hook_sees(h, types.iter()))
        .collect()
}

/// The calls of the hooks `hooks` of phase `transaction` for the changes of an order: operation and
/// parameters. As the kernel's `run_transaction_hooks`: by type name, one call per page of
/// [`CHANGED_PAGE`] objects; an object counts by every type it carried in the order.
pub fn transaction_calls(
    hooks: &[HookEntry],
    changes: &BTreeMap<String, Changed>,
) -> Vec<(String, Value)> {
    let mut hooks: Vec<&HookEntry> = hooks.iter().filter(|h| h.phase == "transaction").collect();
    hooks.sort_by(|a, b| a.ty.cmp(&b.ty));
    let mut out = Vec::new();
    for h in hooks {
        let list: Vec<Value> = changes
            .iter()
            .filter(|(_, c)| {
                let wanted = h.on.is_empty() || h.on.split(',').any(|k| c.kinds.contains(k));
                wanted && hook_sees(h, c.types.iter())
            })
            .map(|(id, c)| {
                let mut v = json!({ "id": id, "kinds": c.kinds, "deleted": c.deleted });
                if !c.attached.is_empty() {
                    v["attached"] = json!(c.attached);
                }
                if !c.detached.is_empty() {
                    v["detached"] = json!(c.detached);
                }
                v["by"] = match c.by.len() {
                    1 => json!(c.by.first()),
                    _ => json!(c.by),
                };
                v
            })
            .collect();
        let pages = list.len().div_ceil(CHANGED_PAGE);
        for (page, changed) in list.chunks(CHANGED_PAGE).enumerate() {
            let params = json!({
                "phase": "transaction", "type": h.ty, "changed": changed,
                "page": page, "pages": pages,
            });
            out.push((h.op.clone(), params));
        }
    }
    out
}

/// Whether hook `h` is for an object of `types` (the kernel's `hook_sees`): another module's settings
/// among them do not count, the other types do.
fn hook_sees<'a>(h: &HookEntry, mut types: impl Iterator<Item = &'a String>) -> bool {
    types.any(|t| t != OTHER_SETTINGS && is_a(t, &h.ty))
}

/// The media type as the kernel stores it: lower case, without parameters, empty as
/// `application/octet-stream`.
pub fn stored_media_type(m: &str) -> String {
    let base = m
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if base.is_empty() {
        "application/octet-stream".into()
    } else {
        base
    }
}

/// The most bytes of content module code reads in one call (`MAX_MODULE_CONTENT`).
pub const MAX_MODULE_CONTENT: usize = 16 << 20;

/// Standard base64 with padding, as the kernel decodes `base64` of a content operation.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::new();
    for (i, chunk) in bytes.chunks(4).enumerate() {
        let last = i + 1 == bytes.len() / 4;
        let pad = chunk.iter().rev().take_while(|c| **c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for c in &chunk[..4 - pad] {
            n = (n << 6) | value(*c)?;
        }
        n <<= 6 * pad as u32;
        let got = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&got[..3 - pad]);
    }
    Some(out)
}

/// Standard base64 with padding, for tests that write content.
pub fn base64_encode(bytes: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A right of a profile: arts on types at a room path (`root`, `colors`, `colors-builtin`).
#[derive(Clone, Debug, PartialEq)]
pub struct Right {
    pub arts: Vec<String>,
    pub types: Vec<String>,
    pub room: String,
}

impl Right {
    pub fn new(arts: &[&str], types: &[&str], room: &str) -> Right {
        Right {
            arts: arts.iter().map(|a| a.to_string()).collect(),
            types: types.iter().map(|t| t.to_string()).collect(),
            room: room.into(),
        }
    }
}

/// The strings of the list `key: [ … ]` in a line of the manifest.
fn list_in(line: &str, key: &str) -> Vec<String> {
    line.split(&format!("{key}: ["))
        .nth(1)
        .and_then(|r| r.split(']').next())
        .map(|l| {
            l.split('"')
                .skip(1)
                .step_by(2)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The section `profiles` of `i3cm/module.ts` without comments.
pub fn profiles_section() -> String {
    let manifest = without_comments(include_str!("../../../i3cm/module.ts"));
    manifest
        .split("export const profiles")
        .nth(1)
        .and_then(|s| s.split("\n];").next())
        .unwrap_or_default()
        .to_string()
}

/// The profiles of `i3cm/module.ts`: qualified name, included profiles, rights (those with
/// `sign: "+"`), comments ignored; a profile or a right is read from one line.
pub fn manifest_profiles() -> Vec<(String, Vec<String>, Vec<Right>)> {
    let section = profiles_section();
    let section = section.as_str();
    let mut out: Vec<(String, Vec<String>, Vec<Right>)> = Vec::new();
    for line in section.lines() {
        if line.contains("assign:") {
            let name = line
                .split("name: \"")
                .nth(1)
                .and_then(|r| r.split('"').next());
            out.push((
                format!("colors:{}", name.unwrap_or_default()),
                list_in(line, "includes"),
                Vec::new(),
            ));
        }
        if line.contains("sign: \"+\"")
            && let Some(last) = out.last_mut()
        {
            let room = line
                .split("room: \"")
                .nth(1)
                .and_then(|r| r.split('"').next());
            last.2.push(Right {
                arts: list_in(line, "art"),
                types: list_in(line, "types"),
                room: room.unwrap_or_default().to_string(),
            });
        }
    }
    out
}

/// The rights of a profile with those of the profiles it includes; `base:admin` as the kernel
/// declares it (`types/base/module.ts`), without its rights in park rooms.
pub fn profile_rights(profile: &str) -> Vec<Right> {
    if profile == "base:admin" {
        let arts = [
            "read", "write", "create", "place", "remove", "delete", "grant", "history",
        ];
        return vec![Right::new(&arts, &["*"], "root")];
    }
    let profiles = manifest_profiles();
    let mut out = Vec::new();
    let mut todo = vec![profile.to_string()];
    while let Some(p) = todo.pop() {
        if let Some((_, includes, rights)) = profiles.iter().find(|(n, ..)| *n == p) {
            out.extend(rights.iter().cloned());
            todo.extend(includes.iter().cloned());
        }
    }
    out
}

/// The profile an identity of the tests holds: the carrier the one of the manifest's carrier,
/// the person `colors:designer`.
fn profile_of(me: &str) -> &'static str {
    match me {
        CARRIER => "colors:keeper",
        PERSON => "colors:designer",
        ADMIN => "colors:admin",
        READER | AGENT => "colors:reader",
        GUARDIAN => "base:admin",
        _ => "",
    }
}

/// Whether an identity of the tests is a person's account (agents, drones and carriers are not).
pub fn is_person(me: &str) -> bool {
    me.starts_with("person:")
}

/// The prefix of the id of a person's own room.
pub const PERSONAL: &str = "self:";

/// The id of a person's own room in the fake.
pub fn personal_room(me: &str) -> String {
    format!("{PERSONAL}{me}")
}

/// The right `base:self` gives a person in their own room: `read`, `write`, `create` and
/// `history` on `base:PersonSettings` (the kernel adds its subtypes to the right).
pub fn self_right(me: &str) -> Right {
    Right::new(
        &["read", "write", "create", "history"],
        &["base:PersonSettings", "colors:Settings", OTHER_SETTINGS],
        &personal_room(me),
    )
}

/// The path of a room of the fake.
fn path_of(room: &str) -> &'static str {
    match room {
        ROOM_CUSTOM => "colors",
        ROOM_BUILTIN => "colors-builtin",
        _ => "other",
    }
}

/// The id of a room an order names: its id, or the name of a room of the module, as the kernel
/// takes it in `create`.
fn room_id(room: &str) -> String {
    match room {
        "colors" => ROOM_CUSTOM.into(),
        "colors-builtin" => ROOM_BUILTIN.into(),
        other => other.into(),
    }
}

/// Whether `rights` grant `art` on the explicit type `ty` in `room`; the art `*` grants every art
/// but `backup`, and `write` covers `read`, as in the kernel. A right acts at the root (not in a person's own room, which
/// lies outside the tree), at the path of a room of the module, or at the room it names.
fn may(rights: &[Right], art: &str, ty: &str, room: &str) -> bool {
    let personal = room.starts_with(PERSONAL);
    rights.iter().any(|r| {
        r.arts
            .iter()
            .any(|a| a == art || (a == "*" && art != "backup") || (a == "write" && art == "read"))
            && r.types.iter().any(|t| t == ty || t == "*")
            && ((r.room == "root" && !personal) || r.room == path_of(room) || r.room == room)
    })
}

/// The id of the link from `from` to `to`, which an `unlink` by `reference` and `id` names (the
/// kernel's is a UUID).
pub fn link_id(from: &str, to: &str) -> String {
    format!("{from}/{to}")
}

/// The name of the end at the target of reference `name`.
fn target_end(name: &str) -> Option<&'static str> {
    REFERENCES.iter().find(|r| r.0 == name).map(|r| r.6)
}

/// The most targets per end `get` names, as the kernel (`REFS_PER_END`).
pub const REFS_PER_END: usize = 100;

/// The most links of an end `get` looks at for them (five pages of [`REFS_PER_END`], as the
/// kernel's `REFS_SCAN_PAGES`).
pub const REFS_SCANNED: usize = 5 * REFS_PER_END;

/// Whether a view names the rooms of the module to the holder of `rights`: the kernel names only
/// rooms the caller may read as objects, by an assignment at the room or `read` on `base:Room` at
/// a room above it. The module's rooms lie under the root, and carriers are assigned at the root
/// and the park room, so only `read` on `base:Room` at `root` names them.
pub fn names_rooms(rights: &[Right]) -> bool {
    rights.iter().any(|r| {
        r.arts.iter().any(|a| a == "read")
            && r.types.iter().any(|t| t == "base:Room" || t == "*")
            && r.room == "root"
    })
}

/// Whether type `ty` is `of` or one of its subtypes.
pub fn is_a(ty: &str, of: &str) -> bool {
    ty == of
        || of == "*"
        || (of == "colors:Scheme" && (ty == "colors:BaseScheme" || ty == "colors:SignalScheme"))
        || (of == MODULE_CONFIG && (ty == "colors:Config" || ty == OTHER_CONFIG))
        || (of == "base:PersonSettings" && (ty == "colors:Settings" || ty == OTHER_SETTINGS))
}

/// The value type of an attribute or struct field of `i3cm/types/colors.ts`, as the kernel's
/// catalog has it (references are links, not attributes, and are not listed).
#[derive(Clone, Debug, PartialEq)]
pub enum Vt {
    Str,
    Bool,
    Int,
    /// `Decimal<precision, scale>`: the scale
    Dec(u32),
    Enum(Vec<String>),
    /// `Text<formats>`: the allowed formats, the first the default
    Text(Vec<String>),
    Struct(Vec<Field>),
}

/// An attribute of a type or a field of a struct.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub required: bool,
    pub list: bool,
    pub vt: Vt,
}

/// A class of `i3cm/types/colors.ts`: qualified name, qualified supertype, attributes.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeDef {
    pub name: String,
    pub parent: Option<String>,
    pub fields: Vec<Field>,
}

/// `text` without `/* … */` and `// …` comments.
pub fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let block = rest.find("/*");
        let line = rest.find("//");
        match (block, line) {
            (Some(b), l) if l.is_none_or(|l| b < l) => {
                out.push_str(&rest[..b]);
                rest = rest[b..].find("*/").map_or("", |e| &rest[b + e + 2..]);
            }
            (_, Some(l)) => {
                out.push_str(&rest[..l]);
                rest = rest[l..].find('\n').map_or("", |e| &rest[l + e..]);
            }
            _ => {
                out.push_str(rest);
                rest = "";
            }
        }
    }
    out
}

/// `text` split at `sep` outside braces.
fn split_top(text: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (Vec::new(), String::new(), 0i32);
    for ch in text.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if ch == sep && depth == 0 {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    out.push(cur);
    out.into_iter()
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// The quoted strings in `text`.
fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The value type of a type expression; `None` for a reference. Panics on an unknown form, so a
/// new kind of attribute in `colors.ts` is noticed here.
fn value_type(expr: &str) -> Option<Vt> {
    let e = expr.trim();
    Some(match e {
        "string" => Vt::Str,
        "boolean" => Vt::Bool,
        "Int" => Vt::Int,
        _ if e.starts_with("Ref<") => return None,
        _ if e.starts_with("Decimal<") => {
            let inner = e["Decimal<".len()..].trim_end_matches('>');
            let scale = inner.split(',').nth(1).expect("Decimal<p,s>").trim();
            Vt::Dec(scale.parse().expect("scale"))
        }
        _ if e.starts_with("Enum<") => Vt::Enum(quoted(e)),
        _ if e.starts_with("Text<") => Vt::Text(quoted(e)),
        _ if e.starts_with("Struct<{") && e.ends_with("}>") => {
            let inner = &e["Struct<{".len()..e.len() - 2];
            Vt::Struct(
                split_top(inner, ';')
                    .iter()
                    .filter_map(|f| field(f))
                    .collect(),
            )
        }
        _ => panic!("fake: unknown value type in colors.ts: {e}"),
    })
}

/// An attribute or struct field `@decorators name!: Type` / `name?: Type[]`; `None` for a
/// reference.
fn field(stmt: &str) -> Option<Field> {
    let words: Vec<&str> = stmt.split_whitespace().collect();
    let start = words.iter().position(|w| !w.starts_with('@'))?;
    let stmt = words[start..].join(" ");
    let (name, ty) = stmt.split_once(':').expect("name: Type");
    let required = !name.ends_with('?');
    let name = name.trim_end_matches(['!', '?']).trim().to_string();
    let ty = ty.trim();
    let (list, ty) = match ty.strip_suffix("[]") {
        Some(t) => (true, t),
        None => (false, ty),
    };
    Some(Field {
        name,
        required,
        list,
        vt: value_type(ty)?,
    })
}

/// The classes of `i3cm/types/colors.ts` with their attributes.
pub fn colors_types() -> &'static [TypeDef] {
    static TYPES: std::sync::OnceLock<Vec<TypeDef>> = std::sync::OnceLock::new();
    TYPES.get_or_init(|| {
        let text = without_comments(include_str!("../../../i3cm/types/colors.ts"));
        let mut out = Vec::new();
        for part in text.split("export ").skip(1) {
            let Some(head) = part.split('{').next().filter(|h| h.contains("class ")) else {
                continue;
            };
            let words: Vec<&str> = head.split_whitespace().collect();
            let at = words.iter().position(|w| *w == "class").expect("class");
            let name = words[at + 1];
            let parent = words
                .iter()
                .position(|w| *w == "extends")
                .map(|i| words[i + 1]);
            let body_start = part.find('{').expect("body") + 1;
            let mut depth = 1;
            let mut end = body_start;
            for (i, ch) in part[body_start..].char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    end = body_start + i;
                    break;
                }
            }
            let qualify = |n: &str| match n {
                "ModuleConfig" | "PersonSettings" => format!("base:{n}"),
                _ => format!("colors:{n}"),
            };
            out.push(TypeDef {
                name: qualify(name),
                parent: parent.map(qualify),
                fields: split_top(&part[body_start..end], ';')
                    .iter()
                    .filter_map(|f| field(f))
                    .collect(),
            });
        }
        out
    })
}

/// The attributes of type `ty` with those of its supertypes; `None` for a type `colors.ts` does
/// not declare.
fn attributes_of(ty: &str) -> Option<Vec<&'static Field>> {
    let mut t = colors_types().iter().find(|d| d.name == ty)?;
    let mut out: Vec<&Field> = t.fields.iter().collect();
    while let Some(p) = &t.parent {
        let Some(d) = colors_types().iter().find(|d| &d.name == p) else {
            break;
        };
        out.extend(d.fields.iter());
        t = d;
    }
    Some(out)
}

fn value_invalid(attr: &str, why: &str) -> String {
    kernel_error(
        "value.invalid",
        400,
        json!({ "attribute": attr, "reason": why }),
    )
}

/// A decimal as `rust_decimal` reads and prints it: an optional sign, digits, an optional point
/// with digits; no exponent. The digits after the point are kept as given.
fn decimal(text: &str) -> Option<(String, u32)> {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(d) => ("-", d),
        None => ("", text.strip_prefix('+').unwrap_or(text)),
    };
    let (int, frac) = match digits.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (digits, None),
    };
    let all = |x: &str| x.chars().all(|c| c.is_ascii_digit());
    if !all(int)
        || frac.is_some_and(|f| f.is_empty() || !all(f))
        || (int.is_empty() && frac.is_none())
    {
        return None;
    }
    let int = int.trim_start_matches('0');
    let int = if int.is_empty() { "0" } else { int };
    Some(match frac {
        Some(f) => (format!("{sign}{int}.{f}"), f.len() as u32),
        None => (format!("{sign}{int}"), 0),
    })
}

/// One value as the kernel's `normalize` (v0.12.8 `values.rs`) takes and stores it, or its
/// `value.invalid`.
pub fn normalize(vt: &Vt, attr: &str, v: &Value) -> Result<Value, String> {
    let s = || {
        v.as_str()
            .ok_or_else(|| value_invalid(attr, "string expected"))
    };
    Ok(match vt {
        Vt::Str => json!(s()?),
        Vt::Bool => json!(
            v.as_bool()
                .ok_or_else(|| value_invalid(attr, "boolean expected"))?
        ),
        Vt::Int => json!(
            v.as_i64()
                .ok_or_else(|| value_invalid(attr, "integer expected"))?
        ),
        Vt::Dec(scale) => {
            let text = match v {
                Value::String(t) => t.clone(),
                Value::Number(n) => n.to_string(),
                _ => return Err(value_invalid(attr, "decimal expected")),
            };
            let (d, places) =
                decimal(&text).ok_or_else(|| value_invalid(attr, "decimal expected"))?;
            if places > *scale {
                return Err(value_invalid(attr, "too many decimal places"));
            }
            json!(d)
        }
        Vt::Text(formats) => {
            let (format, content) = match v {
                Value::String(c) => (formats[0].clone(), c.clone()),
                Value::Object(o) => (
                    o.get("format")
                        .and_then(Value::as_str)
                        .unwrap_or(&formats[0])
                        .to_string(),
                    o.get("content")
                        .and_then(Value::as_str)
                        .ok_or_else(|| value_invalid(attr, "content missing"))?
                        .to_string(),
                ),
                _ => return Err(value_invalid(attr, "text expected")),
            };
            if !formats.contains(&format) {
                return Err(value_invalid(attr, "text format not allowed"));
            }
            json!({ "format": format, "content": content })
        }
        Vt::Enum(values) => {
            let x = s()?;
            if !values.iter().any(|e| e == x) {
                return Err(value_invalid(attr, "value not in enum"));
            }
            json!(x)
        }
        Vt::Struct(fields) => {
            let o = v
                .as_object()
                .ok_or_else(|| value_invalid(attr, "object expected"))?;
            let mut out = Map::new();
            for f in fields {
                match o.get(&f.name) {
                    Some(x) if !x.is_null() => {
                        out.insert(
                            f.name.clone(),
                            normalize(&f.vt, &format!("{attr}.{}", f.name), x)?,
                        );
                    }
                    _ if f.required => {
                        return Err(kernel_error(
                            "value.invalid",
                            400,
                            json!({
                                "attribute": attr, "reason": "struct field missing", "field": f.name
                            }),
                        ));
                    }
                    _ => {}
                }
            }
            if let Some(k) = o.keys().find(|k| !fields.iter().any(|f| &f.name == *k)) {
                return Err(kernel_error(
                    "value.invalid",
                    400,
                    json!({ "attribute": attr, "reason": "unknown struct field", "field": k }),
                ));
            }
            Value::Object(out)
        }
    })
}

/// The value of attribute `a` as the kernel stores it (`to_val`): `None` for `null` (absent),
/// `value.required` for `null` in a required attribute, a list element by element.
fn attribute_value(a: &Field, v: &Value) -> Result<Option<Value>, String> {
    if v.is_null() {
        if a.required {
            return Err(kernel_error(
                "value.required",
                400,
                json!({ "attribute": a.name }),
            ));
        }
        return Ok(None);
    }
    if a.list {
        let items = v
            .as_array()
            .ok_or_else(|| value_invalid(&a.name, "list expected"))?;
        return items
            .iter()
            .map(|x| normalize(&a.vt, &a.name, x))
            .collect::<Result<Vec<_>, _>>()
            .map(|l| Some(Value::Array(l)));
    }
    normalize(&a.vt, &a.name, v).map(Some)
}

/// The attributes of a write on an object of type `ty` as the kernel stores them: per attribute
/// its value, `None` to remove it. `attribute.unknown` for a name neither the type nor a
/// supertype declares (`named`: the type the write names). A type `colors.ts` does not declare
/// is taken as given.
fn write_values(
    ty: &str,
    named: &str,
    attrs: &Value,
) -> Result<Vec<(String, Option<Value>)>, String> {
    let fields = attributes_of(ty);
    let mut out = Vec::new();
    for (k, v) in attrs.as_object().into_iter().flatten() {
        let value = match &fields {
            None => (!v.is_null()).then(|| v.clone()),
            Some(fs) => {
                let a = fs.iter().find(|f| &f.name == k).ok_or_else(|| {
                    kernel_error(
                        "attribute.unknown",
                        400,
                        json!({ "type": named, "attribute": k }),
                    )
                })?;
                attribute_value(a, v)?
            }
        };
        out.push((k.clone(), value));
    }
    Ok(out)
}

/// The attributes of a new object as the kernel stores them; `null` means absent.
pub(crate) fn stored(ty: &str, attrs: &Value) -> Result<Map<String, Value>, String> {
    Ok(write_values(ty, ty, attrs)?
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
        .collect())
}

fn kernel_error(id: &str, status: u16, params: Value) -> String {
    json!({ "error_id": id, "description": id, "params": params, "status": status }).to_string()
}

impl Store {
    fn new_id(&mut self) -> String {
        self.next += 1;
        format!("00000000-0000-4000-8000-{:012x}", self.next)
    }

    /// Ids of live objects of a type, in id order.
    pub fn ids_of(&self, ty: &str) -> Vec<String> {
        self.objects
            .iter()
            .filter(|(_, o)| o.is(ty))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The id of the object with this key in this room.
    pub fn by_key(&self, room: &str, key: &str) -> Option<String> {
        self.objects
            .iter()
            .find(|(_, o)| {
                o.room == room && o.attrs.get("key").and_then(Value::as_str) == Some(key)
            })
            .map(|(id, _)| id.clone())
    }

    /// Whether `rights` grant `art` on one of the parts of object `id` ([`Store::can_as`]): its
    /// types, and their supertypes with a part of their own (`colors:Scheme`, `base:ModuleConfig`).
    pub fn can(&self, rights: &[Right], art: &str, id: &str) -> bool {
        self.objects.get(id).is_some_and(|o| {
            o.types().iter().any(|t| self.can_as(rights, art, id, t))
                || ["colors:Scheme", MODULE_CONFIG]
                    .iter()
                    .any(|t| o.is(t) && may(rights, art, t, &o.room))
        })
    }

    /// Whether `query` on type `ty` finds object `id`: read on that type or on one below it.
    fn found_as(&self, rights: &[Right], id: &str, ty: &str) -> bool {
        let types = self.objects[id].types();
        (ty == MODULE_CONFIG && self.can(rights, "read", id))
            || types
                .iter()
                .any(|t| is_a(t, ty) && self.can_as(rights, "read", id, t))
    }

    /// Whether `rights` grant `art` on object `id` as type `ty`: on the type in the object's room,
    /// or, for a part that inherits the rights of its whole (`colors:Logo`), any art but `create`
    /// on the whole.
    pub fn can_as(&self, rights: &[Right], art: &str, id: &str, ty: &str) -> bool {
        let Some(o) = self.objects.get(id) else {
            return false;
        };
        if may(rights, art, ty, &o.room) {
            return true;
        }
        art != "create"
            && ty == "colors:Logo"
            && o.links
                .get("colors:Logo.scheme")
                .and_then(|w| w.first())
                .is_some_and(|w| w != id && self.can(rights, art, w))
    }

    /// Whether `rights` let the whole object `id` be deleted: by `delete` on one explicit type it has
    /// had since its creation and that is no facet, or on `*`.
    pub fn may_delete(&self, rights: &[Right], id: &str) -> bool {
        let Some(o) = self.objects.get(id) else {
            return false;
        };
        let counts = |t: &String| t != FACET && !o.later.contains(t);
        may(rights, "delete", "*", &o.room)
            || o.types()
                .iter()
                .any(|t| counts(t) && self.can_as(rights, "delete", id, t))
    }

    /// The ends object `id` has by its type, each with every object linked there, in the order
    /// the links were made at a holder end and in id order of the holders at a target end.
    pub fn ends_of(&self, id: &str) -> BTreeMap<String, Vec<String>> {
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let Some(o) = self.objects.get(id) else {
            return out;
        };
        for (name, holder, target, ..) in REFERENCES {
            if o.is(holder) {
                let end = name.rsplit('.').next().unwrap_or(name).to_string();
                out.entry(end)
                    .or_default()
                    .extend(o.links.get(name).into_iter().flatten().cloned());
            }
            if o.is(target) {
                let linked: Vec<String> = self
                    .objects
                    .iter()
                    .flat_map(|(h, p)| {
                        let n = p
                            .links
                            .get(name)
                            .map_or(0, |ts| ts.iter().filter(|t| *t == id).count());
                        std::iter::repeat_n(h.clone(), n)
                    })
                    .collect();
                out.entry(target_end(name).unwrap_or_default().to_string())
                    .or_default()
                    .extend(linked);
            }
        }
        let source = o.links.get(CLONED_FROM).cloned().unwrap_or_default();
        out.insert("clonedFrom".into(), source);
        let from = |p: &Obj| {
            p.links
                .get(CLONED_FROM)
                .is_some_and(|s| s.contains(&id.into()))
        };
        let clones = self.objects.iter().filter(|(_, p)| from(p));
        out.insert("clones".into(), clones.map(|(c, _)| c.clone()).collect());
        out
    }

    /// The view of an object, as `get` and `query` answer it; `rooms` names the object's room only
    /// when the caller may read the room ([`names_rooms`]), as in the kernel. With `references`
    /// (the rights of the caller) the filled ends of the object whose other objects the caller may
    /// read, at most [`REFS_PER_END`] each, and `referencesTruncated` for the ends with more, as
    /// `get` names them and `query` with `"references": true`; `None`: no `references`.
    pub fn view(&self, id: &str, rooms: bool, references: Option<&[Right]>) -> Value {
        let o = &self.objects[id];
        let mut parts = Vec::new();
        if o.is("colors:Scheme") {
            let (mine, rest): (Map<String, Value>, Map<String, Value>) = o
                .attrs
                .clone()
                .into_iter()
                .partition(|(k, _)| SCHEME_ATTRIBUTES.contains(&k.as_str()));
            parts.push(json!({ "type": "colors:Scheme", "attributes": mine }));
            parts.push(json!({ "type": o.ty, "attributes": rest }));
        } else {
            parts.push(json!({ "type": o.ty, "attributes": o.attrs }));
        }
        for (ty, own) in &o.also {
            parts.push(json!({ "type": ty, "attributes": own }));
        }
        let types: Vec<Value> = o
            .types()
            .iter()
            .map(|t| json!({ "type": t, "implied": false }))
            .collect();
        let mut v = json!({
            "id": id, "room": if rooms { json!(o.room) } else { Value::Null },
            "rooms": if rooms { json!([o.room]) } else { json!([]) },
            "types": types,
            "parts": parts, "frozen": o.frozen, "_version": o.version,
            "created_by": o.created_by,
        });
        if o.is("colors:Logo") {
            v["content"] = match &o.content {
                Some((mt, bytes)) => {
                    json!({ "mediaType": mt, "size": bytes.len(), "filename": null })
                }
                None => Value::Null,
            };
        }
        if let Some(rights) = references {
            let mut references = Map::new();
            let mut cut = Vec::new();
            for (end, ids) in self.ends_of(id) {
                let more = ids.len() > REFS_SCANNED;
                let mut seen: Vec<String> = ids
                    .into_iter()
                    .take(REFS_SCANNED)
                    .filter(|t| self.can(rights, "read", t))
                    .collect();
                if more || seen.len() > REFS_PER_END {
                    seen.truncate(REFS_PER_END);
                    cut.push(end.clone());
                }
                if !seen.is_empty() {
                    references.insert(end, json!(seen));
                }
            }
            v["references"] = Value::Object(references);
            if !cut.is_empty() {
                v["referencesTruncated"] = json!(cut);
            }
        }
        v
    }

    /// [`Store::view`] for the holder of `rights`, as the kernel's: only the parts whose type they may
    /// read (a right on `colors:BaseScheme` does not show the part `colors:Scheme`, nor the other way
    /// round), the types one of whose parts, their own or a supertype's, is among these, and the content
    /// only with `read` on `colors:Logo`.
    pub fn view_for(
        &self,
        id: &str,
        rights: &[Right],
        rooms: bool,
        references: Option<&[Right]>,
    ) -> Value {
        let mut v = self.view(id, rooms, references);
        let o = &self.objects[id];
        let ty = |x: &Value| x["type"].as_str().unwrap_or_default().to_string();
        let parts = v["parts"].as_array_mut().expect("parts");
        if o.is(MODULE_CONFIG) {
            parts.push(json!({ "type": MODULE_CONFIG, "attributes": {} }));
        }
        parts.retain(|p| self.can_as(rights, "read", id, &ty(p)));
        let seen: Vec<String> = parts.iter().map(ty).collect();
        let types = v["types"].as_array_mut().expect("types");
        types.retain(|t| seen.iter().any(|part| is_a(&ty(t), part)));
        if !seen.iter().any(|t| t == "colors:Logo") {
            v.as_object_mut().expect("view").remove("content");
        }
        v
    }

    /// What the objects `written` share in `@uniqueIn("room")` (the `key` of a scheme) with
    /// another object in their room, in the form of the kernel's `conflicts`; `id` only for an
    /// object the caller may read.
    fn conflicts(&self, written: &[String], rights: &[Right]) -> Vec<Value> {
        let mut out = Vec::new();
        for id in written {
            let Some(o) = self.objects.get(id) else {
                continue;
            };
            let Some(k) = o.attrs.get("key").and_then(Value::as_str) else {
                continue;
            };
            for (other, p) in &self.objects {
                if other != id
                    && p.room == o.room
                    && p.is("colors:Scheme")
                    && p.attrs.get("key").and_then(Value::as_str) == Some(k)
                {
                    let mut c = json!({
                        "error_id": "integrity.not_unique", "object": id, "type": "colors:Scheme",
                        "attribute": "key", "room": o.room,
                    });
                    if self.can(rights, "read", other) {
                        c["id"] = json!(other);
                    }
                    out.push(c);
                }
            }
        }
        out
    }

    /// A write to `id` that touches a frozen object: `Ok(true)` when it is left out (lifecycle).
    fn frozen(&mut self, id: &str, lifecycle: bool) -> Result<bool, String> {
        if self.objects.get(id).is_some_and(|o| o.frozen) {
            if lifecycle {
                self.frozen_skipped += 1;
                return Ok(true);
            }
            return Err(kernel_error("object.frozen", 409, json!({ "id": id })));
        }
        Ok(false)
    }

    /// One live configuration per tenant: a unique index of the kernel's, so the operation that
    /// writes a second one fails, before any hook of phase `commit`.
    fn one_config(&self) -> Result<(), String> {
        if self.ids_of("colors:Config").len() > 1 {
            return Err(kernel_error(
                "config.exists",
                409,
                json!({ "type": "colors:Config" }),
            ));
        }
        Ok(())
    }

    /// Records what an operation of `who` did to object `id`, which carries `types` before or after.
    fn note(&mut self, id: &str, types: Vec<String>, kind: &'static str, who: &str) {
        let c = self.changes.entry(id.into()).or_default();
        c.types.extend(types);
        c.kinds.insert(kind);
        c.by.insert(who.into());
        c.deleted |= kind == "delete";
    }

    /// The wholes of object `id`: the scheme a logo is linked to (one level, no scheme is a part).
    fn wholes(&self, id: &str) -> Vec<String> {
        let links = self.objects.get(id).map(|o| &o.links);
        links
            .and_then(|l| l.get("colors:Logo.scheme"))
            .cloned()
            .unwrap_or_default()
    }

    /// A part of `wholes` changed: each gets the kind `part` and, unless frozen, a new version.
    fn part_changed(&mut self, wholes: &[String], who: &str) {
        let txn = self.txn;
        for w in wholes {
            let Some(o) = self.objects.get_mut(w) else {
                continue;
            };
            if !o.frozen {
                o.version = txn;
            }
            let types = o.types();
            self.note(w, types, "part", who);
        }
    }

    /// The checks the kernel runs at the end of an order, over the objects the order wrote
    /// (`txn`): unique keys per room, required references and cardinalities.
    fn check_end(&self, txn: u64) -> Result<(), String> {
        let touched = |o: &Obj| o.version == txn;
        for (id, o) in self.objects.iter().filter(|(_, o)| touched(o)) {
            let Some(k) = o.attrs.get("key").and_then(Value::as_str) else {
                continue;
            };
            if let Some((existing, _)) = self.objects.iter().find(|(other, p)| {
                *other != id
                    && p.room == o.room
                    && p.is("colors:Scheme")
                    && p.attrs.get("key").and_then(Value::as_str) == Some(k)
            }) {
                return Err(kernel_error(
                    "integrity.not_unique",
                    409,
                    json!({ "existing": existing, "attribute": "key", "value": k }),
                ));
            }
        }
        // what still names an object the order deleted (the kernel's `check_referenced`)
        let live = |(holder, ..): &&(String, String, String)| {
            self.objects.get(holder).is_some_and(|o| !o.frozen)
        };
        let blockers: Vec<Value> = self
            .cut
            .iter()
            .filter(live)
            .map(|(holder, name, target)| {
                // of a clone's link to its source the clone's own type (kernel 0.13.0-beta.2)
                let own = self.objects.get(holder).map_or("*", |o| o.ty.as_str());
                let ty = REFERENCES.iter().find(|r| r.0 == name).map_or(own, |r| r.1);
                let field = name.rsplit(['.', ':']).next();
                json!({ "object": holder, "type": ty, "field": field, "target": target })
            })
            .collect();
        if !blockers.is_empty() {
            let params =
                json!({ "total": blockers.len(), "blockers": blockers, "more_hidden": false });
            return Err(kernel_error("object.referenced", 409, params));
        }
        // what a clone left empty (the kernel's `check_cloned`)
        for (id, o) in self
            .objects
            .iter()
            .filter(|(id, _)| self.cloned.contains_key(*id))
        {
            let empty = |f: &&Field| f.required && !o.attrs.contains_key(&f.name);
            if let Some(f) = attributes_of(&o.ty).into_iter().flatten().find(empty) {
                let params = json!({ "attribute": f.name, "type": o.ty, "id": id });
                return Err(kernel_error("value.required", 400, params));
            }
        }
        // every violation in one list, object by object, as the kernel's `check_end_state`
        let mut violations = Vec::new();
        for (id, o) in &self.objects {
            for (name, holder, target, list, required, most, target_end) in REFERENCES {
                let end = name.rsplit('.').next().unwrap_or(name);
                let held = o.links.get(name).map_or(0, Vec::len);
                let mut outside = |end: &str, n: usize, min: usize, max: Option<usize>| {
                    if n < min || max.is_some_and(|m| n > m) {
                        violations.push(json!({
                            "error_id": "cardinality.violated", "object": id, "end": end,
                            "reference": name, "count": n, "min": min, "max": max,
                        }));
                    }
                };
                if o.is(holder) && touched(o) {
                    outside(end, held, usize::from(required), (!list).then_some(1));
                }
                let holders = || {
                    let all = self.objects.values().flat_map(|h| {
                        let ts = h.links.get(name).into_iter().flatten();
                        ts.filter(|t| *t == id).map(move |_| h)
                    });
                    all.collect::<Vec<&Obj>>()
                };
                if most.is_some() && o.is(target) {
                    let hs = holders();
                    if touched(o) || hs.iter().any(|h| touched(h)) {
                        outside(target_end, hs.len(), 0, most);
                    }
                }
                // links that need a type the order took off
                if self.detached.contains(id) {
                    let mut lost = |end: &str, n: usize, need: &str| {
                        if n > 0 && !o.is(need) {
                            violations.push(json!({
                                "error_id": "reference.type_lost", "object": id,
                                "reference": name, "end": end, "count": n, "type": need,
                            }));
                        }
                    };
                    lost(end, held, holder);
                    lost(target_end, holders().len(), target);
                }
            }
        }
        if violations.is_empty() {
            return Ok(());
        }
        Err(kernel_error(
            "integrity.violated",
            409,
            json!({ "violations": violations }),
        ))
    }
}

#[derive(Clone)]
pub struct Fake {
    pub state: Rc<RefCell<State>>,
    pub me: String,
}

/// An explicit transaction: the objects its requests wrote, each as it was committed then and as the
/// transaction leaves it (`None` for no object), and what the requests changed.
#[derive(Default)]
pub struct Tx {
    objects: BTreeMap<String, (Option<Obj>, Option<Obj>)>,
    changes: BTreeMap<String, Changed>,
    cut: Vec<(String, String, String)>,
}

fn parsed(r: Result<String, String>) -> Result<Value, Value> {
    let parse = |s: String| serde_json::from_str::<Value>(&s).expect("JSON");
    r.map(parse).map_err(parse)
}

impl Tx {
    /// What is committed with the work of the transaction over it.
    fn view(&self, committed: &Store) -> Store {
        let mut s = committed.clone();
        for (id, (was, now)) in &self.objects {
            let held = s.objects.get(id) == was.as_ref();
            assert!(held, "the kernel refuses this write: lock.held on {id}");
            match now {
                Some(o) => s.objects.insert(id.clone(), o.clone()),
                None => s.objects.remove(id),
            };
        }
        s
    }

    /// One request of `who` with `ops`. A refusal aborts the whole transaction in the kernel: it is
    /// empty afterwards.
    pub fn request(&mut self, f: &Fake, who: &str, ops: Value) -> Result<Value, Value> {
        let committed = f.store();
        {
            let mut s = f.state.borrow_mut();
            s.store = self.view(&committed);
            s.in_tx = true;
        }
        let h = f.as_(who);
        let answer = parsed(h.end(h.order(&ops.to_string())));
        let mut s = f.state.borrow_mut();
        s.in_tx = false;
        let mut after = std::mem::replace(&mut s.store, committed);
        if answer.is_err() {
            *self = Tx::default();
            return answer;
        }
        // no id is given twice
        s.store.next = after.next;
        // also the objects a deleted one took a link from
        let ids: BTreeSet<String> = s
            .store
            .objects
            .keys()
            .chain(after.objects.keys())
            .cloned()
            .collect();
        for id in &ids {
            let was = s.store.objects.get(id).cloned();
            let now = after.objects.get(id).cloned();
            if was != now {
                self.objects.entry(id.clone()).or_insert((was, None)).1 = now;
            }
        }
        self.cut.append(&mut after.cut);
        for (id, c) in std::mem::take(&mut after.changes) {
            let into = self.changes.entry(id).or_default();
            into.types.extend(c.types);
            into.kinds.extend(c.kinds);
            into.attached.extend(c.attached);
            into.detached.extend(c.detached);
            into.by.extend(c.by);
            into.deleted = c.deleted;
        }
        answer
    }

    /// The end without its commit, a dry run or one that ran into a lock: the hooks of phase `transaction` on
    /// what is committed now with the work of the transaction over it, then the kernel's checks at
    /// the end of an order over every object the transaction wrote.
    pub fn check(&self, f: &Fake) -> Result<(), Value> {
        let mut end = self.view(&f.store());
        end.changes = self.changes.clone();
        end.cut = self.cut.clone();
        f.state.borrow_mut().open = Some(end.clone());
        let hooks = f.state.borrow().hooks;
        let r = if hooks {
            f.transaction_hooks(&end)
        } else {
            Ok(())
        };
        f.state.borrow_mut().open = None;
        let r = r.and_then(|()| {
            end.txn += 1;
            for id in self.objects.keys() {
                if let Some(o) = end.objects.get_mut(id) {
                    o.version = end.txn;
                }
            }
            let lost = self.changes.iter().filter(|(_, c)| !c.detached.is_empty());
            end.detached = lost.map(|(id, _)| id.clone()).collect();
            end.check_end(end.txn)
        });
        r.map_err(|e| serde_json::from_str(&e).expect("JSON"))
    }

    /// The end: refused by a hook, nothing of the transaction stays.
    pub fn end(self, f: &Fake) -> Result<(), Value> {
        self.check(f)?;
        let end = self.view(&f.store());
        f.state.borrow_mut().store = end;
        Ok(())
    }
}

impl Fake {
    /// A tenant with the module's rooms and nothing in them; the handle acts as `me`, and its
    /// orders are lifecycle orders.
    pub fn tenant(me: &str) -> Fake {
        Fake {
            state: Rc::new(RefCell::new(State {
                may_impersonate: true,
                lifecycle: true,
                hooks: true,
                modules: json!([
                    { "name": "base", "active": true, "mandatory": true, "color": null },
                    { "name": "tasks", "active": true, "mandatory": true, "color": { "start": 1 } },
                    { "name": "colors", "active": true, "mandatory": true, "color": { "start": 22 } },
                    { "name": "mail", "active": false, "mandatory": false, "color": { "start": 9 } },
                ]),
                ..State::default()
            })),
            me: me.into(),
        }
    }

    fn log(&self, function: &'static str, arg: impl Into<String>) {
        let call = Call {
            who: self.me.clone(),
            function,
            arg: arg.into(),
        };
        let mut s = self.state.borrow_mut();
        if s.in_hook {
            s.hook_calls.push(call);
        } else {
            s.calls.push(call);
        }
    }

    /// Runs hook operation `op` as `me`, on a handle that writes in phase `after` and only reads in the
    /// others; a refusal carries `params.hook`. A module that is held refuses the order instead.
    fn run_hook(&self, me: &str, op: &str, params: Value) -> Result<(), String> {
        if self.state.borrow().held {
            return Err(kernel_error(
                "module.upgrade_pending",
                409,
                json!({ "module": "colors", "hook": format!("colors:{op}") }),
            ));
        }
        let was = {
            let mut s = self.state.borrow_mut();
            let was = (s.in_hook, s.hook_writes);
            (s.in_hook, s.hook_writes) = (true, params["phase"] == "after");
            was
        };
        let r = crate::run(&self.as_(me), op, &params.to_string());
        {
            let mut s = self.state.borrow_mut();
            (s.in_hook, s.hook_writes) = was;
        }
        r.map(|_| ())
            .map_err(|e| match serde_json::from_str::<Value>(&e) {
                Ok(mut v) if v.is_object() => {
                    if !v["params"].is_object() {
                        v["params"] = json!({});
                    }
                    v["params"]["hook"] = json!(format!("colors:{op}"));
                    v.to_string()
                }
                _ => e,
            })
    }

    /// The hooks of phase `commit` for the events of an order, as the kernel notes them: once per
    /// operation and object, in the order of their first event, every event in `triggers`.
    fn commit_hooks(&self, me: &str, store: &Store) -> Result<(), String> {
        let mut noted: Vec<(String, String, Value)> = Vec::new();
        for (id, on, types, end) in &store.events {
            let mut seen: Vec<(String, String)> = Vec::new();
            for h in hooks_for(on, "commit", types, end.as_ref().map(|l| l.0.as_str())) {
                if seen.contains(&(h.op.clone(), h.ty.clone())) {
                    continue;
                }
                seen.push((h.op.clone(), h.ty.clone()));
                let mut p = json!({ "phase": "commit", "on": on, "type": h.ty, "id": id, "textType": null });
                if let Some((end, other, reference)) = end {
                    p = json!({
                        "phase": "commit", "on": on, "type": h.ty, "id": id,
                        "end": end, "other": other, "reference": reference,
                    });
                }
                if let Some(source) = store.cloned.get(id).filter(|_| on == "create") {
                    p["clonedFrom"] = json!(source);
                }
                match noted.iter_mut().find(|(op, i, _)| *op == h.op && i == id) {
                    Some((_, _, params)) => {
                        params["triggers"].as_array_mut().expect("triggers").push(p)
                    }
                    None => {
                        let mut params = p.clone();
                        params["triggers"] = json!([p]);
                        noted.push((h.op.clone(), id.clone(), params));
                    }
                }
            }
        }
        for (op, _, params) in noted {
            self.run_hook(me, &op, params)?;
        }
        Ok(())
    }

    /// The hooks of phase `transaction`, after those of phase `commit`, as the module's first carrier.
    fn transaction_hooks(&self, store: &Store) -> Result<(), String> {
        for (op, params) in transaction_calls(&manifest_hooks(), &store.changes) {
            self.run_hook(CARRIER, &op, params)?;
        }
        Ok(())
    }

    /// Puts an object into the tenant directly, without hooks or checks.
    pub fn put(&self, ty: &str, room: &str, attrs: Value, frozen: bool) -> String {
        let mut s = self.state.borrow_mut();
        let store = &mut s.store;
        let id = store.new_id();
        store.txn += 1;
        let version = store.txn;
        store.objects.insert(
            id.clone(),
            Obj {
                ty: ty.into(),
                also: BTreeMap::new(),
                room: room.into(),
                attrs: stored(ty, &attrs)
                    .unwrap_or_else(|e| panic!("fake: put of invalid values: {e}")),
                links: BTreeMap::new(),
                frozen,
                version,
                content: None,
                created_by: CARRIER.into(),
                later: BTreeSet::new(),
            },
        );
        id
    }

    /// Puts an object into the tenant as given (`null` left out), without the kernel's value
    /// checks: for states a write through the kernel could not reach, such as a scheme of a newer
    /// catalog.
    pub fn put_raw(&self, ty: &str, room: &str, attrs: Value) -> String {
        let id = self.put(ty, room, json!({}), false);
        let raw: Map<String, Value> = attrs
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        self.state
            .borrow_mut()
            .store
            .objects
            .get_mut(&id)
            .expect("object")
            .attrs = raw;
        id
    }

    /// Links `from` to `to` directly.
    pub fn put_link(&self, reference: &str, from: &str, to: &str) {
        let mut s = self.state.borrow_mut();
        let o = s.store.objects.get_mut(from).expect("object");
        o.links.entry(reference.into()).or_default().push(to.into());
    }

    pub fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }

    /// What is committed.
    pub fn store(&self) -> Store {
        self.state.borrow().store.clone()
    }

    /// A handle on the same tenant acting as `me`.
    pub fn as_(&self, me: &str) -> Fake {
        Fake {
            state: self.state.clone(),
            me: me.into(),
        }
    }

    /// The end of an operation that answered `result`, as the kernel ends its order: an error
    /// discards the open order; after a refused `order` call the operation fails with that
    /// refusal; otherwise the checks at the end of the order run over everything the operation
    /// wrote, and the order is kept only if they pass.
    pub fn end(&self, result: Result<String, String>) -> Result<String, String> {
        let (open, aborted) = {
            let mut s = self.state.borrow_mut();
            (s.open.take(), s.aborted.take())
        };
        let out = result?;
        if let Some(e) = aborted {
            return Err(e);
        }
        if let Some(mut store) = open {
            if self.state.borrow().hooks {
                // the hooks read the end state of the open order
                self.state.borrow_mut().open = Some(store.clone());
                let in_tx = self.state.borrow().in_tx;
                let r = self.commit_hooks(&self.me, &store).and_then(|()| {
                    if in_tx {
                        return Ok(());
                    }
                    self.transaction_hooks(&store)
                });
                self.state.borrow_mut().open = None;
                r?;
            }
            store.events.clear();
            if !self.state.borrow().in_tx {
                store.changes.clear();
            }
            // a request of a transaction leaves these checks to the end ([`Tx::check`])
            if !self.state.borrow().in_tx {
                store.check_end(store.txn)?;
                store.cut.clear();
            }
            store.created.clear();
            store.cloned.clear();
            store.detached.clear();
            self.state.borrow_mut().store = store;
        }
        Ok(out)
    }

    /// Ends an `order` call with an error: the whole open order is gone.
    fn abort(&self, e: String) -> String {
        let mut s = self.state.borrow_mut();
        s.open = None;
        s.aborted = Some(e.clone());
        e
    }

    /// The rights of the handle's identity: its profile in the manifest and any extra ones.
    pub fn rights(&self) -> Vec<Right> {
        let mut rights = profile_rights(profile_of(&self.me));
        if is_person(&self.me) {
            rights.push(self_right(&self.me));
        }
        let s = self.state.borrow();
        rights.extend(
            s.extra_rights
                .iter()
                .filter(|(who, _)| *who == self.me)
                .map(|(_, r)| r.clone()),
        );
        rights
    }

    /// The view of an object as the handle's identity reads it.
    pub fn view(&self, id: &str) -> Value {
        self.store().view(id, names_rooms(&self.rights()), None)
    }

    fn answer(&self, key: &str) -> Option<String> {
        self.state.borrow().answers.get(key).cloned()
    }

    /// The hooks of phase `before` on `on` for `types` of object `id` (all of them for `create`, which
    /// has no id yet, and `delete`, the one named for `attach` and `detach`), before the operation,
    /// before its rights and frozen checks, on the state `s` the call has reached. `op` is the
    /// operation as hooks see it, `source` the source of an object of a clone.
    fn before(
        &self,
        s: &Store,
        on: &str,
        types: &[String],
        id: Option<&str>,
        op: &Value,
        source: Option<&str>,
    ) -> Result<(), String> {
        if !self.state.borrow().hooks {
            return Ok(());
        }
        let hooks = hooks_for(on, "before", types, None);
        if !hooks.is_empty() {
            self.state.borrow_mut().open = Some(s.clone());
        }
        for h in hooks {
            let params = typed_params("before", on, &h, id, op, source);
            self.run_hook(&self.me, &h.op, params)?;
        }
        Ok(())
    }

    /// The hooks of phase `after` on `create` for `types` of object `id`: they write into the order, and
    /// the call goes on with what they left.
    fn after(
        &self,
        s: &mut Store,
        types: &[String],
        id: &str,
        op: &Value,
        source: Option<&str>,
    ) -> Result<(), String> {
        if !self.state.borrow().hooks {
            return Ok(());
        }
        for h in hooks_for("create", "after", types, None) {
            self.state.borrow_mut().open = Some(s.clone());
            let params = typed_params("after", "create", &h, Some(id), op, source);
            self.run_hook(&self.me, &h.op, params)?;
            let st = self.state.borrow();
            *s = match (&st.open, &st.aborted) {
                (Some(open), None) => open.clone(),
                (_, e) => return Err(e.clone().expect("the error of the hook's order")),
            };
        }
        Ok(())
    }

    /// The objects a clone of `src` makes, the object itself first, and what the answer reports of it (the
    /// kernel's `clone_plan`). `room`: the room the operation names.
    fn clone_plan(
        &self,
        s: &Store,
        src: &str,
        room: Option<String>,
    ) -> Result<(Vec<(String, Obj)>, Value), String> {
        let rights = self.rights();
        let no_clone = |params: Value| kernel_error("object.no_clone", 409, params);
        let unknown = || kernel_error("object.not_found", 404, json!({ "id": src }));
        let source = s.objects.get(src).ok_or_else(unknown)?;
        if source.is(MODULE_CONFIG) || source.is("base:PersonSettings") {
            return Err(no_clone(json!({ "id": src, "type": source.ty })));
        }
        let whole = s.wholes(src).first().cloned();
        let lies = match (&whole, &room) {
            (Some(_), Some(_)) => {
                return Err(kernel_error(
                    "clone.room_at_part",
                    400,
                    json!({ "id": src }),
                ));
            }
            (Some(w), None) => s.objects[w].room.clone(),
            (None, r) => r.clone().unwrap_or_default(),
        };
        let parts = s
            .objects
            .keys()
            .filter(|p| s.wholes(p).contains(&src.into()));
        let (mut out, mut unreadable) = (Vec::new(), 0);
        for id in std::iter::once(src).chain(parts.map(String::as_str)) {
            let o = &s.objects[id];
            // a type comes along only with all of its parts
            let reads = |t: &String| {
                s.can_as(&rights, "read", id, t)
                    && (!is_a(t, "colors:Scheme") || may(&rights, "read", "colors:Scheme", &o.room))
            };
            let (keep, leave): (Vec<String>, Vec<String>) = o.types().into_iter().partition(reads);
            unreadable += leave.len();
            if keep.is_empty() {
                if id == src {
                    return Err(no_clone(json!({ "id": src })));
                }
                continue;
            }
            let mut copy = o.clone();
            leave.iter().for_each(|t| copy.drop_type(t));
            // unique per room
            copy.attrs.remove("key");
            // the module's references are marked `@noClone` or lead from a part to its whole
            copy.links = BTreeMap::new();
            if id == src {
                copy.links.insert(CLONED_FROM.into(), vec![src.into()]);
            }
            if !copy.is("colors:Logo") {
                copy.content = None;
            }
            (copy.room, copy.frozen, copy.version) = (lies.clone(), false, s.txn);
            copy.created_by = self.me.clone();
            copy.later.clear();
            out.push((id.to_string(), copy));
        }
        if let Some(w) = whole {
            out[0].1.links.insert("colors:Logo.scheme".into(), vec![w]);
        }
        let report = json!({
            "from": src, "parts": out.len() - 1,
            "omitted": { "unreadable": unreadable, "deletedLinks": [], "noClone": [] },
        });
        Ok((out, report))
    }

    fn apply(&self, ops: &[Value]) -> Result<Value, String> {
        let lifecycle = self.state.borrow().lifecycle;
        let mut s = {
            let st = self.state.borrow();
            match &st.open {
                Some(open) => open.clone(),
                None => {
                    let mut s = st.store.clone();
                    s.txn += 1;
                    s
                }
            }
        };
        let txn = s.txn;
        let rights = self.rights();
        let mut written: Vec<String> = Vec::new();
        let mut local: BTreeMap<String, String> = BTreeMap::new();
        let mut freeze = Vec::new();
        let mut cloned = Map::new();
        let resolve = |local: &BTreeMap<String, String>, v: &Value| -> String {
            let x = v.as_str().unwrap_or_default();
            local.get(x).cloned().unwrap_or_else(|| x.to_string())
        };
        let denied = |what: &str, id: &str| {
            kernel_error("rights.denied", 404, json!({ "art": what, "id": id }))
        };
        let not_found = |id: &str| kernel_error("object.not_found", 404, json!({ "id": id }));
        // a right missing on an object the identity cannot read (the kernel's `hidden`)
        let hidden = |s: &Store, art: &str, id: &str| match s.can(&rights, "read", id) {
            false if !s.created.contains(id) => not_found(id),
            _ => denied(art, id),
        };
        let read_first = !self.state.borrow().read_late;
        // what the order found readable so far (the kernel's `check_visible`)
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for op in ops {
            let kind = op["op"].as_str().unwrap_or_default();
            if read_first {
                let keep = !matches!(kind, "delete" | "unlink");
                if !keep {
                    seen.clear();
                }
                let reads = |x: &str| s.created.contains(x) || s.can(&rights, "read", x);
                let by_link = op["id"].as_str().and_then(|x| x.split_once('/'));
                let named = match kind {
                    "create" => vec![],
                    "link" => vec![resolve(&local, &op["from"]), resolve(&local, &op["to"])],
                    "unlink" if by_link.is_some() => {
                        if !by_link.is_some_and(|(a, b)| reads(a) || reads(b)) {
                            return Err(kernel_error("reference.not_found", 404, json!({})));
                        }
                        vec![]
                    }
                    _ => vec![resolve(&local, &op["id"])],
                };
                for x in named {
                    if !seen.contains(&x) && !reads(&x) {
                        return Err(not_found(&x));
                    }
                    if keep {
                        seen.insert(x);
                    }
                }
            }
            match kind {
                "create" => {
                    let room = room_id(&resolve(&local, &op["room"]));
                    let types = op["types"].as_object().cloned().unwrap_or_default();
                    let Some(first) = types.keys().next().cloned() else {
                        return Err(kernel_error("order.no_types", 400, json!({})));
                    };
                    let named: Vec<String> = types.keys().cloned().collect();
                    self.before(&s, "create", &named, None, op, None)?;
                    if types.keys().any(|ty| !may(&rights, "create", ty, &room)) {
                        // a caller who cannot read the room gets the answer for an unknown one (the
                        // kernel's `at_room`, from 0.13.0-alpha.2 on)
                        if read_first && !op["room"].is_null() && !names_rooms(&rights) {
                            return Err(kernel_error("room.unknown", 404, json!({ "room": room })));
                        }
                        return Err(denied("create", &room));
                    }
                    let mut o = Obj {
                        ty: first.clone(),
                        also: types
                            .keys()
                            .filter(|ty| **ty != first)
                            .map(|ty| (ty.clone(), Map::new()))
                            .collect(),
                        room,
                        attrs: Map::new(),
                        links: BTreeMap::new(),
                        frozen: false,
                        version: txn,
                        content: None,
                        created_by: self.me.clone(),
                        later: BTreeSet::new(),
                    };
                    for (ty, attrs) in &types {
                        o.set(ty, write_values(ty, ty, attrs)?);
                    }
                    let id = s.new_id();
                    s.events
                        .push((id.clone(), "create".into(), o.types(), None));
                    s.note(&id, o.types(), "create", &self.me);
                    s.objects.insert(id.clone(), o);
                    s.created.insert(id.clone());
                    s.one_config()?;
                    written.push(id.clone());
                    local.insert(op["ref"].as_str().unwrap_or_default().into(), id.clone());
                    self.after(&mut s, &named, &id, op, None)?;
                }
                "clone" => {
                    let name = op["ref"].as_str().unwrap_or_default().to_string();
                    if name == "cloned" {
                        return Err(kernel_error("order.bad_local", 400, json!({ "ref": name })));
                    }
                    let room = op["room"].as_str();
                    let room = room.map(|_| room_id(&resolve(&local, &op["room"])));
                    let src = resolve(&local, &op["id"]);
                    let named = room.is_some();
                    let (steps, report) = self.clone_plan(&s, &src, room)?;
                    let mut root: Option<String> = None;
                    for (from, mut o) in steps {
                        let types = o.types();
                        let given = op["types"].as_object().filter(|_| root.is_none());
                        for (ty, values) in given.into_iter().flatten() {
                            if !types.contains(ty) {
                                let params = json!({ "type": ty });
                                return Err(kernel_error("clone.unknown_type", 400, params));
                            }
                            // `null` empties a required value too: the end state is checked
                            let mut set = values.clone();
                            if let Some(set) = set.as_object_mut() {
                                set.retain(|_, v| !v.is_null());
                            }
                            let nulls = values.as_object().into_iter().flatten();
                            let nulls = nulls.filter(|(_, v)| v.is_null());
                            o.set(ty, nulls.map(|(k, _)| (k.clone(), None)).collect());
                            o.set(ty, write_values(ty, ty, &set)?);
                        }
                        let mut seen = json!({
                            "op": "create", "room": o.room, "types": types_with_values(&o),
                        });
                        if root.is_none() {
                            seen["ref"] = json!(name);
                        }
                        self.before(&s, "create", &types, None, &seen, Some(&from))?;
                        let part = o.is("colors:Scheme").then(|| "colors:Scheme".to_string());
                        let mut needed = types.iter().chain(&part);
                        if needed.any(|ty| !may(&rights, "create", ty, &o.room)) {
                            if named && !names_rooms(&rights) {
                                let params = json!({ "room": o.room });
                                return Err(kernel_error("room.unknown", 404, params));
                            }
                            return Err(denied("create", &o.room));
                        }
                        let id = s.new_id();
                        match &root {
                            Some(whole) => {
                                let whole = vec![whole.clone()];
                                o.links.insert("colors:Logo.scheme".into(), whole);
                            }
                            None => {
                                local.insert(name.clone(), id.clone());
                                root = Some(id.clone());
                            }
                        }
                        s.events
                            .push((id.clone(), "create".into(), types.clone(), None));
                        s.note(&id, types.clone(), "create", &self.me);
                        s.objects.insert(id.clone(), o);
                        s.created.insert(id.clone());
                        s.cloned.insert(id.clone(), from.clone());
                        written.push(id.clone());
                        self.after(&mut s, &types, &id, &seen, Some(&from))?;
                    }
                    cloned.insert(name, report);
                }
                "attach" => {
                    let id = resolve(&local, &op["id"]);
                    let ty = op["type"].as_str().unwrap_or_default().to_string();
                    // hooks see an attach in the form of a create (the kernel's `hook_op_json`), also
                    // for an id that names nothing
                    let seen =
                        json!({ "op": "attach", "id": op["id"], "types": { &ty: op["values"] } });
                    let attached = std::slice::from_ref(&ty);
                    self.before(&s, "create", attached, Some(&id), &seen, None)?;
                    let o = s.objects.get(&id).ok_or_else(|| not_found(&id))?;
                    let refuse = |error: &str, status: u16| {
                        Err(kernel_error(error, status, json!({ "type": ty, "id": id })))
                    };
                    if ty == "colors:Scheme" {
                        return refuse("type.abstract", 400);
                    }
                    if o.types().contains(&ty) {
                        return refuse("type.already_attached", 409);
                    }
                    // on the type, and on the part above it that gets values
                    let above = op["values"]
                        .as_object()
                        .is_some_and(|v| v.keys().any(|k| SCHEME_ATTRIBUTES.contains(&k.as_str())));
                    if !may(&rights, "create", &ty, &o.room)
                        || (above && !may(&rights, "create", "colors:Scheme", &o.room))
                    {
                        return Err(hidden(&s, "create", &id));
                    }
                    if s.frozen(&id, lifecycle)? {
                        continue;
                    }
                    let values = write_values(&ty, &ty, &op["values"])?;
                    let o = s.objects.get_mut(&id).expect("object");
                    o.later.insert(ty.clone());
                    o.also.insert(ty.clone(), Map::new());
                    o.set(&ty, values);
                    o.version = txn;
                    s.one_config()?;
                    let types = s.objects[&id].types();
                    s.note(&id, types, "attach", &self.me);
                    let c = s.changes.get_mut(&id).expect("noted");
                    c.attached.insert(ty.clone());
                    s.part_changed(&s.wholes(&id), &self.me);
                    // the attached type alone, as the kernel's create event of an attach
                    let types = vec![ty];
                    s.events
                        .push((id.clone(), "create".into(), types.clone(), None));
                    written.push(id.clone());
                    self.after(&mut s, &types, &id, &seen, None)?;
                }
                "detach" => {
                    let id = resolve(&local, &op["id"]);
                    let ty = op["type"].as_str().unwrap_or_default().to_string();
                    let detached = std::slice::from_ref(&ty);
                    self.before(&s, "delete", detached, Some(&id), op, None)?;
                    let types = s.objects.get(&id).ok_or_else(|| not_found(&id))?.types();
                    if !types.contains(&ty) {
                        let params = json!({ "type": ty, "id": id });
                        return Err(kernel_error("type.not_attached", 400, params));
                    }
                    if !s.can_as(&rights, "delete", &id, &ty) {
                        return Err(hidden(&s, "delete", &id));
                    }
                    if s.frozen(&id, lifecycle)? {
                        continue;
                    }
                    if types.len() == 1 {
                        return Err(kernel_error("type.last", 400, json!({ "id": id })));
                    }
                    let o = s.objects.get_mut(&id).expect("object");
                    o.drop_type(&ty);
                    o.version = txn;
                    // with the type taken off
                    s.note(&id, types, "detach", &self.me);
                    let c = s.changes.get_mut(&id).expect("noted");
                    c.detached.insert(ty);
                    s.part_changed(&s.wholes(&id), &self.me);
                    s.detached.insert(id);
                }
                "link" => {
                    let name = op["reference"].as_str().unwrap_or_default();
                    if name == CLONED_FROM {
                        let params = json!({ "reference": name });
                        return Err(kernel_error("reference.kernel_managed", 400, params));
                    }
                    let Some((_, holder, target, ..)) =
                        REFERENCES.iter().find(|r| r.0 == name).copied()
                    else {
                        return Err(kernel_error(
                            "reference.unknown",
                            400,
                            json!({ "reference": name }),
                        ));
                    };
                    let from = resolve(&local, &op["from"]);
                    let to = resolve(&local, &op["to"]);
                    let (Some(f), Some(t)) = (s.objects.get(&from), s.objects.get(&to)) else {
                        return Err(not_found(if s.objects.contains_key(&from) {
                            &to
                        } else {
                            &from
                        }));
                    };
                    if !f.is(holder) || !t.is(target) {
                        return Err(kernel_error(
                            "reference.wrong_type",
                            400,
                            json!({ "reference": name, "from": f.ty, "to": t.ty }),
                        ));
                    }
                    let (from_types, to_types) = (f.types(), t.types());
                    // a logo is linked to its scheme with write on the scheme (its whole)
                    let writes = if name == "colors:Logo.scheme" {
                        s.can(&rights, "write", &to)
                    } else {
                        let holders = from_types.iter().filter(|ty| is_a(ty, holder));
                        let new = s.created.contains(&from);
                        holders.into_iter().any(|ty| {
                            may(&rights, "write", ty, &f.room)
                                || (new && may(&rights, "create", ty, &f.room))
                        })
                    };
                    // an order learns nothing of a holder it cannot read; a target it cannot read
                    // is refused as a missing right
                    let refuse = |art: &str, id: &str| match s.can(&rights, "read", &from) {
                        false if !s.created.contains(&from) => not_found(&from),
                        _ => denied(art, id),
                    };
                    if !writes {
                        return Err(refuse("write", &from));
                    }
                    if !s.can(&rights, "read", &to) {
                        return Err(refuse("read", &to));
                    }
                    if s.frozen(&from, lifecycle)? {
                        continue;
                    }
                    let o = s.objects.get_mut(&from).expect("object");
                    o.links.entry(name.into()).or_default().push(to.clone());
                    o.version = txn;
                    // both ends of the link, as the kernel's link events
                    let holder_end = name.rsplit('.').next().unwrap_or(name).to_string();
                    let other_end = target_end(name).unwrap_or_default().to_string();
                    let at_from = Some((holder_end, to.clone(), name.into()));
                    let at_to = Some((other_end, from.clone(), name.into()));
                    s.note(&from, from_types.clone(), "link", &self.me);
                    s.note(&to, to_types.clone(), "link", &self.me);
                    s.part_changed(&s.wholes(&from), &self.me);
                    s.events.push((from, "link".into(), from_types, at_from));
                    s.events.push((to, "link".into(), to_types, at_to));
                }
                "unlink" => {
                    // by the end of the holder and the target, or by the link's own id
                    let given = op["id"].as_str().unwrap_or_default();
                    let (id, to) = match given.split_once('/') {
                        Some((from, to)) => (from.to_string(), to.to_string()),
                        None => (resolve(&local, &op["id"]), resolve(&local, &op["target"])),
                    };
                    let o = s.objects.get(&id).ok_or_else(|| not_found(&id))?;
                    let from_types = o.types();
                    if op["end"] == "clonedFrom" {
                        // the holder is any object: `write` on one of its types
                        if !s.can(&rights, "write", &id) {
                            return Err(denied("write", &id));
                        }
                        if !s.frozen(&id, lifecycle)? {
                            let o = s.objects.get_mut(&id).expect("object");
                            o.links.remove(CLONED_FROM);
                            o.version = txn;
                            s.cut.retain(|(h, name, _)| *h != id || name != CLONED_FROM);
                            s.note(&id, from_types, "unlink", &self.me);
                        }
                        continue;
                    }
                    let (name, holder, .., target_end) = REFERENCES
                        .iter()
                        .find(|r| match (op["reference"].as_str(), op["end"].as_str()) {
                            (Some(name), _) => r.0 == name,
                            (None, Some(end)) => r.0.ends_with(&format!(".{end}")) && o.is(r.1),
                            _ => false,
                        })
                        .copied()
                        .expect("fake: unlink by the holder's end or by the link");
                    let end = name.rsplit('.').next().unwrap_or(name);
                    let mut holders = from_types.iter().filter(|ty| is_a(ty, holder));
                    if !holders.any(|ty| may(&rights, "write", ty, &o.room)) {
                        // as at `link`: a holder the identity cannot read is not there
                        return Err(match s.can(&rights, "read", &id) {
                            false if !s.created.contains(&id) => not_found(&id),
                            _ => denied("write", &id),
                        });
                    }
                    let at = o
                        .links
                        .get(name)
                        .and_then(|ts| ts.iter().position(|t| *t == to));
                    let Some(at) = at else {
                        // a target the order deleted before: only the holder lets go of it
                        let named = (id.clone(), name.to_string(), to);
                        let Some(cut) = s.cut.iter().position(|c| *c == named) else {
                            return Err(kernel_error("reference.not_found", 404, json!({})));
                        };
                        if !s.frozen(&id, lifecycle)? {
                            let at_from = Some((end.to_string(), named.2, name.into()));
                            s.cut.remove(cut);
                            s.note(&id, from_types.clone(), "unlink", &self.me);
                            s.events.push((id, "unlink".into(), from_types, at_from));
                        }
                        continue;
                    };
                    if s.frozen(&id, lifecycle)? {
                        continue;
                    }
                    let to_types = s.objects[&to].types();
                    // the whole a logo leaves counts too
                    let wholes = s.wholes(&id);
                    let o = s.objects.get_mut(&id).expect("object");
                    o.links.get_mut(name).expect("links").remove(at);
                    o.version = txn;
                    let at_from = Some((end.to_string(), to.clone(), name.into()));
                    let at_to = Some((target_end.to_string(), id.clone(), name.into()));
                    s.note(&id, from_types.clone(), "unlink", &self.me);
                    s.note(&to, to_types.clone(), "unlink", &self.me);
                    s.part_changed(&wholes, &self.me);
                    s.events.push((id, "unlink".into(), from_types, at_from));
                    s.events.push((to, "unlink".into(), to_types, at_to));
                }
                "update" => {
                    let id = resolve(&local, &op["id"]);
                    let o = s.objects.get(&id).ok_or_else(|| not_found(&id))?;
                    let (room, types) = (o.room.clone(), o.types());
                    // the explicit type a named one stands for: itself, or one below it
                    let explicit = |t: &str| types.iter().find(|x| t != "*" && is_a(x, t));
                    let named = op["types"].as_object().into_iter().flatten();
                    let mut touched: Vec<&String> =
                        named.filter_map(|(t, _)| explicit(t)).collect();
                    if touched.is_empty() {
                        touched.push(&types[0]);
                    }
                    // an object the order created needs no `write`
                    let new = s.created.contains(&id);
                    if !new && touched.iter().any(|ty| !may(&rights, "write", ty, &room)) {
                        return Err(denied("write", &id));
                    }
                    if s.frozen(&id, lifecycle)? {
                        continue;
                    }
                    for (t, attrs) in op["types"].as_object().into_iter().flatten() {
                        if explicit(t).is_none() {
                            return Err(kernel_error(
                                "type.not_attached",
                                400,
                                json!({ "type": t, "id": id }),
                            ));
                        }
                        for k in attrs.as_object().into_iter().flatten().map(|(k, _)| k) {
                            if t == "colors:Scheme" && !SCHEME_ATTRIBUTES.contains(&k.as_str()) {
                                return Err(kernel_error(
                                    "attribute.unknown",
                                    400,
                                    json!({ "type": t, "attribute": k }),
                                ));
                            }
                        }
                    }
                    let mut values = Vec::new();
                    for (t, attrs) in op["types"].as_object().into_iter().flatten() {
                        let ty = explicit(t).expect("checked above");
                        values.push((ty, write_values(ty, t, attrs)?));
                    }
                    let o = s.objects.get_mut(&id).expect("object");
                    for (ty, v) in values {
                        o.set(ty, v);
                    }
                    o.version = txn;
                    s.note(&id, types.clone(), "update", &self.me);
                    s.part_changed(&s.wholes(&id), &self.me);
                    s.events.push((id.clone(), "update".into(), types, None));
                    written.push(id);
                }
                "delete" => {
                    let id = resolve(&local, &op["id"]);
                    let o = s.objects.get(&id).ok_or_else(|| not_found(&id))?;
                    let types = o.types();
                    self.before(&s, "delete", &types, Some(&id), op, None)?;
                    if !s.may_delete(&rights, &id) {
                        return Err(hidden(&s, "delete", &id));
                    }
                    // a frozen object may go, a part of a frozen whole only with its whole
                    let mut kept = false;
                    for whole in s.wholes(&id) {
                        kept = kept || s.frozen(&whole, lifecycle)?;
                    }
                    if kept {
                        continue;
                    }
                    s.note(&id, types, "delete", &self.me);
                    s.part_changed(&s.wholes(&id), &self.me);
                    // parts go with their whole, without hooks of their own
                    let mut gone = vec![id];
                    let mut next = 0;
                    while let Some(whole) = gone.get(next).cloned() {
                        next += 1;
                        let parts = s.objects.keys().filter(|p| s.wholes(p).contains(&whole));
                        let parts: Vec<String> =
                            parts.filter(|p| !gone.contains(p)).cloned().collect();
                        for part in &parts {
                            let types = s.objects[part].types();
                            s.note(part, types, "delete", &self.me);
                        }
                        gone.extend(parts);
                    }
                    s.objects.retain(|id, _| !gone.contains(id));
                    // the objects that pointed to it get a version
                    for (holder, o) in &mut s.objects {
                        for (name, ts) in &mut o.links {
                            let (cut, left) = ts.drain(..).partition(|t| gone.contains(t));
                            let cut: Vec<String> = cut;
                            *ts = left;
                            if !cut.is_empty() && !o.frozen {
                                o.version = txn;
                            }
                            for target in cut.into_iter().filter(|_| !WEAK.contains(&name.as_str()))
                            {
                                s.cut.push((holder.clone(), name.clone(), target));
                            }
                        }
                    }
                }
                "content" => {
                    let id = resolve(&local, &op["id"]);
                    if !s.objects.contains_key(&id) {
                        return Err(not_found(&id));
                    }
                    let data = op["base64"]
                        .as_str()
                        .ok_or_else(|| kernel_error("content.source", 400, json!({})))?;
                    let data = base64_decode(data)
                        .ok_or_else(|| kernel_error("content.bad_base64", 400, json!({})))?;
                    let mt = op["mediaType"].as_str().ok_or_else(|| {
                        kernel_error("content.media_type_missing", 400, json!({}))
                    })?;
                    // on the type that has the content
                    let ty = s.objects[&id].types();
                    let ty = ty.iter().find(|t| *t == "colors:Logo").unwrap_or(&ty[0]);
                    if !s.can_as(&rights, "write", &id, ty) {
                        return Err(denied("write", &id));
                    }
                    if s.frozen(&id, lifecycle)? {
                        continue;
                    }
                    let o = s.objects.get_mut(&id).expect("object");
                    o.content = Some((stored_media_type(mt), data));
                    o.version = txn;
                    let types = o.types();
                    s.note(&id, types.clone(), "content", &self.me);
                    s.part_changed(&s.wholes(&id), &self.me);
                    s.events.push((id.clone(), "content".into(), types, None));
                }
                "freeze" => {
                    let id = resolve(&local, &op["id"]);
                    let o = s.objects.get(&id).ok_or_else(|| not_found(&id))?;
                    if !o.types().iter().any(|t| may(&rights, "freeze", t, &o.room)) {
                        return Err(denied("freeze", &id));
                    }
                    freeze.push(id);
                }
                other => {
                    return Err(kernel_error("order.bad_op", 400, json!({ "op": other })));
                }
            }
        }
        for id in freeze {
            if let Some(o) = s.objects.get_mut(&id)
                && !o.frozen
            {
                o.frozen = true;
                o.version = txn;
                let types = o.types();
                s.note(&id, types, "freeze", &self.me);
            }
        }
        let conflicts = s.conflicts(&written, &rights);
        self.state.borrow_mut().open = Some(s);
        let mut out: Map<String, Value> = local.into_iter().map(|(k, v)| (k, json!(v))).collect();
        out.insert("conflicts".into(), json!(conflicts));
        if !cloned.is_empty() {
            out.insert("cloned".into(), Value::Object(cloned));
        }
        Ok(Value::Object(out))
    }
}

/// The parameters of a hook on `create` or `delete` in phase `before` or `after`.
fn typed_params(
    phase: &str,
    on: &str,
    hook: &HookEntry,
    id: Option<&str>,
    op: &Value,
    source: Option<&str>,
) -> Value {
    let mut params = json!({
        "phase": phase, "on": on, "type": hook.ty, "id": id,
        "textType": null, "deleted": false, "op": op,
    });
    if let Some(source) = source {
        params["clonedFrom"] = json!(source);
    }
    params
}

/// The types of an object with their values, those of the part `colors:Scheme` with each scheme type, as
/// hooks see an object of a clone in `op.types`.
fn types_with_values(o: &Obj) -> Value {
    let above = |k: &String| SCHEME_ATTRIBUTES.contains(&k.as_str());
    let mut out = Map::new();
    for ty in o.types() {
        let mut values = match o.also.get(&ty) {
            Some(own) => own.clone(),
            None => o.attrs.clone(),
        };
        values.retain(|k, _| !above(k));
        if is_a(&ty, "colors:Scheme") {
            let scheme = o.attrs.iter().filter(|(k, _)| above(k));
            values.extend(scheme.map(|(k, v)| (k.clone(), v.clone())));
        }
        out.insert(ty, Value::Object(values));
    }
    Value::Object(out)
}

/// A condition of the form `<attr> = <value>` (`true`, `false`, a number or `'text'`); empty
/// means all.
fn condition(w: &str) -> Result<Option<(String, Value)>, String> {
    if w.trim().is_empty() {
        return Ok(None);
    }
    let bad = || kernel_error("query.bad_filter", 400, json!({ "where": w }));
    let (attr, value) = w.split_once('=').ok_or_else(bad)?;
    let value = value.trim();
    let value = if let Some(t) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        json!(t)
    } else {
        serde_json::from_str(value).map_err(|_| bad())?
    };
    Ok(Some((attr.trim().to_string(), value)))
}

/// The bytes of an id in the kernel's form (lower case, groups of 8, 4, 4, 4 and 12 digits), by which
/// the kernel orders objects.
fn id_bytes(id: &str) -> Option<[u8; 16]> {
    let groups: Vec<usize> = id.split('-').map(str::len).collect();
    let digits: Vec<u8> = id
        .chars()
        .filter(|c| *c != '-')
        .map(|c| c.to_digit(16).filter(|_| !c.is_ascii_uppercase()))
        .map(|d| d.map(|d| d as u8))
        .collect::<Option<_>>()?;
    let bytes: Vec<u8> = digits
        .chunks(2)
        .map(|d| d[0] << 4 | d[d.len() - 1])
        .collect();
    (groups == [8, 4, 4, 4, 12]).then(|| bytes.try_into().expect("16 bytes"))
}

impl Host for Fake {
    fn me(&self) -> String {
        self.log("me", "");
        self.me.clone()
    }

    fn get(&self, id: &str) -> Result<String, String> {
        self.log("get", id);
        if let Some(a) = self.answer(&format!("get {id}")) {
            return Ok(a);
        }
        let rights = self.rights();
        let s = self.state.borrow();
        if let Some(e) = s.failures.get(&format!("get {id}")) {
            return Err(e.clone());
        }
        let store = s.open.as_ref().unwrap_or(&s.store);
        if store.can(&rights, "read", id) {
            Ok(store
                .view_for(id, &rights, names_rooms(&rights), Some(&rights))
                .to_string())
        } else if !store.objects.contains_key(id) && s.store.can(&rights, "read", id) {
            // deleted by the open order
            let mut view = s.store.view_for(id, &rights, names_rooms(&rights), None);
            view["deleted"] = json!(true);
            Ok(view.to_string())
        } else {
            Err(kernel_error("object.not_found", 404, json!({ "id": id })))
        }
    }

    fn query(&self, ty: &str, filter: &str) -> Result<String, String> {
        self.log("query", format!("{ty} {filter}"));
        if let Some(a) = self.answer(&format!("query {ty}")) {
            return Ok(a);
        }
        let f: Value = serde_json::from_str(filter)
            .map_err(|_| kernel_error("query.bad_filter", 400, json!({})))?;
        let rights = self.rights();
        let rooms = names_rooms(&rights);
        let s = self.state.borrow();
        let store = s.open.as_ref().unwrap_or(&s.store);
        let visible: Vec<String> = store
            .ids_of(ty)
            .into_iter()
            .filter(|id| store.found_as(&rights, id, ty))
            .collect();
        if let Some(eq) = f.get("equals").and_then(Value::as_object) {
            let found: Vec<Value> = visible
                .iter()
                .filter(|id| {
                    eq.iter()
                        .all(|(k, v)| store.objects[*id].attrs.get(k) == Some(v))
                })
                .take(200)
                .map(|id| store.view_for(id, &rights, rooms, None))
                .collect();
            return Ok(Value::Array(found).to_string());
        }
        let cond = condition(f.get("where").and_then(Value::as_str).unwrap_or_default())?;
        // any id will do, also one that names nothing, but only in the kernel's form
        let after = match f.get("after") {
            None | Some(Value::Null) => None,
            Some(a) => Some(
                a.as_str()
                    .and_then(id_bytes)
                    .ok_or_else(|| kernel_error("query.bad_after", 400, json!({ "after": a })))?,
            ),
        };
        let mut limit = f
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(100)
            .clamp(1, 500) as usize;
        if let Some(cap) = s.page_cap {
            limit = limit.min(cap);
        }
        let page: Vec<&String> = visible
            .iter()
            .filter(|id| after.is_none() || id_bytes(id) > after)
            .filter(|id| {
                cond.as_ref()
                    .is_none_or(|(k, v)| store.objects[*id].attrs.get(k) == Some(v))
            })
            .take(limit)
            .collect();
        let next = match page.last() {
            Some(last) if page.len() == limit => json!(last),
            _ => Value::Null,
        };
        let refs = (f.get("references").and_then(Value::as_bool) == Some(true))
            .then_some(rights.as_slice());
        let items: Vec<Value> = page
            .iter()
            .map(|id| store.view_for(id, &rights, rooms, refs))
            .collect();
        Ok(json!({ "items": items, "next": next }).to_string())
    }

    fn ends(&self, id: &str, end: &str, offset: u32, limit: u32) -> Result<String, String> {
        self.log("ends", format!("{id} {end} {offset} {limit}"));
        let rights = self.rights();
        let s = self.state.borrow();
        let store = s.open.as_ref().unwrap_or(&s.store);
        if !store.can(&rights, "read", id) {
            return Err(kernel_error("object.not_found", 404, json!({ "id": id })));
        }
        let Some(linked) = store.ends_of(id).remove(end) else {
            return Err(kernel_error(
                "reference.unknown_end",
                400,
                json!({ "end": end }),
            ));
        };
        // the page is cut from the links first; unreadable objects are left out afterwards
        let page: Vec<String> = linked
            .into_iter()
            .skip(offset as usize)
            .take(limit.clamp(1, 500) as usize)
            .filter(|t| store.can(&rights, "read", t))
            .collect();
        Ok(json!(page).to_string())
    }

    fn order(&self, ops: &str) -> Result<String, String> {
        self.log("order", ops);
        let failed = self.state.borrow_mut().fail_order.take();
        if let Some(e) = failed {
            return Err(self.abort(e));
        }
        if self.state.borrow().read_only {
            let e = kernel_error("module.read_only", 400, json!({ "reason": "data source" }));
            return Err(self.abort(e));
        }
        if self.state.borrow().in_hook && !self.state.borrow().hook_writes {
            let e = kernel_error("module.read_only", 400, json!({ "reason": "hook" }));
            return Err(self.abort(e));
        }
        let ops: Value = serde_json::from_str(ops).expect("ops are JSON");
        let ops = ops.as_array().cloned().unwrap_or_default();
        self.apply(&ops)
            .map(|v| v.to_string())
            .map_err(|e| self.abort(e))
    }

    fn impersonate(&self, carrier: &str) -> Result<Self, String> {
        self.log("impersonate", carrier);
        let named = carrier == "system" || carrier == CARRIER;
        if !self.state.borrow().may_impersonate || !named {
            return Err(kernel_error(
                "module.impersonate_denied",
                404,
                json!({ "carrier": carrier }),
            ));
        }
        Ok(Fake {
            state: self.state.clone(),
            me: CARRIER.into(),
        })
    }

    fn rooms(&self) -> Result<String, String> {
        self.log("rooms", "");
        if let Some(a) = self.answer("rooms") {
            return Ok(a);
        }
        Ok(json!({ "colors": ROOM_CUSTOM, "colors-builtin": ROOM_BUILTIN }).to_string())
    }

    fn content(&self, id: &str) -> Result<Vec<u8>, String> {
        self.log("content", id);
        let rights = self.rights();
        let s = self.state.borrow();
        if let Some(e) = s.failures.get("content") {
            return Err(e.clone());
        }
        let store = s.open.as_ref().unwrap_or(&s.store);
        // on the type that has the content, where the object has it
        let logo = store.objects.get(id).is_some_and(|o| o.is("colors:Logo"));
        let readable = match logo {
            true => store.can_as(&rights, "read", id, "colors:Logo"),
            false => store.can(&rights, "read", id),
        };
        if !readable {
            return Err(kernel_error("rights.denied", 404, json!({})));
        }
        match &store.objects[id].content {
            None => Err(kernel_error("content.none", 404, json!({}))),
            Some((_, bytes)) if bytes.len() > MAX_MODULE_CONTENT => Err(kernel_error(
                "module.content_too_large",
                400,
                json!({ "size": bytes.len() }),
            )),
            Some((_, bytes)) => Ok(bytes.clone()),
        }
    }

    fn modules(&self) -> Result<String, String> {
        self.log("modules", "");
        let s = self.state.borrow();
        if let Some(e) = s.failures.get("modules") {
            return Err(e.clone());
        }
        Ok(s.modules.to_string())
    }

    fn may(&self, id: &str, art: &str, fallback: Option<&str>) -> Result<bool, String> {
        self.log("may", format!("{id} {art}"));
        assert!(
            matches!(art, "read" | "history" | "delete") && fallback.is_none(),
            "fake host: may is modelled for read, history and delete only"
        );
        let rights = self.rights();
        let s = self.state.borrow();
        let store = s.open.as_ref().unwrap_or(&s.store);
        if art == "delete" {
            // as a delete needs it; it does not ask for `read`
            return Ok(store.may_delete(&rights, id));
        }
        // `history`, like `read`, on a type of the object in its room; nothing for an object the
        // identity cannot read
        Ok(store.can(&rights, "read", id) && store.can(&rights, art, id))
    }

    fn person_settings(&self) -> Result<String, String> {
        self.log("person_settings", "");
        if !is_person(&self.me) {
            return Err(kernel_error("settings.not_person", 409, json!({})));
        }
        let s = self.state.borrow();
        if s.not_requested {
            return Err(kernel_error("settings.not_requested", 409, json!({})));
        }
        // the kernel reads the entry with the handle's rights, which always reach the person's own
        // settings of this module; a failure stands for a fault
        if let Some(e) = s.failures.get("person_settings") {
            return Err(e.clone());
        }
        let store = s.open.as_ref().unwrap_or(&s.store);
        let room = personal_room(&self.me);
        let mut entry = json!({
            "module": "colors", "type": "colors:Settings", "id": null, "version": 0, "values": {},
        });
        if let Some((id, o)) = store
            .objects
            .iter()
            .find(|(_, o)| o.room == room && o.is("colors:Settings"))
        {
            entry["id"] = json!(id);
            entry["version"] = json!(o.version);
            entry["values"] = Value::Object(o.attrs.clone());
        }
        Ok(entry.to_string())
    }
}
