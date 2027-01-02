//! A program that stores functions while it runs, such as one writer for each file that is
//! open. Native code has no value for a function. So the program is written again, with data
//! in place of each stored function: which one it is, and the values that it uses. A call is
//! a match on that:
//!
//! ```text
//! outs = λxs d. .. Cons (Int → Int) (λt. add d t) ..      all = λos n. .. all r (f n) ..
//! ```
//! becomes, with `data F = F0 Int`,
//! ```text
//! outs' = λxs d. .. Cons F (F0 d) ..       all' = λos n. .. all' r (match f { F0 d ↦ add d n }) ..
//! ```
//!
//! **Types.** Types are read in two ways. For a parameter, an answer or a `let` a function
//! type stays one. What is stored has the data type in its place: the field of a constructor,
//! the half of a pair, and a type that is given as an argument, as in `List (Int → Int)`. A
//! data type with such a field gets a second family. A parameter whose value is stored, or
//! that a stored function uses, is read as stored too.
//!
//! **What is taken together.** All stored functions of one type have one family, wherever
//! they are stored. A type that this does not work for is left as it is ([`Stop::LeaveOut`]),
//! with each type whose functions use one of that type.
//!
//! **What is checked.** The kernel checks every new family and definition. That the call of each
//! stored value is the function that stood in its place is a comparison of the two texts
//! ([`Rewriting::agree`]). That the same was done in every place follows from the types only.
//!
//! **Arguments.** A function can compute between two of its arguments. Its type is split there:
//! what the function answers after the first arguments is data in turn, and the later ones are
//! given to that. So each argument stands once, and is computed where the program has it. A
//! program that cannot be written so gets the form without the split. There a later argument
//! stands in the arm of each function, and calls inside such arguments multiply.
//!
//! **Ways back.** A split type and a `let` that binds data are choices that can turn out wrong,
//! for a program that needs neither. So after a try that does not work the next one goes
//! without them ([`Before::go_back`]).

use ken_kernel::{
    admit_pending, check, convert, convert_type, declare_inductive, declare_postulate,
    stage_placeholders, LevelVar,
};
use ken_kernel::{CtorSpec, InductiveSpec};
use std::collections::HashSet;

use super::kept_functions::nodes_written_out;
use super::taken_apart::is_function_type;
use super::*;

/// The most functions that one type may have. A type with more is left as it is.
const MOST_FUNCTIONS: usize = 64;

/// The most nodes that the functions of one type may have together, as they are written for a
/// call. Each call holds all of them, and each of them the calls of the next type, so types
/// whose functions use each other in a row would otherwise make a program of any size. With
/// more, the type is left out, and if one of its functions calls one of another type, the
/// program is not written again. That also refuses a program in which such a type would be
/// gone before it runs. The largest sum in a program that was written to do something was 120,
/// and 17 in `tee`.
const MOST_NODES: usize = 500;

/// The program written again.
pub(crate) struct WithStoredFunctions {
    /// The declarations of the program, and the new ones behind them.
    pub(crate) env: GlobalEnv,
    /// The body of `main`, whose type is the one it had.
    pub(crate) main: Term,
    /// Each new family and definition, with the one that it is a form of.
    pub(crate) forms: Vec<(GlobalId, GlobalId)>,
    /// The families of the stored functions.
    pub(crate) functions: Vec<GlobalId>,
}

/// A program to be written again.
#[derive(Clone, Copy)]
pub(crate) struct Storing<'a> {
    pub(crate) env: &'a GlobalEnv,
    pub(crate) main: GlobalId,
    /// Whether a compiled library gives this declaration.
    pub(crate) of_library: &'a dyn Fn(GlobalId) -> bool,
    /// Whether the compiler knows this family, so that it can have no second one.
    pub(crate) of_compiler: &'a dyn Fn(GlobalId) -> bool,
}

/// A type of stored functions. Nothing in it is open, and no answer depends on an argument.
#[derive(Clone)]
struct FunctionType {
    ty: Term,
    domains: Vec<Term>,
    result: Term,
}

/// A stored function: the types of the values that it uses, and the function in their scope.
/// The types are closed.
#[derive(Clone, PartialEq, Eq)]
struct Function {
    fields: Vec<Term>,
    body: Term,
}

/// Why a round ends before the program is written.
enum Stop {
    /// It does not work for the type with this number.
    LeaveOut(usize),
    /// The value of this parameter is stored.
    Parameter(GlobalId, usize),
    /// The value of a `let` with this value is stored, and it is no name for a function that
    /// is written out.
    Binding(Term),
    /// A stored function of the type with this number uses one of this type.
    Uses(usize, Term),
    /// A function of the type with this number computes when it has got so many arguments, and
    /// takes more.
    Split(usize, usize),
    /// It does not work at all.
    GiveUp,
}

type Step<T> = Result<T, Stop>;

/// What the rounds have found.
#[derive(Clone, Default)]
struct Found {
    types: Vec<FunctionType>,
    left_out: BTreeSet<usize>,
    parameters: BTreeSet<(GlobalId, usize)>,
    /// The values of each `let` that binds data in place of a function. Two with the same text
    /// are treated alike, and a use as a function calls what is bound.
    bindings: HashSet<Term>,
    /// The types whose functions are data again after so many arguments, with the number of
    /// the type of what is left.
    split: BTreeMap<usize, (usize, usize)>,
    /// The program could not be written with split types.
    never_splits: bool,
    /// The program could not be written with a `let` that binds data in place of a function.
    never_binds: bool,
}

/// What was found before the first choice that can turn out wrong.
#[derive(Default)]
struct Before {
    split: Option<Found>,
    binding: Option<Found>,
}

impl Before {
    /// What to go on with after a try that did not work: first without split types, then
    /// without bound names. So a choice never costs a program that has a form without it.
    fn go_back(&mut self) -> Option<Found> {
        if let Some(mut found) = self.split.take() {
            found.never_splits = true;
            // What was found with a split type does not hold without it.
            self.binding.take_if(|found| !found.split.is_empty());
            return Some(found);
        }
        let mut found = self.binding.take()?;
        found.never_binds = true;
        Some(found)
    }
}

impl Found {
    /// What `stop` asks for, for the next round. An error if nothing is left to try, or if only
    /// a type less is. `before` gets what was found before the first split or bound name.
    fn take_in(&mut self, env: &GlobalEnv, stop: Stop, before: &mut Before) -> Step<()> {
        let is_new = match stop {
            Stop::LeaveOut(_) | Stop::GiveUp => return Err(stop),
            Stop::Parameter(id, at) => self.parameters.insert((id, at)),
            Stop::Binding(value) => {
                before.binding.get_or_insert_with(|| self.clone());
                self.bindings.insert(value)
            }
            Stop::Uses(by, ty) => {
                let one = as_function_type(env, &ty);
                match one.filter(|_| self.number_of(env, &ty).is_none()) {
                    Some(one) => self.types.push(one),
                    // One that is left out, or cannot be stored.
                    None => return Err(Stop::LeaveOut(by)),
                }
                true
            }
            Stop::Split(i, given) => {
                before.split.get_or_insert_with(|| self.clone());
                let one = &self.types[i];
                let rest = arrows(&one.domains[given..], &one.result);
                let number = match self.number_of(env, &rest) {
                    Some(number) => number,
                    None => {
                        let rest = as_function_type(env, &rest).ok_or(Stop::GiveUp)?;
                        self.types.push(rest);
                        self.types.len() - 1
                    }
                };
                self.split.insert(i, (given, number)).is_none()
            }
        };
        is_new.then_some(()).ok_or(Stop::GiveUp)
    }

    /// The number of the closed function type `ty`, also if it is left out.
    fn number_of(&self, env: &GlobalEnv, ty: &Term) -> Option<usize> {
        let ctx = Context::new();
        let same = |one: &FunctionType| one.ty == *ty || convert_type(env, &ctx, &one.ty, ty);
        self.types.iter().position(same)
    }
}

/// Where a variable comes from.
#[derive(Clone)]
enum Origin {
    Parameter(GlobalId, usize),
    /// A `let` with this value, in the scope in front of it.
    Let(Term),
    Other,
}

/// The variables in scope, with their types before and after.
#[derive(Clone, Default)]
struct Scopes {
    old: Context,
    new: Context,
    from: Vec<Origin>,
    changed: Vec<bool>,
}

impl Scopes {
    fn push(&mut self, old: Term, new: Term, from: Origin) {
        self.changed.push(old != new);
        self.old.push(old);
        self.new.push(new);
        self.from.push(from);
    }

    fn truncate(&mut self, depth: usize) {
        self.old.truncate(depth);
        self.new.truncate(depth);
        self.from.truncate(depth);
        self.changed.truncate(depth);
    }

    fn at<'s, T>(&self, all: &'s [T], i: usize) -> &'s T {
        &all[all.len() - 1 - i]
    }

    /// The type of variable `i` in the whole scope.
    fn type_of(ctx: &Context, i: usize) -> Option<Term> {
        ctx.lookup(i).map(|ty| weaken(ty, i as i64 + 1))
    }

    /// Whether `t` reads a variable whose type has changed.
    fn reads_changed(&self, t: &Term, bound: usize) -> bool {
        match t {
            Term::Var(i) => *i >= bound && *self.at(&self.changed, i - bound),
            Term::Lam(a, b) | Term::Pi(a, b) | Term::Sigma(a, b) => {
                self.reads_changed(a, bound) || self.reads_changed(b, bound + 1)
            }
            Term::Let { ty, val, body } => {
                self.reads_changed(ty, bound)
                    || self.reads_changed(val, bound)
                    || self.reads_changed(body, bound + 1)
            }
            t => t
                .children()
                .into_iter()
                .any(|t| self.reads_changed(t, bound)),
        }
    }
}

/// `t` without the ascriptions around it.
fn bare(mut t: &Term) -> &Term {
    while let Term::Ascript(inner, _) = t {
        t = inner;
    }
    t
}

fn is_sort(ty: &Term) -> bool {
    matches!(ty, Term::Type(_) | Term::Omega(_))
}

/// Whether the values of this declared type are types.
fn answers_type(mut ty: &Term) -> bool {
    while let Term::Pi(_, codomain) = ty {
        ty = codomain;
    }
    is_sort(ty)
}

/// The type of functions from `domains` to `result`, which are all closed.
fn arrows(domains: &[Term], result: &Term) -> Term {
    let domains = domains.iter().rev();
    domains.fold(result.clone(), |rest, domain| {
        Term::pi(domain.clone(), rest)
    })
}

/// The function `f` with the argument `arg`, which is computed where `f` takes it.
fn with_argument(f: Term, arg: &Term) -> Term {
    match f {
        Term::Lam(_, body) if is_atom(arg) => subst0(&body, arg),
        Term::Lam(domain, body) => let_(*domain, arg.clone(), *body),
        Term::Let { ty, val, body } => let_(*ty, *val, with_argument(*body, &weaken(arg, 1))),
        Term::Ascript(f, _) => with_argument(*f, arg),
        f => Term::app(f, arg.clone()),
    }
}

/// Whether `a` and `b` are the same text, apart from what is only a type: the domain of a `λ`,
/// the type of a `let`, the motive and the parameters of a match, and ascriptions.
fn is_same_text(a: &Term, b: &Term) -> bool {
    let all = |a: &[Term], b: &[Term]| {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_same_text(a, b))
    };
    match (bare(a), bare(b)) {
        (Term::Lam(_, a), Term::Lam(_, b)) => is_same_text(a, b),
        (Term::App(f, a), Term::App(g, b)) => is_same_text(f, g) && is_same_text(a, b),
        (Term::Pair(a, b), Term::Pair(c, d)) => is_same_text(a, c) && is_same_text(b, d),
        (Term::Proj1(a), Term::Proj1(b)) | (Term::Proj2(a), Term::Proj2(b)) => is_same_text(a, b),
        (
            Term::Let { val, body, .. },
            Term::Let {
                val: other,
                body: rest,
                ..
            },
        ) => is_same_text(val, other) && is_same_text(body, rest),
        (
            Term::Elim {
                fam,
                methods,
                indices,
                scrut,
                ..
            },
            Term::Elim {
                fam: other,
                methods: arms,
                indices: at,
                scrut: of,
                ..
            },
        ) => fam == other && all(methods, arms) && all(indices, at) && is_same_text(scrut, of),
        // Everything else is compared whole, with the types in it.
        (a, b) => a == b,
    }
}

/// A term that stands for a value at once: naming it twice computes nothing twice.
fn is_atom(t: &Term) -> bool {
    match bare(t) {
        Term::Var(_) | Term::IntLit(_) | Term::Constructor { .. } => true,
        _ => false,
    }
}

/// The function type `ty`, if its values can be stored as data.
fn as_function_type(env: &GlobalEnv, ty: &Term) -> Option<FunctionType> {
    let ctx = Context::new();
    if has_free_var(ty, 0)
        || !matches!(whnf(env, &ctx, ty), Term::Pi(..))
        || !is_function_type(env, &ctx, ty)
        || is_omega_classified(env, &ctx, ty).unwrap_or(true)
    {
        return None;
    }
    let mut domains = Vec::new();
    let mut rest = whnf(env, &ctx, ty);
    while let Term::Pi(domain, codomain) = rest {
        if mentions_any(&codomain, 0, 1) || is_sort(&whnf(env, &ctx, &domain)) {
            return None;
        }
        domains.push(*domain);
        rest = whnf_of_result(env, &shift(&codomain, -1, 0));
    }
    Some(FunctionType {
        ty: ty.clone(),
        domains,
        result: rest,
    })
}

/// `ty` itself, unless it is a function type under a name.
fn whnf_of_result(env: &GlobalEnv, ty: &Term) -> Term {
    match whnf(env, &Context::new(), ty) {
        function @ Term::Pi(..) => function,
        _ => ty.clone(),
    }
}

/// How many arguments the function `id` waits for before it computes anything.
fn waits_for(env: &GlobalEnv, id: GlobalId) -> usize {
    match env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => {
            let (mut t, mut count) = (bare(body), 0);
            while let Term::Lam(_, inner) = t {
                (t, count) = (bare(inner), count + 1);
            }
            count
        }
        Some(Decl::Primitive { ty, .. }) => leading_arrows(ty),
        _ => 0,
    }
}

/// The declared type of `id`.
fn declared_type(env: &GlobalEnv, id: GlobalId) -> Option<Term> {
    env.const_type(id).map(|(_, ty)| ty)
}

/// Writes the program again. `None` if it stores no function, or if it does not work for
/// any type of those that it stores.
pub(crate) fn with_stored_functions(program: Storing<'_>) -> Option<WithStoredFunctions> {
    let mut found = Found {
        types: stored_types(&program),
        ..Found::default()
    };
    let mut before = Before::default();
    loop {
        if found.left_out.len() == found.types.len() {
            return None;
        }
        let stop = match Rewriting::program(program, &found) {
            Ok(written) => return Some(written),
            Err(stop) => stop,
        };
        let Err(stop) = found.take_in(program.env, stop, &mut before) else {
            continue;
        };
        if let Some(back) = before.go_back() {
            found = back;
            continue;
        }
        let Stop::LeaveOut(i) = stop else {
            return None;
        };
        found.left_out.insert(i);
        found.parameters.clear();
        found.bindings.clear();
    }
}

/// Whether the program stores a function, so that [`with_stored_functions`] may have
/// another form of it.
pub(crate) fn stores_functions(program: Storing<'_>) -> bool {
    !stored_types(&program).is_empty()
}

/// The function types that a data type of the running program has in a field or for an
/// argument.
fn stored_types(program: &Storing<'_>) -> Vec<FunctionType> {
    let env = program.env;
    let mut types = Vec::<FunctionType>::new();
    let mut seen = BTreeSet::from([program.main]);
    let mut pending = vec![program.main];
    let mut families = BTreeSet::new();
    while let Some(id) = pending.pop() {
        let Some(Decl::Transparent { ty, body, .. }) = env.lookup(id) else {
            continue;
        };
        if (program.of_library)(id) {
            continue;
        }
        let mut names = BTreeSet::new();
        named_constants(body, &mut names);
        pending.extend(names.into_iter().filter(|id| seen.insert(*id)));
        stored_in(env, ty, &mut families, &mut types);
        stored_in(env, body, &mut families, &mut types);
    }
    types
}

/// Adds the function types that are stored in values of the types that `t` names.
fn stored_in(
    env: &GlobalEnv,
    t: &Term,
    families: &mut BTreeSet<GlobalId>,
    types: &mut Vec<FunctionType>,
) {
    let mut add = |ty: &Term| add_stored(env, ty, types);
    let mut fields = Vec::new();
    match t {
        Term::App(..) => {
            let (head, args) = peel_app(t);
            if matches!(head, Term::IndFormer { .. } | Term::Constructor { .. }) {
                args.iter().for_each(&mut add);
            }
        }
        Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
            let of = env.constructor(*id).map(|(family, _)| family);
            if let Some(family) = of.or_else(|| env.inductive(*id)) {
                if families.insert(family.id) {
                    fields.extend(family.constructors.iter().flat_map(|c| c.args.clone()));
                    fields.iter().for_each(&mut add);
                }
            }
        }
        _ => {}
    }
    for t in fields.iter().chain(t.children()) {
        stored_in(env, t, families, types);
    }
}

/// Adds `ty` if it is a function type, and the function types among the halves of its
/// values if they are pairs.
fn add_stored(env: &GlobalEnv, ty: &Term, types: &mut Vec<FunctionType>) {
    let ctx = Context::new();
    if matches!(bare(ty), Term::Sigma(..)) || is_written_type(env, ty) {
        if let Term::Sigma(first, second) = whnf(env, &ctx, ty) {
            add_stored(env, &first, types);
            add_stored(env, &second, types);
        } else if let Some(ty) = as_function_type(env, ty) {
            let same =
                |one: &FunctionType| one.ty == ty.ty || convert_type(env, &ctx, &one.ty, &ty.ty);
            if !types.iter().any(same) {
                types.push(ty);
            }
        }
    }
}

/// Whether `t` is a closed type that may be a function type, from how it is written. So no
/// value is computed to find out.
fn is_written_type(env: &GlobalEnv, t: &Term) -> bool {
    match bare(t) {
        Term::Pi(..) => !has_free_var(t, 0),
        t => match application_head(t) {
            Term::Const { id, .. } => {
                declared_type(env, *id).is_some_and(|ty| answers_type(&ty)) && !has_free_var(t, 0)
            }
            _ => false,
        },
    }
}

/// One round over the program.
struct Rewriting<'a> {
    program: Storing<'a>,
    found: &'a Found,
    /// With the new declarations.
    env: GlobalEnv,
    /// The families and the definitions that change.
    changed_families: BTreeSet<GlobalId>,
    changed: BTreeSet<GlobalId>,
    /// Those of `changed` that run, and so get a second form.
    definitions: Vec<GlobalId>,
    /// The second form of each family, as far as there is one yet.
    families: BTreeMap<GlobalId, GlobalId>,
    constants: BTreeMap<GlobalId, GlobalId>,
    /// The family of each type of functions.
    kept: Vec<Option<GlobalId>>,
    /// The functions of each type.
    functions: Vec<Vec<Function>>,
    /// Stands for anything while the functions are being collected.
    hole: Option<GlobalId>,
    asked: RefCell<HashMap<Term, Option<usize>>>,
    /// The families that are being made.
    open_families: Vec<GlobalId>,
    open_kept: Vec<usize>,
    /// The types whose functions are being written for a call.
    open_calls: Vec<usize>,
    /// The types whose functions are called in what is being written.
    calls: BTreeSet<usize>,
    /// The same for each function of a type.
    calls_of: BTreeMap<(usize, usize), BTreeSet<usize>>,
    written: HashMap<(usize, usize), Term>,
    /// Each stored value with the number of its type, and the function that stood there.
    places: Vec<(Scopes, usize, Term, Term)>,
    /// Everything is written, and the places are being checked.
    checks_places: bool,
}

impl<'a> Rewriting<'a> {
    fn new(program: Storing<'a>, found: &'a Found, functions: Option<Vec<Vec<Function>>>) -> Self {
        let collects = functions.is_none();
        let mut env = program.env.clone();
        let hole = collects.then(|| {
            // (a : Type) → a
            let any = Term::pi(Term::Type(Level::Zero), Term::var(0));
            declare_postulate(&mut env, "anything".into(), Vec::new(), any).expect("a type")
        });
        Self {
            program,
            found,
            env,
            changed_families: BTreeSet::new(),
            changed: BTreeSet::new(),
            definitions: Vec::new(),
            families: BTreeMap::new(),
            constants: BTreeMap::new(),
            kept: vec![None; found.types.len()],
            functions: functions.unwrap_or_else(|| vec![Vec::new(); found.types.len()]),
            hole,
            asked: RefCell::default(),
            open_families: Vec::new(),
            open_kept: Vec::new(),
            open_calls: Vec::new(),
            calls: BTreeSet::new(),
            calls_of: BTreeMap::new(),
            written: HashMap::new(),
            places: Vec::new(),
            checks_places: false,
        }
    }

    fn program(program: Storing<'a>, found: &'a Found) -> Step<WithStoredFunctions> {
        let (mut round, main) = Self::declared(program, found)?;
        let agree = round.agree()?;
        // With a split type the texts can differ in a right program: a stored function that
        // holds one of such a type calls it in two steps, and the program in one.
        debug_assert!(
            agree || !found.split.is_empty(),
            "a stored function is not the one that stood there"
        );
        if !agree {
            return Err(Stop::GiveUp);
        }
        let forms = round.families.iter().chain(&round.constants);
        Ok(WithStoredFunctions {
            main,
            forms: forms.map(|(old, new)| (*new, *old)).collect(),
            functions: round.kept.iter().flatten().copied().collect(),
            env: round.env,
        })
    }

    /// The round with every new declaration, and the body of `main`.
    fn declared(program: Storing<'a>, found: &'a Found) -> Step<(Self, Term)> {
        let mut first = Self::new(program, found, None);
        first.find_what_changes()?;
        let calls = first.collect()?;
        let order = first.order(&calls)?;
        let functions = std::mem::take(&mut first.functions);
        let mut second = Self::new(program, found, Some(functions));
        second.changed_families = first.changed_families;
        second.changed = first.changed;
        second.definitions = first.definitions;
        second.calls_of = first.calls_of;
        let main = second.write(&order)?;
        Ok((second, main))
    }

    fn is_open(&self, i: usize) -> bool {
        !self.found.left_out.contains(&i)
    }

    /// The number of the closed function type `ty`, if its values are stored as data.
    fn kept_type(&self, ty: &Term) -> Option<usize> {
        if !is_written_type(self.program.env, ty) {
            return None;
        }
        if let Some(known) = self.asked.borrow().get(ty) {
            return *known;
        }
        let (env, ctx) = (self.program.env, Context::new());
        let is_function = matches!(whnf(env, &ctx, ty), Term::Pi(..));
        let number = self.found.types.iter().enumerate().position(|(i, one)| {
            is_function
                && self.is_open(i)
                && (one.ty == *ty || convert_type(env, &ctx, &one.ty, ty))
        });
        self.asked.borrow_mut().insert(ty.clone(), number);
        number
    }

    /// Whether `t` names something that changes.
    fn mentions(&self, t: &Term) -> bool {
        let is_kept = |t: &Term| self.kept_type(t).is_some();
        match t {
            Term::IndFormer { id, .. } => self.changed_families.contains(id),
            Term::Constructor { id, .. } => {
                let family = self
                    .program
                    .env
                    .constructor(*id)
                    .map(|(family, _)| family.id);
                family.is_some_and(|id| self.changed_families.contains(&id))
            }
            Term::Const { id, .. } => self.changed.contains(id),
            Term::App(_, a) if is_kept(a) => true,
            Term::Sigma(a, b) if is_kept(a) || is_kept(b) => true,
            t => t.children().into_iter().any(|t| self.mentions(t)),
        }
    }

    fn touches(&self, scopes: &Scopes, t: &Term) -> bool {
        self.mentions(t) || scopes.reads_changed(t, 0)
    }

    /// Whether the new type `ty` names a family of the new program.
    fn is_new(&self, ty: &Term) -> bool {
        matches!(ty, Term::IndFormer { id, .. } if self.program.env.inductive(*id).is_none())
            || ty.children().into_iter().any(|ty| self.is_new(ty))
    }

    /// The type of functions that `t` cannot be written for.
    fn blame(&self, t: &Term) -> Stop {
        self.kept_in(t, &mut BTreeSet::new())
            .map_or(Stop::GiveUp, Stop::LeaveOut)
    }

    fn kept_in(&self, t: &Term, asked: &mut BTreeSet<GlobalId>) -> Option<usize> {
        let env = self.program.env;
        if let Some(i) = self.kept_type(t) {
            return Some(i);
        }
        if let Some(i) = self.kept.iter().position(
            |kept| matches!((t, kept), (Term::IndFormer { id, .. }, Some(kept)) if id == kept),
        ) {
            return Some(i);
        }
        match t {
            Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
                let of = env.constructor(*id).map(|(family, _)| family);
                let family = of.or_else(|| env.inductive(*id))?;
                if !asked.insert(family.id) {
                    return None;
                }
                let mut fields = family.constructors.iter().flat_map(|c| &c.args);
                fields.find_map(|field| self.kept_in(field, asked))
            }
            Term::Const { id, .. } if self.changed.contains(id) && asked.insert(*id) => {
                let in_type = declared_type(env, *id).and_then(|ty| self.kept_in(&ty, asked));
                in_type.or_else(|| match env.lookup(*id) {
                    Some(Decl::Transparent { body, .. }) => self.kept_in(body, asked),
                    _ => None,
                })
            }
            t => t
                .children()
                .into_iter()
                .find_map(|t| self.kept_in(t, asked)),
        }
    }

    /// Fills `changed_families` and `changed`.
    fn find_what_changes(&mut self) -> Step<()> {
        let env = self.program.env;
        let (mut constants, mut families) = (BTreeSet::new(), BTreeSet::new());
        let mut pending = vec![Term::const_(self.program.main, Vec::new())];
        while let Some(t) = pending.pop() {
            match &t {
                Term::Const { id, .. } if constants.insert(*id) => {
                    pending.extend(declared_type(env, *id));
                    if let Some(Decl::Transparent { body, .. }) = env.lookup(*id) {
                        pending.push(body.clone());
                    }
                }
                Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
                    let of = env.constructor(*id).map(|(family, _)| family);
                    if let Some(family) = of.or_else(|| env.inductive(*id)) {
                        if families.insert(family.id) {
                            pending.extend(family.params.iter().chain(&family.indices).cloned());
                            pending.extend(family.constructors.iter().flat_map(|c| c.args.clone()));
                        }
                    }
                }
                _ => {}
            }
            pending.extend(t.children().into_iter().cloned());
        }
        constants.remove(&self.program.main);
        loop {
            let before = (self.changed_families.len(), self.changed.len());
            for id in &families {
                let family = env.inductive(*id).expect("a family of the program");
                let mut fields = family.constructors.iter().flat_map(|c| &c.args);
                if fields.any(|field| self.kept_type(field).is_some() || self.mentions(field)) {
                    self.changed_families.insert(*id);
                }
            }
            for id in &constants {
                let changes = self.found.parameters.iter().any(|(of, _)| of == id)
                    || declared_type(env, *id).is_some_and(|ty| self.mentions(&ty))
                    || matches!(env.lookup(*id), Some(Decl::Transparent { body, .. })
                        if self.mentions(body));
                if changes {
                    self.changed.insert(*id);
                }
            }
            if before == (self.changed_families.len(), self.changed.len()) {
                break;
            }
        }
        for id in &self.changed_families {
            if (self.program.of_compiler)(*id) || (self.program.of_library)(*id) {
                return Err(self.blame(&Term::indformer(*id, Vec::new())));
            }
        }
        for id in self.changed.iter().filter(|id| !self.of_types(**id)) {
            let is_own = matches!(env.lookup(*id), Some(Decl::Transparent { level_params, .. })
                if level_params.is_empty() && !(self.program.of_library)(*id));
            if !is_own {
                return Err(self.blame(&Term::const_(*id, Vec::new())));
            }
        }
        self.definitions = self.running();
        // A function type that names the family in whose field it stands.
        for (i, one) in self.found.types.iter().enumerate() {
            if self.is_open(i) && self.names_itself(i, &one.ty, &mut BTreeSet::new()) {
                return Err(Stop::LeaveOut(i));
            }
        }
        Ok(())
    }

    /// Whether `id` is a type, or a function that answers one.
    fn of_types(&self, id: GlobalId) -> bool {
        declared_type(self.program.env, id).is_some_and(|ty| answers_type(&ty))
    }

    /// Whether a family that `t` names has the function type `i` in a field.
    fn names_itself(&self, i: usize, t: &Term, asked: &mut BTreeSet<GlobalId>) -> bool {
        if let Term::IndFormer { id, .. } = t {
            let family = self.program.env.inductive(*id);
            if !self.changed_families.contains(id) || !asked.insert(*id) {
                return false;
            }
            let mut fields = family
                .into_iter()
                .flat_map(|f| &f.constructors)
                .flat_map(|c| &c.args);
            return fields.any(|field| {
                self.kept_type(field) == Some(i) || self.names_itself(i, field, asked)
            });
        }
        t.children().into_iter().any(|t| {
            matches!(t, Term::App(_, a) if self.kept_type(a) == Some(i))
                || self.names_itself(i, t, asked)
        })
    }

    // ----- types -----

    /// The family of the stored functions of type `i`.
    fn kept_family(&mut self, i: usize) -> Step<Term> {
        if let Some(id) = self.kept[i] {
            return Ok(Term::indformer(id, Vec::new()));
        }
        if self.open_kept.contains(&i) {
            return Err(Stop::LeaveOut(i));
        }
        self.open_kept.push(i);
        let constructors = if self.hole.is_some() {
            vec![Vec::new()]
        } else {
            let fields = self.functions[i].iter().map(|f| f.fields.clone());
            let fields: Vec<_> = fields.collect();
            let mut constructors = Vec::new();
            for fields in fields {
                let mut args = Vec::new();
                for field in fields {
                    let field = self.ty(&mut Scopes::default(), &field, true)?;
                    let sort = infer_node(&self.env, &Context::new(), &field);
                    if sort != Ok(Term::Type(Level::Zero)) {
                        return Err(Stop::LeaveOut(i));
                    }
                    args.push(field);
                }
                constructors.push(args);
            }
            constructors
        };
        self.open_kept.pop();
        let spec = |args| CtorSpec {
            args,
            target_indices: Vec::new(),
        };
        let id = declare_inductive(&mut self.env, |_| InductiveSpec {
            level_params: Vec::new(),
            params: Vec::new(),
            indices: Vec::new(),
            level: Level::Zero,
            constructors: constructors.into_iter().map(spec).collect(),
        })
        .map_err(|_| Stop::LeaveOut(i))?;
        self.kept[i] = Some(id);
        Ok(Term::indformer(id, Vec::new()))
    }

    /// The family that stands for `id`.
    fn family(&mut self, id: GlobalId) -> Step<GlobalId> {
        if !self.changed_families.contains(&id) || self.open_families.last() == Some(&id) {
            return Ok(id);
        }
        if let Some(new) = self.families.get(&id) {
            return Ok(*new);
        }
        let blame = self.blame(&Term::indformer(id, Vec::new()));
        if self.open_families.contains(&id) {
            return Err(blame);
        }
        let family = self.program.env.inductive(id).expect("it changes").clone();
        self.open_families.push(id);
        let mut scopes = Scopes::default();
        for param in family.params.iter().chain(&family.indices) {
            if self.mentions(param) {
                return Err(blame);
            }
        }
        for param in &family.params {
            scopes.push(param.clone(), param.clone(), Origin::Other);
        }
        let depth = family.params.len();
        let mut constructors = Vec::new();
        for constructor in &family.constructors {
            let mut args = Vec::new();
            for field in &constructor.args {
                let new = self.ty(&mut scopes, field, true)?;
                scopes.push(field.clone(), new.clone(), Origin::Other);
                args.push(new);
            }
            let indices = &constructor.target_indices;
            if indices.iter().any(|t| self.touches(&scopes, t)) {
                return Err(blame);
            }
            scopes.truncate(depth);
            constructors.push((args, indices.clone()));
        }
        self.open_families.pop();
        let new = declare_inductive(&mut self.env, |new| InductiveSpec {
            level_params: family.level_params.clone(),
            params: family.params.clone(),
            indices: family.indices.clone(),
            level: family.level.clone(),
            constructors: constructors
                .into_iter()
                .map(|(args, target_indices)| CtorSpec {
                    args: args.iter().map(|t| with_family(t, id, new)).collect(),
                    target_indices,
                })
                .collect(),
        })
        .map_err(|_| blame)?;
        self.families.insert(id, new);
        Ok(new)
    }

    /// The type `a`, as the type of something that is `stored` or as another one.
    fn ty(&mut self, scopes: &mut Scopes, a: &Term, stored: bool) -> Step<Term> {
        if stored {
            if let Some(i) = self.kept_type(a) {
                return self.kept_family(i);
            }
        }
        if !self.touches(scopes, a) {
            return Ok(a.clone());
        }
        match a {
            Term::Ascript(a, _) => self.ty(scopes, a, stored),
            Term::Pi(domain, codomain) => {
                let (a, b) = self.under_type(scopes, domain, codomain, false)?;
                Ok(Term::pi(a, b))
            }
            Term::Sigma(first, second) => {
                let (a, b) = self.under_type(scopes, first, second, true)?;
                Ok(Term::sigma(a, b))
            }
            _ => {
                let (head, args) = peel_app(a);
                let head = match head {
                    Term::IndFormer { id, level_args } => Term::IndFormer {
                        id: self.family(id)?,
                        level_args,
                    },
                    Term::Const { id, .. } if !self.changed.contains(&id) => head,
                    Term::Var(_) => head,
                    _ => {
                        let reduced = whnf(self.program.env, &scopes.old, a);
                        if reduced == *a {
                            return Err(self.blame(a));
                        }
                        return self.ty(scopes, &reduced, stored);
                    }
                };
                let of = self.inferred(scopes, &head)?;
                Ok(self.applied(scopes, head, of, &args)?.0)
            }
        }
    }

    fn under_type(
        &mut self,
        scopes: &mut Scopes,
        a: &Term,
        b: &Term,
        stored: bool,
    ) -> Step<(Term, Term)> {
        let depth = scopes.old.len();
        let new = self.ty(scopes, a, stored)?;
        scopes.push(a.clone(), new.clone(), Origin::Other);
        let b = self.ty(scopes, b, stored);
        scopes.truncate(depth);
        Ok((new, b?))
    }

    /// The types of the parameters of the functions of type `i`, and of their answer.
    fn signature(&mut self, i: usize) -> Step<(Vec<Term>, Term)> {
        let one = self.found.types[i].clone();
        let mut scopes = Scopes::default();
        let split = self.found.split.get(&i);
        let domains = one.domains.iter();
        let domains = domains.take(split.map_or(one.domains.len(), |(given, _)| *given));
        let domains = domains.map(|domain| self.ty(&mut scopes, domain, false));
        let domains = domains.collect::<Step<Vec<_>>>()?;
        let answer = match split {
            Some((_, rest)) => self.kept_family(*rest)?,
            None => self.ty(&mut scopes, &one.result, false)?,
        };
        Ok((domains, answer))
    }

    /// The type of the functions of type `i` that have got `given` arguments.
    fn rest_of(&mut self, i: usize, given: usize) -> Step<Term> {
        let (domains, result) = self.signature(i)?;
        let domains = domains.into_iter().skip(given).rev();
        Ok(domains.fold(result, |rest, domain| Term::pi(domain, weaken(&rest, 1))))
    }

    /// The type of the new term `t`.
    fn inferred(&self, scopes: &Scopes, t: &Term) -> Step<Term> {
        infer_node(&self.env, &scopes.new, t).map_err(|_| self.blame(t))
    }

    fn whnf(&self, scopes: &Scopes, ty: &Term) -> Term {
        whnf(&self.env, &scopes.new, ty)
    }

    /// The number of the type whose stored functions have the new type `ty`.
    fn is_kept(&self, ty: &Term) -> Option<usize> {
        let Term::IndFormer { id, .. } = ty else {
            return None;
        };
        self.kept.iter().position(|kept| *kept == Some(*id))
    }

    // ----- terms -----

    /// The term `e` at the new type `expected`.
    fn check(&mut self, scopes: &mut Scopes, e: &Term, expected: &Term) -> Step<Term> {
        let whole = self.whnf(scopes, expected);
        if let Some(i) = self.is_kept(&whole) {
            return self.store(scopes, e, i);
        }
        if is_sort(&whole) {
            return self.ty(scopes, e, true);
        }
        // Where the type is new, a term that names nothing new is written again too: a `λ`
        // can take a stored function then.
        if !self.touches(scopes, e) && !self.is_new(expected) {
            return Ok(e.clone());
        }
        let depth = scopes.old.len();
        match (e, whole) {
            (Term::Ascript(e, _), _) => self.check(scopes, e, expected),
            (Term::Lam(old, body), Term::Pi(domain, codomain)) => {
                scopes.push((**old).clone(), (*domain).clone(), Origin::Other);
                let body = self.check(scopes, body, &codomain);
                scopes.truncate(depth);
                Ok(Term::lam(*domain, body?))
            }
            (Term::Pair(a, b), Term::Sigma(first, second)) => {
                let a = self.check(scopes, a, &first)?;
                let b = self.check(scopes, b, &subst0(&second, &a))?;
                Ok(Term::pair(a, b))
            }
            (Term::Let { ty, val, body }, _) => {
                if let Some(e) = self.with_arguments_named(scopes, (ty, val, body))? {
                    return self.check(scopes, &e, expected);
                }
                let (ty, val) = self.bound(scopes, ty, val)?;
                let body = self.check(scopes, body, &weaken(expected, 1));
                scopes.truncate(depth);
                Ok(let_(ty, val, body?))
            }
            (Term::Elim { .. }, _) => Ok(self.matched(scopes, e, Some(expected))?.0),
            (Term::App(..), _) if matches!(application_head(e), Term::Lam(..)) => {
                let (head, args) = peel_app(e);
                self.check(scopes, &redex_as_let(&head, &args), expected)
            }
            _ => {
                let (t, ty) = self.infer(scopes, e)?;
                self.coerce(scopes, t, &ty, expected)
            }
        }
    }

    /// `let f : ty = val in body`, where `val` is a name with arguments that compute something:
    /// they are bound in front, in their order, so that `f` can be written at each use and they
    /// are computed once.
    fn with_arguments_named(
        &self,
        scopes: &Scopes,
        (ty, val, body): (&Term, &Term, &Term),
    ) -> Step<Option<Term>> {
        if !self.is_value(val) || self.is_free(val) {
            return Ok(None);
        }
        let env = self.program.env;
        let (head, args) = peel_app(bare(val));
        let mut of = infer_node(env, &scopes.old, &head).map_err(|_| self.blame(val))?;
        let (mut named, mut places) = (Vec::new(), Vec::new());
        for arg in &args {
            let Term::Pi(domain, codomain) = whnf(env, &scopes.old, &of) else {
                return Err(self.blame(val));
            };
            of = subst0(&codomain, arg);
            let computes = !self.computes_nothing(arg);
            places.push(computes.then_some(named.len()));
            if computes {
                named.push((*domain, arg.clone()));
            }
        }
        let count = named.len();
        let inside = |t: &Term| weaken(t, count as i64);
        let given = args.iter().zip(places);
        let val = given.fold(inside(&head), |f, (arg, place)| {
            let arg = place.map_or_else(|| inside(arg), |at| Term::var(count - 1 - at));
            Term::app(f, arg)
        });
        let last = let_(inside(ty), val, shift(body, count as i64, 1));
        let named = named.into_iter().enumerate().rev();
        Ok(Some(named.fold(last, |rest, (at, (domain, arg))| {
            let_(weaken(&domain, at as i64), weaken(&arg, at as i64), rest)
        })))
    }

    /// Binds `val : ty`, and answers both.
    fn bound(&mut self, scopes: &mut Scopes, ty: &Term, val: &Term) -> Step<(Term, Term)> {
        let stored = self.found.bindings.contains(val);
        let new = self.ty(scopes, ty, stored)?;
        let value = self.check(scopes, val, &new)?;
        scopes.push(ty.clone(), new.clone(), Origin::Let(val.clone()));
        Ok((new, value))
    }

    /// `t : ty` where `expected` is asked for. A stored function becomes the function that
    /// calls it.
    fn coerce(&mut self, scopes: &Scopes, t: Term, ty: &Term, expected: &Term) -> Step<Term> {
        if ty == expected {
            return Ok(t);
        }
        let (found, asked) = (self.whnf(scopes, ty), self.whnf(scopes, expected));
        let kept = self.is_kept(&found);
        if convert_type(&self.env, &scopes.new, &found, &asked) {
            return Ok(t);
        }
        // Both forms below are a `λ` around `t`. What `t` computes is computed once, in front.
        let is_function = matches!(asked, Term::Pi(..));
        let takes_one = kept.is_some() || matches!(found, Term::Pi(..));
        if is_function && takes_one && !is_atom(&t) {
            let mut inner = scopes.clone();
            inner.push(found.clone(), found.clone(), Origin::Other);
            let (ty, expected) = (weaken(&found, 1), weaken(&asked, 1));
            let function = self.coerce(&inner, Term::var(0), &ty, &expected)?;
            return Ok(let_(found, t, function));
        }
        if let (Some(i), Term::Pi(domain, codomain)) = (kept, &asked) {
            let call = self.call(i, weaken(&t, 1), vec![Term::var(0)])?;
            let answer = self.rest_of(i, 1)?;
            let mut inner = scopes.clone();
            inner.push((**domain).clone(), (**domain).clone(), Origin::Other);
            // The answer can be a stored function in turn.
            let body = self.coerce(&inner, call, &answer, codomain)?;
            return Ok(Term::lam((**domain).clone(), body));
        }
        // A function that takes or answers a function, where a stored one is given or taken.
        if let (Term::Pi(takes, answers), Term::Pi(given, asked)) = (&found, &asked) {
            let mut inner = scopes.clone();
            inner.push((**takes).clone(), (**given).clone(), Origin::Other);
            let arg = self.coerce(&inner, Term::var(0), &weaken(given, 1), &weaken(takes, 1))?;
            // The answer stands below the argument of the function, and below the given one.
            let answers = subst0(&shift(answers, 1, 1), &arg);
            let body = self.coerce(&inner, Term::app(weaken(&t, 1), arg), &answers, asked)?;
            return Ok(Term::lam((**given).clone(), body));
        }
        Err(match self.blame(&found) {
            Stop::GiveUp => self.blame(&asked),
            stop => stop,
        })
    }

    /// The term `e` and its new type.
    fn infer(&mut self, scopes: &mut Scopes, e: &Term) -> Step<(Term, Term)> {
        if !self.touches(scopes, e) {
            let ty = self.inferred(scopes, e)?;
            return Ok((e.clone(), ty));
        }
        let depth = scopes.old.len();
        match e {
            Term::Var(i) => {
                let ty = Scopes::type_of(&scopes.new, *i).ok_or(Stop::GiveUp)?;
                Ok((e.clone(), ty))
            }
            Term::Const { id, .. } => {
                let id = *self.constants.get(id).ok_or_else(|| self.blame(e))?;
                let ty = declared_type(&self.env, id).ok_or(Stop::GiveUp)?;
                Ok((Term::const_(id, Vec::new()), ty))
            }
            Term::Constructor { id, level_args } => {
                let (family, k) = self.program.env.constructor(*id).ok_or(Stop::GiveUp)?;
                let new = self.family(family.id)?;
                let family = self.env.inductive(new).expect("it was declared");
                let t = Term::Constructor {
                    id: family.constructors[k].id,
                    level_args: level_args.clone(),
                };
                let ty = self.inferred(scopes, &t)?;
                Ok((t, ty))
            }
            Term::App(..) => {
                let (head, args) = peel_app(e);
                if matches!(head, Term::Lam(..)) {
                    return self.infer(scopes, &redex_as_let(&head, &args));
                }
                let (head, ty) = self.infer(scopes, &head)?;
                self.applied(scopes, head, ty, &args)
            }
            Term::Proj1(pair) | Term::Proj2(pair) => {
                let (pair, ty) = self.infer(scopes, pair)?;
                let Term::Sigma(first, second) = self.whnf(scopes, &ty) else {
                    return Err(self.blame(&ty));
                };
                Ok(match e {
                    Term::Proj1(_) => (Term::Proj1(Box::new(pair)), *first),
                    _ => {
                        let ty = subst0(&second, &Term::Proj1(Box::new(pair.clone())));
                        (Term::Proj2(Box::new(pair)), ty)
                    }
                })
            }
            Term::Ascript(e, ty) => {
                let ty = self.ty(scopes, ty, false)?;
                let e = self.check(scopes, e, &ty)?;
                Ok((Term::Ascript(Box::new(e), Box::new(ty.clone())), ty))
            }
            Term::Lam(old, body) => {
                let domain = self.ty(scopes, old, false)?;
                scopes.push((**old).clone(), domain.clone(), Origin::Other);
                let body = self.infer(scopes, body);
                scopes.truncate(depth);
                let (body, ty) = body?;
                Ok((Term::lam(domain.clone(), body), Term::pi(domain, ty)))
            }
            Term::Let { ty, val, body } => {
                if let Some(e) = self.with_arguments_named(scopes, (ty, val, body))? {
                    return self.infer(scopes, &e);
                }
                let (ty, val) = self.bound(scopes, ty, val)?;
                let body = self.infer(scopes, body);
                scopes.truncate(depth);
                let (body, of) = body?;
                let of = subst0(&of, &val);
                Ok((let_(ty, val, body), of))
            }
            Term::Elim { .. } => self.matched(scopes, e, None),
            Term::IndFormer { .. } | Term::Pi(..) | Term::Sigma(..) => {
                let t = self.ty(scopes, e, false)?;
                let ty = self.inferred(scopes, &t)?;
                Ok((t, ty))
            }
            // Equations, and what computes with them, would speak about the function.
            _ => Err(self.blame_scope(scopes, e)),
        }
    }

    /// The type of functions that `e` cannot be written for, also if only a variable of `e`
    /// has it.
    fn blame_scope(&self, scopes: &Scopes, e: &Term) -> Stop {
        match self.blame(e) {
            Stop::GiveUp => {
                let read = (0..scopes.old.len()).filter(|i| mentions_any(e, *i, 1));
                let types = read.filter_map(|i| Scopes::type_of(&scopes.new, i));
                let found = types.map(|ty| self.blame(&ty));
                let mut found = found.filter(|stop| !matches!(stop, Stop::GiveUp));
                found.next().unwrap_or(Stop::GiveUp)
            }
            stop => stop,
        }
    }

    /// `t : ty` applied to `args`, and the type of that.
    fn applied(
        &mut self,
        scopes: &mut Scopes,
        mut t: Term,
        mut ty: Term,
        args: &[Term],
    ) -> Step<(Term, Term)> {
        let mut args = args.iter().peekable();
        while args.peek().is_some() {
            let whole = self.whnf(scopes, &ty);
            if let Some(i) = self.is_kept(&whole) {
                let (domains, _) = self.signature(i)?;
                let mut given = Vec::new();
                for (domain, arg) in domains.iter().zip(args.by_ref()) {
                    given.push(self.check(scopes, arg, domain)?);
                }
                let count = given.len();
                t = self.call(i, t, given)?;
                ty = self.rest_of(i, count)?;
                continue;
            }
            let Term::Pi(domain, codomain) = whole else {
                return Err(self.blame(&whole));
            };
            let arg = args.next().expect("there is one");
            let arg = self.check(scopes, arg, &domain)?;
            ty = subst0(&codomain, &arg);
            t = Term::app(t, arg);
        }
        Ok((t, ty))
    }

    /// The match `e`, whose answer has the new type `expected` if that is known.
    fn matched(
        &mut self,
        scopes: &mut Scopes,
        e: &Term,
        expected: Option<&Term>,
    ) -> Step<(Term, Term)> {
        let Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } = e
        else {
            unreachable!("only a match is given")
        };
        let depth = scopes.old.len();
        let (scrut, of) = self.infer(scopes, scrut)?;
        let fam = self.family(*fam)?;
        let (head, mut args) = peel_app(&self.whnf(scopes, &of));
        if !matches!(head, Term::IndFormer { id, .. } if id == fam) {
            return Err(self.blame_scope(scopes, e));
        }
        let family = self.env.inductive(fam).expect("a family").clone();
        let new_indices = args.split_off(params.len());
        let new_params = args;
        // The binders of the motive: the indices, and what is matched on.
        let mut answer = &**motive;
        let mut domains = Vec::new();
        let former = Term::IndFormer {
            id: fam,
            level_args: level_args.clone(),
        };
        let mut matched = new_params.iter().cloned().fold(former, Term::app);
        for at in 0..=indices.len() {
            let Term::Lam(old, body) = bare(answer) else {
                scopes.truncate(depth);
                return Err(self.blame_scope(scopes, e));
            };
            let new = if at < indices.len() {
                let index = subst_levels(&family.indices[at], &family.level_params, level_args);
                let bound: Vec<_> = (0..at).rev().map(Term::var).collect();
                let all: Vec<_> = new_params
                    .iter()
                    .map(|p| weaken(p, at as i64))
                    .chain(bound)
                    .collect();
                let new = subst_tel(&index, &all);
                matched = Term::app(weaken(&matched, 1), Term::var(0));
                new
            } else {
                matched.clone()
            };
            scopes.push((**old).clone(), new.clone(), Origin::Other);
            domains.push(new);
            answer = body;
        }
        let binders = domains.len();
        let is_fixed = !mentions_any(answer, 0, binders);
        let answer = match expected.filter(|_| is_fixed) {
            Some(expected) => Ok(weaken(expected, binders as i64)),
            None => self.ty(scopes, answer, false),
        };
        scopes.truncate(depth);
        let answer = answer?;
        let new_motive = under_lambdas(domains, answer.clone());
        let new_motive = ascribe_motive(&self.env, &mut scopes.new.clone(), new_motive)
            .map_err(|_| self.blame_scope(scopes, e))?;
        let mut new_methods = Vec::new();
        for (k, method) in methods.iter().enumerate() {
            let expected = method_type_node(
                &self.env,
                &scopes.new,
                &family,
                k,
                &new_motive,
                &new_params,
                level_args,
            )
            .map_err(|_| self.blame_scope(scopes, e))?;
            new_methods.push(self.check(scopes, method, &expected)?);
        }
        let at: Vec<_> = new_indices.iter().cloned().chain([scrut.clone()]).collect();
        let ty = at.iter().enumerate().fold(answer, |answer, (i, value)| {
            let below = (binders - 1 - i) as i64;
            subst_var(&answer, below as usize, &weaken(value, below))
        });
        let t = Term::Elim {
            fam,
            level_args: level_args.clone(),
            params: new_params,
            motive: Box::new(new_motive),
            methods: new_methods,
            indices: new_indices,
            scrut: Box::new(scrut),
        };
        Ok((t, ty))
    }

    // ----- storing -----

    /// The function `e` of type `i` as data.
    fn store(&mut self, scopes: &mut Scopes, e: &Term, i: usize) -> Step<Term> {
        let kept = self.kept_family(i)?;
        let depth = scopes.old.len();
        match e {
            Term::Ascript(e, _) => self.store(scopes, e, i),
            Term::Let { ty, val, body } => {
                if let Some(e) = self.with_arguments_named(scopes, (ty, val, body))? {
                    return self.store(scopes, &e, i);
                }
                let (ty, val) = self.bound(scopes, ty, val)?;
                let body = self.store(scopes, body, i);
                scopes.truncate(depth);
                Ok(let_(ty, val, body?))
            }
            Term::Elim { .. } => Ok(self.matched(scopes, e, Some(&kept))?.0),
            Term::Lam(..) => self.keep(scopes, e, i),
            Term::Var(at) => {
                let ty = Scopes::type_of(&scopes.new, *at).ok_or(Stop::GiveUp)?;
                if self.is_kept(&self.whnf(scopes, &ty)) == Some(i) {
                    return Ok(e.clone());
                }
                match scopes.at(&scopes.from, *at).clone() {
                    Origin::Parameter(id, position) => Err(Stop::Parameter(id, position)),
                    Origin::Let(val) if self.is_free(&val) => {
                        self.store(scopes, &weaken(&val, *at as i64 + 1), i)
                    }
                    Origin::Let(val) => Err(self.stored_binding(val, i)),
                    _ => Err(Stop::LeaveOut(i)),
                }
            }
            _ => {
                let (head, args) = peel_app(e);
                if matches!(head, Term::Lam(..)) {
                    return self.store(scopes, &redex_as_let(&head, &args), i);
                }
                if self.is_value(e) {
                    return self.keep_applied(scopes, e, &head, &args, i);
                }
                // It may come from a place where it is data already.
                if matches!(&head, Term::Const { id, .. } if (self.program.of_library)(*id)) {
                    let (t, ty) = self.infer(scopes, e)?;
                    let is_kept = self.is_kept(&self.whnf(scopes, &ty)) == Some(i);
                    return is_kept.then_some(t).ok_or(Stop::LeaveOut(i));
                }
                let (t, ty) = self.infer(scopes, e)?;
                if self.is_kept(&self.whnf(scopes, &ty)) == Some(i) {
                    return Ok(t);
                }
                let env = self.program.env;
                match &head {
                    Term::Const { id, .. } if !env.is_recursive_transparent(*id) => {
                        match env.lookup(*id) {
                            Some(Decl::Transparent { body, .. }) => {
                                let body = bare(body).clone();
                                let e = match args.len() {
                                    0 => body,
                                    _ => redex_as_let(&body, &args),
                                };
                                self.store(scopes, &e, i)
                            }
                            _ => Err(Stop::LeaveOut(i)),
                        }
                    }
                    _ => Err(Stop::LeaveOut(i)),
                }
            }
        }
    }

    /// The value `val` of a `let` is used as a stored function of type `i`.
    fn stored_binding(&self, val: Term, i: usize) -> Stop {
        match self.found.never_binds || self.found.bindings.contains(&val) {
            true => Stop::LeaveOut(i),
            false => Stop::Binding(val),
        }
    }

    /// Whether the function `e` computes nothing before it gets its next argument, and is
    /// written as a `λ` or as a name with fewer arguments than it waits for.
    fn is_value(&self, e: &Term) -> bool {
        let env = self.program.env;
        let (head, args) = peel_app(bare(e));
        match &head {
            Term::Lam(..) => args.is_empty(),
            Term::Const { id, .. } => {
                !(self.program.of_library)(*id) && waits_for(env, *id) > args.len()
            }
            Term::Constructor { id, .. } => env.constructor(*id).is_some_and(|(family, k)| {
                family.params.len() + family.constructors[k].args.len() > args.len()
            }),
            _ => false,
        }
    }

    /// Whether the function `e` can be written at each use: it computes nothing, and neither
    /// do its arguments.
    fn is_free(&self, e: &Term) -> bool {
        self.is_value(e) && self.computes_nothing(e)
    }

    fn computes_nothing(&self, e: &Term) -> bool {
        let (head, args) = peel_app(bare(e));
        let is_done = match bare(&head) {
            Term::Var(_) | Term::IntLit(_) => args.is_empty(),
            Term::Constructor { .. } | Term::IndFormer { .. } => true,
            Term::Pi(..) | Term::Sigma(..) | Term::Type(_) => true,
            Term::Const { id, .. } if self.of_types(*id) => true,
            _ => self.is_value(e),
        };
        is_done && args.iter().all(|arg| self.computes_nothing(arg))
    }

    /// Whether a field of a function of type `i` can hold a value of type `ty` that the
    /// function uses.
    fn field(&mut self, ty: &Term, i: usize) -> Step<()> {
        if has_free_var(ty, 0) {
            return Err(Stop::LeaveOut(i));
        }
        if is_function_type(self.program.env, &Context::new(), ty) {
            match self.kept_type(ty) {
                Some(j) if j == i => return Err(Stop::LeaveOut(i)),
                Some(_) => {}
                None => return Err(Stop::Uses(i, ty.clone())),
            }
        }
        Ok(())
    }

    /// `e` with a function under a name written where it is used, if it has one.
    fn without_a_name(&self, scopes: &Scopes, e: &Term) -> Option<Term> {
        (0..scopes.old.len()).rev().find_map(|at| {
            let Origin::Let(val) = scopes.at(&scopes.from, at) else {
                return None;
            };
            if !mentions_any(e, at, 1) || !self.is_free(val) {
                return None;
            }
            let ty = Scopes::type_of(&scopes.old, at)?;
            // The variable stays in the scope.
            is_function_type(self.program.env, &scopes.old, &ty)
                .then(|| subst_var(&shift(e, 1, at + 1), at, &weaken(val, at as i64 + 1)))
        })
    }

    /// The `λ` `e` of type `i` as the values that it uses.
    fn keep(&mut self, scopes: &mut Scopes, e: &Term, i: usize) -> Step<Term> {
        let depth = scopes.old.len();
        let read: Vec<_> = (0..depth)
            .rev()
            .filter(|at| mentions_any(e, *at, 1))
            .collect();
        if let Some(e) = self.without_a_name(scopes, e) {
            return self.keep(scopes, &e, i);
        }
        let mut fields = Vec::new();
        for at in &read {
            let ty = scopes.old.lookup(*at).ok_or(Stop::GiveUp)?.clone();
            self.field(&ty, i)?;
            if self.kept_type(&ty).is_some() {
                let new = Scopes::type_of(&scopes.new, *at).ok_or(Stop::GiveUp)?;
                if self.is_kept(&self.whnf(scopes, &new)).is_none() {
                    return Err(match scopes.at(&scopes.from, *at) {
                        Origin::Parameter(id, position) => Stop::Parameter(*id, *position),
                        Origin::Let(val) => self.stored_binding(val.clone(), i),
                        _ => Stop::LeaveOut(i),
                    });
                }
            }
            fields.push(ty);
        }
        let count = fields.len();
        let places: BTreeMap<usize, usize> = read
            .iter()
            .enumerate()
            .map(|(n, at)| (*at, count - 1 - n))
            .collect();
        let body = renamed(e, 0, &places);
        let values = read.iter().map(|at| Term::var(*at)).collect();
        self.kept_value(scopes, e, i, Function { fields, body }, values)
    }

    /// The name `head` with the arguments `args`, which waits for more, as the values of
    /// the arguments. They are computed here, where the function is made.
    fn keep_applied(
        &mut self,
        scopes: &mut Scopes,
        e: &Term,
        head: &Term,
        args: &[Term],
        i: usize,
    ) -> Step<Term> {
        let env = self.program.env;
        let mut of = infer_node(env, &scopes.old, head).map_err(|_| Stop::LeaveOut(i))?;
        // What stands in the function: a field, or an argument that is a closed type.
        let (mut fields, mut values, mut given) = (Vec::new(), Vec::new(), Vec::new());
        for arg in args {
            let Term::Pi(domain, codomain) = whnf(env, &scopes.old, &of) else {
                return Err(Stop::LeaveOut(i));
            };
            of = subst0(&codomain, arg);
            let is_type = is_sort(&whnf(env, &scopes.old, &domain))
                || is_omega_classified(env, &scopes.old, &domain).unwrap_or(true);
            if is_type {
                if has_free_var(arg, 0) {
                    return Err(Stop::LeaveOut(i));
                }
                given.push(Some(arg.clone()));
                continue;
            }
            self.field(&domain, i)?;
            let ty = self.ty(&mut Scopes::default(), &domain, true)?;
            values.push(self.check(scopes, arg, &ty)?);
            fields.push(*domain);
            given.push(None);
        }
        let mut next = (0..fields.len()).rev();
        let body = given.into_iter().fold(head.clone(), |t, arg| {
            let arg = arg.unwrap_or_else(|| Term::var(next.next().expect("one for each field")));
            Term::app(t, arg)
        });
        let mut e = e.clone();
        while let Some(written) = self.without_a_name(scopes, &e) {
            e = written;
        }
        self.kept_value(scopes, &e, i, Function { fields, body }, values)
    }

    /// `function` with these values of its fields.
    fn kept_value(
        &mut self,
        scopes: &mut Scopes,
        e: &Term,
        i: usize,
        function: Function,
        values: Vec<Term>,
    ) -> Step<Term> {
        let known = self.functions[i].iter().position(|one| *one == function);
        let family = self.kept[i].expect("it was asked for");
        if self.hole.is_some() {
            if known.is_none() {
                if self.functions[i].len() == MOST_FUNCTIONS {
                    return Err(Stop::LeaveOut(i));
                }
                self.functions[i].push(function);
                let j = self.functions[i].len() - 1;
                let around = std::mem::take(&mut self.calls);
                self.function(i, j)?;
                let calls = std::mem::replace(&mut self.calls, around);
                self.calls_of.insert((i, j), calls);
            }
            let any = self.env.inductive(family).expect("it was declared");
            return Ok(Term::constructor(any.constructors[0].id, Vec::new()));
        }
        let Some(j) = known else {
            debug_assert!(false, "a stored function was not collected");
            return Err(Stop::GiveUp);
        };
        let id = self
            .env
            .inductive(family)
            .expect("it was declared")
            .constructors[j]
            .id;
        let value = values
            .into_iter()
            .fold(Term::constructor(id, Vec::new()), Term::app);
        if !self.checks_places {
            self.places
                .push((scopes.clone(), i, value.clone(), e.clone()));
        }
        Ok(value)
    }

    // ----- calling -----

    /// Function `j` of type `i`, in the scope of its fields.
    fn function(&mut self, i: usize, j: usize) -> Step<Term> {
        if let Some(written) = self.written.get(&(i, j)) {
            return Ok(written.clone());
        }
        // It would be written into itself.
        if self.open_calls.contains(&i) {
            return Err(Stop::LeaveOut(i));
        }
        self.open_calls.push(i);
        let Function { fields, body } = self.functions[i][j].clone();
        let mut scopes = Scopes::default();
        for field in fields {
            let new = self.ty(&mut Scopes::default(), &field, true)?;
            scopes.push(field, new, Origin::Other);
        }
        let ty = self.rest_of(i, 0)?;
        let written = self.check(&mut scopes, &self.opened(i, &body), &ty)?;
        self.open_calls.pop();
        if self.hole.is_none() {
            self.written.insert((i, j), written.clone());
            let of_type = self.written.iter().filter(|((of, _), _)| *of == i);
            let nodes: usize = of_type.map(|(_, t)| nodes_written_out(t)).sum();
            if nodes > MOST_NODES {
                // Types whose functions call each other in a row grow with each type, and the
                // work for the smaller ones would be for nothing. Functions that are large by
                // themselves may be gone before the program runs, so their type is left out.
                let calls = |j| self.calls_of.get(&(i, j)).is_some_and(|to| !to.is_empty());
                let calls_another = (0..self.functions[i].len()).any(calls);
                return Err(match calls_another {
                    true => Stop::GiveUp,
                    false => Stop::LeaveOut(i),
                });
            }
        }
        Ok(written)
    }

    /// The function `e` of type `i` with a `λ` for each argument that it gets at once, if it is
    /// data behind them: what stands there has to be seen.
    fn opened(&self, i: usize, e: &Term) -> Term {
        let Some((given, _)) = self.found.split.get(&i) else {
            return e.clone();
        };
        let arguments = (0..*given).rev().map(Term::var);
        let body = arguments.fold(weaken(e, *given as i64), |f, arg| with_argument(f, &arg));
        under_lambdas(self.found.types[i].domains[..*given].to_vec(), body)
    }

    /// How many arguments function `j` of type `i` takes before it computes anything.
    fn waits(&self, i: usize, j: usize) -> usize {
        let body = &self.functions[i][j].body;
        let (head, args) = peel_app(bare(body));
        match head {
            Term::Const { id, .. } => waits_for(self.program.env, id) - args.len(),
            Term::Constructor { .. } => usize::MAX,
            _ => {
                let (mut t, mut count) = (bare(body), 0);
                while let Term::Lam(_, inner) = t {
                    (t, count) = (bare(inner), count + 1);
                }
                count
            }
        }
    }

    /// The call of the stored function `kept` of type `i`: a match on which one it is.
    ///
    /// The first argument is bound in front of the match, so that calls inside each other are
    /// written once. That moves no fault: what the function computed before its first `λ` was
    /// computed when it was stored. A later one is bound there if no function of the type
    /// computes anything before it takes it. If one does, its type is split ([`Found::split`]):
    /// the match answers data, and the later arguments are those of another call, so each stands
    /// once and where it is computed. Only if the program cannot be written so, they stay in the
    /// arms, and calls inside each other grow with each of them.
    fn call(&mut self, i: usize, kept: Term, args: Vec<Term>) -> Step<Term> {
        self.calls.insert(i);
        let (domains, _) = self.signature(i)?;
        let answer = self.rest_of(i, args.len())?;
        if let Some(hole) = self.hole {
            return Ok(Term::app(Term::const_(hole, Vec::new()), answer));
        }
        let count = self.functions[i].len();
        let all_wait = self.all_wait(i);
        let family = self.kept_family(i)?;
        let mut all = vec![(family.clone(), kept)];
        all.extend(domains.into_iter().zip(args));
        let mut bound = Vec::new();
        for at in 0..all.len() {
            // `at` is 0 for the function, and then the number of the argument.
            if is_atom(&all[at].1) || at > 1 && at > all_wait {
                continue;
            }
            bound.push(all[at].clone());
            for (_, value) in &mut all {
                *value = weaken(value, 1);
            }
            all[at].1 = Term::var(0);
        }
        let mut given = all.into_iter().map(|(_, value)| value);
        let scrut = given.next().expect("the function");
        let given: Vec<_> = given.collect();
        let mut methods = Vec::new();
        for j in 0..count {
            let function = self.function(i, j)?;
            let id = self.kept[i].expect("it was asked for");
            let declared = &self
                .env
                .inductive(id)
                .expect("it was declared")
                .constructors[j];
            let fields = declared.args.clone();
            let body = given.iter().fold(function, |function, arg| {
                with_argument(function, &weaken(arg, fields.len() as i64))
            });
            methods.push(under_lambdas(fields, body));
        }
        let motive = Term::lam(family.clone(), answer);
        let motive = ascribe_motive(&self.env, &mut Context::new(), motive);
        let Term::IndFormer { id: fam, .. } = family else {
            unreachable!("a family")
        };
        let call = Term::Elim {
            fam,
            level_args: Vec::new(),
            params: Vec::new(),
            motive: Box::new(motive.map_err(|_| Stop::LeaveOut(i))?),
            methods,
            indices: Vec::new(),
            scrut: Box::new(scrut),
        };
        let bound = bound.into_iter().rev();
        Ok(bound.fold(call, |body, (ty, value)| let_(ty, value, body)))
    }

    /// How many arguments each function of type `i` takes before one computes anything.
    fn all_wait(&self, i: usize) -> usize {
        let waits = (0..self.functions[i].len()).map(|j| self.waits(i, j));
        waits.min().unwrap_or(0)
    }

    /// Whether calling each stored value is the function that stood in its place.
    ///
    /// The call is taken one step further, as a run does it, and then the two are compared as
    /// texts. Equal texts compute the same in the same order, with the same faults. Nothing is
    /// reduced, so no computation of the program runs here.
    ///
    /// The texts differ if the function uses another one that is stored too: the call has a
    /// call of that in it, where the program has the function. Then the kernel is asked, in a
    /// view in which no definition of the program is opened ([`Self::are_equal_closed`]).
    fn agree(&mut self) -> Step<bool> {
        self.checks_places = true;
        for (mut scopes, i, value, function) in self.places.clone() {
            let ty = self.rest_of(i, 0)?;
            let function = self.opened(i, &function);
            let function = self.check(&mut scopes, &function, &ty)?;
            let function = with_argument(weaken(&function, 1), &Term::var(0));
            let call = self.call(i, weaken(&value, 1), vec![Term::var(0)])?;
            let Some(call) = self.one_step(call) else {
                return Ok(false);
            };
            if is_same_text(&call, &function) {
                continue;
            }
            let (domains, _) = self.signature(i)?;
            let mut ctx = scopes.new.clone();
            ctx.push(domains[0].clone());
            let answer = self.rest_of(i, 1)?;
            if !self.are_equal_closed(&ctx, &answer, &call, &function) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether the kernel finds `a` and `b` of type `ty` equal without opening a definition of
    /// the program, so without running any of them. What is equal so is equal in the program.
    fn are_equal_closed(&self, ctx: &Context, ty: &Term, a: &Term, b: &Term) -> bool {
        let mut names = BTreeSet::new();
        named_constants(a, &mut names);
        named_constants(b, &mut names);
        names.retain(|id| {
            let found = self.env.lookup(*id);
            matches!(found, Some(Decl::Transparent { ty, .. }) if !answers_type(ty))
        });
        let names: Vec<_> = names.into_iter().collect();
        let closed = self.env.with_recursion_barriers(&names);
        closed.is_ok_and(|closed| convert(&closed, ctx, ty, a, b))
    }

    /// The arm that `call` takes, where it calls a stored function that is written there.
    fn one_step(&self, call: Term) -> Option<Term> {
        let call = match call {
            Term::Let { val, body, .. } => subst0(&body, &val),
            call => call,
        };
        let Term::Elim { methods, scrut, .. } = call else {
            return None;
        };
        let (Term::Constructor { id, .. }, fields) = peel_app(bare(&scrut)) else {
            return None;
        };
        let (_, k) = self.env.constructor(id)?;
        fields
            .iter()
            .try_fold(methods[k].clone(), |arm, field| match arm {
                Term::Lam(_, body) => Some(subst0(&body, field)),
                _ => None,
            })
    }

    // ----- definitions -----

    /// The definitions of `changed` that run. A type is written out instead, and a proof
    /// stays what it is.
    fn running(&self) -> Vec<GlobalId> {
        let env = self.program.env;
        let ctx = Context::new();
        let mut running = BTreeSet::new();
        let mut pending = vec![self.program.main];
        while let Some(id) = pending.pop() {
            if let Some(Decl::Transparent { body, .. }) = env.lookup(id) {
                let mut names = BTreeSet::new();
                named_constants(body, &mut names);
                let names = names.intersection(&self.changed);
                pending.extend(names.filter(|id| running.insert(**id)));
            }
        }
        let is_value = |id: &GlobalId| {
            declared_type(env, *id).is_some_and(|ty| {
                !answers_type(&ty) && !is_omega_classified(env, &ctx, &ty).unwrap_or(true)
            })
        };
        running.into_iter().filter(is_value).collect()
    }

    /// The new type of the definition `id`.
    fn type_of_definition(&mut self, id: GlobalId) -> Step<Term> {
        let declared = declared_type(self.program.env, id).ok_or(Stop::GiveUp)?;
        let mut scopes = Scopes::default();
        let (mut rest, mut domains) = (&declared, Vec::new());
        while let Term::Pi(domain, codomain) = rest {
            let stored = self.found.parameters.contains(&(id, domains.len()));
            let new = self.ty(&mut scopes, domain, stored)?;
            if stored && self.is_kept(&new).is_none() {
                return Err(Stop::GiveUp);
            }
            scopes.push((**domain).clone(), new.clone(), Origin::Other);
            domains.push(new);
            rest = codomain;
        }
        let rest = self.ty(&mut scopes, rest, false)?;
        Ok(domains
            .into_iter()
            .rev()
            .fold(rest, |rest, domain| Term::pi(domain, rest)))
    }

    /// The body of the definition `id` at its new type `ty`.
    fn body_of_definition(&mut self, id: GlobalId, ty: &Term) -> Step<Term> {
        let Some(Decl::Transparent { body, .. }) = self.program.env.lookup(id) else {
            return Err(Stop::GiveUp);
        };
        let mut scopes = Scopes::default();
        let (mut body, mut ty) = (bare(body), ty.clone());
        let mut domains = Vec::new();
        while let (Term::Lam(old, inner), Term::Pi(new, rest)) = (body, self.whnf(&scopes, &ty)) {
            let from = Origin::Parameter(id, domains.len());
            scopes.push((**old).clone(), (*new).clone(), from);
            domains.push(*new);
            (body, ty) = (bare(inner), *rest);
        }
        let body = self.check(&mut scopes, body, &ty)?;
        Ok(under_lambdas(domains, body))
    }

    /// Goes through the program to find its stored functions. Answers which types of them
    /// each definition calls.
    fn collect(&mut self) -> Step<BTreeMap<GlobalId, BTreeSet<usize>>> {
        let definitions = self.definitions.clone();
        let mut specs = Vec::new();
        for id in &definitions {
            let ty = self.type_of_definition(*id)?;
            specs.push((String::new(), Vec::<LevelVar>::new(), ty));
        }
        let types: Vec<_> = specs.iter().map(|(_, _, ty)| ty.clone()).collect();
        if !specs.is_empty() {
            let staged = stage_placeholders(&mut self.env, specs).map_err(|_| Stop::GiveUp)?;
            let staged = staged.ids().iter().copied();
            self.constants = definitions.iter().copied().zip(staged).collect();
        }
        let main = self.main_type()?;
        let mut calls = BTreeMap::new();
        let all = definitions.into_iter().zip(types);
        for (id, ty) in all.chain([(self.program.main, main)]) {
            self.calls.clear();
            self.body_of_definition(id, &ty)?;
            calls.insert(id, std::mem::take(&mut self.calls));
        }
        let split = (0..self.functions.len()).find_map(|i| Some((i, self.splits_after(i)?)));
        if let Some((i, given)) = split {
            return Err(Stop::Split(i, given));
        }
        Ok(calls)
    }

    /// After how many arguments type `i` is to be split.
    fn splits_after(&self, i: usize) -> Option<usize> {
        let one = &self.found.types[i];
        let whole = self.functions[i].is_empty() || self.found.split.contains_key(&i);
        let given = self.all_wait(i);
        if self.found.never_splits || whole || given == 0 || given >= one.domains.len() {
            return None;
        }
        // One that is left out is not stored as the rest of another type either.
        let rest = arrows(&one.domains[given..], &one.result);
        let number = self.found.number_of(self.program.env, &rest);
        number.is_none_or(|i| self.is_open(i)).then_some(given)
    }

    fn main_type(&self) -> Step<Term> {
        let ty = declared_type(self.program.env, self.program.main).ok_or(Stop::GiveUp)?;
        if self.mentions(&ty) {
            return Err(self.blame(&ty));
        }
        Ok(ty)
    }

    /// The changed definitions that the functions of type `i` name, also through a call of
    /// another stored function.
    fn named_by(&self, i: usize, asked: &mut BTreeSet<usize>, names: &mut BTreeSet<GlobalId>) {
        if !asked.insert(i) {
            return;
        }
        for (j, function) in self.functions[i].iter().enumerate() {
            let mut all = BTreeSet::new();
            named_constants(&function.body, &mut all);
            names.extend(all.intersection(&self.changed));
            for i in self.calls_of.get(&(i, j)).into_iter().flatten() {
                self.named_by(*i, asked, names);
            }
        }
    }

    /// The definitions in groups, each behind those that it calls. Refuses a call through
    /// which a definition would reach itself where it did not before.
    fn order(&self, calls: &BTreeMap<GlobalId, BTreeSet<usize>>) -> Step<Vec<Vec<GlobalId>>> {
        let definitions = &self.definitions;
        let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
        for id in definitions {
            let Some(Decl::Transparent { ty, body, .. }) = self.program.env.lookup(*id) else {
                return Err(Stop::GiveUp);
            };
            let mut names = BTreeSet::new();
            for t in [ty, body] {
                let mut pending = vec![t];
                while let Some(t) = pending.pop() {
                    if let Term::Const { id, .. } = t {
                        names.insert(*id);
                    }
                    pending.extend(t.children());
                }
            }
            names.retain(|id| definitions.contains(id));
            before.insert(*id, names.clone());
            for i in calls.get(id).into_iter().flatten() {
                self.named_by(*i, &mut BTreeSet::new(), &mut names);
            }
            names.retain(|id| definitions.contains(id));
            after.insert(*id, names);
        }
        for id in definitions {
            let reaches_itself = |names: &BTreeMap<GlobalId, BTreeSet<GlobalId>>, of: GlobalId| {
                reached(names, &names[&of])
            };
            let (old, new) = (reaches_itself(&before, *id), reaches_itself(&after, *id));
            if new.contains(id) && !old.contains(id) {
                for i in calls.get(id).into_iter().flatten() {
                    let mut names = BTreeSet::new();
                    self.named_by(*i, &mut BTreeSet::new(), &mut names);
                    names.retain(|id| definitions.contains(id));
                    if names.contains(id) || reached(&after, &names).contains(id) {
                        return Err(Stop::LeaveOut(*i));
                    }
                }
            }
        }
        Ok(groups(&after))
    }

    /// Declares everything and answers the body of `main`.
    fn write(&mut self, order: &[Vec<GlobalId>]) -> Step<Term> {
        for i in 0..self.found.types.len() {
            if self.is_open(i) {
                self.kept_family(i)?;
            }
        }
        for id in self.changed_families.clone() {
            self.family(id)?;
        }
        for group in order {
            let mut specs = Vec::new();
            for id in group {
                let ty = self.type_of_definition(*id)?;
                specs.push((String::new(), Vec::new(), ty));
            }
            let types: Vec<_> = specs.iter().map(|(_, _, ty)| ty.clone()).collect();
            let staged = match stage_placeholders(&mut self.env, specs) {
                Ok(staged) => staged,
                Err(error) => return Err(refused(&error)),
            };
            let ids = staged.ids().iter().copied();
            self.constants.extend(group.iter().copied().zip(ids));
            let mut bodies = Vec::new();
            for (id, ty) in group.iter().zip(&types) {
                bodies.push(self.body_of_definition(*id, ty)?);
            }
            if let Err((error, _)) = admit_pending(&mut self.env, staged, bodies) {
                return Err(refused(&error));
            }
        }
        let ty = self.main_type()?;
        let main = self.body_of_definition(self.program.main, &ty)?;
        if let Err(error) = check(&self.env, &Context::new(), &main, &ty) {
            return Err(refused(&error));
        }
        Ok(main)
    }
}

/// The kernel refused a definition of the new program.
fn refused(error: &KernelError) -> Stop {
    // A definition that came to its end before may be one where the kernel sees no end now.
    debug_assert!(
        matches!(error, KernelError::NotTerminating(_)),
        "the kernel refuses a program with stored functions: {error}"
    );
    Stop::GiveUp
}

fn let_(ty: Term, val: Term, body: Term) -> Term {
    Term::Let {
        ty: Box::new(ty),
        val: Box::new(val),
        body: Box::new(body),
    }
}

/// `t` with the family `new` in place of `old`.
fn with_family(t: &Term, old: GlobalId, new: GlobalId) -> Term {
    match t {
        Term::IndFormer { id, level_args } if *id == old => Term::IndFormer {
            id: new,
            level_args: level_args.clone(),
        },
        t => map_children(t, &mut |t| with_family(t, old, new)),
    }
}

/// `t` with each free variable at the place that `places` gives it.
fn renamed(t: &Term, bound: usize, places: &BTreeMap<usize, usize>) -> Term {
    let under = |t: &Term, by: usize| Box::new(renamed(t, bound + by, places));
    match t {
        Term::Var(i) if *i >= bound => Term::var(bound + places[&(i - bound)]),
        Term::Lam(a, b) => Term::Lam(under(a, 0), under(b, 1)),
        Term::Pi(a, b) => Term::Pi(under(a, 0), under(b, 1)),
        Term::Sigma(a, b) => Term::Sigma(under(a, 0), under(b, 1)),
        Term::Let { ty, val, body } => Term::Let {
            ty: under(ty, 0),
            val: under(val, 0),
            body: under(body, 1),
        },
        t => map_children(t, &mut |t| renamed(t, bound, places)),
    }
}

/// What can be reached from `from`.
fn reached(
    names: &BTreeMap<GlobalId, BTreeSet<GlobalId>>,
    from: &BTreeSet<GlobalId>,
) -> BTreeSet<GlobalId> {
    let mut seen = BTreeSet::new();
    let mut pending: Vec<_> = from.iter().copied().collect();
    while let Some(id) = pending.pop() {
        if seen.insert(id) {
            pending.extend(names.get(&id).into_iter().flatten());
        }
    }
    seen
}

/// Those that reach each other in one group, each group behind those that it names.
fn groups(names: &BTreeMap<GlobalId, BTreeSet<GlobalId>>) -> Vec<Vec<GlobalId>> {
    let all: BTreeMap<_, _> = names
        .iter()
        .map(|(id, to)| (*id, reached(names, to)))
        .collect();
    let mut left: BTreeSet<_> = names.keys().copied().collect();
    let mut groups = Vec::new();
    while !left.is_empty() {
        let is_next = |id: &&GlobalId| {
            let mut behind = all[*id].intersection(&left);
            behind.all(|other| all[other].contains(*id))
        };
        let first = *left.iter().find(is_next).expect("one that waits for none");
        let group: Vec<_> = left
            .iter()
            .copied()
            .filter(|id| *id == first || all[&first].contains(id) && all[id].contains(&first))
            .collect();
        left.retain(|id| !group.contains(id));
        groups.push(group);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElabEnv;

    const HEAD: &str = "
fn all (os : List (Int → Int)) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ all r (f s) }
const no : List (Int → Int) = Nil (Int → Int)
";

    fn elaborated(source: &str) -> ElabEnv {
        let mut env = ElabEnv::new().expect("checked prelude");
        env.elaborate_file(&format!("{HEAD}{source}"))
            .unwrap_or_else(|error| panic!("{error:?}: {source}"));
        env
    }

    fn storing(env: &ElabEnv) -> Storing<'_> {
        Storing {
            env: &env.env,
            main: env.globals["run"],
            of_library: &|_| false,
            of_compiler: &|_| false,
        }
    }

    /// AC-0's rules for the types (`evt_6b9f3ydheh82g`). Promise class: durable invariant.
    /// MEASURED: whether a program is written again, and how many types of functions its
    /// stored functions have then. CLAIMED: a type is left as it is where the rewrite does not
    /// work for it, and that does not keep another type from being stored as data. GAP: the
    /// listed programs; what the new programs do is measured in `ken-cli`.
    #[test]
    fn a_type_is_left_out_by_itself() {
        let add = "fn outs (k : Nat) (n : Int) : List (Int → Int) = match k {
  Zero ↦ no; Suc m ↦ Cons (Int → Int) (λt. add_int t n) (outs m n) }";
        // A function of this type uses another one of it.
        let twice = "def P = Int → Bool
fn both (k : Nat) (p : P) : List P = match k { Zero ↦ Cons P p (Nil P); Suc m ↦ Cons P (λt. p (add_int t 1)) (both m p) }
fn any (os : List P) (t : Int) : Bool = match os { Nil ↦ False; Cons p r ↦ match p t { True ↦ True; False ↦ any r t } }";
        let uses = "fn run (k : Nat) (n : Int) : Int =";
        for (name, source, functions) in [
            ("none is stored", format!("{uses} match k {{ Zero ↦ n; Suc _ ↦ 1 }}"), None),
            ("one type", format!("{add}\n{uses} all (outs k n) 2"), Some(1)),
            (
                "only the other one",
                format!("{twice}\n{uses} match any (both k (λt. leq_int t n)) 3 {{ True ↦ 1; False ↦ 2 }}"),
                None,
            ),
            (
                "both",
                format!("{add}\n{twice}\n{uses} match any (both k (λt. leq_int t n)) 3 {{ True ↦ 1; False ↦ all (outs k n) 2 }}"),
                Some(1),
            ),
            (
                "its own family in the type",
                format!("data P = Leaf Int | Node (Int → P)
fn mk (k : Nat) (n : Int) : P = match k {{ Zero ↦ Leaf n; Suc m ↦ Node (λt. mk m (add_int n t)) }}
{uses} match mk k n {{ Leaf m ↦ m; Node _ ↦ 1 }}"),
                None,
            ),
            (
                "its loop",
                format!("fn outs (k : Nat) : List (Int → Int) = match k {{ Zero ↦ no; Suc m ↦ Cons (Int → Int) (all no) (outs m) }}
{uses} all (outs k) n"),
                None,
            ),
        ] {
            let env = elaborated(&source);
            let written = with_stored_functions(storing(&env));
            let found = written.as_ref().map(|written| written.functions.len());
            assert_eq!(found, functions, "{name}");
            let Some(written) = written else { continue };
            let run = env.globals["run"];
            let ty = declared_type(&env.env, run).expect("a function");
            check(&written.env, &Context::new(), &written.main, &ty).expect(name);
            let before = env.env.declarations().len();
            assert_eq!(&written.env.declarations()[..before], env.env.declarations());
        }
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` §2 (a `let` computes its value once).
    /// Promise class: durable invariant. MEASURED: how often the written program divides, if the
    /// function that the run picks divides, has a name, and is stored once or twice. CLAIMED:
    /// what has a name is computed where the name is bound, and not where it is stored. GAP:
    /// one form of a choice.
    #[test]
    fn a_function_under_a_name_is_computed_once() {
        fn divisions(t: &Term, divides: GlobalId) -> usize {
            let is_one = matches!(t, Term::Const { id, .. } if *id == divides);
            let parts = t.children().into_iter();
            usize::from(is_one) + parts.map(|t| divisions(t, divides)).sum::<usize>()
        }
        for stored in [
            "Cons (Int → Int) g (outs m (sub_int n 1))",
            "Cons (Int → Int) g (Cons (Int → Int) g (outs m (sub_int n 1)))",
        ] {
            let env = elaborated(&format!(
                "fn outs (k : Nat) (n : Int) : List (Int → Int) = match k {{ Zero ↦ no; Suc m ↦
  let g : Int → Int = match leq_int n 1 {{
    True ↦ (let v : Int = div_int 9 n in λt. add_int t v); False ↦ λt. t }} in {stored} }}
fn run (k : Nat) (n : Int) : Int = all (outs k n) 2"
            ));
            let written = with_stored_functions(storing(&env)).expect("it is written again");
            let bodies = written.forms.iter().filter_map(|(new, _)| {
                let Some(Decl::Transparent { body, .. }) = written.env.lookup(*new) else {
                    return None;
                };
                Some(body)
            });
            let divides = env.globals["div_int"];
            let count: usize = bodies.map(|body| divisions(body, divides)).sum();
            assert_eq!(count, 1, "{stored}");
        }
    }

    /// The check of each stored value (`evt_6b9f3ydheh82g`, `evt_1z14cktcba2tc`). Promise
    /// class: durable invariant. MEASURED: the check of a program with two stored functions of
    /// the same shape, and the same after the two are exchanged in the match that calls them.
    /// CLAIMED: calling a stored value is the function that stood there, or the program is not
    /// built. GAP: that the same match stands at every call follows from `call` being the only
    /// place that writes one.
    #[test]
    fn two_exchanged_functions_are_noticed() {
        let env = elaborated(
            "fn outs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦
  Cons (Int → Int) (λt. add_int t n) (Cons (Int → Int) (λt. mul_int t n) (outs m n)) }
fn run (k : Nat) (n : Int) : Int = all (outs k n) 2",
        );
        let program = storing(&env);
        let found = Found {
            types: stored_types(&program),
            ..Found::default()
        };
        let Ok((mut round, _)) = Rewriting::declared(program, &found) else {
            panic!("the program is written again");
        };
        assert_eq!(round.functions[0].len(), 2);
        assert!(matches!(round.agree(), Ok(true)));
        let [first, second] = [0, 1].map(|j| round.written[&(0, j)].clone());
        round.written = HashMap::from([((0, 0), second), ((0, 1), first)]);
        assert!(matches!(round.agree(), Ok(false)));
    }
    /// The limit for the functions of one type together. Promise class: durable invariant; the
    /// number itself is a budget, and the row takes it from `MOST_NODES`. MEASURED: the nodes
    /// of the written functions, and whether the program is written again, with none, with one
    /// node less than the limit, at the limit, and with one more; and the same for functions
    /// that call one of another type, few and many. CLAIMED: the limit decides that: the
    /// program above it differs from the one at it by one name in the list. Above it the type
    /// is left out, and only if its functions call another type no other type is stored
    /// either. GAP: what both are for stands in `rt_native_functions_in_a_list`.
    #[test]
    fn the_functions_of_one_type_have_a_limit_together() {
        let steps =
            |count: usize, of: &str| format!("{}{of}{}", "Suc (".repeat(count), ")".repeat(count));
        // A function of `count` steps has 2 * count + 2 nodes, and a name has one.
        let last = (MOST_NODES - 450) / 2 - 1;
        for (name, nodes, with_last, with_name) in [
            ("none", 0, None, false),
            ("one less", MOST_NODES - 1, Some(last - 1), true),
            ("at the limit", MOST_NODES, Some(last), false),
            ("one more", MOST_NODES + 1, Some(last), true),
        ] {
            let mut functions = Vec::new();
            if let Some(last) = with_last {
                functions.extend((20..29).map(|count| format!("(λt. {})", steps(count, "t"))));
                functions.push(format!("(λt. {})", steps(last, "Zero")));
            }
            functions.extend(with_name.then(|| "same".to_string()));
            let list = functions
                .iter()
                .fold("Nil (Nat → Nat)".to_string(), |rest, function| {
                    format!("Cons (Nat → Nat) {function} ({rest})")
                });
            let env = elaborated(&format!(
                "fn same (n : Nat) : Nat = n
fn each (os : List (Nat → Nat)) (s : Nat) : Nat = match os {{ Nil ↦ s; Cons f r ↦ each r (f s) }}
fn run (n : Nat) : Nat = each ({list}) n"
            ));
            let program = storing(&env);
            let found = Found {
                types: stored_types(&program),
                ..Found::default()
            };
            let round = Rewriting::declared(program, &found);
            if nodes > MOST_NODES {
                assert!(matches!(round, Err(Stop::LeaveOut(0))), "{name}");
                assert!(with_stored_functions(program).is_none(), "{name}");
                continue;
            }
            let Ok((round, _)) = round else {
                panic!("{name}: the program is written again");
            };
            assert_eq!(round.functions[0].len(), functions.len(), "{name}");
            let written = round.written.values().map(nodes_written_out);
            assert_eq!(written.sum::<usize>(), nodes, "{name}");
            assert!(with_stored_functions(program).is_some(), "{name}");
        }

        for (count, is_written) in [(2, true), (10, false)] {
            let list = (20..20 + count).fold("Nil Two".to_string(), |rest, count| {
                format!("Cons Two (λa b. {}) ({rest})", steps(count, "f a"))
            });
            let env = elaborated(&format!(
                "def Two = Nat → Nat → Nat
fn ones (k : Nat) : List (Nat → Nat) = match k {{ Zero ↦ Nil (Nat → Nat); Suc m ↦ Cons (Nat → Nat) (λt. Suc t) (ones m) }}
fn twos (os : List (Nat → Nat)) : List Two = match os {{ Nil ↦ Nil Two; Cons f r ↦ {list} }}
fn each (os : List Two) (s : Nat) : Nat = match os {{ Nil ↦ s; Cons f r ↦ each r (f s s) }}
fn run (n : Nat) : Nat = each (twos (ones n)) n"
            ));
            let program = storing(&env);
            let found = Found {
                types: stored_types(&program),
                ..Found::default()
            };
            let round = Rewriting::declared(program, &found);
            assert_eq!(round.is_ok(), is_written, "{count} functions");
            assert!(is_written || matches!(round, Err(Stop::GiveUp)), "{count}");
            assert_eq!(
                with_stored_functions(program).is_some(),
                is_written,
                "{count}"
            );
        }
    }
}
