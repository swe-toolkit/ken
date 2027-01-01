//! RT-NATIVE-WRAPPED-EFFECT-KEEPS-ITS-NUMBER: a pending effect that an outer
//! bind wraps again reaches its reader under the number that reader knows.
//!
//! **MEASURED:** exit status, stdout and stderr of both lanes, for programs that
//! perform an effect, open a bracket, and perform another effect after it.
//! **CLAIMED:** where the reader's plan lists the effect by its producer, the
//! relay that wraps it leaves the record as it is. **GAP:** no program here is
//! refused by the planner's own errors for a copy that two readers know
//! differently; none is known.
//!
//! **Promise class:** durable invariants. Each output is a normative
//! compatibility vector, read off the program.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::PathBuf;
use std::process::Command;

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The program runs `body` in a buffer bracket. `BODY` is its text.
const PROGRAM: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.IO (sync)

import Capability.System.Resource
  (ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketOk,
    ResourceBracketResult,
    withBuffer,
    withResource)

const Body : Type = ResourceBodyResult Unit Unit

const Bracket : Type = ResourceBracketResult Unit Unit

const Written : Type = Result IOError Unit

const done : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

proc say (text : Bytes) : HostIO FullAccess Written visits [Console] =
  host_console FullAccess Written (write ConsoleStream.Stdout text)

proc last (text : Bytes) : HostIO FullAccess Body visits [Console] =
  host_bind FullAccess Written Body (say text) (λ_. done)

proc synced (file : Resource ResourceKind.FsHandle) : HostIO FullAccess Body visits [FS, Console] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    Body
    (sync FullAccess file)
    (λanswer. match answer { Err _ ↦ last b"not synced\n"; Ok _ ↦ last b"synced\n" })

proc body (cap : Cap FullAccess) : HostIO FullAccess Body visits [FS, Console] = BODY

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      host_bind
        FullAccess
        (Result ResourceError Bracket)
        ExitCode
        (withBuffer FullAccess Unit Unit (8 : Int) (λ_. body cap))
        (λoutcome.
          match outcome {
            Ok (ResourceBracketOk _) ↦ host_pure FullAccess ExitCode ExitCode.Success;
            Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (7 : UInt8));
            Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (8 : UInt8))
          })
  }
"#;

/// Builds the program and requires both lanes to print `output`, nothing on
/// stderr, and to succeed. Each lane starts from its own empty directory.
fn assert_prints(body: &str, output: &str) {
    // Below the checkout, where the program finds the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("isolated directory");
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::write(path("program.ken"), PROGRAM.replace("BODY", body)).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args([path("program.ken"), path("artifact"), path("profile.json")])
        .output()
        .expect("native build");
    assert!(
        built.status.success(),
        "the program does not build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    let mut interpreter = Command::new(KEN);
    interpreter.arg("run").arg(path("program.ken"));
    for (lane, mut command) in [
        ("interpreter", interpreter),
        ("native", Command::new(starter)),
    ] {
        let start = path(lane);
        std::fs::create_dir(&start).unwrap();
        let ended = command.current_dir(start).output().expect("it runs");
        assert_eq!(
            (
                ended.status.code(),
                String::from_utf8_lossy(&ended.stdout).as_ref(),
                String::from_utf8_lossy(&ended.stderr).as_ref(),
            ),
            (Some(0), output, ""),
            "{lane}"
        );
    }
}

/// Writes a line and goes on with `rest`.
fn first(rest: &str) -> String {
    format!(
        "host_bind FullAccess Written Body (say b\"first\\n\") (λanswer. match answer {{ \
         Err _ ↦ last b\"not written\\n\"; Ok _ ↦ {rest} }})"
    )
}

/// Creates `name` in a bracket, syncs it there, and goes on with `rest`.
fn created(name: &str, rest: &str) -> String {
    format!(
        "host_bind FullAccess (Result FileError Bracket) Body (withResource FullAccess Unit Unit cap \
         b\"{name}\" (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNew) synced) \
         (λ_. {rest})"
    )
}

/// Runs `inner` in a buffer bracket and goes on with `rest`.
fn buffered(inner: &str, rest: &str) -> String {
    format!(
        "host_bind FullAccess (Result ResourceError Bracket) Body (withBuffer FullAccess Unit Unit \
         (4 : Int) (λ_. {inner})) (λ_. {rest})"
    )
}

/// Runs `inner`, which is a whole body, and goes on with `rest`.
fn wrapped(inner: &str, rest: &str) -> String {
    format!("host_bind FullAccess Body Body ({inner}) (λ_. {rest})")
}

const LAST: &str = r#"last b"last\n""#;

#[test]
fn a_write_after_an_inner_bracket() {
    assert_prints(&first(&created("a.txt", LAST)), "first\nsynced\nlast\n");
}

#[test]
fn a_write_after_two_inner_brackets() {
    assert_prints(
        &first(&created("a.txt", &created("b.txt", LAST))),
        "first\nsynced\nsynced\nlast\n",
    );
}

#[test]
fn a_write_after_a_bracket_in_an_inner_bracket() {
    let inner = created("a.txt", r#"last b"inner\n""#);
    assert_prints(
        &first(&buffered(&inner, LAST)),
        "first\nsynced\ninner\nlast\n",
    );
}

#[test]
fn a_write_after_a_bracket_under_two_binds() {
    let inner = created("a.txt", r#"last b"mid\n""#);
    let once = wrapped(&inner, r#"last b"wrap\n""#);
    assert_prints(
        &first(&wrapped(&once, LAST)),
        "first\nsynced\nmid\nwrap\nlast\n",
    );
}
