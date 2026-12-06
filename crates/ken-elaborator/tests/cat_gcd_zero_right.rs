//! Spec 68 §31: checked `gcd::zero_r`, its open and closed clients, and the
//! derived left form. The fixture embeds the AC-0 client; this target does
//! not run the separate CV seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const GCD: &str = "Algorithm.Numeric.Gcd";
const LAW: &str = "gcd::zero_r";
const OPEN: &str = "gcd_zero_right";
const PRIVATE: [&str; 3] = ["divides_antisym", "divides_self", "divides_zero"];

const PREFIX: &str = r#"
import Algorithm.Numeric.Gcd (gcd, Divides, MkDivides, divides_gcd, gcd_divides_left, gcd_divides_right)

import Core.Logic.Transport (trans)

theorem gcd_zero_right (a : Nat) : Equal Nat (gcd a Zero) a = (proof zero_r for gcd) a

theorem gcd_zero_left (b : Nat) : Equal Nat (gcd Zero b) b =
  trans Nat (gcd Zero b) (gcd b Zero) b ((proof comm for gcd) Zero b) ((proof zero_r for gcd) b)

const four : Nat = Suc (Suc (Suc (Suc Zero)))

theorem gcd_four_zero : Equal Nat (gcd four Zero) four = Proved

theorem gcd_zero_zero : Equal Nat (gcd Zero Zero) Zero = Proved

theorem gcd_four_zero_law : Equal Nat (gcd four Zero) four = (proof zero_r for gcd) four
"#;

const TWIN: &str =
    "theorem gcd_zero_is_zero (a : Nat) : Equal Nat (gcd a Zero) Zero = (proof zero_r for gcd) a\n";
const CLOSED_TWIN: &str =
    "theorem gcd_four_zero_is_zero : Equal Nat (gcd four Zero) Zero = Proved\n";

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn owned_id(env: &ElabEnv, owned: &[GlobalId], name: &str) -> GlobalId {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to its checked unit"
    );
    id
}

fn gcd_id(env: &ElabEnv, owned: &[GlobalId], name: &str) -> GlobalId {
    owned_id(env, owned, &format!("{GCD}.{name}"))
}

fn body(env: &ElabEnv, id: GlobalId) -> &Term {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{id:?} must have a checked Transparent body");
    };
    body
}

fn mentions(term: &Term, dependency: GlobalId) -> usize {
    let mut pending = vec![term];
    let mut count = 0;
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } | Term::Constructor { id, .. } if *id == dependency)
        {
            count += 1;
        }
        pending.extend(term.children());
    }
    count
}

/// SOURCE: numerical §31; Architect AC-0 sections 1, 2 and 4.
/// PROMISE CLASS: durable invariant.
/// MEASURED: the five preloaded providers retain their trusted identities
/// across the Gcd load; `gcd::zero_r` is owned, Transparent, distinct from
/// `gcd::comm`, and its body cites the ruled contract and private helpers
/// but neither fuel declaration.
/// CLAIMED: the zero law adds no trust and does not depend on the fuel
/// search directly.
/// THE GAP: the contract it uses still rests on the existing search.
#[test]
fn zero_law_is_owned_checked_and_trust_neutral() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Core.Logic.OrdResult",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust must be populated");
    let owned = load(&mut env, GCD);
    let after = trusted(&env);
    assert_eq!(before, after, "Gcd adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "Gcd owns no trusted identity"
    );
    eprintln!("Gcd trusted GlobalIds: {} → {}", before.len(), after.len());

    let id = |name| gcd_id(&env, &owned, name);
    let law = id(LAW);
    assert_ne!(law, id("gcd::comm"), "{LAW} is its own declaration");
    let proof = body(&env, law);
    for dep in [
        "divides_antisym",
        "gcd_divides_left",
        "divides_gcd",
        "divides_self",
        "divides_zero",
    ] {
        assert!(mentions(proof, id(dep)) > 0, "{LAW} must cite owned {dep}");
    }
    for dep in ["gcd_fuel", "gcd_fuel_spec"] {
        assert_eq!(
            mentions(proof, id(dep)),
            0,
            "{LAW} must not cite {dep} directly"
        );
    }
}

fn accepted_prefix() -> (ElabEnv, GlobalId, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    let owned = load(&mut env, GCD);
    let law = gcd_id(&env, &owned, LAW);
    let before = trusted(&env);
    let clients = env
        .elaborate_file(PREFIX)
        .expect("AC-0 accepted prefix must check");
    assert_eq!(trusted(&env), before, "the accepted client adds no trust");
    (env, law, clients)
}

fn assert_open_zero_right(proof: &Term, law: GlobalId) {
    let Term::Lam(_, a_body) = proof else {
        panic!("{OPEN} must abstract a")
    };
    let Term::App(head, a) = a_body.as_ref() else {
        panic!("{OPEN} must pass a")
    };
    assert!(
        matches!(a.as_ref(), Term::Var(0)),
        "{OPEN} must pass open a"
    );
    assert!(
        matches!(head.as_ref(), Term::Const { id, .. } if *id == law),
        "{OPEN} must apply the exact owned law"
    );
}

/// SOURCE: numerical §31; Architect AC-0 sections 3 and 5.
/// PROMISE CLASS: durable invariant with exact values scoped to this fixture.
/// MEASURED: the open client passes its argument to the owned law; the left
/// form checks through `comm`, `zero_r` and `trans`; the closed controls
/// `gcd 4 0 = 4` and `gcd 0 0 = 0` close by `Proved`; `four` is four
/// successors; the private helpers refuse selective import.
/// CLAIMED: the law is usable by open clients, and the left form needs no
/// second public law.
/// THE GAP: closed controls do not prove the generic law.
#[test]
fn open_left_and_closed_clients_check() {
    let (mut env, law, clients) = accepted_prefix();
    let client = |name| body(&env, owned_id(&env, &clients, name));
    assert_open_zero_right(client(OPEN), law);
    assert!(
        mentions(client("gcd_zero_left"), law) > 0,
        "the left form must use the owned zero law"
    );
    assert!(mentions(client("gcd_four_zero_law"), law) > 0);
    let proved = env.env.tt_id();
    for name in ["gcd_four_zero", "gcd_zero_zero"] {
        assert!(
            matches!(client(name), Term::Const { id, .. } if *id == proved),
            "{name} must compute independently of the law"
        );
    }
    env.elaborate_file(
        "theorem four_is_four_successors : Equal Nat four (Suc (Suc (Suc (Suc Zero)))) = Proved\n",
    )
    .expect("the closed control must use the ruled operand");
    for name in PRIVATE {
        match env.elaborate_file(&format!("import {GCD} ({name})")) {
            Err(ElabError::UnboundName { name: unbound, .. }) => {
                assert_eq!(unbound, format!("{GCD}.{name}"))
            }
            other => panic!("{name} must stay unimportable: {other:?}"),
        }
    }
    eprintln!(
        "AC-0 prefix: {} checked declarations; gcd controls 4, 0",
        clients.len()
    );
}

fn check_refusal(source: &str, subject: &str, proof: &str) {
    let ast = parse_decls(source).expect("isolated refusal parses");
    let [SourceDecl::TheoremDecl {
        name, span, body, ..
    }] = ast.as_slice()
    else {
        panic!("{subject} must be one theorem");
    };
    assert_eq!(name, subject);
    let token = body.span();
    assert_eq!(&source[token.start..token.end], proof);
    let (mut env, _, _) = accepted_prefix();
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if span.start <= at.start
            && at.start <= token.start
            && token.end <= at.end
            && at.end <= span.end =>
        {
            eprintln!("{subject}: KernelRejected(TypeMismatch) at {at:?}");
        }
        other => panic!("{subject} must refuse within its own theorem at {proof}: {other:?}"),
    }
}

/// SOURCE: numerical §31; Architect AC-0 section 5 refused twins.
/// PROMISE CLASS: durable invariant.
/// MEASURED: on fresh accepted prefixes, the open law-application twin and
/// the closed `gcd 4 0 = 0` claim refuse with KernelRejected(TypeMismatch)
/// inside their own declarations, while the same forms on the true claims
/// check in the prefix.
/// CLAIMED: gcd with a zero right input is not Zero in general.
/// THE GAP: the accepted `gcd 0 0 = 0` control shows the Zero claim holds
/// at `a = Zero`.
#[test]
fn zero_result_twins_refuse_on_fresh_prefixes() {
    check_refusal(TWIN, "gcd_zero_is_zero", "(proof zero_r for gcd) a");
    check_refusal(CLOSED_TWIN, "gcd_four_zero_is_zero", "Proved");
}
