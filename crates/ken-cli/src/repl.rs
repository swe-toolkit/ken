//! T2 REPL — the Little Prover interactive loop.
//!
//! Drives `ken-elaborator` (V0/V1), `ken-kernel` (check), the V-spine (V3
//! prover), and `ken-interp` (X1) as a front-end. Never reimplements them.
//!
//! # Multi-line rule
//! A declaration (`let`/`const`/`fn`/`proc`/`prove`/`law`/`space`-started input) spans
//! until an empty line. A `:command` or bare expression is always single-line.
//!
//! # Redefinition policy
//! A name re-entered shadows the previous binding in the elaboration env;
//! both the old and new `GlobalId` remain in the global env (kernel does not
//! retract). The `:list` command shows all names in entry order.

use std::collections::HashSet;
use std::io::{self, BufRead, Write};
use std::path::Path;

use ken_elaborator::{
    extract::v2_extract,
    open_obligations_of_run,
    prover::{attempt_obligation, Countermodel, Verdict},
    ElabEnv, ElabError, ElabResult,
};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal};
use ken_kernel::{GlobalId, Term};

// ── Session ───────────────────────────────────────────────────────────────────

struct Session {
    env: ElabEnv,
    store: EvalStore,
    /// Stable counter used to generate unique obligation ids for `:check`.
    check_seq: usize,
    /// Names registered in this session, in order (for `:list`).
    names: Vec<String>,
    /// The holes of the open obligations that this session has printed. An import
    /// stays loaded, and its lines are not repeated at every later declaration.
    reported: HashSet<GlobalId>,
}

impl Session {
    fn new() -> Result<Self, String> {
        let mut env = ElabEnv::new().map_err(|error| error.to_string())?;
        // The REPL is pathless: use the nearest catalog root of its canonical
        // working directory, by the same ancestor rule as source paths.
        // Outside a catalog-bearing tree, imports keep their missing-provider
        // refusal; an unresolvable working directory fails startup instead.
        let root = ken_elaborator::modules::discover_directory_root(Path::new("."))
            .map_err(|error| format!("cannot resolve the working directory: {error}"))?;
        if let Some(root) = root {
            env.set_catalog_roots_v1(&[root])
                .map_err(|error| error.to_string())?;
        }
        // Shared with `run_file` (`crate::build_eval_store`) so a store field
        // wired in tests can't be forgotten in one production entry point but
        // not the other (VAL2 #7, CLI-string-wiring-fix).
        let store = ken_cli::build_eval_store(&env);
        Ok(Session {
            env,
            store,
            check_seq: 0,
            names: Vec::new(),
            reported: HashSet::new(),
        })
    }

    /// Print the open obligations of `results` and of the loaded modules, each one
    /// once in a session.
    fn report_open_obligations(&mut self, results: &[ElabResult]) {
        for (hole, line) in open_obligations_of_run(&self.env, results) {
            if self.reported.insert(hole) {
                println!("{line}");
            }
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// True when `s` starts with a declaration keyword.
fn is_decl_start(s: &str) -> bool {
    let t = s.trim_start();
    t.starts_with("let ")
        || t.starts_with("const ")
        || t.starts_with("fn ")
        || t.starts_with("proc ")
        || t.starts_with("prove ")
        || t.starts_with("law ")
        || t.starts_with("space ")
        || t == "let"
        || t == "const"
        || t == "fn"
        || t == "proc"
        || t == "prove"
        || t == "law"
}

/// Render a `Verdict` for the user. `proved` only when the kernel certified it.
fn show_verdict(v: &Verdict) -> String {
    match v {
        Verdict::Proved { .. } => "proved (Q) — kernel-certified".to_owned(),
        Verdict::Disproved {
            countermodel: Countermodel { description, .. },
        } => {
            format!("refuted — countermodel: {}", description)
        }
        Verdict::Unknown { .. } => "unknown — open goal".to_owned(),
    }
}

/// Render an `EvalVal` for the user. Constructor arguments and pair
/// components are rendered from an explicit worklist, so a long list does
/// not recurse once per cell.
fn show_val(v: &EvalVal, nat_ids: Option<&ken_interp::eval::CheckedNatIds>) -> String {
    use std::fmt::Write as _;
    enum Task<'v> {
        Text(String),
        Value(&'v EvalVal),
    }
    let mut out = String::new();
    let mut tasks = vec![Task::Value(v)];
    while let Some(task) = tasks.pop() {
        match task {
            Task::Text(text) => out.push_str(&text),
            Task::Value(EvalVal::Ctor { id, args, .. }) => {
                let mut parts = vec![Task::Text(format!("ctor({})", id))];
                for arg in args.iter() {
                    parts.push(Task::Text(" ".to_owned()));
                    parts.push(Task::Value(arg));
                }
                tasks.extend(parts.into_iter().rev());
            }
            Task::Value(EvalVal::Nat(n)) => {
                let ids = nat_ids.expect("configured Nat display");
                let mut cursor = n.clone();
                while let Some(pred) = cursor.pred() {
                    write!(out, "ctor({}) ", ids.suc_id()).unwrap();
                    cursor = pred;
                }
                write!(out, "ctor({})", ids.zero_id()).unwrap();
            }
            Task::Value(EvalVal::Pair { fst, snd, .. }) => {
                tasks.push(Task::Text(")".to_owned()));
                tasks.push(Task::Value(snd));
                tasks.push(Task::Text(", ".to_owned()));
                tasks.push(Task::Value(fst));
                tasks.push(Task::Text("(".to_owned()));
            }
            Task::Value(leaf) => out.push_str(&show_leaf(leaf)),
        }
    }
    out
}

/// Render a value with no constructor or pair structure.
fn show_leaf(v: &EvalVal) -> String {
    match v {
        EvalVal::Int(n) => n.to_string(),
        EvalVal::Nat(_) | EvalVal::Ctor { .. } | EvalVal::Pair { .. } => {
            unreachable!("rendered by show_val")
        }
        EvalVal::Closure { .. } => "<closure>".to_owned(),
        EvalVal::IhClosure { .. } => "<closure>".to_owned(),
        EvalVal::CtorPending { id, args, need } => {
            format!("<ctor({}) — {} args, need {}>", id, args.len(), need)
        }
        EvalVal::TypeUniverse(l) => format!("Type {}", l),
        EvalVal::OmegaUniverse(l) => format!("Prop {}", l),
        EvalVal::PiTy { .. } => "<Π-type>".to_owned(),
        EvalVal::SigmaTy { .. } => "<Σ-type>".to_owned(),
        EvalVal::QuotTy { .. } => "<quotient type>".to_owned(),
        EvalVal::IndFormerVal { id } => format!("<inductive {}>", id),
        EvalVal::OpaquePrimType { .. } => "<primitive type>".to_owned(),
        EvalVal::IndTypeApp { id, .. } => format!("<inductive {} applied>", id),
        EvalVal::ReflVal { .. } => "<refl>".to_owned(),
        EvalVal::Deferred(_) => "<not read>".to_owned(),
        EvalVal::Unknown => "<unknown>".to_owned(),
        EvalVal::Neutral | EvalVal::StuckPrim { .. } | EvalVal::StuckMatch { .. } => {
            "<neutral>".to_owned()
        }
        EvalVal::Bytes(bs) => format!("{:?}", bs),
        EvalVal::Str(s) => format!("{:?}", s),
        EvalVal::BigInt(n) => format!("{}", n),
        EvalVal::Float(f) => format!("{}", f),
        EvalVal::Float32(f) => format!("{}", f),
        EvalVal::Cap(_) | EvalVal::DirectoryCap(_) => "<cap>".to_owned(),
        EvalVal::ResourceToken(_) => "<resource>".to_owned(),
        // `Decimal` is DEMOTE→derived (`18a §5.6.1`) — a `Ctor` over two
        // `Int` fields, formatted by the generic `Ctor` arm above.
    }
}

/// Render a `Term` (used for type display). Uses Debug — a proper pretty-printer
/// is future work (G7 / later WS-T WP).
fn show_term(t: &Term) -> String {
    format!("{:?}", t)
}

// ── REPL actions ─────────────────────────────────────────────────────────────

/// Elaborate and register a declaration (`let`, `const`, `fn`, `proc`, `prove`, `law`).
/// On success: print the registered name. On error: print diagnostic, no registration.
fn do_def(session: &mut Session, src: &str) {
    match session.env.elaborate_session_decl_results_v1(src.trim()) {
        Ok(results) if results.is_empty() && src.trim_start().starts_with("import ") => {
            // A checked import changes the session's scope, not its list of
            // definitions. Do not present the module path as a new binding.
            println!("  imported: {}", src.trim());
            session.report_open_obligations(&results);
        }
        Ok(results) => {
            // Extract the declared name (second whitespace token after the keyword).
            let name = src
                .split_whitespace()
                .nth(1)
                .unwrap_or("?")
                .trim_end_matches(':')
                .to_owned();
            println!("  defined: {}", name);
            session.names.push(name);
            session.report_open_obligations(&results);
        }
        Err(e) => println!("  error: {}", e),
    }
}

/// Verify a proposition through the V-spine (V3 prover).
/// The goal is wrapped in `prove repl_goal_N : <goal>` so V2 extraction
/// produces a proper `ObligationTriple` and the full pipeline is exercised.
fn do_check(session: &mut Session, goal_src: &str) {
    let id = format!("repl_goal_{}", session.check_seq);
    session.check_seq += 1;
    let src = format!("prove {} : {}", id, goal_src);

    match session.env.elaborate_decl_v1(src.trim()) {
        Ok(elab_result) => {
            let extraction = v2_extract(&elab_result);
            if extraction.obligations.is_empty() {
                // No obligations: the goal was trivially discharged at elaboration
                // (e.g., a tautology whose proof the elaborator inserted directly).
                println!("  proved (Q) — no obligations generated");
                return;
            }
            for triple in &extraction.obligations {
                let result = attempt_obligation(
                    &mut session.env.env,
                    &mut session.env.obligation_holes,
                    triple,
                );
                println!("  {}", show_verdict(&result.verdict));
            }
        }
        Err(e) => println!("  error: {}", e),
    }
}

/// Evaluate an expression through `ken-interp` (X1).
fn do_eval(session: &mut Session, expr_src: &str) {
    println!("{}", eval_line(session, expr_src));
}

fn eval_line(session: &mut Session, expr_src: &str) -> String {
    match session.env.elaborate_expr("ken repl eval", expr_src.trim()) {
        Ok((term, ty)) => match eval_checked(&term, &ty, &session.env.env, &mut session.store) {
            Ok(val) => format!(
                "  {} : {}",
                show_val(&val, session.store.checked_nat_ids()),
                show_term(&ty)
            ),
            Err(e) => format!("  error: {}", e),
        },
        Err(e) => format!("  error: {}", e),
    }
}

/// Infer and print the type of an expression.
fn do_type(session: &mut Session, expr_src: &str) {
    match session
        .env
        .elaborate_expr("ken repl type query", expr_src.trim())
    {
        Ok((_term, ty)) => println!("  : {}", show_term(&ty)),
        Err(e) => println!("  error: {}", e),
    }
}

fn print_help() {
    println!("  Commands:");
    println!("    :def <decl>         elaborate+check a declaration or import");
    println!("    :check <prop>       verify a proposition via the prover (alias: :prove)");
    println!("    :eval <expr>        evaluate an expression via ken-interp");
    println!("    :type <expr>        infer and print the type of an expression");
    println!("    :list               list names defined in this session");
    println!("    :reset              reset the session (clear all definitions)");
    println!("    :help               print this help");
    println!("    :quit               exit the REPL (alias: :q)");
    println!();
    println!("  Bare input:");
    println!("    let/const/fn/proc/prove/law/space …   treated as a declaration");
    println!("    anything else                evaluated as an expression");
    println!("    Multi-line: blank line ends a declaration block.");
}

// ── Read-eval-print loop ──────────────────────────────────────────────────────

pub fn run() {
    let mut session = match Session::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("repl: init failed: {}", e);
            return;
        }
    };

    println!(
        "ken {} repl — :help for commands, :quit to exit",
        env!("CARGO_PKG_VERSION")
    );
    println!("kernel {}", ken_elaborator::kernel_version());

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();

    loop {
        print!("ken> ");
        io::stdout().flush().ok();

        let raw = match lines.next() {
            Some(Ok(l)) => l,
            Some(Err(_)) | None => break,
        };

        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }

        // ── `:command` dispatch ───────────────────────────────────────────
        if let Some(rest) = trimmed.strip_prefix(':') {
            let (cmd, args) = rest
                .split_once(char::is_whitespace)
                .map(|(c, a)| (c.trim(), a.trim()))
                .unwrap_or((rest.trim(), ""));

            match cmd {
                "quit" | "q" => break,

                "help" | "h" => print_help(),

                "list" => {
                    if session.names.is_empty() {
                        println!("  (no definitions in session)");
                    } else {
                        for name in &session.names {
                            println!("  {}", name);
                        }
                    }
                }

                "reset" => {
                    session = match Session::new() {
                        Ok(s) => s,
                        Err(e) => {
                            println!("  error resetting session: {}", e);
                            continue;
                        }
                    };
                    println!("  session reset");
                }

                "check" | "prove" => {
                    if args.is_empty() {
                        println!("  usage: :{} <proposition>", cmd);
                    } else {
                        do_check(&mut session, args);
                    }
                }

                "eval" => {
                    if args.is_empty() {
                        println!("  usage: :eval <expression>");
                    } else {
                        do_eval(&mut session, args);
                    }
                }

                "type" => {
                    if args.is_empty() {
                        println!("  usage: :type <expression>");
                    } else {
                        do_type(&mut session, args);
                    }
                }

                "def" => {
                    if args.is_empty() {
                        println!("  usage: :def <declaration or import>");
                    } else {
                        do_def(&mut session, args);
                    }
                }

                other => println!("  unknown command ':{}'  — try :help", other),
            }
            continue;
        }

        // ── Declaration (keyword-started) — reads until blank line ────────
        if is_decl_start(trimmed) {
            let mut block = raw.clone();
            block.push('\n');
            loop {
                print!("  | ");
                io::stdout().flush().ok();
                match lines.next() {
                    Some(Ok(l)) if l.trim().is_empty() => break,
                    Some(Ok(l)) => {
                        block.push_str(&l);
                        block.push('\n');
                    }
                    _ => break,
                }
            }
            do_def(&mut session, &block);
            continue;
        }

        // ── Bare expression — evaluate via ken-interp ─────────────────────
        do_eval(&mut session, trimmed);
    }

    println!("bye");
}

#[cfg(test)]
mod reused_env_rollback_tests {
    use std::collections::BTreeSet;

    use ken_kernel::{Decl, GlobalId, Term};

    use super::{do_def, Session};

    fn trusted_ids(session: &Session) -> BTreeSet<GlobalId> {
        session.env.env.trusted_base().into_iter().collect()
    }

    /// Promise class: durable invariant. MEASURED: two interactive definitions
    /// with one spelling mint different checked IDs, retain the first True
    /// body and the later False body, and list both entries. CLAIMED: REPL
    /// re-entry shadows without retracting.
    /// THE GAP: the direct package route is independently pinned to refuse
    /// this same spelling across units.
    #[test]
    fn repl_redefinition_shadows_the_previous_binding() {
        let mut session = Session::new().expect("REPL environment");
        do_def(&mut session, "const zz_repl_shadow : Bool = True");
        let first = session.env.globals["zz_repl_shadow"];
        do_def(&mut session, "const zz_repl_shadow : Bool = False");
        let second = session.env.globals["zz_repl_shadow"];
        assert_ne!(
            first, second,
            "a re-entered name shadows the earlier binding"
        );
        assert!(matches!(
            session.env.env.lookup(first),
            Some(Decl::Transparent { body, .. })
                if *body == Term::constructor(session.env.globals["True"], Vec::new())
        ));
        assert!(matches!(
            session.env.env.lookup(second),
            Some(Decl::Transparent { body, .. })
                if *body == Term::constructor(session.env.globals["False"], Vec::new())
        ));
        assert_eq!(
            session
                .names
                .iter()
                .filter(|n| *n == "zz_repl_shadow")
                .count(),
            2
        );
    }

    /// Promise class: durable invariant. MEASURED: the REPL discovers its
    /// catalog root and :def import loads the real home; its later declaration
    /// selects that checked pre-source id, not an invented module definition.
    /// CLAIMED: interactive imports bind the same identity as file imports.
    /// THE GAP: the CLI-level :def dispatch is pinned separately.
    #[test]
    fn repl_import_uses_home_id_without_listing_a_phantom_definition() {
        let mut session = Session::new().expect("REPL environment");
        let expected = session.env.globals["host_pure"];
        do_def(&mut session, "import Capability.Process.Exit (host_pure)");
        assert!(
            session.env.loaded_module_count() > 0,
            "import must load its provider"
        );
        assert!(session.names.is_empty(), "import is not a new definition");
        let selected = session
            .env
            .elaborate_session_decl_results_v1(
                "fn selected (a : Auth) (r : Type) (x : r) : HostIO a r = host_pure a r x",
            )
            .unwrap();
        assert_eq!(selected.len(), 1);
        let (_, mut term) = session
            .env
            .env
            .transparent_body(selected[0].def_id)
            .unwrap();
        loop {
            match term {
                Term::Lam(_, body) | Term::App(body, _) => term = *body,
                Term::Const { id, .. } => {
                    assert_eq!(id, expected);
                    break;
                }
                other => panic!("REPL client did not select the checked home: {other:?}"),
            }
        }
    }

    #[test]
    fn failed_repl_definition_rolls_back_and_keeps_the_session_reusable() {
        let mut session = Session::new().expect("REPL environment");
        do_def(
            &mut session,
            "const ac0_need : Int requires Equal Int 0 0 = 0",
        );
        let before = trusted_ids(&session);
        let next_id = session.env.env.next_global_id();

        do_def(&mut session, "const ac0_bad : Bool = ac0_need");
        let after = trusted_ids(&session);
        assert_eq!(
            after.difference(&before).copied().collect::<BTreeSet<_>>(),
            BTreeSet::new()
        );
        assert!(!session.names.iter().any(|name| name == "ac0_bad"));

        do_def(&mut session, "const ac0_after : Bool = True");
        let id = session.env.globals["ac0_after"];
        assert_eq!(id, next_id);
        assert!(matches!(
            session.env.env.lookup(id),
            Some(Decl::Transparent { body, .. })
                if *body == Term::constructor(session.env.globals["True"], Vec::new())
        ));
        let aliases: Vec<_> = session
            .env
            .globals
            .iter()
            .filter_map(|(name, candidate)| (*candidate == id).then_some(name.as_str()))
            .collect();
        assert_eq!(aliases, ["ac0_after"]);
    }
}

#[cfg(test)]
mod omega_erasure_repl_tests {
    use super::{eval_line, Session};
    use ken_interp::eval::{eval, EvalVal};
    use ken_kernel::{whnf, Context, Term};

    /// Promise class: durable invariant (42 §3.2, 46 §4). MEASURED: a
    /// surface expression introducing a checked subset pair prints its
    /// computational carrier at the real REPL evaluation seam. CLAIMED:
    /// user-visible evaluation erases the proof component, not just native
    /// lowering or a test-only interpreter entry. THE GAP: the raw evaluator
    /// must distinguish this fixture from the typed evaluator.
    #[test]
    fn repl_eval_erases_refinement_proof_and_prints_carrier() {
        let source = "((0, Axiom) : (z : Int) × (Equal Int zero zero))";
        let mut session = Session::new().expect("prelude");
        session
            .env
            .elaborate_decl("const zero : Int = 0")
            .expect("carrier");
        let (term, ty) = session
            .env
            .elaborate_expr("repl pin", source)
            .expect("checked subset");
        assert!(
            matches!(
                whnf(&session.env.env, &Context::new(), &ty),
                Term::Sigma(_, _)
            ),
            "type={ty:?}, term={term:?}"
        );
        assert!(
            matches!(
                eval(&[], &term, &session.env.env, &mut session.store),
                EvalVal::Unknown
            ),
            "fixture must differ from raw evaluation to pin the REPL caller"
        );
        let output = eval_line(&mut session, source);
        assert!(output.starts_with("  0 : "), "{output}");
    }
}

#[cfg(test)]
mod show_val_stack_tests {
    use super::{eval_line, show_val, Session};
    use ken_interp::{EvalVal, Fields};
    use ken_kernel::GlobalId;

    /// Normative compatibility vector for the REPL's existing rendering:
    /// the same checked constructor identities in the same order, no binary
    /// representation exposed. The selected corpus includes both heads.
    #[test]
    fn repl_nat_keeps_unary_constructor_display() {
        let mut session = Session::new().expect("prelude");
        let zero = session.env.prelude_env.zero_id;
        let suc = session.env.prelude_env.suc_id;
        for (source, n) in [("Zero", 0), ("Suc Zero", 1), ("Suc (Suc (Suc Zero))", 3)] {
            let expected = format!("  {}ctor({zero})", format!("ctor({suc}) ").repeat(n));
            let output = eval_line(&mut session, source);
            let (rendered, _) = output.split_once(" : ").expect("evaluated value and type");
            assert_eq!(rendered, expected, "{source}");
        }
    }

    /// 256 KiB: rendering builds no deep native recursion, so a fixed size
    /// below every harness default makes the control deterministic. A
    /// per-cell recursion over the 1M-cell list needs at least 16 MiB.
    const STATED_STACK_BYTES: usize = 256 * 1024;
    const CELLS: usize = 1 << 20;

    /// MEASURED: rendering a 1M-cell constructor spine on a 256 KiB stated
    /// stack, and the exact rendering of a two-cell spine and a pair.
    /// CLAIMED: the REPL renders a long value without per-cell recursion,
    /// in its existing layout. THE GAP: only the long output's length is
    /// observed.
    #[test]
    fn rendering_a_million_cell_spine_fits_a_small_stated_stack() {
        let rendered = std::thread::Builder::new()
            .stack_size(STATED_STACK_BYTES)
            .spawn(|| {
                let mut value = EvalVal::Ctor {
                    id: GlobalId(1),
                    args: Fields::new(Vec::new()),
                };
                for cell in 0..CELLS {
                    value = EvalVal::Ctor {
                        id: GlobalId(2),
                        args: Fields::new(vec![EvalVal::Int((cell % 7) as i64), value]),
                    };
                }
                show_val(&value, None).len()
            })
            .expect("spawn stated-stack thread")
            .join()
            .expect("rendering completed");
        assert!(rendered > CELLS * 4);

        let small = EvalVal::Ctor {
            id: GlobalId(2),
            args: Fields::new(vec![
                EvalVal::Int(5),
                EvalVal::Ctor {
                    id: GlobalId(1),
                    args: Fields::new(Vec::new()),
                },
            ]),
        };
        let pair = EvalVal::Pair {
            fst: ken_interp::PairPart::new(EvalVal::Int(6)),
            snd: ken_interp::PairPart::new(small.clone()),
        };
        let id1 = GlobalId(1);
        let id2 = GlobalId(2);
        assert_eq!(show_val(&small, None), format!("ctor({id2}) 5 ctor({id1})"));
        assert_eq!(
            show_val(&pair, None),
            format!("(6, ctor({id2}) 5 ctor({id1}))")
        );
    }
}
