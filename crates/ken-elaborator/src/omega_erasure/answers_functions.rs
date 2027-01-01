//! Recursive functions that answer a function. Native code calls a definition with all the
//! arguments that it binds, and its answer cannot be a function. So the rest of the
//! arguments become parameters too:
//!
//! ```text
//! s = λn. match n { Zero ↦ λa b. sub a b; Suc m ↦ λa. s m (add a 1) }
//! ```
//! is compiled as
//! ```text
//! s = λn a b. match n { Zero ↦ sub a b; Suc m ↦ s m (add a 1) b }
//! ```
//!
//! By η that is the same function. A call with fewer arguments gets its `λ` like that of any
//! other definition ([`write_out_names`]). But what the function does before it answers is
//! then done when it has all its arguments, and at each call of the answer. So this is only
//! for a function that, while one argument is missing,
//!
//! - **cannot fault.** Else the fault would come later than in `ken run`, and not at all if
//!   nobody calls the answer (`42 §2`).
//! - **runs no recursion to its end, and calls no function that nobody knows.** Else the
//!   work would double with each level that calls the answer of the next one twice.
//!
//! Another one stays as it is, and native code refuses a call of its answer.
//!
//! What is left in front is the way to the answer: matches, and calls that lack arguments.
//! Each call of the answer goes that way again, so its time can grow with the depth. A
//! program that goes down 16,384 levels to an answer that it calls 16,384 times takes ten
//! seconds, and with 4,096 half a second. It costs the same as a function that is written
//! with all its parameters, and it does not double.

use super::defined_functions::called_inside;
use super::*;

/// Those of the recursive `definitions` that get all their arguments as parameters, each
/// with their number.
pub(crate) fn all_arguments(
    env: &GlobalEnv,
    work: &KeptWork,
    definitions: impl Iterator<Item = GlobalId>,
) -> BTreeMap<GlobalId, usize> {
    let mut all: BTreeMap<_, _> = definitions
        .filter_map(|id| {
            let Some(Decl::Transparent { ty, body, .. }) = env.lookup(id) else {
                return None;
            };
            let count = running_arguments(env, ty)?;
            let waits = leading_lambdas(body) < count
                && !work
                    .faults
                    .call_reaches(env, 0, &Term::const_(id, Vec::new()), count - 1);
            waits.then_some((id, count))
        })
        .collect();
    if !all.is_empty() {
        let after = runs_recursion_after(env);
        all.retain(|id, count| after.get(id).is_some_and(|after| after >= count));
    }
    all
}

/// How many arguments a function of type `ty` takes. `None` if it answers a type or a proof:
/// it does not run.
fn running_arguments(env: &GlobalEnv, ty: &Term) -> Option<usize> {
    let (mut ctx, mut ty, mut count) = (Context::new(), whnf(env, &Context::new(), ty), 0);
    while let Term::Pi(domain, codomain) = ty {
        ctx.push(*domain);
        ty = whnf(env, &ctx, &codomain);
        count += 1;
    }
    let runs = !matches!(ty, Term::Type(_) | Term::Omega(_))
        && matches!(is_omega_classified(env, &ctx, &ty), Ok(false));
    runs.then_some(count)
}

/// How many arguments a call of each definition needs before it gives a recursive function
/// all of its own, or calls a function that it does not know.
fn runs_recursion_after(env: &GlobalEnv) -> BTreeMap<GlobalId, usize> {
    let types = type_valued(env);
    let recursive: BTreeSet<_> = recursive_transparent_ids(env)
        .difference(&types)
        .copied()
        .collect();
    let bodies = env.decls().filter_map(|decl| match decl {
        Decl::Transparent { id, ty, body, .. } if !types.contains(id) => {
            // A recursive function with all its arguments is what is looked for.
            let most = match recursive.contains(id) {
                true => domains_of(env, ty, usize::MAX).len().max(1),
                false => not_with_fewer(env, ty, body),
            };
            Some((*id, most, body))
        }
        _ => None,
    });
    // A function in a `let` can hide such a call too, so whoever makes one counts.
    let runs = Reach {
        definitions: recursive.clone(),
        types: types.clone(),
        unknown_calls: true,
        folds: true,
        ..Reach::default()
    }
    .close(env, &BTreeMap::new());
    fewest_arguments(bodies, |after, _, body, applied| {
        runs.runs(env, after, 0, body, applied)
    })
}

/// The `body` of a function of type `ty` with a `λ` for each of its `count` arguments.
pub(crate) fn with_all_arguments(env: &GlobalEnv, ty: &Term, body: &Term, count: usize) -> Term {
    let whole = Term::Ascript(Box::new(body.clone()), Box::new(ty.clone()));
    let body = called_inside(domains_of(env, ty, count), whole);
    debug_assert_eq!(leading_lambdas(&body), count);
    body
}
