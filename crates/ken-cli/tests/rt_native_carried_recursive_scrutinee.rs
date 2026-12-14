//! Carried re-entry in a scrutinee: a recursive invocation (or a same-frame
//! IH slot call) evaluated inside a match or if scrutinee of a
//! carried-recursor method native-builds and matches `ken run`.
//!
//! Each row is built once and run twice: with no argument and with one
//! argument. The fixtures that read `nargs` take a different input shape
//! on the second run.
//!
//! The rows cover these families:
//! - **Re-entry.** A1 and S10B/S10E were refused while the lowering was
//!   pending.
//! - **Immediate selectors.** Y1/Y2 put an immediate structural Nat in a
//!   scrutinee, at depth one and two. The shared selector must decode it
//!   before the class chain.
//! - **Callable answer kind.** W1S returns Nat and N19_BOOL/U1_BOOL_SUC
//!   return Bool. Each resolves its own checked answer site, not the
//!   distinguished root's ExitCode site. K2_TWO_KINDS has a Bool helper and
//!   a Nat helper in one program, so each must select its site by its own
//!   declaration.
//! - **Carrier-word join.** N9_IF merges a represented `Suc (f u)` with a
//!   literal at an if join. The carried structural Nat is refused from the
//!   scalar pair, and the join is lowered as a carrier-word join.
//! - **Alias-spelled answer kind.** W1S_ALIAS spells the Nat codomain
//!   through `const N : Type = Nat` and N19_BOOL_ALIAS the Bool codomain
//!   through `const B : Type = Bool`. The answer kind is chosen from the
//!   alias-resolved codomain, so each still resolves its own site. Alias
//!   chains of depth 8 resolve; depth 9 exceeds the unfolding bound and is
//!   refused by name, not read through the root's ExitCode site. Two
//!   controls already resolved before the repair: the aliased self-call
//!   outside the scrutinee, and an aliased wrapper over an unaliased
//!   recursor.
//! - **ExitCode helper.** EC1's codomain is ExitCode. It mints no site of its
//!   own and resolves the root site, which stays the unique root authority.
//! - **Control.** S15 has its IH slot call outside the scrutinee.
//!
//! Fixtures are under `fixtures/rt_native_carried_recursive_scrutinee/`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

macro_rules! fixture {
    ($name:literal) => {
        (
            $name,
            include_str!(concat!("fixtures/rt_native_carried_recursive_scrutinee/", $name, ".ken")),
        )
    };
}

fn ken(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("run ken")
}

/// Build `source` natively and require, for both inputs (no argument, then
/// one argument), that `ken run` exits with the pinned code and the native
/// binary exits with the same code.
fn native_build(source: &str) -> (tempfile::TempDir, Output) {
    let root = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    fs::write(root.path().join("main.ken"), source).unwrap();
    fs::write(root.path().join("profile.json"), PROFILE).unwrap();
    fs::create_dir(root.path().join("artifacts")).unwrap();
    let built = ken(
        root.path(),
        &["native-build", "main.ken", "artifacts", "profile.json"],
    );
    (root, built)
}

fn assert_exec_matches_run(label: &str, source: &str, expected: [i32; 2]) {
    let (root, built) = native_build(source);
    assert!(built.status.success(), "{label}: native-build: {built:?}");

    for (args, expected) in [(&[][..], expected[0]), (&["x"][..], expected[1])] {
        let mut run_args = vec!["run", "main.ken"];
        if !args.is_empty() {
            run_args.push("--");
            run_args.extend_from_slice(args);
        }
        let interpreted = ken(root.path(), &run_args);
        assert_eq!(
            interpreted.status.code(),
            Some(expected),
            "{label} {args:?}: ken run: {interpreted:?}"
        );
        let native = Command::new(root.path().join("artifacts/ken-starter"))
            .args(args)
            .current_dir(root.path())
            .output()
            .expect("run native starter");
        assert_eq!(
            native.status.code(),
            Some(expected),
            "{label} {args:?}: native exec must equal ken run: {native:?}"
        );
    }
}

#[test]
fn recursive_invocation_in_scrutinee_matches_interpreter() {
    for ((label, source), expected) in [
        (fixture!("a1_min"), [22, 22]),
        (fixture!("s10b"), [24, 24]),
        (fixture!("s10e"), [22, 22]),
    ] {
        assert_exec_matches_run(label, source, expected);
    }
}

#[test]
fn immediate_structural_nat_scrutinee_matches_interpreter() {
    for ((label, source), expected) in [(fixture!("y1"), [22, 22]), (fixture!("y2"), [23, 23])] {
        assert_exec_matches_run(label, source, expected);
    }
}

#[test]
fn callable_answer_kind_matches_interpreter() {
    for ((label, source), expected) in [
        (fixture!("w1s"), [10, 11]),
        (fixture!("n19_bool"), [11, 12]),
        (fixture!("u1_bool_suc"), [31, 30]),
        (fixture!("k2_two_kinds"), [11, 12]),
    ] {
        assert_exec_matches_run(label, source, expected);
    }
}

#[test]
fn represented_structural_nat_join_matches_interpreter() {
    let (label, source) = fixture!("n9_if");
    assert_exec_matches_run(label, source, [13, 16]);
}

#[test]
fn alias_spelled_nat_answer_kind_matches_interpreter() {
    let (label, source) = fixture!("w1s_alias");
    assert_exec_matches_run(label, source, [10, 11]);
}

#[test]
fn alias_spelled_bool_answer_kind_matches_interpreter() {
    let (label, source) = fixture!("n19_bool_alias");
    assert_exec_matches_run(label, source, [11, 12]);
}

#[test]
fn alias_spelled_controls_match_interpreter() {
    for ((label, source), expected) in [
        (fixture!("w1s_alias_outside"), [12, 13]),
        (fixture!("w1s_alias_wrapper"), [10, 11]),
    ] {
        assert_exec_matches_run(label, source, expected);
    }
}

/// W1S with its Nat codomain spelled through a chain of `depth` bare
/// aliases, `N1 = Nat` and `Nk = N(k-1)`.
fn w1s_alias_chain(depth: usize) -> String {
    let (_, source) = fixture!("w1s");
    let mut chain = String::from("const N1 : Type = Nat\n");
    for k in 2..=depth {
        chain.push_str(&format!("const N{k} : Type = N{}\n", k - 1));
    }
    let data = "data M : Type where";
    let codomain = "fn f (m : M) : Nat =";
    assert_eq!(source.matches(data).count(), 1);
    assert_eq!(source.matches(codomain).count(), 1);
    source
        .replace(data, &format!("{chain}{data}"))
        .replace(codomain, &format!("fn f (m : M) : N{depth} ="))
}

#[test]
fn alias_chain_within_the_unfolding_bound_matches_interpreter() {
    assert_exec_matches_run("w1s_alias_chain_8", &w1s_alias_chain(8), [10, 11]);
}

#[test]
fn alias_chain_beyond_the_unfolding_bound_is_refused_by_name() {
    let (_root, built) = native_build(&w1s_alias_chain(9));
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert!(
        !built.status.success() && stderr.contains("[native_join_plan_answer_alias_depth]"),
        "an unresolved alias-spelled answer must be refused by name: {built:?}"
    );
}

#[test]
fn exit_code_helper_rides_the_root_site_and_matches_interpreter() {
    let (label, source) = fixture!("ec1");
    assert_exec_matches_run(label, source, [11, 12]);
}

#[test]
fn same_frame_ih_slot_outside_scrutinee_matches_interpreter() {
    let (label, source) = fixture!("s15");
    assert_exec_matches_run(label, source, [24, 24]);
}
