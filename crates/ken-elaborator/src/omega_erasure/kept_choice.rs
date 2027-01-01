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

use super::*;

/// The most arms that one choice may end in. A choice with more stays as it is.
const MOST_ENDS: usize = 64;

/// The families of the prelude that hold a choice as data.
#[derive(Clone, Copy)]
pub(crate) struct ChoiceFamilies {
    pub(crate) result: GlobalId,
    pub(crate) err: GlobalId,
    pub(crate) ok: GlobalId,
    pub(crate) prod: GlobalId,
    pub(crate) mkprod: GlobalId,
    pub(crate) unit: GlobalId,
    pub(crate) mkunit: GlobalId,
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
    /// scope of the whole choice.
    reads: Vec<(usize, Term)>,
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
    ends: &'a [End],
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

    /// The type of a decision between `ends`: `Result` over the two halves of them, so
    /// that no end is wrapped more often than their number can be halved.
    fn decision(&self, ends: &[End]) -> Term {
        match ends {
            [] => Term::indformer(self.unit, vec![]),
            [end] => self.content(&end.reads),
            _ => {
                let (first, second) = ends.split_at(ends.len() / 2);
                self.result(self.decision(first), self.decision(second))
            }
        }
    }

    /// What end `at` answers, `inner` variables below the choice.
    fn answer(&self, ends: &[End], at: usize, inner: i64) -> Term {
        if let [end] = ends {
            return self.keep(&end.reads, inner);
        }
        let (first, second) = ends.split_at(ends.len() / 2);
        let (constructor, answer) = if at < first.len() {
            (self.err, self.answer(first, at, inner))
        } else {
            (self.ok, self.answer(second, at - first.len(), inner))
        };
        let types = [first, second].map(|half| weaken(&self.decision(half), inner));
        types
            .into_iter()
            .chain([answer])
            .fold(Term::constructor(constructor, vec![]), Term::app)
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
        let depth = ctx.len();
        let mut found = Gathered::default();
        let gathered = self.gather(ctx, v.clone(), ty, depth, &mut found);
        ctx.truncate(depth);
        let ends = found.ends;
        // A match on a type without constructors ends nowhere.
        let choice = gathered.filter(|_| !ends.is_empty())?;
        let decision_ty = families.decision(&ends);
        let decision = self.decide(ctx, &choice, &decision_ty, depth, families, &ends);
        ctx.truncate(depth);
        let decision = decision?;
        let parts: Vec<Part> = ends.iter().map(End::part).collect();
        ctx.push(decision_ty.clone());
        let building = Building {
            families,
            ends: &ends,
        };
        let built = self.build(ctx, &building, &parts, 0, &weaken(ty, 1));
        ctx.truncate(depth);
        let (value, opened) = built?;
        // Without work to keep, only an open form is better than the match itself.
        if !computes(&choice) && (function || !opened) {
            return None;
        }
        Some(KeptChoice {
            decision,
            decision_ty,
            value,
            opened: opened && !function,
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
        let mut domains = Vec::new();
        let mut answer = &*motive;
        while domains.len() < indices.len() + 1 {
            match answer {
                Term::Ascript(x, _) => answer = x,
                Term::Lam(domain, body) => {
                    domains.push((**domain).clone());
                    answer = body;
                }
                _ => return None,
            }
        }
        if mentions_any(answer, 0, domains.len()) {
            return None;
        }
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
                ends.push(self.end(ctx, v, outer)?);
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

    fn end(&self, ctx: &Scope, value: Term, outer: usize) -> Option<End> {
        let inner = ctx.len() - outer;
        let mut reads = Vec::new();
        for i in (0..inner).rev().filter(|i| mentions_any(&value, *i, 1)) {
            // The type stands in the scope of the variables before this one.
            let before = inner - 1 - i;
            let ty = ctx.lookup(i)?;
            if mentions_any(ty, 0, before) || !self.fits_decision(ctx, &weaken(ty, i as i64 + 1)) {
                return None;
            }
            reads.push((i, shift(ty, -(before as i64), 0)));
        }
        Some(End {
            value,
            inner,
            reads,
        })
    }

    /// Whether a decision can hold a value of `ty`.
    fn fits_decision(&self, ctx: &Scope, ty: &Term) -> bool {
        let sort = infer_node(self.checked, ctx, ty).map(|sort| whnf(self.checked, ctx, &sort));
        sort == Ok(Term::Type(Level::Zero))
            && storable(self.checked, ctx, ty, &self.work.kept.absent)
    }

    /// The matches of `choice` with what each end keeps in place of its value.
    /// `decision_ty` stands in the scope of the first `outer` variables.
    fn decide(
        &self,
        ctx: &mut Scope,
        choice: &Match,
        decision_ty: &Term,
        outer: usize,
        families: ChoiceFamilies,
        ends: &[End],
    ) -> Option<Term> {
        let depth = ctx.len();
        let ind = self.checked.inductive(choice.fam)?;
        let by = (depth - outer + choice.domains.len()) as i64;
        let motive = under_lambdas(choice.domains.clone(), weaken(decision_ty, by));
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
            let answer = match &arm.rest {
                Rest::End(at) => families.answer(ends, *at, ends[*at].inner as i64),
                Rest::Match(choice) => {
                    self.decide(ctx, choice, decision_ty, outer, families, ends)?
                }
            };
            ctx.truncate(depth);
            // A function stays only in front of what calls it.
            let answer = arm.kept.iter().rev().fold(answer, |body, kept| {
                if kept.function && !mentions_any(&body, 0, 1) {
                    return subst0(&body, &kept.written);
                }
                Term::Let {
                    ty: Box::new(kept.ty.clone()),
                    val: Box::new(kept.val.clone()),
                    body: Box::new(body),
                }
            });
            methods.push(under_lambdas(domains, answer));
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
            Term::Pi(domain, codomain)
                if parts.iter().any(|p| matches!(p.term, Term::Lam(..)))
                    && parts.iter().all(|p| self.is_finished(ctx, p)) =>
            {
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
        if !computed(self.env, &part.term) {
            return true;
        }
        if !self.work.opens_what_computes {
            self.work.left_closed.set(true);
        }
        self.work.opens_what_computes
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
    fn part(&self) -> Part {
        let reads = self.reads.len();
        // Make room for the decision and for what the end reads, then put the
        // variables of the arms there, innermost first.
        let mut term = shift(&self.value, 1 + reads as i64, self.inner);
        for i in 0..self.inner {
            let left = self.inner - 1 - i;
            let at = self.reads.iter().position(|(read, _)| *read == i);
            let to = left + at.map_or(0, |at| reads - 1 - at);
            term = subst0(&term, &Term::var(to));
        }
        Part { term, reads }
    }
}

impl Building<'_> {
    /// `match decision { .. }`, with the parts as its arms.
    fn by_decision(
        &self,
        env: &GlobalEnv,
        parts: &[Part],
        built: usize,
        ty: &Term,
    ) -> Option<Term> {
        let spot = Spot {
            built,
            below: 0,
            whole: Found::Decision,
        };
        self.arms(env, parts, self.ends, ty, spot)
    }

    /// `parts` as the arms of a match on what `spot` names, which is a decision between
    /// `ends`.
    fn arms(
        &self,
        env: &GlobalEnv,
        parts: &[Part],
        ends: &[End],
        ty: &Term,
        spot: Spot,
    ) -> Option<Term> {
        if let ([part], [end]) = (parts, ends) {
            return self.open(env, part, &end.reads, ty, spot, Vec::new());
        }
        let half = ends.len() / 2;
        let taken = Spot {
            below: spot.below + 1,
            whole: Found::Binder(spot.below),
            ..spot
        };
        let err = self.arms(env, &parts[..half], &ends[..half], ty, taken)?;
        let ok = self.arms(env, &parts[half..], &ends[half..], ty, taken)?;
        // Types stand in the scope of the choice; the decision and what is built follow.
        let types = [&ends[..half], &ends[half..]]
            .map(|half| weaken(&self.families.decision(half), spot.inside()));
        let methods = vec![
            (self.families.err, Term::lam(types[0].clone(), err)),
            (self.families.ok, Term::lam(types[1].clone(), ok)),
        ];
        let answer = weaken(ty, spot.below as i64);
        let scrut = Term::var(spot.whole.index(spot, 0));
        ChoiceFamilies::split(env, self.families.result, types, &answer, methods, scrut)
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
                let first = weaken(first, spot.inside());
                let rest_ty = weaken(&self.families.content(rest), spot.inside());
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
    /// How much deeper than the choice this is: the decision, what is built around the
    /// match, and the binders of the match.
    fn inside(self) -> i64 {
        (1 + self.built + self.below) as i64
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
