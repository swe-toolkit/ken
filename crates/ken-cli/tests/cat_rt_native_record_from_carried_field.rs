//! RT-NATIVE-RECURSION-OVER-A-LIST-OF-PAIRS-OF-ITSELF: a pair whose half is
//! known only at run time builds natively and holds what `ken run` holds.
//!
//! Such a half is a parameter of a recursive function, or the answer of a call
//! to one: a recursive function is compiled as a unit of its own, and a value
//! that crosses its edge is a word in the carrier.
//!
//! Durable invariant for every row. MEASURED: both lanes exit with the stated
//! code for each list of arguments. CLAIMED: each half is stored under its own
//! name and read back whole, for an integer, octets, a list, a tree and an open
//! buffer. THE GAP: exit codes only; pairs, not wider records; a function in a
//! pair, and `pair_snd` of a pair that a call returned, are refused elsewhere
//! and have no row here.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::Command;

const HEAD: &str = "program capabilities FS FullAccess, RootExecution Allow\n";

/// Exits with 3 where `answer`, a `Bool` over `arguments`, holds, or else 4.
fn on_arguments(answer: &str) -> String {
    format!(
        r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ ↦ match {answer} {{
    True ↦ host_pure FullAccess ExitCode (ExitCode.Failure (3 : UInt8));
    False ↦ host_pure FullAccess ExitCode (ExitCode.Failure (4 : UInt8))
  }} }}
"#
    )
}

/// The same over `first`, the first argument; exits with 99 without one.
fn on_first(answer: &str) -> String {
    format!(
        r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (99 : UInt8));
    Cons first _ ↦ match {answer} {{
      True ↦ host_pure FullAccess ExitCode (ExitCode.Failure (3 : UInt8));
      False ↦ host_pure FullAccess ExitCode (ExitCode.Failure (4 : UInt8))
    }} }} }}
"#
    )
}

const EXIT: &str = "\nimport Capability.Process.Exit (host_pure)\n";

/// A type that holds itself in a list of pairs, and a walk along one edge list.
const TREE: &str = r#"
data Tree = MkTree Bool (List (Pair Int Tree))

fn edge (key : Int) (update : Tree → Tree) (edges : List (Pair Int Tree)) : List (Pair Int Tree) =
  match edges {
    Nil ↦ Cons (Pair Int Tree) (mk_pair Int Tree key (update (MkTree False (Nil (Pair Int Tree))))) (Nil (Pair Int Tree));
    Cons e rest ↦ Cons (Pair Int Tree) e (edge key update rest)
  }

fn single (tree : Tree) : Bool =
  match tree { MkTree listed edges ↦ match edges { Nil ↦ listed; Cons _ _ ↦ False } }
"#;

/// An insert that recurs over the type.
const INSERT: &str = r#"
fn insert (path : List Int) (tree : Tree) : Tree =
  match tree { MkTree listed edges ↦ match path {
    Nil ↦ MkTree True edges;
    Cons key rest ↦ MkTree listed (edge key (insert rest) edges)
  } }
"#;

const EMPTY_PATH: &str = "(match eq_int (bytes_length first) (1 : Int) {
      True ↦ single (insert (Nil Int) (MkTree False (Nil (Pair Int Tree)))); False ↦ False })";

/// One turn for an argument of one octet, three turns otherwise.
const TURNS: &str = r#"
fn turns (b : Bytes) : Nat =
  match eq_int (bytes_length b) (1 : Int) { True ↦ Suc Zero; False ↦ Suc (Suc (Suc Zero)) }
"#;

/// Builds the program once and runs it in both lanes with each argument list.
#[track_caller]
fn exits(program: &[&str], rows: &[(&[&str], i32)]) {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = work.path().join("program.ken");
    std::fs::write(&source, format!("{HEAD}{}", program.concat())).unwrap();
    let ken = env!("CARGO_BIN_EXE_ken");
    let artifact = work.path().join("artifact");
    let built = Command::new(ken)
        .arg("native-build")
        .arg(&source)
        .arg(&artifact)
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/rt_native_result_join_phase/profile.json"),
        )
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    for (arguments, code) in rows {
        let mut interpreter = Command::new(ken);
        interpreter.arg("run").arg(&source).arg("--");
        let native = Command::new(artifact.join("ken-starter"));
        for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
            let output = command.args(*arguments).output().unwrap();
            assert_eq!(
                output.status.code(),
                Some(*code),
                "{lane} with {arguments:?}: {output:?}"
            );
        }
    }
}

#[test]
fn a_tree_that_grows_by_one_edge() {
    let main = on_first(
        "single (insert (Cons Int (bytes_length first) (Nil Int)) (MkTree False (Nil (Pair Int Tree))))",
    );
    exits(
        &[EXIT, TREE, INSERT, &main],
        &[(&["a"], 4), (&["bcd"], 4), (&[], 99)],
    );
}

#[test]
fn a_tree_on_an_empty_path() {
    exits(
        &[EXIT, TREE, INSERT, &on_first(EMPTY_PATH)],
        &[(&["a"], 3), (&["bcd"], 4)],
    );
}

#[test]
fn a_tree_is_searched_along_a_path_of_two_keys() {
    let find = r#"
fn listed (tree : Tree) : Bool = match tree { MkTree l _ ↦ l }

fn below (key : Int) (edges : List (Pair Int Tree)) : Option Tree =
  match edges {
    Nil ↦ None Tree;
    Cons e rest ↦ match eq_int key (pair_fst Int Tree e) {
      True ↦ Some Tree (pair_snd Int Tree e); False ↦ below key rest }
  }

fn find (path : List Int) (tree : Tree) : Bool =
  match path {
    Nil ↦ listed tree;
    Cons key rest ↦ match tree { MkTree _ edges ↦
      match below key edges { None ↦ False; Some child ↦ find rest child } }
  }
"#;
    let main = on_first(
        "find (Cons Int (1 : Int) (Cons Int (2 : Int) (Nil Int)))
      (insert (Cons Int (bytes_length first) (Cons Int (2 : Int) (Nil Int))) (MkTree False (Nil (Pair Int Tree))))",
    );
    exits(
        &[EXIT, TREE, INSERT, find, &main],
        &[(&["a"], 3), (&["bcd"], 4)],
    );
}

const MIRROR: &str = "
import Capability.Filesystem.TreeMirror (Entry, MkEntry, EntryDirectory, under_directories)
";

/// `under_directories` of one listed directory, the argument, for a path of two
/// names: `parent` and the argument.
fn catalog(parent: &str) -> String {
    on_first(&format!(
        "under_directories
      (Cons Entry (MkEntry (Cons (List UInt8) (bytes_to_list first) (Nil (List UInt8))) (EntryDirectory (1 : Int))) (Nil Entry))
      (Cons (List UInt8) (bytes_to_list ({parent})) (Cons (List UInt8) (bytes_to_list first) (Nil (List UInt8))))"
    ))
}

#[test]
fn a_catalog_path_under_its_own_directory() {
    exits(
        &[EXIT, MIRROR, &catalog("first")],
        &[(&["a"], 3), (&["bcd"], 3)],
    );
}

#[test]
fn a_catalog_path_under_a_directory_that_may_be_listed() {
    exits(
        &[EXIT, MIRROR, &catalog("bytes_encode \"a\"")],
        &[(&["a"], 3), (&["bcd"], 4)],
    );
}

#[test]
fn a_list_of_pairs_without_a_nested_type() {
    let pairs = r#"
fn pairs (n : Nat) (x : Int) : List (Pair Int Int) =
  match n { Zero ↦ Nil (Pair Int Int); Suc m ↦ Cons (Pair Int Int) (mk_pair Int Int x (add_int x (1 : Int))) (pairs m x) }

fn head (ps : List (Pair Int Int)) : Bool =
  match ps {
    Nil ↦ False;
    Cons p r ↦ match r {
      Nil ↦ eq_int (pair_snd Int Int p) (9 : Int);
      Cons _ _ ↦ eq_int (pair_snd Int Int p) (8 : Int) }
  }
"#;
    exits(
        &[
            EXIT,
            TURNS,
            pairs,
            &on_first("head (pairs (turns first) (7 : Int))"),
        ],
        &[(&["a"], 4), (&["bcd"], 3)],
    );
}

#[test]
fn an_integer_wider_than_a_word() {
    let pairs = r#"
fn pairs (n : Nat) (x : Int) : List (Pair Int Int) =
  match n { Zero ↦ Nil (Pair Int Int); Suc m ↦ Cons (Pair Int Int) (mk_pair Int Int x (mul_int x x)) (pairs m (mul_int x x)) }

fn last (ps : List (Pair Int Int)) (d : Int) : Int =
  match ps { Nil ↦ d; Cons p r ↦ last r (pair_snd Int Int p) }
"#;
    let main = on_first(
        "eq_int (last (pairs (turns first) (5000000000 : Int)) (0 : Int)) (25000000000000000000 : Int)",
    );
    exits(&[EXIT, TURNS, pairs, &main], &[(&["a"], 3), (&["bcd"], 4)]);
}

#[test]
fn a_list_in_the_first_half() {
    let pairs = r#"
fn grow (n : Nat) (x : Int) : List Int = match n { Zero ↦ Nil Int; Suc m ↦ Cons Int x (grow m x) }

fn long (xs : List Int) : Bool =
  match xs { Nil ↦ False; Cons _ r ↦ match r { Nil ↦ False; Cons _ _ ↦ True } }

fn pairs (n : Nat) (x : Int) : List (Pair (List Int) Int) =
  match n {
    Zero ↦ Nil (Pair (List Int) Int);
    Suc m ↦ Cons (Pair (List Int) Int) (mk_pair (List Int) Int (grow n x) (5 : Int)) (pairs m x)
  }

fn head (ps : List (Pair (List Int) Int)) : Bool =
  match ps {
    Nil ↦ False;
    Cons p _ ↦ match eq_int (pair_snd (List Int) Int p) (5 : Int) {
      True ↦ long (pair_fst (List Int) Int p); False ↦ False }
  }
"#;
    exits(
        &[
            EXIT,
            TURNS,
            pairs,
            &on_first("head (pairs (turns first) (7 : Int))"),
        ],
        &[(&["a"], 4), (&["bcd"], 3)],
    );
}

/// The lists of arguments that tell the next three programs apart.
const NONE: &[&str] = &[];
const TWO: &[&str] = &["a", "bcd"];
const SEVEN: &[&str] = &["bcd", "a", "xy", "e", "f", "g", "h"];

#[test]
fn octets_of_an_argument_beside_their_length() {
    let tag = r#"
fn tag (xs : List Bytes) : List (Pair Bytes Int) =
  match xs { Nil ↦ Nil (Pair Bytes Int); Cons x r ↦ Cons (Pair Bytes Int) (mk_pair Bytes Int x (bytes_length x)) (tag r) }

fn hit (ps : List (Pair Bytes Int)) : Bool =
  match ps {
    Nil ↦ False;
    Cons p r ↦ match eq_int (bytes_length (pair_fst Bytes Int p)) (3 : Int) {
      True ↦ eq_int (pair_snd Bytes Int p) (3 : Int); False ↦ hit r }
  }
"#;
    exits(
        &[EXIT, tag, &on_arguments("hit (tag arguments)")],
        &[(TWO, 3), (SEVEN, 3), (NONE, 4)],
    );
}

/// The type of the second half depends on the value of the first. Each pair
/// counts ten times its first half less its second, so exchanged halves show:
/// 10 * 1 - 7 and 10 * 3 - 8 for the first list.
#[test]
fn a_dependent_pair_read_by_position() {
    let tag = r#"
data Held (r : Int) : Type where { MkHeld : Int → Held r }

fn amount (r : Int) (h : Held r) : Int = match h { MkHeld v ↦ v }

fn tag (xs : List Bytes) (k : Int) : List ((r : Int) × Held r) =
  match xs {
    Nil ↦ Nil ((r : Int) × Held r);
    Cons x rest ↦
      Cons ((r : Int) × Held r)
        ((bytes_length x, MkHeld (bytes_length x) k) : (r : Int) × Held r)
        (tag rest (add_int k (1 : Int)))
  }

fn sums (ps : List ((r : Int) × Held r)) (t : Int) : Int =
  match ps {
    Nil ↦ t;
    Cons p r ↦ sums r (add_int t (sub_int (mul_int (10 : Int) p.1) (amount p.1 p.2)))
  }
"#;
    let main = on_arguments("eq_int (sums (tag arguments (7 : Int)) (0 : Int)) (25 : Int)");
    exits(&[EXIT, tag, &main], &[(TWO, 3), (SEVEN, 4), (NONE, 4)]);
}

/// The buffer read back from the pair takes two octets at an offset that the
/// other halves add up to: 14 when they fit, 12 when the offset is too large,
/// 11 without a pair.
#[test]
fn an_open_buffer_is_used_after_it_was_in_a_pair() {
    let program = r#"
import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer (BufferHandle, thaw, buffer_span_length)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    withBuffer)

fn held (xs : List Bytes) (b : BufferHandle) (k : Int) : List (Pair BufferHandle Int) =
  match xs { Nil ↦ Nil (Pair BufferHandle Int); Cons _ r ↦ Cons (Pair BufferHandle Int) (mk_pair BufferHandle Int b k) (held r b (add_int k (1 : Int))) }

fn total (ps : List (Pair BufferHandle Int)) (t : Int) : Int =
  match ps { Nil ↦ t; Cons p r ↦ total r (add_int t (pair_snd BufferHandle Int p)) }

fn fail_with (code : UInt8) : HostIO FullAccess (ResourceBodyResult UInt8 Unit) =
  host_pure FullAccess (ResourceBodyResult UInt8 Unit) (ResourceBodyErr UInt8 Unit code)

proc body (xs : List Bytes) (buffer : BufferHandle) : HostIO FullAccess (ResourceBodyResult UInt8 Unit) visits [FS] =
  match held xs buffer (2 : Int) {
    Nil ↦ fail_with (11 : UInt8);
    Cons p rest ↦
      host_bind FullAccess (Result ResourceError BufferSpan) (ResourceBodyResult UInt8 Unit)
        (thaw FullAccess (pair_fst BufferHandle Int p) (total rest (pair_snd BufferHandle Int p)) (bytes_encode "hi"))
        (λanswer.
          match answer {
            Err ResourceError.InvalidBounds ↦ fail_with (12 : UInt8);
            Err _ ↦ fail_with (13 : UInt8);
            Ok span ↦ match eq_int (buffer_span_length span) (2 : Int) { True ↦ fail_with (14 : UInt8); False ↦ fail_with (15 : UInt8) }
          })
  }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput arguments _ _ ↦
    host_bind FullAccess (Result ResourceError (ResourceBracketResult UInt8 Unit)) ExitCode
      (withBuffer FullAccess UInt8 Unit (16 : Int) (body arguments))
      (λanswer.
        match answer {
          Ok (ResourceBracketBodyError code) ↦ host_pure FullAccess ExitCode (ExitCode.Failure code);
          Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (61 : UInt8));
          Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (62 : UInt8))
        })
  }
"#;
    exits(&[program], &[(TWO, 14), (SEVEN, 12), (NONE, 11)]);
}

/// Built before too: the insert does not recur, so its function is unfolded and
/// both halves are known to the compiler.
#[test]
fn control_an_insert_that_does_not_recur() {
    let insert = r#"
fn insert (path : List Int) (tree : Tree) : Tree =
  match tree { MkTree listed edges ↦ match path {
    Nil ↦ MkTree True edges;
    Cons key _ ↦ MkTree listed (edge key (λt. t) edges)
  } }
"#;
    exits(
        &[EXIT, TREE, insert, &on_first(EMPTY_PATH)],
        &[(&["a"], 3), (&["bcd"], 4)],
    );
}

/// Built before too: the type holds itself in a list, without a pair.
#[test]
fn control_a_type_without_a_pair() {
    let grow = r#"
data Tree = MkTree Bool (List Tree)

fn grow (path : List Int) (tree : Tree) : Tree =
  match tree { MkTree listed edges ↦ match path {
    Nil ↦ MkTree True edges;
    Cons _ rest ↦ MkTree listed (Cons Tree (grow rest (MkTree False (Nil Tree))) edges)
  } }

fn single (tree : Tree) : Bool =
  match tree { MkTree listed edges ↦ match edges { Nil ↦ listed; Cons _ _ ↦ False } }
"#;
    let main = on_first(
        "single (grow (Cons Int (bytes_length first) (Nil Int)) (MkTree False (Nil Tree)))",
    );
    exits(&[EXIT, grow, &main], &[(&["a"], 4), (&["bcd"], 4)]);
}
