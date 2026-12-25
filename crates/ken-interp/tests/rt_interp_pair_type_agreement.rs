//! RT-INTERP-PAIR-TYPE-AGREEMENT. Spec 16 §3.2 and 42 §3.6: a value cast
//! between two types that the kernel converts is returned unchanged, however
//! the pair and function types inside them are written, and types that differ
//! are not taken as equal. A list shows it, because a cast that is not
//! regular stops at the list's tail. The reported programs, with their native
//! twins, are in `ken-cli`. Sources are inline, so no row reads a file.

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval_checked, CheckedNatIds, EvalStore};
use ken_kernel::{normalize, Context, Decl, Term};

const DECLARATIONS: &str = "\
data Fin : Nat → Type where {
  FZero : (n : Nat) → Fin (Suc n);
  FSuc : (n : Nat) → Fin n → Fin (Suc n)
}
data Num : Nat → Type where { MkNum : (k : Nat) → Num k }
data Fam : (Nat → Nat) → Type where { MkFam : (f : Nat → Nat) → Fam f }
data Tag : Type where { TA : Tag; TB : Tag }
data IB : Int → Type where { MkIB : (k : Int) → IB k }
data NN a = MkNN Nat
data Both (a : Type) (b : Type) : Type where { MkBoth : a → b → Both a b }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc k ↦ Suc (plus k b) }
fn double (n : Nat) : Nat = match n { Zero ↦ Zero; Suc k ↦ Suc (Suc (double k)) }
fn idn (n : Nat) : Nat = n
fn number (n : Nat) (x : Num n) : Nat = match x { MkNum k ↦ k }
const one : Nat = Suc Zero
const two : Nat = Suc one
fn Payload (t : Tag) (n : Nat) : Type = match t { TA ↦ Fin n; TB ↦ Nat }
fn Other (t : Tag) (n : Nat) : Type = match t { TA ↦ Nat; TB ↦ Nat }
fn AtNat (n : Nat) : Type = (a : Nat) × Fin n
fn WithNat (u : Nat) (a : Type) : Type = (k : Nat) × a
fn Beside (n : Nat) : Type = (b : Nat) × Num n
fn Through (h : Nat → Nat) : Type = (b : Nat) × Num (h b)
fn Unused (h : Nat → Nat) : Type = (a : Nat) × Fam idn
fn over (a : Int) (n : Nat) : Int = div_int a 0
fn six_over (n : Nat) : Int = over 6 n
fn seven_over (n : Nat) : Int = over 7 n
fn six_rest (n : Nat) : Int = mod_int 6 0
fn nought (n : Nat) : Int = 0
fn number_of (n : Nat) : Int = match n { Zero ↦ 0; Suc k ↦ add_int (number_of k) 1 }
fn any_over (k : Nat) (n : Nat) : Int = div_int (number_of k) (sub_int (number_of n) (number_of n))
theorem same_type (a : Type) : Eq Type a a = Refl
fn transport (a : Type) (b : Type) (e : Eq Type a b) (x : a) : b = J (λt _. t) x e
";

/// Name, element type, the same type as the target writes it, an element, and
/// the number to read from the element `p`, which is 1.
type Equal = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// Equal because both sides are one term. Their values hold a function or a
/// stuck number, which no comparison of values can settle.
const AS_WRITTEN: [Equal; 5] = {
    const fn same(
        name: &'static str,
        ty: &'static str,
        value: &'static str,
        read: &'static str,
    ) -> Equal {
        (name, ty, ty, value, read)
    }
    [
        same(
            "function_index",
            "((a : Nat) × Fam idn)",
            "(one, MkFam idn)",
            "p.1",
        ),
        same(
            "stuck_in_an_inner_pair",
            "((a : Nat) × Beside (double a))",
            "(one, (Zero, MkNum two))",
            "p.1",
        ),
        same(
            "function_in_an_inner_pair",
            "((a : Nat) × Through double)",
            "(one, (Zero, MkNum Zero))",
            "p.1",
        ),
        same(
            "unused_function",
            "(Unused double)",
            "(one, MkFam idn)",
            "p.1",
        ),
        same(
            "function_to_function",
            "(Nat → Fam idn)",
            "(λz. MkFam idn)",
            "one",
        ),
    ]
};

/// Equal because their second parts have equal values, or are the same stuck
/// function of arguments that do.
const BY_VALUE: [Equal; 17] = [
    (
        "zero_divisor_behind_a_function",
        "((a : Nat) × (Nat → NN (IB (any_over one one))))",
        "((a : Nat) × (Nat → NN (IB (any_over one (idn one)))))",
        "(one, λz. MkNN (IB (any_over one one)) one)",
        "p.1",
    ),
    (
        "written_pair_in_a_pair",
        "((a : Nat) × ((b : Num (double a)) × Fin two))",
        "((a : Nat) × ((b : Num (double (idn a))) × Fin (plus one one)))",
        "(one, (MkNum two, FZero one))",
        "p.1",
    ),
    (
        "written_function_in_a_pair",
        "((a : Nat) × (Num (double a) → Fin two))",
        "((a : Nat) × (Num (double (idn a)) → Fin (plus one one)))",
        "(one, λz. FZero one)",
        "p.1",
    ),
    (
        "two_deep_pairs",
        "((a : Nat) × ((b : Num (double a)) × ((c : Num (double a)) × Fin two)))",
        "((a : Nat) × ((b : Num (double a)) × ((c : Num (double a)) × Fin (plus one one))))",
        "(one, (MkNum two, (MkNum two, FZero one)))",
        "p.1",
    ),
    (
        "two_deep_functions",
        "((a : Nat) × (Num (double a) → (Num (double a) → Fin two)))",
        "((a : Nat) × (Num (double a) → (Num (double a) → Fin (plus one one))))",
        "(one, λz. λw. FZero one)",
        "p.1",
    ),
    (
        "inner_binder_used",
        "((a : Nat) × ((b : Nat) × ((c : Num (plus a b)) × Num b)))",
        "((a : Nat) × ((b : Nat) × ((c : Num (plus (idn a) b)) × Num (idn b))))",
        "(one, (Zero, (MkNum one, MkNum Zero)))",
        "p.1",
    ),
    (
        "index",
        "((a : Nat) × Fin two)",
        "((a : Nat) × Fin (plus one one))",
        "(one, FZero one)",
        "p.1",
    ),
    (
        "index_under_the_binder",
        "((a : Nat) × Num a)",
        "((a : Nat) × Num (plus Zero a))",
        "(one, MkNum one)",
        "p.1",
    ),
    (
        "helper_or_inline",
        "(AtNat two)",
        "((a : Nat) × Fin two)",
        "(one, FZero one)",
        "p.1",
    ),
    (
        "stuck_index",
        "((a : Nat) × Num (plus a Zero))",
        "((a : Nat) × Num (plus a (idn Zero)))",
        "(one, MkNum one)",
        "p.1",
    ),
    (
        "stuck_type",
        "((t : Tag) × Payload t two)",
        "((t : Tag) × Payload t (plus one one))",
        "(TB, one)",
        "match p.1 { TA ↦ Zero; TB ↦ one }",
    ),
    (
        "stuck_type_inside_data",
        "((t : Tag) × Both (Payload t two) Nat)",
        "((t : Tag) × Both (Payload t (plus one one)) Nat)",
        "(TB, MkBoth (Payload TB two) Nat Zero one)",
        "match p.2 { MkBoth x y ↦ y }",
    ),
    (
        "stuck_type_through_a_helper",
        "((t : Tag) × WithNat Zero (Payload t two))",
        "((t : Tag) × WithNat Zero (Payload t (plus one one)))",
        "(TB, (one, Zero))",
        "p.2.1",
    ),
    (
        "stuck_index_through_a_helper",
        "((a : Nat) × Beside (double a))",
        "((a : Nat) × Beside (double (idn a)))",
        "(one, (Zero, MkNum two))",
        "p.1",
    ),
    (
        "dependent_function",
        "((a : Nat) → Num a)",
        "((a : Nat) → Num (plus Zero a))",
        "(λx. MkNum x)",
        "number one (p one)",
    ),
    (
        "function_in_the_first_part",
        "((f : Nat → Fin two) × Nat)",
        "((f : Nat → Fin (plus one one)) × Nat)",
        "(λz. FZero one, one)",
        "p.2",
    ),
    (
        "generic_function",
        "((h : Nat → Nat) × Num (h Zero))",
        "((h : Nat → Nat) × Num (h (idn Zero)))",
        "(λz. one, MkNum one)",
        "p.1 Zero",
    ),
];

/// Name, element type, a type that differs from it, and an element.
const DIFFERENT: [(&str, &str, &str, &str); 22] = [
    (
        "zero_divisors_differ",
        "((a : Nat) × (Nat → NN (IB (six_over one))))",
        "((a : Nat) × (Nat → NN (IB (seven_over one))))",
        "(one, λz. MkNN (IB (six_over one)) one)",
    ),
    (
        "zero_divisor_of_another_number",
        "((a : Nat) × (Nat → NN (IB (any_over one one))))",
        "((a : Nat) × (Nat → NN (IB (any_over two one))))",
        "(one, λz. MkNN (IB (any_over one one)) one)",
    ),
    (
        "zero_divisor_or_a_number",
        "((a : Nat) × (Nat → NN (IB (six_over one))))",
        "((a : Nat) × (Nat → NN (IB (nought one))))",
        "(one, λz. MkNN (IB (six_over one)) one)",
    ),
    (
        "division_or_remainder",
        "((a : Nat) × (Nat → NN (IB (six_over one))))",
        "((a : Nat) × (Nat → NN (IB (six_rest one))))",
        "(one, λz. MkNN (IB (six_over one)) one)",
    ),
    (
        "index",
        "((a : Nat) × Fin one)",
        "((a : Nat) × Fin two)",
        "(one, FZero Zero)",
    ),
    (
        "captured_index",
        "(AtNat one)",
        "(AtNat two)",
        "(one, FZero Zero)",
    ),
    (
        "index_under_the_binder",
        "((a : Nat) × Num a)",
        "((a : Nat) × Num (Suc a))",
        "(one, MkNum one)",
    ),
    (
        "first_part",
        "((a : Fin one) × Nat)",
        "((a : Fin two) × Nat)",
        "(FZero Zero, one)",
    ),
    (
        "other_binder",
        "((a : Nat) × ((b : Nat) × Num a))",
        "((a : Nat) × ((b : Nat) × Num b))",
        "(one, (one, MkNum one))",
    ),
    (
        "other_function_binder",
        "((h : Nat → Nat) × ((k : Nat → Nat) × Num (h Zero)))",
        "((h : Nat → Nat) × ((k : Nat → Nat) × Num (k Zero)))",
        "(idn, (idn, MkNum Zero))",
    ),
    (
        "stuck_type_at_another_index",
        "((t : Tag) × Payload t one)",
        "((t : Tag) × Payload t two)",
        "(TB, one)",
    ),
    (
        "stuck_type_through_a_helper",
        "((t : Tag) × WithNat Zero (Payload t one))",
        "((t : Tag) × WithNat Zero (Payload t two))",
        "(TB, (one, Zero))",
    ),
    (
        "stuck_type_of_another_name",
        "((t : Tag) × Payload t one)",
        "((t : Tag) × Other t one)",
        "(TB, one)",
    ),
    (
        "bound_or_constant",
        "((a : Nat) × Num a)",
        "((a : Nat) × Num Zero)",
        "(Zero, MkNum Zero)",
    ),
    (
        "function_result",
        "(Nat → Fin one)",
        "(Nat → Fin two)",
        "(λz. FZero Zero)",
    ),
    (
        "dependent_function",
        "((a : Nat) → Num a)",
        "((a : Nat) → Num Zero)",
        "(λz. MkNum z)",
    ),
    // From here on the kernel's full normaliser does not finish.
    (
        "written_inner_index",
        "((a : Nat) × ((b : Num (double a)) × Fin one))",
        "((a : Nat) × ((b : Num (double a)) × Fin two))",
        "(one, (MkNum two, FZero Zero))",
    ),
    (
        "written_first",
        "((a : Nat) × ((b : Num (double a)) × Nat))",
        "((a : Nat) × ((b : Num (double (Suc a))) × Nat))",
        "(one, (MkNum two, one))",
    ),
    (
        "written_pair_or_function",
        "((a : Nat) × ((b : Num (double a)) × Nat))",
        "((a : Nat) × (Num (double a) → Nat))",
        "(one, (MkNum two, one))",
    ),
    (
        "written_other_binder",
        "((a : Nat) × ((b : Nat) × ((c : Num (double a)) × Num a)))",
        "((a : Nat) × ((b : Nat) × ((c : Num (double a)) × Num b)))",
        "(one, (one, (MkNum two, MkNum one)))",
    ),
    (
        "written_function_result",
        "((a : Nat) × (Num (double a) → Fin one))",
        "((a : Nat) × (Num (double a) → Fin two))",
        "(one, λz. FZero Zero)",
    ),
    (
        "stuck_arguments_swapped",
        "((a : Nat) × ((b : Nat) × Num (plus a b)))",
        "((a : Nat) × ((b : Nat) × Num (plus b a)))",
        "(one, (one, MkNum two))",
    ),
];

fn elaborate(source: &str) -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    env
}

fn body<'a>(env: &'a ElabEnv, name: &str) -> (&'a Term, &'a Term) {
    match env.env.lookup(env.globals[name]) {
        Some(Decl::Transparent { body, ty, .. }) => (body, ty),
        other => panic!("{name}: expected a transparent answer, got {other:?}"),
    }
}

/// The interpreter's number, or the start of whatever it gave instead.
fn interpreted(env: &ElabEnv, name: &str) -> Result<String, String> {
    let (body, ty) = body(env, name);
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let value = eval_checked(body, ty, &env.env, &mut store).expect("checked erasure");
    match CheckedNatIds::from_prelude(&env.prelude_env).count(&value) {
        Some(count) => Ok(format!("{count:?}")),
        None => Err(format!("{value:.40?}")),
    }
}

/// Whether the kernel's normal form is one, or `None` when it is stuck.
fn kernel_gives_one(env: &ElabEnv, name: &str) -> Option<bool> {
    match normalize(&env.env, &Context::new(), body(env, name).0) {
        Term::App(function, argument) => match (&*function, &*argument) {
            (Term::Constructor { id: suc, .. }, Term::Constructor { id: zero, .. }) => {
                Some(*suc == env.prelude_env.suc_id && *zero == env.prelude_env.zero_id)
            }
            _ => None,
        },
        Term::Constructor { .. } => Some(false),
        _ => None,
    }
}

/// Each row casts a list whose other component is written two ways, so that no
/// cast is skipped for having one term as both of its types.
fn equal_rows_give_one(rows: &[Equal]) {
    let mut source = DECLARATIONS.to_owned();
    for (name, from, to, value, read) in rows {
        let (from_cell, to_cell) = (
            format!("(Both {from} (Fin two))"),
            format!("(Both {to} (Fin (plus one one)))"),
        );
        source += &format!(
            "\
theorem {name}_same : Eq Type (List {from_cell}) (List {to_cell}) = same_type (List {from_cell})
const {name} : Nat =
  match transport (List {from_cell}) (List {to_cell}) {name}_same
    (Cons {from_cell} (MkBoth {from} (Fin two) {value} (FZero one)) (Nil {from_cell})) {{
    Nil ↦ Zero;
    Cons h t ↦ match h {{ MkBoth p q ↦ {read} }}
  }}
"
        );
    }
    let env = elaborate(&source);
    let found: Vec<_> = rows
        .iter()
        .map(|(name, ..)| (*name, kernel_gives_one(&env, name), interpreted(&env, name)))
        .collect();
    let expected: Vec<_> = rows
        .iter()
        .map(|(name, ..)| (*name, Some(true), Ok("1".to_owned())))
        .collect();
    assert_eq!(found, expected);
}

/// Promise: durable invariant. MEASURED: five lists, cast between types whose
/// pair or function type is one term on both sides, give the kernel's number.
/// CLAIMED: such types agree without their values being compared, and a capture
/// that the second part never mentions cannot refuse them. THE GAP: a function
/// value that the second part does mention still refuses, unless it is a
/// constant.
#[test]
fn types_written_alike_agree() {
    equal_rows_give_one(&AS_WRITTEN);
}

/// Promise: durable invariant. MEASURED: seventeen lists, cast between two
/// spellings of a pair or function type, give the kernel's number. CLAIMED:
/// second parts are compared by what they evaluate to at an argument nothing is
/// known about, and by name and arguments where that is stuck. THE GAP: two
/// spellings that hold a function value, or that only the kernel's η relates.
#[test]
fn types_written_differently_agree_by_value() {
    equal_rows_give_one(&BY_VALUE);
}

/// Promise: durable invariant. MEASURED: two lists that an indexed match
/// returns give the kernel's number. Each is cast at two values of the index
/// that are equal. CLAIMED: both readings are also tried where the evaluator
/// meets a cast, not only for an equation between two types: the first list
/// holds a function, which only the first reading accepts, and the second has
/// two spellings of the index, which only the second does. THE GAP: the shapes
/// of the two tests above are not repeated here.
#[test]
fn a_list_returned_by_an_indexed_match_agrees() {
    let mut source = DECLARATIONS.to_owned();
    for (name, cell, value, read) in [
        (
            "beside_a_function",
            "(Both ((a : Nat) × Fam idn) (Fin @))",
            "(MkBoth ((a : Nat) × Fam idn) (Fin (Suc m)) (one, MkFam idn) (FZero m))",
            "match h { MkBoth p q ↦ p.1 }",
        ),
        (
            "indexed_second_part",
            "((a : Nat) × Fin @)",
            "(one, FZero m)",
            "h.1",
        ),
    ] {
        let (ty, made) = (cell.replace('@', "n"), cell.replace('@', "(Suc m)"));
        let arm = format!("Cons {made} {value} (Nil {made})");
        source += &format!(
            "\
fn {name}_at (n : Nat) (x : Fin n) (y : Fin n) : List {ty} =
  match x {{
    FZero m ↦ match y {{ FZero _ ↦ {arm}; FSuc _ j ↦ {arm} }};
    FSuc m i ↦ match y {{ FZero _ ↦ {arm}; FSuc _ j ↦ {arm} }}
  }}
const {name} : Nat =
  match {name}_at two (FZero one) (FSuc one (FZero Zero)) {{ Nil ↦ Zero; Cons h t ↦ {read} }}
"
        );
    }
    let env = elaborate(&source);
    for name in ["beside_a_function", "indexed_second_part"] {
        let found = (kernel_gives_one(&env, name), interpreted(&env, name));
        assert_eq!(found, (Some(true), Ok("1".to_owned())), "{name}");
    }
}

/// Promise: durable invariant. AC-2. MEASURED: twenty-two lists cast between
/// types that differ, along a false axiom. The kernel is stuck, and the
/// interpreter gives the hole; taking the types as equal would give one.
/// CLAIMED: neither reading identifies types that differ in a domain, an index,
/// a binder, a name or an argument, and a zero divisor equals nothing but the
/// same division. THE GAP: the kernel is not asked about the last six rows,
/// whose stuck form its full normaliser does not finish.
#[test]
fn types_that_differ_do_not_agree() {
    let mut source = DECLARATIONS.to_owned();
    for (name, from, to, value) in DIFFERENT {
        source += &format!(
            "\
axiom {name}_false : Eq Type (List {from}) (List {to})
const {name} : Nat =
  match transport (List {from}) (List {to}) {name}_false (Cons {from} {value} (Nil {from})) {{
    Nil ↦ Zero;
    Cons h t ↦ one
  }}
"
        );
    }
    let env = elaborate(&source);
    for (name, ..) in &DIFFERENT[..DIFFERENT.len() - 6] {
        assert_eq!(kernel_gives_one(&env, name), None, "kernel: {name}");
    }
    let found = DIFFERENT.map(|(name, ..)| (name, interpreted(&env, name)));
    let expected = DIFFERENT.map(|(name, ..)| (name, Err("Unknown".to_owned())));
    assert_eq!(found, expected);
}
