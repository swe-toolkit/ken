//! LINUX-ABI-EXIT-SERVICE-SUPERVISOR: conditions 2, 7 and 8 of
//! `docs/program/10-linux-abi-completion.md` section 6, where no landed row
//! held them. Architect `evt_4s8bxnfssxaaf`, `evt_6eeqzgwm2qsbx`.
//!
//! **Promise class:** durable invariants. Each output is a normative
//! compatibility vector, read off the program.

#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/linux_abi_exit")
        .join(name)
}

fn run(source: &Path, folder: &Path) -> Output {
    Command::new(KEN)
        .arg("run")
        .arg(source)
        .current_dir(folder)
        .output()
        .unwrap()
}

/// Builds `source` into the empty folder `artifact` below `work`.
fn native_build(source: &Path, work: &Path) -> (Output, PathBuf) {
    let (artifact, profile) = (work.join("artifact"), work.join("profile.json"));
    std::fs::create_dir(&artifact).unwrap();
    std::fs::write(&profile, PROFILE).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args([source, &artifact, &profile])
        .output()
        .unwrap();
    (built, artifact)
}

fn native(source: &Path, work: &Path, folder: &Path) -> Output {
    let (built, _) = native_build(source, work);
    assert!(built.status.success(), "{source:?}: {built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    Command::new(executable.trim())
        .env_remove("RUST_MIN_STACK")
        .current_dir(folder)
        .output()
        .unwrap()
}

fn error_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Condition 2, no unsafe pointer in application Ken. A program cannot name a
/// pointer type, and `lang_qualified_constructor_privacy` holds that it cannot
/// forge a handle. That leaves a C function, which would get a pointer to the
/// `Bytes`.
///
/// MEASURED: a program that calls `strlen` checks, but it does not run past the
/// call, and `native-build` refuses it, names the function and leaves no file.
/// The same program with the call taken out runs and builds. CLAIMED: no Ken
/// program calls C. THE GAP: one function; and only the code of each refusal is
/// pinned, because the text is not written for this case.
#[test]
fn a_c_function_that_takes_a_pointer_is_never_called() {
    let called = fixture("calls_c.ken");
    let checked = Command::new(KEN)
        .arg("check")
        .arg(&called)
        .output()
        .unwrap();
    assert_eq!(checked.status.code(), Some(0), "{checked:?}");

    let work = tempfile::tempdir().unwrap();
    let interpreted = run(&called, work.path());
    assert_eq!(interpreted.status.code(), Some(1), "{interpreted:?}");
    assert!(
        error_text(&interpreted).contains("error[X0002]"),
        "{interpreted:?}"
    );
    let (built, artifact) = native_build(&called, work.path());
    assert_eq!(built.status.code(), Some(1), "{built:?}");
    let refusal = error_text(&built);
    assert!(
        refusal.contains("error[E0075]") && refusal.contains("strlen"),
        "{built:?}"
    );
    assert_eq!(std::fs::read_dir(artifact).unwrap().count(), 0);

    let declared = fixture("declares_c.ken");
    let work = tempfile::tempdir().unwrap();
    for ended in [
        run(&declared, work.path()),
        native(&declared, work.path(), work.path()),
    ] {
        assert_eq!(ended.status.code(), Some(3), "{ended:?}");
        assert!(ended.stdout.is_empty() && ended.stderr.is_empty());
    }
}

/// Both lanes print `expected`, nothing on stderr, and succeed.
fn assert_prints(source: &str, expected: &str) {
    let (source, work) = (fixture(source), tempfile::tempdir().unwrap());
    let folder = work.path().join("root");
    std::fs::create_dir_all(folder.join("folder")).unwrap();
    for (lane, ended) in [
        ("ken run", run(&source, &folder)),
        ("native", native(&source, work.path(), &folder)),
    ] {
        assert_eq!(
            (
                ended.status.code(),
                String::from_utf8_lossy(&ended.stdout).as_ref(),
                error_text(&ended).as_str()
            ),
            (Some(0), expected, ""),
            "{lane}"
        );
    }
}

/// Condition 7, `System.Error` carries context across files, processes and
/// sockets: the files. The sockets have
/// `w1_carried_wrong_grant_takes_denied_arm` in `rt_native_carried_response_match`.
///
/// MEASURED: a program in both lanes turns two errors that the host gave it into
/// a `System.Error`, and prints the operation, the path, the cause and the class
/// that it reads from that value. CLAIMED: the envelope keeps all four. THE GAP:
/// one operation and two causes.
#[test]
fn a_file_error_from_the_host_keeps_its_context_in_a_system_error() {
    assert_prints(
        "file_system_error.ken",
        "read missing: NotFound, permanent\nread folder: IsDirectory, permanent\n",
    );
}

/// Condition 7, the processes. MEASURED and CLAIMED as for the files. THE GAP:
/// the program gives the name itself, because a refused spawn answers only with
/// the cause.
#[test]
fn a_process_error_from_the_host_keeps_its_context_in_a_system_error() {
    assert_prints(
        "process_system_error.ken",
        "spawn /nonexistent/program: NotFound, permanent\n\
         spawn /etc/passwd: PermissionDenied, permanent\n",
    );
}

/// The export of an exit program is computed on a thread of its own. Measured
/// over the four: unoptimised it passes at 6 MiB and overflows at 5,888 KiB;
/// at level 2 it passes at 384 KiB and overflows at 320 KiB. The provision
/// adds as much again to the larger one.
const EXPORT_STACK_MEASURED_PEAK_BYTES: usize = 6 * 1024 * 1024;
const EXPORT_STACK_HEADROOM_BYTES: usize = 6 * 1024 * 1024;
const EXPORT_STACK_BYTES: usize = EXPORT_STACK_MEASURED_PEAK_BYTES + EXPORT_STACK_HEADROOM_BYTES;

/// Condition 8, a lifetime claim says `runtime-enforced` and `tested`, never
/// `proved`. A program makes that claim in its checked export.
///
/// MEASURED: the export of each of the four exit programs has one entry for the
/// lifetime of resources, among the obligations, with the status `delegated`.
/// CLAIMED: none of the four calls that lifetime proved. THE GAP: the export is
/// made here as a tool would make it, without proof results. That the lifetime
/// is enforced at run time and tested against a real run are rows of
/// `px7f_resource_native` and `px10_spawn_plan_wait`.
#[test]
fn the_exit_programs_delegate_the_lifetime_of_their_resources() {
    for program in [
        "line_service/line_service.ken",
        "supervisor/supervisor.ken",
        "datagram_probe/datagram_probe.ken",
        "tree_mirror/tree_mirror.ken",
    ] {
        let text = std::fs::read_to_string(repository().join("examples").join(program)).unwrap();
        let export = std::thread::Builder::new()
            .stack_size(EXPORT_STACK_BYTES)
            .spawn(move || {
                let source = ken_elaborator::compiler_driver::CompilerSource::new(program, text)
                    .with_roots(vec![repository().join("catalog/packages")]);
                let denotation =
                    ken_elaborator::compiler_driver::compile_checked_target_denotation(
                        "exit_program",
                        source,
                        "main",
                    )
                    .unwrap_or_else(|error| panic!("{program}: {error:?}"));
                let export = ken_elaborator::emit_checked_target_export(
                    &denotation,
                    &[],
                    &BTreeSet::new(),
                    vec![],
                    vec![],
                )
                .unwrap_or_else(|error| panic!("{program}: {error:?}"));
                ken_elaborator::serialize_export(&export)
            })
            .unwrap()
            .join()
            .unwrap();
        let obligations = export["obligations"].as_array().expect("obligations");
        let claims: Vec<_> = obligations
            .iter()
            .filter(|entry| entry["obligation_id"] == "resource-lifetime")
            .map(|entry| entry["status"].as_str())
            .collect();
        assert_eq!(claims, [Some("delegated")], "{program}");
    }
}
