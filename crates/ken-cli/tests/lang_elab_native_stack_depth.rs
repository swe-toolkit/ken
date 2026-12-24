//! Deep CLI parsing and checking use a sized worker instead of the main stack.
//! Promise class: durable CLI acceptance, spec 33 §8.3, 39 §2.1 and 70 §1.
//! Unix re-exec reports overflow past the 256-MiB worker with C0023.

#[cfg(target_os = "linux")]
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Output};

#[cfg(target_os = "linux")]
#[path = "support/process_blocked.rs"]
mod process_blocked;

#[cfg(unix)]
const FAULT_MARKER: &str = "KEN_CLI_WORKER_CHILD_FAULT_FD";

fn r1_program(depth: usize, with_main: bool) -> String {
    let n = (0..depth).fold(String::from("Zero"), |n, _| format!("Suc ({n})"));
    let left = format!(
        "TR a (build ({n}) (Nil Nat)) (dual_lookup a (Suc m) xs (DualFZ m)) (dual_lookup a (Suc m) ys (DualFZ m))"
    );
    let mut source = format!(
        "data DualFin : Nat -> Type where {{ DualFZ : (n : Nat) -> DualFin (Suc n); DualFS : (n : Nat) -> DualFin n -> DualFin (Suc n) }}\n\
         data DualEnv (a : Type) : Nat -> Type where {{ DualNil : DualEnv a Zero; DualCons : (n : Nat) -> a -> DualEnv a n -> DualEnv a (Suc n) }}\n\
         fn dual_lookup (a : Type) (n : Nat) (xs : DualEnv a n) (i : DualFin n) : a = match i {{ DualFZ m ↦ match xs {{ DualCons k x rest ↦ x }}; DualFS m j ↦ match xs {{ DualCons k x rest ↦ dual_lookup a m rest j }} }}\n\
         data Tri (a : Type) : Type where {{ TR : List Nat -> a -> a -> Tri a }}\n\
         fn build (n : Nat) (acc : List Nat) : List Nat = match n {{ Zero ↦ acc; Suc m ↦ build m (Cons Nat Zero acc) }}\n\
         theorem r1 (a : Type) (m : Nat) (xs : DualEnv a (Suc m)) (ys : DualEnv a (Suc m)) : Equal (Tri a) ({left}) ({left}) = match xs {{ DualCons k x rest ↦ match ys {{ DualCons k2 y rest2 ↦ Refl }} }}\n"
    );
    if with_main {
        source.insert_str(
            0,
            "program capabilities FS APartial\n\
             import Capability.Console.Text (print_line)\n\
             import Capability.Process.Exit (host_program)\n",
        );
        source.push_str(
            "proc main (_input : ProcessInput) (_caps : ProgramCaps APartial) : HostIO APartial ExitCode visits [Console] = host_program APartial (print_line \"stack worker reached main\")\n",
        );
    }
    source
}

// The child process main thread has exactly an 8-MiB stack, independently
// of its caller's limit. The production worker is separately stated at
// 256 MiB. RUST_MIN_STACK is removed so neither path inherits ambient policy.
fn ken_child_command() -> Command {
    #[cfg(unix)]
    let mut ken = {
        let mut shell = Command::new("sh");
        shell
            .arg("-c")
            .arg("ulimit -c 0; ulimit -s 8192 || exit 77; exec \"$@\"")
            .arg("ken-native-stack-test")
            .arg(env!("CARGO_BIN_EXE_ken"));
        shell
    };
    #[cfg(not(unix))]
    let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
    ken.env_remove("RUST_MIN_STACK");
    #[cfg(unix)]
    ken.env_remove(FAULT_MARKER);
    ken
}

fn invoke(command: &str, path: &Path, additional_paths: &[&Path]) -> Output {
    ken_child_command()
        .arg(command)
        .arg(path)
        .args(additional_paths)
        .output()
        .expect("spawn Ken CLI")
}

fn fixture(depth: usize, with_main: bool) -> (tempfile::TempDir, std::path::PathBuf) {
    let parent = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&parent).expect("rooted fixture parent");
    let dir = tempfile::tempdir_in(parent).expect("fixture directory");
    let path = dir.path().join("deep_goal.ken");
    std::fs::write(&path, r1_program(depth, with_main)).expect("write Ken fixture");
    (dir, path)
}

/// MEASURED: the K=0 version of the same source passes `ken check` on an
/// 8-MiB main thread. CLAIMED: the fixture is well formed without depth.
/// THE GAP: this does not exercise the large spine or the worker boundary.
#[test]
fn shallow_goal_control_checks_on_eight_mib_main() {
    let (_dir, path) = fixture(0, false);
    let output = invoke("check", &path, &[]);
    assert!(
        output.status.success(),
        "shallow ken check must pass: status={:?} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

/// MEASURED: `ken check` accepts K=160 on a child whose main stack is 8 MiB.
/// CLAIMED: the CLI's 256-MiB worker protects the dependent goal through
/// elaboration and kernel re-check. THE GAP: a larger goal can still overflow
/// the worker; AC-2's production and lowered-stack rows test that boundary.
#[test]
fn deep_goal_checks_through_cli_worker() {
    let (_dir, path) = fixture(160, false);
    let output = invoke("check", &path, &[]);
    assert!(
        output.status.success(),
        "K=160 ken check must return Ok: status={:?} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "ken check must not run main");
}

/// MEASURED: the same deep checked theorem precedes a runnable `main`, and
/// `ken run` emits its real output. CLAIMED: the run path also reaches the
/// worker, without swallowing the program's exit or changing its stdout.
/// THE GAP: this does not cover programs beyond the 256-MiB worker cliff;
/// AC-2's separate refusal rows do.
#[test]
fn deep_goal_runs_through_cli_worker() {
    let (_dir, path) = fixture(160, true);
    let output = invoke("run", &path, &[]);
    assert!(
        output.status.success(),
        "K=160 ken run must return Ok: status={:?} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout, b"stack worker reached main\n",
        "ken run must still drive its actual main"
    );
}

/// MEASURED: the same proof at K=640 still checks through the release CLI.
/// CLAIMED: installing the worker does not turn a previously checking release
/// row into a refusal. THE GAP: a single fixed K cannot establish every
/// possible larger proof goal; AC-2 pins past-worker exhaustion separately.
#[cfg(not(debug_assertions))]
#[test]
fn release_goal_at_six_forty_still_checks() {
    let (_dir, path) = fixture(640, false);
    let output = invoke("check", &path, &[]);
    assert!(
        output.status.success(),
        "release K=640 ken check must still pass: status={:?} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

// Same bounded resource profile as verify_entry_abi_checked_identity.rs.
const NATIVE_RESOURCE_PROFILE: &str = "{\"runtime\":{\"invocation_epochs\":1024},\"call_events\":{\"event_generations\":2048,\"live_pending_slots\":1024},\"invocation\":{\"nodes\":100000,\"words\":100000,\"data_bytes\":1000000,\"native_int_limbs\":100000},\"persistent\":{\"nodes\":100000,\"words\":100000,\"data_bytes\":1000000,\"native_int_limbs\":100000}}";

fn build_and_run_deep_goal(depth: usize) {
    let (_dir, source) = fixture(depth, true);
    let output = tempfile::tempdir().expect("native-build output directory");
    let profile = output.path().join("profile.json");
    let artifact_dir = output.path().join("artifact");
    std::fs::write(&profile, NATIVE_RESOURCE_PROFILE).expect("write native resource profile");
    let built = invoke("native-build", &source, &[&artifact_dir, &profile]);
    assert!(
        built.status.success(),
        "K={depth} native-build must succeed: status={:?} stderr={}",
        built.status,
        String::from_utf8_lossy(&built.stderr)
    );
    let artifact = String::from_utf8(built.stdout).expect("native executable path is UTF-8");
    let executable = std::path::Path::new(artifact.trim());
    assert!(
        executable.starts_with(&artifact_dir),
        "native-build must name the built artifact inside {artifact_dir:?}: {artifact:?}"
    );
    let run = Command::new(executable)
        .output()
        .expect("run emitted native program");
    assert!(
        run.status.success(),
        "K={depth} native program must exit successfully: stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.stdout, b"stack worker reached main\n");
}

/// MEASURED: native-build compiles and runs the K=0 version of the same
/// program on a CLI child with an 8-MiB main-thread stack. CLAIMED: the
/// native-build fixture and profile are valid without the deep spine.
/// THE GAP: K=0 alone does not exercise the stack-consuming walker.
#[test]
fn shallow_goal_native_build_control() {
    build_and_run_deep_goal(0);
}

/// MEASURED: native-build compiles the K=160 dependent goal and its emitted
/// program prints the real main output. CLAIMED: native-build elaboration
/// shares the 256-MiB CLI worker instead of aborting on the 8-MiB main stack.
/// THE GAP: this is a bounded source; the separate AC-2 rows reach the cliff.
#[test]
fn deep_goal_native_build_uses_cli_worker() {
    build_and_run_deep_goal(160);
}

/// MEASURED: the CLI runs `help` under a 128-MiB virtual-address limit but
/// reports C0022 and exits 1 when that same limit prevents its 256-MiB worker
/// reservation. CLAIMED: worker-spawn failure is a coded CLI-front-end error.
/// THE GAP: this probes Linux RLIMIT_AS; other spawn failures share the same
/// `Err` arm but are not independently forced here.
#[cfg(target_os = "linux")]
#[test]
fn worker_spawn_failure_is_coded() {
    let (_dir, path) = fixture(0, false);
    let invoke_limited = |command| {
        Command::new("sh")
            .arg("-c")
            .arg("ulimit -c 0; ulimit -s 8192 || exit 77; ulimit -v 131072 || exit 78; exec \"$@\"")
            .arg("ken-native-stack-spawn-failure")
            .arg(env!("CARGO_BIN_EXE_ken"))
            .arg(command)
            .arg(&path)
            .env_remove("RUST_MIN_STACK")
            .env_remove(FAULT_MARKER)
            .output()
            .expect("spawn limited Ken CLI")
    };
    let help = invoke_limited("help");
    assert!(
        help.status.success(),
        "the limit must allow the CLI to start: status={:?} stderr={}",
        help.status,
        String::from_utf8_lossy(&help.stderr)
    );
    let check = invoke_limited("check");
    assert_eq!(check.status.code(), Some(1), "{check:?}");
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(
        stderr.starts_with("error[C0022]: ken: cannot spawn elaboration worker: "),
        "worker-spawn failure must have its registered code: {stderr}"
    );
    assert_eq!(stderr.lines().count(), 1, "no uncoded panic: {stderr}");
}

fn nested_nat_source(depth: usize) -> String {
    let spine = (0..depth).fold(String::from("Zero"), |term, _| format!("Suc ({term})"));
    format!("const deep : Nat = {spine}\n")
}

fn nested_nat_fixture(depth: usize) -> (tempfile::TempDir, std::path::PathBuf, String) {
    let dir = tempfile::tempdir().expect("nested Nat fixture directory");
    let path = dir.path().join("deep_nat.ken");
    let source = nested_nat_source(depth);
    std::fs::write(&path, &source).expect("write nested Nat fixture");
    (dir, path, source)
}

fn check_then_format_nested_nat(depth: usize) {
    let (_dir, path, source) = nested_nat_fixture(depth);
    let checked = invoke("check", &path, &[]);
    assert!(
        checked.status.success(),
        "N={depth} ken check must accept the same source: status={:?} stderr={}",
        checked.status,
        String::from_utf8_lossy(&checked.stderr)
    );

    let formatted = invoke("fmt", Path::new("--check"), &[&path]);
    let stderr = String::from_utf8_lossy(&formatted.stderr);
    match formatted.status.code() {
        Some(0) => {}
        Some(1) => assert!(
            stderr.lines().any(|line| line.starts_with("error[C0016]:")),
            "N={depth} formatter refusal must be coded C0016: {stderr}"
        ),
        _ => panic!(
            "N={depth} fmt must return Ok or coded C0016, not an abort: status={:?} stderr={stderr}",
            formatted.status
        ),
    }
    assert_eq!(
        std::fs::read_to_string(&path).expect("re-read nested fixture"),
        source,
        "fmt --check must never rewrite the input"
    );
}

/// MEASURED: a shorter N=200 spine parses and formats under the same 8-MiB
/// main-thread limit. CLAIMED: the Ken fixture is well formed and the format
/// path can return a coded result even without the newly covered worker.
/// THE GAP: this control cannot detect the N=400 stack cliff.
#[test]
fn shallower_nested_nat_format_control() {
    check_then_format_nested_nat(200);
}

/// MEASURED: N=400 checks, then fmt --check returns Ok or C0016 on an
/// 8-MiB-main-thread child. CLAIMED: this source stays accepted by both.
/// THE GAP: nested `(` no longer costs parser stack, so this row no longer
/// shows that fmt runs on the worker; the N=600 and million-deep record rows
/// do.
#[test]
fn deep_nested_nat_format_uses_cli_worker() {
    check_then_format_nested_nat(400);
}

/// MEASURED: the same nesting form at N=4000 still checks successfully.
/// CLAIMED: moving fmt onto the worker leaves check's earlier successful
/// deeper row intact. THE GAP: this does not bound the format algorithm's
/// time or establish its behavior at N=4000.
#[test]
fn deeper_nested_nat_still_checks() {
    let (_dir, path, _) = nested_nat_fixture(4000);
    let checked = invoke("check", &path, &[]);
    assert!(
        checked.status.success(),
        "N=4000 ken check must still pass: status={:?} stderr={}",
        checked.status,
        String::from_utf8_lossy(&checked.stderr)
    );
}

/// A record literal nested `depth` levels, built linearly rather than by
/// cloning each prefix. The parser needs no native stack for it. The first
/// walk over the parsed tree, and the one that overflows, is module
/// expansion's clone of the declaration (`qualify_decl_name`) for `check`,
/// `run`, `native-build` and `repl`, and span collection for `fmt`. Both
/// recurse once per record, before resolution, so these rows keep their
/// overflow whether or not the resolver recurses.
#[cfg(unix)]
fn nested_record_source(depth: usize) -> String {
    let mut source = String::with_capacity(8 * depth + 32);
    source.push_str("const deep : Nat = ");
    source.push_str(&"{ a = ".repeat(depth));
    source.push_str("Zero");
    source.push_str(&" }".repeat(depth));
    source.push_str("\n\n"); // The blank line terminates the REPL declaration.
    source
}

// This 8-MB source exceeds the production worker's stack in the first walk
// over its tree.
#[cfg(unix)]
fn million_nested_record() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("deep parser fixture directory");
    let path = dir.path().join("deep_record.ken");
    std::fs::write(&path, nested_record_source(1_000_000)).expect("write deep parser fixture");
    (dir, path)
}

/// Promise class: normative compatibility vector for an implementation limit.
/// MEASURED: grouping nested 65,536 deep checks. CLAIMED: the parser's bound
/// is inclusive, so it refuses nothing the recursive parser accepted on this
/// worker (58,140 levels in release). THE GAP: the E0001 past the bound has
/// its own row in ken-elaborator's `lang_parser_nested_expr_stack_depth`.
#[test]
fn grouping_at_the_parser_bound_still_checks() {
    let dir = tempfile::tempdir().expect("grouping fixture directory");
    let path = dir.path().join("deep_grouping.ken");
    let depth = ken_elaborator::parser::MAX_EXPR_PAREN_DEPTH;
    let (open, close) = ("(".repeat(depth), ")".repeat(depth));
    std::fs::write(&path, format!("const deep : Nat = {open}Zero{close}\n"))
        .expect("write grouping fixture");
    let checked = invoke("check", &path, &[]);
    assert_eq!(checked.status.code(), Some(0), "{checked:?}");
}

#[cfg(unix)]
fn assert_c0023(output: &Output, context: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{context}: worker overflow must be coded, status={:?} stderr={stderr}",
        output.status
    );
    let lines: Vec<_> = stderr.lines().collect();
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("error[C0023]: "))
            .count(),
        1,
        "{context}: exactly one C0023 diagnostic: {stderr}"
    );
    assert_eq!(
        lines.last().copied(),
        Some("error[C0023]: ken: the elaboration worker exhausted its native stack"),
        "{context}: coded refusal must be last: {stderr}"
    );
}

/// MEASURED: a million-deep record on check exits 1 with exactly one final
/// C0023 line and no stdout. CLAIMED: Unix parent reports an overflow past
/// the production 256-MiB stack instead of aborting. THE GAP: other
/// subcommands have their own rows; this says nothing about OOM.
#[cfg(unix)]
#[test]
fn million_record_check_reports_worker_overflow() {
    let (_dir, path) = million_nested_record();
    let output = invoke("check", &path, &[]);
    assert_c0023(&output, "N=1M check");
    assert!(output.stdout.is_empty(), "check must not write stdout");
}

/// MEASURED: the same overflow under run is coded and has no stdout.
/// CLAIMED: the process boundary encloses run before program execution.
/// THE GAP: this case never reaches interpretation; the K=160 run control does.
#[cfg(unix)]
#[test]
fn million_record_run_reports_worker_overflow() {
    let (_dir, path) = million_nested_record();
    let output = invoke("run", &path, &[]);
    assert_c0023(&output, "N=1M run");
    assert!(output.stdout.is_empty(), "run must not execute a program");
}

/// MEASURED: native-build reports one final C0023 rather than an abort.
/// CLAIMED: the child encloses native-build's front end and worker.
/// THE GAP: successful artifact emission is pinned separately at K=160.
#[cfg(unix)]
#[test]
fn million_record_native_build_reports_worker_overflow() {
    let (_dir, path) = million_nested_record();
    let output_dir = tempfile::tempdir().expect("native output directory");
    let artifact_dir = output_dir.path().join("artifact");
    let profile = output_dir.path().join("profile.json");
    std::fs::write(&profile, NATIVE_RESOURCE_PROFILE).expect("write native profile");
    let output = invoke("native-build", &path, &[&artifact_dir, &profile]);
    assert_c0023(&output, "N=1M native-build");
    assert!(
        output.stdout.is_empty(),
        "no native artifact path on failure"
    );
}

/// MEASURED: fmt --check on a million-deep record gives one final C0023 on a
/// 32-MiB debug worker. CLAIMED: the formatter's recursive span collection runs
/// inside the same child. The other commands' rows overflow the full 256 MiB;
/// this one cannot. When Ken's libraries are optimized, as in CI, the span
/// collection of this source fits in 256 MiB and the layout after it takes
/// minutes, and a source deep enough to overflow needs more than 6 GB.
/// THE GAP: the N=400 C0016 control separately checks the non-overflow path,
/// and a release build has no such row, because it cannot lower the stack.
#[cfg(all(unix, debug_assertions))]
#[test]
fn million_record_fmt_reports_worker_overflow() {
    let (_dir, path) = million_nested_record();
    let output = lowered_stack("fmt", Path::new("--check"), &[&path], 32 * 1024);
    assert_c0023(&output, "32-MiB worker, N=1M fmt --check");
    assert!(
        output.stdout.is_empty(),
        "fmt --check must not write stdout"
    );
}

/// MEASURED: a million-deep declaration fed as REPL stdin yields one final
/// C0023. CLAIMED: the REPL elaborates inside the child, even though the REPL may
/// print its banner. THE GAP: the output check deliberately excludes stdout.
#[cfg(unix)]
#[test]
fn million_record_repl_reports_worker_overflow() {
    let (_dir, path) = million_nested_record();
    let stdin = std::fs::File::open(&path).expect("open REPL source");
    let output = ken_child_command()
        .arg("repl")
        .stdin(stdin)
        .output()
        .expect("run REPL with deep source on stdin");
    assert_c0023(&output, "N=1M repl");
}

#[cfg(all(unix, debug_assertions))]
fn lowered_stack(command: &str, path: &Path, extra: &[&Path], kib: usize) -> Output {
    ken_child_command()
        .arg(command)
        .arg(path)
        .args(extra)
        .env("KEN_CLI_DEBUG_WORKER_STACK_KIB", kib.to_string())
        .output()
        .expect("spawn Ken CLI with stated debug worker stack")
}

/// The depths at which the rows below overflow a worker of the named size.
/// Measured with lldb on the worker child: r1 for check, run and
/// native-build, and a literal Cons list for check, all overflow in name
/// resolution's `modules::rewrite_rtype`, which recurses once per nested
/// argument, before elaboration starts. CI compiles Ken's libraries at level
/// 2 and local builds at level 0, where frames are about six times larger, so
/// each constant is about twice the level 2 threshold:
///
/// | Worker | Level 0 passes, overflows | Level 2 passes, overflows |
/// |---|---|---|
/// | 4 MiB | 400, 425 | 2,550, 2,700 |
/// | 8 MiB | 850, 900 | 5,100, 5,400 |
///
/// The overflow then survives a smaller frame. A walk that iterates removes
/// it, and then the rows fail on exit 0.
///
/// Until LANG-CONVOY-PLANNER-SIBLING-REFUSALS these sources overflowed in the
/// elaborator's `refresh_embedded_elim_evidence`, from K=76 on 4 MiB and K=163
/// on 8 MiB. Their outermost match now keeps its index and does not enter that
/// walk, so no row here reaches an overflow inside elaboration.
#[cfg(all(unix, debug_assertions))]
const FOUR_MIB_OVERFLOW_K: usize = 5_760;
#[cfg(all(unix, debug_assertions))]
const EIGHT_MIB_OVERFLOW_K: usize = 11_520;

/// MEASURED: an 8192-KiB debug worker refuses r1 at `EIGHT_MIB_OVERFLOW_K`
/// for check, run and native-build with C0023, each overflow in
/// `modules::rewrite_rtype`. CLAIMED: the child encloses that name-resolution
/// walk on all three paths. THE GAP: the tree walks and the halved stack have
/// separate rows below; the depth is measured, not derived.
#[cfg(all(unix, debug_assertions))]
#[test]
fn debug_eight_mib_r1_overflow_through_three_commands() {
    for command in ["check", "run", "native-build"] {
        let with_main = command == "run" || command == "native-build";
        let (_dir, path) = fixture(EIGHT_MIB_OVERFLOW_K, with_main);
        let output_dir = tempfile::tempdir().expect("native output directory");
        let artifact_dir = output_dir.path().join("artifact");
        let profile = output_dir.path().join("profile.json");
        std::fs::write(&profile, NATIVE_RESOURCE_PROFILE).expect("write native profile");
        let output = if command == "native-build" {
            lowered_stack(command, &path, &[&artifact_dir, &profile], 8192)
        } else {
            lowered_stack(command, &path, &[], 8192)
        };
        let context = format!("8-MiB worker, K={EIGHT_MIB_OVERFLOW_K} {command}");
        assert_c0023(&output, &context);
        assert!(output.stdout.is_empty(), "{command}: no successful output");
    }
}

fn literal_cons_goal_source(depth: usize) -> String {
    let mut list = String::from("Nil Nat");
    for _ in 0..depth {
        list = format!("Cons Nat Zero ({list})");
    }
    let original = r1_program(0, false);
    let build_call = "build (Zero) (Nil Nat)";
    assert_eq!(original.matches(build_call).count(), 2, "both goal sides");
    original.replace(build_call, &list)
}

/// MEASURED: an 8192-KiB debug worker reports C0023 on a literal Cons list
/// `EIGHT_MIB_OVERFLOW_K` deep, overflowing the same walk as r1. CLAIMED: the
/// name-resolution walk is reached by a different deep source form than r1.
/// THE GAP: lldb on the worker child identifies the site; this status row
/// alone does not identify the Rust stack frame.
#[cfg(all(unix, debug_assertions))]
#[test]
fn debug_eight_mib_literal_cons_overflows() {
    let dir = tempfile::tempdir().expect("literal list fixture directory");
    let path = dir.path().join("deep_list.ken");
    let source = literal_cons_goal_source(EIGHT_MIB_OVERFLOW_K);
    std::fs::write(&path, source).expect("write literal goal");
    let output = lowered_stack("check", &path, &[], 8192);
    let context = format!("8-MiB worker, literal Cons K={EIGHT_MIB_OVERFLOW_K}");
    assert_c0023(&output, &context);
    assert!(output.stdout.is_empty());
}

/// MEASURED: a 4096-KiB debug worker reports C0023 on r1 at
/// `FOUR_MIB_OVERFLOW_K`, in the same walk as the 8192-KiB rows; at K=400
/// check succeeds. CLAIMED: halving the stated stack still ends in one coded
/// refusal. THE GAP: name resolution overflows first, so this source reaches
/// no elaborator or kernel walker at 4 MiB; the exit code alone does not name
/// the site.
#[cfg(all(unix, debug_assertions))]
#[test]
fn debug_four_mib_worker_overflow_is_coded() {
    let (_dir, path) = fixture(FOUR_MIB_OVERFLOW_K, false);
    let output = lowered_stack("check", &path, &[], 4096);
    let context = format!("4-MiB worker, r1 K={FOUR_MIB_OVERFLOW_K}");
    assert_c0023(&output, &context);
}

/// MEASURED: check and fmt --check both C0023 on a record nested 240,000 deep
/// with an 8192-KiB debug worker. At level 0 check handles 1,000 levels, not
/// 1,100, and fmt handles 17,000, not 18,000. At level 2 the limits are 6,600
/// to 7,200 and 102,000 to 108,000. CLAIMED: both walks over the parsed tree
/// are contained by the child.
/// THE GAP: N=400 fmt C0016 ensures this is not a blanket refusal.
#[cfg(all(unix, debug_assertions))]
#[test]
fn debug_eight_mib_tree_walks_overflow_for_check_and_fmt() {
    let dir = tempfile::tempdir().expect("deep parser fixture directory");
    let path = dir.path().join("deep_record.ken");
    std::fs::write(&path, nested_record_source(240_000)).expect("write deep parser fixture");
    for (command, first, extra) in [
        ("check", path.as_path(), Vec::new()),
        ("fmt", Path::new("--check"), vec![path.as_path()]),
    ] {
        let output = lowered_stack(command, first, &extra, 8192);
        assert_c0023(&output, &format!("8-MiB worker, N=240,000 {command}"));
    }
}

/// MEASURED: the huge debug-only stack request clamps to 256 MiB and r1
/// K=160 still checks. CLAIMED: the knob cannot enlarge the production
/// bound; the result alone cannot measure the actual allocation. THE GAP:
/// ordinary K=160 also checks, so a detector mutation should target a B row.
#[cfg(all(unix, debug_assertions))]
#[test]
fn debug_worker_stack_knob_clamps_without_refusing() {
    let (_dir, path) = fixture(160, false);
    let output = lowered_stack("check", &path, &[], 1_048_576);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stdout.is_empty());
}

#[cfg(target_os = "linux")]
fn externally_signal_worker(signal: &str) -> Output {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let mut parent = ken_child_command()
        .arg("repl")
        .stdin(Stdio::piped()) // Hold stdin open until the child is signalled.
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start held-open REPL parent");
    let parent_pid = parent.id();
    let children = format!("/proc/{parent_pid}/task/{parent_pid}/children");
    let deadline = Instant::now() + Duration::from_secs(15);
    let worker_pid = loop {
        if let Ok(text) = std::fs::read_to_string(&children) {
            if let Some(pid) = text.split_whitespace().next() {
                break pid.parse::<u32>().expect("child pid");
            }
        }
        assert!(
            Instant::now() < deadline,
            "REPL child never appeared for {parent_pid}"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    // The worker may still be in ld.so when it first appears. Signal it only
    // once it blocks in its own stdin read, so SIGKILL lands past the loader;
    // the ABRT row waits the same way (CI-TEST-KILL-AFTER-LOADER).
    process_blocked::wait_until_blocked(worker_pid, process_blocked::Blocked::ReadStdin);
    let killed = Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(worker_pid.to_string())
        .status()
        .expect("signal the REPL child from outside");
    assert!(killed.success(), "kill -{signal} {worker_pid} failed");
    drop(parent.stdin.take());
    parent
        .wait_with_output()
        .expect("wait for REPL parent after child signal")
}

/// MEASURED: external SIGABRT of the child causes the parent itself to die
/// by signal 6, without C0023. CLAIMED: SIGABRT alone is not mislabelled as
/// a native-stack overflow. THE GAP: this does not cover allocation aborts.
#[cfg(target_os = "linux")]
#[test]
fn external_abort_does_not_claim_worker_stack_overflow() {
    let output = externally_signal_worker("ABRT");
    assert_eq!(output.status.signal(), Some(6), "{output:?}");
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("C0023"),
        "{output:?}"
    );
}

/// MEASURED: external SIGKILL of the child is re-raised by the parent as
/// signal 9. CLAIMED: the Unix child boundary preserves unclassified deaths.
/// THE GAP: the ABRT discriminator separately tests the fault-record gate.
#[cfg(target_os = "linux")]
#[test]
fn external_kill_propagates_signal() {
    let output = externally_signal_worker("KILL");
    assert_eq!(output.status.signal(), Some(9), "{output:?}");
}

/// MEASURED: a caller-set invalid marker cannot turn a million-deep check
/// into the old uncoded rc134 abort; it returns one final C0023, no stdout.
/// CLAIMED: the child role is not inferred from mere marker presence.
/// THE GAP: valid-but-foreign and parent-claimed markers need separate rows.
#[cfg(unix)]
#[test]
fn invalid_inherited_worker_marker_still_reports_overflow() {
    let (_dir, path) = million_nested_record();
    let output = ken_child_command()
        .arg("check")
        .arg(&path)
        .env(FAULT_MARKER, "invalid")
        .output()
        .expect("check with inherited invalid marker");
    assert_c0023(&output, "N=1M check, invalid inherited marker");
    assert!(
        output.stdout.is_empty(),
        "invalid marker must not leak stdout"
    );
}

/// MEASURED: the old four-field marker is malformed and returns C0023
/// without writing a fault byte to stdout. CLAIMED: the revised parser does
/// not treat a legacy or foreign marker as child authority. THE GAP: a
/// well-formed foreign seven-field marker needs an independent row.
#[cfg(unix)]
#[test]
fn foreign_parent_worker_marker_still_reports_overflow() {
    let (_dir, path) = million_nested_record();
    let foreign_pid = if std::process::id() == 1 { 2 } else { 1 };
    let output = ken_child_command()
        .arg("check")
        .arg(&path)
        .env(FAULT_MARKER, format!("1:{foreign_pid}:0:0"))
        .output()
        .expect("check with foreign parent and fd 1");
    assert_c0023(&output, "N=1M check, foreign parent and fd 1");
    assert!(
        output.stdout.is_empty(),
        "fault byte must never reach stdout"
    );
}

/// MEASURED: a seven-field marker naming no held pipes and a foreign pid
/// starts a fresh supervised parent and ends in C0023 with empty stdout.
/// CLAIMED: marker shape and pid alone do not grant child authority.
/// THE GAP: P0 separately checks real held pipes after the parent dies.
#[cfg(unix)]
#[test]
fn well_formed_foreign_marker_without_pipes_reports_overflow() {
    let (_dir, path) = million_nested_record();
    let foreign_pid = if std::process::id() == 1 { 2 } else { 1 };
    let output = ken_child_command()
        .arg("check")
        .arg(&path)
        .env(FAULT_MARKER, format!("1:{foreign_pid}:0:0:2:0:0"))
        .output()
        .expect("check with foreign seven-field marker");
    assert_c0023(&output, "N=1M check, well-formed foreign marker");
    assert!(
        output.stdout.is_empty(),
        "foreign marker must not write stdout"
    );
}

/// MEASURED: a marker claiming the actual parent but an fd 1 pipe with the
/// wrong dev/ino fails before parsing with one C0022 and zero stdout bytes.
/// CLAIMED: a parent-claimed broken channel is rejected rather than running
/// unsupervised. THE GAP: no test can prove a deliberate full forgery absent.
#[cfg(unix)]
#[test]
fn parent_claimed_wrong_pipe_identity_is_coded() {
    let (_dir, path) = million_nested_record();
    let marker = format!("1:{}:0:0:2:0:0", std::process::id());
    let output = ken_child_command()
        .arg("check")
        .arg(&path)
        .env(FAULT_MARKER, marker)
        .output()
        .expect("check with parent-claimed wrong pipe identity");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        output.stdout.is_empty(),
        "protocol fault must not write stdout"
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).as_ref(),
        "error[C0022]: ken: cannot spawn elaboration worker: the worker marker names no pipe from this process's parent\n",
        "protocol fault must be one registered diagnostic"
    );
}

/// MEASURED: a five-field marker claiming the actual parent yields exit 1,
/// empty stdout, and exactly C0022 on the bounded check fixture.
/// CLAIMED: an actual-parent claim with a rejected field count must not
/// fall through to a fresh supervised check. THE GAP: this row covers one
/// malformed count; the legacy seven-field claim has its own row.
#[cfg(unix)]
#[test]
fn parent_claimed_malformed_marker_is_coded() {
    let (_dir, path, _) = nested_nat_fixture(400);
    let marker = format!("1:{}:0:0:2", std::process::id());
    let output = ken_child_command()
        .arg("check")
        .arg(&path)
        .env(FAULT_MARKER, marker)
        .output()
        .expect("check with parent-claimed malformed marker");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        output.stdout.is_empty(),
        "protocol fault must not write stdout"
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).as_ref(),
        "error[C0022]: ken: cannot spawn elaboration worker: the worker marker names no pipe from this process's parent\n",
        "malformed parent claim must be one registered diagnostic"
    );
}

/// MEASURED: N=400 still checks after an invalid inherited marker is
/// discarded. CLAIMED: malformed env cannot cause a blanket C0022 refusal;
/// normal shallow checks still run in the authenticated child. THE GAP:
/// this one source is not a substitute for the million-deep error row.
#[cfg(unix)]
#[test]
fn invalid_inherited_worker_marker_preserves_check_control() {
    let (_dir, path, _) = nested_nat_fixture(400);
    let output = ken_child_command()
        .arg("check")
        .arg(&path)
        .env(FAULT_MARKER, "invalid")
        .output()
        .expect("check bounded source with invalid inherited marker");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stdout.is_empty(), "check must not run a program");
}
