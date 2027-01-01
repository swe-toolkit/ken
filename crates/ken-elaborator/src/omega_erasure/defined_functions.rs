//! Functions that a body makes, uses more than once and that native code compiles once.
//! Native code cannot keep a function in a `let`, and writing it at each use doubles the
//! program with every function that uses the one before. The normalizer binds such a
//! function all the same, and [`define_functions`] then turns each binding into a
//! definition of its own, which gets what the function reads as arguments:
//!
//! ```text
//! λn. let g = λy. add y n in mul (g 1) (g 2)
//! ```
//! becomes `λn. mul (g' n 1) (g' n 2)`, where `g' = λn. λy. add y n`.
//!
//! A child's result that a fold reads in several places becomes such a function of a unit,
//! and then a definition, whatever data it is. Each part of it is compiled, also one that no
//! run reads: [`needs_constant_for_result`] says what that can cost.

use super::kept_functions::{
    holds_result, needs_constant_for_result, needs_of_function, nodes_written_out, plain,
    plain_arrows, KEPT_FUNCTION_NODES,
};
use super::*;

/// The functions of the bodies being normalized that are bound, by level, each with whether
/// a call of it can fault. No call leads back into the definition being normalized.
pub(super) type Defined = std::rc::Rc<RefCell<BTreeMap<usize, bool>>>;

/// The free variables of `t`, in types too.
pub(super) fn free_variables(t: &Term, bound: usize, found: &mut BTreeSet<usize>) {
    match t {
        Term::Var(i) => {
            found.extend(i.checked_sub(bound));
        }
        Term::Lam(domain, body) | Term::Pi(domain, body) | Term::Sigma(domain, body) => {
            free_variables(domain, bound, found);
            free_variables(body, bound + 1, found);
        }
        Term::Let { ty, val, body } => {
            free_variables(ty, bound, found);
            free_variables(val, bound, found);
            free_variables(body, bound + 1, found);
        }
        // These bind nothing. A new form of term has to say here whether it does.
        Term::Type(_)
        | Term::Omega(_)
        | Term::Const { .. }
        | Term::IntLit(_)
        | Term::IndFormer { .. }
        | Term::Constructor { .. }
        | Term::Elim { .. }
        | Term::App(..)
        | Term::Pair(..)
        | Term::Proj1(_)
        | Term::Proj2(_)
        | Term::Ascript(..)
        | Term::Eq(..)
        | Term::Refl(_)
        | Term::Cast(..)
        | Term::J(..)
        | Term::Quot(..)
        | Term::QuotClass(_)
        | Term::QuotElim { .. }
        | Term::Trunc(_)
        | Term::TruncProj(_)
        | Term::Absurd(..) => {
            for child in t.children() {
                free_variables(child, bound, found);
            }
        }
    }
}

/// What the function `val` reads, outermost first.
fn captures(val: &Term) -> Vec<usize> {
    let mut found = BTreeSet::new();
    free_variables(val, 0, &mut found);
    found.into_iter().rev().collect()
}

/// `val`, which stands under `depth` binders, as a function of its `captures`, whose types
/// are `types` and closed.
fn closed_over(val: &Term, depth: usize, captures: &[usize], types: &[Term]) -> Term {
    // Any variable will do for one that `val` does not read.
    let to: Vec<_> = (0..depth)
        .rev()
        .map(|i| captures.iter().position(|captured| *captured == i))
        .map(|at| Term::var(at.map_or(0, |at| captures.len() - 1 - at)))
        .collect();
    under_lambdas(types.to_vec(), subst_outer(val, depth, &to, 0))
}

impl StrictHead<'_> {
    /// Whether the function `val : ty`, which is used more than once, becomes a definition.
    /// A child's result may be any data that a binding can hold, and read such data.
    pub(super) fn defines(&self, ctx: &Scope, val: &Term, ty: &Term) -> bool {
        let (work, kept) = (self.work, &self.work.kept);
        let count = leading_lambdas(val);
        let is_result = self.computes_result(val);
        let answers = || match ty {
            Term::Pi(_, answer) if is_result => {
                count == 1 && holds_result(self.checked, answer, &kept.absent)
            }
            _ => plain_arrows(self.checked, ty, &kept.answers, &kept.absent) == Some(count),
        };
        if !self.once || !work.defines || count == 0 || !answers() {
            return false;
        }
        let read = captures(val);
        let is_plain = |i: &usize| {
            work.defined.borrow().contains_key(&(ctx.len() - 1 - i))
                || ctx.lookup(*i).is_some_and(|ty| match is_result {
                    true => holds_result(self.checked, ty, &kept.absent),
                    false => {
                        !has_free_var(ty, 0)
                            && plain(self.checked, &Context::new(), ty, &kept.absent)
                    }
                })
        };
        let mut named = BTreeSet::new();
        named_constants(val, &mut named);
        if !read.iter().all(is_plain)
            || !named.is_disjoint(&work.calls.definitions)
            || (work.faults.call_reaches(self.env, ctx.len(), val, count) && !is_result)
        {
            return false;
        }
        // Measuring normalizes the function. A question that is asked while it is measured
        // does not measure again: the time would double with each function in a function.
        if !self.choices {
            return true;
        }
        let mut scope = ctx.clone();
        let memo = &mut ClassifyMemo::asking(ctx.len());
        let (env, checked, folds) = (self.env, self.checked, &work.folds);
        let normal = normalize_in(env, checked, &mut scope, val, folds, work, memo);
        if nodes_written_out(&normal) < KEPT_FUNCTION_NODES {
            return false;
        }
        let read = captures(&normal);
        let types: Option<Vec<_>> = read.iter().map(|i| ctx.lookup(*i).cloned()).collect();
        types.is_some_and(|types| {
            let closed = closed_over(&normal, ctx.len(), &read, &types);
            match is_result {
                true => !needs_constant_for_result(checked, kept, &closed),
                false => needs_of_function(checked, kept, &closed).total() == 0,
            }
        })
    }

    /// Whether `val` was made by [`Self::with_result_called`]. Only such a function is defined
    /// although it can fault.
    fn computes_result(&self, val: &Term) -> bool {
        matches!((val, self.work.choice), (Term::Lam(parameter, _), Some(families))
            if **parameter == result_parameter(families))
    }

    /// Reduce `body` with its variable 0 bound to the function `val : ty`, which
    /// [`Self::defines`] accepts. `written` is `val` before it was reduced.
    pub(super) fn enter_function(
        &self,
        ctx: &mut Scope,
        mut kept: Vec<Kept>,
        (written, val, ty): (Term, Term, Term),
        body: &Term,
    ) -> (Vec<Kept>, Term) {
        let count = leading_lambdas(&val);
        let faults = self
            .work
            .faults
            .call_reaches(self.env, ctx.len(), &val, count);
        let (at, before) = (ctx.len(), self.work.reduced_again.get());
        let function = Kept {
            ty,
            val,
            written,
            only_once: true,
            for_arms: false,
            function: true,
            faults,
        };
        ctx.keep(self.checked, &function);
        let (more, head) = self.head(ctx, body);
        // Used once at most, it is written at its use and the body is reduced again: only
        // that takes the steps which the call then shows. Not if a function further in did
        // the same, or the time would double with each function in a row.
        if !self.used_again(&more, &head) && self.work.reduced_again.get() == before {
            ctx.truncate(at);
            self.work.reduced_again.set(before + 1);
            let head = self.reduce(ctx, &mut kept, &subst0(body, &function.val));
            return (kept, head);
        }
        kept.push(function);
        kept.extend(more);
        (kept, head)
    }

    /// The function `f`, called with `given` arguments. If it becomes a definition and
    /// waits for more, it is written as a `λ`: its arguments are then bound in front of
    /// what is left, in order, like those of a function that is written out. Otherwise the
    /// call would pass for a function, and stand at each use with the arguments in it.
    pub(super) fn with_parameters(&self, ctx: &Scope, f: Term, given: usize) -> Term {
        let Term::Var(i) = f else {
            return f;
        };
        let is_defined = self
            .work
            .defined
            .borrow()
            .contains_key(&(ctx.len() - 1 - i));
        match ctx.lookup(i) {
            Some(ty) if is_defined && leading_arrows(ty) > given => called_inside(domains(ty), f),
            _ => f,
        }
    }

    /// `v` with the `functions` that it reads bound inside it, each with its level, the
    /// outermost first: a choice cannot keep a function. They go under the `λ` that `v`
    /// is, or into its fields.
    pub(super) fn with_functions(&self, ctx: &Scope, v: Term, functions: &[(usize, Kept)]) -> Term {
        let depth = ctx.len();
        let read = |t: &Term, at: usize| mentions_any(t, depth - 1 - at, 1);
        if !functions.iter().any(|(at, _)| read(&v, *at)) {
            return v;
        }
        match v {
            Term::Lam(domain, body) => {
                Term::lam(*domain, bound_inside(*body, depth + 1, functions))
            }
            Term::Pair(a, b) => {
                let [a, b] = [*a, *b].map(|field| self.with_functions(ctx, field, functions));
                Term::pair(a, b)
            }
            Term::Var(i) => {
                let at = depth - 1 - i;
                let (_, function) = functions
                    .iter()
                    .find(|(level, _)| *level == at)
                    .expect("the variable is one of the functions");
                let domains = domains(&function.ty);
                let count = domains.len();
                let call = (0..count)
                    .rev()
                    .map(Term::var)
                    .fold(Term::var(i + count), Term::app);
                under_lambdas(domains, bound_inside(call, depth + count, functions))
            }
            v if matches!(application_head(&v), Term::Constructor { .. }) => {
                let (head, args) = peel_app(&v);
                args.into_iter()
                    .map(|a| self.with_functions(ctx, a, functions))
                    .fold(head, Term::app)
            }
            // It is written at each use.
            v => functions.iter().rev().fold(v, |v, (at, function)| {
                let i = depth - 1 - at;
                let val = weaken(&function.val, (depth - at) as i64);
                replaced(&v, i, &val)
            }),
        }
    }
}

/// The types of the arguments that a function of type `ty` takes, each in the scope of
/// those before it.
fn domains(mut ty: &Term) -> Vec<Term> {
    let mut domains = Vec::new();
    while let Term::Pi(domain, codomain) = ty {
        domains.push((**domain).clone());
        ty = codomain;
    }
    domains
}

/// The function `f` as a `λ` for each of `domains` around its call.
pub(super) fn called_inside(domains: Vec<Term>, f: Term) -> Term {
    let count = domains.len();
    let whole = weaken(&f, count as i64);
    let whole = (0..count).rev().map(Term::var).fold(whole, Term::app);
    under_lambdas(domains, whole)
}

/// `t` with `u` for its variable `i`, which stays in the scope.
fn replaced(t: &Term, i: usize, u: &Term) -> Term {
    subst_var(&shift(t, 1, i + 1), i, u)
}

/// `body`, which stands under `depth` binders, behind a `let` for each of the `functions`
/// that it reads.
fn bound_inside(body: Term, depth: usize, functions: &[(usize, Kept)]) -> Term {
    functions.iter().rev().fold(body, |body, (at, function)| {
        let i = depth - 1 - at;
        if !mentions_any(&body, i, 1) {
            return body;
        }
        Term::Let {
            ty: Box::new(function.ty.clone()),
            val: Box::new(weaken(&function.val, (depth - at) as i64)),
            body: Box::new(replaced(&weaken(&body, 1), i + 1, &Term::var(0))),
        }
    })
}

/// The definitions made from the functions that bodies bind.
#[derive(Default)]
struct Definitions {
    /// Each with the types of its parameters, those of what it reads first.
    parameters: BTreeMap<GlobalId, Vec<Term>>,
    made: Vec<Definition>,
    /// The recursive results in scope, by level.
    results: BTreeSet<usize>,
    /// The first level inside the outermost arm around here whose recursive results are not
    /// known: each variable from there on may be one.
    unknown_from: Option<usize>,
}

/// Why a body cannot have its functions as definitions.
#[derive(Debug)]
pub(crate) enum NoDefinitions {
    /// The kernel refused one.
    Refused(KernelError),
    /// One reads a recursive result, or a call gives it one. Native code computes that
    /// where it is read. As an argument it is read at every call, also where the function
    /// would not read it, and two calls would double the work with each level.
    RecursiveResult,
    /// A call has too few arguments, and one that computes. Under the `λ` for the others it
    /// would be computed at each call. [`StrictHead::with_parameters`] leaves no such call
    /// where it is asked, but a function that is reduced without its shared bindings can
    /// hold one.
    ArgumentWaits,
    /// A fold has a form that no function that calls itself is made of.
    FoldStays,
}

impl From<KernelError> for NoDefinitions {
    fn from(error: KernelError) -> Self {
        Self::Refused(error)
    }
}

type Defining<T> = Result<T, NoDefinitions>;

/// A definition that `env` holds. The kernel checked `body` with the types of its motives
/// written out; like every normal form it is stored without them.
pub(crate) struct Definition {
    pub(crate) id: GlobalId,
    pub(crate) ty: Term,
    pub(crate) body: Term,
}

/// Whether `body` binds a function, so that [`define_functions`] has something to do.
pub(crate) fn binds_functions(body: &Term) -> bool {
    matches!(body, Term::Let { ty, val, .. } if is_function(ty, val))
        || body.children().into_iter().any(binds_functions)
}

/// Whether a `let` of `val : ty` binds a function. No other `let` of a normal form does.
fn is_function(ty: &Term, val: &Term) -> bool {
    matches!((ty, val), (Term::Pi(..), Term::Lam(..)))
}

/// `body` with a call of a definition of its own for each function that it binds. The
/// kernel checks every definition when `env` takes it. After an error `env` can hold
/// definitions that nothing calls.
pub(crate) fn define_functions(
    env: &mut GlobalEnv,
    body: &Term,
) -> Defining<(Term, Vec<Definition>)> {
    let mut definitions = Definitions::default();
    let body = definitions.walk(env, &mut Vec::new(), body)?;
    Ok((body, definitions.made))
}

impl Definitions {
    /// `t` stands under binders of the types `scope`, each in the scope of those before it.
    fn walk(&mut self, env: &mut GlobalEnv, scope: &mut Vec<Term>, t: &Term) -> Defining<Term> {
        Ok(match t {
            Term::Let { ty, val, body } => {
                let val = self.walk(env, scope, val)?;
                if is_function(ty, &val) {
                    let call = self.define(env, scope, ty, &val)?;
                    return self.walk(env, scope, &subst0(body, &call));
                }
                Term::Let {
                    ty: ty.clone(),
                    val: Box::new(val),
                    body: Box::new(self.under(env, scope, ty, body)?),
                }
            }
            Term::Lam(domain, body) => {
                Term::lam((**domain).clone(), self.under(env, scope, domain, body)?)
            }
            Term::App(..) => self.application(env, scope, t)?,
            Term::Const { .. } => self.with_all_arguments(t.clone())?,
            Term::Pair(a, b) => Term::pair(self.walk(env, scope, a)?, self.walk(env, scope, b)?),
            Term::Proj1(x) => Term::proj1(self.walk(env, scope, x)?),
            Term::Proj2(x) => Term::proj2(self.walk(env, scope, x)?),
            Term::Ascript(x, ty) => Term::Ascript(Box::new(self.walk(env, scope, x)?), ty.clone()),
            Term::Elim {
                fam,
                level_args,
                params,
                motive,
                methods,
                indices,
                scrut,
            } => {
                let scrut = self.walk(env, scope, scrut)?;
                let methods = self.arms(env, scope, *fam, methods)?;
                Term::Elim {
                    fam: *fam,
                    level_args: level_args.clone(),
                    params: params.clone(),
                    motive: motive.clone(),
                    methods,
                    indices: indices.clone(),
                    scrut: Box::new(scrut),
                }
            }
            Term::Cast(a, b, e, x) => Term::Cast(
                a.clone(),
                b.clone(),
                e.clone(),
                Box::new(self.walk(env, scope, x)?),
            ),
            Term::J(motive, base, equation) => Term::J(
                motive.clone(),
                Box::new(self.walk(env, scope, base)?),
                equation.clone(),
            ),
            Term::QuotElim {
                motive,
                method,
                respect,
                scrut,
            } => Term::QuotElim {
                motive: motive.clone(),
                method: Box::new(self.walk(env, scope, method)?),
                respect: respect.clone(),
                scrut: Box::new(self.walk(env, scope, scrut)?),
            },
            Term::QuotClass(x) => Term::QuotClass(Box::new(self.walk(env, scope, x)?)),
            Term::TruncProj(x) => Term::TruncProj(Box::new(self.walk(env, scope, x)?)),
            // Nothing in these runs, so no function is bound there. A new form of term has
            // to say here where one can be.
            Term::Type(_)
            | Term::Omega(_)
            | Term::Var(_)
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
        })
    }

    fn under(
        &mut self,
        env: &mut GlobalEnv,
        scope: &mut Vec<Term>,
        domain: &Term,
        body: &Term,
    ) -> Defining<Term> {
        scope.push(domain.clone());
        let body = self.walk(env, scope, body);
        scope.pop();
        body
    }

    /// The arms of a match on `fam`. While one is walked, its recursive results are marked:
    /// the hypotheses, and what the match takes out of the evidence of one.
    fn arms(
        &mut self,
        env: &mut GlobalEnv,
        scope: &mut Vec<Term>,
        fam: GlobalId,
        methods: &[Term],
    ) -> Defining<Vec<Term>> {
        // Only which binders are results is asked here.
        let any = ResultOf {
            needs: 0,
            fold: None,
        };
        let results = arm_results(env, fam, methods.len(), Some(any), Some(0));
        let binders = known_method_binders(env, fam, methods);
        let mut walked = Vec::with_capacity(methods.len());
        for (i, (method, results)) in methods.iter().zip(results).enumerate() {
            let known = binders
                .as_ref()
                .is_some_and(|binders| leading_lambdas(method) >= binders[i]);
            let levels: Vec<_> = results.keys().map(|binder| scope.len() + binder).collect();
            let unknown_from = self.unknown_from;
            if !known {
                self.unknown_from.get_or_insert(scope.len());
            }
            self.results.extend(&levels);
            let method = self.walk(env, scope, method)?;
            for level in &levels {
                self.results.remove(level);
            }
            self.unknown_from = unknown_from;
            walked.push(method);
        }
        Ok(walked)
    }

    fn application(
        &mut self,
        env: &mut GlobalEnv,
        scope: &mut Vec<Term>,
        t: &Term,
    ) -> Defining<Term> {
        let (head, args) = peel_app(t);
        let head = match head {
            Term::Const { .. } => head,
            head => self.walk(env, scope, &head)?,
        };
        let mut call = head;
        for a in &args {
            call = Term::app(call, self.walk(env, scope, a)?);
        }
        let (head, args) = peel_app(&call);
        let is_made = matches!(head, Term::Const { id, .. } if self.parameters.contains_key(&id));
        if is_made && args.iter().any(|a| self.reads_result(scope.len(), a)) {
            return Err(NoDefinitions::RecursiveResult);
        }
        self.with_all_arguments(call)
    }

    /// Whether `t`, under `depth` binders, reads a recursive result or may read one.
    fn reads_result(&self, depth: usize, t: &Term) -> bool {
        captures(t).into_iter().any(|i| {
            let level = depth - 1 - i;
            self.results.contains(&level) || self.unknown_from.is_some_and(|from| level >= from)
        })
    }

    /// A call of a definition with too few arguments, as a `λ`: native code takes a
    /// function only like that.
    fn with_all_arguments(&self, call: Term) -> Defining<Term> {
        let (head, args) = peel_app(&call);
        let Term::Const { id, .. } = head else {
            return Ok(call);
        };
        let Some(missing) = self
            .parameters
            .get(&id)
            .and_then(|types| types.get(args.len()..))
        else {
            return Ok(call);
        };
        let is_plain = |a: &Term| matches!(a, Term::Var(_) | Term::IntLit(_) | Term::Const { .. });
        if !missing.is_empty() && !args.iter().all(is_plain) {
            return Err(NoDefinitions::ArgumentWaits);
        }
        Ok(called_inside(missing.to_vec(), call))
    }

    /// Defines the function `val : ty` of `scope` and answers what stands for it there.
    fn define(
        &mut self,
        env: &mut GlobalEnv,
        scope: &[Term],
        ty: &Term,
        val: &Term,
    ) -> Defining<Term> {
        let read = captures(val);
        if self.reads_result(scope.len(), val) {
            return Err(NoDefinitions::RecursiveResult);
        }
        let mut types: Vec<_> = read
            .iter()
            .map(|i| scope[scope.len() - 1 - i].clone())
            .collect();
        let body = closed_over(val, scope.len(), &read, &types);
        let whole = types
            .iter()
            .rev()
            .fold(ty.clone(), |ty, read| Term::pi(read.clone(), ty));
        let hinted = reascribe_motives(env, &mut Context::new(), &body)?;
        let id = ken_kernel::declare_def(env, Vec::new(), whole.clone(), hinted)?;
        self.made.push(Definition {
            id,
            ty: whole,
            body,
        });
        types.extend(domains(ty));
        self.parameters.insert(id, types);
        Ok(read
            .into_iter()
            .map(Term::var)
            .fold(Term::const_(id, Vec::new()), Term::app))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Child<'c> = &'c mut dyn FnMut() -> Box<Term>;

    /// Each form of term that has parts, with the number of its parts here.
    const FORMS: [(usize, fn(Child<'_>) -> Term); 20] = [
        (2, |t| Term::Lam(t(), t())),
        (2, |t| Term::Pi(t(), t())),
        (2, |t| Term::Sigma(t(), t())),
        (3, |t| Term::Let {
            ty: t(),
            val: t(),
            body: t(),
        }),
        (2, |t| Term::App(t(), t())),
        (2, |t| Term::Pair(t(), t())),
        (1, |t| Term::Proj1(t())),
        (1, |t| Term::Proj2(t())),
        (2, |t| Term::Ascript(t(), t())),
        (3, |t| Term::Eq(t(), t(), t())),
        (1, |t| Term::Refl(t())),
        (4, |t| Term::Cast(t(), t(), t(), t())),
        (3, |t| Term::J(t(), t(), t())),
        (3, |t| Term::Quot(t(), t(), t())),
        (1, |t| Term::QuotClass(t())),
        (4, |t| Term::QuotElim {
            motive: t(),
            method: t(),
            respect: t(),
            scrut: t(),
        }),
        (1, |t| Term::Trunc(t())),
        (1, |t| Term::TruncProj(t())),
        (2, |t| Term::Absurd(t(), t())),
        (8, |t| Term::Elim {
            fam: GlobalId(1),
            level_args: Vec::new(),
            params: vec![*t(), *t()],
            motive: t(),
            methods: vec![*t(), *t()],
            indices: vec![*t(), *t()],
            scrut: t(),
        }),
    ];

    /// The variables 0 up to this one are tried in each place.
    const VARIABLES: usize = 4;

    /// Whether the form has parts, and so stands in [`FORMS`]. A new form has to be added
    /// here, or this does not compile.
    fn has_parts(t: &Term) -> bool {
        match t {
            Term::Type(_)
            | Term::Omega(_)
            | Term::Var(_)
            | Term::Const { .. }
            | Term::IntLit(_)
            | Term::IndFormer { .. }
            | Term::Constructor { .. } => false,
            Term::Lam(..)
            | Term::Pi(..)
            | Term::Sigma(..)
            | Term::Let { .. }
            | Term::App(..)
            | Term::Pair(..)
            | Term::Proj1(_)
            | Term::Proj2(_)
            | Term::Ascript(..)
            | Term::Eq(..)
            | Term::Refl(_)
            | Term::Cast(..)
            | Term::J(..)
            | Term::Quot(..)
            | Term::QuotClass(_)
            | Term::QuotElim { .. }
            | Term::Trunc(_)
            | Term::TruncProj(_)
            | Term::Absurd(..)
            | Term::Elim { .. } => true,
        }
    }

    fn closed(_: usize) -> Term {
        Term::indformer(GlobalId(3), Vec::new())
    }

    /// Another variable for each place, and none that [`VARIABLES`] has.
    fn variable_of(place: usize) -> Term {
        Term::var(VARIABLES + place)
    }

    /// How many variables stand in `t`, a repeated one as often as it does.
    fn occurrences(t: &Term) -> usize {
        let below = t.children().into_iter().map(occurrences).sum::<usize>();
        below + usize::from(matches!(t, Term::Var(_)))
    }

    /// Each form with `inner` in each one of its places, and `beside` in the others.
    fn around(inner: &Term, beside: fn(usize) -> Term) -> Vec<Term> {
        let mut terms = Vec::new();
        for (parts, form) in FORMS {
            for place in 0..parts {
                let mut places = 0..parts;
                terms.push(form(&mut || {
                    let here = places.next().expect("a place for each part");
                    let is_inner = here == place;
                    Box::new(if is_inner {
                        inner.clone()
                    } else {
                        beside(here)
                    })
                }));
            }
        }
        terms
    }

    /// A variable that is missed among those that a function reads leaves the definition
    /// open, and one too many gives it an argument that nothing binds.
    ///
    /// SOURCE: `spec/10-kernel/11-syntax.md`, which terms bind a variable, as the kernel's
    /// `shift` has it. MEASURED: the variables that `free_variables` finds are those by
    /// which `shift` from there and from the next one differ, for a variable in each place
    /// of each form, alone and in each place of each form again, once with closed terms in
    /// the other places and once with another variable in each. CLAIMED: it goes under the
    /// binders that the kernel has and under no other, and keeps all that it found. THE
    /// GAP: three forms in one another. Promise class: durable invariant.
    #[test]
    fn the_variables_that_a_function_reads_are_those_that_the_kernel_shifts() {
        let forms = around(&closed(0), closed);
        assert!(forms.iter().all(has_parts));
        let forms = forms.iter().map(std::mem::discriminant);
        let forms = forms.collect::<std::collections::HashSet<_>>();
        assert_eq!(forms.len(), FORMS.len());

        let most = FORMS.iter().map(|(parts, _)| parts).max().unwrap();
        for beside in [closed, variable_of] {
            let (mut largest, mut repeats) = (0, false);
            for variable in 0..VARIABLES {
                let once = around(&Term::var(variable), beside);
                let twice = once.iter().flat_map(|term| around(term, beside));
                for term in once.iter().cloned().chain(twice) {
                    let mut found = BTreeSet::new();
                    free_variables(&term, 0, &mut found);
                    let moves = |i: &usize| shift(&term, 1, *i) != shift(&term, 1, *i + 1);
                    let by_shift = (0..VARIABLES + most + 1).filter(moves);
                    assert_eq!(found, by_shift.collect::<BTreeSet<_>>(), "{term:?}");
                    largest = largest.max(found.len());
                    // Two forms have at most two binders, so from 2 on none is bound.
                    repeats |= variable > 1 && found.len() < occurrences(&term);
                }
            }
            // An eliminator reads a variable in each place, and one form in another
            // repeats some.
            let several = beside(0) != closed(0);
            let expected = if several { *most } else { 1 };
            assert!(largest >= expected, "{largest} variables in one term");
            assert_eq!(repeats, several);
        }
    }
}
