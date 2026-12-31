//! RT-FS-NAMES-FROM-AN-OPEN-FOLDER: a capability at a directory, at the dispatcher that both
//! executors share, with the real process host. Spec 38 §1.14.3 and 62 §3.3.

use std::path::Path;

use super::*;
use crate::{
    Authority, CapabilityDeniedV1, CapabilityTraceIdentity, FsOpenModeV1, HostDispatchReplyV1,
    NetClassV1, OwnerNumberV1, ResourceInputsV1, ResourceTableV1, ResourceTokenV1, RightSet,
    SemanticErrorV1, SocketAddressV1,
};

const RIGHTS: [RightSet; 9] = [
    RightSet::READ,
    RightSet::WRITE,
    RightSet::CREATE,
    RightSet::DELETE,
    RightSet::ENUMERATE,
    RightSet::METADATA,
    RightSet::CHANGE_MODE,
    RightSet::CHANGE_OWNER,
    RightSet::EXECUTE,
];

const EVERY_RIGHT: RightSet = RightSet::ALL.union(RightSet::EXECUTE);

/// Every right but `one`.
fn without(one: RightSet) -> RightSet {
    RightSet::from_bits(EVERY_RIGHT.bits() & !one.bits())
}

/// A folder with `d`, in which are the file `f`, the link `l`, the empty folder `e` and the
/// folder `s` with a file, and the grant of a program that was started in it.
struct World {
    folder: std::path::PathBuf,
    capabilities: CapabilityTableV1,
    revocation: RevocationDomain,
    resources: ResourceTableV1,
    program: CapabilityTokenV1,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn fill(folder: &Path) {
    for directory in ["d/e", "d/s"] {
        std::fs::create_dir_all(folder.join(directory)).unwrap();
    }
    for file in ["d/f", "d/s/f"] {
        std::fs::write(folder.join(file), file).unwrap();
    }
    std::os::unix::fs::symlink("f", folder.join("d/l")).unwrap();
}

impl World {
    fn new(authority: Authority, rights: RightSet) -> Self {
        static NUMBER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("ken-directory-grant-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&folder);
        fill(&folder);
        let root = RootPath::new(folder.to_str().unwrap()).unwrap();
        let root = crate::open_root(&root).unwrap();
        let identity = crate::metadata(&root).unwrap().identity;
        let identity = FsIdentity::Posix {
            device: identity.device,
            inode: identity.inode,
        };
        // It follows links, so a refusal of one is the inner capability's own.
        let policy = SymlinkPolicy::FollowWithinScope;
        let scope = crate::FsScope::root(rights, FsHandle::Posix(root), identity, policy);
        let names = crate::ResolverTableV1::parse_v1(b"127.0.0.1 n\n");
        let capability = Cap::mint_scoped(authority, "FS", scope)
            .with_declared_net_grant(&[NetClassV1::Loopback])
            .with_declared_resolver(std::sync::Arc::new(names));
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let program = capabilities.insert(CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("program".into()),
            capability,
            &mut revocation,
        ));
        Self {
            folder,
            capabilities,
            revocation,
            resources: ResourceTableV1::default(),
            program,
        }
    }

    fn dispatch(
        &mut self,
        operation: HostOpV1,
        capability: Option<CapabilityTokenV1>,
        resource: ResourceInputsV1,
        request: &CanonicalRequestV1,
    ) -> HostDispatchReplyV1 {
        let mut host = ProcessHost;
        dispatch_host_op_v1(
            &mut host,
            &self.capabilities,
            &self.revocation,
            &mut self.resources,
            operation,
            capability,
            resource,
            request,
        )
        .unwrap()
    }

    fn ask(
        &mut self,
        capability: CapabilityTokenV1,
        (operation, request): &(HostOpV1, CanonicalRequestV1),
    ) -> HostDispatchReplyV1 {
        self.dispatch(
            *operation,
            Some(capability),
            ResourceInputsV1::None,
            request,
        )
    }

    /// Opens the directory `path`.
    fn enter(&mut self, from: CapabilityTokenV1, path: &str) -> HostDispatchReplyV1 {
        self.ask(from, &enter(path))
    }

    /// Opens `d`, and gives the resource and the capability.
    fn entered(&mut self, path: &str) -> (ResourceTokenV1, CapabilityTokenV1) {
        let reply = self.enter(self.program, path);
        let resource = reply.resource_token.expect("the directory is entered");
        (resource, CapabilityTokenV1::of_directory(resource))
    }

    fn release(&mut self, resource: ResourceTokenV1) {
        let released = self.dispatch(
            HostOpV1::ResourceRelease,
            None,
            ResourceInputsV1::Target(resource),
            &CanonicalRequestV1::ResourceRelease,
        );
        assert_eq!(cause_of(&released), None);
    }
}

fn enter(path: &str) -> (HostOpV1, CanonicalRequestV1) {
    let path = path.as_bytes().to_vec();
    let request = CanonicalRequestV1::FsEnterDirectory { path, entry: false };
    (HostOpV1::FsEnterDirectory, request)
}

/// Why an operation failed.
fn cause_of(reply: &HostDispatchReplyV1) -> Option<FileErrorCauseV1> {
    match &reply.outcome {
        CanonicalOutcomeV1::Success(_) => None,
        CanonicalOutcomeV1::Error(SemanticErrorV1::File(error)) => Some(error.cause.clone()),
        CanonicalOutcomeV1::Error(SemanticErrorV1::Io(error)) => {
            Some(FileErrorCauseV1::Io(error.clone()))
        }
        CanonicalOutcomeV1::Error(other) => panic!("{other:?}"),
    }
}

fn lacks_a_right(reply: &HostDispatchReplyV1) -> bool {
    matches!(
        cause_of(reply),
        Some(FileErrorCauseV1::Capability(
            CapabilityDeniedV1::RightNotHeld { .. }
        ))
    )
}

const REVOKED: FileErrorCauseV1 = FileErrorCauseV1::Io(IoErrorIdentityV1::Revoked);

/// Every operation on a path, with its names in the folder `in_folder`, which is `d/` or
/// nothing, and the rights that it needs by 38 §1.12. Each succeeds on a new tree.
fn on_paths(in_folder: &str) -> Vec<(HostOpV1, CanonicalRequestV1, RightSet)> {
    use CanonicalRequestV1 as Request;
    let at = |name: &str| format!("{in_folder}{name}").into_bytes();
    let new = CreatePolicyV1::CreateNew;
    let bytes = b"new".to_vec();
    let make = RightSet::WRITE.union(RightSet::CREATE);
    let open = |mode, name| Request::FsOpen {
        path: at(name),
        mode,
    };
    vec![
        (
            HostOpV1::FsReadFile,
            Request::FsReadFile { path: at("f") },
            RightSet::READ,
        ),
        (
            HostOpV1::FsWriteFile,
            Request::FsWriteFile {
                path: at("n"),
                create_policy: new,
                bytes: bytes.clone(),
            },
            make,
        ),
        (
            HostOpV1::FsAppendFile,
            Request::FsAppendFile {
                path: at("f"),
                bytes,
            },
            make,
        ),
        (
            HostOpV1::FsMetadata,
            Request::FsMetadata { path: at("f") },
            RightSet::METADATA,
        ),
        (
            HostOpV1::FsReadLink,
            Request::FsReadLink { path: at("l") },
            RightSet::METADATA,
        ),
        (
            HostOpV1::FsOpenDirectory,
            Request::FsOpenDirectory { path: at("s") },
            RightSet::ENUMERATE,
        ),
        (
            HostOpV1::FsEnterDirectory,
            Request::FsEnterDirectory {
                path: at("s"),
                entry: true,
            },
            RightSet::METADATA,
        ),
        (
            HostOpV1::FsCreateDirectory,
            Request::FsCreateDirectory {
                path: at("n"),
                private: false,
            },
            RightSet::CREATE,
        ),
        (
            HostOpV1::FsRemoveFile,
            Request::FsRemoveFile { path: at("f") },
            RightSet::DELETE,
        ),
        (
            HostOpV1::FsRemoveDirectory,
            Request::FsRemoveDirectory {
                path: at("e"),
                recursive: false,
            },
            RightSet::DELETE,
        ),
        (
            HostOpV1::FsRename,
            Request::FsRename {
                source: at("f"),
                destination: at("n"),
            },
            RightSet::WRITE.union(RightSet::DELETE),
        ),
        (
            HostOpV1::FsCreateSymbolicLink,
            Request::FsCreateSymbolicLink {
                text: b"f".to_vec(),
                path: at("n"),
            },
            RightSet::CREATE,
        ),
        (
            HostOpV1::FsCreateHardLink,
            Request::FsCreateHardLink {
                existing: at("f"),
                path: at("n"),
            },
            RightSet::READ.union(make),
        ),
        (
            HostOpV1::FsSetTimes,
            Request::FsSetTimes {
                path: at("f"),
                accessed: crate::FileTimeV1::Now,
                modified: crate::FileTimeV1::Unchanged,
                entry: false,
            },
            RightSet::WRITE,
        ),
        (
            HostOpV1::FsChangeOwner,
            Request::FsChangeOwner {
                path: at("f"),
                owner: OwnerNumberV1::Unchanged,
                group: OwnerNumberV1::Unchanged,
                entry: false,
            },
            RightSet::CHANGE_OWNER,
        ),
        (
            HostOpV1::FsChangeMode,
            Request::FsChangeMode {
                path: at("f"),
                mode: 0o600,
                entry: false,
            },
            RightSet::CHANGE_MODE,
        ),
        (
            HostOpV1::FsOpen,
            open(FsOpenModeV1::Read, "f"),
            RightSet::READ,
        ),
        (
            HostOpV1::FsOpen,
            open(FsOpenModeV1::Metadata, "f"),
            RightSet::METADATA,
        ),
        (
            HostOpV1::FsOpen,
            open(FsOpenModeV1::WriteExisting, "f"),
            RightSet::WRITE,
        ),
        (
            HostOpV1::FsOpen,
            open(FsOpenModeV1::WriteCreate(new), "n"),
            make,
        ),
    ]
}

/// The operations that take a capability and no path in it.
fn on_no_path() -> Vec<(HostOpV1, CanonicalRequestV1)> {
    use CanonicalRequestV1 as Request;
    let address = || SocketAddressV1::Inet4 {
        octets: [127, 0, 0, 1],
        port: 0,
    };
    let change = crate::NicenessChangeV1::of(false, 0).unwrap();
    vec![
        (
            HostOpV1::ProcessPlanOpen,
            Request::ProcessPlanOpen {
                program: b"/bin/true".to_vec(),
            },
        ),
        (
            HostOpV1::ProcessChangeNiceness,
            Request::ProcessChangeNiceness { change },
        ),
        (
            HostOpV1::NetListen,
            Request::NetListen { address: address() },
        ),
        (
            HostOpV1::NetListenReusable,
            Request::NetListenReusable { address: address() },
        ),
        (
            HostOpV1::NetDatagramBind,
            Request::NetDatagramBind { address: address() },
        ),
        (
            HostOpV1::NetConnect,
            Request::NetConnect { address: address() },
        ),
        (
            HostOpV1::ResolveName,
            Request::ResolveName {
                name: b"n".to_vec(),
                port: 1,
            },
        ),
    ]
}

/// AC-4, seed `directory-bracket-preserves-each-held-right`. Promise class: durable invariant.
///
/// MEASURED: with the real host, every operation on a path, each on a new tree, under a grant
/// without one of the nine rights and under one with all: by the path from the program's root,
/// and by the name through the capability at the directory `d`. CLAIMED: through the
/// directory an operation is refused exactly where it is outside, and needs what 38 §1.12
/// says; and without the metadata right no directory is entered. THE GAP: a pair of rights
/// that is missing at once is not tried.
#[test]
fn a_directory_asks_for_the_same_rights_as_the_grant_that_opened_it() {
    let mut wrong = Vec::new();
    for taken in RIGHTS.into_iter().chain([RightSet::NONE]) {
        for (outside, inside) in on_paths("d/").into_iter().zip(on_paths("")) {
            let needs_it = taken != RightSet::NONE && outside.2.contains(taken);
            let mut world = World::new(AUTH_FULL_ACCESS, without(taken));
            let program = world.program;
            let by_path = world.ask(program, &(outside.0, outside.1.clone()));
            let mut world = World::new(AUTH_FULL_ACCESS, without(taken));
            let opened = world.enter(world.program, "d");
            assert_eq!(lacks_a_right(&opened), taken == RightSet::METADATA);
            let answers = match opened.resource_token {
                None => vec![by_path],
                Some(resource) => {
                    let inner = CapabilityTokenV1::of_directory(resource);
                    vec![by_path, world.ask(inner, &(inside.0, inside.1.clone()))]
                }
            };
            for (reply, place) in answers.iter().zip(["outside", "inside"]) {
                if lacks_a_right(reply) != needs_it || !needs_it && cause_of(reply).is_some() {
                    let (taken, asked) = (taken.bits(), &inside.1);
                    wrong.push(format!("{taken:#x} {place} {asked:?}: {:?}", reply.outcome));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Spec 38 §1.14.3 (`ReadOnly` is enough to open) and 62 §3.1. Promise class: durable
/// invariant.
///
/// MEASURED: with every right, but no authority or a partial one, whether `d` is entered, and
/// whether a file is read and one written through it. CLAIMED: opening needs partial
/// authority, and the directory has no more authority than the grant. THE GAP: the
/// other operations have the same check.
#[test]
fn a_directory_has_the_authority_of_the_grant_that_opened_it() {
    let insufficient = FileErrorCauseV1::Capability(CapabilityDeniedV1::AuthorityInsufficient);
    let mut world = World::new(AUTH_NO_ACCESS, EVERY_RIGHT);
    let refused = world.enter(world.program, "d");
    assert_eq!(cause_of(&refused), Some(insufficient.clone()));
    let mut world = World::new(AUTH_READ_ONLY, EVERY_RIGHT);
    let (_, inner) = world.entered("d");
    let requests = on_paths("");
    let mut ask = |number: usize| {
        let (operation, request, _) = &requests[number];
        (
            *operation,
            cause_of(&world.ask(inner, &(*operation, request.clone()))),
        )
    };
    assert_eq!(ask(0), (HostOpV1::FsReadFile, None));
    assert_eq!(ask(1), (HostOpV1::FsWriteFile, Some(insufficient)));
}

/// Seed `directory-bracket-refuses-links-below-its-root`. Promise class: durable invariant.
///
/// MEASURED: under a grant that follows links: reading through a link in `d`, by the path from
/// the program's root and by the name through the capability at `d`, and through a second
/// capability opened at `.` under that one. CLAIMED: a directory follows no link, whatever its
/// grant does. THE GAP: the other operations on a path take the same walk.
#[test]
fn a_directory_follows_no_link_under_a_grant_that_does() {
    let mut world = World::new(AUTH_FULL_ACCESS, EVERY_RIGHT);
    let read = |path: &str| {
        let path = path.as_bytes().to_vec();
        (HostOpV1::FsReadFile, CanonicalRequestV1::FsReadFile { path })
    };
    let program = world.program;
    assert_eq!(cause_of(&world.ask(program, &read("d/l"))), None);
    let refused = Some(FileErrorCauseV1::Capability(CapabilityDeniedV1::SymlinkDenied));
    let (_, inner) = world.entered("d");
    assert_eq!(cause_of(&world.ask(inner, &read("l"))), refused);
    let deeper = world.enter(inner, ".").resource_token.unwrap();
    let deeper = CapabilityTokenV1::of_directory(deeper);
    assert_eq!(cause_of(&world.ask(deeper, &read("f"))), None);
    assert_eq!(cause_of(&world.ask(deeper, &read("l"))), refused);
}

/// Seed `directory-bracket-removes-execute-and-net`. Promise class: durable authority
/// invariant.
///
/// MEASURED: each operation that takes a capability and no path, through the capability at a
/// directory; and through that of the program, which has the right to run programs, the
/// loopback class and a table of names. CLAIMED: a directory gives none of the three. THE
/// GAP: of the classes of addresses only one is granted.
#[test]
fn a_directory_runs_no_program_and_opens_no_socket() {
    let mut world = World::new(AUTH_FULL_ACCESS, EVERY_RIGHT);
    let (_, inner) = world.entered("d");
    let denied = Some(FileErrorCauseV1::Io(IoErrorIdentityV1::CapabilityDenied));
    for asked in on_no_path() {
        let refused = world.ask(inner, &asked);
        assert_eq!(cause_of(&refused), denied, "{:?}", asked.1);
        assert_eq!(refused.resource_token, None);
        let program = world.program;
        let control = cause_of(&world.ask(program, &asked));
        // Nobody listens at port 0, so to connect there fails for that.
        assert_ne!(control, denied, "{:?}", asked.1);
    }
}

/// Seed `directory-bracket-revokes-returned-capability-after-slot-reuse`. Promise class:
/// durable invariant (38 §1.14.3, 62 §3.3).
///
/// MEASURED: the capability of a closed directory, for every operation that takes one, after
/// another directory got the same place in the table; that one beside it; and an operation
/// that names no live directory at all. That the operations are all of them is compared with
/// the host's inventory. CLAIMED: a capability ends with its directory, before any right is
/// asked for, and never stands for another one. THE GAP: a place is retired, not reused,
/// after 2^32 directories; that is a row of the table's own.
#[test]
fn a_closed_directory_is_revoked_also_when_its_slot_is_reused() {
    // Without a right an operation would be refused for that.
    let mut world = World::new(AUTH_FULL_ACCESS, RightSet::METADATA);
    let (first, late) = world.entered("d");
    let metadata = (
        HostOpV1::FsMetadata,
        CanonicalRequestV1::FsMetadata {
            path: b"f".to_vec(),
        },
    );
    assert_eq!(cause_of(&world.ask(late, &metadata)), None);
    world.release(first);
    let (second, live) = world.entered("d/s");
    let slot = |token: ResourceTokenV1| token.erased_identity() as u32;
    assert_eq!(
        slot(first),
        slot(second),
        "the second directory has the first one's place"
    );
    let paths = on_paths("")
        .into_iter()
        .map(|(operation, request, _)| (operation, request));
    let every: Vec<_> = paths.chain(on_no_path()).collect();
    for asked in &every {
        let reply = world.ask(late, asked);
        assert_eq!(cause_of(&reply), Some(REVOKED), "{:?}", asked.1);
    }
    let asked: std::collections::BTreeSet<_> = every.iter().map(|asked| asked.0).collect();
    let takes_one = |operation: &HostOpV1| operation.takes_capability_operand();
    assert_eq!(asked, HostOpV1::ALL.into_iter().filter(takes_one).collect());
    assert_eq!(cause_of(&world.ask(live, &metadata)), None);

    // A token that no directory was given.
    let token = |identity| {
        CapabilityTokenV1::from_erased_identity(identity | crate::DIRECTORY_CAPABILITY_BIT_V1)
    };
    let malformed = FileErrorCauseV1::Capability(CapabilityDeniedV1::MalformedCapability);
    for forged in [7, 1 << 32 | 7, second.erased_identity() + (1 << 32)] {
        assert_eq!(
            cause_of(&world.ask(token(forged), &metadata)),
            Some(malformed.clone())
        );
    }
    // An open file or a listed directory is no capability.
    let mut world = World::new(AUTH_FULL_ACCESS, EVERY_RIGHT);
    for opens in [5, 16] {
        let (operation, request, _) = on_paths("d/").swap_remove(opens);
        let program = world.program;
        let opened = world
            .ask(program, &(operation, request))
            .resource_token
            .unwrap();
        let reply = world.ask(token(opened.erased_identity()), &metadata);
        assert_eq!(cause_of(&reply), Some(malformed.clone()));
    }
}

/// Spec 38 §1.14.3 and 62 §4. Promise class: durable invariant.
///
/// MEASURED: a directory opened under the program's grant, and one under that, before and
/// after the program's grant is revoked; that both can still be closed; the names of the
/// three capabilities in a trace; and the number of nodes in the domain. CLAIMED: revoking a
/// grant revokes every directory opened under it, a directory needs no node of its own, and
/// a reader of a trace can tell the capabilities apart. THE GAP: no program can revoke.
#[test]
fn revoking_the_grant_revokes_the_directories_under_it() {
    let mut world = World::new(AUTH_FULL_ACCESS, EVERY_RIGHT);
    let nodes = world.revocation.node_count();
    let (outer, outer_capability) = world.entered("d");
    let reply = world.enter(outer_capability, "s");
    let inner = reply.resource_token.unwrap();
    let inner_capability = CapabilityTokenV1::of_directory(inner);
    let read = (
        HostOpV1::FsReadFile,
        CanonicalRequestV1::FsReadFile {
            path: b"f".to_vec(),
        },
    );
    let name = |reply: &HostDispatchReplyV1| reply.capability_identity.clone().unwrap().0;
    let through_outer = world.ask(outer_capability, &read);
    let through_inner = world.ask(inner_capability, &read);
    let text = |text: &[u8]| CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(text.to_vec()));
    assert_eq!(through_outer.outcome, text(b"d/f"));
    assert_eq!(through_inner.outcome, text(b"d/s/f"));
    assert_eq!(name(&reply), "program/1");
    assert_eq!(name(&through_outer), "program/1");
    assert_eq!(name(&through_inner), "program/1/2");
    assert_eq!(world.revocation.node_count(), nodes);
    let grant = world.capabilities.resolve(world.program).unwrap().clone();
    assert!(grant.revoke(&mut world.revocation));
    for capability in [world.program, outer_capability, inner_capability] {
        assert_eq!(cause_of(&world.ask(capability, &read)), Some(REVOKED));
    }
    world.release(inner);
    world.release(outer);
}

/// Spec 38 §1.14.3. Promise class: durable invariant.
///
/// MEASURED: how many descriptors lead to `d` before, while and after a directory is held,
/// where the capability is used in between, and after all that is left is closed at the end of
/// a run. CLAIMED: the table alone holds the directory, so a capability that a program keeps
/// holds nothing open. THE GAP: that both executors release it is a row of `ken-cli`.
#[test]
fn only_the_table_holds_the_directory() {
    let open = |world: &World| {
        let folder = std::fs::canonicalize(world.folder.join("d")).unwrap();
        std::fs::read_dir("/proc/self/fd")
            .unwrap()
            .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
            .filter(|target| *target == folder)
            .count()
    };
    let mut world = World::new(AUTH_FULL_ACCESS, EVERY_RIGHT);
    assert_eq!(open(&world), 0);
    let (resource, capability) = world.entered("d");
    let metadata = (
        HostOpV1::FsMetadata,
        CanonicalRequestV1::FsMetadata {
            path: b".".to_vec(),
        },
    );
    assert_eq!(cause_of(&world.ask(capability, &metadata)), None);
    assert_eq!(open(&world), 1);
    world.release(resource);
    assert_eq!(open(&world), 0);
    world.entered("d");
    assert_eq!(open(&world), 1);
    let settled = world.resources.finalize_all_with(&mut ProcessHost);
    assert_eq!(settled.len(), 1);
    assert_eq!(open(&world), 0);
}

/// Spec 38 §1.14.3. Promise class: durable invariant.
///
/// MEASURED: both ways of opening `d`, where a link to `d/s` takes its place after the walk.
/// CLAIMED: a link that the walk did not see is no directory, so nothing behind it is opened.
/// THE GAP: the test makes the change at the moment another process could.
#[test]
fn a_link_that_comes_after_the_walk_is_not_entered() {
    for entry in [false, true] {
        let mut world = World::new(AUTH_FULL_ACCESS, EVERY_RIGHT);
        let folder = world.folder.clone();
        let change = move || {
            std::fs::rename(folder.join("d"), folder.join("was")).unwrap();
            std::os::unix::fs::symlink("was/s", folder.join("d")).unwrap();
        };
        let program = world.program;
        let request = CanonicalRequestV1::FsEnterDirectory {
            path: b"d".to_vec(),
            entry,
        };
        let reply = with_change_after_walk_v1(change, || {
            world.ask(program, &(HostOpV1::FsEnterDirectory, request))
        });
        let no_directory = FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory);
        assert_eq!(cause_of(&reply), Some(no_directory), "entry: {entry}");
        assert_eq!(reply.resource_token, None);
    }
}

/// Promise class: normative compatibility vector.
///
/// MEASURED: what the decoder makes of a request for a directory with each word for `entry`,
/// and of a record of another size. CLAIMED: the path and the flag arrive as they are, or
/// there is no request. THE GAP: that the compiler emits these words is a row of `ken-cli`.
#[test]
fn the_words_of_a_directory_request_are_decoded() {
    let path = b"d";
    let decoded = |entry: u64, less: usize| {
        let request = FsEnterDirectoryRequestV1 {
            capability: 1,
            path: SliceV1 {
                data: path.as_ptr(),
                len: path.len(),
            },
            entry,
        };
        let size = std::mem::size_of::<FsEnterDirectoryRequestV1>() - less;
        let request = std::ptr::from_ref(&request).cast();
        // SAFETY: the record and the slice in it live through the call.
        unsafe { decode_native_request_v1(HostOpV1::FsEnterDirectory, request, size) }
            .map(|(_, _, request)| request)
    };
    for (word, entry) in [(0, false), (1, true)] {
        let request = CanonicalRequestV1::FsEnterDirectory {
            path: path.to_vec(),
            entry,
        };
        assert_eq!(decoded(word, 0), Ok(request));
    }
    assert_eq!(decoded(2, 0), Err(-1));
    assert!(decoded(0, 8).is_err());
}
