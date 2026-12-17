//! Run one test on the standard library's default thread stack.

use std::process::Command;

const DEPTH_CHILD: &str = "KEN_PARSER_NESTED_EXPR_DEPTH_CHILD";

/// Re-run `row` in a child and run `check` there, on a test thread with the
/// standard library's default stack of 2 MiB. The child drops RUST_MIN_STACK
/// so that no caller can change that size: it is the size these rows are
/// about. The harness runs a test body on a spawned thread, never on the main
/// thread, and sets no stack size of its own. An overflow aborts the child,
/// and the assertion reports it by name.
pub fn on_the_default_test_stack(row: &str, check: impl FnOnce()) {
    if std::env::var_os(DEPTH_CHILD).is_some() {
        check();
        return;
    }
    let output = Command::new(std::env::current_exe().expect("test executable path"))
        .args([row, "--exact"])
        .env(DEPTH_CHILD, "1")
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("depth child must start");
    assert!(
        output.status.success(),
        "{row} must pass on the default test-thread stack: {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
