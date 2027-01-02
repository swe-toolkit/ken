//! Which definitions that do not recur native code still compiles once: functions, which it
//! calls, and constants that are data, which it computes where they are named.

use super::kept_choice::mentions_any;
use super::*;
use ken_kernel::{BarrierEnv, KernelResult};
use std::collections::HashSet;
use std::rc::Rc;

/// A function whose normal form has this many nodes that run is compiled once
/// and called: see [`nodes_written_out`]. A call costs about 70 instructions, a node
/// about 25.
pub(super) const KEPT_FUNCTION_NODES: usize = 64;

/// The same for a procedure, a function that performs. One host operation alone is about
/// 127 nodes, and a procedure with little beside it is worth no call: with 64 here too,
/// `cat`, `cut` and `wc` are at most 2 percent smaller.
const KEPT_PROCEDURE_NODES: usize = 150;

/// A function whose normal form has more nodes than this has grown, unless its
/// source accounts for them: see [`room`].
const GROWN_FUNCTION_NODES: usize = 512;

/// The steps that the measurement of a function may take for each node of its
/// [`room`]. A step is a subterm normalized, in a type too. A function with an
/// open call (`Uses::open`) may be kept with more nodes than its room.
const STEPS_PER_NODE: usize = 3;
const STEPS_PER_NODE_OPEN: usize = 8;

/// The nodes that the measurement of a function may add for each node of its [`room`], by
/// writing functions at each use. Past them the function is measured again with such
/// functions bound, as its body is compiled. That form is not the first choice: it keeps
/// a choice between many functions as data, which counts more nodes than they do. Of 1,316
/// measurements in 399 programs, the one that added the most and still ended with steps
/// left added 7.1 for each node: four functions in a chain, each chosen between two that
/// call the one before twice.
const COPIES_PER_NODE: usize = 16;

/// The most nodes of arguments and of arms that may be looked at to learn what native
/// code needs for one answer. A family may hold others at ever larger arguments, and a
/// type may call itself with them.
const ANSWER_ARGUMENT_NODES: usize = 4096;

/// The definitions beside the recursive ones that native code compiles once, and
/// the view in which the functions among them and `barriers`, the recursive ones, are
/// opaque. `answers` are the primitive types a kept function may answer, `absent` those
/// native code has no value for.
///
/// A constant is kept if its type is data through and through, its normal form is a
/// [finished](is_finished) value, and that is as large as a kept function's. One use is
/// enough: a large value written in place costs its caller more than a declaration of its
/// own. It is not opaque, as a type or a primitive can depend on its value. The normalizer
/// leaves a reference to it, except where a match looks at it (`StrictHead::looked_at`).
///
/// With `procedures`, a function that answers a host computation is kept too, if it is
/// large and would be written out at more than one place. Its call performs, as that of a
/// recursive one does, so it stays only where the action is performed: see
/// `procedures_written_out`.
///
/// A function is not kept if it grows past its [`room`] and each call gives it a
/// constant: that may be what keeps the call small. A call without one is written
/// out whole, so keeping the function costs no more. No measurement goes on
/// without end.
///
/// The body of a kept function may [`need`](Need) to know an argument while it is
/// compiled. A call that gives a constant is then written out if that leaves less
/// (`written_out`).
///
/// A function is measured after every candidate it reaches, in the view where
/// the kept ones among them are opaque. So it counts as large by what is left
/// when their calls are calls, and no kept function is written out again to
/// measure its callers.
///
/// The normal form that is measured names what it uses more than once, as the one that
/// is compiled does. With each name written out it could double with every name.
///
/// `root` is the definition that the program runs, with the body that is compiled for it if
/// that is not the checked one.
pub(crate) fn kept_functions(
    env: &GlobalEnv,
    mut barriers: Vec<GlobalId>,
    reachable: &BTreeSet<GlobalId>,
    (main, body_of_main): (GlobalId, Option<&Term>),
    answers: &[GlobalId],
    absent: &[GlobalId],
    folds: &BTreeSet<GlobalId>,
    host_tree: GlobalId,
    families: ChoiceFamilies,
    procedures: bool,
) -> KernelResult<(KeptFunctions, BarrierEnv)> {
    let bodies: BTreeMap<_, _> = reachable
        .iter()
        .filter_map(|id| match env.lookup(*id)? {
            Decl::Transparent { body, .. } => Some((*id, body)),
            _ => None,
        })
        .map(|(id, body)| (id, body_of_main.filter(|_| id == main).unwrap_or(body)))
        .collect();
    let mut uses = Uses::default();
    for body in bodies.values() {
        uses.add(env, body);
    }
    let places = places_written_out(env, &bodies, main);
    let performs = |id: GlobalId, body: &Term| {
        procedures && places[&id] > 1 && performing_signature(env, id, body, host_tree, absent)
    };
    let mut waiting: BTreeMap<_, _> = bodies
        .iter()
        .filter(|(id, _)| {
            **id != main && !env.is_recursive_transparent(**id) && !uses.as_value.contains(id)
        })
        .filter_map(|(id, body)| {
            let kind = if performs(*id, body) {
                Kind::Procedure
            } else if plain_signature(env, *id, body, answers, absent) {
                Kind::Function
            } else if is_plain_constant(env, *id, absent) {
                Kind::Constant
            } else {
                return None;
            };
            Some((*id, (reached(&bodies, *id), kind)))
        })
        .collect();
    let faults = Reach::of_primitives(env);
    let mut memo = ClassifyMemo::measuring();
    let mut view = env.with_recursion_barriers(&barriers)?;
    let mut work = KeptWork {
        host_tree: Some(host_tree),
        once: true,
        folds: folds.clone(),
        kept: KeptFunctions {
            answers: answers.to_vec(),
            absent: absent.to_vec(),
            host_tree: Some(host_tree),
            ..KeptFunctions::default()
        },
        ..KeptWork::default()
    };
    while !waiting.is_empty() {
        let ready: Vec<_> = waiting
            .iter()
            .filter(|(_, (below, _))| !below.iter().any(|id| waiting.contains_key(id)))
            .map(|(id, (_, kind))| (*id, *kind))
            .collect();
        assert!(!ready.is_empty(), "a function that reaches itself recurs");
        ready.iter().for_each(|(id, _)| drop(waiting.remove(id)));
        let large: Vec<_> = ready
            .into_iter()
            .filter_map(|(id, kind)| {
                let performs = kind == Kind::Procedure;
                let ctx = &mut Context::new();
                let room = room(&bodies, id);
                let open = uses.open.contains(&id);
                let steps = if open {
                    STEPS_PER_NODE_OPEN
                } else {
                    STEPS_PER_NODE
                };
                let mut measure = |work: &KeptWork| {
                    memo.steps = Some(steps * room);
                    normalize_runtime_body(&view, env, ctx, bodies[&id], folds, work, &mut memo)
                };
                let copies = COPIES_PER_NODE * room;
                work.copies.set(Some(copies));
                let mut normal = measure(&work);
                if work.copies.take() == Some(0) {
                    (work.choice, work.defines) = (Some(families), true);
                    normal = measure(&work);
                    (work.choice, work.defines) = (None, false);
                }
                let least = if performs {
                    KEPT_PROCEDURE_NODES
                } else {
                    KEPT_FUNCTION_NODES
                };
                if memo.steps == Some(0) || !(open || nodes_that_run(&normal) <= room) {
                    return None;
                }
                let nodes = nodes_written_out(&normal);
                if kind == Kind::Constant {
                    let is_kept = nodes >= least
                        && is_finished(env, &work.kept, &normal)
                        && !faults.evaluation_reaches(env, 0, &normal);
                    if is_kept {
                        work.kept.constants.insert(id);
                    }
                    return None;
                }
                if nodes < least {
                    work.kept.small.insert(id, nodes);
                }
                (nodes >= least).then(|| {
                    let function = KeptFunction {
                        needs: needs_of_kept(env, &work.kept, &normal, performs),
                        steps: STEPS_PER_NODE * room,
                        copies,
                        performs,
                    };
                    (id, function)
                })
            })
            .collect();
        if !large.is_empty() {
            barriers.extend(large.iter().map(|(id, _)| *id));
            work.kept.functions.extend(large);
            view = env.with_recursion_barriers(&barriers)?;
        }
    }
    Ok((work.kept, view))
}

/// What a definition is kept as.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Function,
    Procedure,
    Constant,
}

/// Every constant that the body of `id` names where it runs, or that the body
/// of such a constant does, and so on.
fn reached(bodies: &BTreeMap<GlobalId, &Term>, id: GlobalId) -> BTreeSet<GlobalId> {
    let (mut found, mut open) = (BTreeSet::new(), vec![id]);
    while let Some(next) = open.pop() {
        let Some(body) = bodies.get(&next) else {
            continue;
        };
        let mut named = BTreeSet::new();
        named_constants(body, &mut named);
        open.extend(named.into_iter().filter(|name| found.insert(*name)));
    }
    found
}

/// At how many places of the program each function would be written out if the calls of
/// recursive functions alone stayed. A recursive one counts once.
fn places_written_out(
    env: &GlobalEnv,
    bodies: &BTreeMap<GlobalId, &Term>,
    main: GlobalId,
) -> BTreeMap<GlobalId, usize> {
    let mut callers: BTreeMap<GlobalId, Vec<(GlobalId, usize)>> = BTreeMap::new();
    for (caller, body) in bodies {
        let mut calls = BTreeMap::new();
        for_each_named(body, &mut |id| *calls.entry(id).or_default() += 1);
        for (id, times) in calls {
            callers.entry(id).or_default().push((*caller, times));
        }
    }
    let mut found = BTreeMap::new();
    for id in bodies.keys() {
        places(env, &callers, main, *id, &mut found);
    }
    found
}

fn places(
    env: &GlobalEnv,
    callers: &BTreeMap<GlobalId, Vec<(GlobalId, usize)>>,
    main: GlobalId,
    id: GlobalId,
    found: &mut BTreeMap<GlobalId, usize>,
) -> usize {
    if let Some(known) = found.get(&id) {
        return *known;
    }
    let sum = if id == main || env.is_recursive_transparent(id) {
        1
    } else {
        let calls = callers.get(&id).into_iter().flatten();
        calls.fold(0usize, |sum, (caller, times)| {
            sum.saturating_add(times.saturating_mul(places(env, callers, main, *caller, found)))
        })
    };
    found.insert(id, sum);
    sum
}

/// The nodes that the normal form of `id` may have before it counts as grown:
/// twice what `id` and all it reaches are written with, each definition counted
/// once. A function that calls others from many of its arms grows by a factor
/// with each one in a chain, and is past this after a few.
fn room(bodies: &BTreeMap<GlobalId, &Term>, id: GlobalId) -> usize {
    let below = reached(bodies, id);
    let written = below.iter().chain([&id]).filter_map(|id| bodies.get(id));
    let nodes: usize = written.map(|body| nodes_that_run(body)).sum();
    GROWN_FUNCTION_NODES.max(2 * nodes)
}

/// The nodes of `t` outside types, motives and equations.
pub(super) fn nodes_that_run(t: &Term) -> usize {
    count_nodes(t, false, &mut Vec::new())
}

/// The same with the value of each `let` counted where it is used, once for each use.
/// A name saves work, but it does not make a function worth less to compile once: one
/// that is written out brings all its matches to every call.
pub(super) fn nodes_written_out(t: &Term) -> usize {
    count_nodes(t, true, &mut Vec::new())
}

/// `named` holds what a use of each variable in scope counts, by level.
fn count_nodes(t: &Term, written_out: bool, named: &mut Vec<usize>) -> usize {
    let under = |named: &mut Vec<usize>, use_counts: usize, body: &Term| {
        named.push(use_counts);
        let nodes = count_nodes(body, written_out, named);
        named.pop();
        nodes
    };
    let inside = match t {
        Term::Var(i) => {
            let level = named.len().checked_sub(i + 1);
            return level.map_or(1, |level| named[level]);
        }
        Term::Let { val, body, .. } => {
            let nodes = count_nodes(val, written_out, named);
            if written_out {
                return under(named, nodes, body);
            }
            nodes.saturating_add(under(named, 1, body))
        }
        Term::Lam(_, x) => under(named, 1, x),
        Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => count_nodes(x, written_out, named),
        Term::App(a, b) | Term::Pair(a, b) => {
            count_nodes(a, written_out, named).saturating_add(count_nodes(b, written_out, named))
        }
        Term::Elim { methods, scrut, .. } => {
            let scrut = count_nodes(scrut, written_out, named);
            methods.iter().fold(scrut, |nodes, method| {
                nodes.saturating_add(count_nodes(method, written_out, named))
            })
        }
        Term::QuotElim { method, scrut, .. } => count_nodes(method, written_out, named)
            .saturating_add(count_nodes(scrut, written_out, named)),
        // Nothing in these runs. A new form of term has to say here what it counts.
        Term::Type(_)
        | Term::Omega(_)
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
        | Term::Absurd(..) => 0,
    };
    inside.saturating_add(1)
}

/// What a function that is compiled once may lack while an argument is not known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Need {
    #[default]
    Nothing,
    /// It holds a fold or a match on a quotient. Native code takes some of these
    /// where the value is made while the program runs.
    Perhaps,
    /// It holds a match that answers data with a pair in a field. Native code takes
    /// the value, but not every projection from the field.
    PairInside,
    /// It holds a transport, or a match whose answer is a function, a pair or of a
    /// type that a match computes. Native code refuses each of these.
    Constant,
}

pub(crate) struct KeptFunction {
    pub(super) needs: Needs,
    /// The steps that one attempt may take while the functions are chosen.
    pub(super) steps: usize,
    /// The nodes that it may add then by writing functions at each use.
    pub(super) copies: usize,
    /// Whether it is a procedure: it answers a host computation, and its call performs it.
    pub(super) performs: bool,
}

/// The functions that native code compiles once.
#[derive(Default)]
pub(crate) struct KeptFunctions {
    pub(super) functions: BTreeMap<GlobalId, KeptFunction>,
    /// The constants that are compiled once. Each is a [finished](is_finished) value, so a
    /// reference to one may be copied, moved and dropped.
    pub(super) constants: BTreeSet<GlobalId>,
    /// The nodes of the normal form of each function that was measured and is too small to be
    /// kept: see [`nodes_written_out`]. One that grew, or whose measurement was not finished,
    /// has no size here. Nor has a procedure that stands at one place, or any in a try that
    /// keeps none, as those are not measured. A size holds in this try only: a kept function
    /// that is called counts one node in it.
    pub(super) small: BTreeMap<GlobalId, usize>,
    /// The primitive types that a function compiled once may answer.
    pub(super) answers: Vec<GlobalId>,
    /// Primitive types that native code has no value for.
    pub(super) absent: Vec<GlobalId>,
    /// The family of host computations.
    pub(super) host_tree: Option<GlobalId>,
    /// Whether a call is written out, by function and the constants it gives.
    pub(super) verdicts: RefCell<HashMap<(GlobalId, Vec<Term>), bool>>,
}

impl KeptFunctions {
    /// Whether a procedure is among them.
    pub(crate) fn has_procedures(&self) -> bool {
        self.functions.values().any(|function| function.performs)
    }

    pub(crate) fn ids(&self) -> impl Iterator<Item = &GlobalId> {
        self.functions.keys().chain(&self.constants)
    }

    /// Whether `id` is a constant that is compiled once.
    pub(super) fn is_constant(&self, id: GlobalId) -> bool {
        self.constants.contains(&id)
    }
}

/// What a function needs.
#[derive(Clone, Default)]
pub(super) struct Needs {
    /// For each parameter the greatest [`Need`] of the matches that look at something
    /// made from it.
    pub(super) of: Vec<Need>,
    /// That of the matches that look at nothing of the caller's.
    pub(super) always: Need,
    matches: Vec<Match>,
}

/// A match, a fold or a transport that needs something.
#[derive(Clone)]
struct Match {
    need: Need,
    /// The parameters that what it looks at is made from.
    from: BTreeSet<usize>,
    family: Option<GlobalId>,
    /// Its arms, or the transport itself, as they stand where it is written.
    code: Rc<[Term]>,
}

impl Match {
    /// Whether this match may be what is left of `whole`.
    fn is_left_of(&self, whole: &Self) -> bool {
        self.need >= whole.need
            && self.from.is_subset(&whole.from)
            && self.family == whole.family
            && self.code.len() == whole.code.len()
            && (whole.code.iter().zip(&*self.code)).all(|(a, b)| became(a, b, 0))
    }
}

/// Whether `t` may be `shape` with something else for each free variable, in the parts
/// that run. An argument handed on, or a constant, stands there in the caller.
fn became(shape: &Term, t: &Term, bound: usize) -> bool {
    match (shape, t) {
        (Term::Var(i), _) if *i >= bound => true,
        (Term::Lam(_, a), Term::Lam(_, b)) => became(a, b, bound + 1),
        (Term::App(a, x), Term::App(b, y)) | (Term::Pair(a, x), Term::Pair(b, y)) => {
            became(a, b, bound) && became(x, y, bound)
        }
        (Term::Ascript(a, _), Term::Ascript(b, _))
        | (Term::Cast(_, _, _, a), Term::Cast(_, _, _, b))
        | (Term::J(_, a, _), Term::J(_, b, _))
        | (Term::Proj1(a), Term::Proj1(b))
        | (Term::Proj2(a), Term::Proj2(b))
        | (Term::QuotClass(a), Term::QuotClass(b))
        | (Term::TruncProj(a), Term::TruncProj(b)) => became(a, b, bound),
        (
            Term::Let { val, body, .. },
            Term::Let {
                val: other,
                body: rest,
                ..
            },
        ) => became(val, other, bound) && became(body, rest, bound + 1),
        (
            Term::Elim {
                fam,
                methods,
                scrut,
                ..
            },
            Term::Elim {
                fam: family,
                methods: arms,
                scrut: other,
                ..
            },
        ) => {
            fam == family
                && became(scrut, other, bound)
                && methods.len() == arms.len()
                && methods.iter().zip(arms).all(|(a, b)| became(a, b, bound))
        }
        (
            Term::QuotElim { method, scrut, .. },
            Term::QuotElim {
                method: arm,
                scrut: other,
                ..
            },
        ) => became(method, arm, bound) && became(scrut, other, bound),
        _ => shape == t,
    }
}

impl Needs {
    pub(super) fn none(parameters: usize) -> Self {
        Self {
            of: vec![Need::Nothing; parameters],
            ..Self::default()
        }
    }

    /// Something that needs `need` looks at what is made from `parameters`.
    pub(super) fn add(&mut self, need: Need, parameters: &BTreeSet<usize>) {
        if parameters.is_empty() {
            self.always = self.always.max(need);
        }
        for parameter in parameters {
            self.of[*parameter] = self.of[*parameter].max(need);
        }
    }

    fn add_match(&mut self, new: Match) {
        self.add(new.need, &new.from);
        self.remember(new);
    }

    fn remember(&mut self, new: Match) {
        let same = |old: &Match| {
            (old.need, old.family, &old.from) == (new.need, new.family, &new.from)
                && (Rc::ptr_eq(&old.code, &new.code) || old.code == new.code)
        };
        if new.need != Need::Nothing && !self.matches.iter().any(same) {
            self.matches.push(new);
        }
    }

    /// The matches of `callee`, where `from` says what each argument is made from. One
    /// that looks at an argument of which that is not known is passed over.
    pub(super) fn add_matches_of(&mut self, callee: &Self, from: &[Option<BTreeSet<usize>>]) {
        for one in &callee.matches {
            let parts = one.from.iter().map(|p| from.get(*p)?.as_ref());
            if let Some(parts) = parts.collect::<Option<Vec<_>>>() {
                self.remember(Match {
                    from: parts.into_iter().flatten().copied().collect(),
                    ..one.clone()
                });
            }
        }
    }

    /// Whether a call is written out that leaves this of a function with `whole`: the
    /// sum over the parameters falls, each need by its rank, and one of the matches is
    /// gone. The sum alone falls too when a match looks at two parameters and one of
    /// them is a constant. A match that is gone does not say alone that anything is won:
    /// native code takes many folds.
    ///
    /// Adding to `self` never makes this true again.
    pub(super) fn is_less_than(&self, whole: &Self) -> bool {
        let left = |one: &Match| self.matches.iter().any(|other| other.is_left_of(one));
        self.total() < whole.total() && !whole.matches.iter().all(left)
    }

    pub(super) fn total(&self) -> usize {
        self.of
            .iter()
            .chain([&self.always])
            .map(|need| *need as usize)
            .sum()
    }
}

/// The [`Needs`] of a function whose normal form is `body`.
pub(super) fn needs_of_function(env: &GlobalEnv, kept: &KeptFunctions, body: &Term) -> Needs {
    needs_of_body(env, kept, body, |_| ())
}

/// The same for a function that is kept. One that `performs` needs nothing for a match that
/// answers a computation, nor for a bind: both are performed, not stored. So a constant that
/// a call gives is no reason to write it out.
fn needs_of_kept(env: &GlobalEnv, kept: &KeptFunctions, body: &Term, performs: bool) -> Needs {
    needs_of_body(env, kept, body, |walk| walk.performs = performs)
}

/// Whether a function that computes a child's result, with the normal form `body`, has a
/// match or a transport that native code refuses while its argument is not known. Such a
/// result is written at each read, where a part that holds it can go unread. There is no
/// constant to wait for, so no lesser [`Need`] counts.
///
/// Native code refuses more than this asks about, and says so only when it writes the
/// object: a call of a recursive function that answers a function, and `bytes_at` at a
/// computed index. A program with one of these in a part that no run reads is refused
/// because of that part.
pub(super) fn needs_constant_for_result(
    env: &GlobalEnv,
    kept: &KeptFunctions,
    body: &Term,
) -> bool {
    let needs = needs_of_body(env, kept, body, |walk| walk.is_result = true);
    needs.of.iter().chain([&needs.always]).max() == Some(&Need::Constant)
}

fn needs_of_body(
    env: &GlobalEnv,
    kept: &KeptFunctions,
    body: &Term,
    of: impl FnOnce(&mut NeedsWalk),
) -> Needs {
    let parameters = leading_lambdas(body);
    let mut ctx = Context::new();
    let mut body = body;
    while let Term::Lam(domain, inner) = body {
        ctx.push((**domain).clone());
        body = inner;
    }
    let mut walk = NeedsWalk::new(env, kept, (0..parameters).collect(), parameters);
    of(&mut walk);
    walk.term(&mut ctx, body);
    walk.found
}

/// The [`Needs`] of anything that runs in `t`, a normal form. `origin` names the
/// parameter that each variable of `ctx` belongs to, by level. A call of a kept
/// function needs what that function does. A match that answers a type or a proof
/// does not run.
pub(super) fn needs(
    env: &GlobalEnv,
    kept: &KeptFunctions,
    ctx: &mut Context,
    origin: Vec<usize>,
    parameters: usize,
    performs: bool,
    t: &Term,
) -> Needs {
    let mut walk = NeedsWalk::new(env, kept, origin, parameters);
    walk.performs = performs;
    walk.term(ctx, t);
    walk.found
}

struct NeedsWalk<'a> {
    env: &'a GlobalEnv,
    kept: &'a KeptFunctions,
    /// The parameters that each variable in scope is made from, by level.
    made_from: Vec<BTreeSet<usize>>,
    /// Whether the function computes a child's result: see [`needs_constant_for_result`].
    /// Native code takes a pair that a match in it answers.
    is_result: bool,
    /// Whether the function is a procedure: see [`needs_of_kept`].
    performs: bool,
    found: Needs,
}

impl<'a> NeedsWalk<'a> {
    fn new(
        env: &'a GlobalEnv,
        kept: &'a KeptFunctions,
        origin: Vec<usize>,
        parameters: usize,
    ) -> Self {
        let made_from = origin.into_iter().map(|parameter| [parameter].into());
        Self {
            env,
            kept,
            made_from: made_from.collect(),
            is_result: false,
            performs: false,
            found: Needs::none(parameters),
        }
    }

    /// The parameters that `t` is made from.
    fn parameters(&self, t: &Term) -> BTreeSet<usize> {
        let mut variables = BTreeSet::new();
        runtime_variables(t, 0, &mut variables);
        let level = |i| self.made_from.len() - 1 - i;
        variables
            .into_iter()
            .flat_map(|i| self.made_from[level(i)].iter().copied())
            .collect()
    }

    fn under(&mut self, ctx: &mut Context, domain: &Term, from: BTreeSet<usize>, body: &Term) {
        ctx.push(domain.clone());
        self.made_from.push(from);
        self.term(ctx, body);
        self.made_from.pop();
        ctx.pop();
    }

    /// An arm: each of its binders is made from what the match looks at.
    fn arm(&mut self, ctx: &mut Context, from: &BTreeSet<usize>, arm: &Term) {
        let depth = ctx.len();
        let mut body = arm;
        while let Term::Lam(domain, inner) = body {
            ctx.push((**domain).clone());
            self.made_from.push(from.clone());
            body = inner;
        }
        self.term(ctx, body);
        self.made_from.truncate(depth);
        ctx.truncate(depth);
    }

    fn term(&mut self, ctx: &mut Context, t: &Term) {
        let (env, kept) = (self.env, self.kept);
        match t {
            Term::Const { .. } | Term::App(..) | Term::Elim { .. } => {
                let (args, _) = application_arguments(env, t);
                match application_head(t) {
                    Term::Const { id, .. } => {
                        if let Some(function) = kept.functions.get(id) {
                            self.found.add(function.needs.always, &BTreeSet::new());
                            let from: Vec<_> =
                                args.iter().map(|a| Some(self.parameters(a))).collect();
                            let known = from.iter().flatten();
                            for (need, from) in function.needs.of.iter().zip(known) {
                                self.found.add(*need, from);
                            }
                            self.found.add_matches_of(&function.needs, &from);
                        }
                    }
                    Term::Elim {
                        fam,
                        motive,
                        methods,
                        indices,
                        scrut,
                        ..
                    } => {
                        let depth = ctx.len();
                        let binders = indices.len() + 1;
                        let asked = match self.is_result {
                            true => Asked::Inside,
                            false => Asked::Answer,
                        };
                        let applied = args.len();
                        let performed = kept.host_tree.filter(|_| self.performs);
                        let absent = &kept.absent;
                        let answer = match_answer(
                            env, ctx, motive, binders, applied, absent, asked, performed,
                        );
                        ctx.truncate(depth);
                        let need = match answer {
                            MatchAnswer::NotRun => return,
                            // A bind is a fold over a computation. In a procedure it is
                            // performed too.
                            MatchAnswer::Runs(need) if performed == Some(*fam) => need,
                            MatchAnswer::Runs(need) if uses_induction(env, *fam, methods) => {
                                need.max(Need::Perhaps)
                            }
                            MatchAnswer::Runs(need) => need,
                        };
                        let mut from = self.parameters(scrut);
                        self.found.add_match(Match {
                            need,
                            from: from.clone(),
                            family: Some(*fam),
                            code: methods.as_slice().into(),
                        });
                        self.term(ctx, scrut);
                        args.iter().for_each(|a| from.extend(self.parameters(a)));
                        methods
                            .iter()
                            .for_each(|method| self.arm(ctx, &from, method));
                    }
                    head => self.term(ctx, head),
                }
                args.iter().for_each(|a| self.term(ctx, a));
            }
            Term::Lam(domain, x) => self.under(ctx, domain, BTreeSet::new(), x),
            Term::Let { ty, val, body } => {
                self.term(ctx, val);
                self.under(ctx, ty, self.parameters(val), body);
            }
            Term::Pair(a, b) => {
                self.term(ctx, a);
                self.term(ctx, b);
            }
            Term::Ascript(x, _)
            | Term::Proj1(x)
            | Term::Proj2(x)
            | Term::QuotClass(x)
            | Term::TruncProj(x) => self.term(ctx, x),
            Term::Cast(..) | Term::J(..) | Term::QuotElim { .. } => {
                let proof =
                    infer_node(env, ctx, t).and_then(|ty| is_omega_classified(env, ctx, &ty));
                match t {
                    _ if matches!(proof, Ok(true)) => {}
                    Term::QuotElim { method, scrut, .. } => {
                        self.found.add_match(Match {
                            need: Need::Perhaps,
                            from: self.parameters(scrut),
                            family: None,
                            code: [(**method).clone()].into(),
                        });
                        self.term(ctx, scrut);
                        self.arm(ctx, &self.parameters(scrut), method);
                    }
                    _ => self.found.add_match(Match {
                        need: Need::Constant,
                        from: self.parameters(t),
                        family: None,
                        code: [t.clone()].into(),
                    }),
                }
            }
            _ => {}
        }
    }
}

enum MatchAnswer {
    /// A type or a proof.
    NotRun,
    /// A value, with what native code needs to take it from the run.
    Runs(Need),
}

/// What a match with `motive`, of `binders` binders, answers once it has
/// `applied` arguments. The answer is `asked` about as an answer, or as something that a
/// value can hold, unless it is a computation of the family `performed`. Leaves `ctx`
/// extended.
#[allow(clippy::too_many_arguments)]
fn match_answer(
    env: &GlobalEnv,
    ctx: &mut Context,
    mut motive: &Term,
    mut binders: usize,
    applied: usize,
    absent: &[GlobalId],
    asked: Asked,
    performed: Option<GlobalId>,
) -> MatchAnswer {
    while binders > 0 {
        match motive {
            Term::Ascript(x, _) => motive = x,
            Term::Lam(domain, body) => {
                ctx.push((**domain).clone());
                (motive, binders) = (body, binders - 1);
            }
            _ => return MatchAnswer::Runs(Need::Constant),
        }
    }
    let is_proof = |ctx: &Context, ty: &Term| matches!(is_omega_classified(env, ctx, ty), Ok(true));
    let mut answer = whnf(env, ctx, motive);
    for _ in 0..applied {
        if is_proof(ctx, &answer) {
            return MatchAnswer::NotRun;
        }
        let Term::Pi(domain, codomain) = answer else {
            return MatchAnswer::Runs(Need::Constant);
        };
        if !is_proof(ctx, &domain) && !plain(env, ctx, &domain, absent) {
            return MatchAnswer::Runs(Need::Constant);
        }
        ctx.push(*domain);
        answer = whnf(env, ctx, &codomain);
    }
    if matches!(answer, Term::Type(_) | Term::Omega(_)) || is_proof(ctx, &answer) {
        MatchAnswer::NotRun
    } else if computation_answer(env, ctx, &answer, performed).is_some() {
        // It is performed, not stored.
        MatchAnswer::Runs(Need::Nothing)
    } else {
        let ask = |around: &mut Around| need_of_type(env, ctx, &answer, around, absent, asked);
        let mut need = ask(&mut Around::default());
        if need == Need::Constant {
            need = ask(&mut Around::with_arguments());
        }
        MatchAnswer::Runs(need)
    }
}

/// How the program uses its functions, where it runs.
#[derive(Default)]
struct Uses {
    /// Those named with fewer arguments than their type takes. Native code has no
    /// value for a function that it only calls.
    as_value: BTreeSet<GlobalId>,
    /// Those with a call that gives no constant for any argument.
    open: BTreeSet<GlobalId>,
}

impl Uses {
    /// Adds what `t` uses.
    fn add(&mut self, env: &GlobalEnv, t: &Term) {
        match t {
            Term::Const { .. } | Term::App(..) => {
                let (args, waits) = application_arguments(env, t);
                match application_head(t) {
                    Term::Const { id, .. } => {
                        if waits {
                            self.as_value.insert(*id);
                        } else if !args.iter().any(|a| is_constant(a)) {
                            self.open.insert(*id);
                        }
                    }
                    head => self.add(env, head),
                }
                args.iter().for_each(|a| self.add(env, a));
            }
            Term::Lam(_, x)
            | Term::Ascript(x, _)
            | Term::Cast(_, _, _, x)
            | Term::J(_, x, _)
            | Term::Proj1(x)
            | Term::Proj2(x)
            | Term::QuotClass(x)
            | Term::TruncProj(x) => self.add(env, x),
            Term::Pair(a, b) => {
                self.add(env, a);
                self.add(env, b);
            }
            Term::Let { val, body, .. } => {
                self.add(env, val);
                self.add(env, body);
            }
            Term::Elim { methods, scrut, .. } => {
                self.add(env, scrut);
                methods.iter().for_each(|m| self.add(env, m));
            }
            Term::QuotElim { method, scrut, .. } => {
                self.add(env, method);
                self.add(env, scrut);
            }
            _ => {}
        }
    }
}

/// Whether a match on `t` or a comparison with it can be decided from how `t` is
/// written: a literal, a constructor whatever its fields are, or a constant.
pub(super) fn is_constant(t: &Term) -> bool {
    match t {
        Term::Ascript(x, _) => is_constant(x),
        Term::App(..) => matches!(application_head(t), Term::Constructor { .. }),
        Term::IntLit(_) | Term::Constructor { .. } | Term::Const { .. } | Term::Pair(..) => true,
        _ => false,
    }
}

/// Whether `id` takes plain data only, at least one, and answers one of
/// `answers`: a value without a constructor, so that no caller can need its form
/// while it is compiled. What the body needs is asked by [`needs_of_function`].
fn plain_signature(
    env: &GlobalEnv,
    id: GlobalId,
    body: &Term,
    answers: &[GlobalId],
    absent: &[GlobalId],
) -> bool {
    let Some((level_params, ty)) = env.const_type(id) else {
        return false;
    };
    level_params.is_empty()
        && plain_arrows(env, &ty, answers, absent)
            .is_some_and(|count| leading_lambdas(body) >= count)
}

/// Whether `id` is a constant that is data through and through.
fn is_plain_constant(env: &GlobalEnv, id: GlobalId, absent: &[GlobalId]) -> bool {
    env.const_type(id).is_some_and(|(level_params, ty)| {
        level_params.is_empty() && plain(env, &Context::new(), &ty, absent)
    })
}

/// Whether the normal form `t` of a constant is a value with nothing left to compute but
/// primitives: constructors, literals, kept constants, and `let`s of these. A match, a fold
/// or a call would run again at each use of the constant.
fn is_finished(env: &GlobalEnv, kept: &KeptFunctions, t: &Term) -> bool {
    let finished = |t: &Term| is_finished(env, kept, t);
    match t {
        Term::Var(_) | Term::IntLit(_) => true,
        Term::Ascript(x, _) => finished(x),
        Term::Let { val, body, .. } => finished(val) && finished(body),
        Term::Const { .. } | Term::Constructor { .. } | Term::App(..) => {
            let (args, waits) = application_arguments(env, t);
            match application_head(t) {
                Term::Constructor { id, .. } => {
                    let types = env
                        .constructor(*id)
                        .map_or(0, |(family, _)| family.params.len());
                    args.into_iter().skip(types).all(finished)
                }
                Term::Const { id, .. } if kept.is_constant(*id) => true,
                Term::Const { id, .. } => {
                    let is_primitive = matches!(env.lookup(*id), Some(Decl::Primitive { .. }));
                    is_primitive && !waits && args.into_iter().all(finished)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether `id` takes plain data only, at least one, where a resource and a capability count
/// as data too, and answers a host computation of plain data. A function or a computation
/// that it took would have to be known where it is performed.
fn performing_signature(
    env: &GlobalEnv,
    id: GlobalId,
    body: &Term,
    host_tree: GlobalId,
    absent: &[GlobalId],
) -> bool {
    let Some((level_params, ty)) = env.const_type(id) else {
        return false;
    };
    let ctx = Context::new();
    let mut count = 0;
    let mut rest = &ty;
    while let Term::Pi(domain, codomain) = rest {
        if has_free_var(domain, 0) || !handed_over(env, &ctx, domain, absent) {
            return false;
        }
        (rest, count) = (codomain, count + 1);
    }
    level_params.is_empty()
        && count > 0
        && !has_free_var(rest, 0)
        && leading_lambdas(body) >= count
        && computation_answer(env, &ctx, rest, Some(host_tree))
            .is_some_and(|answer| plain(env, &ctx, &answer, absent))
}

/// What a host computation of type `ty` answers, if `ty` is the type of one.
fn computation_answer(
    env: &GlobalEnv,
    ctx: &Context,
    ty: &Term,
    host_tree: Option<GlobalId>,
) -> Option<Term> {
    let (head, args) = peel_app(&whnf(env, ctx, ty));
    matches!(head, Term::IndFormer { id, .. } if Some(id) == host_tree)
        .then(|| args.last().cloned())?
}

/// How many arrows the closed type `ty` has, if it takes plain data and answers one of
/// `answers`.
pub(super) fn plain_arrows(
    env: &GlobalEnv,
    ty: &Term,
    answers: &[GlobalId],
    absent: &[GlobalId],
) -> Option<usize> {
    let count = leading_arrows(ty);
    let ctx = Context::new();
    let mut rest = ty;
    while let Term::Pi(domain, codomain) = rest {
        if has_free_var(domain, 0) || !plain(env, &ctx, domain, absent) {
            return None;
        }
        rest = codomain;
    }
    let plain = count > 0
        && !has_free_var(rest, 0)
        && matches!(whnf(env, &ctx, rest), Term::Const { id, .. } if answers.contains(&id));
    plain.then_some(count)
}

/// Whether every value of `ty`, the type of a parameter, is data through and
/// through: a primitive value, or a constructor whose fields are plain. A family
/// with indices, a proof and a pair are not.
pub(super) fn plain(env: &GlobalEnv, ctx: &Context, ty: &Term, absent: &[GlobalId]) -> bool {
    need_of_type(
        env,
        ctx,
        ty,
        &mut Around::default(),
        absent,
        Asked::Parameter,
    ) == Need::Nothing
}

/// As [`plain`], for what a procedure takes: a resource or a capability, of a closed type,
/// is a value too.
fn handed_over(env: &GlobalEnv, ctx: &Context, ty: &Term, absent: &[GlobalId]) -> bool {
    let mut around = Around {
        resources: true,
        ..Around::default()
    };
    need_of_type(env, ctx, ty, &mut around, absent, Asked::Parameter) == Need::Nothing
}

/// Whether a binding can hold a value of `ty` that is made while the program runs.
/// It cannot if a function or a host computation may stand in one of its fields, nor
/// if what stands there is not known.
pub(super) fn storable(env: &GlobalEnv, ctx: &Context, ty: &Term, absent: &[GlobalId]) -> bool {
    need_of_type(env, ctx, ty, &mut Around::default(), absent, Asked::Inside) != Need::Constant
}

/// Whether a function that native code compiles once can take or answer a value of `ty` for
/// a child's result: `ty` is closed and a binding can hold the value.
pub(super) fn holds_result(env: &GlobalEnv, ty: &Term, absent: &[GlobalId]) -> bool {
    let ask = |mut around: Around| {
        let ctx = Context::new();
        need_of_type(env, &ctx, ty, &mut around, absent, Asked::Inside) != Need::Constant
    };
    !has_free_var(ty, 0) && (ask(Around::default()) || ask(Around::with_arguments()))
}

/// Those arguments of `family` that are types. Another can be a number, and asking about
/// it as a type would compute it.
pub(super) fn type_arguments<'t>(
    family: &'t InductiveDecl,
    args: &'t [Term],
) -> impl Iterator<Item = &'t Term> {
    let given = family.params.iter().zip(args);
    given
        .filter(|(param, _)| matches!(param, Term::Type(_) | Term::Omega(_)))
        .map(|(_, arg)| arg)
}

/// Whether a proof may stand in a field of a value of `ty`, however deep. `within` are
/// the families around `ty`, whose own fields are being asked about already.
pub(super) fn holds_proof(
    env: &GlobalEnv,
    ctx: &Context,
    ty: &Term,
    within: &mut Vec<GlobalId>,
) -> bool {
    // Before the type is reduced: that computes both sides of an equation.
    if is_omega_classified(env, ctx, ty).unwrap_or(false) {
        return true;
    }
    let (head, args) = peel_app(&whnf(env, ctx, ty));
    let family = match head {
        Term::Sigma(first, second) => {
            let mut inner = ctx.clone();
            inner.push((*first).clone());
            return holds_proof(env, ctx, &first, within)
                || holds_proof(env, &inner, &second, within);
        }
        Term::IndFormer { id, .. } => match env.inductive(id) {
            Some(family) => family,
            None => return false,
        },
        _ => return false,
    };
    if type_arguments(family, &args).any(|arg| holds_proof(env, ctx, arg, within)) {
        return true;
    }
    if within.contains(&family.id) {
        return false;
    }
    within.push(family.id);
    let found = family.constructors.iter().any(|constructor| {
        let mut ctx = Context::new();
        family
            .params
            .iter()
            .for_each(|param| ctx.push(param.clone()));
        constructor.args.iter().any(|field| {
            let found = holds_proof(env, &ctx, field, within);
            ctx.push(field.clone());
            found
        })
    });
    within.pop();
    found
}

/// What `need_of_type` is asked about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// The type of a parameter of a function, or a part of it.
    Parameter,
    /// What a match answers, or an arm of a match in the type of a field.
    Answer,
    /// A field or a parameter of a family in such an answer.
    Inside,
}

/// One question, however many types it leads to. Its answer is the greatest need of all
/// of them, so none is asked about twice: the first time has counted already, or will.
#[derive(Default)]
struct Around {
    /// What has been asked about: see [`without_names`].
    met: HashSet<(Part, Vec<Term>)>,
    /// With `left` `None`, the families whose fields have been asked about, for any
    /// arguments.
    families: BTreeSet<GlobalId>,
    /// How many families stand around the type, whose fields are being asked about.
    inside: usize,
    /// Whether an opaque type with closed arguments, such as that of a resource, counts as
    /// a primitive one.
    resources: bool,
    /// `None` asks for any arguments: a parameter stands for itself in a field, and
    /// its argument is asked about as a type. With `Some`, a field is asked about with
    /// the arguments in it, and they are not asked about: a number or a function there
    /// is no type, and native code stores none of them. So many of their nodes may
    /// still be looked at.
    left: Option<usize>,
    /// How many types were asked about.
    #[cfg(test)]
    questions: usize,
}

/// What a type leads to.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    /// A family with its arguments.
    Family(GlobalId),
    /// A match on a value of this family, with its arms. What it looks at decides
    /// nothing: every arm is asked about.
    Match(GlobalId),
}

enum Met {
    New,
    Before,
    /// It is new, and too much has been looked at.
    TooLarge,
}

impl Around {
    fn with_arguments() -> Self {
        Self {
            left: Some(ANSWER_ARGUMENT_NODES),
            ..Self::default()
        }
    }

    /// Meets `part` with these arguments or arms, in a context of `depth` variables.
    fn meet(&mut self, part: Part, depth: usize, of: &[Term]) -> Met {
        if !self.met.insert((part, without_names(depth, of))) {
            return Met::Before;
        }
        if let Some(left) = &mut self.left {
            let nodes = 1 + of.iter().map(node_count).sum::<usize>();
            if *left < nodes {
                return Met::TooLarge;
            }
            *left -= nodes;
        }
        Met::New
    }
}

/// `terms`, of a context of `depth` variables, with each variable named by its place
/// among those they mention, so that they are known again in another scope. No variable
/// has a value here, so its name decides nothing.
fn without_names(depth: usize, terms: &[Term]) -> Vec<Term> {
    let mut mentioned = 0;
    let places: Vec<_> = (0..depth)
        .rev()
        .map(|i| {
            let place = Term::var(mentioned);
            mentioned += usize::from(terms.iter().any(|t| mentions_any(t, i, 1)));
            place
        })
        .collect();
    terms.iter().map(|t| subst_tel(t, &places)).collect()
}

/// What native code needs to take a value of `ty` from the run. It takes a
/// primitive value, and a constructor as far as it takes the fields. The host
/// computation tree it does not, because one of its fields is a function. A
/// type in `absent` needs a constant: native code has no value for it, so one of
/// its constants must not be left in a call.
///
/// Erasure leaves nothing of a proof in a field, and of a pair with a proof second
/// its first component.
///
/// The type of a field may be a match on an earlier field, whose value is not known. The
/// value in it then belongs to any of the arms. Each is asked about like an answer:
/// native code takes no plain pair in such a field.
fn need_of_type(
    env: &GlobalEnv,
    ctx: &Context,
    ty: &Term,
    around: &mut Around,
    absent: &[GlobalId],
    asked: Asked,
) -> Need {
    #[cfg(test)]
    {
        around.questions += 1;
    }
    let is_proof = |ctx: &Context, ty: &Term| matches!(is_omega_classified(env, ctx, ty), Ok(true));
    let (head, args) = peel_app(&whnf(env, ctx, ty));
    let id = match head {
        // A parameter of a family around it; its argument is asked about there.
        Term::Var(_) if around.left.is_none() && args.is_empty() && around.inside > 0 => {
            return Need::Nothing
        }
        Term::Elim { fam, methods, .. }
            if around.left.is_some() && args.is_empty() && around.inside > 0 =>
        {
            return match around.meet(Part::Match(fam), ctx.len(), &methods) {
                Met::Before => Need::Nothing,
                Met::TooLarge => Need::Constant,
                Met::New => need_of_arms(env, ctx, fam, &methods, around, absent),
            };
        }
        Term::Const { id, .. } => {
            let primitive = matches!(
                env.lookup(id),
                Some(Decl::Primitive {
                    reduction: PrimReduction::OpaqueType,
                    ..
                })
            );
            let closed =
                args.is_empty() || around.resources && args.iter().all(|arg| !has_free_var(arg, 0));
            return if closed && primitive && !absent.contains(&id) {
                Need::Nothing
            } else {
                Need::Constant
            };
        }
        Term::Sigma(first, second) if asked != Asked::Parameter => {
            let mut inner = ctx.clone();
            inner.push((*first).clone());
            if is_proof(&inner, &second) {
                return need_of_type(env, ctx, &first, around, absent, asked);
            }
            if asked == Asked::Answer {
                return Need::Constant;
            }
            let first = if is_proof(ctx, &first) {
                Need::Nothing
            } else {
                need_of_type(env, ctx, &first, around, absent, asked)
            };
            let second = need_of_type(env, &inner, &second, around, absent, asked);
            return Need::PairInside.max(first).max(second);
        }
        Term::IndFormer { id, .. } => id,
        _ => return Need::Constant,
    };
    let Some(family) = env.inductive(id) else {
        return Need::Constant;
    };
    if (asked == Asked::Parameter && !family.indices.is_empty())
        || !matches!(is_omega_classified(env, ctx, ty), Ok(false))
    {
        return Need::Constant;
    }
    let asked = match asked {
        Asked::Parameter => Asked::Parameter,
        Asked::Answer | Asked::Inside => Asked::Inside,
    };
    let part = |ctx: &Context, ty: &Term, around: &mut Around| {
        if asked == Asked::Inside && is_proof(ctx, ty) {
            Need::Nothing
        } else {
            need_of_type(env, ctx, ty, around, absent, asked)
        }
    };
    let mut need = Need::Nothing;
    let given = &args[..family.params.len().min(args.len())];
    match around.meet(Part::Family(id), ctx.len(), given) {
        Met::Before => return Need::Nothing,
        Met::TooLarge => return Need::Constant,
        Met::New => {}
    }
    if around.left.is_some() {
        if given.len() < family.params.len() {
            return Need::Constant;
        }
    } else {
        for (param, arg) in family.params.iter().zip(given) {
            // A number is no type. It is not computed to find that out.
            let is_type = matches!(param, Term::Type(_) | Term::Omega(_));
            need = need.max(if is_type || matches!(arg, Term::Var(_)) {
                part(ctx, arg, around)
            } else {
                Need::Constant
            });
        }
        if need == Need::Constant || !around.families.insert(id) {
            return need;
        }
    }
    around.inside += 1;
    'fields: for constructor in &family.constructors {
        let mut ctx = match around.left {
            Some(_) => ctx.clone(),
            None => family.params.iter().fold(Context::new(), |mut ctx, param| {
                ctx.push(param.clone());
                ctx
            }),
        };
        for (position, field) in constructor.args.iter().enumerate() {
            let field = match around.left {
                Some(_) => subst_outer(field, family.params.len(), given, position),
                None => field.clone(),
            };
            need = need.max(part(&ctx, &field, around));
            if need == Need::Constant {
                break 'fields;
            }
            ctx.push(field);
        }
    }
    around.inside -= 1;
    need
}

/// The greatest need of the `arms` of a match on a value of `family`. What an arm binds is
/// not known, so a type that it takes from there needs a constant.
fn need_of_arms(
    env: &GlobalEnv,
    ctx: &Context,
    family: GlobalId,
    arms: &[Term],
    around: &mut Around,
    absent: &[GlobalId],
) -> Need {
    let mut need = Need::Nothing;
    for (arm, (fields, hypotheses)) in arms.iter().zip(method_binders(env, family)) {
        let mut ctx = ctx.clone();
        let mut ty = arm;
        for _ in 0..fields + hypotheses {
            let Term::Lam(domain, body) = ty else {
                return Need::Constant;
            };
            ctx.push((**domain).clone());
            ty = body;
        }
        need = need.max(need_of_type(env, &ctx, ty, around, absent, Asked::Answer));
        if need == Need::Constant {
            break;
        }
    }
    need
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElabEnv;

    /// What native code needs for a match that answers `Asked`, a constant that names a
    /// type, by both ways of asking, and how many types each asked about.
    fn asked(source: &str) -> [(Need, usize); 2] {
        let mut env = ElabEnv::new().expect("checked prelude");
        env.elaborate_isolated_file_strict_v1(&[], source)
            .unwrap_or_else(|error| panic!("{error:?}: {source}"));
        let ty = Term::const_(env.globals["Asked"], vec![]);
        let absent = [env.globals["Float"]];
        [Around::default(), Around::with_arguments()].map(|mut around| {
            let ctx = Context::new();
            let need = need_of_type(&env.env, &ctx, &ty, &mut around, &absent, Asked::Answer);
            (need, around.questions)
        })
    }

    /// `levels` families, each with two fields of the one before, over a number that is
    /// known only when the program runs. `level` writes one from its number and that of
    /// the one before.
    fn small_types(levels: usize, level: fn(usize, usize) -> String) -> String {
        let families: String = (1..=levels).map(|at| level(at, at - 1)).collect();
        format!(
            "data D0 (p : Int) : Type where {{ MkD0 : Int → D0 p }}\n{families}\
             data Holds : Type where {{ MkHolds : (k : Int) → D{levels} k → Holds }}\n\
             const Asked : Type = Holds\n"
        )
    }

    /// Durable invariant (Architect evt_1n2k6c1ayvnv8). MEASURED: the types that one
    /// question asks about, for three numbers of levels. CLAIMED: a type is asked about once
    /// in a question, also where the variable in it is another one or stands in another
    /// place. THE GAP: shapes
    /// other than these three, and the time that each question takes.
    #[test]
    fn each_level_of_small_types_adds_the_same_number_of_questions() {
        let shapes: [fn(usize, usize) -> String; 3] = [
            |at, below| {
                format!(
                    "data D{at} (p : Int) : Type where {{ MkD{at} :
  D{below} p → D{below} p → D{at} p }}\n"
                )
            },
            |at, below| {
                format!(
                    "data D{at} (p : Int) : Type where {{ MkD{at} :
  (k : Int) → D{below} k → D{below} k → D{at} p }}\n"
                )
            },
            |at, below| {
                format!(
                    "data D{at} (p : Int) : Type where {{
  MkD{at} : (k : Int) → D{below} k → D{at} p;
  MkE{at} : (k : Int) → D{below} k → D{at} p }}\n"
                )
            },
        ];
        for shape in shapes {
            let [four, eight, twelve] = [4, 8, 12].map(|levels| {
                let [_, (need, questions)] = asked(&small_types(levels, shape));
                assert_eq!(need, Need::Nothing, "{levels} levels");
                questions
            });
            assert!(four < eight, "{four}, {eight}");
            assert_eq!(eight - four, twelve - eight, "{four}, {eight}, {twelve}");
        }
    }

    /// The same without a parameter: the first way of asking answers.
    #[test]
    fn each_level_without_a_parameter_adds_the_same_number_of_questions() {
        let [four, eight, twelve] = [4, 8, 12].map(|levels| {
            let families: String = (1..=levels)
                .map(|at| format!("data D{at} = MkD{at} D{0} D{0}\n", at - 1))
                .collect();
            let source = format!("data D0 = MkD0 Int\n{families}const Asked : Type = D{levels}\n");
            let [(need, questions), _] = asked(&source);
            assert_eq!(need, Need::Nothing, "{levels} levels");
            questions
        });
        assert!(four < eight, "{four}, {eight}");
        assert_eq!(eight - four, twelve - eight, "{four}, {eight}, {twelve}");
    }

    /// Durable invariant (Architect evt_1n2k6c1ayvnv8). MEASURED: the need of data with a
    /// field whose type an earlier field decides. CLAIMED: the greatest need of the arms,
    /// each asked about like an answer. THE GAP: what native code does with each, which the
    /// rows of `rt_native_kept_function_match_answer` show, but not for a plain pair, which
    /// native code refuses for every need.
    #[test]
    fn a_field_decided_by_another_needs_what_its_arms_do() {
        let of_arm = |arm: &str| {
            let [_, (need, _)] = asked(&format!(
                "data Boxed = MkBoxed ((p : Int) × Int)
data Step = MkStep (Int → Int)
fn Sel (b : Bool) : Type = match b {{ True ↦ {arm}; False ↦ Bytes }}
data Holds : Type where {{ MkHolds : (b : Bool) → Sel b → Holds }}
const Asked : Type = Holds\n"
            ));
            need
        };
        for (arm, need) in [
            ("Int", Need::Nothing),
            ("List Int", Need::Nothing),
            ("(x : Int) × Equal Bool True True", Need::Nothing),
            ("Boxed", Need::PairInside),
            ("(p : Int) × Int", Need::Constant),
            ("Float", Need::Constant),
            ("Int → Int", Need::Constant),
            ("Step", Need::Constant),
        ] {
            assert_eq!(of_arm(arm), need, "{arm}");
        }
    }

    /// The names of the functions of `source` that are kept for a program that runs `Root`, and
    /// of those with a size.
    fn kept_of(source: &str) -> [Vec<String>; 2] {
        let mut env = ElabEnv::new().expect("checked prelude");
        let catalog =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        env.elaborate_isolated_file_strict_v1(&[catalog], source)
            .unwrap_or_else(|error| panic!("{error:?}"));
        let bodies: BTreeMap<_, _> = env
            .env
            .decls()
            .filter_map(|decl| match decl {
                Decl::Transparent { id, body, .. } => Some((*id, body)),
                _ => None,
            })
            .collect();
        let root = env.globals["Root"];
        let mut reachable = reached(&bodies, root);
        reachable.insert(root);
        let recursive = recursive_transparent_ids(&env.env);
        let mut types = type_valued(&env.env);
        types.retain(|id| !recursive.contains(id));
        let (kept, _) = kept_functions(
            &env.env,
            recursive.into_iter().collect(),
            &reachable,
            (root, None),
            &[
                env.globals["Int"],
                env.globals["UInt8"],
                env.globals["Bytes"],
            ],
            &[env.globals["Float"]],
            &types,
            env.prelude_env.itree_id,
            ChoiceFamilies::of(&env.prelude_env),
            true,
        )
        .expect("a view of the environment");
        let name = |id: &GlobalId| {
            let mut named = env.globals.iter().filter(|(_, other)| *other == id);
            named.next().expect("a name").0.clone()
        };
        let sorted = |ids: Vec<&GlobalId>| {
            let mut names: Vec<_> = ids.into_iter().map(name).collect();
            names.sort();
            names
        };
        [
            sorted(kept.ids().collect()),
            sorted(kept.small.keys().collect()),
        ]
    }

    /// Durable invariant (Architect evt_4zcddmbqc1m4d). MEASURED: which functions of one
    /// program are kept. CLAIMED: a large procedure that stands at two places is, and not one
    /// that fails a single condition: that it recurs, is handed on by its name, takes an
    /// action, answers a resource, stands once, or is small. A recursive procedure counts
    /// once, so what it calls once stands once. THE GAP: where the limit of the size lies,
    /// and what a call of each does, which `rt_native_kept_procedures` shows.
    #[test]
    fn a_large_procedure_that_stands_twice_is_kept() {
        let [kept, small] = kept_of(
            "import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
proc say (b : Bytes) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b)
proc small (b : Bytes) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess (Result IOError Unit) Int (say b) (λ_. host_pure FullAccess Int 1)
proc large (b : Bytes) (n : Int) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess Int Int (small b) (λk. host_bind FullAccess Int Int (small b)
    (λm. host_pure FullAccess Int (add_int n (add_int k m))))
proc of_file (file : Resource ResourceKind.FsHandle) (b : Bytes) : HostIO FullAccess Int
    visits [Console] =
  host_bind FullAccess Int Int (small b) (λk. host_bind FullAccess Int Int (small b)
    (λm. host_pure FullAccess Int (add_int k m)))
proc takes_action (act : HostIO FullAccess Int) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess Int Int (small b\"x\") (λk. host_bind FullAccess Int Int act
    (λm. host_bind FullAccess Int Int (small b\"y\") (λ_. host_pure FullAccess Int (add_int k m))))
proc answers_file (file : Resource ResourceKind.FsHandle) (b : Bytes)
    : HostIO FullAccess (Resource ResourceKind.FsHandle) visits [Console] =
  host_bind FullAccess Int (Resource ResourceKind.FsHandle) (small b)
    (λ_. host_bind FullAccess Int (Resource ResourceKind.FsHandle) (small b)
      (λ_. host_pure FullAccess (Resource ResourceKind.FsHandle) file))
proc once (b : Bytes) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess Int Int (small b) (λk. host_bind FullAccess Int Int (small b)
    (λm. host_pure FullAccess Int (add_int k m)))
proc handed_on (b : Bytes) (n : Int) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess Int Int (small b) (λk. host_bind FullAccess Int Int (small b)
    (λm. host_pure FullAccess Int (add_int n m)))
proc runs (f : Int → HostIO FullAccess Int) : HostIO FullAccess Int visits [Console] = f 1
proc turns (n : Nat) (b : Bytes) : HostIO FullAccess Int visits [Console] =
  match n { Zero ↦ host_pure FullAccess Int 0;
    Suc m ↦ host_bind FullAccess Int Int (once b) (λ_. turns m b) }
proc Root (b : Bytes) (file : Resource ResourceKind.FsHandle) : HostIO FullAccess Int
    visits [Console] =
  host_bind FullAccess Int Int (large b 1) (λ_. host_bind FullAccess Int Int (large b 2)
  (λ_. host_bind FullAccess Int Int (of_file file b) (λ_. host_bind FullAccess Int Int (of_file file b)
  (λ_. host_bind FullAccess Int Int (takes_action (small b)) (λ_.
  host_bind FullAccess Int Int (takes_action (small b)) (λ_.
  host_bind FullAccess (Resource ResourceKind.FsHandle) Int (answers_file file b) (λ_.
  host_bind FullAccess (Resource ResourceKind.FsHandle) Int (answers_file file b) (λ_.
  host_bind FullAccess Int Int (turns (Suc Zero) b) (λ_. host_bind FullAccess Int Int (turns Zero b) (λ_.
  host_bind FullAccess Int Int (runs (handed_on b)) (λ_. handed_on b 2)))))))))))
",
        );
        assert_eq!(kept, ["large", "of_file"]);
        assert!(small.contains(&"small".to_string()), "{small:?}");
    }

    /// Durable invariant (Architect evt_7bq1pds5yj08s). MEASURED: which constants of one
    /// program are kept. CLAIMED: one that is data, finished and large is, also if it names
    /// another or computes with primitives. One is not if it calls a function, can fault, is
    /// small, holds a function, or takes a parameter. None of them has a size. THE GAP: what
    /// that does to a program, which `rt_native_constant_compiled_once` shows.
    #[test]
    fn a_large_constant_is_kept_if_nothing_in_it_runs_again() {
        let table = |name: &str, number: &str| {
            let rows = (0..12).fold("Nil Row".to_string(), |rows, at| {
                format!("Cons Row (MkRow {number} b\"row {at}\" True) ({rows})")
            });
            format!("const {name} : List Row = {rows}\n")
        };
        let [kept, small] = kept_of(&format!(
            "data Row = MkRow Int Bytes Bool
data Op = MkOp (Int → Int)
data Both = MkBoth (List Row) (List Int)
fn twice (x : Nat) : Int = match x {{ Zero ↦ 0; Suc y ↦ add_int 2 (twice y) }}
{}{}{}{}const few : List Int = Cons Int 1 (Nil Int)
const names_one : Both = MkBoth table ({}Nil Int{})
const functions : List Op = {}Nil Op{}
fn Root (x : Int) : Int = match functions {{ Nil ↦ 0; Cons _ _ ↦ size (Cons (List Row) table
  (Cons (List Row) computed (Cons (List Row) calls (Cons (List Row) faults (Nil (List Row)))))) few names_one }}
fn size (xs : List (List Row)) (ys : List Int) (z : Both) : Int = match xs {{ Nil ↦ 0; Cons _ r ↦ size r ys z }}
",
            table("table", "7"),
            table("computed", "(add_int 3 4)"),
            table("calls", "(twice (Suc Zero))"),
            table("faults", "(div_int 1 0)"),
            "Cons Int 1 (".repeat(40),
            ")".repeat(40),
            "Cons Op (MkOp (λx. add_int x 1)) (".repeat(30),
            ")".repeat(30),
        ));
        assert_eq!(kept, ["computed", "names_one", "table"]);
        for name in ["few", "table", "calls", "faults", "functions"] {
            assert!(!small.contains(&name.to_string()), "{name}: {small:?}");
        }
    }

    /// Durable invariant (Architect evt_2z9tjk1nzp5cr). MEASURED: which functions have a size
    /// after they were measured. CLAIMED: one that is too small to be kept has, and one whose
    /// measurement takes too many steps has none and is not kept. THE GAP: one that grew past
    /// its room within its steps.
    #[test]
    fn a_function_that_is_not_measured_to_its_end_has_no_size() {
        // Each calls the one before from two arms and twice more, and answers what no kept
        // function may.
        let doubling: String = (1..=12)
            .map(|at| {
                let below = at - 1;
                format!(
                    "fn g{at} (x : Int) : Bool = match g{below} (add_int x {at}) {{
  True ↦ g{below} (mul_int x 3); False ↦ g{below} (sub_int x {at}) }}\n"
                )
            })
            .collect();
        let [kept, small] = kept_of(&format!(
            "fn g0 (x : Int) : Bool = leq_int x 7\n{doubling}
fn grown (x : Int) : Int = match g12 x {{ True ↦ 1; False ↦ 2 }}
fn short (x : Int) : Int = match g0 x {{ True ↦ 1; False ↦ 2 }}
fn Root (x : Int) : Int = add_int (add_int (grown x) (grown 1)) (add_int (short x) (short 2))
"
        ));
        assert!(!kept.contains(&"grown".to_string()), "{kept:?}");
        assert!(small.contains(&"short".to_string()), "{small:?}");
        assert!(!small.contains(&"grown".to_string()), "{small:?}");
    }
}
