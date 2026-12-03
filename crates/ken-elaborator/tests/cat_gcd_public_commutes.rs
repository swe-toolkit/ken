//! Spec 68 §30: checked public Gcd contract and commutation. The fixture
//! embeds the AC-0 client; this target does not run the separate CV seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const GCD: &str = "Algorithm.Numeric.Gcd";
const LAW: &str = "gcd::comm";
const OPEN: &str = "gcd_commutes";
const HELPERS: [&str; 4] = [
    "divides_antisym",
    "divides_successor_bound",
    "multiple_successor_bound",
    "zero_divides_successor",
];

const PREFIX: &str = r#"
import Algorithm.Numeric.Gcd (gcd, Divides, MkDivides, divides_gcd, gcd_divides_left, gcd_divides_right)

theorem gcd_commutes (a : Nat) (b : Nat) : Equal Nat (gcd a b) (gcd b a) = (proof comm for gcd) a b

fn gcd_left_witness (a : Nat) (b : Nat) : Divides (gcd a b) a = gcd_divides_left a b

fn common_divides_gcd (d : Nat) (a : Nat) (b : Nat) (da : Divides d a) (db : Divides d b) : Divides d (gcd b a) =
  divides_gcd d b a db da

const two : Nat = Suc (Suc Zero)
const four : Nat = Suc (Suc two)
const six : Nat = Suc (Suc four)
const eight : Nat = Suc (Suc six)

theorem gcd_four_six : Equal Nat (gcd four six) two = Proved

theorem gcd_six_four : Equal Nat (gcd six four) two = Proved

theorem gcd_four_eight : Equal Nat (gcd four eight) four = Proved

const two_divides_gcd_four_six : Divides two (gcd four six) =
  divides_gcd two four six (MkDivides two four two Proved) (MkDivides two six (Suc two) Proved)
"#;

const TWIN: &str =
    "theorem gcd_is_left (a : Nat) (b : Nat) : Equal Nat (gcd a b) a = (proof comm for gcd) a b\n";
const CLOSED_TWIN: &str = "theorem gcd_six_four_is_six : Equal Nat (gcd six four) six = Proved\n";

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

/// Durable invariant. MEASURED: the five preloaded providers retain their
/// trusted identities, and checked bodies cite the ruled contract and helper
/// IDs. CLAIMED: the commutation proof adds no trust or direct fuel-search
/// dependency. THE GAP: the contract itself still uses the existing search.
#[test]
fn public_contract_and_law_are_owned_checked_and_trust_neutral() {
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
    let antisym = env.globals["Core.Classes.LawfulClasses.leq_nat::antisym"];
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
    let divides = id("Divides");
    let family = env
        .env
        .inductive(divides)
        .expect("owned Divides is inductive");
    let constructor = env.globals[&format!("{GCD}.MkDivides")];
    let (parent, _) = env
        .env
        .constructor(constructor)
        .expect("MkDivides is a constructor");
    assert_eq!(parent.id, family.id, "MkDivides belongs to owned Divides");

    let mut ids = BTreeSet::from([divides, constructor]);
    for name in [
        LAW,
        "gcd",
        "divides_gcd",
        "gcd_divides_left",
        "gcd_divides_right",
    ]
    .into_iter()
    .chain(HELPERS)
    {
        let global = id(name);
        body(&env, global);
        assert!(ids.insert(global), "distinct owned identity for {name}");
    }
    let proof = body(&env, id(LAW));
    for dep in [
        "divides_antisym",
        "divides_gcd",
        "gcd_divides_left",
        "gcd_divides_right",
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
    let proof = body(&env, id("divides_antisym"));
    for (edge, dep) in [
        ("leq_nat::antisym", antisym),
        ("divides_successor_bound", id("divides_successor_bound")),
        ("zero_divides_successor", id("zero_divides_successor")),
    ] {
        assert!(mentions(proof, dep) > 0, "divides_antisym must cite {edge}");
    }
}

struct ClientGlobals {
    law: GlobalId,
    left: GlobalId,
    common: GlobalId,
    constructor: GlobalId,
}

fn accepted_prefix() -> (ElabEnv, ClientGlobals, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    let owned = load(&mut env, GCD);
    let ids = ClientGlobals {
        law: gcd_id(&env, &owned, LAW),
        left: gcd_id(&env, &owned, "gcd_divides_left"),
        common: gcd_id(&env, &owned, "divides_gcd"),
        constructor: env.globals[&format!("{GCD}.MkDivides")],
    };
    let before = trusted(&env);
    let clients = env
        .elaborate_file(PREFIX)
        .expect("AC-0 accepted prefix, including its six public imports, must check");
    assert_eq!(trusted(&env), before, "the accepted client adds no trust");
    (env, ids, clients)
}

fn assert_open_commutation(proof: &Term, law: GlobalId) {
    let Term::Lam(_, a_body) = proof else {
        panic!("{OPEN} must abstract a")
    };
    let Term::Lam(_, b_body) = a_body.as_ref() else {
        panic!("{OPEN} must abstract b")
    };
    let Term::App(head, b) = b_body.as_ref() else {
        panic!("{OPEN} must pass b")
    };
    let Term::App(head, a) = head.as_ref() else {
        panic!("{OPEN} must pass a")
    };
    assert!(
        matches!(a.as_ref(), Term::Var(1)) && matches!(b.as_ref(), Term::Var(0)),
        "{OPEN} must pass open a and b in order"
    );
    assert!(
        matches!(head.as_ref(), Term::Const { id, .. } if *id == law),
        "{OPEN} must apply the exact owned law"
    );
}

fn check_numerals(env: &mut ElabEnv) {
    let mut checks = String::new();
    for (name, n) in [("two", 2), ("four", 4), ("six", 6), ("eight", 8)] {
        let numeral = (0..n).fold("Zero".to_owned(), |pred, _| format!("(Suc {pred})"));
        checks.push_str(&format!(
            "theorem {name}_is_{n}_successors : Equal Nat {name} {numeral} = Proved\n"
        ));
    }
    env.elaborate_file(&checks)
        .expect("the closed controls must have the ruled Nat operands");
}

/// Durable invariant. MEASURED: the open body passes its real arguments to
/// the owned proof, executable Gcd controls give 2, 2 and 4, and the imported
/// constructor builds the public contract's inputs. CLAIMED: selective
/// imports expose a usable checked contract. THE GAP: these closed controls
/// do not prove the generic law or exhaust all private declaration kinds.
#[test]
fn selective_imports_support_open_and_closed_clients() {
    let (mut env, ids, clients) = accepted_prefix();
    let client = |name| body(&env, owned_id(&env, &clients, name));
    assert_open_commutation(client(OPEN), ids.law);
    assert!(mentions(client("gcd_left_witness"), ids.left) > 0);
    assert!(mentions(client("common_divides_gcd"), ids.common) > 0);
    let witness = client("two_divides_gcd_four_six");
    assert!(mentions(witness, ids.common) > 0);
    assert_eq!(
        mentions(witness, ids.constructor),
        2,
        "both contract premises must use MkDivides"
    );
    for name in ["gcd_four_six", "gcd_six_four", "gcd_four_eight"] {
        let proved = env.env.tt_id();
        assert!(
            matches!(client(name), Term::Const { id, .. } if *id == proved),
            "{name} must compute independently of the open law"
        );
    }
    check_numerals(&mut env);
    for name in [
        "GcdSpec",
        "gcd_fuel",
        "gcd_spec",
        "gcd_fuel_spec",
        "divides_add",
        "BoolView",
    ]
    .into_iter()
    .chain(HELPERS)
    {
        match env.elaborate_file(&format!("import {GCD} ({name})")) {
            Err(ElabError::UnboundName { name: unbound, .. }) => {
                assert_eq!(unbound, format!("{GCD}.{name}"))
            }
            other => panic!("{name} must stay unimportable: {other:?}"),
        }
    }
    eprintln!(
        "AC-0 prefix: {} checked declarations; gcd controls 2, 2, 4",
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
        Err(ElabError::TypeMismatch { span: at, reason }) if proof == "Refl" && &at == token => {
            eprintln!("{subject}: elaboration TypeMismatch at {at:?}: {reason}");
        }
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if proof != "Refl"
            && span.start <= at.start
            && at.start <= token.start
            && token.end <= at.end
            && at.end <= span.end =>
        {
            eprintln!("{subject}: KernelRejected(TypeMismatch) at {at:?}");
        }
        other => panic!("{subject} must refuse within its own theorem at {proof}: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the open law-application twin and the false
/// closed `(6, 4)` instance fail in their own declarations. CLAIMED: gcd is
/// not generally the left operand. THE GAP: the accepted `(4, 8)` control
/// shows that equality to the left operand is sometimes valid.
#[test]
fn left_operand_twins_refuse_on_fresh_prefixes() {
    check_refusal(TWIN, "gcd_is_left", "(proof comm for gcd) a b");
    check_refusal(CLOSED_TWIN, "gcd_six_four_is_six", "Proved");
}

/// Durable invariant. MEASURED: both computation-only terminals refuse on
/// the same open signature as the accepted law application. CLAIMED: the
/// accepted client does not reduce to a trivial proof. THE GAP: these two
/// probes do not prescribe a unique way to prove commutation.
#[test]
fn open_commutation_refuses_refl_and_proved() {
    let ast = parse_decls(PREFIX).expect("accepted prefix parses");
    let mut heads = ast.iter().filter_map(|decl| match decl {
        SourceDecl::TheoremDecl {
            name, span, body, ..
        } if name == OPEN => Some(&PREFIX[span.start..body.span().start]),
        _ => None,
    });
    let head = heads.next().expect("open commutation client exists");
    assert!(heads.next().is_none(), "open commutation client is unique");
    for (subject, proof) in [("open_refl", "Refl"), ("open_proved", "Proved")] {
        let source = format!("{}{proof}\n", head.replacen(OPEN, subject, 1));
        check_refusal(&source, subject, proof);
    }
}
