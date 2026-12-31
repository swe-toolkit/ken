//! Heap-continuation evaluator loop (`42 §3`).
//!
//! `eval`, `apply` and eliminator reduction run here as one loop over an
//! explicit continuation stack, so the native stack does not grow with the
//! depth of the object-level computation. Each pending piece of work that the
//! recursive evaluator kept in a Rust frame is a [`Kont`] on the heap instead.
//! A tail position (a β-reduced body, a selected method, the last argument
//! applied to an eliminator method) pushes nothing. Unfolding a constant
//! pushes one entry, popped when its body has a value; a function's body has
//! one at once.
//!
//! Evaluation order is unchanged: call-by-value, operator before argument,
//! left to right, the selected method before its constructor arguments. A
//! recursive result is evaluated where its variable is read ([`Deferred`]).
//!
//! A few helpers still call back into [`eval`]/[`apply`]: J, the C6
//! parameters push, `eq_reduce`, checked type values and the effect drivers.
//! The list bounds where native re-entry can happen, not how often. Each
//! re-entry is one native nesting, so a J, cast or `Eq` node inside a
//! recursive body nests once per level of that recursion. Recursions without
//! such a node, which include the reply path's `from_host`/`to_host`, run in
//! constant native stack.

use super::deferred::{answered, pair_parts, unanswered, with_answers, Lift, Pending};
use super::*;

/// The term a [`TermRef`] path starts from, and what keeps it alive.
#[derive(Clone)]
enum Root<'a> {
    /// Borrowed for the machine's whole run.
    Borrowed(&'a Term),
    /// A closure body or an erased transparent body.
    Shared(Rc<Term>),
    /// One method of a W-style IH.
    Element(Rc<[Term]>, usize),
}

/// One step from a term to one of its immediate subterms.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    AppFun,
    AppArg,
    BinderDom,
    BinderCod,
    PairFst,
    PairSnd,
    ProjInner,
    LetVal,
    LetBody,
    Ascribed,
    ElimScrut,
    ElimMethod(u32),
    /// Operand `i` of `Cast`, `Eq` or `Quot`.
    Operand(u8),
    QuotElimMethod,
    QuotElimScrut,
    QuotClassInner,
    ReflInner,
}

/// The subterm `step` names. Each step is only taken from the variant it
/// was recorded on.
fn select(term: &Term, step: Step) -> &Term {
    match (term, step) {
        (Term::App(f, _), Step::AppFun) => f,
        (Term::App(_, u), Step::AppArg) => u,
        (Term::Pi(a, _) | Term::Sigma(a, _), Step::BinderDom) => a,
        (Term::Pi(_, b) | Term::Sigma(_, b), Step::BinderCod) => b,
        (Term::Pair(a, _), Step::PairFst) => a,
        (Term::Pair(_, b), Step::PairSnd) => b,
        (Term::Proj1(p) | Term::Proj2(p), Step::ProjInner) => p,
        (Term::Let { val, .. }, Step::LetVal) => val,
        (Term::Let { body, .. }, Step::LetBody) => body,
        (Term::Ascript(inner, _), Step::Ascribed) => inner,
        (Term::Elim { scrut, .. }, Step::ElimScrut) => scrut,
        (Term::Elim { methods, .. }, Step::ElimMethod(k)) => &methods[k as usize],
        (Term::Cast(a, ..) | Term::Eq(a, ..) | Term::Quot(a, ..), Step::Operand(0)) => a,
        (Term::Cast(_, b, ..) | Term::Eq(_, b, _) | Term::Quot(_, b, _), Step::Operand(1)) => b,
        (Term::Cast(_, _, e, _) | Term::Eq(_, _, e), Step::Operand(2)) => e,
        (Term::Cast(_, _, _, v), Step::Operand(3)) => v,
        (Term::QuotElim { method, .. }, Step::QuotElimMethod) => method,
        (Term::QuotElim { scrut, .. }, Step::QuotElimScrut) => scrut,
        (Term::QuotClass(inner), Step::QuotClassInner) => inner,
        (Term::Refl(inner), Step::ReflInner) => inner,
        _ => unreachable!("evaluator step {step:?} taken from the wrong term variant"),
    }
}

/// A reference to a term that a continuation can hold across loop
/// iterations: a root that owns (or outlives) the term, plus the steps from
/// the root down to it. Resolving it costs the path's length, which is the
/// syntactic nesting depth inside one root, never a data length.
#[derive(Clone)]
pub(super) struct TermRef<'a> {
    root: Root<'a>,
    path: Option<Rc<[Step]>>,
}

impl<'a> TermRef<'a> {
    pub(super) fn borrowed(term: &'a Term) -> Self {
        TermRef {
            root: Root::Borrowed(term),
            path: None,
        }
    }

    fn owned(term: Rc<Term>) -> Self {
        TermRef {
            root: Root::Shared(term),
            path: None,
        }
    }

    fn element(terms: Rc<[Term]>, index: usize) -> Self {
        TermRef {
            root: Root::Element(terms, index),
            path: None,
        }
    }

    fn get(&self) -> &Term {
        let mut term = match &self.root {
            Root::Borrowed(term) => term,
            Root::Shared(term) => &**term,
            Root::Element(terms, index) => &terms[*index],
        };
        for step in self.path.iter().flat_map(|path| path.iter()) {
            term = select(term, *step);
        }
        term
    }

    /// The body that the term is inside of, if it is one that others can hold too.
    fn shared_root(&self) -> Option<&Rc<Term>> {
        match &self.root {
            Root::Shared(term) => Some(term),
            Root::Borrowed(_) | Root::Element(..) => None,
        }
    }

    /// The same term, held for as long as anyone needs it.
    fn held(&self) -> TermRef<'static> {
        let root = match &self.root {
            Root::Borrowed(_) => return TermRef::owned(Rc::new(self.get().clone())),
            Root::Shared(term) => Root::Shared(term.clone()),
            Root::Element(terms, index) => Root::Element(terms.clone(), *index),
        };
        TermRef {
            root,
            path: self.path.clone(),
        }
    }

    fn sub(&self, step: Step) -> Self {
        let mut path = Vec::with_capacity(self.path.as_ref().map_or(0, |path| path.len()) + 1);
        if let Some(parent) = &self.path {
            path.extend_from_slice(parent);
        }
        path.push(step);
        TermRef {
            root: self.root.clone(),
            path: Some(Rc::from(path)),
        }
    }
}

/// A type as it is written, in the environment it is read in.
#[derive(Clone)]
pub(super) struct WrittenType<'a>(TermRef<'a>, Rc<Env>);

impl<'a> WrittenType<'a> {
    pub(super) fn new(ty: Rc<Term>, env: Env) -> Self {
        WrittenType(TermRef::owned(ty), Rc::new(env))
    }

    /// Two terms read in one environment.
    pub(super) fn pair(a: Rc<Term>, b: Rc<Term>, env: Env) -> (Self, Self) {
        let env = Rc::new(env);
        (
            WrittenType(TermRef::owned(a), env.clone()),
            WrittenType(TermRef::owned(b), env),
        )
    }

    fn part(&self, step: Step) -> Self {
        WrittenType(self.0.sub(step), self.1.clone())
    }

    pub(super) fn under(self, argument: EvalVal) -> Self {
        WrittenType(self.0, extend(&self.1, argument))
    }

    fn plain(&self) -> Self {
        let mut ty = self.clone();
        while let Term::Ascript(..) = ty.0.get() {
            ty = ty.part(Step::Ascribed);
        }
        ty
    }

    pub(super) fn same_environment(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.1, &other.1)
    }

    pub(super) fn same_term(&self, other: &Self) -> bool {
        self.0.get() == other.0.get()
    }

    pub(super) fn is_pair_type(&self) -> bool {
        matches!(self.plain().0.get(), Term::Sigma(..))
    }

    /// The first part and the part under the binder of a pair or function type.
    pub(super) fn binder_parts(&self) -> Option<(Self, Self)> {
        let ty = self.plain();
        matches!(ty.0.get(), Term::Sigma(..) | Term::Pi(..))
            .then(|| (ty.part(Step::BinderDom), ty.part(Step::BinderCod)))
    }

    pub(super) fn value(&self, globals: &GlobalEnv, store: &mut EvalStore) -> EvalVal {
        run_scoped(Ctl::Eval(self.1.clone(), self.0.clone()), globals, store)
    }

    /// A named head and its arguments; no head where it is anything else.
    pub(super) fn named_spine(&self) -> (Option<GlobalId>, Vec<Self>) {
        let mut args = Vec::new();
        let mut ty = self.plain();
        while let Term::App(..) = ty.0.get() {
            args.push(ty.part(Step::AppArg));
            ty = ty.part(Step::AppFun).plain();
        }
        args.reverse();
        let head = match ty.0.get() {
            Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
                Some(*id)
            }
            _ => None,
        };
        (head, args)
    }
}

/// The eliminator data a W-style IH carries instead of a `Term::Elim` node.
struct IhSpec {
    level_args: Rc<[Level]>,
    params: Rc<[Term]>,
    motive: Rc<Term>,
    methods: Rc<[Term]>,
}

#[derive(Clone)]
enum ElimSource<'a> {
    /// A `Term::Elim` node.
    Node(TermRef<'a>),
    /// A saturated [`EvalVal::IhClosure`].
    Ih(Rc<IhSpec>),
}

/// Everything ι-reduction needs besides the scrutinee.
#[derive(Clone)]
pub(super) struct ElimCx<'a> {
    env: Rc<Env>,
    fam: GlobalId,
    source: ElimSource<'a>,
}

impl<'a> ElimCx<'a> {
    fn parts(&self) -> (&[Level], &[Term], &Term, &[Term]) {
        match &self.source {
            ElimSource::Node(node) => match node.get() {
                Term::Elim {
                    level_args,
                    params,
                    motive,
                    methods,
                    ..
                } => (level_args, params, motive, methods),
                _ => unreachable!("an eliminator context always points at Term::Elim"),
            },
            ElimSource::Ih(spec) => (&spec.level_args, &spec.params, &spec.motive, &spec.methods),
        }
    }

    /// The same eliminator, for a value that outlives this step. A term that is
    /// only borrowed is copied, so a caller passes the held one on.
    fn held(self) -> ElimCx<'static> {
        ElimCx {
            env: self.env,
            fam: self.fam,
            source: match self.source {
                ElimSource::Node(node) => ElimSource::Node(node.held()),
                ElimSource::Ih(spec) => ElimSource::Ih(spec),
            },
        }
    }

    /// The environment, if nothing else holds it.
    pub(super) fn env_mut(&mut self) -> Option<&mut Env> {
        Rc::get_mut(&mut self.env)
    }

    fn method(&self, k: usize) -> TermRef<'a> {
        match &self.source {
            ElimSource::Node(node) => node.sub(Step::ElimMethod(k as u32)),
            ElimSource::Ih(spec) => TermRef::element(spec.methods.clone(), k),
        }
    }

    /// The deferred W-style IH for a Π-shaped recursive position.
    fn ih_closure(&self, rec_field: EvalVal, nb: usize, lift: Option<IhLift>) -> EvalVal {
        let (level_args, params, motive, methods) = match &self.source {
            ElimSource::Ih(spec) => (
                spec.level_args.clone(),
                spec.params.clone(),
                spec.motive.clone(),
                spec.methods.clone(),
            ),
            ElimSource::Node(_) => {
                let (level_args, params, motive, methods) = self.parts();
                (
                    Rc::from(level_args.to_vec().into_boxed_slice()),
                    Rc::from(params.to_vec().into_boxed_slice()),
                    Rc::new(motive.clone()),
                    Rc::from(methods.to_vec().into_boxed_slice()),
                )
            }
        };
        EvalVal::IhClosure {
            rec_field: Rc::new(rec_field),
            fam: self.fam,
            level_args,
            params,
            motive,
            methods,
            ih_env: self.env.clone(),
            field: Rc::new(IhField { nb, lift }),
            applied: Rc::new(Vec::new()),
        }
    }
}

/// The machine's control: what to do next.
pub(super) enum Ctl<'a> {
    Eval(Rc<Env>, TermRef<'a>),
    /// Evaluate a term and project the result along a non-empty path. Both
    /// halves of a written pair are evaluated, but they are not joined, so an
    /// unknown half does not make the one that is read unknown.
    Project(Rc<Env>, TermRef<'a>, Vec<Projection>),
    Apply(EvalVal, EvalVal),
    Elim(ElimCx<'a>, EvalVal),
    Lift(
        ElimCx<'a>,
        Rc<RecursiveShape>,
        EvalVal,
        Option<AllSupportSort>,
    ),
    /// Read a recursive result, or the part of it at this path.
    Read(Deferred, Vec<Projection>),
    Return(EvalVal),
}

/// A half of a written pair that nothing reads, and where to keep its value
/// if it belongs to a constant.
struct PairHalf<'a> {
    env: Rc<Env>,
    term: TermRef<'a>,
    keep: Option<(GlobalId, Vec<Projection>)>,
}

/// A pending continuation. Each receives the value of the computation that
/// was started when it was pushed.
enum Kont<'a> {
    /// The value is the operator; evaluate the argument next.
    AppArg(Rc<Env>, TermRef<'a>),
    /// The value is the argument; apply this operator to it.
    AppCall(EvalVal),
    /// The value is a function; apply it to each argument in turn.
    ApplyEach(std::vec::IntoIter<EvalVal>),
    /// The value is a function; apply it to this argument.
    ApplyTo(EvalVal),
    PiCod(Rc<Env>, TermRef<'a>),
    SigmaCod(Rc<Env>, TermRef<'a>),
    PairSnd(Rc<Env>, TermRef<'a>),
    PairMake(EvalVal),
    Project(Vec<Projection>),
    /// The value is this constant's, at this projection path: keep it.
    Keep(GlobalId, Vec<Projection>),
    /// The value is the first half of a written pair, and nothing reads it. It
    /// had to be evaluated because it can fault: drop it and go on.
    Then(Box<Ctl<'a>>),
    /// The value is the half that is read. Evaluate the second half as well,
    /// for its fault, and return this value.
    Beside(Box<PairHalf<'a>>),
    LetBody(Rc<Env>, TermRef<'a>),
    /// The value is the scrutinee of this eliminator.
    Elim(ElimCx<'a>),
    /// The value is what a function-valued recursive field answered.
    Lift(ElimCx<'a>, IhLift),
    Refl,
    /// The value is a type. With it, whether a type was being evaluated
    /// around it.
    Type(bool),
    /// Operands of `Term::Cast` (the node) or `Term::Eq` evaluated so far.
    /// With it, whether a type was being evaluated around it.
    Cast(Rc<Env>, TermRef<'a>, Vec<EvalVal>, bool),
    Eq(Rc<Env>, TermRef<'a>, Vec<EvalVal>),
    QuotRelation(Rc<Env>, TermRef<'a>),
    QuotMake(EvalVal),
    /// The value is a quotient eliminator's scrutinee.
    QuotElim(Rc<Env>, TermRef<'a>),
    /// Discard the value and return this one.
    Replace(EvalVal),
    QuotClass,
    /// The value is the method applied so far. With it, what it still has to
    /// be applied to, last one first.
    Spine(Vec<EvalVal>),
    /// The value is this recursive result's.
    Settle(Deferred),
    /// The value is the first half of a pair of results; read the second.
    ReadSecond(Deferred),
    /// The value is the first Sigma component's lift.
    LiftSigma(
        Box<(
            ElimCx<'a>,
            Option<AllSupportSort>,
            Rc<RecursiveShape>,
            EvalVal,
        )>,
    ),
    /// The value is both Sigma components' second lift; pair it with this.
    LiftSigmaPair(EvalVal),
}

/// Run `ctl` to a value inside the current erasure scope.
pub(super) fn run<'a>(mut ctl: Ctl<'a>, globals: &GlobalEnv, store: &mut EvalStore) -> EvalVal {
    let mut stack: Vec<Kont<'a>> = Vec::new();
    loop {
        ctl = match ctl {
            Ctl::Return(value) => match stack.pop() {
                None => return value,
                Some(kont) => resume(kont, value, &mut stack, globals, store),
            },
            Ctl::Eval(env, term) => eval_step(env, term, &mut stack, globals, store),
            Ctl::Project(env, term, path) => {
                project_step(env, term, path, &mut stack, globals, store)
            }
            Ctl::Apply(fun, arg) => apply_step(fun, arg, &mut stack, globals, store),
            Ctl::Elim(cx, scrut) => elim_step(cx, scrut, &mut stack, globals, store),
            Ctl::Lift(cx, shape, value, sort) => {
                lift_step(cx, shape, value, sort, &mut stack, globals, store)
            }
            Ctl::Read(result, path) => read_step(result, &path, &mut stack, store),
        };
    }
}

pub(super) fn eval_ctl<'a>(env: Rc<Env>, term: &'a Term) -> Ctl<'a> {
    Ctl::Eval(env, TermRef::borrowed(term))
}

pub(super) fn apply_ctl<'a>(fun: EvalVal, arg: EvalVal) -> Ctl<'a> {
    Ctl::Apply(fun, arg)
}

/// `lift_recursive_value` entry for callers outside the loop.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn lift_ctl<'a>(
    env: Rc<Env>,
    shape: &RecursiveShape,
    value: EvalVal,
    fam: GlobalId,
    level_args: &'a [Level],
    params: &'a [Term],
    motive: &'a Term,
    methods: &'a [Term],
    sort: Option<AllSupportSort>,
) -> Ctl<'a> {
    Ctl::Lift(
        owned_cx(env, fam, level_args, params, motive, methods),
        Rc::new(shape.clone()),
        value,
        sort,
    )
}

#[cfg(test)]
fn owned_cx<'a>(
    env: Rc<Env>,
    fam: GlobalId,
    level_args: &[Level],
    params: &[Term],
    motive: &Term,
    methods: &[Term],
) -> ElimCx<'a> {
    ElimCx {
        env,
        fam,
        source: ElimSource::Ih(Rc::new(IhSpec {
            level_args: Rc::from(level_args.to_vec().into_boxed_slice()),
            params: Rc::from(params.to_vec().into_boxed_slice()),
            motive: Rc::new(motive.clone()),
            methods: Rc::from(methods.to_vec().into_boxed_slice()),
        })),
    }
}

/// Read `result`, or the part of it at `path`. A path goes down through pairs of
/// results first, so it evaluates only what it leads to.
fn read_step<'a>(
    result: Deferred,
    path: &[Projection],
    stack: &mut Vec<Kont<'a>>,
    store: &EvalStore,
) -> Ctl<'a> {
    let (result, path) = result.at(path);
    let pending = result.pending(store.in_type);
    if let Pending::Answered(answer) = pending {
        return Ctl::Return(project_value(answer, path));
    }
    if !path.is_empty() {
        stack.push(Kont::Project(path.to_vec()));
    }
    stack.push(Kont::Settle(result));
    match pending {
        Pending::Answered(_) => unreachable!("answered above"),
        Pending::Halves(first, second) => {
            stack.push(Kont::ReadSecond(second));
            Ctl::Read(first, Vec::new())
        }
        Pending::Lift(Lift {
            cx,
            shape,
            value,
            sort,
        }) => Ctl::Lift(cx, shape, value, sort),
    }
}

/// Whether `term` is a recursive result's variable, or a projection of one.
fn names_result(env: &Env, mut term: &Term) -> bool {
    while let Term::Ascript(inner, _) | Term::Proj1(inner) | Term::Proj2(inner) = term {
        term = inner;
    }
    matches!(term, Term::Var(i) if matches!(env_lookup(env, *i), EvalVal::Deferred(_)))
}

/// Read each of `results`, then go on with `next`.
fn read_first<'a>(results: Vec<Deferred>, mut next: Ctl<'a>, stack: &mut Vec<Kont<'a>>) -> Ctl<'a> {
    for result in results.into_iter().rev() {
        stack.push(Kont::Then(Box::new(next)));
        next = Ctl::Read(result, Vec::new());
    }
    next
}

fn extend(env: &Rc<Env>, value: EvalVal) -> Rc<Env> {
    Rc::new(env_extend(env, value))
}

fn eval_step<'a>(
    env: Rc<Env>,
    tref: TermRef<'a>,
    stack: &mut Vec<Kont<'a>>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Ctl<'a> {
    let term = tref.get();
    #[cfg(test)]
    store.count_entry(term);
    let value = match term {
        // --- Var: environment lookup ---
        Term::Var(i) => match env_lookup(&env, *i) {
            EvalVal::Deferred(result) => return Ctl::Read(result, Vec::new()),
            value => value,
        },

        // --- Type universe and Ω ---
        Term::Type(l) => EvalVal::TypeUniverse(l.clone()),
        Term::Omega(l) => EvalVal::OmegaUniverse(l.clone()),

        // --- IntLit: a checked, already-canonical Int value
        // (`docs/adr/0013-int-decidable-equality-kernel-posture.md`
        // Layer 2) — narrows to the `Int`/`BigInt` fast-path split exactly
        // like every other BigInt-producing arithmetic result.
        Term::IntLit(n) => bigint_to_int_val(n.clone()),

        // --- Lambda: form a closure (body NOT reduced under binder) ---
        Term::Lam(_dom, body) => {
            let (body, code_id) = store.share_code_in(tref.shared_root(), body);
            EvalVal::Closure {
                body,
                captured: env,
                code_id,
            }
        }

        // --- Application: CBV — force operator then argument ---
        Term::App(f, _) => {
            if let Some(path) = projection_accessor_path(f, globals, store) {
                let arg = tref.sub(Step::AppArg);
                if names_result(&env, arg.get()) {
                    // Only a projection of the variable reads one part of a pair of
                    // results. An argument is evaluated whole.
                    stack.push(Kont::Project(path));
                    return Ctl::Eval(env, arg);
                }
                return Ctl::Project(env, arg, path);
            }
            stack.push(Kont::AppArg(env.clone(), tref.sub(Step::AppArg)));
            return Ctl::Eval(env, tref.sub(Step::AppFun));
        }

        // --- Pi / Sigma type formers ---
        // The value holds the codomain's variables, and is compared by them.
        Term::Pi(_, cod) | Term::Sigma(_, cod) => {
            let waiting = unanswered(&env, store.in_type, |index| term_var_free(cod, index + 1));
            if !waiting.is_empty() {
                return read_first(waiting, Ctl::Eval(env, tref.clone()), stack);
            }
            let held = with_answers(env.clone(), store.in_type);
            stack.push(match term {
                Term::Pi(..) => Kont::PiCod(held, tref.clone()),
                _ => Kont::SigmaCod(held, tref.clone()),
            });
            return Ctl::Eval(env, tref.sub(Step::BinderDom));
        }

        // --- Pair intro / projections (Σ-β) ---
        Term::Pair(..) => {
            stack.push(Kont::PairSnd(env.clone(), tref.sub(Step::PairSnd)));
            return Ctl::Eval(env, tref.sub(Step::PairFst));
        }
        Term::Proj1(_) => {
            return Ctl::Project(env, tref.sub(Step::ProjInner), vec![Projection::Fst]);
        }
        Term::Proj2(_) => {
            return Ctl::Project(env, tref.sub(Step::ProjInner), vec![Projection::Snd]);
        }

        // --- Let: strict binding, shared result ---
        Term::Let { .. } => {
            stack.push(Kont::LetBody(env.clone(), tref.sub(Step::LetBody)));
            return Ctl::Eval(env, tref.sub(Step::LetVal));
        }

        // --- Ascription: erased at runtime. To a sort, it marks a type. ---
        Term::Ascript(_, ty) => {
            if matches!(**ty, Term::Type(_) | Term::Omega(_)) {
                let outside = std::mem::replace(&mut store.in_type, true);
                stack.push(Kont::Type(outside));
            }
            return Ctl::Eval(env, tref.sub(Step::Ascribed));
        }

        // --- Const: δ-unfold transparent; postulate → Unknown; prim → pending ---
        Term::Const { id, .. } => {
            // The two kernel-owned Ω constants are rigid proposition values.
            // In particular, quotient relations may compute to Top/Bottom.
            if *id == globals.top_id() || *id == globals.bottom_id() {
                EvalVal::IndFormerVal { id: *id }
            } else if *id == globals.tt_id() {
                // Canonical erasure witness. Its Ω binder slot is retained by
                // the interpreter but its proof cannot become Unknown.
                EvalVal::Neutral
            } else if let Some(literal) = globals.checked_literal(*id) {
                // The checked String payload is authoritative even if an
                // independent evaluation-side table disagrees. Char literals
                // are already core IntLit values, not Const-backed side entries.
                EvalVal::Str(ken_elaborator::NfcString::new(literal.as_str()))
            } else if let Some(v) = store.num_values.get(id) {
                // Other numeric literals retain their original side table.
                v.clone()
            } else {
                match globals.lookup(*id) {
                    Some(Decl::Transparent { body, ty, .. }) => {
                        if let Some(value) = kept_value(*id, &[], globals, store) {
                            return Ctl::Return(value);
                        }
                        let computational = erased_transparent_body(*id, body, ty, globals, store);
                        stack.push(Kont::Keep(*id, Vec::new()));
                        return Ctl::Eval(Rc::new(Env::new()), TermRef::owned(computational));
                    }
                    Some(Decl::Primitive { reduction, .. }) => match reduction {
                        PrimReduction::OpaqueType => EvalVal::OpaquePrimType {
                            id: *id,
                            args: Rc::new(Vec::new()),
                        },
                        PrimReduction::Literal => EvalVal::Neutral,
                        PrimReduction::Op { symbol } => EvalVal::CtorPending {
                            id: *id,
                            args: vec![],
                            need: prim_arity(symbol),
                        },
                    },
                    Some(Decl::Inductive(_)) => EvalVal::IndFormerVal { id: *id },
                    // Opaque constant / postulate: no body → unknown (`42 §3.3`, `§4`).
                    _ => EvalVal::Unknown,
                }
            }
        }

        // --- IndFormer: a type-former value ---
        Term::IndFormer { id, .. } => EvalVal::IndFormerVal { id: *id },

        // --- Constructor: return a pending or saturated ctor value ---
        Term::Constructor { id, .. } => {
            let arity = ctor_arity(*id, globals);
            if arity == 0 {
                make_ctor(*id, vec![], store)
            } else {
                EvalVal::CtorPending {
                    id: *id,
                    args: vec![],
                    need: arity,
                }
            }
        }

        // --- Elim: ι fires only the selected method (branch laziness) ---
        Term::Elim { fam, .. } => {
            let cx = ElimCx {
                env: env.clone(),
                fam: *fam,
                source: ElimSource::Node(tref.clone()),
            };
            stack.push(Kont::Elim(cx));
            return Ctl::Eval(env, tref.sub(Step::ElimScrut));
        }

        // --- Refl: carry the type and value for cast C5 ---
        Term::Refl(_) => {
            stack.push(Kont::Refl);
            return Ctl::Eval(env, tref.sub(Step::ReflInner));
        }

        // --- Cast: observational regularity C5 + structural C6 ---
        Term::Cast(..) => {
            let outside = std::mem::replace(&mut store.in_type, true);
            stack.push(Kont::Cast(
                env.clone(),
                tref.clone(),
                Vec::with_capacity(4),
                outside,
            ));
            return Ctl::Eval(env, tref.sub(Step::Operand(0)));
        }

        // --- Checked quotient carrier (`16 §5`) ---
        Term::Quot(..) => {
            stack.push(Kont::QuotRelation(env.clone(), tref.sub(Step::Operand(1))));
            return Ctl::Eval(env, tref.sub(Step::Operand(0)));
        }

        // --- Eq by type (`16 §2.2`, C2–C4) ---
        Term::Eq(..) => {
            stack.push(Kont::Eq(env.clone(), tref.clone(), Vec::with_capacity(3)));
            return Ctl::Eval(env, tref.sub(Step::Operand(0)));
        }

        // --- Quotient eliminator: C9 `elim_/ M f r [a] → f a` ---
        Term::QuotElim { .. } => {
            stack.push(Kont::QuotElim(env.clone(), tref.sub(Step::QuotElimMethod)));
            return Ctl::Eval(env, tref.sub(Step::QuotElimScrut));
        }

        // --- QuotClass: wrap in a constructor-like value ---
        Term::QuotClass(_) => {
            stack.push(Kont::QuotClass);
            return Ctl::Eval(env, tref.sub(Step::QuotClassInner));
        }

        // --- J (`15 §4`): see `eval_j`. A bounded re-entry. ---
        Term::J(motive, base, evidence) => eval_j(&env, motive, base, evidence, globals, store),

        // --- Remaining K2 forms: not reduced in the G1 scope ---
        _ => EvalVal::Neutral,
    };
    Ctl::Return(value)
}

/// Follow a projection path into a term. A written pair is strict (`42 §3.2`):
/// both halves are evaluated, left to right, so a fault in either one counts.
/// They are not joined into a pair, which would be unknown if one half is.
fn project_step<'a>(
    env: Rc<Env>,
    tref: TermRef<'a>,
    path: Vec<Projection>,
    stack: &mut Vec<Kont<'a>>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Ctl<'a> {
    if path.is_empty() {
        return Ctl::Eval(env, tref);
    }
    match tref.get() {
        Term::Ascript(..) => Ctl::Project(env, tref.sub(Step::Ascribed), path),
        Term::Proj1(_) | Term::Proj2(_) => {
            let first = if matches!(tref.get(), Term::Proj1(_)) {
                Projection::Fst
            } else {
                Projection::Snd
            };
            let mut inner_path = Vec::with_capacity(path.len() + 1);
            inner_path.push(first);
            inner_path.extend_from_slice(&path);
            Ctl::Project(env, tref.sub(Step::ProjInner), inner_path)
        }
        Term::Pair(..) => {
            let (first, second) = (tref.sub(Step::PairFst), tref.sub(Step::PairSnd));
            let rest = path[1..].to_vec();
            match path[0] {
                Projection::Fst => {
                    stack.push(Kont::Beside(Box::new(PairHalf {
                        env: env.clone(),
                        term: second,
                        keep: None,
                    })));
                    Ctl::Project(env, first, rest)
                }
                Projection::Snd => {
                    let read = Ctl::Project(env.clone(), second, rest);
                    stack.push(Kont::Then(Box::new(read)));
                    Ctl::Eval(env, first)
                }
            }
        }
        Term::Const { id, .. } => {
            if let Some(Decl::Transparent { body, ty, .. }) = globals.lookup(*id) {
                if let Some(value) = kept_value(*id, &path, globals, store) {
                    return Ctl::Return(value);
                }
                let computational = erased_transparent_body(*id, body, ty, globals, store);
                let body = TermRef::owned(computational);
                project_constant(*id, body, path, stack, globals, store)
            } else {
                stack.push(Kont::Project(path));
                Ctl::Eval(env, tref)
            }
        }
        Term::Var(i) => match env_lookup(&env, *i) {
            EvalVal::Deferred(result) => Ctl::Read(result, path),
            value => Ctl::Return(project_value(value, &path)),
        },
        _ => {
            stack.push(Kont::Project(path));
            Ctl::Eval(env, tref)
        }
    }
}

/// Evaluate the component of constant `id` at the non-empty `path`, and keep
/// the value at the point where the body stops being a written-out pair. A
/// computed record is then evaluated once for all its fields.
///
/// The other half of each written-out pair on the way is evaluated too, as in
/// [`project_step`], and kept at its own path. A later projection finds it
/// there, so each half that is passed is evaluated once.
fn project_constant<'a>(
    id: GlobalId,
    body: TermRef<'a>,
    mut path: Vec<Projection>,
    stack: &mut Vec<Kont<'a>>,
    globals: &GlobalEnv,
    store: &EvalStore,
) -> Ctl<'a> {
    let env = Rc::new(Env::new());
    let mut node = body;
    let mut used = 0;
    let mut firsts = Vec::new();
    loop {
        let side = match (node.get(), path.get(used)) {
            // At the end of the path an ascription stays: it can mark a type.
            (Term::Ascript(..), Some(_)) => {
                node = node.sub(Step::Ascribed);
                continue;
            }
            (Term::Pair(..), Some(side)) => *side,
            _ => break,
        };
        let (read, passed, other) = match side {
            Projection::Fst => (Step::PairFst, Step::PairSnd, Projection::Snd),
            Projection::Snd => (Step::PairSnd, Step::PairFst, Projection::Fst),
        };
        let mut at = path[..used].to_vec();
        at.push(other);
        if kept_value(id, &at, globals, store).is_none() {
            let term = node.sub(passed);
            match side {
                // An outer second half runs after the inner ones.
                Projection::Fst => stack.push(Kont::Beside(Box::new(PairHalf {
                    env: env.clone(),
                    term,
                    keep: Some((id, at)),
                }))),
                Projection::Snd => firsts.push((term, at)),
            }
        }
        node = node.sub(read);
        used += 1;
    }
    let rest = path[used..].to_vec();
    let projects = matches!(
        node.get(),
        Term::Proj1(_) | Term::Proj2(_) | Term::Const { .. }
    );
    let mut next = if !rest.is_empty() && projects {
        // The rest of the path goes on into these: their own whole value can be
        // unknown where the component is not.
        stack.push(Kont::Keep(id, path));
        Ctl::Project(env.clone(), node, rest)
    } else {
        if !rest.is_empty() {
            path.truncate(used);
            stack.push(Kont::Project(rest));
        }
        stack.push(Kont::Keep(id, path));
        Ctl::Eval(env.clone(), node)
    };
    // The outermost first half runs first.
    for (term, at) in firsts.into_iter().rev() {
        stack.push(Kont::Then(Box::new(next)));
        stack.push(Kont::Keep(id, at));
        next = Ctl::Eval(env.clone(), term);
    }
    next
}

/// `apply f u` (`42 §3.2`).
fn apply_step<'a>(
    fun: EvalVal,
    arg: EvalVal,
    stack: &mut Vec<Kont<'a>>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Ctl<'a> {
    let value = match fun {
        // --- β: closure application extends the captured env ---
        EvalVal::Closure { body, captured, .. } => {
            return Ctl::Eval(extend(&captured, arg), TermRef::owned(body));
        }

        // --- Constructor pending: collect args until saturated ---
        EvalVal::CtorPending { id, mut args, need } => {
            // Unknown propagates strictly through constructor arguments.
            // (A data constructor VALUE depends on all its fields; if a field
            // is unknown the whole constructor application is unknown.)
            if matches!(arg, EvalVal::Unknown) {
                return Ctl::Return(EvalVal::Unknown);
            }
            args.push(arg);
            if args.len() >= need {
                saturate(id, args, globals, store)
            } else {
                EvalVal::CtorPending { id, args, need }
            }
        }

        // --- K1.5 W-style IH: accumulate branch args, fold when saturated ---
        EvalVal::IhClosure {
            rec_field,
            fam,
            level_args,
            params,
            motive,
            methods,
            ih_env,
            field,
            applied,
        } => {
            let mut applied2 = (*applied).clone();
            applied2.push(arg);
            if applied2.len() >= field.nb {
                let cx = ElimCx {
                    env: ih_env,
                    fam,
                    source: ElimSource::Ih(Rc::new(IhSpec {
                        level_args,
                        params,
                        motive,
                        methods,
                    })),
                };
                // Thread the branch arguments into the field, then fold what
                // it answers, or the children in it.
                stack.push(match &field.lift {
                    None => Kont::Elim(cx),
                    Some(lift) => Kont::Lift(cx, lift.clone()),
                });
                stack.push(Kont::ApplyEach(applied2.into_iter()));
                return Ctl::Return((*rec_field).clone());
            }
            EvalVal::IhClosure {
                rec_field,
                fam,
                level_args,
                params,
                motive,
                methods,
                ih_env,
                field,
                applied: Rc::new(applied2),
            }
        }

        // --- Checked opaque primitive former: only its declared Π arity ---
        EvalVal::OpaquePrimType { id, args } => 'former: {
            let Some(Decl::Primitive {
                ty,
                reduction: PrimReduction::OpaqueType,
                ..
            }) = globals.lookup(id)
            else {
                break 'former EvalVal::Neutral;
            };
            let mut remaining = ty;
            for _ in 0..args.len() {
                let Term::Pi(_, codomain) = remaining else {
                    break 'former EvalVal::Neutral;
                };
                remaining = codomain;
            }
            if !matches!(remaining, Term::Pi(_, _)) {
                break 'former EvalVal::Neutral;
            }
            let mut applied = (*args).clone();
            applied.push(arg);
            EvalVal::OpaquePrimType {
                id,
                args: Rc::new(applied),
            }
        }

        // --- Inductive type former: accumulate its type/index arguments ---
        EvalVal::IndFormerVal { id } => EvalVal::IndTypeApp {
            id,
            args: Rc::new(vec![arg]),
        },
        EvalVal::IndTypeApp { id, args } => {
            let mut args = (*args).clone();
            args.push(arg);
            EvalVal::IndTypeApp {
                id,
                args: Rc::new(args),
            }
        }

        // --- Unknown: propagate strictly ---
        EvalVal::Unknown => EvalVal::Unknown,

        // --- Neutral: remain stuck ---
        _ => EvalVal::Neutral,
    };
    Ctl::Return(value)
}

/// A saturated constructor or primitive application.
fn saturate(
    id: GlobalId,
    args: Vec<EvalVal>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    let Some(Decl::Primitive {
        reduction: PrimReduction::Op { symbol },
        ..
    }) = globals.lookup(id)
    else {
        return make_ctor(id, args, store);
    };
    require_primitive_nat_identity(&args, store.checked_nat_ids());
    if !store.in_type {
        return reduce_primitive(id, symbol, &args, globals, store);
    }
    // In a type, a primitive without an answer is stuck with its operands,
    // unless one of them is unknown. Two cases must not be tried: a stuck
    // operand, and a zero divisor, the only fault among the primitives.
    let unknown = args.iter().any(|arg| matches!(arg, EvalVal::Unknown));
    let on_stuck = args.iter().any(is_kept_stuck);
    let by_zero = matches!(*symbol, "div_int" | "mod_int")
        && matches!(&args[..], [_, by] if eval_to_bigint(by) == Some(BigInt::from(0u8)));
    if unknown || !(on_stuck || by_zero) {
        let answer = reduce_primitive(id, symbol, &args, globals, store);
        if unknown || !matches!(answer, EvalVal::Neutral) {
            return answer;
        }
    }
    EvalVal::StuckPrim {
        id,
        args: Fields::new(args),
    }
}

/// The answer of a primitive for its operands, or `Neutral`.
fn reduce_primitive(
    id: GlobalId,
    symbol: &str,
    args: &[EvalVal],
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    // Structural String/Bytes views are intercepted here: they need
    // `store` (make_ctor) and the polymorphic `Nil`/`Cons` ids, neither
    // available to the pure `prim_reduce(symbol, args)` helper. They fall
    // through to Neutral when the constructor ids are unwired.
    if let Some(ids) = store.list_char_ids.clone() {
        if symbol == "string_to_list_char" {
            if let [EvalVal::Str(s)] = args {
                let elem = list_element_slot(id, &ids, globals, store);
                return build_list_char(s, &ids, elem, store);
            }
        } else if symbol == "list_char_to_string" {
            if let [v] = args {
                return list_char_to_evalval_string(v, &ids)
                    .map(ken_elaborator::NfcString::new)
                    .map(EvalVal::Str)
                    .unwrap_or(EvalVal::Neutral);
            }
        } else if symbol == "bytes_to_list" {
            if let [EvalVal::Bytes(bytes)] = args {
                let elem = list_element_slot(id, &ids, globals, store);
                return build_list_uint8(bytes, &ids, elem, store);
            }
        } else if symbol == "list_to_bytes" {
            if let [v] = args {
                return list_uint8_to_bytes(v, &ids)
                    .map(EvalVal::Bytes)
                    .unwrap_or(EvalVal::Neutral);
            }
        }
    }
    if is_safe_constructor_primitive(symbol) {
        return reduce_safe_bytes_primitive(id, symbol, args, globals, store);
    }
    if let Some(answer) = prim_decide(symbol, args) {
        return decided_bool(id, symbol, answer, globals);
    }
    prim_reduce_inner(symbol, args)
}

/// How `fam` recurs in the fields of `ctor`, a constructor of `family`, as the values of
/// these fields are stored. The kernel's shape has a pair for each pair type; a pair
/// whose second part is a proof is stored as its first part, and only the type tells
/// the two apart. The count of the shapes is the kernel's: a proof's type may name the
/// family, but the kernel finds no shape in it, and refuses a pair that has none in its
/// other part either.
fn stored_shapes(
    family: &ken_kernel::env::InductiveDecl,
    ctor: &ken_kernel::ConstructorDecl,
    fam: GlobalId,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Option<Vec<ken_kernel::inductive::RecursiveArgumentShape>> {
    let count = family.params.len();
    let shapes = recursive_shapes(globals, ctor, fam, count).ok()?;
    if shapes.iter().any(|recursive| holds_pair(&recursive.shape)) {
        if let Some(stored) = stored_constructor(family, ctor, globals, store) {
            return recursive_shapes(globals, &stored, fam, count).ok();
        }
    }
    Some(shapes)
}

fn holds_pair(shape: &RecursiveShape) -> bool {
    match shape {
        RecursiveShape::Direct { .. } => false,
        RecursiveShape::Pi { body, .. } => holds_pair(body),
        RecursiveShape::Sigma { .. } => true,
        RecursiveShape::Former { arguments, .. } => arguments
            .iter()
            .filter_map(|argument| argument.shape.as_deref())
            .any(holds_pair),
    }
}

/// How `ctor` enters `method`: worked out once for a method inside a body that
/// the store holds, and each time for any other. `None` if a recursive field of
/// `ctor` has no shape.
///
/// The method telescope is one binder per constructor field, then one IH per
/// recursive shape (`method_type_in`). Neither count depends on the motive, so
/// no typing context is needed for it.
fn arm_of(
    method: &TermRef<'_>,
    family: &ken_kernel::env::InductiveDecl,
    ctor: &ken_kernel::ConstructorDecl,
    fam: GlobalId,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Option<Rc<Arm>> {
    let term = method.get();
    let key = (std::ptr::from_ref(term), ctor.id);
    if let Some(arm) = store
        .scope_of(globals)
        .and_then(|scope| scope.arms.get(&key))
    {
        return arm.clone();
    }
    let arm = stored_shapes(family, ctor, fam, globals, store)
        .map(|shapes| Rc::new(new_arm(term, ctor.args.len(), shapes, globals, store)));
    if method.shared_root().is_some_and(|root| store.owns(root)) {
        if let Some(scope) = store.scope_of(globals) {
            scope.arms.insert(key, arm.clone());
        }
    }
    arm
}

fn new_arm(
    method: &Term,
    fields: usize,
    shapes: Vec<ken_kernel::inductive::RecursiveArgumentShape>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Arm {
    // RTP1 (B'): the pattern-matrix compiler (`build_ctor_buckets`) gives every
    // recursive position an IH, whether or not the arm reads it, and a plain
    // self-recursive `view` compiles its own recursion as an ordinary
    // `Term::Const` δ-unfold, so an IH is very often unread. A static check on
    // the UNEVALUATED method finds those, and they get no deferred value.
    // `ih_region` is the IH binders of a method that binds its whole telescope;
    // a shorter method has none there, and `ih_support_sort` then finds no sort.
    let ih_region = peel_lams(method, fields);
    let results: Vec<ArmResult> = shapes
        .into_iter()
        .enumerate()
        .map(|(j, shape)| {
            if !method_reads(method, fields + j, globals) {
                // Provably unread: any value is behaviorally inert here.
                return ArmResult::Unread;
            }
            ArmResult::Lift {
                position: shape.position,
                sort: ih_support_sort(ih_region, j, &shape.shape, globals),
                shape: Rc::new(shape.shape),
            }
        })
        .collect();
    let (mut under, mut bound) = (method, 0);
    while let (Term::Lam(_, body), true) = (under, bound < fields + results.len()) {
        under = body;
        bound += 1;
    }
    Arm {
        bound,
        body: (bound > 0).then(|| store.share_code(under).0),
        results,
    }
}

/// Fire the ι reduct for an eliminator (`42 §3.3`).
///
/// Only the constructor-selected method `methods[k]` is evaluated (branch
/// laziness). It is applied to the constructor-specific arguments, then to
/// one value per recursive position, matching `iota_reduct` in `ken-kernel`.
/// That value is evaluated where the method reads it. Where the method begins
/// with functions, they take those arguments in one step.
fn elim_step<'a>(
    mut cx: ElimCx<'a>,
    scrut: EvalVal,
    stack: &mut Vec<Kont<'a>>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Ctl<'a> {
    match &scrut {
        EvalVal::Unknown => Ctl::Return(EvalVal::Unknown),
        EvalVal::Neutral => Ctl::Return(EvalVal::Neutral),
        _ => {
            let Some((ctor_id, view)) = ctor_view(&scrut, store.checked_nat_ids()) else {
                return stuck_match(cx, scrut, stack, store);
            };
            let args = match view {
                Cow::Owned(args) => Fields::new(args),
                Cow::Borrowed(args) => match &scrut {
                    EvalVal::Ctor { args, .. } => args.clone(),
                    _ => Fields::new(args.to_vec()),
                },
            };
            let Some((ind, k)) = globals.constructor(ctor_id) else {
                return Ctl::Return(EvalVal::Neutral);
            };
            let m = ind.params.len();
            let ctor_decl = &ind.constructors[k];
            let fields = ctor_decl.args.len();
            if args.len().saturating_sub(m) != fields {
                return Ctl::Return(EvalVal::Neutral);
            }
            let method = cx.method(k);
            let Some(arm) = arm_of(&method, ind, ctor_decl, cx.fam, globals, store) else {
                return Ctl::Return(EvalVal::Neutral);
            };
            let lifts = |result: &ArmResult| matches!(result, ArmResult::Lift { .. });
            if arm.results.iter().any(lifts) {
                cx = cx.held();
            }
            let results = arm.results.iter().map(|result| match result {
                ArmResult::Unread => EvalVal::Unknown,
                ArmResult::Lift {
                    position,
                    shape,
                    sort,
                } => deferred(&cx, shape.clone(), args[m + position].clone(), *sort),
            });
            let mut given = args[m..].iter().cloned().chain(results);
            // Evaluate ONLY the selected method (the others are never touched).
            let entered = match &arm.body {
                None => Ctl::Eval(cx.env.clone(), method),
                Some(body) => {
                    #[cfg(test)]
                    store.count_entry(method.get());
                    let mut env = Env::with_capacity(cx.env.len() + arm.bound);
                    env.extend_from_slice(&cx.env);
                    env.extend(given.by_ref().take(arm.bound));
                    Ctl::Eval(Rc::new(env), TermRef::owned(body.clone()))
                }
            };
            let mut rest: Vec<EvalVal> = given.collect();
            if !rest.is_empty() {
                rest.reverse();
                stack.push(Kont::Spine(rest));
            }
            entered
        }
    }
}

/// A match on `scrut`, which is no constructor.
fn stuck_match<'a>(
    cx: ElimCx<'a>,
    scrut: EvalVal,
    stack: &mut Vec<Kont<'a>>,
    store: &mut EvalStore,
) -> Ctl<'a> {
    if !store.in_type {
        return Ctl::Return(EvalVal::Neutral);
    }
    let (_, _, _, methods) = cx.parts();
    let mentions = |index| methods.iter().any(|method| term_var_free(method, index));
    let waiting = unanswered(&cx.env, true, mentions);
    if !waiting.is_empty() {
        return read_first(waiting, Ctl::Elim(cx, scrut), stack);
    }
    let mut parts = vec![scrut];
    for (index, captured) in cx.env.iter().rev().enumerate() {
        if mentions(index) {
            parts.push(answered(captured, true));
        }
    }
    Ctl::Return(EvalVal::StuckMatch {
        fam: cx.fam,
        methods: methods
            .iter()
            .map(|method| store.share_code(method).0)
            .collect(),
        parts: Fields::new(parts),
    })
}

/// The value that stands for a recursive result until it is read.
fn deferred(
    cx: &ElimCx<'_>,
    shape: Rc<RecursiveShape>,
    value: EvalVal,
    sort: Option<AllSupportSort>,
) -> EvalVal {
    EvalVal::Deferred(Deferred::new(Lift {
        cx: cx.clone().held(),
        shape,
        value,
        sort,
    }))
}

/// The support sort of the `j`-th IH (0 = outermost) of a checked method,
/// read from the head former of that IH binder's domain. The kernel checks
/// each method binder's domain against the method type by conversion
/// (`check.rs`, `Term::Lam` against `Term::Pi`), so this is the support
/// family that `method_type_in` chose in the motive's own context. The
/// interpreter holds values, not that context, which is why it does not
/// rebuild the method type. Any other shape gives `None`, and the `Former`
/// lift then returns `Neutral`.
fn ih_support_sort(
    ih_region: &Term,
    j: usize,
    shape: &RecursiveShape,
    globals: &GlobalEnv,
) -> Option<AllSupportSort> {
    let mut binder = ih_region;
    for _ in 0..j {
        let Term::Lam(_, body) = binder else {
            return None;
        };
        binder = body;
    }
    let Term::Lam(domain, _) = binder else {
        return None;
    };
    let (head, _) = peel_app(domain);
    let Term::IndFormer { id, .. } = head else {
        return None;
    };
    let (host, _, sort) = globals.all_support_origin(id)?;
    match shape {
        RecursiveShape::Former { former, .. } if *former == host => Some(sort),
        _ => None,
    }
}

/// Apply `method` to the next of `rest`. The last application is a tail position.
fn spine_step<'a>(mut rest: Vec<EvalVal>, method: EvalVal, stack: &mut Vec<Kont<'a>>) -> Ctl<'a> {
    let Some(arg) = rest.pop() else {
        return Ctl::Return(method);
    };
    if !rest.is_empty() {
        stack.push(Kont::Spine(rest));
    }
    match (method, arg) {
        // Only a function has a variable for it. All else gets the answer.
        (method, EvalVal::Deferred(result)) if !matches!(method, EvalVal::Closure { .. }) => {
            stack.push(Kont::AppCall(method));
            Ctl::Read(result, Vec::new())
        }
        (method, arg) => Ctl::Apply(method, arg),
    }
}

/// `lift_recursive_value`: the motive-level value for one recursive field.
fn lift_step<'a>(
    cx: ElimCx<'a>,
    shape: Rc<RecursiveShape>,
    value: EvalVal,
    sort: Option<AllSupportSort>,
    stack: &mut Vec<Kont<'a>>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Ctl<'a> {
    // A field of a container's evidence is a result itself.
    if let EvalVal::Deferred(result) = value {
        stack.push(Kont::Lift(cx, IhLift { shape, sort }));
        return Ctl::Read(result, Vec::new());
    }
    match &*shape {
        RecursiveShape::Direct { .. } => {
            if let Some((id, _)) = ctor_view(&value, store.checked_nat_ids()) {
                let Some((host, _)) = globals.constructor(id) else {
                    return Ctl::Return(EvalVal::Neutral);
                };
                if host.id != cx.fam {
                    return Ctl::Return(EvalVal::Neutral);
                }
            }
            Ctl::Elim(cx, value)
        }
        RecursiveShape::Pi { domains, body } => {
            let lift = match body.as_ref() {
                RecursiveShape::Direct { .. } => None,
                body => Some(IhLift {
                    shape: Rc::new(body.clone()),
                    sort,
                }),
            };
            Ctl::Return(cx.ih_closure(value, domains.len(), lift))
        }
        RecursiveShape::Sigma { domain, codomain } => {
            let Some((first, second)) = pair_parts(&value) else {
                return Ctl::Return(EvalVal::Neutral);
            };
            let first = domain
                .as_ref()
                .map(|shape| (Rc::new((**shape).clone()), first));
            let second = codomain
                .as_ref()
                .map(|shape| (Rc::new((**shape).clone()), second));
            match (first, second) {
                (Some((s1, v1)), Some((s2, v2))) => {
                    stack.push(Kont::LiftSigma(Box::new((cx.clone(), sort, s2, v2))));
                    Ctl::Lift(cx, s1, v1, sort)
                }
                (Some((s, v)), None) | (None, Some((s, v))) => Ctl::Lift(cx, s, v, sort),
                (None, None) => Ctl::Return(EvalVal::Neutral),
            }
        }
        RecursiveShape::Former {
            former,
            level_args,
            arguments,
        } => {
            let Some(sort) = sort else {
                return Ctl::Return(EvalVal::Neutral);
            };
            let Some((source_ctor, source_args)) = ctor_view(&value, store.checked_nat_ids())
            else {
                return Ctl::Return(EvalVal::Neutral);
            };
            let Some((host, ordinal)) = globals.constructor(source_ctor) else {
                return Ctl::Return(EvalVal::Neutral);
            };
            if host.id != *former {
                return Ctl::Return(EvalVal::Neutral);
            }
            let evidence = evidence_of(
                &cx.held(),
                &shape,
                *former,
                level_args,
                arguments,
                host,
                ordinal,
                &source_args,
                sort,
                globals,
                store,
            );
            Ctl::Return(evidence.unwrap_or(EvalVal::Neutral))
        }
    }
}

/// `host`, the shape of a container's own recursive field, with `leaf` in place
/// of each occurrence of the container. The kernel's evidence for such a field
/// is the container's own recursive result (`single_all_lift_term`): for
/// `Nat → L a` a function that lifts the `L a` it is answered. `None` for a
/// container inside a container: the kernel admits no host with such a field.
/// The terms in `leaf` are not moved under the binders of a `Pi`: of a term the
/// lift reads only which families stand at its heads ([`guest_shape`]), and
/// moving it changes no family.
fn with_leaf(host: &RecursiveShape, leaf: &RecursiveShape) -> Option<RecursiveShape> {
    let boxed = |shape: &RecursiveShape| with_leaf(shape, leaf).map(Box::new);
    Some(match host {
        RecursiveShape::Direct { .. } => leaf.clone(),
        RecursiveShape::Pi { domains, body } => RecursiveShape::Pi {
            domains: domains.clone(),
            body: boxed(body)?,
        },
        RecursiveShape::Sigma { domain, codomain } => RecursiveShape::Sigma {
            domain: match domain {
                Some(shape) => Some(boxed(shape)?),
                None => None,
            },
            codomain: match codomain {
                Some(shape) => Some(boxed(shape)?),
                None => None,
            },
        },
        RecursiveShape::Former { .. } => return None,
    })
}

/// How a container's field recurs in `guest`, the family that fills the
/// container: `List a` at `a := T` is a list whose elements recur. The kernel
/// takes its evidence from the same type (`single_all_lift_term`).
fn guest_shape(
    globals: &GlobalEnv,
    host: &ken_kernel::env::InductiveDecl,
    constructor: &ken_kernel::env::ConstructorDecl,
    position: usize,
    level_args: &[Level],
    arguments: &[ken_kernel::inductive::RecursiveFormerArgument],
    guest: GlobalId,
    store: &mut EvalStore,
) -> Option<RecursiveShape> {
    let count = host.params.len();
    let params: Vec<_> = arguments
        .get(..count)?
        .iter()
        .map(|argument| argument.term.clone())
        .collect();
    let guest_params = globals.inductive(guest)?.params.len();
    let shape_in = |constructor: &ken_kernel::env::ConstructorDecl| {
        let field = subst_outer(constructor.args.get(position)?, count, &params, position);
        let field = ken_kernel::env::ConstructorDecl {
            args: vec![subst_levels(&field, &host.level_params, level_args)],
            ..constructor.clone()
        };
        let mut shapes = recursive_shapes(globals, &field, guest, guest_params).ok()?;
        Some(shapes.pop()?.shape)
    };
    let shape = shape_in(constructor)?;
    if holds_pair(&shape) {
        if let Some(stored) = stored_constructor(host, constructor, globals, store) {
            return shape_in(&stored);
        }
    }
    Some(shape)
}

/// The evidence for one constructor of a container, for each parameter that
/// holds children. It has a deferred result in place of each child, and the
/// rest of the container's evidence is deferred too. `None` where a declaration
/// is not as the kernel makes it.
#[allow(clippy::too_many_arguments)]
fn evidence_of(
    cx: &ElimCx<'_>,
    shape: &RecursiveShape,
    former: GlobalId,
    level_args: &[Level],
    arguments: &[ken_kernel::inductive::RecursiveFormerArgument],
    host: &ken_kernel::env::InductiveDecl,
    ordinal: usize,
    source_args: &[EvalVal],
    sort: AllSupportSort,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Option<EvalVal> {
    let constructor = &host.constructors[ordinal];
    let source_fields = &source_args[host.params.len().min(source_args.len())..];
    let mut whole: Option<Rc<RecursiveShape>> = None;
    let mut components = Vec::new();
    for (parameter, argument) in arguments.iter().enumerate() {
        let Some(argument_shape) = argument.shape.as_deref() else {
            continue;
        };
        let support = globals.all_support(former, parameter, sort)?;
        let support_decl = globals.inductive(support)?;
        let support_ctor = support_decl.constructors.get(ordinal)?;
        let host_recursive = stored_shapes(host, constructor, former, globals, store)?;
        let positions = all_support_evidence_positions(globals, support, ordinal).ok()?;
        let mut support_args = vec![EvalVal::Neutral; support_decl.params.len()];
        support_args.extend(source_fields.iter().cloned());
        let mut argument_rc: Option<Rc<RecursiveShape>> = None;
        for position in positions {
            let field = source_fields.get(position)?;
            let recursive = host_recursive
                .iter()
                .find(|recursive| recursive.position == position);
            let evidence_shape = match recursive {
                Some(recursive) if matches!(&recursive.shape, RecursiveShape::Direct { .. }) => {
                    whole.get_or_insert_with(|| Rc::new(shape.clone())).clone()
                }
                Some(recursive) => Rc::new(with_leaf(&recursive.shape, shape)?),
                // The parameter itself, as in a plain list's cell.
                None if constructor.args[position]
                    == Term::Var(position + host.params.len() - 1 - parameter) =>
                {
                    argument_rc
                        .get_or_insert_with(|| Rc::new(argument_shape.clone()))
                        .clone()
                }
                None => Rc::new(guest_shape(
                    globals,
                    host,
                    constructor,
                    position,
                    level_args,
                    arguments,
                    cx.fam,
                    store,
                )?),
            };
            support_args.push(deferred(cx, evidence_shape, field.clone(), Some(sort)));
        }
        components.push(make_ctor(support_ctor.id, support_args, store));
    }
    components
        .into_iter()
        .rev()
        .reduce(|tail, head| make_pair(head, tail, store))
}

/// Deliver `value` to `kont`.
fn resume<'a>(
    kont: Kont<'a>,
    value: EvalVal,
    stack: &mut Vec<Kont<'a>>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Ctl<'a> {
    match kont {
        Kont::AppArg(env, arg) => {
            stack.push(Kont::AppCall(value));
            Ctl::Eval(env, arg)
        }
        Kont::AppCall(fun) => Ctl::Apply(fun, value),
        Kont::ApplyEach(mut args) => match args.next() {
            Some(arg) => {
                if args.len() > 0 {
                    stack.push(Kont::ApplyEach(args));
                }
                Ctl::Apply(value, arg)
            }
            None => Ctl::Return(value),
        },
        Kont::ApplyTo(arg) => Ctl::Apply(value, arg),
        Kont::PiCod(env, node) => Ctl::Return(EvalVal::PiTy {
            dom: Rc::new(value),
            cod: Rc::new(select(node.get(), Step::BinderCod).clone()),
            env,
        }),
        Kont::SigmaCod(env, node) => Ctl::Return(EvalVal::SigmaTy {
            dom: Rc::new(value),
            cod: Rc::new(select(node.get(), Step::BinderCod).clone()),
            env,
        }),
        Kont::PairSnd(env, snd) => {
            stack.push(Kont::PairMake(value));
            Ctl::Eval(env, snd)
        }
        Kont::PairMake(fst) => {
            if matches!(fst, EvalVal::Unknown) || matches!(value, EvalVal::Unknown) {
                return Ctl::Return(EvalVal::Unknown);
            }
            Ctl::Return(make_pair(fst, value, store))
        }
        Kont::Project(path) => Ctl::Return(project_value(value, &path)),
        Kont::Keep(id, path) => {
            keep_value(id, path, &value, globals, store);
            Ctl::Return(value)
        }
        Kont::Then(next) => *next,
        Kont::Beside(half) => {
            let PairHalf { env, term, keep } = *half;
            stack.push(Kont::Replace(value));
            if let Some((id, path)) = keep {
                stack.push(Kont::Keep(id, path));
            }
            Ctl::Eval(env, term)
        }
        Kont::LetBody(env, body) => Ctl::Eval(extend(&env, value), body),
        Kont::Elim(cx) => Ctl::Elim(cx, value),
        Kont::Lift(cx, IhLift { shape, sort }) => Ctl::Lift(cx, shape, value, sort),
        Kont::Refl => Ctl::Return(EvalVal::ReflVal {
            ty: Rc::new(value.clone()),
            val: Rc::new(value),
        }),
        Kont::Type(outside) => {
            store.in_type = outside;
            // No program step reads a type, so one without a value is only
            // stuck.
            Ctl::Return(match value {
                EvalVal::Unknown => EvalVal::Neutral,
                value => value,
            })
        }
        Kont::Cast(env, node, mut done, outside) => {
            done.push(value);
            // The first two operands are types.
            if done.len() == 2 {
                store.in_type = outside;
            }
            if done.len() < 4 {
                let index = done.len();
                let next = node.sub(Step::Operand(index as u8));
                stack.push(Kont::Cast(env.clone(), node, done, outside));
                return Ctl::Eval(env, next);
            }
            let tv = done.pop().expect("four operands");
            let ev = done.pop().expect("four operands");
            let bv = done.pop().expect("four operands");
            let av = done.pop().expect("four operands");
            let Term::Cast(a, b, ..) = node.get() else {
                unreachable!()
            };
            if [&av, &bv, &ev, &tv]
                .iter()
                .any(|v| matches!(v, EvalVal::Unknown))
            {
                return Ctl::Return(EvalVal::Unknown);
            }
            if a == b || types_equal(&av, &bv, globals, store) {
                return Ctl::Return(tv);
            }
            if is_stuck(&av) || is_stuck(&bv) {
                let written = |i| WrittenType(node.sub(Step::Operand(i)), env.clone());
                if stuck_types_equal(written(0), written(1), globals, store) {
                    return Ctl::Return(tv);
                }
            }
            if let Some((env, term)) = cast_push_sigma(&av, &bv, &ev, &tv, store) {
                return Ctl::Eval(Rc::new(env), TermRef::owned(Rc::new(term)));
            }
            Ctl::Return(cast_between_unequal(av, bv, ev, tv, globals, store))
        }
        Kont::Eq(env, node, mut done) => {
            done.push(value);
            if done.len() < 3 {
                let index = done.len();
                let next = node.sub(Step::Operand(index as u8));
                stack.push(Kont::Eq(env.clone(), node, done));
                return Ctl::Eval(env, next);
            }
            let rv = done.pop().expect("three operands");
            let lv = done.pop().expect("three operands");
            let av = done.pop().expect("three operands");
            Ctl::Return(eq_reduce(av, lv, rv, globals, store))
        }
        Kont::QuotRelation(env, relation) => {
            stack.push(Kont::QuotMake(value));
            Ctl::Eval(env, relation)
        }
        // As for a codomain: two relations are compared by their variables.
        Kont::QuotMake(carrier) => {
            let mut relation = value;
            if let EvalVal::Closure { body, captured, .. } = &mut relation {
                let mentions = |index| term_var_free(body, index + 1);
                let waiting = unanswered(captured, store.in_type, mentions);
                if !waiting.is_empty() {
                    stack.push(Kont::QuotMake(carrier));
                    return read_first(waiting, Ctl::Return(relation), stack);
                }
                *captured = with_answers(captured.clone(), store.in_type);
            }
            Ctl::Return(EvalVal::QuotTy {
                carrier: Rc::new(carrier),
                relation: Rc::new(relation),
            })
        }
        Kont::QuotElim(env, method) => {
            if matches!(value, EvalVal::Unknown) {
                return Ctl::Return(EvalVal::Unknown);
            }
            match ctor_view(&value, store.checked_nat_ids()) {
                Some((id, args)) if id == GlobalId(QUOT_CLASS_TYPE_ID) => {
                    // QuotClass constructor: apply f to the representative,
                    // args[0]. The method is evaluated either way.
                    match args.first() {
                        Some(rep) => stack.push(Kont::ApplyTo(rep.clone())),
                        None => stack.push(Kont::Replace(EvalVal::Neutral)),
                    }
                    Ctl::Eval(env, method)
                }
                _ => Ctl::Return(EvalVal::Neutral),
            }
        }
        Kont::Replace(replacement) => Ctl::Return(replacement),
        Kont::QuotClass => {
            // Represent [a] as a 1-arg constructor with a synthetic type_id.
            // Uses QUOT_CLASS_TYPE_ID (u32::MAX - 1) which is disjoint from both
            // real GlobalIds and PAIR_TYPE_ID (u32::MAX).
            Ctl::Return(make_ctor(GlobalId(QUOT_CLASS_TYPE_ID), vec![value], store))
        }
        Kont::Spine(rest) => spine_step(rest, value, stack),
        Kont::Settle(result) => {
            result.settle(value.clone(), store.in_type);
            Ctl::Return(value)
        }
        Kont::ReadSecond(second) => {
            stack.push(Kont::LiftSigmaPair(value));
            Ctl::Read(second, Vec::new())
        }
        Kont::LiftSigma(pending) => {
            let (cx, sort, shape, second) = *pending;
            stack.push(Kont::LiftSigmaPair(value));
            Ctl::Lift(cx, shape, second, sort)
        }
        Kont::LiftSigmaPair(first) => Ctl::Return(make_pair(first, value, store)),
    }
}
