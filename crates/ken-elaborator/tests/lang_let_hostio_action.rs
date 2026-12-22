//! Spec 36 §2.4, production checked-core pins for sequenced local lets.
//! Promise class: durable invariant. MEASURED: checked ITree and bind IDs
//! occur at the elaborated term, with one Ret inside an inferred pure-body
//! continuation. CLAIMED: a performed RHS is not lowered as ordinary Let.
//! THE GAP: these declarations do not exhaust all effect rows; CLI tests
//! independently observe execution order. A closed ambient-row proc with a
//! non-tree written result now returns a tree; FS, open rows and arrow-valued
//! results retain the narrowed non-tree refusal. An RHS whose effect comes
//! only from a local
//! binder's latent row (for example a callback parameter `f : A ->[E] B`
//! applied as `f a`) is not classified as performing, because the shared
//! row plane (`infer_expr_row_type`) does not yet carry local latent rows
//! (36 §1.2 `latent(typeof(Γ,f))`). Such a let behaves exactly as on the
//! base. The same plane gap makes the effect-escape gate accept those calls;
//! both are closed by `LANG-EFFECT-ROW-LOCAL-LATENT`, not by this WP.

#[path = "support/catalog_roots.rs"]
mod catalog_roots;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, Term};

fn selected_env(imports: &[(&str, &str)]) -> ElabEnv {
    let mut env = ElabEnv::new().expect("checked prelude");
    for &(module, names) in imports {
        catalog_roots::load(&mut env, module);
        env.elaborate_file(&format!("import {module} ({names})"))
            .unwrap_or_else(|error| panic!("select {module} ({names}): {error:?}"));
    }
    env
}

fn checked_def<'a>(env: &'a ElabEnv, id: ken_kernel::GlobalId) -> (&'a Term, &'a Term) {
    let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(id) else {
        panic!("the declaration must be a checked transparent definition")
    };
    (ty, body)
}

fn space_initial_body<'a>(env: &'a ElabEnv, space: &str) -> &'a Term {
    let id = env
        .space_initial_state(space)
        .expect("space registers its checked initial-state definition");
    checked_def(env, id).1
}

fn spine(mut term: &Term) -> (&Term, Vec<&Term>) {
    let mut args = Vec::new();
    while let Term::App(function, argument) = term {
        args.push(argument.as_ref());
        term = function;
    }
    args.reverse();
    (term, args)
}

fn assert_value_bound_write<'a>(env: &ElabEnv, term: &'a Term) -> &'a Term {
    let Term::Let { val, body, .. } = term else {
        panic!("a proposition binds its tree as a value, got {term:?}")
    };
    let (first_head, _) = spine(val);
    assert!(
        matches!(first_head, Term::Const { id, .. } if *id == env.globals["write"]),
        "the ordinary let holds the first checked write as a value"
    );
    let (body_head, _) = spine(body);
    assert!(
        !matches!(body_head, Term::Const { id, .. } if *id == env.prelude_env.bind_id)
            && !matches!(body_head, Term::Constructor { id, .. } if *id == env.prelude_env.ret_id),
        "the proposition is neither bind- nor Ret-embedded"
    );
    body
}

fn assert_bind<'a>(env: &ElabEnv, term: &'a Term) -> Vec<&'a Term> {
    let (head, args) = spine(term);
    assert!(
        matches!(head, Term::Const { id, .. } if *id == env.prelude_env.bind_id),
        "expected the registered bind identity, got {head:?}"
    );
    assert_eq!(args.len(), 6, "bind has (e, resp, a, b, t, f)");
    args
}

#[test]
fn checked_and_inferred_performed_lets_emit_bind_with_ret_only_for_pure_infer_body() {
    let mut env = selected_env(&[("Capability.Console.Text", "IO, write")]);
    let checked = env
        .elaborate_decl(
            "proc checked : IO (Result IOError Unit) visits [Console] = \
         let r = write ConsoleStream.Stdout (bytes_encode \"a\") in \
         write ConsoleStream.Stdout (bytes_encode \"b\")",
        )
        .expect("checked tree continuation");
    let (_, checked_body) = checked_def(&env, checked);
    let checked_args = assert_bind(&env, checked_body);
    let Term::Lam(_, checked_continuation) = checked_args[5] else {
        panic!("bind's continuation must be a lambda")
    };
    let (checked_head, _) = spine(checked_continuation);
    assert!(
        !matches!(checked_head, Term::Constructor { id, .. } if *id == env.prelude_env.ret_id),
        "an already-tree-typed checked continuation must not get another Ret"
    );

    let inferred = env
        .elaborate_decl(
            "proc inferred visits [Console] = \
         let r = write ConsoleStream.Stdout (bytes_encode \"a\") in MkUnit",
        )
        .expect("infer the result as an ITree with a pure-body Ret");
    let (inferred_ty, inferred_body) = checked_def(&env, inferred);
    let (tree_head, tree_args) = spine(inferred_ty);
    assert!(matches!(tree_head, Term::IndFormer { id, .. } if *id == env.prelude_env.itree_id));
    assert_eq!(tree_args.len(), 3);
    let inferred_args = assert_bind(&env, inferred_body);
    let Term::Lam(_, inferred_continuation) = inferred_args[5] else {
        panic!("bind's continuation must be a lambda")
    };
    let (ret_head, ret_args) = spine(inferred_continuation);
    assert!(matches!(ret_head, Term::Constructor { id, .. } if *id == env.prelude_env.ret_id));
    assert_eq!(
        ret_args.len(),
        4,
        "Ret must wrap the pure body exactly once"
    );
}

/// Promise class: durable invariant (36 §2.4). A performing tree in a
/// refinement's Ω predicate is a value under study, not an action to run.
/// The exact QA counterexample must remain a checked ordinary Let in the
/// admitted parameter type, even when its declaration context carries rows.
#[test]
fn refinement_predicate_let_retains_value_binding_under_checked_rows() {
    let mut env = selected_env(&[("Capability.Console.Text", "write")]);
    let id = env
        .elaborate_decl(
            "fn f (x : { n : Int | let t = write ConsoleStream.Stdout (bytes_encode \"a\") \
         in Equal Int n n }) : Int = 0",
        )
        .expect("proof-position tree remains a value");
    let (ty, _) = checked_def(&env, id);
    let Term::Pi(domain, _) = ty else {
        panic!("f has one explicit parameter")
    };
    let Term::Sigma(_, predicate) = domain.as_ref() else {
        panic!("a refinement parameter is a subset Sigma")
    };
    assert_value_bound_write(&env, predicate);
}

/// Promise class: durable invariant. A requires assumption is Ω-valued at
/// the same row-installed declaration boundary as a refinement predicate.
#[test]
fn requires_proposition_let_retains_value_binding_under_checked_rows() {
    let mut env = selected_env(&[("Capability.Console.Text", "write")]);
    let id = env
        .elaborate_decl(
            "fn g (n : Int) : Int requires \
         let t = write ConsoleStream.Stdout (bytes_encode \"a\") \
         in Equal Int n n = n",
        )
        .expect("requires holds the action as a value");
    let (ty, _) = checked_def(&env, id);
    let Term::Pi(_, rest) = ty else {
        panic!("g has an Int parameter")
    };
    let Term::Pi(requirement, _) = rest.as_ref() else {
        panic!("requires adds a proof parameter")
    };
    assert_value_bound_write(&env, requirement);
}

/// Promise class: durable invariant (36 §2.5). MEASURED: three nonempty,
/// closed ambient rows elaborate their written Int result as checked trees,
/// using the row's registered single-label signature or the shared AmbientOp
/// signature, and return Int via one Ret. CLAIMED: non-tree result procs
/// return the appropriate action tree rather than an ordinary Int or a
/// function. THE GAP: this isolates signatures, not every inclusion or
/// recursive consumer; separate CLI output and let pins cover those seams.
#[test]
fn ambient_non_tree_results_use_clock_entropy_and_multilabel_signatures() {
    let mut env = ElabEnv::new().expect("checked prelude");
    for (name, row, op, response) in [
        ("clock_value", "Clock", "ClockOp", "clock_resp"),
        ("entropy_value", "Entropy", "EntropyOp", "entropy_resp"),
        ("mixed_value", "Console, Clock", "AmbientOp", "ambient_resp"),
    ] {
        let id = env
            .elaborate_decl(&format!("proc {name} : Int visits [{row}] = 1"))
            .expect("the returned non-tree value is wrapped in the declared row's tree");
        let (ty, core) = checked_def(&env, id);
        let (head, args) = spine(ty);
        assert!(
            matches!(head, Term::IndFormer { id, .. } if *id == env.prelude_env.itree_id),
            "{name}: the result is one ITree"
        );
        assert_eq!(args.len(), 3);
        assert!(
            matches!(args[0], Term::IndFormer { id, .. } | Term::Const { id, .. }
            if *id == env.globals[op]),
            "{name}: selected operation signature"
        );
        assert_eq!(
            args[1],
            &Term::const_(env.globals[response], vec![]),
            "{name}: selected response signature"
        );
        assert_eq!(
            args[2],
            &Term::const_(env.globals["Int"], vec![]),
            "{name}: the written result is preserved"
        );
        let (head, args) = spine(core);
        assert!(
            matches!(head, Term::Constructor { id, .. } if *id == env.prelude_env.ret_id),
            "{name}: returned value is wrapped once"
        );
        assert_eq!(args.len(), 4);
        assert_eq!(args[2], &Term::const_(env.globals["Int"], vec![]));
    }
}

/// Assert the checked result signature, not the surface spelling of its row.
fn assert_non_tree_signature(
    env: &ElabEnv,
    name: &str,
    operation: &str,
    response: &str,
    result: &str,
) {
    let (ty, _) = checked_def(env, env.globals[name]);
    let (head, args) = spine(ty);
    assert!(
        matches!(head, Term::IndFormer { id, .. } if *id == env.prelude_env.itree_id),
        "{name}: checked type must be one ITree"
    );
    assert_eq!(
        args.len(),
        3,
        "{name}: ITree takes operation, response, result"
    );
    let (operation_head, _) = spine(args[0]);
    assert!(
        matches!(operation_head, Term::IndFormer { id, .. } | Term::Const { id, .. }
            if *id == env.globals[operation]),
        "{name}: checked operation signature must be {operation}"
    );
    assert_eq!(
        args[1],
        &Term::const_(env.globals[response], vec![]),
        "{name}: checked response signature must be {response}"
    );
    assert!(
        matches!(args[2], Term::IndFormer { id, .. } | Term::Const { id, .. }
            if *id == env.globals[result]),
        "{name}: checked result type must be {result}"
    );
}

/// Promise class: durable invariant (36 §2.4). MEASURED: three Strict source
/// clients have their checked host_clock, host_entropy and ambient_clock
/// inclusion heads beneath bind; entropy_value has the EntropyOp/entropy_resp
/// signature, and clock_to_ambient has the AmbientOp/ambient_resp signature.
/// CLAIMED: each supported inclusion is applied before sequencing, without
/// reinterpreting the source signature. THE GAP: these checked-core trees do
/// not run host observations; the CLI Console pin separately observes order.
#[test]
fn clock_entropy_and_multilabel_inclusions_use_checked_helpers() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    for (name, source, inject) in [
        (
            "clock_to_host",
            "import Capability.Time.WallClock (wall_now)\n\
             import Capability.Process.Exit (host_pure)\n\
             proc clock_to_host : HostIO APartial Instant visits [Clock] = \
             let x = wall_now in host_pure APartial Instant x",
            "host_clock",
        ),
        (
            "entropy_to_host",
            "import Capability.Process.Exit (host_pure)\n\
             proc entropy_value : Int visits [Entropy] = 1\n\
             proc entropy_to_host : HostIO APartial Int visits [Entropy] = \
             let x = entropy_value in host_pure APartial Int x",
            "host_entropy",
        ),
        (
            "clock_to_ambient",
            "import Capability.Time.WallClock (wall_now)\n\
             proc clock_to_ambient : Instant visits [Console, Clock] = \
             let x = wall_now in x",
            "ambient_clock",
        ),
    ] {
        let mut env = ElabEnv::new().expect("checked prelude");
        env.elaborate_isolated_file_strict_v1(&[root.clone()], source)
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let id = env.globals[name];
        if name == "entropy_to_host" {
            assert_non_tree_signature(&env, "entropy_value", "EntropyOp", "entropy_resp", "Int");
        }
        if name == "clock_to_ambient" {
            assert_non_tree_signature(&env, name, "AmbientOp", "ambient_resp", "Instant");
        }
        let (_, core) = checked_def(&env, id);
        let args = assert_bind(&env, core);
        let (head, _) = spine(args[4]);
        assert!(
            matches!(head, Term::Const { id, .. } if *id == env.globals[inject]),
            "{name}: RHS must use checked inclusion helper {inject}"
        );
    }
}

/// Promise class: durable invariant for 36 §2.4. A checked IO action
/// injected into a HostIO caller is sequenced exactly once by bind.
#[test]
fn valid_console_inclusion_injects_into_host_before_binding() {
    let mut env = selected_env(&[
        ("Capability.Console.Text", "write, print_line"),
        ("Capability.Process.Exit", "host_program"),
    ]);
    let id = env
        .elaborate_decl(
            "proc cross : HostIO APartial ExitCode visits [Console] = \
         let x = write ConsoleStream.Stdout (bytes_encode \"a\") in \
           host_program APartial (print_line \"b\")",
        )
        .expect("checked IO->HostIO inclusion");
    let (_, core) = checked_def(&env, id);
    let args = assert_bind(&env, core);
    let (head, _) = spine(args[4]);
    assert!(
        matches!(head, Term::Const { id, .. } if *id == env.globals["host_console"]),
        "the action is injected at the caller's checked prelude identity"
    );
}

/// Promise class: durable fail-closed boundary (36 §2.5). An FS label
/// cannot inject into a declared IO tree. Refuse the declaration before
/// attempting to sequence its body into IO.
#[test]
fn fs_row_cannot_inject_into_declared_io_result() {
    let mut env = selected_env(&[
        ("Capability.Console.Text", "IO"),
        ("Capability.Filesystem.Authority", "readFile"),
    ]);
    let error = env
        .elaborate_decl(
            "proc cross (cap : Cap APartial) : IO (Result FileError Bytes) \
               visits [FS, Console] = \
             let x = readFile APartial cap (bytes_encode \"p\") in \
               ITree.Ret ConsoleOp console_resp (Result FileError Bytes) x",
        )
        .expect_err("FS has no summand in IO");
    assert!(
        matches!(error, ElabError::TypeMismatch { reason, .. }
            if reason.contains("row label `FS` has no summand")),
        "the declaration must refuse FS before sequencing its body"
    );
}

/// Promise class: durable invariant. An annotation naming an action instead
/// of its returned value is ill-typed regardless of future `incl` support.
#[test]
fn annotated_action_type_is_result_type_mismatch() {
    let mut env = selected_env(&[
        ("Capability.Console.Text", "write, print_line"),
        ("Capability.Process.Exit", "host_console, host_program"),
    ]);
    let error = env
        .elaborate_decl(
            "proc wrong_result : HostIO APartial ExitCode visits [Console] = \
         let p : HostIO APartial (Result IOError Unit) = \
           host_console APartial (Result IOError Unit) \
             (write ConsoleStream.Stdout (bytes_encode \"a\")) in \
           host_program APartial (print_line \"b\")",
        )
        .expect_err("annotation names the action, not its result");
    assert!(matches!(error, ElabError::TypeMismatch { reason, .. }
        if reason.contains("annotated result type differs from the action's result type")));
}

/// Promise class: durable invariant (18 §2, 36 §2.4). MEASURED: with
/// `o : Type = Unit`, `Result IOError o` annotates an action that returns
/// `Result IOError Unit`; with `o : Type = Bool` it is the refusal above.
/// CLAIMED: the annotation is compared knowing the enclosing `let` values.
#[test]
fn an_annotated_result_type_may_use_an_enclosing_let_value() {
    let source = |name: &str, value: &str| {
        format!(
            "proc {name} : HostIO APartial ExitCode visits [Console] = \
             let o : Type = {value} in \
             let p : Result IOError o = \
               host_console APartial (Result IOError Unit) \
                 (write ConsoleStream.Stdout (bytes_encode \"a\")) in \
               host_program APartial (print_line \"b\")"
        )
    };
    let mut env = selected_env(&[
        ("Capability.Console.Text", "write, print_line"),
        ("Capability.Process.Exit", "host_console, host_program"),
    ]);
    let error = env
        .elaborate_decl(&source("at_bool", "Bool"))
        .expect_err("the action returns a Unit result");
    assert!(matches!(error, ElabError::TypeMismatch { reason, .. }
        if reason.contains("annotated result type differs from the action's result type")));
    env.elaborate_decl(&source("at_unit", "Unit"))
        .expect("the annotation is the action's result type");
}

/// Promise class: durable invariant (18 §2, 36 §2.4). MEASURED: a performed
/// result annotated `Result (Triple o Bool) Int` under `o : U = Bool`, with
/// `U : Type 1 = Type 0`, is matched by a nested pattern whose compiled arms
/// are checked in the constructor's own context; with `o : U = Int` the
/// annotation is refused. CLAIMED: neither the annotation nor the nested arm
/// check loses the enclosing `let` values. THE GAP: the row above isolates the
/// annotation; the arm check has no refusal of its own here.
#[test]
fn a_performed_result_typed_by_an_enclosing_let_is_matched_by_a_nested_pattern() {
    let source = |name: &str, value: &str| {
        format!(
            "proc {name} (p : Result (Triple Bool Bool) Int) : \
             HostIO APartial Int visits [Console] = \
             let U : Type 1 = Type 0 in \
             let o : U = {value} in \
             let q : Result (Triple o Bool) Int = \
               host_bind APartial (Result IOError Unit) (Result (Triple Bool Bool) Int) \
                 (host_console APartial (Result IOError Unit) \
                   (write ConsoleStream.Stdout (bytes_encode \"a\"))) \
                 (\\_. host_pure APartial (Result (Triple Bool Bool) Int) p) in \
               host_pure APartial Int (match q {{ \
                 Err (MkTriple n _ _) |-> n; Err (Other _) |-> (1 : Int); Ok n |-> n }})"
        )
    };
    let mut env = selected_env(&[
        ("Capability.Console.Text", "write"),
        (
            "Capability.Process.Exit",
            "host_bind, host_console, host_pure",
        ),
    ]);
    env.elaborate_file(
        "data Triple (s : Type) (f : Type) : Type where { \
           MkTriple : Int -> s -> f -> Triple s f; Other : f -> Triple s f }",
    )
    .expect("the nested pattern's family");
    let error = env
        .elaborate_decl(&source("at_int", "Int"))
        .expect_err("the action returns a `Triple Bool Bool` result");
    assert!(
        matches!(&error, ElabError::TypeMismatch { reason, .. }
            if reason.contains("annotated result type differs from the action's result type")),
        "{error:?}"
    );
    env.elaborate_decl(&source("at_bool", "Bool"))
        .expect("the annotation is the action's result type");
}

/// Promise class: durable invariant (36 §2.4). The public standalone
/// expression API used by REPL evaluation/type routes must reach the same
/// checked bind identity as declaration elaboration, with the first write
/// occupying bind's action argument rather than an ordinary Let value.
#[test]
fn public_standalone_performed_let_binds_the_first_checked_action() {
    let mut env = selected_env(&[("Capability.Console.Text", "write")]);
    let (core, ty) = env
        .elaborate_expr(
            "standalone_effectful_let",
            "let r = write ConsoleStream.Stdout (bytes_encode \"a\") in \
         write ConsoleStream.Stdout (bytes_encode \"b\")",
        )
        .expect("standalone action let elaborates");
    let args = assert_bind(&env, &core);
    let (first_head, _) = spine(args[4]);
    assert!(
        matches!(first_head, Term::Const { id, .. } if *id == env.globals["write"]),
        "the first action, not its unevaluated tree value, is passed to bind"
    );
    let (type_head, _) = spine(&ty);
    assert!(matches!(type_head, Term::IndFormer { id, .. } if *id == env.prelude_env.itree_id));
}

/// Promise class: durable invariant. A pure standalone let retains the same
/// ordinary kernel Let, independent of effect-row metadata on the context.
#[test]
fn public_standalone_pure_let_retains_kernel_let() {
    let mut env = ElabEnv::new().expect("checked prelude");
    let (core, _) = env
        .elaborate_expr("standalone_pure_let", "let n = 1 in n")
        .expect("pure standalone let elaborates");
    assert!(matches!(core, Term::Let { .. }));
}

/// Promise class: durable invariant (36 §2.4). The stored value of an
/// ITree-typed space cell, not its source or an operation, must contain the
/// registered bind whose action is the first write. Construction does not
/// execute the action; it builds a tree to store as the initial state.
#[test]
fn space_cell_initial_state_stores_checked_bind_of_first_action() {
    let mut env = ElabEnv::new().expect("checked prelude");
    env.elaborate_file(
        "space Holder { \
           mut action : IO (Result IOError Unit) = \
             let r = write ConsoleStream.Stdout (bytes_encode \"a\") in \
               write ConsoleStream.Stdout (bytes_encode \"b\") \
           proc noop () : Unit visits [Holder] = MkUnit \
         }",
    )
    .expect("ITree-typed cell initializer elaborates");
    let initial = space_initial_body(&env, "Holder");
    let args = assert_bind(&env, initial);
    let (first_head, _) = spine(args[4]);
    assert!(
        matches!(first_head, Term::Const { id, .. } if *id == env.globals["write"]),
        "the stored action starts with the first checked write"
    );
}

/// Promise class: durable invariant. Checked rows do not turn either a
/// literal cell initializer or a pure local let into a performed action.
#[test]
fn pure_space_cells_retain_literal_and_ordinary_let_core_shapes() {
    let mut plain_env = ElabEnv::new().expect("checked prelude");
    plain_env
        .elaborate_file(
            "space Plain { mut n : Int = 0 \
         proc noop () : Unit visits [Plain] = MkUnit }",
        )
        .expect("literal initializer elaborates");
    let plain = space_initial_body(&plain_env, "Plain");
    assert!(
        !matches!(spine(plain).0, Term::Const { id, .. } if *id == plain_env.prelude_env.bind_id),
        "plain initial state is not a performed action"
    );

    let mut bound_env = ElabEnv::new().expect("checked prelude");
    bound_env
        .elaborate_file(
            "space Bound { mut n : Int = let k = 1 in k \
         proc noop () : Unit visits [Bound] = MkUnit }",
        )
        .expect("pure let initializer elaborates");
    assert!(matches!(
        space_initial_body(&bound_env, "Bound"),
        Term::Let { .. }
    ));
}

#[test]
fn annotated_non_tree_proc_result_binds_the_returned_value() {
    let mut env = ElabEnv::new().expect("checked prelude");
    let direct = env
        .elaborate_decl("proc direct_value : Int visits [Console] = 1")
        .expect("a proc with Console returns an IO tree holding its value");
    let id = env
        .elaborate_decl("proc read : Int visits [Console] = let n : Int = direct_value in n")
        .expect("annotated returned value is sequenced from the IO action");
    let (_, core) = checked_def(&env, id);
    let args = assert_bind(&env, core);
    assert_eq!(args[2], &Term::const_(env.globals["Int"], vec![]));
    assert_eq!(args[4], &Term::const_(direct, vec![]));
    let Term::Lam(_, continuation) = args[5] else {
        panic!("the Int result is bound once in a continuation")
    };
    let (head, ret) = spine(continuation);
    assert!(matches!(head, Term::Constructor { id, .. } if *id == env.prelude_env.ret_id));
    assert_eq!(
        ret[3],
        &Term::var(0),
        "the returned Int is the annotated binder"
    );
}

#[test]
fn annotated_tree_result_is_bound_by_one_outer_bind() {
    let mut env = selected_env(&[
        ("Capability.Console.Text", "write"),
        ("Capability.Process.Exit", "host_bind, host_console, host_pure"),
    ]);
    let producer = env
        .elaborate_decl(
            "proc make_outer : HostIO APartial (HostIO APartial Unit) visits [Console] = \
         host_bind APartial (Result IOError Unit) (HostIO APartial Unit) \
           (host_console APartial (Result IOError Unit) \
             (write ConsoleStream.Stdout (bytes_encode \"a\"))) \
           (\\_. host_pure APartial (HostIO APartial Unit) \
             (host_pure APartial Unit MkUnit))",
        )
        .expect("producer returns a tree as its value");
    let consumer = env
        .elaborate_decl(
            "proc consumer : HostIO APartial ExitCode visits [Console] = \
         let t : HostIO APartial Unit = make_outer in \
           host_bind APartial Unit ExitCode t \
             (\\_. host_pure APartial ExitCode ExitCode.Success)",
        )
        .expect("annotated tree names the result, not the performed action");
    let (_, core) = checked_def(&env, consumer);
    let args = assert_bind(&env, core);
    assert!(
        matches!(args[4], Term::Const { id, .. } if *id == producer),
        "the performed producer occurs once as the outer bind's action"
    );
    let Term::Lam(_, continuation) = args[5] else {
        panic!("the returned action is bound in the continuation")
    };
    let (head, _) = spine(continuation);
    assert!(
        !matches!(head, Term::Const { id, .. } if *id == env.prelude_env.bind_id),
        "only the outer bind is generated around the performing RHS"
    );
}

#[test]
fn both_module_body_routes_and_pure_let_controls_preserve_their_core_shapes() {
    let mut env = selected_env(&[
        ("Capability.Console.Text", "IO, write"),
        ("Capability.Process.Exit", "host_pure"),
    ]);
    let plain = env
        .elaborate_decl(
            "proc plain : IO (Result IOError Unit) visits [Console] = \
         let r = write ConsoleStream.Stdout (bytes_encode \"a\") in \
         write ConsoleStream.Stdout (bytes_encode \"b\")",
        )
        .expect("spine-free module path");
    let (_, body) = checked_def(&env, plain);
    assert_bind(&env, body);

    let with_fixity = env
        .elaborate_decl(
            "proc with_fixity : IO (Result IOError Unit) visits [Console] = \
         let n = 1 + 2; r = write ConsoleStream.Stdout (bytes_encode \"a\") in \
         write ConsoleStream.Stdout (bytes_encode \"b\")",
        )
        .expect("fixity-reassociated module path");
    let (_, body) = checked_def(&env, with_fixity);
    let Term::Let { body, .. } = body else {
        panic!("the pure first group member remains an ordinary checked let")
    };
    assert_bind(&env, body);

    let nested = env
        .elaborate_decl("fn pure_nested (x : Int) : Int = let a = x in let b = a in b")
        .expect("nested pure lets");
    let grouped = env
        .elaborate_decl("fn pure_grouped (x : Int) : Int = let a = x; b = a in b")
        .expect("grouped pure lets");
    assert_eq!(
        format!("{:?}", checked_def(&env, nested).1),
        format!("{:?}", checked_def(&env, grouped).1)
    );
    let pure_tree = env
        .elaborate_decl(
            "fn pure_host_tree (x : ExitCode) : HostIO APartial ExitCode = \
         let a = host_pure APartial ExitCode x in a",
        )
        .expect("pure tree value remains an ordinary let");
    let (_, pure_body) = checked_def(&env, pure_tree);
    let Term::Lam(_, inner) = pure_body else {
        panic!("function input remains a lambda")
    };
    assert!(
        matches!(inner.as_ref(), Term::Let { .. }),
        "row-empty tree is bound as a value"
    );
}
