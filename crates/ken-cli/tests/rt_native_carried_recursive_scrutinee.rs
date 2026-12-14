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
//!   alias-resolved codomain, so each still resolves its own site.
//!   W1S_ALIAS_CHAIN8 and W1S_ALIAS_CHAIN9 spell it through chains of eight
//!   and nine bare aliases. Bare aliases unfold until a symbol repeats (a
//!   cycle), not to a step count, so both resolve their own site. Two
//!   controls already resolved before the repair: the aliased self-call
//!   outside the scrutinee, and an aliased wrapper over an unaliased
//!   recursor.
//! - **Non-scalar alias chains.** D_ALIAS_CHAIN9 (`flip : Nat -> D -> C9`
//!   over nine aliases of data `D`) and W1S_WRAPS_CHAIN9 (only `wraps`
//!   spelled through nine aliases of `M`) mint no answer site and must not
//!   be refused for their alias depth.
//! - **Applied-alias answer kind.** W1S_ID_NAT spells the Nat codomain as
//!   `Id Nat` through `const Id (a : Type) : Type = a`. The answer kind is
//!   chosen from the codomain's weak head after the applied alias is
//!   unfolded with its argument, so it resolves its own site.
//!   W1S_APPLIED_CHAIN9 and D_APPLIED_CHAIN9 spell the codomain as `K Nat`
//!   through `const K (a : Type) : Type = N9` (or `C9`), a nine-alias chain:
//!   the alias walk keeps the applied term, and the weak-head machine
//!   unfolds `K` with its argument, then walks the bare chain.
//!   W1S_APPLIED_ALIAS9/12 and D_APPLIED_ALIAS9/12 spell the codomain as
//!   `A9 Nat` (or `A12 Nat`) through applied aliases only: `const A1 (a :
//!   Type) : Type = Nat` (or `D`) and `const A_i (a : Type) : Type = A_(i-1)
//!   a`. Applied unfoldings are bounded by the reducer's step fuel, not by a
//!   count, so the Nat rows decide their head and resolve their own site,
//!   and the D rows decide data `D`, mint nothing and still build.
//! - **Match-spelled answer.** W1S_MATCH_ANS_TRUE types `f` as `Ans True`
//!   through `fn Ans (b : Bool) : Type = match b { ... }`, and
//!   W1S_MATCH_ANS_CONST as `AnsN` through a closed `match True { ... }`.
//!   The answer-head reducer takes the iota step of a closed match, so each
//!   decides to Nat and resolves its own site. D_MATCH_CONST spells data `D`
//!   through a closed match; it decides to `D`, mints nothing and still
//!   builds.
//! - **Stuck match.** NAT_STUCK_BINDER and D_STUCK_BINDER type a recursor's
//!   codomain as `NB b` (or `DD b`), a match on the callable's own binder
//!   `b`. The head is undecided, and an undecided head may be scalar, so it
//!   must not ride the root site (q1/q2 trapped there with a malformed
//!   ExitCode before the closed match was decided). Native-build refuses
//!   both by name, whether the match would give a scalar or not; `ken run`
//!   is unchanged.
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

#[test]
fn alias_chain_within_the_unfolding_bound_matches_interpreter() {
    let (label, source) = fixture!("w1s_alias_chain8");
    assert_exec_matches_run(label, source, [10, 11]);
}

#[test]
fn applied_alias_answer_kind_matches_interpreter() {
    let (label, source) = fixture!("w1s_id_nat");
    assert_exec_matches_run(label, source, [10, 11]);
}

#[test]
fn alias_chain_of_nine_matches_interpreter() {
    let (label, source) = fixture!("w1s_alias_chain9");
    assert_exec_matches_run(label, source, [10, 11]);
}

#[test]
fn non_scalar_alias_chains_of_nine_match_interpreter() {
    for ((label, source), expected) in [
        (fixture!("d_alias_chain9"), [8, 7]),
        (fixture!("w1s_wraps_chain9"), [10, 11]),
    ] {
        assert_exec_matches_run(label, source, expected);
    }
}

#[test]
fn applied_alias_over_a_nine_alias_chain_matches_interpreter() {
    for ((label, source), expected) in [
        (fixture!("w1s_applied_chain9"), [10, 11]),
        (fixture!("d_applied_chain9"), [8, 7]),
    ] {
        assert_exec_matches_run(label, source, expected);
    }
}

#[test]
fn applied_alias_chains_past_eight_match_interpreter() {
    for ((label, source), expected) in [
        (fixture!("w1s_applied_alias9"), [10, 11]),
        (fixture!("w1s_applied_alias12"), [10, 11]),
        (fixture!("d_applied_alias9"), [8, 7]),
        (fixture!("d_applied_alias12"), [8, 7]),
    ] {
        assert_exec_matches_run(label, source, expected);
    }
}

/// Require that `ken run` exits with the pinned codes and that native-build
/// refuses `source` by the named diagnostic, so no native binary can trap.
fn assert_run_and_build_refused(label: &str, source: &str, expected: [i32; 2], name: &str) {
    let (root, built) = native_build(source);
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert!(
        !built.status.success() && stderr.contains(&format!("[{name}]")),
        "{label}: native-build must refuse by [{name}]: {built:?}"
    );
    assert!(
        !root.path().join("artifacts/ken-starter").exists(),
        "{label}: a refused build must leave no native binary"
    );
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
    }
}

#[test]
fn closed_match_spelled_answer_kind_matches_interpreter() {
    for (label, source) in [
        fixture!("w1s_match_ans_true"),
        fixture!("w1s_match_ans_const"),
    ] {
        assert_exec_matches_run(label, source, [10, 11]);
    }
}

#[test]
fn closed_match_spelled_non_scalar_codomain_matches_interpreter() {
    let (label, source) = fixture!("d_match_const");
    assert_exec_matches_run(label, source, [8, 7]);
}

#[test]
fn stuck_match_spelled_answer_is_refused_by_name() {
    for ((label, source), expected) in [
        (fixture!("nat_stuck_binder"), [11, 12]),
        (fixture!("d_stuck_binder"), [7, 8]),
    ] {
        assert_run_and_build_refused(label, source, expected, "native_join_plan_answer_undecided");
    }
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
