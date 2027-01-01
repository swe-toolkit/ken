//! LANG-HOST-ANSWERS-DESCRIBED and CAT-HOST-MODEL: `Capability.System.HostModel` as a program
//! sees it. That a host can agree with every model is shown where the private names still
//! stand, in the unit tests `prelude::host_model`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::modules::{PRELUDE_FLOOR_NAMES, PRELUDE_PACKAGE_HOMES};
use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::KernelError;

const MODULE: &str = "Capability.System.HostModel";
const REQUESTS: &str = include_str!("fixtures/host_model/requests.ken");
const BRACKETS: &str = include_str!("fixtures/host_model/brackets.ken");
const WORLDS: &str = include_str!("fixtures/host_model/worlds.ken");
const OPENINGS: &str = include_str!("fixtures/host_model/openings.ken");

/// What the package imports. Their own axioms are trusted wherever they are loaded.
const IMPORTS: [&str; 13] = [
    "Capability.Console.Text",
    "Capability.Process.Exit",
    "Capability.System.Buffer",
    "Capability.System.IO",
    "Capability.System.Resource",
    "Core.Classes.LawfulClasses",
    "Core.Logic.Conjunction",
    "Core.Logic.Transport",
    "Data.Collections.List",
    "Data.Numeric.Binary",
    "Data.Numeric.Nat.Arithmetic",
    "Data.Numeric.Nat.Order",
    "Data.Sums.Combinators",
];

fn check(source: &str) -> Result<ElabEnv, ElabError> {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_isolated_file_strict_v1(&[catalog_or::catalog_root()], source)?;
    Ok(env)
}

fn changed(source: &str, from: &str, to: &str) -> String {
    assert_eq!(
        source.matches(from).count(),
        1,
        "the change finds its place: {from}"
    );
    source.replace(from, to)
}

fn is_mismatch(error: &ElabError) -> bool {
    matches!(
        error,
        ElabError::TypeMismatch { .. }
            | ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                ..
            }
    )
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: theorems about one request each, stated for every host, model and world with names
/// that a program can import: metadata, a frozen span, a console write and read, a read in
/// order, and an operation that is not described. CLAIMED: a client can say what a
/// wrapper asks, that it asks once, and that its answer is what the model says. THE GAP: a
/// wrapper of the catalog that asks more than once has its laws in the package of those laws.
#[test]
fn a_client_says_what_one_request_asks() {
    check(REQUESTS).unwrap_or_else(|error| panic!("{error:?}"));
}

/// AC-1 and AC-3. Promise class: durable invariant.
///
/// MEASURED: small programs in a buffer bracket and a file bracket, against a model that keeps
/// each request. After a body that ends well and one that ends with an error the release is
/// asked once, as the last request, and after a refused acquisition neither the body nor a
/// release asks anything. CLAIMED: the laws of both brackets hold on all four ways through. THE
/// GAP: a release that fails is in the laws, by `settled`, and not in these programs.
#[test]
fn a_bracket_asks_for_its_release() {
    check(BRACKETS).unwrap_or_else(|error| panic!("{error:?}"));
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: one change each to the checked programs, all refused: a claim without the release, one
/// with the release of the other kind, and a model that answers an opening with a count.
/// CLAIMED: the statements say which requests are made, and a reply has the type of its
/// request. THE GAP: other changes of the same claims are not tried one by one.
#[test]
fn a_wrong_claim_or_model_is_refused() {
    let start = BRACKETS
        .find("theorem a_buffer_is_released\n")
        .expect("the claim");
    let (before, claims) = BRACKETS.split_at(start);
    let end = claims[1..].find("theorem ").expect("the next claim") + 1;
    let claim = &claims[..end];
    check(&format!("{before}{claim}")).unwrap_or_else(|error| panic!("the claim: {error:?}"));
    let release = "(Cons HostRequest (AskClose ResourceKind.Buffer two)";
    for (case, source) in [
        (
            "a claim with the release of a file",
            format!(
                "{before}{}",
                claim.replace(
                    release,
                    "(Cons HostRequest (AskClose ResourceKind.FsHandle two)"
                )
            ),
        ),
        (
            "a claim with another request in place of the release",
            format!(
                "{before}{}",
                claim.replace(release, "(Cons HostRequest AskOther")
            ),
        ),
        (
            "an opening that is answered with a count",
            changed(
                before,
                "AskOpen _ _ _ ↦ acquired FileError missing one world;",
                "AskOpen _ _ _ ↦ one;",
            ),
        ),
    ] {
        assert!(source != format!("{before}{claim}"), "{case}: changed");
        match check(&source) {
            Err(error) => assert!(is_mismatch(&error), "{case}: {error:?}"),
            Ok(_) => panic!("{case} is taken"),
        }
    }
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: a declaration that names a described operation, a function that describes it, the
/// run over a bare tree or the constructor of a handle is refused at that name, and so is an
/// import of one from the package. CLAIMED: the package gives no way to an operation or a
/// handle. THE GAP: that no public definition answers one is seen from their types, by
/// review.
#[test]
fn the_private_names_stay_private() {
    let mut env = ElabEnv::new().expect("prelude");
    for name in [
        "PrivateFsOpen",
        "PrivateFsReadNext",
        "PrivateBracketRelease",
        "PrivateBufferHandle",
        "PrivateTold",
        "PrivateMkTold",
        "private_fs_told",
        "private_host_told",
        "private_run_tree",
        "private_release",
    ] {
        let error = env
            .elaborate_decl(&format!("fn probe (number : Nat) : Nat = {name}"))
            .expect_err(name);
        assert!(
            matches!(&error, ElabError::UnboundName { name: missing, .. } if missing == name),
            "{name}: {error:?}"
        );
    }
    env.elaborate_decl("fn probe (number : Nat) : Nat = number")
        .expect("the probe itself is a declaration");
    let imported = check(&format!("import {MODULE} (private_run_tree)\n"));
    assert!(imported.is_err(), "the package does not export it");
}

/// CAT-HOST-MODEL, AC-1. Promise class: durable invariant.
///
/// MEASURED: what the model answers in small worlds, each answer written down by hand from the
/// contract and the host's rules: short reads and writes, the end, errors, handles that are
/// reopened, closed or refused, closed streams, standard input, and an operation that is
/// not described. CLAIMED: the world keeps files, buffers and streams apart, and its
/// choices stay in the allowed range. THE GAP: the kernel computes no operation on `Bytes`, so a
/// freeze of a part of what was read has no row here.
#[test]
fn small_worlds_answer_as_written_down() {
    check(WORLDS).unwrap_or_else(|error| panic!("{error:?}"));
}

/// CAT-HOST-MODEL-OPENING-THAT-CHANGES-A-FILE, AC-1. Promise class: durable invariant.
///
/// MEASURED: theorems about a program that opens a file and does nothing with it, for every host
/// that agrees, every world, path and mode: `other_visited` is set at the end if the mode is
/// `ResourceWriteCreate`, and is as before if not. Of the program that empties a file, the claim
/// that the indicator is as before is refused, and so is the claim that it is set for the program
/// that only reads. CLAIMED: no theorem can say of a program that creates or empties a file that
/// it stayed within the description. THE GAP: that the host changes files in this mode alone is
/// not seen here.
#[test]
fn an_opening_that_can_change_a_file_shows() {
    check(OPENINGS).unwrap_or_else(|error| panic!("{error:?}"));
    for (case, source) in [
        (
            "emptying a file shows nothing",
            changed(
                OPENINGS,
                "        True =\n  the_mode_decides",
                "        (other_visited world) =\n  the_mode_decides",
            ),
        ),
        (
            "reading a file shows",
            changed(
                OPENINGS,
                "        (other_visited world) =\n  the_mode_decides",
                "        True =\n  the_mode_decides",
            ),
        ),
    ] {
        match check(&source) {
            Err(error) => assert!(is_mismatch(&error), "{case}: {error:?}"),
            Ok(_) => panic!("{case} is taken"),
        }
    }
}

/// AC-4. Promise class: durable invariant.
///
/// MEASURED: no name of the package is on the floor, each is exported by it with its identity from
/// the prelude, none is in `trusted_base()`, and loading the package after what it imports
/// changes nothing there.
/// CLAIMED: the package adds no trust and no name that a program gets without an import. THE
/// GAP: that the prelude itself trusts no more than before is measured where it is built.
#[test]
fn the_package_adds_no_trust_and_no_floor_name() {
    let mut env = ElabEnv::new().expect("prelude");
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    let homed: Vec<_> = PRELUDE_PACKAGE_HOMES
        .iter()
        .filter(|(home, _)| *home == MODULE)
        .map(|(_, name)| (*name, env.globals[*name]))
        .collect();
    assert!(!homed.is_empty());
    for (name, id) in &homed {
        assert!(
            !PRELUDE_FLOOR_NAMES.contains(name),
            "{name} is not on the floor"
        );
        assert!(!before.contains(id), "{name} is not trusted");
    }
    for module in IMPORTS {
        env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
            .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
    }
    let imported = trusted(&env);
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], MODULE)
        .unwrap_or_else(|error| panic!("{MODULE} loads: {error:?}"));
    env.execute_loaded_entry_checked_fences(MODULE)
        .unwrap_or_else(|error| panic!("the fences of {MODULE} check: {error:?}"));
    assert_eq!(trusted(&env), imported);
    let names: Vec<_> = homed.iter().map(|(name, _)| *name).collect();
    let client = check(&format!("import {MODULE} ({})\n", names.join(", ")))
        .unwrap_or_else(|error| panic!("every name is exported: {error:?}"));
    for (name, id) in homed {
        assert_eq!(client.globals[name], id, "{name} keeps its identity");
    }
}
