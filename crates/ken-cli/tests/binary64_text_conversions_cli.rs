//! `SPEC-JSON-FLOAT-NUMBERS` increment A through the real `ken` binary: the
//! ambient primitives `string_to_float` and `float_to_string` (the registry's
//! `String.toFloat` and `Float.toString`, `18a §5.7.1`).
//!
//! The exact-value contract is pinned at the evaluator seam
//! (`ken-interp/tests/binary64_text_conversions.rs`). This file pins the two
//! routes a program actually takes: `ken run` resolves the ambient names and
//! reaches the interpreter's reduction, and `native-build` refuses them
//! closed because the native backend has no lowering for either primitive.

use std::path::{Path, PathBuf};
use std::process::Command;

use ken_runtime::boundary_resource_profile::{starter_smoke_profile, BoundaryRegionLimitsV1};

fn ken() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ken"));
    cmd.env_remove("RUST_MIN_STACK");
    cmd
}

/// Written under the target directory so `ken` finds the catalog roots.
fn fixture(name: &str, source: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("binary64-text-conversions");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.ken"));
    std::fs::write(&path, source).unwrap();
    path
}

const RUN_FIXTURE: &str = r#"program capabilities FS ReadOnly
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_program)

fn append (a : Type) (xs : List a) (ys : List a) : List a =
  match xs { Nil |-> ys ; Cons x rest |-> Cons a x (append a rest ys) }

fn join (a : String) (b : String) : String =
  list_char_to_string (append Char (string_to_list_char a)
    (append Char (string_to_list_char ";") (string_to_list_char b)))

fn shown (o : Option String) : String =
  match o { None |-> "none" ; Some s |-> s }

fn reparse (t : String) : String =
  match string_to_float t { None |-> "none" ; Some x |-> shown (float_to_string x) }

const huge : Float = mul_float 1.0e308 10.0

proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_program ReadOnly (print_line
    (join (reparse "0.1") (join (reparse "1e400") (join (reparse "-0")
    (join (reparse " 1") (join (shown (float_to_string 2.5))
    (join (reparse "1e21") (join (reparse "3e-324")
    (join (shown (float_to_string huge))
    (shown (float_to_string (sub_float huge huge))))))))))))
"#;

/// Promise class: normative compatibility vector (the printed strings are
/// §5.7.1 results). MEASURED: one `ken run` of a program that applies both
/// ambient names to: `"0.1"`, `"1e400"`, `"-0"`, `" 1"`, the literal `2.5`,
/// `"1e21"`, `"3e-324"`, positive infinity and NaN.
/// CLAIMED: source resolves both names without an import, and the
/// interpreter reaches the registered reductions: correct rounding, the
/// overflow and whole-string refusals, signed zero, the fixed/scientific
/// layout, and the non-finite refusals.
/// THE GAP: a parse-then-render round trip through the production pair; the
/// independent known answers live at the evaluator seam, not here.
#[test]
fn interpreter_runs_both_conversions_end_to_end() {
    let output = ken()
        .arg("run")
        .arg(fixture("run", RUN_FIXTURE))
        .output()
        .expect("invoke ken run");
    assert!(
        output.status.success(),
        "ken run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "0.1;none;-0;none;2.5;1e21;5e-324;none;none\n"
    );
}

const NATIVE_FIXTURE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Process.Exit (host_pure)

fn rendered (x : Float) : HostIO FullAccess ExitCode =
  match float_to_string x {
    None ↦ host_pure FullAccess ExitCode (ExitCode.Failure 76);
    Some _ ↦ host_pure FullAccess ExitCode ExitCode.Success
  }

fn main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode =
  match string_to_float "2.5" {
    None ↦ host_pure FullAccess ExitCode (ExitCode.Failure 75);
    Some x ↦ rendered x
  }
"#;

fn write_profile(dir: &Path) -> PathBuf {
    let profile = starter_smoke_profile();
    let region = |r: BoundaryRegionLimitsV1| {
        serde_json::json!({
            "nodes": r.nodes, "words": r.words, "data_bytes": r.data_bytes,
            "native_int_limbs": r.native_int_limbs,
        })
    };
    let json = serde_json::json!({
        "runtime": { "invocation_epochs": profile.runtime.invocation_epochs },
        "call_events": {
            "event_generations": profile.call_events.event_generations,
            "live_pending_slots": profile.call_events.live_pending_slots,
        },
        "invocation": region(profile.invocation),
        "persistent": region(profile.persistent),
    });
    let path = dir.join("profile.json");
    std::fs::write(&path, json.to_string()).unwrap();
    path
}

/// Promise class: transition sentinel, retired when the native backend
/// gains a lowering for `string_to_float` and `float_to_string` (then this
/// becomes an interpreter/native parity row). MEASURED: `native-build` of a
/// program that parses with `string_to_float` and renders the result with
/// `float_to_string`, which the interpreter runs to exit 0.
/// CLAIMED: the native route is a GAP under the registry's NATIVE-iff rule
/// and fails closed: the build exits non-zero, emits no artifact, and names
/// the conversion primitive as the reason.
/// THE GAP: `float_to_string` is not reached on its own; native has no
/// `Float` producer, so any program that renders a `Float` is refused at its
/// producer first.
#[cfg(target_os = "linux")]
#[test]
fn native_build_refuses_the_conversions_closed() {
    let source = fixture("native", NATIVE_FIXTURE);
    let interp = ken()
        .arg("run")
        .arg(&source)
        .output()
        .expect("invoke ken run");
    assert_eq!(
        interp.status.code(),
        Some(0),
        "interpreter control: {}",
        String::from_utf8_lossy(&interp.stderr)
    );

    let root = tempfile::tempdir().unwrap();
    let out = root.path().join("native");
    std::fs::create_dir(&out).unwrap();
    let profile = write_profile(root.path());
    let build = ken()
        .arg("native-build")
        .arg(&source)
        .arg(&out)
        .arg(&profile)
        .output()
        .expect("invoke native-build");
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert!(
        !build.status.success(),
        "native-build must refuse: {stderr}"
    );
    assert_eq!(
        std::fs::read_dir(&out).unwrap().count(),
        0,
        "a refused native build leaves no artifact"
    );
    assert!(
        stderr.contains("string_to_float") || stderr.contains("float_to_string"),
        "the refusal names a conversion primitive, not an unrelated cause: {stderr}"
    );
}
