//! Errors of the module in the kernel's form:
//! `{"error_id", "description", "params", "hint", "status"}`.
//!
//! The texts have one source, the module's English texts (`i3cm/i18n/en.ftl`, compiled in):
//! `description` is `error-<name>` and, for the component's own errors, `hint` is
//! `error-<name>-hint`, each with the field put in for `{ $field }`. An error of the logic crate
//! keeps the hint the logic crate gives, which names the concrete next step. `field` and `target`
//! travel in `params` as fields of their own: the module's pages show the text in the person's
//! language with `$field`, and make a link of `target`.

use serde_json::{Map, Value, json};

/// The English texts of the module.
pub const EN: &str = include_str!("../../../i3cm/i18n/en.ftl");

/// Every error of the module with the HTTP status it answers with: 409 when the state of other
/// objects stands in the way, 404 when something cannot be found or read, 422 for values that
/// break a rule of the module, and 400, the kernel's default, for everything else.
pub const ERRORS: [(&str, u16); 31] = [
    ("colors.builtin_readonly", 409),
    ("colors.key", 422),
    ("colors.length", 422),
    ("colors.value_range", 422),
    ("colors.value_enum", 422),
    ("colors.text_length", 422),
    ("colors.rules", 422),
    ("colors.texts", 422),
    ("colors.lock", 422),
    ("colors.signal_classes", 422),
    ("colors.signal_icon_duplicate", 422),
    ("colors.logo_type", 422),
    ("colors.logo_size", 422),
    ("colors.logo_svg", 422),
    ("colors.in_use", 409),
    ("colors.kind_fixed", 409),
    ("colors.config_scheme", 422),
    ("colors.config_room", 422),
    ("colors.not_allowed", 422),
    ("colors.scheme_unusable", 422),
    ("colors.format", 422),
    ("colors.definition", 400),
    ("colors.too_large", 400),
    ("colors.no_access", 404),
    ("colors.unreadable", 404),
    ("colors.unknown_operation", 404),
    ("colors.lifecycle_event", 400),
    ("colors.kernel_answer", 400),
    ("colors.builtin_missing", 409),
    ("colors.builtin_conflict", 409),
    ("colors.params", 400),
];

/// The text of `key` in the English texts, if there is one.
pub fn text(key: &str) -> Option<&'static str> {
    EN.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(" = "))
}

/// The key of an error's text: `colors.in_use` is `error-in-use`.
pub fn text_key(error_id: &str) -> String {
    let name = error_id.strip_prefix("colors.").unwrap_or(error_id);
    format!("error-{}", name.replace('_', "-"))
}

/// The HTTP status of an error (400 for an id that is not in [`ERRORS`]; a test keeps every
/// error of the texts in the table).
pub fn status(error_id: &str) -> u16 {
    ERRORS
        .iter()
        .find(|(id, _)| *id == error_id)
        .map_or(400, |(_, s)| *s)
}

/// A text with the field put in; without a field, ` ({ $field })` goes and `{ $field }` reads
/// "a field", so no placeholder is ever left.
fn fill(text: &str, field: Option<&str>) -> String {
    match field {
        Some(f) => text.replace("{ $field }", f),
        None => text
            .replace(" ({ $field })", "")
            .replace("{ $field }", "a field"),
    }
}

/// The description of an error: its English text, the field put in.
pub fn description(error_id: &str, field: Option<&str>) -> String {
    fill(
        text(&text_key(error_id)).unwrap_or("The colors module refused the request."),
        field,
    )
}

/// The hint of an error from the English texts, the field put in.
pub fn hint(error_id: &str, field: Option<&str>) -> String {
    fill(
        text(&format!("{}-hint", text_key(error_id))).unwrap_or(""),
        field,
    )
}

fn build(
    error_id: &str,
    hint: String,
    field: Option<&str>,
    target: Option<&str>,
    mut params: Map<String, Value>,
) -> String {
    if let Some(f) = field {
        params.insert("field".into(), json!(f));
    }
    if let Some(t) = target {
        params.insert("target".into(), json!(t));
    }
    json!({
        "error_id": error_id,
        "description": description(error_id, field),
        "params": params,
        "hint": hint,
        "status": status(error_id),
    })
    .to_string()
}

/// An error of the component as the JSON text `run` returns, with the hint of the texts.
/// `params` takes further values beside `field` and `target`.
pub fn error(
    error_id: &str,
    field: Option<&str>,
    target: Option<&str>,
    params: Map<String, Value>,
) -> String {
    build(error_id, hint(error_id, field), field, target, params)
}

/// As [`error`] without further values, with the hint `hint_key` of the texts in place of the error's
/// own.
pub fn error_with_hint(error_id: &str, hint_key: &str, field: Option<&str>) -> String {
    let hint = fill(text(hint_key).unwrap_or(""), field);
    build(error_id, hint, field, None, Map::new())
}

/// An error of the logic crate in the kernel's form, with the logic crate's hint.
pub fn from_logic(e: &colors_logic::Error) -> String {
    build(
        e.error,
        e.hint.clone(),
        e.field.as_deref(),
        e.target.as_deref(),
        Map::new(),
    )
}

/// An answer of the kernel that does not have the form the module expects.
pub fn kernel_answer(function: &str) -> String {
    let mut params = Map::new();
    params.insert("function".into(), json!(function));
    error("colors.kernel_answer", None, None, params)
}
