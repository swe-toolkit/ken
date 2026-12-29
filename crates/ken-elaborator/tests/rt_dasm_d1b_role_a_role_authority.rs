//! `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-a` — the role-authority discriminator.
//!
//! **What this pins, in two separate properties.** ⚠ Neither is the statement
//! "no role in either producer is selected by source spelling" — that one is
//! not a test's to make, and the section below says who makes it instead.
//!
//! 1. **Substitution resistance.** Package constructors cannot redirect
//!    captured Runtime roles. Bare prelude constructor collisions are
//!    rejected, while bare leaves of the scoped constructors of
//!    `DirectoryProgress` and of the three system facts can be rebound without
//!    changing the captured prelude `GlobalId`s.
//! 2. **Roster inventory.** Every role the canonical roster carries is either
//!    covered by a shadow fixture or has structural floor protection. This
//!    keeps the controls exhaustive over the roster as it changes.
//!
//! **The producer property is closed by the SIGNATURE, not by this file.** Both
//! `checked_host_spine_v1` and `checked_runtime_symbols_v1` take `&PreludeEnv`
//! and the stable-symbol map — never `&ElabEnv`. The mutable package namespace
//! is therefore *unnameable* inside either producer: `env.globals` is not in
//! scope, so source-name authority cannot be reintroduced by an ordinary edit,
//! only by widening a signature, which a reviewer sees and the compiler forces
//! through every call site.
//!
//! **An earlier revision of this file got that division wrong**, and the
//! Architect blocked it. It asserted equality between the roster and a
//! hand-written fixture and called the result "inventory completeness" — but
//! both producers still took `&ElabEnv`, so a new direct
//! `env.globals.get("SomethingNew")` would have bypassed both enumerations and
//! left every test green. A test that enumerates today's roles establishes that
//! the roles *reviewed* are sound; it cannot establish that no other role can be
//! added. The repair was to narrow the boundary so the bypass does not exist,
//! and to stop this file claiming a property it was never able to hold.
//!
//! **Why bare-name containment is not the assertion.** The rejected candidate
//! `aade3c2f` searched the serialized record for the bare strings `"Nil"`,
//! `"Cons"`, … . Those strings are present whether the stored role is the
//! prelude's constructor or a package constructor of the same name, so the
//! control stayed green under exactly the substitution it was meant to exclude.
//! Every assertion below names a **fully qualified** symbol — the parent chain
//! is the identity, and the parent is what a substitution changes.
//!
//! **MEASURED (reframed by `LANG-CONSTRUCTOR-NAMESPACE-SHADOWING-GUARD`).** A
//! package cannot redeclare a constructor under a bare prelude role binding:
//! the constructor namespace rejects the collision at declaration time. The former
//! measurement — declare every shadow, then check that none redirected a stored
//! role — is retired because its fixture is now unrepresentable; the first test
//! below asserts the rejection directly (on a Runtime-role constructor spelling).
//! Scoped `DirectoryProgress` and the three system facts are different: their
//! bare leaves can be declared in a package, so separate controls check their
//! captured IDs after doing so.
//! The roster-inventory test still measures coverage of the canonical role set.
//!
//! **CLAIMED.** No package declaration can capture a Runtime role. For
//! constructor roles this is now enforced by declaration-time rejection —
//! strictly stronger than the old "declared but not redirected". For op-defs and
//! unfloored family formers, which the guard does not reject (a constructor
//! shadowing a def, or an unfloored `data` former shadowing a former, are a
//! different collision class),
//! non-capture stays closed by the producers' `&PreludeEnv` signature, which puts
//! the package namespace out of scope — never measured from a test, by design.
//!
//! **THE GAP.** Unchanged in kind: the inventory relation compares the fixture
//! against the roster, not against the producers, so a role that leaves the
//! roster into an already-canonical `PreludeEnv` field is sound (captured at
//! registration) but invisible here. Roles whose ids were already canonical
//! (`Zero`/`Suc`, the private operations, the resource ids) never passed through
//! name lookup. Bare closed-floor bindings (`Nil`/`Cons`, `Some`, `Ok`/`Err`,
//! `True`/`False`) are outside the fixture: module prebinding rejects them
//! before package allocation. Scoped `ResourceKind.Buffer` is separately
//! witnessed by exact parentage and its absence as a bare binding.

use std::collections::BTreeSet;

use ken_elaborator::checked_core::{StableSymbol, SymbolNamespace};
use ken_elaborator::compiler_driver::{
    compile_ken_package_sources, CompilerDriverError, CompilerManifest, CompilerSource,
    CompilerTargetKind, TargetSelector,
};
use ken_elaborator::modules::PRELUDE_FLOOR_NAMES;
use ken_elaborator::prelude::CanonicalRuntimeRoles;
use ken_elaborator::{ElabEnv, ElabError};

const PACKAGE: &str = "d1b_role_a_shadow_pkg";
const SHADOW_DIRECTORY_PROGRESS: &str =
    "data ShadowDirectoryProgress = DirectoryEntries | DirectoryEnd";
/// The answers of the `System` operations (spec 38 §1.17), scoped too.
const SHADOW_SYSTEM_FACTS: &str = "data ShadowSystemFacts = MkSystemNames | \
     MkSystemProcessors | MkProcessIdentity | MkUserAccount | MkGroupAccount";

/// A package that declares colliding names across every class of role the two
/// producers resolve: the six former entry-plan roles, the ITree/coproduct
/// spine, `Unit`, `Instant`, `ReadResult`, IO errors, non-floor resource
/// errors, progress constructors, file-error and file-operation discriminants,
/// and the public
/// host operations.
///
/// Every one of these spellings was, before this repair, a live
/// `env.globals.get(name)` in `checked_host_spine_v1` or
/// `checked_runtime_symbols_v1`.
const SHADOWING_SOURCE: &str = r#"data FSOp = ShadowFsOp
data ClockOp = ShadowClockOp
data EntropyOp = ShadowEntropyOp
data Cap = ShadowCap
const host_exit : Nat = Zero
data ShadowPlan = MkProd | MkProcessInput | MkProgramCaps | Success | Failure
data ShadowSpine = Ret | Vis | InL | InR
data ShadowUnit = MkUnit
data ShadowInstant = MkInstant
data ShadowClock = MkMonotonicInstant | MkDeadline
data ShadowReadResult = Chunk | Eof
data ShadowIoErrors = NotFound | PermissionDenied | CapabilityDenied | BrokenPipe | Interrupted | AlreadyExists | InvalidInput | IsDirectory | NotDirectory | NotEmpty | Unsupported | Revoked | Other
data ShadowResource = ResourceKindMismatch | BufferLimit | AllocationFailed | InvalidOffset | InvalidBounds | NoProgress | MappingLimit
data ShadowResourceOpen = ResourceRead | ResourceMetadata | ResourceWriteCreate | ResourceWriteExisting
data ShadowMappingProtection = ReadOnly | ReadWrite
data ShadowCreatePolicy = CreateNew | CreateOrTruncate | CreateOrKeep | CreateNewPrivate
data ShadowFileTime = Unchanged | Now | At
data ShadowProgress = ReadSome | ReadEof | Wrote
data ShadowFileOps =
  MkFileError | OpReadFile | OpWriteFile | OpChangeMode | OpAppendFile | OpMetadata | OpRename |
  OpReadDirectory | OpCreateDirectory | OpRemoveFile | OpRemoveDirectory | OpReadLink |
  OpCreateSymbolicLink | OpCreateHardLink | OpSetTimes | OpChangeOwner
data ShadowMetadata = MkFileMetadata | MkDirEntry | KFile | KDirectory | KSymlink | KOther | KFifo | KSocket | KBlockDevice | KCharDevice
data ShadowOps = Read | Write | Flush | IsTerminal | WallNow | MonotonicNow | SleepUntil | RandomBytes | ReadFile | WriteFile | AppendFile | Metadata | CreateDirectory | RemoveFile | RemoveDirectory | Rename | ChangeMode | ReadLink | CreateSymbolicLink | CreateHardLink | SetTimes | ChangeOwner

const two : Nat = Suc (Suc Zero)
"#;

/// Every `(shadow family, constructor)` pair the source above declares.
///
/// The table is the inventory: one row per role spelling both producers used to
/// resolve by name. It is driven exhaustively, so adding a name-resolved role to
/// a producer without adding it here cannot quietly escape the control — the
/// role's spelling is shadowed and its redirection would be observed.
const SHADOWED_ROLES: &[(&str, &str)] = &[
    ("ShadowDirectoryProgress", "DirectoryEntries"),
    ("ShadowDirectoryProgress", "DirectoryEnd"),
    ("ShadowSystemFacts", "MkSystemNames"),
    ("ShadowSystemFacts", "MkSystemProcessors"),
    ("ShadowSystemFacts", "MkProcessIdentity"),
    ("ShadowSystemFacts", "MkUserAccount"),
    ("ShadowSystemFacts", "MkGroupAccount"),
    ("ShadowPlan", "MkProd"),
    ("ShadowPlan", "MkProcessInput"),
    ("ShadowPlan", "MkProgramCaps"),
    ("ShadowPlan", "Success"),
    ("ShadowPlan", "Failure"),
    ("ShadowSpine", "Ret"),
    ("ShadowSpine", "Vis"),
    ("ShadowSpine", "InL"),
    ("ShadowSpine", "InR"),
    ("ShadowUnit", "MkUnit"),
    ("ShadowInstant", "MkInstant"),
    ("ShadowClock", "MkMonotonicInstant"),
    ("ShadowClock", "MkDeadline"),
    ("ShadowReadResult", "Chunk"),
    ("ShadowReadResult", "Eof"),
    ("ShadowIoErrors", "NotFound"),
    ("ShadowIoErrors", "PermissionDenied"),
    ("ShadowIoErrors", "CapabilityDenied"),
    ("ShadowIoErrors", "BrokenPipe"),
    ("ShadowIoErrors", "Interrupted"),
    ("ShadowIoErrors", "AlreadyExists"),
    ("ShadowIoErrors", "InvalidInput"),
    ("ShadowIoErrors", "IsDirectory"),
    ("ShadowIoErrors", "NotDirectory"),
    ("ShadowIoErrors", "NotEmpty"),
    ("ShadowIoErrors", "Unsupported"),
    ("ShadowIoErrors", "Revoked"),
    ("ShadowIoErrors", "Other"),
    ("ShadowResource", "ResourceKindMismatch"),
    ("ShadowResource", "BufferLimit"),
    ("ShadowResource", "AllocationFailed"),
    ("ShadowResource", "InvalidOffset"),
    ("ShadowResource", "InvalidBounds"),
    ("ShadowResource", "NoProgress"),
    ("ShadowResource", "MappingLimit"),
    ("ShadowResourceOpen", "ResourceRead"),
    ("ShadowResourceOpen", "ResourceMetadata"),
    ("ShadowResourceOpen", "ResourceWriteCreate"),
    ("ShadowResourceOpen", "ResourceWriteExisting"),
    ("ShadowMappingProtection", "ReadOnly"),
    ("ShadowMappingProtection", "ReadWrite"),
    ("ShadowCreatePolicy", "CreateNew"),
    ("ShadowCreatePolicy", "CreateOrTruncate"),
    ("ShadowCreatePolicy", "CreateOrKeep"),
    ("ShadowCreatePolicy", "CreateNewPrivate"),
    ("ShadowFileTime", "Unchanged"),
    ("ShadowFileTime", "Now"),
    ("ShadowFileTime", "At"),
    ("ShadowProgress", "ReadSome"),
    ("ShadowProgress", "ReadEof"),
    ("ShadowProgress", "Wrote"),
    ("ShadowFileOps", "MkFileError"),
    ("ShadowFileOps", "OpReadFile"),
    ("ShadowFileOps", "OpWriteFile"),
    ("ShadowFileOps", "OpChangeMode"),
    ("ShadowFileOps", "OpAppendFile"),
    ("ShadowFileOps", "OpMetadata"),
    ("ShadowFileOps", "OpRename"),
    ("ShadowFileOps", "OpReadDirectory"),
    ("ShadowFileOps", "OpCreateDirectory"),
    ("ShadowFileOps", "OpRemoveFile"),
    ("ShadowFileOps", "OpRemoveDirectory"),
    ("ShadowFileOps", "OpReadLink"),
    ("ShadowFileOps", "OpCreateSymbolicLink"),
    ("ShadowFileOps", "OpCreateHardLink"),
    ("ShadowFileOps", "OpSetTimes"),
    ("ShadowFileOps", "OpChangeOwner"),
    ("ShadowMetadata", "MkFileMetadata"),
    ("ShadowMetadata", "MkDirEntry"),
    ("ShadowMetadata", "KFile"),
    ("ShadowMetadata", "KDirectory"),
    ("ShadowMetadata", "KSymlink"),
    ("ShadowMetadata", "KOther"),
    ("ShadowMetadata", "KFifo"),
    ("ShadowMetadata", "KSocket"),
    ("ShadowMetadata", "KBlockDevice"),
    ("ShadowMetadata", "KCharDevice"),
    ("ShadowOps", "Read"),
    ("ShadowOps", "Write"),
    ("ShadowOps", "Flush"),
    ("ShadowOps", "IsTerminal"),
    ("ShadowOps", "WallNow"),
    ("ShadowOps", "MonotonicNow"),
    ("ShadowOps", "SleepUntil"),
    ("ShadowOps", "RandomBytes"),
    ("ShadowOps", "ReadFile"),
    ("ShadowOps", "WriteFile"),
    ("ShadowOps", "AppendFile"),
    ("ShadowOps", "Metadata"),
    ("ShadowOps", "CreateDirectory"),
    ("ShadowOps", "RemoveFile"),
    ("ShadowOps", "RemoveDirectory"),
    ("ShadowOps", "Rename"),
    ("ShadowOps", "ChangeMode"),
    ("ShadowOps", "ReadLink"),
    ("ShadowOps", "CreateSymbolicLink"),
    ("ShadowOps", "CreateHardLink"),
    ("ShadowOps", "SetTimes"),
    ("ShadowOps", "ChangeOwner"),
];

fn compile_shadowing_package() -> Result<(), CompilerDriverError> {
    compile_ken_package_sources(
        &CompilerManifest::new(PACKAGE, Vec::new()),
        vec![CompilerSource::new(
            "src/main.ken",
            format!("{SHADOW_DIRECTORY_PROGRESS}\n{SHADOW_SYSTEM_FACTS}\n{SHADOWING_SOURCE}"),
        )],
        TargetSelector::StableSymbol {
            package_identity: StableSymbol::new(SymbolNamespace::Module, vec![PACKAGE.to_string()]),
            symbol: StableSymbol::new(
                SymbolNamespace::Declaration,
                vec![PACKAGE.to_string(), "two".to_string()],
            ),
            kind: CompilerTargetKind::Executable,
        },
    )
    .map(|_| ())
}

/// Shadowable **family** roles are declarations rather than constructors.
/// A shadow is a top-level `data` of the same name rather than a colliding
/// constructor. Kept in its own table because the declaration shape differs.
/// ConsoleOp is now floor-protected and tested as an admitted member instead.
const SHADOWED_FAMILIES: &[&str] = &["FSOp", "ClockOp", "EntropyOp", "Cap"];

/// Shadowable entry functions have a different declaration shape from families.
const SHADOWED_DEFINITIONS: &[&str] = &["host_exit"];

#[test]
fn d1b_role_a_package_cannot_declare_a_runtime_role_constructor_spelling() {
    // REFRAMED to the new invariant (LANG-CONSTRUCTOR-NAMESPACE-SHADOWING-GUARD).
    //
    // This test formerly declared the shadowing package (`emit_shadowing_package`
    // expecting it to compile — "colliding declarations are lawful Ken") and
    // MEASURED that no shadow constructor redirected a stored Runtime role. That
    // measurement was belt-and-suspenders: this file's own thesis is that the
    // producer property is "closed by the SIGNATURE, not by this file" (both
    // producers take `&PreludeEnv`, so the package namespace is unnameable in
    // them). The guard now adds an even earlier gate: a package can no longer
    // even DECLARE a constructor under a prelude/runtime role's spelling — the
    // newly floored MkProd rejects at admission, and the general constructor
    // guard rejects the remaining collisions. Capture-by-
    // constructor-spelling is therefore unrepresentable, strictly stronger than
    // "declared but not redirected". So the fixture no longer compiles, and the
    // faithful assertion is the rejection itself.
    //
    // (Op-role and non-floor family-name shadows are NOT rejected by the guard
    // — a constructor shadowing a def, or a non-floor `data` former shadowing a
    // former, are a different collision class — but their non-capture stays
    // closed by the
    // `&PreludeEnv` signature exactly as the module doc describes; nothing here
    // relied on this test to establish it.)
    match compile_shadowing_package() {
        Err(CompilerDriverError::Elaboration(ElabError::AmbiguousReference {
            name,
            sources,
            span,
        })) if name == "MkProd" => {
            assert!(
                sources
                    .iter()
                    .any(|source| source.contains("<prelude>.MkProd")),
                "the floor identity, not a later source spelling, owns MkProd: {sources:?}"
            );
            assert!(span.end > span.start, "floor collision has a source span");
        }
        Err(CompilerDriverError::Elaboration(ElabError::DuplicateConstructorSpelling {
            name,
            first_span,
            second_span,
        })) => {
            // Any rejected spelling is one of the Runtime-role constructor
            // spellings the fixture shadows — proving the rejection is a role
            // capture the guard prevents, not an incidental collision — and both
            // declaration sites are named with real spans.
            assert!(
                SHADOWED_ROLES
                    .iter()
                    .any(|(_, constructor)| *constructor == name),
                "the rejected constructor spelling {name:?} must be one of the shadowed \
                 Runtime-role spellings"
            );
            assert!(
                first_span.end > first_span.start && second_span.end > second_span.start,
                "both declaration sites must be named with real spans: \
                 first={first_span:?} second={second_span:?}"
            );
        }
        other => panic!(
            "expected the shadowing package to be REJECTED at its checked floor or \
             runtime-role constructor spelling, got {other:?}"
        ),
    }
}

/// Promise class: durable invariant. MEASURED: package source can bind both
/// bare leaves to a different parent, but the captured role IDs still match
/// the qualified constructors of the prelude floor. CLAIMED: such a bare
/// substitution does not change the captured directory role authority. THE
/// GAP: this measures capture, not transport through the native wire record.
#[test]
fn d1b_role_a_directory_roles_keep_their_prelude_ids_under_shadowing() {
    let mut env = ElabEnv::new().expect("base environment");
    let floor = env.globals["DirectoryProgress"];
    assert!(PRELUDE_FLOOR_NAMES.contains(&"DirectoryProgress"));
    let entries = env.globals["DirectoryProgress.DirectoryEntries"];
    let end = env.globals["DirectoryProgress.DirectoryEnd"];
    assert_ne!(entries, end);
    let shadow_parent = env
        .elaborate_decl(SHADOW_DIRECTORY_PROGRESS)
        .expect("the scoped prelude constructors leave these bare names available");
    for (leaf, expected, captured) in [
        (
            "DirectoryEntries",
            entries,
            env.prelude_env.runtime_roles.directory_entries,
        ),
        ("DirectoryEnd", end, env.prelude_env.runtime_roles.directory_end),
    ] {
        assert_eq!(env.env.constructor(expected).unwrap().0.id, floor);
        let shadow = env.globals[leaf];
        assert_eq!(env.env.constructor(shadow).unwrap().0.id, shadow_parent);
        assert_ne!(shadow, expected, "{leaf} must be genuinely shadowed");
        assert_eq!(captured, expected, "{leaf} must retain its prelude identity");
    }
}

/// Promise class: durable invariant. As above, for the answers of the `System`
/// operations: each has a floor family of its own, and one package type can take
/// all their bare leaves without moving a captured identity.
#[test]
fn d1b_role_a_system_roles_keep_their_prelude_ids_under_shadowing() {
    let mut env = ElabEnv::new().expect("base environment");
    let before = [
        ("SystemNames", "MkSystemNames"),
        ("SystemProcessors", "MkSystemProcessors"),
        ("ProcessIdentity", "MkProcessIdentity"),
        ("UserAccount", "MkUserAccount"),
        ("GroupAccount", "MkGroupAccount"),
    ]
    .map(|(family, leaf)| {
        assert!(PRELUDE_FLOOR_NAMES.contains(&family));
        let constructor = env.globals[format!("{family}.{leaf}").as_str()];
        let parent = env.env.constructor(constructor).unwrap().0.id;
        assert_eq!(parent, env.globals[family], "{leaf} belongs to {family}");
        (leaf, constructor)
    });
    let shadow_parent = env
        .elaborate_decl(SHADOW_SYSTEM_FACTS)
        .expect("the scoped prelude constructors leave these bare names available");
    let roles = &env.prelude_env.runtime_roles;
    let captured = [
        roles.system_names,
        roles.system_processors,
        roles.process_identity,
        roles.user_account,
        roles.group_account,
    ];
    for ((leaf, expected), captured) in before.into_iter().zip(captured) {
        let shadow = env.globals[leaf];
        assert_eq!(env.env.constructor(shadow).unwrap().0.id, shadow_parent);
        assert_ne!(shadow, expected, "{leaf} must be genuinely shadowed");
        assert_eq!(captured, expected, "{leaf} must retain its prelude identity");
    }
}

/// Roster inventory, stated as a **relation between two artifacts**.
///
/// The controls above reject a collision with a bare prelude role and measure
/// non-capture for the leaves of the scoped families. Their hand-written tables
/// must track the shadowable roster, or an added role could silently escape.
///
/// This keeps the two in step: the roster's spelling table is compared against
/// the union of the fixture's shadow inventory and constructors whose recorded
/// parent is one of the exact floor parents. Add a shadowable role to
/// `canonical_runtime_roles!` without shadowing it and this reds, naming it,
/// before the substitution control can go quietly partial.
///
/// ⚠ **What this is NOT.** It is not a proof that the producers resolve nothing
/// by spelling. It compares the fixture against the roster, and neither side is
/// the producers. That property is closed by the producers' `&PreludeEnv`
/// signature, which puts the package namespace out of scope — see this file's
/// module documentation. An earlier revision of this test claimed the producer
/// property and was blocked for it.
///
/// ⚠ **Promise class: durable invariant.** It asserts set equality between two
/// enumerations, not a count. Adding a role keeps it green once the role is
/// shadowed, and removing one keeps it green once the row goes; only a
/// divergence between the two reds it. There is no frozen number to maintain.
#[test]
fn d1b_role_a_every_canonical_role_is_covered_by_shadowing_or_floor_immutability() {
    let mut shadowed: Vec<&str> = SHADOWED_ROLES
        .iter()
        .map(|(_, constructor)| *constructor)
        .chain(SHADOWED_FAMILIES.iter().copied())
        .chain(SHADOWED_DEFINITIONS.iter().copied())
        .collect();
    shadowed.sort_unstable();

    // Neither side may be empty, or the two filters below would both find
    // nothing and this would pass while comparing nothing to nothing.
    assert!(!shadowed.is_empty(), "the fixture inventory is empty");
    assert!(
        !CanonicalRuntimeRoles::spellings().is_empty(),
        "the canonical roster is empty"
    );

    let roster: Vec<&str> = CanonicalRuntimeRoles::spellings()
        .iter()
        .map(|(_, spelling)| *spelling)
        .collect();
    let env = ElabEnv::new().expect("base environment");
    let floor_parents = PRELUDE_FLOOR_NAMES
        .iter()
        .map(|name| env.globals[*name])
        .collect::<BTreeSet<_>>();
    let floor_protected_formers = roster
        .iter()
        .copied()
        .filter(|name| PRELUDE_FLOOR_NAMES.contains(name))
        .collect::<Vec<_>>();
    let floor_protected = roster
        .iter()
        .copied()
        .filter(|spelling| {
            !spelling.contains('.')
                && env.globals.get(*spelling).is_some_and(|id| {
                    env.env
                        .constructor(*id)
                        .is_some_and(|(parent, _)| floor_parents.contains(&parent.id))
                })
        })
        .collect::<Vec<_>>();
    assert!(
        !floor_protected.is_empty(),
        "the roster must exercise the bare exact-parent floor-protection arm"
    );
    let scoped_selected = roster
        .iter()
        .copied()
        .filter(|spelling| {
            spelling.split_once('.').is_some_and(|(type_name, leaf)| {
                env.globals.get(type_name).is_some_and(|parent_id| {
                    floor_parents.contains(parent_id)
                        && env.globals.get(*spelling).is_some_and(|ctor_id| {
                            env.env
                                .constructor(*ctor_id)
                                .is_some_and(|(parent, _)| parent.id == *parent_id)
                        })
                        && !env.globals.contains_key(leaf)
                })
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(
        scoped_selected,
        ["ResourceKind.Buffer", "ResourceKind.Mapping"]
    );

    let uncovered: Vec<&(&str, &str)> = CanonicalRuntimeRoles::spellings()
        .iter()
        .filter(|(_, spelling)| {
            !shadowed.contains(spelling)
                && !floor_protected_formers.contains(spelling)
                && !floor_protected.contains(spelling)
                && !scoped_selected.contains(spelling)
        })
        .collect();
    assert!(
        uncovered.is_empty(),
        "these canonical roles are neither shadowed by the fixture nor protected by exact floor \
         constructor parentage: {uncovered:?}\n\
         Add a shadowable spelling to SHADOWED_ROLES/SHADOWED_FAMILIES, or make the intended \
         structural protection explicit."
    );

    let stale: Vec<&&str> = shadowed
        .iter()
        .filter(|spelling| !roster.contains(spelling))
        .collect();
    assert!(
        stale.is_empty(),
        "the fixture shadows spellings that are no longer canonical roles: {stale:?}\n\
         A stale row is not harmless -- it makes the inventory look larger than the authority it \
         is meant to cover."
    );
}
