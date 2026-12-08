//! `SPEC-JSON-FLOAT-NUMBERS` increment A, AC-1: the two binary64 text
//! conversions (`spec/10-kernel/18a-primitive-registry.md` §5.7.1) enter the
//! trusted base as exactly two primitive identities and nothing else.
//!
//! The registry design names `String.toFloat` and `Float.toString` are
//! realized as the ambient primitives `string_to_float` and
//! `float_to_string` (Architect spelling ruling on AC-0).

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;
use ken_kernel::env::PrimReduction;
use ken_kernel::{Decl, GlobalId, Term};

fn mentions(term: &Term, target: GlobalId) -> bool {
    match term {
        Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. }
            if *id == target =>
        {
            true
        }
        _ => term
            .children()
            .into_iter()
            .any(|child| mentions(child, target)),
    }
}

/// Promise class: durable invariant. MEASURED: on a freshly built
/// environment, the registration-time `trusted_base()` delta; membership of
/// both identities in `trusted_base()` and in the captured pre-source
/// roster; each identity's kernel declaration, registry symbol and type; and
/// every other trusted entry's type.
///
/// CLAIMED: increment A adds exactly the two conversion primitives to the
/// trusted base (AC-1), with the §5.7.1 types, and registers no round-trip
/// fact or other trusted proposition about them.
///
/// THE GAP: the registration delta is measured inside one build. Comparing
/// against the base commit's roster is a cross-build measurement and is
/// reported in the handoff, not asserted here. "No fact about them" is read
/// off declared types: a trusted entry that reaches the conversions only
/// through a transparent definition would not be seen.
#[test]
fn trusted_base_grows_by_exactly_the_two_conversions() {
    let env = ElabEnv::new().expect("base env");
    let to_float = env.numeric_env.string_to_float_id;
    let to_string = env.numeric_env.float_to_string_id;
    let pair = BTreeSet::from([to_float, to_string]);
    assert_eq!(pair.len(), 2, "two distinct identities");

    let delta: BTreeSet<_> = env
        .numeric_env
        .binary64_text_trusted_delta
        .iter()
        .copied()
        .collect();
    assert_eq!(delta, pair, "registration delta is exactly the pair");

    let trusted: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert!(pair.is_subset(&trusted), "both conversions are trusted");
    assert!(
        pair.is_subset(&env.prelude_env.native_trusted_base),
        "both conversions are in the pre-source roster"
    );

    let string = env.bytes_env.string_id;
    let float = env.numeric_env.float_id;
    let option = env.prelude_env.option_id;
    for (id, symbol, domain, payload) in [
        (to_float, "string_to_float", string, float),
        (to_string, "float_to_string", float, string),
    ] {
        assert_eq!(
            env.globals.get(symbol),
            Some(&id),
            "{symbol} is the ambient spelling"
        );
        let Some(Decl::Primitive {
            ty,
            reduction,
            level_params,
            ..
        }) = env.env.lookup(id)
        else {
            panic!("{symbol} must be a kernel primitive");
        };
        assert!(level_params.is_empty(), "{symbol} is monomorphic");
        assert_eq!(
            *reduction,
            PrimReduction::Op { symbol },
            "{symbol} registry symbol"
        );
        let expected = Term::pi(
            Term::const_(domain, vec![]),
            Term::app(
                Term::indformer(option, vec![]),
                Term::const_(payload, vec![]),
            ),
        );
        assert_eq!(*ty, expected, "{symbol} type");
    }

    for id in trusted.difference(&pair) {
        let Some((_, ty)) = env.env.const_type(*id) else {
            continue;
        };
        assert!(
            !mentions(&ty, to_float) && !mentions(&ty, to_string),
            "trusted entry {id:?} states a fact about a binary64 text conversion"
        );
    }
}

/// Promise class: durable invariant. MEASURED: elaborating source that
/// applies both ambient spellings at their §5.7.1 types. CLAIMED: the
/// conversions are compiler vocabulary, visible without an import. THE GAP:
/// elaboration only; evaluation is the interpreter's and CLI tests' subject.
#[test]
fn source_names_the_conversions_without_an_import() {
    let mut env = ElabEnv::new().expect("base env");
    env.elaborate_file(
        "fn parse (s : String) : Option Float = string_to_float s\n\
         fn render (x : Float) : Option String = float_to_string x\n",
    )
    .expect("both ambient conversions elaborate at their registered types");
}
