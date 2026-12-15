//! Spec 36 §2.4 and 42 §3: a performing call whose checked tree is injected
//! into main's HostIO coproduct lowers to one native execution that agrees
//! with the reference interpreter.
//! Promise class: durable invariant. MEASURED: s23 (an IO-typed proc recursing
//! on Nat, bound by a let in main) and its HostIO-typed twin cnth each write
//! p then b, with native stdout byte-equal to `ken run` stdout and both exit 0.
//! s21, the same program recursing on Rose, is the control. CLAIMED: a neutral
//! operation under the checked effect-injection wrappers is runtime-selected
//! and dispatched by the runtime coproduct eliminator. THE GAP: these three
//! fixed programs do not cover every injected effect family or recursion
//! shape.
//!
//! RT-NATIVE-NAT-RECURSION-LEAF-FAMILY-EMISSION adds the Clock and Entropy
//! leaves of the same s23 shape, at `cntn Zero` and `cntn (Suc Zero)`.
//! Promise class: durable invariant. MEASURED: each writes b, with native
//! stdout byte-equal to `ken run` stdout and both exit 0. CLAIMED: a carried
//! source Match case the planner eliminated has its planned joins dispositioned
//! as statically unselected, so the generated function closes. THE GAP: the
//! rows witness the eliminated InL arm of main's coproduct dispatch, not every
//! carried match with an eliminated case.

use std::path::Path;
use std::process::{Command, Output};

const HEADER: &str = r#"program capabilities FS APartial
import Capability.Console.Text (print_line, write)
import Capability.Process.Exit (host_bind, host_console, host_program, host_pure)
proc action (x : Unit) : HostIO APartial Unit visits [Console] =
  host_bind APartial (Result IOError Unit) Unit
    (host_console APartial (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode "a")))
    (\_. host_pure APartial Unit MkUnit)
fn quiet (x : Unit) : HostIO APartial Unit = host_pure APartial Unit MkUnit
data Box = MkBox (Unit ->[Console] HostIO APartial Unit)
data PBox = MkPBox (Unit -> HostIO APartial Unit)
data Flag = On | Off
record Slot { bx : Box }
def Callback = Unit ->[Console] HostIO APartial Unit
data Bag (a : Type) : Type where { Empty : Bag a ; One : a -> Bag a ; Join : Bag a -> Bag a -> Bag a }
data Rose = Leaf | Node (Bag Rose)
"#;
const MAIN: &str = "proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)\n  : HostIO APartial ExitCode visits [Console] =\n";
const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64},"persistent":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64}}"#;

fn invoke(command: &str, input: &Path, extra: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg(command)
        .arg(input)
        .args(extra)
        .output()
        .expect("invoke the Ken CLI")
}

fn assert_native_matches_run(name: &str, source: &str) {
    assert_native_matches_run_bytes(name, source, b"p\nb\n");
}

fn assert_native_matches_run_bytes(name: &str, source: &str, reference: &[u8]) {
    // Isolated sources find their catalog root by ancestor discovery, so the
    // fixture lives under this checkout's target directory.
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&scratch).expect("create fixture scratch directory");
    let dir = tempfile::tempdir_in(&scratch).expect("isolated native fixture");
    let source_path = dir.path().join("program.ken");
    std::fs::write(&source_path, source).expect("write Ken fixture");
    let run = invoke("run", &source_path, &[]);
    assert_eq!(
        run.status.code(),
        Some(0),
        "{name}: ken run rejected: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.stdout, reference, "{name}: reference bytes");

    let artifact = dir.path().join("artifact");
    let profile = dir.path().join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).expect("write native profile");
    let build = invoke("native-build", &source_path, &[&artifact, &profile]);
    assert_eq!(
        build.status.code(),
        Some(0),
        "{name}: native-build rejected: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let executable = String::from_utf8(build.stdout).expect("native artifact path");
    let executed = Command::new(executable.trim())
        .output()
        .expect("run the native artifact");
    assert_eq!(
        executed.status.code(),
        run.status.code(),
        "{name}: native exit: {}",
        String::from_utf8_lossy(&executed.stderr)
    );
    assert_eq!(executed.stdout, run.stdout, "{name}: native stdout must equal ken run stdout");
    assert_eq!(executed.stderr, run.stderr, "{name}: native stderr must equal ken run stderr");
}

#[test]
fn nat_recursive_io_call_injected_into_main_matches_interpreter() {
    let source = format!(
        "{HEADER}proc cntn (n : Nat) : Unit visits [Console] = match n {{\n\
         Zero ↦ let p = print_line \"p\" in MkUnit ;\n\
         Suc m ↦ cntn m }}\n{MAIN}\
         let u = cntn (Suc Zero) in host_program APartial (print_line \"b\")\n"
    );
    assert_native_matches_run("s23 Nat IO", &source);
}

#[test]
fn nat_recursive_hostio_call_matches_interpreter() {
    let source = format!(
        "{HEADER}proc cnth (n : Nat) : HostIO APartial Unit visits [Console] = match n {{\n\
         Zero ↦ let p = host_console APartial Unit (print_line \"p\") in \
         host_pure APartial Unit MkUnit ;\n\
         Suc m ↦ cnth m }}\n{MAIN}\
         let u = cnth (Suc Zero) in host_program APartial (print_line \"b\")\n"
    );
    assert_native_matches_run("cnth Nat HostIO", &source);
}

#[test]
fn rose_recursive_control_matches_interpreter() {
    let source = format!(
        "{HEADER}proc cnt (r : Rose) : Unit visits [Console] = match r {{\n\
         Leaf ↦ let p = print_line \"p\" in MkUnit ;\n\
         Node b ↦ match b {{ Empty ↦ MkUnit ; One x ↦ cnt x ; Join xs ys ↦ MkUnit }} }}\n\
         {MAIN}let u = cnt (Node (One Rose Leaf)) in \
         host_program APartial (print_line \"b\")\n"
    );
    assert_native_matches_run("s21 Rose", &source);
}

/// The s23 shape with a non-Console leaf perform in place of `print_line`.
fn leaf_family_source(import: &str, family: &str, perform: &str, argument: &str) -> String {
    format!(
        "program capabilities FS APartial\n\
         import Capability.Console.Text (print_line)\n\
         import Capability.Process.Exit (host_program)\n\
         import {import}\n\
         proc cntn (n : Nat) : Unit visits [{family}] = match n {{\n\
         Zero ↦ let p = {perform} in MkUnit ;\n\
         Suc m ↦ cntn m }}\n\
         proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)\n\
         \x20 : HostIO APartial ExitCode visits [Console, Clock, Entropy] =\n\
         \x20 let u = cntn {argument} in host_program APartial (print_line \"b\")\n"
    )
}

#[test]
fn nat_recursive_clock_leaf_matches_interpreter() {
    for argument in ["Zero", "(Suc Zero)"] {
        let source = leaf_family_source(
            "Capability.Time.WallClock (wall_now)",
            "Clock",
            "wall_now",
            argument,
        );
        assert_native_matches_run_bytes(&format!("Clock cntn {argument}"), &source, b"b\n");
    }
}

#[test]
fn nat_recursive_entropy_leaf_matches_interpreter() {
    for argument in ["Zero", "(Suc Zero)"] {
        let source = leaf_family_source(
            "Capability.System.Entropy (random_bytes)",
            "Entropy",
            "random_bytes 3",
            argument,
        );
        assert_native_matches_run_bytes(&format!("Entropy cntn {argument}"), &source, b"b\n");
    }
}
