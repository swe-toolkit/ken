use super::*;

// LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT. Checked-source witnesses for the
// thunk convention: an arity-0 HostIO formal of an admitted recursive member
// is passed as a zero-param closure, forced only at R2 sites, and replaced by
// an inert placeholder at positions no path forces. The programs are inline,
// so no repository file is read beyond the catalog the imports resolve to.

const HEADER: &str = "program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
proc walk (fuel : Nat) (argv0 : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  match fuel {
    Zero |-> host_bind FullAccess (Result IOError Unit) ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"w\")))
        (\\r. match r { Err _e |-> host_pure FullAccess ExitCode (ExitCode.Failure 40); Ok _u |-> host_pure FullAccess ExitCode (ExitCode.Failure 3) });
    Suc smaller |-> walk smaller argv0
  }
";

fn program(members: &str, call: &str) -> String {
    format!(
        "{HEADER}{members}proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _environment _cwd |-> match arguments {{
      Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
      Cons argv0 _rest |-> {call}
    }}
  }}
"
    )
}

fn prepare(name: &str, source: String) -> crate::compiler_driver::NativeProgramPreparationV1 {
    crate::compiler_driver::prepare_native_program_sources(
        name,
        vec![
            crate::compiler_driver::CompilerSource::new("src/main.ken", source)
                .with_roots(vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../catalog/packages")]),
        ],
    )
    .unwrap_or_else(|error| panic!("{name}: the checked source prepares natively: {error}"))
}

fn member_body<'a>(program: &'a ken_runtime::RuntimeProgram, member: &str) -> &'a RuntimeExpr {
    let declaration = program
        .declarations
        .iter()
        .find(|declaration| declaration.symbol.ends_with(&format!("::{member}")))
        .unwrap_or_else(|| panic!("{member} is emitted"));
    let RuntimeDeclarationKind::Transparent { body } = &declaration.kind else {
        panic!("{member} has an executable body");
    };
    body
}

/// Every subexpression of `expression`, preorder.
fn subexpressions(expression: &RuntimeExpr) -> Vec<&RuntimeExpr> {
    let mut out = Vec::new();
    let mut work = vec![expression];
    while let Some(expression) = work.pop() {
        out.push(expression);
        match expression {
            RuntimeExpr::CheckedBracketFinalizer { body, .. }
            | RuntimeExpr::CheckedJoinSite { body, .. }
            | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
            | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
            | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
            | RuntimeExpr::CheckedComputationalIHInvocation { body, .. }
            | RuntimeExpr::Closure { body, .. } => work.push(body),
            RuntimeExpr::Project { record, .. } => work.push(record),
            RuntimeExpr::LexicalClosure { captures, body, .. } => {
                work.extend(captures);
                work.push(body);
            }
            RuntimeExpr::Call { callee, args } => {
                work.push(callee);
                work.extend(args);
            }
            RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
                work.extend(args)
            }
            RuntimeExpr::Record { fields } => work.extend(fields.iter().map(|(_, value)| value)),
            RuntimeExpr::Let { value, body } => {
                work.push(value);
                work.push(body);
            }
            RuntimeExpr::If {
                scrutinee,
                then_expr,
                else_expr,
            } => {
                work.push(scrutinee);
                work.push(then_expr);
                work.push(else_expr);
            }
            RuntimeExpr::Match {
                scrutinee, cases, ..
            } => {
                work.push(scrutinee);
                work.extend(cases.iter().map(|case| &case.body));
            }
            RuntimeExpr::ComputationalMatch {
                scrutinee, cases, ..
            } => {
                work.push(scrutinee);
                work.extend(cases.iter().map(|case| &case.body));
            }
            RuntimeExpr::Value(_)
            | RuntimeExpr::Var(_)
            | RuntimeExpr::DeclarationRef { .. }
            | RuntimeExpr::ImportedDeclarationRef { .. }
            | RuntimeExpr::Effect { .. }
            | RuntimeExpr::Trap(_) => {}
        }
    }
    out
}

/// The argument lists of every call of `member`'s emission in `expression`.
fn calls_of<'a>(expression: &'a RuntimeExpr, member: &str) -> Vec<&'a [RuntimeExpr]> {
    subexpressions(expression)
        .into_iter()
        .filter_map(|expression| match expression {
            RuntimeExpr::Call { callee, args } => match callee.as_ref() {
                RuntimeExpr::DeclarationRef { symbol }
                    if symbol.ends_with(&format!("::{member}")) =>
                {
                    Some(args.as_slice())
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The inert dead-position placeholder, the erased-field immediate.
fn is_placeholder(argument: Option<&RuntimeExpr>) -> bool {
    matches!(
        argument,
        Some(RuntimeExpr::Value(RuntimeValue::Bool(false)))
    )
}

fn is_force(expression: &RuntimeExpr) -> bool {
    matches!(expression, RuntimeExpr::Call { callee, args }
        if args.is_empty() && matches!(callee.as_ref(), RuntimeExpr::Var(_)))
}

const REP2: &str =
    "proc rep2 (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n {
    Zero |-> host_bind FullAccess ExitCode ExitCode act (\\_c. act);
    Suc m |-> host_bind FullAccess (Result IOError Unit) ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"r\")))
        (\\_r. rep2 m act)
  }
";

const IGN: &str =
    "proc ign (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n {
    Zero |-> host_pure FullAccess ExitCode (ExitCode.Failure 5);
    Suc m |-> ign m act
  }
";

// Promise class: durable invariant. MEASURED: in the checked signatures of
// three admitted recursive members, a formal typed `HostIO FullAccess ExitCode`
// and one typed through `const Act : Type = HostIO FullAccess ExitCode` are
// arity-0 thunk formals, and a formal typed `Nat -> HostIO FullAccess ExitCode`
// is not; the fuel formals are not. CLAIMED: the convention is decided from
// the checked type through transparent aliases, at arity 0 only.
// THE GAP: one alias layer and one arrow are witnessed, not every head.
#[test]
fn arity_zero_hostio_formals_classify_through_a_const_alias() {
    let members = "const Act : Type = HostIO FullAccess ExitCode
proc plain (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> plain m act }
proc aliased (n : Nat) (act : Act) : HostIO FullAccess ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> aliased m act }
proc applied (n : Nat) (k : Nat -> HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n { Zero |-> k Zero; Suc m |-> applied m k }
";
    let call = "host_bind FullAccess ExitCode ExitCode (plain Zero (walk Zero argv0)) (\\_a. \
                host_bind FullAccess ExitCode ExitCode (aliased Zero (walk Zero argv0)) (\\_b. \
                applied Zero (\\f. walk f argv0)))";
    let preparation = prepare("thunk_alias_classification", program(members, call));
    let host_io = preparation.bracket_host_spine_for_test().host_io.clone();
    let (package, selection) = preparation.normalized_host_body_view_input_for_test();
    let semantic = &package.artifact.semantic;
    let root = selection.target_symbol.clone();
    assert!(
        root.to_string().ends_with("::main"),
        "the host view is rooted at main: {root}"
    );
    let validated = checked_core::validated_checked_core_package(package).expect("a sound package");
    let declarations = checked_host_declaration_closure(validated, selection, &root)
        .expect("the root's checked closure decodes");
    let formals = |member: &str| {
        let (symbol, declaration) = declarations
            .iter()
            .find(|(symbol, _)| symbol.to_string().ends_with(&format!("::{member}")))
            .unwrap_or_else(|| panic!("{member} is in the root's closure"));
        thunk_host_formals(semantic, symbol, declaration, &host_io)
            .expect("the signature classifies")
    };
    assert_eq!(
        formals("plain"),
        BTreeSet::from([1]),
        "HostIO FullAccess ExitCode"
    );
    assert_eq!(
        formals("aliased"),
        BTreeSet::from([1]),
        "const alias of HostIO FullAccess ExitCode"
    );
    assert_eq!(
        formals("applied"),
        BTreeSet::new(),
        "Nat -> HostIO FullAccess ExitCode"
    );
}

// Promise class: durable invariant. MEASURED: in the lowered t2 program,
// rep2's body forces its formal exactly twice, each a zero-argument Call on
// a Var (the bind scrutinee and the Ret body); its self call passes the
// formal as a bare Var; main's call passes one LexicalClosure with no
// params. CLAIMED: both R2 force sites, the R1 pass-through and the R1 fresh
// form. THE GAP: one recursion shape; the stream parity is the ken-cli row.
#[test]
fn t2_forces_twice_passes_through_and_builds_one_fresh_closure() {
    let preparation = prepare(
        "thunk_t2_structure",
        program(REP2, "rep2 (Suc (Suc Zero)) (walk Zero argv0)"),
    );
    let program = preparation.runtime_program();
    let rep2 = member_body(program, "rep2");
    let forces = subexpressions(rep2)
        .into_iter()
        .filter(|e| is_force(e))
        .count();
    assert_eq!(
        forces, 2,
        "rep2 forces act at the bind scrutinee and at the Ret body: {rep2:#?}"
    );
    let self_calls = calls_of(rep2, "rep2");
    assert_eq!(self_calls.len(), 1, "one self call: {rep2:#?}");
    assert!(
        matches!(self_calls[0].last(), Some(RuntimeExpr::Var(_))),
        "the self call passes act as a bare Var: {:?}",
        self_calls[0]
    );
    let main = member_body(program, "main");
    let root_calls = calls_of(main, "rep2");
    assert_eq!(root_calls.len(), 1, "main calls rep2 once: {main:#?}");
    let fresh = root_calls[0]
        .iter()
        .filter(|argument| {
            matches!(argument, RuntimeExpr::LexicalClosure { params, .. } if params.is_empty())
        })
        .count();
    assert_eq!(
        fresh, 1,
        "main passes one zero-param closure: {:?}",
        root_calls[0]
    );
}

// Promise class: durable invariant. MEASURED: `ign` never forces its HostIO
// formal, so main's call and ign's self call both pass the inert placeholder
// at that position, no LexicalClosure is built in main, and the preparation
// completes native object emission (no N0001 closure-boundary refusal).
// CLAIMED: a dead thunk position lowers to the placeholder and reaches the
// declared unit. THE GAP: one dead position, reached directly and by a
// self pass-through.
#[test]
fn a_dead_thunk_position_passes_the_placeholder_through_the_declared_unit() {
    let preparation = prepare(
        "thunk_dead_placeholder",
        program(IGN, "ign (Suc Zero) (walk (Suc Zero) argv0)"),
    );
    let program = preparation.runtime_program();
    let main = member_body(program, "main");
    let root_calls = calls_of(main, "ign");
    assert_eq!(root_calls.len(), 1, "main calls ign once: {main:#?}");
    assert!(is_placeholder(root_calls[0].last()), "{:?}", root_calls[0]);
    assert!(
        !subexpressions(main)
            .into_iter()
            .any(|e| matches!(e, RuntimeExpr::LexicalClosure { .. })),
        "no closure is built for a dead position: {main:#?}"
    );
    let ign = member_body(program, "ign");
    for arguments in calls_of(ign, "ign") {
        assert!(is_placeholder(arguments.last()), "{arguments:?}");
    }
    let output_dir = tempfile::tempdir().expect("private output directory");
    crate::compiler_driver::complete_native_program_preparation(
        preparation,
        output_dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .expect("the placeholder crosses into ign's declared unit");
}

fn refusal_lane(name: &str, source: String) -> (&'static str, String) {
    let error = match crate::compiler_driver::prepare_native_program_sources(
        name,
        vec![
            crate::compiler_driver::CompilerSource::new("src/main.ken", source)
                .with_roots(vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../catalog/packages")]),
        ],
    ) {
        Ok(_) => panic!("{name}: native preparation must refuse"),
        Err(error) => error,
    };
    match error {
        crate::compiler_driver::NativeProgramBuildError::Erasure(
            ErasureError::ExpressionLowering { symbol, lane, .. },
        ) => (lane, symbol.to_string()),
        other => panic!("{name}: expected an expression-lowering refusal, got {other}"),
    }
}

// Promise class: durable invariant. MEASURED: two programs whose live thunk
// position the native planner would not admit as a static closure formal
// refuse typed `host_thunk_formal_unadmitted` at the member that breaks the
// rule: `chg` replaces its forced formal with a fresh tree at its self call,
// and `fwd` passes its formal bare to `rep`'s live position. The forced-only
// controls `rep` and `j1`-shaped `ign` prepare. CLAIMED: the precheck fails
// closed before object emission for the changed-self and other-member arms.
// THE GAP: the captured-plus-other arm has no witness program here.
#[test]
fn unadmitted_live_thunk_positions_refuse_before_emission() {
    let rep = "proc rep (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> rep m act }
";
    let chg = "proc chg (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> chg m (host_pure FullAccess ExitCode (ExitCode.Failure 9)) }
";
    let fwd = "proc fwd (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n { Zero |-> rep n act; Suc m |-> fwd m act }
";
    let (lane, member) = refusal_lane(
        "thunk_unadmitted_changed_self",
        program(chg, "chg (Suc Zero) (walk Zero argv0)"),
    );
    assert_eq!(lane, "host_thunk_formal_unadmitted");
    assert!(member.ends_with("::chg"), "{member}");
    let (lane, member) = refusal_lane(
        "thunk_unadmitted_other_member",
        program(&format!("{rep}{fwd}"), "fwd (Suc Zero) (walk Zero argv0)"),
    );
    assert_eq!(lane, "host_thunk_formal_unadmitted");
    assert!(member.ends_with("::fwd"), "{member}");
    prepare(
        "thunk_admitted_rep",
        program(rep, "rep (Suc Zero) (walk Zero argv0)"),
    );
    prepare(
        "thunk_admitted_dead",
        program(IGN, "ign (Suc Zero) (walk (Suc Zero) argv0)"),
    );
}

const R5A: &str = "program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
data Box = MkBox Nat
fn rebox (b : Box) : Box = match b { MkBox k |-> MkBox (Suc k) }
proc rep (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n {
    Zero |-> act;
    Suc m |-> host_bind FullAccess (Result IOError Unit) ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"r\")))
        (\\_r. rep m act)
  }
proc go (fuel : Nat) (b : Box) : HostIO FullAccess ExitCode visits [Console] =
  match fuel {
    Zero |-> host_pure FullAccess ExitCode (ExitCode.Failure 10);
    Suc f |-> rep (Suc Zero) (go f (rebox b))
  }
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {
    MkProcessInput arguments _environment _cwd |-> match arguments {
      Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
      Cons _argv0 _rest |-> go (Suc (Suc Zero)) (MkBox Zero)
    }
  }
";

/// r5b: the same deferred call with the match under a lambda of its own.
fn r5b_source() -> String {
    R5A.replace(
        "proc go (fuel",
        "proc apply2 (n : Nat) (k : Nat -> HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n { Zero |-> k Zero; Suc m |-> apply2 m k }
proc go (fuel",
    )
    .replace(
        "Suc f |-> rep (Suc Zero) (go f (rebox b))",
        "Suc f |-> rep (Suc Zero) (apply2 Zero (\\_u. go f (rebox b)))",
    )
}

fn is_runtime_match(expression: &RuntimeExpr) -> bool {
    matches!(
        expression,
        RuntimeExpr::Match { .. } | RuntimeExpr::ComputationalMatch { .. }
    )
}

fn declaration_named<'a>(
    program: &'a ken_runtime::RuntimeProgram,
    member: &str,
) -> &'a ken_runtime::RuntimeDeclaration {
    program
        .declarations
        .iter()
        .find(|declaration| declaration.symbol.ends_with(&format!("::{member}")))
        .unwrap_or_else(|| panic!("{member} is emitted"))
}

fn oriented_plan(
    program: &ken_runtime::RuntimeProgram,
) -> ken_runtime::OrientedSubcontinuationPlanV1 {
    let bytes = program
        .erased_core
        .metadata
        .checked_core
        .metadata
        .iter()
        .find(|(symbol, _)| symbol.ends_with("::OrientedSubcontinuationPlanV1"))
        .map(|(_, bytes)| bytes)
        .expect("the native preparation carries its oriented plan");
    ken_runtime::OrientedSubcontinuationPlanV1::decode(bytes).expect("the oriented plan decodes")
}

/// The one lifted declaration built by `builder` and the closure that calls
/// it, after checking the R6 shape both ends must have.
fn single_lift<'a>(
    program: &'a ken_runtime::RuntimeProgram,
    builder: &str,
) -> &'a ken_runtime::RuntimeDeclaration {
    let builder_symbol = declaration_named(program, builder).symbol.clone();
    let lifts = program
        .declarations
        .iter()
        .filter(|declaration| declaration.symbol.contains("#thunk"))
        .collect::<Vec<_>>();
    assert_eq!(lifts.len(), 1, "one lifted thunk declaration");
    let lift = lifts[0];
    assert!(
        lift.symbol.starts_with(&format!("{builder_symbol}#thunk")),
        "the lift is named after its builder: {}",
        lift.symbol
    );
    let RuntimeDeclarationKind::Transparent {
        body:
            RuntimeExpr::Closure {
                captures: seed_captures,
                params,
                ..
            },
    } = &lift.kind
    else {
        panic!(
            "the lift is a transparent closure declaration: {:?}",
            lift.kind
        );
    };
    assert!(seed_captures.is_empty(), "the lift captures nothing");
    let depth = params.len();
    let RuntimeDeclarationKind::Transparent { body } = &declaration_named(program, builder).kind
    else {
        panic!("{builder} has an executable body");
    };
    let thunks = subexpressions(body)
        .into_iter()
        .filter_map(|expression| match expression {
            RuntimeExpr::LexicalClosure {
                captures,
                params,
                body,
            } if params.is_empty() => Some((captures, body)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(thunks.len(), 1, "one fresh thunk in {builder}");
    let (captures, call) = thunks[0];
    let vars = |expressions: &[RuntimeExpr]| {
        expressions
            .iter()
            .map(|expression| match expression {
                RuntimeExpr::Var(index) => Some(*index),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let frame = (0..depth as u32).map(Some).collect::<Vec<_>>();
    assert_eq!(
        vars(captures),
        frame,
        "the thunk captures the caller frame Var(0)..Var(d-1)"
    );
    let RuntimeExpr::Call { callee, args } = call.as_ref() else {
        panic!("the thunk body is a call: {call:?}");
    };
    assert!(
        matches!(callee.as_ref(), RuntimeExpr::DeclarationRef { symbol } if *symbol == lift.symbol),
        "the thunk only calls the lift: {callee:?}"
    );
    assert_eq!(
        vars(args),
        frame.iter().rev().cloned().collect::<Vec<_>>(),
        "the frame is passed outermost-first"
    );
    lift
}

// Promise class: durable invariant. MEASURED: in the lowered r5a and r5b
// programs, go's fresh thunk is one zero-param LexicalClosure capturing
// Var(0)..Var(d-1) whose body is only a Call of the lifted declaration on
// that frame reversed; the lift is one transparent Closure declaration with
// d parameters and no captures, and it holds the thunk's match; it carries
// Supported lowerability on its own entry and in the package map, and is in
// neither erased_core.symbols nor runtime_declaration_targets. CLAIMED: a
// fresh thunk body is lowered as its own declaration, reached from its
// builder only through that call. THE GAP: one thunk site per program, and
// these matches plan no oriented frame (see the c3 witness below); the r5a
// and r5b ken-cli rows carry native/interpreter parity.
#[test]
fn r6_fresh_thunk_body_is_its_own_declaration() {
    for (name, source) in [
        ("thunk_r6_r5a", R5A.to_string()),
        ("thunk_r6_r5b", r5b_source()),
    ] {
        let preparation = prepare(name, source);
        let program = preparation.runtime_program();
        let lift = single_lift(program, "go");
        let RuntimeDeclarationKind::Transparent { body } = &lift.kind else {
            unreachable!("single_lift checked the kind");
        };
        assert!(
            subexpressions(body).into_iter().any(is_runtime_match),
            "{name}: the thunk's match is lowered inside the lift"
        );
        assert_eq!(
            lift.metadata.lowerability,
            Some(RuntimeLowerabilityStatus::Supported),
            "{name}: the lift's own lowerability entry"
        );
        assert_eq!(
            program.erased_core.metadata.lowerability.get(&lift.symbol),
            Some(&RuntimeLowerabilityStatus::Supported),
            "{name}: the package-map lowerability entry"
        );
        assert!(
            !program.erased_core.symbols.contains(&lift.symbol),
            "{name}"
        );
        assert!(
            !program
                .erased_core
                .metadata
                .runtime_declaration_targets
                .contains(&lift.symbol),
            "{name}"
        );
    }
}

// Promise class: durable invariant. MEASURED: a program whose main reaches a
// lifted thunk through a DeclarationRef and performs nothing (rep forces a
// `host_pure` tree) passes the runtime-IR evaluator's preflight, which checks
// a referenced declaration's lowerability in the package map only. CLAIMED:
// the evaluator accepts a reference to a lift, so native and evaluator
// admission agree on it. THE GAP: preflight only; the evaluator runs no
// HostIO entry, and a program that performs is refused there for its
// Effect nodes before any reference is checked.
#[test]
fn r6_evaluator_preflight_accepts_a_reference_to_a_lift() {
    let rep = "proc rep (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> rep m act }
";
    let preparation = prepare(
        "thunk_r6_evaluator",
        program(
            rep,
            "rep (Suc Zero) (host_pure FullAccess ExitCode (ExitCode.Failure 7))",
        ),
    );
    let program = preparation.runtime_program();
    single_lift(program, "main");
    ken_runtime::reject_runtime_ir_program_blockers(program)
        .unwrap_or_else(|error| panic!("the evaluator preflight accepts the lift: {error}"));
}

/// A fresh thunk whose body holds matches that use their own computational
/// IH: a nested-inductive structural result, local to the thunk.
fn c3_source() -> String {
    program(
        "data Bag (a : Type) : Type where {
  Empty : Bag a;
  One : a -> Bag a;
  Join : Bag a -> Bag a -> Bag a
}
data LiftRose = LiftLeaf | LiftNode (Bag LiftRose)
fn roseOf (xs : List Bytes) : LiftRose = match xs {
  Nil |-> LiftNode (One LiftRose LiftLeaf);
  Cons _x _xs |-> LiftLeaf
}
proc rep (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n {
    Zero |-> act;
    Suc m |-> host_bind FullAccess (Result IOError Unit) ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"r\")))
        (\\_r. rep m act)
  }
",
        "rep (Suc Zero) (match roseOf _rest { LiftLeaf |-> walk Zero argv0; LiftNode b |-> match b { \
         Empty |-> walk (Suc Zero) argv0; One x |-> recursive result for x; \
         Join xs _ys |-> recursive result for xs } })",
    )
}

// Promise class: durable invariant. MEASURED: in the planned c3 program the
// oriented frames of the thunk's two IH-using matches name the lifted
// declaration; at least one is a DistinguishedRoot and every other one's
// parent is a frame of the same lift; no frame filed under main lies on the
// thunk's checked path; each lifted-host IH slot names the lift as its
// declaration and as its target owner. CLAIMED: a fresh thunk body's frames
// open their own segment under the lift and never file under, or reach into,
// the caller's frames (the unlifted body yielded
// host_thunk_body_oriented_match or, with R5, oriented_segment_split). THE
// GAP: measured on the plan; no ken-cli row emits this program.
#[test]
fn r6_lifted_frames_open_their_own_segment() {
    let preparation = prepare("thunk_r6_c3", c3_source());
    let program = preparation.runtime_program();
    let lift = single_lift(program, "main");
    let plan = oriented_plan(program);
    let lifted = plan
        .frames
        .iter()
        .filter(|frame| frame.declaration == lift.symbol)
        .collect::<Vec<_>>();
    assert!(
        lifted.len() >= 2,
        "the thunk's matches are framed under the lift: {lifted:?}"
    );
    assert!(lifted
        .iter()
        .any(|frame| frame.control_witness
            == ken_runtime::OrientedControlWitnessV1::DistinguishedRoot));
    for frame in &lifted {
        if let ken_runtime::OrientedControlWitnessV1::ParentFrame(parent) = frame.control_witness {
            assert!(
                lifted.iter().any(|candidate| candidate.frame_id == parent),
                "a lifted frame's parent is in the same lift: {frame:?}"
            );
        }
    }
    let thunk_path = lift
        .symbol
        .rsplit("#thunk")
        .next()
        .expect("the lift spells its path")
        .split('.')
        .map(|step| step.parse::<u64>().expect("a path step"))
        .collect::<Vec<_>>();
    let main = declaration_named(program, "main").symbol.clone();
    assert!(
        plan.frames
            .iter()
            .filter(|frame| frame.declaration == main)
            .all(|frame| !frame.checked_occurrence_path.starts_with(&thunk_path)),
        "no frame on the thunk's path files under its builder"
    );
    assert!(
        !plan.computational_ih_slots.is_empty(),
        "the thunk's IH slots are planned"
    );
    for slot in &plan.computational_ih_slots {
        assert_eq!(
            slot.declaration, lift.symbol,
            "a lifted IH slot names the lift"
        );
        if let ken_runtime::CheckedComputationalIHSlotTarget::LiftedHost { owner, .. } =
            &slot.target
        {
            assert_eq!(owner, &lift.symbol, "a lifted-host target names the lift");
        }
    }
}

const P6: &str = "program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
data Bag (a : Type) : Type where {
  Empty : Bag a;
  One : a -> Bag a;
  Join : Bag a -> Bag a -> Bag a
}
data LiftRose = LiftLeaf | LiftNode (Bag LiftRose)
fn roseOf (xs : List Bytes) : LiftRose = match xs {
  Nil |-> LiftNode (One LiftRose LiftLeaf);
  Cons _x _xs |-> LiftLeaf
}
proc rep (n : Nat) (act : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match n {
    Zero |-> act;
    Suc m |-> host_bind FullAccess (Result IOError Unit) ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"r\")))
        (\\_r. rep m act)
  }
proc walkr (r : LiftRose) : HostIO FullAccess ExitCode visits [Console] =
  match r {
    LiftLeaf |-> host_pure FullAccess ExitCode (ExitCode.Failure 3);
    LiftNode b |-> match b {
      Empty |-> host_pure FullAccess ExitCode (ExitCode.Failure 41);
      One x |-> rep (Suc Zero) (recursive result for x);
      Join xs _ys |-> recursive result for xs
    }
  }
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {
    MkProcessInput arguments _environment _cwd |-> match arguments {
      Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
      Cons _argv0 rest |-> walkr (roseOf rest)
    }
  }
";

// Promise class: durable invariant. MEASURED: p6, whose fresh thunk is the
// structural result of an enclosing nested-inductive match, refuses typed
// `host_thunk_body_enclosing_ih` at erasure. CLAIMED: a thunk body reading an
// enclosing frame's computational IH slot is never lifted (base 8c894a83
// refuses this program too, so the refusal keeps its behaviour). THE GAP: the
// IH read as a bare slot; an IH call head under the thunk is classified by
// the same walk but has no program here.
#[test]
fn r6_thunk_body_reading_an_enclosing_ih_refuses() {
    let (lane, _) = refusal_lane("thunk_r6_p6", P6.to_string());
    assert_eq!(lane, "host_thunk_body_enclosing_ih");
}

// Promise class: durable invariant. MEASURED: admission writes one Supported
// status to the lift's own entry and to the package map, and refuses typed
// `lifted_thunk_symbol_collision`, adding nothing, when the symbol is
// already a declaration or already in the package map. CLAIMED: the two
// lowerability planes cannot disagree, and a spelling collision from any
// name source fails closed. THE GAP: direct calls; no source program
// collides.
#[test]
fn r6_lift_admission_writes_both_planes_and_refuses_a_collision() {
    let lifted = StableSymbol::declaration("pkg", &[], "go#thunk1.1");
    let declaration = |symbol: &str| RuntimeDeclaration {
        symbol: symbol.to_string(),
        kind: RuntimeDeclarationKind::Transparent {
            body: RuntimeExpr::Closure {
                captures: Vec::new(),
                params: Vec::new(),
                body: Box::new(RuntimeExpr::Value(RuntimeValue::Bool(true))),
            },
        },
        metadata: RuntimeSymbolMetadata::empty(),
    };
    let mut declarations = Vec::new();
    let mut lowerability = BTreeMap::new();
    admit_lifted_thunk_declaration(
        &mut declarations,
        &mut lowerability,
        &lifted,
        declaration(&lifted.to_string()),
    )
    .expect("a fresh lift is admitted");
    assert_eq!(declarations.len(), 1);
    assert_eq!(
        declarations[0].metadata.lowerability,
        Some(RuntimeLowerabilityStatus::Supported)
    );
    assert_eq!(
        lowerability.get(&lifted.to_string()),
        Some(&RuntimeLowerabilityStatus::Supported)
    );

    let collision = |result: Result<(), ErasureError>| match result {
        Err(ErasureError::ExpressionLowering { lane, .. }) => lane,
        other => panic!("expected a typed collision, got {other:?}"),
    };
    assert_eq!(
        collision(admit_lifted_thunk_declaration(
            &mut declarations,
            &mut lowerability,
            &lifted,
            declaration(&lifted.to_string()),
        )),
        "lifted_thunk_symbol_collision"
    );
    assert_eq!(declarations.len(), 1, "a refused admission adds nothing");
    let mut only_mapped =
        BTreeMap::from([(lifted.to_string(), RuntimeLowerabilityStatus::Supported)]);
    let mut none = Vec::new();
    assert_eq!(
        collision(admit_lifted_thunk_declaration(
            &mut none,
            &mut only_mapped,
            &lifted,
            declaration(&lifted.to_string())
        )),
        "lifted_thunk_symbol_collision"
    );
    assert!(none.is_empty());
    assert_eq!(
        lifted_thunk_symbol(&StableSymbol::declaration("pkg", &[], "go"), &[1, 1]),
        lifted
    );
}

// Promise class: durable invariant. MEASURED: the free-variable scan that
// gates a lift finds a variable at or above the limit at top level, under a
// let, a closure's parameters and a lexical closure's captures, and in a
// match case body, and finds none when every free variable is below the
// limit. CLAIMED: a lifted body reading past its parameters refuses before
// emission instead of reading the caller's frame (evaluator) or out of range
// (Cranelift). THE GAP: correct lowering emits no such body, so the refusal
// itself has no source witness.
#[test]
fn r6_lift_free_variable_scan_respects_binders() {
    let var = RuntimeExpr::Var;
    assert_eq!(runtime_free_var_at_or_above(&var(2), 2, 0), Some(2));
    assert_eq!(runtime_free_var_at_or_above(&var(1), 2, 0), None);
    let under_let = RuntimeExpr::Let {
        value: Box::new(var(1)),
        body: Box::new(var(2)),
    };
    assert_eq!(runtime_free_var_at_or_above(&under_let, 2, 0), None);
    let past_let = RuntimeExpr::Let {
        value: Box::new(var(0)),
        body: Box::new(var(3)),
    };
    assert_eq!(runtime_free_var_at_or_above(&past_let, 2, 0), Some(2));
    let closure = RuntimeExpr::Closure {
        captures: Vec::new(),
        params: vec!["a".into(), "b".into()],
        body: Box::new(var(3)),
    };
    assert_eq!(runtime_free_var_at_or_above(&closure, 2, 0), None);
    let lexical = RuntimeExpr::LexicalClosure {
        captures: vec![var(1)],
        params: vec!["a".into()],
        body: Box::new(var(2)),
    };
    assert_eq!(
        runtime_free_var_at_or_above(&lexical, 2, 0),
        None,
        "body sees params then captures"
    );
    let lexical_leak = RuntimeExpr::LexicalClosure {
        captures: vec![var(2)],
        params: Vec::new(),
        body: Box::new(var(0)),
    };
    assert_eq!(
        runtime_free_var_at_or_above(&lexical_leak, 2, 0),
        Some(2),
        "a capture is read in the outer frame"
    );
    let matched = RuntimeExpr::Match {
        scrutinee: Box::new(var(0)),
        cases: vec![RuntimeMatchCase {
            constructor: "ctor:pkg::Box::MkBox".into(),
            binders: 1,
            body: var(3),
        }],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: String::new(),
        },
        borrowed_lane: BorrowedLaneAdmission::ByCaseFamily,
    };
    assert_eq!(runtime_free_var_at_or_above(&matched, 2, 0), Some(2));
}

// SOURCE: spec/10-kernel/14-inductive.md §3.2 (a nested argument contributes a
// lifted hypothesis to its method) and spec/30-surface/34-data-match.md §3.1.1.
// Promise class: durable invariant. MEASURED: over a computational case with
// two fields and one result for a container of children, a name past all three
// binders is free, and one at or below them is not: the scan reports it by its
// index outside the case, and the shift moves it and nothing the case binds.
// CLAIMED: both walks count a container's result as the binder lowering makes
// of it. THE GAP: no source program is known that reaches either walk with such
// a case, so the case is built here.
#[test]
fn r6_a_containers_result_is_a_binder_of_its_case() {
    let matched = |body: u32| RuntimeExpr::ComputationalMatch {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![RuntimeComputationalMatchCase {
            constructor: "ctor:pkg::Tree::Node".into(),
            argument_binders: 2,
            recursive_positions: Vec::new(),
            lifted_host_positions: vec![RuntimeLiftedHostPosition {
                source_position: 1,
                child_path: Vec::new(),
                owner: "decl:pkg::walk".into(),
                host_match_ordinal: 0,
            }],
            body: RuntimeExpr::Var(body),
        }],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: String::new(),
        },
    };
    assert_eq!(runtime_free_var_at_or_above(&matched(4), 2, 0), None);
    assert_eq!(runtime_free_var_at_or_above(&matched(5), 2, 0), Some(2));

    let shifted = |body: u32| match shift_runtime_vars(matched(body), 1, 0) {
        RuntimeExpr::ComputationalMatch { cases, .. } => match cases[0].body {
            RuntimeExpr::Var(index) => index,
            ref other => panic!("the shift changed the body: {other:?}"),
        },
        other => panic!("the shift changed the form: {other:?}"),
    };
    assert_eq!(shifted(2), 2, "the case binds this name");
    assert_eq!(shifted(3), 4);
}
