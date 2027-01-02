//! A choice made while the program runs, between values that native code cannot keep
//! because a function is in them. The choice itself is data: which arm was taken, and
//! what that arm computed. A binding keeps that, and the value is built around it:
//!
//! ```text
//! let h = match small n { True ↦ MkH (λx. add x (costly n)); False ↦ MkH (λx. x) } in ..
//! ```
//! where `costly n` is bound in its arm, becomes
//! ```text
//! let d : Result Int Unit =
//!   match small n { True ↦ Err (costly n); False ↦ Ok MkUnit } in
//! let h = MkH (λx. match d { Err c ↦ add x c; Ok _ ↦ x }) in ..
//! ```
//!
//! If the arms make values with two constructors, no one value can be built around the
//! choice. The decision then says first which constructor was made, and the value is a match
//! with one arm for each:
//!
//! ```text
//! let h = match small n { True ↦ Fn (λx. add x n); False ↦ Num n } in ..
//! let h = match d { Err _ ↦ Fn (λx. add x n); Ok _ ↦ Num n } in ..
//! ```
//! A match on such a value goes into those arms, where the constructor is known, so native
//! code never has to keep the function ([`StrictHead::match_in_arms`]). No arm of that match
//! is copied, as each constructor is made once. The exception is a choice that no decision
//! can hold, as the type of one part names another: a small arm is then written for each end.

use super::*;

/// The most arms that one choice may end in. A choice with more stays as it is.
const MOST_ENDS: usize = 64;

/// An arm with fewer nodes than this may be written for more than one end of a choice. That is
/// little more than a procedure that is written out at every call has: in `tsort` the arm is a
/// call of one with 135 nodes, and counts 151.
pub(super) const COPIED_ARM_NODES: usize = 200;

/// The families of the prelude that hold a choice as data, and `Bool`.
#[derive(Clone, Copy)]
pub(crate) struct ChoiceFamilies {
    pub(crate) result: GlobalId,
    pub(crate) err: GlobalId,
    pub(crate) ok: GlobalId,
    pub(crate) prod: GlobalId,
    pub(crate) mkprod: GlobalId,
    pub(crate) unit: GlobalId,
    pub(crate) mkunit: GlobalId,
    pub(crate) boolean: GlobalId,
    pub(crate) yes: GlobalId,
    pub(crate) no: GlobalId,
}

/// A choice kept as data, and the value built from it.
pub(super) struct KeptChoice {
    /// What was chosen, in the scope of the choice, and its type.
    pub(super) decision: Term,
    pub(super) decision_ty: Term,
    /// The value, one binder deeper: variable 0 is the decision.
    pub(super) value: Term,
    /// Whether the value is a constructor, a pair or a function, with the choice
    /// further in, and not itself a match on the decision.
    pub(super) opened: bool,
    /// Whether no constructor is made by two arms of the value.
    made_once: bool,
}

/// A match on a value that is chosen while the program runs.
pub(super) struct Outer<'a> {
    pub(super) fam: GlobalId,
    pub(super) level_args: &'a [Level],
    pub(super) params: &'a [Term],
    pub(super) motive: &'a Term,
    pub(super) methods: &'a [Term],
    pub(super) indices: &'a [Term],
}

/// What [`StrictHead::match_in_arms`] makes of a match on a choice.
pub(super) enum InArms {
    /// The choice, with the arms of the match in its own.
    Pushed(Term),
    /// Two arms make one constructor. The choice is to be kept first, here with its type.
    KeptFirst(KeptChoice, Term),
}

/// What can stand in a value, as far as native code cares.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Holds {
    /// No function, or none that is known of.
    Data,
    Function,
    /// A host computation that is not behind a function.
    Host,
}

/// One match of a choice, scoped where it stands.
struct Match {
    fam: GlobalId,
    level_args: Vec<Level>,
    params: Vec<Term>,
    /// The binders of the motive: the indices and what is matched on.
    domains: Vec<Term>,
    indices: Vec<Term>,
    scrut: Term,
    arms: Vec<Arm>,
}

/// What is found on the way through a choice.
#[derive(Default)]
struct Gathered {
    ends: Vec<End>,
    /// The bindings of the arms around here that cannot fault: level and value.
    once: Vec<(usize, Term)>,
    /// The functions that the arms around here bind, each with its level.
    functions: Vec<(usize, Kept)>,
}

struct Arm {
    binders: usize,
    kept: Vec<Kept>,
    rest: Rest,
}

enum Rest {
    Match(Match),
    /// The number of an [`End`].
    End(usize),
}

/// Where a choice ends: a value that computes nothing more.
struct End {
    value: Term,
    /// How many variables the arms on the way here bind.
    inner: usize,
    /// Those of them that `value` reads, outermost first, each with its type in the
    /// scope of the whole choice. `None` if a decision cannot hold one of them.
    reads: Option<Vec<(usize, Term)>>,
}

/// The order in which a decision tells its ends apart.
#[derive(Clone)]
enum Split {
    /// The number of an [`End`].
    End(usize),
    Two(Box<Split>, Box<Split>),
}

/// An end that a decision can hold.
struct Held<'a> {
    value: &'a Term,
    inner: usize,
    reads: &'a [(usize, Term)],
}

/// An end while the value is built: scoped in the decision, then what it reads, then
/// the binders built so far.
#[derive(Clone)]
struct Part {
    term: Term,
    reads: usize,
}

/// Whether `t` mentions one of the `count` variables from `from` on.
pub(super) fn mentions_any(t: &Term, from: usize, count: usize) -> bool {
    count > 0 && shift(t, 1, from) != shift(t, 1, from + count)
}

impl Part {
    /// The term without the variables that only this end has, if it mentions none.
    fn common(&self, built: usize) -> Option<Term> {
        (!mentions_any(&self.term, built, self.reads))
            .then(|| shift(&self.term, -(self.reads as i64), built))
    }

    fn with(&self, term: Term) -> Self {
        Self {
            term,
            reads: self.reads,
        }
    }
}

fn all_common(parts: &[Part], built: usize) -> Option<Term> {
    let mut terms = parts.iter().map(|part| part.common(built));
    let first = terms.next()??;
    terms.all(|t| t.as_ref() == Some(&first)).then_some(first)
}

/// The value while it is built.
struct Building<'a> {
    families: ChoiceFamilies,
    /// The types that each end keeps, in the scope of the whole choice.
    ends: Vec<&'a Held<'a>>,
    split: Split,
    /// The binders between the scope of the whole choice and the decision.
    outside: usize,
}

/// Where a variable of an end is found again below a match on the decision.
#[derive(Clone, Copy)]
enum Found {
    /// It is the decision itself.
    Decision,
    /// The binder with this number, counted from the match on the decision.
    Binder(usize),
}

/// A place in a match on the decision.
#[derive(Clone, Copy)]
struct Spot {
    /// The binders built between the decision and the match.
    built: usize,
    /// The binders of the match above this place.
    below: usize,
    /// What is matched on next, or is what an end keeps.
    whole: Found,
}

impl ChoiceFamilies {
    pub(crate) fn of(prelude: &crate::prelude::PreludeEnv) -> Self {
        Self {
            result: prelude.result_id,
            err: prelude.err_id,
            ok: prelude.ok_id,
            prod: prelude.prod_id,
            mkprod: prelude.mkprod_id,
            unit: prelude.unit_id,
            mkunit: prelude.mkunit_id,
            boolean: prelude.bool_id,
            yes: prelude.true_id,
            no: prelude.false_id,
        }
    }

    fn result(&self, first: Term, rest: Term) -> Term {
        Term::app(Term::app(Term::indformer(self.result, vec![]), first), rest)
    }

    /// The type of what an end keeps.
    fn content(&self, reads: &[(usize, Term)]) -> Term {
        match reads {
            [] => Term::indformer(self.unit, vec![]),
            [(_, ty)] => ty.clone(),
            [(_, ty), rest @ ..] => {
                let prod = Term::app(Term::indformer(self.prod, vec![]), ty.clone());
                Term::app(prod, self.content(rest))
            }
        }
    }

    /// The type of a decision between those of `ends` that are in `split`.
    fn decision(&self, split: &Split, ends: &[&Held<'_>]) -> Term {
        match split {
            Split::End(at) => self.content(ends[*at].reads),
            Split::Two(first, second) => {
                self.result(self.decision(first, ends), self.decision(second, ends))
            }
        }
    }

    /// What end `at` answers, `inner` variables below the choice. `None` if it is not in
    /// `split`.
    fn answer(&self, split: &Split, ends: &[&Held<'_>], at: usize, inner: i64) -> Option<Term> {
        let (first, second) = match split {
            Split::End(end) => return (*end == at).then(|| self.keep(ends[at].reads, inner)),
            Split::Two(first, second) => (first, second),
        };
        let (constructor, answer) = match self.answer(first, ends, at, inner) {
            Some(answer) => (self.err, answer),
            None => (self.ok, self.answer(second, ends, at, inner)?),
        };
        let types = [first, second].map(|half| weaken(&self.decision(half, ends), inner));
        let arguments = types.into_iter().chain([answer]);
        Some(arguments.fold(Term::constructor(constructor, vec![]), Term::app))
    }

    fn keep(&self, reads: &[(usize, Term)], inner: i64) -> Term {
        match reads {
            [] => Term::constructor(self.mkunit, vec![]),
            [(i, _)] => Term::var(*i),
            [(i, ty), rest @ ..] => [
                weaken(ty, inner),
                weaken(&self.content(rest), inner),
                Term::var(*i),
                self.keep(rest, inner),
            ]
            .into_iter()
            .fold(Term::constructor(self.mkprod, vec![]), Term::app),
        }
    }

    /// `match scrut { .. }` over a family with two parameters. Each method comes with
    /// its constructor.
    fn split(
        env: &GlobalEnv,
        family: GlobalId,
        params: [Term; 2],
        answer: &Term,
        methods: Vec<(GlobalId, Term)>,
        scrut: Term,
    ) -> Option<Term> {
        let constructors = &env.inductive(family)?.constructors;
        let methods = constructors
            .iter()
            .map(|c| {
                methods
                    .iter()
                    .find(|(id, _)| *id == c.id)
                    .map(|(_, m)| m.clone())
            })
            .collect::<Option<Vec<_>>>()?;
        let of = params
            .iter()
            .cloned()
            .fold(Term::indformer(family, vec![]), Term::app);
        Some(Term::Elim {
            fam: family,
            level_args: vec![],
            params: params.to_vec(),
            motive: Box::new(Term::lam(of, weaken(answer, 1))),
            methods,
            indices: vec![],
            scrut: Box::new(scrut),
        })
    }
}

impl StrictHead<'_> {
    /// The stuck match `v : ty` as a decision and the value built from it. `None`
    /// leaves `v` as it is: no function can stand in it, or one of its ends is not
    /// known, or the decision could not be bound either.
    pub(super) fn keep_choice(&self, ctx: &mut Scope, v: &Term, ty: &Term) -> Option<KeptChoice> {
        let families = self.work.choice.filter(|_| self.once && self.choices)?;
        if !matches!(v, Term::Elim { .. }) {
            return None;
        }
        let function = self.runs_when_applied(ctx, ty);
        if !function && self.holds(ctx, ty, &mut Vec::new()) != Holds::Function {
            return None;
        }
        let (choice, ends) = self.ends_of(ctx, v, ty)?;
        self.decide_first(ctx, families, &choice, &ends, ty, function)
    }

    /// The match `outer` on the stuck match `scrut`, which holds a function. Native code
    /// cannot keep that, so it goes into the arms of `scrut`, each of which ends in a
    /// constructor. The work and its order stay: what `scrut` is decided by, its arm, the
    /// fields, then the arm of `outer`. Like `apply_in_arms` this is no step of the kernel.
    ///
    /// If two arms of `scrut` make the same constructor, `scrut` is to be kept first, so each
    /// arm of `outer` is written once. Where no decision can hold `scrut`, the arm for that
    /// constructor is written for both if it is [small](Self::is_small). Else `None` leaves the
    /// match as it is.
    pub(super) fn match_in_arms(
        &self,
        ctx: &mut Scope,
        outer: &Outer<'_>,
        scrut: &Term,
    ) -> Option<InArms> {
        let families = self.work.choice.filter(|_| self.once && self.choices)?;
        if !matches!(scrut, Term::Elim { .. })
            || Some(outer.fam) == self.work.host_tree
            || uses_induction(self.checked, outer.fam, outer.methods)
        {
            return None;
        }
        let of = outer.params.iter().chain(outer.indices).cloned();
        let family = Term::indformer(outer.fam, outer.level_args.to_vec());
        let ty = of.fold(family, Term::app);
        if self.holds(ctx, &ty, &mut Vec::new()) != Holds::Function {
            return None;
        }
        let (domains, answer) = motive_parts(outer.motive, outer.indices.len() + 1)?;
        let answer = shift(answer, -(domains.len() as i64), 0);
        let (choice, ends) = self.ends_of(ctx, scrut, &ty)?;
        let made = constructors_of(self.env, &ends, |end| &end.value)?;
        if has_two_alike(&made) {
            let kept = self.decide_first(ctx, families, &choice, &ends, &ty, false);
            if let Some(kept) = kept.filter(|kept| kept.made_once) {
                return Some(InArms::KeptFirst(kept, ty));
            }
            let copied = |k: &usize| made.iter().filter(|other| *other == k).count() > 1;
            if !made
                .iter()
                .filter(|k| copied(k))
                .all(|k| self.is_small(&outer.methods[*k]))
            {
                return None;
            }
        }
        let depth = ctx.len();
        let mut arm = |ctx: &mut Scope, at: usize| {
            let by = (ctx.len() - depth) as i64;
            let w = |ts: &[Term]| ts.iter().map(|t| weaken(t, by)).collect::<Vec<_>>();
            let (head, args) = peel_app(&ends[at].value);
            let Term::Constructor { id, .. } = head else {
                return None;
            };
            let (ind, k) = self.env.constructor(id)?;
            iota_reduct_in(
                self.env,
                ctx,
                ind,
                k,
                outer.level_args,
                &w(outer.params),
                &weaken(outer.motive, by),
                &w(outer.methods),
                &args,
            )
            .ok()
        };
        let pushed = self.decide(ctx, &choice, &answer, depth, &mut arm);
        ctx.truncate(depth);
        pushed.map(InArms::Pushed)
    }

    /// Whether an arm may be written more than once.
    fn is_small(&self, arm: &Term) -> bool {
        let small = &self.work.kept.small;
        nodes_with_definitions(self.env, small, arm, COPIED_ARM_NODES) < COPIED_ARM_NODES
    }

    /// The matches of `v : ty` and the values that they end in.
    fn ends_of(&self, ctx: &mut Scope, v: &Term, ty: &Term) -> Option<(Match, Vec<End>)> {
        let depth = ctx.len();
        let mut found = Gathered::default();
        let gathered = self.gather(ctx, v.clone(), ty, depth, &mut found);
        ctx.truncate(depth);
        // A match on a type without constructors ends nowhere.
        gathered
            .filter(|_| !found.ends.is_empty())
            .map(|choice| (choice, found.ends))
    }

    /// `choice`, a value of `ty` with these `ends`, as a decision and the value built from it.
    fn decide_first(
        &self,
        ctx: &mut Scope,
        families: ChoiceFamilies,
        choice: &Match,
        ends: &[End],
        ty: &Term,
        function: bool,
    ) -> Option<KeptChoice> {
        let depth = ctx.len();
        let held = ends.iter().map(End::held).collect::<Option<Vec<_>>>()?;
        let ends: Vec<_> = held.iter().collect();
        let made = (!function)
            .then(|| constructors_of(self.checked, &held, |end| end.value))
            .flatten()
            .filter(|made| made.iter().any(|k| *k != made[0]));
        let split = Split::of(made.as_deref(), ends.len());
        let decision_ty = families.decision(&split, &ends);
        let mut answer =
            |ctx: &mut Scope, at| families.answer(&split, &ends, at, (ctx.len() - depth) as i64);
        let decision = self.decide(ctx, choice, &decision_ty, depth, &mut answer);
        ctx.truncate(depth);
        let decision = decision?;
        let parts: Vec<Part> = ends.iter().map(|end| end.part()).collect();
        ctx.push(decision_ty.clone());
        let building = Building {
            families,
            ends,
            split,
            outside: 0,
        };
        let built = match &made {
            Some(made) => self.build_each(ctx, &building, made, &parts, &weaken(ty, 1)),
            None => self
                .build(ctx, &building, &parts, 0, &weaken(ty, 1))
                .map(|(value, opened)| (value, opened, opened)),
        };
        ctx.truncate(depth);
        let (value, opened, made_once) = built?;
        // Without work to keep, only a form that is open, or has one arm for constructors that
        // more made, is better than the match itself.
        let fewer = made_once && made.is_some_and(|made| has_two_alike(&made));
        if !computes(choice) && (function || !opened) && !fewer {
            return None;
        }
        Some(KeptChoice {
            decision,
            decision_ty,
            value,
            opened: opened && !function,
            made_once,
        })
    }

    /// What can stand in a value of `ty`. `asked` are the families whose fields were
    /// asked about before; a second visit finds nothing new.
    fn holds(&self, ctx: &Scope, ty: &Term, asked: &mut Vec<GlobalId>) -> Holds {
        if is_omega_classified(self.checked, ctx, ty).unwrap_or(false) {
            return Holds::Data;
        }
        let (head, args) = peel_app(&whnf(self.checked, ctx, ty));
        let id = match head {
            Term::Pi(..) if self.runs_when_applied(ctx, ty) => return Holds::Function,
            Term::Sigma(first, second) => {
                let mut inner = Scope::of(ctx);
                inner.push((*first).clone());
                let first = self.holds(ctx, &first, asked);
                return first.max(self.holds(&inner, &second, asked));
            }
            Term::IndFormer { id, .. } if Some(id) == self.work.host_tree => return Holds::Host,
            Term::IndFormer { id, .. } => id,
            _ => return Holds::Data,
        };
        let Some(family) = self.checked.inductive(id) else {
            return Holds::Data;
        };
        let given = type_arguments(family, &args)
            .map(|arg| self.holds(ctx, arg, asked))
            .max();
        let mut holds = given.unwrap_or(Holds::Data);
        if asked.contains(&id) {
            return holds;
        }
        asked.push(id);
        for constructor in &family.constructors {
            let mut ctx = Scope::of(&Context::new());
            family
                .params
                .iter()
                .for_each(|param| ctx.push(param.clone()));
            for field in &constructor.args {
                holds = holds.max(self.holds(&ctx, field, asked));
                ctx.push(field.clone());
            }
        }
        holds
    }

    /// Go through the arms of the stuck match `v : ty` to where they end. `ty` stands
    /// in the scope of the first `outer` variables.
    fn gather(
        &self,
        ctx: &mut Scope,
        v: Term,
        ty: &Term,
        outer: usize,
        found: &mut Gathered,
    ) -> Option<Match> {
        let Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } = v
        else {
            return None;
        };
        let binders = known_method_binders(self.checked, fam, &methods)?;
        if Some(fam) == self.work.host_tree
            || uses_induction(self.checked, fam, &methods)
            || !methods
                .iter()
                .zip(&binders)
                .all(|(m, b)| leading_lambdas(m) >= *b)
        {
            return None;
        }
        let (domains, _) = motive_parts(&motive, indices.len() + 1)?;
        let faults = &self.work.faults;
        let results = faults.arm_results_at(self.env, ctx.len(), fam, &motive, &methods, &scrut);
        let mut arms = Vec::new();
        for ((method, binders), results) in methods.into_iter().zip(binders).zip(&results) {
            let depth = ctx.len();
            let _marked = faults.mark(depth, results);
            let mut body = method;
            for _ in 0..binders {
                let Term::Lam(domain, inner) = body else {
                    unreachable!("the binders were counted")
                };
                ctx.push(*domain);
                body = *inner;
            }
            let around = (found.once.len(), found.functions.len());
            let start = ctx.len();
            let (mut kept, v) = self.head(ctx, &body);
            let rest = if matches!(v, Term::Elim { .. }) {
                found.add(start, &kept);
                Rest::Match(self.gather(ctx, v, ty, outer, found)?)
            } else {
                let here = |ctx: &Scope| weaken(ty, (ctx.len() - outer) as i64);
                let v = self.settle(ctx, &mut kept, v, Some(here(ctx)), faults);
                let v = self.share_fields(ctx, &mut kept, v, &here(ctx));
                let v = self.share_given(ctx, &mut kept, v);
                found.add(start, &kept);
                let v = self.with_functions(ctx, v, &found.functions);
                let v = self.without_unread(ctx, v, &found.once);
                // The value of what goes unread can call a function too.
                let v = self.with_functions(ctx, v, &found.functions);
                let ends = &mut found.ends;
                if ends.len() == MOST_ENDS
                    || computed(self.env, &v)
                    || faults.evaluation_reaches(self.env, ctx.len(), &v)
                {
                    return None;
                }
                ends.push(self.end(ctx, v, outer));
                Rest::End(ends.len() - 1)
            };
            found.once.truncate(around.0);
            found.functions.truncate(around.1);
            ctx.truncate(depth);
            arms.push(Arm {
                binders,
                kept,
                rest,
            });
        }
        Some(Match {
            fam,
            level_args,
            params,
            domains,
            indices,
            scrut: *scrut,
            arms,
        })
    }

    /// `v` with the value of each binding of `once` that it mentions, but does not read
    /// once it is normalized: `(x, c).1` reads no `c`. The choice need not keep that, and
    /// native code need not have a form for it.
    fn without_unread(&self, ctx: &Scope, v: Term, once: &[(usize, Term)]) -> Term {
        let index = |level: usize| ctx.len() - 1 - level;
        if !once.iter().any(|(at, _)| mentions_any(&v, index(*at), 1)) {
            return v;
        }
        let mut scope = ctx.clone();
        let (env, checked, folds) = (self.env, self.checked, &self.work.folds);
        let memo = &mut ClassifyMemo::asking(ctx.len());
        let normal = normalize_in(env, checked, &mut scope, &v, folds, self.work, memo);
        // From the innermost out: the value of one can mention another.
        once.iter().rev().fold(v, |v, (at, val)| {
            let i = index(*at);
            if reads(checked, &normal, i) {
                return v;
            }
            // The variable stays in the scope.
            subst_var(&shift(&v, 1, i + 1), i, &weaken(val, i as i64 + 1))
        })
    }

    fn end(&self, ctx: &Scope, value: Term, outer: usize) -> End {
        let inner = ctx.len() - outer;
        let read = |i: usize| {
            let mut ty = weaken(ctx.lookup(i)?, i as i64 + 1);
            // The type of a match is its motive applied, which names what is matched on.
            if mentions_any(&ty, 0, inner) {
                ty = whnf(self.checked, ctx, &ty);
            }
            (!mentions_any(&ty, 0, inner) && self.fits_decision(ctx, &ty))
                .then(|| (i, shift(&ty, -(inner as i64), 0)))
        };
        let reads = (0..inner).rev().filter(|i| mentions_any(&value, *i, 1));
        End {
            reads: reads.map(read).collect(),
            value,
            inner,
        }
    }

    /// Whether a decision can hold a value of `ty`.
    fn fits_decision(&self, ctx: &Scope, ty: &Term) -> bool {
        let sort = infer_node(self.checked, ctx, ty).map(|sort| whnf(self.checked, ctx, &sort));
        sort == Ok(Term::Type(Level::Zero))
            && storable(self.checked, ctx, ty, &self.work.kept.absent)
    }

    /// The matches of `choice` with `answer`, a term of type `answer_ty`, in place of the value
    /// of each end. `answer_ty` stands in the scope of the first `outer` variables.
    fn decide(
        &self,
        ctx: &mut Scope,
        choice: &Match,
        answer_ty: &Term,
        outer: usize,
        answer: &mut dyn FnMut(&mut Scope, usize) -> Option<Term>,
    ) -> Option<Term> {
        let depth = ctx.len();
        let ind = self.checked.inductive(choice.fam)?;
        let by = (depth - outer + choice.domains.len()) as i64;
        let motive = under_lambdas(choice.domains.clone(), weaken(answer_ty, by));
        let mut methods = Vec::new();
        for (k, arm) in choice.arms.iter().enumerate() {
            // The type of a hypothesis names the match's answer.
            let (params, levels) = (&choice.params, &choice.level_args);
            let mut expected =
                method_type_node(self.checked, ctx, ind, k, &motive, params, levels).ok()?;
            let mut domains = Vec::new();
            for _ in 0..arm.binders {
                let Term::Pi(domain, rest) = whnf(self.checked, ctx, &expected) else {
                    return None;
                };
                ctx.push((*domain).clone());
                domains.push(*domain);
                expected = *rest;
            }
            for kept in &arm.kept {
                ctx.keep(self.checked, kept);
            }
            let body = match &arm.rest {
                Rest::End(at) => answer(ctx, *at)?,
                Rest::Match(choice) => self.decide(ctx, choice, answer_ty, outer, answer)?,
            };
            ctx.truncate(depth);
            // A function stays only in front of what calls it.
            let body = arm.kept.iter().rev().fold(body, |body, kept| {
                if kept.function && !mentions_any(&body, 0, 1) {
                    return subst0(&body, &kept.written);
                }
                Term::Let {
                    ty: Box::new(kept.ty.clone()),
                    val: Box::new(kept.val.clone()),
                    body: Box::new(body),
                }
            });
            methods.push(under_lambdas(domains, body));
        }
        Some(Term::Elim {
            fam: choice.fam,
            level_args: choice.level_args.clone(),
            params: choice.params.clone(),
            motive: Box::new(motive),
            methods,
            indices: choice.indices.clone(),
            scrut: Box::new(choice.scrut.clone()),
        })
    }

    /// The value of type `ty` that is `parts[i]` if end `i` was taken, where the ends make more
    /// than one constructor: a match on the decision with one arm for each. Then whether it is
    /// open, which it is not, and whether each constructor was made once. End `i` makes the
    /// constructor `made[i]`.
    fn build_each(
        &self,
        ctx: &mut Scope,
        building: &Building<'_>,
        made: &[usize],
        parts: &[Part],
        ty: &Term,
    ) -> Option<(Term, bool, bool)> {
        let mut made_once = true;
        let depth = ctx.len();
        let alike = |split: &Split| {
            let of = split.ends();
            of.iter().all(|at| made[*at] == made[of[0]])
        };
        let value = building.arms(
            self.checked,
            &building.split,
            ty,
            Spot::decision(0),
            &mut Vec::new(),
            &alike,
            &mut |split, binders, _| {
                let of = split.ends();
                let outside = binders.len();
                binders.iter().for_each(|ty| ctx.push(ty.clone()));
                // What the decision holds for this constructor is a decision of its own. It
                // stands behind the decision and the binders of the match.
                let below = Building {
                    families: building.families,
                    ends: of.iter().map(|at| building.ends[*at]).collect(),
                    split: Split::halves((0..of.len()).map(Split::End).collect()),
                    outside,
                };
                let parts: Vec<_> = of
                    .iter()
                    .map(|at| &parts[*at])
                    .map(|part| part.with(shift(&part.term, outside as i64, part.reads + 1)))
                    .collect();
                let built = self.build(ctx, &below, &parts, 0, &weaken(ty, outside as i64));
                ctx.truncate(depth);
                let (value, opened) = built?;
                made_once &= opened || of.len() == 1;
                Some(value)
            },
        )?;
        Some((value, false, made_once))
    }

    /// The value of type `ty` that is `parts[i]` if end `i` was taken, and whether it
    /// is open: something other than a match on the decision. `built` binders stand
    /// between the decision and here.
    fn build(
        &self,
        ctx: &mut Scope,
        building: &Building<'_>,
        parts: &[Part],
        built: usize,
        ty: &Term,
    ) -> Option<(Term, bool)> {
        if let Some(same) = all_common(parts, built) {
            return Some((same, true));
        }
        let open = match whnf(self.checked, ctx, ty) {
            // Left closed, a call that waits for more arguments would be the answer of a match
            // on the decision, and native code cannot keep that.
            Term::Pi(domain, codomain) if parts.iter().all(|p| self.is_finished(ctx, p)) => {
                // Each part is finished, so what is not written as a `λ` can be applied
                // under one.
                let bodies: Vec<Part> = parts
                    .iter()
                    .map(|part| match &part.term {
                        Term::Lam(_, body) => part.with((**body).clone()),
                        t => part.with(Term::app(weaken(t, 1), Term::var(0))),
                    })
                    .collect();
                ctx.push((*domain).clone());
                let body = self.build(ctx, building, &bodies, built + 1, &codomain);
                ctx.pop();
                Some(Term::lam(*domain, body?.0))
            }
            Term::Sigma(first, second) => {
                self.build_pair(ctx, building, parts, built, &first, &second)
            }
            _ => self.build_constructor(ctx, building, parts, built),
        };
        match open {
            Some(open) => Some((open, true)),
            None => Some((building.by_decision(self.checked, parts, built, ty)?, false)),
        }
    }

    /// Whether nothing of `part` is left to compute before it gets its next argument. The
    /// ends of a choice are like that (`gather`), but the body of a `λ` need not be: it can
    /// divide first, and answer a function then. What only computes may be left where
    /// [`KeptWork::set_opens_what_computes`] says so.
    fn is_finished(&self, ctx: &Scope, part: &Part) -> bool {
        // The variables that only this end has stand between the decision and what is built.
        let depth = ctx.len() + part.reads;
        let faults = &self.work.faults;
        if faults.evaluation_reaches(self.env, depth, &part.term) {
            return false;
        }
        if !computed(self.env, &part.term) || self.only_picks(&part.term) {
            return true;
        }
        if !self.work.opens_what_computes {
            self.work.left_closed.set(true);
        }
        self.work.opens_what_computes
    }

    /// Whether `t` is a match that only picks one of its arms: what it is decided by is there
    /// already, and no arm computes. Under a `λ` it repeats nothing but the test.
    fn only_picks(&self, t: &Term) -> bool {
        let Term::Elim {
            fam,
            methods,
            scrut,
            ..
        } = t
        else {
            return false;
        };
        if Some(*fam) == self.work.host_tree
            || uses_induction(self.checked, *fam, methods)
            || field_computes(self.env, scrut)
        {
            return false;
        }
        let Some(binders) = known_method_binders(self.checked, *fam, methods) else {
            return false;
        };
        methods.iter().zip(binders).all(|(method, binders)| {
            let mut body = method;
            for _ in 0..binders {
                let Term::Lam(_, inner) = body else {
                    return false;
                };
                body = inner;
            }
            !field_computes(self.env, body) || self.only_picks(body)
        })
    }

    fn build_pair(
        &self,
        ctx: &mut Scope,
        building: &Building<'_>,
        parts: &[Part],
        built: usize,
        first_ty: &Term,
        second_ty: &Term,
    ) -> Option<Term> {
        if mentions_any(second_ty, 0, 1) {
            return None;
        }
        let pairs = parts.iter().map(|part| match &part.term {
            Term::Pair(a, b) => Some((part.with((**a).clone()), part.with((**b).clone()))),
            _ => None,
        });
        let (firsts, seconds): (Vec<_>, Vec<_>) =
            pairs.collect::<Option<Vec<_>>>()?.into_iter().unzip();
        let (first, _) = self.build(ctx, building, &firsts, built, first_ty)?;
        let (second, _) = self.build(ctx, building, &seconds, built, &shift(second_ty, -1, 0))?;
        Some(Term::pair(first, second))
    }

    /// The constructor that all `parts` are, around fields that are built in turn. Not
    /// if the type of a field, or of the whole, names an earlier field.
    fn build_constructor(
        &self,
        ctx: &mut Scope,
        building: &Building<'_>,
        parts: &[Part],
        built: usize,
    ) -> Option<Term> {
        let split: Vec<_> = parts.iter().map(|part| peel_app(&part.term)).collect();
        let head = split[0].0.clone();
        let Term::Constructor { id, .. } = &head else {
            return None;
        };
        let (family, k) = self.checked.constructor(*id)?;
        let types = family.params.len();
        let count = types + family.constructors[k].args.len();
        if !split
            .iter()
            .all(|(other, args)| *other == head && args.len() == count)
        {
            return None;
        }
        let column = |i: usize| -> Vec<Part> {
            let args = split.iter().zip(parts);
            args.map(|((_, args), part)| part.with(args[i].clone()))
                .collect()
        };
        let mut whole = head;
        for i in 0..types {
            whole = Term::app(whole, all_common(&column(i), built)?);
        }
        let mut ty = infer_node(self.checked, ctx, &whole).ok()?;
        for i in types..count {
            let Term::Pi(domain, codomain) = whnf(self.checked, ctx, &ty) else {
                return None;
            };
            if mentions_any(&codomain, 0, 1) {
                return None;
            }
            let (field, _) = self.build(ctx, building, &column(i), built, &domain)?;
            whole = Term::app(whole, field);
            ty = shift(&codomain, -1, 0);
        }
        Some(whole)
    }
}

impl Gathered {
    /// Add those of `kept` that cannot fault, and the functions. The first of `kept`
    /// stands at level `start`.
    fn add(&mut self, start: usize, kept: &[Kept]) {
        for (i, kept) in kept.iter().enumerate().filter(|(_, kept)| kept.only_once) {
            if kept.function {
                self.functions.push((start + i, kept.clone()));
            } else {
                self.once.push((start + i, kept.val.clone()));
            }
        }
    }
}

impl End {
    fn held(&self) -> Option<Held<'_>> {
        Some(Held {
            value: &self.value,
            inner: self.inner,
            reads: self.reads.as_deref()?,
        })
    }
}

impl Held<'_> {
    fn part(&self) -> Part {
        let reads = self.reads.len();
        // Make room for the decision and for what the end reads, then put the
        // variables of the arms there, innermost first.
        let mut term = shift(self.value, 1 + reads as i64, self.inner);
        for i in 0..self.inner {
            let left = self.inner - 1 - i;
            let at = self.reads.iter().position(|(read, _)| *read == i);
            let to = left + at.map_or(0, |at| reads - 1 - at);
            term = subst0(&term, &Term::var(to));
        }
        Part { term, reads }
    }
}

impl Split {
    /// Ends that make different constructors are told apart by that first, in the order of the
    /// family, as `made` has it. So no end is wrapped more often than their number can be halved.
    fn of(made: Option<&[usize]>, ends: usize) -> Self {
        let Some(made) = made else {
            return Self::halves((0..ends).map(Self::End).collect());
        };
        let mut groups: BTreeMap<usize, Vec<Self>> = BTreeMap::new();
        for (at, k) in made.iter().enumerate() {
            groups.entry(*k).or_default().push(Self::End(at));
        }
        Self::halves(groups.into_values().map(Self::halves).collect())
    }

    fn halves(mut of: Vec<Self>) -> Self {
        if of.len() == 1 {
            return of.remove(0);
        }
        let second = of.split_off(of.len() / 2);
        Self::Two(Box::new(Self::halves(of)), Box::new(Self::halves(second)))
    }

    /// The numbers of the ends, in the order of the splits.
    fn ends(&self) -> Vec<usize> {
        match self {
            Self::End(at) => vec![*at],
            Self::Two(first, second) => [first.ends(), second.ends()].concat(),
        }
    }
}

/// What [`Building::arms`] writes in an arm: for a part of the splits, the types of the binders
/// around it, and where it is.
type WriteArm<'a> = dyn FnMut(&Split, &[Term], Spot) -> Option<Term> + 'a;

impl Building<'_> {
    /// `match decision { .. }`, with the parts as its arms.
    fn by_decision(
        &self,
        env: &GlobalEnv,
        parts: &[Part],
        built: usize,
        ty: &Term,
    ) -> Option<Term> {
        self.arms(
            env,
            &self.split,
            ty,
            Spot::decision(built),
            &mut Vec::new(),
            &|split| matches!(split, Split::End(_)),
            &mut |split, _, spot| {
                let Split::End(at) = split else {
                    unreachable!("an arm is an end")
                };
                self.open(env, &parts[*at], self.ends[*at].reads, ty, spot, Vec::new())
            },
        )
    }

    /// The match on what `spot` names, which is a decision between the ends in `split`. Where
    /// `is_arm` holds, `write` gives the arm.
    fn arms(
        &self,
        env: &GlobalEnv,
        split: &Split,
        ty: &Term,
        spot: Spot,
        binders: &mut Vec<Term>,
        is_arm: &dyn Fn(&Split) -> bool,
        write: &mut WriteArm<'_>,
    ) -> Option<Term> {
        let halves = match split {
            Split::Two(first, second) if !is_arm(split) => [first, second],
            _ => return write(split, binders, spot),
        };
        let taken = Spot {
            below: spot.below + 1,
            whole: Found::Binder(spot.below),
            ..spot
        };
        // Types stand in the scope of the choice; the decision and what is built follow.
        let types =
            halves.map(|half| weaken(&self.families.decision(half, &self.ends), self.inside(spot)));
        let mut methods = Vec::new();
        for (constructor, (half, domain)) in [self.families.err, self.families.ok]
            .into_iter()
            .zip(halves.into_iter().zip(&types))
        {
            binders.push(domain.clone());
            let arm = self.arms(env, half, ty, taken, binders, is_arm, write);
            binders.pop();
            methods.push((constructor, Term::lam(domain.clone(), arm?)));
        }
        let answer = weaken(ty, spot.below as i64);
        let scrut = Term::var(spot.whole.index(spot, 0));
        ChoiceFamilies::split(env, self.families.result, types, &answer, methods, scrut)
    }

    /// How much deeper than the choice `spot` is: the decision, what is built around the
    /// match, and the binders of the match.
    fn inside(&self, spot: Spot) -> i64 {
        (self.outside + 1 + spot.built + spot.below) as i64
    }

    /// `part`, where what its end keeps is what `spot` names.
    fn open(
        &self,
        env: &GlobalEnv,
        part: &Part,
        reads: &[(usize, Term)],
        ty: &Term,
        spot: Spot,
        mut found: Vec<Found>,
    ) -> Option<Term> {
        if let [(_, first), rest @ ..] = reads {
            if !rest.is_empty() && mentions_any(&part.term, spot.built, part.reads) {
                let first = weaken(first, self.inside(spot));
                let rest_ty = weaken(&self.families.content(rest), self.inside(spot));
                found.push(Found::Binder(spot.below));
                let next = Spot {
                    below: spot.below + 2,
                    whole: Found::Binder(spot.below + 1),
                    ..spot
                };
                let body = self.open(env, part, rest, ty, next, found)?;
                let domains = vec![first.clone(), weaken(&rest_ty, 1)];
                let methods = vec![(self.families.mkprod, under_lambdas(domains, body))];
                let scrut = Term::var(spot.whole.index(spot, 0));
                let answer = weaken(ty, spot.below as i64);
                let params = [first, rest_ty];
                return ChoiceFamilies::split(
                    env,
                    self.families.prod,
                    params,
                    &answer,
                    methods,
                    scrut,
                );
            }
            found.push(spot.whole);
        }
        // A part that reads nothing of what its end keeps is not taken apart. Its
        // variables are removed all the same, and any will do for that.
        found.resize(part.reads, spot.whole);
        let mut term = weaken(&part.term, spot.below as i64);
        for left in (0..part.reads).rev() {
            let to = Term::var(found[left].index(spot, left));
            term = subst_var(&term, spot.built + spot.below, &to);
        }
        Some(term)
    }
}

impl Spot {
    /// The decision itself, with `built` binders in front of the match on it.
    fn decision(built: usize) -> Self {
        Self {
            built,
            below: 0,
            whole: Found::Decision,
        }
    }
}

impl Found {
    /// The variable at `spot`, with `reads` variables of the end still in the scope.
    fn index(self, spot: Spot, reads: usize) -> usize {
        match self {
            Self::Decision => spot.built + spot.below + reads,
            Self::Binder(binder) => spot.below - 1 - binder,
        }
    }
}

/// Whether anything in the choice computes: what a match is decided by, or something
/// an arm binds.
fn computes(choice: &Match) -> bool {
    !matches!(choice.scrut, Term::Var(_))
        || choice.arms.iter().any(|arm| {
            arm.kept.iter().any(|kept| !kept.function)
                || matches!(&arm.rest, Rest::Match(choice) if computes(choice))
        })
}

/// The binders of a motive with `count` of them, and its answer. `None` if it has fewer, or if
/// the answer depends on one.
fn motive_parts(motive: &Term, count: usize) -> Option<(Vec<Term>, &Term)> {
    let mut domains = Vec::new();
    let mut answer = motive;
    while domains.len() < count {
        match answer {
            Term::Ascript(x, _) => answer = x,
            Term::Lam(domain, body) => {
                domains.push((**domain).clone());
                answer = body;
            }
            _ => return None,
        }
    }
    (!mentions_any(answer, 0, count)).then_some((domains, answer))
}

/// The number of the constructor that each of `ends` makes. `None` if one makes none.
fn constructors_of<T>(
    env: &GlobalEnv,
    ends: &[T],
    value: impl Fn(&T) -> &Term,
) -> Option<Vec<usize>> {
    let made = ends.iter().map(|end| match application_head(value(end)) {
        Term::Constructor { id, .. } => env.constructor(*id).map(|(_, k)| k),
        _ => None,
    });
    made.collect()
}

fn has_two_alike(made: &[usize]) -> bool {
    let different: BTreeSet<_> = made.iter().collect();
    different.len() < made.len()
}

/// The nodes of `t` written out, and with them those of each definition that is written out
/// too, which is one that `env` has a body for. That is its size in `small`, and where it has
/// none, the nodes of its body as it is written. The count may stop once there are `most`.
fn nodes_with_definitions(
    env: &GlobalEnv,
    small: &BTreeMap<GlobalId, usize>,
    t: &Term,
    most: usize,
) -> usize {
    let mut nodes = kept_functions::nodes_written_out(t);
    for_each_named(t, &mut |id| {
        if nodes >= most {
            return;
        }
        let more = small.get(&id).copied().or_else(|| {
            let (_, body) = env.transparent_body(id)?;
            Some(nodes_with_definitions(env, small, &body, most - nodes))
        });
        nodes = nodes.saturating_add(more.unwrap_or(0));
    });
    nodes
}
