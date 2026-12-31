//! `Capability.Filesystem.Path.Resolve`, as a client sees it: what it adds to the trusted
//! base, which authority it takes, what stays hidden, and what its laws say. What the walk
//! answers on a real file system is tested through the tools `realpath` and `readlink`, and what
//! `path_without_links` does with that through `cp` and `install`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::KernelError;

const MODULE: &str = "Capability.Filesystem.Path.Resolve";

/// The modules that it imports, loaded first so that the comparison of trust sees only what
/// the module itself adds.
const PROVIDERS: [&str; 10] = [
    "Capability.Filesystem.Authority",
    "Capability.Filesystem.Path.Posix",
    "Capability.Process.Exit",
    "Capability.System.ErrorText",
    "Core.Classes.LawfulClasses",
    "Core.Logic.Compare",
    "Core.Logic.Transport",
    "Data.Collections.Derived",
    "Data.Filesystem.Metadata",
    "Data.Numeric.Nat.Arithmetic",
];

fn load(env: &mut ElabEnv, module: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

fn loaded() -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    load(&mut env, MODULE);
    env
}

fn check(source: &str) -> Result<(), ElabError> {
    loaded().elaborate_file(source).map(|_| ())
}

/// Promise class: durable invariant. Every declaration of the module is checked, and its
/// example too.
#[test]
fn the_module_adds_nothing_to_the_trusted_base() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in PROVIDERS {
        load(&mut env, provider);
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    load(&mut env, MODULE);
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before);
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("the example of the module checks");
}

fn client(authority: &str) -> String {
    format!(
        "import {MODULE}\n\
           (Answer, Follow, Job, LastMayMiss, LinkText, job_in, link_text,\n\
            path_without_links, resolve)\n\
         proc where_to (cap : Cap {authority}) (directory : Bytes) (path : Bytes)\n\
           : HostIO {authority} Answer visits [FS] =\n\
           resolve {authority} (job_in {authority} cap LastMayMiss directory) Follow path\n\
         proc text_of (cap : Cap {authority}) (directory : Bytes) (path : Bytes)\n\
           : HostIO {authority} LinkText visits [FS] =\n\
           link_text {authority} (job_in {authority} cap LastMayMiss directory) path\n\
         proc straight_way (cap : Cap {authority}) (directory : Bytes) (path : Bytes)\n\
           : HostIO {authority} (Result IOError Bytes) visits [FS] =\n\
           path_without_links {authority} cap directory path\n"
    )
}

/// Promise class: durable invariant. A tool may hold either authority, and gets its own
/// back: a job made with one is not a job of the other.
#[test]
fn a_client_may_hold_either_authority() {
    for authority in ["ReadOnly", "FullAccess"] {
        check(&client(authority)).unwrap_or_else(|error| panic!("{authority}: {error:?}"));
    }
    let mixed = client("FullAccess").replace("(job_in FullAccess cap", "(job_in ReadOnly cap");
    let error = check(&mixed).expect_err("a job of the wrong authority");
    assert!(
        matches!(
            &error,
            ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                ..
            }
        ),
        "{error:?}"
    );
}

/// Promise class: durable invariant. A client cannot make a `Name` without the proof that it
/// is one, or a `Job` whose working directory was not read by `job_in`, and it cannot look
/// at a kind of name or at a step of the walk.
#[test]
fn a_client_cannot_name_what_is_hidden() {
    let mut env = loaded();
    env.elaborate_file(&format!("import {MODULE} (Job, Kind, Name, Step)\n"))
        .expect("the types are public");
    for hidden in [
        "MkName",
        "MkJob",
        "InLoop",
        "Enter",
        "look",
        "arrive",
        "octets_of",
        "names_after",
    ] {
        let error = env
            .elaborate_file(&format!("import {MODULE} ({hidden})\n"))
            .expect_err("the name is private");
        assert!(format!("{error:?}").contains(hidden), "{hidden}: {error:?}");
    }
}

/// Promise class: durable invariant. Each public law has the type that its client needs.
#[test]
fn the_laws_say_what_they_should() {
    let source = format!(
        "import {MODULE}\n\
           (Name, names_lead, rendered_steps, same_name, segments_of, steps_in, steps_of,\n\
            travel, whole_text)\n\
         import Capability.Filesystem.Path.Posix\n\
           (MkPath, Path, path_parse, path_render, path_valid)\n\
         import Core.Classes.LawfulClasses (IsTrue)\n\
         import Data.Collections.Derived (reverse_onto)\n\
         theorem text_gives_the_names_back (names : List Name)\n\
           : Eq Path (path_parse (whole_text names)) (MkPath True (segments_of names)) =\n\
           whole_text::has_these_names names\n\
         theorem segments_are_valid (absolute : Bool) (names : List Name)\n\
           : Eq Bool (path_valid (MkPath absolute (segments_of names))) True =\n\
           segments_of::valid absolute names\n\
         theorem equal_octets_make_equal_names (a : Name) (b : Name)\n\
           : IsTrue (same_name a b) → Equal Name a b =\n\
           same_name::sound a b\n\
         theorem names_go_down (names : List Name) (here : List Name)\n\
           : Equal (List Name) (travel here (steps_in (segments_of names)))\n\
               (reverse_onto Name names here) =\n\
           names_lead names here\n\
         theorem text_has_the_steps_of_its_segments\n\
           (segments : List (List UInt8))\n\
           (is_valid : Eq Bool (path_valid (MkPath False segments)) True)\n\
           (here : List Name)\n\
           : Equal (List Name) (travel here (steps_of (path_render (MkPath False segments))))\n\
               (travel here (steps_in segments)) =\n\
           rendered_steps segments is_valid here\n"
    );
    check(&source).expect("each law has the stated type");
}
