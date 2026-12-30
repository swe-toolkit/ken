//! APP-COREUTILS-DIRCOLORS: what `ls` and `dircolors` share: `Data.Text.ShellPattern`, the
//! patterns that they read, and `Capability.Console.Terminals`, the terminals that show colours.
//! What fits is compared with GNU in `ken-cli`'s tests `cat_coreutils_ls_options` and
//! `cat_coreutils_dircolors`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const MODULE: &str = "Data.Text.ShellPattern";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// Promise class: durable invariant.
///
/// MEASURED: the trusted base before and after the two modules load, after the modules that
/// they import, and that their examples check. CLAIMED: neither declares an axiom. THE GAP: what
/// the imported modules trust is not looked at here.
#[test]
fn the_shared_packages_add_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in ["Data.Collections.Derived", "Data.Numeric.Nat.Arithmetic"] {
        load(&mut env, provider);
    }
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    for module in [MODULE, "Capability.Console.Terminals"] {
        load(&mut env, module);
        env.execute_loaded_entry_checked_fences(module)
            .unwrap_or_else(|error| panic!("the fences of {module} check: {error:?}"));
        assert_eq!(trusted(&env), before, "{module}");
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: a client that states the laws for all their arguments, with public names only.
/// CLAIMED: a pattern without `*`, `?`, `[` and `\` fits the name that is written the same and
/// no other, with either rule for a dot, and `*` fits every name. THE GAP: lists and kinds of
/// octets are in the recorded rows of the two tools only.
#[test]
fn a_client_gets_the_laws() {
    let mut env = ElabEnv::new().expect("prelude");
    load(&mut env, MODULE);
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (IsTrue)\n\
         import Data.Text.ShellPattern (ByAnyPiece, LeadingDot, fits, is_plain, star)\n\
         theorem itself (d : LeadingDot) (p : List UInt8) (plain : IsTrue (is_plain p))\n\
             : IsTrue (fits d p p) =\n\
           fits::fits_itself d p plain\n\
         theorem no_other (d : LeadingDot) (p : List UInt8) (n : List UInt8)\n\
             (plain : IsTrue (is_plain p)) (fit : IsTrue (fits d p n))\n\
             : Equal (List UInt8) p n =\n\
           fits::fits_no_other d p n plain fit\n\
         theorem every_name (n : List UInt8) : IsTrue (fits ByAnyPiece star n) =\n\
           fits::star_fits_all n",
    )
    .expect("a client gets the laws");
}
