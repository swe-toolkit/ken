//! The parameters that can only be functions without a fault.
//!
//! A call of a parameter can run any function of the program. If one of those can fault, the
//! call would have to stay where the program has it, and with it the rest of a loop that is
//! handed on as an argument:
//!
//! ```text
//! lines writer (Cons x r) = then writer x (lines writer r)
//! ```
//!
//! So this asks which functions reach a parameter. It starts with every parameter harmless and
//! takes away each one that some call hands a function that can fault, which makes more
//! functions ones that can, until nothing is taken away. Then no call of a parameter that is
//! left faults in any run: the first one that did would call a function that was handed over
//! by a call read here, and that function faults only through an earlier such call.

use super::*;

/// For each definition, those of its parameters, by position, that are functions, and how many
/// arguments such a function takes.
pub(super) type Parameters = BTreeMap<GlobalId, BTreeMap<usize, usize>>;

/// The parameters of `bodies` that are functions of a known number of arguments. Those of the
/// `root` are left out: its callers are not in the program.
pub(super) fn function_parameters(
    env: &GlobalEnv,
    root: GlobalId,
    bodies: &BTreeMap<GlobalId, Term>,
) -> Parameters {
    let mut all = Parameters::new();
    for (id, body) in bodies {
        let Some(Decl::Transparent { ty, .. }) = env.lookup(*id) else {
            continue;
        };
        if *id == root {
            continue;
        }
        let (mut ctx, mut ty) = (Context::new(), ty.clone());
        let mut of = BTreeMap::new();
        for at in 0..leading_lambdas(body) {
            let Term::Pi(domain, codomain) = whnf(env, &ctx, &ty) else {
                break;
            };
            if let Some(takes @ 1..) = arguments_taken(env, &ctx, &domain) {
                of.insert(at, takes);
            }
            ctx.push(*domain);
            ty = *codomain;
        }
        if !of.is_empty() {
            all.insert(*id, of);
        }
    }
    all
}

/// How many arguments a value of type `ty` takes before it answers with data. None is known
/// if the answer may be a function too, as that of a type variable or of a type that stays
/// folded.
fn arguments_taken(env: &GlobalEnv, ctx: &Context, ty: &Term) -> Option<usize> {
    let mut ctx = ctx.clone();
    let mut ty = whnf(env, &ctx, ty);
    let mut count = 0;
    while let Term::Pi(domain, codomain) = ty {
        count += 1;
        ctx.push(*domain);
        ty = whnf(env, &ctx, &codomain);
    }
    let is_data = match application_head(&ty) {
        Term::IndFormer { .. } => true,
        Term::Const { id, .. } => matches!(
            env.lookup(*id),
            Some(Decl::Primitive {
                reduction: PrimReduction::OpaqueType,
                ..
            })
        ),
        _ => false,
    };
    is_data.then_some(count)
}

/// `finished`, and the checked body of every other definition that these name, and so on: a
/// call in one of those hands functions over too.
pub(super) fn with_those_they_name(
    env: &GlobalEnv,
    mut finished: BTreeMap<GlobalId, Term>,
) -> BTreeMap<GlobalId, Term> {
    let mut open = BTreeSet::new();
    finished
        .values()
        .for_each(|body| named_constants(body, &mut open));
    while let Some(id) = open.pop_first() {
        if finished.contains_key(&id) {
            continue;
        }
        if let Some((_, body)) = env.transparent_body(id) {
            named_constants(&body, &mut open);
            finished.insert(id, body);
        }
    }
    finished
}

impl Reach {
    /// What can fault in the program `bodies`, where `start` knows how many arguments a
    /// definition needs before it calls a function it was given. `all` are the parameters
    /// that may be harmless.
    pub(super) fn with_harmless(
        env: &GlobalEnv,
        bodies: &BTreeMap<GlobalId, Term>,
        all: Parameters,
        start: impl Fn(&Parameters) -> Self,
    ) -> Self {
        let mut harmless = all;
        loop {
            let reach = Reach {
                harmless: harmless.clone(),
                ..start(&harmless)
            };
            let reach = reach.close(env, bodies).count_arguments(env, bodies);
            let mut faulting = BTreeSet::new();
            for (id, body) in bodies {
                let _marked = reach.mark(0, &reach.harmless_in(*id, body));
                reach.hands_faults(env, &mut Context::new(), body, &mut faulting);
            }
            if faulting.is_empty() {
                return reach;
            }
            for (id, at) in faulting {
                if let Some(of) = harmless.get_mut(&id) {
                    of.remove(&at);
                }
            }
        }
    }

    /// The marks for the harmless parameters of `id` in `body`, which is its own or came from
    /// it and has nothing around it. A parameter is a variable of `body` only if that is
    /// written as a function so far: behind a match or a `let` its level is another's.
    pub(super) fn harmless_in(&self, id: GlobalId, body: &Term) -> Results {
        let parameters = self.harmless.get(&id).into_iter().flatten();
        let own = parameters.take_while(|(at, _)| **at < leading_lambdas(body));
        own.map(|(at, _)| (*at, NEVER)).collect()
    }

    /// Collects in `found` each parameter in [`Self::harmless`] for which a call in `t` hands
    /// over a function that can fault, one that nobody knows, or nothing yet.
    fn hands_faults(
        &self,
        env: &GlobalEnv,
        ctx: &mut Context,
        t: &Term,
        found: &mut BTreeSet<(GlobalId, usize)>,
    ) {
        let depth = ctx.len();
        match t {
            Term::Const { .. } | Term::App(..) => {
                let (head, args) = peel_app(t);
                if let Term::Const { id, .. } = &head {
                    for (at, takes) in self.harmless.get(id).into_iter().flatten() {
                        let handed = args.get(*at);
                        if handed.is_none_or(|f| self.faults_if_called(env, depth, f, *takes)) {
                            found.insert((*id, *at));
                        }
                    }
                } else {
                    self.hands_faults(env, ctx, &head, found);
                }
                for a in &args {
                    self.hands_faults(env, ctx, a, found);
                }
            }
            Term::Lam(domain, body) => {
                ctx.push((**domain).clone());
                self.hands_faults(env, ctx, body, found);
            }
            // A type does not run.
            Term::Pi(..) | Term::Sigma(..) => {}
            Term::Let { ty, val, body } => {
                self.hands_faults(env, ctx, val, found);
                let takes = arguments_taken(env, ctx, ty).unwrap_or(0);
                let is_harmless = takes > 0 && !self.faults_if_called(env, depth, val, takes);
                let marks = is_harmless.then_some((0, NEVER)).into_iter().collect();
                let _marked = self.mark(depth, &marks);
                ctx.push((**ty).clone());
                self.hands_faults(env, ctx, body, found);
            }
            Term::Elim {
                fam,
                motive,
                methods,
                scrut,
                ..
            } => {
                self.hands_faults(env, ctx, scrut, found);
                let results = self.arm_results_at(env, depth, *fam, motive, methods, scrut);
                for (method, results) in methods.iter().zip(&results) {
                    let _marked = self.mark(depth, results);
                    self.hands_faults(env, ctx, method, found);
                }
            }
            t => {
                for x in t.children() {
                    self.hands_faults(env, ctx, x, found);
                }
            }
        }
        ctx.truncate(depth);
    }

    /// Whether the function `f`, which takes `takes` arguments, can fault once it has some of
    /// them or all.
    fn faults_if_called(&self, env: &GlobalEnv, depth: usize, f: &Term, takes: usize) -> bool {
        let after = self.runs_after.as_ref().expect("the arguments are counted");
        (1..=takes).any(|given| self.runs(env, after, depth, f, given))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::ElabEnv;

    /// The program `source`, and what can fault in it if it holds the definitions `names`, of
    /// which the first is called from outside.
    pub(in crate::omega_erasure) fn faults_of(source: &str, names: &[&str]) -> (ElabEnv, Reach) {
        let mut elaborated = ElabEnv::new().expect("checked prelude");
        elaborated
            .elaborate_file(source)
            .unwrap_or_else(|error| panic!("{error:?}: {source}"));
        let env = &elaborated.env;
        // As in a native build, no function that calls itself is unfolded.
        let recursive: Vec<_> = recursive_transparent_ids(env).into_iter().collect();
        let barrier = env.with_recursion_barriers(&recursive).expect("barriers");
        let bodies = names.iter().map(|name| {
            let id = elaborated.globals[*name];
            (id, env.transparent_body(id).expect("a body").1)
        });
        let bodies: Vec<_> = bodies.collect();
        let bodies: Vec<_> = bodies.iter().map(|(id, body)| (*id, body)).collect();
        let faults = Reach::of(
            env,
            &barrier,
            bodies[0].0,
            &bodies,
            &BTreeSet::new(),
            elaborated.prelude_env.itree_id,
            &KeptFunctions::default(),
            ChoiceFamilies::of(&elaborated.prelude_env),
        );
        (elaborated, faults)
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` §2; Architect evt_77kgx0137k5ek. Promise
    /// class: durable invariant. MEASURED: which parameters of a program are found to be
    /// harmless. CLAIMED: a parameter is one only if each function that reaches it is known
    /// and faults with none of its arguments, and if its type shows how many it takes. THE
    /// GAP: these forms of a call. That native code then keeps each fault in its place is in
    /// `rt_native_rest_of_the_work_as_an_argument`.
    #[test]
    fn a_parameter_is_harmless_if_no_call_hands_it_a_function_that_can_fault() {
        // Each calls itself, so that its calls stay, and gets its function in `run`.
        let functions = [
            ("gets_none", "Int → Int", "f x", "(λy. y)", true),
            ("gets_one", "Int → Int", "f x", "divides", false),
            // `gets_one` can fault only because its own parameter can.
            (
                "gets_it_later",
                "Int → Int",
                "f x",
                "(λy. gets_one Zero divides y)",
                false,
            ),
            ("gets_an_unknown_one", "Int → Int", "f x", "k", false),
            (
                "gets_one_that_faults_early",
                "Int → Int → Int",
                "f x x",
                "(λa. let q : Int = divides a in λb. add_int q b)",
                false,
            ),
            (
                "answers_another_function",
                "Int → Op",
                "f x x",
                "(λa. λb. b)",
                true,
            ),
        ];
        let mut source = "const Op : Type = Int → Int
fn divides (x : Int) : Int = div_int 10 x
"
        .to_string();
        let mut sum = "k x".to_string();
        for (name, ty, call, handed, _) in functions {
            source += &format!(
                "fn {name} (n : Nat) (f : {ty}) (x : Int) : Int =
  match n {{ Zero ↦ {call}; Suc m ↦ {name} m f (add_int x 1) }}
"
            );
            sum = format!("add_int ({sum}) ({name} n {handed} x)");
        }
        source += &format!(
            "fn of_any_type (a : Type) (n : Nat) (f : Int → a) (x : Int) : a =
  match n {{ Zero ↦ f x; Suc m ↦ of_any_type a m f (add_int x 1) }}
fn run (n : Nat) (k : Int → Int) (x : Int) : Int =
  add_int ({sum}) (of_any_type Int n (λy. y) x)
"
        );
        let names = functions.map(|(name, ..)| name);
        let names = [&["run", "of_any_type", "divides"][..], &names].concat();
        let (elaborated, faults) = faults_of(&source, &names);
        let harmless = |name: &str| {
            let of = faults.harmless.get(&elaborated.globals[name]);
            of.into_iter()
                .flatten()
                .map(|(at, _)| *at)
                .collect::<Vec<_>>()
        };
        for (name, .., is_harmless) in functions {
            let expected = if is_harmless { vec![1] } else { vec![] };
            assert_eq!(harmless(name), expected, "{name}");
        }
        for name in ["run", "of_any_type"] {
            assert!(harmless(name).is_empty(), "{name}");
        }
    }

    /// Promise class: durable invariant (Architect evt_77kgx0137k5ek, condition 5). The analysis
    /// gets the bodies of `run` and `gets` alone. `run` names `outer`, that names `inner`, and
    /// only `inner` hands `gets` its second function. Both call themselves, so neither is unfolded
    /// where it is named. MEASURED: whether the parameter of `gets` is harmless, for a function
    /// that divides and for one that does not. CLAIMED: a call counts also if it stands in a
    /// definition that the finished bodies only name, at any distance. THE GAP: no program is
    /// known whose finished bodies leave such a definition out.
    #[test]
    fn a_call_in_a_definition_that_is_only_named_counts_too() {
        for (handed, expected) in [("divides", vec![]), ("(λy. y)", vec![1])] {
            let (elaborated, faults) = faults_of(
                &format!(
                    "fn divides (x : Int) : Int = div_int 10 x
fn gets (n : Nat) (f : Int → Int) (x : Int) : Int =
  match n {{ Zero ↦ f x; Suc m ↦ gets m f (add_int x 1) }}
fn inner (n : Nat) (x : Int) : Int =
  match n {{ Zero ↦ gets n {handed} x; Suc m ↦ inner m x }}
fn outer (n : Nat) (x : Int) : Int = match n {{ Zero ↦ inner n x; Suc m ↦ outer m x }}
fn run (n : Nat) (x : Int) : Int =
  add_int (div_int 10 x) (add_int (gets n (λy. y) x) (outer n x))"
                ),
                &["run", "gets"],
            );
            let of = faults.harmless.get(&elaborated.globals["gets"]);
            let harmless: Vec<_> = of.into_iter().flatten().map(|(at, _)| *at).collect();
            assert_eq!(harmless, expected, "{handed}");
        }
    }

    /// Promise class: durable invariant (Architect evt_77kgx0137k5ek). In `behind`, the second
    /// parameter is a variable only after the match has bound `g`, which comes out of data.
    /// MEASURED: whether the calls of `g` and of the parameter can fault, and that of the same
    /// parameter in `in_front`. CLAIMED: a parameter's mark never stands for another variable.
    /// THE GAP: a native build takes such a pair of data apart first, so no program is known
    /// that gets here.
    #[test]
    fn a_parameter_behind_a_match_is_not_taken_for_what_the_match_binds() {
        let (elaborated, faults) = faults_of(
            "data Box = MkBox (Int → Int)
fn behind (b : Box) : (Int → Int) → Int → Int =
  match b { MkBox g ↦ λh. λx. add_int (g x) (h x) }
fn in_front (b : Box) (h : Int → Int) (x : Int) : Int = add_int x (h x)
fn run (b : Box) (x : Int) : Int =
  add_int (div_int 10 x) (add_int (behind b (λy. y) x) (in_front b (λy. y) x))",
            &["run", "behind", "in_front"],
        );
        let env = &elaborated.env;
        let can_fault = |name: &str, depth: usize, level: usize| {
            let id = elaborated.globals[name];
            let (_, body) = env.transparent_body(id).expect("a body");
            let _marked = faults.mark(0, &faults.harmless_in(id, &body));
            let call = Term::app(Term::var(depth - 1 - level), Term::var(0));
            faults.mentions(env, depth, &call)
        };
        // Around the calls in `behind` stand `b`, `g`, `h` and `x`.
        assert_eq!([1, 2].map(|level| can_fault("behind", 4, level)), [true; 2]);
        assert!(!can_fault("in_front", 3, 1));
    }
}
