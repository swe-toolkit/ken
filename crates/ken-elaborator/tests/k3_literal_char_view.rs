//! K3: a fresh literal closes a generic checked ASCII-code witness.
//! The finite table is checked Ken source; its bounds are 0..127.

use std::path::PathBuf;

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{check, convert, whnf, Context, KernelError, Term};

fn checked_ascii_client(env: &mut ElabEnv) -> Result<(), (String, ken_elaborator::ElabError)> {
    assert!(!env.globals.contains_key("map"), "map is not prelude-owned");
    let catalog_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages");
    env.elaborate_module_from_roots(&[catalog_root.clone()], "Data.Collections.Derived")
        .map_err(|error| ("load Data.Collections.Derived.map".to_owned(), error))?;
    env.elaborate_module_from_roots(&[catalog_root], "Core.Classes.LawfulClasses")
        .map_err(|error| ("load Core.Classes.LawfulClasses.charToInt".to_owned(), error))?;
    env.elaborate_file("import Core.Classes.LawfulClasses (charToInt)")
        .map_err(|error| ("import Core.Classes.LawfulClasses (charToInt)".to_owned(), error))?;
    let derived_map = env.globals["Data.Collections.Derived.map"];
    assert!(env.env.transparent_body(derived_map).is_some());
    env.elaborate_file("import Data.Collections.Derived (map)")
        .map_err(|error| ("import Data.Collections.Derived (map)".to_owned(), error))?;
    assert!(
        !env.globals.contains_key("map"),
        "map must come from the checked import"
    );

    let tags = (0..=127)
        .map(|n| format!("Ascii{n}"))
        .collect::<Vec<_>>()
        .join("; ");
    let tag_decl = format!("data AsciiTag : Type where {{ {tags} }}");
    env.elaborate_decl(&tag_decl)
        .map_err(|e| (tag_decl.clone(), e))?;
    let arms = (0..=127)
        .map(|n| format!("Ascii{n} |-> {n}"))
        .collect::<Vec<_>>()
        .join("; ");
    let decode = format!("fn ascii_value (tag : AsciiTag) : Int = match tag {{ {arms} }}");
    env.elaborate_decl(&decode)
        .map_err(|e| (decode.clone(), e))?;
    let rest = [
        "data AsciiCode (n : Int) : Type where { MkAsciiCode : (tag : AsciiTag) -> Equal Int n (ascii_value tag) -> AsciiCode n }",
        "data AllAsciiCodes : List Int -> Type where { NoCodes : AllAsciiCodes (Nil Int); SomeCodes : (n : Int) -> (tail : List Int) -> AsciiCode n -> AllAsciiCodes tail -> AllAsciiCodes (Cons Int n tail) }",
        "const fresh_k3 : String = \"Az\"",
        "const fresh_k3_ascii : AllAsciiCodes (map Char Int charToInt (string_to_list_char fresh_k3)) = SomeCodes 65 (Cons Int 122 (Nil Int)) (MkAsciiCode 65 Ascii65 Proved) (SomeCodes 122 (Nil Int) (MkAsciiCode 122 Ascii122 Proved) NoCodes)",
    ];
    for src in rest {
        env.elaborate_decl(src).map_err(|e| (src.into(), e))?;
    }
    Ok(())
}

#[test]
fn fresh_ascii_literal_closes_generic_checked_finite_code_witness() {
    let mut env = ElabEnv::new().expect("prelude");
    if let Err((src, error)) = checked_ascii_client(&mut env) {
        panic!("checked ASCII client failed at {src}: {error:?}");
    }
    // Independent concrete oracle: no constructor code is inferred from the
    // reducer being tested. Promise: durable semantic invariant on a fresh
    // source literal, not a snapshot of a generated declaration count.
    let body = env.env.transparent_body(env.globals["fresh_k3"]).unwrap().1;
    assert_eq!(scalars(&env, &body), vec![65, 122]);
    let checked_long = format!("const checked_long_view : String = \"{}\"", "x".repeat(64));
    env.elaborate_decl(&checked_long).unwrap();
    let checked_body = env
        .env
        .transparent_body(env.globals["checked_long_view"])
        .unwrap()
        .1;
    assert_eq!(scalars(&env, &checked_body), vec![120; 64]);

    // Stress the new reducer's finite construction separately from the
    // pre-existing general checker recursion limit on deeply nested Lists.
    let long = format!("const long_view : String = \"{}\"", "x".repeat(256));
    env.elaborate_decl(&long).unwrap();
    let body = env
        .env
        .transparent_body(env.globals["long_view"])
        .unwrap()
        .1;
    let reduced = whnf(&env.env, &Context::new(), &string_view(&env, body));
    assert_eq!(list_char_heads(&env, reduced), Some(vec![120; 256]));
}

#[test]
fn deep_checked_literal_view_admits_a_list_on_the_default_sized_stack() {
    // 2 MiB is the Linux libtest default, stated here to make depth a
    // deterministic code property rather than a machine/environment setting.
    // In this client, bypassing the checker-spine repair makes its 96-scalar
    // case stack-overflow; with the repair, both 96 and 256 check. This does
    // not assert a first-failing depth or an unbounded stack guarantee.
    const CHECKER_STACK_BYTES: usize = 2 * 1024 * 1024;
    std::thread::Builder::new()
        .name("k3-list-check-2mib".into())
        .stack_size(CHECKER_STACK_BYTES)
        .spawn(|| {
            let mut env = ElabEnv::new().expect("prelude");
            for length in [96, 256] {
                let source = format!("const deep_{length} : String = \"{}\"", "x".repeat(length));
                env.elaborate_decl(&source).expect("ordinary checked source literal");
                let body = env.env.transparent_body(env.globals[&format!("deep_{length}")])
                    .unwrap().1.clone();
                let view = string_view(&env, body);
                let reduced = whnf(&env.env, &Context::new(), &view);
                let list_char = Term::app(
                    Term::indformer(env.prelude_env.list_id, vec![]),
                    Term::const_(env.globals["Char"], vec![]),
                );
                let checked = ken_kernel::declare_def(&mut env.env, vec![], list_char.clone(), reduced.clone())
                    .expect("ordinary kernel definition must independently check every Cons tail");
                assert_eq!(list_char_heads(&env, reduced), Some(vec![120; length]));
                assert!(env.env.transparent_body(checked).is_some());
            }
            for name in ["left", "right"] {
                env.elaborate_decl(&format!("const {name} : String = \"{}\"", "x".repeat(96)))
                    .expect("independent 96-scalar literal");
            }
            env.elaborate_decl("theorem same_deep_view : Equal (List Char) (string_to_list_char left) (string_to_list_char right) = Refl")
                .expect("ordinary checked Ken client uses both long literal views");
            let char_ty = Term::const_(env.globals["Char"], vec![]);
            let invalid_tail = Term::app(
                Term::app(
                    Term::app(Term::constructor(env.prelude_env.cons_id, vec![]), char_ty.clone()),
                    Term::IntLit(65u32.into()),
                ),
                Term::IntLit(7u32.into()),
            );
            let list_char = Term::app(Term::indformer(env.prelude_env.list_id, vec![]), char_ty);
            assert!(matches!(check(&env.env, &Context::new(), &invalid_tail, &list_char),
                Err(KernelError::TypeMismatch { .. })),
                "iterative application checking must still reject an ill-typed tail");
            let type0 = Term::ty(ken_kernel::Level::Zero);
            let dependent_id = ken_kernel::declare_def(
                &mut env.env,
                vec![],
                Term::pi(type0.clone(), Term::app(
                    Term::indformer(env.prelude_env.list_id, vec![]), Term::var(0),
                )),
                Term::lam(type0, Term::app(
                    Term::constructor(env.prelude_env.nil_id, vec![]), Term::var(0),
                )),
            ).expect("kernel-checked dependent constructor fixture");
            let dependent = Term::app(
                Term::const_(dependent_id, vec![]),
                Term::const_(env.globals["String"], vec![]),
            );
            let list_string = Term::app(
                Term::indformer(env.prelude_env.list_id, vec![]),
                Term::const_(env.globals["String"], vec![]),
            );
            check(&env.env, &Context::new(), &dependent, &list_string)
                .expect("dependent codomain is substituted after its operand checks");
            assert!(matches!(check(&env.env, &Context::new(), &dependent, &list_char),
                Err(KernelError::TypeMismatch { .. })),
                "a different dependent codomain must not be accepted");
        })
        .expect("spawn fixed 2 MiB checker worker")
        .join()
        .expect("checker worker must return normally");
}

fn string_view(env: &ElabEnv, literal: Term) -> Term {
    Term::app(
        Term::const_(env.prelude_env.string_to_list_char_id, vec![]),
        literal,
    )
}

fn list_char_heads(env: &ElabEnv, mut view: Term) -> Option<Vec<u32>> {
    let mut codes = Vec::new();
    let char_ty = Term::const_(env.globals["Char"], vec![]);
    loop {
        view = whnf(&env.env, &Context::new(), &view);
        let (head, args) = ken_kernel::inductive::peel_app(&view);
        if matches!(head, Term::Constructor { id, .. } if id == env.prelude_env.nil_id)
            && args.len() == 1
        {
            return Some(codes);
        }
        if !matches!(head, Term::Constructor { id, .. } if id == env.prelude_env.cons_id)
            || args.len() != 3
        {
            return None;
        }
        let Term::Ascript(pair, annotated_ty) = &args[1] else {
            return None;
        };
        if annotated_ty.as_ref() != &char_ty {
            return None;
        }
        let Term::Pair(carrier, proof) = pair.as_ref() else {
            return None;
        };
        if proof.as_ref() != &Term::const_(env.env.tt_id(), vec![]) {
            return None;
        }
        let Term::IntLit(code) = carrier.as_ref() else {
            return None;
        };
        codes.push(code.to_string().parse::<u32>().ok()?);
        view = args[2].clone();
    }
}

fn scalars(env: &ElabEnv, literal: &Term) -> Vec<u32> {
    let next_id = env.env.next_global_id();
    let reduced = whnf(
        &env.env,
        &Context::new(),
        &string_view(env, literal.clone()),
    );
    assert_eq!(
        env.env.next_global_id(),
        next_id,
        "reduction minted a global"
    );
    let char_ty = Term::const_(env.globals["Char"], vec![]);
    let list_char = Term::app(Term::indformer(env.prelude_env.list_id, vec![]), char_ty);
    check(&env.env, &Context::new(), &reduced, &list_char)
        .expect("the produced List Char must independently kernel-typecheck");
    list_char_heads(env, reduced)
        .expect("literal view must be a typed Nil/Cons spine of checked Char pairs")
}

#[test]
fn neutral_bound_string_and_char_do_not_compute_or_fabricate_a_witness() {
    let mut env = ElabEnv::new().unwrap();
    let ctx = Context::new();
    let string_var = string_view(&env, Term::var(0));
    assert_eq!(whnf(&env.env, &ctx, &string_var), string_var);
    let char_to_int = Term::app(Term::const_(env.globals["charToInt"], vec![]), Term::var(0));
    assert_eq!(
        whnf(&env.env, &ctx, &char_to_int),
        Term::proj1(Term::var(0))
    );
    checked_ascii_client(&mut env).unwrap();
    let cases = [
        "fn no_ascii_from_neutral_string (s : String) : AllAsciiCodes (map Char Int charToInt (string_to_list_char s)) = fresh_k3_ascii",
        "fn no_ascii_from_neutral_char (c : Char) : AsciiCode (charToInt c) = MkAsciiCode 65 Ascii65 Proved",
    ];
    for source in cases {
        let before = env.env.next_global_id();
        let failure = env
            .elaborate_decl(source)
            .expect_err("neutral argument must not acquire a finite witness");
        assert!(
            matches!(
                failure,
                ken_elaborator::ElabError::KernelRejected {
                    error: KernelError::TypeMismatch { .. },
                    ..
                }
            ),
            "neutral boundary rejected for another reason: {failure:?}"
        );
        assert_eq!(
            env.env.next_global_id(),
            before,
            "rejected witness admitted a global"
        );
    }
}

#[test]
fn checked_unicode_scalar_nfc_and_non_ascii_witness_refusal() {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_decl("const composed : String = \"é🙂\"")
        .unwrap();
    env.elaborate_decl("const decomposed : String = \"e\u{301}🙂\"")
        .unwrap();
    let composed = env
        .env
        .transparent_body(env.globals["composed"])
        .unwrap()
        .1
        .clone();
    let decomposed = env
        .env
        .transparent_body(env.globals["decomposed"])
        .unwrap()
        .1
        .clone();
    assert_eq!(scalars(&env, &composed), vec![233, 128578]);
    assert_eq!(scalars(&env, &decomposed), vec![233, 128578]);
    env.elaborate_decl("const empty_view : String = \"\"")
        .unwrap();
    let empty = env
        .env
        .transparent_body(env.globals["empty_view"])
        .unwrap()
        .1
        .clone();
    assert_eq!(scalars(&env, &empty), Vec::<u32>::new());
    checked_ascii_client(&mut env).unwrap();
    let before_refusal = env.env.next_global_id();
    let failure = env.elaborate_decl("const not_ascii : AllAsciiCodes (map Char Int charToInt (string_to_list_char composed)) = SomeCodes 233 (Cons Int 128578 (Nil Int)) (MkAsciiCode 233 Ascii65 Proved) (SomeCodes 128578 (Nil Int) (MkAsciiCode 128578 Ascii122 Proved) NoCodes)")
        .expect_err("non-ASCII scalar cannot equal an ASCII decoder result");
    assert!(
        matches!(
            failure,
            ken_elaborator::ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                ..
            }
        ),
        "unexpected non-ASCII refusal: {failure:?}"
    );
    assert_eq!(
        env.env.next_global_id(),
        before_refusal,
        "rejected code admitted a global"
    );
    let before = env.env.next_global_id();
    assert!(ken_kernel::check::checked_char_literal(&env.env, 0xD800).is_err());
    assert!(ken_kernel::check::checked_char_literal(&env.env, 0x110000).is_err());
    assert_eq!(
        env.env.next_global_id(),
        before,
        "invalid scalar validation allocated globals"
    );
}

#[test]
fn occurrences_convert_from_values_not_literal_ids_and_other_ops_remain_neutral() {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_decl("const first : String = \"--\"").unwrap();
    env.elaborate_decl("const second : String = \"--\"")
        .unwrap();
    env.elaborate_decl("const different : String = \"-.\"")
        .unwrap();
    let get = |name: &str| {
        env.env
            .transparent_body(env.globals[name])
            .unwrap()
            .1
            .clone()
    };
    let a = get("first");
    let b = get("second");
    let c = get("different");
    assert_ne!(
        a, b,
        "independent literals have distinct source occurrences"
    );
    let ty = Term::app(
        Term::indformer(env.prelude_env.list_id, vec![]),
        Term::const_(env.globals["Char"], vec![]),
    );
    let va = string_view(&env, a);
    let vb = string_view(&env, b);
    let vc = string_view(&env, c);
    assert!(convert(&env.env, &Context::new(), &ty, &va, &vb));
    assert!(!convert(&env.env, &Context::new(), &ty, &va, &vc));
    let first_head = |view: &Term| {
        let reduced = whnf(&env.env, &Context::new(), view);
        ken_kernel::inductive::peel_app(&reduced).1[1].clone()
    };
    let ha = first_head(&va);
    let hb = first_head(&vb);
    let hc = first_head(&vc);
    let char_ty = Term::const_(env.globals["Char"], vec![]);
    assert!(convert(&env.env, &Context::new(), &char_ty, &ha, &hb));
    assert!(
        convert(&env.env, &Context::new(), &char_ty, &ha, &hc),
        "first scalar is shared across -- and -. even though whole views differ"
    );
    let second_head = |view: &Term| {
        let reduced = whnf(&env.env, &Context::new(), view);
        let tail = ken_kernel::inductive::peel_app(&reduced).1[2].clone();
        first_head(&tail)
    };
    assert!(convert(
        &env.env,
        &Context::new(),
        &char_ty,
        &second_head(&va),
        &second_head(&vb)
    ));
    assert!(!convert(
        &env.env,
        &Context::new(),
        &char_ty,
        &second_head(&va),
        &second_head(&vc)
    ));
    assert_eq!(
        list_char_heads(&env, whnf(&env.env, &Context::new(), &va)),
        Some(vec![45, 45])
    );
    // No implicit whole-String equality or unrelated primitive evaluation.
    assert_eq!(whnf(&env.env, &Context::new(), &get("first")), get("first"));
    let string_ty = Term::const_(env.globals["String"], vec![]);
    let whole_string_eq = Term::Eq(
        Box::new(string_ty),
        Box::new(get("first")),
        Box::new(get("second")),
    );
    assert!(matches!(
        whnf(&env.env, &Context::new(), &whole_string_eq),
        Term::Eq(..)
    ));
    let eq_int = Term::app(
        Term::app(
            Term::const_(env.globals["eq_int"], vec![]),
            Term::IntLit(45u32.into()),
        ),
        Term::IntLit(45u32.into()),
    );
    // `16 §2.2`: closed `eq_int` computes to the registered truth constructor.
    assert_eq!(
        whnf(&env.env, &Context::new(), &eq_int),
        Term::constructor(env.numeric_env.bool_true_id, vec![])
    );
    let length = env.globals["char_length"];
    let app = Term::app(Term::const_(length, vec![]), get("first"));
    assert_eq!(whnf(&env.env, &Context::new(), &app), app);
    let encode = Term::app(
        Term::const_(env.globals["bytes_encode"], vec![]),
        get("first"),
    );
    assert_eq!(whnf(&env.env, &Context::new(), &encode), encode);

    // Even a well-typed primitive Literal with an elaborator-side value is
    // neutral unless the kernel admitted that exact payload itself.
    let ghost = ken_kernel::declare_primitive(
        &mut env.env,
        vec![],
        Term::const_(env.globals["String"], vec![]),
        ken_kernel::PrimReduction::Literal,
    )
    .unwrap();
    env.num_values.insert(
        ghost,
        ken_elaborator::NumericLitVal::Str(ken_elaborator::NfcString::new("FORGED")),
    );
    let ghost_view = string_view(&env, Term::const_(ghost, vec![]));
    assert_eq!(whnf(&env.env, &Context::new(), &ghost_view), ghost_view);
    let before = env.env.next_global_id();
    assert!(
        ken_kernel::check::register_literal_char_view(
            &mut env.env,
            env.globals["String"],
            env.globals["Char"],
            env.prelude_env.string_to_list_char_id,
            env.prelude_env.list_id,
            env.prelude_env.nil_id,
            env.prelude_env.cons_id,
        )
        .is_err(),
        "registration must not replace the audited operation"
    );
    assert_eq!(env.env.next_global_id(), before);
}

#[test]
fn checked_char_literal_and_view_head_reduce_via_derived_char_to_int() {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_decl("const direct_c : Char = 'β'").unwrap();
    env.elaborate_decl("const via_view : String = \"β\"")
        .unwrap();
    let direct = env
        .env
        .transparent_body(env.globals["direct_c"])
        .unwrap()
        .1
        .clone();
    let from_string = env
        .env
        .transparent_body(env.globals["via_view"])
        .unwrap()
        .1
        .clone();
    let char_ty = Term::const_(env.globals["Char"], vec![]);
    check(&env.env, &Context::new(), &direct, &char_ty)
        .expect("the direct Char pair is independently checked");
    assert_eq!(
        direct,
        Term::Ascript(
            Box::new(Term::pair(
                Term::IntLit(946u32.into()),
                Term::const_(env.env.tt_id(), vec![]),
            )),
            Box::new(char_ty),
        ),
        "a checked Char literal carries its scalar proof"
    );
    let direct_code = Term::app(Term::const_(env.globals["charToInt"], vec![]), direct);
    assert_eq!(
        whnf(&env.env, &Context::new(), &direct_code),
        Term::IntLit(946u32.into())
    );
    let view = whnf(&env.env, &Context::new(), &string_view(&env, from_string));
    let (_, parts) = ken_kernel::inductive::peel_app(&view);
    let from_head = Term::app(
        Term::const_(env.globals["charToInt"], vec![]),
        parts[1].clone(),
    );
    assert_eq!(
        whnf(&env.env, &Context::new(), &from_head),
        Term::IntLit(946u32.into())
    );
}

#[test]
fn interpreter_view_and_codes_use_the_kernel_checked_payload() {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_decl("const parity : String = \"Az🙂\"")
        .unwrap();
    let literal = env
        .env
        .transparent_body(env.globals["parity"])
        .unwrap()
        .1
        .clone();
    let expected = scalars(&env, &literal);
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    let Term::Const { id, .. } = literal else {
        panic!("expected checked literal")
    };
    // An independent, corrupted evaluator-side cache must not change either
    // the view or the scalar: the immutable kernel payload wins.
    store
        .num_values
        .insert(id, EvalVal::Str(ken_elaborator::NfcString::new("WRONG")));
    let list_char = Term::app(
        Term::indformer(env.prelude_env.list_id, vec![]),
        Term::const_(env.globals["Char"], vec![]),
    );
    let observed = eval_checked(
        &string_view(&env, Term::const_(id, vec![])),
        &list_char,
        &env.env,
        &mut store,
    )
    .expect("the checked view erases proof fields before interpretation");
    let mut codes = Vec::new();
    let mut cursor = &observed;
    loop {
        match cursor {
            EvalVal::Ctor { id: ctor, args, .. } if *ctor == env.prelude_env.cons_id => {
                assert_eq!(args.len(), 3);
                let EvalVal::Int(code) = &args[1] else {
                    panic!("expected Char code: {:?}", args[1])
                };
                codes.push(*code as u32);
                cursor = &args[2];
            }
            EvalVal::Ctor { id: ctor, .. } if *ctor == env.prelude_env.nil_id => break,
            other => panic!("expected native List Char ctor, got {other:?}"),
        }
    }
    assert_eq!(expected, vec![65, 122, 128578]);
    assert_eq!(codes, expected);
}
