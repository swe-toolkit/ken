//! RT-INTERP-FUNCTION-TYPE-CAST. Spec 16 §3.2, function types, and 42 §3.6: a
//! cast between two function types evaluates as the kernel reduces it, and so
//! does one between two data types that hold a function. The program rows, with
//! their native twins, are in `ken-cli`; these rows need the value itself.
//! Sources are inline, so no row reads a repository file.

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval_checked, CheckedNatIds, EvalStore};
use ken_interp::{apply, eval, EvalVal};
use ken_kernel::{inductive::peel_app, normalize, Context, Decl, Term};

// Adjacent dependent-match suites measured a 3 MiB minimum for the prelude and
// an indexed match. The fixed 8 MiB thread is independent of RUST_MIN_STACK.
const STACK_BYTES: usize = 8 * 1024 * 1024;

const PRELUDE: &str = "\
data Fin : Nat → Type where {
  FZero : (n : Nat) → Fin (Suc n);
  FSuc : (n : Nat) → Fin n → Fin (Suc n)
}
data Opt (a : Type) : Type where { Non : Opt a; Som : a → Opt a }
fn value (n : Nat) (x : Fin n) : Nat =
  match x { FZero m ↦ Zero; FSuc m i ↦ Suc (value m i) }
fn same_number (n : Nat) : Nat = n
fn next_number (n : Nat) : Nat = Suc n
fn Number (u : Nat) : Type = Nat
theorem same_type (t : Type) : Eq Type t t = Refl
fn transport (a : Type) (b : Type) (e : Eq Type a b) (x : a) : b = J (λt _. t) x e
const three : Nat = Suc (Suc (Suc Zero))
const at0 : Fin three = FZero (Suc (Suc Zero))
const at1 : Fin three = FSuc (Suc (Suc Zero)) (FZero (Suc Zero))
";

struct Answer {
    env: ElabEnv,
    store: EvalStore,
    body: Term,
    value: EvalVal,
}

/// Elaborate `source`, whose last declaration is `answer`, and evaluate it.
fn answer(source: &str) -> Answer {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(PRELUDE).expect("shared declarations");
    let ids = env
        .elaborate_file(source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    let answer = *ids.last().expect("an answer");
    let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(answer) else {
        panic!("{source}: expected a transparent answer");
    };
    let body = body.clone();
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let value = eval_checked(&body, ty, &env.env, &mut store)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    Answer {
        env,
        store,
        body,
        value,
    }
}

impl Answer {
    fn count(&self, value: &EvalVal) -> Option<String> {
        CheckedNatIds::from_prelude(&self.env.prelude_env)
            .count(value)
            .map(|count| format!("{count:?}"))
    }

    /// The number a kernel normal form stands for, or `None` when stuck.
    fn kernel_count(&self, term: &Term) -> Option<u64> {
        let mut term = normalize(&self.env.env, &Context::new(), term);
        let mut count = 0;
        loop {
            match term {
                Term::App(function, argument)
                    if matches!(&*function, Term::Constructor { id, .. }
                        if *id == self.env.prelude_env.suc_id) =>
                {
                    count += 1;
                    term = *argument;
                }
                Term::Constructor { id, .. } if id == self.env.prelude_env.zero_id => {
                    return Some(count)
                }
                _ => return None,
            }
        }
    }

    fn zero(&self) -> Term {
        Term::constructor(self.env.prelude_env.zero_id, vec![])
    }
}

fn on_stated_stack(row: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(row)
        .expect("spawn the row's thread")
        .join()
        .expect("the row panicked");
}

/// Promise: durable invariant. MEASURED: a function inside an option, cast to
/// an option of functions with a respelled type, is called and gives the
/// kernel's number; the first cast comes from an indexed match and the second
/// from a proved equality of types. The third field is a function that returns
/// the data type again, cast when it is called. CLAIMED: function types whose agreement
/// the value layer cannot settle do not refute the cast, and the field is cast
/// with them. THE GAP: two data types.
#[test]
fn a_function_inside_data_is_cast() {
    on_stated_stack(|| {
        let matched = "\
fn inside (n : Nat) (x : Fin n) (y : Fin n) : Opt (Fin n → Nat) =
  match x {
    FZero m ↦ match y {
      FZero _ ↦ Som (Fin (Suc m) → Nat) (λz. value (Suc m) z);
      FSuc _ j ↦ Som (Fin (Suc m) → Nat) (λz. value (Suc m) z)
    };
    FSuc m i ↦ match y {
      FZero _ ↦ Som (Fin (Suc m) → Nat) (λz. value (Suc m) z);
      FSuc _ j ↦ Som (Fin (Suc m) → Nat) (λz. value (Suc m) z)
    }
  }
const answer : Nat = match inside three at0 at1 { Non ↦ Zero; Som g ↦ g at1 }
";
        let respelled = "\
theorem same_option : Eq Type (Opt (Nat → Nat)) (Opt (Nat → Number Zero)) =
  same_type (Opt (Nat → Nat))
const answer : Nat =
  match transport (Opt (Nat → Nat)) (Opt (Nat → Number Zero)) same_option
    (Som (Nat → Nat) (λz. Suc z)) { Non ↦ Zero; Som g ↦ g Zero }
";
        let deferred = "\
data Later (a : Type) : Type where { Now : a → Later a; Wait : (Nat → Later a) → Later a }
theorem same_later : Eq Type (Later (Nat → Nat)) (Later (Nat → Number Zero)) =
  same_type (Later (Nat → Nat))
fn finish (w : Later (Nat → Number Zero)) : Nat =
  match w {
    Now f ↦ f Zero;
    Wait next ↦ match next Zero { Now f ↦ f Zero; Wait again ↦ Zero }
  }
const answer : Nat =
  finish (transport (Later (Nat → Nat)) (Later (Nat → Number Zero)) same_later
    (Wait (Nat → Nat) (λk. Now (Nat → Nat) (λz. Suc z))))
";
        let results = [matched, respelled, deferred].map(|source| {
            let row = answer(source);
            (row.kernel_count(&row.body), row.count(&row.value))
        });
        assert_eq!(
            results,
            [1, 1, 1].map(|n: u64| (Some(n), Some(n.to_string())))
        );
    });
}

/// Promise: durable invariant. AC-1's last row. MEASURED: the identity on
/// `CFn same_number`, cast to take a `CFn next_number`, returns its argument
/// with the parameter `same_number`, in the kernel and the interpreter; that
/// parameter maps Zero to Zero. Returning the function uncast would keep
/// `next_number`, which maps Zero to one. CLAIMED: the argument is cast before
/// the function sees it. THE GAP: the equality is a false axiom, because under
/// a true one the two parameters could not be told apart. Native cannot show a
/// parameter, so this row has no native twin.
#[test]
fn the_argument_is_cast_before_the_function_receives_it() {
    on_stated_stack(|| {
        let mut row = answer(
            "\
data CFn (f : Nat → Nat) : Type where { MkCFn : CFn f }
axiom ax : Eq Type (CFn same_number → CFn same_number) (CFn next_number → CFn same_number)
const answer : CFn same_number =
  transport (CFn same_number → CFn same_number) (CFn next_number → CFn same_number) ax
    (λc. c) (MkCFn next_number)
",
        );
        let normal = normalize(&row.env.env, &Context::new(), &row.body);
        let (head, parameters) = peel_app(&normal);
        assert!(matches!(head, Term::Constructor { .. }), "{normal:?}");
        let kernel = Term::app(parameters[0].clone(), row.zero());
        assert_eq!(row.kernel_count(&kernel), Some(0), "the kernel's parameter");

        let EvalVal::Ctor { args, .. } = row.value.clone() else {
            panic!("not a constructor: {:?}", row.value);
        };
        let zero = eval(&[], &row.zero(), &row.env.env, &mut row.store);
        let applied = apply(args[0].clone(), zero, &row.env.env, &mut row.store);
        assert_eq!(row.count(&applied).as_deref(), Some("0"));
    });
}

/// Promise: durable invariant. AC-2. MEASURED: a function's result whose cast
/// would change the type of a field, `Box Zero` to `Box one`, is stuck in the
/// kernel and `Unknown` here. CLAIMED: pushing a cast through a function does
/// not turn a stuck cast of its result into a value; returning the function
/// uncast would give one. THE GAP: one stuck shape, under a false axiom.
#[test]
fn a_stuck_result_cast_reports_the_hole() {
    on_stated_stack(|| {
        let row = answer(
            "\
data Box (n : Nat) : Type where { MkBox : Box n }
data CDep (f : Nat → Nat) : Type where { MkCDep : Box (f Zero) → CDep f }
axiom ax : Eq Type (Nat → CDep same_number) (Nat → CDep next_number)
const answer : Nat =
  match transport (Nat → CDep same_number) (Nat → CDep next_number) ax
    (λk. MkCDep same_number (MkBox Zero)) Zero { MkCDep b ↦ Suc Zero }
",
        );
        assert_eq!(row.kernel_count(&row.body), None, "the kernel is stuck");
        assert_eq!(row.value, EvalVal::Unknown);
    });
}

/// Promise: durable invariant. MEASURED: the kernel and the interpreter both
/// give 2 for the second part of a pair that is itself the refined part of
/// `(pair, proof)`. CLAIMED: erasure drops the proof from the value and from its
/// type alike, so the cast meets the pair the value is; a push that still saw
/// the refinement as a pair would return the wrong part. THE GAP: one shape;
/// the others are in `rt_interp_pair_type_cast`.
#[test]
fn a_refined_pair_is_not_cast_as_an_ordinary_pair() {
    on_stated_stack(|| {
        let arm = "(((Suc Zero, Suc (Suc Zero)), λz. value (Suc m) z), Proved)";
        let row = answer(&format!(
            "\
fn Two (u : Nat) : Type = (a : Nat) × Nat
fn refined (n : Nat) (x : Fin n) (y : Fin n)
    : ((p : ((w : Two Zero) × (Fin n → Nat))) × Equal Nat Zero Zero) =
  match x {{
    FZero m ↦ match y {{ FZero _ ↦ {arm}; FSuc _ j ↦ {arm} }};
    FSuc m i ↦ match y {{ FZero _ ↦ {arm}; FSuc _ j ↦ {arm} }}
  }}
const answer : Nat = (refined three at0 at1).1.1.2
"
        ));
        assert_eq!(row.kernel_count(&row.body), Some(2));
        assert_eq!(row.count(&row.value).as_deref(), Some("2"));
    });
}

/// Promise: durable invariant. MEASURED: a chain of 4096 cells that recurses
/// through `Opt` is cast on an 8 MiB stack without overflowing it, to the hole
/// or to the right number. The interpreter cannot find its two types equal,
/// because `Held` has a function for its parameter. CLAIMED: a cast does not
/// recurse on the native stack once per cell of the value, however the data
/// type recurses. THE GAP: one type.
#[test]
fn a_cast_of_a_long_chain_does_not_recurse_per_cell() {
    on_stated_stack(|| {
        let row = answer(
            "\
data Chain (a : Type) : Type where { Link : a → Opt (Chain a) → Chain a }
fn double (n : Nat) : Nat = match n { Zero ↦ Zero; Suc k ↦ Suc (Suc (double k)) }
fn power (n : Nat) : Nat = match n { Zero ↦ Suc Zero; Suc k ↦ double (power k) }
data Held (f : Nat → Nat) : Type where { MkHeld : Held f }
fn respelled (n : Nat) : Nat = same_number n
fn build (d : Nat) : Chain (Held same_number) =
  match d {
    Zero ↦ Link (Held same_number) (MkHeld same_number) (Non (Chain (Held same_number)));
    Suc e ↦
      Link (Held same_number) (MkHeld same_number) (Som (Chain (Held same_number)) (build e))
  }
fn first (c : Chain (Held respelled)) : Nat = match c { Link h rest ↦ Suc Zero }
theorem same_chain : Eq Type (Chain (Held same_number)) (Chain (Held respelled)) =
  same_type (Chain (Held same_number))
const twelve : Nat = double (double three)
const answer : Nat =
  first (transport (Chain (Held same_number)) (Chain (Held respelled)) same_chain
    (build (power twelve)))
",
        );
        let cast = row.count(&row.value);
        assert!(
            row.value == EvalVal::Unknown || cast.as_deref() == Some("1"),
            "{:?}",
            row.value
        );
    });
}
