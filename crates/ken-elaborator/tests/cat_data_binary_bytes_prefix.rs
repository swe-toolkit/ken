//! `Data.Binary.BytesPrefix`: the two laws of `starts_with`, and what it trusts. What the
//! function gives when it runs is in the rows of the tools that use it, such as the words for
//! `--time` in `ken-cli`'s `cat_coreutils_touch` and the shortened long names of every tool.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const MODULE: &str = "Data.Binary.BytesPrefix";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// Promise class: durable invariant.
///
/// MEASURED: a client with nothing but public names goes from the answer of `starts_with` to what
/// stands at the start of the text, and back, for any two byte strings; and the trusted base
/// before and after the module loads. CLAIMED: the function is right exactly if the first octets
/// of the text are the start, and the module adds no trust. THE GAP: that `bytes_slice` gives the
/// first octets is a fact about the primitive, which nothing here states.
#[test]
fn the_answer_is_what_the_first_octets_are() {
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
        "import Core.Classes.LawfulClasses (IsTrue)\n\
         import Data.Binary.BytesPrefix (first_octets, starts_with)\n\
         theorem there (start : Bytes) (text : Bytes) (yes : IsTrue (starts_with start text))\n\
             : Equal (Option Bytes) (first_octets (bytes_length start) text) (Some Bytes start) =\n\
           (proof sound for starts_with) start text yes\n\
         theorem back (start : Bytes) (text : Bytes)\n\
             (same : Equal (Option Bytes) (first_octets (bytes_length start) text)\n\
                       (Some Bytes start))\n\
             : IsTrue (starts_with start text) =\n\
           (proof complete for starts_with) start text same",
    )
    .expect("a client gets both laws");
}
