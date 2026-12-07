//! APP-TREE-VERIFY AC-3: checked public clients of the split packages.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::{parser::parse_decls, Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId};

const PACKAGES: [&str; 3] = [
    "Capability.Parsing.Numeric",
    "Capability.Filesystem.MirrorManifest",
    "Data.Binary.Checksum",
];

const IMPORTS: &str = r#"
import Core.Classes.LawfulClasses (IsTrue)
import Data.Collections.Derived (list_append)
import Data.Binary.Checksum (checksum_from, checksum_from_append)
import Capability.Parsing.Numeric (all_decimal, render_decimal, render_decimal_digits)
import Capability.Filesystem.MirrorManifest
  (ManifestLine, ManifestCopy, ManifestMakeDirectory, parse_manifest_line,
   render_manifest_line, manifest_checksum_decimal, parse_render_manifest_line)
"#;

const OPEN: &str = r#"
theorem manifest_open (line : ManifestLine) (h : IsTrue (manifest_checksum_decimal line))
    : Equal (Option ManifestLine) (parse_manifest_line (render_manifest_line line))
        (Some ManifestLine line) =
  parse_render_manifest_line line h

theorem manifest_decimal_open (display : List Char) (value : Int)
    : Equal (Option ManifestLine)
        (parse_manifest_line (render_manifest_line (ManifestCopy display (render_decimal value))))
        (Some ManifestLine (ManifestCopy display (render_decimal value))) =
  parse_render_manifest_line
    (ManifestCopy display (render_decimal value)) (render_decimal_digits value)

theorem chunks_open (sum : Int) (xs : List UInt8) (ys : List UInt8)
    : Equal Int (checksum_from sum (list_append UInt8 xs ys))
        (checksum_from (checksum_from sum xs) ys) =
  checksum_from_append sum xs ys
"#;

const SEEDS: &str = r#"
const fixture : List Char = string_to_list_char "copy private checksum=131597"
const private_path : List Char = string_to_list_char "private"
const digits : List Char = string_to_list_char "131597"
const repeated : List Char = string_to_list_char "copy a checksum=5 checksum=7"
const repeated_path : List Char = string_to_list_char "a checksum=5"
const seven : List Char = string_to_list_char "7"
const early_path : List Char = string_to_list_char "a"
const early_tail : List Char = string_to_list_char "5 checksum=7"
const mkdir : List Char = string_to_list_char "mkdir sub"
const sub : List Char = string_to_list_char "sub"
const truncated : List Char = string_to_list_char "copy sub/deeper/mapped checksu"
const truncated_path : List Char = string_to_list_char "sub/deeper/mapped checksu"
const unknown : List Char = string_to_list_char "copied private checksum=1"
const bad_digits : List Char = string_to_list_char "13 97"

theorem parse_fixture : Equal (Option ManifestLine) (parse_manifest_line fixture)
    (Some ManifestLine (ManifestCopy private_path digits)) = Refl

theorem render_fixture : Equal (List Char)
    (render_manifest_line (ManifestCopy private_path digits)) fixture = Refl

theorem parse_last_separator : Equal (Option ManifestLine) (parse_manifest_line repeated)
    (Some ManifestLine (ManifestCopy repeated_path seven)) = Refl

theorem parse_mkdir : Equal (Option ManifestLine) (parse_manifest_line mkdir)
    (Some ManifestLine (ManifestMakeDirectory sub)) = Refl

theorem refuse_truncated : Equal (Option ManifestLine)
    (parse_manifest_line truncated) (None ManifestLine) = Proved

theorem refuse_unknown : Equal (Option ManifestLine)
    (parse_manifest_line unknown) (None ManifestLine) = Proved

theorem accept_digits : Equal Bool (all_decimal digits) True = Proved
"#;

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load() -> ElabEnv {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Capability.Diagnostics.Core",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(std::slice::from_ref(&root), provider)
            .unwrap_or_else(|error| panic!("{provider}: {error:?}"));
    }
    let before = trusted(&env);
    for (package, law) in PACKAGES.into_iter().zip([
        "render_decimal_digits",
        "parse_render_manifest_line",
        "checksum_from_append",
    ]) {
        let owned = env
            .elaborate_module_from_roots(std::slice::from_ref(&root), package)
            .unwrap_or_else(|error| panic!("{package}: {error:?}"));
        let id = env.globals[&format!("{package}.{law}")];
        assert!(owned.contains(&id), "{package} must own {law}");
        assert!(matches!(env.env.lookup(id), Some(Decl::Transparent { .. })));
        assert_eq!(trusted(&env), before, "new trust identity in {package}");
    }
    env
}

fn on_worker(test: impl FnOnce() + Send + 'static) {
    // Same explicit stack as the CLI worker used by the integration test.
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

/// Exact trust identities are checked across the package loads and public
/// clients, not inferred from a successful elaboration or a count alone.
#[test]
fn split_packages_export_checked_open_laws_without_new_trust() {
    on_worker(|| {
        let mut env = load();
        let before = trusted(&env);
        env.elaborate_file(&[IMPORTS, SEEDS, OPEN].concat())
            .expect("the closed rows and open public clients must check");
        assert_eq!(trusted(&env), before);
        eprintln!("unchanged trusted GlobalId set: {}", before.len());
    });
}

/// Each counterclaim gets the same successful prefix in a fresh environment;
/// no earlier bad row can make a later one appear to be refused.
#[test]
fn bad_claims_are_refused_in_isolation() {
    on_worker(|| {
        let truncated = "theorem truncated_twin : Equal (Option ManifestLine) \
            (parse_manifest_line truncated) \
            (Some ManifestLine (ManifestCopy truncated_path (Nil Char))) = ";
        for row in [
            "theorem first_separator_twin : Equal (Option ManifestLine) \
                (parse_manifest_line repeated) \
                (Some ManifestLine (ManifestCopy early_path early_tail)) = Refl"
                .into(),
            format!("{truncated}Refl"),
            format!("{truncated}Proved"),
            "theorem invalid_digit_twin : Equal Bool (all_decimal bad_digits) True = Proved".into(),
            OPEN.split("\ntheorem manifest_decimal_open")
                .next()
                .unwrap()
                .replace("parse_render_manifest_line line h", "Refl"),
        ] {
            let mut env = load();
            env.elaborate_file(&[IMPORTS, SEEDS].concat())
                .expect("the accepted prefix must check");
            let decls = parse_decls(&row).expect("well-formed twin");
            let [SourceDecl::TheoremDecl { name, body, .. }] = decls.as_slice() else {
                panic!("expected exactly one theorem: {row}");
            };
            let error = env.elaborate_file(&row).expect_err(&row);
            let span = match &error {
                ElabError::TypeMismatch { span, .. } | ElabError::KernelRejected { span, .. } => {
                    span
                }
                other => panic!("{name} must refuse as a false theorem: {other:?}"),
            };
            assert!(span.start <= body.span().start && body.span().end <= span.end);
            assert!(
                span.end <= row.len(),
                "{name} refused outside its own declaration"
            );
            eprintln!("{name} refused: {error:?}");
        }
    });
}
