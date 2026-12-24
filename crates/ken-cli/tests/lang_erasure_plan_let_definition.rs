//! LANG-ERASURE-PLAN-LET-DEFINITION: a type after a `let` may write out the
//! bound value where another uses its name.
//!
//! The kernel types a `let` body knowing the value. The erasure plan entered
//! the same body with the type only, so its own typing failed on a program
//! that `ken check` accepts: `ken run` panicked, and the native build refused
//! with E0065.
//!
//! Promise class, every row: durable invariant.
//!
//! MEASURED: the exit status of `ken run`, and of the native program, for one
//! argument of length 1 and one of length 3.
//! CLAIMED: writing the value and using the name give the same answer in both
//! lanes. Each program is run in both spellings.
//! THE GAP: the function-valued recursion is run by the interpreter only. Its
//! native build is refused for another reason (N0003), which no row pins.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// `work length` is the exit status.
const MAIN: &str = r#"
proc main (input : ProcessInput) (caps : ProgramCaps APartial) : HostIO APartial ExitCode visits [FS] =
  match input { MkProcessInput arguments _ _ ↦ match arguments {
    Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 9);
    Cons first _ ↦
      host_pure APartial ExitCode (ExitCode.Failure (int_to_uint8_raw (work (bytes_length first)))) } }
"#;

const HEAD: &str = r#"program capabilities FS APartial

import Capability.Process.Exit (host_pure)
"#;

/// No recursion: `INDEX` is written where the type of `t` says `n`.
const STRAIGHT: &str = r#"
data Tagged : Int → Type where { MkT : (n : Int) → Tagged n }
data Over : (n : Int) → Tagged n → Type where { MkO : (n : Int) → (t : Tagged n) → Over n t }

fn total (n : Int) (t : Tagged n) (o : Over n t) : Int = n
fn work (z : Int) : Int =
  let n : Int = add_int 20 z in
  let t : Tagged n = MkT n in total INDEX t (MkO n t)
"#;

/// The families of the two recursive programs, which run `go` twice for
/// length 1 and three times for any other length.
const FAMILIES: &str = r#"
data Tagged : Int → Type where { MkT : (n : Int) → Int → Tagged n; MkU : (n : Int) → Tagged n }
data Over : (n : Int) → Tagged n → Type where { MkO : (n : Int) → (t : Tagged n) → Int → Over n t }

fn build (d : Nat) (n : Int) : Tagged n = match d { Zero ↦ MkT n 3; Suc m ↦ build m n }
fn over (d : Nat) (n : Int) (t : Tagged n) : Over n t =
  match d { Zero ↦ MkO n t 6; Suc m ↦ over m n t }
fn show (n : Int) (t : Tagged n) : Int = match t { MkT m k ↦ add_int m k; MkU m ↦ m }
fn total (n : Int) (t : Tagged n) (o : Over n t) : Int =
  match o { MkO m u k ↦ add_int k (show m u) }
fn depth (z : Int) : Nat = match eq_int z 1 { True ↦ Suc Zero; False ↦ Suc (Suc Zero) }
fn work (z : Int) : Int = go (depth z) z (build (depth z) z) (over (depth z) z (build (depth z) z))
"#;

/// A recursive function whose dependent arguments are parameters.
const PARAMETERS: &str = r#"
fn go (d : Nat) (n : Int) (t : Tagged n) (o : Over n t) : Int =
  match d {
    Zero ↦ total n t o;
    Suc m ↦
      let k : Int = (div_int 20 (add_int n 1)) in
      let u : Tagged k = build m k in add_int k (go m INDEX u (over m k u)) }
"#;

/// The same recursion returning a function of the dependent arguments.
const FUNCTION_RESULT: &str = r#"
fn go (d : Nat) : (n : Int) → (t : Tagged n) → Over n t → Int =
  match d {
    Zero ↦ λn. λt. λo. total n t o;
    Suc m ↦ λn. λt. λo.
      let k : Int = (div_int 20 (add_int n 1)) in
      let u : Tagged k = build m k in add_int k (go m INDEX u (over m k u)) }
"#;

struct Row {
    root: tempfile::TempDir,
}

impl Row {
    fn new(parts: &[&str], index: &str) -> Self {
        let program = parts.concat();
        assert_eq!(program.matches("INDEX").count(), 1);
        let source = format!("{HEAD}{}{MAIN}", program.replace("INDEX", index));
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| root.path().join(name);
        fs::write(path("main.ken"), source).unwrap();
        fs::write(path("profile.json"), PROFILE).unwrap();
        // Imports are found in catalog/packages beside an ancestor of the source.
        let packages = path("catalog/packages");
        fs::create_dir(packages.parent().unwrap()).unwrap();
        fs::create_dir(path("build")).unwrap();
        std::os::unix::fs::symlink(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages"),
            packages,
        )
        .unwrap();
        Self { root }
    }

    fn ken(&self, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .args(args)
            .current_dir(self.root.path())
            .env_remove("RUST_MIN_STACK")
            .output()
            .unwrap()
    }

    fn interprets(&self, statuses: [i32; 2]) {
        for (argument, status) in ["a", "abc"].into_iter().zip(statuses) {
            let run = self.ken(&["run", "main.ken", "--", argument]);
            assert_eq!(run.status.code(), Some(status), "{run:?}");
        }
    }

    fn builds(&self) -> PathBuf {
        let built = self.ken(&["native-build", "main.ken", "build", "profile.json"]);
        assert_eq!(built.status.code(), Some(0), "{built:?}");
        self.root.path().join(String::from_utf8(built.stdout).unwrap().trim())
    }

    fn agrees(&self, statuses: [i32; 2]) {
        self.interprets(statuses);
        let program = self.builds();
        for (argument, status) in ["a", "abc"].into_iter().zip(statuses) {
            let run = Command::new(&program).arg(argument).output().unwrap();
            assert_eq!(run.status.code(), Some(status), "{run:?}");
        }
    }
}

#[test]
fn a_type_that_writes_out_the_bound_value_agrees() {
    Row::new(&[STRAIGHT], "(add_int 20 z)").agrees([21, 23]);
}

#[test]
fn the_same_type_that_uses_the_name_agrees() {
    Row::new(&[STRAIGHT], "n").agrees([21, 23]);
}

#[test]
fn a_recursive_call_that_writes_out_the_bound_value_agrees() {
    Row::new(&[FAMILIES, PARAMETERS], "(div_int 20 (add_int n 1))").agrees([29, 20]);
}

#[test]
fn the_same_call_that_uses_the_name_agrees() {
    Row::new(&[FAMILIES, PARAMETERS], "k").agrees([29, 20]);
}

#[test]
fn a_recursion_returning_a_function_runs_with_the_value_written_out() {
    Row::new(&[FAMILIES, FUNCTION_RESULT], "(div_int 20 (add_int n 1))").interprets([29, 20]);
}

#[test]
fn the_same_recursion_runs_with_the_name() {
    Row::new(&[FAMILIES, FUNCTION_RESULT], "k").interprets([29, 20]);
}
