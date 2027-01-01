//! APP-COREUTILS-ONE-OPTION-READER: the laws of `Data.Text.TabStops`, and what they trust. What
//! the reader says about a text is compared with GNU in the tests of `expand` and `unexpand`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;
use ken_kernel::{postulates_reachable, Term};

const MODULE: &str = "Data.Text.TabStops";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// Promise class: durable invariant. MEASURED: the trusted base before and after the module
/// loads, after what it imports; its checked examples; and the postulates that each law reaches.
/// CLAIMED: the module declares no axiom, and its laws rest on none. THE GAP: none known.
#[test]
fn the_laws_add_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Data.Binary.BytesJoin",
        "Data.Text.CountText",
        "Data.Text.OperandQuote",
    ] {
        load(&mut env, provider);
    }
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    load(&mut env, MODULE);
    env.execute_loaded_entry_checked_fences(MODULE)
        .unwrap_or_else(|error| panic!("the fences of {MODULE} check: {error:?}"));
    assert_eq!(trusted(&env), before, "{MODULE} adds no trust");
    for law in [
        "tab_size::at_least_one",
        "tab_size::one_stop",
        "read_tab_stops::digits_are_one_stop",
    ] {
        let law = format!("{MODULE}.{law}");
        let reached = postulates_reachable(&env.env, &Term::const_(env.globals[&law], Vec::new()));
        assert!(reached.is_empty(), "{law}");
    }
}

/// Promise class: durable invariant. MEASURED: a client that states each law with public names
/// only, and the two laws together for a text of digits. CLAIMED: the size is at least 1, and a
/// text of digits is a tab size of its value. THE GAP: lists, marks and mistakes have no law.
#[test]
fn a_client_gets_each_law() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in ["Core.Classes.LawfulClasses", MODULE] {
        load(&mut env, provider);
    }
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (IsTrue)\n\
         import Data.Text.CountText (decimal_value)\n\
         import Data.Text.Digits (all_digits, starts_with_digit)\n\
         import Data.Text.TabStops (OneTabSize, TabSize, TabStops, gives_a_size, largest_stop,\n\
           no_tab_stops, one_tab_stop, read_tab_stops, tab_size)\n\
         const one : Int = 1\n\
         theorem client_positive (stops : TabStops) : IsTrue (gives_a_size (tab_size stops)) =\n\
           (proof at_least_one for tab_size) stops\n\
         theorem client_digits (tool : Bytes) (ds : List UInt8)\n\
             (some : IsTrue (starts_with_digit ds)) (all : IsTrue (all_digits ds))\n\
             (fits : IsTrue (leq_int (decimal_value ds) largest_stop))\n\
             : Equal (Result Bytes TabStops) (read_tab_stops tool ds no_tab_stops)\n\
                 (Ok Bytes TabStops (one_tab_stop (decimal_value ds))) =\n\
           (proof digits_are_one_stop for read_tab_stops) tool ds (Nil Int) 0 0 some all fits\n\
         theorem client_size (stop : Int) (up : IsTrue (leq_int one stop))\n\
             : Equal (Result Bytes TabSize) (tab_size (one_tab_stop stop))\n\
                 (Ok Bytes TabSize (OneTabSize stop)) =\n\
           (proof one_stop for tab_size) stop up",
    )
    .expect("a client gets the laws");
}
