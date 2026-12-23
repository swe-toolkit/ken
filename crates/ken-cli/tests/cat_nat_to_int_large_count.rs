//! CAT-DATA-NUMERIC-NAT-TO-INT AC-3: `nat_to_int` converts a count of 100,000
//! under `ken run`.

use std::path::PathBuf;
use std::process::Command;

/// Promise class: durable invariant. MEASURED: `ken run` of the committed
/// fixture, on the CLI's own worker stack, exits 0 and prints `100000`.
/// CLAIMED: a count this large converts to its exact value.
/// THE GAP: this does not show that the accumulator is needed. A conversion
/// that recurses without one also prints 100000 here.
#[test]
fn a_count_of_one_hundred_thousand_converts() {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ran = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(crate_dir.join("tests/fixtures/cat_nat_to_int_large_count.ken"))
        // The row observes the CLI's own default stack, not an inherited one.
        .env_remove("RUST_MIN_STACK")
        .env_remove("KEN_CLI_DEBUG_WORKER_STACK_KIB")
        .output()
        .expect("spawn ken run");
    assert!(
        ran.status.success(),
        "{}: {}",
        ran.status,
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "100000\n");
}
