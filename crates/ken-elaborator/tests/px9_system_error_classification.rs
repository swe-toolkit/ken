//! PX9-INC1 domain-general system errors and two-axis retry classification.
//!
//! Sources: PX9-C (`spec/30-surface/38-ffi-io.md` §1.8) and the
//! Architect's PX9-INC1 D0 reconciliation ruling. These controls are durable
//! invariants except for the exact constructor inventories, which are normative
//! compatibility vectors: adding a domain is deliberately additive and must
//! extend the relevant inventory and total classifier together.

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;
use ken_kernel::{inductive::peel_app, inductive::peel_pi, Decl, GlobalId, Term};

#[path = "support/catalog_or.rs"]
mod catalog_or;

const SYSTEM_ERROR: &str = "Capability.System.Error";
const SYSTEM_ERROR_IMPORT: &str =
    "import Capability.System.Error (Transience, Transient, Permanent, \
    Idempotence, Idempotent, NonIdempotent, RetryGuidance, RetryAdvised, \
    RetryUnsafeNonIdempotent, DoNotRetryPermanent, Operation, FilesystemOp, \
    ProcessOp, SignalChild, SocketOperation, SocketOp, ConnectSocket, \
    LocalSocketAddress, BindSocket, SetSocketOption, GetSocketOption, ResolveName, SocketResource, \
    ReadinessOperation, ReadinessOp, OpenReadinessSet, RegisterReadiness, DeregisterReadiness, WaitReadiness, RearmReadiness, OpenEventCounter, AddEventCounter, TakeEventCounter, OpenMonotonicTimer, ArmMonotonicTimer, DisarmMonotonicTimer, TakeMonotonicTimer, ClaimSignals, TakeSignal, \
    ResourceRef, FilesystemResource, ReadinessResource, EventCounterResource, MonotonicTimerResource, SignalClaimResource, SafeContext, NoSafeContext, RedactedSafeContext, \
    SystemError, MkSystemError, file_error_to_system, error_transience, \
    operation_idempotence, retry_guidance)";

fn system_error_env() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("prelude");
    let owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], SYSTEM_ERROR)
        .expect("System.Error must roots-load through the catalog");
    (env, owned)
}

fn system_id(env: &ElabEnv, owned: &[GlobalId], name: &str) -> GlobalId {
    catalog_or::provider_owned_id(env, owned, SYSTEM_ERROR, name)
        .unwrap_or_else(|error| panic!("System.Error owner {name}: {error}"))
}

fn system_inductive<'a>(
    env: &'a ElabEnv,
    owned: &[GlobalId],
    name: &str,
) -> &'a ken_kernel::InductiveDecl {
    env.env
        .inductive(system_id(env, owned, name))
        .unwrap_or_else(|| panic!("`{name}` must be an owned inductive"))
}

fn inductive<'a>(env: &'a ElabEnv, name: &str) -> &'a ken_kernel::InductiveDecl {
    env.env
        .inductive(env.globals[name])
        .unwrap_or_else(|| panic!("`{name}` must be an inductive"))
}

fn constructor_names(env: &ElabEnv, family: &str) -> Vec<String> {
    inductive(env, family)
        .constructors
        .iter()
        .map(|constructor| {
            env.globals
                .iter()
                .find_map(|(name, id)| (*id == constructor.id).then(|| name.clone()))
                .unwrap_or_else(|| panic!("constructor {:?} has no public name", constructor.id))
        })
        .collect()
}

fn system_constructor_names(env: &ElabEnv, owned: &[GlobalId], family: &str) -> Vec<String> {
    let owner = system_inductive(env, owned, family);
    let prefix = format!("{SYSTEM_ERROR}.");
    owner
        .constructors
        .iter()
        .map(|constructor| {
            let (checked_parent, _) = env
                .env
                .constructor(constructor.id)
                .expect("owned family constructor must resolve");
            assert_eq!(checked_parent.id, owner.id, "{family} constructor owner");
            let name = env
                .globals
                .iter()
                .find_map(|(name, id)| {
                    (*id == constructor.id)
                        .then(|| name.strip_prefix(&prefix))
                        .flatten()
                })
                .unwrap_or_else(|| panic!("constructor {:?} has no provider name", constructor.id));
            name.to_owned()
        })
        .collect()
}

fn former(id: GlobalId) -> Term {
    Term::indformer(id, vec![])
}

fn head_global(term: &Term) -> Option<GlobalId> {
    let (head, _) = peel_app(term);
    match head {
        Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
            Some(id)
        }
        _ => None,
    }
}

fn signature_heads(env: &ElabEnv, owned: &[GlobalId], name: &str) -> (Vec<GlobalId>, GlobalId) {
    let declaration = env
        .env
        .lookup(system_id(env, owned, name))
        .unwrap_or_else(|| panic!("`{name}` must be a declaration"));
    let ty = match declaration {
        Decl::Transparent { ty, .. } | Decl::Opaque { ty, .. } | Decl::Primitive { ty, .. } => ty,
        Decl::Inductive(inductive) => &inductive.former_type,
    };
    let (domains, result) = peel_pi(ty);
    (
        domains
            .iter()
            .map(|domain| {
                head_global(domain)
                    .unwrap_or_else(|| panic!("`{name}` has a non-global domain head: {domain:?}"))
            })
            .collect(),
        head_global(&result)
            .unwrap_or_else(|| panic!("`{name}` has a non-global result head: {result:?}")),
    )
}

/// Promise class: durable absence and checked-package trust invariant.
/// MEASURED: the fresh prelude lacks every moved family and classifier, and
/// loading the real package adds no trusted ID. CLAIMED: System.Error owns
/// the classification surface without extending the trusted base. THE GAP:
/// this row does not assert runtime effects or host classification policy.
#[test]
fn fresh_prelude_omits_system_error_and_package_adds_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    let moved = [
        "Transience",
        "Idempotence",
        "RetryGuidance",
        "Operation",
        "SocketOperation",
        "ReadinessOperation",
        "ResourceRef",
        "SafeContext",
        "SystemError",
        "file_error_to_system",
        "error_transience",
        "operation_idempotence",
        "retry_guidance",
    ];
    for name in moved.into_iter().chain([
        "Transient",
        "Permanent",
        "Idempotent",
        "NonIdempotent",
        "RetryAdvised",
        "RetryUnsafeNonIdempotent",
        "DoNotRetryPermanent",
        "FilesystemOp",
        "SocketOp",
        "SocketResource",
        "ReadinessOp",
        "ReadinessResource",
        "OpenReadinessSet",
        "RegisterReadiness",
        "DeregisterReadiness",
        "WaitReadiness",
        "RearmReadiness",
        "OpenEventCounter",
        "AddEventCounter",
        "TakeEventCounter",
        "OpenMonotonicTimer",
        "ArmMonotonicTimer",
        "DisarmMonotonicTimer",
        "TakeMonotonicTimer",
        "ClaimSignals",
        "TakeSignal",
        "EventCounterResource",
        "MonotonicTimerResource",
        "SignalClaimResource",
        "FilesystemResource",
        "NoSafeContext",
        "RedactedSafeContext",
        "MkSystemError",
    ]) {
        assert!(
            !env.globals.contains_key(name),
            "prelude must not register {name}"
        );
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], SYSTEM_ERROR)
        .expect("System.Error must roots-load");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(before, after, "System.Error must not extend trusted_base()");
    for name in moved {
        assert!(!before.contains(&system_id(&env, &owned, name)));
    }
    for name in [
        "retry_advised_only_for_transient_idempotent",
        "error_transience_revoked_permanent",
        "retry_guidance_transient_idempotent",
        "retry_guidance_transient_nonidempotent",
        "retry_guidance_permanent_idempotent",
        "retry_guidance_permanent_nonidempotent",
        "retry_guidance_idempotence_flip",
    ] {
        let id = system_id(&env, &owned, name);
        assert!(
            env.env.transparent_body(id).is_some(),
            "{name} must be a checked proof"
        );
        assert!(!after.contains(&id), "{name} must not add trust");
    }
}

#[test]
fn system_error_shape_wraps_filesystem_slots_and_preserves_ioerror_identity() {
    let (mut env, owned) = system_error_env();

    assert_eq!(
        system_constructor_names(&env, &owned, "Transience"),
        ["Transient", "Permanent"]
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "Idempotence"),
        ["Idempotent", "NonIdempotent"]
    );
    assert_eq!(
        constructor_names(&env, "FileOperation"),
        [
            "FileOperation.OpReadFile",
            "FileOperation.OpWriteFile",
            "FileOperation.OpAppendFile",
            "FileOperation.OpMetadata",
            "FileOperation.OpReadDirectory",
            "FileOperation.OpCreateDirectory",
            "FileOperation.OpRemoveFile",
            "FileOperation.OpRemoveDirectory",
            "FileOperation.OpRename",
            "FileOperation.OpChangeMode",
            "FileOperation.OpReadLink",
            "FileOperation.OpCreateSymbolicLink",
            "FileOperation.OpCreateHardLink",
            "FileOperation.OpSetTimes",
            "FileOperation.OpChangeOwner",
        ]
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "RetryGuidance"),
        [
            "RetryAdvised",
            "RetryUnsafeNonIdempotent",
            "DoNotRetryPermanent",
        ]
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "Operation"),
        ["FilesystemOp", "ProcessOp", "SocketOp", "ReadinessOp"]
    );
    assert_eq!(
        system_inductive(&env, &owned, "Operation").constructors[0].args,
        [former(env.globals["FileOperation"])]
    );
    assert_eq!(
        system_inductive(&env, &owned, "Operation").constructors[1].args,
        [former(system_id(&env, &owned, "ProcessOperation"))]
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "ProcessOperation"),
        [
            "SpawnChild",
            "TakePipe",
            "ReadPipe",
            "WritePipe",
            "ClosePipe",
            "WaitChild",
            "SignalChild"
        ]
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "SocketOperation"),
        [
            "ListenSocket",
            "AcceptSocket",
            "ConnectSocket",
            "ReceiveSocket",
            "SendSocket",
            "ShutdownSocket",
            "LocalSocketAddress",
            "CloseSocket",
            "BindSocket",
            "SetSocketOption",
            "GetSocketOption",
            "ResolveName"
        ]
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "ReadinessOperation"),
        ["OpenReadinessSet", "RegisterReadiness", "DeregisterReadiness", "WaitReadiness", "RearmReadiness",
         "OpenEventCounter", "AddEventCounter", "TakeEventCounter",
         "OpenMonotonicTimer", "ArmMonotonicTimer", "DisarmMonotonicTimer", "TakeMonotonicTimer", "ClaimSignals", "TakeSignal"]
    );
    assert_eq!(
        system_inductive(&env, &owned, "Operation").constructors[3].args,
        [former(system_id(&env, &owned, "ReadinessOperation"))]
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "ResourceRef"),
        ["FilesystemResource", "ProcessResource", "SocketResource", "ReadinessResource", "EventCounterResource", "MonotonicTimerResource", "SignalClaimResource"]
    );
    assert!(system_inductive(&env, &owned, "ResourceRef").constructors[3].args.is_empty());
    assert_eq!(
        system_inductive(&env, &owned, "ResourceRef").constructors[0].args,
        [Term::app(
            former(env.globals["Option"]),
            Term::const_(env.globals["Bytes"], vec![]),
        )]
    );
    assert_eq!(
        system_inductive(&env, &owned, "ResourceRef").constructors[1].args,
        [Term::app(
            former(env.globals["Option"]),
            Term::const_(env.globals["Bytes"], vec![]),
        )]
    );
    let socket_address = env
        .env
        .constructor(env.prelude_env.px11_address_ids[0])
        .expect("prelude socket address constructor")
        .0
        .id;
    assert_eq!(
        system_inductive(&env, &owned, "Operation").constructors[2].args,
        [former(system_id(&env, &owned, "SocketOperation"))]
    );
    assert_eq!(
        system_inductive(&env, &owned, "ResourceRef").constructors[2].args,
        [Term::app(
            former(env.globals["Option"]),
            former(socket_address)
        )]
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "SafeContext"),
        ["NoSafeContext", "RedactedSafeContext"]
    );
    assert!(
        system_inductive(&env, &owned, "SafeContext")
            .constructors
            .iter()
            .all(|constructor| constructor.args.is_empty()),
        "SafeContext must remain structurally unable to carry authority-sensitive bytes"
    );
    assert_eq!(
        system_constructor_names(&env, &owned, "SystemError"),
        ["MkSystemError"]
    );
    assert_eq!(
        system_inductive(&env, &owned, "SystemError").constructors[0].args,
        [
            former(system_id(&env, &owned, "Operation")),
            former(system_id(&env, &owned, "ResourceRef")),
            former(env.globals["IOError"]),
            former(system_id(&env, &owned, "SafeContext")),
        ]
    );

    assert!(
        !env.globals.contains_key("ErrorIdentity"),
        "INC1 reuses IOError rather than minting a colliding identity family"
    );
    let revoked = env.globals["IOError.Revoked"];
    assert_eq!(
        env.env
            .constructor(revoked)
            .expect("Revoked constructor")
            .0
            .id,
        env.globals["IOError"],
        "the canonical Revoked name must still belong to IOError"
    );

    env.elaborate_file(&format!(
        "{SYSTEM_ERROR_IMPORT}\n{}",
        r#"
const px9_error : SystemError =
  MkSystemError
    (FilesystemOp FileOperation.OpReadFile)
    (FilesystemResource (None Bytes))
    IOError.Revoked
    RedactedSafeContext

fn px9_error_identity (error : SystemError) : IOError =
  match error {
    MkSystemError _operation _resource identity _context ↦ identity
  }

theorem px9_error_identity_is_canonical :
  Equal IOError (px9_error_identity px9_error) IOError.Revoked = Proved
"#
    ))
    .expect("the reconciled SystemError construction and identity projection elaborate");
}

#[test]
fn total_classifiers_compute_the_complete_ruled_matrices() {
    let (mut env, owned) = system_error_env();
    env.elaborate_file(
        &format!("{SYSTEM_ERROR_IMPORT}\n{}", r#"
theorem px9_not_found : Equal Transience (error_transience IOError.NotFound) Permanent = Proved
theorem px9_permission_denied : Equal Transience (error_transience IOError.PermissionDenied) Permanent = Proved
theorem px9_capability_denied : Equal Transience (error_transience IOError.CapabilityDenied) Permanent = Proved
theorem px9_broken_pipe : Equal Transience (error_transience IOError.BrokenPipe) Permanent = Proved
theorem px9_interrupted : Equal Transience (error_transience IOError.Interrupted) Transient = Proved
theorem px9_already_exists : Equal Transience (error_transience IOError.AlreadyExists) Permanent = Proved
theorem px9_invalid_input : Equal Transience (error_transience IOError.InvalidInput) Permanent = Proved
theorem px9_is_directory : Equal Transience (error_transience IOError.IsDirectory) Permanent = Proved
theorem px9_not_directory : Equal Transience (error_transience IOError.NotDirectory) Permanent = Proved
theorem px9_not_empty : Equal Transience (error_transience IOError.NotEmpty) Permanent = Proved
theorem px9_unsupported : Equal Transience (error_transience IOError.Unsupported) Permanent = Proved
theorem px9_revoked : Equal Transience (error_transience IOError.Revoked) Permanent = Proved
const px9_other_identity : IOError = IOError.Other 0
theorem px9_other : Equal Transience (error_transience px9_other_identity) Permanent = Proved

theorem px9_read_file : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpReadFile)) Idempotent = Proved
theorem px9_write_file : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpWriteFile)) NonIdempotent = Proved
theorem px9_append_file : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpAppendFile)) NonIdempotent = Proved
theorem px9_metadata : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpMetadata)) Idempotent = Proved
theorem px9_read_directory : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpReadDirectory)) Idempotent = Proved
theorem px9_create_directory : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpCreateDirectory)) NonIdempotent = Proved
theorem px9_remove_file : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpRemoveFile)) NonIdempotent = Proved
theorem px9_remove_directory : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpRemoveDirectory)) NonIdempotent = Proved
theorem px9_rename : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpRename)) NonIdempotent = Proved
theorem px9_change_mode : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpChangeMode)) Idempotent = Proved
theorem px9_read_link : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpReadLink)) Idempotent = Proved
theorem px9_create_symbolic_link : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpCreateSymbolicLink)) NonIdempotent = Proved
theorem px9_create_hard_link : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpCreateHardLink)) NonIdempotent = Proved
theorem px9_set_times : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpSetTimes)) NonIdempotent = Proved
theorem px9_change_owner : Equal Idempotence (operation_idempotence (FilesystemOp FileOperation.OpChangeOwner)) Idempotent = Proved
theorem px9_signal_child : Equal Idempotence (operation_idempotence (ProcessOp SignalChild)) NonIdempotent = Proved
theorem px11_connect_socket : Equal Idempotence (operation_idempotence (SocketOp ConnectSocket)) NonIdempotent = Proved
theorem px11_local_socket_address : Equal Idempotence (operation_idempotence (SocketOp LocalSocketAddress)) Idempotent = Proved
theorem px11_bind_socket : Equal Idempotence (operation_idempotence (SocketOp BindSocket)) NonIdempotent = Proved
theorem px11_set_socket_option : Equal Idempotence (operation_idempotence (SocketOp SetSocketOption)) Idempotent = Proved
theorem px11_get_socket_option : Equal Idempotence (operation_idempotence (SocketOp GetSocketOption)) Idempotent = Proved
theorem px11_resolve_name : Equal Idempotence (operation_idempotence (SocketOp ResolveName)) Idempotent = Proved
theorem px12_readiness_open : Equal Idempotence (operation_idempotence (ReadinessOp OpenReadinessSet)) NonIdempotent = Proved
theorem px12_readiness_register : Equal Idempotence (operation_idempotence (ReadinessOp RegisterReadiness)) NonIdempotent = Proved
theorem px12_readiness_deregister : Equal Idempotence (operation_idempotence (ReadinessOp DeregisterReadiness)) NonIdempotent = Proved
theorem px12_readiness_wait : Equal Idempotence (operation_idempotence (ReadinessOp WaitReadiness)) NonIdempotent = Proved
theorem px12_readiness_rearm : Equal Idempotence (operation_idempotence (ReadinessOp RearmReadiness)) Idempotent = Proved
theorem px12_counter_open : Equal Idempotence (operation_idempotence (ReadinessOp OpenEventCounter)) NonIdempotent = Proved
theorem px12_counter_add : Equal Idempotence (operation_idempotence (ReadinessOp AddEventCounter)) NonIdempotent = Proved
theorem px12_counter_take : Equal Idempotence (operation_idempotence (ReadinessOp TakeEventCounter)) NonIdempotent = Proved
const px12_counter_invalid : SystemError = MkSystemError (ReadinessOp AddEventCounter) EventCounterResource IOError.InvalidInput NoSafeContext
theorem px12_timer_open : Equal Idempotence (operation_idempotence (ReadinessOp OpenMonotonicTimer)) NonIdempotent = Proved
theorem px12_timer_arm : Equal Idempotence (operation_idempotence (ReadinessOp ArmMonotonicTimer)) NonIdempotent = Proved
theorem px12_timer_disarm : Equal Idempotence (operation_idempotence (ReadinessOp DisarmMonotonicTimer)) Idempotent = Proved
theorem px12_timer_take : Equal Idempotence (operation_idempotence (ReadinessOp TakeMonotonicTimer)) NonIdempotent = Proved
theorem px12_signal_claim : Equal Idempotence (operation_idempotence (ReadinessOp ClaimSignals)) NonIdempotent = Proved
theorem px12_signal_take : Equal Idempotence (operation_idempotence (ReadinessOp TakeSignal)) NonIdempotent = Proved
const px12_signal_overlap : SystemError = MkSystemError (ReadinessOp ClaimSignals) SignalClaimResource IOError.AlreadyExists NoSafeContext
const px12_timer_invalid : SystemError = MkSystemError (ReadinessOp ArmMonotonicTimer) MonotonicTimerResource IOError.InvalidInput NoSafeContext
const px12_wait_interrupted : SystemError = MkSystemError (ReadinessOp WaitReadiness) ReadinessResource IOError.Interrupted NoSafeContext
fn px12_retry_from_envelope (error : SystemError) : RetryGuidance =
  match error {
    MkSystemError operation _ cause _ ↦ retry_guidance (error_transience cause) (operation_idempotence operation)
  }
theorem px12_interrupted_is_not_retry_advice : Equal RetryGuidance (px12_retry_from_envelope px12_wait_interrupted) RetryUnsafeNonIdempotent = Proved

theorem px9_transient_idempotent : Equal RetryGuidance (retry_guidance Transient Idempotent) RetryAdvised = Proved
theorem px9_transient_nonidempotent : Equal RetryGuidance (retry_guidance Transient NonIdempotent) RetryUnsafeNonIdempotent = Proved
theorem px9_permanent_idempotent : Equal RetryGuidance (retry_guidance Permanent Idempotent) DoNotRetryPermanent = Proved
theorem px9_permanent_nonidempotent : Equal RetryGuidance (retry_guidance Permanent NonIdempotent) DoNotRetryPermanent = Proved
"#),
    )
    .expect("the error, operation and retry matrix witnesses must compute");

    for law in [
        "retry_guidance_transient_idempotent",
        "retry_guidance_transient_nonidempotent",
        "retry_guidance_permanent_idempotent",
        "retry_guidance_permanent_nonidempotent",
        "error_transience_revoked_permanent",
        "retry_guidance_idempotence_flip",
    ] {
        assert!(
            env.env
                .transparent_body(system_id(&env, &owned, law))
                .is_some(),
            "`{law}` must be a checked transparent proof"
        );
    }
}

#[test]
fn sanctioned_retry_surface_consumes_both_classification_axes() {
    let (env, owned) = system_error_env();
    let retry_guidance = system_id(&env, &owned, "RetryGuidance");
    let bool_type = env.globals["Bool"];
    let system_error = system_id(&env, &owned, "SystemError");
    let io_error = env.globals["IOError"];

    let mut guidance_producers = BTreeSet::new();
    let mut error_only_bool_functions = BTreeSet::new();
    for (name, id) in &env.globals {
        let Some(declaration) = env.env.lookup(*id) else {
            continue;
        };
        let ty = match declaration {
            Decl::Transparent { ty, .. } | Decl::Opaque { ty, .. } | Decl::Primitive { ty, .. } => {
                ty
            }
            Decl::Inductive(_) => continue,
        };
        let (domains, result) = peel_pi(ty);
        let result_head = head_global(&result);
        if result_head == Some(retry_guidance) {
            assert!(
                owned.contains(id),
                "retry guidance producer {name} must be owned"
            );
            guidance_producers.insert(*id);
        }
        if result_head == Some(bool_type)
            && domains
                .iter()
                .filter_map(head_global)
                .any(|domain| domain == system_error || domain == io_error)
        {
            error_only_bool_functions.insert(name.clone());
        }
    }

    assert_eq!(
        guidance_producers,
        BTreeSet::from([system_id(&env, &owned, "retry_guidance")]),
        "retry_guidance is the sole sanctioned producer of retry advice"
    );
    assert!(
        error_only_bool_functions.is_empty(),
        "the surface must not expose an error-only Bool retry classifier: {error_only_bool_functions:?}"
    );
    assert_eq!(
        signature_heads(&env, &owned, "retry_guidance"),
        (
            vec![
                system_id(&env, &owned, "Transience"),
                system_id(&env, &owned, "Idempotence")
            ],
            retry_guidance,
        )
    );
    assert_eq!(
        signature_heads(&env, &owned, "error_transience"),
        (vec![io_error], system_id(&env, &owned, "Transience"))
    );
    assert_eq!(
        signature_heads(&env, &owned, "operation_idempotence"),
        (
            vec![system_id(&env, &owned, "Operation")],
            system_id(&env, &owned, "Idempotence"),
        )
    );
}
