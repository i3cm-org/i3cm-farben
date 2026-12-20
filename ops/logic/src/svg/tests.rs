//! Cases of the SVG logo check: at least one case per rule (the numbers in the test names group
//! the cases), then edge cases of the reader (nesting, size, encodings, entities, namespaces) and
//! a deterministic mutation run that must never panic.

use super::*;
use crate::rules::{self, PNG_SIGNATURE};

const OPEN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 10 10">"#;

fn svg(body: &str) -> String {
    format!("{OPEN}{body}</svg>")
}

/// ("ok", "") or (error, field) of the check of `doc`.
fn run(doc: impl AsRef<[u8]>) -> (&'static str, String) {
    match validate_logo_svg(doc.as_ref()) {
        Ok(()) => ("ok", String::new()),
        Err(e) => (e.error, e.field.unwrap_or_default()),
    }
}

#[track_caller]
fn accepted(doc: impl AsRef<[u8]>) {
    assert_eq!(run(doc), ("ok", String::new()));
}

#[track_caller]
fn refused(doc: impl AsRef<[u8]>, field: &str) {
    assert_eq!(run(doc), ("colors.logo_svg", field.to_string()));
}

/// Case 1: a clean logo with gradient, `use`, `url(#…)`, a transform, `<style>` with a class, a
/// comment and a CDATA section that contain the text `<script>`, and a BOM.
fn clean() -> String {
    "\u{FEFF}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
     <!-- logo -->\n\
     <svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" \
     viewBox=\"0 0 100 100\" role=\"img\" aria-label=\"Logo\">\n\
     <title>Logo</title><desc>A square</desc>\n\
     <defs>\
     <linearGradient id=\"g\" x2=\"1\">\
     <stop offset=\"0\" stop-color=\"#336\"/>\
     <stop offset=\"1\" stop-color=\"rgb(10, 20, 30)\"/>\
     </linearGradient>\
     <path id=\"a\" d=\"M0 0L10 10\"/>\
     </defs>\n\
     <style><!-- <script>alert(1)</script> -->.c { fill: #336; }\
     <![CDATA[ /* <script> */ .d { stroke: hsl(0 0% 50%); } ]]></style>\n\
     <rect class=\"c\" fill=\"url(#g)\" transform=\"rotate(45)\" width=\"10\" height=\"10\"/>\n\
     <use href=\"#a\"/>\n\
     </svg>\n"
        .to_string()
}

#[test]
fn case_01_clean_logo_is_accepted() {
    let doc = clean();
    assert!(doc.as_bytes().starts_with(b"\xEF\xBB\xBF"));
    accepted(&doc);
    // and through the logo check with its media type
    assert_eq!(
        rules::validate_logo("image/svg+xml", Some(doc.as_bytes()), doc.len()),
        Ok(())
    );
}

#[test]
fn case_02_script() {
    refused(svg("<script>alert(1)</script>"), "element:script");
}

#[test]
fn case_03_script_upper_case() {
    refused(svg("<SCRIPT/>"), "element:SCRIPT");
}

#[test]
fn case_04_other_prefix_for_the_svg_namespace() {
    refused(
        svg(r#"<x:script xmlns:x="http://www.w3.org/2000/svg"/>"#),
        "element:script",
    );
    // the same prefix trick with an allowed element passes: names are checked expanded
    accepted(svg(r#"<x:rect xmlns:x="http://www.w3.org/2000/svg"/>"#));
}

#[test]
fn case_05_default_namespace_changed_on_a_child() {
    refused(
        svg(r#"<g xmlns="http://www.w3.org/1999/xhtml"/>"#),
        "element:g",
    );
    // no namespace at all
    refused(svg(r#"<g xmlns=""/>"#), "element:g");
}

#[test]
fn case_06_elements_outside_the_list() {
    refused(svg("<foreignObject/>"), "element:foreignObject");
    refused(
        svg(r#"<image href="data:image/png;base64,AAAA"/>"#),
        "element:image",
    );
    refused(svg(r##"<a href="#x"/>"##), "element:a");
    refused(svg(r#"<animate attributeName="x"/>"#), "element:animate");
    refused(svg(r#"<filter id="f"/>"#), "element:filter");
    for name in [
        "iframe",
        "object",
        "embed",
        "audio",
        "video",
        "set",
        "animateMotion",
    ] {
        refused(svg(&format!("<{name}/>")), &format!("element:{name}"));
    }
    refused(
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><body/></html>"#,
        "element:html",
    );
    refused("<html/>", "element:html");
    // the root must be svg, even if the element is allowed elsewhere
    refused(r#"<g xmlns="http://www.w3.org/2000/svg"/>"#, "element:g");
    // svg without namespace
    refused("<svg/>", "element:svg");
}

#[test]
fn case_07_event_attributes() {
    refused(svg(r#"<rect onclick="x()"/>"#), "attribute:onclick");
    refused(
        r#"<svg xmlns="http://www.w3.org/2000/svg" ONLOAD="x()"/>"#,
        "attribute:ONLOAD",
    );
    refused(
        r#"<svg xmlns="http://www.w3.org/2000/svg" onload="x()"/>"#,
        "attribute:onload",
    );
    refused(svg(r#"<rect oNfOcUs="x"/>"#), "attribute:oNfOcUs");
}

#[test]
fn case_08_namespaced_attributes() {
    refused(
        svg(r#"<rect xml:base="https://example.org/"/>"#),
        "attribute:base",
    );
    refused(svg(r#"<rect xlink:role="x"/>"#), "attribute:role");
    refused(svg(r#"<rect xml:id="x"/>"#), "attribute:id");
    refused(
        svg(r#"<rect xmlns:e="http://example.org/" e:fill="red"/>"#),
        "attribute:fill",
    );
    accepted(svg(
        r#"<text xml:space="preserve" xml:lang="de">Logo</text>"#,
    ));
}

#[test]
fn case_09_xlink_under_another_prefix() {
    refused(
        svg(
            r#"<use xmlns:q="http://www.w3.org/1999/xlink" q:href="https://example.org/a.svg#x"/>"#,
        ),
        "reference",
    );
    // counts as XLink: an inner reference under that prefix passes
    accepted(svg(
        r##"<rect id="r"/><use xmlns:q="http://www.w3.org/1999/xlink" q:href="#r"/>"##,
    ));
    // `xlink` bound to a foreign namespace is not XLink
    refused(
        svg(r##"<rect id="r"/><use xmlns:xlink="http://example.org/" xlink:href="#r"/>"##),
        "attribute:href",
    );
}

#[test]
fn case_10_href_outside_the_file() {
    refused(
        svg(r#"<use href="https://example.org/a.svg#x"/>"#),
        "reference",
    );
    refused(
        svg(r#"<use href="data:image/svg+xml,&lt;svg/&gt;"/>"#),
        "reference",
    );
    refused(
        svg(r#"<use xlink:href="javascript:alert(1)"/>"#),
        "reference",
    );
    refused(svg(r##"<use href="#missing"/>"##), "reference");
    // forms that are not exactly #<id>
    for v in ["", "#", "#1a", " #a", "#a ", "a", "#a(b)", "#a#b"] {
        refused(
            svg(&format!(r#"<rect id="a"/><use href="{v}"/>"#)),
            "reference",
        );
    }
}

#[test]
fn case_11_url_forms() {
    let g = r#"<linearGradient id="g"/>"#;
    refused(
        svg(&format!(r#"{g}<rect fill="url(https://example.org/x)"/>"#)),
        "reference",
    );
    refused(svg(&format!(r#"{g}<rect fill="url( #g )"/>"#)), "reference");
    refused(svg(&format!(r#"{g}<rect fill="url('#g')"/>"#)), "reference");
    refused(
        svg(&format!(r##"{g}<rect fill='url("#g")'/>"##)),
        "reference",
    );
    refused(
        svg(&format!(
            "{g}<style>.a {{ fill: url(//example.org/x) }}</style>"
        )),
        "reference",
    );
    // white space before the parenthesis is still url
    refused(svg(&format!(r#"{g}<rect fill="url (#g)"/>"#)), "reference");
    // case does not matter for the function, it does for the id
    accepted(svg(&format!(r#"{g}<rect fill="URL(#g)"/>"#)));
    refused(svg(&format!(r#"{g}<rect fill="url(#G)"/>"#)), "reference");
    // in the style attribute
    accepted(svg(&format!(
        r#"{g}<rect style="fill:url(#g);stroke:red"/>"#
    )));
    refused(
        svg(&format!(r#"{g}<rect style="cursor:url(x.cur)"/>"#)),
        "reference",
    );
}

#[test]
fn case_12_escapes() {
    refused(
        svg(r#"<rect fill="u\72l(https://example.org/x)"/>"#),
        "escape",
    );
    refused(
        svg(r#"<linearGradient id="g"/><style>.a { fill: \75 rl(#g) }</style>"#),
        "escape",
    );
    // a character reference that becomes a backslash
    refused(svg(r#"<rect fill="u&#92;72l(x)"/>"#), "escape");
    refused(svg("<style>.a { fill: &#x5C;75 rl(x) }</style>"), "escape");
    // in a text attribute and in href too
    refused(svg(r#"<rect class="a\b"/>"#), "escape");
    refused(svg(r##"<use href="#a\b"/>"##), "escape");
}

#[test]
fn case_13_style_rules() {
    refused(svg("<style>@import 'x.css';</style>"), "style");
    refused(svg("<style>@font-face { font-family: x }</style>"), "style");
    refused(svg("<style>@namespace x url(#a);</style>"), "style");
    refused(svg("<style><![CDATA[ .a { } </x ]]></style>"), "style");
    refused(svg("<style>.a { } &lt;/style&gt;</style>"), "style");
    // `@` through a character reference
    refused(svg("<style>&#64;import 'x';</style>"), "style");
}

#[test]
fn case_14_functions_outside_the_list() {
    refused(
        svg(r#"<style>.a { fill: image-set("a.png" 1x) }</style>"#),
        "function",
    );
    refused(svg(r#"<rect fill="expression(alert(1))"/>"#), "function");
    refused(svg(r#"<rect fill="src(x)"/>"#), "function");
    refused(svg(r#"<rect style="fill: attr(x)"/>"#), "function");
    refused(svg(r#"<rect style="mask: element(x)"/>"#), "function");
    refused(svg(r#"<rect fill="-webkit-image-set(x)"/>"#), "function");
    // the hint names the function
    let e = validate_logo_svg(svg(r#"<rect fill="paint(x)"/>"#).as_bytes()).unwrap_err();
    assert!(e.hint.contains("paint("), "{}", e.hint);
    // every function of the list passes in an attribute, case does not matter
    accepted(svg(
        r#"<rect transform="matrix(1 0 0 1 0 0) translate(1) translateX(1) translateY(1) scale(1) scaleX(1) scaleY(1) rotate(1) skewX(1) skewY(1) ROTATE(2)" fill="rgba(1,2,3,0.5)" stroke="hsla(1,2%,3%,1)" stroke-width="calc((1 + 2) * 3)" color="hsl(1 2% 3%)"/>"#,
    ));
    // white space between name and parenthesis does not hide a function
    refused(svg(r#"<rect fill="expression (x)"/>"#), "function");
    accepted(svg(r#"<rect transform="rotate (45)"/>"#));
    // the pseudo-classes only in <style>
    refused(svg(r#"<rect fill="not(x)"/>"#), "function");
    // a non-ASCII name is a name
    refused(svg(r#"<rect fill="fïll(x)"/>"#), "function");
}

/// A DOCTYPE whose entity multiplies itself (billion laughs).
const LAUGHS: &str = r#"<?xml version="1.0"?>
<!DOCTYPE svg [
  <!ENTITY a "lol">
  <!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">
  <!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;">
  <!ENTITY d "&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;">
  <!ENTITY e "&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;">
  <!ENTITY f "&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;">
  <!ENTITY g "&f;&f;&f;&f;&f;&f;&f;&f;&f;&f;">
  <!ENTITY h "&g;&g;&g;&g;&g;&g;&g;&g;&g;&g;">
  <!ENTITY i "&h;&h;&h;&h;&h;&h;&h;&h;&h;&h;">
]>
<svg xmlns="http://www.w3.org/2000/svg"><text>&i;</text></svg>"#;

#[test]
fn case_15_doctype() {
    refused(LAUGHS, "doctype");
    // external entity
    refused(
        r#"<!DOCTYPE svg [<!ENTITY x SYSTEM "file:///etc/passwd">]><svg xmlns="http://www.w3.org/2000/svg"><text>&x;</text></svg>"#,
        "doctype",
    );
    // any DOCTYPE, also an empty one or one without subset
    refused(
        r#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd"><svg xmlns="http://www.w3.org/2000/svg"/>"#,
        "doctype",
    );
    refused(
        r#"<!DOCTYPE svg><svg xmlns="http://www.w3.org/2000/svg"/>"#,
        "doctype",
    );
    refused(
        "<!-- c --><!DOCTYPE svg []><svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        "doctype",
    );
    // an entity no one declared is a syntax error, never expanded
    refused(svg("<text>&nbsp;</text>"), "syntax");
}

#[test]
fn case_16_syntax() {
    refused(
        format!(
            r#"<?xml-stylesheet href="x.css" type="text/css"?>{}"#,
            svg("")
        ),
        "syntax",
    );
    let doc = clean();
    refused(&doc[..doc.len() / 2], "syntax");
    // not UTF-8
    let mut latin1 = svg("<text>cafX</text>").into_bytes();
    let at = latin1.iter().position(|&b| b == b'X').unwrap();
    latin1[at] = 0xE9;
    refused(&latin1, "syntax");
    refused(
        format!(r#"<?xml version="1.0" encoding="utf-16"?>{}"#, svg("")),
        "syntax",
    );
    refused(b"", "syntax");
}

#[test]
fn case_17_depth() {
    let nest = |levels: usize| {
        // the root svg is level 1
        svg(&format!(
            "{}{}",
            "<g>".repeat(levels - 1),
            "</g>".repeat(levels - 1)
        ))
    };
    accepted(nest(64));
    refused(nest(65), "depth");
}

#[test]
fn case_18_element_and_use_counts() {
    accepted(svg(&"<rect/>".repeat(4999)));
    refused(svg(&"<rect/>".repeat(5000)), "count");
    let uses = |n: usize| {
        svg(&format!(
            r##"<rect id="r"/>{}"##,
            r##"<use href="#r"/>"##.repeat(n)
        ))
    };
    accepted(uses(100));
    refused(uses(101), "count");
}

#[test]
fn case_19_cycles() {
    // use on an ancestor
    refused(svg(r##"<g id="p"><use href="#p"/></g>"##), "cycle");
    // use on a group that contains a use (two levels, two references each)
    refused(
        svg(
            r##"<defs><rect id="r"/><g id="h"><use href="#r"/><use href="#r"/></g></defs><use href="#h"/><use href="#h"/>"##,
        ),
        "cycle",
    );
    // use on a use
    refused(
        svg(r##"<rect id="r"/><use id="u" href="#r"/><use href="#u"/>"##),
        "cycle",
    );
    // pattern whose content points to the pattern itself
    refused(
        svg(r#"<pattern id="p"><rect fill="url(#p)"/></pattern>"#),
        "cycle",
    );
    // gradient pointing to itself
    refused(svg(r##"<linearGradient id="g" href="#g"/>"##), "cycle");
    // an element pointing to itself through an attribute
    refused(svg(r#"<clipPath id="c" clip-path="url(#c)"/>"#), "cycle");
}

#[test]
fn case_22_two_patterns_pointing_to_each_other() {
    refused(
        svg(
            r#"<defs><pattern id="p"><rect fill="url(#q)"/></pattern><pattern id="q"><rect fill="url(#p)"/></pattern></defs><rect fill="url(#p)"/>"#,
        ),
        "cycle",
    );
    // through <style> no reference passes at all
    refused(
        svg(r#"<pattern id="p"><style>.x { fill: url(#p) }</style></pattern>"#),
        "reference",
    );
}

/// `links` patterns after a shape; pattern i has two rectangles filling pattern i + 1, the last
/// has plain ones. `last` names what the last pattern's rectangles fill, if anything.
fn chain(links: usize, last: Option<&str>) -> String {
    let mut body = String::from(r#"<linearGradient id="g"/><rect fill="url(#p1)"/>"#);
    for i in 1..=links {
        let fill = if i < links {
            format!(r#" fill="url(#p{})""#, i + 1)
        } else {
            last.map(|t| format!(r#" fill="url(#{t})""#))
                .unwrap_or_default()
        };
        body.push_str(&format!(
            r#"<pattern id="p{i}"><rect{fill}/><rect{fill}/></pattern>"#
        ));
    }
    svg(&body)
}

#[test]
fn case_23_chains() {
    // 30 patterns, each with two rectangles filling the next, the last filling a gradient:
    // 60 references in the patterns, no cycle
    let long = chain(30, Some("g"));
    assert_eq!(long.matches("url(#").count(), 61);
    refused(&long, "chain");
    accepted(chain(3, None));
    refused(chain(4, None), "chain");
    // three links: a shape filled by a gradient that inherits its stops through two hrefs
    accepted(svg(
        r##"<linearGradient id="g1"><stop offset="0"/></linearGradient><linearGradient id="g2" href="#g1"/><linearGradient id="g3" href="#g2"/><rect fill="url(#g3)"/>"##,
    ));
    refused(
        svg(
            r##"<linearGradient id="g1"><stop offset="0"/></linearGradient><linearGradient id="g2" href="#g1"/><linearGradient id="g3" href="#g2"/><linearGradient id="g4" href="#g3"/><rect fill="url(#g4)"/>"##,
        ),
        "chain",
    );
    // use on a shape filled by a pattern whose content is filled by a gradient: three
    accepted(svg(
        r##"<linearGradient id="g"/><pattern id="p"><rect fill="url(#g)"/></pattern><rect id="s" fill="url(#p)"/><use href="#s"/>"##,
    ));
}

#[test]
fn case_24_reference_count() {
    let refs = |fills: usize| {
        svg(&format!(
            r##"<defs><rect id="r"/><linearGradient id="g"/></defs>{}{}"##,
            r##"<use href="#r"/>"##.repeat(100),
            r#"<rect fill="url(#g)"/>"#.repeat(fills)
        ))
    };
    accepted(refs(100));
    refused(refs(101), "count");
    // several references in one value count one by one
    accepted(svg(&format!(
        r##"<linearGradient id="g"/>{}"##,
        r#"<rect fill="url(#g)" stroke="url(#g)"/>"#.repeat(100)
    )));
    refused(
        svg(&format!(
            r##"<linearGradient id="g"/>{}<rect fill="url(#g)"/>"##,
            r#"<rect fill="url(#g)" stroke="url(#g)"/>"#.repeat(100)
        )),
        "count",
    );
    // 101 use in groups nested ten deep
    refused(
        svg(&format!(
            r##"<rect id="r"/>{}{}{}"##,
            "<g>".repeat(10),
            r##"<use href="#r"/>"##.repeat(101),
            "</g>".repeat(10)
        )),
        "count",
    );
}

#[test]
fn case_25_duplicate_ids() {
    refused(
        svg(r##"<rect id="a"/><rect id="a"/><use href="#a"/>"##),
        "reference",
    );
    refused(svg(r#"<rect id="a"/><rect id="a"/>"#), "reference");
    // ids that no reference could name are fine once
    accepted(svg(r#"<rect id="a b"/><rect id="1"/>"#));
}

#[test]
fn case_26_text_attributes_and_pseudo_classes() {
    accepted(svg(
        r#"<rect aria-label="Logo (neu)" class="a(b)" data-x="f(1)" role="x(y)" lang="de(x)"/>"#,
    ));
    refused(svg(r#"<text font-family="Foo(Bar)">x</text>"#), "function");
    refused(
        svg(r#"<rect aria-label="url(https://example.org/)"/>"#),
        "reference",
    );
    accepted(svg(
        "<style>rect:not(.a) { fill: red } g:nth-child(2n+1) rect:nth-of-type(1) { fill: blue }</style>",
    ));
    // the exemption is by exact name
    refused(svg(r#"<rect ARIA-label="x(y)"/>"#), "function");
}

#[test]
fn case_20_long_name_is_shortened_and_masked() {
    // 200 characters: letters outside ASCII, zero-width joiners (format characters; control
    // characters cannot occur in an XML name) and hyphens
    let name = format!("{}{}", "\u{e9}\u{200d}-".repeat(50), "z".repeat(50));
    assert_eq!(name.chars().count(), 200);
    let expected = format!("element:{}?", "??-".repeat(21));
    assert_eq!(expected.len(), "element:".len() + 64);
    refused(svg(&format!("<{name}/>")), &expected);
    // the masking itself, with control characters
    assert_eq!(safe_name("a\u{0}b\u{1b}[31m.c_d-e"), "a?b??31m.c_d-e");
    assert_eq!(safe_name(&"x".repeat(100)).len(), 64);
}

#[test]
fn case_21_svg_without_readable_content() {
    let e = rules::validate_logo("image/svg+xml", None, 100).unwrap_err();
    assert_eq!(e.error, "colors.logo_svg");
    assert_eq!(e.field.as_deref(), Some("syntax"));
}

/// The logo cases of the upload: sizes, script, event attribute, media type and content.
#[test]
fn logo_by_media_type() {
    let check = |t: &str, c: &[u8]| {
        rules::validate_logo(t, Some(c), c.len())
            .err()
            .map(|e| (e.error, e.field.unwrap_or_default()))
    };
    // a clean SVG of about 20 KiB
    let big = svg(&format!(
        r#"<path d="{}"/>"#,
        "M0 0L10 10 ".repeat(20 * 1024 / 11)
    ));
    assert!(big.len() > 20 * 1024 - 100 && big.len() < 21 * 1024);
    assert_eq!(check("image/svg+xml", big.as_bytes()), None);
    // over 256 KiB, before the content is read
    let huge = svg(&"<rect/>".repeat(40 * 1024));
    assert!(huge.len() > 256 * 1024);
    assert_eq!(
        check("image/svg+xml", huge.as_bytes()),
        Some(("colors.logo_size", String::new()))
    );
    assert_eq!(
        rules::validate_logo("image/svg+xml", None, 256 * 1024 + 1)
            .unwrap_err()
            .error,
        "colors.logo_size"
    );
    assert_eq!(
        check("image/svg+xml", svg("<script/>").as_bytes()),
        Some(("colors.logo_svg", "element:script".into()))
    );
    // media type and content must match
    assert_eq!(
        check("image/png", clean().as_bytes()),
        Some(("colors.logo_type", String::new()))
    );
    let mut png = PNG_SIGNATURE.to_vec();
    png.extend_from_slice(&[0; 100]);
    assert_eq!(
        check("image/svg+xml", &png),
        Some(("colors.logo_type", String::new()))
    );
    assert_eq!(check("image/png", &png), None);
    assert_eq!(
        check("image/gif", b"GIF89a"),
        Some(("colors.logo_type", String::new()))
    );
    // the media type is compared exactly
    assert_eq!(
        check("image/SVG+xml", clean().as_bytes()),
        Some(("colors.logo_type", String::new()))
    );
}

// ---- edge cases of the reader ----

#[test]
fn deep_nesting_does_not_overflow() {
    // the deepest nesting that fits into 256 KiB
    let levels = 37_000;
    let deep = svg(&format!(
        "{}{}",
        "<g>".repeat(levels),
        "</g>".repeat(levels)
    ));
    assert!(deep.len() < MAX_LOGO);
    refused(&deep, "depth");
    // unclosed: the reader refuses first
    refused(svg(&"<g>".repeat(levels)), "syntax");
}

#[test]
fn size_limit() {
    let doc = svg(&format!(r#"<path d="{}"/>"#, "M0 0".repeat(70_000)));
    assert!(doc.len() > MAX_LOGO);
    assert_eq!(run(&doc).0, "colors.logo_size");
}

#[test]
fn huge_attribute() {
    let value = "M0 0L1 1".repeat(25_000);
    accepted(svg(&format!(r#"<path d="{value}"/>"#)));
    refused(svg(&format!(r#"<path d="{value}\"/>"#)), "escape");
    refused(
        svg(&format!(r#"<path d="{value}" fill="evil(x)"/>"#)),
        "function",
    );
}

#[test]
fn attributes_per_element() {
    let attrs = |n: usize| -> String { (0..n).map(|i| format!(r#" data-a{i}="{i}""#)).collect() };
    accepted(svg(&format!("<rect{}/>", attrs(200))));
    refused(svg(&format!("<rect{}/>", attrs(201))), "count");
    // namespace declarations count as well
    let decls: String = (0..101)
        .map(|i| format!(r#" xmlns:p{i}="u:{i}""#))
        .collect();
    refused(svg(&format!("<rect{decls}{}/>", attrs(100))), "count");
    // `=` and `>` inside a quoted value, in text, comments and CDATA do not count
    accepted(svg(&format!(
        r#"<rect{} aria-label="a=b>c=d"/><text>a=b</text><!-- {} -->"#,
        attrs(199),
        "x=".repeat(300)
    )));
    // tens of thousands of attributes are refused before the reader sees them
    let many: String = (0..28_000).map(|i| format!(" a{i:x}=''")).collect();
    let doc = svg(&format!("<g{many}/>"));
    assert!(doc.len() <= MAX_LOGO);
    refused(&doc, "count");
    // at most 100 namespace declarations in the document, wherever they stand
    let decls = |n: usize, at: usize| -> String {
        (at..at + n)
            .map(|i| format!(r#" xmlns:q{i}="u:{i}""#))
            .collect()
    };
    accepted(svg(&format!(
        "<g{}><g{}/></g>",
        decls(50, 0),
        decls(48, 50)
    )));
    refused(
        svg(&format!("<g{}><g{}/></g>", decls(50, 0), decls(49, 50))),
        "count",
    );
    // nested elements each declaring many namespaces (the reader would compare each with all in
    // scope) are refused before parsing
    let nest: String = (0..60)
        .map(|d| format!("<g{}>", decls(100, d * 100)))
        .collect();
    let doc = svg(&format!("{nest}{}", "</g>".repeat(60)));
    assert!(doc.len() <= MAX_LOGO);
    refused(&doc, "count");
}

#[test]
fn byte_order_marks_and_declarations() {
    accepted(format!("\u{FEFF}{}", svg("")));
    // a second BOM is refused, with or without a declaration after it
    refused(format!("\u{FEFF}\u{FEFF}{}", svg("")), "syntax");
    refused(
        format!(
            "\u{FEFF}\u{FEFF}<?xml version=\"1.0\" encoding=\"utf-16\"?>{}",
            svg("")
        ),
        "syntax",
    );
    // BOM alone
    refused("\u{FEFF}", "syntax");
    // UTF-16 with its BOM
    let utf16: Vec<u8> = std::iter::once(0xFEFFu16)
        .chain(svg("").encode_utf16())
        .flat_map(|u| u.to_le_bytes())
        .collect();
    refused(&utf16, "syntax");
    for decl in [
        r#"<?xml version="1.0"?>"#,
        r#"<?xml version="1.0" encoding="utf-8"?>"#,
        r#"<?xml version='1.0' encoding='UTF-8' standalone='yes'?>"#,
        "<?xml version = '1.0'\n encoding=\"Utf-8\"  standalone=\"no\" ?>",
    ] {
        accepted(format!("{decl}{}", svg("")));
    }
    for decl in [
        r#"<?xml version="1.0" encoding="ISO-8859-1"?>"#,
        r#"<?xml version="1.0" encoding = "UTF-16LE" ?>"#,
        r#"<?xml version="1.0" encoding="utf8"?>"#,
        // the declaration is read strictly
        r#"<?xml version="encoding='utf-8'" encoding="shift_jis"?>"#,
        r#"<?xml versionencoding="utf-8" encoding="shift_jis"?>"#,
        r#"<?xml version="2"?>"#,
        r#"<?xml version="1.1"?>"#,
        r#"<?xml version="1.0" encoding=utf-8?>"#,
        r#"<?xml version="1.0" standalone="yes" encoding="UTF-8"?>"#,
        r#"<?xml version="1.0" standalone="maybe"?>"#,
        r#"<?xml version="1.0" foo="bar"?>"#,
        r#"<?xml encoding="UTF-8"?>"#,
        r#"<?xml?>"#,
    ] {
        refused(format!("{decl}{}", svg("")), "syntax");
    }
    // a declaration not at the start
    refused(format!(" <?xml version=\"1.0\"?>{}", svg("")), "syntax");
    refused(format!("{}<?xml version=\"1.0\"?>", svg("")), "syntax");
}

#[test]
fn comments_cdata_and_processing_instructions() {
    accepted(format!(
        "<!-- a --><!--b-->{}<!-- after -->\n",
        svg(
            "<!-- <script> --><style><![CDATA[ .a { fill: red } /* <x> */ ]]></style><text>Logo</text>"
        )
    ));
    // outside <style>, text holds no `<` and no CDATA section (an HTML parser reads both
    // differently)
    refused(svg("<text><![CDATA[<foreignObject/>]]></text>"), "syntax");
    refused(svg("<text>a<![CDATA[b]]></text>"), "syntax");
    refused(svg("<text><![CDATA[b]]></text>"), "syntax");
    refused(
        svg("<title><![CDATA[><img src=x onerror=alert(1)>]]></title>"),
        "syntax",
    );
    refused(svg("<desc>a &lt; b</desc>"), "syntax");
    refused(svg("<g><text>x</text>&lt;</g>"), "syntax");
    // and a comment does not start the way an HTML parser ends it early
    refused(svg("<!--><img src=x onerror=alert(1)>-->"), "syntax");
    refused(svg("<!---><img src=x>-->"), "syntax");
    accepted(svg("<!-- > -->"));
    refused(svg(r#"<?xml-stylesheet href="x.css"?>"#), "syntax");
    refused(svg("<?php echo 1; ?>"), "syntax");
    refused(format!("{}<?x?>", svg("")), "syntax");
    // text after the root
    refused(format!("{}x", svg("")), "syntax");
    // two roots
    refused(format!("{}{}", svg(""), svg("")), "syntax");
}

#[test]
fn entities_and_characters() {
    accepted(svg(r#"<text>&gt;&amp;&apos;&quot;&#65;&#x42;</text>"#));
    refused(svg(r#"<text>&lt;</text>"#), "syntax");
    refused(svg(r#"<text>&#60;</text>"#), "syntax");
    refused(svg("<text>&undefined;</text>"), "syntax");
    refused(svg("<text>a & b</text>"), "syntax");
    refused(svg("<text>\u{1}</text>"), "syntax");
    refused(svg("<text>&#0;</text>"), "syntax");
    refused(svg("<text>\u{0}</text>"), "syntax");
    // a character reference cannot hide a function either
    refused(svg(r#"<rect fill="expression&#40;x)"/>"#), "function");
}

#[test]
fn namespaces() {
    // prefixed SVG throughout
    accepted(
        r##"<s:svg xmlns:s="http://www.w3.org/2000/svg" xmlns:l="http://www.w3.org/1999/xlink"><s:rect id="r"/><s:use l:href="#r"/></s:svg>"##,
    );
    // an unbound prefix is a syntax error
    refused(svg("<x:rect/>"), "syntax");
    refused(svg(r#"<rect x:fill="red"/>"#), "syntax");
    // namespace declarations are allowed anywhere and change nothing
    accepted(svg(
        r#"<g xmlns:foo="http://example.org/" xmlns:xl="http://www.w3.org/1999/xlink"><rect/></g>"#,
    ));
    // an attribute in the SVG namespace is a namespaced attribute
    refused(
        svg(r#"<rect xmlns:s="http://www.w3.org/2000/svg" s:fill="red"/>"#),
        "attribute:fill",
    );
    // duplicate attribute, also through two prefixes of one namespace
    refused(svg(r#"<rect fill="red" fill="blue"/>"#), "syntax");
    refused(
        svg(
            r##"<rect id="r"/><use xmlns:a="http://www.w3.org/1999/xlink" xmlns:b="http://www.w3.org/1999/xlink" a:href="#r" b:href="#r"/>"##,
        ),
        "syntax",
    );
}

#[test]
fn href_and_xlink_href() {
    let base = r#"<rect id="r"/>"#;
    accepted(svg(&format!(r##"{base}<use href="#r"/>"##)));
    accepted(svg(&format!(r##"{base}<use xlink:href="#r"/>"##)));
    // one href per element: both at once are refused, also with the same target
    refused(
        svg(&format!(r##"{base}<use href="#r" xlink:href="#r"/>"##)),
        "reference",
    );
    refused(
        svg(&format!(
            r##"{base}<rect id="q"/><use xlink:href="#q" HREF="#r"/>"##
        )),
        "reference",
    );
    refused(
        svg(&format!(
            r##"{base}<use href="#r" xlink:href="https://x/"/>"##
        )),
        "reference",
    );
    // href on any element is checked
    refused(svg(r#"<rect href="https://example.org/"/>"#), "reference");
}

#[test]
fn url_in_style_and_attributes() {
    let defs = r#"<defs><linearGradient id="g"/><mask id="m"/><clipPath id="c"/></defs>"#;
    accepted(svg(&format!(
        r#"{defs}<rect fill="url(#g)" stroke="url(#g) red" mask="url(#m)" clip-path="url(#c)" style="fill:url(#g)"/><rect fill="URL(#g)"/>"#
    )));
    refused(
        svg(&format!(r#"{defs}<rect mask="url(#nothing)"/>"#)),
        "reference",
    );
    // in <style> every url( is refused, also to an existing target
    refused(
        svg(&format!("{defs}<style>.a {{ fill: url(#g) }}</style>")),
        "reference",
    );
    refused(
        svg(&format!("{defs}<style>.a {{ mask: URL(#m) }}</style>")),
        "reference",
    );
    // a comment between two text parts of <style> does not split a function for the browser
    refused(
        svg("<style>.a { fill: ur<!-- -->l(https://example.org/) }</style>"),
        "reference",
    );
    // a name ending in url is not url
    refused(
        svg(r#"<linearGradient id="g"/><rect fill="xurl(#g)"/>"#),
        "reference",
    );
    // url in a text attribute is checked as well, and counts as a reference
    accepted(svg(r#"<linearGradient id="g"/><rect class="url(#g)"/>"#));
    refused(svg(r#"<rect class="url(#g)"/>"#), "reference");
}

#[test]
fn first_finding_in_document_order() {
    refused(svg(r#"<script/><rect onclick="x"/>"#), "element:script");
    refused(svg(r#"<rect onclick="x"/><script/>"#), "attribute:onclick");
    // within an element: attributes in order
    refused(svg(r#"<rect fill="x(1)" onclick="x"/>"#), "function");
    // local findings come before the reference graph
    refused(
        svg(r##"<use href="#missing"/><script/>"##),
        "element:script",
    );
}

/// A small deterministic generator (xorshift), so the mutation run is the same everywhere.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[test]
fn mutations_never_panic() {
    let seeds = [clean(), LAUGHS.to_string(), chain(4, Some("g"))];
    let alphabet = b"<>/=\"'&#;:!?[]-() \\@\0\xEF\xBB\xBFaxlinkurl";
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut seen_ok = 0;
    for round in 0..3000 {
        let mut doc = seeds[round % seeds.len()].clone().into_bytes();
        for _ in 0..1 + rng.below(4) {
            match rng.below(4) {
                0 if !doc.is_empty() => {
                    let i = rng.below(doc.len());
                    doc[i] = alphabet[rng.below(alphabet.len())];
                }
                1 if !doc.is_empty() => {
                    let i = rng.below(doc.len());
                    doc.remove(i);
                }
                2 => {
                    let i = rng.below(doc.len() + 1);
                    doc.insert(i, alphabet[rng.below(alphabet.len())]);
                }
                _ => {
                    let i = rng.below(doc.len() + 1);
                    doc.truncate(i);
                }
            }
        }
        match validate_logo_svg(&doc) {
            Ok(()) => seen_ok += 1,
            Err(e) => {
                assert_eq!(e.error, "colors.logo_svg");
                assert!(e.field.is_some());
            }
        }
    }
    // some mutations leave a valid logo, most do not
    assert!(seen_ok > 0 && seen_ok < 3000);
}

// ---- inherited references, <style>, custom properties ----

/// `levels` patterns of `fan` rectangles each. Pattern i sits in a group whose `fill` names
/// pattern i + 1, so its rectangles inherit that reference; the rectangles of the last pattern
/// are plain; a shape outside fills the first pattern.
fn inherited(levels: usize, fan: usize) -> String {
    let mut body = String::new();
    for i in 1..=levels {
        let pattern = format!(
            r#"<pattern id="p{i}" width="1" height="1" patternUnits="userSpaceOnUse">{}</pattern>"#,
            r#"<rect width="1" height="1"/>"#.repeat(fan)
        );
        if i < levels {
            body.push_str(&format!(r#"<g fill="url(#p{})">{pattern}</g>"#, i + 1));
        } else {
            body.push_str(&pattern);
        }
    }
    body.push_str(r#"<rect fill="url(#p1)" width="10" height="10"/>"#);
    svg(&body)
}

#[test]
fn inherited_references_count_for_every_element_below() {
    // input A of the review: four levels of 60 through inheritance only; 60 · 60 · 60 tiles
    // in a browser, four references on the path
    refused(inherited(4, 60), "chain");
    // three levels are within the chain; the number of instances decides
    accepted(inherited(3, 40));
    refused(inherited(3, 60), "count");
    // a group whose fill names a pattern inside it: a cycle
    refused(
        svg(r#"<g fill="url(#p)"><pattern id="p"><rect/></pattern></g>"#),
        "cycle",
    );
    // the same through a mask on an ancestor of the mask
    refused(
        svg(r#"<g mask="url(#m)"><defs><mask id="m"><rect/></mask></defs></g>"#),
        "cycle",
    );
    // an inherited gradient is fine
    accepted(svg(
        r#"<defs><linearGradient id="g"><stop offset="0"/></linearGradient></defs><g fill="url(#g)"><rect/><rect/><circle r="1"/></g>"#,
    ));
}

#[test]
fn style_rules_carry_no_reference() {
    // input B of the review: class rules in <style>
    refused(
        svg(
            r#"<style>.a{fill:url(#p2)} .b{fill:url(#p3)}</style><pattern id="p1"><rect class="a"/></pattern><pattern id="p2"><rect class="b"/></pattern><pattern id="p3"><rect/></pattern><rect fill="url(#p1)"/>"#,
        ),
        "reference",
    );
    // a cycle through a class
    refused(
        svg(r#"<pattern id="p"><rect class="a"/></pattern><style>.a{fill:url(#p)}</style>"#),
        "reference",
    );
    // a child element in <style> does not split url( for the browser
    refused(
        svg("<style>ur<g/>l(https://example.org/)</style>"),
        "reference",
    );
}

#[test]
fn custom_properties_are_refused() {
    // input C of the review: a custom property holding a reference, read through var()
    refused(
        r#"<svg xmlns="http://www.w3.org/2000/svg" style="--p:url(#p1)"><pattern id="p1"><rect style="fill:var(--p)"/></pattern><rect style="fill:var(--p)"/></svg>"#,
        "style",
    );
    refused(svg(r#"<rect style="fill:var(--p)"/>"#), "style");
    refused(svg(r#"<rect fill="var(x)"/>"#), "style");
    refused(svg("<style>svg { --c: red }</style>"), "style");
    refused(svg("<style>.a { fill: var(x) }</style>"), "style");
    // in a text attribute `--` is text
    accepted(svg(r#"<rect aria-label="a -- b"/>"#));
}

#[test]
fn case_of_href_and_id() {
    // an HTML parser would read HREF as href and ID as id
    refused(
        svg(r#"<use HREF="https://example.org/x.svg#a"/>"#),
        "reference",
    );
    accepted(svg(r##"<rect Id="r"/><use HREF="#r"/>"##));
    refused(svg(r#"<rect ID="a"/><rect id="a"/>"#), "reference");
    // xlink:HREF is a different, namespaced attribute
    refused(
        svg(r##"<rect id="r"/><use xlink:HREF="#r"/>"##),
        "attribute:HREF",
    );
}

#[test]
fn use_on_use_only_through_href() {
    // a use clipped by a clip path that contains a use is fine
    accepted(svg(
        r##"<defs><rect id="r"/><rect id="r2"/><clipPath id="c"><use href="#r2"/></clipPath></defs><use href="#r" clip-path="url(#c)"/>"##,
    ));
}

#[test]
fn function_scan_details() {
    // a lone minus or a number before a parenthesis is no function
    accepted(svg(
        r#"<rect stroke-width="calc(10 - (2 + 1))" x="calc(2 * (3))"/>"#,
    ));
    // CSS comments in <style> may hold parentheses
    accepted(svg(
        "<style>/* Logo (v2) */ .a { fill: red } /* (x) */</style>",
    ));
    // a comment start inside a string is no comment
    refused(
        svg(r#"<style>.a{font-family:"/*"} .b{fill:evil(x)} .c{font-family:"*/"}</style>"#),
        "function",
    );
    // an unterminated comment runs to the end
    accepted(svg("<style>.a { fill: red } /* evil(x)</style>"));
    // the hint names the function as written
    let e = validate_logo_svg(svg(r#"<rect fill="Paint(x)"/>"#).as_bytes()).unwrap_err();
    assert!(e.hint.contains("Paint("), "{}", e.hint);
    // `url(` at the end of a longer name is refused, not read as another function
    refused(
        svg(r#"<linearGradient id="g"/><rect fill="curl(#g)"/>"#),
        "reference",
    );
    // in a text attribute only the direct sequence url( counts
    accepted(svg(r#"<rect aria-label="url (https://example.org/)"/>"#));
    // a reference in a text attribute is a reference
    refused(
        svg(r#"<pattern id="p"><rect class="url(#p)"/></pattern>"#),
        "cycle",
    );
}

#[test]
fn names_of_64_and_65_characters() {
    let n64 = "z".repeat(64);
    refused(svg(&format!("<{n64}/>")), &format!("element:{n64}"));
    refused(svg(&format!("<{n64}y/>")), &format!("element:{n64}"));
}

#[test]
fn hints() {
    let hint = |doc: &str| validate_logo_svg(doc.as_bytes()).unwrap_err().hint;
    assert!(hint("<svg/>").contains("add xmlns="));
    assert!(hint(&svg("<metadata/>")).contains("plain or optimized SVG"));
    let e = hint(&svg(
        r#"<pattern id="p"><rect fill="url(#q)"/></pattern><pattern id="q"><rect fill="url(#p)"/></pattern>"#,
    ));
    assert!(e.contains("cycle"), "{e}");
}

#[test]
fn lists_in_hints_match_the_lists() {
    assert_eq!(ELEMENT_LIST, ELEMENTS.join(", "));
    assert_eq!(FUNCTION_LIST.to_ascii_lowercase(), FUNCTIONS.join(", "));
}

#[test]
fn scheme_colors_through_their_names() {
    // the form icons use: declared in :root with a default, used through var()
    accepted(svg(
        r##"<style>:root{--i3cm-scheme-03:#c98a2b;--i3cm-signal-ok:#487726}</style><path fill="var(--i3cm-scheme-03)" d="M0 0L1 1"/><circle fill="var(--i3cm-signal-ok, #487726)" r="3"/><path fill="#3498db" d="M0 0"/><path fill="currentColor" d="M0 0"/>"##,
    ));
    accepted(svg(r#"<rect fill="var(--i3cm-scheme-03, #000)"/>"#));
    accepted(svg(r#"<style>
        /* defaults */
        :root {
          --i3cm-paper: white;
          --i3cm-text-muted: rgb(10, 20, 30);
          --i3cm-signal-warning-surface: hsla(30 50% 50% / 0.5);
          --i3cm-signal-neutral-text: #abcd;
        }
        </style><rect style="fill: var(--i3cm-paper); stroke: var( --i3cm-text-muted , rgba(0,0,0,.5) )" stop-color="var(--i3cm-scheme-23)" color="VAR(--i3cm-text)"/>"#));
    // every one of the 77 names
    let mut names: Vec<String> = (0..24).map(|i| format!("--i3cm-scheme-{i:02}")).collect();
    for n in [
        "paper",
        "text",
        "text-muted",
        "text-inverse",
        "text-disabled",
    ] {
        names.push(format!("--i3cm-{n}"));
    }
    for k in crate::model::SIGNAL_KEYS {
        for suffix in ["", "-text", "-surface"] {
            names.push(format!("--i3cm-signal-{k}{suffix}"));
        }
    }
    assert_eq!(names.len(), 77);
    assert!(names.iter().all(|n| scheme_name(n)));
    let decls: String = names.iter().map(|n| format!("{n}:red;")).collect();
    accepted(svg(&format!("<style>:root{{{decls}}}</style>")));

    // refused: other names
    refused(svg(r#"<rect fill="var(--x)"/>"#), "style");
    refused(svg(r#"<rect fill="var(--i3cm-foo)"/>"#), "style");
    refused(svg(r#"<rect fill="var(--i3cm-scheme-24)"/>"#), "style");
    refused(svg(r#"<rect fill="var(--i3cm-scheme-3)"/>"#), "style");
    refused(svg(r#"<rect fill="var(--I3CM-SCHEME-03)"/>"#), "style");
    refused(svg(r#"<rect fill="var(--i3cm-signal-fine)"/>"#), "style");
    refused(svg("<style>:root{--i3cm-foo:#000}</style>"), "style");
    refused(svg("<style>:root{--i3cm-scheme-24:#000}</style>"), "style");
    // refused: other values
    refused(svg("<style>:root{--i3cm-paper:url(#p)}</style>"), "style");
    refused(
        svg("<style>:root{--i3cm-paper: var(--i3cm-text)}</style>"),
        "style",
    );
    refused(
        svg("<style>:root{--i3cm-paper: oklch(0.5 0.1 30)}</style>"),
        "style",
    );
    refused(svg("<style>:root{--i3cm-paper: #12345}</style>"), "style");
    refused(
        svg("<style>:root{--i3cm-paper: rgb(calc(1), 2, 3)}</style>"),
        "style",
    );
    refused(
        svg("<style>:root{--i3cm-paper: red !important}</style>"),
        "style",
    );
    refused(
        svg("<style>:root{--i3cm-paper: notacolor}</style>"),
        "style",
    );
    // refused: anything next to the block, or another selector
    refused(
        svg("<style>:root{--i3cm-paper:#fff} .a{fill:red}</style>"),
        "style",
    );
    refused(svg("<style>svg{--i3cm-paper:#fff}</style>"), "style");
    refused(
        svg("<style>:root{--i3cm-paper:#fff}:root{--i3cm-text:#000}</style>"),
        "style",
    );
    // url( stays refused in <style> whatever else it holds
    refused(svg("<style>.a{fill:url(#p)}</style>"), "reference");
    // refused: other uses of var()
    refused(
        svg(r#"<rect fill="var(--i3cm-paper, var(--i3cm-text))"/>"#),
        "style",
    );
    refused(svg(r#"<rect fill="var(--i3cm-paper, url(#g))"/>"#), "style");
    refused(svg(r#"<rect fill="var(--i3cm-paper, 12px)"/>"#), "style");
    refused(svg(r#"<rect fill="var(--i3cm-paper"/>"#), "style");
    refused(svg(r#"<rect stroke-width="var(--i3cm-paper)"/>"#), "style");
    refused(svg(r#"<rect transform="var(--i3cm-paper)"/>"#), "style");
    // a custom property declared in an inline style stays refused
    refused(svg(r#"<rect style="--i3cm-paper:#fff"/>"#), "style");
    // input C of the review
    refused(
        r#"<svg xmlns="http://www.w3.org/2000/svg" style="--p:url(#p1)"><pattern id="p1"><rect style="fill:var(--p)"/></pattern><rect style="fill:var(--p)"/></svg>"#,
        "style",
    );
}

/// Review input: a group of `size` rectangles, used from three patterns; the uses in the first two
/// patterns fill their instances with the next pattern.
fn use_chain(size: usize, fan: usize) -> String {
    let uses = |fill: &str| {
        let fill = if fill.is_empty() {
            String::new()
        } else {
            format!(r#" fill="url(#{fill})""#)
        };
        format!(r##"<use href="#s"{fill}/>"##).repeat(fan)
    };
    svg(&format!(
        r#"<defs><g id="s">{}</g></defs><pattern id="p1" width="1" height="1" patternUnits="userSpaceOnUse">{}</pattern><pattern id="p2" width="1" height="1" patternUnits="userSpaceOnUse">{}</pattern><pattern id="p3" width="1" height="1" patternUnits="userSpaceOnUse">{}</pattern><rect fill="url(#p1)" width="10" height="10"/>"#,
        r#"<rect width="1" height="1"/>"#.repeat(size),
        uses("p2"),
        uses("p3"),
        uses("")
    ))
}

#[test]
fn instances_of_use_inherit_from_the_use() {
    // the review's input: 1,200 rectangles per tile, each building the next pattern; refused.
    // All instances of `s` share one node, so each carries the references of every use of `s`:
    // `s` is filled with p2, which uses `s` again, a cycle in this conservative graph
    refused(use_chain(200, 6), "cycle");
    // with a symbol of its own per pattern there is no shared node; the chain decides
    let three = |a: &str, b: &str, c: &str| {
        svg(&format!(
            r##"<defs><g id="s1">{a}</g><g id="s2">{a}</g><g id="s3">{a}</g></defs><pattern id="p1">{b}</pattern><pattern id="p2">{c}</pattern><pattern id="p3">{}</pattern><rect fill="url(#p1)"/>"##,
            r##"<use href="#s3"/>"##.repeat(6)
        ))
    };
    refused(
        three(
            &r#"<rect/>"#.repeat(200),
            &r##"<use href="#s1" fill="url(#p2)"/>"##.repeat(6),
            &r##"<use href="#s2" fill="url(#p3)"/>"##.repeat(6),
        ),
        "chain",
    );
    // the counterpart: a symbol used 20 times with plain fills, or a gradient
    accepted(svg(&format!(
        r##"<defs><linearGradient id="g"><stop offset="0"/></linearGradient><symbol id="s">{}</symbol></defs>{}{}"##,
        r#"<path d="M0 0L1 1"/>"#.repeat(20),
        r##"<use href="#s" fill="red"/>"##.repeat(10),
        r##"<use href="#s" fill="url(#g)"/>"##.repeat(10)
    )));
    // a use inside a pattern whose instance is filled with that pattern: a cycle
    refused(
        svg(
            r##"<defs><g id="s"><rect/></g><pattern id="p"><use href="#s" fill="url(#p)"/></pattern></defs><rect fill="url(#p)"/>"##,
        ),
        "cycle",
    );
    // the instance inherits from the use's ancestors: a group around the use inside the
    // pattern that fills with the pattern
    refused(
        svg(
            r##"<defs><g id="s"><rect/></g><pattern id="p"><g fill="url(#p)"><use href="#s"/></g></pattern></defs>"##,
        ),
        "cycle",
    );
    // the same target instanced from several places: every instance counts
    let symbol = |uses: usize| {
        svg(&format!(
            r##"<defs><g id="s">{}</g></defs>{}"##,
            r#"<rect/>"#.repeat(3000),
            r##"<use href="#s"/>"##.repeat(uses)
        ))
    };
    accepted(symbol(90));
    refused(symbol(100), "count");
}

#[test]
fn gradients_in_the_subtree_of_their_user() {
    // a gradient draws nothing, so a group may name one it contains
    accepted(svg(
        r#"<g fill="url(#g)"><defs><linearGradient id="g"><stop offset="0"/></linearGradient></defs><rect/></g>"#,
    ));
    accepted(
        r#"<svg xmlns="http://www.w3.org/2000/svg" fill="url(#g)"><radialGradient id="g"><stop offset="1"/></radialGradient><rect/></svg>"#,
    );
    accepted(svg(
        r##"<g fill="url(#g2)"><linearGradient id="g1"><stop offset="0"/></linearGradient><linearGradient id="g2" href="#g1"/><rect/></g>"##,
    ));
    // patterns, masks and clip paths still form a cycle there
    refused(
        svg(r#"<g fill="url(#p)"><pattern id="p"><rect/></pattern></g>"#),
        "cycle",
    );
    refused(
        svg(r#"<g clip-path="url(#c)"><clipPath id="c"><rect/></clipPath></g>"#),
        "cycle",
    );
    // href chains between gradients still count and still close cycles
    refused(
        svg(
            r##"<linearGradient id="a" href="#b"/><linearGradient id="b" href="#a"/><rect fill="url(#a)"/>"##,
        ),
        "cycle",
    );
    // a gradient that names its own ancestor through an attribute is still a cycle
    refused(
        svg(r#"<pattern id="p"><linearGradient id="g" fill="url(#p)"/></pattern>"#),
        "cycle",
    );
}

#[test]
fn double_hyphens_inside_names() {
    accepted(svg(
        "<style>.logo--dark { fill: red } g.a--b rect { stroke: blue }</style>",
    ));
    accepted(svg(
        r#"<text font-family="Foo--Bar" class="x--y">Logo</text>"#,
    ));
    // a name that starts with -- is a custom property
    refused(svg("<style>.a { --x: red }</style>"), "style");
    refused(svg("<style>.a{fill:red;--x:red}</style>"), "style");
    refused(svg(r#"<rect fill="--x"/>"#), "style");
    refused(svg(r#"<rect style="fill:red;--x:url(#a)"/>"#), "style");
    refused(svg(r#"<rect fill="calc(--x)"/>"#), "style");
}
