//! APP-COREUTILS-TR-DROP-IN: the law of `Data.Binary.OctetTable`, what it trusts, and that
//! only the module makes tables. What a look-up gives when it runs is in `ken-cli`'s test
//! `cat_coreutils_tr`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const MODULE: &str = "Data.Binary.OctetTable";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// AC of the frame's deliverable, "proved". Promise class: durable invariant.
///
/// MEASURED: a client that states the law for every function and octet, with nothing but
/// public names, checks; and the trusted base before and after the module loads. CLAIMED: a
/// look-up in the table of a function gives the function's answer, and the module declares no
/// axiom. THE GAP: the law does not say that the function is not asked, and it is silent about
/// a table that is used with another function.
#[test]
fn a_look_up_gives_the_answer_of_the_function() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in ["Core.Classes.LawfulClasses", "Core.Logic.Transport"] {
        load(&mut env, provider);
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    load(&mut env, MODULE);
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("the module's fences check");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before, "the module adds no trust");

    env.elaborate_file(
        "import Data.Binary.OctetTable (octet_table, octet_value)\n\
         theorem client (t : Type) (f : UInt8 → t) (octet : UInt8)\n\
             : Equal t (octet_value t f (octet_table t f) octet) (f octet) =\n\
           (proof agrees for octet_value) t f octet",
    )
    .expect("a client gets the law");
}

/// Promise class: durable invariant.
///
/// MEASURED: the same client with a public name and with a private one. CLAIMED: a client
/// cannot build a table by hand, so each is one of `octet_table`.
#[test]
fn only_the_module_makes_a_table() {
    let client = |name: &str| {
        let mut env = ElabEnv::new().expect("prelude");
        load(&mut env, MODULE);
        env.elaborate_file(&format!(
            "import Data.Binary.OctetTable ({name})\nconst client : Int = 0"
        ))
        .map(|_| ())
    };
    client("octet_table").expect("a public name");
    for private in ["OneOctet", "Halves"] {
        client(private).expect_err("a private constructor");
    }
}
