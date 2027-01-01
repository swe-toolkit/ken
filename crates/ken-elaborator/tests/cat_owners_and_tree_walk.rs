//! APP-COREUTILS-CHOWN: the packages that `chown` and `chgrp` share, their laws, and what they
//! trust. What the tools do is in `ken-cli`'s tests `cat_coreutils_chown` and
//! `cat_coreutils_chgrp`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const MODULES: [&str; 5] = [
    "Capability.Process.Options",
    "Capability.Process.Report",
    "Capability.System.OwnerWords",
    "Capability.Filesystem.TreeWalk",
    "Capability.Filesystem.OwnerChange",
];

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the trusted base before and after the five modules load, after the modules that
/// they import, and that their examples check. CLAIMED: none of them declares an axiom. THE
/// GAP: what the imported modules trust is not looked at here.
#[test]
fn the_shared_packages_add_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Capability.Console.Text",
        "Capability.Filesystem.Authority",
        "Capability.System.Accounts",
        "Capability.System.IO",
        "Data.Filesystem.Metadata",
        "Data.Text.ShellEscape",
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

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: a client that states the laws for all their arguments, with public names only.
/// CLAIMED: a word without a name or a number gives no new owner and asks the system nothing; for
/// an entry that `--from` leaves out, at the first look or the second, there is no call; the walk
/// does not go into a folder that it is in; a folder read in part does not pass for a whole one;
/// and a failure without a message still gives exit code 1. THE GAP: that the tools use these
/// functions is shown by their rows.
#[test]
fn a_client_gets_the_laws() {
    let mut env = ElabEnv::new().expect("prelude");
    for module in MODULES {
        load(&mut env, module);
    }
    env.elaborate_file(
        "import Capability.Filesystem.OwnerChange\n\
           (LeftAlone, Outcome, Overtaken, change_if_from, change_if_still_from, is_from)\n\
         import Capability.Filesystem.TreeWalk\n\
           (Entering, goes_in, is_one_of, what_next, whole_listing)\n\
         import Capability.Process.Exit (host_pure)\n\
         import Capability.Process.Options\n\
           (Ending, Given, MkReading, Reading, Takes, ValuedName, read_up_to_ending,\n\
             read_valued_arguments)\n\
         import Capability.Process.Report \n\
           (Report, report_code_with, report_failure)\n\
         import Capability.System.IO (DirectoryListed, DirectoryListing)\n\
         import Capability.System.OwnerWords\n\
           (MkOwnerWords, NewOwner, OwnerWords, find_owner, nobody_new, owner_words)\n\
         theorem nobody (a : Auth) (w : Bytes) (b : Bool)\n\
             : Equal (HostIO a (Result Bytes NewOwner))\n\
                 (find_owner a w (MkOwnerWords (None Bytes) (None Bytes) b))\n\
                 (host_pure a (Result Bytes NewOwner) (Ok Bytes NewOwner nobody_new)) =\n\
           find_owner::nobody_named a w b\n\
         theorem empty_word (s : Int)\n\
             : Equal OwnerWords (owner_words s (Nil UInt8))\n\
                 (MkOwnerWords (None Bytes) (None Bytes) False) =\n\
           owner_words::of_nothing s\n\
         theorem no_call (a : Auth) (c : Cap a) (f : NewOwner) (u : Int) (g : Int)\n\
             (l : Bool) (n : Bytes) (o : NewOwner) (out : Equal Bool (is_from f u g) False)\n\
             : Equal (HostIO a Outcome) (change_if_from a c f u g l n o)\n\
                 (host_pure a Outcome LeftAlone) =\n\
           change_if_from::no_call_if_left_out a c f u g l n o out\n\
         theorem still_no_call (a : Auth) (c : Cap a) (f : NewOwner) (u : Int) (g : Int)\n\
             (l : Bool) (n : Bytes) (o : NewOwner) (out : Equal Bool (is_from f u g) False)\n\
             : Equal (HostIO a Outcome) (change_if_still_from a c f u g l n o)\n\
                 (host_pure a Outcome (Overtaken u g)) =\n\
           change_if_still_from::no_call_if_overtaken a c f u g l n o out\n\
         theorem not_again (w : Entering) (above : List FileMetadata) (m : FileMetadata)\n\
             (is_above : Equal Bool (is_one_of above m) True)\n\
             : Equal Bool (goes_in (what_next w above m)) False =\n\
           what_next::not_into_one_above w above m is_above\n\
         theorem whole (l : DirectoryListing) (es : List DirEntry)\n\
             (ok : Equal (Result IOError (List DirEntry)) (whole_listing l)\n\
               (Ok IOError (List DirEntry) es))\n\
             : Equal DirectoryListing l (DirectoryListed es) =\n\
           whole_listing::only_to_the_end l es ok\n\
         theorem same_state (a : Type) (s : Type) (t : Bytes) (ns : List (ValuedName a))\n\
             (k : UInt8 -> Takes) (p : Bool) (f : s -> Given a -> Result Ending s) (z : s)\n\
             (args : List Bytes) (r : s)\n\
             (ok : Equal (Result Ending s) (read_valued_arguments a s t ns k p f z args)\n\
               (Ok Ending s r))\n\
             : Equal (Reading s) (read_up_to_ending a s t ns k p f z args)\n\
                 (MkReading s r (None Ending)) =\n\
           read_up_to_ending::reads_the_same a s t ns k p f z args r ok\n\
         theorem silent (c : UInt8) (o : ExitCode) (r : Report)\n\
             : Equal ExitCode (report_code_with c o (report_failure r)) (ExitCode.Failure c) =\n\
           report_code_with::silent_failure_fails c o r",
    )
    .expect("a client gets the laws");
}
