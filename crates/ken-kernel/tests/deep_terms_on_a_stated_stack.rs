//! A deep term that the kernel answered before it stopped copying terms is
//! still answered on the same stack (AC-3 of KERNEL-ADMISSION-COPIES-TERMS).
//!
//! Promise class: durable invariant. Each row nests one shape of term and asks
//! one question about it. An overflow ends the test process, and the message
//! names the row's thread.
//!
//! MEASURED: for each shape, that a stack of [`STACK`] octets holds [`DEPTH`]
//! levels, or [`DEPTH_OF_VALUES`], and that the answer is right. CLAIMED: a change
//! of the kernel that makes one level take much more stack does not go unseen. THE
//! GAP: depth is kept for each shape alone, not for a mixture, and a loss that
//! leaves more levels than a row asks for stays green.

use ken_kernel::subst::weaken;
use ken_kernel::{
    check, convert, convert_type, declare_postulate, infer, normalize, whnf, Context, GlobalEnv,
    GlobalId, Level, Term,
};

/// The stack that the kernel runs on, stated here so that no row depends on the
/// machine's own limit. It is the usual size of a main thread on Linux.
const STACK: usize = 8 << 20;

/// The levels of nesting. Before the change a debug build held 444 levels on this
/// stack in the shape with the fewest, nested equalities; 400 leaves a tenth.
const DEPTH: usize = 400;

/// The levels in the one shape that held fewer: functions compared by their
/// values, 387 before the change.
const DEPTH_OF_VALUES: usize = 340;

/// The stack for building, comparing and freeing the terms, which is not what a
/// row asks about: eight times the stated one.
const ROOM: usize = 64 << 20;

/// A small signature: a type `t`, two points of it, and a function `s : t -> t`.
struct Names {
    t: Term,
    z: Term,
    y: Term,
    s: Term,
}

fn ty0() -> Term {
    Term::Type(Level::zero())
}

fn nest(inner: Term, level: impl Fn(Term) -> Term) -> Term {
    nest_to(DEPTH, inner, level)
}

fn nest_to(depth: usize, inner: Term, level: impl Fn(Term) -> Term) -> Term {
    (0..depth).fold(inner, |term, _| level(term))
}

/// Build the question with room, let `ask` run on the stated stack, and judge
/// the answer with room again.
fn row<Q: Send + Sync, A: Send>(
    name: &'static str,
    build: impl FnOnce(&Names) -> Q + Send + 'static,
    ask: impl FnOnce(&GlobalEnv, &Q) -> A + Send + 'static,
    judge: impl FnOnce(&Q, &A) -> bool + Send + 'static,
) {
    let with_room = move || {
        let mut env = GlobalEnv::new();
        let mut postulate = |name: &str, ty: Term| {
            let id = declare_postulate(&mut env, name.into(), vec![], ty).expect("postulate");
            Term::const_(id, vec![])
        };
        let t = postulate("T", ty0());
        let names = Names {
            z: postulate("z", t.clone()),
            y: postulate("y", t.clone()),
            s: postulate("s", Term::pi(t.clone(), t.clone())),
            t,
        };
        let question = build(&names);
        let answer = std::thread::scope(|scope| {
            std::thread::Builder::new()
                .name(name.into())
                .stack_size(STACK)
                .spawn_scoped(scope, || ask(&env, &question))
                .expect("thread")
                .join()
                .expect("the kernel answers")
        });
        assert!(judge(&question, &answer), "{name}: wrong answer");
    };
    std::thread::Builder::new()
        .stack_size(ROOM)
        .spawn(with_room)
        .expect("thread")
        .join()
        .expect("row");
}

/// The weak head of a term about one variable of type `t`.
fn weak_head(name: &'static str, nested: fn(&Names) -> Term, reduces_to_the_variable: bool) {
    row(
        name,
        move |n| (Context::from_types([n.t.clone()]), nested(n)),
        |env, (ctx, term)| whnf(env, ctx, term),
        move |(_, term), head| {
            if reduces_to_the_variable {
                *head == Term::var(0)
            } else {
                head == term
            }
        },
    );
}

#[test]
fn a_spine_of_applications() {
    weak_head(
        "a_spine_of_applications",
        |n| nest(Term::var(0), |f| Term::app(f, n.z.clone())),
        false,
    );
}

#[test]
fn stuck_projections() {
    weak_head(
        "stuck_projections",
        |_| nest(Term::var(0), Term::proj1),
        false,
    );
}

#[test]
fn stuck_eliminators() {
    weak_head(
        "stuck_eliminators",
        |n| {
            nest(Term::var(0), |scrut| Term::Elim {
                fam: GlobalId(4_000_000),
                level_args: vec![],
                params: vec![],
                motive: Box::new(n.z.clone()),
                methods: vec![n.z.clone()],
                indices: vec![],
                scrut: Box::new(scrut),
            })
        },
        false,
    );
}

#[test]
fn stuck_quotient_eliminators() {
    weak_head(
        "stuck_quotient_eliminators",
        |n| {
            nest(Term::var(0), |scrut| Term::QuotElim {
                motive: Box::new(n.z.clone()),
                method: Box::new(n.z.clone()),
                respect: Box::new(n.z.clone()),
                scrut: Box::new(scrut),
            })
        },
        false,
    );
}

#[test]
fn stuck_equalities() {
    weak_head(
        "stuck_equalities",
        |n| {
            nest(Term::var(0), |ty| {
                Term::Eq(Box::new(ty), Box::new(n.z.clone()), Box::new(n.z.clone()))
            })
        },
        false,
    );
}

#[test]
fn stuck_casts() {
    weak_head(
        "stuck_casts",
        |n| {
            nest(Term::var(0), |from| {
                Term::Cast(
                    Box::new(from),
                    Box::new(n.t.clone()),
                    Box::new(n.z.clone()),
                    Box::new(n.z.clone()),
                )
            })
        },
        false,
    );
}

#[test]
fn local_definitions() {
    weak_head(
        "local_definitions",
        |n| {
            nest(Term::var(0), |body| Term::Let {
                ty: Box::new(n.t.clone()),
                val: Box::new(n.z.clone()),
                body: Box::new(weaken(&body, 1)),
            })
        },
        true,
    );
}

#[test]
fn redexes_below_an_argument() {
    row(
        "redexes_below_an_argument",
        |n| {
            let identity = Term::lam(n.t.clone(), Term::var(0));
            let head = nest(Term::var(0), |x| Term::app(identity.clone(), x));
            let ctx = Context::from_types([n.t.clone()]);
            (ctx, Term::app(head, n.z.clone()), n.z.clone())
        },
        |env, (ctx, term, _)| whnf(env, ctx, term),
        |(_, _, z), head| *head == Term::app(Term::var(0), z.clone()),
    );
}

#[test]
fn projections_of_pairs() {
    weak_head(
        "projections_of_pairs",
        |n| nest(Term::var(0), |p| Term::proj2(Term::pair(n.z.clone(), p))),
        true,
    );
}

#[test]
fn projections_of_ascriptions() {
    row(
        "projections_of_ascriptions",
        |n| {
            let ascribed = nest(Term::var(0), |p| {
                Term::proj1(Term::Ascript(Box::new(p), Box::new(n.z.clone())))
            });
            let plain = nest(Term::var(0), Term::proj1);
            (Context::from_types([n.t.clone()]), ascribed, plain)
        },
        |env, (ctx, ascribed, _)| whnf(env, ctx, ascribed),
        |(_, _, plain), head| head == plain,
    );
}

/// Whether `term : ty` is accepted in the empty context.
fn accepted(name: &'static str, question: fn(&Names) -> (Term, Term)) {
    row(
        name,
        question,
        |env, (term, ty)| check(env, &Context::new(), term, ty),
        |_, answer| answer.is_ok(),
    );
}

#[test]
fn checking_arguments_of_arguments() {
    accepted("checking_arguments_of_arguments", |n| {
        let term = nest(n.z.clone(), |x| Term::app(n.s.clone(), x));
        (term, n.t.clone())
    });
}

#[test]
fn checking_functions() {
    accepted("checking_functions", |n| {
        let term = nest(Term::var(0), |body| Term::lam(n.t.clone(), body));
        (term, nest(n.t.clone(), |cod| Term::pi(n.t.clone(), cod)))
    });
}

#[test]
fn checking_pairs() {
    accepted("checking_pairs", |n| {
        let term = nest(n.z.clone(), |second| Term::pair(n.z.clone(), second));
        (term, nest(n.t.clone(), |cod| Term::sigma(n.t.clone(), cod)))
    });
}

#[test]
fn checking_local_definitions() {
    accepted("checking_local_definitions", |n| {
        let term = nest(n.z.clone(), |body| Term::Let {
            ty: Box::new(n.t.clone()),
            val: Box::new(n.z.clone()),
            body: Box::new(body),
        });
        (term, n.t.clone())
    });
}

/// Whether a type is inferred in the empty context, and which.
fn inferred(name: &'static str, question: fn(&Names) -> (Term, Term)) {
    row(
        name,
        question,
        |env, (term, _)| infer(env, &Context::new(), term),
        |(_, ty), answer| answer.as_ref() == Ok(ty),
    );
}

#[test]
fn inferring_function_types() {
    row(
        "inferring_function_types",
        |n| nest(n.t.clone(), |cod| Term::pi(n.t.clone(), cod)),
        |env, term| infer(env, &Context::new(), term),
        |_, answer| matches!(answer, Ok(Term::Type(_))),
    );
}

#[test]
fn inferring_applications() {
    inferred("inferring_applications", |n| {
        let term = nest(n.z.clone(), |x| Term::app(n.s.clone(), x));
        (term, n.t.clone())
    });
}

#[test]
fn inferring_ascriptions() {
    inferred("inferring_ascriptions", |n| {
        let term = nest(n.z.clone(), |x| {
            Term::Ascript(Box::new(x), Box::new(n.t.clone()))
        });
        (term, n.t.clone())
    });
}

/// Two terms that differ at the bottom are told apart.
fn told_apart(name: &'static str, question: fn(&Names) -> (Context, Term, Term, Term)) {
    row(
        name,
        question,
        |env, (ctx, ty, a, b)| convert(env, ctx, ty, a, b),
        |_, equal| !equal,
    );
}

#[test]
fn comparing_arguments_of_arguments() {
    told_apart("comparing_arguments_of_arguments", |n| {
        let over = |bottom: &Term| nest(bottom.clone(), |x| Term::app(n.s.clone(), x));
        (Context::new(), n.t.clone(), over(&n.z), over(&n.y))
    });
}

#[test]
fn comparing_functions_by_their_values() {
    told_apart("comparing_functions_by_their_values", |n| {
        let ty = nest_to(DEPTH_OF_VALUES, n.t.clone(), |cod| {
            Term::pi(n.t.clone(), cod)
        });
        let ctx = Context::from_types([ty.clone(), weaken(&ty, 1)]);
        (ctx, ty, Term::var(0), Term::var(1))
    });
}

#[test]
fn comparing_pairs_by_their_parts() {
    told_apart("comparing_pairs_by_their_parts", |n| {
        let over = |bottom: &Term| nest(bottom.clone(), |x| Term::pair(n.z.clone(), x));
        let ty = nest(n.t.clone(), |cod| Term::sigma(n.t.clone(), cod));
        (Context::new(), ty, over(&n.z), over(&n.y))
    });
}

#[test]
fn comparing_function_types() {
    row(
        "comparing_function_types",
        |n| {
            let over = |bottom: Term| nest(bottom, |cod| Term::pi(n.t.clone(), cod));
            (over(n.t.clone()), over(ty0()))
        },
        |env, (a, b)| convert_type(env, &Context::new(), a, b),
        |_, equal| !equal,
    );
}

/// A term that is its own normal form.
fn normal(name: &'static str, question: fn(&Names) -> Term) {
    row(
        name,
        question,
        |env, term| normalize(env, &Context::new(), term),
        |term, answer| answer == term,
    );
}

#[test]
fn normalizing_arguments_of_arguments() {
    normal("normalizing_arguments_of_arguments", |n| {
        nest(n.z.clone(), |x| Term::app(n.s.clone(), x))
    });
}

#[test]
fn normalizing_functions() {
    normal("normalizing_functions", |n| {
        nest(n.z.clone(), |body| Term::lam(n.t.clone(), body))
    });
}

#[test]
fn a_copy_is_made_and_freed() {
    row(
        "a_copy_is_made_and_freed",
        |n| nest(n.z.clone(), |x| Term::app(n.s.clone(), x)),
        |_, term| drop(term.clone()),
        |_, ()| true,
    );
}
