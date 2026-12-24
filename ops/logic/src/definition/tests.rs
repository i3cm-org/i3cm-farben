//! The input of `preview`: size, reading, unknown fields, the format first, rounding to the
//! precision of the types, and validation with the errors of a saved object.

use serde_json::{Value, json};

use super::read_definition;
use crate::model::{Scheme, builtin, builtin_family};
use crate::rules::Error;
use crate::{check, resolve_json};

fn standard() -> Scheme {
    builtin_family("standard").expect("standard")
}

fn signal() -> Scheme {
    builtin_family("signal-standard").expect("signal-standard")
}

/// A custom copy of a built-in scheme as a definition (JSON value with `type`).
fn definition(s: &Scheme) -> Value {
    let mut v = serde_json::to_value(s).expect("serializable");
    let o = v.as_object_mut().expect("object");
    o.insert("key".into(), json!("own"));
    o.insert("family".into(), json!("own"));
    o.insert("builtin".into(), json!(false));
    o.insert("edition".into(), json!(0));
    v
}

fn read(v: &Value) -> Result<Scheme, Error> {
    read_definition(&v.to_string())
}

/// Id and field of the error, or ("ok", "").
fn outcome(v: &Value) -> (&'static str, String) {
    match read(v) {
        Ok(_) => ("ok", String::new()),
        Err(e) => (e.error, e.field.unwrap_or_default()),
    }
}

fn base(s: Scheme) -> crate::model::BaseScheme {
    match s {
        Scheme::Base(b) => b,
        _ => panic!("base scheme"),
    }
}

#[test]
fn every_built_in_scheme_reads_back_unchanged() {
    for s in builtin() {
        let v = serde_json::to_value(s).expect("serializable");
        assert_eq!(read(&v).as_ref(), Ok(s), "{}", s.key());
    }
}

#[test]
fn custom_copies_read() {
    assert_eq!(outcome(&definition(&standard())).0, "ok");
    assert_eq!(outcome(&definition(&signal())).0, "ok");
}

/// Nine decimals give the result of five; the size limit; an invalid enumeration value.
#[test]
fn numbers_are_rounded_to_their_type() {
    let mut long = definition(&standard());
    long["colors"][0]["l"] = json!("0.671764321");
    let mut short = definition(&standard());
    short["colors"][0]["l"] = json!("0.67176");
    let (a, b) = (base(read(&long).unwrap()), base(read(&short).unwrap()));
    assert_eq!(a.colors[0].l, 0.67176);
    assert_eq!(a, b);
    assert_eq!(resolve_json(&a, None), resolve_json(&b, None));
    assert_eq!(
        check(&Scheme::Base(a), None, None),
        check(&Scheme::Base(b), None, None)
    );
    // a JSON number is read like the string, also unrounded
    let mut num = definition(&standard());
    num["colors"][0]["l"] = json!(0.671764321);
    assert_eq!(base(read(&num).unwrap()).colors[0].l, 0.67176);
    // hues to two decimals, the shares of the signal surface to two
    let mut h = definition(&standard());
    h["colors"][1]["h"] = json!("123.4567");
    h["paperDark"]["h"] = json!("12.345");
    let r = base(read(&h).unwrap());
    assert_eq!(r.colors[1].h, 123.46);
    assert_eq!(r.paper_dark.h, 12.35); // 12.345 lies above the tie in binary
    let mut g = definition(&signal());
    g["surfaceLight"] = json!("0.125");
    g["classes"][0]["darkL"] = json!(null);
    match read(&g).unwrap() {
        Scheme::Signal(s) => assert_eq!(s.surface_light, 0.12), // an exact tie, to even
        _ => panic!("signal scheme"),
    }
    // a hue that rounds to 360.00 is out of range, as in a saved object
    let mut full = definition(&standard());
    full["colors"][0]["h"] = json!("359.996");
    assert_eq!(outcome(&full), ("colors.value_range", "colors[0].h".into()));
}

#[test]
fn size_and_enumerations() {
    let mut big = definition(&standard());
    big["summary"] = json!("x".repeat(64 * 1024));
    assert_eq!(outcome(&big), ("colors.too_large", "definition".into()));
    let mut copied = definition(&standard());
    copied["colors"][0]["origin"] = json!("copied");
    assert_eq!(
        outcome(&copied),
        ("colors.value_enum", "colors[0].origin".into())
    );
    let mut kind = definition(&standard());
    kind["type"] = json!("colors:Logo");
    assert_eq!(outcome(&kind), ("colors.value_enum", "type".into()));
    // exactly 64 KiB is accepted by the size check
    let text = definition(&standard()).to_string();
    let padded = text.clone() + &" ".repeat(64 * 1024 - text.len());
    assert_eq!(padded.len(), 64 * 1024);
    assert!(read_definition(&padded).is_ok());
}

/// The format is read before anything else: a newer format is refused as such, even with fields
/// this module does not know.
#[test]
fn format_before_the_other_fields() {
    let mut newer = definition(&standard());
    newer["format"] = json!(2);
    newer["gradients"] = json!([]);
    newer.as_object_mut().unwrap().remove("texts");
    assert_eq!(outcome(&newer), ("colors.format", "format".into()));
    let mut zero = definition(&signal());
    zero["format"] = json!(0);
    assert_eq!(outcome(&zero), ("colors.format", "format".into()));
    let mut text = definition(&standard());
    text["format"] = json!("1");
    assert_eq!(outcome(&text), ("colors.definition", "format".into()));
    let mut none = definition(&standard());
    none.as_object_mut().unwrap().remove("format");
    assert_eq!(outcome(&none), ("colors.definition", "format".into()));
}

/// Read errors carry the module's id and the place.
#[test]
fn read_errors_name_the_place() {
    assert_eq!(
        read_definition("{ not json").unwrap_err().field.as_deref(),
        Some("definition")
    );
    assert_eq!(
        outcome(&json!([1, 2])),
        ("colors.definition", "definition".into())
    );
    assert_eq!(outcome(&json!({})), ("colors.definition", "type".into()));
    // unknown fields, on the scheme and in a record
    let mut top = definition(&standard());
    top["id"] = json!("abc");
    assert_eq!(outcome(&top), ("colors.definition", "id".into()));
    let mut inner = definition(&standard());
    inner["colors"][2]["alpha"] = json!("1");
    assert_eq!(
        outcome(&inner),
        ("colors.definition", "colors[2].alpha".into())
    );
    let mut rule = definition(&signal());
    rule["darkRule"]["mul"] = json!("1");
    assert_eq!(outcome(&rule), ("colors.definition", "darkRule.mul".into()));
    // a field of the other kind of scheme is unknown
    let mut other = definition(&signal());
    other["length"] = json!(24);
    assert_eq!(outcome(&other), ("colors.definition", "length".into()));
    // the name of an unknown field reaches the message only in a safe form
    let mut odd = definition(&standard());
    odd["<b>"] = json!(1);
    assert_eq!(outcome(&odd), ("colors.definition", "?b?".into()));
    // missing required fields
    let mut missing = definition(&standard());
    missing["shadeRules"][1]
        .as_object_mut()
        .unwrap()
        .remove("chroma");
    assert_eq!(
        outcome(&missing),
        ("colors.definition", "shadeRules[1].chroma".into())
    );
    let mut paper = definition(&standard());
    paper.as_object_mut().unwrap().remove("paperLight");
    assert_eq!(outcome(&paper), ("colors.definition", "paperLight".into()));
    // values of the wrong JSON type
    for (field, value, place) in [
        ("title", json!(7), "title"),
        ("builtin", json!("false"), "builtin"),
        ("edition", json!(-1), "edition"),
        ("length", json!(24.5), "length"),
        ("colors", json!({}), "colors"),
        ("darkRule", json!([]), "darkRule"),
    ] {
        let mut v = definition(&standard());
        v[field] = value;
        assert_eq!(outcome(&v), ("colors.definition", place.into()), "{field}");
    }
    let mut item = definition(&standard());
    item["texts"][3] = json!("text");
    assert_eq!(outcome(&item), ("colors.definition", "texts[3]".into()));
    let mut l = definition(&standard());
    l["colors"][0]["l"] = json!("0,5");
    assert_eq!(outcome(&l), ("colors.definition", "colors[0].l".into()));
    let mut lock = definition(&signal());
    lock["classes"][0]["darkLock"] = json!(1);
    assert_eq!(
        outcome(&lock),
        ("colors.definition", "classes[0].darkLock".into())
    );
    // every read error carries a hint
    assert!(!read(&top).unwrap_err().hint.is_empty());
}

/// After reading, the definition is validated like a saved object, with the same errors.
#[test]
fn structure_errors_are_those_of_validate() {
    let mut rules = definition(&standard());
    rules["shadeRules"].as_array_mut().unwrap().pop();
    assert_eq!(outcome(&rules), ("colors.rules", "shadeRules".into()));
    let mut length = definition(&standard());
    length["length"] = json!(23);
    assert_eq!(outcome(&length), ("colors.length", "length".into()));
    let mut key = definition(&signal());
    key["key"] = json!("Own");
    assert_eq!(outcome(&key), ("colors.key", "key".into()));
    // optional fields may be null or absent
    let mut empty = definition(&standard());
    empty["summary"] = Value::Null;
    empty["origin"] = Value::Null;
    assert_eq!(outcome(&empty).0, "ok");
}

/// The limit counts bytes of the UTF-8 text, not characters: a summary of 4,000 four-byte
/// characters, padded to exactly 64 KiB, is accepted; one byte more is refused although the text
/// has far fewer than 65,536 characters.
#[test]
fn the_size_limit_counts_bytes() {
    let mut v = definition(&standard());
    v["summary"] = json!("\u{1D11E}".repeat(4000));
    let text = v.to_string();
    let at = |n: usize| text.clone() + &" ".repeat(n - text.len());
    let full = at(64 * 1024);
    assert_eq!(full.len(), 64 * 1024);
    assert!(read_definition(&full).is_ok());
    let over = at(64 * 1024 + 1);
    assert!(over.chars().count() < 64 * 1024);
    let e = read_definition(&over).unwrap_err();
    assert_eq!(
        (e.error, e.field.as_deref()),
        ("colors.too_large", Some("definition"))
    );
}

/// Numbers with exponents, numbers out of range, a key given twice, deep nesting.
#[test]
fn edge_cases_of_the_json() {
    // an exponent in a JSON number is a number; in a string it is not a decimal
    let mut num = definition(&standard());
    num["colors"][0]["l"] = serde_json::from_str("6.7176e-1").unwrap();
    assert_eq!(base(read(&num).unwrap()).colors[0].l, 0.67176);
    let mut text = definition(&standard());
    text["colors"][0]["l"] = json!("6.7176e-1");
    assert_eq!(outcome(&text), ("colors.definition", "colors[0].l".into()));
    // a number beyond the range of a double is no JSON the reader takes
    let huge = definition(&standard())
        .to_string()
        .replacen("\"format\":1", "\"format\":1e999", 1);
    assert!(huge.contains("1e999"));
    let e = read_definition(&huge).unwrap_err();
    assert_eq!(
        (e.error, e.field.as_deref()),
        ("colors.definition", Some("definition"))
    );
    // a key given twice is refused, on the scheme and in a record
    let twice = definition(&standard()).to_string().replacen(
        "\"format\":1",
        "\"format\":1,\"format\":1",
        1,
    );
    let e = read_definition(&twice).unwrap_err();
    assert_eq!(
        (e.error, e.field.as_deref()),
        ("colors.definition", Some("definition"))
    );
    let inner =
        definition(&standard())
            .to_string()
            .replacen("\"l0\":", "\"l0\":\"0.1\",\"l0\":", 1);
    assert!(read_definition(&inner).is_err());
    // nesting beyond the depth limit of the JSON reader: an error, not a crash
    let deep = format!("{}{}", "[".repeat(5000), "]".repeat(5000));
    assert_eq!(
        read_definition(&deep).unwrap_err().field.as_deref(),
        Some("definition")
    );
    let mut nested = definition(&standard());
    nested["extra"] =
        serde_json::from_str(&format!("{}{}", "[".repeat(100), "]".repeat(100))).unwrap();
    assert_eq!(outcome(&nested), ("colors.definition", "extra".into()));
}

/// Of several unknown fields the first by name is reported, whatever their order in the text.
#[test]
fn unknown_fields_by_name() {
    let text = definition(&standard())
        .to_string()
        .replacen('{', "{\"zeta\":1,\"alpha\":2,", 1);
    let e = read_definition(&text).unwrap_err();
    assert_eq!(
        (e.error, e.field.as_deref()),
        ("colors.definition", Some("alpha"))
    );
    // an unknown field in an entry comes before one on the scheme
    let mut both = definition(&standard());
    both["aaa"] = json!(1);
    both["colors"][4]["zzz"] = json!(1);
    assert_eq!(
        outcome(&both),
        ("colors.definition", "colors[4].zzz".into())
    );
}

/// A value just below zero rounds to 0, not to -0: the result is that of 0, byte for byte.
#[test]
fn no_negative_zero() {
    let mut neg = definition(&standard());
    neg["paperLight"]["c"] = json!("-0.000001");
    let mut zero = definition(&standard());
    zero["paperLight"]["c"] = json!("0");
    let (a, b) = (base(read(&neg).unwrap()), base(read(&zero).unwrap()));
    assert!(a.paper_light.c.is_sign_positive());
    assert_eq!(resolve_json(&a, None), resolve_json(&b, None));
    assert_eq!(
        serde_json::to_string(&Scheme::Base(a)).unwrap(),
        serde_json::to_string(&Scheme::Base(b)).unwrap()
    );
}

/// The format is judged before the value of `type`: a newer format with a new type name is
/// refused as a format; a missing `type` is a read error.
#[test]
fn format_before_the_type_name() {
    let mut v = definition(&standard());
    v["type"] = json!("colors:GradientScheme");
    v["format"] = json!(2);
    assert_eq!(outcome(&v), ("colors.format", "format".into()));
    let mut none = definition(&standard());
    none.as_object_mut().unwrap().remove("type");
    assert_eq!(outcome(&none), ("colors.definition", "type".into()));
    let mut number = definition(&standard());
    number["type"] = json!(1);
    assert_eq!(outcome(&number), ("colors.definition", "type".into()));
}

// stored schemes, as the hook reads them

#[test]
fn whole_numbers_come_as_numbers_or_integral_text() {
    use super::whole_number;
    assert_eq!(whole_number(&json!(12)), Some(12));
    assert_eq!(whole_number(&json!("12")), Some(12));
    assert_eq!(whole_number(&json!(" 3 ")), Some(3));
    assert_eq!(whole_number(&json!(-1)), Some(-1));
    assert_eq!(whole_number(&json!("-1")), Some(-1));
    // a float, a decimal text, an empty text or another kind is none
    assert_eq!(whole_number(&json!(3.0)), None);
    assert_eq!(whole_number(&json!("3.0")), None);
    assert_eq!(whole_number(&json!("")), None);
    assert_eq!(whole_number(&json!(true)), None);
    assert_eq!(whole_number(&Value::Null), None);
}

#[test]
fn a_stored_scheme_reads_in_the_forms_of_the_kernel() {
    use super::read_stored;
    let mut d = definition(&standard());
    let length = d["length"].as_u64().unwrap();
    d["length"] = json!(length.to_string());
    d["format"] = json!("1");
    d["_version"] = json!(7);
    let map = d.as_object().unwrap().clone();
    assert_eq!(
        read_stored(&map).unwrap(),
        read_definition(&serde_json::to_string(&definition(&standard())).unwrap()).unwrap()
    );
    // stricter for a definition: text where a whole number belongs, an unknown field
    assert!(read_definition(&d.to_string()).is_err());
    // a negative whole number stays an error, also when stored
    let mut neg = map.clone();
    neg.insert("edition".into(), json!("-1"));
    assert_eq!(read_stored(&neg).unwrap_err().error, "colors.definition");
}
