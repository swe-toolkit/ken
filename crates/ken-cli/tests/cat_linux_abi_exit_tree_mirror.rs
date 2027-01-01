#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use ken_elaborator::capabilities;
use ken_host::{
    CanonicalOutcomeV1 as Outcome, CanonicalRequestV1 as Request, EffectEvent, FileErrorCauseV1,
    HostOpV1 as Op, IoErrorIdentityV1, SemanticErrorV1,
};
use ken_interp::eval::{
    CapabilityDenied, ConsoleStream, FsOpKind, FsTarget, HostCreatePolicy, HostFileMetadata,
    HostHandler, HostRead, PosixHost, Resolution, ResolveError,
};
use ken_runtime::EffectObservation;
use num_bigint::BigInt;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct ScriptedHost {
    posix: PosixHost,
    input: Vec<u8>,
    offset: usize,
    chunk_limit: usize,
}

impl HostHandler for ScriptedHost {
    type Handle = <PosixHost as HostHandler>::Handle;

    fn mint_fs_cap(&self, authority: capabilities::Authority) -> capabilities::Cap {
        self.posix.mint_fs_cap(authority)
    }

    fn mint_fs_cap_for_root(
        &self,
        authority: capabilities::Authority,
        root: &capabilities::FsRootSpec,
        symlink: capabilities::SymlinkPolicy,
        effective_uid: ken_host::EffectiveUidSnapshotV1,
    ) -> io::Result<capabilities::Cap> {
        self.posix
            .mint_fs_cap_for_root(authority, root, symlink, effective_uid)
    }

    fn console_read(&mut self, stream: ConsoleStream, limit: usize) -> io::Result<HostRead> {
        if !matches!(stream, ConsoleStream::Stdin) {
            return self.posix.console_read(stream, limit);
        }
        if self.offset == self.input.len() {
            return Ok(HostRead::Eof);
        }
        let end = self
            .offset
            .saturating_add(limit.min(self.chunk_limit))
            .min(self.input.len());
        let bytes = self.input[self.offset..end].to_vec();
        self.offset = end;
        Ok(HostRead::Chunk(bytes))
    }

    fn console_write(&mut self, stream: ConsoleStream, bytes: &[u8]) -> io::Result<()> {
        self.posix.console_write(stream, bytes)
    }

    fn console_finish_line(&mut self, stream: ConsoleStream) -> io::Result<()> {
        self.posix.console_finish_line(stream)
    }

    fn console_flush(&mut self, stream: ConsoleStream) -> io::Result<()> {
        self.posix.console_flush(stream)
    }

    fn console_is_terminal(&mut self, stream: ConsoleStream) -> bool {
        !matches!(stream, ConsoleStream::Stdin) && self.posix.console_is_terminal(stream)
    }

    fn clock_wall_now(&mut self) -> BigInt {
        self.posix.clock_wall_now()
    }

    fn clock_monotonic_now(&mut self) -> BigInt {
        self.posix.clock_monotonic_now()
    }

    fn clock_sleep_until(&mut self, deadline: BigInt) {
        self.posix.clock_sleep_until(deadline)
    }

    fn entropy_random_bytes(&mut self, count: u64) -> io::Result<Vec<u8>> {
        self.posix.entropy_random_bytes(count)
    }

    fn fs_denied(&mut self, denial: CapabilityDenied) {
        self.posix.fs_denied(denial)
    }

    fn fs_after_resolve(&mut self) {
        self.posix.fs_after_resolve()
    }

    fn fs_resolve(
        &mut self,
        root: &capabilities::FsHandle,
        target: &FsTarget,
        op: FsOpKind,
        last: ken_host::LastLinkV1,
        symlink: capabilities::SymlinkPolicy,
    ) -> Result<Resolution<Self::Handle>, ResolveError> {
        self.posix.fs_resolve(root, target, op, last, symlink)
    }

    fn fs_read_at(&mut self, handle: &Self::Handle) -> io::Result<Vec<u8>> {
        self.posix.fs_read_at(handle)
    }

    fn fs_write_at(
        &mut self,
        handle: &Self::Handle,
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        self.posix.fs_write_at(handle, policy, bytes)
    }

    fn fs_create_file_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        self.posix.fs_create_file_at(parent, leaf, policy, bytes)
    }

    fn fs_append_at(&mut self, handle: &Self::Handle, bytes: &[u8]) -> io::Result<()> {
        self.posix.fs_append_at(handle, bytes)
    }

    fn fs_create_append_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        bytes: &[u8],
    ) -> io::Result<()> {
        self.posix.fs_create_append_at(parent, leaf, bytes)
    }

    fn fs_metadata_at(&mut self, handle: &Self::Handle) -> io::Result<HostFileMetadata> {
        self.posix.fs_metadata_at(handle)
    }

    fn fs_create_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        private: bool,
    ) -> io::Result<()> {
        self.posix.fs_create_directory_at(parent, leaf, private)
    }

    fn fs_remove_file_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        self.posix.fs_remove_file_at(parent, leaf)
    }

    fn fs_remove_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        recursive: bool,
    ) -> io::Result<()> {
        self.posix.fs_remove_directory_at(parent, leaf, recursive)
    }

    fn fs_rename_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
    ) -> io::Result<()> {
        self.posix
            .fs_rename_at(from_parent, from_leaf, to_parent, to_leaf)
    }

    fn fs_read_link_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<Vec<u8>> {
        self.posix.fs_read_link_at(parent, leaf)
    }

    fn fs_create_symbolic_link_at(
        &mut self,
        text: &[u8],
        parent: &Self::Handle,
        leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        self.posix
            .fs_create_symbolic_link_at(text, parent, leaf, directory_leaf)
    }

    fn fs_create_hard_link_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        self.posix
            .fs_create_hard_link_at(from_parent, from_leaf, to_parent, to_leaf, directory_leaf)
    }

    fn fs_set_times_at(
        &mut self,
        handle: &Self::Handle,
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
    ) -> io::Result<()> {
        self.posix.fs_set_times_at(handle, accessed, modified)
    }

    fn fs_change_owner_at(
        &mut self,
        handle: &Self::Handle,
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
    ) -> io::Result<()> {
        self.posix.fs_change_owner_at(handle, owner, group)
    }

    fn fs_change_mode_at(&mut self, handle: &Self::Handle, mode: u16) -> io::Result<()> {
        self.posix.fs_change_mode_at(handle, mode)
    }

    fn fs_probe_directory_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        self.posix.fs_probe_directory_at(parent, leaf)
    }
}

const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn catalog_roots() -> [PathBuf; 1] {
    [Path::new(REPO).join("catalog/packages")]
}

#[derive(Debug, PartialEq, Eq)]
enum Node {
    Directory,
    File(Vec<u8>),
    Symlink(PathBuf),
}

type Snapshot = BTreeMap<PathBuf, (u32, Node)>;

fn snapshot(root: &Path) -> Snapshot {
    fn visit(root: &Path, dir: &Path, entries: &mut Snapshot) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = fs::symlink_metadata(&path).unwrap();
            let mode = meta.permissions().mode() & 0o7777;
            let node = if meta.is_symlink() {
                Node::Symlink(fs::read_link(&path).unwrap())
            } else if meta.is_dir() {
                visit(root, &path, entries);
                Node::Directory
            } else {
                assert!(meta.is_file(), "unexpected fixture node: {path:?}");
                Node::File(fs::read(&path).unwrap())
            };
            entries.insert(path.strip_prefix(root).unwrap().to_owned(), (mode, node));
        }
    }
    let mut entries = Snapshot::new();
    visit(root, root, &mut entries);
    entries
}

const OUTSIDE: &[u8] = b"outside the scoped root\n";

struct Fixture {
    container: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let container = tempfile::tempdir().expect("private fixture container");
        let root = container.path().join("scope");
        fs::create_dir(&root).unwrap();
        fs::write(container.path().join("outside.txt"), OUTSIDE).unwrap();
        let fixture = Self { container, root };
        fixture.directory("src", 0o755);
        fixture
    }

    fn directory(&self, path: &str, mode: u32) {
        let path = self.root.join(path);
        fs::create_dir(&path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn file(&self, path: &str, contents: &[u8], mode: u32) {
        let path = self.root.join(path);
        fs::write(&path, contents).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn link(&self, path: &str, target: &str) {
        symlink(target, self.root.join(path)).unwrap();
    }

    fn run(&self, args: [&[u8]; 3], input: &[u8]) -> EffectObservation {
        self.run_with_stdin_chunks(args, input, usize::MAX)
    }

    fn run_with_stdin_chunks(
        &self,
        args: [&[u8]; 3],
        input: &[u8],
        chunk_limit: usize,
    ) -> EffectObservation {
        assert!(chunk_limit > 0);
        let source =
            fs::read_to_string(Path::new(REPO).join("examples/tree_mirror/tree_mirror.ken"))
                .expect("read the tree_mirror application");
        let mut host = ScriptedHost {
            posix: PosixHost::new_at(&self.root),
            input: input.to_vec(),
            offset: 0,
            chunk_limit,
        };
        let observation = std::thread::scope(|scope| {
            // This row bypasses the CLI worker to install a scripted stdin.
            // Use the same 256 MiB baseline as that worker, not libtest's stack.
            std::thread::Builder::new()
                .stack_size(256 * 1024 * 1024)
                .spawn_scoped(scope, || {
                    ken_cli::run_program_effect_observation(
                        &source,
                        ken_cli::SourceFormat::Ken,
                        &catalog_roots(),
                        &args.map(<[u8]>::to_vec),
                        &[],
                        self.root.as_os_str().as_encoded_bytes(),
                        &mut host,
                    )
                    .unwrap_or_else(|error| panic!("checked interpreter run: {error:?}"))
                })
                .expect("spawn interpreter worker")
                .join()
                .expect("interpreter worker joined")
        });
        assert_eq!(
            fs::read(self.container.path().join("outside.txt")).unwrap(),
            OUTSIDE
        );
        observation
    }
}

const ARGS: [&[u8]; 3] = [b"src", b"dst", b"work"];

fn fresh_tree() -> Fixture {
    let f = Fixture::new();
    f.directory("src/sub", 0o750);
    f.directory("src/sub/deeper", 0o710);
    f.file("src/private", &[0, 1, 255, 13], 0o600);
    let mapped: Vec<_> = (0..4099).map(|i| (i % 251) as u8).collect();
    f.file("src/sub/deeper/mapped", &mapped, 0o755);
    f.file("src/sub/empty", &[], 0o640);
    f
}

fn incremental_tree() -> Fixture {
    let f = Fixture::new();
    f.file("src/added", b"new file\n", 0o640);
    f.file("src/changed", b"updated contents\n", 0o751);
    f.file("src/replaced", b"now a file\n", 0o600);
    f.directory("src/kept", 0o750);
    f.file("src/kept/data", b"same\n", 0o644);

    f.directory("dst", 0o755);
    f.file("dst/changed", b"older contents\n", 0o644);
    f.directory("dst/replaced", 0o755);
    f.directory("dst/replaced/nested", 0o755);
    f.file("dst/replaced/nested/leaf", b"remove before parent\n", 0o600);
    f.directory("dst/stale", 0o755);
    f.file("dst/stale/leaf", b"gone from source\n", 0o600);
    f.directory("dst/kept", 0o700);
    f.file("dst/kept/data", b"same\n", 0o644);
    f
}

fn excluded_tree() -> Fixture {
    let f = Fixture::new();
    for root in ["src", "dst"] {
        if root == "dst" {
            f.directory("dst", 0o755);
        }
        f.directory(&format!("{root}/skip"), 0o750);
        f.file(&format!("{root}/skip/child"), b"not mirrored\n", 0o640);
    }
    f.file("src/skip-sibling", b"not a descendant\n", 0o644);
    f
}

const ROSTER: &[Op] = &[
    Op::ConsoleIsTerminal,
    Op::ConsoleRead,
    Op::MappingAllocate,
    Op::MappingWriteView,
    Op::MappingReadView,
    Op::ConsoleWrite,
    Op::FsCreateDirectory,
    Op::FsWriteFile,
    Op::FsAppendFile,
    Op::FsOpenDirectory,
    Op::FsReadDirectoryBatch,
    Op::FsMetadata,
    Op::FsOpen,
    Op::BufferAllocate,
    Op::FsReadAt,
    Op::FsWriteAt,
    Op::BufferFreeze,
    Op::MappingAcquireFile,
    Op::BufferThaw,
    Op::FsSetLength,
    Op::FsSync,
    Op::FsHandleMetadata,
    Op::FsChangeMode,
    Op::FsRename,
    Op::FsReadFile,
    Op::FsRemoveFile,
    Op::FsRemoveDirectory,
    Op::ResourceRelease,
];

fn succeeded(event: &EffectEvent, operation: Op) -> bool {
    event.operation == operation && matches!(event.outcome, Outcome::Success(_))
}

fn request_paths(request: &Request) -> [Option<&[u8]>; 2] {
    match request {
        Request::FsReadFile { path }
        | Request::FsWriteFile { path, .. }
        | Request::FsAppendFile { path, .. }
        | Request::FsMetadata { path }
        | Request::FsOpenDirectory { path }
        | Request::FsEnterDirectory { path, .. }
        | Request::FsCreateDirectory { path, .. }
        | Request::FsRemoveFile { path }
        | Request::FsRemoveDirectory { path, .. }
        | Request::FsSetTimes { path, .. }
        | Request::FsChangeOwner { path, .. }
        | Request::FsChangeMode { path, .. }
        | Request::FsOpen { path, .. } => [Some(path), None],
        Request::FsRename {
            source,
            destination,
        } => [Some(source), Some(destination)],
        _ => [None, None],
    }
}

fn fs_request(event: &EffectEvent) -> bool {
    request_paths(&event.request)[0].is_some()
        || matches!(
            event.operation,
            Op::FsReadDirectoryBatch
                | Op::FsHandleMetadata
                | Op::FsReadAt
                | Op::FsWriteAt
                | Op::FsReadNext
                | Op::FsWriteNext
                | Op::FsSetLength
                | Op::FsSync
        )
}

fn is_mutation(event: &EffectEvent) -> bool {
    use ken_host::FsOpenModeV1::WriteCreate;
    matches!(
        event.operation,
        Op::FsWriteFile
            | Op::FsAppendFile
            | Op::FsCreateDirectory
            | Op::FsRemoveFile
            | Op::FsRemoveDirectory
            | Op::FsRename
            | Op::FsSetTimes
            | Op::FsChangeOwner
            | Op::FsChangeMode
            | Op::FsWriteAt
            | Op::FsSetLength
    ) || matches!(
        event.request,
        Request::FsOpen {
            mode: WriteCreate(_),
            ..
        }
    )
}

fn denied(event: &EffectEvent) -> bool {
    match &event.outcome {
        Outcome::Error(SemanticErrorV1::Capability(_)) => true,
        Outcome::Error(SemanticErrorV1::File(error)) => matches!(
            error.cause,
            FileErrorCauseV1::Capability(_)
                | FileErrorCauseV1::Io(IoErrorIdentityV1::CapabilityDenied)
        ),
        Outcome::Error(SemanticErrorV1::Io(IoErrorIdentityV1::CapabilityDenied)) => true,
        _ => false,
    }
}

fn assert_confined(observed: &EffectObservation) {
    for event in &observed.effect_trace {
        assert!(
            !denied(event),
            "capability denial in accepted run: {event:?}"
        );
        for path in request_paths(&event.request).into_iter().flatten() {
            assert!(
                !path.is_empty()
                    && path
                        .split(|byte| *byte == b'/')
                        .all(|part| !part.is_empty() && part != b"." && part != b".."),
                "path is not a confined relative path: {event:?}"
            );
        }
    }
}

fn assert_exit(observed: &EffectObservation, expected: u8) {
    assert_eq!(observed.terminal_error, None);
    assert_eq!(
        observed.exit_status,
        i32::from(expected),
        "stderr: {:?}",
        String::from_utf8_lossy(&observed.stderr)
    );
}

fn assert_staged_publication(observed: &EffectObservation, expected: &Snapshot) {
    use std::collections::BTreeSet;

    use ken_host::{CanonicalReplyV1, CreatePolicyV1, FsOpenModeV1, ResourceBindingRole};

    let wanted = expected
        .iter()
        .filter_map(|(path, (mode, kind))| match kind {
            Node::File(_) => Some((
                Path::new("dst")
                    .join(path)
                    .as_os_str()
                    .as_encoded_bytes()
                    .to_vec(),
                *mode,
            )),
            _ => None,
        })
        .collect::<BTreeMap<_, _>>();
    let mut published = BTreeSet::new();
    let mut segment_start = 0;
    for (i, event) in observed.effect_trace.iter().enumerate() {
        let Request::FsRename {
            source,
            destination,
        } = &event.request
        else {
            continue;
        };
        assert!(succeeded(event, Op::FsRename), "failed publish: {event:?}");
        assert!(
            published.insert(destination.clone()),
            "published a path twice: {destination:?}"
        );
        let segment = &observed.effect_trace[segment_start..i];
        let open_handle = |mode| {
            segment
                .iter()
                .enumerate()
                .find_map(|(index, evt)| match (&evt.request, &evt.outcome) {
                    (
                        Request::FsOpen { path, mode: actual },
                        Outcome::Success(CanonicalReplyV1::ResourceAcquired { identity, .. }),
                    ) if path == source && *actual == mode => Some((index, identity)),
                    _ => None,
                })
                .expect("the staging file was opened with the required mode")
        };
        let (write_open, staging_handle) =
            open_handle(FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNew));
        let (meta_open, metadata_handle) = open_handle(FsOpenModeV1::Metadata);
        let position = |op, start, handle| {
            segment
                .iter()
                .enumerate()
                .skip(start)
                .find(|(_, evt)| {
                    succeeded(evt, op)
                        && evt
                            .resource_bindings
                            .iter()
                            .any(|(role, id)| *role == ResourceBindingRole::Target && id == handle)
                })
                .unwrap_or_else(|| {
                    panic!("missing successful {op:?} for {destination:?} before rename")
                })
                .0
        };
        let sized = position(Op::FsSetLength, write_open, staging_handle);
        let synced = position(Op::FsSync, write_open, staging_handle);
        let expected_mode = wanted.get(destination).expect("renamed a planned file");
        let staged_mode = segment
            .iter()
            .position(|event| {
                succeeded(event, Op::FsChangeMode)
                    && matches!(&event.request, Request::FsChangeMode { path, mode, entry: false }
                        if path == source && u32::from(*mode) == *expected_mode)
            })
            .unwrap_or_else(|| {
                panic!("missing staging mode {expected_mode:o} for {destination:?} before rename")
            });
        let checked = position(Op::FsHandleMetadata, meta_open, metadata_handle);
        assert!(
            sized < synced && synced < staged_mode && staged_mode < checked,
            "copy ordering for {destination:?}"
        );
        segment_start = i + 1;
    }
    assert_eq!(
        published,
        wanted.into_keys().collect::<BTreeSet<_>>(),
        "published exactly the expected file paths"
    );
}

fn check_success(fixture: &Fixture, excluded: Option<&str>) -> EffectObservation {
    let source = snapshot(&fixture.root.join("src"));
    let expected = source
        .into_iter()
        .filter(|(path, _)| excluded.is_none_or(|prefix| !path.starts_with(prefix)))
        .collect::<Snapshot>();
    let input = excluded
        .map(|prefix| format!("{prefix}\n"))
        .unwrap_or_default();
    let observed = fixture.run(ARGS, input.as_bytes());
    assert_exit(&observed, 0);
    assert_eq!(snapshot(&fixture.root.join("dst")), expected);
    assert!(fixture.root.join("work/MANIFEST").is_file());
    assert!(!fixture.root.join("work/staging").exists());
    assert_confined(&observed);
    assert_staged_publication(&observed, &expected);
    observed
}

fn assert_report(fixture: &Fixture, observed: &EffectObservation, summary: &str, actions: &[&str]) {
    assert_eq!(observed.stdout, summary.as_bytes());
    let manifest = fs::read_to_string(fixture.root.join("work/MANIFEST")).unwrap();
    let body = manifest
        .strip_prefix("tree_mirror\n")
        .expect("manifest header");
    assert!(body.ends_with('\n'), "unterminated manifest action");
    // The fixture oracle pins every record, including duplicate or missing
    // records, without depending on the order of equal-depth siblings.
    let mut actual: Vec<_> = body.lines().collect();
    let mut expected = actions.to_vec();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

// Expected records for the fresh fixture, also used by the symlink row.
// The checksum literals are independently calculated from its three payloads.
const FRESH_ACTIONS: &[&str] = &[
    "mkdir sub",
    "mkdir sub/deeper",
    "copy private checksum=131597",
    "copy sub/deeper/mapped checksum=431616184",
    "copy sub/empty checksum=0",
    "directory-mode sub/deeper",
    "directory-mode sub",
];

/// The limits of the invocation in which a native run may allocate.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// What a run leaves behind: how it ended, what it wrote, and every path below
/// the scoped root with its mode and contents. The lines of standard error and
/// of the manifest are sorted, because the order of siblings is not fixed.
#[derive(Debug, PartialEq, Eq)]
struct Observed {
    code: Option<i32>,
    stdout: String,
    stderr: Vec<String>,
    manifest: Option<Vec<String>>,
    tree: Snapshot,
}

fn observe_process(
    command: &mut Command,
    fixture: &Fixture,
    args: [&str; 3],
    input: &str,
) -> Observed {
    let mut child = command
        .args(args)
        .current_dir(&fixture.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The input fits a pipe. A program that ends without reading it is fine.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let output = child.wait_with_output().unwrap();
    let lines = |bytes: &[u8]| {
        let text = String::from_utf8_lossy(bytes);
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        lines.sort_unstable();
        lines
    };
    assert_eq!(
        fs::read(fixture.container.path().join("outside.txt")).unwrap(),
        OUTSIDE
    );
    let mut tree = snapshot(&fixture.root);
    let manifest = match tree.remove(Path::new("work/MANIFEST")) {
        Some((_, Node::File(bytes))) => Some(lines(&bytes)),
        Some(other) => panic!("the manifest is not a file: {other:?}"),
        None => None,
    };
    Observed {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: lines(&output.stderr),
        manifest,
        tree,
    }
}

/// Durable invariant. MEASURED: for one native build of tree_mirror, the exit
/// code, both outputs, the manifest and the whole tree afterwards, beside the
/// same run under `ken run`: a fresh, an incremental and an excluded mirror,
/// three refused links, a chain of sixteen directories, one that is too deep to
/// walk, an unclean destination, an invalid argument, a missing source and an
/// existing work directory. And how a run ends on a tree that is too large for
/// the profile, a chain of 37 directories.
/// CLAIMED: tree_mirror builds natively and does what the interpreter does on
/// these trees. The rows below pin what that behavior is.
/// GAP: small trees only. With these limits a native run has too few nodes for a
/// chain of 37 directories and too few words for 45 side by side, and the
/// interpreter mirrors both. Which of them runs out is not pinned. Effect traces,
/// a terminal as standard input and the batch limit are not compared.
#[test]
fn tree_mirror_native_build_matches_the_interpreter() {
    let work = tempfile::tempdir().unwrap();
    let profile = work.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let ken = env!("CARGO_BIN_EXE_ken");
    let example = Path::new(REPO).join("examples/tree_mirror/tree_mirror.ken");
    let artifact = work.path().join("artifact");
    let started = std::time::Instant::now();
    let built = Command::new(ken)
        .arg("native-build")
        .args([&example, &artifact, &profile])
        .output()
        .unwrap();
    eprintln!("tree_mirror: native-build took {:?}", started.elapsed());
    assert!(built.status.success(), "{built:?}");

    let linked = || {
        let f = fresh_tree();
        f.link("src/escape", "../../outside.txt");
        f.link("src/link-file", "private");
        f.link("src/link-directory", "sub");
        f
    };
    let unclean = || {
        let f = incremental_tree();
        f.link("dst/added", "../src/added");
        f
    };
    let occupied = || {
        let f = fresh_tree();
        f.directory("work", 0o755);
        f
    };
    type Tree<'a> = &'a dyn Fn() -> Fixture;
    let args = ["src", "dst", "work"];
    let cases: [(&str, Tree, [&str; 3], &str, i32); 10] = [
        ("fresh", &fresh_tree, args, "", 0),
        ("incremental", &incremental_tree, args, "", 0),
        ("excluded", &excluded_tree, args, "skip\n", 0),
        ("linked", &linked, args, "", 1),
        ("deep", &|| deep_tree(16), args, "", 0),
        ("too deep", &|| deep_tree(64), args, "", 4),
        ("unclean", &unclean, args, "", 4),
        ("invalid", &fresh_tree, ["../outside", "dst", "work"], "", 2),
        ("missing", &fresh_tree, ["absent", "dst", "work"], "", 3),
        ("occupied", &occupied, args, "", 2),
    ];
    for (case, tree, args, input, code) in cases {
        let mut interpreter = Command::new(ken);
        interpreter.arg("run").arg(&example).arg("--");
        let interpreted = observe_process(&mut interpreter, &tree(), args, input);
        assert_eq!(interpreted.code, Some(code), "{case}: {interpreted:?}");
        let mut native = Command::new(artifact.join("ken-starter"));
        let native = observe_process(&mut native, &tree(), args, input);
        assert_eq!(native, interpreted, "{case}: native, then interpreted");
    }

    // Exit 1 would say that the admissible entries are mirrored.
    let mut native = Command::new(artifact.join("ken-starter"));
    let full = observe_process(&mut native, &deep_tree(37), args, "");
    assert_eq!(full.code, None, "{full:?}");
    let [line] = &full.stderr[..] else {
        panic!("one line: {full:?}")
    };
    assert!(
        line.starts_with("ken native trap: capacity exhausted: "),
        "{full:?}"
    );
}

/// TREE-MIRROR R-fresh/R-incremental/R-exclusions and the AC-0 effect roster
/// (durable invariant). The filesystem oracle is an independent lstat walk,
/// while successful operations and handle ordering come from dispatch.
/// Sync durability is not observable without a crash.
#[test]
fn mirror_trees_and_observe_the_operation_roster() {
    let fixture = fresh_tree();
    let fresh = check_success(&fixture, None);
    // Literal fixture vectors, not counts from the observed plan or checksums
    // read back from the manifest. They cover mapped, buffered and empty copies.
    assert_report(
        &fixture,
        &fresh,
        "prune-file=0 prune-directory=0 mkdir=2 copy=3 directory-mode=2 refuse=0\n",
        FRESH_ACTIONS,
    );
    let fixture = incremental_tree();
    let incremental = check_success(&fixture, None);
    assert_report(
        &fixture,
        &incremental,
        "prune-file=2 prune-directory=3 mkdir=0 copy=4 directory-mode=1 refuse=0\n",
        &[
            "prune-file replaced/nested/leaf",
            "prune-file stale/leaf",
            "prune-directory replaced/nested",
            "prune-directory replaced",
            "prune-directory stale",
            "copy added checksum=43912858",
            "copy changed checksum=554101704",
            "copy replaced checksum=1514727463",
            "copy kept/data checksum=826683897",
            "directory-mode kept",
        ],
    );
    let fixture = excluded_tree();
    let exclusions = check_success(&fixture, Some("skip"));
    assert_report(
        &fixture,
        &exclusions,
        "prune-file=1 prune-directory=1 mkdir=0 copy=1 directory-mode=0 refuse=0\n",
        &[
            "prune-file skip/child",
            "prune-directory skip",
            "copy skip-sibling checksum=1925488727",
        ],
    );
    for operation in [
        Op::ConsoleIsTerminal,
        Op::ConsoleRead,
        Op::MappingAllocate,
        Op::MappingWriteView,
        Op::MappingReadView,
    ] {
        assert!(
            exclusions
                .effect_trace
                .iter()
                .any(|event| succeeded(event, operation)),
            "exclusions did not perform {operation:?} successfully"
        );
    }
    let missing: Vec<_> = ROSTER
        .iter()
        .copied()
        .filter(|op| {
            ![&fresh, &incremental, &exclusions]
                .iter()
                .flat_map(|row| &row.effect_trace)
                .any(|event| succeeded(event, *op))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "missing successful TREE-MIRROR operations: {missing:?}"
    );
}

/// TREE-MIRROR R-escape-source (durable invariant). The symlink targets stay
/// unchanged due to host policy even in the twin; effect trace, exit status
/// and how much was mirrored distinguish a refusal from attempting a copy.
#[test]
fn symlink_entries_are_reported_without_requesting_their_paths() {
    let fixture = fresh_tree();
    let expected = snapshot(&fixture.root.join("src"));
    fixture.link("src/escape", "../../outside.txt");
    fixture.link("src/link-file", "private");
    fixture.link("src/link-directory", "sub");
    let observed = fixture.run(ARGS, b"");
    assert_exit(&observed, 1);
    assert_eq!(snapshot(&fixture.root.join("dst")), expected);
    let mut actions = FRESH_ACTIONS.to_vec();
    actions.extend(["refuse escape", "refuse link-directory", "refuse link-file"]);
    assert_report(
        &fixture,
        &observed,
        "prune-file=0 prune-directory=0 mkdir=2 copy=3 directory-mode=2 refuse=3\n",
        &actions,
    );
    let mut refused = observed
        .stderr
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    refused.sort();
    assert_eq!(
        refused,
        [
            b"refuse escape".as_slice(),
            b"refuse link-directory",
            b"refuse link-file"
        ]
    );
    for event in &observed.effect_trace {
        for path in request_paths(&event.request).into_iter().flatten() {
            assert!(
                ![
                    b"src/escape".as_slice(),
                    b"src/link-file",
                    b"src/link-directory"
                ]
                .iter()
                .any(|name| path == *name
                    || path
                        .strip_prefix(*name)
                        .is_some_and(|rest| rest.starts_with(b"/"))),
                "refused path reached filesystem: {event:?}"
            );
        }
    }
}

/// The non-regular source kinds a refusal must hold. The planner sees each
/// as `EntryOther`, so one row per kind measures the walker's mapping too.
#[derive(Clone, Copy, Debug)]
enum Refused {
    Symlink,
    Fifo,
    DirectorySymlink,
}

fn make_refused(fixture: &Fixture, path: &str, refused: Refused) {
    match refused {
        Refused::Symlink => fixture.link(path, "../elsewhere"),
        Refused::DirectorySymlink => {
            fixture.directory("inside", 0o755);
            fixture.link(path, "../inside");
        }
        Refused::Fifo => {
            let status = std::process::Command::new("mkfifo")
                .arg(fixture.root.join(path))
                .status()
                .expect("run mkfifo");
            assert!(status.success(), "mkfifo {path}: {status}");
        }
    }
}

// `src/a` reuses the fresh fixture's `private` payload, whose checksum is
// independently calculated in FRESH_ACTIONS.
const HELD_COPY: &str = "copy a checksum=131597";

/// The reproducer: a refused `src/data` beside a destination subtree that
/// holds real data at and beneath the same path.
fn refused_tree(refused: Refused) -> Fixture {
    let f = Fixture::new();
    f.file("src/a", &[0, 1, 255, 13], 0o600);
    make_refused(&f, "src/data", refused);
    f.directory("dst", 0o755);
    f.directory("dst/data", 0o755);
    f.directory("dst/data/important", 0o750);
    f.file("dst/data/important/file", b"destination data\n", 0o640);
    f
}

/// Paths of mutating requests at or beneath `held`, in trace order.
fn mutated_beneath(observed: &EffectObservation, held: &str) -> Vec<String> {
    observed
        .effect_trace
        .iter()
        .filter(|event| is_mutation(event))
        .flat_map(|event| request_paths(&event.request).into_iter().flatten())
        .filter(|path| {
            *path == held.as_bytes()
                || path
                    .strip_prefix(held.as_bytes())
                    .is_some_and(|rest| rest.starts_with(b"/"))
        })
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect()
}

fn refused_on_stderr(observed: &EffectObservation) -> Vec<&[u8]> {
    observed
        .stderr
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .collect()
}

/// REFUSAL-PRESERVES-DEST R1-R3 (durable invariant). A refused source entry
/// holds the destination at and beneath its path: the held subtree is
/// byte-identical by an independent lstat walk, no mutating request names a
/// path in it, and the manifest records only the refusal there.
fn check_refusal_holds(refused: Refused) {
    let fixture = refused_tree(refused);
    let held = snapshot(&fixture.root.join("dst/data"));
    assert!(held.contains_key(Path::new("important/file")));
    let observed = fixture.run(ARGS, b"");
    assert_exit(&observed, 1);
    assert!(fixture.root.join("dst/data").is_dir(), "held path removed");
    assert_eq!(snapshot(&fixture.root.join("dst/data")), held);
    assert_eq!(
        fs::read(fixture.root.join("dst/a")).unwrap(),
        [0, 1, 255, 13]
    );
    assert_report(
        &fixture,
        &observed,
        "prune-file=0 prune-directory=0 mkdir=0 copy=1 directory-mode=0 refuse=1\n",
        &[HELD_COPY, "refuse data"],
    );
    assert_eq!(refused_on_stderr(&observed), [b"refuse data".as_slice()]);
    assert_eq!(mutated_beneath(&observed, "dst/data"), Vec::<String>::new());
}

#[test]
fn refused_symlink_holds_the_destination_r1() {
    check_refusal_holds(Refused::Symlink);
}

#[test]
fn refused_fifo_holds_the_destination_r2() {
    check_refusal_holds(Refused::Fifo);
}

#[test]
fn refused_directory_symlink_holds_the_destination_r3() {
    check_refusal_holds(Refused::DirectorySymlink);
}

/// REFUSAL-PRESERVES-DEST R4 (durable invariant). A refused entry under an
/// accepted directory holds its own destination subtree, while an ordinary
/// stale sibling under that directory is still pruned.
#[test]
fn nested_refusal_holds_beside_an_ordinary_prune_r4() {
    let fixture = Fixture::new();
    fixture.directory("src/d", 0o755);
    make_refused(&fixture, "src/d/link", Refused::Symlink);
    fixture.directory("dst", 0o755);
    fixture.directory("dst/d", 0o755);
    fixture.directory("dst/d/link", 0o755);
    fixture.directory("dst/d/link/important", 0o750);
    fixture.file("dst/d/link/important/file", b"destination data\n", 0o640);
    fixture.file("dst/d/stale", b"gone from source\n", 0o600);
    let held = snapshot(&fixture.root.join("dst/d/link"));
    assert!(held.contains_key(Path::new("important/file")));
    let observed = fixture.run(ARGS, b"");
    assert_exit(&observed, 1);
    assert!(
        fixture.root.join("dst/d/link").is_dir(),
        "held path removed"
    );
    assert_eq!(snapshot(&fixture.root.join("dst/d/link")), held);
    assert!(!fixture.root.join("dst/d/stale").exists());
    assert_report(
        &fixture,
        &observed,
        "prune-file=1 prune-directory=0 mkdir=0 copy=0 directory-mode=1 refuse=1\n",
        &["prune-file d/stale", "directory-mode d", "refuse d/link"],
    );
    assert_eq!(refused_on_stderr(&observed), [b"refuse d/link".as_slice()]);
    assert_eq!(
        mutated_beneath(&observed, "dst/d/link"),
        Vec::<String>::new()
    );
}

/// REFUSAL-PRESERVES-DEST R5 (durable invariant). An exclusion beneath a
/// refused path still prunes its own destination subtree; the rest of the
/// held region, including the refused path itself, stays byte-identical.
#[test]
fn exclusion_beneath_a_refusal_still_prunes_r5() {
    let fixture = refused_tree(Refused::Symlink);
    fixture.file("dst/data/keep", b"kept beside the exclusion\n", 0o644);
    let mut held = snapshot(&fixture.root.join("dst/data"));
    held.retain(|path, _| !path.starts_with("important"));
    assert!(held.contains_key(Path::new("keep")));
    let observed = fixture.run(ARGS, b"data/important\n");
    assert_exit(&observed, 1);
    assert!(fixture.root.join("dst/data").is_dir(), "held path removed");
    assert_eq!(snapshot(&fixture.root.join("dst/data")), held);
    assert_report(
        &fixture,
        &observed,
        "prune-file=1 prune-directory=1 mkdir=0 copy=1 directory-mode=0 refuse=1\n",
        &[
            "prune-file data/important/file",
            "prune-directory data/important",
            HELD_COPY,
            "refuse data",
        ],
    );
    assert_eq!(
        mutated_beneath(&observed, "dst/data"),
        ["dst/data/important/file", "dst/data/important"]
    );
}

/// REFUSAL-PRESERVES-DEST R6 (durable invariant, regression pin). An
/// exclusion at the refused path removes the refusal, and the destination
/// there is pruned as before.
#[test]
fn exclusion_at_a_refusal_prunes_as_before_r6() {
    let fixture = refused_tree(Refused::Symlink);
    let observed = check_success(&fixture, Some("data"));
    assert!(!fixture.root.join("dst/data").exists());
    assert_report(
        &fixture,
        &observed,
        "prune-file=1 prune-directory=2 mkdir=0 copy=1 directory-mode=0 refuse=0\n",
        &[
            "prune-file data/important/file",
            "prune-directory data/important",
            "prune-directory data",
            HELD_COPY,
        ],
    );
}

/// TREE-MIRROR R-escape-argument and R-dest-unclean (durable invariant).
/// Both preserve the tree; invalid arguments never enter the filesystem
/// seam and unclean destination refusal never enters its mutation seam.
#[test]
fn invalid_roots_and_unclean_destination_refuse_before_mutation() {
    for invalid in [
        [b"../outside".as_slice(), b"dst", b"work"],
        [b"src", b"src/../dst", b"work"],
    ] {
        let fixture = fresh_tree();
        let before = snapshot(&fixture.root);
        let observed = fixture.run(invalid, b"");
        assert_exit(&observed, 2);
        assert_eq!(snapshot(&fixture.root), before);
        assert!(!observed.effect_trace.iter().any(fs_request));
    }
    let fixture = incremental_tree();
    fixture.link("dst/added", "../src/added");
    let before = snapshot(&fixture.root);
    let observed = fixture.run(ARGS, b"");
    assert_exit(&observed, 4);
    assert_eq!(snapshot(&fixture.root), before);
    assert!(!observed.effect_trace.iter().any(is_mutation));
}

/// TREE-MIRROR stdin budgets (durable invariant). At the byte cap,
/// one-byte short reads still leave a call for EOF. One extra byte must
/// refuse before the filesystem seam, even if the paths are all valid.
#[test]
fn exclusion_input_accepts_the_byte_cap_and_refuses_overflow() {
    use ken_host::{CanonicalReplyV1 as Reply, ConsoleStreamV1};

    fn reads(observed: &EffectObservation) -> impl Iterator<Item = &Outcome> {
        observed.effect_trace.iter().filter_map(|event| {
            matches!(
                event.request,
                Request::ConsoleRead {
                    stream: ConsoleStreamV1::Stdin,
                    ..
                }
            )
            .then_some(&event.outcome)
        })
    }

    // Use short valid names so this measures stdin, not long-path parsing.
    // Only `skip` matches a fixture path and must affect the accepted mirror.
    let fixture = || {
        let f = Fixture::new();
        f.directory("src/skip", 0o750);
        f
    };
    // The application's exclusion-input byte cap; the filler is derived from
    // it so the accepted input sits exactly at the cap.
    const INPUT_CAP: usize = 4096;
    let mut input = b"skip\n".to_vec();
    input.extend(b"x\n".repeat((INPUT_CAP - input.len() - 1) / 2));
    input.push(b'x');
    assert_eq!(input.len(), INPUT_CAP);
    let accepted = fixture();
    let observed = accepted.run_with_stdin_chunks(ARGS, &input, 1);
    assert_exit(&observed, 0);
    let mut outcomes = reads(&observed);
    for byte in &input {
        assert!(
            matches!(outcomes.next(), Some(Outcome::Success(Reply::ReadChunk(bytes))) if bytes == &[*byte])
        );
    }
    assert!(matches!(
        outcomes.next(),
        Some(Outcome::Success(Reply::ReadEof))
    ));
    assert_eq!(outcomes.next(), None, "4096 one-byte reads plus EOF");
    let mut expected = snapshot(&accepted.root.join("src"));
    expected.retain(|path, _| !path.starts_with("skip"));
    assert_eq!(snapshot(&accepted.root.join("dst")), expected);

    input.push(b'x');
    let rejected = fixture();
    let before = snapshot(&rejected.root);
    let observed = rejected.run(ARGS, &input);
    assert_exit(&observed, 2);
    assert!(reads(&observed).any(
        |reply| matches!(reply, Outcome::Success(Reply::ReadChunk(bytes)) if bytes == &input)
    ));
    assert!(observed.stdout.is_empty());
    assert!(!observed.effect_trace.iter().any(fs_request));
    assert!(
        !observed
            .effect_trace
            .iter()
            .any(|event| event.operation == Op::MappingWriteView),
        "reject the oversized chunk before attempting to write it"
    );
    assert_eq!(snapshot(&rejected.root), before);
}

fn deep_tree(depth: usize) -> Fixture {
    let fixture = Fixture::new();
    let mut chain = String::from("src");
    for _ in 0..depth {
        chain.push_str("/d");
        fixture.directory(&chain, 0o750);
    }
    fixture
}

fn wide_tree(files: usize, name_bytes: usize) -> Fixture {
    let fixture = Fixture::new();
    let fill = "x".repeat(name_bytes - 4);
    for index in 0..files {
        fixture.file(&format!("src/{index:04}{fill}"), &[], 0o600);
    }
    fixture
}

/// TREE-MIRROR R-walk-limit (durable invariant). An exhausted walk is a
/// refusal, not a short listing that would authorize reconciliation. Neither
/// batch count nor the exact buffer layout forms part of this assertion.
#[test]
fn walk_limits_refuse_without_making_a_partial_mirror() {
    for (fixture, budget) in [(deep_tree(64), "depth"), (wide_tree(8200, 255), "batch")] {
        let before = snapshot(&fixture.root);
        let observed = fixture.run(ARGS, b"");
        assert_exit(&observed, 4);
        let diagnostic = String::from_utf8_lossy(&observed.stderr);
        let prefix = format!("walk {budget} budget exhausted: src");
        assert_eq!(diagnostic.lines().count(), 1);
        assert!(diagnostic.starts_with(&prefix), "{diagnostic}");
        assert!(!fixture.root.join("dst").exists());
        assert_eq!(snapshot(&fixture.root), before);
        assert!(!observed.effect_trace.iter().any(is_mutation));
    }
}

/// TREE-MIRROR R-walk-limit control (durable invariant). The deepest
/// permitted directory still participates in a complete mirror.
#[test]
fn walks_under_the_depth_limit_still_mirror_completely() {
    check_success(&deep_tree(63), None);
}

/// TREE-MIRROR R-walk-limit control (durable invariant). Long names make
/// the success case span multiple data batches, without pinning batch count.
#[test]
fn walks_under_the_batch_limit_still_mirror_completely() {
    use ken_host::{CanonicalReplyV1 as Reply, ResourceBindingRole};

    let observed = check_success(&wide_tree(160, 255), None);
    let source = observed
        .effect_trace
        .iter()
        .find_map(|event| match (&event.request, &event.outcome) {
            (
                Request::FsOpenDirectory { path },
                Outcome::Success(Reply::ResourceAcquired { identity, .. }),
            ) if path.as_slice() == b"src" => Some(identity),
            _ => None,
        })
        .expect("opened source directory");
    let batches: Vec<_> = observed
        .effect_trace
        .iter()
        .filter(|event| {
            event.operation == Op::FsReadDirectoryBatch
                && event.resource_bindings.iter().any(|(role, identity)| {
                    *role == ResourceBindingRole::Target && identity == source
                })
        })
        .collect();
    assert!(batches.iter().filter(|event| {
        matches!(&event.outcome, Outcome::Success(Reply::DirectoryEntries(entries)) if !entries.is_empty())
    }).count() > 1, "source must span multiple entry batches");
    assert!(matches!(
        batches.last().map(|event| &event.outcome),
        Some(Outcome::Success(Reply::DirectoryEnd))
    ));
}

/// TREE-MIRROR AC-1 (durable invariant): the owned proof kernel-checks with
/// the same exact trusted identities as its providers. This says nothing
/// about which filesystem requests the host will admit.
#[test]
fn mirror_paths_confined_checks_without_new_trust() {
    use std::collections::BTreeSet;

    use ken_elaborator::ElabEnv;
    use ken_kernel::Decl;

    const MIRROR: &str = "Capability.Filesystem.TreeMirror";
    let roots = catalog_roots();
    let mut env = ElabEnv::new().expect("kernel and prelude");
    for provider in [
        "Capability.Filesystem.Path.Posix",
        "Core.Classes.LawfulClasses",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load provider {provider}: {error:?}"));
    }
    let inherited = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!inherited.is_empty(), "measuring the loaded prelude");
    let local = env
        .elaborate_module_from_roots(&roots, MIRROR)
        .expect("load TreeMirror and check its owned laws");
    let actual = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert_eq!(actual, inherited, "TreeMirror adds no trusted identity");
    assert!(local.iter().all(|id| !actual.contains(id)));
    for name in [
        "mirror_paths_confined",
        "confined_join",
        "mirror_reproduces_source",
        "mirror_refusals_hands_off",
    ] {
        let proof = env.globals[&format!("{MIRROR}.{name}")];
        assert!(local.contains(&proof), "{name} must be owned by {MIRROR}");
        assert!(matches!(
            env.env.lookup(proof),
            Some(Decl::Transparent { .. })
        ));
    }
    env.elaborate_file(
        "import Capability.Filesystem.TreeMirror (MirrorPathsConfined, mirror_paths_confined, MirrorReproducesSource, mirror_reproduces_source, MirrorRefusalsHandsOff, mirror_refusals_hands_off, confined_join, path_confined)\n\
         import Core.Classes.LawfulClasses (IsTrue)\n\
         import Data.Collections.Derived (list_append)\n\
         theorem check_plan_policy : MirrorPathsConfined = mirror_paths_confined\n\
         theorem check_pointwise_reproduction : MirrorReproducesSource = mirror_reproduces_source\n\
         theorem check_refusals_hands_off : MirrorRefusalsHandsOff = mirror_refusals_hands_off\n\
         theorem check_join (left : List (List UInt8)) (right : List (List UInt8)) :\n\
           IsTrue (path_confined left) → IsTrue (path_confined right) →\n\
           IsTrue (path_confined (list_append (List UInt8) left right)) = confined_join left right",
    )
    .expect("a public client can cite each checked law");
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        inherited
    );
}
