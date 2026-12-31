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

use super::*;
use ken_kernel::KernelResult;

/// How an argument is given: whole, or as the parts of a pair.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Given {
    Whole,
    Parts(Box<Given>, Box<Given>),
}

/// The second form of a recursive function.
pub(crate) struct TakenApart {
    /// The definition that the kernel holds.
    pub(crate) id: GlobalId,
    pub(crate) ty: Term,
    given: Vec<Given>,
}

/// The type of a function whose answer is no type.
fn is_function_type(env: &GlobalEnv, ctx: &Context, ty: &Term) -> bool {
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

/// How many parts of `ty` are no proofs, whether one of them is a function, and how an
/// argument of the type is given.
fn given(env: &GlobalEnv, ctx: &mut Context, ty: &Term) -> KernelResult<(usize, bool, Given)> {
    if is_omega_classified(env, ctx, ty)? {
        return Ok((0, false, Given::Whole));
    }
    let Term::Sigma(first, second) = whnf(env, ctx, ty) else {
        return Ok((1, is_function_type(env, ctx, ty), Given::Whole));
    };
    let (of_first, first_holds, first_given) = given(env, ctx, &first)?;
    ctx.push(*first);
    let of_second = given(env, ctx, &second);
    ctx.pop();
    let (of_second, second_holds, second_given) = of_second?;
    let (parts, holds) = (of_first + of_second, first_holds || second_holds);
    // With proofs alone beside it, the function stands for the whole pair.
    let how = if holds && parts > 1 {
        Given::Parts(Box::new(first_given), Box::new(second_given))
    } else {
        Given::Whole
    };
    Ok((parts, holds, how))
}

/// Binds the parts of an argument of type `ty`, adding their types to `made`, and answers
/// the value that they make.
fn bind(env: &GlobalEnv, ctx: &mut Context, how: &Given, ty: Term, made: &mut Vec<Term>) -> Term {
    let Given::Parts(first_given, second_given) = how else {
        ctx.push(ty.clone());
        made.push(ty);
        return Term::var(0);
    };
    let Term::Sigma(first, second) = whnf(env, ctx, &ty) else {
        unreachable!("the parts are those of a pair");
    };
    let before = made.len();
    let a = bind(env, ctx, first_given, *first, made);
    let middle = made.len();
    let second = subst0(&shift(&second, (middle - before) as i64, 1), &a);
    let b = bind(env, ctx, second_given, second, made);
    let (of_second, all) = ((made.len() - middle) as i64, (made.len() - before) as i64);
    let pair = Term::pair(shift(&a, of_second, 0), b);
    Term::Ascript(Box::new(pair), Box::new(shift(&ty, all, 0)))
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
        let (_, _, how) = given(env, &mut ctx, domain)?;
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
    /// it binds around a pair is bound around the call, so it is computed once. `None` if a
    /// pair that is taken apart is not written as one: its parts would be computed once for
    /// each of them.
    fn add(&mut self, mut value: Term, how: &Given) -> Option<()> {
        let Given::Parts(first_given, second_given) = how else {
            self.args.push(value);
            return Some(());
        };
        loop {
            match value {
                Term::Ascript(inner, _) => value = *inner,
                Term::Let { ty, val, body } => {
                    self.bound.push((*ty, *val));
                    for a in &mut self.args {
                        *a = shift(a, 1, 0);
                    }
                    value = *body;
                }
                Term::Pair(a, b) => {
                    let before = self.bound.len();
                    self.add(*a, first_given)?;
                    let new = (self.bound.len() - before) as i64;
                    return self.add(shift(&b, new, 0), second_given);
                }
                _ => return None,
            }
        }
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

    fn names(t: &Term, id: GlobalId) -> bool {
        matches!(t, Term::Const { id: named, .. } if *named == id)
            || t.children().into_iter().any(|child| names(child, id))
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` section 3. Promise class: durable
    /// invariant. MEASURED: each rewritten function against the one before, by the kernel's
    /// conversion, and which of the two forms it calls. CLAIMED: a call of the second form
    /// is the call of the first, also where the pair or a half of it binds a value, and in
    /// front of an argument that reads the same scope. GAP: the listed calls.
    #[test]
    fn a_call_with_the_parts_is_the_call_with_the_pair() {
        let calls = [
            ("written", "go n { base = { before = λp q. leq_int p x, other = x }, plain = mk_pair Int Int x 1, high = 3 } x", true),
            ("bound", "go n (let y : Int = mul_int x x in { base = { before = λp q. leq_int p y, other = y }, plain = mk_pair Int Int y x, high = 3 }) x", true),
            ("bound_inside", "go n { base = (let y : Int = mul_int x x in { before = λp q. leq_int p y, other = x }), plain = mk_pair Int Int x 1, high = add_int x 1 } (add_int x 2)", true),
            ("not_written", "go n d x", false),
        ];
        let mut source = TYPES.to_string();
        for (name, call, _) in calls {
            source += &format!("fn {name} (x : Int) (n : Nat) (d : Rich) : Int = {call}\n");
        }
        let env = elaborated(&source);
        let (go, ty, body) = definition(&env, "go");
        let mut checked = Cow::Borrowed(&env.env);
        let (second, compiled) = take_apart(&mut checked, go, &ty, &body)
            .expect("the kernel takes the second form")
            .expect("a function is in the pair");
        // n, before, other, plain with high, k: a pair without a function stays whole.
        assert_eq!(leading_arrows(&second.ty), 5, "{:?}", second.ty);
        let ctx = Context::new();
        let whole = Term::const_(second.id, Vec::new());
        assert!(convert(&checked, &ctx, &second.ty, &whole, &compiled));
        let id = second.id;
        let taken = BTreeMap::from([(go, second)]);
        for (name, _, splits) in calls {
            let (_, ty, body) = definition(&env, name);
            let rewritten = pass_parts(&body, &taken);
            assert_eq!(
                (names(&rewritten, id), names(&rewritten, go)),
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
    /// invariant. MEASURED: whether a function gets a second form. CLAIMED: only a pair of
    /// two or more parts that run, with a function among them, is taken apart, so other
    /// functions keep their code. GAP: the listed types.
    #[test]
    fn only_a_pair_with_a_function_and_another_part_is_taken_apart() {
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
        ] {
            let source = format!(
                "const P : Type = {ty}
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
