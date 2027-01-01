//! Recognition and translation must give the same text on Windows, Linux and macOS. Each system's libm rounds the
//! last bit its own way, and one bit is enough to turn a comma into a period, so the two engines take these
//! functions from the `libm` crate (or their own polynomials), never from the `f32`/`f64` methods.

use std::path::Path;

/// The float methods that end up in the system's libm.
const SYSTEM: [&str; 25] = [
    "ln", "ln_1p", "log", "log2", "log10", "exp", "exp2", "exp_m1", "powf", "cbrt", "hypot", "sin", "cos", "tan",
    "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh",
];

#[test]
fn engines_take_their_math_from_one_place() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for dir in ["engine/src", "translate/src"] {
        scan(&root.join(dir), &mut found);
    }
    assert!(found.is_empty(), "use the libm crate here, not the system's:\n{}", found.join("\n"));
}

fn scan(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("the engine's sources") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            scan(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source file");
            // each file keeps its tests at its end, and they may make their test signals as they like
            let code = text.lines().take_while(|l| !(l.starts_with("mod ") && l.contains("tests")));
            for (number, line) in code.enumerate() {
                if calls_the_system(line.split("//").next().unwrap_or_default()) {
                    found.push(format!("{}:{}: {}", path.display(), number + 1, line.trim()));
                }
            }
        }
    }
}

fn calls_the_system(code: &str) -> bool {
    SYSTEM.iter().any(|name| {
        code.contains(&format!(".{name}("))
            // `map(f32::ln)` names it without calling it
            || ["f32::", "f64::"].iter().any(|float| {
                code.split(&format!("{float}{name}")).skip(1).any(|rest| !rest.starts_with(|c: char| c == '_' || c.is_alphanumeric()))
            })
    })
}
