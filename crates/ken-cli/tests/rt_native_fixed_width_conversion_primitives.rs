//! RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES AC-1: the native backend
//! lowers `int_to_uint16_raw`, `int_to_uint32_raw` and `uint32_to_int`, and
//! each lowered program exits with the status the interpreter reports.
//!
//! Each row is its own `#[test]`. It builds one real native root, runs the
//! linked artifact, then runs the identical source through the interpreter on
//! the same root. The converted value reaches the exit status through
//! `ExitCode.Failure`. Every operand carries a run-time zero computed from
//! `argv0`, so no row is known at compile time.
//!
//! Each row's value sits at the top of its width: `65535` is the largest
//! `UInt16`, and `4294967295` is the largest `UInt32`, which is also above
//! `2^31`. A lowering that truncated to the width, or sign-extended a 32-bit
//! value, would change the status.
//!
//! **Promise classes.** Agreement between the native and interpreter status
//! is a durable invariant: the two must agree on every row. Each expected
//! status is a normative compatibility vector. It is fixed by the interpreter
//! semantics in ken-interp `eval.rs`, where every one of these conversions is
//! value identity, and by the row's own arithmetic.
//!
//! **MEASURED:** the native build succeeds, the artifact exits with the row's
//! status and no stderr, and the interpreter reports the same status with no
//! terminal error. **CLAIMED:** the native set lowers the primitive the row
//! names as value identity, as the interpreter does. **GAP:** a row observes
//! one value per primitive at the top of its width. The narrowing casts are
//! unchecked by contract (callers range-check first), so these rows make no
//! claim about an out-of-range operand.
//!
//! **Control.** Removing the row's primitive from the native set makes its
//! native build fail with N0001 `primitive <name> is not in the supported
//! native set`. The `int_to_uint32_raw` row also feeds its value through
//! `uint32_to_int`, so it is red with either primitive removed.

#![cfg(target_os = "linux")]

/// Each row compiles and runs a whole native root on this thread. Measured on
/// these three rows at the candidate: all pass at a stated 2 MiB stack. The
/// 8 MiB provision applies 6 MiB of headroom. `Builder::stack_size` keeps the
/// provision local rather than ambient.
const ROW_STACK_MEASURED_PEAK_BYTES: usize = 2 * 1024 * 1024;
const ROW_STACK_HEADROOM_BYTES: usize = 6 * 1024 * 1024;
const ROW_STACK_BYTES: usize = ROW_STACK_MEASURED_PEAK_BYTES + ROW_STACK_HEADROOM_BYTES;

/// A run-time zero: the same argument length subtracted from itself.
const RUNTIME_ZERO: &str = "(sub_int (bytes_length argv0) (bytes_length argv0))";

fn roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn program(payload: &str) -> String {
    format!(
        "program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _environment _cwd |-> match arguments {{
      Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
      Cons argv0 _rest |-> host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw ({payload})))
    }}
  }}
"
    )
}

struct Row {
    native_status: Option<i32>,
    native_stderr: String,
    interpreted: ken_runtime::EffectObservation,
}

fn run_row(label: &'static str, payload: String) -> Row {
    std::thread::Builder::new()
        .name(label.to_string())
        .stack_size(ROW_STACK_BYTES)
        .spawn(move || {
            let source = program(&payload);
            let root = tempfile::Builder::new()
                .prefix(&format!("ken-rt-fixed-width-{label}-"))
                .tempdir()
                .unwrap();
            let compiled = ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &roots(),
                "native-program",
                root.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
            .unwrap_or_else(|error| panic!("{label}: native build: {error:?}"));
            let process = std::process::Command::new(&compiled.artifact.executable_path)
                .arg("native-program")
                .current_dir(root.path())
                .output()
                .unwrap_or_else(|error| panic!("{label}: native run: {error:?}"));
            let mut host = ken_interp::PosixHost::new_at(root.path());
            let interpreted = ken_cli::run_program_effect_observation(
                &source,
                ken_cli::SourceFormat::Ken,
                &roots(),
                &[b"native-program".to_vec()],
                &[],
                root.path().as_os_str().as_encoded_bytes(),
                &mut host,
            )
            .unwrap_or_else(|error| panic!("{label}: interpreter run: {error:?}"));
            Row {
                native_status: process.status.code(),
                native_stderr: String::from_utf8_lossy(&process.stderr).into_owned(),
                interpreted,
            }
        })
        .expect("spawn stated-stack conversion row")
        .join()
        .expect("conversion row thread")
}

fn assert_native_equals_interpreter(label: &'static str, payload: String, status: i32) {
    let row = run_row(label, payload);
    assert_eq!(row.native_status, Some(status), "{label}: native status");
    assert_eq!(row.native_stderr, "", "{label}: native stderr");
    assert_eq!(row.interpreted.exit_status, status, "{label}: interpreter status");
    assert_eq!(row.interpreted.terminal_error, None, "{label}: interpreter terminal error");
}

/// `65535 - 65480 = 55`, through `int_to_uint16_raw` and back.
#[test]
fn int_to_uint16_raw_native_status_equals_interpreter() {
    assert_native_equals_interpreter(
        "int-to-uint16-raw",
        format!(
            "sub_int (uint16_to_int (int_to_uint16_raw (add_int (65535 : Int) {RUNTIME_ZERO}))) \
             (65480 : Int)"
        ),
        55,
    );
}

/// `4294967295 - 4294967230 = 65`, through `int_to_uint32_raw` and back.
#[test]
fn int_to_uint32_raw_native_status_equals_interpreter() {
    assert_native_equals_interpreter(
        "int-to-uint32-raw",
        format!(
            "sub_int (uint32_to_int (int_to_uint32_raw (add_int (4294967295 : Int) {RUNTIME_ZERO}))) \
             (4294967230 : Int)"
        ),
        65,
    );
}

/// `4294967295 - 4294967220 = 75`, widening a `UInt32` literal.
#[test]
fn uint32_to_int_native_status_equals_interpreter() {
    assert_native_equals_interpreter(
        "uint32-to-int",
        format!(
            "add_int (sub_int (uint32_to_int (4294967295 : UInt32)) (4294967220 : Int)) \
             {RUNTIME_ZERO}"
        ),
        75,
    );
}
