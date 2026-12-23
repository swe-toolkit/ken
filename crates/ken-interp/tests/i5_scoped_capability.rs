//! I-5 confinement net. These are trusted-runtime discriminators, not claims
//! that the kernel proves path confinement.

use ken_elaborator::capabilities::{
    attenuate, discharge_attenuation, AttenuationWindow, Cap, RightSet, SymlinkPolicy,
    AUTH_FULL, AUTH_PARTIAL,
};
use ken_elaborator::prover::Verdict;
use ken_interp::{
    CapabilityDenied, CaptureHost, EvalVal, FsOpKind, HostHandler, Resolution, ResolveError,
    VirtualFsNode,
};
use ken_kernel::GlobalEnv;

struct FsEnv {
    elab: ken_elaborator::ElabEnv,
    read_bytes: ken_kernel::GlobalId,
    write_file: ken_kernel::GlobalId,
    append_file: ken_kernel::GlobalId,
    change_mode: ken_kernel::GlobalId,
    file_metadata: ken_kernel::GlobalId,
    afull: ken_kernel::GlobalId,
    create_or_truncate: ken_kernel::GlobalId,
    ok: ken_kernel::GlobalId,
    err: ken_kernel::GlobalId,
    console: ken_interp::ConsoleIds,
    fs: ken_interp::FSIds,
}

fn fs_env() -> FsEnv {
    let elab = ken_elaborator::ElabEnv::new().expect("prelude");
    let get = |name: &str| *elab.globals.get(name).unwrap_or_else(|| panic!("{name}"));
    let console = ken_interp::ConsoleIds::from_elab(&elab.prelude_env).expect("Console ABI");
    let fs = ken_interp::FSIds::from_elab(&elab.prelude_env).expect("FS ABI");
    FsEnv {
        read_bytes: get("read_bytes"),
        write_file: get("write_file"),
        append_file: get("append_file"),
        change_mode: get("change_mode"),
        file_metadata: get("file_metadata"),
        afull: get("AFull"),
        create_or_truncate: get("CreatePolicy.CreateOrTruncate"),
        ok: console.ok_id,
        err: console.err_id,
        console,
        fs,
        elab,
    }
}

enum DriverOp<'a> {
    Read,
    Write(&'a [u8]),
    Append(&'a [u8]),
    ChangeMode(i64),
    Metadata,
}

fn drive(
    env: &FsEnv,
    host: &mut impl HostHandler,
    cap: &Cap,
    path: &[u8],
    op: DriverOp<'_>,
) -> EvalVal {
    let mut store = ken_interp::EvalStore::for_prelude(&env.elab.prelude_env);
    let id = match op {
        DriverOp::Read => env.read_bytes,
        DriverOp::Write(_) => env.write_file,
        DriverOp::Append(_) => env.append_file,
        DriverOp::ChangeMode(_) => env.change_mode,
        DriverOp::Metadata => env.file_metadata,
    };
    let mut tree = ken_interp::eval(
        &[],
        &ken_kernel::Term::const_(id, vec![]),
        &env.elab.env,
        &mut store,
    );
    let auth = ken_interp::eval(
        &[],
        &ken_kernel::Term::Constructor {
            id: env.afull,
            level_args: vec![],
        },
        &env.elab.env,
        &mut store,
    );
    for argument in [
        auth,
        EvalVal::Cap(cap.clone()),
        EvalVal::Bytes(path.to_vec()),
    ] {
        tree = ken_interp::apply(tree, argument, &env.elab.env, &mut store);
    }
    if let DriverOp::Write(bytes) = op {
        let policy = ken_interp::eval(
            &[],
            &ken_kernel::Term::Constructor {
                id: env.create_or_truncate,
                level_args: vec![],
            },
            &env.elab.env,
            &mut store,
        );
        tree = ken_interp::apply(tree, policy, &env.elab.env, &mut store);
        tree = ken_interp::apply(
            tree,
            EvalVal::Bytes(bytes.to_vec()),
            &env.elab.env,
            &mut store,
        );
    } else if let DriverOp::Append(bytes) = op {
        let bytes = EvalVal::Bytes(bytes.to_vec());
        tree = ken_interp::apply(tree, bytes, &env.elab.env, &mut store);
    } else if let DriverOp::ChangeMode(mode) = op {
        tree = ken_interp::apply(tree, EvalVal::Int(mode), &env.elab.env, &mut store);
    }
    ken_interp::run_io(
        tree,
        host,
        &env.console,
        Some(&env.fs),
        None,
        None,
        &env.elab.env,
        &mut store,
    )
    .expect("total FS result")
}

fn assert_ok(env: &FsEnv, value: &EvalVal) {
    assert!(matches!(value, EvalVal::Ctor { id, .. } if *id == env.ok));
}

fn assert_err(env: &FsEnv, value: &EvalVal) {
    assert!(matches!(value, EvalVal::Ctor { id, .. } if *id == env.err));
}

#[test]
fn traversal_denies_while_sibling_accepts_through_real_dispatch() {
    let env = fs_env();
    let mut host = CaptureHost::new(Vec::new());
    host.insert_directory(b"dir1/sub".to_vec());
    host.insert_file(b"dir1/sub/ok".to_vec(), b"ok".to_vec());
    host.insert_file(b"dir1/secret".to_vec(), b"secret".to_vec());
    let cap = host
        .mint_scoped_fs_cap(AUTH_FULL, b"dir1/sub", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap();

    let denied = drive(&env, &mut host, &cap, b"../secret", DriverOp::Read);
    assert_err(&env, &denied);
    assert_eq!(host.fs_denials(), &[CapabilityDenied::ScopeEscape]);
    assert!(host.fs_trace().is_empty());
    let accepted = drive(&env, &mut host, &cap, b"ok", DriverOp::Read);
    assert_ok(&env, &accepted);
    assert_eq!(host.fs_trace().len(), 1);
}

#[test]
fn symlink_policy_pairs_reach_the_real_dispatch_and_resolver() {
    let env = fs_env();
    let mut host = CaptureHost::new(Vec::new());
    host.insert_directory(b"dir1/real".to_vec());
    host.insert_file(b"dir1/real/x".to_vec(), b"x".to_vec());
    host.insert_symlink(b"dir1/link".to_vec(), b"/etc".to_vec());
    host.insert_symlink(b"dir1/inside".to_vec(), b"real/x".to_vec());
    host.insert_symlink(b"dir1/loop".to_vec(), b"loop".to_vec());

    let no_follow = host
        .mint_scoped_fs_cap(AUTH_FULL, b"dir1", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap();
    let denied = drive(&env, &mut host, &no_follow, b"link/passwd", DriverOp::Read);
    assert_err(&env, &denied);
    assert_eq!(host.fs_denials(), &[CapabilityDenied::SymlinkDenied]);
    assert!(host.fs_trace().is_empty());
    assert_ok(&env, &drive(&env, &mut host, &no_follow, b"real/x", DriverOp::Read));

    let follow = host
        .mint_scoped_fs_cap(
            AUTH_FULL,
            b"dir1",
            RightSet::READ,
            SymlinkPolicy::FollowWithinScope,
        )
        .unwrap();
    let denied = drive(&env, &mut host, &follow, b"link/passwd", DriverOp::Read);
    assert_err(&env, &denied);
    assert_eq!(host.fs_denials().last(), Some(&CapabilityDenied::ScopeEscape));
    assert_ok(&env, &drive(&env, &mut host, &follow, b"inside", DriverOp::Read));
    let before = host.fs_trace().len();
    let denied = drive(&env, &mut host, &follow, b"loop", DriverOp::Read);
    assert_err(&env, &denied);
    assert_eq!(host.fs_denials().last(), Some(&CapabilityDenied::SymlinkDenied));
    assert_eq!(host.fs_trace().len(), before);
}

/// `file_metadata` of `path` through the real dispatch, as its kind and size
/// or its `IOError`.
fn describe(env: &FsEnv, host: &mut impl HostHandler, cap: &Cap, path: &[u8]) -> String {
    let EvalVal::Ctor { id, args, .. } = drive(env, host, cap, path, DriverOp::Metadata) else {
        panic!("file_metadata returns a Result");
    };
    let Some(EvalVal::Ctor { args: fields, .. }) = args.last() else {
        panic!("a Result carries one value");
    };
    let name = |value: Option<&EvalVal>, names: &[&str]| {
        let Some(EvalVal::Ctor { id, .. }) = value else {
            panic!("a named constructor: {value:?}");
        };
        names
            .iter()
            .find(|name| env.elab.globals.get(**name) == Some(id))
            .unwrap_or_else(|| panic!("an expected constructor: {value:?}"))
            .rsplit('.')
            .next()
            .unwrap()
            .to_string()
    };
    if id == env.err {
        return name(fields.last(), &["IOError.CapabilityDenied", "IOError.NotFound"]);
    }
    assert_eq!(id, env.ok);
    let size = match fields.first() {
        Some(EvalVal::Int(size)) => size.to_string(),
        Some(EvalVal::BigInt(size)) => size.to_string(),
        other => panic!("metadata starts with the size: {other:?}"),
    };
    let kinds = [
        "FileKind.KFile",
        "FileKind.KDirectory",
        "FileKind.KSymlink",
        "FileKind.KOther",
    ];
    format!("{} {size}", name(fields.get(1), &kinds))
}

/// Promise class: durable invariant (ADR 0017 §3b step 4).
///
/// MEASURED: through the real dispatch, `file_metadata` of the same tree on
/// `CaptureHost` and on `PosixHost`. Under `NoFollow` a final link is
/// reported as itself, with its own target text's length; under
/// `FollowWithinScope` the same link describes the file it names. CLAIMED:
/// the metadata open, which succeeds on a link, does not turn
/// `FollowWithinScope` into `NoFollow`, and the model agrees with the real
/// host. THE GAP: the native lane has no `FollowWithinScope` grant.
#[test]
fn metadata_reports_a_final_link_itself_or_follows_it_by_policy_on_both_hosts() {
    let env = fs_env();
    let mut capture = CaptureHost::new(Vec::new());
    capture.insert_directory(b"dir1/real".to_vec());
    capture.insert_file(b"dir1/real/x".to_vec(), b"seven77".to_vec());
    capture.insert_file(b"dir1/x".to_vec(), b"seven77".to_vec());
    capture.insert_file(b"o7".to_vec(), b"seven77".to_vec());
    let directory = std::env::temp_dir().join(format!(
        "ken-i5-metadata-link-policy-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join("dir1/real")).unwrap();
    for file in ["dir1/real/x", "dir1/x", "o7"] {
        std::fs::write(directory.join(file), b"seven77").unwrap();
    }
    for (link, target) in [
        ("dir1/inside", "real/x"),
        ("dir1/outside", "../o7"),
        ("dir1/dangling", "gone"),
        ("dir1/loop", "loop"),
        ("dir1/alias", "real"),
    ] {
        capture.insert_symlink(link.as_bytes().to_vec(), target.as_bytes().to_vec());
        std::os::unix::fs::symlink(target, directory.join(link)).unwrap();
    }
    let mut posix = ken_interp::PosixHost::new_at(&directory);

    for (policy, rows) in [
        (
            SymlinkPolicy::NoFollow,
            [
                ("x", "KFile 7"),
                ("inside", "KSymlink 6"),
                ("outside", "KSymlink 5"),
                ("dangling", "KSymlink 4"),
                ("loop", "KSymlink 4"),
                ("alias", "KSymlink 4"),
                ("alias/", "CapabilityDenied"),
                ("alias/.", "CapabilityDenied"),
                ("alias/x", "CapabilityDenied"),
            ],
        ),
        (
            SymlinkPolicy::FollowWithinScope,
            [
                ("x", "KFile 7"),
                ("inside", "KFile 7"),
                ("outside", "CapabilityDenied"),
                ("dangling", "NotFound"),
                ("loop", "CapabilityDenied"),
                ("alias", "KDirectory"),
                ("alias/", "KDirectory"),
                ("alias/.", "KDirectory"),
                ("alias/x", "KFile 7"),
            ],
        ),
    ] {
        let model = capture
            .mint_scoped_fs_cap(AUTH_FULL, b"dir1", RightSet::METADATA, policy)
            .unwrap();
        let real = posix
            .mint_scoped_fs_cap(AUTH_FULL, b"dir1", RightSet::METADATA, policy)
            .unwrap();
        for (path, expected) in rows {
            // A directory's size is the host's own, so only its kind is compared.
            let shown = |found: String| match found.strip_prefix("KDirectory ") {
                Some(_) => "KDirectory".to_string(),
                None => found,
            };
            let on_model = shown(describe(&env, &mut capture, &model, path.as_bytes()));
            let on_host = shown(describe(&env, &mut posix, &real, path.as_bytes()));
            assert_eq!(on_model, expected, "CaptureHost {policy:?} {path}");
            assert_eq!(on_host, expected, "PosixHost {policy:?} {path}");
        }
    }
    std::fs::remove_dir_all(directory).unwrap();
}

/// Promise class: durable invariant (ADR 0017 §3b step 4).
///
/// MEASURED: on `PosixHost` under `FollowWithinScope`, a link that ends at a
/// directory the resolver already holds: reading, replacing or appending to
/// it is `IsDirectory`, and changing its mode changes that directory. The
/// directory is unreadable for the write and the append, so opening it for
/// reading would give `PermissionDenied`. CLAIMED: the resolver refuses a
/// write there without opening the directory again. THE GAP: the other two
/// write policies resolve as this one does, but are not driven.
#[cfg(target_os = "linux")]
#[test]
fn a_followed_link_to_a_held_directory_reads_as_a_directory() {
    use std::os::unix::fs::PermissionsExt;
    let env = fs_env();
    let directory = std::env::temp_dir().join(format!(
        "ken-i5-held-directory-link-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join("dir1/real")).unwrap();
    std::os::unix::fs::symlink(".", directory.join("dir1/self")).unwrap();
    std::os::unix::fs::symlink("..", directory.join("dir1/real/up")).unwrap();
    let mut posix = ken_interp::PosixHost::new_at(&directory);
    let cap = posix
        .mint_scoped_fs_cap(
            AUTH_FULL,
            b"dir1",
            RightSet::ALL,
            SymlinkPolicy::FollowWithinScope,
        )
        .unwrap();
    let allow = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(directory.join("dir1"), mode).unwrap();
    };
    for path in [b"self".as_slice(), b"real/up"] {
        for (mode, operation) in [
            (0o755, DriverOp::Read),
            (0o311, DriverOp::Write(b"new")),
            (0o311, DriverOp::Append(b"new")),
        ] {
            allow(mode);
            let answer = drive(&env, &mut posix, &cap, path, operation);
            assert_err(&env, &answer);
            let EvalVal::Ctor { args, .. } = &answer else {
                unreachable!("assert_err saw a constructor");
            };
            let Some(EvalVal::Ctor { args: fields, .. }) = args.last() else {
                panic!("an Err carries a FileError");
            };
            assert!(
                matches!(fields.last(), Some(EvalVal::Ctor { id, .. })
                    if env.elab.globals.get("IOError.IsDirectory") == Some(id)),
                "{fields:?}"
            );
        }
        let mode = || {
            let found = std::fs::metadata(directory.join("dir1")).unwrap();
            found.permissions().mode() & 0o7777
        };
        allow(0o755);
        assert_ok(
            &env,
            &drive(&env, &mut posix, &cap, path, DriverOp::ChangeMode(0o700)),
        );
        assert_eq!(mode(), 0o700);
    }
    std::fs::remove_dir_all(directory).unwrap();
}

/// Promise class: durable invariant (ADR 0017 §3b step 4).
///
/// MEASURED: on `PosixHost` under `FollowWithinScope`, a write through a link
/// to a file replaces that file, one through a dangling link creates the
/// target, and both links remain. CLAIMED: the write acts on the entry the
/// walk ends at, never on the link. THE GAP: the native lane has no
/// `FollowWithinScope` grant.
#[cfg(target_os = "linux")]
#[test]
fn a_write_through_a_followed_link_acts_on_its_target() {
    let env = fs_env();
    let directory =
        std::env::temp_dir().join(format!("ken-i5-followed-write-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join("dir1/real")).unwrap();
    std::fs::write(directory.join("dir1/real/x"), b"before").unwrap();
    for (target, link) in [("real/x", "link"), ("real/created", "dangling")] {
        std::os::unix::fs::symlink(target, directory.join("dir1").join(link)).unwrap();
    }
    let mut posix = ken_interp::PosixHost::new_at(&directory);
    let cap = posix
        .mint_scoped_fs_cap(
            AUTH_FULL,
            b"dir1",
            RightSet::ALL,
            SymlinkPolicy::FollowWithinScope,
        )
        .unwrap();
    for (link, target) in [("link", "real/x"), ("dangling", "real/created")] {
        let write = DriverOp::Write(b"new");
        let answer = drive(&env, &mut posix, &cap, link.as_bytes(), write);
        assert_ok(&env, &answer);
        let dir1 = directory.join("dir1");
        assert_eq!(std::fs::read(dir1.join(target)).unwrap(), b"new");
        assert!(dir1.join(link).symlink_metadata().unwrap().is_symlink());
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn absolute_and_right_pairs_have_exact_pre_operation_denials() {
    let env = fs_env();
    let mut host = CaptureHost::new(Vec::new());
    host.insert_directory(b"dir1".to_vec());
    host.insert_file(b"dir1/x".to_vec(), b"x".to_vec());
    let cap = host
        .mint_scoped_fs_cap(AUTH_FULL, b"dir1", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap();

    let denied = drive(&env, &mut host, &cap, b"/dir1/x", DriverOp::Read);
    assert_err(&env, &denied);
    assert_eq!(host.fs_denials(), &[CapabilityDenied::ScopeEscape]);
    assert!(host.fs_trace().is_empty());
    assert_ok(&env, &drive(&env, &mut host, &cap, b"x", DriverOp::Read));
    let before = host.fs_trace().len();
    let denied = drive(&env, &mut host, &cap, b"x", DriverOp::Write(b"denied"));
    assert_err(&env, &denied);
    assert!(matches!(
        host.fs_denials().last(),
        Some(CapabilityDenied::RightNotHeld { op: FsOpKind::Write, .. })
    ));
    assert_eq!(host.fs_trace().len(), before);
}

#[test]
fn coarse_authority_is_a_named_real_dispatch_backstop() {
    let env = fs_env();
    let mut host = CaptureHost::new(Vec::new());
    host.insert_directory(b"dir1".to_vec());
    host.insert_file(b"dir1/x".to_vec(), b"x".to_vec());
    let cap = host
        .mint_scoped_fs_cap(
            AUTH_PARTIAL,
            b"dir1",
            RightSet::WRITE.union(RightSet::CREATE),
            SymlinkPolicy::NoFollow,
        )
        .unwrap();
    let denied = drive(&env, &mut host, &cap, b"x", DriverOp::Write(b"denied"));
    assert_err(&env, &denied);
    assert_eq!(host.fs_denials(), &[CapabilityDenied::AuthorityInsufficient]);
    assert!(host.fs_trace().is_empty());
}

#[test]
fn resolved_virtual_handle_stays_pinned_across_parent_replacement() {
    let env = fs_env();
    let mut host = CaptureHost::new(Vec::new());
    host.insert_directory(b"dir1/sub".to_vec());
    host.insert_file(b"dir1/sub/file".to_vec(), b"old".to_vec());
    let cap = host
        .mint_scoped_fs_cap(AUTH_FULL, b"dir1", RightSet::ALL, SymlinkPolicy::NoFollow)
        .unwrap();
    host.replace_subtree_after_next_resolve(
        b"dir1/sub".to_vec(),
        b"dir1/other".to_vec(),
        b"dir1/sub/file".to_vec(),
        b"replacement".to_vec(),
    );
    assert_ok(
        &env,
        &drive(&env, &mut host, &cap, b"sub/file", DriverOp::Write(b"pinned")),
    );
    assert_eq!(host.fs_resolve_count(), 1, "operation must not re-resolve");
    let nodes = host.fs_nodes();
    assert_eq!(
        nodes.get(b"dir1/other/file".as_slice()),
        Some(&VirtualFsNode::File(b"pinned".to_vec()))
    );
    assert_eq!(
        nodes.get(b"dir1/sub/file".as_slice()),
        Some(&VirtualFsNode::File(b"replacement".to_vec()))
    );

    let mut control = CaptureHost::new(Vec::new());
    control.insert_directory(b"dir1/sub".to_vec());
    control.insert_file(b"dir1/sub/file".to_vec(), b"old".to_vec());
    let control_cap = control
        .mint_scoped_fs_cap(AUTH_FULL, b"dir1", RightSet::ALL, SymlinkPolicy::NoFollow)
        .unwrap();
    assert_ok(
        &env,
        &drive(
            &env,
            &mut control,
            &control_cap,
            b"sub/file",
            DriverOp::Write(b"pinned"),
        ),
    );
    assert_eq!(control.fs_resolve_count(), 1);
}

#[test]
fn product_attenuation_narrows_and_deviant_widenings_are_unknown() {
    let mut host = CaptureHost::new(Vec::new());
    host.insert_directory(b"dir1/sub".to_vec());
    host.insert_directory(b"dir2".to_vec());
    let parent = host
        .mint_scoped_fs_cap(
            AUTH_FULL,
            b"dir1",
            RightSet::ALL,
            SymlinkPolicy::FollowWithinScope,
        )
        .unwrap();
    let child_scope = host
        .mint_scoped_fs_cap(AUTH_FULL, b"dir1/sub", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap()
        .scope()
        .clone();
    let (child, obligation) = attenuate(
        &parent,
        AttenuationWindow {
            authority: AUTH_FULL,
            rights: RightSet::READ,
            scope: Some(child_scope),
            symlink: SymlinkPolicy::NoFollow,
        },
    );
    assert_eq!(child.scope().rights, RightSet::READ);
    assert!(obligation.is_satisfied());
    assert!(matches!(
        ken_host::check_fs_capability(
            &child,
            ken_host::FsCapabilityOperation::ChangeMode,
            AUTH_FULL,
        ),
        Err(ken_host::CapabilityDenied::RightNotHeld {
            op: ken_host::FsCapabilityOperation::ChangeMode,
            ..
        })
    ));
    let mut env = GlobalEnv::new();
    assert!(matches!(
        discharge_attenuation(&mut env, &mut ken_elaborator::ObligationHoles::default(), &obligation, "i5_narrow").verdict,
        Verdict::Proved { .. }
    ));

    let mut widened = obligation.clone();
    widened.child_rights = RightSet::READ.union(RightSet::WRITE);
    let mut env = GlobalEnv::new();
    assert!(matches!(
        discharge_attenuation(&mut env, &mut ken_elaborator::ObligationHoles::default(), &widened, "i5_right_widen").verdict,
        Verdict::Unknown { .. }
    ));

    let outside = host
        .mint_scoped_fs_cap(AUTH_FULL, b"dir2", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap()
        .scope()
        .clone();
    let (_, disjoint) = attenuate(
        &parent,
        AttenuationWindow {
            authority: AUTH_FULL,
            rights: RightSet::READ,
            scope: Some(outside.clone()),
            symlink: SymlinkPolicy::NoFollow,
        },
    );
    assert!(disjoint.bound_scope.empty);
    let mut escaped = disjoint.clone();
    escaped.child_scope = outside;
    let mut env = GlobalEnv::new();
    assert!(matches!(
        discharge_attenuation(&mut env, &mut ken_elaborator::ObligationHoles::default(), &escaped, "i5_scope_widen").verdict,
        Verdict::Unknown { .. }
    ));
}

#[test]
fn change_mode_is_distinct_handle_bound_and_validated_before_dispatch() {
    let env = fs_env();
    let mut host = CaptureHost::new(Vec::new());
    host.insert_directory(b"dir1/sub".to_vec());
    host.insert_file(b"dir1/sub/file".to_vec(), b"old".to_vec());

    let write_only = host
        .mint_scoped_fs_cap(
            AUTH_FULL,
            b"dir1",
            RightSet::WRITE.union(RightSet::CREATE),
            SymlinkPolicy::NoFollow,
        )
        .unwrap();
    let denied = drive(
        &env,
        &mut host,
        &write_only,
        b"sub/file",
        DriverOp::ChangeMode(0o640),
    );
    assert_err(&env, &denied);
    assert!(matches!(
        host.fs_denials().last(),
        Some(CapabilityDenied::RightNotHeld {
            op: FsOpKind::ChangeMode,
            ..
        })
    ));
    assert!(host.fs_trace().is_empty());

    let change_only = host
        .mint_scoped_fs_cap(
            AUTH_FULL,
            b"dir1",
            RightSet::CHANGE_MODE,
            SymlinkPolicy::NoFollow,
        )
        .unwrap();
    let resolves_before = host.fs_resolve_count();
    let invalid = drive(
        &env,
        &mut host,
        &change_only,
        b"sub/file",
        DriverOp::ChangeMode(0o10000),
    );
    assert_err(&env, &invalid);
    assert_eq!(host.fs_resolve_count(), resolves_before);
    assert!(host.fs_trace().is_empty());

    host.replace_subtree_after_next_resolve(
        b"dir1/sub".to_vec(),
        b"dir1/other".to_vec(),
        b"dir1/sub/file".to_vec(),
        b"replacement".to_vec(),
    );
    assert_ok(
        &env,
        &drive(
            &env,
            &mut host,
            &change_only,
            b"sub/file",
            DriverOp::ChangeMode(0o600),
        ),
    );
    assert_eq!(host.fs_mode(b"dir1/other/file"), Some(0o600));
    assert_eq!(host.fs_mode(b"dir1/sub/file"), Some(0o644));
    assert!(matches!(
        host.fs_trace().last(),
        Some(ken_interp::FsTrace::ChangeMode { path, mode })
            if path == b"dir1/other/file" && *mode == 0o600
    ));
}

#[cfg(unix)]
#[test]
fn posix_resolution_is_descriptor_relative_and_nofollow() {
    use ken_interp::fs_target_components;
    use std::os::unix::fs::symlink;
    use std::time::{SystemTime, UNIX_EPOCH};

    let root = std::env::temp_dir().join(format!(
        "ken-i5-openat-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir_all(root.join("dir1")).unwrap();
    std::fs::write(root.join("dir1/x"), b"x").unwrap();
    symlink("/etc", root.join("dir1/escape")).unwrap();

    let mut host = ken_interp::PosixHost::new_at(&root);
    let cap = host
        .mint_scoped_fs_cap(AUTH_FULL, b"dir1", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap();
    let denied = host.fs_resolve(
        &cap.scope().root,
        &fs_target_components(b"escape/passwd").unwrap(),
        FsOpKind::Read,
        SymlinkPolicy::NoFollow,
    );
    assert!(matches!(
        denied,
        Err(ResolveError::Denied(CapabilityDenied::SymlinkDenied))
    ));
    let accepted = host
        .fs_resolve(
            &cap.scope().root,
            &fs_target_components(b"x").unwrap(),
            FsOpKind::Read,
            SymlinkPolicy::NoFollow,
        )
        .unwrap();
    let Resolution::Existing(handle) = accepted else { panic!("existing descriptor") };
    assert_eq!(host.fs_read_at(&handle).unwrap(), b"x");
    std::fs::remove_dir_all(root).unwrap();
}
