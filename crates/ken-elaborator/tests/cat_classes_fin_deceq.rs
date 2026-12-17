//! The canonical `DecEq (Fin n)` instance in `Core.Classes.LawfulClasses`:
//! a client imports its dictionary by name and runs `eq`, `sound` and
//! `complete` on positions below three, and two wrong comparisons are
//! refused by the kernel inside the `sound` proof.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole};
use ken_kernel::{postulates_reachable, Decl, GlobalId, Term};

const MODULE: &str = "Core.Classes.LawfulClasses";
const PACKAGE: &str = include_str!("../../../catalog/packages/Core/Classes/LawfulClasses.ken.md");

/// The client: the dictionary imported by name, five comparisons at
/// `n = 3`, and `sound` and `complete` applied to one concrete pair.
const CLIENT: &str = r#"
import Core.Classes.LawfulClasses (DecEq, IsTrue, DecEq_instance_Fin)
import Data.Vector.Vector (Fin, FZero, FSuc)

const three : Nat = Suc (Suc (Suc Zero))
const at_zero : Fin three = FZero (Suc (Suc Zero))
const at_one : Fin three = FSuc (Suc (Suc Zero)) (FZero (Suc Zero))
const at_two : Fin three = FSuc (Suc (Suc Zero)) (FSuc (Suc Zero) (FZero Zero))

const zero_zero : Bool = (DecEq_instance_Fin three).eq at_zero at_zero
const zero_one : Bool = (DecEq_instance_Fin three).eq at_zero at_one
const one_zero : Bool = (DecEq_instance_Fin three).eq at_one at_zero
const one_two : Bool = (DecEq_instance_Fin three).eq at_one at_two
const two_two : Bool = (DecEq_instance_Fin three).eq at_two at_two

theorem two_sound : Equal (Fin three) at_two at_two =
  (DecEq_instance_Fin three).sound at_two at_two Proved

theorem two_complete : IsTrue two_two =
  (DecEq_instance_Fin three).complete at_two at_two Refl
"#;

/// Each comparison and the value the contract gives it: `FZero`/`FZero`,
/// `FZero`/`FSuc` both ways, and `FSuc`/`FSuc` unequal and equal.
const COMPARISONS: [(&str, bool); 5] = [
    ("zero_zero", true),
    ("zero_one", false),
    ("one_zero", false),
    ("one_two", false),
    ("two_two", true),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn loaded() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("LawfulClasses roots-loads with its Vector import");
    env
}

/// A kernel claim that the comparison `name` computes to `value`.
fn claim(name: &str, value: bool) -> String {
    let value = if value { "True" } else { "False" };
    format!("theorem claim_{name} : Equal Bool {name} {value} = Proved\n")
}

/// Whether `source` checks after the client, in a fresh environment.
/// Import, name and parse failures are not refusals.
fn checks_after_client(source: &str) -> bool {
    let mut env = loaded();
    env.elaborate_file(CLIENT).expect("the client checks");
    match env.elaborate_file(source) {
        Ok(_) => true,
        Err(ElabError::KernelRejected { .. } | ElabError::TypeMismatch { .. }) => false,
        Err(other) => panic!("claim must reach checking: {other:?}"),
    }
}

/// PROMISE CLASS: normative compatibility vector; each value is the
/// contract's answer for its pair.
/// MEASURED: a client imports `DecEq_instance_Fin` by name from
/// LawfulClasses; at `n = 3`, `eq` computes `True` on `FZero`/`FZero` and on
/// `FSuc`/`FSuc` of equal predecessors and `False` on `FZero`/`FSuc` both
/// ways and on `FSuc`/`FSuc` of unequal predecessors, each claim checked by
/// the kernel; the claim of the opposite value is refused for every pair.
/// `sound` and `complete` apply to the pair `at_two`, `at_two`. The client
/// adds no trusted identity.
/// CLAIMED: the dictionary decides equality of positions and its law fields
/// are usable by a client.
/// THE GAP: five pairs at one bound; the laws themselves are kernel-checked
/// in the package.
#[test]
fn client_imports_the_dictionary_and_eq_decides_positions_below_three() {
    let mut env = loaded();
    let before = trusted(&env);
    env.elaborate_file(CLIENT).expect("the client checks");
    assert_eq!(trusted(&env), before, "the client adds no trust");
    let claims: String = COMPARISONS
        .iter()
        .map(|(name, value)| claim(name, *value))
        .collect();
    env.elaborate_file(&claims)
        .expect("every comparison computes the contract's value");
    for (name, value) in COMPARISONS {
        assert!(
            !checks_after_client(&claim(name, !value)),
            "the opposite value of {name} is refused"
        );
    }
}

/// PROMISE CLASS: durable invariant.
/// MEASURED: the instance and `fin_eq` are checked definitions owned by
/// LawfulClasses. Every postulate reachable from the instance is already in
/// the compiler base's trusted set, taken in the same environment before
/// LawfulClasses loads; the only one is the prelude's record terminator,
/// which every class dictionary reaches.
/// CLAIMED: the instance adds no trust.
/// THE GAP: the package's whole-load trust window is measured by the
/// LawfulClasses consumers' own tests.
#[test]
fn the_instance_is_checked_and_adds_no_postulate() {
    let mut env = ElabEnv::new().expect("compiler base");
    let base = trusted(&env);
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("LawfulClasses roots-loads with its Vector import");
    let instance = env.globals[&format!("{MODULE}.DecEq_instance_Data.Vector.Vector.Fin")];
    for id in [instance, env.globals[&format!("{MODULE}.fin_eq")]] {
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{id:?} is a checked definition"
        );
    }
    let reached = postulates_reachable(&env.env, &Term::const_(instance, vec![]));
    assert!(
        reached.is_subset(&base),
        "DecEq (Fin n) reaches only the compiler base's trust: {:?}",
        reached.difference(&base).collect::<Vec<_>>()
    );
}

/// The package's Ken fence that declares `instance DecEq (Fin n)`.
fn fin_fence() -> &'static str {
    let mut selected = None;
    for fence in extract_ken_md(PACKAGE)
        .expect("LawfulClasses extracts")
        .fences
        .into_iter()
        .filter(|fence| fence.role == KenMdFenceRole::Source)
    {
        let source = &PACKAGE[fence.body_range];
        let declares = parse_decls(source)
            .expect("LawfulClasses fence parses")
            .iter()
            .any(|decl| fin_instance(decl, source));
        if declares {
            assert!(selected.replace(source).is_none(), "one Fin instance fence");
        }
    }
    selected.expect("LawfulClasses declares DecEq (Fin n)")
}

fn fin_instance(decl: &SourceDecl, source: &str) -> bool {
    matches!(decl, SourceDecl::InstanceDecl { class_name, .. } if class_name == "DecEq")
        && source[decl.span().start..decl.span().end].starts_with("instance DecEq (Fin n)")
}

/// A unit holding the fence's declarations except the instance, which only
/// the class owner may declare, with `edit` applied to `fin_eq`'s text, and
/// `extra` appended.
fn unit(edit: Option<(&str, &str)>, extra: &str) -> String {
    let fence = fin_fence();
    let mut kept = Vec::new();
    for decl in parse_decls(fence).expect("fence parses") {
        if fin_instance(&decl, fence) {
            continue;
        }
        let text = &fence[decl.span().start..decl.span().end];
        let text = match edit {
            Some((honest, mutant)) if decl.name() == "fin_eq" => {
                assert_eq!(text.matches(honest).count(), 1, "fin_eq writes {honest}");
                text.replace(honest, mutant)
            }
            _ => text.to_owned(),
        };
        kept.push(text);
    }
    format!(
        "import Core.Classes.LawfulClasses (IsTrue)\n\
         import Core.Logic.Transport (cong)\n\
         import Data.Vector.Vector (Fin, FZero, FSuc)\n\n{}\n\n{extra}\n",
        kept.join("\n\n")
    )
}

/// The operation alone, with `edit`, and `extra` appended.
fn operation_unit(edit: Option<(&str, &str)>, extra: &str) -> String {
    let full = unit(edit, "");
    let decls = parse_decls(&full).expect("unit parses");
    let operation = decls
        .iter()
        .find(|decl| decl.name() == "fin_eq")
        .expect("the unit declares fin_eq");
    let imports: Vec<&str> = decls
        .iter()
        .filter(|decl| matches!(decl, SourceDecl::ImportDecl { .. }))
        .map(|decl| &full[decl.span().start..decl.span().end])
        .collect();
    format!(
        "{}\n\n{}\n\n{extra}\n",
        imports.join("\n"),
        &full[operation.span().start..operation.span().end]
    )
}

/// `None` when `unit` checks; otherwise the declaration whose kernel or type
/// refusal it is. Import, name and parse failures are not refusals, and
/// neither is a refusal inside a module the unit imports.
fn refusal(unit: &str) -> Option<String> {
    let mut env = ElabEnv::new().expect("strict unit environment");
    match env.elaborate_isolated_file_strict_v1(&[root()], unit) {
        Ok(_) => None,
        Err(ElabError::KernelRejected { span, .. } | ElabError::TypeMismatch { span, .. }) => {
            let refused = parse_decls(unit)
                .expect("unit parses")
                .into_iter()
                .find(|decl| decl.span().start <= span.start && span.start < decl.span().end)
                .map(|decl| decl.name().to_owned())
                .unwrap_or_else(|| {
                    panic!("refusal at {span:?} is outside the unit: an imported module failed")
                });
            Some(refused)
        }
        Err(other) => panic!("unit must reach checking: {other:?}"),
    }
}

/// A row of the operation alone: the comparison of `left` and `right` at
/// `n = 3` is `False`.
fn false_row(left: &str, right: &str) -> String {
    format!(
        "const three : Nat = Suc (Suc (Suc Zero))\n\
         const at_zero : Fin three = FZero (Suc (Suc Zero))\n\
         const at_one : Fin three = FSuc (Suc (Suc Zero)) (FZero (Suc Zero))\n\
         const at_two : Fin three = FSuc (Suc (Suc Zero)) (FSuc (Suc Zero) (FZero Zero))\n\
         theorem row : Equal Bool (fin_eq three {left} {right}) False = Proved\n"
    )
}

/// `eq` returns `True` on `FZero`/`FSuc`.
const ZERO_SUCC_TRUE: (&str, &str) = ("FSuc _ j ↦ False", "FSuc _ j ↦ True");
/// `eq` on `FSuc i`/`FSuc j` returns `True` without comparing `i` and `j`.
const SUCC_SUCC_TRUE: (&str, &str) = ("FSuc _ j ↦ fin_eq m i j", "FSuc _ j ↦ True");

/// PROMISE CLASS: durable invariant.
/// MEASURED: the package's own `Fin` section, without its instance, checks
/// in an isolated unit. With `eq` returning `True` on `FZero`/`FSuc`, the row
/// `fin_eq three at_zero at_one = False` is refused and the section is
/// refused in `fin_eq_sound_zero`. With `eq` returning `True` on any two
/// `FSuc`, the row `fin_eq three at_one at_two = False` is refused and the
/// section is refused in `fin_eq_sound_succ`. Both rows check on the honest
/// operation.
/// CLAIMED: each wrong comparison fails to check at `sound`, not only in a
/// row.
/// THE GAP: two mutations of the operation; the honest proofs are checked by
/// the package load.
#[test]
fn wrong_comparisons_are_refused_at_sound() {
    assert_eq!(refusal(&unit(None, "")), None, "the honest section checks");
    for (edit, left, right, lemma) in [
        (ZERO_SUCC_TRUE, "at_zero", "at_one", "fin_eq_sound_zero"),
        (SUCC_SUCC_TRUE, "at_one", "at_two", "fin_eq_sound_succ"),
    ] {
        let row = false_row(left, right);
        assert_eq!(
            refusal(&operation_unit(None, &row)),
            None,
            "the honest {left}/{right} row checks"
        );
        assert_eq!(
            refusal(&operation_unit(Some(edit), &row)).as_deref(),
            Some("row"),
            "the mutant {left}/{right} row is refused"
        );
        assert_eq!(
            refusal(&unit(Some(edit), "")).as_deref(),
            Some(lemma),
            "the mutant section is refused in {lemma}"
        );
    }
}
