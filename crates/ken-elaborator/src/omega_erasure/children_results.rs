//! Results of several children that stand together: in a pair, or in the evidence of a
//! container. Native code has no value for them together, so each has to be bound for itself.
//!
//! What a recursive result holds shows in the shape of the field it comes from, not in its
//! type: a pair can be the results of two children, or one child's answer. The shape needs
//! the family that the fold recurs over, which [`FamiliesInScope`] knows for each result.
//!
//! The evidence of a container is never bound. If one run can match it more than once, it is
//! opened once in front of the arm's body, and the results in it are variables from there on:
//!
//! ```text
//! add (match kids { Nil ↦ x; Cons k _ ↦ result k }) (match kids { Nil ↦ 1; Cons k _ ↦ result k })
//! ```
//! becomes
//! ```text
//! match kids { Nil ↦ add x 1; Cons k _ ↦ let v = result k in add v v }
//! ```

use super::kept_choice::mentions_any;
use super::kept_functions::nodes_that_run;
use super::*;

/// The family that the fold recurs over, for the recursive results among the binders of an
/// arm by position, or for those in scope by level. A container's evidence has it too.
pub(super) type Families = BTreeMap<usize, GlobalId>;

/// The family of each recursive result in scope, also of one that cannot fault.
#[derive(Default)]
pub(super) struct FamiliesInScope(RefCell<Families>);

impl FamiliesInScope {
    /// The recursive results among the binders of each arm of a match under `depth` binders.
    pub(super) fn of_arms(
        &self,
        env: &GlobalEnv,
        depth: usize,
        fam: GlobalId,
        methods: &[Term],
        scrut: &Term,
    ) -> Vec<Families> {
        let evidence = env.all_support_origin(fam).and_then(|_| {
            let level = depth.checked_sub(matched_variable(scrut)? + 1)?;
            self.0.borrow().get(&level).copied()
        });
        let own = uses_induction(env, fam, methods).then_some(0);
        let results = arm_results(env, fam, methods.len(), evidence.map(result_of), own);
        results.iter().map(families_of).collect()
    }

    /// Notes the binder at `level`, if it is such a result, for as long as the guard lives.
    pub(super) fn mark(&self, level: usize, family: Option<GlobalId>) -> impl Drop + '_ {
        struct Marked<'a>(&'a FamiliesInScope, Option<usize>);
        impl Drop for Marked<'_> {
            fn drop(&mut self) {
                if let Some(level) = self.1 {
                    self.0 .0.borrow_mut().remove(&level);
                }
            }
        }
        if let Some(family) = family {
            self.0.borrow_mut().insert(level, family);
        }
        Marked(self, family.map(|_| level))
    }

    /// The levels that are noted.
    pub(super) fn levels(&self) -> BTreeSet<usize> {
        self.0.borrow().keys().copied().collect()
    }

    /// Takes all notes away: they name levels of the context around a term that gets one of
    /// its own.
    pub(super) fn take(&self) -> Families {
        self.0.take()
    }

    pub(super) fn put_back(&self, families: Families) {
        self.0.replace(families);
    }
}

fn result_of(family: GlobalId) -> ResultOf {
    ResultOf {
        needs: 0,
        fold: Some(family),
    }
}

/// The families that the marks of an arm hold.
pub(super) fn families_of(marks: &Results) -> Families {
    let family = |(at, result): (&usize, &ResultOf)| Some((*at, result.fold?));
    marks.iter().filter_map(family).collect()
}

/// The family of evidence, if `ty` is the type of a container's.
fn evidence_family(checked: &GlobalEnv, ctx: &Scope, ty: &Term) -> Option<GlobalId> {
    match application_head(&whnf(checked, ctx, ty)) {
        Term::IndFormer { id, .. } => checked.all_support_origin(*id).map(|_| *id),
        _ => None,
    }
}

/// How many times the nodes of an arm it may have with its containers opened. Each opening
/// writes a part of the body once for each constructor.
const MOST_GROWTH: usize = 4;

/// What is known of a container's evidence that stands in variable `i` of an arm.
struct Evidence<'a> {
    i: usize,
    ty: &'a Term,
    /// The type of the part at hand, if it is written around it. That of a pair cannot be
    /// inferred.
    answer: Option<Term>,
    /// Its mark, if the results in it can fault, and the family of their fold.
    mark: Option<ResultOf>,
    family: Option<GlobalId>,
}

/// `body` of an arm with one match on variable `i`, the evidence of a container of type `ty`,
/// where one run can match that more than once. `mark` and `family` are those of the
/// evidence, `answer` is the type of the body if it is known. `None` if a use of it is no match that the one in front can take the place of,
/// if the arm would grow too much, or if no result in it gets bound then.
///
/// The new match stands in front of the smallest part that holds all the others. So the
/// containers of a node that are read beside each other are opened beside each other, and
/// do not multiply.
///
/// It runs nothing, and neither do those that it replaces. A result that can fault is
/// computed where it is read, as before.
pub(super) fn with_container_opened(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    body: &Term,
    i: usize,
    ty: &Term,
    (mark, family): (Option<ResultOf>, Option<GlobalId>),
    answer: Option<&Term>,
) -> Option<Term> {
    if !reads_again(head, body, i) {
        return None;
    }
    evidence_family(head.checked, ctx, ty)?;
    let may_add = &head.work.may_add;
    let before = may_add.get();
    if before.is_none() {
        may_add.set(Some((MOST_GROWTH - 1) * nodes_that_run(body)));
    }
    let evidence = Evidence {
        i,
        ty,
        answer: answer.cloned(),
        mark,
        family,
    };
    let opened = opened_within(head, ctx, body, &evidence).ok();
    if opened.is_none() {
        may_add.set(before);
    }
    opened
}

/// Why a container was not opened.
#[derive(PartialEq)]
enum Closed {
    /// The part at hand is a function, and nothing may be bound in front of one, or its type
    /// is not known. A larger part may do.
    Function,
    Other,
}

/// [`with_container_opened`] in the smallest part of `t` that can have the match in front.
fn opened_within(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    evidence: &Evidence<'_>,
) -> Result<Term, Closed> {
    let i = evidence.i;
    let all = runtime_uses(t, i);
    let holds_all = |part: &Term, i: usize| runtime_uses(part, i) == all;
    // No type is written around a part that is an argument or a side of a pair.
    let part = evidence.with_answer(None);
    let depth = ctx.len();
    let within = match t {
        Term::App(f, a) if holds_all(a, i) => {
            opened_within(head, ctx, a, &part).map(|a| Term::app((**f).clone(), a))
        }
        Term::App(f, a) if holds_all(f, i) => {
            opened_within(head, ctx, f, &part).map(|f| Term::app(f, (**a).clone()))
        }
        Term::Pair(a, b) if holds_all(a, i) => {
            opened_within(head, ctx, a, &part).map(|a| Term::pair(a, (**b).clone()))
        }
        Term::Pair(a, b) if holds_all(b, i) => {
            opened_within(head, ctx, b, &part).map(|b| Term::pair((**a).clone(), b))
        }
        Term::Let { ty, val, body } if holds_all(val, i) => {
            let value = evidence.with_answer(Some((**ty).clone()));
            opened_within(head, ctx, val, &value).map(|val| Term::Let {
                ty: ty.clone(),
                val: Box::new(val),
                body: body.clone(),
            })
        }
        Term::Let { ty, val, body } if holds_all(body, i + 1) => {
            ctx.bind(head.checked, ty, val);
            let inner = evidence.under(1);
            let answer = evidence.answer.as_ref().map(|ty| weaken(ty, 1));
            let body = opened_within(head, ctx, body, &inner.as_evidence(answer));
            ctx.truncate(depth);
            body.map(|body| Term::Let {
                ty: ty.clone(),
                val: val.clone(),
                body: Box::new(body),
            })
        }
        Term::Elim { .. } => opened_in_an_arm(head, ctx, t, evidence),
        _ => Err(Closed::Function),
    };
    match within {
        Err(Closed::Function) => opened_here(head, ctx, t, evidence),
        within => within,
    }
}

/// [`opened_within`] for a match all of whose reads of the evidence stand in one arm, which
/// runs once at most.
fn opened_in_an_arm(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    evidence: &Evidence<'_>,
) -> Result<Term, Closed> {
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
        return Err(Closed::Function);
    };
    let all = runtime_uses(t, evidence.i);
    let holds_all = |method: &&Term| runtime_uses(method, evidence.i) == all;
    let holding = methods.iter().position(|method| holds_all(&method));
    let (Some(at), false) = (holding, uses_induction(head.env, *fam, methods)) else {
        return Err(Closed::Function);
    };
    let binders = known_method_binders(head.env, *fam, methods).ok_or(Closed::Function)?[at];
    let (domains, body) = opened(&methods[at], binders).ok_or(Closed::Function)?;
    let depth = ctx.len();
    domains.iter().for_each(|domain| ctx.push(domain.clone()));
    let inner = evidence.under(binders);
    let answer = constant_answer(head.env, *fam, motive).map(|ty| weaken(&ty, binders as i64));
    let body = opened_within(head, ctx, body, &inner.as_evidence(answer));
    ctx.truncate(depth);
    let mut methods = methods.clone();
    methods[at] = under_lambdas(domains, body?);
    Ok(Term::Elim {
        fam: *fam,
        level_args: level_args.clone(),
        params: params.clone(),
        motive: motive.clone(),
        methods,
        indices: indices.clone(),
        scrut: scrut.clone(),
    })
}

/// [`Evidence`] under more binders, with a type of its own.
struct Under<'a> {
    of: &'a Evidence<'a>,
    binders: usize,
    ty: Term,
}

impl<'a> Evidence<'a> {
    /// The same for a part of this type.
    fn with_answer(&self, answer: Option<Term>) -> Self {
        Evidence { answer, ..*self }
    }

    fn under(&'a self, binders: usize) -> Under<'a> {
        let ty = weaken(self.ty, binders as i64);
        Under {
            of: self,
            binders,
            ty,
        }
    }
}

impl Under<'_> {
    fn as_evidence(&self, answer: Option<Term>) -> Evidence<'_> {
        Evidence {
            i: self.of.i + self.binders,
            ty: &self.ty,
            answer,
            ..*self.of
        }
    }
}

/// The type `ty` without the motive that stands at its head, if it is that of a match. The
/// kernel answers such a type with what is matched as an argument. That can be the results of
/// another container, which a function that is made of the fold has no variable for.
fn without_redex(mut ty: Term) -> Term {
    loop {
        let (head, args) = peel_app(&ty);
        let (Term::Lam(_, body), Some(first)) = (without_ascription(&head), args.first()) else {
            return ty;
        };
        let rest = args[1..].iter().cloned();
        ty = rest.fold(subst0(body, first), Term::app);
    }
}

/// `body` with the one match in front of it.
fn opened_here(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    body: &Term,
    evidence: &Evidence<'_>,
) -> Result<Term, Closed> {
    let inferred = infer_node(head.checked, ctx, body).ok();
    let answer = inferred.or_else(|| evidence.answer.clone());
    let answer = without_redex(answer.ok_or(Closed::Function)?);
    let answers_function = matches!(whnf(head.checked, ctx, &answer), Term::Pi(..));
    if answers_function || matches!(body, Term::Lam(..)) {
        return Err(Closed::Function);
    }
    in_front_of(head, ctx, body, &answer, evidence).ok_or(Closed::Other)
}

fn in_front_of(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    body: &Term,
    answer: &Term,
    evidence: &Evidence<'_>,
) -> Option<Term> {
    let &Evidence {
        i,
        ty,
        mark,
        family,
        ..
    } = evidence;
    let fam = evidence_family(head.checked, ctx, ty)?;
    let (methods, motive) = opened_arms(head.env, body, i, fam, answer)?;
    let work = head.work;
    let (before, moved) = (work.may_add.get(), work.moved_fault.get());
    let nodes = nodes_that_run(body);
    let after: usize = methods.iter().map(nodes_that_run).sum();
    let left = (before? + nodes).checked_sub(after)?;
    work.may_add.set(Some(left));
    let marks = arm_results(head.env, fam, methods.len(), mark, None);
    let families = arm_results(head.env, fam, methods.len(), family.map(result_of), None);
    let families: Vec<_> = families.iter().map(families_of).collect();
    let mut methods = methods;
    if !share_results(
        head,
        ctx,
        fam,
        &mut methods,
        &marks,
        &families,
        Some(answer),
    ) {
        work.may_add.set(before);
        work.moved_fault.set(moved);
        return None;
    }
    let ty = whnf(head.checked, ctx, ty);
    let Term::IndFormer { level_args, .. } = application_head(&ty) else {
        return None;
    };
    let (_, arguments) = peel_app(&ty);
    let params = head.checked.inductive(fam)?.params.len();
    Some(Term::Elim {
        fam,
        level_args: level_args.clone(),
        params: arguments[..params].to_vec(),
        motive: Box::new(motive),
        methods,
        indices: arguments[params..].to_vec(),
        scrut: Box::new(Term::var(i)),
    })
}

/// The arms and the motive of a match on variable `i` in front of `body`, which answers
/// `answer`. In each arm the matches on `i` in `body` are the arm of theirs that fits.
fn opened_arms(
    env: &GlobalEnv,
    body: &Term,
    i: usize,
    fam: GlobalId,
    answer: &Term,
) -> Option<(Vec<Term>, Term)> {
    // The types of the binders are those of any match on `i`, without what is bound on the
    // way to it.
    let (depth, motive, methods) = first_match(body, i, 0)?;
    let out = |domains: Vec<Term>| -> Option<Vec<Term>> {
        let domain = |(at, domain): (usize, Term)| {
            (!mentions_any(&domain, at, depth)).then(|| shift(&domain, -(depth as i64), at))
        };
        domains.into_iter().enumerate().map(domain).collect()
    };
    let ind = env.inductive(fam)?;
    let (of_motive, _) = opened(without_ascription(motive), ind.indices.len() + 1)?;
    let of_motive = out(of_motive)?;
    let motive = under_lambdas(of_motive, weaken(answer, ind.indices.len() as i64 + 1));
    let binders = known_method_binders(env, fam, methods)?;
    let mut arms = Vec::with_capacity(methods.len());
    for (at, (method, binders)) in methods.iter().zip(binders).enumerate() {
        let c = &ind.constructors[at];
        let own = recursive_shapes(env, c, fam, ind.params.len()).ok()?;
        if !own
            .iter()
            .all(|own| matches!(own.shape, RecursiveShape::Direct { .. }))
        {
            return None;
        }
        let (mut domains, _) = opened(method, binders)?;
        domains.truncate(c.args.len());
        let mut domains = out(domains)?;
        // An induction hypothesis of the new match has the type of its answer.
        domains.extend((c.args.len()..binders).map(|under| weaken(answer, under as i64)));
        let under = Taken {
            env,
            fam,
            arm: at,
            binders,
        };
        let arm = under.in_place(&weaken(body, binders as i64), i + binders, 0);
        if runtime_uses(&arm, i + binders) > 0 {
            return None;
        }
        arms.push(under_lambdas(domains, arm));
    }
    Some((arms, motive))
}

/// What a match on `fam` with this `motive` answers, if that does not name what is matched.
pub(super) fn constant_answer(env: &GlobalEnv, fam: GlobalId, motive: &Term) -> Option<Term> {
    let named = env.inductive(fam)?.indices.len() + 1;
    let (_, ty) = opened(without_ascription(motive), named)?;
    (!mentions_any(ty, 0, named)).then(|| shift(ty, -(named as i64), 0))
}

pub(super) fn without_ascription(mut t: &Term) -> &Term {
    while let Term::Ascript(x, _) = t {
        t = x;
    }
    t
}

/// The first match on variable `i` in what runs of `t`, and how many binders stand around it.
fn first_match(t: &Term, i: usize, depth: usize) -> Option<(usize, &Term, &[Term])> {
    if runtime_uses(t, i) == 0 {
        return None;
    }
    let here = |t| first_match(t, i, depth);
    match t {
        Term::Elim {
            motive,
            methods,
            scrut,
            ..
        } => match without_ascription(scrut) {
            Term::Var(j) if *j == i => Some((depth, motive, methods)),
            _ => here(scrut).or_else(|| methods.iter().find_map(here)),
        },
        Term::Lam(_, x) => first_match(x, i + 1, depth + 1),
        Term::Let { val, body, .. } => here(val).or_else(|| first_match(body, i + 1, depth + 1)),
        Term::App(a, b) | Term::Pair(a, b) => here(a).or_else(|| here(b)),
        Term::QuotElim { method, scrut, .. } => here(scrut).or_else(|| here(method)),
        Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => here(x),
        _ => None,
    }
}

/// Whether `t` takes apart or calls what a match on variable `i` answers. That may be a pair
/// or a function, and nothing says the type of one that is written in such a place.
fn takes_answer_apart(t: &Term, i: usize) -> bool {
    let taken = match t {
        Term::App(f, _) | Term::Proj1(f) | Term::Proj2(f) => f,
        Term::QuotElim { scrut, .. } => scrut,
        _ => return false,
    };
    match without_ascription(taken) {
        Term::Elim { scrut, .. } => {
            matches!(without_ascription(scrut), Term::Var(j) if *j == i)
        }
        _ => false,
    }
}

/// The arm of a match in front that a term stands in.
struct Taken<'a> {
    env: &'a GlobalEnv,
    fam: GlobalId,
    /// The place of the arm.
    arm: usize,
    binders: usize,
}

impl Taken<'_> {
    /// `t` with its matches on variable `i`, which stands just outside the arm, replaced by
    /// what they answer in this arm. `depth` binders stand between the arm's own and `t`. A
    /// match that recurs, or whose type names what is matched, stays.
    fn in_place(&self, t: &Term, i: usize, depth: usize) -> Term {
        if runtime_uses(t, i) == 0 || takes_answer_apart(t, i) {
            return t.clone();
        }
        let here = |t: &Term| Box::new(self.in_place(t, i, depth));
        let under = |t: &Term| Box::new(self.in_place(t, i + 1, depth + 1));
        match t {
            Term::Elim {
                fam,
                level_args,
                params,
                motive,
                methods,
                indices,
                scrut,
            } => {
                let is_it = matches!(without_ascription(scrut), Term::Var(j) if *j == i);
                if is_it && *fam == self.fam && !uses_induction(self.env, *fam, methods) {
                    if let Some(answer) = self.answer(motive, methods, depth) {
                        return self.in_place(&answer, i, depth);
                    }
                }
                Term::Elim {
                    fam: *fam,
                    level_args: level_args.clone(),
                    params: params.clone(),
                    motive: motive.clone(),
                    methods: methods.iter().map(|method| *here(method)).collect(),
                    indices: indices.clone(),
                    scrut: here(scrut),
                }
            }
            Term::Lam(domain, x) => Term::Lam(domain.clone(), under(x)),
            Term::Let { ty, val, body } => Term::Let {
                ty: ty.clone(),
                val: here(val),
                body: under(body),
            },
            Term::App(a, b) => Term::App(here(a), here(b)),
            Term::Pair(a, b) => Term::Pair(here(a), here(b)),
            Term::Ascript(x, ty) => Term::Ascript(here(x), ty.clone()),
            Term::Cast(a, b, e, x) => Term::Cast(a.clone(), b.clone(), e.clone(), here(x)),
            Term::J(motive, x, e) => Term::J(motive.clone(), here(x), e.clone()),
            Term::Proj1(x) => Term::Proj1(here(x)),
            Term::Proj2(x) => Term::Proj2(here(x)),
            Term::QuotClass(x) => Term::QuotClass(here(x)),
            Term::TruncProj(x) => Term::TruncProj(here(x)),
            Term::QuotElim {
                motive,
                method,
                respect,
                scrut,
            } => Term::QuotElim {
                motive: motive.clone(),
                method: here(method),
                respect: respect.clone(),
                scrut: here(scrut),
            },
            _ => t.clone(),
        }
    }

    /// What a match with these `methods` answers in this arm, if its type does not name what
    /// is matched: then it is the type of each of its arms too.
    fn answer(&self, motive: &Term, methods: &[Term], depth: usize) -> Option<Term> {
        constant_answer(self.env, self.fam, motive)?;
        let mut answer = methods.get(self.arm)?.clone();
        for binder in (0..self.binders).rev() {
            let Term::Lam(_, body) = answer else {
                return None;
            };
            answer = subst0(&body, &Term::var(depth + binder));
        }
        Some(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{normalized_fold_of, runtime_lets};
    use super::*;

    /// `total` of a node with this many lists of children. `read` writes the read of a list
    /// with this place, and the reads of all lists are added up `rounds` times, list after
    /// list, so that no part but the whole sum holds all reads of one list.
    fn lists(lists: usize, rounds: usize, read: &dyn Fn(usize, usize) -> String) -> Term {
        let names: Vec<_> = (0..lists).map(|at| format!("c{at}")).collect();
        let places = (0..rounds).flat_map(|round| (0..lists).map(move |at| (round, at)));
        let sum = places.fold("x".to_string(), |sum, (round, at)| {
            format!("add_int ({sum}) ({})", read(round, at))
        });
        normalized_fold_of(
            &format!("data R = N Int {}", "(List R) ".repeat(lists)),
            &format!(
                "fn fold (t : R) : Int = match t {{ N x {} ↦ {sum} }}",
                names.join(" ")
            ),
        )
    }

    fn first_child(at: usize) -> String {
        format!("match c{at} {{ Nil ↦ x; Cons k _ ↦ recursive result for k }}")
    }

    /// How many matches run or can run in `t`.
    fn matches(t: &Term) -> usize {
        let own = usize::from(matches!(t, Term::Elim { .. }));
        let within = |parts: Vec<&Term>| parts.into_iter().map(matches).sum::<usize>();
        own + match t {
            Term::Elim { methods, scrut, .. } => within(methods.iter().chain([&**scrut]).collect()),
            Term::Lam(_, x) | Term::Ascript(x, _) => matches(x),
            Term::Let { val, body, .. } => within(vec![val, body]),
            _ => within(t.children()),
        }
    }

    /// Promise class: durable invariant (Architect evt_75sy58jara0xp). MEASURED: the nodes
    /// that run of a fold whose arm matches each of its lists twice, in two rounds, against
    /// those of the arm that does one round. CLAIMED: opening containers does not multiply an
    /// arm without end: each of six lists opened would write it 64 times. THE GAP: one shape.
    #[test]
    fn lists_that_are_read_in_turns_do_not_multiply_an_arm_without_end() {
        let read = |_: usize, at: usize| first_child(at);
        for count in [2, 4, 6] {
            let [once, twice] = [1, 2].map(|rounds| nodes_that_run(&lists(count, rounds, &read)));
            assert!(
                twice <= 2 * MOST_GROWTH * once,
                "{count} lists: {twice} nodes, and {once} for one round"
            );
        }
        // The limit leaves room to open one.
        assert!(runtime_lets(&lists(6, 2, &read)) > 0);
    }

    /// Promise class: durable invariant (Architect evt_75sy58jara0xp). MEASURED: the matches
    /// and bindings in the normalized body of a fold that matches a list twice. CLAIMED: a
    /// list is opened only if that lets a child's result be bound; then it is matched once.
    /// THE GAP: these three forms. That native code keeps its object is not measured here.
    #[test]
    fn a_list_is_opened_only_if_a_result_in_it_is_read_twice_then() {
        let second = |read: &'static str| {
            move |round: usize, at: usize| match round {
                0 => first_child(at),
                _ => format!("match c{at} {{ Nil ↦ 1; Cons k r ↦ {read} }}"),
            }
        };
        let other = "match r { Nil ↦ 2; Cons q _ ↦ recursive result for q }";
        for (read, bound) in [("recursive result for k", 1), ("3", 0), (other, 0)] {
            let normalized = lists(1, 2, &second(read));
            assert_eq!(runtime_lets(&normalized), bound, "{read}: {normalized:?}");
            // That of the fold itself, and those on the list.
            let on_lists = if read == other { 3 } else { 2 - bound };
            assert_eq!(matches(&normalized), 1 + on_lists, "{read}: {normalized:?}");
        }
    }
}
