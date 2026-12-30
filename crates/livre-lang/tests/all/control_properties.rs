//! Properties of the Control System Toolbox that mathematics gives, without values recorded from
//! MATLAB. The scripts `tests/matlab/properties/control/*.m` check them on many models: they
//! show a line that starts with WRONG for every failure, and in the end how many models keep each
//! property (`property: 210 of 210`).

use livre_lang::{Interpreter, OutputKind};
use std::path::Path;

/// Runs a script that must show the counts of `properties` properties, all of them complete.
fn check(name: &str, properties: usize) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/matlab/properties/control").join(name);
    let source = std::fs::read_to_string(&file).unwrap();
    let mut it = Interpreter::new();
    let _ = it.run_source(&source);
    let mut shown = String::new();
    for o in it.take_outputs() {
        match o.kind {
            OutputKind::Text(t) => shown.push_str(&t),
            OutputKind::Error(e) => shown.push_str(&format!("\nWRONG error: {e}\n")),
            _ => {}
        }
    }
    let wrong: Vec<&str> = shown.lines().filter(|l| l.starts_with("WRONG")).collect();
    assert!(wrong.is_empty(), "{name}: {} failures\n{}", wrong.len(), wrong.join("\n"));
    let counts: Vec<(usize, usize)> = shown.lines().filter_map(count).collect();
    assert_eq!(counts.len(), properties, "{name} shows another number of properties:\n{shown}");
    assert!(counts.iter().all(|(right, all)| right == all && *all > 0), "{name}:\n{shown}");
}

/// The two numbers of a line `property: 210 of 210`.
fn count(line: &str) -> Option<(usize, usize)> {
    let (right, all) = line.rsplit_once(": ")?.1.split_once(" of ")?;
    Some((right.trim().parse().ok()?, all.trim().parse().ok()?))
}

#[test]
fn conversions() {
    check("conversions.m", 8);
}

#[test]
fn operations() {
    check("operations.m", 10);
}

#[test]
fn frequency() {
    check("frequency.m", 9);
}

#[test]
fn time() {
    check("time.m", 12);
}

#[test]
fn limits() {
    check("limits.m", 5);
}
