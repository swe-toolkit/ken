//! Audited host-ABI boundary for Ken's Linux runtime.
//!
//! This crate is a tested and target-validated TCB extension around `rustix`;
//! its host guarantees are never Ken proofs. PX16 adds one separately confined
//! libc/NSS account-database lookup for effective-user home roots. Dependency
//! types, raw pointers, and descriptors stay private. The kernel is unaffected
//! and retains its own unsafe-code ban.
//! PX14 also snapshots `rustix::process::geteuid` once at startup; that root
//! posture is discriminator-tested runtime evidence, never a confinement proof.
//! The generated target manifest dual-sources the numeric filesystem ABI from
//! `linux-raw-sys` and a target-qualified system-header observer. A mismatch
//! fails the build closed. This is tested/validated host evidence, never a Ken
//! proof.
//!
//! Ken's sole supported entrypoint is the standard-Rust `ken` binary. Rust's
//! standard runtime ignores SIGPIPE before `main`, including in Rust test
//! binaries, so console writes surface a broken pipe as an I/O error. Ken does
//! not support `cdylib`, `staticlib`, C embedding, or a `#[unix_sigpipe]`
//! opt-out. The supported produced linked artifact is C-started, so its private
//! `abi_v1` host context re-establishes the same process-lifetime posture before
//! calling Ken; no general C embedding API is exposed.

#![deny(unsafe_code)]

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod abi_v1;
mod account_db_v1;
pub mod capability;
mod effect_v1;
mod effect_wire;
mod environment_v1;
#[cfg(target_os = "linux")]
mod facility_v1;
mod file_time_v1;
mod owner_number_v1;
#[cfg(target_os = "linux")]
mod look_v1;
mod mapping_v1;
#[cfg(target_os = "linux")]
mod net_v1;
mod niceness_v1;
mod path_walk_v1;
mod reached_v1;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod process_v1;
#[cfg(target_os = "linux")]
mod resolve_v1;
#[cfg(target_os = "linux")]
mod resource_close_v1;
mod revocation_v1;
#[cfg(target_os = "linux")]
mod system_v1;

pub use abi_v1::{
    EffectiveUidSnapshotV1, FileMetadataReplyV1, RootExecutionDeniedV1, admit_root_execution,
    enter_directory_v1, file_metadata_reply_record_v1,
    ken_host_invocation_v1_finish_with_capacity,
    ken_host_invocation_v1_finish_with_integrity, ken_host_invocation_v1_record_region_end,
    ken_host_invocation_v1_replies, observe_effective_uid_v1, ReplyArenaV1,
};
pub use capability::*;
pub use effect_v1::*;
pub use file_time_v1::FileTimeV1;
pub use owner_number_v1::{OwnerIdV1, OwnerNumberV1};
#[cfg(target_os = "linux")]
pub use net_v1::{
    DatagramReceivedV1, DatagramSocketV1, SocketAddressV1, SocketFamilyV1, StreamOptionV1,
    DATAGRAM_PAYLOAD_MAX_V1,
};
pub use niceness_v1::{NicenessChangeV1, NicenessV1, change_niceness_v1, niceness_v1};
pub use path_walk_v1::{
    HeldTreeV1, LastLinkV1, LeafSuffixV1, LinkTreeV1, LinkV1, MAX_LINKS_V1, OperandV1, ResolvedV1,
    StepV1, WalkFromV1, may_follow_link_v1, walk_scoped_v1,
};
pub use reached_v1::{append_reached_v1, open_reached_v1, write_reached_v1};
#[cfg(target_os = "linux")]
pub use resolve_v1::{
    load_resolver_table_v1, resolve_name_v1, resolver_name_is_valid_v1, ResolverGrantV1,
    ResolverTableV1, RESOLVER_NAME_MAX_BYTES_V1, RESOLVER_TABLE_MAX_BYTES_V1,
};
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub use process_v1::{ChildExitV1, ChildProcessV1, ChildStdioV1, SpawnPlanV1};
pub use effect_wire::*;
pub use environment_v1::environment_pairs_v1;
#[cfg(target_os = "linux")]
pub use system_v1::{
    ProcessIdentityV1, SystemNamesV1, SystemProcessorsV1, process_identity_v1, system_names_v1,
    system_processors_v1,
};
pub use account_db_v1::{
    AccountKeyV1, AccountV1, GroupAccountV1, UserAccountV1, group_account_v1, user_account_v1,
    user_groups_v1,
};
pub use revocation_v1::RevocationDomain;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DependencyIdentity {
    pub name: &'static str,
    pub version: &'static str,
    pub checksum: &'static str,
    pub features: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbiFact {
    pub name: &'static str,
    pub value: u64,
}

/// **`ABI-M1` `D0` -- the sealed ABI fact-family set.**
///
/// The v1 manifest carried 23 facts in one flat list whose family structure was
/// real but unenforced: a new fact joined silently, exactly the shape `ABI-R3`
/// removed from the operation inventory one layer down.
///
/// This enum is the single source for that structure. It lives HERE, not in
/// `build.rs`, and that placement is the load-bearing part -- see
/// [`AbiFamily::next_in_inventory`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum AbiFamily {
    TargetIdentity,
    OpenFlags,
    AtFlags,
    Mode,
    SyscallNumber,
    Errno,
}

impl AbiFamily {
    const FIRST: Self = Self::TargetIdentity;

    /// The successor of one family, or `None` at the end.
    ///
    /// Exhaustive, no wildcard: adding an `AbiFamily` variant without threading
    /// it here is `error[E0004]`. This is `HostOpV1::next_in_inventory`
    /// (`ABI-R3`) applied to the manifest's family axis.
    const fn next_in_inventory(self) -> Option<Self> {
        match self {
            Self::TargetIdentity => Some(Self::OpenFlags),
            Self::OpenFlags => Some(Self::AtFlags),
            Self::AtFlags => Some(Self::Mode),
            Self::Mode => Some(Self::SyscallNumber),
            Self::SyscallNumber => Some(Self::Errno),
            Self::Errno => None,
        }
    }

    pub const COUNT: usize = {
        let mut count = 1usize;
        let mut current = Self::FIRST;
        loop {
            match current.next_in_inventory() {
                Some(next) => {
                    count += 1;
                    current = next;
                }
                None => break,
            }
        }
        count
    };

    /// Every family, derived by walking the chain -- never a hand-written array.
    pub const ALL: [Self; Self::COUNT] = {
        let mut all = [Self::FIRST; Self::COUNT];
        let mut index = 1usize;
        let mut current = Self::FIRST;
        loop {
            match current.next_in_inventory() {
                Some(next) => {
                    all[index] = next;
                    current = next;
                    index += 1;
                }
                None => break,
            }
        }
        all
    };

    /// The canonical spelling `build.rs` emits and the manifest hashes over.
    ///
    /// Exhaustive, no wildcard: a new family must be named explicitly.
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::TargetIdentity => "target_identity",
            Self::OpenFlags => "open_flags",
            Self::AtFlags => "at_flags",
            Self::Mode => "mode",
            Self::SyscallNumber => "syscall_number",
            Self::Errno => "errno",
        }
    }
}

/// One family's projection: its facts, its facility ABI version, and the
/// canonical hash that composes into the whole-manifest hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbiFamilyProjection {
    pub family: AbiFamily,
    pub facility_version: u32,
    pub facts: &'static [AbiFact],
    pub projection_hash: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetAbi {
    pub schema_version: u32,
    pub target: &'static str,
    pub target_os: &'static str,
    /// The target architecture used by the target-identity family projection.
    pub target_arch: &'static str,
    /// The target byte order used by the target-identity family projection.
    pub target_endianness: &'static str,
    pub backend: &'static str,
    pub dependencies: &'static [DependencyIdentity],
    pub fact_count: usize,
    pub facts: &'static [AbiFact],
    /// **`ABI-M1` `D1`** -- the per-family projections whose hashes compose
    /// into `manifest_hash`. `facts` is retained as the flat view; `families`
    /// is the structured one the v2 hash is built from.
    pub families: &'static [AbiFamilyProjection],
    pub manifest_hash: [u8; 32],
}

include!(concat!(env!("OUT_DIR"), "/target_abi.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetAbiIdentityError {
    BackendUnavailable,
    HashMismatch,
}

impl std::fmt::Display for TargetAbiIdentityError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BackendUnavailable => formatter.write_str("target ABI backend is unavailable"),
            Self::HashMismatch => formatter.write_str("target ABI manifest hash mismatch"),
        }
    }
}

impl std::error::Error for TargetAbiIdentityError {}

/// Validates an artifact's compiled-in ABI identity before it enters the host
/// boundary. An unavailable or mismatched identity always fails closed.
pub fn assert_target_abi_identity(artifact_hash: [u8; 32]) -> Result<(), TargetAbiIdentityError> {
    if TARGET_ABI.backend != "linux_raw" {
        return Err(TargetAbiIdentityError::BackendUnavailable);
    }
    if artifact_hash != TARGET_ABI_MANIFEST_HASH {
        return Err(TargetAbiIdentityError::HashMismatch);
    }
    Ok(())
}

fn assert_current_target_abi() -> HostResult<()> {
    assert_target_abi_identity(TARGET_ABI_MANIFEST_HASH)
        .map_err(|error| io::Error::new(io::ErrorKind::Unsupported, error.to_string()).into())
}

/// The one reading of a Linux file type. Every case is listed, so a type this
/// host learns to name cannot stay `Other` by omission.
#[cfg(target_os = "linux")]
fn node_kind_from_file_type(kind: rustix::fs::FileType) -> FsNodeKindV1 {
    use rustix::fs::FileType;
    match kind {
        FileType::RegularFile => FsNodeKindV1::File,
        FileType::Directory => FsNodeKindV1::Directory,
        FileType::Symlink => FsNodeKindV1::Symlink,
        FileType::Fifo => FsNodeKindV1::Fifo,
        FileType::Socket => FsNodeKindV1::Socket,
        FileType::BlockDevice => FsNodeKindV1::BlockDevice,
        FileType::CharacterDevice => FsNodeKindV1::CharDevice,
        FileType::Unknown => FsNodeKindV1::Other,
    }
}

/// Convert a single Linux status record without consulting any other source.
#[cfg(target_os = "linux")]
pub fn file_metadata_from_statx(status: &rustix::fs::Statx) -> io::Result<FileMetadataV1> {
    use rustix::fs::{FileType, StatxFlags as F, StatxTimestamp};
    let mask = F::from_bits_retain(status.stx_mask);
    if !mask.contains(F::SIZE | F::TYPE) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "statx did not supply size and type",
        ));
    }
    let time = |bit, value: StatxTimestamp| {
        if !mask.contains(bit) {
            Ok(None)
        } else if value.tv_nsec >= 1_000_000_000 {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "invalid statx timestamp nanoseconds",
            ))
        } else {
            Ok(Some(
                i128::from(value.tv_sec) * 1_000_000_000 + i128::from(value.tv_nsec),
            ))
        }
    };
    let kind = node_kind_from_file_type(FileType::from_raw_mode(status.stx_mode.into()));
    // Linux defines the special-file numbers only for a device node, and 0:0
    // is a real number there, so any other kind has none.
    let special = matches!(kind, FsNodeKindV1::BlockDevice | FsNodeKindV1::CharDevice);
    Ok(FileMetadataV1 {
        size: status.stx_size,
        kind,
        mode: mask
            .contains(F::MODE)
            .then_some(u64::from(status.stx_mode & 0o7777)),
        links: mask
            .contains(F::NLINK)
            .then_some(u64::from(status.stx_nlink)),
        device_major: u64::from(status.stx_dev_major),
        device_minor: u64::from(status.stx_dev_minor),
        inode: mask.contains(F::INO).then_some(status.stx_ino),
        modified: time(F::MTIME, status.stx_mtime)?,
        changed: time(F::CTIME, status.stx_ctime)?,
        accessed: time(F::ATIME, status.stx_atime)?,
        born: time(F::BTIME, status.stx_btime)?,
        owner: mask.contains(F::UID).then_some(u64::from(status.stx_uid)),
        group: mask.contains(F::GID).then_some(u64::from(status.stx_gid)),
        blocks: mask.contains(F::BLOCKS).then_some(status.stx_blocks),
        block_size: u64::from(status.stx_blksize),
        special_major: special.then_some(u64::from(status.stx_rdev_major)),
        special_minor: special.then_some(u64::from(status.stx_rdev_minor)),
    })
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use crate::look_v1::{looked, reported_kind, Look};
    use rustix::fd::OwnedFd;
    use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};

    /// A held entry. The descriptor is kept as a `File`, whose operations take
    /// `&File`, so none of them duplicates it: a duplicate can be refused
    /// after an open has already emptied the file.
    #[derive(Debug)]
    pub(super) struct Handle(pub(super) Arc<File>);

    /// Unique descriptor owner for a dynamically acquired resource. Unlike
    /// `Handle`, this is deliberately neither cloneable nor reference-counted.
    #[derive(Debug)]
    pub(super) struct ResourceHandle(pub(super) File);

    impl Clone for Handle {
        fn clone(&self) -> Self {
            Self(self.0.clone())
        }
    }

    impl From<OwnedFd> for Handle {
        fn from(fd: OwnedFd) -> Self {
            Self(Arc::new(fd.into()))
        }
    }

    /// Hold a root directory without opening it for reading. A root that is
    /// not a directory is `ENOTDIR` here, as a root suffix already is, and
    /// `O_DIRECTORY` also mounts an automount point, which `O_PATH` alone
    /// leaves unmounted.
    fn hold_directory(path: &Path) -> io::Result<OwnedFd> {
        fs::openat(
            fs::CWD,
            path,
            OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(io::Error::from)
    }

    pub(super) fn open_root(path: &RootPath) -> io::Result<Handle> {
        hold_directory(path.as_path()).map(Handle::from)
    }

    fn directory_identity(directory: impl rustix::fd::AsFd) -> io::Result<(u32, u32, u64)> {
        let status = statx_checked(directory, "", AtFlags::EMPTY_PATH, fs::StatxFlags::INO)?;
        Ok((status.stx_dev_major, status.stx_dev_minor, status.stx_ino))
    }

    /// `.` needs search permission on the working directory itself; its
    /// spelling needs it on every parent instead. The spelling can be moved
    /// between reading and opening it, so what it opens is accepted only when
    /// it is the working directory, whose identity needs no permission.
    pub(super) fn open_process_cwd() -> io::Result<Handle> {
        let refused = match hold_directory(Path::new(".")) {
            Ok(fd) => return Ok(fd.into()),
            Err(error) => error,
        };
        let Ok(held) = std::env::current_dir().and_then(|path| hold_directory(&path)) else {
            return Err(refused);
        };
        if directory_identity(&held)? == directory_identity(fs::CWD)? {
            Ok(held.into())
        } else {
            Err(refused)
        }
    }

    /// The flags of every leaf open.
    fn open_flags(request: OpenRequest) -> OFlags {
        let flags = match request {
            OpenRequest::Read => OFlags::RDONLY | OFlags::NOFOLLOW,
            OpenRequest::ReadDirectory => OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW,
            OpenRequest::Metadata => OFlags::PATH | OFlags::NOFOLLOW,
            OpenRequest::MetadataDirectory => OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW,
            OpenRequest::ReadWrite => OFlags::RDWR | OFlags::NOFOLLOW,
            OpenRequest::CreateNew | OpenRequest::CreateNewPrivate => {
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW
            }
            OpenRequest::CreateOrTruncate => {
                OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC | OFlags::NOFOLLOW
            }
            OpenRequest::CreateOrKeep => OFlags::WRONLY | OFlags::CREATE | OFlags::NOFOLLOW,
            OpenRequest::WriteExisting => OFlags::WRONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW,
            OpenRequest::AppendOrCreate => {
                OFlags::WRONLY | OFlags::CREATE | OFlags::APPEND | OFlags::NOFOLLOW
            }
        }
        .union(OFlags::CLOEXEC);
        if flags.intersects(OFlags::PATH | OFlags::DIRECTORY) {
            return flags;
        }
        // A program that opens a terminal does not get it as its controlling
        // terminal. The opens above cannot do that.
        flags.union(OFlags::NOCTTY)
    }

    /// `WriteExisting` does not wait in its open, for the reader of a FIFO. The
    /// transfers of a resource do, so the flag ends here.
    fn waiting(fd: OwnedFd, request: OpenRequest) -> io::Result<OwnedFd> {
        if request == OpenRequest::WriteExisting {
            let flags = fs::fcntl_getfl(&fd)?;
            fs::fcntl_setfl(&fd, flags.difference(OFlags::NONBLOCK))?;
        }
        Ok(fd)
    }

    /// The mode of a file that the open creates, before the umask. It is an
    /// argument of the open, so a private file is never open to anyone else.
    fn creation_mode(request: OpenRequest) -> Mode {
        match request {
            OpenRequest::CreateNewPrivate => Mode::from_raw_mode(0o600),
            _ => Mode::from_raw_mode(0o666),
        }
    }

    pub(super) fn open_at(
        parent: &Handle,
        leaf: &PathComponent,
        request: OpenRequest,
    ) -> io::Result<Handle> {
        fs::openat(
            &*parent.0,
            leaf.as_bytes(),
            open_flags(request),
            creation_mode(request),
        )
        .map(Handle::from)
        .map_err(io::Error::from)
    }

    pub(super) fn probe_directory_at(parent: &Handle, leaf: &PathComponent) -> io::Result<()> {
        fs::openat(
            &*parent.0,
            leaf.as_bytes(),
            OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o666),
        )
        .map(drop)
        .map_err(io::Error::from)
    }

    /// `.` looked up in a held directory, held as well.
    pub(super) fn hold_own_entry(directory: &Handle) -> io::Result<Handle> {
        fs::openat(
            &*directory.0,
            c".",
            open_flags(OpenRequest::MetadataDirectory),
            Mode::empty(),
        )
        .map(Handle::from)
        .map_err(io::Error::from)
    }

    /// `..` looked up in a held directory, held as well.
    pub(super) fn hold_parent(directory: &Handle) -> io::Result<Handle> {
        fs::openat(
            &*directory.0,
            c"..",
            open_flags(OpenRequest::MetadataDirectory),
            Mode::empty(),
        )
        .map(Handle::from)
        .map_err(io::Error::from)
    }

    pub(super) fn is_on_proc(directory: &Handle) -> io::Result<bool> {
        let system = fs::fstatfs(&*directory.0).map_err(io::Error::from)?;
        Ok(system.f_type == fs::PROC_SUPER_MAGIC)
    }

    /// What the link at `leaf` leads to, held. This is the one open that follows a
    /// link, so only a walk that may go anywhere calls it.
    pub(super) fn hold_through_link(
        directory: &Handle,
        leaf: &PathComponent,
        directory_leaf: bool,
    ) -> io::Result<Handle> {
        let mut flags = OFlags::PATH | OFlags::CLOEXEC;
        if directory_leaf {
            flags |= OFlags::DIRECTORY;
        }
        fs::openat(&*directory.0, leaf.as_bytes(), flags, Mode::empty())
            .map(Handle::from)
            .map_err(io::Error::from)
    }

    /// The held entry opened as `request` says, by way of `/proc/self/fd`, which
    /// leads to the entry itself, also if it has no name. It exists, so nothing is
    /// created.
    pub(super) fn open_held(handle: &Handle, request: OpenRequest) -> io::Result<OwnedFd> {
        if matches!(request, OpenRequest::CreateNew | OpenRequest::CreateNewPrivate) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::openat(
            fs::CWD,
            crate::facility_v1::proc_self_fd_path(&*handle.0)?,
            open_flags(request).difference(OFlags::NOFOLLOW | OFlags::CREATE),
            Mode::empty(),
        )
        .map_err(io::Error::from)
        .and_then(|fd| waiting(fd, request))
    }

    pub(super) fn holds_fifo(handle: &Handle) -> io::Result<bool> {
        use std::os::unix::fs::FileTypeExt;
        Ok(handle.0.metadata()?.file_type().is_fifo())
    }

    /// Whether `leaf` names a FIFO; a missing entry does not. The entry is only
    /// held, so this needs no permission on it and does not wait for a reader.
    pub(super) fn is_fifo_at(parent: &Handle, leaf: &PathComponent) -> io::Result<bool> {
        match open_at(parent, leaf, OpenRequest::Metadata) {
            Ok(held) => holds_fifo(&held),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(super) fn open_resource_at(
        parent: &Handle,
        leaf: &PathComponent,
        request: OpenRequest,
    ) -> io::Result<ResourceHandle> {
        fs::openat(
            &*parent.0,
            leaf.as_bytes(),
            open_flags(request),
            creation_mode(request),
        )
        .map_err(io::Error::from)
        .and_then(|fd| waiting(fd, request))
        .map(|fd| ResourceHandle(fd.into()))
    }

    pub(super) fn refuse_held_link(held: ResourceHandle) -> io::Result<ResourceHandle> {
        let held = File::from(held.0);
        if held.metadata()?.is_symlink() {
            return Err(io::Error::from_raw_os_error(libc::EACCES));
        }
        Ok(ResourceHandle(held.into()))
    }

    /// `openat(handle, ".", O_RDONLY | O_DIRECTORY)`: the handle's own
    /// directory, freshly opened. `.` is the handle's self entry, so no path
    /// component is resolved and no symlink can be followed.
    fn reopen_directory_fd(handle: &Handle) -> io::Result<OwnedFd> {
        fs::openat(
            &*handle.0,
            ".",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(io::Error::from)
    }

    pub(super) fn reopen_directory(handle: &Handle) -> io::Result<Handle> {
        reopen_directory_fd(handle).map(Handle::from)
    }

    pub(super) fn reopen_directory_resource(handle: &Handle) -> io::Result<ResourceHandle> {
        reopen_directory_fd(handle).map(|fd| ResourceHandle(fd.into()))
    }

    /// The held directory itself as a resource, only to describe it.
    pub(super) fn hold_directory_resource(handle: &Handle) -> io::Result<ResourceHandle> {
        handle.0.try_clone().map(ResourceHandle)
    }

    /// The duplicate is close-on-exec and its number is 3 or higher, so closing
    /// it leaves the stream open, and it can never stand for a stream itself.
    pub(super) fn hold_standard_stream(stream: ConsoleStreamV1) -> io::Result<ResourceHandle> {
        use std::os::fd::AsFd;
        let held = match stream {
            ConsoleStreamV1::Stdin => io::stdin().as_fd().try_clone_to_owned(),
            ConsoleStreamV1::Stdout => io::stdout().as_fd().try_clone_to_owned(),
            ConsoleStreamV1::Stderr => io::stderr().as_fd().try_clone_to_owned(),
        };
        held.map(|fd| ResourceHandle(fd.into()))
    }

    pub(super) fn readlink_at(parent: &Handle, leaf: &PathComponent) -> io::Result<Vec<u8>> {
        fs::readlinkat(&*parent.0, leaf.as_bytes(), Vec::new())
            .map(|path| path.into_bytes())
            .map_err(io::Error::from)
    }

    /// The link at `leaf`: its text, its owner, and the mode and owner of the
    /// directory that holds it. Text and owner come from one held descriptor,
    /// so both describe the same link.
    ///
    /// `None` means that there is no entry, or that it is no link. Every
    /// failure to find out is an error. The held entry itself says whether it
    /// is a link, because the error of a text read does not: `ENOENT` is the
    /// answer for an entry that is no link, and also for the `cwd` of an ended
    /// process in `/proc`, which is one.
    pub(super) fn held_link_at(
        parent: &Handle,
        leaf: &PathComponent,
    ) -> io::Result<Option<HeldLink>> {
        let held = match looked(Look::Hold, open_at(parent, leaf, OpenRequest::Metadata)) {
            Ok(held) => held,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        if !looked(Look::Kind, held.0.metadata())?.is_symlink() {
            return Ok(None);
        }
        let text = fs::readlinkat(&*held.0, "", Vec::new()).map_err(io::Error::from);
        let text = looked(Look::Text, text).map(|text| text.into_bytes());
        let link = looked(Look::Owner, statx_supplied(&held, fs::StatxFlags::UID))?;
        let directory = statx_supplied(parent, fs::StatxFlags::UID | fs::StatxFlags::MODE);
        let directory = looked(Look::Directory, directory)?;
        Ok(Some(HeldLink {
            text,
            link_owner: link.stx_uid,
            directory_mode: u32::from(directory.stx_mode),
            directory_owner: directory.stx_uid,
        }))
    }

    /// The status of a held object, with every field of `mask` in it.
    fn statx_supplied(handle: &Handle, mask: fs::StatxFlags) -> io::Result<fs::Statx> {
        let status = statx_checked(&*handle.0, "", AtFlags::EMPTY_PATH, mask)?;
        require_supplied(&status, mask)?;
        Ok(status)
    }

    pub(super) fn require_supplied(status: &fs::Statx, mask: fs::StatxFlags) -> io::Result<()> {
        if fs::StatxFlags::from_bits_retain(status.stx_mask).contains(mask) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "statx did not supply what was asked for",
            ))
        }
    }

    pub(super) fn metadata(handle: &Handle) -> io::Result<Metadata> {
        use std::os::unix::fs::{FileTypeExt, MetadataExt};
        let metadata = handle.0.metadata()?;
        let file_type = metadata.file_type();
        let kind = if file_type.is_file() {
            FileKind::File
        } else if file_type.is_dir() {
            FileKind::Directory
        } else if file_type.is_symlink() {
            FileKind::Symlink
        } else if file_type.is_socket()
            || file_type.is_fifo()
            || file_type.is_block_device()
            || file_type.is_char_device()
        {
            FileKind::Other
        } else {
            FileKind::Other
        };
        Ok(Metadata {
            size: metadata.len(),
            kind,
            mode: matches!(kind, FileKind::File | FileKind::Directory)
                .then_some((metadata.mode() & 0o7777) as u16),
            identity: FileIdentity {
                device: metadata.dev(),
                inode: metadata.ino(),
            },
        })
    }

    /// The one `statx` seat: the facility is required before the call.
    fn statx_checked(
        dir: impl rustix::fd::AsFd,
        path: impl rustix::path::Arg,
        flags: AtFlags,
        mask: fs::StatxFlags,
    ) -> io::Result<fs::Statx> {
        crate::facility_v1::require(crate::facility_v1::HostFacilityV1::Statx)?;
        fs::statx(dir, path, flags, mask).map_err(io::Error::from)
    }

    fn statx_metadata(fd: impl rustix::fd::AsFd) -> io::Result<FileMetadataV1> {
        let status = statx_checked(
            fd,
            "",
            AtFlags::EMPTY_PATH,
            fs::StatxFlags::BASIC_STATS | fs::StatxFlags::BTIME,
        )?;
        file_metadata_from_statx(&status)
    }

    pub(super) fn file_metadata_v1(handle: &Handle) -> io::Result<FileMetadataV1> {
        statx_metadata(&*handle.0)
    }

    pub(super) fn resource_metadata(handle: &ResourceHandle) -> io::Result<FileMetadataV1> {
        statx_metadata(&handle.0)
    }

    pub(super) fn resource_read_at(
        handle: &ResourceHandle,
        offset: u64,
        bytes: &mut [u8],
    ) -> io::Result<usize> {
        use std::os::unix::fs::FileExt;
        handle.0.read_at(bytes, offset)
    }

    pub(super) fn resource_write_at(
        handle: &ResourceHandle,
        offset: u64,
        bytes: &[u8],
    ) -> io::Result<usize> {
        use std::os::unix::fs::FileExt;
        handle.0.write_at(bytes, offset)
    }

    /// One `read(2)`, at the position of the open file.
    pub(super) fn resource_read_next(
        handle: &ResourceHandle,
        bytes: &mut [u8],
    ) -> io::Result<usize> {
        (&handle.0).read(bytes)
    }

    /// One `write(2)`, at the position of the open file.
    pub(super) fn resource_write_next(handle: &ResourceHandle, bytes: &[u8]) -> io::Result<usize> {
        (&handle.0).write(bytes)
    }

    pub(super) fn resource_set_length(handle: &ResourceHandle, length: u64) -> io::Result<()> {
        handle.0.set_len(length)
    }

    pub(super) fn resource_sync(handle: &ResourceHandle, mode: FsSyncModeV1) -> io::Result<()> {
        match mode {
            FsSyncModeV1::SyncFull => handle.0.sync_all(),
            FsSyncModeV1::SyncData => handle.0.sync_data(),
        }
    }

    /// Promise class: durable invariant. MEASURED: the SyncFull backend
    /// returns EINVAL on a live Linux pipe. CLAIMED: it reaches the kernel
    /// rather than succeeding without a call. THE GAP: it tests no guarantee
    /// of durability after failure and no surface argument wiring.
    #[test]
    fn resource_sync_full_refuses_a_pipe() {
        let (_read, write) = std::io::pipe().expect("create a live pipe");
        let write = ResourceHandle(OwnedFd::from(write).into());
        let error = resource_sync(&write, FsSyncModeV1::SyncFull)
            .expect_err("fsync on a pipe must not report success");
        assert_eq!(
            error.raw_os_error(),
            Some(rustix::io::Errno::INVAL.raw_os_error())
        );
    }

    /// The octets from the handle's position to the end. Its callers have just opened
    /// it, so that is the whole file, or what a pipe gives until its writers close.
    pub(super) fn read(handle: &Handle) -> io::Result<Vec<u8>> {
        let mut file = &*handle.0;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// The handle's `O_APPEND` puts each write at the end of the file, whoever
    /// wrote there last. The seek only refuses an entry that has no end, such
    /// as a FIFO.
    pub(super) fn append(handle: &Handle, bytes: &[u8]) -> io::Result<()> {
        let mut file = &*handle.0;
        file.seek(SeekFrom::End(0))?;
        file.write_all(bytes)
    }

    pub(super) fn write_new(handle: &Handle, bytes: &[u8]) -> io::Result<()> {
        let mut file = &*handle.0;
        // `O_TRUNC` leaves a device as it is, so the open does not refuse one.
        if !file.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        file.write_all(bytes)?;
        file.sync_all()
    }

    /// `fchmod` refuses an `O_PATH` descriptor. Its `/proc/self/fd` entry
    /// leads to the held object itself, whatever its name now denotes.
    pub(super) fn change_mode(handle: &Handle, mode: u16) -> io::Result<()> {
        fs::chmodat(
            fs::CWD,
            crate::facility_v1::proc_self_fd_path(&*handle.0)?,
            Mode::from_bits_retain(u32::from(mode)),
            AtFlags::empty(),
        )
        .map_err(io::Error::from)
    }

    /// Sets both times in one call, by way of `/proc/self/fd` as `change_mode`
    /// does. That entry leads to the held object, and so also to a held link.
    pub(super) fn set_times(
        handle: &Handle,
        accessed: FileTimeV1,
        modified: FileTimeV1,
    ) -> io::Result<()> {
        let asked = |time| {
            let (tv_sec, tv_nsec) = match time {
                FileTimeV1::Unchanged => (0, fs::UTIME_OMIT),
                FileTimeV1::Now => (0, fs::UTIME_NOW),
                FileTimeV1::At {
                    seconds,
                    nanoseconds,
                } => (seconds, nanoseconds.into()),
                FileTimeV1::OutOfRange => return Err(io::ErrorKind::InvalidInput.into()),
            };
            Ok::<_, io::Error>(fs::Timespec { tv_sec, tv_nsec })
        };
        let times = fs::Timestamps {
            last_access: asked(accessed)?,
            last_modification: asked(modified)?,
        };
        fs::utimensat(
            fs::CWD,
            crate::facility_v1::proc_self_fd_path(&*handle.0)?,
            &times,
            AtFlags::empty(),
        )
        .map_err(io::Error::from)
    }

    /// Acts on the held entry itself, also on a held link. An empty path with
    /// `AT_EMPTY_PATH` takes an `O_PATH` descriptor, so `/proc` is not needed.
    pub(super) fn change_owner(
        handle: &Handle,
        owner: OwnerNumberV1,
        group: OwnerNumberV1,
    ) -> io::Result<()> {
        let asked = |number| match number {
            OwnerNumberV1::Unchanged => Ok(None),
            OwnerNumberV1::Number(number) => Ok(Some(number.get())),
            OwnerNumberV1::OutOfRange => Err(io::Error::from(io::ErrorKind::InvalidInput)),
        };
        let owner = asked(owner)?.map(fs::Uid::from_raw);
        let group = asked(group)?.map(fs::Gid::from_raw);
        fs::chownat(&*handle.0, "", owner, group, AtFlags::EMPTY_PATH).map_err(io::Error::from)
    }

    /// Linux answers `ENOENT` to a read of a directory that has been removed.
    /// A directory is empty when it is removed, so that is the end. In `/proc`
    /// a directory of an ended process answers the same, and has no entries
    /// left either. A FUSE or network server could send `ENOENT` for another
    /// reason; the C library takes that for the end as well.
    pub(super) fn read_directory_batch(handle: &ResourceHandle) -> io::Result<DirectoryBatch> {
        use std::mem::MaybeUninit;

        let mut buffer = [MaybeUninit::uninit(); DIRECTORY_BATCH_BYTES];
        let mut dir = fs::RawDir::new(&handle.0, &mut buffer);
        let mut entries = Vec::new();
        loop {
            let Some(entry) = dir.next() else {
                return Ok(DirectoryBatch::End);
            };
            let entry = match looked(Look::Read, entry.map_err(io::Error::from)) {
                Err(error) if is_no_entry(&error) => return Ok(DirectoryBatch::End),
                entry => entry?,
            };
            let name = entry.file_name().to_bytes();
            if !matches!(name, b"." | b"..") {
                // An entry that is gone by now is left out. The check below
                // still has to run for it.
                if let Some(kind) = entry_kind(handle, &entry)? {
                    entries.push(DirEntryV1 {
                        name: name.to_vec(),
                        kind: node_kind_from_file_type(kind),
                    });
                }
            }
            // Don't let next() refill after a nonempty batch. A fill of which
            // no entry is left is skipped within this call, not exposed.
            if dir.is_buffer_empty() && !entries.is_empty() {
                return Ok(DirectoryBatch::Entries(entries));
            }
        }
    }

    /// The kind of an entry that a read of `directory` gave, or `None` if the
    /// read gave no kind and the entry is gone when asked for it.
    fn entry_kind(
        directory: &ResourceHandle,
        entry: &fs::RawDirEntry<'_>,
    ) -> io::Result<Option<FileType>> {
        let kind = reported_kind(entry);
        if kind != FileType::Unknown {
            return Ok(Some(kind));
        }
        let status = statx_checked(
            &directory.0,
            entry.file_name(),
            AtFlags::SYMLINK_NOFOLLOW,
            fs::StatxFlags::TYPE,
        );
        let status = match looked(Look::EntryKind, status) {
            Err(error) if is_no_entry(&error) => return Ok(None),
            status => status?,
        };
        require_supplied(&status, fs::StatxFlags::TYPE)?;
        Ok(Some(FileType::from_raw_mode(status.stx_mode.into())))
    }

    fn is_no_entry(error: &io::Error) -> bool {
        error.raw_os_error() == Some(rustix::io::Errno::NOENT.raw_os_error())
    }

    pub(super) fn create_directory(
        parent: &Handle,
        leaf: &PathComponent,
        private: bool,
    ) -> io::Result<()> {
        let mode = if private {
            Mode::from_raw_mode(0o700)
        } else {
            Mode::from_raw_mode(0o777)
        };
        fs::mkdirat(&*parent.0, leaf.as_bytes(), mode).map_err(io::Error::from)
    }

    pub(super) fn remove(
        parent: &Handle,
        leaf: &PathComponent,
        kind: RemoveKind,
    ) -> io::Result<()> {
        let flags = match kind {
            RemoveKind::File => AtFlags::empty(),
            RemoveKind::Directory => AtFlags::REMOVEDIR,
        };
        fs::unlinkat(&*parent.0, leaf.as_bytes(), flags).map_err(io::Error::from)
    }

    /// `remove_dir_all` unlinks a link it is given and reports success, so
    /// the entry is looked at first. If the look fails, for whatever reason,
    /// its error is the answer and nothing is removed. The look needs no
    /// permission on the entry.
    pub(super) fn remove_directory_tree(parent: &Handle, leaf: &PathComponent) -> io::Result<()> {
        use std::os::unix::ffi::OsStrExt;
        let look = probe_directory_at(parent, leaf);
        looked(Look::Removal, look)?;
        let mut target = PathBuf::from(crate::facility_v1::proc_self_fd_path(&*parent.0)?);
        target.push(std::ffi::OsStr::from_bytes(leaf.as_bytes()));
        std::fs::remove_dir_all(target)
    }

    pub(super) fn rename(
        from_parent: &Handle,
        from_leaf: &PathComponent,
        to_parent: &Handle,
        to_leaf: &PathComponent,
    ) -> io::Result<()> {
        fs::renameat(
            &*from_parent.0,
            from_leaf.as_bytes(),
            &*to_parent.0,
            to_leaf.as_bytes(),
        )
        .map_err(io::Error::from)
    }

    /// The name for a call that makes an entry. With a slash at its end the
    /// kernel makes nothing: it answers `ENOENT` if no entry is there and
    /// `EEXIST` over any entry, and it does not follow a link there.
    fn new_name(leaf: &PathComponent, directory_leaf: bool) -> Vec<u8> {
        let mut name = leaf.as_bytes().to_vec();
        if directory_leaf {
            name.push(b'/');
        }
        name
    }

    pub(super) fn create_symbolic_link(
        text: &[u8],
        parent: &Handle,
        leaf: &PathComponent,
        directory_leaf: bool,
    ) -> io::Result<()> {
        fs::symlinkat(text, &*parent.0, new_name(leaf, directory_leaf)).map_err(io::Error::from)
    }

    /// Without `AT_SYMLINK_FOLLOW`, so a link at `from_leaf` gets the second
    /// name itself.
    pub(super) fn create_hard_link(
        from_parent: &Handle,
        from_leaf: &PathComponent,
        to_parent: &Handle,
        to_leaf: &PathComponent,
        directory_leaf: bool,
    ) -> io::Result<()> {
        fs::linkat(
            &*from_parent.0,
            from_leaf.as_bytes(),
            &*to_parent.0,
            new_name(to_leaf, directory_leaf),
            AtFlags::empty(),
        )
        .map_err(io::Error::from)
    }
}

/// An opaque host-owned descriptor rooted at an authorized filesystem node.
#[derive(Clone)]
pub struct RootedHandle {
    #[cfg(target_os = "linux")]
    inner: linux::Handle,
}

/// A unique, non-cloneable owner for a held-across-steps filesystem resource.
/// It is distinct from the cloneable rooted/path handle representation.
#[derive(Debug)]
pub struct ResourceHandleV1 {
    #[cfg(target_os = "linux")]
    pub(crate) inner: linux::ResourceHandle,
}

impl std::fmt::Debug for RootedHandle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RootedHandle(..)")
    }
}

impl PartialEq for RootedHandle {
    fn eq(&self, other: &Self) -> bool {
        #[cfg(target_os = "linux")]
        {
            Arc::ptr_eq(&self.inner.0, &other.inner.0)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = other;
            true
        }
    }
}

impl Eq for RootedHandle {}

#[cfg(target_os = "linux")]
impl RootedHandle {
    /// Borrow the pinned directory descriptor for host-internal `*at`
    /// calls and `/proc/self/fd` spellings. Crate-private: no Ken value,
    /// observation or public API ever carries the descriptor.
    pub(crate) fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        use std::os::fd::AsFd;
        self.inner.0.as_fd()
    }
}

/// A validated process-provided path used only to choose a capability root.
#[derive(Clone, Debug)]
pub struct RootPath(PathBuf);

impl RootPath {
    pub fn new(path: impl AsRef<Path>) -> HostResult<Self> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
        }
        Ok(Self(path.to_path_buf()))
    }

    fn as_path(&self) -> &Path {
        &self.0
    }
}

/// A nonempty, non-dot, slash-free, NUL-free path component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathComponent(Vec<u8>);

impl PathComponent {
    pub fn new(bytes: &[u8]) -> HostResult<Self> {
        if bytes.is_empty()
            || bytes == b"."
            || bytes == b".."
            || bytes.contains(&b'/')
            || bytes.contains(&0)
        {
            return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
        }
        Ok(Self(bytes.to_vec()))
    }

    fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenRequest {
    Read,
    ReadDirectory,
    /// Hold the entry without opening it for reading (`O_PATH`), to describe
    /// it or change its mode. It needs no permission on the entry, does not
    /// wait for a FIFO's writer, and opens a symlink itself instead of
    /// failing.
    Metadata,
    /// `Metadata` for a leaf spelled as a directory: anything else, a
    /// symlink included, is `ENOTDIR`. Every parent a path walks through is
    /// held this way.
    MetadataDirectory,
    ReadWrite,
    CreateNew,
    /// `CreateNew`, and the new file has the mode 0600 less the umask.
    CreateNewPrivate,
    CreateOrTruncate,
    CreateOrKeep,
    /// Write the file that is there, and never create one. The open does not
    /// wait: a FIFO without a reader is `ENXIO`, and a file on which another
    /// process holds a lease is `EAGAIN`.
    WriteExisting,
    AppendOrCreate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoveKind {
    File,
    Directory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    File,
    Directory,
    Symlink,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    pub device: u64,
    pub inode: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metadata {
    pub size: u64,
    pub kind: FileKind,
    pub mode: Option<u16>,
    pub identity: FileIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryEntry {
    pub name: Vec<u8>,
    pub kind: FileKind,
}

/// A semantic host failure. Raw errno values and backend errors stay private.
#[derive(Debug)]
pub struct HostError(io::Error);

impl HostError {
    pub fn kind(&self) -> io::ErrorKind {
        self.0.kind()
    }

    pub fn into_io_error(self) -> io::Error {
        self.0
    }
}

impl std::fmt::Display for HostError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

impl std::error::Error for HostError {}

impl From<io::Error> for HostError {
    fn from(error: io::Error) -> Self {
        Self(error)
    }
}

impl From<HostError> for io::Error {
    fn from(error: HostError) -> Self {
        error.into_io_error()
    }
}

pub type HostResult<T> = Result<T, HostError>;

#[cfg(not(target_os = "linux"))]
fn unsupported<T>() -> HostResult<T> {
    Err(io::Error::from(io::ErrorKind::Unsupported).into())
}

pub fn open_root(path: &RootPath) -> HostResult<RootedHandle> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::open_root(path)
            .map(|inner| RootedHandle { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        unsupported()
    }
}

/// Hold the process's working directory as a root.
pub fn open_process_cwd_v1() -> HostResult<RootedHandle> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::open_process_cwd()
            .map(|inner| RootedHandle { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        unsupported()
    }
}

#[derive(Debug)]
pub enum FsRootResolveError {
    ScopeEscape,
    SymlinkDenied,
    HomeRootResolution(HomeRootResolutionFailureV1),
    Io(io::Error),
}

impl std::fmt::Display for FsRootResolveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ScopeEscape => formatter.write_str("ScopeEscape"),
            Self::SymlinkDenied => formatter.write_str("SymlinkDenied"),
            Self::HomeRootResolution(failure) => failure.fmt(formatter),
            Self::Io(error) => error.fmt(formatter),
        }
    }
}

impl From<HostError> for FsRootResolveError {
    fn from(error: HostError) -> Self {
        Self::Io(error.into_io_error())
    }
}

/// Resolve a checked root specification exactly once at capability-table init.
///
/// Both executors call this function. The returned scope owns only resolved
/// handles and identities; neither the cwd spelling nor the root specification
/// survives into the operation path or canonical observations. The cwd is
/// opened only for a root that is relative to it, and for `/`, where a program's
/// relative names start in it.
pub fn resolve_fs_root_spec_v1(
    spec: &FsRootSpec,
    execution_start_cwd: impl FnOnce() -> HostResult<RootedHandle>,
    effective_uid: EffectiveUidSnapshotV1,
    rights: RightSet,
    symlink: SymlinkPolicy,
) -> Result<FsScope, FsRootResolveError> {
    resolve_fs_root_spec_with_lookup_v1(
        spec,
        execution_start_cwd,
        effective_uid,
        rights,
        symlink,
        &account_db_v1::LibcAccountHomeLookupV1,
    )
}

fn resolve_fs_root_spec_with_lookup_v1(
    spec: &FsRootSpec,
    execution_start_cwd: impl FnOnce() -> HostResult<RootedHandle>,
    effective_uid: EffectiveUidSnapshotV1,
    rights: RightSet,
    symlink: SymlinkPolicy,
    home_lookup: &impl account_db_v1::AccountHomeLookupV1,
) -> Result<FsScope, FsRootResolveError> {
    #[cfg(target_os = "linux")]
    {
        let mut names = FsNames::FromRoot;
        let (mut handle, suffix) = match spec {
            FsRootSpec::Absolute(bytes) => {
                // The spelling decides, not the folder that it opens.
                if bytes.split(|byte| *byte == b'/').all(|part| matches!(part, b"" | b".")) {
                    names = FsNames::WholeSystem {
                        start: execution_start_cwd()
                            .map(FsHandle::Posix)
                            .map_err(|error| io_error_identity_v1(&error.into_io_error())),
                    };
                }
                use std::os::unix::ffi::OsStringExt;
                let path = PathBuf::from(std::ffi::OsString::from_vec(bytes.clone()));
                let path = RootPath::new(path)?;
                (open_root(&path)?, &[][..])
            }
            FsRootSpec::ExecutionStartCwd(suffix) => {
                (execution_start_cwd()?, suffix.as_slice())
            }
            FsRootSpec::EffectiveUserHome(suffix) => {
                use std::os::unix::ffi::OsStringExt;
                let root_open_failure = |error: HostError| {
                    let error = error.into_io_error();
                    FsRootResolveError::HomeRootResolution(HomeRootResolutionFailureV1::RootOpen(
                        io_error_identity_v1(&error),
                    ))
                };
                let home = home_lookup
                    .resolve_effective_user_home(effective_uid)
                    .map_err(FsRootResolveError::HomeRootResolution)?;
                let path = PathBuf::from(std::ffi::OsString::from_vec(home));
                let path = RootPath::new(path).map_err(root_open_failure)?;
                let handle = open_root(&path).map_err(root_open_failure)?;
                (handle, suffix.as_slice())
            }
        };
        let home_root = matches!(spec, FsRootSpec::EffectiveUserHome(_));
        let map_root_error = |error: HostError| {
            if home_root {
                let error = error.into_io_error();
                FsRootResolveError::HomeRootResolution(HomeRootResolutionFailureV1::RootOpen(
                    io_error_identity_v1(&error),
                ))
            } else {
                FsRootResolveError::from(error)
            }
        };
        let root_metadata = metadata(&handle).map_err(map_root_error)?;
        let mut lineage = vec![FsIdentity::Posix {
            device: root_metadata.identity.device,
            inode: root_metadata.identity.inode,
        }];
        for component in suffix.split(|byte| *byte == b'/') {
            if component.is_empty() || component == b"." {
                continue;
            }
            if component == b".." {
                return Err(match spec {
                    FsRootSpec::EffectiveUserHome(_) => FsRootResolveError::HomeRootResolution(
                        HomeRootResolutionFailureV1::ScopeEscape,
                    ),
                    _ => FsRootResolveError::ScopeEscape,
                });
            }
            let component = PathComponent::new(component).map_err(map_root_error)?;
            match open_at(&handle, &component, OpenRequest::MetadataDirectory) {
                Ok(next) => handle = next,
                Err(error) if readlink_at(&handle, &component).is_ok() => {
                    let _ = error;
                    return Err(match spec {
                        FsRootSpec::EffectiveUserHome(_) => FsRootResolveError::HomeRootResolution(
                            HomeRootResolutionFailureV1::SymlinkDenied,
                        ),
                        _ => FsRootResolveError::SymlinkDenied,
                    });
                }
                Err(error) => return Err(map_root_error(error)),
            }
            let metadata = metadata(&handle).map_err(map_root_error)?;
            lineage.push(FsIdentity::Posix {
                device: metadata.identity.device,
                inode: metadata.identity.inode,
            });
        }
        Ok(FsScope {
            rights,
            root: FsHandle::Posix(handle),
            names,
            lineage,
            symlink,
            empty: false,
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (
            spec,
            execution_start_cwd,
            effective_uid,
            rights,
            symlink,
            home_lookup,
        );
        Err(FsRootResolveError::Io(io::Error::from(
            io::ErrorKind::Unsupported,
        )))
    }
}

pub fn open_at(
    parent: &RootedHandle,
    leaf: &PathComponent,
    request: OpenRequest,
) -> HostResult<RootedHandle> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::open_at(&parent.inner, leaf, request)
            .map(|inner| RootedHandle { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf, request);
        unsupported()
    }
}

/// Classify a leaf as a directory without opening it for reading or
/// writing. `O_PATH | O_DIRECTORY | O_NOFOLLOW` needs search permission on
/// the parent only, so the answer is: Ok for a directory (readable or not),
/// ENOTDIR for a non-directory, ENOENT for a missing leaf, and EACCES only
/// when the parent cannot be searched. The descriptor is closed on return.
pub fn probe_directory_at(parent: &RootedHandle, leaf: &PathComponent) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::probe_directory_at(&parent.inner, leaf).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf);
        unsupported()
    }
}

/// Hold the directory that `.` names in `directory`, which is `directory`
/// itself. The kernel answers `EACCES` if the directory may not be searched, as
/// it does for a path that ends in `/.`. No link is followed.
pub fn hold_own_entry_v1(directory: &RootedHandle) -> HostResult<RootedHandle> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::hold_own_entry(&directory.inner)
            .map(|inner| RootedHandle { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = directory;
        unsupported()
    }
}

/// Whether a leaf names a FIFO, asked before a write-only open, which would
/// wait for a reader. A whole-file write or append has no handle to keep, so
/// both lanes refuse a FIFO instead of waiting. A missing leaf is no FIFO. Any
/// other error leaves the question open, so the caller answers with it and
/// does not go on to the open.
pub fn is_fifo_at(parent: &RootedHandle, leaf: &PathComponent) -> HostResult<bool> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::is_fifo_at(&parent.inner, leaf).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf);
        unsupported()
    }
}

/// The error for a FIFO that is appended to as a whole file: the one that seeking in
/// it gives.
pub fn fifo_has_no_offset_v1() -> io::Error {
    io::Error::from_raw_os_error(libc::ESPIPE)
}

/// Hold the directory that `..` names in `directory`, as the kernel finds it now.
/// `/` is its own parent.
pub(crate) fn hold_parent(directory: &RootedHandle) -> HostResult<RootedHandle> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::hold_parent(&directory.inner)
            .map(|inner| RootedHandle { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = directory;
        unsupported()
    }
}

/// Whether a held directory is on the proc file system.
pub(crate) fn is_on_proc(directory: &RootedHandle) -> HostResult<bool> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::is_on_proc(&directory.inner).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = directory;
        unsupported()
    }
}

/// Hold what the link at `leaf` leads to. The kernel follows it.
pub(crate) fn hold_through_link(
    directory: &RootedHandle,
    leaf: &PathComponent,
    directory_leaf: bool,
) -> HostResult<RootedHandle> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::hold_through_link(&directory.inner, leaf, directory_leaf)
            .map(|inner| RootedHandle { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (directory, leaf, directory_leaf);
        unsupported()
    }
}

/// Whether a held entry is a FIFO.
pub(crate) fn holds_fifo(entry: &RootedHandle) -> HostResult<bool> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::holds_fifo(&entry.inner).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = entry;
        unsupported()
    }
}

/// Open a held entry of any kind for what `request` asks. No path is resolved.
pub(crate) fn open_held(entry: &RootedHandle, request: OpenRequest) -> HostResult<RootedHandle> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::open_held(&entry.inner, request)
            .map(|fd| RootedHandle { inner: fd.into() })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (entry, request);
        unsupported()
    }
}

/// `open_held` for a resource.
pub fn open_held_resource_v1(
    entry: &RootedHandle,
    request: OpenRequest,
) -> HostResult<ResourceHandleV1> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::open_held(&entry.inner, request)
            .map(|fd| ResourceHandleV1 {
                inner: linux::ResourceHandle(fd.into()),
            })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (entry, request);
        unsupported()
    }
}

pub fn open_resource_at_v1(
    parent: &RootedHandle,
    leaf: &PathComponent,
    request: OpenRequest,
) -> HostResult<ResourceHandleV1> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::open_resource_at(&parent.inner, leaf, request)
            .map(|inner| ResourceHandleV1 { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf, request);
        unsupported()
    }
}

/// `held`, or `PermissionDenied` if it is itself a symbolic link. For an open
/// that is to describe what a path leads to: the walk follows every link that
/// it finds, so a link held here was put there after the walk.
pub fn refuse_held_link_v1(held: ResourceHandleV1) -> HostResult<ResourceHandleV1> {
    #[cfg(target_os = "linux")]
    {
        linux::refuse_held_link(held.inner)
            .map(|inner| ResourceHandleV1 { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = held;
        unsupported()
    }
}

/// Reopen a held directory handle read-only with `O_DIRECTORY`, as a scoped
/// target that names its grant's root does. No path component is resolved.
pub fn reopen_directory_v1(handle: &RootedHandle) -> HostResult<RootedHandle> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::reopen_directory(&handle.inner)
            .map(|inner| RootedHandle { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = handle;
        unsupported()
    }
}

/// Reopen a held directory handle as a fresh directory resource, read-only
/// with `O_DIRECTORY`. The resource owns its own descriptor and offset.
pub fn reopen_directory_resource_v1(handle: &RootedHandle) -> HostResult<ResourceHandleV1> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::reopen_directory_resource(&handle.inner)
            .map(|inner| ResourceHandleV1 { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = handle;
        unsupported()
    }
}

/// Hold the open file that a standard stream stands for, through a descriptor of
/// its own. What the program does with it is up to the rights of the handle.
pub fn hold_standard_stream_v1(
    stream: ConsoleStreamV1,
) -> Result<ResourceHandleV1, IoErrorIdentityV1> {
    #[cfg(target_os = "linux")]
    {
        linux::hold_standard_stream(stream)
            .map(|inner| ResourceHandleV1 { inner })
            .map_err(|error| io_error_identity_v1(&error))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = stream;
        Err(IoErrorIdentityV1::Unsupported)
    }
}

/// Hold a directory handle as a resource of its own, only to describe it.
/// The directory is not opened for reading.
pub fn hold_directory_resource_v1(handle: &RootedHandle) -> HostResult<ResourceHandleV1> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::hold_directory_resource(&handle.inner)
            .map(|inner| ResourceHandleV1 { inner })
            .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = handle;
        unsupported()
    }
}

pub fn resource_metadata_v1(handle: &ResourceHandleV1) -> HostResult<FileMetadataV1> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::resource_metadata(&handle.inner).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = handle;
        unsupported()
    }
}

pub fn resource_read_at_v1(
    handle: &ResourceHandleV1,
    offset: u64,
    bytes: &mut [u8],
) -> HostResult<usize> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::resource_read_at(&handle.inner, offset, bytes).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, offset, bytes);
        unsupported()
    }
}

pub fn resource_write_at_v1(
    handle: &ResourceHandleV1,
    offset: u64,
    bytes: &[u8],
) -> HostResult<usize> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::resource_write_at(&handle.inner, offset, bytes).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, offset, bytes);
        unsupported()
    }
}

/// Write all of `bytes` to standard output, past Rust's own line buffer, so
/// that `Ok` means that the system has taken them. After an error a first part
/// may have been taken; the rest is dropped and never delivered later. A
/// descriptor that is closed or not open for writing answers `Ok`, as it does
/// through the standard library.
pub fn write_stdout_v1(bytes: &[u8]) -> io::Result<()> {
    let stdout = io::stdout().lock();
    let mut rest = bytes;
    while !rest.is_empty() {
        match rustix::io::write(&stdout, rest) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(count) => rest = &rest[count..],
            Err(rustix::io::Errno::INTR) => {}
            Err(rustix::io::Errno::BADF) => return Ok(()),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Read from standard input with one `read` of the system, past Rust's own
/// buffer, so that no octet is taken that is not returned: what follows belongs
/// to whoever reads next, which may be another program. The count may be less
/// than `bytes` has room for, and 0 is the end of the input. A descriptor that
/// is closed or not open for reading answers 0, as it does through the standard
/// library.
pub fn read_stdin_v1(bytes: &mut [u8]) -> io::Result<usize> {
    let stdin = io::stdin().lock();
    match rustix::io::read(&stdin, bytes) {
        Err(rustix::io::Errno::BADF) => Ok(0),
        taken => Ok(taken?),
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn process_spawn_v1(plan: SpawnPlanV1) -> std::io::Result<ChildProcessV1> {
    plan.spawn()
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn process_wait_v1(child: &mut ChildProcessV1) -> std::io::Result<ChildExitV1> {
    child.wait()
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn process_stream_read_v1(
    fd: &std::os::fd::OwnedFd,
    bytes: &mut [u8],
) -> std::io::Result<usize> {
    process_v1::stream_read_v1(fd, bytes)
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn process_stream_write_v1(
    fd: &std::os::fd::OwnedFd,
    bytes: &[u8],
) -> std::io::Result<usize> {
    process_v1::stream_write_v1(fd, bytes)
}

/// Read once at the position of the open file, which moves by what was read.
pub fn resource_read_next_v1(handle: &ResourceHandleV1, bytes: &mut [u8]) -> HostResult<usize> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::resource_read_next(&handle.inner, bytes).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, bytes);
        unsupported()
    }
}

/// Write once at the position of the open file, which moves by what was written.
pub fn resource_write_next_v1(handle: &ResourceHandleV1, bytes: &[u8]) -> HostResult<usize> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::resource_write_next(&handle.inner, bytes).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, bytes);
        unsupported()
    }
}

pub fn resource_set_length_v1(handle: &ResourceHandleV1, length: u64) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::resource_set_length(&handle.inner, length).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, length);
        unsupported()
    }
}

pub fn resource_sync_v1(handle: &ResourceHandleV1, mode: FsSyncModeV1) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::resource_sync(&handle.inner, mode).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, mode);
        unsupported()
    }
}

/// Explicitly closes a unique resource owner and reports the real OS result.
pub fn close_resource_v1(handle: ResourceHandleV1) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        resource_close_v1::close(handle).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        drop(handle);
        unsupported()
    }
}

/// A symbolic link read through one descriptor, and the mode and owner of the
/// directory that holds it.
pub(crate) struct HeldLink {
    /// The one answer here that a walk may do without.
    pub(crate) text: io::Result<Vec<u8>>,
    pub(crate) link_owner: u32,
    pub(crate) directory_mode: u32,
    pub(crate) directory_owner: u32,
}

/// Read the link at `leaf` for the path walk. `None` if there is no entry, or if
/// it is no link. Every failure to find out is an error.
pub(crate) fn held_link_at(
    parent: &RootedHandle,
    leaf: &PathComponent,
) -> HostResult<Option<HeldLink>> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::held_link_at(&parent.inner, leaf).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf);
        unsupported()
    }
}

pub fn readlink_at(parent: &RootedHandle, leaf: &PathComponent) -> HostResult<Vec<u8>> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::readlink_at(&parent.inner, leaf).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf);
        unsupported()
    }
}

macro_rules! handle_op {
    ($name:ident, $result:ty) => {
        pub fn $name(handle: &RootedHandle) -> HostResult<$result> {
            assert_current_target_abi()?;
            #[cfg(target_os = "linux")]
            {
                linux::$name(&handle.inner).map_err(Into::into)
            }
            #[cfg(not(target_os = "linux"))]
            {
                let _ = handle;
                unsupported()
            }
        }
    };
}

handle_op!(metadata, Metadata);
handle_op!(file_metadata_v1, FileMetadataV1);
handle_op!(read, Vec<u8>);
/// Byte capacity of one kernel directory fill, before filtering dot entries.
pub const DIRECTORY_BATCH_BYTES: usize = 32768;

/// Raw reply detail discriminants for `FsReadDirectoryBatch`.
pub const DIRECTORY_BATCH_END_V1: u64 = 0;
pub const DIRECTORY_BATCH_ENTRIES_V1: u64 = 1;

/// One nonempty filtered fill, or exhaustion of the descriptor.
#[derive(Debug)]
pub enum DirectoryBatch {
    Entries(Vec<DirEntryV1>),
    End,
}

/// Read through the existing open file description. The resource table owns
/// the End latch; this primitive only observes the next kernel fill.
pub fn read_directory_batch(handle: &ResourceHandleV1) -> io::Result<DirectoryBatch> {
    #[cfg(target_os = "linux")]
    {
        linux::read_directory_batch(&handle.inner)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = handle;
        Err(io::ErrorKind::Unsupported.into())
    }
}

pub fn append(handle: &RootedHandle, bytes: &[u8]) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::append(&handle.inner, bytes).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, bytes);
        unsupported()
    }
}

pub fn write_new(handle: &RootedHandle, bytes: &[u8]) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::write_new(&handle.inner, bytes).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, bytes);
        unsupported()
    }
}

/// Sets the access and the modification time of the held entry, also if that is a
/// link. The host's clock gives the time for `FileTimeV1::Now`.
pub fn set_times(
    handle: &RootedHandle,
    accessed: FileTimeV1,
    modified: FileTimeV1,
) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::set_times(&handle.inner, accessed, modified).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, accessed, modified);
        unsupported()
    }
}

/// Sets the owner and the group of the held entry in one call, also if that is a
/// link. The call is made even if both numbers stay as they are.
pub fn change_owner(
    handle: &RootedHandle,
    owner: OwnerNumberV1,
    group: OwnerNumberV1,
) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::change_owner(&handle.inner, owner, group).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, owner, group);
        unsupported()
    }
}

/// Changes only permission/set-id/sticky bits on an already-authorized handle.
pub fn change_mode(handle: &RootedHandle, mode: u16) -> HostResult<()> {
    assert_current_target_abi()?;
    if mode & !0o7777 != 0 {
        return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
    }
    #[cfg(target_os = "linux")]
    {
        linux::change_mode(&handle.inner, mode).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (handle, mode);
        unsupported()
    }
}

/// Makes the directory with the mode 0777, or 0700 if it is `private`, less the
/// umask.
pub fn create_directory(
    parent: &RootedHandle,
    leaf: &PathComponent,
    private: bool,
) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::create_directory(&parent.inner, leaf, private).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf, private);
        unsupported()
    }
}

pub fn remove(parent: &RootedHandle, leaf: &PathComponent, kind: RemoveKind) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::remove(&parent.inner, leaf, kind).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf, kind);
        unsupported()
    }
}

pub fn remove_directory_tree(parent: &RootedHandle, leaf: &PathComponent) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::remove_directory_tree(&parent.inner, leaf).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (parent, leaf);
        unsupported()
    }
}

pub fn rename(
    from_parent: &RootedHandle,
    from_leaf: &PathComponent,
    to_parent: &RootedHandle,
    to_leaf: &PathComponent,
) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::rename(&from_parent.inner, from_leaf, &to_parent.inner, to_leaf).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (from_parent, from_leaf, to_parent, to_leaf);
        unsupported()
    }
}

/// Makes a symbolic link that holds `text`, which is not looked at. It never
/// replaces an entry. `directory_leaf` says that the path ended in a slash.
pub fn create_symbolic_link(
    text: &[u8],
    parent: &RootedHandle,
    leaf: &PathComponent,
    directory_leaf: bool,
) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::create_symbolic_link(text, &parent.inner, leaf, directory_leaf).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (text, parent, leaf, directory_leaf);
        unsupported()
    }
}

/// Gives the entry `from_leaf` the second name `to_leaf`. It follows no link and
/// never replaces an entry. `directory_leaf` says that the path of the new name
/// ended in a slash.
pub fn create_hard_link(
    from_parent: &RootedHandle,
    from_leaf: &PathComponent,
    to_parent: &RootedHandle,
    to_leaf: &PathComponent,
    directory_leaf: bool,
) -> HostResult<()> {
    assert_current_target_abi()?;
    #[cfg(target_os = "linux")]
    {
        linux::create_hard_link(
            &from_parent.inner,
            from_leaf,
            &to_parent.inner,
            to_leaf,
            directory_leaf,
        )
        .map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (from_parent, from_leaf, to_parent, to_leaf, directory_leaf);
        unsupported()
    }
}

#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
mod tests {
    use super::*;

    /// Promise class: normative compatibility vector (spec 38 §1.12: the host's error).
    ///
    /// MEASURED: a second name in `/dev/shm` for a file in the temporary folder, whose
    /// devices differ, and for one in `/dev/shm` itself. CLAIMED: an entry gets no name
    /// on another file system, and the answer is Linux's `EXDEV`. THE GAP: two mounts
    /// below one root have no row, for a test cannot make a mount.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_hard_link_does_not_leave_its_file_system() {
        use std::os::unix::fs::MetadataExt;
        struct Folder(std::path::PathBuf);
        impl Drop for Folder {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let folder = |parent: &std::path::Path| {
            let path = parent.join(format!("ken-hard-link-{}", std::process::id()));
            std::fs::create_dir(&path).unwrap();
            std::fs::write(path.join("f"), b"one").unwrap();
            Folder(path)
        };
        let here = folder(&std::env::temp_dir());
        let there = folder(std::path::Path::new("/dev/shm"));
        let device = |folder: &Folder| std::fs::metadata(&folder.0).unwrap().dev();
        assert_ne!(device(&here), device(&there), "precondition: two file systems");
        let root = |folder: &Folder| open_root(&RootPath::new(&folder.0).unwrap()).unwrap();
        let leaf = |name: &[u8]| PathComponent::new(name).unwrap();
        let link = |from: &Folder| {
            create_hard_link(&root(from), &leaf(b"f"), &root(&there), &leaf(b"new"), false)
                .map_err(|error| error.into_io_error().raw_os_error())
        };
        assert_eq!(link(&here), Err(Some(18)));
        assert!(!there.0.join("new").exists());
        assert_eq!(link(&there), Ok(()));
        assert_eq!(std::fs::metadata(there.0.join("f")).unwrap().nlink(), 2);
    }

    /// Promise class: durable invariant. MEASURED: F_GETFD on the descriptor
    /// returned by the public resource-open path for each OpenRequest mode.
    /// CLAIMED: each filesystem resource open creates a close-on-exec
    /// descriptor. THE GAP: this covers Ken's Linux open path, not descriptors
    /// created or modified by an embedding host.
    #[cfg(target_os = "linux")]
    fn assert_resource_open_cloexec(request: OpenRequest) {
        use std::time::{SystemTime, UNIX_EPOCH};

        struct TempRoot(std::path::PathBuf);
        impl Drop for TempRoot {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ken-resource-cloexec-{}-{request:?}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir(&dir).expect("create a fresh temp root");
        let dir = TempRoot(dir);
        let path = dir.0.join("entry");
        match request {
            OpenRequest::Read
            | OpenRequest::ReadWrite
            | OpenRequest::Metadata
            | OpenRequest::WriteExisting => {
                std::fs::write(&path, b"fixture").expect("create file fixture");
            }
            OpenRequest::ReadDirectory | OpenRequest::MetadataDirectory => {
                std::fs::create_dir(&path).expect("create directory fixture");
            }
            OpenRequest::CreateNew
            | OpenRequest::CreateNewPrivate
            | OpenRequest::CreateOrTruncate
            | OpenRequest::CreateOrKeep
            | OpenRequest::AppendOrCreate => {}
        }
        let root = open_root(&RootPath::new(&dir.0).unwrap()).expect("open temp root");
        let leaf = PathComponent::new(b"entry").unwrap();
        let handle = open_resource_at_v1(&root, &leaf, request).expect("open resource fixture");
        let flags = rustix::io::fcntl_getfd(&handle.inner.0).expect("F_GETFD on returned resource");
        assert!(
            flags.contains(rustix::io::FdFlags::CLOEXEC),
            "{request:?}: returned descriptor lacks FD_CLOEXEC"
        );
    }

    /// Promise class: durable invariant (spec 38 §1.18). MEASURED: the flags and the
    /// number of the descriptor that holds each standard stream, and that the stream
    /// is open after it is closed. CLAIMED: the duplicate does not pass to a child
    /// and never takes the number of a stream. THE GAP: the streams are those of the
    /// test runner.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_held_standard_stream_is_a_close_on_exec_duplicate() {
        use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
        let (input, output, error) = (io::stdin(), io::stdout(), io::stderr());
        let streams: [(ConsoleStreamV1, BorrowedFd<'_>); 3] = [
            (ConsoleStreamV1::Stdin, input.as_fd()),
            (ConsoleStreamV1::Stdout, output.as_fd()),
            (ConsoleStreamV1::Stderr, error.as_fd()),
        ];
        for (stream, original) in streams {
            let held = hold_standard_stream_v1(stream).expect("duplicate an open stream");
            let flags = rustix::io::fcntl_getfd(&held.inner.0).expect("F_GETFD on the duplicate");
            assert!(flags.contains(rustix::io::FdFlags::CLOEXEC), "{stream:?}");
            assert!(held.inner.0.as_raw_fd() >= 3, "{stream:?}");
            drop(held);
            rustix::io::fcntl_getfd(original).expect("the stream itself is open");
        }
    }

    #[cfg(target_os = "linux")]
    macro_rules! resource_open_cloexec_rows {
        ($($name:ident => $request:ident),+ $(,)?) => {$(
            #[test]
            fn $name() {
                assert_resource_open_cloexec(OpenRequest::$request);
            }
        )+};
    }

    #[cfg(target_os = "linux")]
    resource_open_cloexec_rows! {
        resource_open_cloexec_read => Read,
        resource_open_cloexec_read_directory => ReadDirectory,
        resource_open_cloexec_metadata => Metadata,
        resource_open_cloexec_metadata_directory => MetadataDirectory,
        resource_open_cloexec_read_write => ReadWrite,
        resource_open_cloexec_create_new => CreateNew,
        resource_open_cloexec_create_new_private => CreateNewPrivate,
        resource_open_cloexec_create_or_truncate => CreateOrTruncate,
        resource_open_cloexec_create_or_keep => CreateOrKeep,
        resource_open_cloexec_write_existing => WriteExisting,
        resource_open_cloexec_append_or_create => AppendOrCreate,
    }

    /// MEASURED: clearing each bit removes just that field, even if its slot
    /// still contains data. CLAIMED: absence is keyed only by the status mask.
    /// THE GAP: the real descriptor path is exercised by the verify rows.
    #[cfg(target_os = "linux")]
    #[test]
    fn statx_metadata_demands_required_fields_and_preserves_each_optional_bit() {
        use rustix::fs::{statx, AtFlags, StatxFlags as F};
        let fd = File::open(".").expect("test directory");
        let mut status = statx(&fd, "", AtFlags::EMPTY_PATH, F::BASIC_STATS | F::BTIME)
            .expect("statx test seed");
        status.stx_mask = (F::BASIC_STATS | F::BTIME).bits();
        status.stx_mode = libc::S_IFBLK as u16 | 0o640;
        status.stx_size = 100;
        status.stx_nlink = 3;
        status.stx_dev_major = 22;
        status.stx_dev_minor = 33;
        status.stx_ino = 44;
        status.stx_mtime.tv_sec = -2;
        status.stx_mtime.tv_nsec = 500_000_000;
        status.stx_ctime.tv_sec = 6;
        status.stx_ctime.tv_nsec = 7;
        status.stx_atime.tv_sec = 8;
        status.stx_atime.tv_nsec = 9;
        status.stx_btime.tv_sec = 10;
        status.stx_btime.tv_nsec = 11;
        status.stx_uid = 55;
        status.stx_gid = 66;
        status.stx_blocks = 77;
        status.stx_blksize = 88;
        status.stx_rdev_major = 99;
        status.stx_rdev_minor = 111;
        let full = FileMetadataV1 {
            size: 100,
            kind: FsNodeKindV1::BlockDevice,
            mode: Some(0o640),
            links: Some(3),
            device_major: 22,
            device_minor: 33,
            inode: Some(44),
            modified: Some(-1_500_000_000),
            changed: Some(6_000_000_007),
            accessed: Some(8_000_000_009),
            born: Some(10_000_000_011),
            owner: Some(55),
            group: Some(66),
            blocks: Some(77),
            block_size: 88,
            special_major: Some(99),
            special_minor: Some(111),
        };
        assert_eq!(file_metadata_from_statx(&status).unwrap(), full);
        let cases: [(F, fn(&mut FileMetadataV1)); 10] = [
            (F::MODE, |x| x.mode = None),
            (F::NLINK, |x| x.links = None),
            (F::INO, |x| x.inode = None),
            (F::MTIME, |x| x.modified = None),
            (F::CTIME, |x| x.changed = None),
            (F::ATIME, |x| x.accessed = None),
            (F::BTIME, |x| x.born = None),
            (F::UID, |x| x.owner = None),
            (F::GID, |x| x.group = None),
            (F::BLOCKS, |x| x.blocks = None),
        ];
        for (bit, remove) in cases {
            let mut masked = status;
            masked.stx_mask &= !bit.bits();
            let mut expected = full.clone();
            remove(&mut expected);
            assert_eq!(
                file_metadata_from_statx(&masked).unwrap(),
                expected,
                "{bit:?}"
            );
        }
        // The special-file numbers follow the kind; the record above keeps
        // both of its numbers in every row.
        for (raw, kind, special) in [
            (libc::S_IFREG, FsNodeKindV1::File, false),
            (libc::S_IFDIR, FsNodeKindV1::Directory, false),
            (libc::S_IFLNK, FsNodeKindV1::Symlink, false),
            (libc::S_IFIFO, FsNodeKindV1::Fifo, false),
            (libc::S_IFSOCK, FsNodeKindV1::Socket, false),
            (libc::S_IFBLK, FsNodeKindV1::BlockDevice, true),
            (libc::S_IFCHR, FsNodeKindV1::CharDevice, true),
            (0, FsNodeKindV1::Other, false),
        ] {
            let mut other = status;
            other.stx_mode = raw as u16 | 0o640;
            let mut expected = full.clone();
            expected.kind = kind;
            if !special {
                expected.special_major = None;
                expected.special_minor = None;
            }
            assert_eq!(file_metadata_from_statx(&other).unwrap(), expected);
            assert_eq!(FsNodeKindV1::ALL[usize::from(kind.tag())], kind);
        }
        for bit in [F::SIZE, F::TYPE] {
            let mut masked = status;
            masked.stx_mask &= !bit.bits();
            assert_eq!(
                file_metadata_from_statx(&masked).unwrap_err().kind(),
                io::ErrorKind::Unsupported,
                "{bit:?}"
            );
        }
        status.stx_btime.tv_nsec = 1_000_000_000;
        assert_eq!(
            file_metadata_from_statx(&status).unwrap_err().kind(),
            io::ErrorKind::Unsupported
        );
        status.stx_mask &= !F::BTIME.bits();
        let mut expected = full;
        expected.born = None;
        assert_eq!(file_metadata_from_statx(&status).unwrap(), expected);
    }

    #[derive(Clone)]
    struct ScriptedHomeLookup {
        expected_uid: EffectiveUidSnapshotV1,
        result: Result<Vec<u8>, HomeRootResolutionFailureV1>,
        calls: std::rc::Rc<std::cell::Cell<usize>>,
    }

    impl account_db_v1::AccountHomeLookupV1 for ScriptedHomeLookup {
        fn resolve_effective_user_home(
            &self,
            uid: EffectiveUidSnapshotV1,
        ) -> Result<Vec<u8>, HomeRootResolutionFailureV1> {
            assert_eq!(uid, self.expected_uid);
            self.calls.set(self.calls.get() + 1);
            self.result.clone()
        }
    }

    #[cfg(target_os = "linux")]
    mod build_support {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/build_support.rs"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn generated_manifest_is_closed_and_probe_comparison_discriminates() {
        // CLAIM LEDGER (Q-CLAIM-CLOSURE AC-3). This is a multi-claim block;
        // every claim it carries is enumerated here so none is silently dropped
        // by a future rework. Add an assertion -> add its claim here.
        //   (a) fact_count == facts.len()          -- internal consistency [retained, labeled below]
        //   (b) fact NAME inventory == pinned set   -- out-of-band anchor [NEW, replaces dropped `fact_count == 23`; carries add/omit/substitution, NOT duplicates -- those are caught upstream in build.rs, see below]
        //   (c) dependencies.len() == 4             -- dependency cardinality [retained]
        //   (d) exact (name,version,features) x4    -- dependency identity [retained]
        //   (e) every checksum is 64 hex chars      -- checksum shape [retained]
        //   (f) backend == "linux_raw"              -- backend identity [retained]
        //   (g) TARGET_ABI_CANONICAL lacks "SIG"    -- canonical hygiene [retained]
        //   (h) verify_probe agrees on true values  -- probe round-trips [retained]
        //   (i) every tampered fact fails closed     -- whole-population value discrimination [strengthened by ABI-M1]
        // Dropped in Q-RESIDUE, restored as (b): the frozen `fact_count == 23`
        // literal -- the sole non-generated assertion, i.e. the inventory anchor.
        //
        // CLAIM (a) -- manifest internal consistency. A `TargetAbi` whose
        // declared `fact_count` diverges from its own `facts` list is
        // malformed. This is a real invariant but a WEAK one: both fields are
        // emitted from the same generator expression in `build.rs` (`facts`
        // is interpolated as the array, `fact_count` is
        // `facts.matches("AbiFact").count()` over that same text), so it fails
        // only if that substring heuristic miscounts. It is NOT an inventory
        // anchor and was never meant to stand in for one.
        assert_eq!(TARGET_ABI.fact_count, TARGET_ABI.facts.len());

        // CLAIM (b) -- ABI fact INVENTORY anchor, out-of-band from the
        // generator. Q-RESIDUE dropped `fact_count == 23` on the theory that
        // the relational check above subsumed it; it did not. Everything the
        // manifest carries -- `facts`, `fact_count`, `TARGET_ABI_CANONICAL`,
        // and `TARGET_ABI_MANIFEST_HASH` -- is produced by the SAME `build.rs`
        // run, so there is no independent artifact to check the fact set
        // against: if `build.rs` emitted a different set of facts, the hash
        // would be the hash of THAT set and every generated-vs-generated check
        // stays green. The one assertion that was not itself generated -- the
        // frozen literal -- was carrying the entire inventory guarantee.
        //
        // The replacement restores that guarantee as a hand-authored list the
        // generator does not produce. It pins NAMES rather than a bare count:
        // a count catches an added or dropped fact but is blind to a
        // substitution (swap one fact for another and the cardinality is
        // unchanged), which is exactly the silent-ABI-change this exists to
        // stop. The comparison is a set on both sides, so this anchor carries
        // exactly three cases -- a new-name ADDITION, an OMISSION, and a
        // count-preserving SUBSTITUTION -- each failing with the offending
        // names spelled out. A genuine future ABI change of any of those goes
        // red HERE, deliberately, forcing whoever makes it to update this list
        // and thereby acknowledge the change -- which is the point, not a
        // maintenance cost to design away.
        //
        // What this anchor does NOT carry is a DUPLICATE fact name: a set
        // collapses duplicates, so two facts sharing a name would compare equal
        // to the pinned set. That case is not this anchor's to catch, and it is
        // not left uncovered -- it is rejected EARLIER, before `TARGET_ABI` is
        // ever written, by `build.rs`'s three-way boundary closure: a
        // count-changing duplicate trips the probe-cardinality check
        // (`build_support.rs` `verify_probe`, panicking at `build.rs`'s
        // `run_probe` with "probe emitted N facts; expected the closed
        // inventory of M" -- reproduced), a count-preserving one trips
        // `verify_boundary_inventory`'s producer/consumer closure
        // ("unmanifested producer ABI fact: ..."), and a duplicated probe line
        // trips `parse_probe`'s "duplicate probe fact". Those pre-existing gates
        // are the real first line for duplicates; this anchor is not, and does
        // not claim to be.
        const EXPECTED_ABI_FACT_NAMES: [&str; 54] = [
            "POINTER_WIDTH",
            "POINTER_ALIGNMENT",
            "C_CHAR_WIDTH",
            "C_CHAR_ALIGNMENT",
            "C_SHORT_WIDTH",
            "C_SHORT_ALIGNMENT",
            "C_INT_WIDTH",
            "C_INT_ALIGNMENT",
            "C_LONG_WIDTH",
            "C_LONG_ALIGNMENT",
            "C_LONG_LONG_WIDTH",
            "C_LONG_LONG_ALIGNMENT",
            "C_FLOAT_WIDTH",
            "C_FLOAT_ALIGNMENT",
            "C_DOUBLE_WIDTH",
            "C_DOUBLE_ALIGNMENT",
            "O_RDONLY",
            "O_WRONLY",
            "O_RDWR",
            "O_APPEND",
            "O_CREAT",
            "O_EXCL",
            "O_TRUNC",
            "O_NONBLOCK",
            "O_NOCTTY",
            "O_DIRECTORY",
            "O_NOFOLLOW",
            "O_PATH",
            "O_CLOEXEC",
            "AT_REMOVEDIR",
            "AT_EMPTY_PATH",
            "AT_SYMLINK_NOFOLLOW",
            "MODE_FILE_CREATE",
            "MODE_DIRECTORY_CREATE",
            "MODE_PRIVATE_FILE_CREATE",
            "MODE_PRIVATE_DIRECTORY_CREATE",
            "SYS_OPENAT",
            "SYS_MKDIRAT",
            "SYS_UNLINKAT",
            "SYS_RENAMEAT",
            "SYS_READLINKAT",
            "SYS_SYMLINKAT",
            "SYS_LINKAT",
            "SYS_FCHMODAT",
            "SYS_UTIMENSAT",
            "SYS_FCHOWNAT",
            "SYS_STATX",
            "SYS_FSTATFS",
            "SYS_FCNTL",
            "SYS_GETDENTS64",
            "SYS_MMAP",
            "SYS_MUNMAP",
            "ERRNO_EEXIST",
            "ERRNO_ENOTDIR",
        ];
        let pinned: std::collections::BTreeSet<&str> =
            EXPECTED_ABI_FACT_NAMES.iter().copied().collect();
        assert_eq!(
            pinned.len(),
            EXPECTED_ABI_FACT_NAMES.len(),
            "the pinned ABI fact inventory contains a duplicate name"
        );
        let generated: std::collections::BTreeSet<&str> =
            TARGET_ABI.facts.iter().map(|fact| fact.name).collect();
        let unexpected: Vec<&str> = generated.difference(&pinned).copied().collect();
        let missing: Vec<&str> = pinned.difference(&generated).copied().collect();
        assert!(
            unexpected.is_empty() && missing.is_empty(),
            "generated ABI fact inventory diverged from the pinned out-of-band \
             anchor.\n  facts present in the manifest but NOT pinned (added by \
             build.rs): {unexpected:?}\n  facts pinned but ABSENT from the \
             manifest (dropped/renamed by build.rs): {missing:?}\nThis anchor is \
             hand-authored precisely because every generated artifact (facts, \
             fact_count, canonical, manifest hash) moves together when the fact \
             set changes and so cannot witness the change. If this divergence is \
             an intended ABI change, update EXPECTED_ABI_FACT_NAMES to match -- \
             that edit is the conscious acknowledgement the anchor exists to \
             force."
        );

        assert_eq!(TARGET_ABI.dependencies.len(), 4);
        assert_eq!(
            TARGET_ABI
                .dependencies
                .iter()
                .map(|dependency| (dependency.name, dependency.version, dependency.features))
                .collect::<Vec<_>>(),
            vec![
                (
                    "rustix",
                    "1.1.4",
                    &["std", "fs", "process", "try_close"][..],
                ),
                ("bitflags", "2.13.0", &[][..]),
                ("linux-raw-sys", "0.12.1", &["std", "general", "errno"][..]),
                ("libc", "0.2.186", &[][..]),
            ]
        );
        assert!(
            TARGET_ABI
            .dependencies
            .iter()
                .all(|dependency| dependency.checksum.len() == 64)
        );
        assert_eq!(TARGET_ABI.backend, "linux_raw");
        assert!(!TARGET_ABI_CANONICAL.contains("SIG"));

        let expected = TARGET_ABI
            .facts
            .iter()
            .map(|fact| (fact.name, fact.value))
            .collect::<Vec<_>>();
        let protocol = TARGET_ABI
            .facts
            .iter()
            .map(|fact| format!("{}={}\n", fact.name, fact.value))
            .collect::<String>();
        let observed = build_support::parse_probe(&protocol).expect("parse true probe output");
        build_support::verify_probe(&expected, &observed).expect("true values agree");

        // Promise class: durable invariant. Every header-projected fact, not a
        // sampled subset, must reach the fail-closed comparison. MEASURED: each
        // generated fact's value is independently perturbed and the comparator
        // names that fact. CLAIMED: no header-projected fact can bypass the
        // probe. THE GAP: label closure is a separate property, covered by the
        // bidirectional producer/registry/observer test below.
        for fact in &expected {
            let mut tampered = expected.clone();
            tampered
                .iter_mut()
                .find(|(name, _)| *name == fact.0)
                .expect("the generated fact remains in its own inventory")
                .1 ^= 1;
            let mismatch = build_support::verify_probe(&tampered, &observed)
                .expect_err("every tampered manifest fact must fail closed");
            assert!(
                mismatch.contains(fact.0),
                "the mismatch must identify the independently perturbed fact {}: {mismatch}",
                fact.0
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn producer_inventory_is_bidirectional_and_sync_drift_is_discriminating() {
        // Checker behavior is exercised only on fixture strings. Real source
        // closure is owned by build.rs::verify_boundary_inventory.
        const BUILD: &str = "";
        const HOST: &str = r#"
            fn fixture() {
                let _ = AtFlags::empty();
                let _ = std::fs::remove_dir_all("fixture");
            }
        "#;
        const PROBE: &str = "";
        const FACTS: &[(&str, u64)] = &[];
        fn consumer_fixture(dispatch: &str) -> String {
            format!(
                "impl HostHandler for PosixHost {{\n{dispatch}\n}}\n\
                 /// Deterministic in-memory Console provider\n"
            )
        }

        let consumer = consumer_fixture("");
        build_support::verify_inventory_closure(BUILD, HOST, &consumer, PROBE, FACTS)
            .expect("the closed checker fixture must be accepted");

        for (operation, expected) in [
            (
                r#"let _ = std::fs::read_dir("fixture");"#,
                "unmanifested producer ABI fact: std fs::read_dir",
            ),
            (
                r#"use std::fs as ambient; let _ = ambient::read_dir("fixture");"#,
                "host producer must call std::fs functions by qualified path, not import or alias them",
            ),
            (
                r#"use std::fs::read_dir as read; let _ = read("fixture");"#,
                "host producer must call std::fs functions by qualified path, not import or alias them",
            ),
            (
                r#"use std::{fs as ambient}; let _ = ambient::read_dir("fixture");"#,
                "host producer must name a qualified std member, not import the std namespace",
            ),
            (
                r#"use std as ambient; let _ = ambient::fs::read_dir("fixture");"#,
                "host producer must name a qualified std member, not import the std namespace",
            ),
        ] {
            let injected = HOST.replacen(
                "AtFlags::empty();",
                &format!("AtFlags::empty(); {operation}"),
                1,
            );
            let error = build_support::verify_inventory_closure(
                BUILD, &injected, &consumer, PROBE, FACTS,
            )
            .expect_err("an unregistered filesystem call must not escape the census");
            assert_eq!(error, expected, "{operation}");
        }

        let injected_host = HOST.replacen(
            "AtFlags::empty();",
            "AtFlags::empty(); let _flag = OFlags::SYNC;",
            1,
        );
        let error =
            build_support::verify_inventory_closure(BUILD, &injected_host, &consumer, PROBE, FACTS)
                .expect_err("an unregistered OFlags fixture must fail closed");
        assert_eq!(error, "unmanifested producer ABI fact: OFlags::SYNC");

        let mut restored_facts = FACTS.to_vec();
        restored_facts.push(("O_SYNC", 1));
        let restored_probe = r#"printf("O_SYNC=%lld\n", (long long)O_SYNC);"#;
        build_support::verify_inventory_closure(
            BUILD,
            &injected_host,
            &consumer,
            restored_probe,
            &restored_facts,
        )
        .expect("a matching fixture fact and observer restore closure");

        let injected_build = r#"layout_fact("C_UCHAR_WIDTH", 8),"#;
        let producer_only =
            build_support::verify_inventory_closure(injected_build, HOST, &consumer, PROBE, FACTS)
                .expect_err("a producer-only layout fixture must fail closed");
        assert_eq!(
            producer_only,
            "unmanifested producer ABI fact: ABI layout::C_UCHAR_WIDTH"
        );

        let registry_only_facts = [("C_UCHAR_WIDTH", 8)];
        let registry_only = build_support::verify_inventory_closure(
            BUILD,
            HOST,
            &consumer,
            PROBE,
            &registry_only_facts,
        )
        .expect_err("a registry-only layout fixture must fail closed");
        assert_eq!(
            registry_only,
            "manifested ABI fact lacks producer: ABI layout::C_UCHAR_WIDTH"
        );

        let unregistered_errno =
            consumer_fixture("error.kind() == io::ErrorKind::PermissionDenied;");
        let error =
            build_support::verify_inventory_closure(BUILD, HOST, &unregistered_errno, PROBE, FACTS)
                .expect_err("an unregistered consumer errno fixture must fail closed");
        assert_eq!(
            error,
            "unmanifested producer ABI fact: errno::PermissionDenied"
        );

        let missing_errno_facts = [("ERRNO_EEXIST", 17)];
        let error = build_support::verify_inventory_closure(
            BUILD,
            HOST,
            &consumer,
            PROBE,
            &missing_errno_facts,
        )
        .expect_err("an errno fact without a consumer fixture must fail closed");
        assert_eq!(
            error,
            "manifested ABI fact lacks producer: errno::AlreadyExists"
        );

        let not_found_consumer = consumer_fixture("error.kind() == io::ErrorKind::NotFound;");
        let observer_facts = [("ERRNO_ENOENT", 2)];
        let error = build_support::verify_inventory_closure(
            BUILD,
            HOST,
            &not_found_consumer,
            PROBE,
            &observer_facts,
        )
        .expect_err("a registered fact without a probe label must fail closed");
        assert_eq!(
            error,
            "manifested ABI fact lacks observer query: ERRNO_ENOENT"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn manifest_identity_accepts_match_and_rejects_mismatch() {
        assert_target_abi_identity(TARGET_ABI_MANIFEST_HASH).expect("matching manifest");
        let mut mismatch = TARGET_ABI_MANIFEST_HASH;
        mismatch[31] ^= 1;
        assert_eq!(
            assert_target_abi_identity(mismatch),
            Err(TargetAbiIdentityError::HashMismatch)
        );
    }

    #[test]
    fn public_components_reject_unrooted_or_ambiguous_inputs() {
        for invalid in [b"".as_slice(), b".", b"..", b"a/b", b"a\0b"] {
            assert_eq!(
                PathComponent::new(invalid).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
        assert_eq!(PathComponent::new(&[0xff]).unwrap().as_bytes(), &[0xff]);
    }

    /// Promise class: durable invariant (spec 38 §1.12).
    ///
    /// MEASURED: `remove_directory_tree` of a link to a directory, and of a
    /// directory, when the look at the entry fails; and of a directory with
    /// mode 000, empty and full, beside `remove_dir_all` of its twin. CLAIMED:
    /// an entry that could not be looked at is not removed, and a look needs no
    /// permission on the entry, so it refuses no directory that could be
    /// removed. THE GAP: the failure is scripted. A link that takes the
    /// directory's name after the look is not covered.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_tree_that_could_not_be_looked_at_is_not_removed() {
        use std::os::unix::fs::PermissionsExt;
        const EIO: i32 = 5;
        let directory =
            std::env::temp_dir().join(format!("ken-tree-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(directory.join("d")).unwrap();
        std::fs::write(directory.join("d/x"), b"x").unwrap();
        std::os::unix::fs::symlink("d", directory.join("ld")).unwrap();
        let root = open_root(&RootPath::new(&directory).unwrap()).unwrap();
        let remove = |name: &str| {
            remove_directory_tree(&root, &PathComponent::new(name.as_bytes()).unwrap())
                .map_err(|error| error.into_io_error().raw_os_error())
        };
        let looked = ["ld", "d"].map(|name| {
            crate::look_v1::with_failing_look(crate::look_v1::Look::Removal, EIO, || remove(name))
        });
        let kept = std::fs::symlink_metadata(directory.join("ld")).is_ok()
            && directory.join("d/x").is_file();

        let sealed = ["empty", "full"].map(|name| {
            let twin = format!("{name}-twin");
            for made in [name, &twin] {
                let made = directory.join(made);
                std::fs::create_dir(&made).unwrap();
                if name == "full" {
                    std::fs::write(made.join("x"), b"x").unwrap();
                }
                std::fs::set_permissions(&made, std::fs::Permissions::from_mode(0)).unwrap();
            }
            let twin_removed = std::fs::remove_dir_all(directory.join(&twin))
                .map_err(|error| error.raw_os_error());
            (name, remove(name), twin_removed)
        });
        for name in ["empty", "full", "empty-twin", "full-twin"] {
            let _ = std::fs::set_permissions(
                directory.join(name),
                std::fs::Permissions::from_mode(0o700),
            );
        }
        std::fs::remove_dir_all(&directory).unwrap();

        assert_eq!(looked, [Err(Some(EIO)), Err(Some(EIO))]);
        assert!(kept, "something was removed");
        for (name, removed, twin_removed) in sealed {
            eprintln!("mode 000, {name}: {removed:?}");
            assert_eq!(removed, twin_removed, "mode 000, {name}");
        }
    }

    /// A new directory under the temporary one, removed again at the end.
    #[cfg(target_os = "linux")]
    struct Listed(PathBuf);

    #[cfg(target_os = "linux")]
    impl Drop for Listed {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(target_os = "linux")]
    impl Listed {
        /// With `files` files whose names have 200 octets, so that a read of
        /// 32768 octets of records takes fewer than 150 of them.
        fn new(name: &str, files: usize) -> Self {
            let path = std::env::temp_dir()
                .join(format!("ken-host-listed-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir(&path).unwrap();
            for i in 0..files {
                std::fs::write(path.join(format!("{i:0200}")), b"").unwrap();
            }
            Listed(path)
        }

        fn open(&self) -> ResourceHandleV1 {
            let parent = RootPath::new(self.0.parent().unwrap()).unwrap();
            let name = self.0.file_name().unwrap().as_encoded_bytes();
            open_resource_at_v1(
                &open_root(&parent).unwrap(),
                &PathComponent::new(name).unwrap(),
                OpenRequest::ReadDirectory,
            )
            .unwrap()
        }

        /// The batches of a new handle, up to the end.
        fn batches(&self) -> Vec<Vec<DirEntryV1>> {
            let handle = self.open();
            std::iter::from_fn(|| match read_directory_batch(&handle).unwrap() {
                DirectoryBatch::Entries(entries) => Some(entries),
                DirectoryBatch::End => None,
            })
            .collect()
        }
    }

    /// Promise class: durable invariant (spec 38 §1.14.2).
    ///
    /// MEASURED: the batches of a real directory of 400 files, a directory and
    /// a link, when its reads give no kinds and some entries of the first read
    /// are removed before their kind is asked for: none, a middle one, the last
    /// one and all of them; and a directory whose only entry goes like that.
    /// CLAIMED: an entry that has gone is left out and nothing else changes,
    /// not even where one batch ends and the next begins. THE GAP: the missing
    /// kinds are scripted, since the usual file systems give them; the
    /// removals and what the host answers to them are real.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_entry_that_has_gone_is_left_out_of_its_batch() {
        let directory = Listed::new("gone", 400);
        std::fs::create_dir(directory.0.join("d")).unwrap();
        std::os::unix::fs::symlink("d", directory.0.join("l")).unwrap();
        let removing = |directory: &Listed, gone: Vec<Vec<u8>>| {
            let path = directory.0.clone();
            crate::look_v1::with_no_kinds(
                move |name| {
                    if gone.iter().any(|gone| gone == name) {
                        let path = path.join(std::str::from_utf8(name).unwrap());
                        std::fs::remove_file(&path)
                            .or_else(|_| std::fs::remove_dir(&path))
                            .unwrap();
                    }
                },
                || directory.batches(),
            )
        };
        let whole = directory.batches();
        assert!(whole.len() > 2, "precondition: more than two reads");
        assert_eq!(removing(&directory, vec![]), whole, "asked for each kind");

        type Chosen = fn(usize) -> std::ops::Range<usize>;
        let cases: [(&str, Chosen); 3] = [
            ("a middle one", |count| count / 2..count / 2 + 1),
            ("the last one", |count| count - 1..count),
            ("all", |count| 0..count),
        ];
        for (which, chosen) in cases {
            let mut expected = directory.batches();
            let chosen = chosen(expected[0].len());
            let gone = expected[0].drain(chosen);
            let gone: Vec<Vec<u8>> = gone.map(|entry| entry.name).collect();
            expected.retain(|batch| !batch.is_empty());
            assert!(!expected.is_empty(), "precondition: {which} leaves entries");
            assert_eq!(removing(&directory, gone), expected, "{which} gone");
        }

        let single = Listed::new("single", 1);
        let only = single.batches()[0][0].name.clone();
        assert!(removing(&single, vec![only]).is_empty(), "the only one gone");
    }

    /// Promise class: durable invariant (spec 38 §1.14.2).
    ///
    /// MEASURED: two reads of a real directory that was removed after it was
    /// opened, and of one removed after its first batch; and the answer when
    /// the read, or the question for one entry's kind, fails with EIO.
    /// CLAIMED: a removed directory is at its end, and any other failure is an
    /// error. THE GAP: EIO is scripted, and stands for the other errors.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_removed_directory_is_at_its_end_and_a_failed_read_is_not() {
        use crate::look_v1::{with_failing_look, with_no_kinds, Look};
        const EIO: i32 = 5;
        for (files, batches) in [(0, 0), (3, 0), (400, 1)] {
            let directory = Listed::new("removed", files);
            let handle = directory.open();
            for _ in 0..batches {
                let Ok(DirectoryBatch::Entries(entries)) = read_directory_batch(&handle) else {
                    panic!("precondition: the first read has entries");
                };
                assert!(entries.len() < files, "precondition: and not all of them");
            }
            std::fs::remove_dir_all(&directory.0).unwrap();
            for read in 1..=2 {
                let found = read_directory_batch(&handle);
                assert!(
                    matches!(found, Ok(DirectoryBatch::End)),
                    "{files} files, {batches} batches, read {read}: {found:?}"
                );
            }
        }

        let directory = Listed::new("failing", 3);
        let failed = |look| {
            let handle = directory.open();
            let found = with_no_kinds(
                |_| {},
                || with_failing_look(look, EIO, || read_directory_batch(&handle)),
            );
            found.map(|_| ()).map_err(|error| error.raw_os_error())
        };
        assert_eq!(failed(Look::Read), Err(Some(EIO)));
        assert_eq!(failed(Look::EntryKind), Err(Some(EIO)));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn rooted_operations_preserve_bytes_and_nofollow_policy() {
        use std::os::unix::fs::symlink;
        use std::time::{SystemTime, UNIX_EPOCH};

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("ken-host-px1-{}-{unique}", std::process::id()));
        std::fs::create_dir(&directory).expect("temp root");

        let root_path = RootPath::new(&directory).expect("root path");
        let root = open_root(&root_path).expect("root handle");
        let file = PathComponent::new(&[b'f', 0xff]).expect("byte file");
        let created = open_at(&root, &file, OpenRequest::CreateNew).expect("create file");
        write_new(&created, b"one").expect("write");
        let file_handle = open_at(&root, &file, OpenRequest::ReadWrite).expect("reopen file");
        append(&file_handle, b"-two").expect("append");
        let appended = open_at(&root, &file, OpenRequest::Read).expect("open the whole file");
        assert_eq!(read(&appended).expect("read"), b"one-two");
        assert_eq!(metadata(&file_handle).expect("metadata").size, 7);

        let renamed = PathComponent::new(b"renamed").expect("renamed");
        rename(&root, &file, &root, &renamed).expect("rename");
        let link = PathComponent::new(b"link").expect("link");
        symlink("renamed", directory.join("link")).expect("symlink");
        assert_eq!(readlink_at(&root, &link).expect("readlink"), b"renamed");
        assert!(open_at(&root, &link, OpenRequest::Read).is_err());

        let subdir = PathComponent::new(b"subdir").expect("subdir");
        create_directory(&root, &subdir, false).expect("mkdir");
        let resource = open_resource_at_v1(&root, &subdir, OpenRequest::ReadDirectory)
            .expect("open empty subdirectory resource");
        assert!(matches!(read_directory_batch(&resource), Ok(DirectoryBatch::End)));
        let parent = open_resource_at_v1(&root, &subdir, OpenRequest::ReadDirectory)
            .expect("second directory resource");
        assert!(matches!(read_directory_batch(&parent), Ok(DirectoryBatch::End)));

        remove(&root, &link, RemoveKind::File).expect("unlink link");
        remove(&root, &renamed, RemoveKind::File).expect("unlink file");
        remove(&root, &subdir, RemoveKind::Directory).expect("rmdir");
        std::fs::remove_dir(&directory).expect("remove temp root");
    }

    /// Promise class: durable invariant (spec 38 §1.12.1).
    ///
    /// MEASURED: how a scope reads names for each spelling of its root, with a start
    /// folder that is `/` itself and with one that cannot be held. CLAIMED: only a
    /// declared `/` gives the names of the whole system, by its spelling and not by
    /// the folder that it opens; then a start folder that is missing is kept as an
    /// error and does not stop the program. THE GAP: the refusal to hold the folder
    /// is scripted; `cat_rt_fs_absolute_paths` in `ken-cli` has a real one.
    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_declared_slash_gives_the_names_of_the_whole_system() {
        let slash = || open_root(&RootPath::new("/")?);
        let scope = |spec: FsRootSpec, start: HostResult<RootedHandle>| {
            let uid = EffectiveUidSnapshotV1::scripted(1000);
            resolve_fs_root_spec_v1(&spec, || start, uid, RightSet::READ, SymlinkPolicy::NoFollow)
        };
        let here = FsRootSpec::ExecutionStartCwd(Vec::new());
        assert_eq!(scope(here.clone(), slash()).unwrap().names, FsNames::FromRoot);
        for (spelling, whole) in [
            ("/", true),
            ("//", true),
            ("/.", true),
            ("/./", true),
            ("/proc", false),
            ("/proc/..", false),
            ("/..", false),
        ] {
            let spec = FsRootSpec::Absolute(spelling.into());
            let found = scope(spec, slash()).unwrap().names;
            assert_eq!(found != FsNames::FromRoot, whole, "{spelling}");
        }
        let refused = || Err(io::Error::from(io::ErrorKind::PermissionDenied).into());
        let lost = scope(FsRootSpec::Absolute(b"/".to_vec()), refused()).unwrap();
        let start = Err(IoErrorIdentityV1::PermissionDenied);
        assert_eq!(lost.names, FsNames::WholeSystem { start });
        assert!(scope(here, refused()).is_err(), "it is the root here");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn cwd_root_is_resolved_once_and_preserves_scope_and_symlink_denials() {
        use std::os::unix::fs::symlink;
        use std::time::{SystemTime, UNIX_EPOCH};

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let parent =
            std::env::temp_dir().join(format!("ken-host-px15-{}-{unique}", std::process::id()));
        let start = parent.join("start");
        std::fs::create_dir_all(start.join("data")).expect("start tree");
        std::fs::write(start.join("data/value"), b"original").expect("original file");
        let cwd = open_root(&RootPath::new(&start).unwrap()).expect("startup cwd handle");

        let scope = resolve_fs_root_spec_v1(
            &FsRootSpec::ExecutionStartCwd(b"data".to_vec()),
            || Ok(cwd.clone()),
            EffectiveUidSnapshotV1::scripted(1000),
            RightSet::READ,
            SymlinkPolicy::NoFollow,
        )
        .expect("resolve root at init");
        let FsHandle::Posix(stored_root) = scope.root else {
            panic!("linux root must be a descriptor")
        };

        std::fs::rename(&start, parent.join("moved")).expect("move startup cwd");
        std::fs::create_dir_all(start.join("data")).expect("replacement tree");
        std::fs::write(start.join("data/value"), b"replacement").expect("replacement file");
        let value = open_at(
            &stored_root,
            &PathComponent::new(b"value").unwrap(),
            OpenRequest::Read,
        )
        .expect("stored handle remains live");
        assert_eq!(read(&value).unwrap(), b"original");

        let fresh_cwd = open_root(&RootPath::new(&start).unwrap()).expect("fresh moved cwd");
        let fresh = resolve_fs_root_spec_v1(
            &FsRootSpec::ExecutionStartCwd(b"data".to_vec()),
            || Ok(fresh_cwd.clone()),
            EffectiveUidSnapshotV1::scripted(1000),
            RightSet::READ,
            SymlinkPolicy::NoFollow,
        )
        .expect("fresh resolver reaches replacement");
        let FsHandle::Posix(fresh_root) = fresh.root else {
            panic!("linux root must be a descriptor")
        };
        let replacement = open_at(
            &fresh_root,
            &PathComponent::new(b"value").unwrap(),
            OpenRequest::Read,
        )
        .unwrap();
        assert_eq!(read(&replacement).unwrap(), b"replacement");

        assert!(matches!(
            resolve_fs_root_spec_v1(
                &FsRootSpec::ExecutionStartCwd(b"../escape".to_vec()),
                || Ok(cwd.clone()),
                EffectiveUidSnapshotV1::scripted(1000),
                RightSet::READ,
                SymlinkPolicy::NoFollow,
            ),
            Err(FsRootResolveError::ScopeEscape)
        ));
        symlink(parent.join("moved/data"), start.join("link")).expect("outgoing symlink");
        assert!(matches!(
            resolve_fs_root_spec_v1(
                &FsRootSpec::ExecutionStartCwd(b"link".to_vec()),
                || Ok(fresh_cwd.clone()),
                EffectiveUidSnapshotV1::scripted(1000),
                RightSet::READ,
                SymlinkPolicy::NoFollow,
            ),
            Err(FsRootResolveError::SymlinkDenied)
        ));

        std::fs::remove_dir_all(parent).expect("remove PX15 tree");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn scripted_home_lookup_binds_isolated_roots_once_and_preserves_denials() {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::symlink;
        use std::time::{SystemTime, UNIX_EPOCH};

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let parent =
            std::env::temp_dir().join(format!("ken-host-px16-{}-{unique}", std::process::id()));
        let cwd_path = parent.join("cwd");
        let home_a = parent.join("home-a");
        let home_b = parent.join("home-b");
        for (home, bytes) in [(&home_a, b"A".as_slice()), (&home_b, b"B".as_slice())] {
            std::fs::create_dir_all(home.join("data")).unwrap();
            std::fs::write(home.join("data/value"), bytes).unwrap();
        }
        std::fs::create_dir_all(&cwd_path).unwrap();
        symlink(&parent, home_a.join("link")).unwrap();
        let cwd = open_root(&RootPath::new(&cwd_path).unwrap()).unwrap();
        let uid_a = EffectiveUidSnapshotV1::scripted(1001);
        let uid_b = EffectiveUidSnapshotV1::scripted(1002);

        for (uid, home, expected) in [
            (uid_a, &home_a, b"A".as_slice()),
            (uid_b, &home_b, b"B".as_slice()),
        ] {
            let calls = std::rc::Rc::new(std::cell::Cell::new(0));
            let lookup = ScriptedHomeLookup {
                expected_uid: uid,
                result: Ok(home.as_os_str().as_bytes().to_vec()),
                calls: calls.clone(),
            };
            let scope = resolve_fs_root_spec_with_lookup_v1(
                &FsRootSpec::EffectiveUserHome(b"data".to_vec()),
                || Ok(cwd.clone()),
                uid,
                RightSet::READ,
                SymlinkPolicy::NoFollow,
                &lookup,
            )
            .unwrap();
            assert_eq!(calls.get(), 1, "one account lookup per initialization");
            let FsHandle::Posix(root) = scope.root else {
                panic!("home root must be descriptor-backed")
            };
            let value = open_at(
                &root,
                &PathComponent::new(b"value").unwrap(),
                OpenRequest::Read,
            )
            .unwrap();
            assert_eq!(read(&value).unwrap(), expected);
        }

        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let lookup = ScriptedHomeLookup {
            expected_uid: uid_a,
            result: Ok(home_a.as_os_str().as_bytes().to_vec()),
            calls,
        };
        assert!(matches!(
            resolve_fs_root_spec_with_lookup_v1(
                &FsRootSpec::EffectiveUserHome(b"../escape".to_vec()),
                || Ok(cwd.clone()),
                uid_a,
                RightSet::READ,
                SymlinkPolicy::NoFollow,
                &lookup,
            ),
            Err(FsRootResolveError::HomeRootResolution(
                HomeRootResolutionFailureV1::ScopeEscape
            ))
        ));
        assert!(matches!(
            resolve_fs_root_spec_with_lookup_v1(
                &FsRootSpec::EffectiveUserHome(b"link".to_vec()),
                || Ok(cwd.clone()),
                uid_a,
                RightSet::READ,
                SymlinkPolicy::NoFollow,
                &lookup,
            ),
            Err(FsRootResolveError::HomeRootResolution(
                HomeRootResolutionFailureV1::SymlinkDenied
            ))
        ));
        assert!(matches!(
            resolve_fs_root_spec_with_lookup_v1(
                &FsRootSpec::EffectiveUserHome(b"missing".to_vec()),
                || Ok(cwd.clone()),
                uid_a,
                RightSet::READ,
                SymlinkPolicy::NoFollow,
                &lookup,
            ),
            Err(FsRootResolveError::HomeRootResolution(
                HomeRootResolutionFailureV1::RootOpen(IoErrorIdentityV1::NotFound)
            ))
        ));
        std::fs::remove_dir_all(parent).unwrap();
    }
}

#[cfg(test)]
mod abi_m1_d0_probe {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::collections::{BTreeMap, BTreeSet};

    fn hex_lower(bytes: &[u8; 32]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn canonical_projection(family: AbiFamily, facility_version: u32, facts: &[AbiFact]) -> String {
        let mut out = format!(
            "family={}\nfacility_version={facility_version}\n",
            family.canonical_name()
        );
        if family == AbiFamily::TargetIdentity {
            out.push_str(&format!(
                "target_arch={}\ntarget_endianness={}\n",
                TARGET_ABI.target_arch, TARGET_ABI.target_endianness
            ));
        }
        out.push_str(&format!("fact_count={}\n", facts.len()));
        for fact in facts {
            out.push_str(&format!("fact={}|{}\n", fact.name, fact.value));
        }
        out
    }

    fn canonical_manifest(hashes: &BTreeMap<AbiFamily, [u8; 32]>) -> String {
        let mut out = format!(
            "schema={}\ntarget={}\ntarget_os={}\nbackend={}\n",
            TARGET_ABI.schema_version, TARGET_ABI.target, TARGET_ABI.target_os, TARGET_ABI.backend
        );
        for dependency in TARGET_ABI.dependencies {
            out.push_str(&format!(
                "dependency={}|{}|{}|{}\n",
                dependency.name,
                dependency.version,
                dependency.checksum,
                dependency.features.join(",")
            ));
        }
        out.push_str(&format!("family_count={}\n", TARGET_ABI.families.len()));
        for projection in TARGET_ABI.families {
            let hash = hashes
                .get(&projection.family)
                .expect("every generated family has a supplied hash");
            out.push_str(&format!(
                "family={}|{}|{}|{}\n",
                projection.family.canonical_name(),
                projection.facility_version,
                projection.facts.len(),
                hex_lower(hash)
            ));
        }
        out
    }

    /// **`ABI-M1` `D0` -- the family schema is derived, not hand-maintained.**
    ///
    /// Asserts named memberships and a structural property, never a count:
    /// a count is a proxy a compensating duplicate defeats, and `ABI-R3` `D3`
    /// removed exactly that shape from the operation inventory.
    #[test]
    fn the_family_inventory_is_derived_and_duplicate_free() {
        for named in [
            AbiFamily::TargetIdentity,
            AbiFamily::OpenFlags,
            AbiFamily::AtFlags,
            AbiFamily::Mode,
            AbiFamily::SyscallNumber,
            AbiFamily::Errno,
        ] {
            assert!(
                AbiFamily::ALL.contains(&named),
                "{named:?} must appear in the derived family inventory"
            );
        }
        let mut seen: Vec<AbiFamily> = Vec::new();
        for family in AbiFamily::ALL {
            assert!(
                !seen.contains(&family),
                "{family:?} appears twice in the derived inventory, which is exactly \
                 the defect a length check cannot see"
            );
            seen.push(family);
        }
    }

    /// **`ABI-M1` `D1` -- the INSTANCE-level closure control.**
    ///
    /// The KIND side is compile-time: a variant added without threading is
    /// `error[E0004]`. But that cannot see a DATA omission -- `build.rs`
    /// emitting five projections when the enum holds six compiles fine and
    /// silently drops a family from the manifest. This is the fail-closed
    /// instance check that closes it, the same two-tier shape the checked-IH
    /// dispatcher ruling settled on.
    #[test]
    fn the_generated_projections_cover_every_family_exactly_once() {
        assert_eq!(
            TARGET_ABI.backend, "linux_raw",
            "the native-only build guard must refuse before producing an unsupported manifest"
        );
        for family in AbiFamily::ALL {
            let matches = TARGET_ABI
                .families
                .iter()
                .filter(|projection| projection.family == family)
                .count();
            assert_eq!(
                matches, 1,
                "{family:?} must have exactly one generated projection; a family the \
                 generator does not emit is dropped from the manifest silently"
            );
        }
        assert_eq!(
            TARGET_ABI.families.len(),
            AbiFamily::COUNT,
            "the generator emitted a projection for a family outside the sealed set"
        );
    }

    /// The projections PARTITION the flat fact list: every fact appears in
    /// exactly one family, and no fact is invented or dropped.
    #[test]
    fn the_family_projections_partition_the_flat_facts() {
        if TARGET_ABI.backend != "linux_raw" {
            return;
        }
        let mut from_families: Vec<&str> = TARGET_ABI
            .families
            .iter()
            .flat_map(|projection| projection.facts.iter().map(|fact| fact.name))
            .collect();
        let mut flat: Vec<&str> = TARGET_ABI.facts.iter().map(|fact| fact.name).collect();
        from_families.sort_unstable();
        flat.sort_unstable();
        assert_eq!(
            from_families, flat,
            "the family projections must partition the flat fact list exactly -- a \
             difference means a fact was dropped from every projection or invented \
             into one"
        );
    }

    /// Promise class: normative compatibility vector. Schema v2's target-
    /// identity projection explicitly carries the native architecture, byte
    /// order, pointer layout, and every non-extended C arithmetic rank mirrored
    /// by `core::ffi`. Alignments are bytes; widths are bits.
    ///
    /// MEASURED: the generated target strings equal the executing Rust target,
    /// and the target-identity fact-name set equals this contract inventory.
    /// CLAIMED: target identity is explicit rather than inferred from unrelated
    /// flag/layout families. THE GAP: C-header agreement is a separate axis,
    /// covered by the whole-population probe comparison in the parent module.
    #[test]
    fn schema_v2_target_identity_carries_the_bounded_layout_inventory() {
        assert_eq!(TARGET_ABI.backend, "linux_raw");
        assert_eq!(TARGET_ABI.schema_version, 2);
        assert_eq!(TARGET_ABI.target_arch, std::env::consts::ARCH);
        let expected_endianness = if cfg!(target_endian = "little") {
            "little"
        } else {
            "big"
        };
        assert_eq!(TARGET_ABI.target_endianness, expected_endianness);
        assert_eq!(TARGET_ABI.manifest_hash, TARGET_ABI_MANIFEST_HASH);
        let target_identity = TARGET_ABI
            .families
            .iter()
            .find(|projection| projection.family == AbiFamily::TargetIdentity)
            .expect("the native manifest has a target-identity projection");
        let actual = target_identity
            .facts
            .iter()
            .map(|fact| fact.name)
            .collect::<BTreeSet<_>>();
        let expected = BTreeSet::from([
            "POINTER_WIDTH",
            "POINTER_ALIGNMENT",
            "C_CHAR_WIDTH",
            "C_CHAR_ALIGNMENT",
            "C_SHORT_WIDTH",
            "C_SHORT_ALIGNMENT",
            "C_INT_WIDTH",
            "C_INT_ALIGNMENT",
            "C_LONG_WIDTH",
            "C_LONG_ALIGNMENT",
            "C_LONG_LONG_WIDTH",
            "C_LONG_LONG_ALIGNMENT",
            "C_FLOAT_WIDTH",
            "C_FLOAT_ALIGNMENT",
            "C_DOUBLE_WIDTH",
            "C_DOUBLE_ALIGNMENT",
        ]);
        assert_eq!(actual, expected);
        assert!(
            TARGET_ABI
            .families
            .iter()
                .all(|projection| projection.facility_version == 1)
        );
    }

    /// Promise class: durable invariant. Each projection hash covers exactly
    /// one family and the top hash is composed from those projection hashes.
    ///
    /// MEASURED: an independent canonical reconstruction reproduces every
    /// projection and the top manifest. Perturbing one OpenFlags fact changes
    /// only OpenFlags' recomputed projection and the recomputed top hash.
    /// CLAIMED: family hashing is compositional and mutation-local. THE GAP:
    /// cryptographic collision resistance is supplied by SHA-256 rather than
    /// established by this test.
    #[test]
    fn family_projection_hashes_compose_and_one_family_mutation_is_local() {
        assert_eq!(TARGET_ABI.backend, "linux_raw");
        let mut baseline_hashes = BTreeMap::new();
        for projection in TARGET_ABI.families {
            let recomputed: [u8; 32] = Sha256::digest(
                canonical_projection(
                    projection.family,
                    projection.facility_version,
                    projection.facts,
                )
                .as_bytes(),
            )
            .into();
            assert_eq!(recomputed, projection.projection_hash);
            assert!(
                baseline_hashes
                    .insert(projection.family, projection.projection_hash)
                    .is_none(),
                "a family projection was emitted twice"
            );
        }
        let baseline_canonical = canonical_manifest(&baseline_hashes);
        assert_eq!(baseline_canonical, TARGET_ABI_CANONICAL);
        let baseline_top: [u8; 32] = Sha256::digest(baseline_canonical.as_bytes()).into();
        assert_eq!(baseline_top, TARGET_ABI_MANIFEST_HASH);

        let chosen = TARGET_ABI
            .families
            .iter()
            .find(|projection| projection.family == AbiFamily::OpenFlags)
            .expect("OpenFlags is an enabled native family");
        let mut mutated_facts = chosen.facts.to_vec();
        mutated_facts[0].value ^= 1;
        let mutated_hash: [u8; 32] = Sha256::digest(
            canonical_projection(chosen.family, chosen.facility_version, &mutated_facts).as_bytes(),
        )
        .into();
        let mut mutated_hashes = baseline_hashes.clone();
        mutated_hashes.insert(chosen.family, mutated_hash);
        let changed = AbiFamily::ALL
            .into_iter()
            .filter(|family| baseline_hashes.get(family) != mutated_hashes.get(family))
            .collect::<Vec<_>>();
        assert_eq!(changed, vec![AbiFamily::OpenFlags]);
        let mutated_top: [u8; 32] =
            Sha256::digest(canonical_manifest(&mutated_hashes).as_bytes()).into();
        assert_ne!(mutated_top, baseline_top);
    }

    /// Every family names itself canonically, and the names are distinct --
    /// the manifest hashes over these spellings, so an alias would silently
    /// merge two families' projections.
    #[test]
    fn canonical_family_names_are_distinct() {
        let mut seen: Vec<&'static str> = Vec::new();
        for family in AbiFamily::ALL {
            let name = family.canonical_name();
            assert!(
                !name.is_empty(),
                "{family:?} must carry a canonical spelling"
            );
            assert!(
                !seen.contains(&name),
                "canonical name {name:?} is shared by two families; the manifest \
                 hashes over it, so an alias would merge their projections"
            );
            seen.push(name);
        }
    }
}
