//! Fields with a function that no run reads. Native code has no value for a function, so a
//! field that holds one is refused where the data is made at run time. But a library often
//! states with such a field what a caller may use, and a program reads only the others:
//!
//! ```text
//! data Run n = MkRun (List Nat) ((p : Nat) → Pf p)
//! len r = match r { MkRun xs _ ↦ size xs }
//! again r = match r { MkRun xs g ↦ MkRun (Cons 1 xs) (λp. g p) }
//! ```
//!
//! What a `match` binds for the field is used only to fill the same field again. So no value
//! of the program depends on it, and it is left out as a proof is: nothing is stored for it
//! and nothing binds it.
//!
//! Every body of the program is at hand, so it is known what reads a field. The step begins
//! with every such field unread and takes away each one that
//!
//! - **a body reads**, outside what is itself left out;
//! - **is filled with a value whose computation can fault.** `ken run` computes it when the
//!   data is made (`42 §2`), so the fault would be gone;
//! - **belongs to data that something without a body here can take apart**: the host, a
//!   primitive, or another object. Its type names the data;
//! - **has the last use of a bound choice between functions.** The binding stays, as the
//!   choice can fault. Normalization keeps such a choice as data if nobody uses its function,
//!   but it is over by now, and native code cannot make a function that the run picks only to
//!   drop it. A call that answers a function it often can. One such binding keeps the field for
//!   the whole program. So a function that the run picks, and that can fault before it is one, is
//!   still refused in data that a recursion makes.
//!
//! It ends when nothing more is taken away.
//!
//! A fold over data in a container, as over the children in `Node (List T)`, takes the
//! evidence of the container apart and not the container itself. The evidence has each field
//! of the container once more, and native code reads both from the same place. So they count
//! as one field here.

use super::*;

/// Each body of a program with its plan.
pub(crate) type Bodies<'t> = BTreeMap<GlobalId, (&'t Term, &'t OmegaErasurePlan)>;

/// What the bodies are compiled with that have an unread field.
pub(crate) struct WithoutUnread {
    pub(crate) plans: BTreeMap<GlobalId, LeftOut>,
    /// The bodies that the root reaches. Only they were asked what they read, so no other
    /// may be compiled with these plans.
    pub(crate) asked: BTreeSet<GlobalId>,
}

pub(crate) fn without_unread_fields(
    env: &GlobalEnv,
    work: &KeptWork,
    root: GlobalId,
    bodies: &Bodies,
) -> WithoutUnread {
    let (mut fields, asked) = UnreadFields::of(env, work, root, bodies);
    let read = fields.read.len();
    let plans = asked
        .iter()
        .filter_map(|id| {
            let (body, plan) = bodies.get(id)?;
            Some((*id, fields.left_out(body, plan)?))
        })
        .collect();
    debug_assert_eq!(fields.read.len(), read, "what is read was settled before");
    WithoutUnread { plans, asked }
}

pub(crate) struct LeftOut {
    pub(crate) plan: OmegaErasurePlan,
    /// The first node of each value that is left out, and the one after it.
    values: Vec<(u32, u32)>,
}

impl LeftOut {
    /// Whether `node` stands in a value that is left out.
    pub(crate) fn holds(&self, node: u32) -> bool {
        self.values
            .iter()
            .any(|(from, to)| (*from..*to).contains(&node))
    }
}

/// What is known of the fields while the bodies are walked.
struct UnreadFields<'a> {
    env: &'a GlobalEnv,
    work: &'a KeptWork,
    /// The families that are named, at any depth, in the type of the root or of something
    /// that is called and has no body here.
    outside: BTreeSet<GlobalId>,
    /// The fields of functions that are read.
    read: BTreeSet<(GlobalId, usize)>,
    candidates: RefCell<BTreeMap<(GlobalId, usize), bool>>,
}

#[derive(Clone, Copy)]
enum Binder {
    Field(GlobalId, usize),
    /// A recursive result, which is computed where it is read.
    Result,
    /// The evidence of a field. It holds the recursive results for what stands in the field.
    Evidence(GlobalId, usize),
    /// What a `let` binds, if it is a choice between functions: its place in [`Walk::bound`].
    Choice(usize),
    Other,
}

/// A bound choice between values with a function in them.
#[derive(Default)]
struct Bound {
    /// Whether something uses it that is not left out.
    used: bool,
    /// The fields that are filled with it and left out.
    fills: Vec<(GlobalId, usize)>,
}

struct Walk<'w, 'a> {
    fields: &'w mut UnreadFields<'a>,
    plan: &'w OmegaErasurePlan,
    next: u32,
    binders: Vec<Binder>,
    /// The types of `binders`.
    types: Context,
    bound: Vec<Bound>,
    /// The definitions that are called.
    called: BTreeSet<GlobalId>,
    /// What is left out of the plan's body, with the node after it, and the binders.
    dropped: Vec<(u32, u32)>,
    unbound: Vec<u32>,
}

impl<'a> UnreadFields<'a> {
    /// What is read, and the bodies that the root reaches.
    fn of(
        env: &'a GlobalEnv,
        work: &'a KeptWork,
        root: GlobalId,
        bodies: &Bodies,
    ) -> (Self, BTreeSet<GlobalId>) {
        let mut fields = Self {
            env,
            work,
            outside: BTreeSet::new(),
            read: BTreeSet::new(),
            candidates: RefCell::default(),
        };
        fields.see_from_outside(work.host_tree.into_iter().chain([root]));
        loop {
            let before = (fields.read.len(), fields.outside.len());
            let mut seen = BTreeSet::from([root]);
            let mut open = vec![root];
            while let Some(id) = open.pop() {
                let Some((body, plan)) = bodies.get(&id) else {
                    fields.see_from_outside([id]);
                    continue;
                };
                let called = fields.walk(body, plan).called;
                open.extend(called.into_iter().filter(|id| seen.insert(*id)));
            }
            if (fields.read.len(), fields.outside.len()) == before {
                return (fields, seen);
            }
        }
    }

    /// Adds the families that the types of `definitions` name, and those named in them.
    fn see_from_outside(&mut self, definitions: impl IntoIterator<Item = GlobalId>) {
        let mut open = Vec::new();
        for id in definitions {
            match self.env.lookup(id) {
                Some(
                    Decl::Transparent { ty, .. }
                    | Decl::Opaque { ty, .. }
                    | Decl::Primitive { ty, .. },
                ) => named_in(ty, &mut open),
                Some(Decl::Inductive(_)) => open.push(id),
                None => {}
            }
        }
        while let Some(id) = open.pop() {
            if !self.outside.insert(id) {
                continue;
            }
            if let Some(family) = self.env.inductive(id) {
                family
                    .constructors
                    .iter()
                    .for_each(|c| named_in(&c.type_, &mut open));
            } else if let Some(Decl::Transparent { ty, body, .. }) = self.env.lookup(id) {
                named_in(ty, &mut open);
                named_in(body, &mut open);
            }
        }
    }

    fn walk<'w>(&'w mut self, body: &Term, plan: &'w OmegaErasurePlan) -> Walk<'w, 'a> {
        let mut walk = Walk {
            fields: self,
            plan,
            next: 0,
            binders: Vec::new(),
            types: Context::new(),
            bound: Vec::new(),
            called: BTreeSet::new(),
            dropped: Vec::new(),
            unbound: Vec::new(),
        };
        walk.visit(body);
        walk
    }

    /// `plan` of `body` without the fields, or `None` if it has none of them.
    fn left_out(&mut self, body: &Term, plan: &OmegaErasurePlan) -> Option<LeftOut> {
        let walk = self.walk(body, plan);
        let (dropped, unbound) = (walk.dropped, walk.unbound);
        if dropped.is_empty() && unbound.is_empty() {
            return None;
        }
        let mut plan = plan.clone();
        for &(from, to) in &dropped {
            for ids in [
                &mut plan.erased_subterms,
                &mut plan.erased_binders,
                &mut plan.collapsed_sigmas,
            ] {
                ids.retain(|id| !(from..to).contains(id));
            }
            plan.erased_subterms.insert(from);
        }
        plan.erased_binders.extend(unbound);
        Some(LeftOut {
            plan,
            values: dropped,
        })
    }

    /// Whether field `at` of `constructor` is left out as far as is known.
    fn is_unread(&self, constructor: GlobalId, at: usize) -> bool {
        let family = self
            .env
            .constructor(constructor)
            .map(|(family, _)| family.id);
        !self.read.contains(&(constructor, at))
            && !family.is_some_and(|family| self.outside.contains(&family))
            && self.holds_function(constructor, at)
    }

    /// What an arm of a match binds for the arguments of constructor `k` of `family`.
    fn arguments(&self, family: &InductiveDecl, k: usize) -> Vec<Binder> {
        let declared = &family.constructors[k];
        let host = self.env.all_support_origin(family.id);
        let Some((host, ..)) = host else {
            let field = |at| Binder::Field(declared.id, at);
            return (0..declared.args.len()).map(field).collect();
        };
        // The fields of the container, and then the evidence of some of them.
        let host = self.env.inductive(host).expect("evidence has a container");
        let host = &host.constructors[k];
        let evidence = all_support_evidence_positions(self.env, family.id, k)
            .expect("evidence is aligned with its container");
        let fields = (0..host.args.len()).map(|at| Binder::Field(host.id, at));
        let evidence = evidence.into_iter().map(|at| Binder::Evidence(host.id, at));
        let found: Vec<_> = fields.chain(evidence).collect();
        debug_assert_eq!(found.len(), declared.args.len());
        found
    }

    fn holds_function(&self, constructor: GlobalId, at: usize) -> bool {
        if let Some(known) = self.candidates.borrow().get(&(constructor, at)) {
            return *known;
        }
        let holds = self
            .env
            .constructor(constructor)
            .is_some_and(|(family, k)| {
                let declared = &family.constructors[k];
                let recursive =
                    recursive_shapes(self.env, declared, family.id, family.params.len());
                if !recursive.is_ok_and(|shapes| shapes.iter().all(|shape| shape.position != at)) {
                    return false;
                }
                let Some(field) = declared.args.get(at) else {
                    return false;
                };
                let mut ctx = Context::from_types(family.params.iter().cloned());
                declared.args[..at]
                    .iter()
                    .for_each(|ty| ctx.push(ty.clone()));
                matches!(whnf(self.env, &ctx, field), Term::Pi(..))
                    && matches!(is_omega_classified(self.env, &ctx, field), Ok(false))
            });
        self.candidates
            .borrow_mut()
            .insert((constructor, at), holds);
        holds
    }
}

fn named_in(t: &Term, found: &mut Vec<GlobalId>) {
    if let Term::Const { id, .. } | Term::IndFormer { id, .. } = t {
        found.push(*id);
    }
    t.children()
        .into_iter()
        .for_each(|child| named_in(child, found));
}

/// Whether the run picks the value of `t`, or a part of it, with a match that is written there.
fn is_choice(t: &Term) -> bool {
    match t {
        Term::Elim { .. } | Term::QuotElim { .. } => true,
        Term::Let { body, .. } => is_choice(body),
        Term::Pair(a, b) => is_choice(a) || is_choice(b),
        Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => is_choice(x),
        Term::App(f, a) => {
            is_choice(f) || matches!(application_head(f), Term::Constructor { .. }) && is_choice(a)
        }
        Term::Var(_)
        | Term::Const { .. }
        | Term::Constructor { .. }
        | Term::Lam(..)
        | Term::IntLit(_)
        | Term::Type(_)
        | Term::Omega(_)
        | Term::IndFormer { .. }
        | Term::Pi(..)
        | Term::Sigma(..)
        | Term::Eq(..)
        | Term::Quot(..)
        | Term::Trunc(_)
        | Term::Refl(_)
        | Term::Absurd(..) => false,
    }
}

impl Walk<'_, '_> {
    fn skip(&mut self, t: &Term) {
        self.next += 1;
        t.children().into_iter().for_each(|child| self.skip(child));
    }

    fn read(&mut self, binder: Binder) {
        match binder {
            Binder::Field(constructor, at) | Binder::Evidence(constructor, at) => {
                self.fields.read.insert((constructor, at));
            }
            Binder::Choice(at) => self.bound[at].used = true,
            Binder::Result | Binder::Other => {}
        }
    }

    fn under(&mut self, binder: Binder, ty: &Term, t: &Term) {
        self.binders.push(binder);
        self.types.push(ty.clone());
        self.visit(t);
        self.binders.pop();
        self.types.pop();
    }

    /// What is bound for variable `i`.
    fn binder(&self, i: usize) -> Option<Binder> {
        let at = self.binders.len().checked_sub(i + 1)?;
        Some(self.binders[at])
    }

    /// Whether native code cannot keep a value of `ty` for itself: a function or a host
    /// computation is in it, and not as a field of data.
    fn holds_function(&self, types: &Context, ty: &Term) -> bool {
        let env = self.fields.env;
        if is_omega_classified(env, types, ty).unwrap_or(false) {
            return false;
        }
        let (head, args) = peel_app(&whnf(env, types, ty));
        match head {
            Term::Pi(..) => true,
            Term::Sigma(first, second) => {
                let mut inner = types.clone();
                inner.push((*first).clone());
                self.holds_function(types, &first) || self.holds_function(&inner, &second)
            }
            Term::IndFormer { id, .. } => {
                let given = |family| {
                    type_arguments(family, &args).any(|arg| self.holds_function(types, arg))
                };
                Some(id) == self.fields.work.host_tree || env.inductive(id).is_some_and(given)
            }
            _ => false,
        }
    }

    fn visit(&mut self, t: &Term) {
        if self.plan.erased_subterms.contains(&self.next) {
            return self.skip(t);
        }
        match t {
            Term::Var(i) => {
                self.next += 1;
                if let Some(binder) = self.binder(*i) {
                    self.read(binder);
                }
            }
            Term::Const { id, .. } => {
                self.next += 1;
                self.called.insert(*id);
            }
            Term::Constructor { id, .. } => {
                self.next += 1;
                self.fill(*id, &[]);
            }
            Term::App(..) => self.application(t),
            Term::Lam(domain, body) => {
                self.next += 1;
                self.skip(domain);
                self.under(Binder::Other, domain, body);
            }
            Term::Let { ty, val, body } => {
                self.next += 1;
                self.skip(ty);
                self.visit(val);
                if !is_choice(val) || !self.holds_function(&self.types, ty) {
                    return self.under(Binder::Other, ty, body);
                }
                let at = self.bound.len();
                self.bound.push(Bound::default());
                self.under(Binder::Choice(at), ty, body);
                let Bound { used, fills } = std::mem::take(&mut self.bound[at]);
                if !used {
                    self.fields.read.extend(fills);
                }
            }
            Term::Pair(a, b) => {
                self.next += 1;
                self.visit(a);
                self.visit(b);
            }
            Term::Ascript(x, ty) => {
                self.next += 1;
                self.visit(x);
                self.skip(ty);
            }
            Term::Cast(a, b, equal, x) => {
                self.next += 1;
                [a, b, equal].into_iter().for_each(|t| self.skip(t));
                self.visit(x);
            }
            Term::J(motive, x, equal) => {
                self.next += 1;
                self.skip(motive);
                self.visit(x);
                self.skip(equal);
            }
            Term::Proj1(x) | Term::Proj2(x) | Term::QuotClass(x) | Term::TruncProj(x) => {
                self.next += 1;
                self.visit(x);
            }
            Term::QuotElim {
                motive,
                method,
                respect,
                scrut,
            } => {
                self.next += 1;
                self.skip(motive);
                self.visit(method);
                self.skip(respect);
                self.visit(scrut);
            }
            Term::Elim { .. } => self.elim(t, &[]),
            Term::Type(_)
            | Term::Omega(_)
            | Term::IntLit(_)
            | Term::IndFormer { .. }
            | Term::Pi(..)
            | Term::Sigma(..)
            | Term::Eq(..)
            | Term::Quot(..)
            | Term::Trunc(_)
            | Term::Refl(_)
            | Term::Absurd(..) => self.skip(t),
        }
    }

    /// A `match`. Each of its arms is a function of its own binders and then of those that
    /// are `waiting`: the arm in which it stands does not bind them itself.
    fn elim(&mut self, t: &Term, waiting: &[Binder]) {
        let Term::Elim {
            fam,
            params,
            motive,
            methods,
            indices,
            scrut,
            ..
        } = t
        else {
            unreachable!("only a match is handed here")
        };
        if self.plan.erased_subterms.contains(&self.next) {
            return self.skip(t);
        }
        self.next += 1;
        params.iter().for_each(|t| self.skip(t));
        self.skip(motive);
        let env = self.fields.env;
        let binders = method_binders(env, *fam);
        let family = env.inductive(*fam).expect("a match is on a family");
        for (k, method) in methods.iter().enumerate() {
            let own = self
                .fields
                .arguments(family, k)
                .into_iter()
                .chain((0..binders[k].1).map(|_| Binder::Result))
                .chain(waiting.iter().copied())
                .collect();
            self.arm(own, method);
        }
        indices.iter().for_each(|t| self.skip(t));
        self.visit(scrut);
    }

    /// An arm, which gets a value for each of `expected`.
    fn arm(&mut self, expected: Vec<Binder>, arm: &Term) {
        let (before, mut rest) = (self.binders.len(), arm);
        let mut expected = expected.into_iter().peekable();
        while let (Term::Lam(domain, body), Some(binder)) = (rest, expected.peek().copied()) {
            expected.next();
            if let Binder::Field(constructor, at) = binder {
                if self.fields.is_unread(constructor, at) {
                    self.unbound.push(self.next);
                }
            }
            self.binders.push(binder);
            self.types.push((**domain).clone());
            self.next += 1;
            self.skip(domain);
            rest = body;
        }
        let waiting: Vec<Binder> = expected.collect();
        if matches!(rest, Term::Elim { .. }) {
            self.elim(rest, &waiting);
        } else {
            // Nothing that is written here binds them.
            waiting.into_iter().for_each(|binder| self.read(binder));
            self.visit(rest);
        }
        self.binders.truncate(before);
        self.types.truncate(before);
    }

    fn application(&mut self, t: &Term) {
        let (mut head, mut args) = (t, Vec::new());
        while let Term::App(f, a) = head {
            if self.plan.erased_subterms.contains(&self.next) {
                break;
            }
            self.next += 1;
            args.push(a.as_ref());
            head = f;
        }
        args.reverse();
        if let Term::IndFormer { .. } = head {
            self.skip(head);
            return args.into_iter().for_each(|a| self.skip(a));
        }
        if let Term::Constructor { id, .. } = head {
            self.next += 1;
            return self.fill(*id, &args);
        }
        self.visit(head);
        args.into_iter().for_each(|a| self.visit(a));
    }

    /// A constructor with `args`, the parameters of its family among them.
    fn fill(&mut self, constructor: GlobalId, args: &[&Term]) {
        let env = self.fields.env;
        let Some((family, k)) = env.constructor(constructor) else {
            return args.iter().for_each(|a| self.visit(a));
        };
        let parameters = family.params.len();
        let fields = self.fields.arguments(family, k);
        for (at, arg) in args.iter().enumerate() {
            let Some(at) = at.checked_sub(parameters) else {
                self.skip(arg);
                continue;
            };
            if let Some(&Binder::Field(constructor, at)) = fields.get(at) {
                if self.fields.is_unread(constructor, at)
                    && !self.plan.erased_subterms.contains(&self.next)
                {
                    if self.can_fault(arg) {
                        self.fields.read.insert((constructor, at));
                    } else {
                        let mut variables = BTreeSet::new();
                        runtime_variables(arg, 0, &mut variables);
                        for i in variables {
                            if let Some(Binder::Choice(bound)) = self.binder(i) {
                                self.bound[bound].fills.push((constructor, at));
                            }
                        }
                        let from = self.next;
                        self.skip(arg);
                        self.dropped.push((from, self.next));
                        continue;
                    }
                }
            }
            self.visit(arg);
        }
        // One that is not written here is not known.
        let given = args.len().saturating_sub(parameters);
        fields
            .into_iter()
            .skip(given)
            .for_each(|field| self.read(field));
    }

    /// Whether computing `t` to a value can fault.
    fn can_fault(&self, t: &Term) -> bool {
        let faults = &self.fields.work.faults;
        if faults.partial.is_empty() {
            return false;
        }
        faults.evaluation_reaches(self.fields.env, self.binders.len(), t) || self.reads_result(t)
    }

    /// Whether computing `t` reads a recursive result.
    fn reads_result(&self, t: &Term) -> bool {
        fn free(t: &Term, under: usize, found: &mut BTreeSet<usize>) {
            if !matches!(t, Term::Lam(..)) {
                runtime_variables(t, under, found);
            }
        }
        let mut found = BTreeSet::new();
        free(t, 0, &mut found);
        found
            .into_iter()
            .any(|i| matches!(self.binder(i), Some(Binder::Result | Binder::Evidence(..))))
    }
}

#[cfg(test)]
mod tests {
    use super::super::harmless_parameters::tests::faults_of;
    use super::*;

    const HOLD: &str = "data Hold = MkHold Int (Int → Int)
fn divides (x : Int) : Int = div_int 10 x
";

    /// Whether the function in `Hold` is left out of the program `source`, which has the
    /// definitions `names`. The first is its root.
    fn is_left_out(source: &str, names: &[&str]) -> bool {
        let source = format!("{HOLD}{source}");
        let (elaborated, faults) = faults_of(&source, names);
        let env = &elaborated.env;
        let work = KeptWork {
            faults,
            host_tree: Some(elaborated.prelude_env.itree_id),
            ..KeptWork::default()
        };
        let checked: Vec<_> = names
            .iter()
            .map(|name| {
                let id = elaborated.globals[*name];
                let Some(Decl::Transparent { ty, body, .. }) = env.lookup(id) else {
                    panic!("{name} has a body");
                };
                let plan = omega_erasure_plan(env, body, ty).expect("a plan");
                (id, body, plan)
            })
            .collect();
        let bodies = checked
            .iter()
            .map(|(id, body, plan)| (*id, (*body, plan)))
            .collect();
        let without = without_unread_fields(env, &work, checked[0].0, &bodies);
        !without.plans.is_empty()
    }

    /// `make` fills the function with `fill`, and `run` reads only the number.
    fn made_with(fill: &str) -> bool {
        is_left_out(
            &format!(
                "fn make (n : Nat) (x : Int) : Hold =
  match n {{ Zero ↦ MkHold x ({fill}); Suc m ↦ make m x }}
fn run (n : Nat) (x : Int) : Int = match make n x {{ MkHold a _ ↦ add_int (divides a) a }}"
            ),
            &["run", "make", "divides"],
        )
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` §2; Architect evt_5zcv50hmr9yeh. Promise
    /// class: durable invariant. MEASURED: whether the field is left out if it is filled with
    /// work that faults, with a function that does when it is called, and with one that never
    /// does. CLAIMED: no fault is left out with a field. THE GAP: the bodies are not normalized
    /// here. In the programs that are known, normalization has put such work in front of the
    /// data.
    #[test]
    fn a_field_filled_by_work_that_can_fault_stays() {
        assert!(made_with("λb. add_int b x"));
        assert!(made_with("λb. divides b"));
        assert!(!made_with("let q : Int = divides x in λb. add_int q b"));
    }

    /// SOURCE: `spec/40-runtime/47-erasure-runtime-ir.md` §1. Promise class: durable
    /// invariant. MEASURED: whether the function in `Hold` is left out if a body calls it,
    /// hands it on, puts it into other data whose function is called, or only fills `Hold`
    /// with it again. CLAIMED: a function that a run reads is never left out. THE GAP: these
    /// forms of a read. A native build can't show the difference: it refuses the call of a
    /// stored function with the same words as that of one that is missing.
    #[test]
    fn a_field_that_a_body_reads_stays() {
        let make = "data Other = MkOther (Int → Int)
fn make (n : Nat) (x : Int) : Hold = match n { Zero ↦ MkHold x (λb. b); Suc m ↦ make m x }
fn calls (n : Nat) (f : Int → Int) (x : Int) : Int = match n { Zero ↦ f x; Suc m ↦ calls m f x }
fn called (o : Other) : Int = match o { MkOther f ↦ f 1 }
fn number (h : Hold) : Int = match h { MkHold a _ ↦ a }
fn other (n : Nat) (h : Hold) : Other =
  match n { Zero ↦ match h { MkHold _ f ↦ MkOther f }; Suc m ↦ other m h }
fn again (n : Nat) (h : Hold) : Hold =
  match n { Zero ↦ h; Suc m ↦ match again m h { MkHold a f ↦ MkHold a (λb. f b) } }
";
        for (answer, left_out) in [
            ("match make n x { MkHold a f ↦ f a }", false),
            ("match make n x { MkHold a f ↦ calls n f a }", false),
            ("called (other n (make n x))", false),
            ("number (again n (make n x))", true),
        ] {
            let source = format!("{make}fn run (n : Nat) (x : Int) : Int = {answer}");
            let names = ["run", "make", "calls", "called", "number", "other", "again"];
            assert_eq!(is_left_out(&source, &names), left_out, "{answer}");
        }
    }

    /// SOURCE: `spec/40-runtime/47-erasure-runtime-ir.md` §1, `spec/10-kernel/14-inductive.md`
    /// §3.2. Promise class: durable invariant. MEASURED: whether the function in a container
    /// is left out if a fold over the data in the container calls it, and if it does not.
    /// CLAIMED: a read through the evidence of a container is a read of the container's field.
    /// THE GAP: one container.
    #[test]
    fn a_field_of_a_container_that_a_fold_reads_stays() {
        let tree = "data Bag a = Empty (Int → Int) | Put a (Bag a)
data T = Leaf Int | Node (Bag T)
fn make (n : Nat) (x : Int) : T =
  match n { Zero ↦ Leaf x; Suc m ↦ Node (Put T (make m x) (Empty T (λb. b))) }
fn run (n : Nat) (x : Int) : Int = sum (make n x)
";
        for (empty, left_out) in [("f 4", false), ("4", true)] {
            let sum = format!(
                "fn sum (t : T) : Int = match t {{ Leaf k ↦ k; Node c ↦ match c {{ Empty f ↦ {empty};
  Put p more ↦ add_int (recursive result for p) (recursive result for more) }} }}
"
            );
            let (data, rest) = tree.split_at(tree.find("fn make").unwrap());
            let source = format!("{data}{sum}{rest}");
            let names = ["run", "make", "sum"];
            assert_eq!(is_left_out(&source, &names), left_out, "{empty}");
        }
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` §2, `spec/40-runtime/47-erasure-runtime-ir.md`
    /// §1. Promise class: durable invariant. MEASURED: whether the function is left out if a
    /// choice is bound in front of the data, alone, in a pair or in an option, and used there
    /// only; if it has one use more; and if a call or a number is bound. CLAIMED: no bound
    /// choice between functions loses its last use, and nothing else is kept for that. THE GAP:
    /// `a_bound_choice_that_only_the_field_uses` in `rt_native_field_that_no_run_reads` shows
    /// with native programs what it is for.
    #[test]
    fn a_field_with_the_last_use_of_a_bound_choice_stays() {
        let call = "fn call (x : Int) : Int → Int = let q : Int = divides x in λb. add_int q b\n";
        let pick = "match leq_int x 0 { True ↦ call x; False ↦ λb. b }";
        for (bound, left_out) in [
            (format!("let g : Int → Int = {pick} in MkHold x g"), false),
            (
                format!("let g : Int → Int = {pick} in MkHold (g 1) g"),
                true,
            ),
            (
                format!("let p : (_ : Int → Int) × Int = ({pick}, 1) in MkHold x (λb. (p.1) b)"),
                false,
            ),
            (
                format!(
                    "let o : Option (Int → Int) = Some (Int → Int) ({pick}) in
  MkHold x (λb. match o {{ None ↦ b; Some f ↦ f b }})"
                ),
                false,
            ),
            ("let g : Int → Int = call x in MkHold x g".into(), true),
            (
                "let q : Int = divides x in MkHold x (λb. add_int q b)".into(),
                true,
            ),
        ] {
            let source =
                format!("{call}fn run (x : Int) : Int = match ({bound}) {{ MkHold a _ ↦ a }}");
            let names = ["run", "call", "divides"];
            assert_eq!(is_left_out(&source, &names), left_out, "{bound}");
        }
    }

    /// SOURCE: `spec/10-kernel/14-inductive.md` §3.1, `spec/40-runtime/47-erasure-runtime-ir.md`
    /// §1. Promise class: durable invariant. MEASURED: whether a function field that nobody reads
    /// is left out if the function answers a number, and if it answers the data itself. CLAIMED:
    /// a recursive field is never left out, since a fold has its result without naming the field.
    /// THE GAP: no program can write such a result today.
    #[test]
    fn a_function_that_answers_the_data_itself_stays() {
        for (answer, fill, left_out) in [("Int", "b", true), ("T", "Leaf b", false)] {
            let source = format!(
                "data T = Leaf Int | Node Int (Int → {answer})
fn make (n : Nat) (x : Int) : T =
  match n {{ Zero ↦ Leaf x; Suc m ↦ Node x (λb. {fill}) }}
fn sum (t : T) : Int = match t {{ Leaf k ↦ k; Node k _ ↦ k }}
fn run (n : Nat) (x : Int) : Int = sum (make n x)"
            );
            let names = ["run", "make", "sum"];
            assert_eq!(is_left_out(&source, &names), left_out, "{answer}");
        }
    }

    /// SOURCE: Architect evt_5zcv50hmr9yeh, `spec/40-runtime/47-erasure-runtime-ir.md` §1.
    /// Promise class: durable invariant. MEASURED: whether the field is left out if the type
    /// of the root names the data, itself or inside other data, and if a function that has no
    /// body here gets it. CLAIMED: nobody outside sees data without the field. THE GAP: a
    /// library refuses to export such a type, so no program is known that gets here.
    #[test]
    fn a_field_of_data_that_is_seen_outside_stays() {
        let make = "fn make (n : Nat) (x : Int) : Hold =
  match n { Zero ↦ MkHold x (λb. b); Suc m ↦ make m x }
fn number (h : Hold) : Int = match h { MkHold a _ ↦ a }
";
        for (root, left_out) in [
            ("Int = number (make n x)", true),
            ("Hold = make n x", false),
            ("Option Hold = Some Hold (make n x)", false),
        ] {
            let source = format!("{make}fn run (n : Nat) (x : Int) : {root}");
            let names = ["run", "make", "number"];
            assert_eq!(is_left_out(&source, &names), left_out, "{root}");
        }
        let source = format!("{make}fn run (n : Nat) (x : Int) : Int = number (make n x)");
        assert!(
            !is_left_out(&source, &["run", "make"]),
            "number is elsewhere"
        );
    }
}
