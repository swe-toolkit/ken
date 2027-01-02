//! Functions that a body hands on by their name, or with some of their arguments. Native
//! code takes a function only where a `λ` is written, so one is written around the name:
//!
//! ```text
//! get leq key t        becomes  get (λa b. leq a b) key t
//! keep (leq (f n)) xs  becomes  keep ((λa b. leq a b) (f n)) xs
//! keep (l (f n)) xs    becomes  keep ((λa b. l a b) (f n)) xs      for a parameter `l`
//! keep (match c {..})  becomes  keep ((λg. λa. g a) (match c {..}))
//! ```
//!
//! The arguments that a function has already stay where they are, and the body is
//! normalized again. That decides, as for any function of the program, what is computed
//! before the function is handed on.
//!
//! **A `λ` goes around a function only if it is known to take that many arguments before
//! it computes anything.** Otherwise the `λ` would move that work behind the last argument:
//! it would run later than in `ken run`, and not at all if nobody gives the last one. So a
//! choice is handed on only if each of its ends takes all the arguments of the type. This
//! one stays as it stands, and native code refuses it:
//!
//! ```text
//! keep (match c { True ↦ λa. let d = div 60 a in λb. add d b; False ↦ λa b. add a b }) xs
//! ```
//!
//! One argument is always safe: the choice is made before, and every function waits for its
//! next argument.
//!
//! That a parameter has a type with two arrows says nothing of the function that is passed
//! for it. But every call of the program is at hand, so [`PassedFunctions`] holds what they
//! pass. The step takes a parameter to wait for all the arguments of its type. Once every
//! body is finished, their calls show whether that is so. If not, the bodies are made again
//! with what was found.

use super::defined_functions::called_inside;
use super::taken_apart::with_running_parts;
use super::*;
use ken_kernel::KernelResult;

/// What a parameter takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Taken {
    /// A type or a proof, or a function that answers one. It does not run.
    Quiet,
    Function,
    /// A function that answers a host computation.
    Performer,
    /// Data, or a host computation.
    Other,
}

impl Taken {
    /// Whether it is a function that runs.
    fn runs(self) -> bool {
        match self {
            Taken::Function | Taken::Performer => true,
            Taken::Quiet | Taken::Other => false,
        }
    }
}

struct Signature {
    ty: Term,
    /// How many arguments a call takes before it runs. `None` if that is not known.
    takes: Option<usize>,
    /// Whether the name gets its `λ` where it has fewer.
    is_written: bool,
    parameters: Vec<Taken>,
}

/// A parameter of the definition whose body is walked.
struct Parameter {
    /// In the scope of the parameters before it.
    ty: Term,
    taken: Taken,
    /// How many arguments its type takes, for a function that runs.
    arrows: usize,
}

/// The parameter at a position of a definition.
type Position = (GlobalId, usize);

/// How many arguments a function takes before it computes anything, for each parameter: the
/// least that a call of the program passes there.
pub(crate) struct PassedFunctions {
    /// Another object calls this definition too, with functions that nobody knows.
    root: GlobalId,
    /// The functions that got more parameters than their source has ([`all_arguments`]), with
    /// the number of them.
    all_arguments: BTreeMap<GlobalId, usize>,
    /// Those that take fewer arguments than the type of the parameter.
    fewer: BTreeMap<Position, usize>,
    /// What [`write_out_names`] went by since the last look at the finished bodies.
    used: std::cell::RefCell<BTreeMap<Position, usize>>,
}

struct Names<'a> {
    env: &'a GlobalEnv,
    host_tree: GlobalId,
    /// How many parameters the export of a library takes.
    export: &'a dyn Fn(GlobalId) -> Option<usize>,
    passed: &'a PassedFunctions,
    /// The definition whose body is walked, and its parameters.
    definition: GlobalId,
    parameters: std::rc::Rc<Vec<Parameter>>,
    /// For each variable in scope that is none of the parameters, how many arguments it
    /// takes before it runs. That is known only of one that a `let` binds, and 0 stands for
    /// the others and for the parameters.
    scope: Vec<usize>,
    signatures: BTreeMap<GlobalId, Option<std::rc::Rc<Signature>>>,
    written: bool,
}

impl PassedFunctions {
    pub(crate) fn of(root: GlobalId, all_arguments: BTreeMap<GlobalId, usize>) -> Self {
        PassedFunctions {
            root,
            all_arguments,
            fewer: BTreeMap::new(),
            used: std::cell::RefCell::default(),
        }
    }

    /// The count for the parameter at `position`, whose type takes `arrows` arguments.
    fn count(&self, position: Position, arrows: usize) -> usize {
        if position.0 == self.root {
            return 0;
        }
        self.fewer
            .get(&position)
            .map_or(arrows, |fewer| arrows.min(*fewer))
    }

    /// Looks at the calls in the finished `bodies`, all that the program has. Whether one of
    /// them passes a function that takes fewer arguments than [`write_out_names`] went by.
    /// The bodies are then to be made again. A count only falls, so that ends.
    pub(crate) fn fall(
        &mut self,
        env: &GlobalEnv,
        host_tree: GlobalId,
        export: &dyn Fn(GlobalId) -> Option<usize>,
        bodies: &[(GlobalId, &Term)],
    ) -> bool {
        let used = self.used.take();
        if used.is_empty() {
            return false;
        }
        let mut signatures = BTreeMap::new();
        let mut parameters = BTreeMap::new();
        for (id, body) in bodies {
            let mut names = Names::of(env, host_tree, export, self, *id);
            names.enter(body);
            parameters.insert(*id, names.parameters);
        }
        loop {
            let mut calls = Calls {
                parameters: &parameters,
                least: BTreeMap::new(),
            };
            for (id, body) in bodies {
                let mut names = Names::of(env, host_tree, export, self, *id);
                names.signatures = signatures;
                names.parameters = parameters[id].clone();
                names.calls(body, &mut calls);
                signatures = names.signatures;
            }
            let least = calls.least;
            // What this look itself went by is no reason to go round again.
            self.used.take();
            let mut falls = false;
            for (position, count) in least {
                let arrows = parameters[&position.0][position.1].arrows;
                if count < self.count(position, arrows) {
                    self.fewer.insert(position, count);
                    falls = true;
                }
            }
            if !falls {
                break;
            }
        }
        used.iter()
            .any(|(position, count)| self.count(*position, *count) < *count)
    }
}

/// The calls of the definitions whose `parameters` are known.
struct Calls<'a> {
    parameters: &'a BTreeMap<GlobalId, std::rc::Rc<Vec<Parameter>>>,
    /// The least that one of them passes at a position.
    least: BTreeMap<Position, usize>,
}

/// `t`, the normal form of the body of `definition`, with a `λ` around each function that it
/// hands on by its name, around each parameter that has some of its arguments, and around
/// each choice between functions that a definition is called with. `None` if there is
/// nothing to write. The result is to be normalized again.
pub(crate) fn write_out_names(
    env: &GlobalEnv,
    host_tree: GlobalId,
    export: &dyn Fn(GlobalId) -> Option<usize>,
    passed: &PassedFunctions,
    definition: GlobalId,
    t: &Term,
) -> Option<Term> {
    let mut names = Names::of(env, host_tree, export, passed, definition);
    names.enter(t);
    let t = names.walk(t);
    names.written.then_some(t)
}

/// The first `count` domains of `ty`, each in the scope of those before it.
pub(super) fn domains_of(env: &GlobalEnv, ty: &Term, count: usize) -> Vec<Term> {
    let (mut ctx, mut ty) = (Context::new(), ty.clone());
    let mut domains = Vec::new();
    while domains.len() < count {
        let Term::Pi(domain, codomain) = whnf(env, &ctx, &ty) else {
            break;
        };
        ctx.push((*domain).clone());
        domains.push(*domain);
        ty = *codomain;
    }
    domains
}

/// Whether `t` is chosen between while the program runs.
fn is_choice(t: &Term) -> bool {
    match t {
        Term::Ascript(x, _) | Term::Let { body: x, .. } => is_choice(x),
        t => matches!(application_head(t), Term::Elim { .. }),
    }
}

/// `choice : domain` as `(λg. λx. g x) choice`. What decides is then computed once, before
/// the function is handed on, and also if nobody calls it.
fn handed_on(env: &GlobalEnv, choice: Term, domain: Term) -> Term {
    let inside = weaken(&domain, 1);
    let called = called_inside(domains_of(env, &inside, usize::MAX), Term::var(0));
    let function = Term::lam(domain.clone(), called);
    let ty = Term::pi(domain, inside);
    Term::app(Term::Ascript(Box::new(function), Box::new(ty)), choice)
}

impl<'a> Names<'a> {
    fn of(
        env: &'a GlobalEnv,
        host_tree: GlobalId,
        export: &'a dyn Fn(GlobalId) -> Option<usize>,
        passed: &'a PassedFunctions,
        definition: GlobalId,
    ) -> Self {
        Names {
            env,
            host_tree,
            export,
            passed,
            definition,
            parameters: std::rc::Rc::default(),
            scope: Vec::new(),
            signatures: BTreeMap::new(),
            written: false,
        }
    }

    /// Reads the parameters of the definition from its `body`.
    fn enter(&mut self, body: &Term) {
        let (mut ctx, mut body) = (Context::new(), body);
        let mut parameters = Vec::new();
        while let Term::Lam(ty, inner) = body {
            // One whose type is not known is taken for data.
            let taken = self.taken(&ctx, ty).unwrap_or(Taken::Other);
            parameters.push(Parameter {
                ty: (**ty).clone(),
                taken,
                arrows: if taken.runs() { self.arrows(ty) } else { 0 },
            });
            ctx.push((**ty).clone());
            body = inner;
        }
        self.parameters = std::rc::Rc::new(parameters);
    }

    /// What a parameter of type `ty` takes, or what the values of `ty` are.
    fn taken(&self, ctx: &Context, ty: &Term) -> KernelResult<Taken> {
        if is_omega_classified(self.env, ctx, ty)? {
            return Ok(Taken::Quiet);
        }
        let (mut ctx, mut ty) = (ctx.clone(), whnf(self.env, ctx, ty));
        let mut taken = Taken::Other;
        while let Term::Pi(domain, codomain) = ty {
            ctx.push(*domain);
            ty = whnf(self.env, &ctx, &codomain);
            taken = Taken::Function;
        }
        Ok(match (&ty, application_head(&ty)) {
            (Term::Type(_) | Term::Omega(_), _) => Taken::Quiet,
            (_, Term::IndFormer { id, .. })
                if *id == self.host_tree && taken == Taken::Function =>
            {
                Taken::Performer
            }
            _ => taken,
        })
    }

    fn arrows(&self, ty: &Term) -> usize {
        domains_of(self.env, ty, usize::MAX).len()
    }

    fn signature_of(&self, head: &Term) -> KernelResult<Signature> {
        let mut ctx = Context::new();
        let ty = infer(self.env, &ctx, head)?;
        let is_function = self.taken(&ctx, &ty)? == Taken::Function;
        let mut parameters = Vec::new();
        for domain in domains_of(self.env, &ty, usize::MAX) {
            parameters.push(self.taken(&ctx, &domain)?);
            ctx.push(domain);
        }
        let takes = match head {
            Term::Const { id, .. } => match self.env.lookup(*id) {
                // One whose body answers another function needs fewer than its type takes.
                Some(Decl::Transparent { body, .. }) => {
                    let all = self.passed.all_arguments.get(id).copied();
                    Some(all.unwrap_or_else(|| leading_lambdas(body)))
                }
                Some(Decl::Primitive { .. }) => Some(parameters.len()),
                Some(Decl::Opaque { .. }) => (self.export)(*id),
                Some(Decl::Inductive(_)) | None => None,
            },
            _ => Some(parameters.len()),
        };
        Ok(Signature {
            // A library function has its own step.
            is_written: is_function
                && !matches!(head, Term::Const { id, .. }
                    if matches!(self.env.lookup(*id), Some(Decl::Opaque { .. }))),
            ty,
            takes,
            parameters,
        })
    }

    /// The signature of a definition, a primitive or a constructor.
    fn signature(&mut self, head: &Term) -> Option<std::rc::Rc<Signature>> {
        let (Term::Const { id, .. } | Term::Constructor { id, .. }) = head else {
            return None;
        };
        if let Some(known) = self.signatures.get(id) {
            return known.clone();
        }
        // Without one its calls stay as they are.
        let signature = self.signature_of(head).ok().map(std::rc::Rc::new);
        self.signatures.insert(*id, signature.clone());
        signature
    }

    /// `walked` for a part of the term under a binder of a variable that takes `takes`.
    fn under<T>(&mut self, takes: usize, walked: impl FnOnce(&mut Self) -> T) -> T {
        self.scope.push(takes);
        let result = walked(self);
        self.scope.pop();
        result
    }

    /// The level of the variable `i`, and the parameter if it is one.
    fn variable(&self, i: usize) -> Option<(usize, Option<&Parameter>)> {
        let level = self.scope.len().checked_sub(i + 1)?;
        Some((level, self.parameters.get(level)))
    }

    /// How many arguments the function takes that is passed for the parameter at `level`.
    fn passed_at(&self, level: usize) -> usize {
        let position = (self.definition, level);
        let count = self.passed.count(position, self.parameters[level].arrows);
        if count > 0 {
            self.passed.used.borrow_mut().insert(position, count);
        }
        count
    }

    /// How many more arguments the function `t` takes before it computes anything. What
    /// is outside its `λ`s has been computed by then.
    fn takes(&mut self, t: &Term) -> usize {
        let (head, args) = peel_app(t);
        let takes = match &head {
            Term::Ascript(x, _) => self.takes(x),
            Term::Lam(..) => leading_lambdas(&head),
            Term::Var(i) => match self.variable(*i) {
                Some((level, Some(_))) => self.passed_at(level),
                Some((level, None)) => self.scope[level],
                None => 0,
            },
            Term::Let { val, body, .. } => {
                let bound = self.takes(val);
                self.under(bound, |names| names.takes(body))
            }
            Term::Elim { fam, methods, .. } => {
                match known_method_binders(self.env, *fam, methods) {
                    Some(binders) => methods
                        .iter()
                        .zip(binders)
                        .map(|(method, binders)| self.arm_takes(method, binders))
                        .min()
                        .unwrap_or(0),
                    None => 0,
                }
            }
            head => {
                let signature = self.signature(head);
                signature.and_then(|s| s.takes).unwrap_or(0)
            }
        };
        takes.saturating_sub(args.len())
    }

    /// [`Self::takes`] of the arm `t` behind its `binders`.
    fn arm_takes(&mut self, t: &Term, binders: usize) -> usize {
        match t {
            t if binders == 0 => self.takes(t),
            Term::Lam(_, body) => self.under(0, |names| names.arm_takes(body, binders - 1)),
            _ => 0,
        }
    }

    fn walk(&mut self, t: &Term) -> Term {
        let (head, args) = peel_app(t);
        let Some(signature) = self.signature(&head) else {
            return match t {
                Term::App(..) => {
                    let args: Vec<_> = args.iter().map(|a| self.walk(a)).collect();
                    let head = match head {
                        Term::Const { .. } | Term::Constructor { .. } => head,
                        Term::Var(i) => self.applied(i, args.len()),
                        head => self.walk(&head),
                    };
                    args.into_iter().fold(head, Term::app)
                }
                Term::Lam(domain, body) => {
                    let body = self.under(0, |names| names.walk(body));
                    Term::Lam(domain.clone(), Box::new(body))
                }
                Term::Let { ty, val, body } => {
                    let bound = self.takes(val);
                    Term::Let {
                        ty: ty.clone(),
                        val: Box::new(self.walk(val)),
                        body: Box::new(self.under(bound, |names| names.walk(body))),
                    }
                }
                t => with_running_parts(t, &mut |part| self.walk(part)),
            };
        };
        let definition = matches!(&head, Term::Const { id, .. }
            if matches!(self.env.lookup(*id), Some(Decl::Transparent { .. })));
        let mut given = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            // More arguments than the type shows go to what the call answers.
            let taken = signature.parameters.get(i).copied();
            if taken == Some(Taken::Quiet) {
                given.push(a.clone());
                continue;
            }
            let walked = self.walk(a);
            let is_handed_on = definition && taken.is_some_and(Taken::runs) && is_choice(a);
            let domain = is_handed_on
                .then(|| self.parameter_type(&signature.ty, &args[..i]))
                .flatten()
                .filter(|domain| self.takes(a).max(1) >= self.arrows(domain));
            given.push(match domain {
                Some(domain) => {
                    self.written = true;
                    handed_on(self.env, walked, domain)
                }
                None => walked,
            });
        }
        let head = match signature.takes {
            Some(takes) if signature.is_written && args.len() < takes => {
                self.written = true;
                let domains = domains_of(self.env, &signature.ty, takes);
                let ty = signature.ty.clone();
                Term::Ascript(Box::new(called_inside(domains, head)), Box::new(ty))
            }
            _ => head,
        };
        given.into_iter().fold(head, Term::app)
    }

    /// The variable `i` as the head of a call with `given` arguments. A parameter with some
    /// of the arguments of its type gets its `λ` if the function that is passed for it waits
    /// for all of them.
    fn applied(&mut self, i: usize, given: usize) -> Term {
        let ty = match self.variable(i) {
            Some((level, Some(parameter)))
                if given < parameter.arrows && self.passed_at(level) == parameter.arrows =>
            {
                weaken(&parameter.ty, (i + 1) as i64)
            }
            _ => return Term::var(i),
        };
        self.written = true;
        let called = called_inside(domains_of(self.env, &ty, usize::MAX), Term::var(i));
        Term::Ascript(Box::new(called), Box::new(ty))
    }

    /// Notes for each call in `t` how many arguments the functions take that it passes.
    fn calls(&mut self, t: &Term, calls: &mut Calls<'_>) {
        let (head, args) = peel_app(t);
        match &head {
            Term::Const { id, .. } if calls.parameters.contains_key(id) => {
                let parameters = calls.parameters[id].clone();
                for (at, parameter) in parameters.iter().enumerate() {
                    if parameter.taken.runs() {
                        // Whoever gets the function with fewer arguments may pass anything.
                        let count = args.get(at).map_or(0, |a| self.takes(a));
                        let least = calls.least.entry((*id, at)).or_insert(count);
                        *least = count.min(*least);
                    }
                }
                for (at, a) in args.iter().enumerate() {
                    if parameters.get(at).is_none_or(|p| p.taken != Taken::Quiet) {
                        self.calls(a, calls);
                    }
                }
            }
            Term::Const { .. } | Term::Constructor { .. } => {
                let signature = self.signature(&head);
                for (at, a) in args.iter().enumerate() {
                    let taken = signature.as_ref().and_then(|s| s.parameters.get(at));
                    if taken != Some(&Taken::Quiet) {
                        self.calls(a, calls);
                    }
                }
            }
            Term::Lam(_, body) if args.is_empty() => {
                self.under(0, |names| names.calls(body, calls));
            }
            Term::Let { val, body, .. } if args.is_empty() => {
                self.calls(val, calls);
                let bound = self.takes(val);
                self.under(bound, |names| names.calls(body, calls));
            }
            head if args.is_empty() => {
                with_running_parts(head, &mut |part| {
                    self.calls(part, calls);
                    Term::var(0)
                });
            }
            head => {
                self.calls(head, calls);
                for a in &args {
                    self.calls(a, calls);
                }
            }
        }
    }

    /// The type of the parameter behind the arguments `before` of a function of type `ty`.
    fn parameter_type(&self, ty: &Term, before: &[Term]) -> Option<Term> {
        let mut ty = ty.clone();
        for a in before {
            let Term::Pi(_, codomain) = whnf(self.env, &Context::new(), &ty) else {
                return None;
            };
            ty = subst0(&codomain, a);
        }
        match whnf(self.env, &Context::new(), &ty) {
            Term::Pi(domain, _) => Some(*domain),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElabEnv;
    use ken_kernel::check;

    const SHARED: &str = "
fn keep (f : Nat → Bool) (n : Nat) : Bool = match n { Zero ↦ f n; Suc m ↦ keep f m }
fn order (f : Nat → Nat → Bool) (n : Nat) : Bool = match n { Zero ↦ f n n; Suc m ↦ order f m }
fn next (f : Nat → Nat) (n : Nat) : Nat = match n { Zero ↦ f n; Suc m ↦ next f m }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc m ↦ Suc (plus m b) }
fn leq (a : Nat) (b : Nat) : Bool =
  match a { Zero ↦ True; Suc x ↦ match b { Zero ↦ False; Suc y ↦ leq x y } }
fn pick (k : Nat) : Nat → Bool = match k { Zero ↦ λb. True; Suc m ↦ pick m }
fn act (io : HostIO FullAccess Nat) (n : Nat) : HostIO FullAccess Nat = match n { Zero ↦ io; Suc m ↦ act io m }
fn run (f : Nat → HostIO FullAccess Nat) (n : Nat) : HostIO FullAccess Nat = match n { Zero ↦ f n; Suc m ↦ run f m }
fn kind (n : Nat) : Type = match n { Zero ↦ Nat; Suc m ↦ kind m }
fn kinds (f : Nat → Type) (n : Nat) : Nat = match n { Zero ↦ n; Suc m ↦ kinds f m }
fn three (c : Nat) (a : Nat) : Nat → Bool = pick (plus a c)
fn four (c : Nat) (a : Nat) (b : Nat) : Bool = pick (plus a c) b
fn one (a : Nat) (b : Nat) : Bool = leq a b
fn two (a : Nat) (b : Nat) : Bool = leq a b
theorem itself (n : Nat) : Equal Nat n n = Refl
fn laws (f : (n : Nat) → Equal Nat n n) (n : Nat) : Nat = match n { Zero ↦ n; Suc m ↦ laws f m }
";

    /// `t` without the `λ`s that are only written around a function: `h` for
    /// `(λa b. h a b : T)`, and `c` for `(λg. λa. g a : T) c`.
    fn without_lambdas(t: &Term) -> Term {
        fn bare(f: Term) -> Term {
            let Term::Lam(domain, body) = f else { return f };
            match bare(*body) {
                Term::App(f, a) if *a == Term::var(0) && !mentions_any(&f, 0, 1) => {
                    shift(&f, -1, 0)
                }
                body => Term::lam(*domain, body),
            }
        }
        match map_children(t, &mut without_lambdas) {
            Term::Ascript(f, ty) => match bare((*f).clone()) {
                same if same == *f => Term::Ascript(f, ty),
                Term::Lam(domain, body) if *body != Term::var(0) => {
                    Term::Ascript(Box::new(Term::Lam(domain, body)), ty)
                }
                bare => bare,
            },
            Term::App(f, a) if matches!(&*f, Term::Lam(_, body) if **body == Term::var(0)) => *a,
            t => t,
        }
    }

    /// The parameters of the function whose body is written.
    const PARAMETERS: &str = "(io : HostIO FullAccess Nat) (n : Nat) (l : Nat → Nat → Bool) \
         (p : Nat → Nat → HostIO FullAccess Nat) (some : Option (Nat → Nat → Bool))";

    /// The written form of the body `text` of a function of [`PARAMETERS`], to which every
    /// call passes functions that wait for all of their arguments.
    fn written(ty: &str, text: &str) -> Option<Term> {
        written_of(|env| env.globals["leq"], ty, text)
    }

    /// The same for one that another object calls with functions that nobody knows.
    fn written_of_root(ty: &str, text: &str) -> Option<Term> {
        written_of(|env| env.globals["it"], ty, text)
    }

    fn written_of(root: fn(&ElabEnv) -> GlobalId, ty: &str, text: &str) -> Option<Term> {
        let mut env = ElabEnv::new().expect("checked prelude");
        let source = format!("{SHARED}fn it {PARAMETERS} : {ty} = {text}\n");
        env.elaborate_file(&source)
            .unwrap_or_else(|error| panic!("{error:?}: {text}"));
        let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(env.globals["it"]) else {
            panic!("it has no body");
        };
        // Two functions whose bodies another object holds.
        let exports = ["one", "two"].map(|name| env.globals[name]);
        let view = env.env.with_recursion_barriers(&exports).expect("a view");
        let takes = |id| {
            exports
                .iter()
                .position(|export| *export == id)
                .map(|at| at + 1)
        };
        let (tree, passed) = (
            env.prelude_env.itree_id,
            PassedFunctions::of(root(&env), BTreeMap::new()),
        );
        let written = write_out_names(&view, tree, &takes, &passed, env.globals["it"], body);
        if let Some(written) = &written {
            check(&env.env, &Context::new(), written, ty)
                .unwrap_or_else(|error| panic!("{text}: {error:?}: {written:?}"));
            assert!(without_lambdas(written) == *body, "{text}: {written:?}");
        }
        written
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` section 2. Promise class: durable
    /// invariant. MEASURED: whether one was written, that the kernel gives it the type of
    /// the body, and that it is the body, term for term, once the `λ`s that only stand
    /// around a function are taken away. CLAIMED: the step writes the same function. GAP: the
    /// listed bodies; what the normalizer then does with the arguments is for the rows of
    /// `rt_native_function_handed_on_by_name`.
    #[test]
    fn a_name_that_is_handed_on_gets_its_lambda() {
        for (ty, text) in [
            ("Bool", "order leq n"),
            ("Bool", "keep (leq n) n"),
            ("Bool", "keep (leq (plus n n)) n"),
            ("Bool", "order pick n"),
            // A parameter with some of its arguments, and what is made of it.
            ("Bool", "keep (l n) n"),
            ("Bool", "keep (l (plus n n)) n"),
            ("HostIO FullAccess Nat", "run (p n) n"),
            (
                "HostIO FullAccess Nat",
                "run (match n { Zero ↦ p n; Suc m ↦ p m }) n",
            ),
            ("Nat", "next Suc n"),
            ("Option (Nat → Bool)", "Some (Nat → Bool) (leq n)"),
            (
                "Nat → Nat → Bool",
                "match n { Zero ↦ leq; Suc _ ↦ λa b. leq b a }",
            ),
            (
                "Bool",
                "keep (match n { Zero ↦ λb. True; Suc _ ↦ λb. leq n b }) n",
            ),
        ] {
            assert!(written(ty, text).is_some(), "{text}");
        }
    }

    /// Promise class: durable invariant. MEASURED: where the match stands in the written
    /// body. CLAIMED: what decides is computed once, also if the function is called often:
    /// under the `λ` it would be computed at each call. GAP: that the normalizer keeps it
    /// so.
    #[test]
    fn what_decides_a_choice_stays_outside_the_lambda() {
        let choice = "match plus n n { Zero ↦ λb. True; Suc _ ↦ λb. leq n b }";
        let written = written("Bool", &format!("keep ({choice}) n")).expect("a choice");
        let mut body = &written;
        while let Term::Lam(_, inner) = body {
            body = inner;
        }
        let (_, args) = peel_app(body);
        let (_, handed_on) = peel_app(&args[0]);
        assert!(handed_on.len() == 1 && is_choice(&handed_on[0]), "{body:?}");
    }

    /// The limits of the ruling `evt_7m76zgnn08gqs`. Promise class: durable invariant.
    /// MEASURED: whether anything is written. CLAIMED: a call that has what it needs to
    /// run, a function that answers a host computation, a type or a proof, and a written
    /// `λ` stay as they are. GAP: the listed bodies.
    #[test]
    fn what_needs_no_lambda_stays() {
        for (ty, text) in [
            // One `λ` in the body, two arrows in the type: this call computes.
            ("Bool", "keep (pick n) n"),
            ("Bool", "order (λa b. leq a b) n"),
            ("Bool", "leq (plus n n) n"),
            ("HostIO FullAccess Nat", "run (act io) n"),
            ("Nat", "kinds kind n"),
            ("Nat", "laws itself n"),
            // A parameter by itself, one with all its arguments, and other variables.
            ("Bool", "order l n"),
            ("Bool", "l n n"),
            ("Bool", "match some { None ↦ True; Some f ↦ keep (f n) n }"),
            (
                "(Nat → Nat → Bool) → Bool",
                "match n { Zero ↦ λf. True; Suc _ ↦ λf. keep (f n) n }",
            ),
        ] {
            let written = written(ty, text);
            assert!(written.is_none(), "{text}: {written:?}");
        }
        // Nobody knows what is passed for the parameter of a root.
        for (ty, text) in [
            ("Bool", "keep (l n) n"),
            ("HostIO FullAccess Nat", "run (p n) n"),
        ] {
            let written = written_of_root(ty, text);
            assert!(written.is_none(), "{text}: {written:?}");
        }
    }

    /// A function between two of whose arguments something is computed is handed on by a
    /// choice only as it stands. Promise class: durable invariant (`42 §2`): a `λ` for all
    /// arguments around such a choice would lose what is computed there. MEASURED: whether
    /// the choice stands behind `λg`, for an end and for a twin of it that takes one
    /// argument more. CLAIMED: each kind of end counts what it takes. GAP: the listed ends.
    #[test]
    fn a_choice_is_handed_on_if_each_end_takes_all_arguments() {
        // Whether the first argument of `order` is `(λg. ..) choice`.
        type Written = fn(&str, &str) -> Option<Term>;
        let is_handed_on = |written: Written, end: &str| {
            let choice = format!("match n {{ Zero ↦ λa b. leq b a; Suc _ ↦ {end} }}");
            let Some(mut body) = written("Bool", &format!("order ({choice}) n")) else {
                return false;
            };
            while let Term::Lam(_, inner) = body {
                body = *inner;
            }
            let (_, args) = peel_app(&body);
            let (_, handed_on) = peel_app(&args[0]);
            handed_on.len() == 1 && is_choice(&handed_on[0])
        };
        for (one, two) in [
            // `λ`s, counted in a row.
            ("λa. pick a", "λa b. pick a b"),
            // A definition, with and without an argument, and an export.
            ("pick", "leq"),
            ("three n", "four n"),
            ("one", "two"),
            // A parameter, by what is passed for it.
            ("pick", "l"),
            // A match, and a `let` in front.
            (
                "match n { Zero ↦ leq; Suc _ ↦ pick }",
                "match n { Zero ↦ leq; Suc _ ↦ l }",
            ),
            (
                "let k : Nat = plus n n in λa. pick a",
                "let k : Nat = plus n n in λa b. leq a k",
            ),
            // A variable that a `let` binds takes what its value does. Of others nothing
            // is known.
            (
                "let f : Nat → Nat → Bool = pick in f",
                "let f : Nat → Nat → Bool = leq in f",
            ),
            (
                "match some { None ↦ leq; Some f ↦ f }",
                "match some { None ↦ leq; Some _ ↦ leq }",
            ),
        ] {
            assert!(!is_handed_on(written, one), "{one}");
            assert!(is_handed_on(written, two), "{two}");
        }
        assert!(!is_handed_on(written_of_root, "l"));
        assert!(is_handed_on(written_of_root, "λa b. l a b"));
        // One argument is all that the type of `keep`'s function takes.
        let one = "keep (match n { Zero ↦ l n; Suc m ↦ pick m }) n";
        assert!(written("Bool", one).is_some(), "{one}");
    }

    /// Promise class: durable invariant (`42 §2`). MEASURED: for a function that goes by
    /// its parameter `l : Nat → Nat → Bool`, whether a program around it lets the finished
    /// bodies stand, and whether the second round still writes a `λ`. CLAIMED: the `λ`
    /// stands only if every function that can arrive waits for both arguments. GAP: the
    /// listed ways to arrive; that the driver goes round again is for the rows of
    /// `rt_native_function_parameter_moved_or_partly_applied`.
    #[test]
    fn a_parameter_takes_what_every_call_passes() {
        for (stands, program) in [
            // One call, and another one that passes less.
            (true, "fn main (n : Nat) : Bool = it leq n"),
            (false, "fn main (n : Nat) : Bool = it pick n"),
            (
                false,
                "fn main (n : Nat) : Bool = match it leq n { True ↦ it pick n; False ↦ False }",
            ),
            // With an argument: `four n` takes two more, `three n` one.
            (true, "fn main (n : Nat) : Bool = it (four n) n"),
            (false, "fn main (n : Nat) : Bool = it (three n) n"),
            // Handed through the parameter of another function.
            (
                true,
                "fn via (n : Nat) (g : Nat → Nat → Bool) : Bool =\n  \
                 match n { Zero ↦ it g n; Suc m ↦ via m g }\n\
                 fn main (n : Nat) : Bool = via n leq",
            ),
            (
                false,
                "fn via (n : Nat) (g : Nat → Nat → Bool) : Bool =\n  \
                 match n { Zero ↦ it g n; Suc m ↦ via m g }\n\
                 fn main (n : Nat) : Bool = via n pick",
            ),
            // A function that data holds is not known.
            (
                false,
                "fn main (o : Option (Nat → Nat → Bool)) : Bool =\n  \
                 match o { None ↦ True; Some g ↦ it g Zero }",
            ),
            // `it` stands without its arguments, so whoever gets it may pass anything.
            (
                false,
                "fn give (h : (Nat → Nat → Bool) → Nat → Bool) (n : Nat) : Bool = h pick n\n\
                 fn main (n : Nat) : Bool = give it n",
            ),
        ] {
            let mut env = ElabEnv::new().expect("checked prelude");
            let it = "fn it (l : Nat → Nat → Bool) (n : Nat) : Bool = keep (l n) n";
            env.elaborate_file(&format!("{SHARED}{it}\n{program}\n"))
                .unwrap_or_else(|error| panic!("{error:?}: {program}"));
            let bodies: Vec<_> = ["it", "via", "give", "main"]
                .iter()
                .filter_map(|name| {
                    let id = *env.globals.get(*name)?;
                    match env.env.lookup(id) {
                        Some(Decl::Transparent { body, .. }) => Some((id, body)),
                        _ => None,
                    }
                })
                .collect();
            let (tree, it) = (env.prelude_env.itree_id, env.globals["it"]);
            let mut passed = PassedFunctions::of(env.globals["main"], BTreeMap::new());
            let body = bodies[0].1;
            let write = |passed: &PassedFunctions| {
                write_out_names(&env.env, tree, &|_| None, passed, it, body).is_some()
            };
            assert!(write(&passed), "{program}");
            let falls = passed.fall(&env.env, tree, &|_| None, &bodies);
            assert_eq!(falls, !stands, "{program}");
            assert_eq!(write(&passed), stands, "{program}");
            assert!(
                !passed.fall(&env.env, tree, &|_| None, &bodies),
                "{program}"
            );
        }
    }
}
