//! APP-COREUTILS-INSTALL: what `install` shares with `chmod` and `cp`: the change of a mode, the
//! word after an option, the name of a backup, and warnings. What the tools print is in
//! `ken-cli`'s tests `cat_coreutils_install`, `cat_coreutils_chmod` and `cat_coreutils_cp_links`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const MODULES: [&str; 4] = [
    "Data.Filesystem.ModeChange",
    "Capability.Process.Word",
    "Capability.Filesystem.Backup",
    "Capability.Process.Report",
];

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// Promise class: durable invariant.
///
/// MEASURED: the trusted base before and after the four modules load, after the modules that
/// they import, and that their examples check. CLAIMED: none of them declares an axiom. THE
/// GAP: what the imported modules trust is not looked at here.
#[test]
fn the_shared_packages_add_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Capability.Filesystem.Authority",
        "Capability.Filesystem.Path.Name",
        "Capability.Parsing.Numeric",
        "Capability.Process.Environment",
        "Capability.Process.Options",
        "Capability.System.ErrorText",
        "Capability.System.IO",
        "Data.Binary.BytesJoin",
        "Data.Collections.Derived",
        "Data.Filesystem.ModeText",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Text.OperandQuote",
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
/// CLAIMED: an action changes no bit that it may not touch; a bit that no action settles stays;
/// a mode such as `00755` is what the entry has afterwards; a whole word wins over a longer one;
/// a suffix that is used has no slash; and a run that has failed keeps its failure code after
/// a warning. THE GAP: that a text is read as GNU reads it is shown by the rows of the tools.
#[test]
fn a_client_gets_the_laws() {
    let mut env = ElabEnv::new().expect("prelude");
    for module in MODULES {
        load(&mut env, module);
    }
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (IsTrue)\n\
         import Capability.Filesystem.Backup (has_slash, usable_octets)\n\
         import Capability.Process.Report (Report, report_code_with, report_warning)\n\
         import Capability.Process.Word (Word, by_word, is_word, word_meaning)\n\
         import Data.Collections.Derived (filter)\n\
         import Data.Filesystem.ModeChange\n\
           (Action, Gift, MkAction, Operator, act, replacing, same_outside, settled_bits,\n\
             settled_mode)\n\
         import Data.Filesystem.ModeText (ModeBits)\n\
         theorem touches_no_other (d : Bool) (o : Operator) (t : ModeBits) (g : Gift)\n\
             (m : ModeBits)\n\
             : IsTrue (same_outside t m (act d (MkAction o t g) m)) =\n\
           act::only_touched d o t g m\n\
         theorem rest_stays (d : Bool) (acts : List Action) (m : ModeBits)\n\
             : IsTrue (same_outside (settled_bits d acts) m (settled_mode d acts m)) =\n\
           settled_mode::leaves_the_rest d acts m\n\
         theorem all_replaced (d : Bool) (b : ModeBits) (m : ModeBits)\n\
             : Equal ModeBits (settled_mode d (replacing b) m) b =\n\
           settled_mode::replaces d b m\n\
         theorem whole_wins (a : Type) (t : Bytes) (ws : List (Word a)) (o : Bytes) (g : Bytes)\n\
             (w : Word a) (rest : List (Word a))\n\
             (there : Equal (List (Word a)) (filter (Word a) (is_word a g) ws)\n\
               (Cons (Word a) w rest))\n\
             : Equal (Result Bytes a) (by_word a t ws o g) (Ok Bytes a (word_meaning a w)) =\n\
           by_word::whole_word_counts a t ws o g w rest there\n\
         theorem no_slash (s : List UInt8) : Equal Bool (has_slash (usable_octets s)) False =\n\
           usable_octets::stays_here s\n\
         theorem still_failed (c : UInt8) (o : ExitCode) (r : Report)\n\
             (p : Equal ExitCode (report_code_with c o r) (ExitCode.Failure c))\n\
             : Equal ExitCode (report_code_with c o (report_warning r)) (ExitCode.Failure c) =\n\
           report_code_with::warning_keeps_failure c o r p",
    )
    .expect("a client gets the laws");
}
