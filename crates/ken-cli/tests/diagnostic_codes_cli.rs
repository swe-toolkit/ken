//! Batch CLI diagnostics: carrier-selected codes, status, and uncoded outcomes.
//! Contract-derived tests here are normative compatibility vectors for the
//! ledger identities and durable invariants for line shape and program outcomes.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":0},"call_events":{"event_generations":0,"live_pending_slots":0},"invocation":{"nodes":0,"words":0,"data_bytes":0,"native_int_limbs":0},"persistent":{"nodes":0,"words":0,"data_bytes":0,"native_int_limbs":0}}"#;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .args(args)
        .output()
        .expect("run the ken CLI")
}

fn coded_lines(output: &Output) -> Vec<&str> {
    std::str::from_utf8(&output.stderr)
        .expect("CLI stderr is UTF-8 for these fixtures")
        .lines()
        .filter(|line| line.starts_with("error["))
        .collect()
}

fn leading_code_slot(line: &str) -> &str {
    let (code, _) = line
        .strip_prefix("error[")
        .and_then(|rest| rest.split_once("]: "))
        .unwrap_or_else(|| panic!("missing leading diagnostic slot: {line:?}"));
    let bytes = code.as_bytes();
    assert!(
        bytes.len() == 5
            && matches!(bytes[0], b'C' | b'E' | b'H' | b'K' | b'N' | b'X')
            && bytes[1..].iter().all(u8::is_ascii_digit),
        "malformed leading diagnostic code: {line:?}"
    );
    code
}

fn assert_codes(output: &Output, expected: &[&str]) {
    assert_eq!(output.status.code(), Some(1), "stderr: {:?}", output.stderr);
    let lines = coded_lines(output);
    let mut actual: Vec<_> = lines.into_iter().map(leading_code_slot).collect();
    let mut expected = expected.to_vec();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "stderr: {:?}", output.stderr);
}

#[test]
fn leading_slot_rejects_bad_shape_without_interpreting_message_text() {
    assert_eq!(
        leading_code_slot("error[C0003]: error[C0001] is input text"),
        "C0003"
    );
    for malformed in [
        "error[C001]: message",
        "error[Q0001]: message",
        "error[C00001]: message",
        "error[C0003] : message",
    ] {
        assert!(
            std::panic::catch_unwind(|| leading_code_slot(malformed)).is_err(),
            "bad leading slot was accepted: {malformed:?}"
        );
    }
}

fn write_source(dir: &Path, name: &str, source: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, source).expect("write Ken fixture");
    path.to_str().expect("temporary path is UTF-8").to_owned()
}

fn main_source(exit: &str) -> String {
    format!(
        "program capabilities FS APartial\n\
         import Capability.Process.Exit (host_pure)\n\
         proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)\n\
           : HostIO APartial ExitCode visits [Console] = host_pure APartial ExitCode {exit}\n"
    )
}

#[test]
fn cli_argument_and_file_failures_have_distinct_c_carriers() {
    let dir = tempfile::tempdir().expect("private temp directory");
    let source = write_source(dir.path(), "app.ken", &main_source("ExitCode.Success"));
    let missing = dir.path().join("missing.ken");
    let missing = missing.to_str().unwrap();

    assert_codes(&run(&["not-a-subcommand"]), &["C0003"]);
    // The code-shaped argument may be echoed as free text, but its spelling
    // and surrounding message are not part of the asserted diagnostic slot.
    assert_codes(&run(&["error[C0001]"]), &["C0003"]);
    assert_codes(&run(&["unknown\ncommand"]), &["C0003"]);
    assert_codes(&run(&["run"]), &["C0001"]);
    assert_codes(&run(&["run", &source, "--unexpected"]), &["C0002"]);
    assert_codes(&run(&["run", missing]), &["C0020"]);
    assert_codes(&run(&["check"]), &["C0018"]);
    assert_codes(&run(&["check", missing]), &["C0019"]);
    assert_codes(&run(&["native-build"]), &["C0004"]);
    assert_codes(&run(&["native-build", &source]), &["C0005"]);
    assert_codes(&run(&["native-build", &source, missing]), &["C0006"]);
    assert_codes(
        &run(&["native-build", &source, missing, missing, "extra"]),
        &["C0007"],
    );
    assert_codes(
        &run(&["native-build", &source, missing, missing]),
        &["C0008"],
    );
    let malformed_profile = write_source(dir.path(), "bad-profile.json", "not json\n");
    assert_codes(
        &run(&["native-build", &source, missing, &malformed_profile]),
        &["C0009"],
    );
    let valid_profile = write_source(dir.path(), "profile.json", RESOURCE_PROFILE);
    assert_codes(
        &run(&["native-build", missing, missing, &valid_profile]),
        &["C0010"],
    );
    assert_codes(&run(&["fmt", "--unexpected"]), &["C0012"]);
    assert_codes(&run(&["fmt"]), &["C0013"]);
}

#[cfg(unix)]
#[test]
fn invalid_utf8_fmt_path_is_a_coded_cli_failure() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("fmt")
        .arg(OsString::from_vec(vec![b'/', 0xff]))
        .output()
        .expect("run ken fmt with a non-UTF-8 path");
    assert_codes(&output, &["C0011"]);
}

#[test]
fn fmt_reports_each_failed_path_and_delegates_formatter_errors_to_e() {
    let dir = tempfile::tempdir().expect("private temp directory");
    let noncanonical = write_source(dir.path(), "unformatted.ken", "const x:Nat=Zero\n");
    let unreadable = dir.path().join("absent.ken");
    let unreadable = unreadable.to_str().unwrap();
    let output = run(&["fmt", "--check", &noncanonical, unreadable]);
    assert_codes(&output, &["C0016", "C0014"]);
    assert_codes(&run(&["fmt", "wrong.extension"]), &["C0014"]);
    let unsupported = write_source(dir.path(), "wrong.extension", "const x : Nat = Zero\n");
    assert_codes(&run(&["fmt", &unsupported]), &["C0015"]);

    let malformed = write_source(dir.path(), "malformed.ken", "fn\n");
    assert_codes(&run(&["fmt", &malformed]), &["E0001"]);
}

/// LANG-KENFMT-PAREN-GAP-COMMENT-LOSS, Steward ruling (A): `ken fmt` refuses
/// a unit whose output would lose a comment, at both formatting entries the
/// CLI calls, and leaves the file untouched. The lambda-interior gap is a
/// shape the formatter still cannot keep a comment in.
///
/// Promise class: normative compatibility vector for the E0090 ledger
/// identity; durable invariant for "the file is not written". MEASURED: the
/// coded refusal and the unchanged bytes for one `.ken` and one `.ken.md`.
/// CLAIMED: no CLI formatting entry writes a comment-losing output. GAP: one
/// losing shape per entry.
#[test]
fn fmt_refuses_a_comment_losing_output_at_both_entries_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("private temp directory");
    let unit = "const a : T =\n  wrap (λx. {- n -} x)\n";
    let plain = write_source(dir.path(), "lossy.ken", unit);
    let literate = write_source(
        dir.path(),
        "lossy.ken.md",
        &format!("Prose.\n\n```ken\n{unit}```\n"),
    );
    for path in [&plain, &literate] {
        let before = fs::read(path).expect("read fixture");
        assert_codes(&run(&["fmt", path]), &["E0090"]);
        assert_eq!(
            fs::read(path).expect("reread fixture"),
            before,
            "{path} was written"
        );
    }
}

#[test]
fn wrapped_carriers_keep_e_and_x_and_admitted_program_statuses_are_uncoded() {
    let dir = tempfile::Builder::new()
        .prefix("diagnostic-codes-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("private source directory under the catalog root");
    let malformed = write_source(dir.path(), "malformed.ken", "fn\n");
    assert_codes(&run(&["check", &malformed]), &["E0001"]);
    let output_dir = dir.path().join("native-out");
    let output_dir = output_dir.to_str().unwrap();
    let profile = write_source(dir.path(), "native-profile.json", RESOURCE_PROFILE);
    assert_codes(
        &run(&["native-build", &malformed, output_dir, &profile]),
        &["E0001"],
    );
    let missing_main = write_source(
        dir.path(),
        "missing-main.ken",
        "program capabilities FS APartial\nconst helper : Nat = Zero\n",
    );
    assert_codes(&run(&["run", &missing_main]), &["X0005"]);
    let non_failure = run(&["check", &missing_main]);
    assert_eq!(non_failure.status.code(), Some(0));
    assert!(coded_lines(&non_failure).is_empty());

    for (exit, status) in [
        ("ExitCode.Success", 0),
        ("(ExitCode.Failure 1)", 1),
        ("(ExitCode.Failure 2)", 2),
    ] {
        let path = write_source(
            dir.path(),
            &format!("outcome-{status}.ken"),
            &main_source(exit),
        );
        let output = run(&["run", &path]);
        assert_eq!(
            output.status.code(),
            Some(status),
            "stderr: {:?}",
            output.stderr
        );
        assert!(
            coded_lines(&output).is_empty(),
            "stderr: {:?}",
            output.stderr
        );
    }
}
