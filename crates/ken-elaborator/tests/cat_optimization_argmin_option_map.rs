//! Spec 72 §4.9 and Architect AC-0, Rulings 2–4. Durable invariants:
//! public proof reuse, exact trust, privacy, and composed-cost selection.
//! The CV seed is package-test input, not an official conformance run.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{
    extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole, Span, Type,
};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const ARGMIN: &str = "Algorithm.Optimization.Argmin";
const MIN: &str = "argmin_option_map";
const MAX: &str = "argmax_option_map";
const MIN_OPEN: &str = "argmin_option_map_open";
const MAX_OPEN: &str = "argmax_option_map_open";
const TWIN: &str = "refused_uncomposed_cost";
const SEED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../conformance/stdlib/optimization/seed-argmin-option-map.md"
);

fn roots() -> [PathBuf; 1] {
    [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&roots(), module)
        .unwrap_or_else(|error| panic!("{module} roots-loads: {error:?}"))
}

fn loaded() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    load(&mut env, ARGMIN);
    env
}

fn trusted_ids(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn law_id(env: &ElabEnv, law: &str) -> GlobalId {
    env.globals[&format!("{ARGMIN}.{law}")]
}

fn cites(env: &ElabEnv, client: &str, law: GlobalId) -> bool {
    let (_, body) = env
        .env
        .transparent_body(env.globals[client])
        .unwrap_or_else(|| panic!("{client} has a checked Transparent proof"));
    let mut pending = vec![&body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == law) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

const GENERIC: &str = r#"import Algorithm.Optimization.Argmin
  (argmin_option, argmax_option, argmin_option_map, argmax_option_map)
import Data.Collections.Derived (map)
import Core.Function.Combinators (comp)

fn client_image (a : Type) (b : Type) (f : a → b) (outcome : Option a) : Option b =
  match outcome {
    None ↦ None b;
    Some y ↦ Some b (f y)
  }

theorem client_min
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : List a)
    : Equal (Option b)
        (argmin_option b cost (map a b f xs))
        (client_image a b f (argmin_option a (comp a b Nat cost f) xs)) =
  argmin_option_map a b f cost xs

theorem client_max
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : List a)
    : Equal (Option b)
        (argmax_option b cost (map a b f xs))
        (client_image a b f (argmax_option a (comp a b Nat cost f) xs)) =
  argmax_option_map a b f cost xs
"#;

/// MEASURED: provider/package/client trusted sets agree by identity; a
/// selective client at distinct abstract types cites each owned Transparent
/// law. CLAIMED: both generic laws are public without adding trust or a
/// premise. THE GAP: inherited provider assumptions are not audited here.
#[test]
fn generic_option_map_laws_are_owned_transparent_and_add_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Function.Combinators",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
        "Data.Collections.NonEmpty",
    ] {
        load(&mut env, provider);
    }
    let before = trusted_ids(&env);
    let owned = load(&mut env, ARGMIN);
    let after = trusted_ids(&env);
    eprintln!(
        "Argmin trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(before, after, "Argmin adds no trusted identity");
    env.elaborate_file(GENERIC)
        .expect("both generic selective imports and applications check");
    assert_eq!(after, trusted_ids(&env), "generic client adds no trust");
    for (client, law) in [("client_min", MIN), ("client_max", MAX)] {
        let id = law_id(&env, law);
        assert!(owned.contains(&id), "Argmin owns {law}");
        assert!(matches!(env.env.lookup(id), Some(Decl::Transparent { .. })));
        assert!(cites(&env, client, id), "{client} cites the owned {law}");
    }
}

fn seed() -> String {
    std::fs::read_to_string(SEED).unwrap_or_else(|error| panic!("read CV seed {SEED}: {error}"))
}

fn seed_clients(seed: &str) -> impl Iterator<Item = (&str, Vec<SourceDecl>)> {
    extract_ken_md(seed)
        .expect("seed fences extract")
        .fences
        .into_iter()
        .filter(|fence| fence.role == KenMdFenceRole::Source)
        .map(move |fence| {
            let source = &seed[fence.body_range];
            (source, parse_decls(source).expect("seed client parses"))
        })
}

fn prefix(seed: &str) -> &str {
    // The refusal fence repeats the accepted client before appending the twin.
    let mut accepted = seed_clients(seed).filter(|(_, decls)| {
        let has = |row| decls.iter().any(|decl| decl.name() == row);
        has(MIN_OPEN) && has(MAX_OPEN) && !has(TWIN)
    });
    let (source, _) = accepted.next().expect("accepted CV client");
    assert!(accepted.next().is_none(), "unambiguous accepted CV client");
    source
}

fn refused_twin(seed: &str) -> &str {
    let mut twins = seed_clients(seed).flat_map(|(source, decls)| {
        decls.into_iter().filter_map(move |decl| match &decl {
            SourceDecl::TheoremDecl { name, span, .. } if name == TWIN => {
                Some(&source[span.start..span.end])
            }
            _ => None,
        })
    });
    let twin = twins.next().expect("actual CV twin");
    assert!(twins.next().is_none(), "unambiguous CV twin");
    twin
}

fn inside(span: &Span, claim: &Span) -> bool {
    claim.start <= span.start && span.start < span.end && span.end <= claim.end
}

/// Append one probe to a fresh copy of the complete positive client. A
/// refusal elsewhere (including in the prefix) cannot satisfy this check.
fn assert_refuses(prefix: &str, probe: &str, refl: bool) {
    let decls = parse_decls(probe).expect("isolated probe parses");
    let [SourceDecl::TheoremDecl {
        name, span, body, ..
    }] = decls.as_slice()
    else {
        panic!("expected a single refused theorem");
    };
    let offset = prefix.len() + 1;
    let claim = Span::new(offset + span.start, offset + span.end);
    let proof = Span::new(offset + body.span().start, offset + body.span().end);
    match loaded().elaborate_file(&format!("{prefix}\n{probe}")) {
        Err(ElabError::TypeMismatch { span, reason })
            if refl && inside(&span, &proof) && reason.contains("not convertible") =>
        {
            eprintln!("{name}: Refl TypeMismatch at {span:?}");
        }
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if !refl && inside(&span, &claim) && inside(&proof, &span) => {
            eprintln!("{name}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{name} must refuse at its own proof: {other:?}"),
    }
}

/// MEASURED: the actual open rows cite their respective laws; the closed
/// observations cite neither; the actual isolated twin kernel-refuses.
/// CLAIMED: the law cannot justify dropping cost composition. THE GAP:
/// only the independent closed value controls establish a false instance.
#[test]
fn actual_seed_checks_and_its_uncomposed_twin_refuses() {
    let seed = seed();
    let prefix = prefix(&seed);
    let mut env = loaded();
    let before = trusted_ids(&env);
    env.elaborate_file(prefix)
        .expect("complete CV prefix checks");
    let min = law_id(&env, MIN);
    let max = law_id(&env, MAX);
    assert!(cites(&env, MIN_OPEN, min) && !cites(&env, MIN_OPEN, max));
    assert!(cites(&env, MAX_OPEN, max) && !cites(&env, MAX_OPEN, min));
    for row in [
        "argmin_mapped_value",
        "argmin_composed_value",
        "argmin_uncomposed_value",
        "argmax_mapped_value",
        "argmax_uncomposed_value",
    ] {
        assert!(
            !cites(&env, row, min) && !cites(&env, row, max),
            "{row} checks independently"
        );
    }
    assert_eq!(before, trusted_ids(&env), "seed client adds no trust");
    assert_refuses(prefix, refused_twin(&seed), false);
}

/// Copy the actual open theorem under a fresh test name, preserving its
/// parsed binders and type except for an explicitly substituted right side.
fn open_probe(prefix: &str, row: &str, probe: &str, rhs: Option<&str>, proof: &str) -> String {
    for decl in parse_decls(prefix).expect("accepted prefix parses") {
        if let SourceDecl::TheoremDecl {
            name,
            params,
            theorem,
            body,
            ..
        } = &decl
        {
            if name != row {
                continue;
            }
            let start = params.first().expect("open input binder").span.start;
            let end = body.span().start;
            let signature = if let Some(rhs) = rhs {
                let Type::TApp(_, right, _) = theorem else {
                    panic!("{row} has an applied equality type");
                };
                let span = right.span();
                format!(
                    "{}{rhs}{}",
                    &prefix[start..span.start],
                    &prefix[span.end..end]
                )
            } else {
                prefix[start..end].to_owned()
            };
            return format!("theorem {probe} {signature}{proof}\n");
        }
    }
    panic!("missing open seed theorem {row}");
}

/// MEASURED: on each open goal, `Proved` fails at the kernel boundary and
/// `Refl` is refused for non-convertibility. CLAIMED: these clients do not
/// close by computation alone. THE GAP: a different checked proof may exist.
#[test]
fn neither_open_selector_law_closes_by_computation() {
    let seed = seed();
    let prefix = prefix(&seed);
    for (row, by_proved, by_refl) in [
        (MIN_OPEN, "min_by_proved", "min_by_refl"),
        (MAX_OPEN, "max_by_proved", "max_by_refl"),
    ] {
        assert_refuses(
            prefix,
            &open_probe(prefix, row, by_proved, None, "Proved"),
            false,
        );
        assert_refuses(
            prefix,
            &open_probe(prefix, row, by_refl, None, "Refl"),
            true,
        );
    }
}

/// MEASURED: the max mirror and the max goal with the min proof both
/// kernel-refuse, and the closed false min equality refuses even by Proved.
/// The closed Nil observation checks without a law. CLAIMED: the selectors
/// cannot share a proof application, and empty selection computes to None.
/// THE GAP: the closed rows witness these fixtures, not the generic types.
#[test]
fn selector_and_cost_are_not_interchangeable_but_nil_computes() {
    let seed = seed();
    let prefix = prefix(&seed);
    let mirror = open_probe(
        prefix,
        MAX_OPEN,
        "max_uncomposed_probe",
        Some("(image (argmax_option Nat identity_cost xs))"),
        "argmax_option_map Nat Nat reverse_three identity_cost xs",
    );
    let wrong_selector = open_probe(
        prefix,
        MAX_OPEN,
        "max_by_min_probe",
        None,
        "argmin_option_map Nat Nat reverse_three identity_cost xs",
    );
    assert_refuses(prefix, &mirror, false);
    assert_refuses(prefix, &wrong_selector, false);
    assert_refuses(
        prefix,
        r#"theorem closed_uncomposed_probe :
    Equal (Option Nat)
      (argmin_option Nat identity_cost (map Nat Nat reverse_three xs3))
      (image (argmin_option Nat identity_cost xs3)) = Proved
"#,
        false,
    );

    let mut env = loaded();
    let nil = r#"theorem min_mapped_nil :
    Equal (Option Nat)
      (argmin_option Nat identity_cost (map Nat Nat reverse_three (Nil Nat)))
      (None Nat) = Proved
"#;
    env.elaborate_file(&format!("{prefix}\n{nil}"))
        .expect("mapping and selecting from Nil computes to None");
    for law in [MIN, MAX] {
        assert!(!cites(&env, "min_mapped_nil", law_id(&env, law)));
    }
}

/// MEASURED: the named selective import is unbound. CLAIMED: the helper is
/// not public API. THE GAP: this is not an exhaustive export roster.
#[test]
fn option_image_is_private() {
    match loaded().elaborate_file("import Algorithm.Optimization.Argmin (option_image)\n") {
        Err(ElabError::UnboundName { name, .. }) if name == format!("{ARGMIN}.option_image") => {}
        other => panic!("option_image must refuse selective import: {other:?}"),
    }
}
