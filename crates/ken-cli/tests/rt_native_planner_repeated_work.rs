//! RT-NATIVE-PLANNER-REPEATED-WORK: a build derives each planning table once.
//!
//! Three tables are read by many units: which occurrences a function unit
//! owns, which match arms no run can enter, and which overrides of a
//! closure-argument specialization are templates. Deriving one of them reads
//! the whole program, so deriving it per reader costs readers times the size of
//! the program.

#![cfg(target_os = "linux")]

use std::path::Path;

/// One function written out for each captured resource, and the same program
/// with a second such function. Their output is compared with `ken run` in
/// `rt_native_closure_argument_nested_bracket`; here only the build counts.
const ONE_FUNCTION: &str =
    include_str!("fixtures/native_closure_argument_nested_bracket/direct_console_write.ken");
const TWO_FUNCTIONS: &str =
    include_str!("fixtures/native_closure_argument_nested_bracket/direct_console_write_two_functions.ken");

/// The planning work of one build that plans its program once.
fn work(source: &str) -> ken_runtime::PlanningWork {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let ((built, attempts), work) = ken_runtime::with_planning_work(|| {
        ken_runtime::with_scalar_join_feedback_attempts(|| {
            ken_cli::build_native_program_with_roots(
                source,
                ken_cli::SourceFormat::Ken,
                &[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                "planner-repeated-work",
                &directory.path().join("artifact"),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        })
    });
    built.unwrap_or_else(|error| panic!("the program builds: {error}"));
    assert_eq!(attempts.len(), 1, "one compile");
    assert_eq!(attempts[0].attempts, 1, "the program is planned once");
    work
}

// SOURCE: docs/program/issues/RT-NATIVE-PLANNER-REPEATED-WORK.md, AC-1. No spec
// section states a compiler's cost.
// Promise class: durable invariant. MEASURED: over one build with one
// function argument and one with two, how often each table is derived and how
// often it is read. CLAIMED: the readers grow with the program and the
// derivations do not, so no table costs readers times the size of the program.
// THE GAP: the counters see these three tables only, and one program family.
#[test]
fn each_planning_table_is_derived_once_however_many_read_it() {
    // The compiler runs on the CLI worker's stated stack of 256 MiB, as it does
    // in `ken native-build`.
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(|| {
            let few = work(ONE_FUNCTION);
            let many = work(TWO_FUNCTIONS);
            assert!(many.owner_reads > few.owner_reads, "{few:?} {many:?}");
            assert_eq!((few.occurrence_indexes, many.occurrence_indexes), (1, 1));
            assert!(many.source_kind_reads > few.source_kind_reads, "{few:?} {many:?}");
            // One read looks at a record per halving of the list, not at the
            // list: 32 halvings end any list of 32-bit origins.
            assert!(many.authority_reads > few.authority_reads, "{few:?} {many:?}");
            for work in [few, many] {
                assert!(work.authority_visits > work.authority_reads, "{work:?}");
                assert!(work.authority_visits <= 32 * work.authority_reads, "{work:?}");
            }
            assert!(many.dead_arm_reads > few.dead_arm_reads, "{few:?} {many:?}");
            assert_eq!((few.dead_arm_tables, many.dead_arm_tables), (1, 1));
            assert!(many.template_override_reads > few.template_override_reads, "{few:?} {many:?}");
            // The check of the plan and each pass that defines functions derive one.
            assert!(few.template_override_tables > 0, "{few:?}");
            assert_eq!(few.template_override_tables, many.template_override_tables);
        })
        .expect("compiler thread")
        .join()
        .expect("the row passes");
}

// SOURCE: docs/program/issues/RT-NATIVE-PLANNER-LISTS-ALL-CALLS-AGAIN.md; Architect
// evt_194zv3rcj8qpz. No spec section states a compiler's cost.
// Promise class: durable invariant. MEASURED: over one build with one function argument and
// one with two, how often the list of all calls and that of the executable units are made.
// CLAIMED: more specialized functions do not make more lists. THE GAP: one program family.
// What a pass costs that asks for each response owner shows only in a program with more of
// them. Lowering asks one question at a time and gets a list for it; those are not counted.
#[test]
fn the_calls_are_listed_as_often_for_two_functions_as_for_one() {
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(|| {
            let few = work(ONE_FUNCTION);
            let many = work(TWO_FUNCTIONS);
            assert!(few.call_edge_lists > 0 && few.executable_unit_lists > 0, "{few:?}");
            assert_eq!(few.executable_unit_lists, many.executable_unit_lists, "{few:?} {many:?}");
            let of_passes = |work: ken_runtime::PlanningWork| {
                work.call_edge_lists - work.call_edge_lists_for_one_question
            };
            assert_eq!(of_passes(few), of_passes(many), "{few:?} {many:?}");
        })
        .expect("compiler thread")
        .join()
        .expect("the row passes");
}
