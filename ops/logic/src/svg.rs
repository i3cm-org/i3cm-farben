//! The check of an SVG logo: an allow list over the parsed document.
//!
//! [`validate_logo_svg`] accepts an SVG image only if everything in it is on a fixed list of
//! what a logo needs. Anything not on the list is refused. Every refusal is the error
//! `colors.logo_svg`; its `field` names what was found and its `hint` what to remove.
//!
//! The check runs in phases. Within a phase the first finding in document order is reported:
//!
//! 1. Form: size, one optional BOM, UTF-8, a strict XML declaration, at most 200 attributes per
//!    element and 100 namespace declarations (counted on the text before parsing), well-formed
//!    XML, no DOCTYPE.
//! 2. Every node in document order: processing instructions, comments and text outside
//!    `<style>`, elements and their names, depth and counts, attributes and their values, the
//!    text of `<style>`, duplicate ids, the number of references.
//! 3. Every reference has a target.
//! 4. No `use` points with its `href` to a `use` or to an element containing one.
//! 5. The reference graph has no cycle.
//! 6. No path in that graph crosses more than three references.
//! 7. The graph has at most 300,000 paths from the root (element instances to draw).
//!
//! # The reference graph
//!
//! A browser draws an element with the references it carries itself and with those it inherits:
//! `fill="url(#p)"` on a group applies to every element inside it, also to the content of a
//! pattern inside that group. The graph is therefore conservative: a reference in an attribute
//! of an element `e` is an edge to the target from `e` **and from every element below `e`**,
//! whether or not the property is inherited. References in `<style>` are refused altogether (a
//! rule may apply anywhere), and custom properties are allowed only as the scheme's color names
//! with color values (`:root { --i3cm-scheme-03: #c98a2b }`, `fill="var(--i3cm-scheme-03)"`),
//! which never hold a reference; so every reference sits in an attribute.
//!
//! The graph is built without materializing these edges: each element `d` gets a second node
//! `I(d)`, "the references in effect at `d`", with the edges `d → I(d)`, `I(d) → I(parent of d)`
//! and `I(e) → target` for every reference `e` carries (weight 1; all other edges weight 0).
//! A path `d → I(d) → … → I(e) → t` exists exactly when `e` is `d` or an ancestor of `d` and
//! references `t`, so paths, cycles and weights are those of the conservative graph, with
//! twice the elements and linearly many edges. Next to the edges `parent → child` this graph
//! answers three questions in one depth-first search: is there a cycle, what is the largest
//! number of references on a path (at most three), and how many paths start at the root. Every
//! element instance a browser draws, also inside a pattern, mask, clip path or `use`, follows
//! such a path, so the last number bounds the drawing work.
//!
//! The content a `use` draws inherits from the `use` and its ancestors, not from the ancestors
//! of its target. So for each `use` with target `t` the node `I(t)` also leads to `I(parent of
//! the use)` and to every target of the use other than its `href` (which would close a cycle
//! through every `use`). All instances of `t` share one node, so each counts the references of
//! every `use` of `t`: an upper bound again, which may also report a cycle that only the merged
//! instances form.
//!
//! A gradient draws nothing: no child of it is drawn and it inherits nothing it would draw.
//! Its node therefore leads only to its own references (an `href` to another gradient), not to
//! its children and not to `I(gradient)`. A group may thus name a gradient defined inside it;
//! `href` chains between gradients still count for cycles and chains.
//!
//! The XML reader is `roxmltree` with DTD support switched off: it expands only the five
//! predefined entities and character references, never an entity declared in the document. Any
//! error of the reader is a refusal (`syntax`, or `doctype` for a DOCTYPE), never a pass.

use std::collections::BTreeMap;

use crate::model::SIGNAL_KEYS;
use crate::rules::{Error, MAX_LOGO, err};

/// The namespace every element must be in.
pub const SVG_NS: &str = "http://www.w3.org/2000/svg";
/// The namespace of the only namespaced attribute besides `xml:space` and `xml:lang`: `href`.
pub const XLINK_NS: &str = "http://www.w3.org/1999/xlink";
/// The XML namespace (`xml:space`, `xml:lang`).
pub const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// Most elements in a logo.
pub const MAX_ELEMENTS: usize = 5000;
/// Most `use` elements in a logo.
pub const MAX_USE: usize = 100;
/// Deepest nesting of elements; the root element is at depth 1.
pub const MAX_DEPTH: usize = 64;
/// Most references in a logo, every `href` and every `url(#…)` counted where it is written.
pub const MAX_REFERENCES: usize = 200;
/// Most references on any path of the reference graph.
pub const MAX_CHAIN: u32 = 3;
/// Most paths from the root in the reference graph: element instances a browser may draw.
pub const MAX_INSTANCES: u64 = 300_000;
/// Most attributes on one element, namespace declarations included. Checked on the text before
/// parsing, because the reader compares every attribute of an element with every other.
pub const MAX_ATTRIBUTES: usize = 200;
/// Most namespace declarations (`xmlns`, `xmlns:*`) in a logo. Checked on the text before
/// parsing, because the reader compares every declaration with those in scope.
pub const MAX_NAMESPACES: usize = 100;
/// Longest name or function name carried into `field` or `hint`, in characters.
const MAX_NAME: usize = 64;

/// Elements a logo may contain (local names in the SVG namespace, exact case).
pub const ELEMENTS: &[&str] = &[
    "svg",
    "g",
    "defs",
    "symbol",
    "use",
    "title",
    "desc",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "text",
    "tspan",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "mask",
    "pattern",
    "style",
];

/// Functions allowed in values (compared without regard to ASCII case). `var` is not among
/// them: it is allowed only in the form of the scheme's color names (see [`scheme_name`]), and
/// other custom properties are refused, because a reference in one would reach every element
/// that reads it.
pub const FUNCTIONS: &[&str] = &[
    "url",
    "rgb",
    "rgba",
    "hsl",
    "hsla",
    "calc",
    "matrix",
    "translate",
    "translatex",
    "translatey",
    "scale",
    "scalex",
    "scaley",
    "rotate",
    "skewx",
    "skewy",
];

/// Functions (pseudo-classes) allowed in addition in the text of `<style>`.
pub const STYLE_FUNCTIONS: &[&str] = &["not", "nth-child", "nth-of-type"];

const ELEMENT_LIST: &str = "svg, g, defs, symbol, use, title, desc, path, rect, circle, ellipse, \
    line, polyline, polygon, text, tspan, linearGradient, radialGradient, stop, clipPath, mask, \
    pattern, style";
const FUNCTION_LIST: &str = "url, rgb, rgba, hsl, hsla, calc, matrix, translate, translateX, \
    translateY, scale, scaleX, scaleY, rotate, skewX, skewY";
const PLAIN: &str = "a drawing program can export plain or optimized SVG without editor data";

fn fail(field: impl Into<String>, hint: impl Into<String>) -> Error {
    err("colors.logo_svg", hint, Some(field.into()))
}

/// A name from the document as it may appear in a message: at most 64 characters, every
/// character outside `[A-Za-z0-9_.-]` replaced by `?`.
pub fn safe_name(name: &str) -> String {
    name.chars()
        .take(MAX_NAME)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// `[A-Za-z_][A-Za-z0-9_.-]*`, the form of an id a reference may name.
fn id_ok(id: &str) -> bool {
    id_len(id.as_bytes()) == id.len() && !id.is_empty()
}

/// Length of the id at the start of `s` (0 if there is none).
fn id_len(s: &[u8]) -> usize {
    match s.first() {
        Some(c) if c.is_ascii_alphabetic() || *c == b'_' => {
            1 + s[1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
                .count()
        }
        _ => 0,
    }
}

/// A byte that may be part of a CSS name: ASCII letters and digits, `-`, `_`, and every byte of
/// a non-ASCII character.
fn name_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c >= 0x80
}

/// Whether `name` starts like a CSS identifier, so that `name(` is a function token: a letter,
/// `_` or a non-ASCII character, optionally after one `-`. A lone `-` (`calc(a - (b))`) or a
/// leading digit (a number) is not a function name.
fn function_name(name: &str) -> bool {
    let b = name.strip_prefix('-').unwrap_or(name).as_bytes();
    b.first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_' || *c >= 0x80 || *c == b'-')
}

/// Attributes that may use a color name of the scheme through `var()`, besides `style`.
pub const COLOR_ATTRIBUTES: &[&str] = &[
    "fill",
    "stroke",
    "stop-color",
    "flood-color",
    "lighting-color",
    "color",
];

/// CSS color keywords a color value may be (compared without regard to ASCII case).
const COLOR_KEYWORDS: &[&str] = &[
    "transparent",
    "currentcolor",
    "aliceblue",
    "antiquewhite",
    "aqua",
    "aquamarine",
    "azure",
    "beige",
    "bisque",
    "black",
    "blanchedalmond",
    "blue",
    "blueviolet",
    "brown",
    "burlywood",
    "cadetblue",
    "chartreuse",
    "chocolate",
    "coral",
    "cornflowerblue",
    "cornsilk",
    "crimson",
    "cyan",
    "darkblue",
    "darkcyan",
    "darkgoldenrod",
    "darkgray",
    "darkgreen",
    "darkgrey",
    "darkkhaki",
    "darkmagenta",
    "darkolivegreen",
    "darkorange",
    "darkorchid",
    "darkred",
    "darksalmon",
    "darkseagreen",
    "darkslateblue",
    "darkslategray",
    "darkslategrey",
    "darkturquoise",
    "darkviolet",
    "deeppink",
    "deepskyblue",
    "dimgray",
    "dimgrey",
    "dodgerblue",
    "firebrick",
    "floralwhite",
    "forestgreen",
    "fuchsia",
    "gainsboro",
    "ghostwhite",
    "gold",
    "goldenrod",
    "gray",
    "green",
    "greenyellow",
    "grey",
    "honeydew",
    "hotpink",
    "indianred",
    "indigo",
    "ivory",
    "khaki",
    "lavender",
    "lavenderblush",
    "lawngreen",
    "lemonchiffon",
    "lightblue",
    "lightcoral",
    "lightcyan",
    "lightgoldenrodyellow",
    "lightgray",
    "lightgreen",
    "lightgrey",
    "lightpink",
    "lightsalmon",
    "lightseagreen",
    "lightskyblue",
    "lightslategray",
    "lightslategrey",
    "lightsteelblue",
    "lightyellow",
    "lime",
    "limegreen",
    "linen",
    "magenta",
    "maroon",
    "mediumaquamarine",
    "mediumblue",
    "mediumorchid",
    "mediumpurple",
    "mediumseagreen",
    "mediumslateblue",
    "mediumspringgreen",
    "mediumturquoise",
    "mediumvioletred",
    "midnightblue",
    "mintcream",
    "mistyrose",
    "moccasin",
    "navajowhite",
    "navy",
    "oldlace",
    "olive",
    "olivedrab",
    "orange",
    "orangered",
    "orchid",
    "palegoldenrod",
    "palegreen",
    "paleturquoise",
    "palevioletred",
    "papayawhip",
    "peachpuff",
    "peru",
    "pink",
    "plum",
    "powderblue",
    "purple",
    "rebeccapurple",
    "red",
    "rosybrown",
    "royalblue",
    "saddlebrown",
    "salmon",
    "sandybrown",
    "seagreen",
    "seashell",
    "sienna",
    "silver",
    "skyblue",
    "slateblue",
    "slategray",
    "slategrey",
    "snow",
    "springgreen",
    "steelblue",
    "tan",
    "teal",
    "thistle",
    "tomato",
    "turquoise",
    "violet",
    "wheat",
    "white",
    "whitesmoke",
    "yellow",
    "yellowgreen",
];

/// Whether `name` is one of the 77 color names of the scheme, exactly as written (lower case):
/// `--i3cm-scheme-00` to `-23`, `--i3cm-paper`, `--i3cm-text`, `-text-muted`, `-text-inverse`,
/// `-text-disabled`, and `--i3cm-signal-<key>`, `-<key>-text`, `-<key>-surface` for the 16
/// signal keys. The same names as for icons.
pub fn scheme_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("--i3cm-") else {
        return false;
    };
    if let Some(n) = rest.strip_prefix("scheme-") {
        let b = n.as_bytes();
        return b.len() == 2
            && b.iter().all(u8::is_ascii_digit)
            && (b[0] - b'0') * 10 + (b[1] - b'0') < 24;
    }
    if let Some(key) = rest.strip_prefix("signal-") {
        let key = key
            .strip_suffix("-text")
            .or_else(|| key.strip_suffix("-surface"))
            .unwrap_or(key);
        return SIGNAL_KEYS.contains(&key);
    }
    matches!(
        rest,
        "paper" | "text" | "text-muted" | "text-inverse" | "text-disabled"
    )
}

/// Length of the color value at the start of `s`, or `None`: a hex value (`#` and 3, 4, 6 or 8
/// hex digits), `rgb()`, `rgba()`, `hsl()` or `hsla()` with numbers, percent signs, commas,
/// slashes, signs and white space only, or a color keyword. Never a reference.
fn color_len(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let word = b.iter().take_while(|c| name_byte(**c)).count();
    if b.first() == Some(&b'#') {
        let n = b[1..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
        let next = b.get(1 + n).copied();
        return (matches!(n, 3 | 4 | 6 | 8) && !next.is_some_and(name_byte)).then_some(1 + n);
    }
    let lower = s[..word].to_ascii_lowercase();
    if matches!(lower.as_str(), "rgb" | "rgba" | "hsl" | "hsla") && b.get(word) == Some(&b'(') {
        let args = &b[word + 1..];
        let n = args
            .iter()
            .take_while(|c| {
                c.is_ascii_digit()
                    || matches!(c, b'.' | b'%' | b',' | b'/' | b'+' | b'-')
                    || c.is_ascii_whitespace()
            })
            .count();
        let ok = args.get(n) == Some(&b')') && args[..n].iter().any(u8::is_ascii_digit);
        return ok.then_some(word + 1 + n + 1);
    }
    (word > 0 && COLOR_KEYWORDS.contains(&lower.as_str())).then_some(word)
}

/// Whether `v` is exactly one color value, white space around it allowed.
fn color_ok(v: &str) -> bool {
    let t = v.trim_matches(|c: char| c.is_ascii_whitespace());
    color_len(t) == Some(t.len())
}

/// Whether the text of `<style>` (comments removed) is exactly a declaration block of scheme
/// colors: `:root { <name>: <color>; … }`, with names of [`scheme_name`] and colors of
/// [`color_len`], and nothing else.
fn declaration_block_ok(v: &str) -> bool {
    let ws = |c: char| c.is_ascii_whitespace();
    let Some(rest) = v.trim_matches(ws).strip_prefix(":root") else {
        return false;
    };
    let Some(body) = rest
        .trim_start_matches(ws)
        .strip_prefix('{')
        .and_then(|r| r.strip_suffix('}'))
    else {
        return false;
    };
    body.split(';').all(|decl| {
        if decl.trim_matches(ws).is_empty() {
            return true;
        }
        let Some((name, value)) = decl.split_once(':') else {
            return false;
        };
        scheme_name(name.trim_matches(ws)) && color_ok(value)
    })
}

/// Replaces every `var(<name>)` and `var(<name>, <color>)` with a scheme color name in `v` by a
/// plain color, so the rest of the check sees no custom property. `allowed` says whether the
/// attribute may use `var()` at all. Any other use of `var(` is refused (`style`).
fn replace_scheme_vars(v: &str, allowed: bool) -> Result<String, Error> {
    let refused = || {
        fail(
            "style",
            "var() may only name a color of the scheme (such as --i3cm-scheme-03 or \
             --i3cm-signal-ok), optionally with a color as fallback, in fill, stroke, \
             stop-color, flood-color, lighting-color, color or style",
        )
    };
    let lower = v.to_ascii_lowercase();
    let b = v.as_bytes();
    let (mut out, mut from, mut search) = (String::new(), 0, 0);
    while let Some(p) = lower[search..].find("var(") {
        let i = search + p;
        search = i + 4;
        if i > 0 && name_byte(b[i - 1]) {
            // part of a longer name (`xvar(`): left to the function rule
            continue;
        }
        if !allowed {
            return Err(refused());
        }
        let skip = |mut k: usize| {
            while b.get(k).is_some_and(u8::is_ascii_whitespace) {
                k += 1;
            }
            k
        };
        let start = skip(i + 4);
        let end_name = start + b[start..].iter().take_while(|c| name_byte(**c)).count();
        if !scheme_name(&v[start..end_name]) {
            return Err(refused());
        }
        let mut k = skip(end_name);
        if b.get(k) == Some(&b',') {
            k = skip(k + 1);
            k += color_len(&v[k..]).ok_or_else(refused)?;
            k = skip(k);
        }
        if b.get(k) != Some(&b')') {
            return Err(refused());
        }
        out.push_str(&v[from..i]);
        out.push_str("#000");
        from = k + 1;
        search = k + 1;
    }
    out.push_str(&v[from..]);
    Ok(out)
}

/// Whether `v` holds a name that starts with `--`, the form of a custom property: `--` at the
/// start or after a byte that cannot be part of a name. Inside a longer name (`.logo--dark`,
/// `Foo--Bar`) it starts nothing, so it is allowed there.
fn custom_property(v: &str) -> bool {
    let b = v.as_bytes();
    (0..b.len().saturating_sub(1))
        .any(|i| b[i] == b'-' && b[i + 1] == b'-' && (i == 0 || !name_byte(b[i - 1])))
}

/// How a value is read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    /// an attribute a browser may read as CSS: the function rule applies; `true` if the
    /// attribute may name a scheme color through `var()`
    Css(bool),
    /// the text of `<style>`: the function rule with the pseudo-classes, `@`, `</` and every
    /// `url(` refused
    Style,
    /// `id`, `class`, `lang`, `role`, `aria-*`, `data-*`: text, no function rule
    Text,
}

/// Attributes whose value no browser reads as CSS (exact names; any other spelling is read as
/// CSS, which is the stricter reading).
fn text_attribute(local: &str) -> bool {
    matches!(local, "id" | "class" | "lang" | "role")
        || local.starts_with("aria-")
        || local.starts_with("data-")
}

/// The text of `<style>` with every CSS comment replaced by a space. Strings are skipped, so a
/// `/*` inside quotes starts no comment; a string ends at its quote or at a line break, as in
/// CSS. Escapes cannot occur (a backslash is refused before).
fn strip_css_comments(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = String::with_capacity(v.len());
    let mut quote: Option<u8> = None;
    let (mut i, mut from) = (0, 0);
    while i < b.len() {
        let c = b[i];
        match quote {
            Some(q) => {
                if c == q || matches!(c, b'\n' | b'\r' | b'\x0c') {
                    quote = None;
                }
                i += 1;
            }
            None if c == b'"' || c == b'\'' => {
                quote = Some(c);
                i += 1;
            }
            None if c == b'/' && b.get(i + 1) == Some(&b'*') => {
                out.push_str(&v[from..i]);
                out.push(' ');
                i = v[i + 2..].find("*/").map_or(b.len(), |p| i + 2 + p + 2);
                from = i;
            }
            None => i += 1,
        }
    }
    out.push_str(&v[from..]);
    out
}

/// Checks one attribute value or the text of `<style>` and returns the ids it references
/// through `url(#…)`, in order.
fn check_value(v: &str, ctx: Ctx) -> Result<Vec<String>, Error> {
    if v.contains('\\') {
        return Err(fail(
            "escape",
            "remove the backslash: a logo needs no CSS escapes",
        ));
    }
    let stripped;
    let v = if let Ctx::Css(var_ok) = ctx {
        stripped = replace_scheme_vars(v, var_ok)?;
        &stripped
    } else if ctx == Ctx::Style {
        if v.contains('@') {
            return Err(fail(
                "style",
                "remove every @ rule (such as @import or @font-face) from <style>",
            ));
        }
        if v.contains("</") {
            return Err(fail("style", "remove the sequence </ from <style>"));
        }
        stripped = strip_css_comments(v);
        // either a declaration block of scheme colors, or rules without custom properties
        if (custom_property(&stripped) || stripped.to_ascii_lowercase().contains("var("))
            && declaration_block_ok(&stripped)
        {
            return Ok(Vec::new());
        }
        &stripped
    } else {
        v
    };
    if !matches!(ctx, Ctx::Text) && custom_property(v) {
        return Err(fail(
            "style",
            "remove the custom property (--name): a <style> may declare colors of the scheme \
             only as :root { --i3cm-scheme-03: #c98a2b; … } and nothing else, and values may \
             name them only through var()",
        ));
    }
    let lower = v.to_ascii_lowercase();
    let b = lower.as_bytes();
    let mut refs = Vec::new();
    for (i, _) in b.iter().enumerate().filter(|(_, c)| **c == b'(') {
        // the name before the parenthesis; in CSS also across white space (`url (…)`)
        let mut j = i;
        if !matches!(ctx, Ctx::Text) {
            while j > 0 && b[j - 1].is_ascii_whitespace() {
                j -= 1;
            }
        }
        let mut k = j;
        while k > 0 && name_byte(b[k - 1]) {
            k -= 1;
        }
        let name = &lower[k..j];
        // every `url(` counts, also at the end of a longer name (`curl(`, `xurl(`): such a
        // value is refused rather than read two ways
        let literal_url = lower[..i].ends_with("url");
        if literal_url || (!matches!(ctx, Ctx::Text) && name == "url") {
            if ctx == Ctx::Style {
                return Err(fail(
                    "reference",
                    "remove url( from <style>: a rule may apply anywhere; write the reference \
                     as an attribute, such as fill=\"url(#id)\"",
                ));
            }
            // exactly url(#<id>), no space, no quotes
            let after = &v.as_bytes()[i + 1..];
            if literal_url && name == "url" && after.first() == Some(&b'#') {
                let n = id_len(&after[1..]);
                if n > 0 && after.get(1 + n) == Some(&b')') {
                    refs.push(v[i + 2..i + 2 + n].to_string());
                    continue;
                }
            }
            return Err(fail(
                "reference",
                "a reference must have the form url(#id) to an element of the same file, \
                 without spaces or quotes",
            ));
        }
        if ctx == Ctx::Text || !function_name(name) {
            continue;
        }
        if name == "var" {
            return Err(fail(
                "style",
                "var() may only name a color of the scheme, in a color attribute or in style",
            ));
        }
        let allowed =
            FUNCTIONS.contains(&name) || (ctx == Ctx::Style && STYLE_FUNCTIONS.contains(&name));
        if !allowed {
            let extra = if ctx == Ctx::Style {
                ", and in <style> also not, nth-child, nth-of-type"
            } else {
                ""
            };
            return Err(fail(
                "function",
                format!(
                    "remove the function {}(: functions in values are not allowed except \
                     {FUNCTION_LIST}{extra}",
                    safe_name(&v[k..j])
                ),
            ));
        }
    }
    Ok(refs)
}

/// Reads the XML declaration at the start of `text`, if there is one, strictly:
/// `<?xml version="1.0"` (either quote), then optionally `encoding="UTF-8"` (any case), then
/// optionally `standalone="yes"` or `"no"`, white space between, `?>` at the end; nothing
/// else. Returns false for a declaration of any other form.
fn declaration_ok(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("<?xml") else {
        return true;
    };
    // `<?xml-stylesheet` and the like are processing instructions, refused later
    if !rest.starts_with(|c: char| c.is_ascii_whitespace() || c == '?') {
        return true;
    }
    let ws = |s: &str| s.trim_start_matches([' ', '\t', '\r', '\n']).len() < s.len();
    let skip = |s: &str| s.trim_start_matches([' ', '\t', '\r', '\n']).to_string();
    // one pseudo-attribute: S name S? = S? quoted value; returns the value and the rest
    let attr = |s: &str, name: &str| -> Option<(String, String)> {
        if !ws(s) {
            return None;
        }
        let s = skip(s);
        let s = s.strip_prefix(name)?;
        let s = skip(s);
        let s = s.strip_prefix('=')?;
        let s = skip(s);
        let q = s.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let body = &s[1..];
        let end = body.find(q)?;
        Some((body[..end].to_string(), body[end + 1..].to_string()))
    };
    let Some((version, mut rest)) = attr(rest, "version") else {
        return false;
    };
    if version != "1.0" {
        return false;
    }
    if let Some((enc, r)) = attr(&rest, "encoding") {
        if !enc.eq_ignore_ascii_case("utf-8") {
            return false;
        }
        rest = r;
    }
    if let Some((sd, r)) = attr(&rest, "standalone") {
        if sd != "yes" && sd != "no" {
            return false;
        }
        rest = r;
    }
    skip(&rest).starts_with("?>")
}

/// Position of `pat` in `b` from `from` on, or the end of `b`.
fn find(b: &[u8], from: usize, pat: &[u8]) -> usize {
    b.get(from..)
        .and_then(|s| s.windows(pat.len()).position(|w| w == pat))
        .map_or(b.len(), |p| from + p)
}

/// The limits that are checked on the text before the reader sees it, in one linear pass:
/// every start tag has at most [`MAX_ATTRIBUTES`] attributes (counted as `=` outside quotes),
/// and the document has at most [`MAX_NAMESPACES`] namespace declarations (attribute names
/// starting with `xmlns`). Comments, CDATA sections, processing instructions and declarations
/// are skipped. Returns the hint of the first limit exceeded.
fn text_limits(text: &str) -> Option<&'static str> {
    let b = text.as_bytes();
    let (mut i, mut namespaces) = (0, 0usize);
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &b[i..];
        if rest.starts_with(b"<!--") {
            i = find(b, i + 4, b"-->") + 3;
        } else if rest.starts_with(b"<![CDATA[") {
            i = find(b, i + 9, b"]]>") + 3;
        } else if rest.starts_with(b"<?") {
            i = find(b, i + 2, b"?>") + 2;
        } else if rest.starts_with(b"<!") || rest.starts_with(b"</") {
            i += 2;
        } else {
            let (mut count, mut quote) = (0usize, None);
            i += 1;
            while i < b.len() {
                let c = b[i];
                match quote {
                    Some(q) if c == q => quote = None,
                    Some(_) => {}
                    None if c == b'"' || c == b'\'' => quote = Some(c),
                    None if c == b'=' => {
                        count += 1;
                        if count > MAX_ATTRIBUTES {
                            return Some(
                                "an element may have at most 200 attributes, namespace \
                                 declarations included",
                            );
                        }
                    }
                    None if c.is_ascii_whitespace() && b[i + 1..].starts_with(b"xmlns") => {
                        namespaces += 1;
                        if namespaces > MAX_NAMESPACES {
                            return Some("a logo may declare at most 100 namespaces");
                        }
                    }
                    None if c == b'>' || c == b'<' => break,
                    None => {}
                }
                i += 1;
            }
        }
    }
    None
}

/// One element of the document, in document order.
struct Elem {
    parent: Option<usize>,
    is_use: bool,
    /// `linearGradient` or `radialGradient`: draws nothing, see the graph below
    is_gradient: bool,
    /// the target of its one `href`
    href: Option<String>,
    /// ids this element references through `url(#…)` in its attributes, in order
    urls: Vec<String>,
}

/// Checks an SVG logo (all its bytes) against the allow list. See the module documentation for
/// the rules and the order in which they apply.
pub fn validate_logo_svg(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > MAX_LOGO {
        return Err(err(
            "colors.logo_size",
            "the logo may have at most 256 KiB",
            None,
        ));
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Err(fail("syntax", "save the logo as UTF-8"));
    };
    if text.starts_with('\u{FEFF}') {
        return Err(fail(
            "syntax",
            "remove the second byte order mark: a logo starts with at most one",
        ));
    }
    if !declaration_ok(text) {
        return Err(fail(
            "syntax",
            "write the XML declaration as <?xml version=\"1.0\" encoding=\"UTF-8\"?> or leave \
             it out, and save the logo as UTF-8",
        ));
    }
    if let Some(hint) = text_limits(text) {
        return Err(fail("count", hint));
    }
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = match roxmltree::Document::parse_with_options(text, options) {
        Ok(doc) => doc,
        Err(roxmltree::Error::DtdDetected | roxmltree::Error::EntityReferenceLoop(_)) => {
            return Err(fail(
                "doctype",
                format!("remove the DOCTYPE and every entity declaration; {PLAIN}"),
            ));
        }
        Err(_) => {
            return Err(fail(
                "syntax",
                format!("the logo is not well-formed XML; {PLAIN}"),
            ));
        }
    };

    // phase 2: every node in document order
    let nodes = doc.descendants().count();
    let mut index = vec![usize::MAX; nodes];
    let mut depth: Vec<usize> = Vec::new();
    let mut elems: Vec<Elem> = Vec::new();
    let mut ids: BTreeMap<&str, usize> = BTreeMap::new();
    let mut uses = 0usize;
    let mut references = 0usize;
    for node in doc.descendants() {
        if node.is_pi() {
            return Err(fail(
                "syntax",
                "remove the processing instruction (such as <?xml-stylesheet …?>)",
            ));
        }
        if node.is_comment() {
            // `<!-->` and `<!--->` end a comment early for an HTML parser
            let t = node.text().unwrap_or_default();
            if t.starts_with('>') || t.starts_with("->") {
                return Err(fail(
                    "syntax",
                    "a comment may not start with > or ->; remove the comment",
                ));
            }
            continue;
        }
        if node.is_text() {
            let parent = node.parent().filter(|p| p.is_element());
            let in_style = parent.is_some_and(|p| {
                p.tag_name().name() == "style" && p.tag_name().namespace() == Some(SVG_NS)
            });
            if let Some(p) = parent
                && !in_style
            {
                // outside <style> text never holds `<`, and no CDATA section: an HTML parser
                // reads both differently than XML
                let start = node.range().start;
                let end = node
                    .next_sibling()
                    .map_or(p.range().end, |s| s.range().start);
                let source = text.get(start..end.max(start)).unwrap_or_default();
                if node.text().unwrap_or_default().contains('<') || source.contains("<![CDATA[") {
                    return Err(fail(
                        "syntax",
                        "remove < and CDATA sections from text outside <style>",
                    ));
                }
            }
            continue;
        }
        if !node.is_element() {
            continue;
        }
        let me = elems.len();
        index[node.id().get_usize()] = me;
        let parent = node.parent_element().map(|p| index[p.id().get_usize()]);
        if me + 1 > MAX_ELEMENTS {
            return Err(fail("count", "a logo may have at most 5,000 elements"));
        }
        let d = parent.map_or(1, |p| depth[p] + 1);
        if d > MAX_DEPTH {
            return Err(fail(
                "depth",
                "elements may be nested at most 64 levels deep",
            ));
        }
        depth.push(d);
        let tag = node.tag_name();
        let local = tag.name();
        let svg_ns = tag.namespace() == Some(SVG_NS);
        if !svg_ns || !ELEMENTS.contains(&local) || (parent.is_none() && local != "svg") {
            let hint = if parent.is_none() && local == "svg" {
                format!("add xmlns=\"{SVG_NS}\" to the root element")
            } else if parent.is_none() {
                "the root element must be svg in the SVG namespace".to_string()
            } else {
                format!(
                    "remove the element {}; allowed are the SVG elements {ELEMENT_LIST}; {PLAIN}",
                    safe_name(local)
                )
            };
            return Err(fail(format!("element:{}", safe_name(local)), hint));
        }
        let is_use = local == "use";
        if is_use {
            uses += 1;
            if uses > MAX_USE {
                return Err(fail("count", "a logo may have at most 100 use elements"));
            }
        }
        let mut urls = Vec::new();
        let mut href = None;
        for a in node.attributes() {
            let name = a.name();
            let ns = a.namespace();
            let allowed_ns = match ns {
                None => true,
                Some(XML_NS) => matches!(name, "space" | "lang"),
                Some(XLINK_NS) => name == "href",
                Some(_) => false,
            };
            if !allowed_ns || name.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("on")) {
                return Err(fail(
                    format!("attribute:{}", safe_name(name)),
                    format!(
                        "remove the attribute {}: event attributes and namespaced attributes \
                         other than xml:space, xml:lang and xlink:href are not allowed; {PLAIN}",
                        safe_name(name)
                    ),
                ));
            }
            let value = a.value();
            // without namespace `href` and `id` in any case: an HTML parser lowercases them
            let is_href =
                name.eq_ignore_ascii_case("href") && (ns.is_none() || ns == Some(XLINK_NS));
            let is_id = name.eq_ignore_ascii_case("id") && ns.is_none();
            if is_href {
                // exactly #<id>
                if value.contains('\\') {
                    return Err(fail(
                        "escape",
                        "remove the backslash: a logo needs no CSS escapes",
                    ));
                }
                if href.is_some() {
                    return Err(fail(
                        "reference",
                        "give the element one href only (href or xlink:href, not both)",
                    ));
                }
                match value.strip_prefix('#') {
                    Some(id) if id_ok(id) => href = Some(id.to_string()),
                    _ => {
                        return Err(fail(
                            "reference",
                            "href must have the form #id and name an element of the same file",
                        ));
                    }
                }
            } else {
                let ctx = if text_attribute(name) {
                    Ctx::Text
                } else {
                    Ctx::Css(ns.is_none() && (COLOR_ATTRIBUTES.contains(&name) || name == "style"))
                };
                urls.extend(check_value(value, ctx)?);
            }
            if is_id && ids.insert(value, me).is_some() {
                return Err(fail(
                    "reference",
                    format!(
                        "give each element its own id: {} is used more than once",
                        safe_name(value)
                    ),
                ));
            }
        }
        if local == "style" {
            // the style sheet is the text of the direct children, as a browser reads it
            let css: String = node
                .children()
                .filter(|c| c.is_text())
                .filter_map(|c| c.text())
                .collect();
            check_value(&css, Ctx::Style)?;
        }
        references += urls.len() + usize::from(href.is_some());
        if references > MAX_REFERENCES {
            return Err(fail("count", "a logo may have at most 200 references"));
        }
        elems.push(Elem {
            parent,
            is_use,
            is_gradient: matches!(local, "linearGradient" | "radialGradient"),
            href,
            urls,
        });
    }

    // phase 3: every reference has a target. Graph: elements 0..n, I-nodes n..2n.
    let missing = |id: &str| {
        fail(
            "reference",
            format!(
                "no element has the id {}; references must stay in the file",
                safe_name(id)
            ),
        )
    };
    let mut targets: Vec<(Option<usize>, Vec<usize>)> = Vec::with_capacity(elems.len());
    for e in &elems {
        // in the order written: href and the url(#…) of each attribute
        let href = match &e.href {
            Some(id) => Some(*ids.get(id.as_str()).ok_or_else(|| missing(id))?),
            None => None,
        };
        let urls = e
            .urls
            .iter()
            .map(|id| ids.get(id.as_str()).copied().ok_or_else(|| missing(id)))
            .collect::<Result<Vec<_>, _>>()?;
        targets.push((href, urls));
    }
    let n = elems.len();
    let mut adj: Vec<Vec<(usize, u32)>> = vec![Vec::new(); 2 * n];
    for (i, e) in elems.iter().enumerate() {
        // a gradient draws nothing: neither its children nor anything it inherits; only its
        // own references (href to another gradient) lead on
        if !e.is_gradient {
            adj[i].push((n + i, 0));
        }
        if let Some(p) = e.parent {
            if !elems[p].is_gradient {
                adj[p].push((i, 0));
            }
            adj[n + i].push((n + p, 0));
        }
        let (href, urls) = &targets[i];
        for &t in href.iter().chain(urls) {
            adj[n + i].push((t, 1));
            if e.is_gradient {
                adj[i].push((t, 1));
            }
        }
    }
    // the content a `use` draws inherits the references of the `use` and its ancestors, not
    // those of the target's ancestors: the target's I-node leads on to the I-node of the use's
    // parent and to every other target of the use (its href excluded, which would be a cycle
    // through every use)
    for (i, e) in elems.iter().enumerate() {
        if let (true, (Some(t), urls)) = (e.is_use, &targets[i]) {
            if let Some(p) = e.parent {
                adj[n + t].push((n + p, 0));
            }
            for &x in urls {
                adj[n + t].push((x, 1));
            }
        }
    }

    // phase 4: no `use` points with its href to a `use` or to an element containing one
    let mut has_use: Vec<bool> = elems.iter().map(|e| e.is_use).collect();
    for i in (0..n).rev() {
        if let Some(p) = elems[i].parent
            && has_use[i]
        {
            has_use[p] = true;
        }
    }
    for e in &elems {
        if e.is_use
            && let Some(id) = &e.href
            && has_use[ids[id.as_str()]]
        {
            return Err(fail(
                "cycle",
                "a use element may not point to a use element or to an element containing one",
            ));
        }
    }

    // phases 5 to 7: no cycle; at most three references on any path; at most 300,000 paths
    // from the root. One iterative depth-first search; on leaving a node all its successors are
    // done, so `longest` and `paths` are final (the graph is acyclic once no cycle was found).
    let mut state = vec![0u8; 2 * n]; // 0 unseen, 1 on the stack, 2 done
    let mut longest = vec![0u32; 2 * n];
    let mut paths = vec![0u64; 2 * n];
    for start in 0..2 * n {
        if state[start] != 0 {
            continue;
        }
        state[start] = 1;
        let mut stack = vec![(start, 0usize)];
        while let Some((v, k)) = stack.last_mut() {
            let v = *v;
            if let Some(&(w, _)) = adj[v].get(*k) {
                *k += 1;
                match state[w] {
                    0 => {
                        state[w] = 1;
                        stack.push((w, 0));
                    }
                    1 => {
                        return Err(fail(
                            "cycle",
                            "remove the reference that closes a cycle: an element may not lead \
                             back to itself through its children and references (inherited \
                             ones included); define a pattern, mask or clip path outside the \
                             element that references it",
                        ));
                    }
                    _ => {}
                }
            } else {
                longest[v] = adj[v]
                    .iter()
                    .map(|&(w, weight)| weight + longest[w])
                    .max()
                    .unwrap_or(0);
                // an element is one instance; an I-node only passes on
                let own = u64::from(v < n);
                paths[v] = adj[v]
                    .iter()
                    .fold(own, |sum, &(w, _)| sum.saturating_add(paths[w]));
                state[v] = 2;
                stack.pop();
            }
        }
    }
    if longest.iter().any(|&l| l > MAX_CHAIN) {
        return Err(fail(
            "chain",
            "a path through the logo may cross at most three references (such as use, pattern, \
             gradient), inherited ones included; flatten the chain",
        ));
    }
    if n > 0 && paths[0] > MAX_INSTANCES {
        return Err(fail(
            "count",
            "through its references the logo would draw more than 300,000 elements; use fewer \
             references to patterns, masks, clip paths or symbols with many elements",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
