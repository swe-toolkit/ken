use super::*;

// LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT. Checked-source witnesses for the
// thunk convention: an arity-0 HostIO formal of an admitted recursive member
// is passed as a zero-param closure, forced only at R2 sites, and replaced by
// an inert placeholder at positions no path forces. The programs are inline,
// so no repository file is read beyond the catalog the imports resolve to.

const HEADER: &str = "program capabilities FS AFull
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
proc walk (fuel : Nat) (argv0 : Bytes) : HostIO AFull ExitCode visits [Console] =
  match fuel {
    Zero |-> host_bind AFull (Result IOError Unit) ExitCode
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"w\")))
        (\\r. match r { Err _e |-> host_pure AFull ExitCode (ExitCode.Failure 40); Ok _u |-> host_pure AFull ExitCode (ExitCode.Failure 3) });
    Suc smaller |-> walk smaller argv0
  }
";

fn program(members: &str, call: &str) -> String {
    format!(
        "{HEADER}{members}proc main (input : ProcessInput) (_caps : ProgramCaps AFull)
  : HostIO AFull ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _environment _cwd |-> match arguments {{
      Nil |-> host_pure AFull ExitCode ExitCode.Success;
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
    "proc rep2 (n : Nat) (act : HostIO AFull ExitCode) : HostIO AFull ExitCode visits [Console] =
  match n {
    Zero |-> host_bind AFull ExitCode ExitCode act (\\_c. act);
    Suc m |-> host_bind AFull (Result IOError Unit) ExitCode
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"r\")))
        (\\_r. rep2 m act)
  }
";

const IGN: &str =
    "proc ign (n : Nat) (act : HostIO AFull ExitCode) : HostIO AFull ExitCode visits [Console] =
  match n {
    Zero |-> host_pure AFull ExitCode (ExitCode.Failure 5);
    Suc m |-> ign m act
  }
";

// Promise class: durable invariant. MEASURED: in the checked signatures of
// three admitted recursive members, a formal typed `HostIO AFull ExitCode`
// and one typed through `const Act : Type = HostIO AFull ExitCode` are
// arity-0 thunk formals, and a formal typed `Nat -> HostIO AFull ExitCode`
// is not; the fuel formals are not. CLAIMED: the convention is decided from
// the checked type through transparent aliases, at arity 0 only.
// THE GAP: one alias layer and one arrow are witnessed, not every head.
#[test]
fn arity_zero_hostio_formals_classify_through_a_const_alias() {
    let members = "const Act : Type = HostIO AFull ExitCode
proc plain (n : Nat) (act : HostIO AFull ExitCode) : HostIO AFull ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> plain m act }
proc aliased (n : Nat) (act : Act) : HostIO AFull ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> aliased m act }
proc applied (n : Nat) (k : Nat -> HostIO AFull ExitCode) : HostIO AFull ExitCode visits [Console] =
  match n { Zero |-> k Zero; Suc m |-> applied m k }
";
    let call = "host_bind AFull ExitCode ExitCode (plain Zero (walk Zero argv0)) (\\_a. \
                host_bind AFull ExitCode ExitCode (aliased Zero (walk Zero argv0)) (\\_b. \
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
    let declarations = checked_host_declaration_closure(package, selection, &root)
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
        "HostIO AFull ExitCode"
    );
    assert_eq!(
        formals("aliased"),
        BTreeSet::from([1]),
        "const alias of HostIO AFull ExitCode"
    );
    assert_eq!(
        formals("applied"),
        BTreeSet::new(),
        "Nat -> HostIO AFull ExitCode"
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
    let rep = "proc rep (n : Nat) (act : HostIO AFull ExitCode) : HostIO AFull ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> rep m act }
";
    let chg = "proc chg (n : Nat) (act : HostIO AFull ExitCode) : HostIO AFull ExitCode visits [Console] =
  match n { Zero |-> act; Suc m |-> chg m (host_pure AFull ExitCode (ExitCode.Failure 9)) }
";
    let fwd = "proc fwd (n : Nat) (act : HostIO AFull ExitCode) : HostIO AFull ExitCode visits [Console] =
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

const R5A: &str = "program capabilities FS AFull
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
data Box = MkBox Nat
fn rebox (b : Box) : Box = match b { MkBox k |-> MkBox (Suc k) }
proc rep (n : Nat) (act : HostIO AFull ExitCode) : HostIO AFull ExitCode visits [Console] =
  match n {
    Zero |-> act;
    Suc m |-> host_bind AFull (Result IOError Unit) ExitCode
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"r\")))
        (\\_r. rep m act)
  }
proc go (fuel : Nat) (b : Box) : HostIO AFull ExitCode visits [Console] =
  match fuel {
    Zero |-> host_pure AFull ExitCode (ExitCode.Failure 10);
    Suc f |-> rep (Suc Zero) (go f (rebox b))
  }
proc main (input : ProcessInput) (_caps : ProgramCaps AFull)
  : HostIO AFull ExitCode visits [FS, Console] =
  match input {
    MkProcessInput arguments _environment _cwd |-> match arguments {
      Nil |-> host_pure AFull ExitCode ExitCode.Success;
      Cons _argv0 _rest |-> go (Suc (Suc Zero)) (MkBox Zero)
    }
  }
";

fn is_runtime_match(expression: &RuntimeExpr) -> bool {
    matches!(
        expression,
        RuntimeExpr::Match { .. } | RuntimeExpr::ComputationalMatch { .. }
    )
}

// Promise class: durable invariant. MEASURED: in the lowered r5a program,
// go's fresh thunk for rep is one zero-param LexicalClosure whose captures
// are the lexical prefix Var(0)..Var(d-1) followed by exactly one hoisted
// value that is the lowered `rebox b` match, and whose body holds no runtime
// match. CLAIMED: the pure match argument is evaluated at closure creation
// and the body reads it from its capture slot. THE GAP: one hoisted
// argument at one recursive head; the r5a ken-cli row carries the parity.
#[test]
fn r5_hoisted_match_is_a_capture_and_leaves_the_thunk_body() {
    let preparation = prepare("thunk_r5_hoist", R5A.to_string());
    let go = member_body(preparation.runtime_program(), "go");
    let closures = subexpressions(go)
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
    assert_eq!(closures.len(), 1, "one fresh thunk in go: {go:#?}");
    let (captures, body) = closures[0];
    let (hoisted, lexical) = captures.split_last().expect("the closure captures");
    for (index, capture) in lexical.iter().enumerate() {
        assert!(
            matches!(capture, RuntimeExpr::Var(var) if *var as usize == index),
            "lexical capture {index} is Var({index}): {captures:?}"
        );
    }
    assert!(
        subexpressions(hoisted).into_iter().any(is_runtime_match),
        "the extra capture is the hoisted match: {hoisted:#?}"
    );
    assert!(
        !subexpressions(body).into_iter().any(is_runtime_match),
        "the thunk body reads the capture instead of lowering the match: {body:#?}"
    );
}
