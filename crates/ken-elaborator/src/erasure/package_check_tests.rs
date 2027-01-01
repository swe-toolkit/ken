use super::*;

// RT-CHECKED-PACKAGE-VALIDATE-ONCE. Checking a package hashes all of it, so a
// check per declaration read costs declarations times the size of the package.

/// `members` recursive functions, each calling the one before it. Every one
/// stays a declaration of its own, so each is read by both traversals.
fn program(members: usize) -> crate::compiler_driver::NativeProgramPreparationV1 {
    let mut source = String::from(
        "program capabilities FS FullAccess, RootExecution Allow

import Capability.Process.Exit (host_pure)

fn f0 (parts : List Bytes) : Int =
  match parts { Nil |-> 0; Cons first rest |-> add_int (bytes_length first) (f0 rest) }
",
    );
    for member in 1..members {
        source.push_str(&format!(
            "fn f{member} (parts : List Bytes) : Int =
  match parts {{ Nil |-> {member}; Cons _first rest |-> add_int (f{} rest) (f{member} rest) }}
",
            member - 1
        ));
    }
    source.push_str(&format!(
        "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _environment _cwd |->
      host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (f{} arguments)))
  }}
",
        members - 1
    ));
    crate::compiler_driver::prepare_native_program_sources(
        "package-check",
        vec![
            crate::compiler_driver::CompilerSource::new("src/main.ken", source)
                .with_roots(vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../catalog/packages")]),
        ],
    )
    .unwrap_or_else(|error| panic!("{members} members prepare natively: {error}"))
}

/// What preparing a program of `members` functions did.
struct Preparation {
    /// How often a package was checked in all.
    checks: usize,
    /// How often it was checked within each traversal of its declarations.
    traversals: Vec<(&'static str, usize)>,
    /// How many of the functions the program emits.
    emitted: usize,
}

fn preparation(members: usize) -> Preparation {
    checked_core::TraversalChecks::take();
    let before = checked_core::package_checks_for_test();
    let prepared = program(members);
    let checks = checked_core::package_checks_for_test() - before;
    let emitted = prepared
        .runtime_program()
        .declarations
        .iter()
        .filter(|declaration| {
            declaration.symbol.rsplit("::").next().is_some_and(|name| {
                name.strip_prefix('f').is_some_and(|rest| rest.parse::<usize>().is_ok())
            })
        })
        .count();
    Preparation { checks, traversals: checked_core::TraversalChecks::take(), emitted }
}

// SOURCE: docs/program/issues/RT-CHECKED-PACKAGE-VALIDATE-ONCE.md, AC-1. No spec
// section states a compiler's cost.
// Promise class: durable invariant. MEASURED: preparing a program with three
// recursive functions and one with nine, all of them emitted, runs the
// collector of computational results once and erasure once, and the package is
// checked exactly once within each. All checks of the preparation together are
// equally many for both. CLAIMED: each traversal checks its package once,
// however many declarations it reads. THE GAP: erasure is counted from its start
// to the end of lowering. Its check of the selected targets comes after that and
// is counted only in the total, as are the checks outside both traversals.
#[test]
fn each_traversal_checks_its_package_once() {
    let few = preparation(3);
    let many = preparation(9);
    assert_eq!((few.emitted, many.emitted), (3, 9), "every member is a declaration read");
    for preparation in [&few, &many] {
        assert_eq!(preparation.traversals, [("collector", 1), ("erasure", 1)]);
    }
    assert_eq!(few.checks, many.checks, "the checks grow with the declarations");
}

// SOURCE: docs/program/issues/RT-CHECKED-PACKAGE-VALIDATE-ONCE.md, AC-1 and AC-2.
// Promise class: durable invariant. MEASURED: each body that the walk reads
// from a package checked once equals the body read through the public view,
// which checks the package itself; a stale package is refused before the walk.
// CLAIMED: checking once changes no selected body and admits no other package.
// THE GAP: one program.
#[test]
fn a_package_checked_once_gives_the_same_bodies() {
    let prepared = program(4);
    let (package, selection) = prepared.normalized_host_body_view_input_for_test();
    let validated = checked_core::validated_checked_core_package(package).expect("a sound package");
    let root = &selection.target_symbol;
    let walked = checked_host_declaration_closure(validated, selection, root).expect("the walk");
    assert!(walked.len() >= 4, "the walk reads several declarations: {}", walked.len());
    for (symbol, body) in &walked {
        let mut selection = selection.clone();
        selection.target_symbol = symbol.clone();
        let mut public =
            checked_core::checked_core_declaration_body_view(package, &selection, symbol)
                .expect("the public view");
        checked_core::project_lifted_ih_uses(&mut public.body, &package.artifact.semantic)
            .expect("the projection the walk applies");
        assert_eq!(body, &public, "{symbol}");
    }

    let mut stale = package.clone();
    stale.artifact_hash ^= 1;
    assert!(checked_core::validated_checked_core_package(&stale).is_err());
}
