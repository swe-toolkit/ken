//! A recursive result that cannot fault, and that only some runs of an arm read.
//!
//! If one run can read such a result twice, it is bound in front of the arm, so that it is
//! computed once. A run that does not read it must not compute it at all (`42 §3.3`): that
//! would fold every child of a tree where the source folds one. No place inside the arm
//! serves every run either, where two arguments may each read it. So the binding asks first:
//!
//! ```text
//! let r = match D { True ↦ result b; False ↦ 0 } in
//!   add (match leq x 9 { True ↦ 0; False ↦ r }) (match leq x 5 { True ↦ 1; False ↦ r })
//! ```
//!
//! `D` is the question whether this run reads the result. It is made from the matches around
//! the reads, and evaluates a test only where the run gets to it.
//!
//! **Still computed without being read:** a result whose reads stand in a function, or in a
//! match with recursive results of its own; one whose tests depend on a result that not every
//! run reads; one with a `D` of more than [`COPIED_ARM_NODES`] nodes; and one of a type
//! without a [`finished_value`].

use super::children_results::without_ascription;
use super::kept_choice::COPIED_ARM_NODES;
use super::kept_functions::nodes_written_out;
use super::*;
use ken_kernel::inductive::RecursiveArgumentShape;

/// How deep the fields of a [`finished_value`] may go.
const FINISHED_DEPTH: usize = 3;

/// Whether a run of a part of an arm reads a recursive result.
enum Asked {
    Never,
    /// Every run does, or it cannot be told.
    Always,
    /// This `Bool` holds if the run does.
    If(Term),
}

/// `t` with a `let` in front for variable `i`, a recursive result of type `ty` that cannot
/// fault, which computes it only if this run reads it. `finished` are the results that every
/// run reads, which are bound further out than one that asks. `None` if that is nothing but a
/// plain `let`, as it is for one of them.
pub(super) fn bind_if_read(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    i: usize,
    ty: &Term,
    finished: &Levels,
) -> Option<Term> {
    if finished.contains(&(ctx.len() - 1 - i)) {
        return None;
    }
    let families = head.work.choice?;
    let unread = finished_value(head, ctx, ty, FINISHED_DEPTH)?;
    let asking = Asking {
        head,
        families,
        finished,
    };
    let Asked::If(asked) = asking.about(ctx, t, i) else {
        return None;
    };
    if nodes_written_out(&asked) > COPIED_ARM_NODES {
        return None;
    }
    let value = asking.choose(asked, ty, Term::var(i), unread)?;
    Some(bind_result_to(t, i, ty.clone(), value))
}

struct Asking<'a, 'h> {
    head: &'a StrictHead<'h>,
    families: ChoiceFamilies,
    finished: &'a Levels,
}

impl Asking<'_, '_> {
    /// Whether a run of `t` reads variable `i`. `ctx` is the scope of `t`, and is left as it
    /// was.
    ///
    /// **A wrong `Never` is a wrong answer of the program:** the run would read the value that
    /// stands for a result nobody reads. So "no" has three sources and no fourth: a part that
    /// has no read, parts that are evaluated in order and all say no, and a match whose arm
    /// taken says no. Everything else is [`Asked::Always`].
    fn about(&self, ctx: &mut Scope, t: &Term, i: usize) -> Asked {
        let (env, checked) = (self.head.env, self.head.checked);
        if !reads(env, t, i) {
            return Asked::Never;
        }
        match t {
            Term::App(..) => {
                let function = application_head(t);
                if !matches!(function, Term::Const { .. } | Term::Constructor { .. }) {
                    return Asked::Always;
                }
                let (given, _) = application_arguments(env, t);
                let erased = erased_arguments(env, function, given.len());
                let run = given.into_iter().zip(erased).filter(|(_, erased)| !erased);
                let run: Vec<_> = run.map(|(given, _)| self.about(ctx, given, i)).collect();
                self.in_order(run)
            }
            Term::Pair(a, b) => {
                let run = [a, b].into_iter().map(|part| {
                    if part_never_runs(checked, ctx, part) {
                        Asked::Never
                    } else {
                        self.about(ctx, part, i)
                    }
                });
                let run: Vec<_> = run.collect();
                self.in_order(run)
            }
            Term::Ascript(x, _)
            | Term::Cast(_, _, _, x)
            | Term::J(_, x, _)
            | Term::Proj1(x)
            | Term::Proj2(x) => self.about(ctx, x, i),
            Term::Let { ty, val, body } => {
                let value = if never_runs(checked, ctx, ty) {
                    Asked::Never
                } else {
                    self.about(ctx, val, i)
                };
                let depth = ctx.len();
                ctx.bind(checked, ty, val);
                let body = self.about(ctx, body, i + 1);
                ctx.truncate(depth);
                let body = match body {
                    Asked::If(asked) if !mentions_any(&asked, 0, 1) => {
                        Asked::If(shift(&asked, -1, 0))
                    }
                    Asked::If(_) if !self.is_test(ctx, val, i) => Asked::Always,
                    Asked::If(asked) => Asked::If(Term::Let {
                        ty: ty.clone(),
                        val: val.clone(),
                        body: Box::new(asked),
                    }),
                    body => body,
                };
                self.in_order(vec![value, body])
            }
            Term::Elim { .. } => self.about_match(ctx, t, i).unwrap_or(Asked::Always),
            _ => Asked::Always,
        }
    }

    /// What the parts of a term say that are evaluated one after the other.
    fn in_order(&self, parts: Vec<Asked>) -> Asked {
        if parts.iter().any(|part| matches!(part, Asked::Always)) {
            return Asked::Always;
        }
        let asked = parts.into_iter().filter_map(|part| match part {
            Asked::If(asked) => Some(asked),
            Asked::Never | Asked::Always => None,
        });
        let bool_ty = self.bool_ty();
        let joined = asked.rev().map(Some).reduce(|later, first| {
            // The rest is asked only if the first part does not read it.
            self.choose(first?, &bool_ty, self.answer(true), later?)
        });
        match joined {
            None => Asked::Never,
            Some(None) => Asked::Always,
            Some(Some(asked)) => Asked::If(asked),
        }
    }

    /// [`Self::about`] a match: the same match, and each arm says what it does. `None` if its
    /// test or its form does not allow that.
    fn about_match(&self, ctx: &mut Scope, t: &Term, i: usize) -> Option<Asked> {
        let (env, checked) = (self.head.env, self.head.checked);
        let Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } = t
        else {
            return None;
        };
        constant_answer(env, *fam, motive)?;
        let matched = infer_node(checked, ctx, scrut).ok()?;
        if never_runs(checked, ctx, &matched)
            || uses_induction(env, *fam, methods)
            || !self.is_test(ctx, scrut, i)
        {
            return None;
        }
        let ind = env.inductive(*fam)?;
        let all_binders = known_method_binders(env, *fam, methods)?;
        let depth = ctx.len();
        let mut arms = Vec::with_capacity(methods.len());
        for ((method, binders), c) in methods.iter().zip(all_binders).zip(&ind.constructors) {
            let own = recursive_shapes(env, c, *fam, ind.params.len()).ok()?;
            let is_direct =
                |own: &RecursiveArgumentShape| matches!(own.shape, RecursiveShape::Direct { .. });
            let (mut domains, body) = opened(method, binders)?;
            if !own.iter().all(is_direct) {
                return None;
            }
            domains.iter().for_each(|domain| ctx.push(domain.clone()));
            let asked = self.about(ctx, body, i + binders);
            ctx.truncate(depth);
            let hypotheses = binders - c.args.len();
            if matches!(&asked, Asked::If(asked) if mentions_any(asked, 0, hypotheses)) {
                return None;
            }
            // An induction hypothesis of the new match has the type of its answer.
            domains.truncate(c.args.len());
            domains.extend((0..hypotheses).map(|_| self.bool_ty()));
            arms.push((domains, asked));
        }
        if arms.iter().all(|(_, asked)| matches!(asked, Asked::Never)) {
            return Some(Asked::Never);
        }
        if arms.iter().all(|(_, asked)| matches!(asked, Asked::Always)) {
            return Some(Asked::Always);
        }
        let (of_motive, _) = opened(without_ascription(motive), ind.indices.len() + 1)?;
        let arm = |(domains, asked): (Vec<Term>, Asked)| {
            let answer = match asked {
                Asked::Never => self.answer(false),
                Asked::Always => self.answer(true),
                Asked::If(asked) => asked,
            };
            under_lambdas(domains, answer)
        };
        Some(Asked::If(Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.clone(),
            motive: Box::new(under_lambdas(of_motive, self.bool_ty())),
            methods: arms.into_iter().map(arm).collect(),
            indices: indices.clone(),
            scrut: scrut.clone(),
        }))
    }

    /// Whether `t` may be evaluated in the question about variable `i`: it does not read that
    /// one, for which the answer is a yes, and no other recursive result or evidence of a
    /// container, but for those that are bound further out. A second read of one would compute
    /// it again at every level.
    fn is_test(&self, ctx: &Scope, t: &Term, i: usize) -> bool {
        if runtime_uses(t, i) > 0 {
            return false;
        }
        let depth = ctx.len();
        let results = self.head.work.results_in_scope();
        let results = results.difference(self.finished);
        results
            .filter(|level| **level < depth)
            .all(|level| runtime_uses(t, depth - 1 - level) == 0)
    }

    fn bool_ty(&self) -> Term {
        Term::indformer(self.families.boolean, vec![])
    }

    fn answer(&self, yes: bool) -> Term {
        let constructor = match yes {
            true => self.families.yes,
            false => self.families.no,
        };
        Term::constructor(constructor, vec![])
    }

    /// `match asked { True ↦ yes; False ↦ no }`, of type `ty`.
    fn choose(&self, asked: Term, ty: &Term, yes: Term, no: Term) -> Option<Term> {
        let (ind, at) = self.head.env.constructor(self.families.yes)?;
        let methods = match (ind.constructors.len(), at) {
            (2, 0) => vec![yes, no],
            (2, 1) => vec![no, yes],
            _ => return None,
        };
        Some(Term::Elim {
            fam: self.families.boolean,
            level_args: vec![],
            params: vec![],
            motive: Box::new(Term::lam(self.bool_ty(), weaken(ty, 1))),
            methods,
            indices: vec![],
            scrut: Box::new(asked),
        })
    }
}

/// Some value of `ty` that is written out and runs nothing: the number 0, a constructor without
/// fields or with fields that have such values, a pair of two. `None` if there is none to this
/// `depth`, or `ty` is no type of data.
fn finished_value(head: &StrictHead<'_>, ctx: &Scope, ty: &Term, depth: usize) -> Option<Term> {
    let checked = head.checked;
    if depth == 0 || !head.bindable(ctx, ty) {
        return None;
    }
    let shape = whnf(checked, ctx, ty);
    if let Term::Sigma(first, second) = &shape {
        let first = finished_value(head, ctx, first, depth - 1)?;
        let second = finished_value(head, ctx, &subst0(second, &first), depth - 1)?;
        return Some(Term::pair(first, second));
    }
    let (former, arguments) = peel_app(&shape);
    let Term::IndFormer { id, level_args } = former else {
        let zero = Term::IntLit(0.into());
        let int = infer_node(checked, ctx, &zero).ok()?;
        return (whnf(checked, ctx, &int) == shape).then_some(zero);
    };
    let ind = checked.inductive(id)?;
    if !ind.indices.is_empty() || checked.all_support_origin(id).is_some() {
        return None;
    }
    let made = |c: &ConstructorDecl| -> Option<Term> {
        let constructor = Term::constructor(c.id, level_args.clone());
        let mut value = arguments.iter().cloned().fold(constructor, Term::app);
        let mut of_value = infer_node(checked, ctx, &value).ok()?;
        for _ in &c.args {
            let Term::Pi(domain, rest) = whnf(checked, ctx, &of_value) else {
                return None;
            };
            let field = finished_value(head, ctx, &domain, depth - 1)?;
            of_value = subst0(&rest, &field);
            value = Term::app(value, field);
        }
        Some(value)
    };
    let (bare, filled): (Vec<_>, Vec<_>) = ind.constructors.iter().partition(|c| c.args.is_empty());
    bare.into_iter().chain(filled).find_map(made)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{normalized_fold_of, runtime_lets};
    use super::*;

    /// How many bindings that run have a match as their value, which is how a question stands.
    fn questions(t: &Term) -> usize {
        let within = |parts: &[&Term]| parts.iter().map(|part| questions(part)).sum::<usize>();
        match t {
            Term::Let { val, body, .. } => {
                usize::from(matches!(**val, Term::Elim { .. })) + within(&[val, body])
            }
            Term::Elim { methods, scrut, .. } => {
                questions(scrut) + methods.iter().map(questions).sum::<usize>()
            }
            Term::Lam(_, x) | Term::Ascript(x, _) => questions(x),
            _ => within(&t.children()),
        }
    }

    /// Durable invariant (`42 §3.3`; Architect evt_2dz1jwmx0p3nk). MEASURED: the bindings in the
    /// normalized body of a fold, and how many of them ask, for arms that read their child's
    /// result in different places. CLAIMED: a result that only some runs read twice is bound
    /// with a question, and one that every run reads, or whose reads do not tell, is bound
    /// without. THE GAP: that the question is answered rightly is not measured here; the rows of
    /// `rt_native_child_that_nobody_reads` run such programs.
    #[test]
    fn a_result_is_bound_with_a_question_if_only_some_runs_read_it() {
        let twice = "add_int (fold p) (fold p)";
        let in_one_arm = format!("match leq_int k 0 {{ True ↦ k; False ↦ {twice} }}");
        let may = "match leq_int k 0 { True ↦ 1; False ↦ fold p }";
        let in_two = format!("add_int ({may}) ({may})");
        let named = format!("let u : Int = fold p in add_int u ({may})");
        let own_test = "match leq_int (fold p) 0 { True ↦ fold p; False ↦ k }";
        let own_test_in_an_arm = format!("match leq_int k 0 {{ True ↦ k; False ↦ {own_test} }}");
        let behind_a_let = format!(
            "let u : Int = mul_int k k in match leq_int u 9 {{ True ↦ u; False ↦ {twice} }}"
        );
        // 2^8 additions, more than the nodes that a question may have.
        let long = (0..8).fold("k".to_string(), |sum, _| format!("(add_int {sum} {sum})"));
        let too_large = format!("match leq_int {long} 0 {{ True ↦ k; False ↦ {twice} }}");
        for (node, bound, asked) in [
            (twice, 1, 0),
            (&in_one_arm, 1, 1),
            (&in_two, 1, 1),
            (&named, 1, 0),
            (own_test, 1, 0),
            (&own_test_in_an_arm, 1, 1),
            (&behind_a_let, 2, 1),
            (&too_large, 1, 0),
        ] {
            let normalized = normalized_fold_of(
                "data Box a = MkBox a\ndata Rose = Tip Int | Join Int (Box Rose)",
                &format!(
                    "fn fold (t : Rose) : Int = match t {{ Tip n ↦ n; \
                     Join k b ↦ match b {{ MkBox p ↦ {node} }} }}"
                ),
            );
            let found = [runtime_lets(&normalized), questions(&normalized)];
            assert!(found[0] >= bound, "{node}: {normalized:?}");
            assert_eq!(found[1], asked, "{node}: {normalized:?}");
        }
    }

    /// Durable invariant. MEASURED: the same arm for answers of other types. CLAIMED: a question
    /// needs a value to stand for a result that nobody reads, and that value runs nothing.
    /// THE GAP: one type of each kind.
    #[test]
    fn a_result_of_a_type_without_a_finished_value_is_bound_without_a_question() {
        for (ty, leaf, both, asked) in [
            (
                "List Int",
                "Nil Int",
                "match fold p { Nil ↦ fold p; Cons h _ ↦ Cons Int h (fold p) }",
                1,
            ),
            (
                "Option Bytes",
                "None Bytes",
                "match fold p { None ↦ fold p; Some s ↦ Some Bytes (bytes_concat s s) }",
                1,
            ),
            (
                "(i : Int) × Nat",
                "(1, Zero)",
                "((fold p).1, (fold p).2)",
                1,
            ),
            ("Bytes", "b\"n\"", "bytes_concat (fold p) (fold p)", 0),
        ] {
            let normalized = normalized_fold_of(
                "data Box a = MkBox a\ndata Rose = Tip Int | Join Int (Box Rose)",
                &format!(
                    "fn fold (t : Rose) : {ty} = match t {{ Tip n ↦ {leaf}; Join k b ↦ \
                     match b {{ MkBox p ↦ match leq_int k 0 {{ True ↦ {leaf}; False ↦ {both} }} }} }}"
                ),
            );
            assert!(runtime_lets(&normalized) > 0, "{ty}: {normalized:?}");
            assert_eq!(questions(&normalized), asked, "{ty}: {normalized:?}");
        }
    }
}
