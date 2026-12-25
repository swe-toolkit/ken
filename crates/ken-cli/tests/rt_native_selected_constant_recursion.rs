//! A run-time branch picks a constant that holds its children in a container,
//! and a recursive function walks the container. Each program runs through the
//! interpreter and as a linked native binary.
//!
//! Durable invariant for every row here. MEASURED: both lanes give the stated
//! exit code and the same stdout and stderr, for each stated argument list.
//! CLAIMED: the native lane joins the branch that chose the value before the
//! recursion runs, and admits only exit codes to an exit-status join. THE GAP:
//! these are the shapes that were refused or stopped at run time, not every
//! recursion over a selected value. A live result of an element that the
//! container does hold is still refused by name; `r3in.ken` in
//! `rt_native_nested_inductive_recursion_trap` is that row.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_selected_constant_recursion")
        .join(file)
}

fn build(file: &str) -> tempfile::TempDir {
    let out = tempfile::tempdir().unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(fixture(file))
        .arg(out.path())
        .arg(fixture("profile.json"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{file}: {built:?}");
    out
}

/// `configure` sets the arguments or the environment, alike for both lanes.
fn assert_parity(
    file: &str,
    out: &Path,
    stdout: &str,
    exit: i32,
    configure: &dyn Fn(&mut Command),
) {
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreter.arg("run").arg(fixture(file)).arg("--");
    let mut native = Command::new(out.join("ken-starter"));
    native.current_dir(out);
    for (lane, command) in [("ken run", &mut interpreter), ("native", &mut native)] {
        configure(command);
        let Output {
            status,
            stdout: printed,
            stderr,
        } = command.output().unwrap();
        let stderr = String::from_utf8_lossy(&stderr);
        assert_eq!(
            status.code(),
            Some(exit),
            "{file} {lane} {command:?}: {stderr}"
        );
        assert_eq!(
            String::from_utf8_lossy(&printed),
            stdout,
            "{file} {lane} {command:?}"
        );
        assert_eq!(stderr, "", "{file} {lane} {command:?}");
    }
}

/// Exit codes with no argument, with `x`, and with `x y`.
fn assert_exits(file: &str, stdout: &str, exits: [i32; 3]) {
    let out = build(file);
    for (arguments, exit) in [&[][..], &["x"], &["x", "y"]].into_iter().zip(exits) {
        assert_parity(file, out.path(), stdout, exit, &|command| {
            command.args(arguments);
        });
    }
}

macro_rules! rows {
    ($($name:ident: $file:literal, $stdout:literal, $exits:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_exits($file, $stdout, $exits);
        }
    )*};
}

// The reported programs. The first arm of the input match picks a leaf and the
// others a node, whose container the recursion walks.
rows! {
    a_list_of_children: "list_of_children.ken", "", [0, 1, 1];
    a_container_declared_in_the_program: "own_container.ken", "", [0, 2, 2];
    a_catalog_json_array: "catalog_json.ken", "", [0, 1, 1];
    the_walk_follows_a_write: "after_a_write.ken", "x", [0, 1, 1];
    a_bool_picks_the_constant: "picked_by_bool.ken", "", [0, 2, 2];
}

// Only an empty environment gives an answer other than 1, which is also what a
// failed start gives.
#[test]
fn the_environment_picks_the_constant() {
    let out = build("environment.ken");
    for (variables, exit) in [(&[][..], 0), (&[("KEN_ROW", "set")][..], 1)] {
        assert_parity("environment.ken", out.path(), "", exit, &|command| {
            command.env_clear().envs(variables.iter().copied());
        });
    }
}

// A value that is no exit code reaches a join planned for the exit status.
rows! {
    one_arm_of_the_step_recurses: "x_onearm.ken", "", [10, 11, 10];
    the_count_picks_the_exit_code: "y_exit.ken", "", [4, 5, 4];
    the_step_reads_the_first_child: "z1.ken", "", [10, 12, 10];
    the_recursion_answers_a_bool: "z4.ken", "", [22, 21, 22];
}

// A carried word reaches a join planned for the exit status.
rows! {
    a_loop_hands_the_constant_on: "x_loop.ken", "", [12, 12, 10];
    a_run_time_step_over_one_child: "x_one.ken", "", [10, 11, 10];
    every_arm_picks_a_node: "x_two.ken", "", [11, 12, 10];
    a_run_time_step_over_two_children: "d1_2.ken", "", [10, 12, 10];
    the_answer_is_a_field_of_the_node: "z8.ken", "", [13, 11, 13];
    the_recursion_answers_an_exit_code: "z10.ken", "", [0, 31, 0];
}

// Controls for the limit of that refusal: an `Int` wider than one word may
// enter a scalar join as a carried word.
rows! {
    control_a_wide_int_field: "z14.ken", "", [31, 31, 31];
    control_a_wide_int_picked_from_a_list: "z15.ken", "", [32, 31, 32];
    control_a_sum_of_wide_ints: "z16.ken", "", [31, 31, 31];
}

// The arm for a contained element reads that element's recursive result. No
// container here holds one, so the arm never runs. These built and then stopped
// with a malformed exit code.
rows! {
    a_flag_picks_the_node: "lifted_b_wrap.ken", "", [99, 33, 33];
    the_input_picks_the_node: "lifted_d_fn.ken", "", [99, 33, 33];
    the_join_arm_reads_one_result: "lifted_e_oneih.ken", "", [99, 33, 33];
    an_empty_bag_picked_by_a_bool: "lifted_k_boolempty.ken", "", [99, 33, 33];
    both_choices_are_a_leaf: "lifted_v_leaf.ken", "", [99, 33, 33];
    the_answer_only_tells_zero_apart: "lifted_v_const.ken", "", [71, 71, 71];
}
