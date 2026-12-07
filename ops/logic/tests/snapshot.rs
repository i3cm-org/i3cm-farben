//! The JSON form of `check` pinned by snapshots in `tests/snapshot/`: field names, nesting, the
//! order of findings and summaries, which fields are left out when empty, and how a finding
//! without a mode is written. A change of the form shows up as a difference here.
//!
//! To accept a deliberate change, run the tests with `UPDATE_SNAPSHOTS=1` and review the diff.

use std::fs;
use std::path::PathBuf;

use colors_logic::model::{Scheme, builtin_family};
use colors_logic::{Module, check};

fn snapshot(name: &str, got: &str) {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshot")
        .join(format!("{name}.json"));
    let got = format!("{got}\n");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        fs::write(&p, &got).expect("write snapshot");
        return;
    }
    let want = fs::read_to_string(&p).expect("snapshot file; create it with UPDATE_SNAPSHOTS=1");
    if got != want {
        let line = got
            .lines()
            .zip(want.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(got.lines().count().min(want.lines().count()));
        panic!(
            "{name}: the JSON form of check changed at line {}:\n got: {:?}\nwant: {:?}",
            line + 1,
            got.lines().nth(line),
            want.lines().nth(line)
        );
    }
}

fn module(name: &str, start: Option<i64>) -> Module {
    Module {
        name: name.into(),
        start,
    }
}

#[test]
fn check_of_a_base_scheme_with_modules() {
    let s = builtin_family("office").expect("office");
    // two modules close together, one sharing a start number, one without
    let mods = [
        module("files", Some(22)),
        module("mail", Some(23)),
        module("tasks", Some(22)),
        module("notes", None),
    ];
    let r = check(&s, None, Some(&mods)).expect("check");
    snapshot(
        "base-office-modules",
        &serde_json::to_string_pretty(&r).unwrap(),
    );
}

#[test]
fn check_of_a_base_scheme_without_modules() {
    let s = builtin_family("contrast").expect("contrast");
    let r = check(&s, None, None).expect("check");
    snapshot("base-contrast", &serde_json::to_string_pretty(&r).unwrap());
}

#[test]
fn check_of_a_signal_scheme() {
    let s = builtin_family("signal-standard").expect("signal-standard");
    assert!(matches!(s, Scheme::Signal(_)));
    let r = check(&s, None, None).expect("check");
    snapshot(
        "signal-standard",
        &serde_json::to_string_pretty(&r).unwrap(),
    );
}
