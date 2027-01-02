//! Folds that read a child's result inside another match with recursive results of its own.
//! Native code reads a recursive result only in the arm that gets it. So such a fold becomes
//! a function that calls itself, and each read is a call where it stands:
//!
//! ```text
//! match t { Node c d ↦ match c { Some p ↦ match d {
//!   None ↦ result p; Some q ↦ add (result p) (result q) } .. } .. }
//! ```
//! becomes `f t`, where
//! ```text
//! f = λt. match t { Node c d ↦ match c { Some p ↦ match d {
//!   None ↦ f p; Some q ↦ add (f p) (f q) } .. } .. }
//! ```
//!
//! What the fold reads from around it is passed on as arguments. The kernel checks `f`, and
//! that it ends. A run computes a child's result where it reads it, as `42 §3.3` asks, and
//! not at all if it does not.
//!
//! Each fold is decided for itself. Some have no such form, among them one over a child in a
//! pair: the kernel sees a function end only if it calls itself with a field of what it
//! matched, and a half of a pair is none. Such a fold stays a fold, with the results bound in
//! front of the match inside which it reads them, and a run that does not read one there sees
//! its fault all the same. In the body of a function that is being made no fold may stand, so
//! there it becomes the whole body of a function that does not call itself.

use super::defined_functions::{binds_functions, define_functions, free_variables};
use super::defined_functions::{Definition, NoDefinitions};
use super::*;
use std::collections::HashSet;

/// A body, ready to be compiled, and the functions made from it.
pub(crate) struct Finished {
    pub(crate) body: Term,
    /// Those that do not call themselves, except through the function whose body it was.
    pub(crate) functions: Vec<Definition>,
    /// Those that do. The functions of a group call each other.
    pub(crate) groups: Vec<Vec<Definition>>,
}

impl Finished {
    pub(crate) fn as_it_is(body: Term) -> Self {
        Self {
            body,
            functions: Vec::new(),
            groups: Vec::new(),
        }
    }
}

/// The normal form `body` with a call of a function for each fold that reads a child's
/// result inside another match with results of its own, if `with_folds` is set, and for
/// each function that it binds. `host` is the family of actions: a fold that performs stays.
///
/// The second answer is whether there was such a fold. After an error `env` holds nothing
/// that was made here. `normalized` is what the normal form was made in and with.
pub(crate) fn with_definitions(
    env: &mut Cow<'_, GlobalEnv>,
    normalized: (&GlobalEnv, &KeptWork),
    host: GlobalId,
    body: Term,
    with_folds: bool,
) -> (Result<Finished, NoDefinitions>, bool) {
    let has_folds = with_folds && has_enclosed_results(env, host, &body);
    if !has_folds && !binds_functions(&body) {
        return (Ok(Finished::as_it_is(body)), false);
    }
    let env = env.to_mut();
    let before = ken_kernel::env_mark(env);
    let finished = defined(env, normalized, host, body, has_folds).or_else(|error| {
        ken_kernel::rollback_to_mark(env, before)?;
        Err(error)
    });
    (finished, has_folds)
}

fn defined(
    env: &mut GlobalEnv,
    normalized: (&GlobalEnv, &KeptWork),
    host: GlobalId,
    body: Term,
    has_folds: bool,
) -> Result<Finished, NoDefinitions> {
    let (body, mut groups, mut around_folds) = match has_folds {
        true => define_folds(env, normalized, host, &body)?,
        false => (body, Vec::new(), Vec::new()),
    };
    let mut functions = Vec::new();
    let mut without_functions = |body: &Term| {
        let (body, made) = define_functions(env, body)?;
        functions.extend(made);
        Ok::<_, NoDefinitions>(body)
    };
    let body = without_functions(&body)?;
    for function in groups.iter_mut().flatten().chain(&mut around_folds) {
        function.body = without_functions(&function.body)?;
    }
    functions.extend(around_folds);
    Ok(Finished {
        body,
        functions,
        groups,
    })
}

/// What stands for a variable of the fold in the function made from it.
#[derive(Clone, Copy)]
enum Place {
    /// The variable of this level.
    Is(usize),
    /// The result of the child that this level holds: a call.
    Result(usize),
    /// The results for the container that this level holds. A match on them becomes one on
    /// the container.
    Evidence(usize),
    /// Nothing. A fold that reads such a variable stays.
    Lost,
}

/// Whether a run of a fold in `t`, a normal form, reads a child's result inside another
/// match with results of its own. One that performs, with an answer of the family `host`,
/// does not count.
fn has_enclosed_results(env: &GlobalEnv, host: GlobalId, t: &Term) -> bool {
    fn walk(env: &GlobalEnv, host: GlobalId, t: &Term, depth: usize) -> bool {
        needs_function(env, host, t, depth)
            || match t {
                Term::Lam(_, x) => walk(env, host, x, depth + 1),
                Term::Let { val, body, .. } => {
                    walk(env, host, val, depth) || walk(env, host, body, depth + 1)
                }
                Term::Pi(..) | Term::Sigma(..) => false,
                Term::Elim { methods, scrut, .. } => {
                    walk(env, host, scrut, depth)
                        || methods.iter().any(|m| walk(env, host, m, depth))
                }
                // No other form binds a variable.
                t => t.children().into_iter().any(|x| walk(env, host, x, depth)),
            }
    }
    walk(env, host, t, 0)
}

/// Whether `t`, under `depth` binders, is a fold that has to become a function.
fn needs_function(env: &GlobalEnv, host: GlobalId, t: &Term, depth: usize) -> bool {
    let Term::Elim {
        fam,
        motive,
        methods,
        ..
    } = t
    else {
        return false;
    };
    can_be_function(env, host, *fam, motive)
        && uses_induction(env, *fam, methods)
        && reads_enclosed(env, *fam, methods, depth)
}

/// Whether a fold over `fam` with this `motive` can become a function: it answers data.
fn can_be_function(env: &GlobalEnv, host: GlobalId, fam: GlobalId, motive: &Term) -> bool {
    let answer = motive_result(motive);
    let performs = matches!(application_head(answer), Term::IndFormer { id, .. } if *id == host);
    let is_data = !performs && !matches!(answer, Term::Pi(..));
    is_data && fam != host && env.all_support_origin(fam).is_none()
}

/// Whether an arm of a match on `fam` reads one of its results, or a part of one, inside
/// another match with results of its own.
fn reads_enclosed(env: &GlobalEnv, fam: GlobalId, methods: &[Term], depth: usize) -> bool {
    results_of_arms(env, fam)
        .into_iter()
        .zip(methods)
        .any(|(arm, method)| {
            let Some((_, body)) = opened(method, arm.binders) else {
                return false;
            };
            let inside = depth + arm.binders;
            let levels: Levels = arm
                .results
                .iter()
                .map(|(result, _)| depth + result)
                .collect();
            levels.iter().any(|level| {
                read_beside_own_results(env, body, inside - 1 - level, inside, &Levels::new())
            }) || parts_read_enclosed(env, body, inside, &levels)
        })
}

/// [`reads_enclosed`] for each match in `t` on one of the `results`.
fn parts_read_enclosed(env: &GlobalEnv, t: &Term, depth: usize, results: &Levels) -> bool {
    match t {
        Term::Lam(_, x) => parts_read_enclosed(env, x, depth + 1, results),
        Term::Let { val, body, .. } => {
            parts_read_enclosed(env, val, depth, results)
                || parts_read_enclosed(env, body, depth + 1, results)
        }
        Term::Pi(..) | Term::Sigma(..) => false,
        Term::Elim {
            fam,
            methods,
            scrut,
            ..
        } => {
            (is_among(scrut, depth, results) && reads_enclosed(env, *fam, methods, depth))
                || parts_read_enclosed(env, scrut, depth, results)
                || methods
                    .iter()
                    .any(|m| parts_read_enclosed(env, m, depth, results))
        }
        t => t
            .children()
            .into_iter()
            .any(|x| parts_read_enclosed(env, x, depth, results)),
    }
}

/// `body` with a call of a function for each fold that [`has_enclosed_results`] finds and
/// that can become one. Then the groups of functions that call themselves, and the functions
/// that do not. The kernel checks each when `env` takes it.
fn define_folds(
    env: &mut GlobalEnv,
    (normal_env, work): (&GlobalEnv, &KeptWork),
    host: GlobalId,
    body: &Term,
) -> Result<(Term, Vec<Vec<Definition>>, Vec<Definition>), NoDefinitions> {
    let mut folds = Folds::of(env, (normal_env, work), host);
    let body = folds.walk(&mut Scope::of(&Context::new()), body)?;
    let made = folds.made;
    if made.is_empty() {
        return Err(NoDefinitions::FoldStays);
    }
    let mut names = BTreeMap::new();
    let (mut groups, mut around_folds) = (Vec::new(), Vec::new());
    for (functions, recur) in made {
        let defined = define_group(env, functions, &mut names)?;
        match recur {
            true => groups.push(defined),
            false => around_folds.extend(defined),
        }
    }
    Ok((renamed(&body, &names), groups, around_folds))
}

/// A function that is not yet defined. Its number stands for it.
struct Open {
    itself: GlobalId,
    ty: Term,
    body: Term,
}

/// The recursive results that the folds around a term have for it.
#[derive(Default)]
struct Around {
    /// Their levels.
    results: Levels,
    /// Whether an arm around the term does not bind them in place, so that any variable
    /// may be one.
    has_unknown: bool,
}

struct Folds<'a> {
    host: GlobalId,
    /// What binds the results of a fold that stays in front.
    head: StrictHead<'a>,
    /// The functions of the group that is being made.
    open: Vec<Open>,
    /// How many functions are begun, in all groups.
    started: u32,
    /// Whether the walk is in the body of a function of the group.
    is_inside: bool,
    /// What the folds around the walk have, in the body that it is in.
    around: Around,
    /// What is finished, each after what it calls, and whether it calls itself. In a group
    /// the function of the outermost fold stands last.
    made: Vec<(Vec<Open>, bool)>,
    /// The folds that were tried and stay, each as [`alone`] gives it. A try walks the whole
    /// fold, and a fold is met again inside each one around it.
    stay: HashSet<Term>,
}

/// What stands for function number `at` until the kernel gives it a name.
fn placeholder(at: u32) -> GlobalId {
    GlobalId(u32::MAX - at)
}

impl<'a> Folds<'a> {
    fn of(
        checked: &'a GlobalEnv,
        (env, work): (&'a GlobalEnv, &'a KeptWork),
        host: GlobalId,
    ) -> Self {
        Self {
            host,
            head: StrictHead {
                env,
                checked,
                work,
                once: true,
                choices: true,
                in_front: true,
            },
            open: Vec::new(),
            started: 0,
            is_inside: false,
            around: Around::default(),
            made: Vec::new(),
            stay: HashSet::new(),
        }
    }

    /// `t` with a call for each fold in it that becomes a function.
    fn walk(&mut self, scope: &mut Scope, t: &Term) -> Result<Term, NoDefinitions> {
        #[cfg(test)]
        WALKS.with(|walks| walks.set(walks.get() + 1));
        let needs = needs_function(self.head.checked, self.host, t, scope.len());
        if !needs && !self.is_inner(t) {
            return self.parts(scope, t);
        }
        let Term::Elim { scrut, .. } = t else {
            unreachable!("only a fold becomes a function");
        };
        // Once, whatever becomes of `t`: else the work doubles with each fold that another
        // one is over.
        let scrut = self.walk(scope, scrut)?;
        let before = (self.open.len(), self.started, self.made.len());
        match self.try_to_define(scope, t) {
            Err(NoDefinitions::FoldStays) => {}
            call => return Ok(Term::app(call?, scrut)),
        }
        self.open.truncate(before.0);
        self.started = before.1;
        self.made.truncate(before.2);
        if self.is_inside {
            return Ok(Term::app(self.define_around(scope, t)?, scrut));
        }
        let bound = bound_in_front(&self.head, scope, t, None);
        self.staying(scope, &bound, scrut)
    }

    /// The fold or match `t`, which stays, over the walked `scrut`.
    fn staying(&mut self, scope: &mut Scope, t: &Term, scrut: Term) -> Result<Term, NoDefinitions> {
        let Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            ..
        } = t
        else {
            unreachable!("only a match has arms");
        };
        Ok(Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.clone(),
            motive: motive.clone(),
            methods: self.arms(scope, *fam, methods)?,
            indices: indices.clone(),
            scrut: Box::new(scrut),
        })
    }

    /// [`Self::walk`] for the parts of `t`, which itself stays.
    fn parts(&mut self, scope: &mut Scope, t: &Term) -> Result<Term, NoDefinitions> {
        Ok(match t {
            Term::Lam(domain, body) => {
                scope.push((**domain).clone());
                let body = self.walk(scope, body);
                scope.pop();
                Term::lam((**domain).clone(), body?)
            }
            Term::Let { ty, val, body } => {
                let walked = self.walk(scope, val)?;
                // The kernel does not know a function that is not yet defined, and in the
                // body of one nothing is bound.
                match self.is_inside {
                    true => scope.push((**ty).clone()),
                    false => scope.bind(self.head.checked, ty, val),
                }
                let body = self.walk(scope, body);
                scope.pop();
                Term::Let {
                    ty: ty.clone(),
                    val: Box::new(walked),
                    body: Box::new(body?),
                }
            }
            Term::Pi(..) | Term::Sigma(..) => t.clone(),
            Term::Elim { scrut, .. } => {
                let scrut = self.walk(scope, scrut)?;
                self.staying(scope, t, scrut)?
            }
            // No other form binds a variable.
            t => {
                let mut error = None;
                let walked = map_children(t, &mut |x| match self.walk(scope, x) {
                    Ok(x) => x,
                    Err(e) => {
                        error = Some(e);
                        x.clone()
                    }
                });
                match error {
                    Some(error) => return Err(error),
                    None => walked,
                }
            }
        })
    }

    /// The arms of a match, each walked with its recursive results marked.
    fn arms(
        &mut self,
        scope: &mut Scope,
        fam: GlobalId,
        methods: &[Term],
    ) -> Result<Vec<Term>, NoDefinitions> {
        let arms = results_of_arms(self.head.checked, fam);
        if arms.len() != methods.len() {
            return Err(NoDefinitions::FoldStays);
        }
        let mut walked = Vec::with_capacity(methods.len());
        for (method, arm) in methods.iter().zip(arms) {
            let around = Around {
                results: arm
                    .results
                    .iter()
                    .map(|(result, _)| scope.len() + result)
                    .chain(self.around.results.iter().copied())
                    .collect(),
                has_unknown: self.around.has_unknown
                    || (!arm.results.is_empty() && leading_lambdas(method) < arm.binders),
            };
            let before = std::mem::replace(&mut self.around, around);
            let method = self.walk(scope, method);
            self.around = before;
            walked.push(method?);
        }
        Ok(walked)
    }

    /// Whether `t` is a fold in the body of a function of the group. Native code can go on
    /// after a call of such a function in one fold at most, and not in one over what the
    /// call answers. So each of them is a function too, and none is left in the bodies.
    fn is_inner(&self, t: &Term) -> bool {
        let Term::Elim {
            fam,
            motive,
            methods,
            ..
        } = t
        else {
            return false;
        };
        self.is_inside
            && can_be_function(self.head.checked, self.host, *fam, motive)
            && uses_induction(self.head.checked, *fam, methods)
    }

    /// The levels of what the fold `t` reads, without what it is a fold of, and of what the
    /// types of that read. [`NoDefinitions::FoldStays`] if it reads a recursive result: as an
    /// argument that is computed at the call, whether the function reads it or not.
    fn captures(&self, scope: &Scope, t: &Term) -> Result<Vec<usize>, NoDefinitions> {
        let Term::Elim {
            params,
            motive,
            methods,
            indices,
            ..
        } = t
        else {
            unreachable!("only a fold becomes a function");
        };
        let depth = scope.len();
        let mut read = BTreeSet::new();
        let mut open = Vec::new();
        let add = |t: &Term, depth: usize, open: &mut Vec<usize>| {
            let mut found = BTreeSet::new();
            free_variables(t, 0, &mut found);
            open.extend(found.into_iter().map(|i| depth - 1 - i));
        };
        let parts = params
            .iter()
            .chain(methods)
            .chain([&**motive])
            .chain(indices);
        for part in parts {
            add(part, depth, &mut open);
        }
        while let Some(level) = open.pop() {
            if read.insert(level) {
                add(type_at(scope, level), level, &mut open);
            }
        }
        match self.around.has_unknown || !read.is_disjoint(&self.around.results) {
            true => Err(NoDefinitions::FoldStays),
            false => Ok(read.into_iter().collect()),
        }
    }

    /// [`Self::define`], unless the same fold was tried before and stays.
    fn try_to_define(&mut self, scope: &mut Scope, t: &Term) -> Result<Term, NoDefinitions> {
        let read = self.captures(scope, t)?;
        let alone = alone(scope, t, &read);
        // A call of a function that is being made can decide the try, and there is no such
        // function elsewhere.
        let is_closed = !self.calls_open(&alone);
        if is_closed && self.stay.contains(&alone) {
            return Err(NoDefinitions::FoldStays);
        }
        let defined = self.define(scope, t, &read);
        if is_closed && matches!(defined, Err(NoDefinitions::FoldStays)) {
            self.stay.insert(alone);
        }
        defined
    }

    /// Makes a function that calls itself of the fold `t` of `scope`, which `read`s these
    /// levels, and answers its call, which still takes what `t` is a fold of.
    fn define(
        &mut self,
        scope: &mut Scope,
        t: &Term,
        read: &[usize],
    ) -> Result<Term, NoDefinitions> {
        let Term::Elim { fam, .. } = t else {
            unreachable!("only a fold becomes a function");
        };
        let depth = scope.len();
        let itself = placeholder(self.started);
        self.started += 1;
        let mut making = Making {
            env: self.head.checked,
            itself,
            fold: *fam,
            captures: read.len(),
            scope: Vec::new(),
            places: Vec::new(),
        };
        for level in 0..depth {
            if read.contains(&level) {
                let ty = making.convert(type_at(scope, level));
                let ty = ty.ok_or(NoDefinitions::FoldStays)?;
                making.bind(ty, Place::Is(making.scope.len()));
            } else {
                making.places.push(Place::Lost);
            }
        }
        let (ty, value) = making.function(t).ok_or(NoDefinitions::FoldStays)?;
        let domains = making.scope;
        let ty = under_arrows(&domains, ty);
        let value = under_lambdas(domains, value);
        let was_inside = std::mem::replace(&mut self.is_inside, true);
        let body = self.apart(|folds, scope| folds.walk(scope, &value));
        self.is_inside = was_inside;
        self.open.push(Open {
            itself,
            ty,
            body: body?,
        });
        if !was_inside {
            self.made.push((std::mem::take(&mut self.open), true));
        }
        Ok(called(itself, read, depth))
    }

    /// Makes a function that does not call itself around the fold `t` of `scope`, which
    /// stands in the body of one that is being made, and answers its call as
    /// [`Self::define`] does. So that body holds no fold ([`Self::is_inner`]), and the kernel
    /// has no call to follow.
    ///
    /// The fold around `t` stays if an arm of `t` calls a function that is being made: that
    /// one then recurs through this function, which the kernel would have to follow after
    /// all, and native code would go on in `t` after the call. It stays too if `t` has
    /// indices, which its function would have to take.
    fn define_around(&mut self, scope: &mut Scope, t: &Term) -> Result<Term, NoDefinitions> {
        let Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            ..
        } = t
        else {
            unreachable!("only a fold becomes a function");
        };
        let parts = params.iter().chain(methods).chain([&**motive]);
        if !indices.is_empty() || parts.into_iter().any(|part| self.calls_open(part)) {
            return Err(NoDefinitions::FoldStays);
        }
        let depth = scope.len();
        let read = self.captures(scope, t)?;
        let mut domains: Vec<_> = read
            .iter()
            .map(|level| in_scope_of(&read, *level, type_at(scope, *level)))
            .collect();
        let taken = params
            .iter()
            .cloned()
            .fold(Term::indformer(*fam, level_args.clone()), Term::app);
        // The argument takes the level after all that the fold can read.
        let all: Vec<_> = read.iter().copied().chain([depth]).collect();
        let under = |t: &Term| in_scope_of(&all, depth + 1, &weaken(t, 1));
        let answer = applied(&weaken(motive, 1), Term::var(0));
        let answer = in_scope_of(&all, depth + 1, &answer);
        let value = Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.iter().map(under).collect(),
            motive: Box::new(under(motive)),
            methods: methods.iter().map(under).collect(),
            indices: Vec::new(),
            scrut: Box::new(Term::var(0)),
        };
        domains.push(in_scope_of(&read, depth, &taken));
        let ty = under_arrows(&domains, answer);
        // A body of its own: the fold stays in it, and another fold in that can become a
        // group of functions.
        let open = std::mem::take(&mut self.open);
        let was_inside = std::mem::replace(&mut self.is_inside, false);
        let inner = domains.clone();
        let body = self.apart(|folds, scope| {
            inner.into_iter().for_each(|domain| scope.push(domain));
            let bound = bound_in_front(&folds.head, scope, &value, None);
            folds.parts(scope, &bound)
        });
        self.is_inside = was_inside;
        self.open = open;
        let itself = placeholder(self.started);
        self.started += 1;
        let function = Open {
            itself,
            ty,
            body: under_lambdas(domains, body?),
        };
        self.made.push((vec![function], false));
        Ok(called(itself, &read, depth))
    }

    /// What `walk` answers for a body of its own, with nothing around it. The marks name
    /// levels of the whole body.
    fn apart<T>(&mut self, walk: impl FnOnce(&mut Self, &mut Scope) -> T) -> T {
        let around = std::mem::take(&mut self.around);
        let marks = self.head.work.faults.results.take();
        let answer = walk(self, &mut Scope::of(&Context::new()));
        self.head.work.faults.results.replace(marks);
        self.around = around;
        answer
    }

    /// Whether `t`, a part of a body being walked, calls a function that is being made. No
    /// call of a finished one stands in it yet.
    fn calls_open(&self, t: &Term) -> bool {
        matches!(t, Term::Const { id, .. } if (0..self.started).any(|at| placeholder(at) == *id))
            || t.children().into_iter().any(|x| self.calls_open(x))
    }
}

/// The fold `t` of `scope`, which `read`s these levels, as a term that is the same wherever the
/// fold stands: a function of what it reads, without what it is a fold of. Whether it becomes
/// a function depends on nothing else but the functions that are being made.
fn alone(scope: &Scope, t: &Term, read: &[usize]) -> Term {
    let mut t = t.clone();
    if let Term::Elim { scrut, .. } = &mut t {
        **scrut = Term::IntLit(0.into());
    }
    let domains: Vec<_> = read
        .iter()
        .map(|level| in_scope_of(read, *level, type_at(scope, *level)))
        .collect();
    under_lambdas(domains, in_scope_of(read, scope.len(), &t))
}

/// The type of the variable of this level, in the scope of those before it.
fn type_at(scope: &Scope, level: usize) -> &Term {
    let variable = scope.len() - 1 - level;
    scope.lookup(variable).expect("a variable in scope")
}

/// `t`, which stands under `depth` binders and reads only those at the `levels`, in a scope
/// that has only these.
fn in_scope_of(levels: &[usize], depth: usize, t: &Term) -> Term {
    let count = levels.iter().filter(|level| **level < depth).count();
    let to: Vec<_> = (0..depth)
        .map(|level| levels.iter().position(|read| *read == level))
        // Any variable will do for one that is not read.
        .map(|at| Term::var(at.map_or(0, |at| count - 1 - at)))
        .collect();
    subst_outer(t, depth, &to, 0)
}

/// The call of the function `itself` with what its fold `read`.
fn called(itself: GlobalId, read: &[usize], depth: usize) -> Term {
    let given = read.iter().map(|level| Term::var(depth - 1 - level));
    given.fold(Term::const_(itself, Vec::new()), Term::app)
}

fn under_arrows(domains: &[Term], ty: Term) -> Term {
    let domains = domains.iter().rev();
    domains.fold(ty, |ty, domain| Term::pi(domain.clone(), ty))
}

/// The fold `t`, a normal form, with each result that it reads inside another match with
/// results of its own bound in front of that match. So native code can carry it as a fold.
/// With `evidence` the same for the matches in `t` on that, which has results of a fold
/// around `t`.
fn bound_in_front(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    evidence: Option<&Levels>,
) -> Term {
    let depth = ctx.len();
    match t {
        Term::Lam(domain, body) => {
            ctx.push((**domain).clone());
            let body = bound_in_front(head, ctx, body, evidence);
            ctx.truncate(depth);
            Term::lam((**domain).clone(), body)
        }
        Term::Let { ty, val, body } => {
            let bound = bound_in_front(head, ctx, val, evidence);
            ctx.bind(head.checked, ty, val);
            let body = bound_in_front(head, ctx, body, evidence);
            ctx.truncate(depth);
            Term::Let {
                ty: ty.clone(),
                val: Box::new(bound),
                body: Box::new(body),
            }
        }
        Term::Pi(..) | Term::Sigma(..) => t.clone(),
        Term::Ascript(x, ty) => {
            let x = bound_in_front(head, ctx, x, evidence);
            Term::Ascript(Box::new(x), ty.clone())
        }
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => {
            let none = Levels::new();
            let around = evidence.unwrap_or(&none);
            let has_results = evidence.is_none_or(|levels| is_among(scrut, depth, levels));
            let faults = &head.work.faults;
            let taken = {
                let results = &faults.results.borrow();
                evidence_of(head.env, super::Place { depth, results }, *fam, scrut)
            };
            // Native code cannot read a result inside that match, whether it can fault or
            // not. So each counts.
            let own = uses_induction(head.env, *fam, methods).then_some(0);
            let marks = arm_results(head.env, *fam, methods.len(), taken, own);
            let arms = results_of_arms(head.env, *fam);
            let mut bound: Vec<_> = methods
                .iter()
                .enumerate()
                .map(|(at, method)| {
                    let mut levels = around.clone();
                    if let Some(arm) = arms.get(at).filter(|_| has_results) {
                        levels.extend(arm.results.iter().map(|(result, _)| depth + result));
                    }
                    let _marked = marks.get(at).map(|marks| faults.mark(depth, marks));
                    bound_in_front(head, ctx, method, Some(&levels))
                })
                .collect();
            if has_results {
                let families: Vec<_> = marks.iter().map(families_of).collect();
                let answer = constant_answer(head.env, *fam, motive);
                share_results(
                    head,
                    ctx,
                    *fam,
                    &mut bound,
                    &marks,
                    &families,
                    answer.as_ref(),
                );
            }
            Term::Elim {
                fam: *fam,
                level_args: level_args.clone(),
                params: params.clone(),
                motive: motive.clone(),
                methods: bound,
                indices: indices.clone(),
                scrut: Box::new(bound_in_front(head, ctx, scrut, Some(around))),
            }
        }
        // No other form binds a variable.
        t => map_children(t, &mut |x| bound_in_front(head, ctx, x, evidence)),
    }
}

/// Defines the functions of a group and adds their names to `names`.
fn define_group(
    env: &mut GlobalEnv,
    group: Vec<Open>,
    names: &mut BTreeMap<GlobalId, GlobalId>,
) -> Result<Vec<Definition>, NoDefinitions> {
    let specs = group.iter().map(|function| {
        (
            "a fold of the native build".to_string(),
            Vec::new(),
            function.ty.clone(),
        )
    });
    let staged = ken_kernel::stage_placeholders(env, specs.collect())?;
    names.extend(
        group
            .iter()
            .map(|f| f.itself)
            .zip(staged.ids().iter().copied()),
    );
    let bodies: Vec<_> = group.iter().map(|f| renamed(&f.body, names)).collect();
    let hinted: Result<Vec<_>, _> = bodies
        .iter()
        .map(|body| reascribe_motives(env, &mut Context::new(), body))
        .collect();
    ken_kernel::admit_pending(env, staged, hinted?).map_err(|(error, _)| error)?;
    let defined = group.into_iter().zip(bodies).map(|(f, body)| Definition {
        id: names[&f.itself],
        ty: f.ty,
        body,
    });
    Ok(defined.collect())
}

/// `t` with the constants of `names` under their new ones.
fn renamed(t: &Term, names: &BTreeMap<GlobalId, GlobalId>) -> Term {
    match t {
        Term::Const { id, .. } if names.contains_key(id) => Term::const_(names[id], Vec::new()),
        t => map_children(t, &mut |x| renamed(x, names)),
    }
}

/// The making of a function from a fold.
struct Making<'a> {
    env: &'a GlobalEnv,
    /// What stands for the function.
    itself: GlobalId,
    /// The family that the fold recurs over.
    fold: GlobalId,
    /// How many of the function's variables are what the fold reads from around it. The
    /// next one is the value that it takes apart.
    captures: usize,
    /// The types of the function's variables in scope, each in the scope of those before.
    scope: Vec<Term>,
    /// What stands for each variable of the fold in scope, by level.
    places: Vec<Place>,
}

impl Making<'_> {
    /// Binds a variable of the function, and one of the fold that `place` stands for.
    fn bind(&mut self, ty: Term, place: Place) {
        self.scope.push(ty);
        self.places.push(place);
    }

    fn var(&self, level: usize) -> Term {
        Term::var(self.scope.len() - 1 - level)
    }

    fn call(&self, child: usize) -> Term {
        let head = Term::const_(self.itself, Vec::new());
        let given = (0..self.captures).map(|level| self.var(level));
        Term::app(given.fold(head, Term::app), self.var(child))
    }

    /// The type of a variable, in the scope of now, reduced to its head.
    fn type_of(&self, level: usize) -> Term {
        let ty = weaken(&self.scope[level], (self.scope.len() - level) as i64);
        whnf(
            self.env,
            &Context::from_types(self.scope.iter().cloned()),
            &ty,
        )
    }

    fn convert(&mut self, t: &Term) -> Option<Term> {
        Some(match t {
            Term::Var(i) => match self.places[self.places.len() - 1 - i] {
                Place::Is(level) => self.var(level),
                Place::Result(child) => self.call(child),
                Place::Evidence(_) | Place::Lost => return None,
            },
            Term::Lam(a, b) => Term::lam(self.convert(a)?, self.under(a, b)?),
            Term::Pi(a, b) => Term::pi(self.convert(a)?, self.under(a, b)?),
            Term::Sigma(a, b) => Term::sigma(self.convert(a)?, self.under(a, b)?),
            Term::Let { ty, val, body } => Term::Let {
                ty: Box::new(self.convert(ty)?),
                val: Box::new(self.convert(val)?),
                body: Box::new(self.under(ty, body)?),
            },
            Term::Elim {
                fam,
                motive,
                methods,
                scrut,
                ..
            } if self.env.all_support_origin(*fam).is_some() => match self.evidence(scrut) {
                Some(container) => self.on_container(*fam, motive, methods, container)?,
                None => self.parts(t)?,
            },
            t => self.parts(t)?,
        })
    }

    fn under(&mut self, domain: &Term, body: &Term) -> Option<Term> {
        let domain = self.convert(domain)?;
        self.bind(domain, Place::Is(self.scope.len()));
        let body = self.convert(body);
        self.scope.pop();
        self.places.pop();
        body
    }

    /// `t`, which binds nothing itself, with its parts converted.
    fn parts(&mut self, t: &Term) -> Option<Term> {
        let mut is_whole = true;
        let converted = map_children(t, &mut |x| {
            let part = if is_whole { self.convert(x) } else { None };
            is_whole &= part.is_some();
            part.unwrap_or_else(|| x.clone())
        });
        is_whole.then_some(converted)
    }

    /// The container whose results `scrut` is.
    fn evidence(&self, scrut: &Term) -> Option<usize> {
        match scrut {
            Term::Ascript(x, _) => self.evidence(x),
            Term::Var(i) => match self.places[self.places.len() - 1 - i] {
                Place::Evidence(container) => Some(container),
                _ => None,
            },
            _ => None,
        }
    }

    /// What stands for the result that comes from the field `child`, in a binder of the
    /// type `result`.
    fn place_of_result(&self, child: usize, result: &Term) -> Place {
        let is = |t: &Term, of: &dyn Fn(GlobalId) -> bool| matches!(application_head(t), Term::IndFormer { id, .. } if of(*id));
        if is(&self.type_of(child), &|id| id == self.fold) {
            Place::Result(child)
        } else if is(result, &|id| self.env.all_support_origin(id).is_some()) {
            Place::Evidence(child)
        } else {
            Place::Lost
        }
    }

    /// The type and the value of the function for the fold `t`, behind what it reads from
    /// around it.
    fn function(&mut self, t: &Term) -> Option<(Term, Term)> {
        let Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            ..
        } = t
        else {
            return None;
        };
        let fam = *fam;
        let ind = self.env.inductive(fam)?;
        if !indices.is_empty() || methods.len() != ind.constructors.len() {
            return None;
        }
        let depth = self.scope.len();
        let here: Option<Vec<_>> = params.iter().map(|p| self.convert(p)).collect();
        let taken = here?
            .into_iter()
            .fold(Term::indformer(fam, level_args.clone()), Term::app);
        let motive_here = self.convert(motive)?;
        let ty = Term::pi(
            taken.clone(),
            applied(&weaken(&motive_here, 1), Term::var(0)),
        );
        // The function's own argument is no variable of the fold.
        self.bind(taken.clone(), Place::Lost);
        let (scrut_scope, places) = (self.scope.len(), self.places.len());
        // The parts of the fold are read as if it stood below that argument.
        let params: Option<Vec<_>> = params.iter().map(|p| self.convert(&weaken(p, 1))).collect();
        let motive = self.convert(&weaken(motive, 1))?;
        let mut arms = Vec::new();
        for (method, c) in methods.iter().zip(&ind.constructors) {
            let shapes = recursive_shapes(self.env, c, fam, ind.params.len()).ok()?;
            let method = weaken(method, 1);
            let (binders, body) = opened(&method, c.args.len() + shapes.len())?;
            let mut domains = Vec::new();
            for (binder, domain) in binders.iter().enumerate() {
                let place = match binder.checked_sub(c.args.len()) {
                    None => Place::Is(self.scope.len()),
                    Some(at) => {
                        let child = scrut_scope + shapes[at].position;
                        self.place_of_result(child, domain)
                    }
                };
                let domain = self.convert(domain)?;
                domains.push(domain.clone());
                self.bind(domain, place);
            }
            let arm = self.convert(body);
            self.scope.truncate(scrut_scope);
            self.places.truncate(places);
            arms.push(under_lambdas(domains, arm?));
        }
        self.scope.truncate(depth);
        self.places.truncate(places - 1);
        let value = Term::Elim {
            fam,
            level_args: level_args.clone(),
            params: params?,
            motive: Box::new(motive),
            methods: arms,
            indices: Vec::new(),
            scrut: Box::new(Term::var(0)),
        };
        Some((ty, Term::lam(taken, value)))
    }

    /// The match with `methods` on the results for a `container`, as a match on that.
    fn on_container(
        &mut self,
        support: GlobalId,
        motive: &Term,
        methods: &[Term],
        container: usize,
    ) -> Option<Term> {
        let (fam, ..) = self.env.all_support_origin(support)?;
        let (ind, evidence) = (self.env.inductive(fam)?, self.env.inductive(support)?);
        let (head, params) = peel_app(&self.type_of(container));
        let Term::IndFormer { id, level_args } = head else {
            return None;
        };
        if id != fam || params.len() != ind.params.len() || methods.len() != ind.constructors.len()
        {
            return None;
        }
        // The motive takes the container and its results. It cannot name those.
        let (binders, answer) = opened(motive, 2)?;
        let taken = self.convert(&binders[0])?;
        self.bind(taken.clone(), Place::Is(self.scope.len()));
        self.places.push(Place::Lost);
        let answer = self.convert(answer);
        self.places.pop();
        self.places.pop();
        self.scope.pop();
        let motive = Term::lam(taken, answer?);
        let mut arms = Vec::new();
        for (ordinal, method) in methods.iter().enumerate() {
            let (c, with) = (&ind.constructors[ordinal], &evidence.constructors[ordinal]);
            let from = all_support_evidence_positions(self.env, support, ordinal).ok()?;
            let own = recursive_shapes(self.env, c, fam, ind.params.len()).ok()?;
            let given = recursive_shapes(self.env, with, support, evidence.params.len()).ok()?;
            let fields = c.args.len();
            let (depth, places) = (self.scope.len(), self.places.len());
            // The container's fields, the results they hold, and what the match itself
            // answers for the containers among them.
            let (binders, body) = opened(method, fields + from.len() + given.len())?;
            let mut domains = Vec::new();
            for domain in &binders[..fields] {
                let domain = self.convert(domain)?;
                domains.push(domain.clone());
                self.bind(domain, Place::Is(self.scope.len()));
            }
            for (field, result) in from.iter().zip(&binders[fields..]) {
                let place = self.place_of_result(depth + field, result);
                self.places.push(place);
            }
            for shape in &own {
                let field = self.var(depth + shape.position);
                let up = (self.scope.len() - depth) as i64;
                let domain = applied(&weaken(&motive, up), field);
                domains.push(domain.clone());
                self.scope.push(domain);
            }
            for shape in &given {
                let field = *from.get(shape.position.checked_sub(fields)?)?;
                let at = own.iter().position(|own| own.position == field)?;
                self.places.push(Place::Is(depth + fields + at));
            }
            let arm = self.convert(body);
            self.scope.truncate(depth);
            self.places.truncate(places);
            arms.push(under_lambdas(domains, arm?));
        }
        Some(Term::Elim {
            fam,
            level_args,
            params,
            motive: Box::new(motive),
            methods: arms,
            indices: Vec::new(),
            scrut: Box::new(self.var(container)),
        })
    }
}

/// `motive` applied to `value`, without the redex.
fn applied(motive: &Term, value: Term) -> Term {
    match motive {
        Term::Ascript(motive, _) => applied(motive, value),
        Term::Lam(_, body) => subst0(body, &value),
        motive => Term::app(motive.clone(), value),
    }
}

#[cfg(test)]
thread_local! {
    /// How many terms [`Folds::walk`] went through.
    static WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElabEnv;

    const TREES: &str = "\
data T = Leaf Int | Node (List T) (List T)
const tree : T = Node (Cons T (Leaf 5) (Cons T (Leaf 1) (Nil T)))
  (Cons T (Node (Cons T (Leaf 7) (Nil T)) (Nil T)) (Cons T (Leaf 2) (Nil T)))
";

    /// What `run` answers for the normalizer's environment, and its work for the function
    /// `name`.
    fn with_work<T>(
        elaborated: &ElabEnv,
        name: &str,
        run: impl FnOnce(&GlobalEnv, &KeptWork) -> T,
    ) -> T {
        let env = &elaborated.env;
        let id = elaborated.globals[name];
        let (_, body) = env.transparent_body(id).expect("a body");
        // As in a native build, no function that calls itself is unfolded.
        let recursive: Vec<_> = recursive_transparent_ids(env).into_iter().collect();
        let barrier = env.with_recursion_barriers(&recursive).expect("barriers");
        let mut work = KeptWork::of(
            env,
            &barrier,
            id,
            &[(id, &body)],
            &BTreeSet::new(),
            elaborated.prelude_env.itree_id,
            KeptFunctions::default(),
            ChoiceFamilies::of(&elaborated.prelude_env),
        );
        work.enter_definition(id);
        run(&barrier, &work)
    }

    /// `TREES` and `source`, and the normal form of its function `name`.
    fn normal_form(source: &str, name: &str) -> (ElabEnv, Term) {
        let mut elaborated = ElabEnv::new().expect("checked prelude");
        elaborated
            .elaborate_file(&format!("{TREES}{source}"))
            .unwrap_or_else(|error| panic!("{error:?}: {source}"));
        let env = &elaborated.env;
        let (_, body) = env
            .transparent_body(elaborated.globals[name])
            .expect("a body");
        let normal = with_work(&elaborated, name, |barrier, work| {
            let (mut ctx, mut memo) = (Context::new(), ClassifyMemo::new());
            let folds = BTreeSet::new();
            normalize_runtime_body(barrier, env, &mut ctx, &body, &folds, work, &mut memo)
        });
        (elaborated, normal)
    }

    /// [`with_definitions`] for `body`, which came from the function `name`.
    fn finished(
        elaborated: &ElabEnv,
        name: &str,
        body: Term,
    ) -> (GlobalEnv, Result<Finished, NoDefinitions>) {
        let mut env = Cow::Owned(elaborated.env.clone());
        let host = elaborated.prelude_env.itree_id;
        let (finished, has_folds) = with_work(elaborated, name, |barrier, work| {
            with_definitions(&mut env, (barrier, work), host, body, true)
        });
        assert!(has_folds);
        (env.into_owned(), finished)
    }

    /// The terms that are walked to finish a chain of so many folds. Each reads the next one in
    /// its leaf arm, and stays, since it gives `total` a function that reads its own result.
    fn walks_of_a_chain(folds: usize) -> usize {
        let fold = |at: usize, held: &str, leaf: &str| {
            format!(
                "data T{at} = Leaf{at} {held}Int | Node{at} P (List T{at}) (List T{at})
fn sum{at} (t : T{at}) : Int = match t {{ Leaf{at} {leaf}; Node{at} x c d ↦ match c {{ Nil ↦ 1;
  Cons p _ ↦ match d {{ Nil ↦ recursive result for p;
    Cons q _ ↦ total (λk. add_int (div_int 60 k) (recursive result for q)) x }} }} }}\n"
            )
        };
        let mut source = "\
data P = Dot Int | Pairs (Option ((x : P) × P)) (List P)
fn total (g : Int → Int) (t : P) : Int = match t { Dot k ↦ g k; Pairs c d ↦ match c { None ↦ 1;
  Some p ↦ match d { Nil ↦ (recursive result for p).1; Cons q rest ↦ add_int
    (add_int (recursive result for p).2 (recursive result for q)) (recursive result for rest) } } }
"
        .to_string();
        source += &fold(0, "", "k ↦ div_int 60 k");
        for at in 1..folds {
            let below = at - 1;
            let leaf = format!("u k ↦ add_int (div_int 60 k) (sum{below} u)");
            source += &fold(at, &format!("T{below} "), &leaf);
        }
        let name = format!("sum{}", folds - 1);
        let (elaborated, body) = normal_form(&source, &name);
        WALKS.with(|walks| walks.set(0));
        let (_, finished) = finished(&elaborated, &name, body);
        assert!(matches!(finished, Err(NoDefinitions::FoldStays)));
        WALKS.with(|walks| walks.get())
    }

    /// Promise class: durable invariant (Architect evt_3dy389hg4bc8g). MEASURED: the terms
    /// that are walked for chains of 6 and 12 folds that stay. CLAIMED: a fold that stays is
    /// tried once, and not again inside each fold around it. That doubled the work with each of
    /// them, so the longer chain took 64 times as much. THE GAP: the walk after a try that
    /// failed is left, so the work grows with the square of the length. And one shape: in a
    /// chain in which the next fold stands inside the function that is handed to the outer one,
    /// the normal form itself doubles (713, 1,883, 4,201, 8,815, 18,021 and 36,411 nodes for 1
    /// to 6 folds). The walk takes about half a step for each of them.
    #[test]
    fn a_fold_that_stays_is_tried_once_in_a_chain() {
        let [six, twelve] = [6, 12].map(walks_of_a_chain);
        assert!(twelve <= 4 * six, "{six} and {twelve} walks");
    }

    /// Promise class: durable invariant (Architect evt_77kgx0137k5ek). MEASURED: the marks
    /// that are set while a body of its own is walked, and after that. CLAIMED: a mark for a
    /// variable of the whole body never stands for one of a function that is made from it.
    /// THE GAP: one mark, for the first variable.
    #[test]
    fn a_body_of_its_own_is_walked_without_the_marks_of_the_whole_one() {
        let (elaborated, _) = normal_form("fn first (t : T) : Int = 1", "first");
        with_work(&elaborated, "first", |barrier, work| {
            let marks = || {
                work.faults
                    .results
                    .borrow()
                    .keys()
                    .copied()
                    .collect::<Vec<_>>()
            };
            let _marked = work.faults.mark(0, &Results::from([(0, NEVER)]));
            let host = elaborated.prelude_env.itree_id;
            let mut folds = Folds::of(&elaborated.env, (barrier, work), host);
            let inside = folds.apart(|_, _| marks());
            assert_eq!([inside, marks()], [vec![], vec![0]]);
        });
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` §3.3. Promise class: durable invariant.
    /// MEASURED: by the kernel, what the fold answers for one tree before and after, and how
    /// many functions it became. CLAIMED: the functions compute what the fold does, and no
    /// fold is left in them. THE GAP: one tree, without a fault.
    #[test]
    fn a_fold_and_the_functions_made_of_it_answer_the_same() {
        let sum = |arm: &str| {
            format!(
                "fn sum (t : T) : Int = match t {{ Leaf k ↦ k; Node c d ↦ match c {{ Nil ↦ 1;
  Cons p more ↦ match d {{ Nil ↦ recursive result for p; Cons q rest ↦ {arm} }} }} }}"
            )
        };
        let (p, q) = ("(recursive result for p)", "(recursive result for q)");
        for (arm, functions) in [
            (format!("add_int (mul_int 10 {p}) {q}"), 1),
            (
                format!("add_int (mul_int 10 {p}) (add_int {q} (recursive result for rest))"),
                2,
            ),
        ] {
            let (elaborated, normal) = normal_form(&sum(&arm), "sum");
            let (env, finished) = finished(&elaborated, "sum", normal.clone());
            let finished = finished.expect("functions");
            let tree = elaborated.env.transparent_body(elaborated.globals["tree"]);
            let (_, tree) = tree.expect("a tree");
            // The kernel reduces a match on evidence only with the type of its motive.
            let [before, after] = [&normal, &finished.body].map(|body| {
                let mut ctx = Context::new();
                let body = reascribe_motives(&env, &mut ctx, body).expect("typed motives");
                ken_kernel::normalize(&env, &ctx, &Term::app(body, tree.clone()))
            });
            assert!(matches!(before, Term::IntLit(_)), "{before:?}");
            assert_eq!(before, after, "{arm}");
            let made: Vec<_> = finished.groups.iter().map(Vec::len).collect();
            assert_eq!(made, [functions], "{arm}");
            fn has_fold(env: &GlobalEnv, t: &Term) -> bool {
                matches!(t, Term::Elim { fam, methods, .. } if uses_induction(env, *fam, methods))
                    || t.children().into_iter().any(|x| has_fold(env, x))
            }
            for function in finished.groups.iter().flatten() {
                assert!(
                    !has_fold(&env, &function.body),
                    "{arm}: {:?}",
                    function.body
                );
            }
        }
    }

    /// SOURCE: `spec/40-runtime/42-evaluation.md` §3.3. Promise class: durable invariant.
    /// MEASURED: a fold that reads the result of a fold around it, which is no function
    /// itself because it answers one. CLAIMED: that result is not handed on as an argument,
    /// where a run would compute it unread, and the environment is left as it was. THE GAP:
    /// no source is known whose normal form has this, so the fold around is built by hand.
    #[test]
    fn a_fold_that_reads_the_result_of_one_around_it_stays() {
        let (elaborated, sum) = normal_form(
            "data N = Z | S N
fn sum (g : Int → Int) (t : T) : Int = match t { Leaf k ↦ g k; Node c d ↦ match c {
  Nil ↦ 1; Cons p _ ↦ match d { Nil ↦ recursive result for p;
    Cons q _ ↦ add_int (recursive result for p) (recursive result for q) } } }",
            "sum",
        );
        let family = |name: &str| Term::indformer(elaborated.globals[name], Vec::new());
        let int = Term::const_(elaborated.globals["Int"], Vec::new());
        let function = Term::pi(int.clone(), int.clone());
        // λt n. match n { Z ↦ λs. s; S m ↦ λs. sum (result m) t }
        let answer = |given: Term| {
            let call = Term::app(Term::app(sum.clone(), given), Term::var(4));
            let next = [family("N"), function.clone(), int.clone()];
            let fold = Term::Elim {
                fam: elaborated.globals["N"],
                level_args: Vec::new(),
                params: Vec::new(),
                motive: Box::new(Term::lam(family("N"), function.clone())),
                methods: vec![
                    Term::lam(int.clone(), Term::var(0)),
                    under_lambdas(next.to_vec(), beta_reduce(&call)),
                ],
                indices: Vec::new(),
                scrut: Box::new(Term::var(0)),
            };
            under_lambdas(vec![family("T"), family("N")], fold)
        };
        let before = elaborated.env.declarations().len();
        let (env, refused) = finished(&elaborated, "sum", answer(Term::var(1)));
        let refused = refused.err().expect("no function");
        assert!(matches!(refused, NoDefinitions::FoldStays), "{refused:?}");
        assert_eq!(env.declarations().len(), before);

        // With a function that is no such result it becomes one.
        let (_, made) = finished(
            &elaborated,
            "sum",
            answer(Term::lam(int.clone(), Term::var(0))),
        );
        assert_eq!(made.expect("a function").groups.len(), 1);
    }
}
