//! PX7-F public checked-Ken resource lifecycle through the real interpreter.

use std::path::PathBuf;

use ken_elaborator::capabilities::{Cap, RightSet, SymlinkPolicy, AUTH_FULL_ACCESS};
use ken_interp::{apply, eval, ConsoleIds, CoproductIds, EvalStore, EvalVal, FSIds, PosixHost};
use ken_kernel::{Decl, Term};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn env() -> ken_elaborator::ElabEnv {
    let mut env = ken_elaborator::ElabEnv::empty().expect("PX7-F prelude");
    env.set_catalog_roots_v1(&[repo_root().join("catalog/packages")])
        .expect("checked catalog root");
    env.elaborate_file(
        r#"
        import Capability.System.Resource (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult, ResourceBracketOk, ResourceBracketBodyError, ResourceBracketReleaseError, ResourceBracketBodyAndReleaseError, resourceMetadata, withResource, release)
        import Capability.Process.Exit (host_pure, host_bind)
        fn px7f_escape_body (resource : Resource ResourceKind.FsHandle)
          : HostIO FullAccess (ResourceBodyResult Unit (Resource ResourceKind.FsHandle)) =
          host_pure FullAccess (ResourceBodyResult Unit (Resource ResourceKind.FsHandle))
            (ResourceBodyOk Unit (Resource ResourceKind.FsHandle) resource)

        fn px7f_metadata_after (outcome : Result ResourceError FileMetadata)
          : HostIO FullAccess (ResourceBodyResult ResourceError Unit) =
          match outcome {
            Err error |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
              (ResourceBodyErr ResourceError Unit error);
            Ok metadata |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
              (ResourceBodyOk ResourceError Unit MkUnit)
          }

        proc px7f_metadata_body (resource : Resource ResourceKind.FsHandle)
          : HostIO FullAccess (ResourceBodyResult ResourceError Unit) visits [FS] =
          host_bind FullAccess (Result ResourceError FileMetadata)
            (ResourceBodyResult ResourceError Unit)
            (resourceMetadata FullAccess resource)
            (\outcome. px7f_metadata_after outcome)

        fn px7f_release_after (outcome : Result ResourceError Unit)
          : HostIO FullAccess (ResourceBodyResult ResourceError Unit) =
          match outcome {
            Err error |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
              (ResourceBodyErr ResourceError Unit error);
            Ok unit |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
              (ResourceBodyOk ResourceError Unit MkUnit)
          }

        proc px7f_early_release_body (resource : Resource ResourceKind.FsHandle)
          : HostIO FullAccess (ResourceBodyResult ResourceError Unit) visits [FS] =
          host_bind FullAccess (Result ResourceError Unit)
            (ResourceBodyResult ResourceError Unit)
            (release FullAccess resource)
            (\outcome. px7f_release_after outcome)

        proc px7f_after_escaped_bracket
          (bracket : ResourceBracketResult Unit (Resource ResourceKind.FsHandle))
          : HostIO FullAccess (Result ResourceError FileMetadata) visits [FS] =
          match bracket {
            ResourceBracketOk resource |-> resourceMetadata FullAccess resource;
            ResourceBracketBodyError error |-> host_pure FullAccess (Result ResourceError FileMetadata)
              (Err ResourceError FileMetadata ResourceError.MalformedResource);
            ResourceBracketReleaseError error |-> host_pure FullAccess (Result ResourceError FileMetadata)
              (Err ResourceError FileMetadata error);
            ResourceBracketBodyAndReleaseError body_error release_error |->
              host_pure FullAccess (Result ResourceError FileMetadata)
                (Err ResourceError FileMetadata release_error)
          }

        proc px7f_after_escaped_outer
          (outcome : Result FileError (ResourceBracketResult Unit (Resource ResourceKind.FsHandle)))
          : HostIO FullAccess (Result ResourceError FileMetadata) visits [FS] =
          match outcome {
            Err open_error |-> host_pure FullAccess (Result ResourceError FileMetadata)
              (Err ResourceError FileMetadata ResourceError.MalformedResource);
            Ok bracket |-> px7f_after_escaped_bracket bracket
          }

        proc px7f_escape_then_use (cap : Cap FullAccess) (path : Bytes)
          : HostIO FullAccess (Result ResourceError FileMetadata) visits [FS] =
          host_bind FullAccess (Result FileError (ResourceBracketResult Unit (Resource ResourceKind.FsHandle)))
            (Result ResourceError FileMetadata)
            (withResource FullAccess Unit (Resource ResourceKind.FsHandle)
              cap path ResourceOpenMode.ResourceMetadata px7f_escape_body)
            (\outcome. px7f_after_escaped_outer outcome)
        "#,
    )
    .expect("public PX7-F body fixtures elaborate");
    env
}

fn eval_global(env: &ken_elaborator::ElabEnv, store: &mut EvalStore, name: &str) -> EvalVal {
    let id = env.globals[name];
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => eval(&[], body, &env.env, store),
        other => panic!("`{name}` must be transparent, got {other:?}"),
    }
}

fn ctor(env: &ken_elaborator::ElabEnv, store: &mut EvalStore, name: &str) -> EvalVal {
    eval(
        &[],
        &Term::constructor(env.globals[name], vec![]),
        &env.env,
        store,
    )
}

fn with_resource(
    env: &ken_elaborator::ElabEnv,
    store: &mut EvalStore,
    mode: &str,
    body: &str,
) -> EvalVal {
    let cap = PosixHost::new_at(repo_root()).mint_fs_cap(AUTH_FULL_ACCESS);
    with_resource_under(env, store, cap, mode, body)
}

fn with_resource_under(
    env: &ken_elaborator::ElabEnv,
    store: &mut EvalStore,
    cap: Cap,
    mode: &str,
    body: &str,
) -> EvalVal {
    let mut function = eval_global(env, store, "withResource");
    function = apply(function, ctor(env, store, "FullAccess"), &env.env, store);
    let unit_type = eval(
        &[],
        &Term::indformer(env.globals["Unit"], vec![]),
        &env.env,
        store,
    );
    let resource_error_type = eval(
        &[],
        &Term::indformer(env.globals["ResourceError"], vec![]),
        &env.env,
        store,
    );
    let (error_type, result_type) = if body == "px7f_escape_body" {
        (unit_type, EvalVal::Neutral)
    } else {
        (resource_error_type, unit_type)
    };
    function = apply(function, error_type, &env.env, store);
    function = apply(function, result_type, &env.env, store);
    function = apply(function, EvalVal::Cap(cap), &env.env, store);
    function = apply(
        function,
        EvalVal::Bytes(b"conformance/fs/fixtures/three-lines.txt".to_vec()),
        &env.env,
        store,
    );
    function = apply(function, ctor(env, store, mode), &env.env, store);
    let body = eval_global(env, store, body);
    apply(function, body, &env.env, store)
}

fn drive(env: &ken_elaborator::ElabEnv, store: &mut EvalStore, tree: EvalVal) -> EvalVal {
    let ids = ConsoleIds::from_elab(&env.prelude_env).expect("Console ABI");
    let fs = FSIds::from_elab(&env.prelude_env).expect("FS ABI");
    let coproduct = CoproductIds {
        inl_id: env.globals["Coproduct.InL"],
        inr_id: env.globals["Coproduct.InR"],
    };
    let mut host = PosixHost::new_at(repo_root());
    ken_interp::run_io(
        tree,
        &mut host,
        &ids,
        Some(&fs),
        None,
        Some(&coproduct),
        &env.env,
        store,
    )
    .expect("public resource action drives")
}

fn result_payload<'a>(env: &ken_elaborator::ElabEnv, value: &'a EvalVal) -> &'a EvalVal {
    match value {
        EvalVal::Ctor { id, args, .. } if *id == env.globals["Ok"] => &args[2],
        other => panic!("expected outer Ok, got {other:?}"),
    }
}

fn type_value(env: &ken_elaborator::ElabEnv, store: &mut EvalStore, name: &str) -> EvalVal {
    eval(
        &[],
        &Term::indformer(env.globals[name], vec![]),
        &env.env,
        store,
    )
}

fn apply_many(
    env: &ken_elaborator::ElabEnv,
    store: &mut EvalStore,
    name: &str,
    values: impl IntoIterator<Item = EvalVal>,
) -> EvalVal {
    values
        .into_iter()
        .fold(eval_global(env, store, name), |f, value| {
            apply(f, value, &env.env, store)
        })
}

fn apply_constructor_many(
    env: &ken_elaborator::ElabEnv,
    store: &mut EvalStore,
    name: &str,
    values: impl IntoIterator<Item = EvalVal>,
) -> EvalVal {
    values.into_iter().fold(ctor(env, store, name), |f, value| {
        apply(f, value, &env.env, store)
    })
}

fn injected_release_failure(env: &ken_elaborator::ElabEnv, store: &mut EvalStore) -> EvalVal {
    let identity = {
        let constructor = eval(
            &[],
            &Term::constructor(env.prelude_env.private_resource_trace_identity_id, vec![]),
            &env.env,
            store,
        );
        let constructor = apply(constructor, EvalVal::Int(0), &env.env, store);
        apply(constructor, EvalVal::Int(7), &env.env, store)
    };
    let io = apply_constructor_many(env, store, "IOError.Other", [EvalVal::Int(5)]);
    let kind = eval(
        &[],
        &Term::constructor(env.prelude_env.fs_handle_id, vec![]),
        &env.env,
        store,
    );
    apply_constructor_many(
        env,
        store,
        "ResourceError.ReleaseFailed",
        [kind, identity, io],
    )
}

fn injected_release_result(env: &ken_elaborator::ElabEnv, store: &mut EvalStore) -> EvalVal {
    let error_type = type_value(env, store, "ResourceError");
    let unit_type = type_value(env, store, "Unit");
    let failure = injected_release_failure(env, store);
    apply_constructor_many(env, store, "Err", [error_type, unit_type, failure])
}

fn assert_injected_release_failure(env: &ken_elaborator::ElabEnv, value: &EvalVal) {
    let EvalVal::Ctor { id, args, .. } = value else {
        panic!("expected ReleaseFailed, got {value:?}");
    };
    assert_eq!(*id, env.globals["ResourceError.ReleaseFailed"]);
    assert!(matches!(
        &args[0],
        EvalVal::Ctor { id, .. } if *id == env.prelude_env.fs_handle_id
    ));
    assert!(matches!(
        &args[1],
        EvalVal::Ctor { id, args, .. }
            if *id == env.prelude_env.private_resource_trace_identity_id
                && args.as_ref() == &[EvalVal::Int(0), EvalVal::Int(7)]
    ));
    assert!(matches!(
        &args[2],
        EvalVal::Ctor { id, args, .. }
            if *id == env.globals["IOError.Other"] && args.as_ref() == &[EvalVal::Int(5)]
    ));
}

#[test]
fn public_bracket_success_and_early_release_settle_once() {
    let env = env();
    for body in ["px7f_escape_body", "px7f_early_release_body"] {
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        let tree = with_resource(&env, &mut store, "ResourceOpenMode.ResourceMetadata", body);
        let value = drive(&env, &mut store, tree);
        let bracket = result_payload(&env, &value);
        assert!(matches!(
            bracket,
            EvalVal::Ctor { id, .. } if *id == env.globals["ResourceBracketOk"]
        ));
    }
}

/// Opens a file to read under a grant with these rights, asks for its metadata,
/// and returns how the bracket ended.
fn metadata_of_a_file_opened_to_read(
    env: &ken_elaborator::ElabEnv,
    store: &mut EvalStore,
    rights: RightSet,
) -> EvalVal {
    let cap = PosixHost::new_at(repo_root())
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"", rights, SymlinkPolicy::NoFollow)
        .expect("the repository root opens");
    let tree = with_resource_under(
        env,
        store,
        cap,
        "ResourceOpenMode.ResourceRead",
        "px7f_metadata_body",
    );
    let value = drive(env, store, tree);
    result_payload(env, &value).clone()
}

/// The rights of the grant in both rows on metadata, but for the metadata right.
const READ_AND_ENUMERATE: RightSet = RightSet::READ.union(RightSet::ENUMERATE);

/// Promise class: durable invariant (spec 38 §1.3.1). MEASURED: both numbers of
/// the refusal when a file is opened to read under a grant without the metadata
/// right and is then asked for its metadata. CLAIMED: such a handle holds the
/// read right alone, and nothing else that the grant has. THE GAP: a file that
/// is open to write is not tried here.
#[test]
fn read_only_handle_metadata_surfaces_exact_right_not_held_masks() {
    let env = env();
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let bracket = metadata_of_a_file_opened_to_read(&env, &mut store, READ_AND_ENUMERATE);
    let EvalVal::Ctor { id, args, .. } = &bracket else {
        panic!("expected bracket constructor, got {bracket:?}");
    };
    assert_eq!(*id, env.globals["ResourceBracketBodyError"]);
    let EvalVal::Ctor {
        id: error_id,
        args: error_args,
        ..
    } = &args[2]
    else {
        panic!("expected ResourceError payload, got {:?}", args[2]);
    };
    assert_eq!(*error_id, env.globals["ResourceError.RightNotHeld"]);
    assert_eq!(error_args.as_ref(), &[EvalVal::Int(32), EvalVal::Int(1)]);
}

/// Promise class: durable invariant (spec 38 §1.3.1). MEASURED: the same open and
/// the same question end with an answer when the grant has the metadata right too,
/// and no other right more. CLAIMED: a handle keeps the metadata right of its
/// grant, and that right alone decides. THE GAP: the record itself is compared in
/// `ken-cli`'s `rt_fs_metadata_of_an_open_file`.
#[test]
fn read_only_handle_metadata_answers_when_the_grant_has_the_right() {
    let env = env();
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let rights = READ_AND_ENUMERATE.union(RightSet::METADATA);
    let bracket = metadata_of_a_file_opened_to_read(&env, &mut store, rights);
    assert!(
        matches!(
            &bracket,
            EvalVal::Ctor { id, .. } if *id == env.globals["ResourceBracketOk"]
        ),
        "{bracket:?}"
    );
}

#[test]
fn escaped_copy_is_legal_but_every_later_use_is_closed() {
    let env = env();
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let mut action = eval_global(&env, &mut store, "px7f_escape_then_use");
    let cap = PosixHost::new_at(repo_root()).mint_fs_cap(AUTH_FULL_ACCESS);
    action = apply(action, EvalVal::Cap(cap), &env.env, &mut store);
    action = apply(
        action,
        EvalVal::Bytes(b"conformance/fs/fixtures/three-lines.txt".to_vec()),
        &env.env,
        &mut store,
    );
    let result = drive(&env, &mut store, action);
    let EvalVal::Ctor { id, args, .. } = result else {
        panic!("expected Result constructor, got {result:?}");
    };
    assert_eq!(id, env.globals["Err"]);
    assert!(matches!(
        &args[2],
        EvalVal::Ctor { id, .. } if *id == env.globals["ResourceError.Closed"]
    ));
}

#[test]
/// Caller-control only: these exact injected results exercise the bracket's
/// checked settlement functions; they do not claim an observed OS failure.
fn caller_control_release_failure_preserves_success_and_body_error_ordering() {
    let env = env();

    let mut success_store = EvalStore::for_prelude(&env.prelude_env);
    let success_error_type = type_value(&env, &mut success_store, "ResourceError");
    let success_unit_type = type_value(&env, &mut success_store, "Unit");
    let success_unit = ctor(&env, &mut success_store, "MkUnit");
    let success_release = injected_release_result(&env, &mut success_store);
    let success = apply_many(
        &env,
        &mut success_store,
        "resource_settle_ok",
        [
            success_error_type,
            success_unit_type,
            success_unit,
            success_release,
        ],
    );
    let success_bracket = result_payload(&env, &success);
    let EvalVal::Ctor { id, args, .. } = success_bracket else {
        panic!("expected bracket constructor, got {success_bracket:?}");
    };
    assert_eq!(*id, env.globals["ResourceBracketReleaseError"]);
    assert_injected_release_failure(&env, &args[2]);

    let mut error_store = EvalStore::for_prelude(&env.prelude_env);
    let body_error = ctor(&env, &mut error_store, "ResourceError.MalformedResource");
    let error_type = type_value(&env, &mut error_store, "ResourceError");
    let error_unit_type = type_value(&env, &mut error_store, "Unit");
    let error_release = injected_release_result(&env, &mut error_store);
    let combined = apply_many(
        &env,
        &mut error_store,
        "resource_settle_err",
        [error_type, error_unit_type, body_error, error_release],
    );
    let combined_bracket = result_payload(&env, &combined);
    let EvalVal::Ctor { id, args, .. } = combined_bracket else {
        panic!("expected bracket constructor, got {combined_bracket:?}");
    };
    assert_eq!(*id, env.globals["ResourceBracketBodyAndReleaseError"]);
    assert!(matches!(
        &args[2],
        EvalVal::Ctor { id, .. } if *id == env.globals["ResourceError.MalformedResource"]
    ));
    assert_injected_release_failure(&env, &args[3]);
}
