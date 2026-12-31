//! Functions that a body hands on by their name. Native code takes a function only where a
//! `λ` is written, so one is written around the name:
//!
//! ```text
//! get leq key t        becomes  get (λa b. leq a b) key t
//! keep (leq (f n)) xs  becomes  keep ((λa b. leq a b) (f n)) xs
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
//! That a parameter has a type with two arrows says nothing of the function that is passed
//! for it. One argument is always safe: the choice is made before, and every function waits
//! for its next argument.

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
    /// Data, or anything that ends in a host computation.
    Other,
}

struct Signature {
    ty: Term,
    /// How many arguments a call takes before it runs. `None` if that is not known.
    takes: Option<usize>,
    /// Whether the name gets its `λ` where it has fewer.
    is_written: bool,
    parameters: Vec<Taken>,
}

struct Names<'a> {
    env: &'a GlobalEnv,
    host_tree: GlobalId,
    /// For each variable in scope, how many arguments it takes before it runs. That is
    /// known only of one that a `let` binds, and 0 stands for the others.
    scope: Vec<usize>,
    signatures: BTreeMap<GlobalId, Option<std::rc::Rc<Signature>>>,
    written: bool,
}

/// `t`, a normal form, with a `λ` around each function that it hands on by its name, and
/// around each choice between functions that a definition is called with. `None` if there
/// is nothing to write. The result is to be normalized again.
pub(crate) fn write_out_names(env: &GlobalEnv, host_tree: GlobalId, t: &Term) -> Option<Term> {
    let mut names = Names {
        env,
        host_tree,
        scope: Vec::new(),
        signatures: BTreeMap::new(),
        written: false,
    };
    let t = names.walk(t);
    names.written.then_some(t)
}

/// The first `count` domains of `ty`, each in the scope of those before it.
fn domains_of(env: &GlobalEnv, ty: &Term, count: usize) -> Vec<Term> {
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

impl Names<'_> {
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
            (_, Term::IndFormer { id, .. }) if *id == self.host_tree => Taken::Other,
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
                Some(Decl::Transparent { body, .. }) => Some(leading_lambdas(body)),
                Some(Decl::Primitive { .. }) => Some(parameters.len()),
                // Another object holds the body of a library function.
                Some(Decl::Opaque { .. } | Decl::Inductive(_)) | None => None,
            },
            _ => Some(parameters.len()),
        };
        Ok(Signature {
            is_written: is_function,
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

    /// How many more arguments the function `t` takes before it computes anything. What
    /// is outside its `λ`s has been computed by then.
    fn takes(&mut self, t: &Term) -> usize {
        let (head, args) = peel_app(t);
        let takes = match &head {
            Term::Ascript(x, _) => self.takes(x),
            Term::Lam(..) => leading_lambdas(&head),
            Term::Var(i) => {
                let level = self.scope.len().checked_sub(i + 1);
                level.map_or(0, |level| self.scope[level])
            }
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
            let is_handed_on = definition && taken == Some(Taken::Function) && is_choice(a);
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
fn elsewhere (a : Nat) (b : Nat) : Bool = leq a b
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
         (some : Option (Nat → Nat → Bool))";

    /// The written form of the body `text` of a function of [`PARAMETERS`].
    fn written(ty: &str, text: &str) -> Option<Term> {
        let mut env = ElabEnv::new().expect("checked prelude");
        let source = format!("{SHARED}fn it {PARAMETERS} : {ty} = {text}\n");
        env.elaborate_file(&source)
            .unwrap_or_else(|error| panic!("{error:?}: {text}"));
        let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(env.globals["it"]) else {
            panic!("it has no body");
        };
        // A function whose body another object holds.
        let exports = [env.globals["elsewhere"]];
        let view = env.env.with_recursion_barriers(&exports).expect("a view");
        let written = write_out_names(&view, env.prelude_env.itree_id, body);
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
            // Of a parameter only the type is known.
            ("Bool", "order l n"),
            ("Bool", "keep (l n) n"),
        ] {
            let written = written(ty, text);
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
        let is_handed_on = |end: &str| {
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
            // A definition, with and without an argument.
            ("pick", "leq"),
            ("three n", "four n"),
            // What a parameter or a library function does is not known.
            ("l", "λa b. l a b"),
            ("elsewhere", "λa b. elsewhere a b"),
            // A match, and a `let` in front.
            (
                "match n { Zero ↦ leq; Suc _ ↦ pick }",
                "match n { Zero ↦ leq; Suc _ ↦ λa b. leq b a }",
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
            assert!(!is_handed_on(one), "{one}");
            assert!(is_handed_on(two), "{two}");
        }
        // One argument is all that the type of `keep`'s function takes.
        let one = "keep (match n { Zero ↦ l n; Suc m ↦ pick m }) n";
        assert!(written("Bool", one).is_some(), "{one}");
    }
}
