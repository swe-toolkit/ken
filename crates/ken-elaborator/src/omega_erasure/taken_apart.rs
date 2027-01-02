//! Recursive functions that take a pair with a function in it. Native code has no value for
//! a function, so it has none for such a pair. It does take a function as an argument of
//! its own. So the function is compiled a second time, with the parts of the pair as its
//! parameters:
//!
//! ```text
//! put = λd x xs. .. d.1 x y .. put d x ys ..
//! ```
//! gets beside it `put' = λbefore other x xs. put (before, other) x xs`. What is compiled for
//! `put'` is the body of `put` with that pair for `d`, and a call `put (f, 7) x xs` becomes
//! `put' f 7 x xs`, in that body too. The kernel checks `put'`, which does not recur: it
//! unfolds to `put`.
//!
//! A value of a data type with one constructor is taken apart in the same way, into the
//! fields of the constructor: `put'` is then `λbefore other x xs. put (MkCmp before other) x xs`.
//! A type that stands in its own fields, such as a command with its subcommands, is taken apart
//! once: a value of it among its own parts stays whole.
//! No step needs a value to be equal to the constructor of its own fields: a call whose
//! argument is not written as a constructor stays a call of `put`.

use super::*;
use ken_kernel::KernelResult;

/// How an argument is given: whole, or as the parts of a pair or of a constructor.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Given {
    Whole,
    Parts(Vec<Given>),
}

/// The second form of a recursive function.
pub(crate) struct TakenApart {
    /// The definition that the kernel holds.
    pub(crate) id: GlobalId,
    pub(crate) ty: Term,
    given: Vec<Given>,
}

/// The type of a function whose answer is no type.
pub(super) fn is_function_type(env: &GlobalEnv, ctx: &Context, ty: &Term) -> bool {
    let mut ctx = ctx.clone();
    let mut ty = whnf(env, &ctx, ty);
    let mut arrows = 0;
    while let Term::Pi(domain, codomain) = ty {
        ctx.push(*domain);
        ty = whnf(env, &ctx, &codomain);
        arrows += 1;
    }
    arrows > 0 && !matches!(ty, Term::Type(_) | Term::Omega(_))
}

/// What the values of a type are made of.
struct Made {
    /// The types of the parts, each in the scope of those before it.
    parts: Vec<Term>,
    /// The constructor, given its parameters. `None` for a pair.
    constructor: Option<Term>,
    /// The family, if it stands in its own fields.
    comes_back: Option<GlobalId>,
}

/// The parts of the values of `ty`. `None` unless it is a type of pairs, or a data type with
/// one constructor and no index.
fn made(env: &GlobalEnv, ctx: &Context, ty: &Term) -> Option<Made> {
    let ty = whnf(env, ctx, ty);
    if let Term::Sigma(first, second) = ty {
        return Some(Made {
            parts: vec![*first, *second],
            constructor: None,
            comes_back: None,
        });
    }
    let (Term::IndFormer { id, level_args }, params) = peel_app(&ty) else {
        return None;
    };
    let family = env.inductive(id)?;
    let [constructor] = &family.constructors[..] else {
        return None;
    };
    if !family.indices.is_empty() {
        return None;
    }
    let comes_back = constructor.args.iter().any(|field| names(field, id));
    let mut rest = subst_levels(&constructor.type_, &family.level_params, &level_args);
    for param in &params {
        let Term::Pi(_, codomain) = rest else {
            return None;
        };
        rest = subst0(&codomain, param);
    }
    let mut parts = Vec::new();
    while let Term::Pi(field, codomain) = rest {
        parts.push(*field);
        rest = *codomain;
    }
    let head = Term::Constructor {
        id: constructor.id,
        level_args,
    };
    Some(Made {
        parts,
        constructor: Some(params.into_iter().fold(head, Term::app)),
        comes_back: comes_back.then_some(id),
    })
}

/// Whether `t` names the family `id`.
fn names(t: &Term, id: GlobalId) -> bool {
    matches!(t, Term::IndFormer { id: named, .. } if *named == id)
        || t.children().into_iter().any(|child| names(child, id))
}

/// How many parts of `ty` are no proofs, whether one of them is a function, and how an
/// argument of the type is given.
///
/// `within` has the families that stand in their own fields and whose parts are being listed.
/// A value of one of them stays whole there: `data Loop = MkLoop Loop (Int → Int)` has no last
/// part. Other families are not in it, since they end by themselves, and `Pair (Pair a b) c` is
/// taken apart twice. A family can come back only in its own fields, because Ken has no mutual
/// families (`spec/10-kernel/14-inductive.md` section 8.6). With those, `comes_back` has to
/// look through the others too.
fn given(
    env: &GlobalEnv,
    ctx: &mut Context,
    ty: &Term,
    within: &mut Vec<GlobalId>,
) -> KernelResult<(usize, bool, Given)> {
    if is_omega_classified(env, ctx, ty)? {
        return Ok((0, false, Given::Whole));
    }
    let Some(made) = made(env, ctx, ty) else {
        return Ok((1, is_function_type(env, ctx, ty), Given::Whole));
    };
    if made
        .comes_back
        .is_some_and(|family| within.contains(&family))
    {
        return Ok((1, false, Given::Whole));
    }
    let around = within.len();
    within.extend(made.comes_back);
    let depth = ctx.len();
    let (mut running, mut holds, mut all) = (0, false, Vec::new());
    for part in made.parts {
        let (of_part, part_holds, how) = given(env, ctx, &part, within)?;
        running += of_part;
        holds |= part_holds;
        all.push(how);
        ctx.push(part);
    }
    ctx.truncate(depth);
    within.truncate(around);
    // With proofs alone beside it, the function stands for the whole pair. A constructor
    // is a value of its own around it.
    let is_value = made.constructor.is_some();
    let is_apart = is_value || running > 1 || all.iter().any(|how| *how != Given::Whole);
    let how = if holds && is_apart {
        Given::Parts(all)
    } else {
        Given::Whole
    };
    Ok((running.max(usize::from(is_value)), holds, how))
}

/// Binds the parts of an argument of type `ty`, adding their types to `bound`, and answers
/// the value that they make.
fn bind(env: &GlobalEnv, ctx: &mut Context, how: &Given, ty: Term, bound: &mut Vec<Term>) -> Term {
    let Given::Parts(all) = how else {
        ctx.push(ty.clone());
        bound.push(ty);
        return Term::var(0);
    };
    let of = made(env, ctx, &ty).expect("a type that is taken apart has parts");
    let before = bound.len();
    let mut values = Vec::<Term>::new();
    for (i, (part, how)) in of.parts.iter().zip(all).enumerate() {
        let at = bound.len();
        let part = subst_tel(&shift(part, (at - before) as i64, i), &values);
        let value = bind(env, ctx, how, part, bound);
        let new = (bound.len() - at) as i64;
        for earlier in &mut values {
            *earlier = shift(earlier, new, 0);
        }
        values.push(value);
    }
    let all = (bound.len() - before) as i64;
    if let Some(constructor) = of.constructor {
        return values
            .into_iter()
            .fold(shift(&constructor, all, 0), Term::app);
    }
    let second = values.pop().expect("the second half");
    let first = values.pop().expect("the first half");
    Term::Ascript(
        Box::new(Term::pair(first, second)),
        Box::new(shift(&ty, all, 0)),
    )
}

/// The second form of the function `id : ty := body`, if it has a parameter to take apart.
/// `env` then holds it, and is copied only for that. With it comes the body to compile, not
/// yet normalized.
pub(crate) fn take_apart(
    env: &mut Cow<'_, GlobalEnv>,
    id: GlobalId,
    ty: &Term,
    body: &Term,
) -> KernelResult<Option<(TakenApart, Term)>> {
    let mut ctx = Context::new();
    let (mut made, mut args) = (Vec::new(), Vec::<Term>::new());
    let mut all_given = Vec::new();
    // The rest of the type and of the body, behind the last parameter that is taken apart.
    let mut taken = None;
    let (mut rest, mut inside) = (ty.clone(), body.clone());
    while let (Term::Pi(domain, codomain), Term::Lam(_, inner)) = (&rest, &inside) {
        let (_, _, how) = given(env, &mut ctx, domain, &mut Vec::new())?;
        let before = made.len();
        let value = bind(env, &mut ctx, &how, (**domain).clone(), &mut made);
        let new = (made.len() - before) as i64;
        let next = subst0(&shift(codomain, new, 1), &value);
        let inner = subst0(&shift(inner, new, 1), &value);
        for a in &mut args {
            *a = shift(a, new, 0);
        }
        args.push(value);
        let is_whole = how == Given::Whole;
        all_given.push(how);
        (rest, inside) = (next, inner);
        if !is_whole {
            taken = Some((made.len(), args.clone(), rest.clone(), inside.clone()));
        }
    }
    let Some((parameters, args, rest, inside)) = taken else {
        return Ok(None);
    };
    made.truncate(parameters);
    all_given.truncate(args.len());
    let pis = |rest| {
        made.iter()
            .rev()
            .fold(rest, |ty, domain| Term::pi(domain.clone(), ty))
    };
    let lambdas = |rest| {
        made.iter()
            .rev()
            .fold(rest, |t, domain| Term::lam(domain.clone(), t))
    };
    let call = args
        .into_iter()
        .fold(Term::const_(id, Vec::new()), Term::app);
    let (ty, body) = (pis(rest), lambdas(inside));
    let id = ken_kernel::declare_def(env.to_mut(), Vec::new(), ty.clone(), lambdas(call))?;
    let second = TakenApart {
        id,
        ty,
        given: all_given,
    };
    Ok(Some((second, body)))
}

/// The arguments of a call of a second form, and what is bound in front of it.
#[derive(Default)]
struct Passed {
    /// The types and values of `let`s, outermost first, each in the scope of those before.
    bound: Vec<(Term, Term)>,
    args: Vec<Term>,
}

impl Passed {
    /// Adds the arguments that stand for `value`, which stands in the scope of `bound`. What
    /// it binds around a pair or a constructor is bound around the call, so it is computed
    /// once. `None` if a value that is taken apart is not written as one of these: it would
    /// be computed once for each of its parts.
    fn add(&mut self, mut value: Term, how: &Given) -> Option<()> {
        let Given::Parts(all) = how else {
            self.args.push(value);
            return Some(());
        };
        let parts = loop {
            match value {
                Term::Ascript(inner, _) => value = *inner,
                Term::Let { ty, val, body } => {
                    self.bound.push((*ty, *val));
                    for a in &mut self.args {
                        *a = shift(a, 1, 0);
                    }
                    value = *body;
                }
                Term::Pair(a, b) => break vec![*a, *b],
                value => {
                    let (Term::Constructor { .. }, mut args) = peel_app(&value) else {
                        return None;
                    };
                    // The parameters of the type stand in front of the fields.
                    break args.split_off(args.len().checked_sub(all.len())?);
                }
            }
        };
        let before = self.bound.len();
        for (part, how) in parts.iter().zip(all) {
            let new = (self.bound.len() - before) as i64;
            self.add(shift(part, new, 0), how)?;
        }
        Some(())
    }
}

/// The call of `second` that stands for one of the first form with `args`. `None` if that
/// does not give all that is taken apart.
fn split_call(second: &TakenApart, args: &[Term]) -> Option<Term> {
    if args.len() < second.given.len() {
        return None;
    }
    let mut passed = Passed::default();
    for (i, a) in args.iter().enumerate() {
        let a = shift(a, passed.bound.len() as i64, 0);
        passed.add(a, second.given.get(i).unwrap_or(&Given::Whole))?;
    }
    let head = Term::const_(second.id, Vec::new());
    let call = passed.args.into_iter().fold(head, Term::app);
    Some(
        passed
            .bound
            .into_iter()
            .rev()
            .fold(call, |body, (ty, val)| Term::Let {
                ty: Box::new(ty),
                val: Box::new(val),
                body: Box::new(body),
            }),
    )
}

/// `t`, a normal form, with each call of a function in `taken` that gives all that is taken
/// apart as a call of its second form.
pub(crate) fn pass_parts(t: &Term, taken: &BTreeMap<GlobalId, TakenApart>) -> Term {
    let Term::App(..) = t else {
        return with_running_parts(t, &mut |part| pass_parts(part, taken));
    };
    let (head, args) = peel_app(t);
    let args: Vec<_> = args.iter().map(|a| pass_parts(a, taken)).collect();
    let head = match head {
        Term::Const { id, level_args } => {
            let second = taken.get(&id);
            if let Some(call) = second.and_then(|second| split_call(second, &args)) {
                return call;
            }
            Term::Const { id, level_args }
        }
        head => pass_parts(&head, taken),
    };
    args.into_iter().fold(head, Term::app)
}

/// `t` with `walked` for each part that runs. A type, a motive and a proof stay as they are.
pub(super) fn with_running_parts(t: &Term, walked: &mut dyn FnMut(&Term) -> Term) -> Term {
    let mut boxed = |t: &Term| Box::new(walked(t));
    match t {
        Term::Lam(domain, body) => Term::Lam(domain.clone(), boxed(body)),
        Term::Let { ty, val, body } => Term::Let {
            ty: ty.clone(),
            val: boxed(val),
            body: boxed(body),
        },
        Term::App(f, a) => Term::App(boxed(f), boxed(a)),
        Term::Pair(a, b) => Term::Pair(boxed(a), boxed(b)),
        Term::Proj1(x) => Term::Proj1(boxed(x)),
        Term::Proj2(x) => Term::Proj2(boxed(x)),
        Term::Ascript(x, ty) => Term::Ascript(boxed(x), ty.clone()),
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.clone(),
            motive: motive.clone(),
            methods: methods.iter().map(|method| *boxed(method)).collect(),
            indices: indices.clone(),
            scrut: boxed(scrut),
        },
        Term::Cast(a, b, e, x) => Term::Cast(a.clone(), b.clone(), e.clone(), boxed(x)),
        Term::J(motive, base, equation) => Term::J(motive.clone(), boxed(base), equation.clone()),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => Term::QuotElim {
            motive: motive.clone(),
            method: boxed(method),
            respect: respect.clone(),
            scrut: boxed(scrut),
        },
        Term::QuotClass(x) => Term::QuotClass(boxed(x)),
        Term::TruncProj(x) => Term::TruncProj(boxed(x)),
        // Nothing in these runs. A new form of term has to say here what does.
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::Const { .. }
        | Term::IntLit(_)
        | Term::IndFormer { .. }
        | Term::Constructor { .. }
        | Term::Pi(..)
        | Term::Sigma(..)
        | Term::Eq(..)
        | Term::Refl(_)
        | Term::Quot(..)
        | Term::Trunc(_)
        | Term::Absurd(..) => t.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElabEnv;
    use ken_kernel::convert;

    const TYPES: &str = "
record Cmp { before : Int → Int → Bool, other : Int }
record Rich { base : Cmp, plain : Pair Int Int, high : Int }
fn go (n : Nat) (d : Rich) (k : Int) : Int = match n {
  Zero ↦ match (d.base).before k d.high { True ↦ (d.base).other; False ↦ k }; Suc m ↦ go m d k }
data Ops a = MkOps (a → a → Bool) Cmp a
fn of (n : Nat) (a : Type) (o : Ops a) (x : a) (k : Int) : Int = match n {
  Zero ↦ match o { MkOps same c y ↦ match same x y { True ↦ c.other; False ↦ k } };
  Suc m ↦ of m a o x k }
";

    fn elaborated(source: &str) -> ElabEnv {
        let mut env = ElabEnv::new().expect("checked prelude");
        env.elaborate_file(source)
            .unwrap_or_else(|error| panic!("{error:?}: {source}"));
        env
    }

    fn definition(env: &ElabEnv, name: &str) -> (GlobalId, Term, Term) {
        let id = env.globals[name];
        match env.env.lookup(id) {
            Some(Decl::Transparent { ty, body, .. }) => (id, ty.clone(), body.clone()),
            _ => panic!("{name} has no body"),
        }
    }

    fn calls_of(t: &Term, id: GlobalId) -> bool {
        matches!(t, Term::Const { id: named, .. } if *named == id)
            || t.children().into_iter().any(|child| calls_of(child, id))
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` section 3. Promise class: durable
    /// invariant. MEASURED: each rewritten function against the one before, by the kernel's
    /// conversion, and which of the two forms it calls. CLAIMED: a call of the second form
    /// is the call of the first, also where the pair, the constructor or a part of it binds a
    /// value, and in front of an argument that reads the same scope. GAP: the listed calls.
    #[test]
    fn a_call_with_the_parts_is_the_call_with_the_pair() {
        let record = "{ before = λp q. leq_int p y, other = y }";
        let calls = [
            // n, before, other, plain with high, k: a pair without a function stays whole.
            ("go", 5, "written", "go n { base = { before = λp q. leq_int p x, other = x }, plain = mk_pair Int Int x 1, high = 3 } x".to_string(), true),
            ("go", 5, "bound", format!("go n (let y : Int = mul_int x x in {{ base = {record}, plain = mk_pair Int Int y x, high = 3 }}) x"), true),
            ("go", 5, "bound_inside", format!("go n {{ base = (let y : Int = mul_int x x in {record}), plain = mk_pair Int Int x 1, high = add_int x 1 }} (add_int x 2)"), true),
            ("go", 5, "not_written", "go n d x".to_string(), false),
            // n, a, same, before, other, the last field, x, k.
            ("of", 8, "constructor", "of n Int (MkOps Int (λp q. leq_int p x) { before = λp q. leq_int q x, other = x } 3) x 4".to_string(), true),
            ("of", 8, "constructor_bound", format!("of n Int (let y : Int = mul_int x x in MkOps Int (λp q. leq_int p y) {record} y) x (add_int x 4)"), true),
            ("of", 8, "constructor_bound_inside", format!("of n Int (MkOps Int (λp q. leq_int p x) (let y : Int = mul_int x x in {record}) (add_int x 1)) x (add_int x 4)"), true),
            ("of", 8, "constructor_not_written", "of n Int o x 4".to_string(), false),
        ];
        let mut source = TYPES.to_string();
        for (_, _, name, call, _) in &calls {
            source +=
                &format!("fn {name} (x : Int) (n : Nat) (d : Rich) (o : Ops Int) : Int = {call}\n");
        }
        let env = elaborated(&source);
        let ctx = Context::new();
        for (function, parameters, name, _, splits) in calls {
            let (first, ty, body) = definition(&env, function);
            let mut checked = Cow::Borrowed(&env.env);
            let (second, compiled) = take_apart(&mut checked, first, &ty, &body)
                .expect("the kernel takes the second form")
                .expect("a function is in the argument");
            assert_eq!(leading_arrows(&second.ty), parameters, "{:?}", second.ty);
            let whole = Term::const_(second.id, Vec::new());
            assert!(convert(&checked, &ctx, &second.ty, &whole, &compiled));
            let id = second.id;
            let taken = BTreeMap::from([(first, second)]);
            let (_, ty, body) = definition(&env, name);
            let rewritten = pass_parts(&body, &taken);
            assert_eq!(
                (calls_of(&rewritten, id), calls_of(&rewritten, first)),
                (splits, !splits),
                "{name}"
            );
            assert!(
                convert(&checked, &ctx, &ty, &rewritten, &body),
                "{name}: {rewritten:?}"
            );
        }
    }

    /// AC-0's rule for the parameters (`evt_5peyjdqs0b29y`). Promise class: durable
    /// invariant. MEASURED: whether a function gets a second form. CLAIMED: only a value with
    /// a function among its parts is taken apart, so other functions keep their code. Of
    /// pairs these are the ones with two or more parts that run, and of data the types with
    /// one constructor. GAP: the listed types.
    #[test]
    fn only_a_value_with_a_function_among_its_parts_is_taken_apart() {
        for (ty, is_taken) in [
            ("Pair (Int → Int) Int", true),
            ("Pair Int (Pair Bool (Int → Int))", true),
            ("Pair (Int → Int) (Int → Int)", true),
            ("Pair Int Bool", false),
            ("Pair Int (List (Int → Int))", false),
            ("Int → Int", false),
            // The function alone runs, as in the catalog's `Ord`.
            (
                "(f : Int → Int) × ((x : Int) → Equal Int (f x) (f x))",
                false,
            ),
            ("One Int", true),
            ("One (Int → Int)", true),
            ("Law", true),
            // The function stands in a constructor, so the pair is more than a function.
            ("(o : Law) × Equal Nat Zero Zero", true),
            ("Held (Int → Int)", true),
            ("Held Int", false),
            // It is given to itself, and does not stand in its own fields.
            ("Held (Held (Int → Int))", true),
            ("Two", false),
            // `Rose` stands in its own fields, and its function is beside that.
            ("Rose", true),
            ("Held Rose", true),
            ("Loop", true),
            ("Knot", false),
        ] {
            let source = format!(
                "data One a = MkOne (a → Int)
data Law : Type where {{ MkLaw : (f : Int → Int) → ((x : Int) → Equal Int (f x) (f x)) → Law }}
data Held a = MkHeld a
data Two = First (Int → Int) | Second
data Rose = MkRose (Int → Int) (List Rose)
data Loop = MkLoop (Held Loop) (Int → Int)
data Knot = MkKnot Knot (List (Int → Int))
const P : Type = {ty}
fn go (n : Nat) (d : P) : Nat = match n {{ Zero ↦ Zero; Suc m ↦ go m d }}\n"
            );
            let env = elaborated(&source);
            let (go, of, body) = definition(&env, "go");
            let mut checked = Cow::Borrowed(&env.env);
            let second = take_apart(&mut checked, go, &of, &body).expect("no refusal");
            assert_eq!(second.is_some(), is_taken, "{ty}");
            assert_eq!(matches!(checked, Cow::Owned(_)), is_taken, "{ty}: the copy");
        }
    }
}
