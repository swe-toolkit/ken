//! CAT-JSON-NATURAL-DIGITS-DEPTH: a kv_service-sized version spelled by
//! `JsonMembers.natural_digits` through the `ken` binary, on the CLI's own
//! worker stack. A test-only consumer row of RT-INTERP-CONSTANT-STACK-RECURSION.

use std::fs::{self, File};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// SOURCE: §71 `natural_digits` (canonical decimal spelling, no leading zero);
/// RT-INTERP-CONSTANT-STACK-RECURSION; CAT-JSON-NATURAL-DIGITS-DEPTH A1.
/// MEASURED: `ken run` of the committed fixture, with `RUST_MIN_STACK` and
/// the debug-only `KEN_CLI_DEBUG_WORKER_STACK_KIB` removed and no stack
/// provisioned by this harness, exits 0 and prints one line:
/// the run-time spelling of `mul hundred hundred` equals the bit-by-bit
/// literal octets `10000` and differs from the wrong literal `1000`.
/// CLAIMED: on the default worker stack, spelling n = 10000 walks its 10000
/// `Suc` cells without stack exhaustion (C0023), and the comparison sees the
/// spelling (durable invariant; the literal octets are a normative vector,
/// because §71 fixes the canonical spelling). The `1000` arm is the mismatch
/// control: a comparison that ignores its operands cannot print this line.
/// GAP: one finite n on one default stack is not a stack bound. The stated
/// n and 4n rows in ken-interp (`eval::stack_tests`) carry the length
/// independence. Spelling time is not claimed.
#[test]
fn natural_digits_spells_ten_thousand_on_the_default_stack() {
    // About 34 s of wall time locally, most of it loading the catalog; the
    // deadline is a liveness bound for a shared runner, not a timing claim.
    const DEADLINE: Duration = Duration::from_secs(900);
    // The fixture lives in the repository because `ken run` finds the
    // catalog from the source file's own ancestors.
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cat_json_natural_digits_depth.ken");
    let temp = tempfile::tempdir().unwrap();
    let stdout = temp.path().join("stdout");
    let stderr = temp.path().join("stderr");
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(&source)
        .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .process_group(0)
        .env_remove("RUST_MIN_STACK")
        // Debug builds let this variable lower the worker stack; the row
        // observes the CLI's own default, so the child must not inherit it.
        .env_remove("KEN_CLI_DEBUG_WORKER_STACK_KIB")
        .stdin(Stdio::null())
        .stdout(File::create(&stdout).unwrap())
        .stderr(File::create(&stderr).unwrap())
        .spawn()
        .expect("spawn natural_digits witness");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() >= DEADLINE {
            // SAFETY: this unreaped child leads its own process group.
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            child.wait().unwrap();
            panic!(
                "natural_digits witness exceeded {DEADLINE:?}: {}",
                fs::read_to_string(&stderr).unwrap()
            );
        }
        thread::sleep(Duration::from_millis(20));
    };
    eprintln!(
        "natural_digits 10000 row: {:?} (watchdog {DEADLINE:?})",
        started.elapsed()
    );
    assert!(
        status.success(),
        "natural_digits witness {status}: {}",
        fs::read_to_string(&stderr).unwrap()
    );
    assert_eq!(
        fs::read_to_string(&stdout).unwrap(),
        "10000 match, 1000 mismatch\n",
        "spelling compared with the literal 10000 and the wrong literal 1000"
    );
}
