//! Durable regression: recursive List Char and its List Bool control both
//! preserve the interpreter's console output through native build and run.

#![cfg(target_os = "linux")]

use std::process::Command;

const PROFILE: &str =
    include_str!("fixtures/rt_native_nested_inductive_recursion_trap/profile.json");
const PROGRAM: &str = r#"program capabilities FS APartial
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_program)
fn copy (xs : List $TYPE) : List $TYPE =
  match xs { Nil ↦ Nil $TYPE; Cons x rest ↦ Cons $TYPE x (copy rest) }
fn shown (xs : List $TYPE) : String =
  match xs { Nil ↦ "empty"; Cons _ _ ↦ "nonempty" }
const seed : List $TYPE = $SEED
proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode visits [Console] =
  host_program APartial (print_line (shown (copy seed)))
"#;

fn check_list_copy(element: &str, seed: &str) {
    // Import discovery follows source ancestors, so use the checkout's catalog.
    let tmp = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let source = tmp.path().join("program.ken");
    let profile = tmp.path().join("profile.json");
    let artifacts = tmp.path().join("artifacts");
    std::fs::write(
        &source,
        PROGRAM.replace("$TYPE", element).replace("$SEED", seed),
    )
    .unwrap();
    std::fs::write(&profile, PROFILE).unwrap();
    std::fs::create_dir(&artifacts).unwrap();

    let ken = env!("CARGO_BIN_EXE_ken");
    let interpreted = Command::new(ken).arg("run").arg(&source).output().unwrap();
    assert!(interpreted.status.success(), "{interpreted:?}");
    assert_eq!(interpreted.stdout, b"nonempty\n", "{interpreted:?}");
    assert!(interpreted.stderr.is_empty(), "{interpreted:?}");

    let built = Command::new(ken)
        .arg("native-build")
        .arg(&source)
        .arg(&artifacts)
        .arg(&profile)
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let native = Command::new(artifacts.join("ken-starter"))
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert_eq!(
        native.status.code(),
        interpreted.status.code(),
        "{native:?}"
    );
    assert_eq!(native.stdout, interpreted.stdout, "{native:?}");
    assert_eq!(native.stderr, interpreted.stderr, "{native:?}");
}

#[test]
fn recursive_list_char_matches_interpreter() {
    check_list_copy("Char", r#"string_to_list_char "ab""#);
}

#[test]
fn recursive_list_bool_matches_interpreter() {
    check_list_copy("Bool", "Cons Bool True (Cons Bool False (Nil Bool))");
}
