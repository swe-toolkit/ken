//! Spec 36 §2.4, SLOTS Increment 2. Promise class: durable invariant.
//! MEASURED: checked bodies of two direct argument slots and their explicit
//! left-to-right let twins are exactly equal in one elaboration environment.
//! CLAIMED: a performed argument is sequenced through the same checked bind
//! and latent bookkeeping as an explicit let, without moving pure or held-tree
//! arguments. THE GAP: two-action, mixed pure/action, and held-tree-first
//! applications exercise this identity; literal occurrences have opaque checked
//! global identities, so both twins reference the same declared messages.

#[path = "support/catalog_roots.rs"]
mod catalog_roots;

use ken_elaborator::{render_open_obligations, ElabEnv, Span};
use ken_kernel::{Decl, Term};

const PRE: &str = r#"program capabilities FS APartial
import Capability.Console.Text (print_line, write)
import Capability.Process.Exit (host_console)
const first : String = "1"
const second : String = "2"
const held : String = "held"
proc emit (msg : String) : Unit visits [Console] =
  let r = print_line msg in MkUnit
fn two (x : Unit) (y : Unit) : Unit = MkUnit
"#;

fn rooted_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("checked prelude");
    catalog_roots::load(&mut env, "Capability.Console.Text");
    catalog_roots::load(&mut env, "Capability.Process.Exit");
    env
}

fn compare_bodies(label: &str, definitions: &str) {
    let mut env = rooted_env();
    env.elaborate_file(&format!("{PRE}{definitions}"))
        .unwrap_or_else(|error| panic!("{label}: elaboration failed: {error:?}"));
    let body = |name: &str| match env.env.lookup(env.globals[name]) {
        Some(Decl::Transparent { body, .. }) => body.clone(),
        other => panic!("{label}: {name} not a checked definition: {other:?}"),
    };
    let direct = body("direct");
    let explicit = body("explicit");
    assert_eq!(
        direct, explicit,
        "{label}: direct argument vs explicit let core"
    );
}

#[test]
fn two_performed_argument_slots_have_exact_explicit_let_core() {
    compare_bodies(
        "two action slots",
        r#"proc direct (u : Unit) : Unit visits [Console] =
  two (emit first) (emit second)
proc explicit (u : Unit) : Unit visits [Console] =
  let x1 = emit first in let x2 = emit second in two x1 x2
"#,
    );
}

#[test]
fn pure_argument_stays_at_its_original_slot() {
    compare_bodies(
        "pure first, action second",
        r#"proc direct (u : Unit) : Unit visits [Console] =
  two u (emit second)
proc explicit (u : Unit) : Unit visits [Console] =
  let x2 = emit second in two u x2
"#,
    );
}

#[test]
fn held_tree_first_and_performed_value_second_have_exact_let_core() {
    compare_bodies(
        "held tree, performed value",
        r#"fn take (tree : HostIO APartial (Result IOError Unit)) (unit : Unit) : Unit = unit
proc direct (u : Unit) : Unit visits [Console] =
  take (host_console APartial (Result IOError Unit)
    (write ConsoleStream.Stdout (bytes_encode held))) (emit first)
proc explicit (u : Unit) : Unit visits [Console] =
  let x = emit first in take (host_console APartial (Result IOError Unit)
    (write ConsoleStream.Stdout (bytes_encode held))) x
"#,
    );
}

/// Promise class: durable invariant.
/// MEASURED: a pure first argument opens one Requires hole in both the direct
/// performed-second call and its explicit-let twin; their checked cores agree.
/// CLAIMED: the argument-domain type probe does not publish obligations.
/// THE GAP: the fixture covers an earlier pure argument with a Requires hole,
/// not every kind of instance or meta resolved while probing a prefix.
#[test]
fn prefix_probe_discards_earlier_argument_obligation() {
    fn elaborate(body: &str) -> (Term, Vec<String>) {
        let mut env = rooted_env();
        let results = env
            .elaborate_file_v1(&format!(
                "{PRE}const zero : Int = 0\n\
                 fn need (n : Int) : Unit requires Equal Int n 5 = MkUnit\n\
                 proc probe_user (u : Unit) : Unit visits [Console] =\n  {body}\n"
            ))
            .expect("open precondition in a pure earlier argument");
        let result = results
            .iter()
            .find(|result| result.name == "probe_user")
            .expect("checked probe result");
        // Each source puts the same call at a different byte offset. Compare
        // rendered obligations without that incidental source coordinate.
        let mut canonical = result.clone();
        for obligation in &mut canonical.obligations {
            obligation.span = Span::zero();
        }
        let reports = render_open_obligations(&env, &[canonical]);
        let core = match env.env.lookup(result.def_id) {
            Some(Decl::Transparent { body, .. }) => body.clone(),
            other => panic!("probe_user not a checked definition: {other:?}"),
        };
        (core, reports)
    }

    let (direct_core, direct_open) = elaborate("two (need zero) (emit first)");
    let (explicit_core, explicit_open) =
        elaborate("let action = emit first in two (need zero) action");
    assert_eq!(direct_open, explicit_open, "probe must not add open holes");
    assert_eq!(direct_open.len(), 1, "the earlier argument opens one hole");
    assert!(
        direct_open[0].starts_with("unknown probe_user.requires."),
        "{direct_open:?}"
    );
    assert_eq!(direct_core, explicit_core, "direct and let checked bodies");
}

const COST_PRE: &str = r#"program capabilities FS APartial
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)
proc action (x : Unit) : HostIO APartial Unit visits [Console] =
  host_bind APartial (Result IOError Unit) Unit
    (host_console APartial (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode "a")))
    (\_. host_pure APartial Unit MkUnit)
fn seq2 (a : HostIO APartial Unit) (b : HostIO APartial Unit) : HostIO APartial Unit = a
fn sink (t : HostIO APartial Unit) : Unit = MkUnit
"#;

/// Promise class: durable invariant.
/// MEASURED: a depth-14 nest of performing held trees and a 12-ary flat call
/// of them each elaborate within one second (about 5 ms on the pre-slot parent;
/// 10.5 s and 17.3 s under the per-slot prefix probe).
/// CLAIMED: classifying a parameter never re-elaborates the arguments to its
/// left, so slot classification stays linear in the spine.
/// THE GAP: a wall-clock bound rather than an operation count; when a later
/// slot's classification depends on a prior argument's core, the exact-walk
/// fallback still elaborates the dependent argument in the discarded scan.
#[test]
fn held_tree_arguments_elaborate_in_linear_time() {
    fn elapsed(decls: &str) -> std::time::Duration {
        let mut env = rooted_env();
        let source = format!("{COST_PRE}{decls}");
        let start = std::time::Instant::now();
        env.elaborate_file(&source).expect("held-tree spine checks");
        start.elapsed()
    }
    let mut tree = "(action MkUnit)".to_string();
    for _ in 0..14 {
        tree = format!("(seq2 {tree} (action MkUnit))");
    }
    let nest = elapsed(&format!(
        "proc usep (u : Unit) : Unit visits [Console] =\n  sink {tree}\n"
    ));
    let mut dependent_tree = "(action MkUnit)".to_string();
    for _ in 0..14 {
        dependent_tree = format!("(seqd {dependent_tree} (action MkUnit))");
    }
    let dependent = elapsed(&format!(
        "fn Same (t : HostIO APartial Unit) : Type = HostIO APartial Unit\n\
         fn seqd (a : HostIO APartial Unit) (b : HostIO APartial Unit) : Same a = a\n\
         proc use_dep (u : Unit) : Unit visits [Console] =\n  sink {dependent_tree}\n"
    ));
    let params: String = (0..12)
        .map(|i| format!(" (a{i} : HostIO APartial Unit)"))
        .collect();
    let args: String = (0..12).map(|_| " (action MkUnit)").collect();
    let flat = elapsed(&format!(
        "fn take{params} : Unit = MkUnit\nproc usep (u : Unit) : Unit visits [Console] =\n  take{args}\n"
    ));
    eprintln!("held-tree cost: nest={nest:?} dependent={dependent:?} flat={flat:?}");
    let bound = std::time::Duration::from_secs(1);
    assert!(nest < bound, "depth-14 held-tree nest took {nest:?}");
    assert!(
        dependent < bound,
        "depth-14 dependent held-tree nest took {dependent:?}"
    );
    assert!(flat < bound, "12-ary held-tree call took {flat:?}");
}

/// Durable invariant (36 §2.4): a subset-typed application head and its
/// explicit-let twin have the same checked body at either argument slot.
#[test]
fn subset_head_second_performed_slot_has_exact_let_core() {
    compare_bodies(
        "subset head, second performed slot",
        r#"def Fn2 = { f : Unit -> Unit -> Unit | Equal Unit (f MkUnit MkUnit) MkUnit }
proc direct (g : Fn2) : Unit visits [Console] = g MkUnit (emit second)
proc explicit (g : Fn2) : Unit visits [Console] =
  let x = emit second in g MkUnit x
"#,
    );
}

#[test]
fn subset_head_first_performed_slot_has_exact_let_core() {
    compare_bodies(
        "subset head, first performed slot",
        r#"def Fn2 = { f : Unit -> Unit -> Unit | Equal Unit (f MkUnit MkUnit) MkUnit }
proc direct (g : Fn2) : Unit visits [Console] = g (emit second) MkUnit
proc explicit (g : Fn2) : Unit visits [Console] =
  let x = emit second in g x MkUnit
"#,
    );
}

/// Durable invariant: if the later performing domain depends on an earlier
/// argument's core, the exact-walk fallback preserves the explicit-let core.
#[test]
fn dependent_domain_performed_slot_uses_exact_fallback() {
    compare_bodies(
        "dependent domain, performed second slot",
        r#"fn hd (T : Type) (x : T) : Unit = MkUnit
proc direct (u : Unit) : Unit visits [Console] = hd Unit (emit second)
proc explicit (u : Unit) : Unit visits [Console] =
  let x = emit second in hd Unit x
"#,
    );
}

/// The same dependent head must leave an already-tree-valued argument held,
/// instead of guessing that it performs into a plain value slot.
#[test]
fn dependent_domain_tree_argument_remains_held_under_fallback() {
    let mut env = rooted_env();
    env.elaborate_file(&format!(
        "{COST_PRE}fn hd (T : Type) (x : T) : Unit = MkUnit\n\
         proc direct (u : Unit) : Unit visits [Console] =\n\
           hd (HostIO APartial Unit) (action MkUnit)\n"
    ))
    .expect("dependent-domain tree argument stays held");
}
