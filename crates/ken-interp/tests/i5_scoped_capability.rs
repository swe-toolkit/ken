//! I-5 confinement net. These are trusted-runtime discriminators, not claims
//! that the kernel proves path confinement.

use ken_elaborator::capabilities::{
    attenuate, discharge_attenuation, AttenuationWindow, Cap, RightSet, SymlinkPolicy,
    AUTH_FULL_ACCESS, AUTH_READ_ONLY,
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
    change_entry_mode: ken_kernel::GlobalId,
    set_times: ken_kernel::GlobalId,
    set_entry_times: ken_kernel::GlobalId,
    change_owner: ken_kernel::GlobalId,
    change_entry_owner: ken_kernel::GlobalId,
    file_time_now: ken_kernel::GlobalId,
    file_metadata: ken_kernel::GlobalId,
    read_link: ken_kernel::GlobalId,
    remove_file: ken_kernel::GlobalId,
    rename_file: ken_kernel::GlobalId,
    create_symbolic_link: ken_kernel::GlobalId,
    create_hard_link: ken_kernel::GlobalId,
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
        change_entry_mode: get("change_entry_mode"),
        set_times: get("set_times"),
        set_entry_times: get("set_entry_times"),
        change_owner: get("change_owner"),
        change_entry_owner: get("change_entry_owner"),
        file_time_now: get("FileTime.Now"),
        file_metadata: get("file_metadata"),
        read_link: get("read_link"),
        remove_file: get("remove_file"),
        rename_file: get("rename_file"),
        create_symbolic_link: get("create_symbolic_link"),
        create_hard_link: get("create_hard_link"),
        afull: get("FullAccess"),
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
    ChangeEntryMode(i64),
    /// Both times to now.
    SetTimes,
    SetEntryTimes,
    /// The owner left and the group 7.
    ChangeOwner,
    ChangeEntryOwner,
    Metadata,
    ReadLink,
    RemoveFile,
    /// The operand of `drive` is the first, and this is the second.
    Rename(&'a [u8]),
    SymbolicLink(&'a [u8]),
    HardLink(&'a [u8]),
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
        DriverOp::ChangeEntryMode(_) => env.change_entry_mode,
        DriverOp::SetTimes => env.set_times,
        DriverOp::SetEntryTimes => env.set_entry_times,
        DriverOp::ChangeOwner => env.change_owner,
        DriverOp::ChangeEntryOwner => env.change_entry_owner,
        DriverOp::Metadata => env.file_metadata,
        DriverOp::ReadLink => env.read_link,
        DriverOp::RemoveFile => env.remove_file,
        DriverOp::Rename(_) => env.rename_file,
        DriverOp::SymbolicLink(_) => env.create_symbolic_link,
        DriverOp::HardLink(_) => env.create_hard_link,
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
    } else if let DriverOp::Append(bytes)
    | DriverOp::Rename(bytes)
    | DriverOp::SymbolicLink(bytes)
    | DriverOp::HardLink(bytes) = op
    {
        let bytes = EvalVal::Bytes(bytes.to_vec());
        tree = ken_interp::apply(tree, bytes, &env.elab.env, &mut store);
    } else if let DriverOp::ChangeMode(mode) | DriverOp::ChangeEntryMode(mode) = op {
        tree = ken_interp::apply(tree, EvalVal::Int(mode), &env.elab.env, &mut store);
    } else if let DriverOp::SetTimes | DriverOp::SetEntryTimes = op {
        let now = ken_kernel::Term::constructor(env.file_time_now, vec![]);
        for _ in 0..2 {
            let now = ken_interp::eval(&[], &now, &env.elab.env, &mut store);
            tree = ken_interp::apply(tree, now, &env.elab.env, &mut store);
        }
    } else if let DriverOp::ChangeOwner | DriverOp::ChangeEntryOwner = op {
        // An `Option` carries its type argument, which nothing reads.
        let option = |id, value: Option<EvalVal>| EvalVal::Ctor {
            id,
            args: std::iter::once(EvalVal::Unknown)
                .chain(value)
                .collect::<Vec<_>>()
                .into(),
        };
        for number in [
            option(env.fs.none_id, None),
            option(env.fs.some_id, Some(EvalVal::Int(7))),
        ] {
            tree = ken_interp::apply(tree, number, &env.elab.env, &mut store);
        }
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
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1/sub", RightSet::READ, SymlinkPolicy::NoFollow)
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
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap();
    let denied = drive(&env, &mut host, &no_follow, b"link/passwd", DriverOp::Read);
    assert_err(&env, &denied);
    assert_eq!(host.fs_denials(), &[CapabilityDenied::SymlinkDenied]);
    assert!(host.fs_trace().is_empty());
    assert_ok(&env, &drive(&env, &mut host, &no_follow, b"real/x", DriverOp::Read));

    let follow = host
        .mint_scoped_fs_cap(
            AUTH_FULL_ACCESS,
            b"dir1",
            RightSet::READ,
            SymlinkPolicy::FollowWithinScope,
        )
        .unwrap();
    let denied = drive(&env, &mut host, &follow, b"link/passwd", DriverOp::Read);
    assert_err(&env, &denied);
    assert_eq!(host.fs_denials().last(), Some(&CapabilityDenied::ScopeEscape));
    assert_ok(&env, &drive(&env, &mut host, &follow, b"inside", DriverOp::Read));
    // The program may follow, so a loop is the host's `ELOOP`, not a denial.
    let (before, denials) = (host.fs_trace().len(), host.fs_denials().len());
    assert_eq!(read_answer(&env, &mut host, &follow, b"loop"), "Other 40");
    assert_eq!(host.fs_denials().len(), denials);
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
/// `CaptureHost` and on `PosixHost`. CLAIMED: under either policy a final
/// link is reported as itself, with its own target text's length; the policy
/// decides an earlier link and one the path ends in `/` or `/.` after; and the
/// model agrees with the real host. THE GAP: `rt_fs_follow_within_scope`
/// covers the native lane.
#[test]
fn metadata_reports_a_final_link_itself_under_either_policy_on_both_hosts() {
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
                ("inside", "KSymlink 6"),
                ("outside", "KSymlink 5"),
                ("dangling", "KSymlink 4"),
                ("loop", "KSymlink 4"),
                ("alias", "KSymlink 4"),
                ("alias/", "KDirectory"),
                ("alias/.", "KDirectory"),
                ("alias/x", "KFile 7"),
            ],
        ),
    ] {
        let model = capture
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::METADATA, policy)
            .unwrap();
        let real = posix
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::METADATA, policy)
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
/// MEASURED: on `PosixHost` under `FollowWithinScope`, a read, a write, an
/// append and a mode change through links that end at a directory the resolver
/// already holds. That directory is unreadable for the write and the append,
/// so opening it for reading would give `PermissionDenied`. CLAIMED: reading
/// one is `IsDirectory`; the resolver refuses a write or an append without
/// opening it again, as `IsDirectory` below the root and as `InvalidInput` at
/// the root; and a mode change reaches it in both places. THE GAP: the other two
/// write policies resolve as this one does, but are not driven;
/// `rt_fs_follow_within_scope` covers the native lane.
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
    std::fs::create_dir_all(directory.join("dir1/real/deep")).unwrap();
    for (text, link) in [(".", "self"), ("..", "real/up"), ("..", "real/deep/up")] {
        std::os::unix::fs::symlink(text, directory.join("dir1").join(link)).unwrap();
    }
    let mut posix = ken_interp::PosixHost::new_at(&directory);
    let cap = posix
        .mint_scoped_fs_cap(
            AUTH_FULL_ACCESS,
            b"dir1",
            RightSet::ALL,
            SymlinkPolicy::FollowWithinScope,
        )
        .unwrap();
    for (path, held, refusal) in [
        ("self", "dir1", "InvalidInput"),
        ("real/up", "dir1", "InvalidInput"),
        ("real/deep/up", "dir1/real", "IsDirectory"),
    ] {
        let held = directory.join(held);
        let allow = |mode| {
            std::fs::set_permissions(&held, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        for (mode, operation, expected) in [
            (0o755, DriverOp::Read, "IsDirectory"),
            (0o311, DriverOp::Write(b"new"), refusal),
            (0o311, DriverOp::Append(b"new"), refusal),
        ] {
            allow(mode);
            let answer = drive(&env, &mut posix, &cap, path.as_bytes(), operation);
            assert_eq!(error_name(&env, &answer), expected, "{path} at {mode:o}");
        }
        allow(0o755);
        let change = DriverOp::ChangeMode(0o700);
        let answer = drive(&env, &mut posix, &cap, path.as_bytes(), change);
        assert_ok(&env, &answer);
        let mode = std::fs::metadata(&held).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o700, "{path}");
    }
    std::fs::remove_dir_all(directory).unwrap();
}

/// The `IOError` of an `Err (MkFileError _ _ cause)`, by name.
fn error_name(env: &FsEnv, value: &EvalVal) -> String {
    assert_err(env, value);
    let EvalVal::Ctor { args, .. } = value else {
        unreachable!("assert_err saw a constructor");
    };
    let Some(EvalVal::Ctor { args: fields, .. }) = args.last() else {
        panic!("an Err carries a FileError");
    };
    let Some(EvalVal::Ctor { id, args, .. }) = fields.last() else {
        panic!("a FileError carries an IOError: {fields:?}");
    };
    let name = [
        "CapabilityDenied",
        "InvalidInput",
        "NotFound",
        "NotDirectory",
        "IsDirectory",
        "Other",
    ]
    .into_iter()
    .find(|name| env.elab.globals.get(&format!("IOError.{name}")) == Some(id))
    .unwrap_or_else(|| panic!("an expected IOError: {fields:?}"));
    match args.last() {
        Some(EvalVal::Int(code)) => format!("{name} {code}"),
        Some(EvalVal::BigInt(code)) => format!("{name} {code}"),
        _ => name.to_string(),
    }
}

/// A read's bytes, or its `IOError` by name.
fn read_answer(env: &FsEnv, host: &mut impl HostHandler, cap: &Cap, path: &[u8]) -> String {
    let value = drive(env, host, cap, path, DriverOp::Read);
    match &value {
        EvalVal::Ctor { id, args, .. } if *id == env.ok => match args.last() {
            Some(EvalVal::Bytes(bytes)) => format!("read {}", String::from_utf8_lossy(bytes)),
            other => panic!("read_bytes answers with bytes: {other:?}"),
        },
        _ => error_name(env, &value),
    }
}

/// What the kernel answers when it reads `path` itself, in the same words.
#[cfg(target_os = "linux")]
fn kernel_answer(path: &std::path::Path) -> String {
    match std::fs::read(path) {
        Ok(bytes) => format!("read {}", String::from_utf8_lossy(&bytes)),
        Err(error) => match error.kind() {
            std::io::ErrorKind::NotFound => "NotFound".to_string(),
            std::io::ErrorKind::NotADirectory => "NotDirectory".to_string(),
            std::io::ErrorKind::IsADirectory => "IsDirectory".to_string(),
            _ => format!("Other {}", error.raw_os_error().unwrap()),
        },
    }
}

/// Promise class: durable invariant (ADR 0017 §4 step 4).
///
/// MEASURED: a read through each link under `FollowWithinScope`, on
/// `CaptureHost` and on `PosixHost`, beside the kernel's own read of the same
/// path. CLAIMED: a link's text means what it means to the kernel: `..`
/// applies where it stands, a trailing `/` asks for a directory, and 40 links
/// resolve while 41 do not. The kernel is the oracle because the two hosts
/// share one walk. THE GAP: links that leave the scope, which the kernel
/// would follow, are refused and have their own rows.
#[cfg(target_os = "linux")]
#[test]
fn a_link_in_scope_answers_as_the_kernel_does() {
    let env = fs_env();
    let directory =
        std::env::temp_dir().join(format!("ken-i5-kernel-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let root = directory.join("dir1");
    let mut capture = CaptureHost::new(Vec::new());
    for name in ["d/sub", "sub"] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        capture.insert_directory(format!("dir1/{name}").into_bytes());
    }
    // `sub/g` is the wrong file that an early `..` would reach.
    for (name, text) in [("f", "f"), ("d/g", "inner"), ("sub/g", "wrong")] {
        std::fs::write(root.join(name), text).unwrap();
        capture.insert_file(format!("dir1/{name}").into_bytes(), text);
    }
    let mut links: Vec<(String, String)> = [
        ("d/up", "sub/../g"),
        ("d/back", "sub/../../f"),
        ("d/top", "../f"),
        ("lslash", "f/"),
        ("ldot", "f/."),
        ("through-file", "f/../f"),
        ("through-gone", "gone/../f"),
        ("dangling", "gone"),
        ("loop", "loop"),
        ("dirlink", "d"),
        ("dirslash", "d/"),
        ("here", "."),
        ("d/parent", ".."),
        ("chain1", "f"),
    ]
    .map(|(link, text)| (link.to_string(), text.to_string()))
    .to_vec();
    links.extend((2..=41).map(|n| (format!("chain{n}"), format!("chain{}", n - 1))));
    for (link, text) in &links {
        std::os::unix::fs::symlink(text, root.join(link)).unwrap();
        capture.insert_symlink(format!("dir1/{link}"), text.as_str());
    }
    let mut posix = ken_interp::PosixHost::new_at(&directory);
    let policy = SymlinkPolicy::FollowWithinScope;
    let model = capture
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::READ, policy)
        .unwrap();
    let real = posix
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::READ, policy)
        .unwrap();
    let mut wrong = Vec::new();
    for path in [
        "d/up", "d/back", "d/top", "lslash", "ldot", "through-file", "through-gone", "dangling",
        "loop", "dirlink", "dirlink/", "dirlink/g", "dirlink/up", "dirlink/back", "dirslash/g",
        "here", "here/f", "d/parent", "d/parent/f", "chain1/", "chain40", "chain41",
    ] {
        let expected = kernel_answer(&root.join(path));
        for (host, found) in [
            ("CaptureHost", read_answer(&env, &mut capture, &model, path.as_bytes())),
            ("PosixHost", read_answer(&env, &mut posix, &real, path.as_bytes())),
        ] {
            if found != expected {
                wrong.push(format!("{host} {path}: {found}, not {expected}"));
            }
        }
    }
    assert_eq!(kernel_answer(&root.join("d/up")), "read inner");
    assert_eq!(kernel_answer(&root.join("chain40")), "read f");
    assert!(kernel_answer(&root.join("chain41")).starts_with("Other"));
    std::fs::remove_dir_all(directory).unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Promise class: durable invariant (ADR 0017 §3b step 4).
///
/// MEASURED: on `PosixHost` under `FollowWithinScope`, a write through a link
/// to a file replaces that file, one through a dangling link creates the
/// target, and both links remain. CLAIMED: the write acts on the entry the
/// walk ends at, never on the link. THE GAP: `rt_fs_follow_within_scope`
/// covers the native lane.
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
            AUTH_FULL_ACCESS,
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
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::READ, SymlinkPolicy::NoFollow)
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
            AUTH_READ_ONLY,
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
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::ALL, SymlinkPolicy::NoFollow)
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
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::ALL, SymlinkPolicy::NoFollow)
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
            AUTH_FULL_ACCESS,
            b"dir1",
            RightSet::ALL,
            SymlinkPolicy::FollowWithinScope,
        )
        .unwrap();
    let child_scope = host
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1/sub", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap()
        .scope()
        .clone();
    let (child, obligation) = attenuate(
        &parent,
        AttenuationWindow {
            authority: AUTH_FULL_ACCESS,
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
            AUTH_FULL_ACCESS,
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
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir2", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap()
        .scope()
        .clone();
    let (_, disjoint) = attenuate(
        &parent,
        AttenuationWindow {
            authority: AUTH_FULL_ACCESS,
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

/// Promise class: durable invariant (spec 38 §1.12.1).
///
/// MEASURED: how the child of an attenuation reads names, for a parent and a window
/// with each reading, at the parent's own root and below it; and the obligation's
/// verdict on a child that has the wider reading. CLAIMED: a child has the names of
/// the whole system only if the parent has them and the root is the parent's own.
/// THE GAP: no Ken program attenuates.
#[test]
fn an_attenuation_never_gains_the_names_of_the_whole_system() {
    use ken_host::{FsHandle, FsIdentity, FsNames, FsScope};
    let whole = || FsNames::WholeSystem { start: Ok(FsHandle::Virtual(7)) };
    let scope = |lineage: &[u64], names: FsNames| FsScope {
        rights: RightSet::ALL,
        root: FsHandle::Virtual(*lineage.last().unwrap()),
        names,
        lineage: lineage.iter().map(|node| FsIdentity::Virtual(*node)).collect(),
        symlink: SymlinkPolicy::NoFollow,
        empty: false,
    };
    for (parent, lineage, names, has_whole) in [
        (whole(), &[1][..], Some(whole()), true),
        (whole(), &[1], None, true),
        (whole(), &[1], Some(FsNames::FromRoot), false),
        (whole(), &[1, 2], Some(FsNames::FromRoot), false),
        (whole(), &[1, 2], Some(whole()), false),
        (FsNames::FromRoot, &[1], Some(whole()), false),
    ] {
        let what = format!("{parent:?} {lineage:?} {names:?}");
        let parent = ken_host::Cap::mint_scoped(AUTH_FULL_ACCESS, "FS", scope(&[1], parent));
        let (child, obligation) = attenuate(
            &parent,
            AttenuationWindow {
                authority: AUTH_FULL_ACCESS,
                rights: RightSet::ALL,
                scope: names.map(|names| scope(lineage, names)),
                symlink: SymlinkPolicy::NoFollow,
            },
        );
        assert!(obligation.is_satisfied(), "{what}");
        // An empty scope opens nothing, whatever it says of names.
        let usable = !child.scope().empty;
        assert_eq!(usable && child.scope().names != FsNames::FromRoot, has_whole, "{what}");
        if usable {
            let mut widened = obligation.clone();
            widened.child_scope.names = whole();
            assert_eq!(widened.is_satisfied(), has_whole, "{what}, widened");
        }
    }
}

#[test]
fn change_mode_is_distinct_handle_bound_and_validated_before_dispatch() {
    let env = fs_env();
    let mut host = CaptureHost::new(Vec::new());
    host.insert_directory(b"dir1/sub".to_vec());
    host.insert_file(b"dir1/sub/file".to_vec(), b"old".to_vec());

    let write_only = host
        .mint_scoped_fs_cap(
            AUTH_FULL_ACCESS,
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
            AUTH_FULL_ACCESS,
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

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: on the in-memory host and under both policies, the answer of
/// `change_entry_mode` for a file and a link to it, the file's mode and the number of
/// changes that reached the host; and the root's mode after it and `change_mode`.
/// CLAIMED: this host refuses a link and takes the root as the real one does. THE GAP:
/// the real hosts have their rows in `rt_fs_change_mode_of_the_entry`.
#[test]
fn a_mode_change_of_the_entry_and_of_the_root_in_the_model() {
    let env = fs_env();
    for policy in [SymlinkPolicy::NoFollow, SymlinkPolicy::FollowWithinScope] {
        let mut host = CaptureHost::new(Vec::new());
        host.insert_file(b"dir/file".to_vec(), b"old".to_vec());
        host.insert_symlink(b"dir/link".to_vec(), b"file".to_vec());
        let cap = host
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir", RightSet::CHANGE_MODE, policy)
            .unwrap();
        let change = DriverOp::ChangeEntryMode(0o600);
        let refused = drive(&env, &mut host, &cap, b"link", change);
        assert_err(&env, &refused);
        let EvalVal::Ctor { args, .. } = &refused else {
            panic!("a result: {refused:?}")
        };
        let Some(EvalVal::Ctor { args: error, .. }) = args.last() else {
            panic!("a file error: {refused:?}")
        };
        assert!(
            matches!(error.last(), Some(EvalVal::Ctor { id, .. })
                if *id == env.console.unsupported_id),
            "{policy:?}: {refused:?}"
        );
        assert_eq!(host.fs_mode(b"dir/file"), Some(0o644), "{policy:?}");
        assert!(host.fs_trace().is_empty(), "{policy:?}");
        let change = DriverOp::ChangeEntryMode(0o600);
        assert_ok(&env, &drive(&env, &mut host, &cap, b"file", change));
        assert_eq!(host.fs_mode(b"dir/file"), Some(0o600), "{policy:?}");
        for (change, mode) in [
            (DriverOp::ChangeMode(0o711), 0o711),
            (DriverOp::ChangeEntryMode(0o700), 0o700),
        ] {
            assert_ok(&env, &drive(&env, &mut host, &cap, b".", change));
            assert_eq!(host.fs_mode(b"dir"), Some(mode), "{policy:?}");
        }
    }
}

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: on the in-memory host and under both policies, with the write right alone,
/// what reaches the host when `set_times` and `set_entry_times` name a link, a file and
/// the root, and the refusal of a grant with every other right. CLAIMED: this host takes
/// a link as the real one does: it is put to the policy, or is itself the entry. THE GAP:
/// a virtual entry has no times; the real hosts have their rows in `cat_rt_fs_set_times`.
#[test]
fn times_of_a_link_and_of_the_root_in_the_model() {
    let env = fs_env();
    for (policy, followed) in [
        (SymlinkPolicy::NoFollow, None),
        (SymlinkPolicy::FollowWithinScope, Some(&b"dir/file"[..])),
    ] {
        let mut host = CaptureHost::new(Vec::new());
        host.insert_file(b"dir/file".to_vec(), b"old".to_vec());
        host.insert_symlink(b"dir/link".to_vec(), b"file".to_vec());
        let cap = host
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir", RightSet::WRITE, policy)
            .unwrap();
        let mut reached = Vec::new();
        for (path, op, changed) in [
            (&b"link"[..], DriverOp::SetTimes, followed),
            (b"link", DriverOp::SetEntryTimes, Some(&b"dir/link"[..])),
            (b"file", DriverOp::SetTimes, Some(b"dir/file")),
            (b"file", DriverOp::SetEntryTimes, Some(b"dir/file")),
            (b".", DriverOp::SetTimes, Some(b"dir")),
            (b".", DriverOp::SetEntryTimes, Some(b"dir")),
        ] {
            let answer = drive(&env, &mut host, &cap, path, op);
            if let Some(changed) = changed {
                assert_ok(&env, &answer);
                reached.push(ken_interp::FsTrace::SetTimes {
                    path: changed.to_vec(),
                    accessed: ken_host::FileTimeV1::Now,
                    modified: ken_host::FileTimeV1::Now,
                });
            } else {
                assert_err(&env, &answer);
            }
            assert_eq!(host.fs_trace(), reached, "{policy:?}");
        }
        let rights = RightSet::from_bits(RightSet::ALL.bits() & !RightSet::WRITE.bits());
        let cap = host
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir", rights, policy)
            .unwrap();
        assert_err(
            &env,
            &drive(&env, &mut host, &cap, b"file", DriverOp::SetTimes),
        );
        assert!(matches!(
            host.fs_denials().last(),
            Some(CapabilityDenied::RightNotHeld {
                op: FsOpKind::SetTimes,
                ..
            })
        ));
        assert_eq!(host.fs_trace(), reached, "{policy:?}");
    }
}

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: on the in-memory host and under both policies, with the change-owner right
/// alone, what reaches the host when `change_owner` and `change_entry_owner` name a link, a
/// file and the root, and the refusal of a grant with every other right. CLAIMED: this host
/// takes a link as the real one does: it is put to the policy, or is itself the entry. THE
/// GAP: a virtual entry has no owner; the real hosts have their rows in
/// `cat_rt_fs_change_owner`.
#[test]
fn an_owner_of_a_link_and_of_the_root_in_the_model() {
    let env = fs_env();
    for (policy, followed) in [
        (SymlinkPolicy::NoFollow, None),
        (SymlinkPolicy::FollowWithinScope, Some(&b"dir/file"[..])),
    ] {
        let mut host = CaptureHost::new(Vec::new());
        host.insert_file(b"dir/file".to_vec(), b"old".to_vec());
        host.insert_symlink(b"dir/link".to_vec(), b"file".to_vec());
        let cap = host
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir", RightSet::CHANGE_OWNER, policy)
            .unwrap();
        let mut reached = Vec::new();
        for (path, op, changed) in [
            (&b"link"[..], DriverOp::ChangeOwner, followed),
            (b"link", DriverOp::ChangeEntryOwner, Some(&b"dir/link"[..])),
            (b"file", DriverOp::ChangeOwner, Some(b"dir/file")),
            (b"file", DriverOp::ChangeEntryOwner, Some(b"dir/file")),
            (b".", DriverOp::ChangeOwner, Some(b"dir")),
            (b".", DriverOp::ChangeEntryOwner, Some(b"dir")),
        ] {
            let answer = drive(&env, &mut host, &cap, path, op);
            if let Some(changed) = changed {
                assert_ok(&env, &answer);
                reached.push(ken_interp::FsTrace::ChangeOwner {
                    path: changed.to_vec(),
                    owner: ken_host::OwnerNumberV1::Unchanged,
                    group: ken_host::OwnerNumberV1::of(Some(Some(7))),
                });
            } else {
                assert_err(&env, &answer);
            }
            assert_eq!(host.fs_trace(), reached, "{policy:?}");
        }
        let rights = RightSet::from_bits(RightSet::ALL.bits() & !RightSet::CHANGE_OWNER.bits());
        let cap = host
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir", rights, policy)
            .unwrap();
        assert_err(
            &env,
            &drive(&env, &mut host, &cap, b"file", DriverOp::ChangeOwner),
        );
        assert!(matches!(
            host.fs_denials().last(),
            Some(CapabilityDenied::RightNotHeld {
                op: FsOpKind::ChangeOwner,
                ..
            })
        ));
        assert_eq!(host.fs_trace(), reached, "{policy:?}");
    }
}

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: on the in-memory host and under both policies, with the metadata right
/// alone, what `read_link` answers for links, for other entries and for a missing
/// name, with and without a last `/` or `/.`; and the refusal of a grant with every
/// other right. CLAIMED: this host answers as the real ones do. THE GAP: the real
/// hosts have their rows in `rt_fs_text_of_a_link`.
#[test]
fn the_text_of_a_link_in_the_model() {
    let env = fs_env();
    let shown = |answer: &EvalVal| {
        let EvalVal::Ctor { id, args, .. } = answer else {
            panic!("a result: {answer:?}")
        };
        match args.last() {
            Some(EvalVal::Bytes(text)) if *id == env.ok => text.clone(),
            Some(EvalVal::Ctor { args: error, .. }) if *id == env.err => {
                let causes = [
                    ("InvalidInput", env.console.invalidinput_id),
                    ("NotDirectory", env.elab.globals["IOError.NotDirectory"]),
                    ("NotFound", env.elab.globals["IOError.NotFound"]),
                    ("CapabilityDenied", env.elab.globals["IOError.CapabilityDenied"]),
                ];
                let Some(EvalVal::Ctor { id: cause, .. }) = error.last() else {
                    panic!("a file error: {answer:?}")
                };
                let found = causes.iter().find(|(_, id)| id == cause);
                format!("! {}", found.expect("an expected cause").0).into_bytes()
            }
            _ => panic!("a text or an error: {answer:?}"),
        }
    };
    for policy in [SymlinkPolicy::NoFollow, SymlinkPolicy::FollowWithinScope] {
        let mut host = CaptureHost::new(Vec::new());
        host.insert_directory(b"dir/d".to_vec());
        host.insert_file(b"dir/f".to_vec(), b"payload".to_vec());
        for (link, text) in [
            ("dir/lf", &b"f"[..]),
            ("dir/ld", b"d"),
            ("dir/lg", b"gone"),
            ("dir/out", b"../../f\xff"),
        ] {
            host.insert_symlink(link.as_bytes().to_vec(), text.to_vec());
        }
        let cap = host
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir", RightSet::METADATA, policy)
            .unwrap();
        let followed = |answer| match policy {
            SymlinkPolicy::NoFollow => "! CapabilityDenied",
            SymlinkPolicy::FollowWithinScope => answer,
        };
        for (path, expected) in [
            ("lf", &b"f"[..]),
            ("ld", b"d"),
            ("lg", b"gone"),
            ("out", b"../../f\xff"),
            ("f", b"! InvalidInput"),
            ("d", b"! InvalidInput"),
            ("d/", b"! InvalidInput"),
            ("d/.", b"! InvalidInput"),
            (".", b"! InvalidInput"),
            ("f/", b"! NotDirectory"),
            ("f/.", b"! NotDirectory"),
            ("gone", b"! NotFound"),
            ("gone/", b"! NotFound"),
            ("ld/", followed("! InvalidInput").as_bytes()),
            ("ld/.", followed("! InvalidInput").as_bytes()),
            ("lf/", followed("! NotDirectory").as_bytes()),
            ("lg/", followed("! NotFound").as_bytes()),
        ] {
            let answer = drive(&env, &mut host, &cap, path.as_bytes(), DriverOp::ReadLink);
            assert_eq!(
                String::from_utf8_lossy(&shown(&answer)),
                String::from_utf8_lossy(expected),
                "{policy:?}: {path}"
            );
        }
        let others = RightSet::from_bits(RightSet::ALL.bits() & !RightSet::METADATA.bits());
        let cap = host
            .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir", others, policy)
            .unwrap();
        let resolved = host.fs_resolve_count();
        assert_err(&env, &drive(&env, &mut host, &cap, b"lf", DriverOp::ReadLink));
        assert_eq!(host.fs_resolve_count(), resolved);
        assert!(matches!(
            host.fs_denials().last(),
            Some(CapabilityDenied::RightNotHeld { op: FsOpKind::ReadLink, .. })
        ));
    }
}

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: against the in-memory host and through the interpreter's dispatch, the
/// answer to each step of one sequence that makes links and second names, removes and
/// renames names, and reads through those that are left; and the entries at its end.
/// CLAIMED: the host answers as the kernel does in `rt_fs_make_a_link`: names lead to
/// a node, and the node goes with its last name. THE GAP: the host has no permissions
/// and no file systems, and reports no link count.
#[test]
fn the_in_memory_host_gives_one_node_several_names() {
    let env = fs_env();
    let shown = |value: &EvalVal| -> Vec<u8> {
        match value {
            EvalVal::Ctor { id, args, .. } if *id == env.ok => match args.last() {
                Some(EvalVal::Bytes(bytes)) => bytes.to_vec(),
                _ => b"done".to_vec(),
            },
            _ => b"refused".to_vec(),
        }
    };
    let mut host = CaptureHost::new(Vec::new());
    host.insert_file(b"f".to_vec(), b"one".to_vec());
    host.insert_directory(b"d".to_vec());
    let cap = host
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"", RightSet::ALL, SymlinkPolicy::FollowWithinScope)
        .unwrap();
    let long = [b'x'; 4096];
    for (path, op, expected) in [
        (&b"f"[..], DriverOp::HardLink(b"d/twin"), &b"done"[..]),
        (b"f", DriverOp::Append(b" two"), b"done"),
        (b"d/twin", DriverOp::Read, b"one two"),
        (b"f", DriverOp::HardLink(b"d/twin"), b"refused"),
        (b"f", DriverOp::HardLink(b"new/"), b"refused"),
        (b"f/", DriverOp::HardLink(b"new"), b"refused"),
        (b"d", DriverOp::HardLink(b"new"), b"refused"),
        (b"no", DriverOp::HardLink(b"new"), b"refused"),
        // Another name of the same file: both stay.
        (b"f", DriverOp::Rename(b"d/twin"), b"done"),
        (b"f", DriverOp::Read, b"one two"),
        (b"f", DriverOp::RemoveFile, b"done"),
        (b"f", DriverOp::Read, b"refused"),
        (b"d/twin", DriverOp::Read, b"one two"),
        (b"", DriverOp::SymbolicLink(b"new"), b"refused"),
        (&long, DriverOp::SymbolicLink(b"new"), b"refused"),
        (b"gone", DriverOp::SymbolicLink(b"new/"), b"refused"),
        (b"gone", DriverOp::SymbolicLink(b"d"), b"refused"),
        (b"gone\xff", DriverOp::SymbolicLink(b"link"), b"done"),
        (b"gone", DriverOp::SymbolicLink(b"link"), b"refused"),
        (b"link", DriverOp::HardLink(b"second"), b"done"),
        (b"link", DriverOp::RemoveFile, b"done"),
        (b"second", DriverOp::ReadLink, b"gone\xff"),
        (b"d/twin", DriverOp::Rename(b"second"), b"done"),
        (b"second", DriverOp::Read, b"one two"),
        (b"d/twin", DriverOp::RemoveFile, b"refused"),
    ] {
        let what = format!("{:?}", String::from_utf8_lossy(&path[..path.len().min(20)]));
        let answer = shown(&drive(&env, &mut host, &cap, path, op));
        assert_eq!(
            String::from_utf8_lossy(&answer),
            String::from_utf8_lossy(expected),
            "{what}, after {} calls",
            host.fs_trace().len()
        );
    }
    let left: Vec<_> = host.fs_nodes().into_iter().collect();
    assert_eq!(
        left,
        [
            (b"d".to_vec(), VirtualFsNode::Directory),
            (b"second".to_vec(), VirtualFsNode::File(b"one two".to_vec())),
        ]
    );
}

#[cfg(unix)]
#[test]
fn posix_resolution_is_descriptor_relative_and_nofollow() {
    let target = |path: &[u8]| {
        ken_interp::FsTarget::split(&ken_host::FsNames::FromRoot, path).unwrap()
    };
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
        .mint_scoped_fs_cap(AUTH_FULL_ACCESS, b"dir1", RightSet::READ, SymlinkPolicy::NoFollow)
        .unwrap();
    let denied = host.fs_resolve(
        &cap.scope().root,
        &target(b"escape/passwd"),
        FsOpKind::Read,
        ken_host::LastLinkV1::Open,
        SymlinkPolicy::NoFollow,
    );
    assert!(matches!(
        denied,
        Err(ResolveError::Denied(CapabilityDenied::SymlinkDenied))
    ));
    let accepted = host
        .fs_resolve(
            &cap.scope().root,
            &target(b"x"),
            FsOpKind::Read,
            ken_host::LastLinkV1::Open,
            SymlinkPolicy::NoFollow,
        )
        .unwrap();
    let Resolution::Existing(handle) = accepted else { panic!("existing descriptor") };
    assert_eq!(host.fs_read_at(&handle).unwrap(), b"x");
    std::fs::remove_dir_all(root).unwrap();
}
