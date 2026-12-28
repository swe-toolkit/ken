//! A call that performs a HostIO computation, written where native code would
//! have to keep the computation as data.
//!
//! Durable invariant for every row here. MEASURED: `ken run` prints the stated
//! text and exits as stated; `ken native-build` refuses the program by the lane
//! `host_computation_as_data`, or in one row `host_answer_member_not_performed`,
//! or builds it and the binary answers as `ken run` does. CLAIMED: native code
//! never performs such a call at the point where the computation is only built.
//! THE GAP: two inputs a row; the refused programs are lawful Ken, so a package
//! that can keep the computation turns their rows into answers.
//!
//! Unguarded, most of these programs built and then trapped, wrote the call's
//! output early, or answered with another value.
//!
//! In the `let_*` rows the computation can fault, so normalization keeps the
//! `let` that binds it (`spec/40-runtime/42-evaluation.md` §2).
//!
//! `write` answers a tree over the console effect alone (`tree_*`). In the
//! `step_*` rows the callee's type does not say that its step performs, so the
//! function passed is judged by what it does.
//!
//! In the `bind_*` fixtures a program counts a list whose only entry is a bind
//! that starts with a performing call, inside a bracket's body. The bind is data
//! there, but native code performed the call where the list was built
//! (Architect `evt_6gcdjnfmgmsbw`).
//!
//! In the `handed_on_*` rows the function passed is a parameter of the caller,
//! so nothing at the call shows that it performs. The caller's body is judged
//! before it is lowered (LANG-NATIVE-HANDED-ON-STEP-PERFORMED-EARLY). These rows
//! check the refusal's text as well, which names the function that keeps its
//! parameter: another refusal in the same lane is not evidence of this check.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_host_call_as_data")
        .join(file)
}

type Answers = [(&'static str, i32); 2];

fn answers(lane: &str, command: impl Fn() -> Command, expected: Answers) {
    for (argument, (text, status)) in ["ab", "a"].into_iter().zip(expected) {
        let output = command().arg(argument).output().unwrap();
        assert_eq!(
            (String::from_utf8_lossy(&output.stdout).as_ref(), output.status.code()),
            (text, Some(status)),
            "{lane} {argument}: {output:?}"
        );
    }
}

/// The interpreter's answers, then the native build.
fn build(name: &str, out: &Path, expected: Answers) -> Output {
    let source = fixture(name);
    answers(
        "ken run",
        || {
            let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
            run.arg("run").arg(&source).arg("--");
            run
        },
        expected,
    );
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(out)
        .arg(fixture("profile.json"))
        .output()
        .unwrap()
}

fn refused(name: &str, expected: Answers) {
    refused_with(name, expected, "[host_computation_as_data]");
}

/// Refused because `loop` keeps its own performing parameter.
fn loop_keeps(name: &str, expected: Answers) {
    refused_with(name, expected, &kept_parameter_of("loop"));
}

/// Refused because the pure `tally` keeps its own performing parameter.
fn tally_keeps(name: &str, expected: Answers) {
    refused_with(name, expected, &kept_parameter_of("tally"));
}

/// Refused at the call, because `probe`'s own type says that its step performs.
/// That call is met before the body of `loop` is judged.
fn probe_needs_a_closure(name: &str, expected: Answers) {
    refused_with(
        name,
        expected,
        "[host_answer_member_not_performed]: decl:native-program::probe requires a host-lowered \
         closure at formal parameter 3",
    );
}

fn kept_parameter_of(owner: &str) -> String {
    format!(
        "[host_computation_as_data]: a function parameter of decl:native-program::{owner} performs \
         a HostIO computation, but it is kept as data"
    )
}

fn refused_with(name: &str, expected: Answers, text: &str) {
    let out = tempfile::tempdir().unwrap();
    let built = build(name, out.path(), expected);
    assert_eq!(built.status.code(), Some(1), "{name}: {built:?}");
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert!(stderr.contains(text), "{name}: {stderr}");
    assert!(!out.path().join("ken-starter").exists(), "{name}");
}

fn agrees(name: &str, expected: Answers) {
    let out = tempfile::tempdir().unwrap();
    let built = build(name, out.path(), expected);
    assert!(built.status.success(), "{name}: {built:?}");
    answers("native", || Command::new(out.path().join("ken-starter")), expected);
}

macro_rules! rows {
    ($($check:ident $name:ident: $file:literal, $expected:expr;)*) => {$(
        #[test]
        fn $name() {
            $check($file, $expected);
        }
    )*};
}

rows! {
    refused a_step_in_an_arm_beside_a_bracket: "arm_bracket.ken", [("", 12), ("s\n", 5)];
    refused a_step_then_a_bracket_in_one_arm: "arm_step_then_bracket.ken", [("s\n", 16), ("s\n", 5)];
    refused a_step_under_a_pair_pattern: "pair_pattern.ken", [("s\n", 16), ("s\n", 15)];
    refused a_step_after_a_closed_inner_bracket: "formal_after_inner_bracket.ken", [("p\ns\n", 6), ("p\ns\n", 5)];
    refused a_step_kept_and_never_run: "formal_kept_unrun.ken", [("", 41), ("", 41)];
    refused a_step_in_an_option_never_run: "formal_in_option.ken", [("", 40), ("", 41)];
    refused a_member_in_an_option_never_run: "named_in_option.ken", [("", 40), ("", 41)];
    refused a_step_kept_in_a_list_and_run: "formal_in_list.ken", [("s\n", 6), ("s\n", 5)];
    refused a_step_inside_an_effect_argument: "formal_in_effect_argument.ken", [("1e\n1e\n", 2), ("1e\n", 1)];
    refused a_member_inside_an_effect_argument: "named_in_effect_argument.ken", [("1e\n1e\n", 2), ("1e\n", 1)];
    refused a_member_inside_a_condition: "named_as_condition.ken", [("", 7), ("", 7)];
    refused a_member_kept_in_a_let_and_never_performed: "let_never_performed.ken", [("p\n", 2), ("p\n", 1)];
    refused a_loop_step_kept_in_a_let_and_never_performed: "let_own_result_never_performed.ken", [("p\n", 2), ("p\n", 1)];
    refused a_step_kept_in_a_let_and_never_performed: "let_step_never_performed.ken", [("p\n", 2), ("p\n", 1)];
    refused a_bind_kept_in_a_let_and_performed_later: "let_performed_later.ken", [("oabfk!\n", 7), ("oaafk!\n", 7)];
    refused a_choice_kept_in_a_field: "let_choice_in_field.ken", [("p\n", 2), ("p\n", 1)];
    refused a_bind_counted_in_a_list: "bind_counted_in_list.ken", [("", 5), ("", 5)];
    refused a_bind_of_a_choice_counted_in_a_list: "bind_of_choice_counted_in_list.ken", [("", 5), ("", 5)];
    refused a_bind_counted_in_a_list_after_a_step: "bind_counted_after_step.ken", [("one\n", 5), ("one\n", 5)];
    refused a_bind_of_a_choice_counted_after_a_step: "bind_of_choice_counted_after_step.ken", [("one\n", 5), ("one\n", 5)];
    refused a_console_tree_in_an_option_never_run: "tree_in_option.ken", [("", 40), ("", 41)];
    refused a_console_tree_kept_in_a_let_and_never_performed: "tree_in_let.ken", [("p\n", 2), ("p\n", 1)];
    refused a_step_whose_answer_type_is_a_parameter: "step_of_any_type.ken", [("p\n", 2), ("p\n", 1)];
    refused a_step_whose_answer_type_is_undecided: "step_of_chosen_type.ken", [("p\n", 2), ("p\n", 1)];
    agrees a_step_that_ends_a_continuation: "formal_ends_continuation.ken", [("p\ns\n", 6), ("p\ns\n", 5)];
    agrees a_member_that_ends_a_continuation: "named_ends_continuation.ken", [("p\ns\n", 6), ("p\ns\n", 5)];
    agrees a_member_that_ends_an_arm_of_a_continuation: "named_ends_continuation_arm.ken", [("p\ns\n", 6), ("p\ns\n", 5)];
    agrees a_member_that_ends_a_continuation_in_a_bracket: "named_ends_bracket_body.ken", [("p\ns\n", 6), ("p\ns\n", 5)];
    agrees a_member_after_a_closed_inner_bracket: "named_after_inner_bracket.ken", [("p\ns\n", 6), ("p\ns\n", 5)];
    agrees a_member_performed_where_it_is_bound: "let_performed_at_once.ken", [("s\n", 6), ("s\n", 12)];
    agrees a_pure_answer_bound_and_performed_later: "let_pure.ken", [("p\n", 6), ("p\n", 12)];
    agrees a_write_bound_and_performed_later: "let_writes.ken", [("p\ns\n", 6), ("p\ns\n", 12)];
    agrees a_console_tree_performed: "tree_performed.ken", [("s\n", 2), ("s\n", 1)];
    agrees a_pure_step_whose_answer_type_is_a_parameter: "step_of_any_type_pure.ken", [("p\n", 2), ("p\n", 1)];
    agrees a_pure_step_whose_answer_type_is_undecided: "step_of_chosen_type_pure.ken", [("p\n", 2), ("p\n", 1)];
    loop_keeps a_step_handed_on_in_a_lambda: "handed_on_wrapped.ken", [("p\n", 2), ("p\n", 1)];
    loop_keeps a_step_handed_on_in_a_bind: "handed_on_bound.ken", [("p\n", 2), ("p\n", 1)];
    loop_keeps a_step_handed_on_under_a_chosen_type: "handed_on_chosen_type.ken", [("p\n", 2), ("p\n", 1)];
    loop_keeps a_step_handed_on_beside_a_performed_one: "handed_on_bare.ken", [("p\n", 3), ("s\n", 13)];
    loop_keeps a_step_handed_on_in_a_lambda_beside_a_performed_one: "handed_on_wrapped_beside_performed.ken", [("p\n", 3), ("s\n", 13)];
    loop_keeps a_step_handed_on_under_an_alias_type: "handed_on_alias_type.ken", [("", 40), ("", 41)];
    loop_keeps a_step_handed_on_under_a_computed_type: "handed_on_computed_type.ken", [("", 40), ("", 41)];
    loop_keeps a_step_handed_on_in_an_operand: "handed_on_in_operand.ken", [("s\n", 8), ("p\n", 4)];
    probe_needs_a_closure a_step_handed_on_in_an_operand_of_a_condition: "handed_on_in_condition_operand.ken", [("s\n", 8), ("p\n", 3)];
    loop_keeps a_step_of_any_type_handed_on_in_an_operand_of_a_condition: "handed_on_in_condition_operand_of_any_type.ken", [("s\n", 8), ("p\n", 3)];
    loop_keeps the_call_of_a_step_handed_on: "handed_on_call_as_argument.ken", [("s\n", 8), ("p\n", 3)];
    loop_keeps a_step_handed_on_in_an_answer: "handed_on_in_answer.ken", [("s\n", 8), ("p\n", 3)];
    loop_keeps a_step_handed_on_in_a_write: "handed_on_in_write.ken", [("s\n", 8), ("p\n", 1)];
    tally_keeps a_step_handed_on_by_a_pure_function: "handed_on_by_pure.ken", [("s\n", 8), ("p\n", 3)];
    agrees a_step_handed_on_and_performed: "handed_on_performed.ken", [("s\n", 7), ("s\n", 13)];
    agrees a_pure_function_kept_beside_a_performed_step: "handed_on_pure_beside_performed.ken", [("p\n", 3), ("s\n", 13)];
    agrees a_step_performed_before_a_write_and_at_the_end: "handed_on_performed_twice.ken", [("s\n", 8), ("s\np\n", 6)];
    agrees a_step_performed_under_a_nested_pattern: "handed_on_nested_pattern.ken", [("s\n", 7), ("", 6)];
}
