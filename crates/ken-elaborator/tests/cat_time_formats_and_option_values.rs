//! APP-COREUTILS-LS-LONG-AND-ORDER: what `ls` shares with other tools: the text of a time, the
//! quicker way to a day, and options with values. What the tools print is in `ken-cli`'s tests
//! `cat_coreutils_ls_options` and `cat_coreutils_date`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const MODULES: [&str; 3] = [
    "Data.Time.CivilDate",
    "Data.Time.TimeFormat",
    "Capability.Process.Options",
];

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// Promise class: durable invariant.
///
/// MEASURED: the trusted base before and after the three modules load, after the modules that
/// they import, and that their examples check. CLAIMED: none of them declares an axiom. THE
/// GAP: what the imported modules trust is not looked at here.
#[test]
fn the_shared_packages_add_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Capability.Parsing.Numeric",
        "Capability.Process.Environment",
        "Data.Binary.BytesJoin",
        "Data.Collections.Derived",
        "Data.Numeric.Binary",
        "Data.Numeric.Nat.Order",
        "Data.Sums.Combinators",
        "Data.Text.OperandQuote",
        "Data.Text.PercentTemplate",
        "Data.Text.Translate",
    ] {
        load(&mut env, provider);
    }
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    for module in MODULES {
        load(&mut env, module);
        env.execute_loaded_entry_checked_fences(module)
            .unwrap_or_else(|error| panic!("the fences of {module} check: {error:?}"));
        assert_eq!(trusted(&env), before, "{module} adds no trust");
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: a client that states the laws for all their arguments, with public names only.
/// CLAIMED: the quicker way finds the day of the calendar's laws; a format without a directive
/// gives itself; and behind `--` no argument is an option or the value of one. THE GAP: that a
/// directive gives the right part of the date is shown by the rows of `date` and `ls`.
#[test]
fn a_client_gets_the_laws() {
    let mut env = ElabEnv::new().expect("prelude");
    for module in MODULES {
        load(&mut env, module);
    }
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (IsTrue)\n\
         import Core.Logic.Transport (cong, trans)\n\
         import Data.Numeric.Binary (BinNat)\n\
         import Data.Time.CivilDate\n\
           (CivilDay, civil_day_number, civil_day_rank, date_of_day, find_day)\n\
         import Data.Time.TimeFormat (Moment, format_moment, is_only_text, read_format)\n\
         import Capability.Process.Options\n\
           (Ending, Given, Shape, Takes, TwoDashes, ValuedName, read_valued_arguments,\n\
             shape_of, take_operands)\n\
         theorem there_and_back (n : BinNat)\n\
             : Equal BinNat (civil_day_number (find_day n)) n =\n\
           trans BinNat (civil_day_number (find_day n)) (civil_day_number (date_of_day n)) n\n\
             (cong CivilDay BinNat (find_day n) (date_of_day n) civil_day_number\n\
               (find_day::is_date_of_day n))\n\
             (civil_day_rank n)\n\
         theorem text_stays (t : Bytes) (at : Moment) (p : IsTrue (is_only_text (read_format t)))\n\
             : Equal Bytes (format_moment (read_format t) at) t =\n\
           format_moment::copies_text t at p\n\
         theorem behind_dashes (a : Type) (s : Type) (t : Bytes) (ns : List (ValuedName a))\n\
             (k : UInt8 → Takes) (p : Bool) (f : s → Given a → Result Ending s) (z : s)\n\
             (d : Bytes) (rest : List Bytes) (dashes : Equal Shape (shape_of d) TwoDashes)\n\
             : Equal (Result Ending s)\n\
                 (read_valued_arguments a s t ns k p f z (Cons Bytes d rest))\n\
                 (take_operands a s f z rest) =\n\
           read_valued_arguments::after_two_dashes a s t ns k p f z d rest dashes",
    )
    .expect("a client gets the laws");
}
