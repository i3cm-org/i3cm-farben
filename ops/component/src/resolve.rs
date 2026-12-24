//! The data source `resolve { base?, signal?, person?, etag? }`: the final values of the scheme
//! that applies, which the frame sets.
//!
//! Who reads what, in this order:
//!
//! 1. The person's settings, with the caller's access: `person-settings()` gives `mode` and
//!    `highContrast`; the chosen `scheme` is a reference, not an attribute, so it is read from the
//!    settings object itself (`get`, the end `scheme`). A caller that is no person
//!    (`settings.not_person`: an agent, a drone, a carrier) or code outside a request of the person
//!    (`settings.not_requested`) has no settings, and step 3 of the effective choice applies.
//!    `person: false` skips this step. The settings are read before the carrier is taken: the
//!    carrier does not reach the person's room. A chosen scheme the person may no longer read, which
//!    the view leaves out, counts as no choice. A person always reads their own settings, also when
//!    another module calls `resolve` (kernel 0.13.0-alpha.2 or later). If the kernel refuses them
//!    all the same, the tenant's default applies and the result says so: `settings.state` is
//!    `refused`, never `none`.
//! 2. Schemes named in `base` and `signal`, with the caller's access: what the caller may not read
//!    comes back as the kernel's `object.not_found`, an object of the other kind as
//!    `colors.params`. A named scheme is used as it is, also an older built-in edition.
//! 3. As the module's carrier (`impersonate("system")`; in a data source its handle only reads):
//!    the tenant's configuration and the schemes it and the person chose. A reference whose target
//!    the carrier cannot read (deleted, moved out of the module's rooms, hidden) counts as ended.
//!    The base scheme follows the effective choice: high contrast and a readable contrast scheme,
//!    the person's scheme when it is the default or allowed, the tenant's default, and without a
//!    configuration (or without a readable default) the newest built-in `standard`. The signal
//!    scheme is the tenant's, without one the newest built-in `signal-standard`. A built-in
//!    edition counts as the newest edition of its family, told as `setup` tells editions, also
//!    when the person's choice is compared with the default and `allowed`. Whether `allowed` names
//!    the choice is asked of the configuration only ([`find_allowed`]), never of the chosen scheme:
//!    the configuration holds the reference. The built-in editions are asked for once per call.
//! 4. The logo, with the caller's access: the logo of the base scheme, else that of the tenant's
//!    default; `null` when there is none or the caller may not read it. Reading the default only
//!    for its logo never fails the call.
//!
//! The `etag` is a hash of what the result depends on: the version of the module, `calc`, id and
//! version of both schemes, of the configuration, of the person's settings and of the logo, and the
//! state of the settings. When the `etag` passed in equals it, the answer is
//! `{ "etag", "unchanged": true }` and nothing is computed.

use colors_logic::CALC;
use colors_logic::rules::TenantChoice;
use serde_json::{Map, Value, json};

use crate::error::{error, from_logic, kernel_answer};
use crate::host::Host;
use crate::read::{self, DEFAULT_FAMILY, Stored, params_error, parse};
use crate::setup::{CARRIER, CONFIG, PAGE, ROOM_BUILTIN};

/// Errors of `person-settings()` that mean "no settings": the caller is no person, or the code
/// does not run in a request of the person.
pub const NO_SETTINGS: [&str; 2] = ["settings.not_person", "settings.not_requested"];

/// The family whose newest edition is the signal scheme without a configuration.
pub const SIGNAL_FAMILY: &str = "signal-standard";

/// The values of `mode` in `colors:Settings`; absent means the first.
pub const MODES: [&str; 3] = ["system", "light", "dark"];

/// The end of the configuration that names the schemes people may choose.
pub const ALLOWED: &str = "allowed";

/// The most pages of [`PAGE`] links [`find_allowed`] reads.
pub const ALLOWED_PAGES: u32 = 5;

/// Whether the kernel refused to read an object (`object.not_found`, `object.bad_id`, …).
fn refused(e: &str) -> bool {
    error_id(e).starts_with("object.")
}

/// The `error_id` of an error of the kernel, `""` for any other text.
pub fn error_id(e: &str) -> String {
    serde_json::from_str::<Value>(e)
        .ok()
        .and_then(|v| {
            v.get("error_id")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default()
}

/// Whether the settings of a person went into a result: its field `settings`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// the person's stored settings were read
    Read,
    /// there are none: the person never stored any, the caller is no person or runs outside a
    /// request of one, or the call said `person: false`
    None,
    /// the kernel refused the person's own settings, in the host function named
    Refused(&'static str),
}

impl State {
    /// The name in the result.
    pub fn name(self) -> &'static str {
        match self {
            State::Read => "read",
            State::None => "none",
            State::Refused(_) => "refused",
        }
    }

    /// The field `settings` of the result.
    pub fn json(self) -> Value {
        match self {
            State::Refused(function) => json!({ "state": self.name(), "function": function }),
            _ => json!({ "state": self.name() }),
        }
    }
}

/// The person's settings of the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub state: State,
    /// the settings object and its version; `None` before the person first wrote them
    pub object: Option<(String, u64)>,
    pub mode: String,
    pub high_contrast: bool,
    /// the chosen base scheme, if the person may read it
    pub scheme: Option<String>,
}

impl Settings {
    /// No settings: mode `system`, no high contrast, no scheme.
    pub fn none() -> Settings {
        Settings {
            state: State::None,
            object: None,
            mode: MODES[0].into(),
            high_contrast: false,
            scheme: None,
        }
    }

    /// The settings the kernel refused in `function`: the values of [`Settings::none`], also when
    /// `mode` and `highContrast` were read before, so that the state has one meaning.
    fn refused(function: &'static str) -> Settings {
        Settings {
            state: State::Refused(function),
            ..Settings::none()
        }
    }
}

/// The settings of the person who made the request, read with the caller's access.
///
/// The kernel has none for the callers of [`NO_SETTINGS`], and a person who never wrote any gets an
/// empty entry. An `object.*` is neither: the kernel refuses a person their own settings. That happens
/// in calls from another module's code with a kernel before 0.13.0-alpha.2, when the person's right in
/// their own room was ended or blocked, when the settings object is hidden, and when the account ends
/// during the call. The person cannot mend any of it, so the call goes on without the settings and says
/// so ([`State::Refused`]). Other errors are errors of the call.
pub fn settings<H: Host>(conn: &H) -> Result<Settings, String> {
    let text = match conn.person_settings() {
        Ok(t) => t,
        Err(e) if NO_SETTINGS.contains(&error_id(&e).as_str()) => return Ok(Settings::none()),
        Err(e) if refused(&e) => return Ok(Settings::refused("person-settings")),
        Err(e) => return Err(e),
    };
    let bad = || kernel_answer("person-settings");
    let v = parse(&text, "person-settings")?;
    let values = v.get("values").and_then(Value::as_object).ok_or_else(bad)?;
    let mode = match values.get("mode") {
        None | Some(Value::Null) => MODES[0],
        Some(Value::String(m)) if MODES.contains(&m.as_str()) => m.as_str(),
        Some(_) => return Err(bad()),
    };
    let high_contrast = match values.get("highContrast") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad()),
    };
    let version = v.get("version").and_then(Value::as_u64).ok_or_else(bad)?;
    let object = match v.get("id") {
        None | Some(Value::Null) => None,
        Some(Value::String(id)) => Some((id.clone(), version)),
        Some(_) => return Err(bad()),
    };
    // the reference `scheme`: named in the view of the settings when the person may read it
    let scheme = match &object {
        Some((id, _)) => {
            let view = match conn.get(id) {
                Ok(view) => view,
                Err(e) if refused(&e) => return Ok(Settings::refused("get")),
                Err(e) => return Err(e),
            };
            parse(&view, "get")?
                .pointer("/references/scheme/0")
                .and_then(Value::as_str)
                .map(str::to_string)
        }
        None => None,
    };
    Ok(Settings {
        state: match object {
            Some(_) => State::Read,
            None => State::None,
        },
        object,
        mode: mode.to_string(),
        high_contrast,
        scheme,
    })
}

/// The tenant's configuration as the carrier reads it: id, version and the ids of the schemes it
/// names that the carrier can read; `truncated` when `allowed` has more than the view names.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub id: String,
    pub version: u64,
    pub choice: TenantChoice,
    pub truncated: bool,
}

/// The tenant's configuration, `None` when none lives (or the carrier cannot see it).
pub fn config<H: Host>(sys: &H) -> Result<Option<Config>, String> {
    let bad = || kernel_answer("query");
    let page = parse(
        &sys.query(
            CONFIG,
            &json!({ "limit": 1, "references": true }).to_string(),
        )?,
        "query",
    )?;
    let items = page
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(bad)?;
    items.first().map(|c| config_of(c, "query")).transpose()
}

/// The configuration a view shows (with `references`); `function` is the host function that
/// answered it.
pub fn config_of(c: &Value, function: &str) -> Result<Config, String> {
    let bad = || kernel_answer(function);
    let id = c.get("id").and_then(Value::as_str).ok_or_else(bad)?;
    let version = c.get("_version").and_then(Value::as_u64).ok_or_else(bad)?;
    let ids = |end: &str| -> Vec<String> {
        c.pointer(&format!("/references/{end}"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    };
    let first = |end: &str| ids(end).into_iter().next();
    let truncated = c
        .get("referencesTruncated")
        .and_then(Value::as_array)
        .is_some_and(|t| t.iter().any(|e| e.as_str() == Some(ALLOWED)));
    Ok(Config {
        id: id.to_string(),
        version,
        choice: TenantChoice {
            color_scheme: first("colorScheme"),
            allowed: ids(ALLOWED),
            signal: first("signal"),
            contrast_scheme: first("contrastScheme"),
        },
        truncated,
    })
}

/// Whether `found` holds for a scheme the end `allowed` of configuration `id` names, asked page by
/// page in the order of the links, from link `from` on.
///
/// The kernel cuts a page of `ends` from the links before it leaves out the objects the handle may
/// not read, and tells no end of the list. A short page is therefore not the end, and the search
/// goes on after it. A page without any object is either the end or [`PAGE`] unreadable links in a
/// row; the search stops there, and after [`ALLOWED_PAGES`] pages, and answers `false`: a scheme
/// counts as allowed only when the configuration was seen to name it.
pub fn find_allowed<H: Host>(
    h: &H,
    id: &str,
    from: usize,
    mut found: impl FnMut(&str) -> bool,
) -> Result<bool, String> {
    let bad = || kernel_answer("ends");
    let from = u32::try_from(from).map_err(|_| bad())?;
    for page in 0..ALLOWED_PAGES {
        let list = parse(&h.ends(id, ALLOWED, from + page * PAGE, PAGE)?, "ends")?;
        let list = list.as_array().ok_or_else(bad)?;
        if list.is_empty() {
            break;
        }
        for x in list {
            if found(x.as_str().ok_or_else(bad)?) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// No base or no signal scheme can be read at all: the module's account reads none of the
/// built-in ones.
fn no_access() -> String {
    error("colors.no_access", None, None, Map::new())
}

/// The tenant's choice as the carrier reads it; the editions and the default are read once.
pub(crate) struct Tenant<'a, H: Host> {
    sys: &'a H,
    editions: read::Editions<'a, H>,
    config: Option<Config>,
    default: Option<Stored>,
}

impl<'a, H: Host> Tenant<'a, H> {
    /// The choice of the tenant as `sys`, the carrier's handle, reads it now.
    pub(crate) fn of(sys: &'a H) -> Result<Self, String> {
        let room = read::room(sys, ROOM_BUILTIN)?;
        Ok(Tenant {
            sys,
            editions: read::Editions::of_carrier(sys, &room),
            config: config(sys)?,
            default: None,
        })
    }

    /// The scheme `id` that applies: the newest edition for a built-in one. `None` for an ended
    /// reference (an object the kernel refuses to show) and for an object that is not of the kind
    /// wanted (`base`: a base scheme, else a signal scheme).
    fn current(&self, id: &str, base: bool) -> Result<Option<Stored>, String> {
        let found = match self.editions.scheme(id) {
            Ok(f) => f,
            Err(e) if refused(&e) => None,
            Err(e) => return Err(e),
        };
        let Some((view, s)) = found.filter(|(_, s)| s.base().is_some() == base) else {
            return Ok(None);
        };
        self.editions.newest_of(&view, s).map(Some)
    }

    /// The newest built-in edition of `family` of the kind wanted.
    fn newest(&self, family: &str, base: bool) -> Result<Option<Stored>, String> {
        let Some(e) = self.editions.newest(family)? else {
            return Ok(None);
        };
        Ok(self
            .editions
            .scheme(&e.id)?
            .map(|(_, s)| s)
            .filter(|s| s.base().is_some() == base))
    }

    /// The tenant's default base scheme (step 3), or the newest `standard` without a
    /// configuration or without a default the carrier can read (step 4).
    pub(crate) fn default(&mut self) -> Result<Stored, String> {
        if let Some(d) = &self.default {
            return Ok(d.clone());
        }
        let configured = match self
            .config
            .as_ref()
            .and_then(|c| c.choice.color_scheme.clone())
        {
            Some(id) => self.current(&id, true)?,
            None => None,
        };
        let d = match configured {
            Some(d) => d,
            None => self.newest(DEFAULT_FAMILY, true)?.ok_or_else(no_access)?,
        };
        self.default = Some(d.clone());
        Ok(d)
    }

    /// The ids that stand for the same scheme as `id`: every edition of its family for a
    /// built-in edition, else `id` alone.
    fn same(&self, id: &str) -> Result<Vec<String>, String> {
        let found = self
            .editions
            .candidates_of(id)?
            .map(|view| self.editions.edition(&view))
            .transpose()?
            .flatten();
        match found {
            Some(e) => self.editions.family(&e.family),
            None => Ok(vec![id.to_string()]),
        }
    }

    /// Whether the person's choice `ids` (see [`Tenant::same`]) is in `allowed`. When the view
    /// named only part of `allowed`, the rest is read from the configuration. The view names the
    /// first readable targets, `n` of them, so every readable one among the first `n` links is
    /// among them, and the search starts after those.
    fn allowed(&self, c: &Config, ids: &[String]) -> Result<bool, String> {
        if c.choice.allowed.iter().any(|a| ids.contains(a)) {
            return Ok(true);
        }
        if !c.truncated {
            return Ok(false);
        }
        let from = c.choice.allowed.len();
        find_allowed(self.sys, &c.id, from, |x| ids.iter().any(|i| i == x))
    }

    /// The scheme that applies when a person chooses `p`: the default when `p` is it, `p` itself
    /// (its newest edition) when `allowed` names it, editions compared by their family; `None` when
    /// a person may not choose `p`. The one rule for what `resolve` applies and for what the hook
    /// `checkChoice` lets a person save. Without a configuration, or without a default the carrier
    /// can read, the default is the newest `standard`; without a configuration nothing else can be
    /// chosen.
    pub(crate) fn chosen(&mut self, p: &str) -> Result<Option<Stored>, String> {
        let default = self.default()?;
        let ids = self.same(p)?;
        let configured = self
            .config
            .as_ref()
            .and_then(|c| c.choice.color_scheme.as_ref());
        if ids.contains(&default.id) || configured.is_some_and(|d| ids.contains(d)) {
            return Ok(Some(default));
        }
        match &self.config {
            Some(c) if self.allowed(c, &ids)? => self.current(p, true),
            _ => Ok(None),
        }
    }

    /// The effective base scheme for the person's settings `s`.
    fn effective(&mut self, s: &Settings) -> Result<Stored, String> {
        let default = self.default()?;
        let Some(c) = self.config.clone() else {
            return Ok(default);
        };
        // 1. high contrast: a contrast scheme the carrier cannot read, or of the wrong kind,
        //    counts as none, and the person's choice applies
        if s.high_contrast
            && let Some(id) = &c.choice.contrast_scheme
            && let Some(k) = self.current(id, true)?
        {
            return Ok(k);
        }
        // 2. the person's scheme when it is the default or allowed
        if let Some(p) = &s.scheme
            && let Some(chosen) = self.chosen(p)?
        {
            return Ok(chosen);
        }
        // 3. and 4.
        Ok(default)
    }

    /// The tenant's signal scheme, or the newest `signal-standard` without one.
    fn signal(&self) -> Result<Stored, String> {
        let configured = match self.config.as_ref().and_then(|c| c.choice.signal.clone()) {
            Some(id) => self.current(&id, false)?,
            None => None,
        };
        match configured {
            Some(s) => Ok(s),
            None => self.newest(SIGNAL_FAMILY, false)?.ok_or_else(no_access),
        }
    }
}

/// The logo of base scheme `id` as the caller reads it: `(id, version)`, `None` without a logo or
/// when the caller may read neither the scheme nor the logo.
fn logo<H: Host>(conn: &H, id: &str) -> Result<Option<(String, u64)>, String> {
    let read = |id: &str| match conn.get(id) {
        Ok(t) => parse(&t, "get").map(Some),
        Err(e) if error_id(&e) == "object.not_found" => Ok(None),
        Err(e) => Err(e),
    };
    let Some(scheme) = read(id)? else {
        return Ok(None);
    };
    let Some(logo) = scheme.pointer("/references/logo/0").and_then(Value::as_str) else {
        return Ok(None);
    };
    let Some(view) = read(logo)? else {
        return Ok(None);
    };
    let version = view
        .get("_version")
        .and_then(Value::as_u64)
        .ok_or_else(|| kernel_answer("get"))?;
    Ok(Some((logo.to_string(), version)))
}

/// What the result of `resolve` depends on; its hash is the `etag`.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    pub module: String,
    pub calc: u32,
    pub base: (String, u64),
    pub signal: (String, u64),
    pub config: Option<(String, u64)>,
    /// [`State::name`] of the settings: a result without refused settings never passes for one with
    /// them, nor the other way round
    pub state: String,
    pub settings: Option<(String, u64)>,
    pub logo: Option<(String, u64)>,
}

impl Stamp {
    /// The text that is hashed: one line per part, `-` for a part that is absent.
    pub fn text(&self) -> String {
        let part = |p: &Option<(String, u64)>| match p {
            Some((id, v)) => format!("{id} {v}"),
            None => "-".into(),
        };
        format!(
            "colors {}\ncalc {}\nbase {} {}\nsignal {} {}\nconfig {}\nsettings {} {}\nlogo {}\n",
            self.module,
            self.calc,
            self.base.0,
            self.base.1,
            self.signal.0,
            self.signal.1,
            part(&self.config),
            self.state,
            part(&self.settings),
            part(&self.logo),
        )
    }

    /// The `etag`: FNV-1a with 128 bits over [`Stamp::text`], as 32 hex digits. It only has to
    /// change with its input; it protects nothing.
    pub fn etag(&self) -> String {
        const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
        const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
        let hash = self
            .text()
            .bytes()
            .fold(OFFSET, |h, b| (h ^ u128::from(b)).wrapping_mul(PRIME));
        format!("{hash:032x}")
    }
}

/// The operation `resolve`.
pub fn resolve<H: Host>(conn: &H, params: &Value) -> Result<String, String> {
    let named_base = read::optional_text(params, "base")?;
    let named_signal = read::optional_text(params, "signal")?;
    let person = match params.get("person") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(params_error("person")),
    };
    let known = read::optional_text(params, "etag")?;

    // 1. the person's settings, as the caller
    let settings = if person {
        settings(conn)?
    } else {
        Settings::none()
    };
    // 2. named schemes, as the caller
    let named_base = named_base
        .map(|id| read::stored_base(conn, &id, "base"))
        .transpose()?;
    let named_signal = named_signal
        .map(|id| read::stored_signal(conn, &id, "signal"))
        .transpose()?;
    // 3. the tenant's choice, as the carrier
    let sys = conn.impersonate(CARRIER)?;
    let mut tenant = Tenant::of(&sys)?;
    let base = match named_base {
        Some(b) => b,
        None => tenant.effective(&settings)?,
    };
    let signal = match named_signal {
        Some(s) => s,
        None => tenant.signal()?,
    };
    // 4. the logo, as the caller; the default is only asked for its logo, which never fails the
    //    call (with `base` named, the default is read here first)
    let logo = match logo(conn, &base.id)? {
        Some(l) => Some(l),
        None => match tenant.default() {
            Ok(d) if d.id != base.id => logo(conn, &d.id).ok().flatten(),
            _ => None,
        },
    };

    let etag = Stamp {
        module: crate::VERSION.into(),
        calc: CALC,
        base: (base.id.clone(), base.version),
        signal: (signal.id.clone(), signal.version),
        config: tenant.config.as_ref().map(|c| (c.id.clone(), c.version)),
        state: settings.state.name().into(),
        settings: settings.object.clone(),
        logo: logo.clone(),
    }
    .etag();
    if known.as_deref() == Some(etag.as_str()) {
        return Ok(json!({ "etag": etag, "unchanged": true }).to_string());
    }

    let (Some(b), colors_logic::Scheme::Signal(s)) = (base.base(), &signal.scheme) else {
        unreachable!("a base scheme and a signal scheme");
    };
    let values = colors_logic::resolve(b, Some(s)).map_err(|e| from_logic(&e))?;
    let mut v = serde_json::to_value(&values).expect("serializable");
    v["etag"] = json!(etag);
    v["base"]["id"] = json!(base.id);
    v["base"]["version"] = json!(base.version);
    v["signal"]["id"] = json!(signal.id);
    v["signal"]["version"] = json!(signal.version);
    v["mode"] = json!(settings.mode);
    v["settings"] = settings.state.json();
    v["logo"] = match logo {
        Some((id, version)) => json!({ "id": id, "version": version }),
        None => Value::Null,
    };
    Ok(v.to_string())
}
