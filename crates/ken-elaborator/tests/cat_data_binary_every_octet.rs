//! APP-COREUTILS-CAT-IS-PROVED: `Data.Binary.EveryOctet`, the step from the 256 octets to one that
//! is not known.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::{ElabEnv, ElabError};

const MODULE: &str = "Data.Binary.EveryOctet";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// Promise class: durable invariant. MEASURED: the trusted base before and after the module loads,
/// after what it imports, and its example. CLAIMED: the package rests on no fact of its own about
/// octets. THE GAP: its premise, which a theorem that uses it has to state.
#[test]
fn the_package_adds_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in ["Core.Logic.Transport", "Data.Collections.Derived"] {
        load(&mut env, provider);
    }
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    load(&mut env, MODULE);
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("the example checks");
    assert_eq!(trusted(&env), before);
}

/// Promise class: durable invariant. MEASURED: a client that walks through the list is accepted if it
/// claims that the first code is 0, each later one is one more than the code before it, and the last
/// is 255. With 1 for the first it is refused. CLAIMED: the list has every code from 0 to 255, in
/// order, so the premise `is_octet` can be met for every octet of a file. THE GAP: the premise itself
/// for each of the 256, which takes the kernel too long.
#[test]
fn the_list_counts_from_0_to_255() {
    // A counter that is handed down would reach the kernel as 256 sums in one another.
    let client = |first: u8| -> Result<(), ElabError> {
        let unit = format!(
            "import Core.Classes.LawfulClasses (IsTrue, bool_and)\n\n\
             import {MODULE} (every_octet)\n\n\
             fn counts_up (before : UInt8) (octets : List UInt8) : Bool =\n  \
               match octets {{\n    \
                 Nil ↦ eq_int (uint8_to_int before) 255;\n    \
                 Cons x rest ↦\n      \
                   bool_and\n        \
                     (eq_int (uint8_to_int x) (add_int (uint8_to_int before) 1))\n        \
                     (counts_up x rest)\n  \
               }}\n\n\
             fn from_first (octets : List UInt8) : Bool =\n  \
               match octets {{\n    \
                 Nil ↦ False;\n    \
                 Cons x rest ↦ bool_and (eq_int (uint8_to_int x) {first}) (counts_up x rest)\n  \
               }}\n\n\
             theorem from_first_to_255 : IsTrue (from_first every_octet) = Proved\n"
        );
        let mut env = ElabEnv::new().expect("prelude");
        env.elaborate_isolated_file_strict_v1(&[catalog_or::catalog_root()], &unit)
            .map(|_| ())
    };
    client(0).expect("the list counts from 0 to 255");
    assert!(matches!(client(1), Err(ElabError::KernelRejected { .. })));
}

/// Promise class: durable invariant. MEASURED: clients that claim something of an octet and prove
/// it with `holds_for_an_octet` from a computation of all cases: that its code is at most 255, at
/// most 254, at least 0, at least 1, and not 128. CLAIMED: a claim that fails for one octet is
/// refused. THE GAP: that the list is complete, which `the_list_counts_from_0_to_255` sees.
#[test]
fn a_claim_that_fails_for_one_octet_is_refused() {
    let client = |claim: &str| -> Result<(), ElabError> {
        let unit = format!(
            "import Core.Classes.LawfulClasses (IsTrue, bool_not)\n\n\
             import {MODULE} (holds_for_an_octet, is_octet)\n\n\
             fn fits (x : UInt8) : Bool = {claim}\n\n\
             theorem for_any (x : UInt8) (known : IsTrue (is_octet x)) : IsTrue (fits x) =\n  \
               holds_for_an_octet fits x Proved known\n"
        );
        let mut env = ElabEnv::new().expect("prelude");
        env.elaborate_isolated_file_strict_v1(&[catalog_or::catalog_root()], &unit)
            .map(|_| ())
    };
    for (claim, holds) in [
        ("leq_int (uint8_to_int x) 255", true),
        ("leq_int (uint8_to_int x) 254", false),
        ("leq_int 0 (uint8_to_int x)", true),
        ("leq_int 1 (uint8_to_int x)", false),
        ("bool_not (eq_int (uint8_to_int x) 128)", false),
    ] {
        match client(claim) {
            Ok(()) => assert!(holds, "{claim} was accepted"),
            Err(ElabError::KernelRejected { .. }) => assert!(!holds, "{claim} was refused"),
            Err(other) => panic!("{claim}: {other:?}"),
        }
    }
}
