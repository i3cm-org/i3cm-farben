//! Errors of the module in the kernel's form:
//! `{"error_id", "description", "params", "hint", "status"}`.
//!
//! `description` is the English text of the module's texts (`error-<name>` in
//! `i3cm/i18n/en.ftl`, compiled in), with the field put in for `{ $field }`; `hint` names the next
//! step. `field` and `target` travel in `params` as fields of their own: the module's pages show
//! the text in the person's language with `$field`, and make a link of `target`.

use serde_json::{Map, Value, json};

/// The English texts of the module; the source of every `description`.
const EN: &str = include_str!("../../../i3cm/i18n/en.ftl");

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

/// The HTTP status an error answers with: 409 when the state of other objects stands in the way,
/// 404 when something cannot be read, 422 for values that break a rule, 400 for a request that
/// cannot be read.
pub fn status(error_id: &str) -> u16 {
    match error_id {
        "colors.builtin_readonly" | "colors.in_use" => 409,
        "colors.no_access" => 404,
        "colors.key"
        | "colors.length"
        | "colors.value_range"
        | "colors.value_enum"
        | "colors.text_length"
        | "colors.rules"
        | "colors.texts"
        | "colors.lock"
        | "colors.signal_classes"
        | "colors.signal_icon_duplicate"
        | "colors.logo_type"
        | "colors.logo_size"
        | "colors.logo_svg"
        | "colors.config_scheme"
        | "colors.not_allowed"
        | "colors.format" => 422,
        _ => 400,
    }
}

/// The description of an error: its English text, the field put in.
pub fn description(error_id: &str, field: Option<&str>) -> String {
    let text = text(&text_key(error_id)).unwrap_or("The colors module refused the request.");
    match field {
        Some(f) => text.replace("{ $field }", f),
        None => text.to_string(),
    }
}

/// An error of the module as the JSON text `run` returns. `params` takes further values beside
/// `field` and `target`.
pub fn error(
    error_id: &str,
    hint: &str,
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

/// An error of the logic crate in the kernel's form.
pub fn from_logic(e: &colors_logic::Error) -> String {
    error(
        e.error,
        &e.hint,
        e.field.as_deref(),
        e.target.as_deref(),
        Map::new(),
    )
}

/// An answer of the kernel that does not have the form the module expects.
pub fn kernel_answer(function: &str) -> String {
    let mut params = Map::new();
    params.insert("function".into(), json!(function));
    error(
        "colors.kernel_answer",
        "report this to the operator together with the versions of the kernel and of the module",
        None,
        None,
        params,
    )
}
