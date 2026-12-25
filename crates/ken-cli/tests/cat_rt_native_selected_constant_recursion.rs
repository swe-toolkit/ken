//! The row of `rt_native_selected_constant_recursion` whose container is a
//! catalog type, `Json`. It stands in a binary of its own because the language
//! tests in CI run without that module.
//!
//! Durable invariant. MEASURED: the interpreter and the linked native binary
//! give the stated exit code and no output, for each stated argument list.
//! CLAIMED: a run-time branch may pick the constant that a recursive function
//! walks also where the catalog declares the container. THE GAP: one catalog
//! type; the other shapes are rows of the other binary.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

#[test]
fn a_catalog_json_array() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let program = fixtures.join("cat_rt_native_selected_constant_recursion/catalog_json.ken");
    let ken = env!("CARGO_BIN_EXE_ken");
    let out = tempfile::tempdir().unwrap();
    let built = Command::new(ken)
        .arg("native-build")
        .arg(&program)
        .arg(out.path())
        .arg(fixtures.join("rt_native_selected_constant_recursion/profile.json"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    for (arguments, exit) in [(&[][..], 0), (&["x"][..], 1), (&["x", "y"][..], 1)] {
        let mut interpreter = Command::new(ken);
        interpreter.arg("run").arg(&program).arg("--");
        let mut native = Command::new(out.path().join("ken-starter"));
        native.current_dir(out.path());
        for mut command in [interpreter, native] {
            let output = command.args(arguments).output().unwrap();
            assert_eq!(output.status.code(), Some(exit), "{command:?}: {output:?}");
            assert!(
                output.stdout.is_empty() && output.stderr.is_empty(),
                "{command:?}: {output:?}"
            );
        }
    }
}
