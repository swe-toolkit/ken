//! LANG-NATIVE-TEMPORAL-DECLARATION-REFUSED: a `temporal` declaration in the package.
//!
//! SOURCE: `spec/40-runtime/46-checked-core-package.md` sections 3.2 and 6 for the
//! stable id, the status and the originating declaration;
//! `spec/70-behavioral/72-temporal.md` section 4, which adds nothing to the trusted
//! base; `docs/program/issues/LANG-NATIVE-TEMPORAL-DECLARATION-REFUSED.md` AC-2, AC-3.

use super::native_program_example_exclusion::{on_native_stack, MAIN};
use super::*;
use crate::temporal::{Pred, Temporal, Var};

const PKG: &str = "delegated";
const RESPONSE: &str = "temporal response { always wanted_event }\n";

/// `MAIN` with the import that it needs.
fn main_text() -> String {
    let (header, body) = MAIN.split_once('\n').unwrap();
    format!("{header}\nimport Capability.Process.Exit (host_pure)\n{body}")
}

fn sources(name: &str, text: &str) -> Vec<CompilerSource> {
    vec![CompilerSource::new(name, text).with_roots(native_fixture_roots())]
}

fn prepared(name: &str, text: &str) -> NativeProgramPreparationV1 {
    prepare_native_program_sources(PKG, sources(name, text)).expect("native preparation")
}

/// Takes the one delegated obligation out of `package`, with its two names.
fn without_the_obligation(
    package: &CheckedCorePackage,
    id: &str,
) -> (CheckedCoreSemanticInputs, ObligationMetadata, Vec<u8>) {
    let mut semantic = package.artifact.semantic.clone();
    let obligation = StableSymbol::obligation(id);
    let metadata = semantic.obligation_metadata.remove(&obligation);
    let metadata = metadata.expect("the obligation is listed");
    let goal = semantic.obligations.remove(&obligation).expect("its goal");
    assert!(semantic.symbols.remove(&obligation));
    assert!(semantic.symbols.remove(&metadata.origin));
    (semantic, metadata, goal)
}

/// Promise class: durable invariant. MEASURED: the packages of one program with and
/// without a `temporal` line, and the kernel's trusted base in both. They differ in
/// `response.temporal.0`, its goal and the name of its declaration, and in nothing
/// else. CLAIMED: the declaration is recorded as delegated and changes no checked
/// declaration, no assumption and nothing that a program is made of. THE GAP: one
/// program; the hash of the package does change with the obligation.
#[test]
fn a_temporal_declaration_is_a_delegated_obligation_and_nothing_else() {
    on_native_stack(|| {
        let without = main_text();
        let with = format!("{without}{RESPONSE}");
        let plain = prepared("main.ken", &without);
        let temporal = prepared("main.ken", &with);
        let (rest, metadata, goal) =
            without_the_obligation(&temporal.package, "response.temporal.0");
        assert_eq!(
            metadata,
            ObligationMetadata {
                status: ObligationStatus::Delegated,
                origin: StableSymbol::declaration(PKG, &[], "response"),
                affects_runtime_meaning: false,
            }
        );
        let wanted = Temporal::Atom(Pred::Event("wanted_event".into()));
        assert_eq!(goal, canonical_temporal_bytes(&Temporal::always(&wanted)));
        assert_eq!(rest, plain.package.artifact.semantic);
        assert_eq!(temporal.plan_bytes(), plain.plan_bytes());
        let lowered = |program: &NativeProgramPreparationV1| {
            format!("{:?}", program.runtime_program().declarations)
        };
        assert!(lowered(&temporal) == lowered(&plain));

        let trusted = |text: &str| {
            let elaborated = elaborate_native_program_sources(sources("main.ken", text)).unwrap();
            elaborated.env.env.trusted_base()
        };
        assert_eq!(trusted(&with), trusted(&without));
    });
}

/// Promise class: durable invariant. MEASURED: the prelude assumes `int_eq_sound`; a
/// `temporal` declaration of that name is listed as `int_eq_sound.temporal.0`, and its
/// origin is not the symbol of the assumption, which stays as it is. CLAIMED: an
/// obligation is never recorded as one of a checked declaration that has the same
/// name. THE GAP: one name.
#[test]
fn the_obligation_does_not_belong_to_a_declaration_of_the_same_name() {
    on_native_stack(|| {
        let named = prepared(
            "main.ken",
            &format!("{}temporal int_eq_sound {{ next wanted }}\n", main_text()),
        );
        let (rest, metadata, _) = without_the_obligation(&named.package, "int_eq_sound.temporal.0");
        let assumed = StableSymbol::declaration(PKG, &[], "int_eq_sound");
        assert!(rest.trusted_base_delta.contains_key(&assumed));
        assert_eq!(
            metadata.origin,
            StableSymbol::declaration(PKG, &[], "int_eq_sound#temporal")
        );
    });
}

/// Promise class: durable invariant. MEASURED: a program's package is the same with
/// and without an example fence that holds a `temporal` line. CLAIMED: an example is
/// not shipped, so its property is no claim of the package. THE GAP: the program's own
/// line is the control, in the first row.
#[test]
fn a_property_stated_in_an_example_is_not_a_claim_of_the_package() {
    on_native_stack(|| {
        let plain = format!("```ken\n{}```\n", main_text());
        let example = format!("{plain}\n```ken example\n{RESPONSE}```\n");
        let [plain, example] = [plain, example].map(|text| prepared("main.ken.md", &text));
        assert_eq!(
            example.package.artifact.semantic,
            plain.package.artifact.semantic
        );
    });
}

/// Promise class: durable invariant. MEASURED: one result of a program and one of a
/// library get a number that the kernel does not know, beside a `temporal`
/// declaration; both builds refuse that number with `MissingStableSymbol`, which is
/// E0070, and both succeed without the change. CLAIMED: a result without a
/// declaration passes only if it is a `temporal` one. THE GAP: the loss is made here
/// by hand, since no source is known that causes one.
#[test]
fn a_lost_declaration_is_still_refused() {
    on_native_stack(|| {
        let source = |head: &str| {
            let text = format!("{head}const lost : Bool = True\n{RESPONSE}");
            let elaborated = elaborate_native_program_sources(sources("main.ken", &text));
            elaborated.expect("elaboration")
        };
        let lose = |elaborated: &mut ElaboratedNativeProgramV1| {
            let unknown = elaborated.env.env.fresh_id();
            let mut results = elaborated.declarations.iter_mut();
            let result = results.find(|result| result.name == "lost").unwrap();
            result.def_id = unknown;
            unknown
        };
        let refused = |error: NativeProgramBuildError, lost: GlobalId| {
            let NativeProgramBuildError::Driver(error) = error else {
                panic!("{error:?}")
            };
            assert!(
                matches!(error, CompilerDriverError::MissingStableSymbol { id } if id == lost),
                "{error:?}"
            );
        };

        let whole = source(&main_text());
        prepare_native_program_from_elaborated(PKG, whole, false).expect("the control");
        let mut broken = source(&main_text());
        let lost = lose(&mut broken);
        let error = prepare_native_program_from_elaborated(PKG, broken, false);
        refused(error.err().expect("a lost declaration"), lost);

        let library = "pub fn one (x : Int) : Int = add_int x (1 : Int)\n";
        let directory = tempfile::tempdir().unwrap();
        let build = |library| {
            let exports = ["one".to_string()];
            build_native_library(PKG, library, &exports, directory.path(), false)
        };
        let mut broken = source(library);
        let lost = lose(&mut broken);
        refused(build(broken).err().expect("a lost declaration"), lost);
        build(source(library)).expect("the control");
    });
}

/// Promise class: durable invariant. MEASURED: the octets of formulas that differ in
/// one constructor, in one name or in the order of two operands. CLAIMED: a package
/// tells any two properties apart. THE GAP: the listed formulas; that the encoding is
/// a preorder of nodes with a fixed number of operands is read, not measured.
#[test]
fn no_two_formulas_share_their_octets() {
    let event = |name: &str| Box::new(Temporal::Atom(Pred::Event(name.into())));
    let var = |name: &str| Box::new(Temporal::Var(Var(name.into())));
    let (a, b) = (|| event("a"), || event("b"));
    let formulas = [
        Temporal::Atom(Pred::Top),
        *a(),
        *b(),
        *event("top"),
        *var("a"),
        Temporal::Not(a()),
        Temporal::Next(a()),
        Temporal::And(a(), b()),
        Temporal::And(b(), a()),
        Temporal::Or(a(), b()),
        Temporal::Or(b(), a()),
        Temporal::Until(a(), b()),
        Temporal::Until(b(), a()),
        Temporal::Not(Box::new(Temporal::And(a(), b()))),
        Temporal::And(Box::new(Temporal::Not(a())), b()),
        Temporal::Mu {
            var: Var("X".into()),
            body: var("X"),
        },
        Temporal::Mu {
            var: Var("Y".into()),
            body: var("X"),
        },
        Temporal::Nu {
            var: Var("X".into()),
            body: var("X"),
        },
    ];
    let octets = formulas.iter().map(canonical_temporal_bytes);
    assert_eq!(octets.collect::<BTreeSet<_>>().len(), formulas.len());
}
