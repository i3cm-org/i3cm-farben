//! Structural validation, cloning and the effective choice: the parts of the hooks and operations
//! that need no kernel.

use serde::Serialize;

use crate::checks::Module;
use crate::model::{
    BaseScheme, FORMAT, SHADE_NAMES, SIGNAL_GROUPS, SIGNAL_KEYS, Scheme, SignalScheme,
};
use crate::svg::validate_logo_svg;

/// An error of the module, in the kernel's form: an id and a hint with the next step.
///
/// `field` and `target` are fields of their own, never only part of the hint: the module's pages
/// put them into their texts as the variables `$field` and `$target` and make a link of `target`.
/// Every error that concerns a field names it; only `colors.logo_type` and `colors.logo_size`,
/// which concern the file as a whole, have none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Error {
    pub error: &'static str,
    pub hint: String,
    /// the field concerned, where there is one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// the id of the object the next step concerns, where there is one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

pub(crate) fn err(error: &'static str, hint: impl Into<String>, field: Option<String>) -> Error {
    Error {
        error,
        hint: hint.into(),
        field,
        target: None,
    }
}

pub const MIN_LENGTH: usize = 6;
pub const MAX_LENGTH: usize = 48;
pub const MAX_KEY: usize = 64;
pub const MAX_TITLE: usize = 120;
pub const MAX_SUMMARY: usize = 4000;
/// Largest `preview.definition` in bytes, and most entries of `modules`.
pub const MAX_DEFINITION: usize = 64 * 1024;
pub const MAX_MODULES: usize = 200;
/// Longest module name in `modules`, in Unicode characters.
pub const MAX_MODULE_NAME: usize = 64;
/// Logo: PNG or SVG up to 256 KiB.
pub const MAX_LOGO: usize = 256 * 1024;

fn key_ok(k: &str) -> bool {
    let b = k.as_bytes();
    !b.is_empty()
        && b.len() <= MAX_KEY
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

fn range(field: &str, v: f64, lo: f64, hi: f64, hi_open: bool) -> Result<(), Error> {
    let ok = v.is_finite() && v >= lo && if hi_open { v < hi } else { v <= hi };
    if ok {
        Ok(())
    } else {
        let upper = if hi_open { "below" } else { "up to" };
        Err(err(
            "colors.value_range",
            format!("set {field} to a value from {lo} {upper} {hi}"),
            Some(field.into()),
        ))
    }
}

fn lch(field: &str, l: f64, c: f64, h: f64) -> Result<(), Error> {
    range(&format!("{field}.l"), l, 0.0, 1.0, false)?;
    range(&format!("{field}.c"), c, 0.0, 0.5, false)?;
    range(&format!("{field}.h"), h, 0.0, 360.0, true)
}

/// An enumeration field with a value outside its set (`colors.value_enum`).
fn enumeration(field: impl Into<String>, value: &str, allowed: &[&str]) -> Result<(), Error> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(err(
            "colors.value_enum",
            format!("use one of: {}", allowed.join(", ")),
            Some(field.into()),
        ))
    }
}

/// The fields every scheme has: key, family, title, summary, format, color model and derivation.
#[allow(clippy::too_many_arguments)]
fn common(
    key: &str,
    family: &str,
    title: &str,
    summary: Option<&str>,
    builtin: bool,
    edition: u32,
    format: u32,
    model: (&str, &str),
) -> Result<(), Error> {
    for (f, v) in [("key", key), ("family", family)] {
        if !key_ok(v) {
            return Err(err(
                "colors.key",
                format!("{f} must match [a-z][a-z0-9-]* with at most 64 characters"),
                Some(f.into()),
            ));
        }
    }
    if builtin && edition < 1 {
        return Err(err(
            "colors.value_range",
            "a built-in scheme has edition 1 or higher",
            Some("edition".into()),
        ));
    }
    if builtin && key != format!("{family}-{edition}") {
        return Err(err(
            "colors.key",
            format!("a built-in scheme has the key {family}-{edition}"),
            Some("key".into()),
        ));
    }
    let n = title.chars().count();
    if n == 0 || n > MAX_TITLE {
        return Err(err(
            "colors.text_length",
            "give a title of 1 to 120 characters",
            Some("title".into()),
        ));
    }
    if summary.is_some_and(|s| s.chars().count() > MAX_SUMMARY) {
        return Err(err(
            "colors.text_length",
            "shorten the summary to at most 4000 characters",
            Some("summary".into()),
        ));
    }
    // known are the formats from 1 up to the one of this module; older ones stay readable
    if !(1..=FORMAT).contains(&format) {
        return Err(err(
            "colors.format",
            format!(
                "this module reads data formats 1 to {FORMAT}: a higher format needs a newer version of the module, a format below 1 is invalid"
            ),
            Some("format".into()),
        ));
    }
    enumeration("colorModel", model.0, &["oklch"])?;
    enumeration("derivation", model.1, &["srgb"])
}

fn lock(
    field: &str,
    on: bool,
    l: Option<f64>,
    c: Option<f64>,
    h: Option<f64>,
) -> Result<(), Error> {
    let n = [l, c, h].iter().filter(|x| x.is_some()).count();
    if on && n != 3 {
        return Err(err(
            "colors.lock",
            "a locked color needs darkL, darkC and darkH",
            Some(field.into()),
        ));
    }
    if !on && n != 0 {
        return Err(err(
            "colors.lock",
            "remove darkL, darkC and darkH or set darkLock",
            Some(field.into()),
        ));
    }
    if let (Some(l), Some(c), Some(h)) = (l, c, h) {
        lch(&format!("{field}.dark"), l, c, h)?;
    }
    Ok(())
}

/// Structural validation of a base scheme (hook `validate`).
pub fn validate_base(s: &BaseScheme) -> Result<(), Error> {
    common(
        &s.key,
        &s.family,
        &s.title,
        s.summary.as_deref(),
        s.builtin,
        s.edition,
        s.format,
        (s.color_model.as_str(), s.derivation.as_str()),
    )?;
    if !(MIN_LENGTH..=MAX_LENGTH).contains(&s.length) || s.length != s.colors.len() {
        return Err(err(
            "colors.length",
            "length must be 6 to 48 and equal to the number of colors",
            Some("length".into()),
        ));
    }
    for (n, c) in s.colors.iter().enumerate() {
        lch(&format!("colors[{n}]"), c.l, c.c, c.h)?;
        enumeration(
            format!("colors[{n}].origin"),
            &c.origin,
            &["adopted", "added", "built", "manual"],
        )?;
        lock(
            &format!("colors[{n}]"),
            c.dark_lock,
            c.dark_l,
            c.dark_c,
            c.dark_h,
        )?;
    }
    for (i, r) in s.shade_rules.iter().enumerate() {
        enumeration(format!("shadeRules[{i}].name"), &r.name, &SHADE_NAMES)?;
        enumeration(
            format!("shadeRules[{i}].kind"),
            &r.kind,
            &["lighter", "darker"],
        )?;
    }
    if s.shade_rules.len() != 6 {
        return Err(err(
            "colors.rules",
            "give exactly the six shade rules",
            Some("shadeRules".into()),
        ));
    }
    for name in SHADE_NAMES {
        let found: Vec<_> = s.shade_rules.iter().filter(|r| r.name == name).collect();
        if found.len() != 1 {
            return Err(err(
                "colors.rules",
                format!("give the shade rule {name} exactly once"),
                Some("shadeRules".into()),
            ));
        }
        let r = found[0];
        let kind = if name.ends_with("ighter") {
            "lighter"
        } else {
            "darker"
        };
        if r.kind != kind {
            return Err(err(
                "colors.rules",
                format!("the rule {name} has kind {kind}"),
                Some(format!("shadeRules.{name}")),
            ));
        }
        range(
            &format!("shadeRules.{name}.amount"),
            r.amount,
            0.0,
            1.0,
            false,
        )?;
        range(
            &format!("shadeRules.{name}.chroma"),
            r.chroma,
            0.0,
            2.0,
            false,
        )?;
    }
    range("darkRule.l0", s.dark_rule.l0, 0.0, 1.0, false)?;
    range("darkRule.l1", s.dark_rule.l1, 0.0, 1.0, false)?;
    range("darkRule.cf", s.dark_rule.cf, 0.0, 2.0, false)?;
    lch(
        "paperLight",
        s.paper_light.l,
        s.paper_light.c,
        s.paper_light.h,
    )?;
    lch("paperDark", s.paper_dark.l, s.paper_dark.c, s.paper_dark.h)?;
    for (i, r) in s.texts.iter().enumerate() {
        enumeration(
            format!("texts[{i}].role"),
            &r.role,
            &["text", "inverse", "muted", "disabled"],
        )?;
        enumeration(format!("texts[{i}].mode"), &r.mode, &["light", "dark"])?;
        enumeration(format!("texts[{i}].by"), &r.by, &["value", "rule"])?;
    }
    if s.texts.len() != 8 {
        return Err(err(
            "colors.texts",
            "give one text row per role and mode (eight rows)",
            Some("texts".into()),
        ));
    }
    for mode in ["light", "dark"] {
        for role in ["text", "inverse", "muted", "disabled"] {
            let rows: Vec<_> = s
                .texts
                .iter()
                .filter(|r| r.mode == mode && r.role == role)
                .collect();
            if rows.len() != 1 {
                return Err(err(
                    "colors.texts",
                    format!("give the text row {role} for {mode} exactly once"),
                    Some("texts".into()),
                ));
            }
            let r = rows[0];
            let field = format!("texts.{mode}.{role}");
            match (r.by.as_str(), r.l) {
                ("value", Some(l)) => lch(&field, l, r.c, r.h)?,
                ("value", None) => {
                    return Err(err("colors.texts", "by \"value\" needs l", Some(field)));
                }
                ("rule", _) if role == "text" || role == "inverse" => {
                    return Err(err(
                        "colors.texts",
                        "text and inverse are given by value",
                        Some(field),
                    ));
                }
                ("rule", None) => lch(&field, 0.0, r.c, r.h)?,
                ("rule", Some(_)) => {
                    return Err(err(
                        "colors.texts",
                        "by \"rule\" leaves l empty",
                        Some(field),
                    ));
                }
                _ => {
                    return Err(err(
                        "colors.value_enum",
                        "use one of: value, rule",
                        Some(format!("{field}.by")),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Structural validation of a signal scheme (hook `validate`).
pub fn validate_signal(s: &SignalScheme) -> Result<(), Error> {
    common(
        &s.key,
        &s.family,
        &s.title,
        s.summary.as_deref(),
        s.builtin,
        s.edition,
        s.format,
        (s.color_model.as_str(), s.derivation.as_str()),
    )?;
    let mut keys: Vec<&str> = s.classes.iter().map(|k| k.key.as_str()).collect();
    keys.sort_unstable();
    let mut want = SIGNAL_KEYS.to_vec();
    want.sort_unstable();
    if keys != want {
        return Err(err(
            "colors.signal_classes",
            "give exactly the 16 signal classes",
            Some("classes".into()),
        ));
    }
    for (i, k) in s.classes.iter().enumerate() {
        let field = format!("classes.{}", k.key);
        enumeration(format!("{field}.group"), &k.group, &SIGNAL_GROUPS)?;
        if k.icon.len() > MAX_KEY {
            return Err(err(
                "colors.text_length",
                "shorten the icon name to at most 64 characters",
                Some(format!("{field}.icon")),
            ));
        }
        if !key_ok(&k.icon) {
            return Err(err(
                "colors.value_range",
                "name an icon of the frame's icon set: [a-z][a-z0-9-]*",
                Some(format!("{field}.icon")),
            ));
        }
        if s.classes[..i].iter().any(|o| o.icon == k.icon) {
            return Err(err(
                "colors.signal_icon_duplicate",
                format!(
                    "give {} its own icon: color vision deficiencies need the icon",
                    k.key
                ),
                Some(format!("{field}.icon")),
            ));
        }
        lch(&field, k.l, k.c, k.h)?;
        lock(&field, k.dark_lock, k.dark_l, k.dark_c, k.dark_h)?;
    }
    let d = s.dark_rule;
    range("darkRule.add", d.add, -1.0, 1.0, false)?;
    range("darkRule.min", d.min, 0.0, 1.0, false)?;
    range("darkRule.max", d.max, 0.0, 1.0, false)?;
    range("darkRule.cf", d.cf, 0.0, 2.0, false)?;
    if d.min > d.max {
        return Err(err(
            "colors.value_range",
            "min must not be larger than max",
            Some("darkRule.min".into()),
        ));
    }
    range("surfaceLight", s.surface_light, 0.0, 1.0, false)?;
    range("surfaceDark", s.surface_dark, 0.0, 1.0, false)?;
    Ok(())
}

/// Structural validation of either kind.
pub fn validate(s: &Scheme) -> Result<(), Error> {
    match s {
        Scheme::Base(b) => validate_base(b),
        Scheme::Signal(g) => validate_signal(g),
    }
}

/// The room rule of `validate`: in the room `colors` no object may be built in.
pub fn validate_room(s: &Scheme, room: &str) -> Result<(), Error> {
    let (builtin, edition, supersedes, family, key) = match s {
        Scheme::Base(b) => (
            b.builtin,
            b.edition,
            b.supersedes.is_some(),
            &b.family,
            &b.key,
        ),
        Scheme::Signal(g) => (
            g.builtin,
            g.edition,
            g.supersedes.is_some(),
            &g.family,
            &g.key,
        ),
    };
    // the field names the first mark of a built-in scheme the object carries
    let field = if builtin {
        Some("builtin")
    } else if edition != 0 {
        Some("edition")
    } else if supersedes {
        Some("supersedes")
    } else if family != key {
        Some("family")
    } else {
        None
    };
    if room == "colors"
        && let Some(field) = field
    {
        let hint = match field {
            "builtin" => {
                "built-in schemes cannot be changed; clone the scheme and change the copy, which has builtin false"
            }
            "edition" => "a custom scheme has edition 0; set edition to 0",
            "supersedes" => "only a built-in scheme supersedes another; remove the supersedes link",
            _ => "a custom scheme keeps family equal to key; set family to the key",
        };
        return Err(err("colors.builtin_readonly", hint, Some(field.into())));
    }
    Ok(())
}

/// The eight bytes every PNG file starts with.
pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Logo: a PNG or an SVG image of at most 256 KiB whose content matches its media type.
///
/// `content` are the bytes of the content where the caller can read them: for PNG the first
/// eight suffice, for SVG all of them are needed.
///
/// - `image/png`: if `content` is given it must start with the PNG signature; without `content`
///   the media type decides alone.
/// - `image/svg+xml`: content starting with the PNG signature gives `colors.logo_type`; other
///   content must pass [`crate::svg::validate_logo_svg`]. There is no fallback to the media type: without
///   `content` the logo is refused (`colors.logo_svg`, field `syntax`).
/// - Any other media type gives `colors.logo_type`.
///
/// The size is checked before the content (`colors.logo_size`).
pub fn validate_logo(media_type: &str, content: Option<&[u8]>, size: usize) -> Result<(), Error> {
    let png = content.map(|c| c.starts_with(&PNG_SIGNATURE));
    let svg = match media_type {
        "image/png" if png != Some(false) => false,
        "image/svg+xml" if png != Some(true) => true,
        _ => {
            return Err(err(
                "colors.logo_type",
                "upload the logo as PNG or SVG, with the media type that matches its content",
                None,
            ));
        }
    };
    if size > MAX_LOGO {
        return Err(err(
            "colors.logo_size",
            "the logo may have at most 256 KiB",
            None,
        ));
    }
    if !svg {
        return Ok(());
    }
    match content {
        Some(bytes) => validate_logo_svg(bytes),
        None => Err(err(
            "colors.logo_svg",
            "the content of the SVG logo could not be read; upload it again",
            Some("syntax".into()),
        )),
    }
}

/// Input limits of `check` and `preview`.
pub fn validate_size(definition_bytes: usize, modules: usize) -> Result<(), Error> {
    if definition_bytes > MAX_DEFINITION {
        return Err(err(
            "colors.too_large",
            "a definition may have at most 64 KiB",
            Some("definition".into()),
        ));
    }
    if modules > MAX_MODULES {
        return Err(err(
            "colors.too_large",
            "pass at most 200 modules",
            Some("modules".into()),
        ));
    }
    Ok(())
}

/// Input limits of `modules` in `check` and `preview`: at most 200 entries, each name at most 64
/// Unicode characters (not bytes). They hold for every kind of scheme, also where the list is not
/// evaluated (signal schemes), so the same input is never accepted for one scheme and rejected
/// for another.
pub fn validate_modules(modules: &[Module]) -> Result<(), Error> {
    validate_size(0, modules.len())?;
    if let Some(i) = modules
        .iter()
        .position(|m| m.name.chars().count() > MAX_MODULE_NAME)
    {
        return Err(err(
            "colors.too_large",
            format!("a module name may have at most {MAX_MODULE_NAME} characters"),
            Some(format!("modules[{i}].name")),
        ));
    }
    Ok(())
}

/// The tenant's choice, as ids of schemes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TenantChoice {
    pub color_scheme: Option<String>,
    pub allowed: Vec<String>,
    pub signal: Option<String>,
    pub contrast_scheme: Option<String>,
}

/// A person's choice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersonChoice {
    pub scheme: Option<String>,
    pub high_contrast: bool,
}

/// Kind of a referenced object, as the hook reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Base,
    Signal,
    Other,
}

/// Deleting a scheme the tenant's configuration refers to. `tenant` is the configuration: its id
/// and its choice.
///
/// `field` names the first reference to the scheme (`colorScheme`, `allowed[<i>]`, `signal`,
/// `contrastScheme`); `target` is the configuration, where the next step lies.
pub fn validate_delete(id: &str, tenant: Option<(&str, &TenantChoice)>) -> Result<(), Error> {
    if let Some((config, t)) = tenant {
        let used = if t.color_scheme.as_deref() == Some(id) {
            Some("colorScheme".to_string())
        } else if let Some(i) = t.allowed.iter().position(|a| a == id) {
            Some(format!("allowed[{i}]"))
        } else if t.signal.as_deref() == Some(id) {
            Some("signal".to_string())
        } else if t.contrast_scheme.as_deref() == Some(id) {
            Some("contrastScheme".to_string())
        } else {
            None
        };
        if let Some(field) = used {
            let mut e = err(
                "colors.in_use",
                format!("choose another scheme for {field} in the tenant's configuration first"),
                Some(field),
            );
            e.target = Some(config.to_string());
            return Err(e);
        }
    }
    Ok(())
}

/// Hook `checkChoice` on the tenant's configuration. `field` names the reference that is wrong
/// (`allowed[<i>]` with the index of the entry); `target` is the scheme it names, where there is
/// one.
pub fn check_config(t: &TenantChoice, kind: impl Fn(&str) -> Kind) -> Result<(), Error> {
    let wrong = |field: String, hint: &str, target: Option<&String>| {
        let mut e = err("colors.config_scheme", hint, Some(field));
        e.target = target.cloned();
        e
    };
    let is = |id: &Option<String>, k: Kind| id.as_deref().is_some_and(|i| kind(i) == k);
    if !is(&t.color_scheme, Kind::Base) {
        return Err(wrong(
            "colorScheme".into(),
            "choose a base scheme as the default",
            t.color_scheme.as_ref(),
        ));
    }
    if let Some(i) = t.allowed.iter().position(|a| kind(a) != Kind::Base) {
        return Err(wrong(
            format!("allowed[{i}]"),
            "allow only base schemes",
            Some(&t.allowed[i]),
        ));
    }
    if t.contrast_scheme.is_some() && !is(&t.contrast_scheme, Kind::Base) {
        return Err(wrong(
            "contrastScheme".into(),
            "choose a base scheme for high contrast",
            t.contrast_scheme.as_ref(),
        ));
    }
    if !is(&t.signal, Kind::Signal) {
        return Err(wrong(
            "signal".into(),
            "choose a signal scheme",
            t.signal.as_ref(),
        ));
    }
    Ok(())
}

/// Hook `checkChoice` on the configuration of another module: `colorScheme` may be empty, but what
/// it names, `target`, is a base scheme.
pub fn check_color_scheme(target: &str, kind: Kind) -> Result<(), Error> {
    if kind == Kind::Base {
        return Ok(());
    }
    let mut e = err(
        "colors.config_scheme",
        "point colorScheme to a base scheme, or leave it empty",
        Some("colorScheme".into()),
    );
    e.target = Some(target.to_string());
    Err(e)
}

/// Hook `checkChoice` on a person's settings: `allowed` says whether the person may choose the scheme
/// (the caller compares it with the default and the allowed schemes, editions by their family);
/// `default` is the default scheme where the person may be told it, the `target` of the error.
pub fn check_settings(allowed: bool, default: Option<&str>) -> Result<(), Error> {
    if allowed {
        return Ok(());
    }
    let mut e = err(
        "colors.not_allowed",
        "choose the default scheme or one of the allowed schemes",
        Some("scheme".into()),
    );
    e.target = default.map(str::to_string);
    Err(e)
}

/// The effective base scheme: 1. high contrast, 2. the person's allowed choice, 3. the tenant's
/// default, 4. without configuration `newest_standard`.
pub fn effective_base(
    tenant: Option<&TenantChoice>,
    person: Option<&PersonChoice>,
    newest_standard: &str,
) -> String {
    let Some(t) = tenant else {
        return newest_standard.to_string();
    };
    let Some(default) = t.color_scheme.clone() else {
        return newest_standard.to_string();
    };
    if let Some(p) = person {
        if p.high_contrast
            && let Some(c) = &t.contrast_scheme
        {
            return c.clone();
        }
        if let Some(s) = &p.scheme
            && (*s == default || t.allowed.contains(s))
        {
            return s.clone();
        }
    }
    default
}

/// The newest edition of a family among the given schemes.
pub fn newest_edition<'a>(schemes: &'a [Scheme], family: &str) -> Option<&'a Scheme> {
    let edition = |s: &Scheme| match s {
        Scheme::Base(b) => b.edition,
        Scheme::Signal(g) => g.edition,
    };
    schemes
        .iter()
        .filter(|s| s.family() == family)
        .max_by_key(|s| edition(s))
}

/// A copy of a scheme, to check what a clone would give and to make test data (the component leaves the
/// copy itself to the kernel): all notated values, not built in, `origin` on the source, `key` as given
/// or `<family>-copy` (with a running number while taken), `family` equal to the new key.
/// A given key must match the key pattern (`colors.key`); the copy is validated as a whole.
pub fn clone_scheme(
    source: &Scheme,
    source_id: &str,
    title: &str,
    key: Option<&str>,
    taken: &[&str],
) -> Result<Scheme, Error> {
    let key = match key {
        Some(k) if !key_ok(k) => {
            return Err(err(
                "colors.key",
                "key must match [a-z][a-z0-9-]* with at most 64 characters",
                Some("key".into()),
            ));
        }
        Some(k) => k.to_string(),
        None => {
            let base = format!("{}-copy", source.family());
            let mut k = base.clone();
            let mut i = 2;
            while taken.contains(&k.as_str()) {
                k = format!("{base}-{i}");
                i += 1;
            }
            k
        }
    };
    let mut c = source.clone();
    match &mut c {
        Scheme::Base(b) => {
            (b.key, b.family, b.title) = (key.clone(), key, title.to_string());
            (b.builtin, b.edition, b.supersedes, b.origin) =
                (false, 0, None, Some(source_id.to_string()));
        }
        Scheme::Signal(g) => {
            (g.key, g.family, g.title) = (key.clone(), key, title.to_string());
            (g.builtin, g.edition, g.supersedes, g.origin) =
                (false, 0, None, Some(source_id.to_string()));
        }
    }
    validate(&c)?;
    Ok(c)
}
