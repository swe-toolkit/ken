//! The sole raw native host ABI boundary.
//!
//! Raw fields are validated here, then converted to the same typed request and
//! single safe dispatcher used by the interpreter-facing lane. The invocation
//! owns both the capability table and the reply arena.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::{self, Write};

use crate::revocation_v1::RevocationDomain;
use crate::{
    AUTH_FULL_ACCESS, AUTH_NO_ACCESS, AUTH_READ_ONLY, CanonicalOutcomeV1, CanonicalReplyV1, CanonicalRequestV1,
    Cap, CapabilityGrantV1, CapabilityTableV1, CapabilityTokenV1, ConsoleStreamV1, CreatePolicyV1,
    EffectEvent, FileErrorCauseV1, FsHandle, FsIdentity, FsRootSpec, HostEffectBackendV1,
    HostOpV1, HeldTreeV1, IoErrorIdentityV1, LastLinkV1, LeafSuffixV1, OpenRequest, OperandV1,
    PathComponent, ResolvedV1, RootPath, RootedHandle, SymlinkPolicy, dispatch_host_op_v1,
};

mod reply_arena;
pub use reply_arena::ReplyArenaV1;

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn ken_host_abi_v1_establish_sigpipe_ignore() -> std::ffi::c_int;
}

#[derive(Debug)]
struct ProcessPostureV1(());

/// Immutable observation of the process effective UID at startup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveUidSnapshotV1(u32);

impl EffectiveUidSnapshotV1 {
    pub(crate) const fn raw(self) -> u32 {
        self.0
    }
    pub fn is_root(self) -> bool {
        self.0 == 0
    }

    /// Constructs a scripted host observation for discriminator tests.
    /// Production runners use `observe_effective_uid_v1` instead.
    #[doc(hidden)]
    pub const fn scripted(raw: u32) -> Self {
        Self(raw)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RootExecutionDeniedV1;

/// The single pure effective-root admission check shared by both executors.
pub fn admit_root_execution(
    effective_uid: EffectiveUidSnapshotV1,
    allow_root_execution: bool,
) -> Result<(), RootExecutionDeniedV1> {
    if effective_uid.is_root() && !allow_root_execution {
        Err(RootExecutionDeniedV1)
    } else {
        Ok(())
    }
}

/// Reads the v1 privilege predicate once through Ken's audited rustix boundary.
/// This is runtime-trusted and target-validated evidence, never a Ken proof.
pub fn observe_effective_uid_v1() -> Result<EffectiveUidSnapshotV1, ()> {
    #[cfg(test)]
    if let Some(scripted) = SCRIPTED_EFFECTIVE_UID_V1.with(std::cell::Cell::get) {
        return scripted.map(EffectiveUidSnapshotV1::scripted);
    }
    #[cfg(target_os = "linux")]
    {
        Ok(EffectiveUidSnapshotV1(rustix::process::geteuid().as_raw()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(())
    }
}

#[cfg(test)]
thread_local! {
    static SCRIPTED_EFFECTIVE_UID_V1: std::cell::Cell<Option<Result<u32, ()>>> = const {
        std::cell::Cell::new(None)
    };
}

#[cfg(test)]
pub(crate) fn with_scripted_effective_uid_v1<T>(raw: u32, run: impl FnOnce() -> T) -> T {
    with_observed_effective_uid_v1(Ok(raw), run)
}

/// As `with_scripted_effective_uid_v1`; `Err` is a user that is not known.
#[cfg(test)]
pub(crate) fn with_observed_effective_uid_v1<T>(
    observed: Result<u32, ()>,
    run: impl FnOnce() -> T,
) -> T {
    SCRIPTED_EFFECTIVE_UID_V1.with(|slot| {
        let previous = slot.replace(Some(observed));
        let result = run();
        slot.set(previous);
        result
    })
}

#[cfg(test)]
thread_local! {
    static AFTER_WALK_V1: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs `change` once in `run`, between the walk of the first path and the open
/// of its last name. Another process could do the same at that moment.
#[cfg(test)]
fn with_change_after_walk_v1<T>(change: impl FnOnce() + 'static, run: impl FnOnce() -> T) -> T {
    AFTER_WALK_V1.with(|slot| *slot.borrow_mut() = Some(Box::new(change)));
    let result = run();
    let left = AFTER_WALK_V1.with(|slot| slot.borrow_mut().take());
    assert!(left.is_none(), "no path was walked");
    result
}

fn establish_process_posture_v1(
    effective_uid: Result<EffectiveUidSnapshotV1, ()>,
    allow_root_execution: bool,
) -> Result<ProcessPostureV1, PostureErrorV1> {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: this calls Ken's own no-argument C companion. The companion
        // obtains sigaction's layout and constants from the target headers,
        // installs SIG_IGN, retains no pointer, and returns only status.
        if unsafe { ken_host_abi_v1_establish_sigpipe_ignore() } == 0 {
            admit_root_execution(
                effective_uid.map_err(|_| PostureErrorV1::HostPostureUnavailable)?,
                allow_root_execution,
            )
            .map_err(|_| PostureErrorV1::RootExecutionDenied)?;
            Ok(ProcessPostureV1(()))
        } else {
            Err(PostureErrorV1::HostPostureUnavailable)
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (effective_uid, allow_root_execution);
        Err(PostureErrorV1::HostPostureUnavailable)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PostureErrorV1 {
    HostPostureUnavailable,
    RootExecutionDenied,
}

#[repr(C)]
pub(crate) struct HostInitResultV1 {
    context: *mut c_void,
    capability: u64,
    plan_hash: u64,
}

#[repr(C)]
struct SliceV1 {
    data: *const u8,
    len: usize,
}

impl SliceV1 {
    fn of(bytes: &[u8]) -> Self {
        Self { data: bytes.as_ptr(), len: bytes.len() }
    }
}

#[repr(C)]
struct ConsoleWriteRequestV1 {
    stream: u64,
    bytes: SliceV1,
}

#[repr(C)]
struct ConsoleReadRequestV1 {
    stream: u64,
    limit: u64,
}

#[repr(C)]
struct ConsoleStreamRequestV1 {
    stream: u64,
}

#[repr(C)]
// C has no zero-sized records; zero-arity requests never read this byte.
#[allow(dead_code)]
struct UnitRequestV1 {
    reserved: u8,
}

#[repr(C)]
struct FsReadFileRequestV1 {
    capability: u64,
    path: SliceV1,
}

#[repr(C)]
struct FsWriteFileRequestV1 {
    capability: u64,
    path: SliceV1,
    create_policy: u64,
    bytes: SliceV1,
}

#[repr(C)]
struct FsAppendFileRequestV1 {
    capability: u64,
    path: SliceV1,
    bytes: SliceV1,
}

#[repr(C)]
struct FsPathRequestV1 {
    capability: u64,
    path: SliceV1,
}

#[repr(C)]
struct FsCreateDirectoryRequestV1 {
    capability: u64,
    path: SliceV1,
    private: u64,
}

#[repr(C)]
struct FsEnterDirectoryRequestV1 {
    capability: u64,
    path: SliceV1,
    entry: u64,
}

#[repr(C)]
struct FsRecursivePathRequestV1 {
    capability: u64,
    recursive: u64,
    path: SliceV1,
}

/// A capability and two byte strings: the two paths of a rename or of a hard
/// link, or the text and the path of a symbolic link.
#[repr(C)]
struct FsRenameRequestV1 {
    capability: u64,
    source: SliceV1,
    destination: SliceV1,
}

/// A time as generated code writes it: a kind, and for a given time the sign and
/// the two limbs of its nanoseconds. Only the host divides.
#[repr(C)]
#[derive(Clone, Copy)]
struct FileTimeWireV1 {
    kind: u64,
    negative: u64,
    low: u64,
    high: u64,
}

impl FileTimeWireV1 {
    /// `None` for a record that no generated code writes.
    fn decoded(self) -> Option<crate::FileTimeV1> {
        let Self {
            kind,
            negative,
            low,
            high,
        } = self;
        match (kind, negative, low, high) {
            (FILE_TIME_UNCHANGED, 0, 0, 0) => Some(crate::FileTimeV1::Unchanged),
            (FILE_TIME_NOW, 0, 0, 0) => Some(crate::FileTimeV1::Now),
            (FILE_TIME_AT, 0 | 1, _, _) => {
                let magnitude = u128::from(high) << 64 | u128::from(low);
                Some(crate::FileTimeV1::at(match negative {
                    0 => i128::try_from(magnitude).ok(),
                    _ => 0_i128.checked_sub_unsigned(magnitude),
                }))
            }
            (FILE_TIME_OUT_OF_RANGE, 0, 0, 0) => Some(crate::FileTimeV1::OutOfRange),
            _ => None,
        }
    }
}

const FILE_TIME_UNCHANGED: u64 = 0;
const FILE_TIME_NOW: u64 = 1;
const FILE_TIME_AT: u64 = 2;
/// The nanoseconds have more than two limbs.
const FILE_TIME_OUT_OF_RANGE: u64 = 3;

#[repr(C)]
struct FsSetTimesRequestV1 {
    capability: u64,
    path: SliceV1,
    accessed: FileTimeWireV1,
    modified: FileTimeWireV1,
    entry: u64,
}

/// Each number has the kind that `optional_u64` reads.
#[repr(C)]
struct FsChangeOwnerRequestV1 {
    capability: u64,
    path: SliceV1,
    owner: u64,
    owner_kind: u64,
    group: u64,
    group_kind: u64,
    entry: u64,
}

/// An `Option Int` as generated code writes it: kind 0 for `None`, 1 for a number
/// that has no 64-bit form and 2 for one that has. `None` here is a pair that no
/// generated code writes.
fn optional_u64(value: u64, kind: u64) -> Option<Option<Option<u64>>> {
    match (kind, value) {
        (0, 0) => Some(None),
        (1, 0) => Some(Some(None)),
        (2, value) => Some(Some(Some(value))),
        _ => None,
    }
}

#[repr(C)]
struct FsChangeModeRequestV1 {
    capability: u64,
    path: SliceV1,
    mode: u16,
    entry: u64,
}

#[repr(C)]
struct FsOpenRequestV1 {
    capability: u64,
    path: SliceV1,
    mode: u64,
}

#[repr(C)]
struct ResourceRequestV1 {
    resource: u64,
}

#[repr(C)]
struct FsPositionedRequestV1 {
    file: u64,
    buffer: u64,
    file_offset: u64,
    buffer_start: u64,
    length: u64,
}

// PX8-SPAN-PROV: `FsWriteAt` carries the span's originating buffer acquisition
// so the shared dispatcher can reject a foreign-acquisition span before any
// backend write. `FsReadAt` keeps `FsPositionedRequestV1` (it mints the span).
#[repr(C)]
struct FsWriteAtRequestV1 {
    file: u64,
    buffer: u64,
    file_offset: u64,
    buffer_start: u64,
    length: u64,
    span_origin: u64,
}

#[repr(C)]
struct FsSetLengthRequestV1 {
    resource: u64,
    length: u64,
}

#[repr(C)]
struct FsSyncRequestV1 {
    resource: u64,
    mode: u64,
}

#[repr(C)]
struct ClockDeadlineRequestV1 {
    deadline: u64,
}

#[repr(C)]
struct EntropyRequestV1 {
    count: u64,
}

#[repr(C)]
struct BufferAllocateRequestV1 {
    capacity: u64,
}

#[repr(C)]
struct BufferFreezeRequestV1 {
    resource: u64,
    start: u64,
    length: u64,
    span_origin: u64,
}

#[repr(C)]
#[allow(dead_code)] // Manifest-covered V1 lane; native execution is deferred.
struct MappingAllocateRequestV1 {
    length: u64,
    protection: u8,
}

#[repr(C)]
#[allow(dead_code)] // Manifest-covered V1 lane; native execution is deferred.
struct MappingReadViewRequestV1 {
    resource: u64,
    start: u64,
    length: u64,
    span_origin: u64,
}

#[repr(C)]
struct BufferThawRequestV1 {
    resource: u64,
    start: u64,
    bytes: SliceV1,
}

#[repr(C)]
struct MappingWriteViewRequestV1 {
    resource: u64,
    start: u64,
    bytes: SliceV1,
    span_origin: u64,
}

#[repr(C)]
#[allow(dead_code)] // Manifest-covered V1 lane; native execution is deferred.
struct MappingAcquireFileRequestV1 {
    resource: u64,
    length: u64,
    protection: u8,
}

#[repr(C)]
struct ResourceStreamReadRequestV1 {
    stream: u64,
    buffer: u64,
    buffer_start: u64,
    length: u64,
}

#[repr(C)]
struct ResourceStreamWriteRequestV1 {
    stream: u64,
    buffer: u64,
    buffer_start: u64,
    length: u64,
    span_origin: u64,
}

#[repr(C)]
struct ProcessPlanOpenRequestV1 {
    capability: u64,
    program: SliceV1,
}

#[repr(C)]
struct ProcessPlanPushRequestV1 {
    plan: u64,
    field: u64,
    first: SliceV1,
    second: SliceV1,
    scalar: u64,
}

#[repr(C)]
struct ProcessSpawnRequestV1 { plan: u64 }
#[repr(C)]
struct ProcessTakePipeRequestV1 { child: u64, fd: u64 }
#[repr(C)]
struct ProcessWaitRequestV1 { child: u64 }
#[repr(C)]
struct ProcessSignalRequestV1 { child: u64, signal: u64 }

#[repr(C)]
struct ProcessChangeNicenessRequestV1 {
    capability: u64,
    lowers: u64,
    amount: u64,
}

#[repr(C)]
struct SocketAddressRecordV1 {
    family: u64,
    bytes: SliceV1,
    port: u64,
}

#[repr(C)]
struct NetListenRequestV1 {
    capability: u64,
    address: SocketAddressRecordV1,
}

#[repr(C)]
struct NetAcceptRequestV1 {
    listener: u64,
}

#[repr(C)]
struct NetConnectRequestV1 {
    capability: u64,
    address: SocketAddressRecordV1,
}

#[repr(C)]
struct NetReceiveRequestV1 {
    stream: u64,
    buffer: u64,
    buffer_start: u64,
    length: u64,
}

#[repr(C)]
struct NetSendRequestV1 {
    stream: u64,
    buffer: u64,
    buffer_start: u64,
    length: u64,
    span_origin: u64,
}

#[repr(C)]
struct NetShutdownRequestV1 {
    stream: u64,
    how: u64,
}

#[repr(C)]
struct NetLocalAddressRequestV1 {
    target: u64,
}

#[repr(C)]
struct NetDatagramBindRequestV1 {
    capability: u64,
    address: SocketAddressRecordV1,
}

#[repr(C)]
struct NetDatagramSendToRequestV1 {
    socket: u64,
    buffer: u64,
    buffer_start: u64,
    length: u64,
    span_origin: u64,
    peer: SocketAddressRecordV1,
}

#[repr(C)]
struct NetDatagramReceiveFromRequestV1 {
    socket: u64,
    buffer: u64,
    buffer_start: u64,
    length: u64,
}

// PX11-SOCKET-OPTION-FAMILIES: NetListenReusable reuses
// `NetListenRequestV1`. PX11-NATIVE-DATAGRAM-OPTION-PARITY Inc A decodes the
// two option records natively.
#[repr(C)]
struct NetStreamOptionSetRequestV1 {
    stream: u64,
    option: u64,
    enabled: u64,
}

#[repr(C)]
struct NetStreamOptionGetRequestV1 {
    stream: u64,
    option: u64,
}

#[repr(C)]
struct ResolveNameRequestV1 {
    capability: u64,
    name: SliceV1,
    port: u64,
}

/// `SystemUser` and `SystemGroup`. The number is 0 if `by_name` is 1, and the
/// name is empty if it is 0.
#[repr(C)]
struct AccountRequestV1 {
    by_name: u64,
    number: u64,
    name: SliceV1,
}

#[repr(C)]
struct AccountNameRequestV1 {
    name: SliceV1,
}

#[repr(C)]
struct ReadinessRegisterRequestV1 {
    set: u64,
    member: u64,
    member_kind: u64,
    interest: u64,
    mode: u64,
    tag: u64,
}

#[repr(C)]
struct ReadinessDeregisterRequestV1 {
    set: u64,
    tag: u64,
}

#[repr(C)]
struct ReadinessWaitRequestV1 {
    set: u64,
    deadline: u64,
    deadline_in_domain: u64,
}

#[repr(C)]
struct EventCounterAddRequestV1 {
    counter: u64,
    amount: u64,
}

#[repr(C)]
struct EventCounterTakeRequestV1 {
    counter: u64,
}

#[repr(C)]
struct MonotonicTimerArmRequestV1 {
    timer: u64,
    first: u64,
    first_in_domain: u64,
    period: u64,
    period_kind: u64,
}

#[repr(C)]
struct MonotonicTimerRequestV1 {
    timer: u64,
}

#[repr(C)]
struct SignalClaimOpenRequestV1 {
    signals: u64,
}

#[repr(C)]
struct SignalClaimRequestV1 {
    claim: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ResourceErrorReplyV1 {
    schema_version: u64,
    resource_kind: u64,
    identity: u64,
    io: u64,
    required: u64,
    held: u64,
    expected_kind: u64,
    actual_kind: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileMetadataReplyV1 {
    pub present: u64,
    pub size: u64,
    pub kind: u64,
    pub mode: u64,
    pub links: u64,
    pub device_major: u64,
    pub device_minor: u64,
    pub inode: u64,
    pub modified: [u8; 16],
    pub changed: [u8; 16],
    pub accessed: [u8; 16],
    pub born: [u8; 16],
    pub owner: u64,
    pub group: u64,
    pub blocks: u64,
    pub block_size: u64,
    pub special_major: u64,
    pub special_minor: u64,
}

const METADATA_PRESENT_MODE: u64 = 1;
const METADATA_PRESENT_LINKS: u64 = 2;
const METADATA_PRESENT_INODE: u64 = 4;
const METADATA_PRESENT_MODIFIED: u64 = 8;
const METADATA_PRESENT_CHANGED: u64 = 16;
const METADATA_PRESENT_ACCESSED: u64 = 32;
const METADATA_PRESENT_BORN: u64 = 64;
const METADATA_PRESENT_OWNER: u64 = 128;
const METADATA_PRESENT_GROUP: u64 = 256;
const METADATA_PRESENT_BLOCKS: u64 = 512;
const METADATA_PRESENT_SPECIAL_MAJOR: u64 = 1024;
const METADATA_PRESENT_SPECIAL_MINOR: u64 = 2048;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DatagramReceiptReplyV1 {
    received: u64,
    span_start: u64,
    fit: u64,
    sender: u64,
    sender_address: u64,
}

#[repr(C)]
struct HostReplyV1 {
    tag: u64,
    detail: u64,
    bytes: SliceV1,
    resource_error: ResourceErrorReplyV1,
    /// Named success-path field carrying the post-clamp effective request
    /// (BUDGET-EFF, `dec_1m6xdwjp2ttyn`). Set only for `ReadSome`/`Wrote`;
    /// zero otherwise. Never smuggled through `bytes`/`resource_error`.
    effective_request: u64,
    metadata: FileMetadataReplyV1,
    datagram: DatagramReceiptReplyV1,
}

const REPLY_UNIT: u64 = 0;
const REPLY_BOOL: u64 = 1;
const REPLY_BYTES: u64 = 2;
const REPLY_ERROR: u64 = 3;
const REPLY_RESOURCE: u64 = 4;
const REPLY_METADATA: u64 = 5;
const REPLY_RESOURCE_ERROR: u64 = 6;
const REPLY_READ_PROGRESS: u64 = 7;
const REPLY_WRITE_PROGRESS: u64 = 8;
const REPLY_CHILD_EXIT: u64 = 9;
const REPLY_SOCKET_ADDRESS: u64 = 10;
const REPLY_DATAGRAM_RECEIPT: u64 = 11;
const REPLY_SOCKET_ADDRESSES: u64 = 12;
const REPLY_READINESS: u64 = 13;
const REPLY_WOULD_BLOCK: u64 = 14;
const REPLY_SIGNAL: u64 = 15;
const REPLY_EVENT_COUNT: u64 = 16;
const REPLY_SYSTEM_NAMES: u64 = 17;
const REPLY_SYSTEM_PROCESSORS: u64 = 18;
const REPLY_PROCESS_IDENTITY: u64 = 19;
const REPLY_USER_ACCOUNT: u64 = 20;
const REPLY_GROUP_ACCOUNT: u64 = 21;
const REPLY_USER_GROUPS: u64 = 22;
const REPLY_NICENESS: u64 = 23;

struct ProcessContext {
    _posture: ProcessPostureV1,
    host: ProcessHost,
    #[allow(dead_code)] // D0 owns the domain; D1 wires admission through it.
    revocation: RevocationDomain,
    capabilities: CapabilityTableV1,
    resources: crate::ResourceTableV1,
    response_arena: ReplyArenaV1,
    /// The host calls so far, for `observation`. Empty if there is none.
    effect_trace: Vec<EffectEvent>,
    observation: Option<std::fs::File>,
    plan_hash: u64,
    capability: CapabilityTokenV1,
    region_end: Option<crate::ActivationRegionEndV1>,
}

struct ProcessHost;

/// A resolved scoped target: the opened parent, the leaf name, and whether
/// the target's spelling required the leaf to be a directory.
struct ScopedLeaf {
    parent: RootedHandle,
    leaf: PathComponent,
    directory_leaf: bool,
}

/// Where a scoped path ends.
enum ScopedTarget {
    /// The grant's root: the path names no component (empty, `.`, `./`), or
    /// a followed link led back to it. Both answer alike. No path ends here in a
    /// grant with the names of the whole system.
    Root(RootedHandle),
    /// Another directory that the walk holds: a followed link led back to it, or
    /// the path ended in `/.`, or in any way that names no entry of the whole
    /// system.
    Held(RootedHandle),
    /// What a last link on the proc file system led to, of any kind.
    Reached(RootedHandle),
    Leaf(ScopedLeaf),
}

/// What a write acts on.
enum LeafV1 {
    Named(ScopedLeaf),
    /// As `ScopedTarget::Reached`.
    Reached(RootedHandle),
}

impl ProcessHost {
    /// Resolve a path. `last` is what the operation does with a final link;
    /// the grant's policy decides every earlier one. The root is held as it
    /// is: no path component is resolved for it.
    fn target(
        grant: &CapabilityGrantV1,
        path: &[u8],
        last: LastLinkV1,
    ) -> Result<ScopedTarget, FileErrorCauseV1> {
        let operand = OperandV1::split(&grant.capability.scope().names, path)?;
        Self::operand_target(grant, &operand, last)
    }

    fn operand_target(
        grant: &CapabilityGrantV1,
        operand: &OperandV1,
        last: LastLinkV1,
    ) -> Result<ScopedTarget, FileErrorCauseV1> {
        let scope = grant.capability.scope();
        let from = operand.walk_from(&scope.root, FsHandle::posix)?;
        let resolved = crate::walk_scoped_v1(
            &HeldTreeV1,
            from,
            &operand.steps,
            operand.suffix,
            last,
            scope.symlink,
        )?;
        #[cfg(test)]
        if let Some(change) = AFTER_WALK_V1.with(|slot| slot.borrow_mut().take()) {
            change();
        }
        Ok(
            match resolved {
                ResolvedV1::Named {
                    parent,
                    name,
                    directory,
                } => ScopedTarget::Leaf(ScopedLeaf {
                    parent,
                    leaf: PathComponent::new(&name).map_err(host_error)?,
                    directory_leaf: directory,
                }),
                ResolvedV1::Held {
                    directory,
                    is_root: true,
                } => ScopedTarget::Root(directory),
                ResolvedV1::Held {
                    directory,
                    is_root: false,
                } => ScopedTarget::Held(directory),
                ResolvedV1::Reached(entry) => ScopedTarget::Reached(entry),
            },
        )
    }

    /// Resolve the target of an operation that needs a name in a parent. The
    /// root is no entry of the grant, so creating, removing, renaming or
    /// writing it is `InvalidInput`, before any host call. A path that ends at
    /// another directory leaves a write nothing but that directory.
    fn leaf(target: ScopedTarget) -> Result<LeafV1, FileErrorCauseV1> {
        match target {
            ScopedTarget::Leaf(leaf) => Ok(LeafV1::Named(leaf)),
            ScopedTarget::Reached(entry) => Ok(LeafV1::Reached(entry)),
            ScopedTarget::Root(_) => Err(FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput)),
            ScopedTarget::Held(_) => Err(FileErrorCauseV1::Io(IoErrorIdentityV1::IsDirectory)),
        }
    }

    /// Resolve the target of an operation that creates, removes or moves
    /// the entry its path names. A path that names none (`/`, `x/..`) is
    /// `InvalidInput` here, before any host call. So is a final `.` if
    /// `refuses_dot` is set: it names the leaf's self entry. `x/` still names the
    /// entry `x`.
    fn entry(
        grant: &CapabilityGrantV1,
        path: &[u8],
        refuses_dot: bool,
    ) -> Result<ScopedLeaf, FileErrorCauseV1> {
        let no_entry = FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput);
        let operand = OperandV1::split(&grant.capability.scope().names, path)?;
        if operand.names_no_entry() || refuses_dot && operand.suffix == LeafSuffixV1::Dot {
            return Err(no_entry);
        }
        match Self::operand_target(grant, &operand, LastLinkV1::Entry)? {
            ScopedTarget::Leaf(leaf) => Ok(leaf),
            // An entry that is named and not followed always has its directory.
            ScopedTarget::Root(_) | ScopedTarget::Held(_) | ScopedTarget::Reached(_) => {
                Err(no_entry)
            }
        }
    }

    /// `CreateNew` acts on the entry, so it finds a link, even a dangling
    /// one, already there. Every other write opens what the path names.
    fn write_rule(policy: CreatePolicyV1) -> LastLinkV1 {
        match policy {
            CreatePolicyV1::CreateNew | CreatePolicyV1::CreateNewPrivate => LastLinkV1::Entry,
            CreatePolicyV1::CreateOrTruncate | CreatePolicyV1::CreateOrKeep => LastLinkV1::Open,
        }
    }

    /// The leaf-open request for a target that only reads its leaf. A
    /// directory leaf opens with `O_DIRECTORY`, so a regular file there is
    /// `NotDirectory` and a directory takes the same path as without the
    /// suffix.
    fn read_request(target: &ScopedLeaf, request: OpenRequest) -> OpenRequest {
        if target.directory_leaf {
            OpenRequest::ReadDirectory
        } else {
            request
        }
    }

    /// The leaf-open request for a target that is only described or changed as an
    /// entry. It never opens the leaf for reading.
    fn metadata_request(target: &ScopedLeaf) -> OpenRequest {
        if target.directory_leaf {
            OpenRequest::MetadataDirectory
        } else {
            OpenRequest::Metadata
        }
    }

    /// The entry that new times or a new owner go to, held and never opened for
    /// reading: a link itself under `entry`, and otherwise what the policy makes
    /// of it.
    fn held_for_a_change(
        grant: &CapabilityGrantV1,
        path: &[u8],
        entry: bool,
    ) -> Result<RootedHandle, FileErrorCauseV1> {
        let last = LastLinkV1::of_change(entry);
        let held = match Self::target(grant, path, last)? {
            ScopedTarget::Held(held) | ScopedTarget::Root(held) => return Ok(held),
            ScopedTarget::Reached(entry) => entry,
            ScopedTarget::Leaf(target) => {
                let request = Self::metadata_request(&target);
                crate::open_at(&target.parent, &target.leaf, request).map_err(host_error)?
            }
        };
        // A link that the walk left alone or that appeared after it. The entry
        // checked is the entry changed.
        if !entry && crate::metadata(&held).map_err(host_error)?.kind == crate::FileKind::Symlink {
            return Err(last.held_link_refusal());
        }
        Ok(held)
    }

    /// A parent-resolving operation (remove, rename) through a directory
    /// leaf first probes that leaf, before it touches the entry, and
    /// refuses only when the kernel answers ENOTDIR: the leaf exists and is
    /// a regular file, a symlink or another non-directory. Every other
    /// answer (a directory, readable or not, or a missing leaf) leaves the
    /// decision to the base operation, so `d/` behaves as `d`. The
    /// interpreter lane applies the same rule.
    fn refuse_non_directory_leaf(target: &ScopedLeaf) -> Result<(), FileErrorCauseV1> {
        match crate::probe_directory_at(&target.parent, &target.leaf) {
            Err(error) if error.kind() == io::ErrorKind::NotADirectory => {
                Err(FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory))
            }
            _ => Ok(()),
        }
    }

    /// A write, append or create through a directory leaf never opens or
    /// creates a regular file. The leaf is probed, needing no permission on
    /// the leaf itself, only to learn the refusal: `NotDirectory` for a
    /// regular file, the host's own error for a missing leaf or an
    /// unsearchable parent, and `IsDirectory` for a directory, readable or
    /// not, as opening `d/` for writing does on Linux.
    fn directory_leaf_write_refusal(target: &ScopedLeaf) -> FileErrorCauseV1 {
        match crate::probe_directory_at(&target.parent, &target.leaf) {
            Ok(()) => FileErrorCauseV1::Io(IoErrorIdentityV1::IsDirectory),
            Err(error) => host_error(error),
        }
    }

    /// Create the file, or act on the one that exists, in one open. An
    /// existing file needs only what its policy uses: `CreateNew`,
    /// `CreateNewPrivate` and `CreateOrKeep` need no permission on it, and
    /// `CreateOrTruncate` only write permission.
    fn create_file(
        parent: &RootedHandle,
        leaf: &PathComponent,
        policy: CreatePolicyV1,
        bytes: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        let request = match policy {
            CreatePolicyV1::CreateNew => OpenRequest::CreateNew,
            CreatePolicyV1::CreateNewPrivate => OpenRequest::CreateNewPrivate,
            CreatePolicyV1::CreateOrTruncate => OpenRequest::CreateOrTruncate,
            // Exclusive, so an existing entry is kept without being opened,
            // even one that a competing process has just created.
            CreatePolicyV1::CreateOrKeep => OpenRequest::CreateNew,
        };
        if policy == CreatePolicyV1::CreateOrTruncate
            && crate::is_fifo_at(parent, leaf).map_err(host_error)?
        {
            return Err(FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput));
        }
        match crate::open_at(parent, leaf, request) {
            Ok(handle) => crate::write_new(&handle, bytes).map_err(host_error),
            Err(error)
                if policy == CreatePolicyV1::CreateOrKeep
                    && error.kind() == io::ErrorKind::AlreadyExists =>
            {
                match crate::probe_directory_at(parent, leaf) {
                    Ok(()) => Err(FileErrorCauseV1::Io(IoErrorIdentityV1::IsDirectory)),
                    Err(_) => Ok(()),
                }
            }
            Err(error) => Err(host_error(error)),
        }
    }
}

/// Hold the directory that `path` names under `grant`, to be the root of a
/// capability (spec 38 §1.14.3). It is held as the grant's own root is, so the
/// directory needs no permission. Both executors enter one here.
pub fn enter_directory_v1(
    grant: &CapabilityGrantV1,
    path: &[u8],
    entry: bool,
) -> Result<(FsHandle, FsIdentity), FileErrorCauseV1> {
    let held = match ProcessHost::target(grant, path, LastLinkV1::of_change(entry))? {
        ScopedTarget::Root(held) | ScopedTarget::Held(held) => held,
        ScopedTarget::Reached(entry) => {
            crate::open_held(&entry, OpenRequest::MetadataDirectory).map_err(host_error)?
        }
        // Anything but a directory is `NotDirectory`, a link that the walk left
        // alone or that appeared after it included.
        ScopedTarget::Leaf(ScopedLeaf { parent, leaf, .. }) => {
            crate::open_at(&parent, &leaf, OpenRequest::MetadataDirectory).map_err(host_error)?
        }
    };
    let identity = crate::metadata(&held).map_err(host_error)?.identity;
    let identity = FsIdentity::Posix {
        device: identity.device,
        inode: identity.inode,
    };
    Ok((FsHandle::Posix(held), identity))
}

impl HostEffectBackendV1 for ProcessHost {
    fn console_read(
        &mut self,
        stream: ConsoleStreamV1,
        limit: u64,
    ) -> Result<CanonicalReplyV1, IoErrorIdentityV1> {
        if stream != ConsoleStreamV1::Stdin {
            return Err(IoErrorIdentityV1::Unsupported);
        }
        let limit = usize::try_from(limit).map_err(|_| IoErrorIdentityV1::InvalidInput)?;
        if limit == 0 {
            return Ok(CanonicalReplyV1::ReadChunk(Vec::new()));
        }
        let mut bytes = vec![0; limit];
        let count = crate::read_stdin_v1(&mut bytes)
            .map_err(|error| crate::io_error_identity_v1(&error))?;
        if count == 0 {
            Ok(CanonicalReplyV1::ReadEof)
        } else {
            bytes.truncate(count);
            Ok(CanonicalReplyV1::ReadChunk(bytes))
        }
    }

    fn clock_wall_now(&mut self) -> Vec<u8> {
        let nanoseconds = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(duration) => i128::try_from(duration.as_nanos())
                .expect("a SystemTime duration always fits signed nanoseconds"),
            Err(error) => -i128::try_from(error.duration().as_nanos())
                .expect("a SystemTime duration always fits signed nanoseconds"),
        };
        // The semantic Instant carrier is an arbitrary-precision signed Int.
        // A fixed signed-i128 big-endian field is a valid signed integer byte
        // sequence, and lets generated code validate one exact
        // response layout before interning the magnitude.
        nanoseconds.to_be_bytes().to_vec()
    }

    fn clock_monotonic_now(&mut self) -> Vec<u8> {
        i128::try_from(crate::monotonic_nanoseconds_v1())
            .expect("an Instant duration always fits signed nanoseconds")
            .to_be_bytes()
            .to_vec()
    }

    fn clock_sleep_until(&mut self, deadline: u64) {
        crate::sleep_until_monotonic_v1(deadline);
    }

    fn entropy_random_bytes(&mut self, count: u64) -> Result<Vec<u8>, IoErrorIdentityV1> {
        crate::kernel_entropy_v1(count)
    }

    fn system_names(&mut self) -> Result<crate::SystemNamesV1, IoErrorIdentityV1> {
        crate::system_names_v1()
    }

    fn system_processors(&mut self) -> Result<crate::SystemProcessorsV1, IoErrorIdentityV1> {
        crate::system_processors_v1()
    }

    fn process_identity(&mut self) -> Result<crate::ProcessIdentityV1, IoErrorIdentityV1> {
        crate::process_identity_v1()
    }

    fn user_account(
        &mut self,
        account: &crate::AccountV1,
    ) -> Result<Option<crate::UserAccountV1>, IoErrorIdentityV1> {
        crate::user_account_v1(account)
    }

    fn group_account(
        &mut self,
        account: &crate::AccountV1,
    ) -> Result<Option<crate::GroupAccountV1>, IoErrorIdentityV1> {
        crate::group_account_v1(account)
    }

    fn user_groups(
        &mut self,
        name: &std::ffi::CStr,
    ) -> Result<Option<Vec<u32>>, IoErrorIdentityV1> {
        crate::user_groups_v1(name)
    }

    fn niceness(&mut self) -> Result<crate::NicenessV1, IoErrorIdentityV1> {
        crate::niceness_v1()
    }

    fn change_niceness(
        &mut self,
        change: crate::NicenessChangeV1,
    ) -> Result<(), IoErrorIdentityV1> {
        crate::change_niceness_v1(change)
    }

    fn console_write(
        &mut self,
        stream: ConsoleStreamV1,
        bytes: &[u8],
    ) -> Result<(), IoErrorIdentityV1> {
        let result = match stream {
            ConsoleStreamV1::Stdout => crate::write_stdout_v1(bytes),
            ConsoleStreamV1::Stderr => io::stderr().lock().write_all(bytes),
            ConsoleStreamV1::Stdin => Err(io::ErrorKind::Unsupported.into()),
        };
        result.map_err(|error| crate::io_error_identity_v1(&error))
    }

    fn console_flush(&mut self, stream: ConsoleStreamV1) -> Result<(), IoErrorIdentityV1> {
        let result = match stream {
            ConsoleStreamV1::Stdout => io::stdout().lock().flush(),
            ConsoleStreamV1::Stderr => io::stderr().lock().flush(),
            ConsoleStreamV1::Stdin => Err(io::ErrorKind::Unsupported.into()),
        };
        result.map_err(|error| crate::io_error_identity_v1(&error))
    }

    fn console_is_terminal(&mut self, stream: ConsoleStreamV1) -> bool {
        use std::io::IsTerminal;
        match stream {
            ConsoleStreamV1::Stdin => io::stdin().is_terminal(),
            ConsoleStreamV1::Stdout => io::stdout().is_terminal(),
            ConsoleStreamV1::Stderr => io::stderr().is_terminal(),
        }
    }

    fn fs_read_file(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
    ) -> Result<Vec<u8>, FileErrorCauseV1> {
        let handle = match Self::target(grant, path, LastLinkV1::Open)? {
            ScopedTarget::Root(held) | ScopedTarget::Held(held) => {
                crate::reopen_directory_v1(&held)
            }
            ScopedTarget::Reached(entry) => crate::open_reached_v1(&entry),
            ScopedTarget::Leaf(target) => {
                let request = Self::read_request(&target, OpenRequest::Read);
                crate::open_at(&target.parent, &target.leaf, request)
            }
        }
        .map_err(host_error)?;
        crate::read(&handle).map_err(host_error)
    }

    fn fs_write_file(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        policy: CreatePolicyV1,
        bytes: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        let target = match Self::leaf(Self::target(grant, path, Self::write_rule(policy))?)? {
            LeafV1::Named(target) => target,
            LeafV1::Reached(entry) => {
                return crate::write_reached_v1(&entry, policy, bytes).map_err(host_error);
            }
        };
        if target.directory_leaf {
            return Err(Self::directory_leaf_write_refusal(&target));
        }
        Self::create_file(&target.parent, &target.leaf, policy, bytes)
    }

    fn fs_append_file(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        bytes: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        let target = match Self::leaf(Self::target(grant, path, LastLinkV1::Open)?)? {
            LeafV1::Named(target) => target,
            LeafV1::Reached(entry) => {
                return crate::append_reached_v1(&entry, bytes).map_err(host_error);
            }
        };
        if target.directory_leaf {
            return Err(Self::directory_leaf_write_refusal(&target));
        }
        if crate::is_fifo_at(&target.parent, &target.leaf).map_err(host_error)? {
            return Err(FileErrorCauseV1::Io(crate::io_error_identity_v1(
                &crate::fifo_has_no_offset_v1(),
            )));
        }
        let handle = crate::open_at(&target.parent, &target.leaf, OpenRequest::AppendOrCreate)
            .map_err(host_error)?;
        crate::append(&handle, bytes).map_err(host_error)
    }

    fn fs_metadata(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
    ) -> Result<crate::FileMetadataV1, FileErrorCauseV1> {
        let handle = match Self::target(grant, path, LastLinkV1::Describe)? {
            ScopedTarget::Root(held)
            | ScopedTarget::Held(held)
            | ScopedTarget::Reached(held) => Ok(held),
            ScopedTarget::Leaf(target) => crate::open_at(
                &target.parent,
                &target.leaf,
                Self::metadata_request(&target),
            ),
        }
        .map_err(host_error)?;
        crate::file_metadata_v1(&handle).map_err(host_error)
    }

    fn fs_read_link(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
    ) -> Result<Vec<u8>, FileErrorCauseV1> {
        let no_link = FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput);
        let ScopedTarget::Leaf(target) = Self::target(grant, path, LastLinkV1::Describe)? else {
            return Err(no_link);
        };
        if target.directory_leaf {
            // The walk has followed every link here, so this is a directory or
            // an error.
            crate::probe_directory_at(&target.parent, &target.leaf).map_err(host_error)?;
            return Err(no_link);
        }
        crate::readlink_at(&target.parent, &target.leaf).map_err(host_error)
    }

    fn fs_open_directory(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
    ) -> Result<crate::ResourceHandleV1, FileErrorCauseV1> {
        match Self::target(grant, path, LastLinkV1::Open)? {
            ScopedTarget::Root(held) | ScopedTarget::Held(held) => {
                crate::reopen_directory_resource_v1(&held)
            }
            ScopedTarget::Reached(entry) => {
                crate::open_held_resource_v1(&entry, OpenRequest::ReadDirectory)
            }
            ScopedTarget::Leaf(ScopedLeaf { parent, leaf, .. }) => {
                crate::open_resource_at_v1(&parent, &leaf, OpenRequest::ReadDirectory)
            }
        }
        .map_err(host_error)
    }

    fn fs_enter_directory(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        entry: bool,
    ) -> Result<(FsHandle, FsIdentity), FileErrorCauseV1> {
        enter_directory_v1(grant, path, entry)
    }

    fn fs_create_directory(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        private: bool,
    ) -> Result<(), FileErrorCauseV1> {
        // The leaf this creates is a directory, so `d/` already satisfies
        // the directory-leaf rule and takes the base path.
        let ScopedLeaf { parent, leaf, .. } = Self::entry(grant, path, true)?;
        crate::create_directory(&parent, &leaf, private).map_err(host_error)
    }

    fn fs_remove_file(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        let target = Self::entry(grant, path, false)?;
        if target.directory_leaf {
            Self::refuse_non_directory_leaf(&target)?;
        }
        crate::remove(&target.parent, &target.leaf, crate::RemoveKind::File).map_err(host_error)
    }

    fn fs_remove_directory(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        recursive: bool,
    ) -> Result<(), FileErrorCauseV1> {
        let target = Self::entry(grant, path, true)?;
        if target.directory_leaf {
            Self::refuse_non_directory_leaf(&target)?;
        }
        let ScopedLeaf { parent, leaf, .. } = target;
        if recursive {
            crate::remove_directory_tree(&parent, &leaf).map_err(host_error)
        } else {
            crate::remove(&parent, &leaf, crate::RemoveKind::Directory).map_err(host_error)
        }
    }

    fn fs_rename(
        &mut self,
        grant: &CapabilityGrantV1,
        source: &[u8],
        destination: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        // Both parents resolve first, in the base order (source split and
        // walk, then destination split and walk), as POSIX rename does; a
        // side ending in a final `.` refuses at its split. Then, when either
        // side ends in `/`, the source must be a directory, and only ENOTDIR
        // from the source probe refuses. A
        // missing source (ENOENT) and a directory renamed over a
        // non-directory (ENOTDIR) are the kernel rename's own refusals, so
        // the destination leaf is not probed.
        let source = Self::entry(grant, source, true)?;
        let destination = Self::entry(grant, destination, true)?;
        if source.directory_leaf || destination.directory_leaf {
            Self::refuse_non_directory_leaf(&source)?;
        }
        crate::rename(
            &source.parent,
            &source.leaf,
            &destination.parent,
            &destination.leaf,
        )
        .map_err(host_error)
    }

    fn fs_create_symbolic_link(
        &mut self,
        grant: &CapabilityGrantV1,
        text: &[u8],
        path: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        let target = Self::entry(grant, path, true)?;
        crate::create_symbolic_link(text, &target.parent, &target.leaf, target.directory_leaf)
            .map_err(host_error)
    }

    fn fs_create_hard_link(
        &mut self,
        grant: &CapabilityGrantV1,
        existing: &[u8],
        path: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        // The order of `fs_rename`. The slash of `existing` never reaches the
        // kernel, because there it follows a link.
        let existing = Self::entry(grant, existing, true)?;
        let target = Self::entry(grant, path, true)?;
        if existing.directory_leaf {
            Self::refuse_non_directory_leaf(&existing)?;
        }
        crate::create_hard_link(
            &existing.parent,
            &existing.leaf,
            &target.parent,
            &target.leaf,
            target.directory_leaf,
        )
        .map_err(host_error)
    }

    fn fs_set_times(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        accessed: crate::FileTimeV1,
        modified: crate::FileTimeV1,
        entry: bool,
    ) -> Result<(), FileErrorCauseV1> {
        let held = Self::held_for_a_change(grant, path, entry)?;
        crate::set_times(&held, accessed, modified).map_err(host_error)
    }

    fn fs_change_owner(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        owner: crate::OwnerNumberV1,
        group: crate::OwnerNumberV1,
        entry: bool,
    ) -> Result<(), FileErrorCauseV1> {
        let held = Self::held_for_a_change(grant, path, entry)?;
        crate::change_owner(&held, owner, group).map_err(host_error)
    }

    fn fs_change_mode(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        mode: u16,
        entry: bool,
    ) -> Result<(), FileErrorCauseV1> {
        let last = LastLinkV1::of_change(entry);
        let handle = match Self::target(grant, path, last)? {
            // A program that closes its own root can open it again: the root is
            // held, so naming it looks nothing up.
            ScopedTarget::Held(held) | ScopedTarget::Root(held) => {
                return crate::change_mode(&held, mode).map_err(host_error);
            }
            ScopedTarget::Reached(entry) => entry,
            ScopedTarget::Leaf(target) => {
                let request = Self::metadata_request(&target);
                crate::open_at(&target.parent, &target.leaf, request).map_err(host_error)?
            }
        };
        // The open holds a link that the walk left alone or that appeared after
        // it. It is refused on the held descriptor, so the entry checked is the
        // entry changed.
        if crate::metadata(&handle).map_err(host_error)?.kind == crate::FileKind::Symlink {
            return Err(last.held_link_refusal());
        }
        crate::change_mode(&handle, mode).map_err(host_error)
    }

    fn fs_open_resource(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        mode: crate::FsOpenModeV1,
    ) -> Result<crate::ResourceHandleV1, FileErrorCauseV1> {
        let last = match mode {
            crate::FsOpenModeV1::WriteCreate(policy) => Self::write_rule(policy),
            crate::FsOpenModeV1::WriteExisting | crate::FsOpenModeV1::Read => LastLinkV1::Open,
            crate::FsOpenModeV1::Metadata => LastLinkV1::OpenDescribe,
        };
        let asked = match mode {
            crate::FsOpenModeV1::Read => OpenRequest::Read,
            crate::FsOpenModeV1::Metadata => OpenRequest::Metadata,
            crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNew) => OpenRequest::CreateNew,
            crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNewPrivate) => {
                OpenRequest::CreateNewPrivate
            }
            crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate) => {
                OpenRequest::CreateOrTruncate
            }
            crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep) => {
                OpenRequest::CreateOrKeep
            }
            crate::FsOpenModeV1::WriteExisting => OpenRequest::WriteExisting,
        };
        let target = match (mode, Self::target(grant, path, last)?) {
            (crate::FsOpenModeV1::Read, ScopedTarget::Root(held) | ScopedTarget::Held(held)) => {
                return crate::reopen_directory_resource_v1(&held).map_err(host_error);
            }
            (
                crate::FsOpenModeV1::Metadata,
                ScopedTarget::Root(held) | ScopedTarget::Held(held),
            ) => {
                return crate::hold_directory_resource_v1(&held).map_err(host_error);
            }
            (_, target) => match Self::leaf(target)? {
                LeafV1::Named(target) => target,
                LeafV1::Reached(entry) => {
                    return crate::open_held_resource_v1(&entry, asked).map_err(host_error);
                }
            },
        };
        let request = match mode {
            crate::FsOpenModeV1::Read => Self::read_request(&target, asked),
            crate::FsOpenModeV1::Metadata => Self::metadata_request(&target),
            crate::FsOpenModeV1::WriteCreate(_) | crate::FsOpenModeV1::WriteExisting => {
                if target.directory_leaf {
                    return Err(Self::directory_leaf_write_refusal(&target));
                }
                asked
            }
        };
        let held = crate::open_resource_at_v1(&target.parent, &target.leaf, request)
            .map_err(host_error)?;
        if mode == crate::FsOpenModeV1::Metadata
            && grant.capability.scope().symlink == SymlinkPolicy::FollowWithinScope
        {
            return crate::refuse_held_link_v1(held).map_err(host_error);
        }
        Ok(held)
    }

    fn fs_open_standard_stream(
        &mut self,
        stream: ConsoleStreamV1,
    ) -> Result<crate::ResourceHandleV1, IoErrorIdentityV1> {
        crate::hold_standard_stream_v1(stream)
    }

    fn resource_map_anonymous(
        &mut self,
        length: u64,
        protection: crate::MappingProtectionV1,
    ) -> Result<crate::MappingRegionV1, crate::SemanticErrorV1> {
        crate::MappingRegionV1::try_new_mapped_anonymous(length, protection)
            .map_err(map_anonymous_error_v1)
    }

    fn resource_unmap(&mut self, region: crate::MappingRegionV1) -> Result<(), IoErrorIdentityV1> {
        region.release_native()
    }
}

fn map_anonymous_error_v1(error: IoErrorIdentityV1) -> crate::SemanticErrorV1 {
    if crate::mapping_v1::is_allocation_failure(error) {
        crate::SemanticErrorV1::Resource(crate::ResourceErrorV1::AllocationFailed)
    } else {
        crate::SemanticErrorV1::Io(error)
    }
}

fn host_error(error: crate::HostError) -> FileErrorCauseV1 {
    let error = error.into_io_error();
    FileErrorCauseV1::Io(crate::io_error_identity_v1(&error))
}

fn authority(tag: u64) -> Option<crate::Authority> {
    match tag {
        0 => Some(AUTH_NO_ACCESS),
        1 => Some(AUTH_READ_ONLY),
        2 => Some(AUTH_FULL_ACCESS),
        _ => None,
    }
}

fn stream(tag: u64) -> Option<ConsoleStreamV1> {
    match tag {
        0 => Some(ConsoleStreamV1::Stdin),
        1 => Some(ConsoleStreamV1::Stdout),
        2 => Some(ConsoleStreamV1::Stderr),
        _ => None,
    }
}

fn require_native_operation_v1(operation: HostOpV1) -> Result<(), crate::TerminalErrorV1> {
    if operation.availability() == crate::HostOpAvailabilityV1::NativeTested {
        Ok(())
    } else {
        Err(crate::TerminalErrorV1::OperationUnavailable(operation))
    }
}

unsafe fn borrowed_slice<'a>(slice: &SliceV1) -> Option<&'a [u8]> {
    if slice.len == 0 {
        return Some(&[]);
    }
    if slice.data.is_null() || slice.len > isize::MAX as usize {
        return None;
    }
    // SAFETY: the generated caller owns this immutable slice for the complete
    // synchronous dispatch call, and null was rejected above.
    Some(unsafe { std::slice::from_raw_parts(slice.data, slice.len) })
}

/// Opens `/dev/null` for each standard stream that is closed, as Rust does before
/// `main` in `ken run`. A file takes the lowest free number, so one that is opened
/// later would otherwise stand for the closed stream, and console output would go
/// into it. An open stream is left as it is.
///
/// The starter calls this before anything else. The answer is 0, or -1 if a stream
/// could not be opened; the program must not run then.
#[unsafe(no_mangle)]
pub extern "C" fn ken_host_open_closed_standard_streams_v1() -> i64 {
    match open_closed_standard_streams() {
        Ok(()) => 0,
        Err(failure) => {
            let _ = writeln!(
                io::stderr(),
                "ken native: standard streams unavailable: {failure}"
            );
            -1
        }
    }
}

#[cfg(target_os = "linux")]
fn open_closed_standard_streams() -> io::Result<()> {
    for stream in 0..=2 {
        // SAFETY: F_GETFD takes a number and reads nothing through a pointer.
        if unsafe { libc::fcntl(stream, libc::F_GETFD) } != -1 {
            continue;
        }
        let failure = io::Error::last_os_error();
        if failure.raw_os_error() != Some(libc::EBADF) {
            return Err(failure);
        }
        // SAFETY: the path is a constant that ends in a zero octet. Every lower
        // number is open by now, so this one is the lowest that is free.
        match unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_RDWR) } {
            -1 => return Err(io::Error::last_os_error()),
            opened if opened == stream => {}
            opened => {
                return Err(io::Error::other(format!(
                    "/dev/null became {opened}, not {stream}"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn open_closed_standard_streams() -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Creates the one call-scoped host context. The returned pointer is opaque to
/// generated code and must be paired with `ken_host_invocation_v1_destroy`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_host_invocation_v1_init(
    cwd: *const u8,
    cwd_len: usize,
    fs_root_tag: u64,
    fs_root: *const u8,
    fs_root_len: usize,
    follow_within_scope: u64,
    authority_tag: u64,
    plan_hash: u64,
    allow_root_execution: u64,
    process_declared: u64,
    net_scope: u64,
    resolve_declared: u64,
    resolve_table_tag: u64,
    resolve_table: *const u8,
    resolve_table_len: usize,
    root_denied_exit_status: i64,
    target_abi_hash: *const u8,
    host_effect_abi_hash: *const u8,
    observation_path: *const u8,
    observation_path_len: usize,
    result: *mut HostInitResultV1,
) -> i64 {
    if result.is_null() || !result.is_aligned() {
        return -1;
    }
    let cwd = SliceV1 {
        data: cwd,
        len: cwd_len,
    };
    let fs_root = SliceV1 {
        data: fs_root,
        len: fs_root_len,
    };
    let cwd_bytes;
    let fs_root_bytes;
    // Clear the caller-owned result before any validation or host action.
    unsafe {
        result.write(HostInitResultV1 {
            context: std::ptr::null_mut(),
            capability: 0,
            plan_hash: 0,
        });
        cwd_bytes = borrowed_slice(&cwd);
        fs_root_bytes = borrowed_slice(&fs_root);
    }
    let Some(cwd) = cwd_bytes else {
        return -1;
    };
    let Some(fs_root) = fs_root_bytes else {
        return -1;
    };
    let fs_root_spec = match fs_root_tag {
        0 => FsRootSpec::Absolute(fs_root.to_vec()),
        1 => FsRootSpec::ExecutionStartCwd(fs_root.to_vec()),
        2 => FsRootSpec::EffectiveUserHome(fs_root.to_vec()),
        _ => return -1,
    };
    let resolve_table_spec = match resolve_declared {
        0 if resolve_table_len == 0 => None,
        1 => {
            let path = SliceV1 { data: resolve_table, len: resolve_table_len };
            let Some(bytes) = (unsafe { borrowed_slice(&path) }) else {
                return -1;
            };
            Some(match resolve_table_tag {
                0 => FsRootSpec::Absolute(bytes.to_vec()),
                1 => FsRootSpec::ExecutionStartCwd(bytes.to_vec()),
                2 => FsRootSpec::EffectiveUserHome(bytes.to_vec()),
                _ => return -1,
            })
        }
        _ => return -1,
    };
    let Some(authority) = authority(authority_tag) else {
        return -1;
    };
    let symlink = match follow_within_scope {
        0 => SymlinkPolicy::NoFollow,
        1 => SymlinkPolicy::FollowWithinScope,
        _ => return -1,
    };
    if plan_hash == 0
        || allow_root_execution > 1
        || process_declared > 1
        || (process_declared != 0 && authority != crate::AUTH_FULL_ACCESS)
        || net_scope > 7
        || (net_scope & 4 != 0 && authority != crate::AUTH_FULL_ACCESS)
        || target_abi_hash.is_null()
        || host_effect_abi_hash.is_null()
    {
        return -1;
    }
    // SAFETY: both artifact-owned manifest arrays have the fixed V1 length.
    let target_hash = unsafe { std::slice::from_raw_parts(target_abi_hash, 32) };
    // SAFETY: both artifact-owned manifest arrays have the fixed V1 length.
    let effect_hash = unsafe { std::slice::from_raw_parts(host_effect_abi_hash, 32) };
    if target_hash != crate::TARGET_ABI_MANIFEST_HASH
        || effect_hash != crate::HOST_EFFECT_ABI_V1_HASH
    {
        return -1;
    }
    #[cfg(target_os = "linux")]
    let path = {
        use std::os::unix::ffi::OsStringExt;
        std::path::PathBuf::from(std::ffi::OsString::from_vec(cwd.to_vec()))
    };
    #[cfg(not(target_os = "linux"))]
    let path = match std::str::from_utf8(cwd) {
        Ok(path) => std::path::PathBuf::from(path),
        Err(_) => return -1,
    };
    let Ok(root_path) = RootPath::new(path) else {
        return -1;
    };
    let observation_path = SliceV1 {
        data: observation_path,
        len: observation_path_len,
    };
    let Some(observation_path) = (unsafe { borrowed_slice(&observation_path) }) else {
        return -1;
    };
    let effective_uid = observe_effective_uid_v1();
    let posture = match establish_process_posture_v1(effective_uid, allow_root_execution != 0) {
        Err(PostureErrorV1::RootExecutionDenied) => {
            if write_startup_terminal_observation(
                observation_path,
                plan_hash,
                root_denied_exit_status,
                crate::TerminalErrorV1::RootExecutionDenied,
            )
            .is_err()
            {
                return -1;
            }
            return 1;
        }
        other => other,
    };
    let context = match initialize_process_context(
        root_path,
        fs_root_spec,
        symlink,
        authority,
        plan_hash,
        process_declared != 0,
        crate::NetScopeV1::from_bits_v1(net_scope).expect("net scope was checked above"),
        resolve_table_spec,
        observation_path,
        posture,
        effective_uid.ok(),
    ) {
        Ok(context) => context,
        Err(ProcessContextInitError::Root(failure)) => {
            report_unavailable_root("root", &failure);
            return -1;
        }
        Err(ProcessContextInitError::Home(failure)) => {
            // An observed run records the failure instead, as `ken run` does.
            if observation_path.is_empty() {
                report_unavailable_root("home root", &failure);
            }
            if write_startup_terminal_observation(
                observation_path,
                plan_hash,
                root_denied_exit_status,
                crate::TerminalErrorV1::HomeRootResolutionFailed(failure),
            )
            .is_err()
            {
                return -1;
            }
            return 1;
        }
        Err(ProcessContextInitError::Ordinary) => return -1,
    };
    let capability = context.capability.erased_identity();
    let context = Box::into_raw(context).cast();
    unsafe {
        result.write(HostInitResultV1 {
            context,
            capability,
            plan_hash,
        });
    }
    0
}

/// The one line a native program prints when it cannot start because its
/// filesystem root cannot be resolved. A closed stderr changes nothing.
fn report_unavailable_root(which: &str, failure: &dyn std::fmt::Display) {
    let _ = writeln!(
        io::stderr(),
        "ken native: filesystem capability {which} unavailable: {failure}"
    );
}

/// The starter passes the process's own working directory. An embedder may
/// pass another directory, which opens as the path it is.
fn open_execution_start_cwd(path: &RootPath) -> crate::HostResult<RootedHandle> {
    if std::env::current_dir().is_ok_and(|cwd| cwd == path.as_path()) {
        crate::open_process_cwd_v1()
    } else {
        crate::open_root(path)
    }
}

fn initialize_process_context(
    execution_start_cwd: RootPath,
    fs_root_spec: FsRootSpec,
    symlink: SymlinkPolicy,
    authority: crate::Authority,
    plan_hash: u64,
    process_declared: bool,
    net_scope: crate::NetScopeV1,
    resolve_table_spec: Option<FsRootSpec>,
    observation_path: &[u8],
    posture: Result<ProcessPostureV1, PostureErrorV1>,
    effective_uid: Option<EffectiveUidSnapshotV1>,
) -> Result<Box<ProcessContext>, ProcessContextInitError> {
    initialize_process_context_with_lookup(
        execution_start_cwd,
        fs_root_spec,
        symlink,
        authority,
        plan_hash,
        process_declared,
        net_scope,
        resolve_table_spec,
        observation_path,
        posture,
        effective_uid,
        &crate::account_db_v1::LibcAccountHomeLookupV1,
    )
}

fn initialize_process_context_with_lookup(
    execution_start_cwd: RootPath,
    fs_root_spec: FsRootSpec,
    symlink: SymlinkPolicy,
    authority: crate::Authority,
    plan_hash: u64,
    process_declared: bool,
    net_scope: crate::NetScopeV1,
    resolve_table_spec: Option<FsRootSpec>,
    observation_path: &[u8],
    posture: Result<ProcessPostureV1, PostureErrorV1>,
    effective_uid: Option<EffectiveUidSnapshotV1>,
    home_lookup: &impl crate::account_db_v1::AccountHomeLookupV1,
) -> Result<Box<ProcessContext>, ProcessContextInitError> {
    let posture = posture.map_err(|_| ProcessContextInitError::Ordinary)?;
    let rights = crate::rights_for_authority(authority);
    let rights = if process_declared {
        rights.union(crate::RightSet::EXECUTE)
    } else {
        rights
    };
    let effective_uid = effective_uid.ok_or(ProcessContextInitError::Ordinary)?;
    let scope = crate::resolve_fs_root_spec_with_lookup_v1(
        &fs_root_spec,
        || open_execution_start_cwd(&execution_start_cwd),
        effective_uid,
        rights,
        symlink,
        home_lookup,
    )
    .map_err(|error| match error {
        crate::FsRootResolveError::HomeRootResolution(failure) => {
            ProcessContextInitError::Home(failure)
        }
        other => ProcessContextInitError::Root(other),
    })?;
    let mut revocation = RevocationDomain::default();
    let cap = Cap::mint_scoped(authority, "FS", scope).with_declared_net_scope(net_scope);
    let cap = match resolve_table_spec {
        Some(spec) => cap.with_declared_resolver(
            crate::resolve_v1::load_resolver_table_with_lookup_v1(&spec, effective_uid, home_lookup),
        ),
        None => cap,
    };
    let mut capabilities = CapabilityTableV1::default();
    let capability = capabilities.insert(CapabilityGrantV1::mint_root(
        crate::program_caps_fs_trace_identity_v1(),
        cap,
        &mut revocation,
    ));
    let observation = if observation_path.is_empty() {
        None
    } else {
        #[cfg(target_os = "linux")]
        let path = {
            use std::os::unix::ffi::OsStringExt;
            std::path::PathBuf::from(std::ffi::OsString::from_vec(observation_path.to_vec()))
        };
        #[cfg(not(target_os = "linux"))]
        let path = std::path::PathBuf::from(std::str::from_utf8(observation_path).ok()?);
        Some(
            OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(path)
                .map_err(|_| ProcessContextInitError::Ordinary)?,
        )
    };
    Ok(Box::new(ProcessContext {
        _posture: posture,
        host: ProcessHost,
        revocation,
        capabilities,
        resources: crate::ResourceTableV1::default(),
        response_arena: ReplyArenaV1::default(),
        effect_trace: Vec::new(),
        observation,
        plan_hash,
        capability,
        region_end: None,
    }))
}

#[derive(Debug)]
enum ProcessContextInitError {
    Ordinary,
    Root(crate::FsRootResolveError),
    Home(crate::HomeRootResolutionFailureV1),
}

fn write_startup_terminal_observation(
    observation_path: &[u8],
    plan_hash: u64,
    exit_status: i64,
    terminal_error: crate::TerminalErrorV1,
) -> io::Result<()> {
    if observation_path.is_empty() {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    let path = {
        use std::os::unix::ffi::OsStringExt;
        std::path::PathBuf::from(std::ffi::OsString::from_vec(observation_path.to_vec()))
    };
    #[cfg(not(target_os = "linux"))]
    let path = std::path::PathBuf::from(
        std::str::from_utf8(observation_path)
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?,
    );
    let mut sink = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)?;
    let terminal_exit = crate::terminal_exit_class(exit_status, Some(&terminal_error));
    let bytes = crate::encode_linked_effect_trace(&crate::LinkedEffectTrace {
        plan_hash,
        target_abi_hash: crate::TARGET_ABI_MANIFEST_HASH,
        host_effect_abi_hash: crate::HOST_EFFECT_ABI_V1_HASH,
        terminal_value: exit_status,
        terminal_error: Some(terminal_error),
        effect_trace: Vec::new(),
        terminal_exit,
        region_end: None,
    })
    .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    sink.write_all(&bytes)?;
    sink.flush()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_host_invocation_v1_destroy(context: *mut c_void) {
    // SAFETY: destroy is the fail-closed lifecycle fallback for callers that
    // cannot provide a terminal value; it still emits any completed events.
    let _ = unsafe { ken_host_invocation_v1_finish(context, -5) };
}

/// Completes the call-scoped observation before releasing reply storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_host_invocation_v1_finish(
    context: *mut c_void,
    terminal_value: i64,
) -> i64 {
    if context.is_null() || !context.cast::<ProcessContext>().is_aligned() {
        return -1;
    }
    // SAFETY: the starter supplies the unique init result exactly once after
    // Ken entry returns; no borrowed response is used after this call.
    let mut context = unsafe { Box::from_raw(context.cast::<ProcessContext>()) };
    context.finalize_resources(terminal_value < 0);
    if let Some(mut sink) = context.observation.take() {
        if write_observation(&mut sink, &context, terminal_value).is_err() {
            return -1;
        }
    }
    0
}

/// The arena of a context that `ken_host_invocation_v1_init` returned. Computes
/// an address and reads nothing.
pub fn ken_host_invocation_v1_replies(context: *mut c_void) -> *mut ReplyArenaV1 {
    let at = std::mem::offset_of!(ProcessContext, response_arena);
    context.cast::<u8>().wrapping_add(at).cast()
}

/// Record the activation's region counts once, after the generated entry
/// returns and before any finish writes the observation.
///
/// # Safety
/// `context` is the unique live handle returned by host invocation init and
/// not yet consumed by a finish or destroy.
pub unsafe fn ken_host_invocation_v1_record_region_end(
    context: *mut c_void,
    end: crate::ActivationRegionEndV1,
) -> i64 {
    if context.is_null() || !context.cast::<ProcessContext>().is_aligned() {
        return -1;
    }
    let context = unsafe { &mut *context.cast::<ProcessContext>() };
    if context.region_end.is_some() {
        return -1;
    }
    context.region_end = Some(end);
    0
}

/// Finish a host invocation that was admitted, but whose native activation
/// refused a declared epoch limit before the generated entry could run.
/// The Rust activation owner supplies the exact typed failure; a signed token
/// by itself is never an authority to write this terminal variant.
///
/// # Safety
/// `context` is the unique live handle returned by host invocation init,
/// consumed exactly once by this call (not also by ordinary finish).
pub unsafe fn ken_host_invocation_v1_finish_with_capacity(
    context: *mut c_void,
    failure: crate::CapacityExhaustedV1,
) -> i64 {
    if context.is_null()
        || !context.cast::<ProcessContext>().is_aligned()
        || failure.requested <= failure.limit
    {
        return -1;
    }
    let mut context = unsafe { Box::from_raw(context.cast::<ProcessContext>()) };
    context.finalize_resources(true);
    if let Some(mut sink) = context.observation.take() {
        if write_observation_with_terminal(
            &mut sink,
            &context,
            crate::CAPACITY_EXHAUSTED_STATUS_V1,
            Some(crate::TerminalErrorV1::CapacityExhausted(failure)),
        )
        .is_err()
        {
            return -1;
        }
    }
    0
}

/// An activation-owned selected-call consuming gate rejected an exact ticket.
/// A numeric status alone cannot authorize this typed terminal projection.
///
/// # Safety
/// `context` is the unique live host observation context, consumed once.
pub unsafe fn ken_host_invocation_v1_finish_with_integrity(
    context: *mut c_void,
    fault: crate::SelectedCallIntegrityFaultV1,
) -> i64 {
    if context.is_null() || !context.cast::<ProcessContext>().is_aligned() {
        return -1;
    }
    let mut context = unsafe { Box::from_raw(context.cast::<ProcessContext>()) };
    context.finalize_resources(true);
    if let Some(mut sink) = context.observation.take() {
        if write_observation_with_terminal(
            &mut sink,
            &context,
            crate::SELECTED_CALL_INTEGRITY_STATUS_V1,
            Some(crate::TerminalErrorV1::SelectedCallIntegrity(fault)),
        ).is_err() {
            return -1;
        }
    }
    0
}

impl ProcessContext {
    fn finalize_resources(&mut self, terminal_error: bool) {
        let settlements = {
            let host = &mut self.host;
            self.resources.finalize_all_with_mode(host, terminal_error)
        };
        self.record_resource_settlements(settlements);
    }

    #[cfg(test)]
    fn finalize_resources_with(&mut self, backend: &mut impl HostEffectBackendV1) {
        let settlements = self.resources.finalize_all_with(backend);
        self.record_resource_settlements(settlements);
    }

    fn record_resource_settlements(
        &mut self,
        settlements: Vec<crate::ResourceSettlementObservationV1>,
    ) {
        self.record(|trace| {
            for settlement in &settlements {
                crate::append_settlement_event(trace, settlement);
            }
        });
    }

    /// Lets `append` add to the trace, if an observation was asked for. An event
    /// holds a copy of all that a call wrote or read, so without this condition a
    /// run would grow by what it writes.
    fn record(&mut self, append: impl FnOnce(&mut Vec<EffectEvent>)) {
        if self.observation.is_some() {
            append(&mut self.effect_trace);
        }
    }
}

fn write_observation(
    sink: &mut impl Write,
    context: &ProcessContext,
    terminal_value: i64,
) -> io::Result<()> {
    write_observation_with_terminal(sink, context, terminal_value, None)
}

fn write_observation_with_terminal(
    sink: &mut impl Write,
    context: &ProcessContext,
    terminal_value: i64,
    terminal_error: Option<crate::TerminalErrorV1>,
) -> io::Result<()> {
    let terminal_exit = crate::terminal_exit_class(terminal_value, terminal_error.as_ref());
    let bytes = crate::encode_linked_effect_trace(&crate::LinkedEffectTrace {
        plan_hash: context.plan_hash,
        target_abi_hash: crate::TARGET_ABI_MANIFEST_HASH,
        host_effect_abi_hash: crate::HOST_EFFECT_ABI_V1_HASH,
        terminal_value,
        terminal_error,
        effect_trace: context.effect_trace.clone(),
        terminal_exit,
        region_end: context.region_end,
    })
    .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    sink.write_all(&bytes)?;
    sink.flush()
}

/// Encode the provisional whole-directory reply payload without asserting an
/// iteration order. `HostReplyV1::tag` already carries the outer reply kind, so
/// this is exactly the landed canonical DirectoryEntries body: count followed
/// by length-delimited names and closed node-kind tags.
fn encode_directory_entries_reply_v1(entries: &[crate::DirEntryV1]) -> Vec<u8> {
    let mut encoded = Vec::new();
    encoded.extend_from_slice(
        &u64::try_from(entries.len())
            .expect("an in-memory entry count fits the V1 reply width")
            .to_le_bytes(),
    );
    for entry in entries {
        encoded.extend_from_slice(
            &u64::try_from(entry.name.len())
                .expect("an in-memory name length fits the V1 reply width")
                .to_le_bytes(),
        );
        encoded.extend_from_slice(&entry.name);
        encoded.push(entry.kind.tag());
    }
    encoded
}

#[cfg(test)]
fn decode_directory_entries_reply_v1(bytes: &[u8]) -> Option<Vec<crate::DirEntryV1>> {
    fn u64_at(bytes: &[u8], cursor: &mut usize) -> Option<u64> {
        let end = cursor.checked_add(8)?;
        let word = bytes.get(*cursor..end)?.try_into().ok()?;
        *cursor = end;
        Some(u64::from_le_bytes(word))
    }

    let mut cursor = 0;
    let count = usize::try_from(u64_at(bytes, &mut cursor)?).ok()?;
    if count > bytes.len().saturating_sub(cursor) / 9 {
        return None;
    }
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let length = usize::try_from(u64_at(bytes, &mut cursor)?).ok()?;
        let end = cursor.checked_add(length)?;
        let name = bytes.get(cursor..end)?.to_vec();
        cursor = end;
        let kind = crate::FsNodeKindV1::from_tag(*bytes.get(cursor)?)?;
        cursor += 1;
        entries.push(crate::DirEntryV1 { name, kind });
    }
    (cursor == bytes.len()).then_some(entries)
}

/// Encode the metadata record of a `REPLY_METADATA` reply, as stored by
/// `set_reply`, without changing any process state.
pub fn file_metadata_reply_record_v1(metadata: &crate::FileMetadataV1) -> FileMetadataReplyV1 {
    let mut record = FileMetadataReplyV1 {
        size: metadata.size,
        kind: u64::from(metadata.kind.tag()),
        device_major: metadata.device_major,
        device_minor: metadata.device_minor,
        block_size: metadata.block_size,
        ..FileMetadataReplyV1::default()
    };
    macro_rules! supplied {
        ($field:ident, $bit:ident $(, $encode:ident)?) => {
            if let Some(value) = metadata.$field {
                record.present |= $bit;
                record.$field = value$(.$encode())?;
            }
        };
    }
    supplied!(mode, METADATA_PRESENT_MODE);
    supplied!(links, METADATA_PRESENT_LINKS);
    supplied!(inode, METADATA_PRESENT_INODE);
    supplied!(modified, METADATA_PRESENT_MODIFIED, to_be_bytes);
    supplied!(changed, METADATA_PRESENT_CHANGED, to_be_bytes);
    supplied!(accessed, METADATA_PRESENT_ACCESSED, to_be_bytes);
    supplied!(born, METADATA_PRESENT_BORN, to_be_bytes);
    supplied!(owner, METADATA_PRESENT_OWNER);
    supplied!(group, METADATA_PRESENT_GROUP);
    supplied!(blocks, METADATA_PRESENT_BLOCKS);
    supplied!(special_major, METADATA_PRESENT_SPECIAL_MAJOR);
    supplied!(special_minor, METADATA_PRESENT_SPECIAL_MINOR);
    record
}

fn socket_address_reply_v1(address: crate::SocketAddressV1, context: &mut ProcessContext) -> (u64, SliceV1) {
    let (family, port, bytes) = match address {
        crate::SocketAddressV1::Inet4 { octets, port } => (0, port, octets.to_vec()),
        crate::SocketAddressV1::Inet6 { octets, port } => (1, port, octets.to_vec()),
        crate::SocketAddressV1::Unix { path } => (2, 0, path),
    };
    (family | (u64::from(port) << 8), SliceV1::of(context.response_arena.push(bytes)))
}

fn set_encoded_reply(reply: &mut HostReplyV1, tag: u64, bytes: Vec<u8>, context: &mut ProcessContext) {
    reply.tag = tag;
    reply.bytes = SliceV1::of(context.response_arena.push(bytes));
}

/// 0 for no account, or 1, the numbers in eight octets each, and the name.
fn account_reply(account: Option<(impl AsRef<[u32]>, Vec<u8>)>) -> Vec<u8> {
    let mut bytes = u64::from(account.is_some()).to_le_bytes().to_vec();
    if let Some((numbers, name)) = account {
        let numbers = numbers.as_ref().iter();
        bytes.extend(numbers.flat_map(|&number| u64::from(number).to_le_bytes()));
        bytes.extend(name);
    }
    bytes
}

fn set_reply(reply: &mut HostReplyV1, outcome: CanonicalOutcomeV1, context: &mut ProcessContext) {
    reply.detail = 0;
    reply.effective_request = 0;
    reply.bytes = SliceV1 {
        data: std::ptr::null(),
        len: 0,
    };
    reply.resource_error = ResourceErrorReplyV1::default();
    reply.metadata = FileMetadataReplyV1::default();
    reply.datagram = DatagramReceiptReplyV1::default();
    match outcome {
        CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit) => reply.tag = REPLY_UNIT,
        CanonicalOutcomeV1::Success(CanonicalReplyV1::Bool(value)) => {
            reply.tag = REPLY_BOOL;
            reply.detail = u64::from(value);
        }
        CanonicalOutcomeV1::Success(
            CanonicalReplyV1::Bytes(bytes)
            | CanonicalReplyV1::ReadChunk(bytes)
            | CanonicalReplyV1::Instant(bytes)
            | CanonicalReplyV1::MonotonicInstant(bytes),
        ) => {
            reply.tag = REPLY_BYTES;
            reply.bytes = SliceV1::of(context.response_arena.push(bytes));
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadEof) => {
            reply.tag = REPLY_UNIT;
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired { .. }) => {
            reply.tag = REPLY_RESOURCE;
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_)) => {
            reply.tag = REPLY_UNIT;
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(progress)) => match progress {
            crate::ReadProgressV1::ReadSome { span, transferred } => {
                reply.tag = REPLY_READ_PROGRESS;
                reply.detail = transferred.get();
                reply.effective_request = transferred.effective_request();
                reply.bytes.data = std::ptr::null();
                reply.bytes.len = span.start() as usize;
            }
            crate::ReadProgressV1::ReadEof => {
                reply.tag = REPLY_READ_PROGRESS;
                reply.detail = 0;
            }
        },
        CanonicalOutcomeV1::Success(CanonicalReplyV1::ChildExit(exit)) => {
            reply.tag = REPLY_CHILD_EXIT;
            // Low byte is the constructor tag; next byte is its UInt8 value.
            reply.detail = match exit {
                crate::ChildExitV1::Exited(code) => u64::from(code) << 8,
                crate::ChildExitV1::Signaled(signal) => (u64::from(signal) << 8) | 1,
            };
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::WriteProgress(progress)) => {
            let crate::WriteProgressV1::Wrote(transferred) = progress;
            reply.tag = REPLY_WRITE_PROGRESS;
            reply.detail = transferred.get();
            reply.effective_request = transferred.effective_request();
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(metadata)) => {
            reply.tag = REPLY_METADATA;
            reply.metadata = file_metadata_reply_record_v1(&metadata);
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEntries(entries)) => {
            let encoded = encode_directory_entries_reply_v1(&entries);
            reply.tag = REPLY_BYTES;
            reply.detail = crate::DIRECTORY_BATCH_ENTRIES_V1;
            reply.bytes = SliceV1::of(context.response_arena.push(encoded));
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEnd) => {
            reply.tag = REPLY_BYTES;
            reply.detail = crate::DIRECTORY_BATCH_END_V1;
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::SocketAddress(address)) => {
            reply.tag = REPLY_SOCKET_ADDRESS;
            (reply.detail, reply.bytes) = socket_address_reply_v1(address, context);
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::DatagramReceipt(receipt)) => {
            reply.tag = REPLY_DATAGRAM_RECEIPT;
            let sender = match receipt {
                crate::DatagramReceiptV1::Empty { sender } => sender,
                crate::DatagramReceiptV1::Received { span, transferred, truncated, sender } => {
                    reply.datagram.received = 1;
                    reply.datagram.span_start = span.start();
                    reply.datagram.fit = u64::from(truncated);
                    reply.detail = transferred.get();
                    reply.effective_request = transferred.effective_request();
                    sender
                }
            };
            if let Some(address) = sender {
                reply.datagram.sender = 1;
                (reply.datagram.sender_address, reply.bytes) =
                    socket_address_reply_v1(address, context);
            }
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::SocketAddresses(addresses)) => {
            let mut bytes = (addresses.len() as u64).to_le_bytes().to_vec();
            for address in addresses {
                match address {
                    crate::SocketAddressV1::Inet4 { octets, port } => {
                        bytes.push(0);
                        bytes.extend_from_slice(&port.to_le_bytes());
                        bytes.extend_from_slice(&octets);
                    }
                    crate::SocketAddressV1::Inet6 { octets, port } => {
                        bytes.push(1);
                        bytes.extend_from_slice(&port.to_le_bytes());
                        bytes.extend_from_slice(&octets);
                    }
                    crate::SocketAddressV1::Unix { .. } => {
                        unreachable!("resolver answers contain only IP addresses")
                    }
                }
            }
            reply.tag = REPLY_SOCKET_ADDRESSES;
            reply.bytes = SliceV1::of(context.response_arena.push(bytes));
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::Readiness(outcome)) => {
            let events: Vec<crate::ReadinessEventV1> = match outcome {
                crate::ReadinessOutcomeV1::Expired => Vec::new(),
                crate::ReadinessOutcomeV1::Ready(head, tail) => std::iter::once(head).chain(tail).collect(),
            };
            let mut bytes = (events.len() as u64).to_le_bytes().to_vec();
            for event in events {
                let (kind, interest, tag) = match event {
                    crate::ReadinessEventV1::MemberReady(tag, interest) => (0u8, interest as u8, tag),
                    crate::ReadinessEventV1::MemberReleased(tag) => (1u8, 0u8, tag),
                };
                bytes.push(kind);
                bytes.push(interest);
                bytes.extend_from_slice(&tag.to_le_bytes());
            }
            reply.tag = REPLY_READINESS;
            reply.bytes = SliceV1::of(context.response_arena.push(bytes));
        }
        // The three facts of spec 38 §1.17 travel as octets, numbers in eight of
        // them, so that the reply record keeps its size. Native code reads the
        // same layout in `lower_system_reply`.
        CanonicalOutcomeV1::Success(CanonicalReplyV1::SystemNames(names)) => {
            // The five lengths, then the five texts without a gap.
            let texts = [names.system, names.node, names.release, names.version, names.machine];
            let mut bytes = Vec::new();
            for text in &texts {
                bytes.extend_from_slice(&(text.len() as u64).to_le_bytes());
            }
            bytes.extend(texts.concat());
            set_encoded_reply(reply, REPLY_SYSTEM_NAMES, bytes, context);
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::SystemProcessors(processors)) => {
            let numbers = [processors.usable, processors.installed];
            let bytes = numbers.iter().flat_map(|number| number.to_le_bytes()).collect();
            set_encoded_reply(reply, REPLY_SYSTEM_PROCESSORS, bytes, context);
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::ProcessIdentity(identity)) => {
            // The four numbers, then the further groups, up to the end.
            let numbers = [
                identity.real_user,
                identity.effective_user,
                identity.real_group,
                identity.effective_group,
            ];
            let bytes = numbers
                .iter()
                .chain(&identity.groups)
                .flat_map(|number| u64::from(*number).to_le_bytes())
                .collect();
            set_encoded_reply(reply, REPLY_PROCESS_IDENTITY, bytes, context);
        }
        // The account answers of spec 38 §1.17 begin with 1, or are 0 alone for an
        // account that the system does not have. Native code reads them in
        // `lower_account_reply`.
        CanonicalOutcomeV1::Success(CanonicalReplyV1::UserAccount(account)) => {
            // The two numbers, then the name up to the end.
            let account = account.map(|account| ([account.user, account.group], account.name));
            set_encoded_reply(reply, REPLY_USER_ACCOUNT, account_reply(account), context);
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::GroupAccount(account)) => {
            let account = account.map(|account| ([account.group], account.name));
            set_encoded_reply(reply, REPLY_GROUP_ACCOUNT, account_reply(account), context);
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::UserGroups(groups)) => {
            let groups = groups.map(|groups| (groups, Vec::new()));
            set_encoded_reply(reply, REPLY_USER_GROUPS, account_reply(groups), context);
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::Niceness(niceness)) => {
            // In two's complement, as native code reads it.
            reply.tag = REPLY_NICENESS;
            reply.detail = niceness.get() as u64;
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::WouldBlock) => {
            reply.tag = REPLY_WOULD_BLOCK;
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::SignalReceived(signal)) => {
            reply.tag = REPLY_SIGNAL;
            reply.detail = u64::from(signal.index());
        }
        CanonicalOutcomeV1::Success(CanonicalReplyV1::EventCount(n)) => {
            reply.tag = REPLY_EVENT_COUNT;
            reply.detail = n;
        }
        CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Resource(error)) => {
            reply.tag = REPLY_RESOURCE_ERROR;
            match error {
                crate::ResourceErrorV1::Closed => reply.detail = 0,
                crate::ResourceErrorV1::MalformedResource => reply.detail = 1,
                crate::ResourceErrorV1::RightNotHeld { required, held } => {
                    reply.detail = 2;
                    reply.resource_error.schema_version =
                        u64::from(crate::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1);
                    reply.resource_error.required = u64::from(required);
                    reply.resource_error.held = u64::from(held);
                }
                crate::ResourceErrorV1::ReleaseFailed {
                    schema_version,
                    resource_kind,
                    identity,
                    io,
                } => {
                    reply.detail = 3;
                    reply.resource_error.schema_version = u64::from(schema_version);
                    reply.resource_error.resource_kind = resource_kind_tag(resource_kind);
                    reply.resource_error.identity = identity.0;
                    reply.resource_error.io = io_error_tag(io);
                }
                crate::ResourceErrorV1::ResourceKindMismatch { expected, actual } => {
                    reply.detail = 4;
                    reply.resource_error.expected_kind = resource_kind_tag(expected);
                    reply.resource_error.actual_kind = resource_kind_tag(actual);
                }
                crate::ResourceErrorV1::BufferLimit => reply.detail = 5,
                crate::ResourceErrorV1::InvalidOffset => reply.detail = 6,
                crate::ResourceErrorV1::InvalidBounds => reply.detail = 7,
                crate::ResourceErrorV1::NoProgress => reply.detail = 8,
                crate::ResourceErrorV1::AllocationFailed => reply.detail = 9,
                crate::ResourceErrorV1::MappingLimit => reply.detail = 10,
            }
        }
        CanonicalOutcomeV1::Error(error) => {
            reply.tag = REPLY_ERROR;
            reply.detail = match error {
                crate::SemanticErrorV1::Io(error) => io_error_tag(error),
                crate::SemanticErrorV1::File(error) => match error.cause {
                    FileErrorCauseV1::Io(error) => io_error_tag(error),
                    FileErrorCauseV1::Capability(_) => 2,
                },
                crate::SemanticErrorV1::Capability(_) => 2,
                crate::SemanticErrorV1::Resource(_) => {
                    unreachable!("resource errors have a distinct reply tag")
                }
            };
        }
    }
}

fn resource_kind_tag(kind: crate::ResourceKindV1) -> u64 {
    match kind {
        crate::ResourceKindV1::FsHandle => 0,
        crate::ResourceKindV1::Buffer => 1,
        crate::ResourceKindV1::Mapping => 2,
        crate::ResourceKindV1::SpawnPlan => 3,
        crate::ResourceKindV1::ChildProcess => 4,
        crate::ResourceKindV1::PipeRead => 5,
        crate::ResourceKindV1::PipeWrite => 6,
        crate::ResourceKindV1::SocketListener => 7,
        crate::ResourceKindV1::SocketStream => 8,
        crate::ResourceKindV1::SocketDatagram => 9,
        crate::ResourceKindV1::ReadinessSet => 10,
        crate::ResourceKindV1::EventCounter => 11,
        crate::ResourceKindV1::MonotonicTimer => 12,
        crate::ResourceKindV1::SignalClaim => 13,
    }
}

fn io_error_tag(error: IoErrorIdentityV1) -> u64 {
    match error {
        IoErrorIdentityV1::NotFound => 0,
        IoErrorIdentityV1::PermissionDenied => 1,
        IoErrorIdentityV1::CapabilityDenied => 2,
        IoErrorIdentityV1::BrokenPipe => 3,
        IoErrorIdentityV1::Interrupted => 4,
        IoErrorIdentityV1::AlreadyExists => 5,
        IoErrorIdentityV1::InvalidInput => 6,
        IoErrorIdentityV1::IsDirectory => 7,
        IoErrorIdentityV1::NotDirectory => 8,
        IoErrorIdentityV1::NotEmpty => 9,
        IoErrorIdentityV1::Unsupported => 10,
        IoErrorIdentityV1::Revoked => 11,
        IoErrorIdentityV1::Other(raw) => (u64::from(raw as u32) << 32) | 12,
    }
}

#[cfg(test)]
fn io_error_from_tag(encoded: u64) -> Option<IoErrorIdentityV1> {
    let discriminator = encoded & 0xff;
    if discriminator == 12 {
        if encoded & 0x0000_0000_ffff_ff00 != 0 {
            return None;
        }
        return Some(IoErrorIdentityV1::Other((encoded >> 32) as u32 as i32));
    }
    if encoded >> 8 != 0 {
        return None;
    }
    Some(match discriminator {
        0 => IoErrorIdentityV1::NotFound,
        1 => IoErrorIdentityV1::PermissionDenied,
        2 => IoErrorIdentityV1::CapabilityDenied,
        3 => IoErrorIdentityV1::BrokenPipe,
        4 => IoErrorIdentityV1::Interrupted,
        5 => IoErrorIdentityV1::AlreadyExists,
        6 => IoErrorIdentityV1::InvalidInput,
        7 => IoErrorIdentityV1::IsDirectory,
        8 => IoErrorIdentityV1::NotDirectory,
        9 => IoErrorIdentityV1::NotEmpty,
        10 => IoErrorIdentityV1::Unsupported,
        11 => IoErrorIdentityV1::Revoked,
        _ => return None,
    })
}

/// Canonical fail-closed decoder shared by the projection mutation oracle.
/// The linked consumer emits equivalent guards from the generated layout.
#[cfg(test)]
fn decode_resource_error_reply(
    discriminator: u64,
    payload: ResourceErrorReplyV1,
) -> Option<crate::ResourceErrorV1> {
    let kind = |tag| match tag {
        0 => Some(crate::ResourceKindV1::FsHandle),
        1 => Some(crate::ResourceKindV1::Buffer),
        2 => Some(crate::ResourceKindV1::Mapping),
        3 => Some(crate::ResourceKindV1::SpawnPlan),
        4 => Some(crate::ResourceKindV1::ChildProcess),
        5 => Some(crate::ResourceKindV1::PipeRead),
        6 => Some(crate::ResourceKindV1::PipeWrite),
        7 => Some(crate::ResourceKindV1::SocketListener),
        8 => Some(crate::ResourceKindV1::SocketStream),
        9 => Some(crate::ResourceKindV1::SocketDatagram),
        10 => Some(crate::ResourceKindV1::ReadinessSet),
        11 => Some(crate::ResourceKindV1::EventCounter),
        12 => Some(crate::ResourceKindV1::MonotonicTimer),
        13 => Some(crate::ResourceKindV1::SignalClaim),
        _ => None,
    };
    let all_zero = payload == ResourceErrorReplyV1::default();
    match discriminator {
        0 if all_zero => Some(crate::ResourceErrorV1::Closed),
        1 if all_zero => Some(crate::ResourceErrorV1::MalformedResource),
        2 if payload.schema_version == u64::from(crate::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1)
            && payload.resource_kind == 0
            && payload.identity == 0
            && payload.io == 0
            && payload.required <= u64::from(u16::MAX)
            && payload.held <= u64::from(u16::MAX) =>
        {
            Some(crate::ResourceErrorV1::RightNotHeld {
                required: payload.required as u16,
                held: payload.held as u16,
            })
        }
        3 if payload.schema_version == u64::from(crate::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1)
            && payload.required == 0
            && payload.held == 0
            && payload.expected_kind == 0
            && payload.actual_kind == 0 =>
        {
            Some(crate::ResourceErrorV1::ReleaseFailed {
                schema_version: crate::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: kind(payload.resource_kind)?,
                identity: crate::ResourceTraceIdentityV1(payload.identity),
                io: io_error_from_tag(payload.io)?,
            })
        }
        4 if payload.schema_version == 0
            && payload.resource_kind == 0
            && payload.identity == 0
            && payload.io == 0
            && payload.required == 0
            && payload.held == 0
            && payload.expected_kind != payload.actual_kind =>
        {
            Some(crate::ResourceErrorV1::ResourceKindMismatch {
                expected: kind(payload.expected_kind)?,
                actual: kind(payload.actual_kind)?,
            })
        }
        5 if all_zero => Some(crate::ResourceErrorV1::BufferLimit),
        6 if all_zero => Some(crate::ResourceErrorV1::InvalidOffset),
        7 if all_zero => Some(crate::ResourceErrorV1::InvalidBounds),
        8 if all_zero => Some(crate::ResourceErrorV1::NoProgress),
        9 if all_zero => Some(crate::ResourceErrorV1::AllocationFailed),
        10 if all_zero => Some(crate::ResourceErrorV1::MappingLimit),
        _ => None,
    }
}

// Structural wire decoding only. The shared dispatcher and socket leaf retain
// the sole authorization and Unix path validation for both execution lanes.
unsafe fn decode_native_socket_address_v1(
    wire: &SocketAddressRecordV1,
) -> Option<crate::SocketAddressV1> {
    let bytes = unsafe { borrowed_slice(&wire.bytes) }?;
    match wire.family {
        0 if bytes.len() == 4 && wire.port <= 0xffff => Some(crate::SocketAddressV1::Inet4 {
            octets: bytes.try_into().ok()?,
            port: wire.port as u16,
        }),
        1 if bytes.len() == 16 && wire.port <= 0xffff => Some(crate::SocketAddressV1::Inet6 {
            octets: bytes.try_into().ok()?,
            port: wire.port as u16,
        }),
        2 if wire.port == 0 => Some(crate::SocketAddressV1::Unix {
            path: bytes.to_vec(),
        }),
        _ => None,
    }
}

// SAFETY: the generated caller owns every request record and its slices for the
// synchronous dispatch. The operation gate runs before this decoder is called.
unsafe fn decode_native_request_v1(
    op: HostOpV1,
    request: *const c_void,
    request_size: usize,
) -> Result<
    (
        Option<CapabilityTokenV1>,
        crate::ResourceInputsV1,
        CanonicalRequestV1,
    ),
    i64,
> {
    if request.is_null() {
        return Err(-1);
    }
    let decoded = match op {
        HostOpV1::ConsoleRead if request_size == std::mem::size_of::<ConsoleReadRequestV1>() => {
            if !request.cast::<ConsoleReadRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<ConsoleReadRequestV1>()) };
            let Some(stream) = stream(wire.stream) else {
                return Err(-1);
            };
            (
                None,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::ConsoleRead {
                    stream,
                    limit: wire.limit,
                },
            )
        }
        HostOpV1::ConsoleWrite if request_size == std::mem::size_of::<ConsoleWriteRequestV1>() => {
            if !request.cast::<ConsoleWriteRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<ConsoleWriteRequestV1>()) };
            let (Some(stream), Some(bytes)) =
                (stream(wire.stream), unsafe { borrowed_slice(&wire.bytes) })
            else {
                return Err(-1);
            };
            (
                None,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::ConsoleWrite {
                    stream,
                    bytes: bytes.to_vec(),
                },
            )
        }
        HostOpV1::ClockWallNow | HostOpV1::ClockMonotonicNow
            if request_size == std::mem::size_of::<UnitRequestV1>() =>
        {
            if !request.cast::<UnitRequestV1>().is_aligned() {
                return Err(-1);
            }
            (
                None,
                crate::ResourceInputsV1::None,
                if op == HostOpV1::ClockWallNow {
                    CanonicalRequestV1::ClockWallNow
                } else {
                    CanonicalRequestV1::ClockMonotonicNow
                },
            )
        }
        HostOpV1::ClockSleepUntil
            if request_size == std::mem::size_of::<ClockDeadlineRequestV1>() =>
        {
            let request = request.cast::<ClockDeadlineRequestV1>();
            if !request.is_aligned() {
                return Err(-1);
            }
            let deadline = unsafe { (*request).deadline };
            (
                None,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::ClockSleepUntil { deadline },
            )
        }
        HostOpV1::EntropyRandomBytes if request_size == std::mem::size_of::<EntropyRequestV1>() => {
            let request = request.cast::<EntropyRequestV1>();
            if !request.is_aligned() {
                return Err(-1);
            }
            let count = unsafe { (*request).count };
            (
                None,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::EntropyRandomBytes { count },
            )
        }
        HostOpV1::ConsoleFlush | HostOpV1::ConsoleIsTerminal | HostOpV1::FsOpenStandardStream
            if request_size == std::mem::size_of::<ConsoleStreamRequestV1>() =>
        {
            if !request.cast::<ConsoleStreamRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<ConsoleStreamRequestV1>()) };
            let Some(stream) = stream(wire.stream) else {
                return Err(-1);
            };
            let request = match op {
                HostOpV1::ConsoleFlush => CanonicalRequestV1::ConsoleFlush { stream },
                HostOpV1::ConsoleIsTerminal => CanonicalRequestV1::ConsoleIsTerminal { stream },
                _ => CanonicalRequestV1::FsOpenStandardStream { stream },
            };
            (None, crate::ResourceInputsV1::None, request)
        }
        HostOpV1::FsReadFile if request_size == std::mem::size_of::<FsReadFileRequestV1>() => {
            if !request.cast::<FsReadFileRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsReadFileRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsReadFile {
                    path: path.to_vec(),
                },
            )
        }
        HostOpV1::FsWriteFile if request_size == std::mem::size_of::<FsWriteFileRequestV1>() => {
            if !request.cast::<FsWriteFileRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsWriteFileRequestV1>()) };
            let (Some(path), Some(bytes)) = (unsafe { borrowed_slice(&wire.path) }, unsafe {
                borrowed_slice(&wire.bytes)
            }) else {
                return Err(-1);
            };
            let policy = match wire.create_policy {
                0 => CreatePolicyV1::CreateNew,
                1 => CreatePolicyV1::CreateOrTruncate,
                2 => CreatePolicyV1::CreateOrKeep,
                3 => CreatePolicyV1::CreateNewPrivate,
                _ => return Err(-1),
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsWriteFile {
                    path: path.to_vec(),
                    create_policy: policy,
                    bytes: bytes.to_vec(),
                },
            )
        }
        HostOpV1::FsAppendFile if request_size == std::mem::size_of::<FsAppendFileRequestV1>() => {
            if !request.cast::<FsAppendFileRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsAppendFileRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            let Some(bytes) = (unsafe { borrowed_slice(&wire.bytes) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsAppendFile {
                    path: path.to_vec(),
                    bytes: bytes.to_vec(),
                },
            )
        }
        HostOpV1::FsMetadata if request_size == std::mem::size_of::<FsPathRequestV1>() => {
            if !request.cast::<FsPathRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsPathRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsMetadata {
                    path: path.to_vec(),
                },
            )
        }
        HostOpV1::FsReadLink if request_size == std::mem::size_of::<FsPathRequestV1>() => {
            if !request.cast::<FsPathRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsPathRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsReadLink {
                    path: path.to_vec(),
                },
            )
        }
        HostOpV1::FsOpenDirectory if request_size == std::mem::size_of::<FsPathRequestV1>() => {
            if !request.cast::<FsPathRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsPathRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsOpenDirectory {
                    path: path.to_vec(),
                },
            )
        }
        HostOpV1::FsEnterDirectory
            if request_size == std::mem::size_of::<FsEnterDirectoryRequestV1>() =>
        {
            if !request.cast::<FsEnterDirectoryRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsEnterDirectoryRequestV1>()) };
            // Before the path, as for `FsCreateDirectory`.
            let entry = match wire.entry {
                0 => false,
                1 => true,
                _ => return Err(-1),
            };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsEnterDirectory {
                    path: path.to_vec(),
                    entry,
                },
            )
        }
        HostOpV1::FsCreateDirectory
            if request_size == std::mem::size_of::<FsCreateDirectoryRequestV1>() =>
        {
            if !request.cast::<FsCreateDirectoryRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsCreateDirectoryRequestV1>()) };
            // Before the path: a record of `FsRecursivePathRequestV1` has the same size
            // and a length in the place of the flag.
            let private = match wire.private {
                0 => false,
                1 => true,
                _ => return Err(-1),
            };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsCreateDirectory {
                    path: path.to_vec(),
                    private,
                },
            )
        }
        HostOpV1::FsCreateDirectory => return Err(-1),
        HostOpV1::FsRemoveDirectory
            if request_size == std::mem::size_of::<FsRecursivePathRequestV1>() =>
        {
            if !request.cast::<FsRecursivePathRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsRecursivePathRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            let recursive = match wire.recursive {
                0 => false,
                1 => true,
                _ => return Err(-1),
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsRemoveDirectory {
                    recursive,
                    path: path.to_vec(),
                },
            )
        }
        HostOpV1::FsRemoveFile if request_size == std::mem::size_of::<FsPathRequestV1>() => {
            if !request.cast::<FsPathRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsPathRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsRemoveFile {
                    path: path.to_vec(),
                },
            )
        }
        HostOpV1::FsRename | HostOpV1::FsCreateSymbolicLink | HostOpV1::FsCreateHardLink
            if request_size == std::mem::size_of::<FsRenameRequestV1>() =>
        {
            if !request.cast::<FsRenameRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsRenameRequestV1>()) };
            let (Some(source), Some(destination)) =
                (unsafe { borrowed_slice(&wire.source) }, unsafe {
                    borrowed_slice(&wire.destination)
                })
            else {
                return Err(-1);
            };
            let (source, destination) = (source.to_vec(), destination.to_vec());
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                match op {
                    HostOpV1::FsCreateSymbolicLink => CanonicalRequestV1::FsCreateSymbolicLink {
                        text: source,
                        path: destination,
                    },
                    HostOpV1::FsCreateHardLink => CanonicalRequestV1::FsCreateHardLink {
                        existing: source,
                        path: destination,
                    },
                    _ => CanonicalRequestV1::FsRename {
                        source,
                        destination,
                    },
                },
            )
        }
        HostOpV1::FsSetTimes if request_size == std::mem::size_of::<FsSetTimesRequestV1>() => {
            if !request.cast::<FsSetTimesRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsSetTimesRequestV1>()) };
            let (Some(path), Some(accessed), Some(modified)) = (
                unsafe { borrowed_slice(&wire.path) },
                wire.accessed.decoded(),
                wire.modified.decoded(),
            ) else {
                return Err(-1);
            };
            let entry = match wire.entry {
                0 => false,
                1 => true,
                _ => return Err(-1),
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsSetTimes {
                    path: path.to_vec(),
                    accessed,
                    modified,
                    entry,
                },
            )
        }
        HostOpV1::FsChangeOwner
            if request_size == std::mem::size_of::<FsChangeOwnerRequestV1>() =>
        {
            if !request.cast::<FsChangeOwnerRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsChangeOwnerRequestV1>()) };
            let (Some(path), Some(owner), Some(group)) = (
                unsafe { borrowed_slice(&wire.path) },
                optional_u64(wire.owner, wire.owner_kind),
                optional_u64(wire.group, wire.group_kind),
            ) else {
                return Err(-1);
            };
            let entry = match wire.entry {
                0 => false,
                1 => true,
                _ => return Err(-1),
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsChangeOwner {
                    path: path.to_vec(),
                    owner: crate::OwnerNumberV1::of(owner),
                    group: crate::OwnerNumberV1::of(group),
                    entry,
                },
            )
        }
        HostOpV1::FsChangeMode if request_size == std::mem::size_of::<FsChangeModeRequestV1>() => {
            if !request.cast::<FsChangeModeRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsChangeModeRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            let entry = match wire.entry {
                0 => false,
                1 => true,
                _ => return Err(-1),
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsChangeMode {
                    path: path.to_vec(),
                    mode: wire.mode,
                    entry,
                },
            )
        }
        HostOpV1::FsOpen if request_size == std::mem::size_of::<FsOpenRequestV1>() => {
            if !request.cast::<FsOpenRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsOpenRequestV1>()) };
            let Some(path) = (unsafe { borrowed_slice(&wire.path) }) else {
                return Err(-1);
            };
            let mode = match wire.mode {
                0 => crate::FsOpenModeV1::Read,
                1 => crate::FsOpenModeV1::Metadata,
                2 => crate::FsOpenModeV1::WriteCreate(crate::CreatePolicyV1::CreateNew),
                3 => crate::FsOpenModeV1::WriteCreate(crate::CreatePolicyV1::CreateOrTruncate),
                4 => crate::FsOpenModeV1::WriteCreate(crate::CreatePolicyV1::CreateOrKeep),
                5 => crate::FsOpenModeV1::WriteExisting,
                6 => crate::FsOpenModeV1::WriteCreate(crate::CreatePolicyV1::CreateNewPrivate),
                _ => return Err(-1),
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::FsOpen {
                    path: path.to_vec(),
                    mode,
                },
            )
        }
        HostOpV1::FsHandleMetadata | HostOpV1::FsReadDirectoryBatch | HostOpV1::ResourceRelease
            if request_size == std::mem::size_of::<ResourceRequestV1>() =>
        {
            if !request.cast::<ResourceRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<ResourceRequestV1>()) };
            let request = match op {
                HostOpV1::FsHandleMetadata => CanonicalRequestV1::FsHandleMetadata,
                HostOpV1::FsReadDirectoryBatch => CanonicalRequestV1::FsReadDirectoryBatch,
                _ => CanonicalRequestV1::ResourceRelease,
            };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.resource,
                )),
                request,
            )
        }
        HostOpV1::FsSetLength if request_size == std::mem::size_of::<FsSetLengthRequestV1>() => {
            if !request.cast::<FsSetLengthRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<FsSetLengthRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.resource,
                )),
                CanonicalRequestV1::FsSetLength { length: wire.length },
            )
        }
        HostOpV1::FsSync if request_size == std::mem::size_of::<FsSyncRequestV1>() => {
            if !request.cast::<FsSyncRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<FsSyncRequestV1>() };
            let mode = match wire.mode {
                0 => crate::FsSyncModeV1::SyncFull,
                1 => crate::FsSyncModeV1::SyncData,
                _ => return Err(-1),
            };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.resource,
                )),
                CanonicalRequestV1::FsSync { mode },
            )
        }
        HostOpV1::FsReadAt if request_size == std::mem::size_of::<FsPositionedRequestV1>() => {
            if !request.cast::<FsPositionedRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsPositionedRequestV1>()) };
            (
                None,
                crate::ResourceInputsV1::FileBuffer {
                    file: crate::ResourceTokenV1::from_erased_identity(wire.file),
                    buffer: crate::ResourceTokenV1::from_erased_identity(wire.buffer),
                },
                CanonicalRequestV1::FsReadAt {
                    file_offset: wire.file_offset,
                    buffer_start: wire.buffer_start,
                    length: wire.length,
                },
            )
        }
        HostOpV1::FsWriteAt if request_size == std::mem::size_of::<FsWriteAtRequestV1>() => {
            if !request.cast::<FsWriteAtRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<FsWriteAtRequestV1>()) };
            (
                None,
                crate::ResourceInputsV1::FileBufferSpan {
                    file: crate::ResourceTokenV1::from_erased_identity(wire.file),
                    target_buffer: crate::ResourceTokenV1::from_erased_identity(wire.buffer),
                    span_origin: crate::ResourceTokenV1::from_erased_identity(wire.span_origin),
                },
                CanonicalRequestV1::FsWriteAt {
                    file_offset: wire.file_offset,
                    buffer_start: wire.buffer_start,
                    length: wire.length,
                },
            )
        }
        HostOpV1::BufferAllocate
            if request_size == std::mem::size_of::<BufferAllocateRequestV1>() =>
        {
            if !request.cast::<BufferAllocateRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<BufferAllocateRequestV1>()) };
            (
                None,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::BufferAllocate {
                    capacity: wire.capacity,
                },
            )
        }
        HostOpV1::BufferFreeze if request_size == std::mem::size_of::<BufferFreezeRequestV1>() => {
            if !request.cast::<BufferFreezeRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<BufferFreezeRequestV1>()) };
            (
                None,
                crate::ResourceInputsV1::BufferSpanTarget {
                    target: crate::ResourceTokenV1::from_erased_identity(wire.resource),
                    span_origin: crate::ResourceTokenV1::from_erased_identity(wire.span_origin),
                },
                CanonicalRequestV1::BufferFreeze {
                    start: wire.start,
                    length: wire.length,
                },
            )
        }
        HostOpV1::MappingAllocate
            if request_size == std::mem::size_of::<MappingAllocateRequestV1>() =>
        {
            if !request.cast::<MappingAllocateRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<MappingAllocateRequestV1>()) };
            let protection = match wire.protection {
                0 => crate::MappingProtectionV1::ReadOnly,
                1 => crate::MappingProtectionV1::Writable,
                _ => return Err(-1),
            };
            (
                None,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::MappingAllocate {
                    length: wire.length,
                    protection,
                },
            )
        }
        HostOpV1::MappingAcquireFile
            if request_size == std::mem::size_of::<MappingAcquireFileRequestV1>() =>
        {
            if !request.cast::<MappingAcquireFileRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<MappingAcquireFileRequestV1>()) };
            let protection = match wire.protection {
                0 => crate::MappingProtectionV1::ReadOnly,
                1 => crate::MappingProtectionV1::Writable,
                _ => return Err(-1),
            };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.resource,
                )),
                CanonicalRequestV1::MappingAcquireFile {
                    length: wire.length,
                    protection,
                },
            )
        }
        HostOpV1::MappingReadView
            if request_size == std::mem::size_of::<MappingReadViewRequestV1>() =>
        {
            if !request.cast::<MappingReadViewRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<MappingReadViewRequestV1>()) };
            (
                None,
                crate::ResourceInputsV1::MappingSpanTarget {
                    target: crate::ResourceTokenV1::from_erased_identity(wire.resource),
                    span_origin: crate::ResourceTokenV1::from_erased_identity(wire.span_origin),
                },
                CanonicalRequestV1::MappingReadView {
                    start: wire.start,
                    length: wire.length,
                },
            )
        }
        HostOpV1::BufferThaw if request_size == std::mem::size_of::<BufferThawRequestV1>() => {
            if !request.cast::<BufferThawRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<BufferThawRequestV1>()) };
            let Some(bytes) = (unsafe { borrowed_slice(&wire.bytes) }) else {
                return Err(-1);
            };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(wire.resource)),
                CanonicalRequestV1::BufferThaw { start: wire.start, bytes: bytes.to_vec() },
            )
        }
        HostOpV1::MappingWriteView
            if request_size == std::mem::size_of::<MappingWriteViewRequestV1>() =>
        {
            if !request.cast::<MappingWriteViewRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*(request.cast::<MappingWriteViewRequestV1>()) };
            let Some(bytes) = (unsafe { borrowed_slice(&wire.bytes) }) else {
                return Err(-1);
            };
            (
                None,
                crate::ResourceInputsV1::MappingSpanTarget {
                    target: crate::ResourceTokenV1::from_erased_identity(wire.resource),
                    span_origin: crate::ResourceTokenV1::from_erased_identity(wire.span_origin),
                },
                CanonicalRequestV1::MappingWriteView {
                    start: wire.start,
                    bytes: bytes.to_vec(),
                },
            )
        }
        HostOpV1::ProcessPlanOpen
            if request_size == std::mem::size_of::<ProcessPlanOpenRequestV1>() =>
        {
            if !request.cast::<ProcessPlanOpenRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ProcessPlanOpenRequestV1>() };
            let Some(program) = (unsafe { borrowed_slice(&wire.program) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::ProcessPlanOpen {
                    program: program.to_vec(),
                },
            )
        }
        HostOpV1::ProcessPlanPush
            if request_size == std::mem::size_of::<ProcessPlanPushRequestV1>() =>
        {
            if !request.cast::<ProcessPlanPushRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ProcessPlanPushRequestV1>() };
            let (Some(first), Some(second)) = (unsafe { borrowed_slice(&wire.first) }, unsafe {
                borrowed_slice(&wire.second)
            }) else {
                return Err(-1);
            };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.plan,
                )),
                CanonicalRequestV1::ProcessPlanPush {
                    field: wire.field,
                    first: first.to_vec(),
                    second: second.to_vec(),
                    scalar: wire.scalar,
                },
            )
        }
        HostOpV1::ProcessSpawn if request_size == std::mem::size_of::<ProcessSpawnRequestV1>() => {
            if !request.cast::<ProcessSpawnRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ProcessSpawnRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.plan,
                )),
                CanonicalRequestV1::ProcessSpawn,
            )
        }
        HostOpV1::ProcessTakePipe
            if request_size == std::mem::size_of::<ProcessTakePipeRequestV1>() =>
        {
            if !request.cast::<ProcessTakePipeRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ProcessTakePipeRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.child,
                )),
                CanonicalRequestV1::ProcessTakePipe { fd: wire.fd },
            )
        }
        HostOpV1::ProcessWait if request_size == std::mem::size_of::<ProcessWaitRequestV1>() => {
            if !request.cast::<ProcessWaitRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ProcessWaitRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.child,
                )),
                CanonicalRequestV1::ProcessWait,
            )
        }
        HostOpV1::ProcessSignal
            if request_size == std::mem::size_of::<ProcessSignalRequestV1>() =>
        {
            if !request.cast::<ProcessSignalRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ProcessSignalRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.child,
                )),
                CanonicalRequestV1::ProcessSignal {
                    signal: wire.signal,
                },
            )
        }
        HostOpV1::ProcessChangeNiceness
            if request_size == std::mem::size_of::<ProcessChangeNicenessRequestV1>() =>
        {
            if !request.cast::<ProcessChangeNicenessRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ProcessChangeNicenessRequestV1>() };
            let lowers = match wire.lowers {
                0 => false,
                1 => true,
                _ => return Err(-1),
            };
            let change = crate::NicenessChangeV1::of(lowers, wire.amount).ok_or(-1)?;
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::ProcessChangeNiceness { change },
            )
        }
        HostOpV1::FsReadNext | HostOpV1::ResourceStreamRead
            if request_size == std::mem::size_of::<ResourceStreamReadRequestV1>() =>
        {
            if !request.cast::<ResourceStreamReadRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ResourceStreamReadRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::FileBuffer {
                    file: crate::ResourceTokenV1::from_erased_identity(wire.stream),
                    buffer: crate::ResourceTokenV1::from_erased_identity(wire.buffer),
                },
                if op == HostOpV1::FsReadNext {
                    CanonicalRequestV1::FsReadNext {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                } else {
                    CanonicalRequestV1::ResourceStreamRead {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                },
            )
        }
        HostOpV1::FsWriteNext | HostOpV1::ResourceStreamWrite
            if request_size == std::mem::size_of::<ResourceStreamWriteRequestV1>() =>
        {
            if !request.cast::<ResourceStreamWriteRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ResourceStreamWriteRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::FileBufferSpan {
                    file: crate::ResourceTokenV1::from_erased_identity(wire.stream),
                    target_buffer: crate::ResourceTokenV1::from_erased_identity(wire.buffer),
                    span_origin: crate::ResourceTokenV1::from_erased_identity(wire.span_origin),
                },
                if op == HostOpV1::FsWriteNext {
                    CanonicalRequestV1::FsWriteNext {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                } else {
                    CanonicalRequestV1::ResourceStreamWrite {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                },
            )
        }
        HostOpV1::NetListen if request_size == std::mem::size_of::<NetListenRequestV1>() => {
            if !request.cast::<NetListenRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetListenRequestV1>() };
            let Some(address) = (unsafe { decode_native_socket_address_v1(&wire.address) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::NetListen { address },
            )
        }
        HostOpV1::NetListenReusable
            if request_size == std::mem::size_of::<NetListenRequestV1>() =>
        {
            if !request.cast::<NetListenRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetListenRequestV1>() };
            let Some(address) = (unsafe { decode_native_socket_address_v1(&wire.address) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::NetListenReusable { address },
            )
        }
        HostOpV1::SignalClaimOpen if request_size == std::mem::size_of::<SignalClaimOpenRequestV1>() => {
            if !request.cast::<SignalClaimOpenRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<SignalClaimOpenRequestV1>() };
            let signals = u8::try_from(wire.signals).map_err(|_| -1)?;
            (None, crate::ResourceInputsV1::None, CanonicalRequestV1::SignalClaimOpen { signals })
        }
        HostOpV1::SignalClaimTake if request_size == std::mem::size_of::<SignalClaimRequestV1>() => {
            if !request.cast::<SignalClaimRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<SignalClaimRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(wire.claim)),
                CanonicalRequestV1::SignalClaimTake,
            )
        }
        HostOpV1::SystemNames | HostOpV1::SystemProcessors | HostOpV1::SystemIdentity
        | HostOpV1::SystemNiceness
            if request_size == std::mem::size_of::<UnitRequestV1>() =>
        {
            if !request.cast::<UnitRequestV1>().is_aligned() {
                return Err(-1);
            }
            let request = match op {
                HostOpV1::SystemNames => CanonicalRequestV1::SystemNames,
                HostOpV1::SystemProcessors => CanonicalRequestV1::SystemProcessors,
                HostOpV1::SystemNiceness => CanonicalRequestV1::SystemNiceness,
                _ => CanonicalRequestV1::SystemIdentity,
            };
            (None, crate::ResourceInputsV1::None, request)
        }
        HostOpV1::SystemUser | HostOpV1::SystemGroup
            if request_size == std::mem::size_of::<AccountRequestV1>() =>
        {
            if !request.cast::<AccountRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<AccountRequestV1>() };
            let name = unsafe { borrowed_slice(&wire.name) }.ok_or(-1)?;
            let account = match (wire.by_name, wire.number, name) {
                (0, number, []) => crate::AccountKeyV1::Number(number),
                (1, 0, name) => crate::AccountKeyV1::Name(name.to_vec()),
                _ => return Err(-1),
            };
            let request = if op == HostOpV1::SystemUser {
                CanonicalRequestV1::SystemUser { account }
            } else {
                CanonicalRequestV1::SystemGroup { account }
            };
            (None, crate::ResourceInputsV1::None, request)
        }
        HostOpV1::SystemUserGroups
            if request_size == std::mem::size_of::<AccountNameRequestV1>() =>
        {
            if !request.cast::<AccountNameRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<AccountNameRequestV1>() };
            let name = unsafe { borrowed_slice(&wire.name) }.ok_or(-1)?.to_vec();
            (None, crate::ResourceInputsV1::None, CanonicalRequestV1::SystemUserGroups { name })
        }
        HostOpV1::ReadinessOpen if request_size == std::mem::size_of::<UnitRequestV1>() => {
            if !request.cast::<UnitRequestV1>().is_aligned() {
                return Err(-1);
            }
            (None, crate::ResourceInputsV1::None, CanonicalRequestV1::ReadinessOpen)
        }
        HostOpV1::MonotonicTimerOpen => {
            if request_size != std::mem::size_of::<UnitRequestV1>() || !request.cast::<UnitRequestV1>().is_aligned() {
                return Err(-1);
            }
            (None, crate::ResourceInputsV1::None, CanonicalRequestV1::MonotonicTimerOpen)
        }
        HostOpV1::MonotonicTimerArm => {
            if request_size != std::mem::size_of::<MonotonicTimerArmRequestV1>() || !request.cast::<MonotonicTimerArmRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<MonotonicTimerArmRequestV1>() };
            let first = match wire.first_in_domain {
                1 => Some(wire.first),
                0 if wire.first == 0 => None,
                _ => return Err(-1),
            };
            let Some(period) = optional_u64(wire.period, wire.period_kind) else {
                return Err(-1);
            };
            let target = crate::ResourceTokenV1::from_erased_identity(wire.timer);
            (None, crate::ResourceInputsV1::Target(target), CanonicalRequestV1::MonotonicTimerArm { first, period })
        }
        HostOpV1::MonotonicTimerDisarm | HostOpV1::MonotonicTimerTake => {
            if request_size != std::mem::size_of::<MonotonicTimerRequestV1>() || !request.cast::<MonotonicTimerRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<MonotonicTimerRequestV1>() };
            let target = crate::ResourceTokenV1::from_erased_identity(wire.timer);
            let request = if op == HostOpV1::MonotonicTimerDisarm {
                CanonicalRequestV1::MonotonicTimerDisarm
            } else {
                CanonicalRequestV1::MonotonicTimerTake
            };
            (None, crate::ResourceInputsV1::Target(target), request)
        }
        HostOpV1::EventCounterOpen if request_size == std::mem::size_of::<UnitRequestV1>() => {
            if !request.cast::<UnitRequestV1>().is_aligned() {
                return Err(-1);
            }
            (None, crate::ResourceInputsV1::None, CanonicalRequestV1::EventCounterOpen)
        }
        HostOpV1::EventCounterAdd if request_size == std::mem::size_of::<EventCounterAddRequestV1>() => {
            if !request.cast::<EventCounterAddRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<EventCounterAddRequestV1>() };
            let token = crate::ResourceTokenV1::from_erased_identity(wire.counter);
            (None, crate::ResourceInputsV1::Target(token), CanonicalRequestV1::EventCounterAdd { amount: wire.amount })
        }
        HostOpV1::EventCounterTake if request_size == std::mem::size_of::<EventCounterTakeRequestV1>() => {
            if !request.cast::<EventCounterTakeRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<EventCounterTakeRequestV1>() };
            let token = crate::ResourceTokenV1::from_erased_identity(wire.counter);
            (None, crate::ResourceInputsV1::Target(token), CanonicalRequestV1::EventCounterTake)
        }
        HostOpV1::ReadinessRegister if request_size == std::mem::size_of::<ReadinessRegisterRequestV1>() => {
            if !request.cast::<ReadinessRegisterRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ReadinessRegisterRequestV1>() };
            let kind = crate::resource_kind_population_v1()
                .and_then(|population| population.into_iter().find(|&(_, tag)| tag == wire.member_kind))
                .map(|(kind, _)| kind)
                .ok_or(-1)?;
            let interest = u8::try_from(wire.interest).ok()
                .and_then(crate::ReadinessInterestV1::from_code).ok_or(-1)?;
            let mode = u8::try_from(wire.mode).ok()
                .and_then(crate::ReadinessModeV1::from_code).ok_or(-1)?;
            let tag = u16::try_from(wire.tag).map_err(|_| -1)?;
            (
                None,
                crate::ResourceInputsV1::ReadinessMember {
                    set: crate::ResourceTokenV1::from_erased_identity(wire.set),
                    member: crate::ResourceTokenV1::from_erased_identity(wire.member),
                },
                CanonicalRequestV1::ReadinessRegister { kind, interest, mode, tag },
            )
        }
        HostOpV1::ReadinessDeregister | HostOpV1::ReadinessRearm
            if request_size == std::mem::size_of::<ReadinessDeregisterRequestV1>() => {
            if !request.cast::<ReadinessDeregisterRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ReadinessDeregisterRequestV1>() };
            let tag = u16::try_from(wire.tag).map_err(|_| -1)?;
            let request = if op == HostOpV1::ReadinessRearm {
                CanonicalRequestV1::ReadinessRearm { tag }
            } else {
                CanonicalRequestV1::ReadinessDeregister { tag }
            };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(wire.set)),
                request,
            )
        }
        HostOpV1::ReadinessWait if request_size == std::mem::size_of::<ReadinessWaitRequestV1>() => {
            if !request.cast::<ReadinessWaitRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ReadinessWaitRequestV1>() };
            let deadline = match wire.deadline_in_domain {
                1 => Some(wire.deadline),
                0 if wire.deadline == 0 => None,
                _ => return Err(-1),
            };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(wire.set)),
                CanonicalRequestV1::ReadinessWait { deadline },
            )
        }
        HostOpV1::NetAccept | HostOpV1::NetAcceptNonblocking
            if request_size == std::mem::size_of::<NetAcceptRequestV1>() =>
        {
            if !request.cast::<NetAcceptRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetAcceptRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.listener,
                )),
                if op == HostOpV1::NetAcceptNonblocking {
                    CanonicalRequestV1::NetAcceptNonblocking
                } else {
                    CanonicalRequestV1::NetAccept
                },
            )
        }
        HostOpV1::NetConnect if request_size == std::mem::size_of::<NetConnectRequestV1>() => {
            if !request.cast::<NetConnectRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetConnectRequestV1>() };
            let Some(address) = (unsafe { decode_native_socket_address_v1(&wire.address) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::NetConnect { address },
            )
        }
        HostOpV1::NetReceive | HostOpV1::NetReceiveNonblocking
            if request_size == std::mem::size_of::<NetReceiveRequestV1>() =>
        {
            if !request.cast::<NetReceiveRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetReceiveRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::FileBuffer {
                    file: crate::ResourceTokenV1::from_erased_identity(wire.stream),
                    buffer: crate::ResourceTokenV1::from_erased_identity(wire.buffer),
                },
                if op == HostOpV1::NetReceiveNonblocking {
                    CanonicalRequestV1::NetReceiveNonblocking {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                } else {
                    CanonicalRequestV1::NetReceive {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                },
            )
        }
        HostOpV1::NetSend | HostOpV1::NetSendNonblocking
            if request_size == std::mem::size_of::<NetSendRequestV1>() =>
        {
            if !request.cast::<NetSendRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetSendRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::FileBufferSpan {
                    file: crate::ResourceTokenV1::from_erased_identity(wire.stream),
                    target_buffer: crate::ResourceTokenV1::from_erased_identity(wire.buffer),
                    span_origin: crate::ResourceTokenV1::from_erased_identity(wire.span_origin),
                },
                if op == HostOpV1::NetSendNonblocking {
                    CanonicalRequestV1::NetSendNonblocking {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                } else {
                    CanonicalRequestV1::NetSend {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                },
            )
        }
        HostOpV1::NetShutdown if request_size == std::mem::size_of::<NetShutdownRequestV1>() => {
            if !request.cast::<NetShutdownRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetShutdownRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.stream,
                )),
                CanonicalRequestV1::NetShutdown { how: wire.how },
            )
        }
        // The option code passes through unchanged: the shared executor's
        // InvalidInput check is the only check on it. The decode is structural.
        HostOpV1::NetStreamOptionSet
            if request_size == std::mem::size_of::<NetStreamOptionSetRequestV1>() =>
        {
            if !request.cast::<NetStreamOptionSetRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetStreamOptionSetRequestV1>() };
            let enabled = match wire.enabled {
                0 => false,
                1 => true,
                _ => return Err(-1),
            };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.stream,
                )),
                CanonicalRequestV1::NetStreamOptionSet { option: wire.option, enabled },
            )
        }
        HostOpV1::NetStreamOptionGet
            if request_size == std::mem::size_of::<NetStreamOptionGetRequestV1>() =>
        {
            if !request.cast::<NetStreamOptionGetRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetStreamOptionGetRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.stream,
                )),
                CanonicalRequestV1::NetStreamOptionGet { option: wire.option },
            )
        }
        HostOpV1::ResolveName if request_size == std::mem::size_of::<ResolveNameRequestV1>() => {
            if !request.cast::<ResolveNameRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<ResolveNameRequestV1>() };
            let name = unsafe { borrowed_slice(&wire.name) }.ok_or(-1)?;
            let port = u16::try_from(wire.port).map_err(|_| -1)?;
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::ResolveName { name: name.to_vec(), port },
            )
        }
        HostOpV1::NetDatagramBind if request_size == std::mem::size_of::<NetDatagramBindRequestV1>() => {
            if !request.cast::<NetDatagramBindRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetDatagramBindRequestV1>() };
            let Some(address) = (unsafe { decode_native_socket_address_v1(&wire.address) }) else {
                return Err(-1);
            };
            (
                Some(CapabilityTokenV1::from_erased_identity(wire.capability)),
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::NetDatagramBind { address },
            )
        }
        HostOpV1::NetDatagramReceiveFrom | HostOpV1::NetDatagramReceiveFromNonblocking
            if request_size == std::mem::size_of::<NetDatagramReceiveFromRequestV1>() =>
        {
            if !request.cast::<NetDatagramReceiveFromRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetDatagramReceiveFromRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::FileBuffer {
                    file: crate::ResourceTokenV1::from_erased_identity(wire.socket),
                    buffer: crate::ResourceTokenV1::from_erased_identity(wire.buffer),
                },
                if op == HostOpV1::NetDatagramReceiveFromNonblocking {
                    CanonicalRequestV1::NetDatagramReceiveFromNonblocking {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                } else {
                    CanonicalRequestV1::NetDatagramReceiveFrom {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                    }
                },
            )
        }
        HostOpV1::NetDatagramSendTo | HostOpV1::NetDatagramSendToNonblocking
            if request_size == std::mem::size_of::<NetDatagramSendToRequestV1>() =>
        {
            if !request.cast::<NetDatagramSendToRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetDatagramSendToRequestV1>() };
            let peer = unsafe { decode_native_socket_address_v1(&wire.peer) }.ok_or(-1)?;
            (
                None,
                crate::ResourceInputsV1::FileBufferSpan {
                    file: crate::ResourceTokenV1::from_erased_identity(wire.socket),
                    target_buffer: crate::ResourceTokenV1::from_erased_identity(wire.buffer),
                    span_origin: crate::ResourceTokenV1::from_erased_identity(wire.span_origin),
                },
                if op == HostOpV1::NetDatagramSendToNonblocking {
                    CanonicalRequestV1::NetDatagramSendToNonblocking {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                        peer,
                    }
                } else {
                    CanonicalRequestV1::NetDatagramSendTo {
                        buffer_start: wire.buffer_start,
                        length: wire.length,
                        peer,
                    }
                },
            )
        }
        HostOpV1::NetDatagramLocalAddress
            if request_size == std::mem::size_of::<NetLocalAddressRequestV1>() =>
        {
            if !request.cast::<NetLocalAddressRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetLocalAddressRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.target,
                )),
                CanonicalRequestV1::NetDatagramLocalAddress,
            )
        }
        HostOpV1::NetLocalAddress
            if request_size == std::mem::size_of::<NetLocalAddressRequestV1>() =>
        {
            if !request.cast::<NetLocalAddressRequestV1>().is_aligned() {
                return Err(-1);
            }
            let wire = unsafe { &*request.cast::<NetLocalAddressRequestV1>() };
            (
                None,
                crate::ResourceInputsV1::Target(crate::ResourceTokenV1::from_erased_identity(
                    wire.target,
                )),
                CanonicalRequestV1::NetLocalAddress,
            )
        }
        _ => return Err(-3),
    };
    Ok(decoded)
}

#[cfg(test)]
#[path = "abi_v1/px11_inc1_tests.rs"]
mod px11_inc1_tests;

#[cfg(all(test, target_os = "linux"))]
#[path = "abi_v1/directory_grant_tests.rs"]
mod directory_grant_tests;

/// The single private V1 dispatch symbol linked into produced executables.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_host_dispatch_v1(
    host_context: *const c_void,
    op: u64,
    request: *const c_void,
    request_size: usize,
    reply: *mut c_void,
) -> i64 {
    if host_context.is_null()
        || request.is_null()
        || reply.is_null()
        || !host_context.cast::<ProcessContext>().is_aligned()
        || !reply.cast::<HostReplyV1>().is_aligned()
    {
        return -1;
    }
    // SAFETY: init created this unique context; generated calls are sequential.
    let context = unsafe { &mut *(host_context.cast_mut().cast::<ProcessContext>()) };
    let Ok(op) = u16::try_from(op)
        .ok()
        .and_then(|op| HostOpV1::try_from(op).ok())
        .ok_or(())
    else {
        return -3;
    };
    if require_native_operation_v1(op).is_err() {
        return crate::operation_unavailable_status_v1(op);
    }
    let (capability, resource, request) =
        match unsafe { decode_native_request_v1(op, request, request_size) } {
            Ok(decoded) => decoded,
            Err(status) => return status,
        };
    // Preserve the existing invalid-mode reply before admission or trace.
    if let CanonicalRequestV1::FsChangeMode { ref path, mode, .. } = request {
        if mode & !0o7777 != 0 {
            let outcome = CanonicalOutcomeV1::Error(crate::SemanticErrorV1::File(
                crate::FileErrorIdentityV1 {
                    operation: op,
                    relative_path: path.clone(),
                    cause: FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput),
                },
            ));
            set_reply(unsafe { &mut *reply.cast::<HostReplyV1>() }, outcome, context);
            return 0;
        }
    }
    let result = dispatch_host_op_v1(
        &mut context.host,
        &context.capabilities,
        &context.revocation,
        &mut context.resources,
        op,
        capability,
        resource,
        &request,
    );
    let Ok(result) = result else {
        return -3;
    };
    context.record(|trace| crate::append_dispatch_events(trace, op, request, &result));
    // SAFETY: generated code supplies an aligned writable HostReplyV1 slot.
    let token = result.resource_token;
    set_reply(
        unsafe { &mut *(reply.cast::<HostReplyV1>()) },
        result.outcome,
        context,
    );
    if let Some(token) = token {
        unsafe { &mut *(reply.cast::<HostReplyV1>()) }.detail = token.erased_identity();
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn whole_file_create_or_keep_preserves_a_concurrently_appearing_file() {
        let root = std::env::temp_dir().join(format!(
            "ken-px8r-native-create-or-keep-race-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let root_path = crate::RootPath::new(&root).unwrap();
        let parent = crate::open_root(&root_path).unwrap();
        let leaf = crate::PathComponent::new(b"appeared.bin").unwrap();

        // A competitor installed the leaf after the path was resolved and
        // before the create.
        std::fs::write(root.join("appeared.bin"), b"competitor").unwrap();
        ProcessHost::create_file(&parent, &leaf, CreatePolicyV1::CreateOrKeep, b"ours").unwrap();

        assert_eq!(
            std::fs::read(root.join("appeared.bin")).unwrap(),
            b"competitor"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    fn effect_fact(name: &str) -> u64 {
        crate::HOST_EFFECT_ABI_V1_FACTS
            .iter()
            .find_map(|(fact, value)| (*fact == name).then_some(*value))
            .unwrap_or_else(|| panic!("missing generated effect ABI fact {name}"))
    }

    fn effect_binding(kind: &str, name: &str) -> u64 {
        crate::HOST_EFFECT_ABI_V1_BINDINGS
            .iter()
            .find_map(|(bound_kind, bound_name, value)| {
                (*bound_kind == kind && *bound_name == name).then_some(*value)
            })
            .unwrap_or_else(|| panic!("missing generated effect ABI binding {kind}:{name}"))
    }

    #[cfg(target_os = "linux")]
    #[test]
    /// Caller-control only: the closure is invocation-local and does not claim
    /// an observed OS close failure or use an env/TLS/script carrier.
    fn caller_control_trap_keeps_terminal_primary_and_appends_cleanup_failure() {
        let root = std::env::temp_dir().join(format!(
            "ken-px7f-controlled-trap-settlement-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"resource").unwrap();
        let root_path = crate::RootPath::new(&root).unwrap();
        let parent = crate::open_root(&root_path).unwrap();
        let leaf = crate::PathComponent::new(b"held.bin").unwrap();
        let owner = crate::open_resource_at_v1(&parent, &leaf, crate::OpenRequest::Read).unwrap();

        let mut context = ProcessContext {
            _posture: ProcessPostureV1(()),
            host: ProcessHost,
            revocation: {
                let mut revocation = RevocationDomain::default();
                let _root_revocation = revocation.mint_root();
                revocation
            },
            capabilities: CapabilityTableV1::default(),
            resources: crate::ResourceTableV1::default(),
            response_arena: ReplyArenaV1::default(),
            effect_trace: Vec::new(),
            observation: Some(std::fs::File::create("/dev/null").unwrap()),
            plan_hash: 7,
            capability: CapabilityTokenV1::from_erased_identity(0),
            region_end: None,
        };
        let (_, identity) = context
            .resources
            .insert_fs_handle_without_provenance_for_test(owner, crate::RightSet::METADATA);
        let close_calls = std::cell::Cell::new(0);
        context.finalize_resources_with(&mut |owner| {
            close_calls.set(close_calls.get() + 1);
            drop(owner);
            Err(IoErrorIdentityV1::Other(5))
        });

        let mut encoded = Vec::new();
        write_observation(&mut encoded, &context, -4).unwrap();
        let trace = crate::decode_linked_effect_trace(&encoded).unwrap();
        assert_eq!(trace.terminal_value, -4, "controlled trap stays primary");
        assert_eq!(trace.terminal_error, None);
        assert_eq!(close_calls.get(), 1);
        assert_eq!(trace.effect_trace.len(), 1);
        assert_eq!(trace.effect_trace[0].operation, HostOpV1::ResourceRelease);
        assert_eq!(
            trace.effect_trace[0].resource_bindings,
            vec![(crate::ResourceBindingRole::Target, identity)]
        );
        assert!(matches!(
            trace.effect_trace[0].outcome,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Resource(
                crate::ResourceErrorV1::ReleaseFailed {
                    schema_version: crate::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: crate::ResourceKindV1::FsHandle,
                    identity: got_identity,
                    io: IoErrorIdentityV1::Other(5),
                }
            )) if got_identity == identity
        ));

        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    // Linux-only deliberately, not an accidental gap: this test drives real
    // POSIX path/root machinery (`RootPath`/`open_root`/`open_resource_at_v1`)
    // that only exists on this target, matching the file's standing
    // convention (every other resource-opening test here is gated the same
    // way).
    fn resource_settlement_is_recorded_before_observation_is_written() {
        // Real behavioral proof, through the actual unsafe entrypoint, that
        // `ken_host_invocation_v1_finish` records resource settlement into
        // the effect trace BEFORE it writes the observation -- if the order
        // were reversed, the release event below could not appear in the
        // decoded trace, so this discriminates the ordering by construction
        // rather than comparing source-text byte offsets of the two call
        // sites (Q-RESIDUE, 2026-07-21).
        let root = std::env::temp_dir().join(format!(
            "ken-q-residue-settlement-order-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"resource").unwrap();
        let root_path = crate::RootPath::new(&root).unwrap();
        let parent = crate::open_root(&root_path).unwrap();
        let leaf = crate::PathComponent::new(b"held.bin").unwrap();
        let owner = crate::open_resource_at_v1(&parent, &leaf, crate::OpenRequest::Read).unwrap();

        let observation_path = root.join("observation.bin");
        let observation_file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&observation_path)
            .unwrap();

        let mut context = Box::new(ProcessContext {
            _posture: ProcessPostureV1(()),
            host: ProcessHost,
            revocation: {
                let mut revocation = RevocationDomain::default();
                let _root_revocation = revocation.mint_root();
                revocation
            },
            capabilities: CapabilityTableV1::default(),
            resources: crate::ResourceTableV1::default(),
            response_arena: ReplyArenaV1::default(),
            effect_trace: Vec::new(),
            observation: Some(observation_file),
            plan_hash: 11, // arbitrary, unasserted
            capability: CapabilityTokenV1::from_erased_identity(0), // arbitrary, unasserted
            region_end: None,
        });
        let (_, identity) = context
            .resources
            .insert_fs_handle_without_provenance_for_test(owner, crate::RightSet::METADATA);

        let raw = Box::into_raw(context) as *mut c_void;
        // SAFETY: `raw` is a uniquely-owned, freshly-boxed, properly aligned
        // `ProcessContext` handed to `finish` exactly once, mirroring the
        // starter's real usage.
        let status = unsafe { ken_host_invocation_v1_finish(raw, 0) };
        assert_eq!(status, 0, "finish must succeed");

        let encoded = std::fs::read(&observation_path).unwrap();
        let trace = crate::decode_linked_effect_trace(&encoded).unwrap();
        // Fixture-derived, not a frozen census: exactly one resource
        // (`owner`) was inserted above, so exactly one settlement event is
        // the only possible count here.
        assert_eq!(
            trace.effect_trace.len(),
            1,
            "exactly the one resource inserted above must be the settled event"
        );
        assert_eq!(trace.effect_trace[0].operation, HostOpV1::ResourceRelease);
        assert_eq!(
            trace.effect_trace[0].resource_bindings,
            vec![(crate::ResourceBindingRole::Target, identity)]
        );
        assert!(matches!(
            trace.effect_trace[0].outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_))
        ));

        std::fs::remove_dir_all(root).unwrap();
    }

    /// Real process host observation: the in-flight integrity terminal keeps
    /// the already completed resource-release prefix, rather than replacing
    /// it with an unclassified root trap or dropping the prior effect.
    #[cfg(target_os = "linux")]
    #[test]
    fn selected_call_integrity_finishes_the_live_host_observation_with_effect_prefix() {
        let root = std::env::temp_dir().join(format!(
            "ken-ticket-integrity-prefix-{}-{:?}", std::process::id(), std::thread::current().id(),
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"held").unwrap();
        let root_path = crate::RootPath::new(&root).unwrap();
        let parent = crate::open_root(&root_path).unwrap();
        let leaf = crate::PathComponent::new(b"held.bin").unwrap();
        let owner = crate::open_resource_at_v1(&parent, &leaf, crate::OpenRequest::Read).unwrap();
        let observation_path = root.join("observation.bin");
        let observation_file = std::fs::OpenOptions::new().create(true).truncate(true)
            .write(true).open(&observation_path).unwrap();
        let mut context = Box::new(ProcessContext {
            _posture: ProcessPostureV1(()),
            host: ProcessHost,
            revocation: {
                let mut revocation = RevocationDomain::default();
                let _root_revocation = revocation.mint_root();
                revocation
            },
            capabilities: CapabilityTableV1::default(),
            resources: crate::ResourceTableV1::default(),
            response_arena: ReplyArenaV1::default(),
            effect_trace: Vec::new(),
            observation: Some(observation_file),
            plan_hash: 33,
            capability: CapabilityTokenV1::from_erased_identity(0),
            region_end: None,
        });
        let (_, identity) = context.resources.insert_fs_handle_without_provenance_for_test(
            owner, crate::RightSet::METADATA,
        );
        let raw = Box::into_raw(context) as *mut c_void;
        let status = unsafe { ken_host_invocation_v1_finish_with_integrity(
            raw, crate::SelectedCallIntegrityFaultV1::WrongTarget,
        ) };
        assert_eq!(status, 0);
        let trace = crate::decode_linked_effect_trace(&std::fs::read(&observation_path).unwrap()).unwrap();
        assert_eq!(trace.terminal_value, crate::SELECTED_CALL_INTEGRITY_STATUS_V1);
        assert_eq!(trace.terminal_error, Some(crate::TerminalErrorV1::SelectedCallIntegrity(
            crate::SelectedCallIntegrityFaultV1::WrongTarget,
        )));
        assert_eq!(trace.effect_trace.len(), 1);
        assert_eq!(trace.effect_trace[0].operation, HostOpV1::ResourceRelease);
        assert_eq!(trace.effect_trace[0].resource_bindings,
            vec![(crate::ResourceBindingRole::Target, identity)]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn generated_effect_layout_matches_every_live_wire_record() {
        macro_rules! size_align {
            ($name:literal, $ty:ty) => {
                assert_eq!(
                    effect_fact(concat!("SIZE_", $name)),
                    std::mem::size_of::<$ty>() as u64
                );
                assert_eq!(
                    effect_fact(concat!("ALIGN_", $name)),
                    std::mem::align_of::<$ty>() as u64
                );
            };
        }
        size_align!("SliceV1", SliceV1);
        size_align!("CapabilityTokenV1", CapabilityTokenV1);
        size_align!("ResourceTokenV1", crate::ResourceTokenV1);
        size_align!("HostInitResultV1", HostInitResultV1);
        size_align!("ConsoleWriteRequestV1", ConsoleWriteRequestV1);
        size_align!("ConsoleReadRequestV1", ConsoleReadRequestV1);
        size_align!("ConsoleStreamRequestV1", ConsoleStreamRequestV1);
        size_align!("UnitRequestV1", UnitRequestV1);
        size_align!("FsReadFileRequestV1", FsReadFileRequestV1);
        size_align!("FsWriteFileRequestV1", FsWriteFileRequestV1);
        size_align!("FsAppendFileRequestV1", FsAppendFileRequestV1);
        size_align!("FsPathRequestV1", FsPathRequestV1);
        size_align!("FsCreateDirectoryRequestV1", FsCreateDirectoryRequestV1);
        size_align!("FsEnterDirectoryRequestV1", FsEnterDirectoryRequestV1);
        size_align!("FsRecursivePathRequestV1", FsRecursivePathRequestV1);
        size_align!("FsRenameRequestV1", FsRenameRequestV1);
        size_align!("FileTimeWireV1", FileTimeWireV1);
        size_align!("FsSetTimesRequestV1", FsSetTimesRequestV1);
        size_align!("FsChangeOwnerRequestV1", FsChangeOwnerRequestV1);
        size_align!("FsChangeModeRequestV1", FsChangeModeRequestV1);
        size_align!("FsOpenRequestV1", FsOpenRequestV1);
        size_align!("ResourceRequestV1", ResourceRequestV1);
        size_align!("FsPositionedRequestV1", FsPositionedRequestV1);
        size_align!("FsWriteAtRequestV1", FsWriteAtRequestV1);
        size_align!("FsSetLengthRequestV1", FsSetLengthRequestV1);
        size_align!("FsSyncRequestV1", FsSyncRequestV1);
        size_align!("ClockDeadlineRequestV1", ClockDeadlineRequestV1);
        size_align!("EntropyRequestV1", EntropyRequestV1);
        size_align!("BufferAllocateRequestV1", BufferAllocateRequestV1);
        size_align!("BufferFreezeRequestV1", BufferFreezeRequestV1);
        size_align!("MappingAllocateRequestV1", MappingAllocateRequestV1);
        size_align!("MappingReadViewRequestV1", MappingReadViewRequestV1);
        size_align!("MappingWriteViewRequestV1", MappingWriteViewRequestV1);
        size_align!("BufferThawRequestV1", BufferThawRequestV1);
        size_align!("MappingAcquireFileRequestV1", MappingAcquireFileRequestV1);
        size_align!("ResourceErrorReplyV1", ResourceErrorReplyV1);
        size_align!("HostReplyV1", HostReplyV1);
        size_align!("FileMetadataReplyV1", FileMetadataReplyV1);
        macro_rules! offset {
            ($record:literal, $ty:ty, $field:ident) => {
                assert_eq!(
                    effect_fact(concat!("OFFSET_", $record, "_", stringify!($field))),
                    std::mem::offset_of!($ty, $field) as u64
                );
            };
        }
        offset!("BufferThawRequestV1", BufferThawRequestV1, resource);
        offset!("BufferThawRequestV1", BufferThawRequestV1, start);
        offset!("BufferThawRequestV1", BufferThawRequestV1, bytes);
        offset!("SliceV1", SliceV1, data);
        offset!("SliceV1", SliceV1, len);
        offset!("HostInitResultV1", HostInitResultV1, context);
        offset!("HostInitResultV1", HostInitResultV1, capability);
        offset!("HostInitResultV1", HostInitResultV1, plan_hash);
        offset!("ConsoleWriteRequestV1", ConsoleWriteRequestV1, stream);
        offset!("ConsoleWriteRequestV1", ConsoleWriteRequestV1, bytes);
        offset!("ConsoleReadRequestV1", ConsoleReadRequestV1, stream);
        offset!("ConsoleReadRequestV1", ConsoleReadRequestV1, limit);
        offset!("ConsoleStreamRequestV1", ConsoleStreamRequestV1, stream);
        offset!("UnitRequestV1", UnitRequestV1, reserved);
        offset!("ClockDeadlineRequestV1", ClockDeadlineRequestV1, deadline);
        offset!("EntropyRequestV1", EntropyRequestV1, count);
        offset!("FsReadFileRequestV1", FsReadFileRequestV1, capability);
        offset!("FsReadFileRequestV1", FsReadFileRequestV1, path);
        offset!("FsWriteFileRequestV1", FsWriteFileRequestV1, capability);
        offset!("FsWriteFileRequestV1", FsWriteFileRequestV1, path);
        offset!("FsWriteFileRequestV1", FsWriteFileRequestV1, create_policy);
        offset!("FsWriteFileRequestV1", FsWriteFileRequestV1, bytes);
        offset!("FsAppendFileRequestV1", FsAppendFileRequestV1, capability);
        offset!("FsAppendFileRequestV1", FsAppendFileRequestV1, path);
        offset!("FsAppendFileRequestV1", FsAppendFileRequestV1, bytes);
        offset!("FsPathRequestV1", FsPathRequestV1, capability);
        offset!("FsPathRequestV1", FsPathRequestV1, path);
        offset!(
            "FsCreateDirectoryRequestV1",
            FsCreateDirectoryRequestV1,
            capability
        );
        offset!("FsCreateDirectoryRequestV1", FsCreateDirectoryRequestV1, path);
        offset!(
            "FsCreateDirectoryRequestV1",
            FsCreateDirectoryRequestV1,
            private
        );
        offset!(
            "FsRecursivePathRequestV1",
            FsRecursivePathRequestV1,
            capability
        );
        offset!(
            "FsRecursivePathRequestV1",
            FsRecursivePathRequestV1,
            recursive
        );
        offset!("FsRecursivePathRequestV1", FsRecursivePathRequestV1, path);
        offset!("FsRenameRequestV1", FsRenameRequestV1, capability);
        offset!("FsRenameRequestV1", FsRenameRequestV1, source);
        offset!("FsRenameRequestV1", FsRenameRequestV1, destination);
        offset!("FileTimeWireV1", FileTimeWireV1, kind);
        offset!("FileTimeWireV1", FileTimeWireV1, negative);
        offset!("FileTimeWireV1", FileTimeWireV1, low);
        offset!("FileTimeWireV1", FileTimeWireV1, high);
        offset!("FsSetTimesRequestV1", FsSetTimesRequestV1, capability);
        offset!("FsSetTimesRequestV1", FsSetTimesRequestV1, path);
        offset!("FsSetTimesRequestV1", FsSetTimesRequestV1, accessed);
        offset!("FsSetTimesRequestV1", FsSetTimesRequestV1, modified);
        offset!("FsSetTimesRequestV1", FsSetTimesRequestV1, entry);
        offset!("FsEnterDirectoryRequestV1", FsEnterDirectoryRequestV1, capability);
        offset!("FsEnterDirectoryRequestV1", FsEnterDirectoryRequestV1, path);
        offset!("FsEnterDirectoryRequestV1", FsEnterDirectoryRequestV1, entry);
        offset!("FsChangeOwnerRequestV1", FsChangeOwnerRequestV1, capability);
        offset!("FsChangeOwnerRequestV1", FsChangeOwnerRequestV1, path);
        offset!("FsChangeOwnerRequestV1", FsChangeOwnerRequestV1, owner);
        offset!("FsChangeOwnerRequestV1", FsChangeOwnerRequestV1, owner_kind);
        offset!("FsChangeOwnerRequestV1", FsChangeOwnerRequestV1, group);
        offset!("FsChangeOwnerRequestV1", FsChangeOwnerRequestV1, group_kind);
        offset!("FsChangeOwnerRequestV1", FsChangeOwnerRequestV1, entry);
        offset!("FsChangeModeRequestV1", FsChangeModeRequestV1, capability);
        offset!("FsChangeModeRequestV1", FsChangeModeRequestV1, path);
        offset!("FsChangeModeRequestV1", FsChangeModeRequestV1, mode);
        offset!("FsChangeModeRequestV1", FsChangeModeRequestV1, entry);
        offset!("FsOpenRequestV1", FsOpenRequestV1, capability);
        offset!("FsOpenRequestV1", FsOpenRequestV1, path);
        offset!("FsOpenRequestV1", FsOpenRequestV1, mode);
        offset!("ResourceRequestV1", ResourceRequestV1, resource);
        offset!("FsSetLengthRequestV1", FsSetLengthRequestV1, resource);
        offset!("FsSetLengthRequestV1", FsSetLengthRequestV1, length);
        offset!("FsSyncRequestV1", FsSyncRequestV1, resource);
        offset!("FsSyncRequestV1", FsSyncRequestV1, mode);
        offset!("MappingAllocateRequestV1", MappingAllocateRequestV1, length);
        offset!(
            "MappingAllocateRequestV1",
            MappingAllocateRequestV1,
            protection
        );
        offset!(
            "MappingReadViewRequestV1",
            MappingReadViewRequestV1,
            resource
        );
        offset!("MappingReadViewRequestV1", MappingReadViewRequestV1, start);
        offset!("MappingReadViewRequestV1", MappingReadViewRequestV1, length);
        offset!(
            "MappingReadViewRequestV1",
            MappingReadViewRequestV1,
            span_origin
        );
        offset!(
            "MappingWriteViewRequestV1",
            MappingWriteViewRequestV1,
            resource
        );
        offset!(
            "MappingWriteViewRequestV1",
            MappingWriteViewRequestV1,
            start
        );
        offset!(
            "MappingWriteViewRequestV1",
            MappingWriteViewRequestV1,
            bytes
        );
        offset!(
            "MappingWriteViewRequestV1",
            MappingWriteViewRequestV1,
            span_origin
        );
        offset!(
            "MappingAcquireFileRequestV1",
            MappingAcquireFileRequestV1,
            resource
        );
        offset!(
            "MappingAcquireFileRequestV1",
            MappingAcquireFileRequestV1,
            length
        );
        offset!(
            "MappingAcquireFileRequestV1",
            MappingAcquireFileRequestV1,
            protection
        );
        offset!("ResourceErrorReplyV1", ResourceErrorReplyV1, schema_version);
        offset!("ResourceErrorReplyV1", ResourceErrorReplyV1, resource_kind);
        offset!("ResourceErrorReplyV1", ResourceErrorReplyV1, identity);
        offset!("ResourceErrorReplyV1", ResourceErrorReplyV1, io);
        offset!("ResourceErrorReplyV1", ResourceErrorReplyV1, required);
        offset!("ResourceErrorReplyV1", ResourceErrorReplyV1, held);
        offset!("ResourceErrorReplyV1", ResourceErrorReplyV1, expected_kind);
        offset!("ResourceErrorReplyV1", ResourceErrorReplyV1, actual_kind);
        offset!("HostReplyV1", HostReplyV1, tag);
        offset!("HostReplyV1", HostReplyV1, detail);
        offset!("HostReplyV1", HostReplyV1, bytes);
        offset!("HostReplyV1", HostReplyV1, resource_error);
        offset!("HostReplyV1", HostReplyV1, metadata);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, present);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, size);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, kind);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, mode);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, links);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, device_major);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, device_minor);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, inode);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, modified);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, changed);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, accessed);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, born);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, owner);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, group);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, blocks);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, block_size);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, special_major);
        offset!("FileMetadataReplyV1", FileMetadataReplyV1, special_minor);
        // **`ABI-R3` `D3`** -- this was a length assertion over the generated
        // catalog against the literal 25, not reproduced here because `AC-3`'s
        // control greps for that spelling. The loop below
        // already covers inventory -> catalog; the count was standing in for
        // the other direction, "the catalog has no row the inventory does not
        // account for". State that relation directly instead: it stays
        // meaningful when the catalog grows, and unlike a count it cannot be
        // satisfied by a compensating duplicate.
        for row in crate::HOST_EFFECT_ABI_V1_CATALOG {
            assert!(
                HostOpV1::ALL
                    .iter()
                    .any(|operation| *operation as u16 == row.1),
                "generated catalog row {:#06x} has no operation in the derived inventory",
                row.1
            );
        }
        for operation in HostOpV1::ALL {
            let row = crate::HOST_EFFECT_ABI_V1_CATALOG
                .iter()
                .find(|row| row.1 == operation as u16)
                .expect("every HostOpV1 has one generated catalog row");
            assert_eq!(
                row.2 == "native",
                operation.availability() == crate::HostOpAvailabilityV1::NativeTested
            );
        }
        for (name, kind) in [
            ("file_time.unchanged", FILE_TIME_UNCHANGED),
            ("file_time.now", FILE_TIME_NOW),
            ("file_time.at", FILE_TIME_AT),
            ("file_time.out_of_range", FILE_TIME_OUT_OF_RANGE),
        ] {
            assert_eq!(effect_binding("tag", name), kind, "{name}");
        }
        assert_eq!(effect_binding("tag", "reply.unit"), REPLY_UNIT);
        assert_eq!(effect_binding("tag", "reply.bool"), REPLY_BOOL);
        assert_eq!(effect_binding("tag", "reply.bytes"), REPLY_BYTES);
        assert_eq!(effect_binding("tag", "reply.error"), REPLY_ERROR);
        assert_eq!(effect_binding("tag", "reply.resource"), REPLY_RESOURCE);
        assert_eq!(effect_binding("tag", "reply.metadata"), REPLY_METADATA);
        assert_eq!(effect_binding("tag", "reply.event_count"), REPLY_EVENT_COUNT);
        assert_eq!(effect_binding("tag", "reply.system_names"), REPLY_SYSTEM_NAMES);
        assert_eq!(effect_binding("tag", "reply.system_processors"), REPLY_SYSTEM_PROCESSORS);
        assert_eq!(effect_binding("tag", "reply.process_identity"), REPLY_PROCESS_IDENTITY);
        assert_eq!(effect_binding("tag", "reply.user_account"), REPLY_USER_ACCOUNT);
        assert_eq!(effect_binding("tag", "reply.group_account"), REPLY_GROUP_ACCOUNT);
        assert_eq!(effect_binding("tag", "reply.user_groups"), REPLY_USER_GROUPS);
        assert_eq!(effect_binding("tag", "reply.niceness"), REPLY_NICENESS);
        assert_eq!(
            effect_binding("tag", "metadata_present.mode"),
            METADATA_PRESENT_MODE
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.links"),
            METADATA_PRESENT_LINKS
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.inode"),
            METADATA_PRESENT_INODE
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.modified"),
            METADATA_PRESENT_MODIFIED
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.changed"),
            METADATA_PRESENT_CHANGED
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.accessed"),
            METADATA_PRESENT_ACCESSED
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.born"),
            METADATA_PRESENT_BORN
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.owner"),
            METADATA_PRESENT_OWNER
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.group"),
            METADATA_PRESENT_GROUP
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.blocks"),
            METADATA_PRESENT_BLOCKS
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.special_major"),
            METADATA_PRESENT_SPECIAL_MAJOR
        );
        assert_eq!(
            effect_binding("tag", "metadata_present.special_minor"),
            METADATA_PRESENT_SPECIAL_MINOR
        );
        assert_eq!(
            effect_binding("tag", "reply.resource_error"),
            REPLY_RESOURCE_ERROR
        );
        assert_eq!(effect_binding("error", "resource.Closed"), 0);
        assert_eq!(effect_binding("error", "resource.MalformedResource"), 1);
        assert_eq!(effect_binding("error", "resource.RightNotHeld"), 2);
        assert_eq!(effect_binding("error", "resource.ReleaseFailed"), 3);
        assert_eq!(effect_binding("error", "resource.ResourceKindMismatch"), 4);
        assert_eq!(effect_binding("error", "resource.BufferLimit"), 5);
        assert_eq!(effect_binding("error", "resource.InvalidOffset"), 6);
        assert_eq!(effect_binding("error", "resource.InvalidBounds"), 7);
        assert_eq!(effect_binding("error", "resource.NoProgress"), 8);
        assert_eq!(effect_binding("error", "resource.AllocationFailed"), 9);
        assert_eq!(effect_binding("error", "resource.MappingLimit"), 10);
        assert_eq!(effect_binding("tag", "resource_kind.FsHandle"), 0);
        assert_eq!(effect_binding("tag", "resource_kind.Buffer"), 1);
        assert_eq!(effect_binding("tag", "resource_kind.Mapping"), 2);
        assert_eq!(effect_binding("tag", "mapping_protection.read_only"), 0);
        assert_eq!(effect_binding("tag", "mapping_protection.writable"), 1);
        assert_eq!(effect_binding("lifetime", "resource_error_reply_schema"), 1);
        assert_eq!(
            effect_binding("limit", "buffer.per_buffer_max_capacity"),
            crate::DEFAULT_BUFFER_LIMITS_V1.per_buffer_max_capacity
        );
        assert_eq!(
            effect_binding("limit", "buffer.invocation_max_live_capacity"),
            crate::DEFAULT_BUFFER_LIMITS_V1.invocation_max_live_capacity
        );
        assert_eq!(
            effect_binding("limit", "mapping.per_mapping_max_capacity"),
            crate::DEFAULT_BUFFER_LIMITS_V1.per_mapping_max_capacity
        );
        assert_eq!(effect_binding("error", "io.BrokenPipe"), 3);
        assert_eq!(effect_binding("error", "io.Revoked"), 11);
        assert_eq!(effect_binding("error", "io.Other"), 12);
    }

    /// Promise class: normative compatibility vector. The independently C-
    /// probed ProcessSignalRequestV1 agrees with Rust's two-u64 target/signal
    /// layout and the ABI's mandated field order.
    #[test]
    fn px10_process_signal_request_layout_matches_c_probe() {
        for (name, measured) in [
            ("SIZE_ProcessSignalRequestV1", std::mem::size_of::<ProcessSignalRequestV1>()),
            ("ALIGN_ProcessSignalRequestV1", std::mem::align_of::<ProcessSignalRequestV1>()),
            ("OFFSET_ProcessSignalRequestV1_child", std::mem::offset_of!(ProcessSignalRequestV1, child)),
            ("OFFSET_ProcessSignalRequestV1_signal", std::mem::offset_of!(ProcessSignalRequestV1, signal)),
        ] {
            assert_eq!(effect_fact(name), measured as u64, "raw ABI fact {name}");
        }
        assert_eq!(effect_fact("OFFSET_ProcessSignalRequestV1_child"), 0);
        assert_eq!(effect_fact("OFFSET_ProcessSignalRequestV1_signal"), 8);
    }

    /// Promise class: normative compatibility vector. MEASURED: the C-probed
    /// D3 request records have exact sizes, alignments, and field offsets for
    /// length/protection, target/start/length/origin, and target/start/bytes/
    /// origin. CLAIMED: the raw Mapping ABI mirrors the ruled canonical schemas
    /// without exposing an address or reordering the exact-origin token. THE
    /// GAP: the independent Rust-vs-C assertions above reject target-header
    /// disagreement; these literals pin the contract rather than another copy.
    #[test]
    fn abi_s6_d3_mapping_raw_request_layout_is_exact() {
        for (name, value) in [
            ("SIZE_MappingAllocateRequestV1", 16),
            ("ALIGN_MappingAllocateRequestV1", 8),
            ("OFFSET_MappingAllocateRequestV1_length", 0),
            ("OFFSET_MappingAllocateRequestV1_protection", 8),
            ("SIZE_MappingReadViewRequestV1", 32),
            ("ALIGN_MappingReadViewRequestV1", 8),
            ("OFFSET_MappingReadViewRequestV1_resource", 0),
            ("OFFSET_MappingReadViewRequestV1_start", 8),
            ("OFFSET_MappingReadViewRequestV1_length", 16),
            ("OFFSET_MappingReadViewRequestV1_span_origin", 24),
            ("SIZE_MappingWriteViewRequestV1", 40),
            ("ALIGN_MappingWriteViewRequestV1", 8),
            ("OFFSET_MappingWriteViewRequestV1_resource", 0),
            ("OFFSET_MappingWriteViewRequestV1_start", 8),
            ("OFFSET_MappingWriteViewRequestV1_bytes", 16),
            ("OFFSET_MappingWriteViewRequestV1_span_origin", 32),
        ] {
            assert_eq!(effect_fact(name), value, "raw ABI fact {name}");
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: the independent
    /// C observer fixes the D4 source-token/length/protection record at one
    /// append-only layout. CLAIMED: file-backed acquisition carries only an
    /// opaque source token and bounded scalar request, never an address. THE GAP:
    /// canonical traces keep the source token in resource bindings and are
    /// independently pinned by the semantic dispatcher and trace codec.
    #[test]
    fn abi_s6_d4_file_acquire_raw_request_layout_is_exact() {
        for (name, value) in [
            ("SIZE_MappingAcquireFileRequestV1", 24),
            ("ALIGN_MappingAcquireFileRequestV1", 8),
            ("OFFSET_MappingAcquireFileRequestV1_resource", 0),
            ("OFFSET_MappingAcquireFileRequestV1_length", 8),
            ("OFFSET_MappingAcquireFileRequestV1_protection", 16),
        ] {
            assert_eq!(effect_fact(name), value, "raw ABI fact {name}");
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: the generated
    /// manifest stays on schema V1 and contains one revoked binding, the
    /// existing `io.Revoked = 11` row. CLAIMED: PX9 performs an in-place V1
    /// identity fold rather than retaining a resource-local wire identity or
    /// silently changing the schema version. THE GAP: the manifest hash, not
    /// this inventory assertion, rejects a mixed producer and consumer.
    #[test]
    fn px9_revoked_fold_is_in_place_v1_with_one_manifest_identity() {
        assert_eq!(crate::HOST_EFFECT_ABI_V1_SCHEMA_VERSION, 1);
        assert_eq!(crate::HOST_EFFECT_ABI_V1.schema_version, 1);
        let revoked = crate::HOST_EFFECT_ABI_V1_BINDINGS
            .iter()
            .filter(|(_, name, _)| name.ends_with("Revoked"))
            .copied()
            .collect::<Vec<_>>();
        assert_eq!(revoked, vec![("error", "io.Revoked", 11)]);
    }

    /// No product program reaches this refusal today: emission or the Process
    /// gate refuses first. This pins the census-route status below reserved
    /// root statuses and away from planned trap tokens. The inverse formula
    /// alone cannot exclude a collision with a reserved status.
    #[test]
    fn unavailable_operation_status_is_its_own_band() {
        let base = crate::OPERATION_UNAVAILABLE_STATUS_BASE_V1;
        // Check collisions first, across the full operation inventory: a bad
        // base may also produce unrelated positive statuses early in ALL.
        for operation in HostOpV1::ALL {
            let status = crate::operation_unavailable_status_v1(operation);
            for reserved in [
                -1,
                -2,
                -3,
                -4,
                crate::DIVISION_BY_ZERO_STATUS_V1,
                crate::CAPACITY_EXHAUSTED_STATUS_V1,
                crate::SELECTED_CALL_INTEGRITY_STATUS_V1,
            ] {
                assert_ne!(status, reserved, "{operation:?} collides with {reserved}");
            }
        }
        for operation in HostOpV1::ALL {
            let status = crate::operation_unavailable_status_v1(operation);
            assert!(
                status < -8,
                "{operation:?} status {status} overlaps reserved root statuses"
            );
            assert_ne!(
                operation as u16 & 0xff,
                0xff,
                "{operation:?} would read as a planned trap token"
            );
            assert!(
                (-(base + 0xffff)..=-base).contains(&status),
                "{operation:?}"
            );
            assert_eq!(-status - base, i64::from(operation as u16));
        }
    }

    #[test]
    fn every_deferred_operation_has_its_own_named_native_boundary_rejection() {
        for operation in HostOpV1::ALL {
            let status = require_native_operation_v1(operation);
            assert_eq!(
                status.is_ok(),
                operation.availability() == crate::HostOpAvailabilityV1::NativeTested
            );
            if let Err(crate::TerminalErrorV1::OperationUnavailable(rejected)) = status {
                assert_eq!(rejected, operation);
            }
        }
    }

    /// Promise class: normative compatibility vector for ABI-A3's provisional
    /// DirectoryEntries payload, plus a durable fail-closed decoder invariant.
    ///
    /// MEASURED: names and closed node kinds occupy one invocation-arena-backed
    /// REPLY_BYTES leaf whose exact payload is count + framed entries.
    /// CLAIMED: the native consumer can recover the complete canonical vector
    /// without borrowing an arena pointer past the invocation.
    /// THE GAP: this does not prove the generated decoder constructs Ken's List;
    /// Runtime's real-artifact test consumes that list separately.
    #[cfg(target_os = "linux")]
    #[test]
    fn directory_entries_reply_is_arena_backed_exact_and_fail_closed() {
        let directory = std::env::temp_dir().join(format!(
            "ken-directory-entries-reply-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = context(&directory);
        let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
        let entries = vec![
            crate::DirEntryV1 {
                name: b"a".to_vec(),
                kind: crate::FsNodeKindV1::File,
            },
            crate::DirEntryV1 {
                name: vec![0xff, b'z'],
                kind: crate::FsNodeKindV1::Other,
            },
        ];
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: usize::MAX,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        set_reply(
            &mut reply,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEntries(entries.clone())),
            context,
        );
        assert_eq!(reply.tag, REPLY_BYTES);
        assert_eq!(reply.detail, crate::DIRECTORY_BATCH_ENTRIES_V1);
        assert_eq!(reply.effective_request, 0);
        assert!(!reply.bytes.data.is_null());
        let encoded = unsafe { std::slice::from_raw_parts(reply.bytes.data, reply.bytes.len) };
        assert_eq!(
            encoded,
            &[
                2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, b'a', 0, 2, 0, 0, 0, 0, 0, 0, 0,
                0xff, b'z', 3,
            ]
        );
        assert_eq!(decode_directory_entries_reply_v1(encoded), Some(entries));
        assert_eq!(context.response_arena.count(), 1);

        let mut trailing = encoded.to_vec();
        trailing.push(0);
        assert_eq!(decode_directory_entries_reply_v1(&trailing), None);
        let mut invalid_kind = encoded.to_vec();
        *invalid_kind.last_mut().unwrap() = (0..=u8::MAX)
            .find(|tag| crate::FsNodeKindV1::from_tag(*tag).is_none())
            .expect("some tag names no kind");
        assert_eq!(decode_directory_entries_reply_v1(&invalid_kind), None);
        let mut impossible_count = encoded.to_vec();
        impossible_count[0] = 3;
        assert_eq!(decode_directory_entries_reply_v1(&impossible_count), None);
        for end in 0..encoded.len() {
            assert_eq!(
                decode_directory_entries_reply_v1(&encoded[..end]),
                None,
                "truncation at byte {end} must fail closed"
            );
        }

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
    ///
    /// MEASURED: the native lane's open for metadata of a file that is replaced
    /// by a link to another file after the walk, and of one that is not, under
    /// each policy. CLAIMED: an open that follows never describes a link: one
    /// that the walk did not see is refused. An open that does not follow holds
    /// the link itself, as it does for any other link. THE GAP: the test makes
    /// the change, at the moment another process could. `ken-interp` has the
    /// same row for the interpreter's open.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_link_put_in_place_after_the_walk_is_not_described() {
        let refused = FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied);
        for (policy, replaced, expected) in [
            (
                SymlinkPolicy::FollowWithinScope,
                false,
                Ok(crate::FsNodeKindV1::File),
            ),
            (SymlinkPolicy::FollowWithinScope, true, Err(refused)),
            (
                SymlinkPolicy::NoFollow,
                true,
                Ok(crate::FsNodeKindV1::Symlink),
            ),
        ] {
            let directory =
                std::env::temp_dir().join(format!("ken-link-after-walk-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&directory);
            std::fs::create_dir(&directory).unwrap();
            let entry = directory.join("entry");
            std::fs::write(&entry, b"file").unwrap();
            std::fs::write(directory.join("other"), b"other").unwrap();
            let root = crate::RootPath::new(directory.to_str().unwrap()).unwrap();
            let root = crate::open_root(&root).unwrap();
            let identity = crate::metadata(&root).unwrap().identity;
            let scope = crate::FsScope::root(
                crate::RightSet::METADATA,
                FsHandle::Posix(root),
                crate::FsIdentity::Posix {
                    device: identity.device,
                    inode: identity.inode,
                },
                policy,
            );
            let capability = Cap::mint_scoped(AUTH_FULL_ACCESS, "FS", scope);
            let grant = CapabilityGrantV1::mint_root(
                crate::program_caps_fs_trace_identity_v1(),
                capability,
                &mut crate::RevocationDomain::default(),
            );
            let initialized = context(&directory);
            let host = unsafe { &mut (*initialized.context.cast::<ProcessContext>()).host };
            let change = move || {
                if replaced {
                    std::fs::remove_file(&entry).unwrap();
                    std::os::unix::fs::symlink("other", &entry).unwrap();
                }
            };
            let found = with_change_after_walk_v1(change, || {
                host.fs_open_resource(&grant, b"entry", crate::FsOpenModeV1::Metadata)
            })
            .map(|held| crate::resource_metadata_v1(&held).unwrap().kind);
            unsafe { ken_host_invocation_v1_destroy(initialized.context) };
            std::fs::remove_dir_all(&directory).unwrap();
            assert_eq!(found, expected, "{policy:?}, replaced: {replaced}");
        }
    }

    /// Durable invariant (I-5, ADR 0017): `FsOpenDirectory` uses the scoped
    /// path policy. One grant opens a nested directory by its direct path,
    /// but not through a symlink to the same directory. This exercises the
    /// real process host, not the Ken wrapper or concurrent path replacement.
    #[cfg(target_os = "linux")]
    #[test]
    fn directory_open_honors_the_no_follow_scope_policy() {
        use crate::{CapabilityDeniedV1, FileErrorIdentityV1, ResourceInputsV1, SemanticErrorV1};

        let root = std::env::temp_dir().join(format!(
            "ken-abi-s2-directory-open-policy-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("inside/child")).unwrap();
        std::os::unix::fs::symlink("inside", root.join("alias")).unwrap();
        let initialized = context(&root);
        let (direct, via_link, settlement) = {
            let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
            let mut open = |path: &[u8]| {
                dispatch_host_op_v1(
                    &mut context.host,
                    &context.capabilities,
                    &context.revocation,
                    &mut context.resources,
                    HostOpV1::FsOpenDirectory,
                    Some(context.capability),
                    ResourceInputsV1::None,
                    &CanonicalRequestV1::FsOpenDirectory {
                        path: path.to_vec(),
                    },
                )
                .expect("directory acquisition returns a typed reply")
            };
            let direct = open(b"inside/child");
            let via_link = open(b"alias/child");
            let settlement = direct.resource_token.map(|token| {
                dispatch_host_op_v1(
                    &mut context.host,
                    &context.capabilities,
                    &context.revocation,
                    &mut context.resources,
                    HostOpV1::ResourceRelease,
                    None,
                    ResourceInputsV1::Target(token),
                    &CanonicalRequestV1::ResourceRelease,
                )
                .expect("release returns a typed reply")
                .outcome
            });
            (direct, via_link, settlement)
        };
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(root).unwrap();

        assert!(
            matches!(
                direct.outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
                    resource_kind: crate::ResourceKindV1::FsHandle,
                    ..
                })
            ),
            "in-root directory acquisition: {:?}",
            direct.outcome
        );
        assert!(matches!(
            settlement,
            Some(CanonicalOutcomeV1::Success(
                CanonicalReplyV1::ResourceSettlement(_)
            ))
        ));
        assert_eq!(
            via_link.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                operation: HostOpV1::FsOpenDirectory,
                relative_path: b"alias/child".to_vec(),
                cause: FileErrorCauseV1::Capability(CapabilityDeniedV1::SymlinkDenied),
            }))
        );
        assert_eq!(via_link.resource_token, None);
    }

    /// Promise class: normative compatibility vector (ADR 0018). MEASURED:
    /// raw requests dispatch through the ABI to distinct typed trace events;
    /// both valid Bool values in the old create record and a malformed
    /// remove flag refuse before dispatch. CLAIMED: create no longer accepts
    /// the recursive wire record.
    /// THE GAP: this measures the raw decoder, not native argument emission.
    #[cfg(target_os = "linux")]
    #[test]
    fn directory_batch_and_path_operations_have_exact_raw_replies() {
        let directory =
            std::env::temp_dir().join(format!("ken-abi-a3-raw-directory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(directory.join("listing/subdir")).unwrap();
        std::fs::write(directory.join("listing/file.bin"), b"payload").unwrap();
        std::os::unix::fs::symlink("file.bin", directory.join("listing/link")).unwrap();
        std::fs::write(directory.join("remove.bin"), b"remove").unwrap();
        std::fs::create_dir(directory.join("empty-dir")).unwrap();
        let initialized = observed_context(&directory);

        let reply = || HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: usize::MAX,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let path = b"listing";
        let request = FsPathRequestV1 {
            capability: initialized.capability,
            path: SliceV1 {
                data: path.as_ptr(),
                len: path.len(),
            },
        };
        let mut opened = reply();
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context,
                u64::from(HostOpV1::FsOpenDirectory as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<FsPathRequestV1>(),
                std::ptr::from_mut(&mut opened).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(opened.tag, REPLY_RESOURCE);
        let batch = ResourceRequestV1 { resource: opened.detail };
        let dispatch_resource = |op: HostOpV1| {
            let mut output = reply();
            let status = unsafe {
                ken_host_dispatch_v1(
                    initialized.context, u64::from(op as u16),
                    std::ptr::from_ref(&batch).cast(), std::mem::size_of::<ResourceRequestV1>(),
                    std::ptr::from_mut(&mut output).cast(),
                )
            };
            assert_eq!(status, 0);
            output
        };
        let listing_reply = dispatch_resource(HostOpV1::FsReadDirectoryBatch);
        assert_eq!(listing_reply.tag, REPLY_BYTES);
        assert_eq!(listing_reply.detail, crate::DIRECTORY_BATCH_ENTRIES_V1);
        assert!(!listing_reply.bytes.data.is_null());
        let encoded = unsafe {
            std::slice::from_raw_parts(listing_reply.bytes.data, listing_reply.bytes.len)
        };
        let mut entries = decode_directory_entries_reply_v1(encoded)
            .expect("raw DirectoryEntries payload decodes exactly");
        entries.sort_by(|left, right| left.name.cmp(&right.name));
        assert_eq!(
            entries,
            vec![
                crate::DirEntryV1 {
                    name: b"file.bin".to_vec(),
                    kind: crate::FsNodeKindV1::File,
                },
                crate::DirEntryV1 {
                    name: b"link".to_vec(),
                    kind: crate::FsNodeKindV1::Symlink,
                },
                crate::DirEntryV1 {
                    name: b"subdir".to_vec(),
                    kind: crate::FsNodeKindV1::Directory,
                },
            ]
        );

        let end = dispatch_resource(HostOpV1::FsReadDirectoryBatch);
        assert_eq!((end.tag, end.detail), (REPLY_BYTES, crate::DIRECTORY_BATCH_END_V1));
        assert!(end.bytes.data.is_null());
        assert_eq!(end.bytes.len, 0);
        assert_eq!(dispatch_resource(HostOpV1::ResourceRelease).tag, REPLY_UNIT);

        let create_path = b"created";
        let create = FsCreateDirectoryRequestV1 {
            capability: initialized.capability,
            path: SliceV1 {
                data: create_path.as_ptr(),
                len: create_path.len(),
            },
            private: 0,
        };
        let mut create_reply = reply();
        assert_eq!(
            unsafe {
                ken_host_dispatch_v1(
                    initialized.context,
                    0x0306,
                    std::ptr::from_ref(&create).cast(),
                    std::mem::size_of::<FsCreateDirectoryRequestV1>(),
                    std::ptr::from_mut(&mut create_reply).cast(),
                )
            },
            0
        );
        assert_eq!(create_reply.tag, REPLY_UNIT);
        assert!(directory.join("created").is_dir());

        let remove_path = b"remove.bin";
        let remove_file = FsPathRequestV1 {
            capability: initialized.capability,
            path: SliceV1 {
                data: remove_path.as_ptr(),
                len: remove_path.len(),
            },
        };
        let mut remove_file_reply = reply();
        assert_eq!(
            unsafe {
                ken_host_dispatch_v1(
                    initialized.context,
                    u64::from(HostOpV1::FsRemoveFile as u16),
                    std::ptr::from_ref(&remove_file).cast(),
                    std::mem::size_of::<FsPathRequestV1>(),
                    std::ptr::from_mut(&mut remove_file_reply).cast(),
                )
            },
            0
        );
        assert_eq!(remove_file_reply.tag, REPLY_UNIT);
        assert!(!directory.join("remove.bin").exists());

        let remove_directory_path = b"empty-dir";
        let remove_directory = FsRecursivePathRequestV1 {
            capability: initialized.capability,
            recursive: 0,
            path: SliceV1 {
                data: remove_directory_path.as_ptr(),
                len: remove_directory_path.len(),
            },
        };
        let mut remove_directory_reply = reply();
        assert_eq!(
            unsafe {
                ken_host_dispatch_v1(
                    initialized.context,
                    0x0308,
                    std::ptr::from_ref(&remove_directory).cast(),
                    std::mem::size_of::<FsRecursivePathRequestV1>(),
                    std::ptr::from_mut(&mut remove_directory_reply).cast(),
                )
            },
            0
        );
        assert_eq!(remove_directory_reply.tag, REPLY_UNIT);
        assert!(!directory.join("empty-dir").exists());

        let old_create_path = b"legacy-create";
        let path = || SliceV1 {
            data: old_create_path.as_ptr(),
            len: old_create_path.len(),
        };
        let capability = initialized.capability;
        let dispatch_refused = |op: u64, request: *const c_void, size: usize| {
            let mut invalid_reply = reply();
            let status = unsafe {
                ken_host_dispatch_v1(
                    initialized.context,
                    op,
                    request,
                    size,
                    std::ptr::from_mut(&mut invalid_reply).cast(),
                )
            };
            assert_eq!(status, -1, "wire request for {op:#06x} must refuse");
        };
        // The record without a flag, and the recursive one, which has the size of the new
        // one and the length of its path in the place of the flag.
        let plain = FsPathRequestV1 {
            capability,
            path: path(),
        };
        dispatch_refused(
            0x0306,
            std::ptr::from_ref(&plain).cast(),
            std::mem::size_of::<FsPathRequestV1>(),
        );
        for (op, recursive) in [(0x0306, 0), (0x0306, 1), (0x0308, 2)] {
            let request = FsRecursivePathRequestV1 {
                capability,
                recursive,
                path: path(),
            };
            dispatch_refused(
                op,
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<FsRecursivePathRequestV1>(),
            );
        }
        let third_value = FsCreateDirectoryRequestV1 {
            capability,
            path: path(),
            private: 2,
        };
        dispatch_refused(
            0x0306,
            std::ptr::from_ref(&third_value).cast(),
            std::mem::size_of::<FsCreateDirectoryRequestV1>(),
        );
        assert!(!directory.join("legacy-create").exists());

        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        assert_eq!(
            context
                .effect_trace
                .iter()
                .map(|event| event.operation)
                .collect::<Vec<_>>(),
            vec![
                HostOpV1::FsOpenDirectory,
                HostOpV1::FsReadDirectoryBatch,
                HostOpV1::FsReadDirectoryBatch,
                HostOpV1::ResourceRelease,
                HostOpV1::FsCreateDirectory,
                HostOpV1::FsRemoveFile,
                HostOpV1::FsRemoveDirectory,
            ]
        );
        assert_eq!(
            context.effect_trace[4].request,
            CanonicalRequestV1::FsCreateDirectory {
                path: create_path.to_vec(),
                private: false,
            }
        );
        assert_eq!(
            context.effect_trace[5].request,
            CanonicalRequestV1::FsRemoveFile {
                path: remove_path.to_vec(),
            }
        );
        assert_eq!(
            context.effect_trace[6].request,
            CanonicalRequestV1::FsRemoveDirectory {
                recursive: false,
                path: remove_directory_path.to_vec(),
            }
        );

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: normative compatibility vector. MEASURED: each kind
    /// and the CapabilityDenied cause use their catalog-assigned numeric tags
    /// in the encoder and decoder; the first unassigned tag and u64::MAX
    /// refuse. CLAIMED: the resource-error reply is canonically encoded and
    /// fail-closed as kinds grow. THE GAP: the two negative probes do not
    /// enumerate every unassigned tag; the linked reply projection is pinned
    /// separately below.
    #[test]
    fn resource_error_reply_decoder_is_canonical_and_fail_closed() {
        assert_eq!(
            io_error_from_tag(11),
            Some(crate::IoErrorIdentityV1::Revoked)
        );
        let zero = ResourceErrorReplyV1::default();
        assert_eq!(
            decode_resource_error_reply(0, zero),
            Some(crate::ResourceErrorV1::Closed)
        );
        assert_eq!(
            decode_resource_error_reply(1, zero),
            Some(crate::ResourceErrorV1::MalformedResource)
        );
        let rights = ResourceErrorReplyV1 {
            schema_version: 1,
            required: 4,
            held: 1,
            ..zero
        };
        assert_eq!(
            decode_resource_error_reply(2, rights),
            Some(crate::ResourceErrorV1::RightNotHeld {
                required: 4,
                held: 1,
            })
        );
        // A set of rights has more than eight bits.
        for (required, held) in [(256, 1), (1, 256), (u16::MAX, u16::MAX)] {
            assert_eq!(
                decode_resource_error_reply(
                    2,
                    ResourceErrorReplyV1 {
                        required: u64::from(required),
                        held: u64::from(held),
                        ..rights
                    }
                ),
                Some(crate::ResourceErrorV1::RightNotHeld { required, held })
            );
        }
        let release = ResourceErrorReplyV1 {
            schema_version: 1,
            resource_kind: 0,
            identity: u64::MAX,
            io: io_error_tag(crate::IoErrorIdentityV1::Other(-5)),
            required: 0,
            held: 0,
            expected_kind: 0,
            actual_kind: 0,
        };
        assert_eq!(
            decode_resource_error_reply(3, release),
            Some(crate::ResourceErrorV1::ReleaseFailed {
                schema_version: 1,
                resource_kind: crate::ResourceKindV1::FsHandle,
                identity: crate::ResourceTraceIdentityV1(u64::MAX),
                io: crate::IoErrorIdentityV1::Other(-5),
            })
        );
        let mapping_release = ResourceErrorReplyV1 {
            resource_kind: 2,
            ..release
        };
        assert_eq!(
            decode_resource_error_reply(3, mapping_release),
            Some(crate::ResourceErrorV1::ReleaseFailed {
                schema_version: 1,
                resource_kind: crate::ResourceKindV1::Mapping,
                identity: crate::ResourceTraceIdentityV1(u64::MAX),
                io: crate::IoErrorIdentityV1::Other(-5),
            })
        );
        // These normative bytes are independent of the two codec tables.
        // The exhaustive match makes a new kind a compile error until its
        // catalog binding and wire vector are added here.
        let kinds = [
            (crate::ResourceKindV1::FsHandle, "resource_kind.FsHandle", 0),
            (crate::ResourceKindV1::Buffer, "resource_kind.Buffer", 1),
            (crate::ResourceKindV1::Mapping, "resource_kind.Mapping", 2),
            (
                crate::ResourceKindV1::SpawnPlan,
                "resource_kind.SpawnPlan",
                3,
            ),
            (
                crate::ResourceKindV1::ChildProcess,
                "resource_kind.ChildProcess",
                4,
            ),
            (crate::ResourceKindV1::PipeRead, "resource_kind.PipeRead", 5),
            (
                crate::ResourceKindV1::PipeWrite,
                "resource_kind.PipeWrite",
                6,
            ),
            (crate::ResourceKindV1::SocketListener, "resource_kind.SocketListener", 7),
            (crate::ResourceKindV1::SocketStream, "resource_kind.SocketStream", 8),
            (crate::ResourceKindV1::SocketDatagram, "resource_kind.SocketDatagram", 9),
            (crate::ResourceKindV1::ReadinessSet, "resource_kind.ReadinessSet", 10),
            (crate::ResourceKindV1::EventCounter, "resource_kind.EventCounter", 11),
            (crate::ResourceKindV1::MonotonicTimer, "resource_kind.MonotonicTimer", 12),
            (crate::ResourceKindV1::SignalClaim, "resource_kind.SignalClaim", 13),
        ];
        assert_eq!(
            crate::resource_kind_population_v1().expect("native resource-kind catalog"),
            kinds.map(|(kind, _, tag)| (kind, tag)),
        );
        for (kind, binding, tag) in kinds {
            match kind {
                crate::ResourceKindV1::FsHandle
                | crate::ResourceKindV1::Buffer
                | crate::ResourceKindV1::Mapping
                | crate::ResourceKindV1::SpawnPlan
                | crate::ResourceKindV1::ChildProcess
                | crate::ResourceKindV1::PipeRead
                | crate::ResourceKindV1::PipeWrite
                | crate::ResourceKindV1::SocketListener
                | crate::ResourceKindV1::SocketStream
                | crate::ResourceKindV1::SocketDatagram | crate::ResourceKindV1::ReadinessSet | crate::ResourceKindV1::EventCounter
                | crate::ResourceKindV1::MonotonicTimer | crate::ResourceKindV1::SignalClaim => {}
            }
            assert_eq!(effect_binding("tag", binding), tag, "catalog {binding}");
            assert_eq!(resource_kind_tag(kind), tag, "encoder {kind:?}");
            assert_eq!(
                decode_resource_error_reply(
                    3,
                    ResourceErrorReplyV1 {
                        resource_kind: tag,
                        ..release
                    }
                ),
                Some(crate::ResourceErrorV1::ReleaseFailed {
                    schema_version: crate::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: kind,
                    identity: crate::ResourceTraceIdentityV1(u64::MAX),
                    io: crate::IoErrorIdentityV1::Other(-5),
                }),
                "decoder {kind:?} at catalog tag {tag}"
            );
        }
        assert_eq!(effect_binding("error", "capability.CapabilityDenied"), 2);
        assert_eq!(io_error_tag(crate::IoErrorIdentityV1::CapabilityDenied), 2);
        assert_eq!(
            io_error_from_tag(2),
            Some(crate::IoErrorIdentityV1::CapabilityDenied)
        );
        assert_eq!(effect_binding("error", "io.BrokenPipe"), 3);
        assert_eq!(io_error_tag(crate::IoErrorIdentityV1::BrokenPipe), 3);
        assert_eq!(
            io_error_from_tag(3),
            Some(crate::IoErrorIdentityV1::BrokenPipe)
        );
        assert_eq!(
            decode_resource_error_reply(3, ResourceErrorReplyV1 { io: 2, ..release }),
            Some(crate::ResourceErrorV1::ReleaseFailed {
                schema_version: crate::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: crate::ResourceKindV1::FsHandle,
                identity: crate::ResourceTraceIdentityV1(u64::MAX),
                io: crate::IoErrorIdentityV1::CapabilityDenied,
            }),
            "catalog tag 2 is a valid CapabilityDenied release cause"
        );
        let mut tags = kinds.map(|(_, _, tag)| tag).to_vec();
        tags.sort_unstable();
        tags.dedup();
        assert_eq!(tags.len(), kinds.len(), "kind tags are distinct");
        let unassigned = tags[tags.len() - 1] + 1;

        let mismatch = ResourceErrorReplyV1 {
            expected_kind: 0,
            actual_kind: 1,
            ..zero
        };
        assert_eq!(
            decode_resource_error_reply(4, mismatch),
            Some(crate::ResourceErrorV1::ResourceKindMismatch {
                expected: crate::ResourceKindV1::FsHandle,
                actual: crate::ResourceKindV1::Buffer,
            })
        );
        for (tag, expected) in [
            (5, crate::ResourceErrorV1::BufferLimit),
            (6, crate::ResourceErrorV1::InvalidOffset),
            (7, crate::ResourceErrorV1::InvalidBounds),
            (8, crate::ResourceErrorV1::NoProgress),
            (9, crate::ResourceErrorV1::AllocationFailed),
            (10, crate::ResourceErrorV1::MappingLimit),
        ] {
            assert_eq!(decode_resource_error_reply(tag, zero), Some(expected));
        }
        assert_eq!(decode_resource_error_reply(u64::MAX, zero), None);

        for invalid in [
            (4, zero),
            (
                0,
                ResourceErrorReplyV1 {
                    schema_version: 1,
                    ..zero
                },
            ),
            (
                1,
                ResourceErrorReplyV1 {
                    identity: 1,
                    ..zero
                },
            ),
            (
                2,
                ResourceErrorReplyV1 {
                    schema_version: 2,
                    ..rights
                },
            ),
            (
                2,
                ResourceErrorReplyV1 {
                    resource_kind: 1,
                    ..rights
                },
            ),
            (
                2,
                ResourceErrorReplyV1 {
                    required: 65_536,
                    ..rights
                },
            ),
            (
                2,
                ResourceErrorReplyV1 {
                    held: 65_536,
                    ..rights
                },
            ),
            (2, ResourceErrorReplyV1 { io: 1, ..rights }),
            (
                3,
                ResourceErrorReplyV1 {
                    schema_version: 2,
                    ..release
                },
            ),
            (
                3,
                ResourceErrorReplyV1 {
                    resource_kind: unassigned,
                    ..release
                },
            ),
            (
                3,
                ResourceErrorReplyV1 {
                    resource_kind: u64::MAX,
                    ..release
                },
            ),
            (
                3,
                ResourceErrorReplyV1 {
                    io: effect_binding("error", "io.Other") + 1,
                    ..release
                },
            ),
            (
                3,
                ResourceErrorReplyV1 {
                    io: 0x100,
                    ..release
                },
            ),
            (
                3,
                ResourceErrorReplyV1 {
                    required: 1,
                    ..release
                },
            ),
            (3, ResourceErrorReplyV1 { held: 1, ..release }),
        ] {
            assert_eq!(decode_resource_error_reply(invalid.0, invalid.1), None);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn resource_errors_use_the_distinct_fully_initialized_reply_projection() {
        let directory =
            std::env::temp_dir().join(format!("ken-px7f-resource-reply-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = context(&directory);
        let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::dangling(),
                len: usize::MAX,
            },
            resource_error: ResourceErrorReplyV1 {
                schema_version: u64::MAX,
                resource_kind: u64::MAX,
                identity: u64::MAX,
                io: u64::MAX,
                required: u64::MAX,
                held: u64::MAX,
                expected_kind: u64::MAX,
                actual_kind: u64::MAX,
            },
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };

        let mut project = |error| {
            set_reply(
                &mut reply,
                CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Resource(error)),
                context,
            );
            (reply.tag, reply.detail, reply.resource_error)
        };
        assert_eq!(
            project(crate::ResourceErrorV1::Closed),
            (REPLY_RESOURCE_ERROR, 0, ResourceErrorReplyV1::default())
        );
        assert_eq!(
            project(crate::ResourceErrorV1::MalformedResource),
            (REPLY_RESOURCE_ERROR, 1, ResourceErrorReplyV1::default())
        );
        assert_eq!(
            project(crate::ResourceErrorV1::RightNotHeld {
                required: 0x80,
                held: 0x04,
            }),
            (
                REPLY_RESOURCE_ERROR,
                2,
                ResourceErrorReplyV1 {
                    schema_version: 1,
                    required: 0x80,
                    held: 0x04,
                    ..ResourceErrorReplyV1::default()
                },
            )
        );
        assert_eq!(
            project(crate::ResourceErrorV1::ReleaseFailed {
                schema_version: 1,
                resource_kind: crate::ResourceKindV1::FsHandle,
                identity: crate::ResourceTraceIdentityV1(0xfedc_ba98_7654_3210),
                io: crate::IoErrorIdentityV1::Other(-9),
            }),
            (
                REPLY_RESOURCE_ERROR,
                3,
                ResourceErrorReplyV1 {
                    schema_version: 1,
                    resource_kind: 0,
                    identity: 0xfedc_ba98_7654_3210,
                    io: io_error_tag(crate::IoErrorIdentityV1::Other(-9)),
                    required: 0,
                    held: 0,
                    expected_kind: 0,
                    actual_kind: 0,
                },
            )
        );
        assert_eq!(
            project(crate::ResourceErrorV1::ResourceKindMismatch {
                expected: crate::ResourceKindV1::Buffer,
                actual: crate::ResourceKindV1::FsHandle,
            }),
            (
                REPLY_RESOURCE_ERROR,
                4,
                ResourceErrorReplyV1 {
                    expected_kind: 1,
                    actual_kind: 0,
                    ..ResourceErrorReplyV1::default()
                },
            )
        );
        assert_eq!(
            project(crate::ResourceErrorV1::ReleaseFailed {
                schema_version: 1,
                resource_kind: crate::ResourceKindV1::Mapping,
                identity: crate::ResourceTraceIdentityV1(17),
                io: crate::IoErrorIdentityV1::Unsupported,
            }),
            (
                REPLY_RESOURCE_ERROR,
                3,
                ResourceErrorReplyV1 {
                    schema_version: 1,
                    resource_kind: 2,
                    identity: 17,
                    io: io_error_tag(crate::IoErrorIdentityV1::Unsupported),
                    ..ResourceErrorReplyV1::default()
                },
            )
        );
        // The real C-ABI reply projection must emit the independently pinned
        // catalog tags, not merely agree with the test-only decoder.
        for (kind, tag) in [
            (crate::ResourceKindV1::SpawnPlan, 3),
            (crate::ResourceKindV1::ChildProcess, 4),
            (crate::ResourceKindV1::PipeRead, 5),
            (crate::ResourceKindV1::PipeWrite, 6),
            (crate::ResourceKindV1::SocketListener, 7),
            (crate::ResourceKindV1::SocketStream, 8),
            (crate::ResourceKindV1::SocketDatagram, 9),
            (crate::ResourceKindV1::ReadinessSet, 10),
            (crate::ResourceKindV1::EventCounter, 11),
            (crate::ResourceKindV1::MonotonicTimer, 12),
            (crate::ResourceKindV1::SignalClaim, 13),
        ] {
            assert_eq!(
                project(crate::ResourceErrorV1::ReleaseFailed {
                    schema_version: 1,
                    resource_kind: kind,
                    identity: crate::ResourceTraceIdentityV1(17),
                    io: crate::IoErrorIdentityV1::CapabilityDenied,
                }),
                (
                    REPLY_RESOURCE_ERROR,
                    3,
                    ResourceErrorReplyV1 {
                        schema_version: 1,
                        resource_kind: tag,
                        identity: 17,
                        io: 2,
                        ..ResourceErrorReplyV1::default()
                    },
                ),
                "reply projection must preserve {kind:?} at catalog tag {tag}"
            );
        }
        assert_eq!(
            project(crate::ResourceErrorV1::ResourceKindMismatch {
                expected: crate::ResourceKindV1::Mapping,
                actual: crate::ResourceKindV1::Buffer,
            }),
            (
                REPLY_RESOURCE_ERROR,
                4,
                ResourceErrorReplyV1 {
                    expected_kind: 2,
                    actual_kind: 1,
                    ..ResourceErrorReplyV1::default()
                },
            )
        );
        for (error, tag) in [
            (crate::ResourceErrorV1::BufferLimit, 5),
            (crate::ResourceErrorV1::InvalidOffset, 6),
            (crate::ResourceErrorV1::InvalidBounds, 7),
            (crate::ResourceErrorV1::NoProgress, 8),
            (crate::ResourceErrorV1::AllocationFailed, 9),
            (crate::ResourceErrorV1::MappingLimit, 10),
        ] {
            assert_eq!(
                project(error),
                (REPLY_RESOURCE_ERROR, tag, ResourceErrorReplyV1::default())
            );
        }

        set_reply(
            &mut reply,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Io(
                crate::IoErrorIdentityV1::InvalidInput,
            )),
            context,
        );
        assert_eq!(reply.tag, REPLY_ERROR);
        assert_eq!(reply.detail, 6);
        assert_eq!(reply.resource_error, ResourceErrorReplyV1::default());

        set_reply(
            &mut reply,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Io(
                crate::IoErrorIdentityV1::Revoked,
            )),
            context,
        );
        assert_eq!(reply.tag, REPLY_ERROR);
        assert_eq!(reply.detail, 11);
        assert_eq!(reply.resource_error, ResourceErrorReplyV1::default());

        set_reply(
            &mut reply,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::File(crate::FileErrorIdentityV1 {
                operation: HostOpV1::FsReadFile,
                relative_path: b"shared".to_vec(),
                cause: FileErrorCauseV1::Io(crate::IoErrorIdentityV1::Revoked),
            })),
            context,
        );
        assert_eq!(reply.tag, REPLY_ERROR);
        assert_eq!(reply.detail, 11);
        assert_eq!(reply.resource_error, ResourceErrorReplyV1::default());

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: normative compatibility vector for the existing raw
    /// boundary.
    ///
    /// MEASURED: raw id 0x0303 plus the manifested three-field request appends
    /// exact bytes, returns Unit, and records the canonical request and reply.
    /// CLAIMED: FsAppendFile reaches the native typed dispatcher instead of the
    /// `-3` fallback without changing its wire identity or shape.
    /// THE GAP: this does not prove checked-source lowering or path policy;
    /// the real-artifact differential and three policy refusals pin those.
    #[cfg(target_os = "linux")]
    #[test]
    fn fs_append_file_raw_dispatch_appends_exact_bytes() {
        let directory =
            std::env::temp_dir().join(format!("ken-fs-append-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("data.bin"), b"before").unwrap();
        let initialized = observed_context(&directory);
        let path = b"data.bin";
        let bytes = [0xff, 0, b'x'];
        let request = FsAppendFileRequestV1 {
            capability: initialized.capability,
            path: SliceV1 {
                data: path.as_ptr(),
                len: path.len(),
            },
            bytes: SliceV1 {
                data: bytes.as_ptr(),
                len: bytes.len(),
            },
        };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: usize::MAX,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context,
                u64::from(HostOpV1::FsAppendFile as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<FsAppendFileRequestV1>(),
                std::ptr::from_mut(&mut reply).cast(),
            )
        };

        assert_eq!(status, 0, "FsAppendFile must not take the -3 fallback");
        assert_eq!(reply.tag, REPLY_UNIT);
        assert_eq!(reply.detail, 0);
        assert_eq!(reply.bytes.len, 0);
        assert_eq!(
            std::fs::read(directory.join("data.bin")).unwrap(),
            [b"before".as_slice(), bytes.as_slice()].concat()
        );
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        let [event] = context.effect_trace.as_slice() else {
            panic!("one raw append must record exactly one event")
        };
        assert_eq!(event.operation, HostOpV1::FsAppendFile);
        assert_eq!(
            event.request,
            CanonicalRequestV1::FsAppendFile {
                path: path.to_vec(),
                bytes: bytes.to_vec(),
            }
        );
        assert_eq!(
            event.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit)
        );

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: normative compatibility vector for the existing raw
    /// boundary.
    ///
    /// MEASURED: raw id 0x0304 plus the manifested two-field request returns
    /// exact size/kind metadata for one known file and one known directory,
    /// while recording both canonical requests and replies.
    /// CLAIMED: FsMetadata reaches ProcessHost and the typed dispatcher without
    /// changing its wire identity or request/reply shape.
    /// THE GAP: this does not prove checked-source lowering or path policy; the
    /// real-artifact field differential and policy scenarios pin those.
    #[cfg(target_os = "linux")]
    #[test]
    fn fs_metadata_raw_dispatch_returns_exact_file_and_directory_fields() {
        let directory =
            std::env::temp_dir().join(format!("ken-fs-metadata-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(directory.join("known-dir")).unwrap();
        std::fs::write(directory.join("known.bin"), b"five!").unwrap();
        let initialized = observed_context(&directory);

        for (index, (path, expected_kind)) in [
            (b"known.bin".as_slice(), crate::FsNodeKindV1::File),
            (b"known-dir".as_slice(), crate::FsNodeKindV1::Directory),
        ]
        .into_iter()
        .enumerate()
        {
            let expected_size = std::fs::metadata(
                directory.join(std::str::from_utf8(path).expect("fixture path is UTF-8")),
            )
            .unwrap()
            .len();
            let request = FsPathRequestV1 {
                capability: initialized.capability,
                path: SliceV1 {
                    data: path.as_ptr(),
                    len: path.len(),
                },
            };
            let mut reply = HostReplyV1 {
                tag: u64::MAX,
                detail: u64::MAX,
                bytes: SliceV1 {
                    data: std::ptr::null(),
                    len: usize::MAX,
                },
                resource_error: ResourceErrorReplyV1::default(),
                effective_request: u64::MAX,
                metadata: FileMetadataReplyV1::default(),
                datagram: DatagramReceiptReplyV1::default(),
            };
            let status = unsafe {
                ken_host_dispatch_v1(
                    initialized.context,
                    u64::from(HostOpV1::FsMetadata as u16),
                    std::ptr::from_ref(&request).cast(),
                    std::mem::size_of::<FsPathRequestV1>(),
                    std::ptr::from_mut(&mut reply).cast(),
                )
            };
            assert_eq!(status, 0, "FsMetadata must not take the -3 fallback");
            assert_eq!(reply.tag, REPLY_METADATA);
            assert_eq!(reply.detail, 0);
            assert_eq!(reply.bytes.len, 0);
            assert_eq!(reply.metadata.size, expected_size);
            assert_eq!(reply.metadata.kind, u64::from(expected_kind.tag()));
            assert!(reply.bytes.data.is_null());
            assert_eq!(reply.effective_request, 0);

            let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
            let event = &context.effect_trace[index];
            assert_eq!(event.operation, HostOpV1::FsMetadata);
            assert_eq!(
                event.request,
                CanonicalRequestV1::FsMetadata {
                    path: path.to_vec(),
                }
            );
            let CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(metadata)) =
                &event.outcome
            else {
                panic!("metadata observation: {:?}", event.outcome);
            };
            assert_eq!(
                (metadata.size, metadata.kind),
                (expected_size, expected_kind)
            );
        }

        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        assert_eq!(context.effect_trace.len(), 2);
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: durable invariant.
    /// MEASURED: with the statx facility absent (its probe reports EPERM
    /// through the facility seam), raw FsMetadata on an existing file replies
    /// REPLY_ERROR whose detail decodes to Unsupported, and its trace event is
    /// the FileError carrier for FsMetadata, the path and Io(Unsupported).
    /// Without the seam the same dispatch replies REPLY_METADATA.
    /// CLAIMED: ProcessHost::fs_metadata, host_error, file_error and set_reply
    /// carry the refusal unchanged; the probe's EPERM is not Other(1) here.
    /// THE GAP: the seam replaces the probe's syscall result; no real host
    /// lacking statx is exercised.
    #[cfg(target_os = "linux")]
    #[test]
    fn fs_metadata_raw_dispatch_refuses_unsupported_while_statx_is_absent() {
        let directory = std::env::temp_dir()
            .join(format!("ken-fs-metadata-statx-absent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("known.bin"), b"five!").unwrap();
        let initialized = observed_context(&directory);
        let path = b"known.bin".as_slice();
        let request = FsPathRequestV1 {
            capability: initialized.capability,
            path: SliceV1 {
                data: path.as_ptr(),
                len: path.len(),
            },
        };
        let dispatch = |reply: &mut HostReplyV1| unsafe {
            ken_host_dispatch_v1(
                initialized.context,
                u64::from(HostOpV1::FsMetadata as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<FsPathRequestV1>(),
                std::ptr::from_mut(reply).cast(),
            )
        };
        let blank = || HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: usize::MAX,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };

        let mut absent = blank();
        let status = crate::facility_v1::with_facility_fault(
            crate::facility_v1::HostFacilityV1::Statx,
            libc::EPERM,
            || dispatch(&mut absent),
        );
        assert_eq!(status, 0, "the refusal is a typed reply, not a fallback");
        assert_eq!(absent.tag, REPLY_ERROR);
        assert_eq!(
            io_error_from_tag(absent.detail),
            Some(crate::IoErrorIdentityV1::Unsupported)
        );
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        assert_eq!(context.effect_trace.len(), 1);
        assert_eq!(context.effect_trace[0].operation, HostOpV1::FsMetadata);
        assert_eq!(
            context.effect_trace[0].outcome,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::File(
                crate::FileErrorIdentityV1 {
                    operation: HostOpV1::FsMetadata,
                    relative_path: path.to_vec(),
                    cause: FileErrorCauseV1::Io(crate::IoErrorIdentityV1::Unsupported),
                }
            ))
        );

        let mut present = blank();
        assert_eq!(dispatch(&mut present), 0);
        assert_eq!(present.tag, REPLY_METADATA);
        assert_eq!(present.metadata.size, 5);
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        assert_eq!(context.effect_trace.len(), 2);
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Every entry beneath `root`, keyed by its relative path: `None` for a
    /// directory and the exact bytes for a file. A directory the process
    /// cannot list (mode 0300) is recorded but not descended into.
    #[cfg(target_os = "linux")]
    fn scope_bytes(
        root: &std::path::Path,
    ) -> std::collections::BTreeMap<std::path::PathBuf, Option<Vec<u8>>> {
        fn walk(
            root: &std::path::Path,
            here: &std::path::Path,
            out: &mut std::collections::BTreeMap<std::path::PathBuf, Option<Vec<u8>>>,
        ) {
            let Ok(entries) = std::fs::read_dir(here) else {
                return;
            };
            for entry in entries {
                let path = entry.unwrap().path();
                let key = path.strip_prefix(root).unwrap().to_path_buf();
                // An entry beneath a parent that cannot be searched (mode
                // 0600) is recorded by name only.
                let Ok(metadata) = std::fs::symlink_metadata(&path) else {
                    out.insert(key, None);
                    continue;
                };
                if metadata.is_dir() {
                    out.insert(key, None);
                    walk(root, &path, out);
                } else {
                    out.insert(key, Some(std::fs::read(&path).unwrap()));
                }
            }
        }
        let mut out = std::collections::BTreeMap::new();
        walk(root, root, &mut out);
        out
    }

    /// Restore owner access to every directory beneath `root`, so a scope
    /// holding a mode-0300 directory can be removed.
    #[cfg(target_os = "linux")]
    fn make_removable(root: &std::path::Path) {
        use std::os::unix::fs::PermissionsExt;
        let Ok(entries) = std::fs::read_dir(root) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if std::fs::symlink_metadata(&path).unwrap().is_dir() {
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
                make_removable(&path);
            }
        }
    }

    /// A scope holding regular files `one`, `x` and `y`, a directory `d`
    /// (with one file) and an empty directory `e`, under a fresh temporary
    /// directory.
    #[cfg(target_os = "linux")]
    fn trailing_slash_scope(lane: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "ken-native-trailing-slash-{lane}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(directory.join("d")).unwrap();
        std::fs::write(directory.join("d/inner"), b"inner").unwrap();
        std::fs::write(directory.join("one"), b"one\n").unwrap();
        std::fs::write(directory.join("x"), b"keep").unwrap();
        std::fs::write(directory.join("y"), b"why").unwrap();
        std::fs::create_dir(directory.join("e")).unwrap();
        directory
    }

    /// One FS request through the typed dispatcher into this invocation's
    /// `ProcessHost`, with its root capability.
    #[cfg(target_os = "linux")]
    fn native_fs_row(
        initialized: &HostInitResultV1,
        operation: HostOpV1,
        request: CanonicalRequestV1,
    ) -> CanonicalOutcomeV1 {
        let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
        dispatch_host_op_v1(
            &mut context.host,
            &context.capabilities,
            &context.revocation,
            &mut context.resources,
            operation,
            Some(context.capability),
            crate::ResourceInputsV1::None,
            &request,
        )
        .expect("an FS row is a typed host reply")
        .outcome
    }

    #[cfg(target_os = "linux")]
    fn file_error_cause(outcome: &CanonicalOutcomeV1) -> Option<FileErrorCauseV1> {
        match outcome {
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::File(error)) => {
                Some(error.cause.clone())
            }
            _ => None,
        }
    }

    /// The write, create-new and append requests for `path`, in that order.
    #[cfg(target_os = "linux")]
    fn trailing_slash_writes(path: &[u8]) -> [(HostOpV1, CanonicalRequestV1); 3] {
        [
            (
                HostOpV1::FsWriteFile,
                CanonicalRequestV1::FsWriteFile {
                    path: path.to_vec(),
                    create_policy: CreatePolicyV1::CreateOrTruncate,
                    bytes: b"new".to_vec(),
                },
            ),
            (
                HostOpV1::FsWriteFile,
                CanonicalRequestV1::FsWriteFile {
                    path: path.to_vec(),
                    create_policy: CreatePolicyV1::CreateNew,
                    bytes: b"new".to_vec(),
                },
            ),
            (
                HostOpV1::FsAppendFile,
                CanonicalRequestV1::FsAppendFile {
                    path: path.to_vec(),
                    bytes: b"new".to_vec(),
                },
            ),
        ]
    }

    /// Promise class: durable invariant (POSIX path resolution: a trailing
    /// slash on a non-directory is ENOTDIR; `IOError.NotDirectory`).
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, FsReadFile
    /// and FsMetadata of `one/` and `one/.` (a regular file) fail with
    /// Io(NotDirectory); `d/` and `d/.` (a directory) give exactly the
    /// outcome of `d`; `one` reads its bytes.
    /// CLAIMED: the native lane reads a target ending in `/` or `.` only as
    /// a directory, and the suffix changes nothing for a directory.
    /// THE GAP: the raw wire decode before the dispatcher is not exercised
    /// here (the existing raw rows pin it, and this repair does not touch
    /// it); no generated artifact is run.
    #[cfg(target_os = "linux")]
    #[test]
    fn trailing_slash_read_requires_a_directory_leaf_in_the_native_lane() {
        let directory = trailing_slash_scope("read");
        let initialized = context(&directory);
        let run = |operation, request| native_fs_row(&initialized, operation, request);
        let read = |path: &[u8]| CanonicalRequestV1::FsReadFile {
            path: path.to_vec(),
        };
        let metadata = |path: &[u8]| CanonicalRequestV1::FsMetadata {
            path: path.to_vec(),
        };
        let not_directory = Some(FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory));

        assert_eq!(
            run(HostOpV1::FsReadFile, read(b"one")),
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(b"one\n".to_vec()))
        );
        for path in [b"one/".as_slice(), b"one/."] {
            assert_eq!(
                file_error_cause(&run(HostOpV1::FsReadFile, read(path))),
                not_directory,
                "read {path:?}"
            );
            assert_eq!(
                file_error_cause(&run(HostOpV1::FsMetadata, metadata(path))),
                not_directory,
                "metadata {path:?}"
            );
        }
        let read_d = file_error_cause(&run(HostOpV1::FsReadFile, read(b"d")));
        assert!(
            read_d.is_some(),
            "reading a directory is refused on the base path"
        );
        let metadata_d = run(HostOpV1::FsMetadata, metadata(b"d"));
        for path in [b"d/".as_slice(), b"d/."] {
            assert_eq!(
                file_error_cause(&run(HostOpV1::FsReadFile, read(path))),
                read_d
            );
            assert_eq!(run(HostOpV1::FsMetadata, metadata(path)), metadata_d);
        }

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: durable invariant for the `x/` rows (POSIX: a trailing
    /// slash on a non-directory is ENOTDIR); normative compatibility vector
    /// for the `absent/` and `d/` causes, which are this repair's choice and
    /// pinned so the interpreter lane's sibling
    /// (`ken-interp` `trailing_slash_directory_leaf_tests`) stays equal.
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, FsWriteFile
    /// (CreateOrTruncate, CreateNew) and FsAppendFile of `x/` and `x/.` (a
    /// regular file) fail with Io(NotDirectory), of the missing `absent/`
    /// with Io(NotFound), and of `d/` with Io(IsDirectory); the scope's byte
    /// state, recorded before and after each row, is identical. The same
    /// writes of `x` and `fresh` without the suffix succeed.
    /// CLAIMED: the native lane never opens or creates a regular file
    /// through a target ending in `/` or `.`.
    /// THE GAP: as for the read rows; FsOpenResource's write modes take the
    /// same refusal but are not exercised here.
    #[cfg(target_os = "linux")]
    #[test]
    fn trailing_slash_write_and_create_never_reach_a_regular_file_in_the_native_lane() {
        let directory = trailing_slash_scope("write");
        let initialized = context(&directory);
        let run = |operation, request| native_fs_row(&initialized, operation, request);

        for (path, expected) in [
            (b"x/".as_slice(), IoErrorIdentityV1::NotDirectory),
            (b"x/.", IoErrorIdentityV1::NotDirectory),
            (b"absent/", IoErrorIdentityV1::NotFound),
            (b"d/", IoErrorIdentityV1::IsDirectory),
        ] {
            for (operation, request) in trailing_slash_writes(path) {
                let before = scope_bytes(&directory);
                let outcome = run(operation, request.clone());
                let after = scope_bytes(&directory);
                eprintln!(
                    "native {request:?}: {outcome:?}; scope before {before:?}; after {after:?}"
                );
                assert_eq!(before, after, "{request:?} changed the scope");
                assert_eq!(
                    file_error_cause(&outcome),
                    Some(FileErrorCauseV1::Io(expected)),
                    "{request:?}"
                );
            }
        }
        assert_eq!(std::fs::read(directory.join("x")).unwrap(), b"keep");
        assert!(!directory.join("absent").exists());

        let unit = CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit);
        let [truncate, create_new, append] = trailing_slash_writes(b"x");
        assert_eq!(run(truncate.0, truncate.1), unit);
        assert_eq!(run(append.0, append.1), unit);
        assert_eq!(std::fs::read(directory.join("x")).unwrap(), b"newnew");
        assert_eq!(
            file_error_cause(&run(create_new.0, create_new.1)),
            Some(FileErrorCauseV1::Io(IoErrorIdentityV1::AlreadyExists))
        );
        let [_, fresh, _] = trailing_slash_writes(b"fresh");
        assert_eq!(run(fresh.0, fresh.1), unit);
        assert_eq!(std::fs::read(directory.join("fresh")).unwrap(), b"new");

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// A remove or rename request, named by its operation.
    #[cfg(target_os = "linux")]
    fn remove_file_row(path: &[u8]) -> (HostOpV1, CanonicalRequestV1) {
        (
            HostOpV1::FsRemoveFile,
            CanonicalRequestV1::FsRemoveFile {
                path: path.to_vec(),
            },
        )
    }

    #[cfg(target_os = "linux")]
    fn remove_directory_row(path: &[u8], recursive: bool) -> (HostOpV1, CanonicalRequestV1) {
        (
            HostOpV1::FsRemoveDirectory,
            CanonicalRequestV1::FsRemoveDirectory {
                recursive,
                path: path.to_vec(),
            },
        )
    }

    #[cfg(target_os = "linux")]
    fn rename_row(source: &[u8], destination: &[u8]) -> (HostOpV1, CanonicalRequestV1) {
        (
            HostOpV1::FsRename,
            CanonicalRequestV1::FsRename {
                source: source.to_vec(),
                destination: destination.to_vec(),
            },
        )
    }

    #[cfg(target_os = "linux")]
    fn create_directory_row(path: &[u8]) -> (HostOpV1, CanonicalRequestV1) {
        (
            HostOpV1::FsCreateDirectory,
            CanonicalRequestV1::FsCreateDirectory {
                path: path.to_vec(),
                private: false,
            },
        )
    }

    /// The spellings of a target with no named component: each names the
    /// grant's root.
    #[cfg(target_os = "linux")]
    const ROOT_SPELLINGS: [&[u8]; 4] = [b"", b".", b"./", b"././"];

    /// The RT-FS-AUTHORITY-ROOT-OPEN rows for a target naming the grant's
    /// root, run through `dispatch` in a `trailing_slash_scope`, each
    /// compared with an oracle read from `std::fs`, not from either lane.
    /// The interpreter lane's sibling (`ken-interp` eval.rs
    /// `root_target_rows`) runs the same rows against the same oracle, so
    /// equal oracles make the lanes' outputs equal. Returns every wrong row.
    ///
    /// - FsMetadata of each spelling is a Directory with the scope's inode.
    /// - FsOpenDirectory of each spelling acquires a handle whose batches
    ///   list exactly the scope's entries `d`, `e`, `one`, `x`, `y`.
    /// - FsOpen Read and Metadata of each spelling acquire a handle.
    /// - Removing, creating, renaming to or from, opening for write,
    ///   writing and appending to each spelling is Io(InvalidInput), and the
    ///   scope's bytes and the root's mode are unchanged.
    /// - Setting the times and changing the mode of each spelling act on the
    ///   root. The mode is then set back.
    #[cfg(target_os = "linux")]
    fn root_target_rows(
        directory: &std::path::Path,
        dispatch: &mut dyn FnMut(HostOpV1, crate::ResourceInputsV1, CanonicalRequestV1) -> crate::HostDispatchReplyV1,
    ) -> Vec<String> {
        use crate::{FsNodeKindV1, ResourceInputsV1};
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let inode = std::fs::metadata(directory).unwrap().ino();
        let entry = |name: &[u8], kind| crate::DirEntryV1 {
            name: name.to_vec(),
            kind,
        };
        let listing = vec![
            entry(b"d", FsNodeKindV1::Directory),
            entry(b"e", FsNodeKindV1::Directory),
            entry(b"one", FsNodeKindV1::File),
            entry(b"x", FsNodeKindV1::File),
            entry(b"y", FsNodeKindV1::File),
        ];
        let mut wrong = Vec::new();
        for path in ROOT_SPELLINGS {
            let outcome = dispatch(
                HostOpV1::FsMetadata,
                ResourceInputsV1::None,
                CanonicalRequestV1::FsMetadata {
                    path: path.to_vec(),
                },
            )
            .outcome;
            match &outcome {
                CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(metadata))
                    if metadata.kind == FsNodeKindV1::Directory
                        && metadata.inode == Some(inode) => {}
                _ => wrong.push(format!("FsMetadata {path:?}: {outcome:?}")),
            }
        }
        for path in ROOT_SPELLINGS {
            let opened = dispatch(
                HostOpV1::FsOpenDirectory,
                ResourceInputsV1::None,
                CanonicalRequestV1::FsOpenDirectory {
                    path: path.to_vec(),
                },
            );
            let Some(token) = opened.resource_token else {
                wrong.push(format!("FsOpenDirectory {path:?}: {:?}", opened.outcome));
                continue;
            };
            let mut entries = Vec::new();
            loop {
                match dispatch(
                    HostOpV1::FsReadDirectoryBatch,
                    ResourceInputsV1::Target(token),
                    CanonicalRequestV1::FsReadDirectoryBatch,
                )
                .outcome
                {
                    CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEntries(batch)) => {
                        entries.extend(batch);
                    }
                    CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEnd) => break,
                    other => {
                        wrong.push(format!("FsReadDirectoryBatch of {path:?}: {other:?}"));
                        break;
                    }
                }
            }
            dispatch(
                HostOpV1::ResourceRelease,
                ResourceInputsV1::Target(token),
                CanonicalRequestV1::ResourceRelease,
            );
            entries.sort_by(|left, right| left.name.cmp(&right.name));
            if entries != listing {
                wrong.push(format!("FsOpenDirectory {path:?} lists {entries:?}"));
            }
        }
        for path in ROOT_SPELLINGS {
            for mode in [crate::FsOpenModeV1::Read, crate::FsOpenModeV1::Metadata] {
                let opened = dispatch(
                    HostOpV1::FsOpen,
                    ResourceInputsV1::None,
                    CanonicalRequestV1::FsOpen {
                        path: path.to_vec(),
                        mode,
                    },
                );
                match opened.resource_token {
                    Some(token) => {
                        dispatch(
                            HostOpV1::ResourceRelease,
                            ResourceInputsV1::Target(token),
                            CanonicalRequestV1::ResourceRelease,
                        );
                    }
                    None => wrong.push(format!("FsOpen {path:?} {mode:?}: {:?}", opened.outcome)),
                }
            }
        }
        let invalid = Some(FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput));
        // `scope_bytes` records no permissions, so the root's mode is
        // compared on its own.
        let root_mode = || std::fs::metadata(directory).unwrap().permissions().mode() & 0o7777;
        let mode_before = root_mode();
        let before = scope_bytes(directory);
        for path in ROOT_SPELLINGS {
            let mut rows = vec![
                (
                    HostOpV1::FsRemoveFile,
                    CanonicalRequestV1::FsRemoveFile {
                        path: path.to_vec(),
                    },
                ),
                remove_directory_row(path, false),
                remove_directory_row(path, true),
                create_directory_row(path),
                rename_row(path, b"moved"),
                rename_row(b"x", path),
            ];
            for policy in [
                CreatePolicyV1::CreateNew,
                CreatePolicyV1::CreateNewPrivate,
                CreatePolicyV1::CreateOrTruncate,
                CreatePolicyV1::CreateOrKeep,
            ] {
                rows.push((
                    HostOpV1::FsOpen,
                    CanonicalRequestV1::FsOpen {
                        path: path.to_vec(),
                        mode: crate::FsOpenModeV1::WriteCreate(policy),
                    },
                ));
            }
            rows.push((
                HostOpV1::FsWriteFile,
                CanonicalRequestV1::FsWriteFile {
                    path: path.to_vec(),
                    create_policy: CreatePolicyV1::CreateOrTruncate,
                    bytes: b"z".to_vec(),
                },
            ));
            rows.push((
                HostOpV1::FsAppendFile,
                CanonicalRequestV1::FsAppendFile {
                    path: path.to_vec(),
                    bytes: b"z".to_vec(),
                },
            ));
            for (operation, request) in rows {
                let outcome = dispatch(operation, ResourceInputsV1::None, request.clone()).outcome;
                if file_error_cause(&outcome) != invalid {
                    wrong.push(format!("{request:?}: {outcome:?}"));
                }
            }
        }
        // The root is held, so an owner can be asked for under each spelling.
        for path in ROOT_SPELLINGS {
            for entry in [false, true] {
                let request = CanonicalRequestV1::FsChangeOwner {
                    path: path.to_vec(),
                    owner: crate::OwnerNumberV1::Unchanged,
                    group: crate::OwnerNumberV1::Unchanged,
                    entry,
                };
                let outcome = dispatch(
                    HostOpV1::FsChangeOwner,
                    ResourceInputsV1::None,
                    request.clone(),
                )
                .outcome;
                if file_error_cause(&outcome).is_some() {
                    wrong.push(format!("{request:?}: {outcome:?}"));
                }
            }
        }
        // The root is held, so its times and its mode change under each spelling.
        for (path, entry) in ROOT_SPELLINGS
            .into_iter()
            .zip([false, true].into_iter().cycle())
        {
            let seconds = i64::try_from(path.len()).unwrap();
            let request = CanonicalRequestV1::FsSetTimes {
                path: path.to_vec(),
                accessed: crate::FileTimeV1::Unchanged,
                modified: crate::FileTimeV1::At {
                    seconds,
                    nanoseconds: 7,
                },
                entry,
            };
            let outcome = dispatch(
                HostOpV1::FsSetTimes,
                ResourceInputsV1::None,
                request.clone(),
            )
            .outcome;
            let about = std::fs::metadata(directory).unwrap();
            let modified = (about.mtime(), about.mtime_nsec());
            if file_error_cause(&outcome).is_some() || modified != (seconds, 7) {
                wrong.push(format!("{request:?}: {outcome:?}, {modified:?}"));
            }
        }
        let after = scope_bytes(directory);
        if before != after {
            wrong.push(format!("an entry row changed the scope: {before:?} -> {after:?}"));
        }
        let mode_after = root_mode();
        if mode_before != mode_after {
            wrong.push(format!(
                "an entry row changed the root's mode: {mode_before:o} -> {mode_after:o}"
            ));
        }
        // Each row has a mode of its own, and none closes the root to its owner.
        let spellings = ROOT_SPELLINGS
            .into_iter()
            .flat_map(|path| [(path, false), (path, true)]);
        for ((path, entry), mode) in spellings.zip(0o700..) {
            let request = CanonicalRequestV1::FsChangeMode {
                path: path.to_vec(),
                mode,
                entry,
            };
            let outcome = dispatch(
                HostOpV1::FsChangeMode,
                ResourceInputsV1::None,
                request.clone(),
            )
            .outcome;
            let found = root_mode();
            if file_error_cause(&outcome).is_some() || found != u32::from(mode) {
                wrong.push(format!("{request:?}: {outcome:?}, {found:o}"));
            }
        }
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(mode_before))
            .unwrap();
        wrong
    }

    /// Promise class: durable invariant (ADR 0017 §3b: a grant's root is a
    /// directory handle for the granted subtree, so the root is inside its
    /// own grant; RT-FS-AUTHORITY-ROOT-OPEN).
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, with a
    /// full-authority root grant, every `root_target_rows` row holds for the
    /// spellings `""`, `.`, `./` and `././`: metadata is the scope's own
    /// directory, a directory open lists exactly its entries, a read-only
    /// open acquires a handle, and every remove, create, rename, write
    /// open, write and append is Io(InvalidInput) with the scope's bytes and
    /// the root's mode unchanged; both ways to set times and both ways to
    /// change a mode succeed and give the root the time and the mode.
    /// CLAIMED: the native lane resolves a target with no named component
    /// to the grant's root for read-only operations and for a change of its
    /// times or its mode only.
    /// THE GAP: the raw wire decode before the dispatcher and a generated
    /// artifact are not exercised; FsReadFile on the root is not a row.
    #[cfg(target_os = "linux")]
    #[test]
    fn root_target_reads_the_grant_root_and_refuses_entry_operations_in_the_native_lane() {
        let directory = trailing_slash_scope("root-target");
        let initialized = context(&directory);
        let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
        let wrong = root_target_rows(&directory, &mut |operation, resource, request| {
            let capability = matches!(resource, crate::ResourceInputsV1::None)
                .then_some(context.capability);
            let reply = dispatch_host_op_v1(
                &mut context.host,
                &context.capabilities,
                &context.revocation,
                &mut context.resources,
                operation,
                capability,
                resource,
                &request,
            )
            .expect("a root row is a typed host reply");
            eprintln!("native {request:?}: {:?}", reply.outcome);
            reply
        });
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
        assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
    }

    /// Promise class: durable invariant (POSIX path resolution: a trailing
    /// slash on a non-directory is ENOTDIR, for the entry a remove or
    /// rename would touch).
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, with `x`
    /// and `y` regular files and `z` missing: FsRemoveFile of `x/` and
    /// `x/.`, FsRemoveDirectory (plain and recursive) of `x/`, and FsRename
    /// `x/`->`y`, `x/`->`z`, `y`->`x/` and `y`->`z/` all fail with
    /// Io(NotDirectory); the scope's byte state, recorded before and after
    /// each row, is identical, and `x` and `y` keep their bytes.
    /// CLAIMED: the native lane never removes or moves a regular file
    /// through a target ending in `/` or `.`, on either side of a rename.
    /// THE GAP: the leaf is probed and then removed or
    /// renamed by name, so a replacement between the two steps is not
    /// excluded; the raw wire decode is not exercised.
    #[cfg(target_os = "linux")]
    #[test]
    fn trailing_slash_remove_and_rename_never_reach_a_regular_file_in_the_native_lane() {
        let directory = trailing_slash_scope("remove");
        let initialized = context(&directory);
        for (operation, request) in [
            remove_file_row(b"x/"),
            remove_file_row(b"x/."),
            remove_directory_row(b"x/", false),
            remove_directory_row(b"x/", true),
            rename_row(b"x/", b"y"),
            rename_row(b"x/", b"z"),
            rename_row(b"y", b"x/"),
            rename_row(b"y", b"z/"),
        ] {
            let before = scope_bytes(&directory);
            let outcome = native_fs_row(&initialized, operation, request.clone());
            let after = scope_bytes(&directory);
            eprintln!("native {request:?}: {outcome:?}; scope before {before:?}; after {after:?}");
            assert_eq!(before, after, "{request:?} changed the scope");
            assert_eq!(
                file_error_cause(&outcome),
                Some(FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory)),
                "{request:?}"
            );
        }
        assert_eq!(std::fs::read(directory.join("x")).unwrap(), b"keep");
        assert_eq!(std::fs::read(directory.join("y")).unwrap(), b"why");
        assert!(!directory.join("z").exists());

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: durable invariant (a trailing slash on a directory, or
    /// on a directory a rename or create-directory makes, changes nothing).
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, each pair
    /// below runs on its own fresh scope (`d` a non-empty directory, `e` an
    /// empty one, `u` an empty mode-0300 directory the process cannot open
    /// for reading, `x` a regular file, `nd` and `moved` missing), once with
    /// the suffix and once without. Each pair gives the same outcome (the
    /// error cause, or the reply) and the same final scope bytes. The base
    /// outcome is success for removing `e` and `u`, recursively removing
    /// `d`, renaming `d` (suffix on either side) and `u` to `moved`, and
    /// creating `nd`, and renaming `d` over the empty `e`, so a blanket
    /// refusal of the suffix cannot pass; it is the base refusal for
    /// removing the non-empty `d`, remove-file of `d`, and creating the
    /// existing `x` or `d`. A final `.` is not a suffix of this kind: the
    /// entry operations refuse it (the `final_dot` rows below).
    /// CLAIMED: in the native lane, `d/` takes the base path's behaviour for
    /// every parent-resolving operation that accepts a directory, readable
    /// or not, and create-directory of `p/` behaves as `p`.
    /// THE GAP: under a DAC override (root) `u` is readable and its rows do
    /// not discriminate; the test prints the control's result.
    #[cfg(target_os = "linux")]
    #[test]
    fn trailing_slash_parent_operations_on_a_directory_match_the_base_path_in_the_native_lane() {
        let shape = |outcome: CanonicalOutcomeV1| match outcome {
            CanonicalOutcomeV1::Success(reply) => Ok(reply),
            other => Err(file_error_cause(&other).expect("an FS row fails as a file error")),
        };
        let mut successes = 0;
        for (suffixed, plain, base_succeeds) in [
            (
                remove_directory_row(b"e/", false),
                remove_directory_row(b"e", false),
                true,
            ),
            (
                remove_directory_row(b"d/", false),
                remove_directory_row(b"d", false),
                false,
            ),
            (
                remove_directory_row(b"d/", true),
                remove_directory_row(b"d", true),
                true,
            ),
            (remove_file_row(b"d/"), remove_file_row(b"d"), false),
            (
                rename_row(b"d/", b"moved"),
                rename_row(b"d", b"moved"),
                true,
            ),
            (
                rename_row(b"d", b"moved/"),
                rename_row(b"d", b"moved"),
                true,
            ),
            (rename_row(b"d/", b"e"), rename_row(b"d", b"e"), true),
            (
                remove_directory_row(b"u/", false),
                remove_directory_row(b"u", false),
                true,
            ),
            (
                rename_row(b"u/", b"moved"),
                rename_row(b"u", b"moved"),
                true,
            ),
            (
                create_directory_row(b"nd/"),
                create_directory_row(b"nd"),
                true,
            ),
            (
                create_directory_row(b"x/"),
                create_directory_row(b"x"),
                false,
            ),
            (
                create_directory_row(b"d/"),
                create_directory_row(b"d"),
                false,
            ),
        ] {
            let mut observed = Vec::new();
            for (operation, request) in [suffixed, plain] {
                let directory = trailing_slash_scope("parity");
                let unreadable = directory.join("u");
                std::fs::create_dir(&unreadable).unwrap();
                std::fs::set_permissions(
                    &unreadable,
                    std::os::unix::fs::PermissionsExt::from_mode(0o300),
                )
                .unwrap();
                eprintln!(
                    "control: listing mode-0300 u gives {:?}",
                    std::fs::read_dir(&unreadable)
                        .map(|_| ())
                        .map_err(|e| e.kind())
                );
                let initialized = context(&directory);
                let outcome = native_fs_row(&initialized, operation, request.clone());
                let after = scope_bytes(&directory);
                eprintln!("native {request:?}: {outcome:?}; scope after {after:?}");
                observed.push((shape(outcome), after));
                unsafe { ken_host_invocation_v1_destroy(initialized.context) };
                make_removable(&directory);
                std::fs::remove_dir_all(directory).unwrap();
            }
            assert_eq!(observed[0], observed[1], "suffixed and plain rows differ");
            assert_eq!(observed[1].0.is_ok(), base_succeeds, "base outcome");
            successes += usize::from(base_succeeds);
        }
        assert_eq!(successes, 8);
    }

    /// Promise class: durable invariant for the unchanged scope (a final `.`
    /// names the leaf's self entry, never its entry in the parent: Linux
    /// refuses `rmdir d/.` with EINVAL, `rename d/.` either way with EBUSY
    /// and `mkdir new/.` with ENOENT, acting on nothing); normative
    /// compatibility vector for the `InvalidInput` cause (spec 38's
    /// final-dot kind, chosen by RT-FS-FINAL-DOT-ENTRY-OPERATION) and for
    /// the two order rows.
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`,
    /// each row on its own fresh scope (`d` a directory holding `d/inner`,
    /// `e` an empty directory, `x` and `y` regular files, `new`, `moved`
    /// and `nodir` missing): FsRemoveDirectory of `d/.` and of the empty
    /// `e/.`, each plain and recursive; FsRename `d/.`->`e`, `e`->`d/.`
    /// and `d`->`e/.`; FsCreateDirectory of `new/.`; and the same with the
    /// dot followed by a slash (remove of `d/./`, plain and recursive,
    /// create of `new/./`, rename `d/./`->`moved`) all fail with
    /// Io(InvalidInput). So do the other spellings the kernel takes as a
    /// final `.`: for each of `/.//`, `//.` and `/./.` after the name,
    /// remove of `d`, plain and recursive, rename `d`->`moved`, rename
    /// `d`->`e`, and create of `new`, with the suffix on the named side.
    /// For order, FsRename `nodir/a`->`e/.` fails with Io(NotFound) (the
    /// source resolves before the destination is split) and `d/.`->`../z`
    /// with Io(InvalidInput) (the source split refuses first). The scope's
    /// entries and file bytes, recorded before and after each row, are
    /// identical. Every refusal is collected, so a failing run names each
    /// wrong row.
    /// CLAIMED: in the native lane, no create-directory, remove-directory
    /// or rename creates, removes or moves an entry through a final `.`.
    /// THE GAP: the rows show that the refusal leaves the scope unchanged,
    /// not that no host call ran before it (a rename's source walk runs
    /// before its destination is split, as the order rows show); remove-file
    /// keeps the directory-leaf rule for `x/.` and is not an entry row here.
    #[cfg(target_os = "linux")]
    #[test]
    fn final_dot_entry_operations_refuse_with_invalid_input_in_the_native_lane() {
        let invalid = Some(FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput));
        let mut rows = Vec::new();
        for path in [b"d/.".as_slice(), b"e/.", b"d/./"] {
            for recursive in [false, true] {
                rows.push((remove_directory_row(path, recursive), invalid.clone()));
            }
        }
        for (source, destination) in [
            (b"d/.".as_slice(), b"e".as_slice()),
            (b"e", b"d/."),
            (b"d", b"e/."),
            (b"d/./", b"moved"),
            (b"d/.", b"../z"),
        ] {
            rows.push((rename_row(source, destination), invalid.clone()));
        }
        rows.push((
            rename_row(b"nodir/a", b"e/."),
            Some(FileErrorCauseV1::Io(IoErrorIdentityV1::NotFound)),
        ));
        for path in [b"new/.".as_slice(), b"new/./"] {
            rows.push((create_directory_row(path), invalid.clone()));
        }
        // The kernel's other LAST_DOT spellings: slashes after the dot, a
        // doubled slash before it, and a dot after a dot.
        for suffix in [b"/.//".as_slice(), b"//.", b"/./."] {
            let path = |entry: &[u8]| [entry, suffix].concat();
            for recursive in [false, true] {
                rows.push((
                    remove_directory_row(&path(b"d"), recursive),
                    invalid.clone(),
                ));
            }
            rows.push((rename_row(&path(b"d"), b"moved"), invalid.clone()));
            rows.push((rename_row(b"d", &path(b"e")), invalid.clone()));
            rows.push((create_directory_row(&path(b"new")), invalid.clone()));
        }
        let mut wrong = Vec::new();
        for ((operation, request), expected) in rows {
            let directory = trailing_slash_scope("final-dot");
            let initialized = context(&directory);
            let before = scope_bytes(&directory);
            let outcome = native_fs_row(&initialized, operation, request.clone());
            let after = scope_bytes(&directory);
            unsafe { ken_host_invocation_v1_destroy(initialized.context) };
            std::fs::remove_dir_all(directory).unwrap();
            eprintln!("native {request:?}: {outcome:?}; scope before {before:?}; after {after:?}");
            if before != after || file_error_cause(&outcome) != expected {
                wrong.push(format!(
                    "{request:?}: {outcome:?}, scope changed: {}",
                    before != after
                ));
            }
        }
        assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
    }

    /// Promise class: durable invariant (spec 38 §1.12; ADR 0017 §4 step 4).
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, with a grant that
    /// has the metadata right alone, the answers for a link in `/tmp` to a directory
    /// there, with and without a last `/`, under both policies, for the link's owner
    /// and for a scripted other user. CLAIMED: the text of a link in a shared sticky
    /// directory is given to anyone, and only following it needs a trusted owner.
    /// THE GAP: the other user is scripted, so no second account is involved.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_text_of_a_link_needs_no_other_right_and_no_trusted_owner() {
        use std::os::unix::fs::MetadataExt;
        struct Planted([std::path::PathBuf; 2]);
        impl Drop for Planted {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0[0]);
                let _ = std::fs::remove_dir(&self.0[1]);
            }
        }
        let named = |kind: &str| format!("ken-link-text-{kind}-{}", std::process::id());
        let (link, target) = (named("link"), named("target"));
        let tmp = std::path::Path::new("/tmp");
        let planted = Planted([tmp.join(&link), tmp.join(&target)]);
        std::fs::create_dir(&planted.0[1]).unwrap();
        std::os::unix::fs::symlink(&target, &planted.0[0]).unwrap();
        let about = std::fs::metadata(tmp).unwrap();
        let owner = std::fs::symlink_metadata(&planted.0[0]).unwrap().uid();
        assert!(
            about.mode() & 0o1002 == 0o1002 && about.uid() != owner,
            "precondition: /tmp is sticky, world-writable and another user's"
        );
        let text = Ok(target.clone().into_bytes());
        let denied = FileErrorCauseV1::Capability(crate::CapabilityDeniedV1::SymlinkDenied);
        let slashed = format!("{link}/");
        for (policy, owners_answer, others_answer) in [
            (SymlinkPolicy::NoFollow, denied.clone(), denied),
            (
                SymlinkPolicy::FollowWithinScope,
                FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput),
                FileErrorCauseV1::Io(IoErrorIdentityV1::PermissionDenied),
            ),
        ] {
            let root = crate::open_root(&crate::RootPath::new("/tmp").unwrap()).unwrap();
            let identity = crate::metadata(&root).unwrap().identity;
            let scope = crate::FsScope::root(
                crate::RightSet::METADATA,
                FsHandle::Posix(root),
                crate::FsIdentity::Posix {
                    device: identity.device,
                    inode: identity.inode,
                },
                policy,
            );
            let mut revocation = crate::RevocationDomain::default();
            let mut capabilities = CapabilityTableV1::default();
            let token = capabilities.insert(CapabilityGrantV1::mint_root(
                crate::program_caps_fs_trace_identity_v1(),
                Cap::mint_scoped(crate::AUTH_READ_ONLY, "FS", scope),
                &mut revocation,
            ));
            for (user, followed) in [(owner, owners_answer), (owner + 1, others_answer)] {
                for (path, expected) in [(&link, text.clone()), (&slashed, Err(followed))] {
                    let reply = with_scripted_effective_uid_v1(user, || {
                        dispatch_host_op_v1(
                            &mut ProcessHost,
                            &capabilities,
                            &revocation,
                            &mut crate::ResourceTableV1::default(),
                            HostOpV1::FsReadLink,
                            Some(token),
                            crate::ResourceInputsV1::None,
                            &CanonicalRequestV1::FsReadLink {
                                path: path.clone().into_bytes(),
                            },
                        )
                    })
                    .expect("a typed host reply");
                    let found = match reply.outcome {
                        CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(text)) => Ok(text),
                        ref other => Err(file_error_cause(other).expect("a file error")),
                    };
                    assert_eq!(found, expected, "{policy:?}, user {user}, {path}");
                }
            }
        }
    }

    /// Promise class: durable invariant (POSIX: a trailing slash on a
    /// non-directory is ENOTDIR; on a directory it changes nothing).
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, FsChangeMode to
    /// 0600 of the regular file `x` spelled `x/` or `x/.` fails with
    /// Io(NotDirectory) and leaves its mode and bytes unchanged; of the
    /// missing `absent/` fails with Io(NotFound) and creates nothing. Of
    /// the directory `d/` it succeeds and sets 0750, as `d` then sets 0755.
    /// The control, plain `x` to 0600, succeeds and sets 0600.
    /// CLAIMED: in the native lane, change-mode through a target ending in
    /// `/` or `.` never changes a regular file's mode.
    /// THE GAP: an unreadable directory is refused with or without the
    /// suffix (both open the leaf for reading); no row covers it.
    #[cfg(target_os = "linux")]
    #[test]
    fn trailing_slash_change_mode_requires_a_directory_leaf_in_the_native_lane() {
        use std::os::unix::fs::PermissionsExt;
        let directory = trailing_slash_scope("chmod");
        let initialized = context(&directory);
        let mode_of = |name: &str| {
            std::fs::symlink_metadata(directory.join(name))
                .unwrap()
                .permissions()
                .mode()
                & 0o7777
        };
        let change = |path: &[u8], mode: u16| {
            native_fs_row(
                &initialized,
                HostOpV1::FsChangeMode,
                CanonicalRequestV1::FsChangeMode {
                    path: path.to_vec(),
                    mode,
                    entry: false,
                },
            )
        };
        let x_mode = mode_of("x");
        assert_ne!(x_mode, 0o600);
        for (path, cause) in [
            (b"x/".as_slice(), IoErrorIdentityV1::NotDirectory),
            (b"x/.", IoErrorIdentityV1::NotDirectory),
            (b"absent/", IoErrorIdentityV1::NotFound),
        ] {
            let before = scope_bytes(&directory);
            let outcome = change(path, 0o600);
            eprintln!("native FsChangeMode {path:?}: {outcome:?}");
            assert_eq!(
                file_error_cause(&outcome),
                Some(FileErrorCauseV1::Io(cause)),
                "{path:?}"
            );
            assert_eq!(
                scope_bytes(&directory),
                before,
                "{path:?} changed the scope"
            );
            assert_eq!(mode_of("x"), x_mode, "{path:?} changed the mode of x");
        }
        assert!(file_error_cause(&change(b"d/", 0o750)).is_none());
        assert_eq!(mode_of("d"), 0o750);
        assert!(file_error_cause(&change(b"d", 0o755)).is_none());
        assert_eq!(mode_of("d"), 0o755);
        assert!(file_error_cause(&change(b"x", 0o600)).is_none());
        assert_eq!(mode_of("x"), 0o600);

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: durable invariant (POSIX rename: both parents and the
    /// source resolve before a trailing slash is judged, and the slash
    /// refuses only a source that is not a directory).
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, on one scope,
    /// each refusal leaving the scope's byte state unchanged:
    /// `nodir/a` to `../z/` or `../z`, `x` to `nodir/z/`, `x/` to
    /// `missing/z`, `missing/a` to `z/` and the missing `absent` to `x/`
    /// fail with Io(NotFound); `x` to `../z/` fails with
    /// Capability(ScopeEscape); the regular file `y` to `x/` and the
    /// directory `d` to `x/` fail with Io(NotDirectory). Last, `d` to `z/`
    /// succeeds and moves `d`, with its contents, to `z`. These are the
    /// answers Linux rename(2) gives for the same spellings.
    /// CLAIMED: in the native lane, a rename resolves its source and then
    /// its destination in the base order, and only then requires a
    /// directory source when either side ends in `/` or `.`; the interpreter
    /// lane's sibling pins the same rows.
    /// THE GAP: the source is probed and then renamed by name, so a
    /// concurrent replacement between the two is not excluded.
    #[cfg(target_os = "linux")]
    #[test]
    fn trailing_slash_rename_resolves_both_sides_before_probing_the_source_in_the_native_lane() {
        let directory = trailing_slash_scope("order");
        let initialized = context(&directory);
        let before = scope_bytes(&directory);
        let not_found = FileErrorCauseV1::Io(IoErrorIdentityV1::NotFound);
        let not_directory = FileErrorCauseV1::Io(IoErrorIdentityV1::NotDirectory);
        let escape = FileErrorCauseV1::Capability(crate::CapabilityDeniedV1::ScopeEscape);
        let mut wrong = Vec::new();
        for (source, destination, cause) in [
            (
                b"nodir/a".as_slice(),
                b"../z/".as_slice(),
                not_found.clone(),
            ),
            (b"nodir/a", b"../z", not_found.clone()),
            (b"x", b"../z/", escape),
            (b"x", b"nodir/z/", not_found.clone()),
            (b"x/", b"missing/z", not_found.clone()),
            (b"missing/a", b"z/", not_found.clone()),
            (b"absent", b"x/", not_found),
            (b"y", b"x/", not_directory.clone()),
            (b"d", b"x/", not_directory),
        ] {
            let (operation, request) = rename_row(source, destination);
            let outcome = native_fs_row(&initialized, operation, request.clone());
            eprintln!("native order {request:?}: {outcome:?}");
            let observed = file_error_cause(&outcome);
            if observed != Some(cause) || scope_bytes(&directory) != before {
                wrong.push(format!("{request:?}: {observed:?}"));
            }
        }
        assert!(wrong.is_empty(), "rows off the kernel order: {wrong:#?}");
        let (operation, request) = rename_row(b"d", b"z/");
        let outcome = native_fs_row(&initialized, operation, request.clone());
        eprintln!("native order {request:?}: {outcome:?}");
        assert_eq!(file_error_cause(&outcome), None, "{request:?}");
        assert!(!directory.join("d").exists());
        assert_eq!(std::fs::read(directory.join("z/inner")).unwrap(), b"inner");
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: durable invariant (POSIX: opening a directory for
    /// writing is EISDIR whatever its mode; a parent that cannot be searched
    /// is EACCES).
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, with `u` an empty
    /// directory at mode 0300 that a plain read-open refuses with
    /// PermissionDenied (asserted first, so a run whose credentials can read
    /// `u` fails instead of passing vacuously): FsWriteFile
    /// (CreateOrTruncate, CreateNew), FsAppendFile, and FsOpen in each
    /// WriteCreate policy and in WriteExisting, of `u/` and `u/.`, fail with Io(IsDirectory).
    /// With `p` a directory at mode 0600 holding the regular file `x`, the
    /// same writes of `p/x/` fail with Io(PermissionDenied), the
    /// parent-search refusal. Every row leaves the scope's byte state
    /// unchanged, and `p/x` keeps its bytes.
    /// CLAIMED: in the native lane, a write through a directory leaf
    /// classifies the leaf without needing permission on it, and does not
    /// reclassify an unsearchable parent as a directory.
    /// THE GAP: under a DAC override (root) the precondition fails, and the
    /// test reports that rather than measuring.
    #[cfg(target_os = "linux")]
    #[test]
    fn trailing_slash_write_through_an_unreadable_directory_is_a_directory_refusal_in_the_native_lane(
    ) {
        use std::os::unix::fs::PermissionsExt;
        let directory = trailing_slash_scope("unreadable");
        let unreadable = directory.join("u");
        std::fs::create_dir(&unreadable).unwrap();
        std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o300)).unwrap();
        let unsearchable = directory.join("p");
        std::fs::create_dir(&unsearchable).unwrap();
        std::fs::write(unsearchable.join("x"), b"inner").unwrap();
        std::fs::set_permissions(&unsearchable, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            std::fs::File::open(&unreadable)
                .map(drop)
                .map_err(|e| e.kind()),
            Err(std::io::ErrorKind::PermissionDenied),
            "precondition: a plain read-open of the mode-0300 `u` must be refused"
        );
        let initialized = context(&directory);
        let open_writes = |path: &[u8]| {
            [
                crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNew),
                crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNewPrivate),
                crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate),
                crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep),
                crate::FsOpenModeV1::WriteExisting,
            ]
            .map(|mode| {
                (
                    HostOpV1::FsOpen,
                    CanonicalRequestV1::FsOpen {
                        path: path.to_vec(),
                        mode,
                    },
                )
            })
        };
        let before = scope_bytes(&directory);
        for (path, cause) in [
            (b"u/".as_slice(), IoErrorIdentityV1::IsDirectory),
            (b"u/.", IoErrorIdentityV1::IsDirectory),
            (b"p/x/", IoErrorIdentityV1::PermissionDenied),
        ] {
            for (operation, request) in trailing_slash_writes(path)
                .into_iter()
                .chain(open_writes(path))
            {
                let outcome = native_fs_row(&initialized, operation, request.clone());
                eprintln!("native unreadable {request:?}: {outcome:?}");
                assert_eq!(
                    file_error_cause(&outcome),
                    Some(FileErrorCauseV1::Io(cause)),
                    "{request:?}"
                );
                assert_eq!(
                    scope_bytes(&directory),
                    before,
                    "{request:?} changed the scope"
                );
            }
        }
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        make_removable(&directory);
        assert_eq!(std::fs::read(unsearchable.join("x")).unwrap(), b"inner");
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: durable invariant for the `one/` and `x/` rows (POSIX:
    /// a trailing slash on a non-directory is ENOTDIR); normative
    /// compatibility vector for the `absent/` and `d/` causes, pinned so the
    /// interpreter lane's sibling stays equal.
    ///
    /// MEASURED: through the typed dispatcher into `ProcessHost`, FsOpen in
    /// the Read and Metadata modes of `one/` and `one/.` fails with
    /// Io(NotDirectory), and of `d/` succeeds as `d` does. FsOpen in each
    /// WriteCreate policy (CreateNew, CreateOrTruncate, CreateOrKeep) and in
    /// WriteExisting, of
    /// `x/` and `x/.` fails with Io(NotDirectory), of the missing `absent/`
    /// with Io(NotFound), and of `d/` with Io(IsDirectory); the scope's byte
    /// state, recorded before and after each row, is identical. The same
    /// CreateOrTruncate open of `x` without the suffix succeeds and empties
    /// `x`.
    /// CLAIMED: the native lane's open-resource path never opens, truncates
    /// or creates a regular file through a target ending in `/` or `.`.
    /// THE GAP: the raw wire decode is not exercised; no bytes are written
    /// through an acquired handle.
    #[cfg(target_os = "linux")]
    #[test]
    fn trailing_slash_open_never_reaches_a_regular_file_in_the_native_lane() {
        let directory = trailing_slash_scope("open");
        let initialized = context(&directory);
        let open = |path: &[u8], mode| {
            native_fs_row(
                &initialized,
                HostOpV1::FsOpen,
                CanonicalRequestV1::FsOpen {
                    path: path.to_vec(),
                    mode,
                },
            )
        };
        let modes = [
            crate::FsOpenModeV1::Read,
            crate::FsOpenModeV1::Metadata,
            crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNew),
            crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNewPrivate),
            crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate),
            crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep),
            crate::FsOpenModeV1::WriteExisting,
        ];
        for (path, read_cause, write_cause) in [
            (
                b"one/".as_slice(),
                Some(IoErrorIdentityV1::NotDirectory),
                IoErrorIdentityV1::NotDirectory,
            ),
            (
                b"one/.",
                Some(IoErrorIdentityV1::NotDirectory),
                IoErrorIdentityV1::NotDirectory,
            ),
            (
                b"x/",
                Some(IoErrorIdentityV1::NotDirectory),
                IoErrorIdentityV1::NotDirectory,
            ),
            (
                b"x/.",
                Some(IoErrorIdentityV1::NotDirectory),
                IoErrorIdentityV1::NotDirectory,
            ),
            (
                b"absent/",
                Some(IoErrorIdentityV1::NotFound),
                IoErrorIdentityV1::NotFound,
            ),
            (b"d/", None, IoErrorIdentityV1::IsDirectory),
        ] {
            for mode in modes {
                let before = scope_bytes(&directory);
                let outcome = open(path, mode);
                let after = scope_bytes(&directory);
                eprintln!("native FsOpen {path:?} {mode:?}: {outcome:?}");
                assert_eq!(before, after, "FsOpen {path:?} {mode:?} changed the scope");
                let expected = match mode {
                    crate::FsOpenModeV1::WriteCreate(_) | crate::FsOpenModeV1::WriteExisting => {
                        Some(write_cause)
                    }
                    crate::FsOpenModeV1::Read | crate::FsOpenModeV1::Metadata => read_cause,
                };
                assert_eq!(
                    file_error_cause(&outcome),
                    expected.map(FileErrorCauseV1::Io),
                    "FsOpen {path:?} {mode:?}"
                );
            }
        }
        assert!(file_error_cause(&open(b"d", crate::FsOpenModeV1::Read)).is_none());
        assert_eq!(std::fs::read(directory.join("x")).unwrap(), b"keep");
        assert!(!directory.join("absent").exists());
        let truncate = crate::FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate);
        assert!(file_error_cause(&open(b"x", truncate)).is_none());
        assert_eq!(std::fs::read(directory.join("x")).unwrap(), b"");

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: normative compatibility vector for the existing raw
    /// boundary.
    ///
    /// MEASURED: raw id 0x0309 plus the manifested three-field request renames
    /// one in-root file, returns Unit, and records the exact canonical request
    /// and result event.
    /// CLAIMED: FsRename reaches ProcessHost and the typed dispatcher without
    /// changing its wire identity or request/reply shape.
    /// THE GAP: this does not prove checked-source lowering or policy parity;
    /// the real-artifact transition and refusal scenarios pin those.
    #[cfg(target_os = "linux")]
    #[test]
    fn fs_rename_raw_dispatch_performs_the_exact_state_transition() {
        let directory =
            std::env::temp_dir().join(format!("ken-fs-rename-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("a.bin"), b"original").unwrap();
        let initialized = observed_context(&directory);
        let source = b"a.bin";
        let destination = b"b.bin";
        let request = FsRenameRequestV1 {
            capability: initialized.capability,
            source: SliceV1 {
                data: source.as_ptr(),
                len: source.len(),
            },
            destination: SliceV1 {
                data: destination.as_ptr(),
                len: destination.len(),
            },
        };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: usize::MAX,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context,
                u64::from(HostOpV1::FsRename as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<FsRenameRequestV1>(),
                std::ptr::from_mut(&mut reply).cast(),
            )
        };

        assert_eq!(status, 0, "FsRename must not take the -3 fallback");
        assert_eq!(reply.tag, REPLY_UNIT);
        assert_eq!(reply.detail, 0);
        assert_eq!(reply.bytes.len, 0);
        assert!(!directory.join("a.bin").exists());
        assert_eq!(std::fs::read(directory.join("b.bin")).unwrap(), b"original");
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        let [event] = context.effect_trace.as_slice() else {
            panic!("one raw rename must record exactly one event")
        };
        assert_eq!(event.operation, HostOpV1::FsRename);
        assert_eq!(
            event.request,
            CanonicalRequestV1::FsRename {
                source: source.to_vec(),
                destination: destination.to_vec(),
            }
        );
        assert_eq!(
            event.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit)
        );

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: normative compatibility vector for the executable
    /// boundary. A zero-limit read exercises the real ConsoleRead decode and
    /// dispatch without depending on the test harness process's stdin.
    #[cfg(target_os = "linux")]
    #[test]
    fn console_read_raw_dispatch_no_longer_falls_to_the_deferred_boundary() {
        let directory =
            std::env::temp_dir().join(format!("ken-console-read-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = context(&directory);
        let request = ConsoleReadRequestV1 {
            stream: 0,
            limit: 0,
        };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: usize::MAX,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context,
                u64::from(HostOpV1::ConsoleRead as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<ConsoleReadRequestV1>(),
                std::ptr::from_mut(&mut reply).cast(),
            )
        };
        assert_eq!(status, 0, "ConsoleRead must not take the -3 fallback");
        assert_eq!(reply.tag, REPLY_BYTES);
        assert_eq!(reply.detail, 0);
        assert_eq!(reply.bytes.len, 0);

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: normative compatibility vector for the executable
    /// boundary. The real raw dispatcher
    /// must decode the zero-arity ClockWallNow request instead of falling to
    /// `-3`, return the manifested HostReplyV1 bytes field, and record the same
    /// canonical Instant response that the semantic dispatcher produced.
    #[cfg(target_os = "linux")]
    #[test]
    fn clock_wall_now_raw_dispatch_returns_a_plausible_instant_response() {
        let directory =
            std::env::temp_dir().join(format!("ken-clock-wall-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = observed_context(&directory);
        let request = UnitRequestV1 { reserved: 0 };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let before = ProcessHost.clock_wall_now();
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context,
                u64::from(HostOpV1::ClockWallNow as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<UnitRequestV1>(),
                std::ptr::from_mut(&mut reply).cast(),
            )
        };
        let after = ProcessHost.clock_wall_now();

        assert_eq!(status, 0, "ClockWallNow must not take the -3 fallback");
        assert_eq!(reply.tag, REPLY_BYTES);
        assert_eq!(reply.detail, 0);
        assert_eq!(reply.bytes.len, std::mem::size_of::<i128>());
        let bytes = unsafe { std::slice::from_raw_parts(reply.bytes.data, reply.bytes.len) };
        let bytes: [u8; 16] = bytes.try_into().expect("the response is one signed i128");
        let reading = i128::from_be_bytes(bytes);
        let before = i128::from_be_bytes(before.try_into().unwrap());
        let after = i128::from_be_bytes(after.try_into().unwrap());
        assert!(
            before <= reading && reading <= after,
            "raw wall reading {reading} lies outside its controlled \
             [{before}, {after}] window"
        );

        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        let [event] = context.effect_trace.as_slice() else {
            panic!("one raw dispatch must record exactly one event")
        };
        assert_eq!(event.operation, HostOpV1::ClockWallNow);
        assert_eq!(event.request, CanonicalRequestV1::ClockWallNow);
        assert_eq!(
            event.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Instant(bytes.to_vec()))
        );

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: durable invariant. An event keeps a copy of what its call
    /// wrote or read, so a run that nobody observes keeps none: not of a call, and
    /// not of a release at the end.
    #[cfg(target_os = "linux")]
    #[test]
    fn calls_and_releases_are_recorded_only_for_an_observation() {
        let directory =
            std::env::temp_dir().join(format!("ken-record-only-observed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("held"), b"held").unwrap();
        let root = crate::open_root(&crate::RootPath::new(&directory).unwrap()).unwrap();
        let leaf = crate::PathComponent::new(b"held").unwrap();
        for (initialized, expected) in [
            (context(&directory), &[][..]),
            (
                observed_context(&directory),
                &[HostOpV1::ClockWallNow, HostOpV1::ResourceRelease][..],
            ),
        ] {
            let request = UnitRequestV1 { reserved: 0 };
            let mut reply = std::mem::MaybeUninit::<HostReplyV1>::zeroed();
            let status = unsafe {
                ken_host_dispatch_v1(
                    initialized.context,
                    u64::from(HostOpV1::ClockWallNow as u16),
                    std::ptr::from_ref(&request).cast(),
                    std::mem::size_of::<UnitRequestV1>(),
                    reply.as_mut_ptr().cast(),
                )
            };
            assert_eq!(status, 0);
            let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
            let owner = crate::open_resource_at_v1(&root, &leaf, crate::OpenRequest::Read).unwrap();
            context
                .resources
                .insert_fs_handle_without_provenance_for_test(owner, crate::RightSet::METADATA);
            context.finalize_resources(false);
            let recorded: Vec<HostOpV1> = context
                .effect_trace
                .iter()
                .map(|event| event.operation)
                .collect();
            assert_eq!(recorded, expected);
            unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: normative compatibility vector. MEASURED: the private
    /// native dispatch entry receives its ProcessContext's revoked root grant
    /// and emits reply.error with the exact Revoked discriminator. CLAIMED:
    /// native and interpreter share the path-side Revoked projection. THE GAP:
    /// backend non-visitation is pinned at the semantic dispatcher seam, whose
    /// counted backend is not exposed by this raw ProcessHost entrypoint.
    #[cfg(target_os = "linux")]
    #[test]
    fn native_dispatch_projects_revoked_path_as_the_distinct_ioerror_tag() {
        let directory =
            std::env::temp_dir().join(format!("ken-revoked-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("shared"), b"readable").unwrap();
        let initialized = context(&directory);
        let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
        assert!(
            context
            .capabilities
            .resolve(context.capability)
            .unwrap()
                .revoke(&mut context.revocation)
        );

        let path = b"shared";
        let request = FsReadFileRequestV1 {
            capability: initialized.capability,
            path: SliceV1 {
                data: path.as_ptr(),
                len: path.len(),
            },
        };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context,
                u64::from(HostOpV1::FsReadFile as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<FsReadFileRequestV1>(),
                std::ptr::from_mut(&mut reply).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(reply.tag, REPLY_ERROR);
        assert_eq!(reply.detail, 11);
        assert_eq!(reply.bytes.len, 0);
        assert_eq!(reply.resource_error, ResourceErrorReplyV1::default());

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Promise class: normative compatibility vector. MEASURED: native raw
    /// entry projects a revoked child Target as reply.error detail 11 without
    /// signalling the child. CLAIMED: generated signal_child code decodes that
    /// detail using the shared resource/unit reply plan. GAP: checked source
    /// cannot revoke a grant, so no end-to-end source Revoked row exists.
    #[cfg(target_os = "linux")]
    #[test]
    fn native_dispatch_projects_revoked_child_signal_without_delivery() {
        use std::io::Read;

        let directory = std::env::temp_dir().join(format!(
            "ken-revoked-child-native-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = context(&directory);
        let token = {
            let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
            let provenance = context
                .capabilities
                .resolve(context.capability)
                .unwrap()
                .provenance_for_test();
            let mut plan = crate::SpawnPlanV1::new(b"/bin/sh".to_vec()).unwrap();
            for arg in [
                b"sh".as_slice(),
                b"-c".as_slice(),
                b"printf x; exec sleep 30".as_slice(),
            ] {
                plan.push_argument(arg.to_vec()).unwrap();
            }
            plan.set_stdio(1, crate::ChildStdioV1::Pipe).unwrap();
            let mut child = plan.spawn().unwrap();
            let mut ready = [0];
            std::fs::File::from(child.take_pipe(1).unwrap())
                .read_exact(&mut ready)
                .unwrap();
            assert_eq!(ready, [b'x']);
            let token = context.resources.insert_child_for_test(child, provenance);
            assert!(context.revocation.revoke(provenance));
            token
        };

        let request = ProcessSignalRequestV1 {
            child: token.erased_identity(),
            signal: 15,
        };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context,
                u64::from(HostOpV1::ProcessSignal as u16),
                std::ptr::from_ref(&request).cast(),
                std::mem::size_of::<ProcessSignalRequestV1>(),
                std::ptr::from_mut(&mut reply).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(reply.tag, REPLY_ERROR);
        assert_eq!(reply.detail, 11);
        let context = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
        let child = context.resources.child_for_test(token);
        assert!(
            !crate::process_v1::child_pidfd_exited_for_test(child, 250).unwrap(),
            "revoked signal reached the live child"
        );
        crate::test_support::wait_until_blocked(child.pid(), crate::test_support::Blocked::Sleep);
        child.send_signal(libc::SIGKILL).unwrap();
        assert_eq!(child.wait().unwrap(), crate::ChildExitV1::Signaled(9));
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// MEASURED: for each missing field, set_reply clears just its bit and
    /// slot, including when the reply is reused. CLAIMED: the native plane
    /// gets the same presence as the canonical reply. THE GAP: native
    /// construction consumes these catalog bits in its own lowering row.
    #[cfg(target_os = "linux")]
    #[test]
    fn abi_s4_reply_bits_and_zero_slots_follow_each_optional_field() {
        let root = std::env::temp_dir();
        let initialized = context(&root);
        let ctx = unsafe { &mut *initialized.context.cast::<ProcessContext>() };
        let mut reply = HostReplyV1 {
            tag: 0,
            detail: 0,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            effective_request: 0,
            resource_error: ResourceErrorReplyV1::default(),
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let full = crate::FileMetadataV1 {
            size: 13,
            kind: crate::FsNodeKindV1::Directory,
            mode: Some(0o641),
            links: Some(3),
            device_major: 14,
            device_minor: 15,
            inode: Some(16),
            modified: Some(-7),
            changed: Some(8),
            accessed: Some(9),
            born: Some(10),
            owner: Some(17),
            group: Some(18),
            blocks: Some(19),
            block_size: 20,
            special_major: Some(21),
            special_minor: Some(22),
        };
        let known = FileMetadataReplyV1 {
            present: 0xfff,
            size: 13,
            kind: 1,
            mode: 0o641,
            links: 3,
            device_major: 14,
            device_minor: 15,
            inode: 16,
            modified: (-7_i128).to_be_bytes(),
            changed: 8_i128.to_be_bytes(),
            accessed: 9_i128.to_be_bytes(),
            born: 10_i128.to_be_bytes(),
            owner: 17,
            group: 18,
            blocks: 19,
            block_size: 20,
            special_major: 21,
            special_minor: 22,
        };
        let put = |reply: &mut HostReplyV1, metadata, ctx: &mut ProcessContext| {
            set_reply(
                reply,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(metadata)),
                ctx,
            );
        };
        macro_rules! missing {
            ($field:ident, $bit:literal, $zero:expr) => {{
                put(&mut reply, full.clone(), ctx);
                assert_eq!(reply.metadata, known);
                let mut input = full.clone();
                input.$field = None;
                put(&mut reply, input, ctx);
                let mut expected = known;
                expected.present &= !$bit;
                expected.$field = $zero;
                assert_eq!(reply.metadata, expected, stringify!($field));
                assert_eq!(
                    (reply.tag, reply.detail, reply.bytes.len),
                    (REPLY_METADATA, 0, 0)
                );
            }};
        }
        missing!(mode, 1, 0);
        missing!(links, 2, 0);
        missing!(inode, 4, 0);
        missing!(modified, 8, [0; 16]);
        missing!(changed, 16, [0; 16]);
        missing!(accessed, 32, [0; 16]);
        missing!(born, 64, [0; 16]);
        missing!(owner, 128, 0);
        missing!(group, 256, 0);
        missing!(blocks, 512, 0);
        missing!(special_major, 1024, 0);
        missing!(special_minor, 2048, 0);
        unsafe { ken_host_invocation_v1_finish(initialized.context, 0) };
    }

    /// MEASURED: two successful write/metadata pairs separated by a monotonic
    /// deadline have strictly ordered mtime. CLAIMED: metadata reports the
    /// modification time, not a constant. THE GAP: the host clock and test
    /// filesystem must advance; a constant-time observation fails the same check.
    #[cfg(target_os = "linux")]
    #[test]
    fn abi_s4_modified_time_advances_after_deadline() {
        let root = std::env::temp_dir().join(format!("ken-abi-s4-mtime-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let initialized = context(&root);
        let path = b"modified.bin";
        let path_wire = || SliceV1 {
            data: path.as_ptr(),
            len: path.len(),
        };
        let write_and_observe = |payload: &[u8]| {
            let mut reply = HostReplyV1 {
                tag: 0,
                detail: 0,
                bytes: SliceV1 {
                    data: std::ptr::null(),
                    len: 0,
                },
                effective_request: 0,
                resource_error: ResourceErrorReplyV1::default(),
                metadata: FileMetadataReplyV1::default(),
                datagram: DatagramReceiptReplyV1::default(),
            };
            let write = FsWriteFileRequestV1 {
                capability: initialized.capability,
                path: path_wire(),
                create_policy: 1,
                bytes: SliceV1 {
                    data: payload.as_ptr(),
                    len: payload.len(),
                },
            };
            let meta = FsPathRequestV1 {
                capability: initialized.capability,
                path: path_wire(),
            };
            let dispatch = |op, request, size, reply: &mut HostReplyV1| unsafe {
                ken_host_dispatch_v1(
                    initialized.context,
                    op as u64,
                    request,
                    size,
                    std::ptr::from_mut(reply).cast(),
                )
            };
            assert_eq!(
                dispatch(
                    HostOpV1::FsWriteFile,
                    std::ptr::from_ref(&write).cast(),
                    std::mem::size_of_val(&write),
                    &mut reply
                ),
                0
            );
            assert_eq!(reply.tag, REPLY_UNIT);
            assert_eq!(
                dispatch(
                    HostOpV1::FsMetadata,
                    std::ptr::from_ref(&meta).cast(),
                    std::mem::size_of_val(&meta),
                    &mut reply
                ),
                0
            );
            assert_eq!(reply.tag, REPLY_METADATA);
            assert_eq!(reply.metadata.size, payload.len() as u64);
            assert_ne!(
                reply.metadata.present & METADATA_PRESENT_MODIFIED,
                0,
                "fixture supplies mtime"
            );
            i128::from_be_bytes(reply.metadata.modified)
        };
        let before = write_and_observe(b"before");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) {
            std::thread::sleep(remaining);
        }
        let after = write_and_observe(b"later payload");
        let advances = |(first, second): (i128, i128)| second > first;
        assert!(
            advances((before, after)),
            "modified time did not advance: {before} -> {after}"
        );
        assert!(
            !advances((before, before)),
            "constant-time negative control must fail"
        );
        unsafe { ken_host_invocation_v1_finish(initialized.context, 0) };
        std::fs::remove_dir_all(root).unwrap();
    }

    fn context(directory: &std::path::Path) -> HostInitResultV1 {
        context_with_observation(directory, b"")
    }

    /// A context that records its calls. The observation itself goes nowhere.
    fn observed_context(directory: &std::path::Path) -> HostInitResultV1 {
        context_with_observation(directory, b"/dev/null")
    }

    fn context_with_observation(
        directory: &std::path::Path,
        observation_path: &[u8],
    ) -> HostInitResultV1 {
        #[cfg(target_os = "linux")]
        let cwd = {
            use std::os::unix::ffi::OsStrExt;
            directory.as_os_str().as_bytes().to_vec()
        };
        #[cfg(not(target_os = "linux"))]
        let cwd = directory.to_string_lossy().as_bytes().to_vec();
        let mut result = HostInitResultV1 {
            context: std::ptr::null_mut(),
            capability: 0,
            plan_hash: 0,
        };
        let status = unsafe {
            ken_host_invocation_v1_init(
                cwd.as_ptr(),
                cwd.len(),
                1,
                std::ptr::null(),
                0,
                0,
                2,
                1,
                0,
                0,
                0,
                0,
                0,
                std::ptr::null(),
                0,
                1,
                crate::TARGET_ABI_MANIFEST_HASH.as_ptr(),
                crate::HOST_EFFECT_ABI_V1_HASH.as_ptr(),
                observation_path.as_ptr(),
                observation_path.len(),
                &mut result,
            )
        };
        assert_eq!(status, 0);
        assert_ne!(result.capability, 0);
        result
    }

    #[test]
    fn manifest_mismatch_fails_before_context_creation() {
        let mut wrong = crate::HOST_EFFECT_ABI_V1_HASH;
        wrong[0] ^= 1;
        let cwd = b".";
        let mut result = HostInitResultV1 {
            context: std::ptr::null_mut(),
            capability: 0,
            plan_hash: 0,
        };
        let status = unsafe {
            ken_host_invocation_v1_init(
                cwd.as_ptr(),
                cwd.len(),
                1,
                std::ptr::null(),
                0,
                0,
                2,
                1,
                0,
                0,
                0,
                0,
                0,
                std::ptr::null(),
                0,
                1,
                crate::TARGET_ABI_MANIFEST_HASH.as_ptr(),
                wrong.as_ptr(),
                std::ptr::null(),
                0,
                &mut result,
            )
        };
        assert_ne!(status, 0);
        assert!(result.context.is_null());
    }

    #[test]
    fn zero_plan_binding_clears_the_complete_init_result() {
        let cwd = b".";
        let mut result = HostInitResultV1 {
            context: usize::MAX as *mut c_void,
            capability: u64::MAX,
            plan_hash: u64::MAX,
        };
        let status = unsafe {
            ken_host_invocation_v1_init(
                cwd.as_ptr(),
                cwd.len(),
                1,
                std::ptr::null(),
                0,
                0,
                2,
                0,
                0,
                0,
                0,
                0,
                0,
                std::ptr::null(),
                0,
                1,
                crate::TARGET_ABI_MANIFEST_HASH.as_ptr(),
                crate::HOST_EFFECT_ABI_V1_HASH.as_ptr(),
                std::ptr::null(),
                0,
                &mut result,
            )
        };
        assert_ne!(status, 0);
        assert!(result.context.is_null());
        assert_eq!(result.capability, 0);
        assert_eq!(result.plan_hash, 0);
    }

    #[test]
    fn posture_failure_prevents_context_publication() {
        let root = RootPath::new(std::env::current_dir().unwrap()).unwrap();
        assert!(
            initialize_process_context(
            root,
            FsRootSpec::default(),
            SymlinkPolicy::NoFollow,
            AUTH_FULL_ACCESS,
            1,
            false,
            crate::NetScopeV1::default(),
            None,
            &[],
            Err(PostureErrorV1::HostPostureUnavailable),
            Some(EffectiveUidSnapshotV1::scripted(1000)),
        )
            .is_err()
        );
    }

    #[test]
    fn scripted_effective_uid_discriminates_the_native_startup_posture() {
        assert_eq!(
            establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(0)), false)
                .unwrap_err(),
            PostureErrorV1::RootExecutionDenied
        );
        assert!(
            establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(0)), true).is_ok()
        );
        assert!(
            establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(1000)), false).is_ok()
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn root_denial_writer_needs_no_live_process_context() {
        use std::os::unix::ffi::OsStrExt;

        let path =
            std::env::temp_dir().join(format!("ken-px14-root-denied-{}", std::process::id()));
        write_startup_terminal_observation(
            path.as_os_str().as_bytes(),
            17,
            1,
            crate::TerminalErrorV1::RootExecutionDenied,
        )
        .unwrap();
        let trace = crate::decode_linked_effect_trace(&std::fs::read(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(path);
        assert_eq!(trace.plan_hash, 17);
        assert_eq!(trace.terminal_value, 1);
        assert_eq!(
            trace.terminal_error,
            Some(crate::TerminalErrorV1::RootExecutionDenied)
        );
        assert!(trace.effect_trace.is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn scripted_home_failures_use_real_init_and_pre_context_terminal_writer() {
        use std::os::unix::ffi::OsStrExt;

        struct FailingLookup(crate::HomeRootResolutionFailureV1);
        impl crate::account_db_v1::AccountHomeLookupV1 for FailingLookup {
            fn resolve_effective_user_home(
                &self,
                uid: EffectiveUidSnapshotV1,
            ) -> Result<Vec<u8>, crate::HomeRootResolutionFailureV1> {
                assert_eq!(uid, EffectiveUidSnapshotV1::scripted(1000));
                Err(self.0.clone())
            }
        }

        let cwd = RootPath::new(std::env::current_dir().unwrap()).unwrap();
        for (index, failure) in [
            crate::HomeRootResolutionFailureV1::NoAccountRecord,
            crate::HomeRootResolutionFailureV1::AccountRecordTooLarge,
            crate::HomeRootResolutionFailureV1::AccountLookup(
                crate::IoErrorIdentityV1::PermissionDenied,
            ),
            crate::HomeRootResolutionFailureV1::InvalidAccountRecord,
            crate::HomeRootResolutionFailureV1::RootOpen(crate::IoErrorIdentityV1::NotFound),
            crate::HomeRootResolutionFailureV1::ScopeEscape,
            crate::HomeRootResolutionFailureV1::SymlinkDenied,
        ]
        .into_iter()
        .enumerate()
        {
            let error = match initialize_process_context_with_lookup(
                cwd.clone(),
                FsRootSpec::EffectiveUserHome(b"data".to_vec()),
                SymlinkPolicy::NoFollow,
                AUTH_FULL_ACCESS,
                31,
                false,
                crate::NetScopeV1::default(),
                None,
                &[],
                establish_process_posture_v1(Ok(EffectiveUidSnapshotV1::scripted(1000)), false),
                Some(EffectiveUidSnapshotV1::scripted(1000)),
                &FailingLookup(failure.clone()),
            ) {
                Err(error) => error,
                Ok(_) => panic!("scripted home failure unexpectedly initialized a context"),
            };
            assert!(matches!(
                error,
                ProcessContextInitError::Home(ref actual) if actual == &failure
            ));
            let path = std::env::temp_dir().join(format!(
                "ken-px16-home-failure-{}-{index}",
                std::process::id()
            ));
            write_startup_terminal_observation(
                path.as_os_str().as_bytes(),
                31,
                1,
                crate::TerminalErrorV1::HomeRootResolutionFailed(failure.clone()),
            )
            .unwrap();
            let trace = crate::decode_linked_effect_trace(&std::fs::read(&path).unwrap()).unwrap();
            std::fs::remove_file(path).unwrap();
            assert_eq!(trace.plan_hash, 31);
            assert_eq!(trace.terminal_value, 1);
            assert_eq!(
                trace.terminal_error,
                Some(crate::TerminalErrorV1::HomeRootResolutionFailed(failure))
            );
            assert!(trace.effect_trace.is_empty());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn scripted_home_success_mints_only_after_one_real_resolution() {
        use std::cell::Cell;
        use std::os::unix::ffi::OsStrExt;
        use std::rc::Rc;

        struct Lookup {
            uid: EffectiveUidSnapshotV1,
            home: Vec<u8>,
            calls: Rc<Cell<usize>>,
        }
        impl crate::account_db_v1::AccountHomeLookupV1 for Lookup {
            fn resolve_effective_user_home(
                &self,
                uid: EffectiveUidSnapshotV1,
            ) -> Result<Vec<u8>, crate::HomeRootResolutionFailureV1> {
                assert_eq!(uid, self.uid);
                self.calls.set(self.calls.get() + 1);
                Ok(self.home.clone())
            }
        }

        let parent =
            std::env::temp_dir().join(format!("ken-px16-init-success-{}", std::process::id()));
        let cwd = parent.join("cwd");
        let home = parent.join("account-home");
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data/value"), b"resolved").unwrap();
        let uid = EffectiveUidSnapshotV1::scripted(1000);
        let calls = Rc::new(Cell::new(0));
        let context = initialize_process_context_with_lookup(
            RootPath::new(&cwd).unwrap(),
            FsRootSpec::EffectiveUserHome(b"data".to_vec()),
            SymlinkPolicy::NoFollow,
            AUTH_FULL_ACCESS,
            41,
            false,
            crate::NetScopeV1::default(),
            None,
            &[],
            establish_process_posture_v1(Ok(uid), false),
            Some(uid),
            &Lookup {
                uid,
                home: home.as_os_str().as_bytes().to_vec(),
                calls: calls.clone(),
            },
        )
        .unwrap();
        assert_eq!(calls.get(), 1);
        let grant = context.capabilities.resolve(context.capability).unwrap();
        let crate::FsHandle::Posix(root) = &grant.capability.scope().root else {
            panic!("home capability must retain only a descriptor")
        };
        let value = crate::open_at(
            root,
            &PathComponent::new(b"value").unwrap(),
            OpenRequest::Read,
        )
        .unwrap();
        assert_eq!(crate::read(&value).unwrap(), b"resolved");
        drop(context);
        std::fs::remove_dir_all(parent).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn full_native_init_uses_only_the_scripted_observer_seam() {
        use std::os::unix::ffi::OsStrExt;

        let cwd = b".";
        let observation_path = std::env::temp_dir().join(format!(
            "ken-px14-native-init-denied-{}",
            std::process::id()
        ));
        let observation_bytes = observation_path.as_os_str().as_bytes();
        let mut denied = HostInitResultV1 {
            context: usize::MAX as *mut c_void,
            capability: u64::MAX,
            plan_hash: u64::MAX,
        };
        let status = with_scripted_effective_uid_v1(0, || unsafe {
            ken_host_invocation_v1_init(
                cwd.as_ptr(),
                cwd.len(),
                1,
                std::ptr::null(),
                0,
                0,
                2,
                19,
                0,
                0,
                0,
                0,
                0,
                std::ptr::null(),
                0,
                1,
                crate::TARGET_ABI_MANIFEST_HASH.as_ptr(),
                crate::HOST_EFFECT_ABI_V1_HASH.as_ptr(),
                observation_bytes.as_ptr(),
                observation_bytes.len(),
                &mut denied,
            )
        });
        assert_eq!(status, 1);
        assert!(denied.context.is_null());
        assert_eq!(denied.capability, 0);
        assert_eq!(denied.plan_hash, 0);
        let trace =
            crate::decode_linked_effect_trace(&std::fs::read(&observation_path).unwrap()).unwrap();
        let _ = std::fs::remove_file(observation_path);
        assert_eq!(
            trace.terminal_error,
            Some(crate::TerminalErrorV1::RootExecutionDenied)
        );
        assert!(trace.effect_trace.is_empty());

        let mut allowed = HostInitResultV1 {
            context: std::ptr::null_mut(),
            capability: 0,
            plan_hash: 0,
        };
        let status = with_scripted_effective_uid_v1(0, || unsafe {
            ken_host_invocation_v1_init(
                cwd.as_ptr(),
                cwd.len(),
                1,
                std::ptr::null(),
                0,
                0,
                2,
                19,
                1,
                0,
                0,
                0,
                0,
                std::ptr::null(),
                0,
                1,
                crate::TARGET_ABI_MANIFEST_HASH.as_ptr(),
                crate::HOST_EFFECT_ABI_V1_HASH.as_ptr(),
                std::ptr::null(),
                0,
                &mut allowed,
            )
        });
        assert_eq!(status, 0);
        assert!(!allowed.context.is_null());
        unsafe { ken_host_invocation_v1_destroy(allowed.context) };
    }

    #[test]
    fn wrong_generation_is_capability_denied_before_filesystem_access() {
        let directory =
            std::env::temp_dir().join(format!("ken-px5-malformed-token-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = observed_context(&directory);
        assert!(!initialized.context.is_null());
        let path = b"must-not-be-read";
        let request = FsReadFileRequestV1 {
            capability: 2_u64 << 32,
            path: SliceV1 {
                data: path.as_ptr(),
                len: path.len(),
            },
        };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                HostOpV1::FsReadFile as u64,
                (&request as *const FsReadFileRequestV1).cast(),
                std::mem::size_of::<FsReadFileRequestV1>(),
                (&mut reply as *mut HostReplyV1).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(reply.tag, REPLY_ERROR);
        assert_eq!(reply.detail, 2);
        assert!(!directory.join("must-not-be-read").exists());
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        let [event] = context.effect_trace.as_slice() else {
            panic!("one denied dispatch must emit exactly one event")
        };
        assert_eq!(event.capability, None);
        assert!(matches!(
            &event.outcome,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::File(crate::FileErrorIdentityV1 {
                cause: FileErrorCauseV1::Capability(crate::CapabilityDeniedV1::MalformedCapability),
                ..
            }))
        ));
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        let _ = std::fs::remove_dir_all(directory);
    }

    /// Durable invariant (`PX8-ERRID-SCOPE` D1 / AC-1 through AC-3): a
    /// well-formed native positioned request whose resource token names a
    /// future generation reaches the production resource resolver and is
    /// reified as the wire/ABI `MalformedResource` identity, not as a terminal
    /// ABI-decode failure or a progress reply.
    ///
    /// MEASURED: `ken_host_dispatch_v1` accepts the request, records an
    /// `FsReadAt` event whose outcome is `MalformedResource`, and writes wire
    /// resource-error code 1. CLAIMED: malformed-resource resolution is a
    /// production-reaching PX8 error arm. THE GAP: the token must enter through
    /// the native ABI boundary and be derived from a live inventory token, so
    /// this does not forge a checked Ken resource value or freeze a literal
    /// slot index.
    #[test]
    fn positioned_future_generation_reifies_malformed_resource() {
        let directory = std::env::temp_dir().join(format!(
            "ken-px8-errid-scope-malformed-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = observed_context(&directory);

        let allocate = BufferAllocateRequestV1 { capacity: 1 };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                HostOpV1::BufferAllocate as u64,
                (&allocate as *const BufferAllocateRequestV1).cast(),
                std::mem::size_of::<BufferAllocateRequestV1>(),
                (&mut reply as *mut HostReplyV1).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(reply.tag, REPLY_RESOURCE);
        let live_buffer = crate::ResourceTokenV1::from_erased_identity(reply.detail);
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        context
            .resources
            .identity(live_buffer)
            .expect("the witness starts from the live resource inventory");

        let generation_stride = 1_u64 << u32::BITS;
        let future_generation = live_buffer
            .erased_identity()
            .checked_add(generation_stride)
            .expect("the live token admits a derived future generation");
        let request = FsPositionedRequestV1 {
            file: future_generation,
            buffer: live_buffer.erased_identity(),
            file_offset: 0,
            buffer_start: 0,
            length: 1,
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                HostOpV1::FsReadAt as u64,
                (&request as *const FsPositionedRequestV1).cast(),
                std::mem::size_of::<FsPositionedRequestV1>(),
                (&mut reply as *mut HostReplyV1).cast(),
            )
        };
        assert_eq!(status, 0, "the ABI envelope is valid and reaches dispatch");
        assert_eq!(reply.tag, REPLY_RESOURCE_ERROR, "no progress is reified");
        assert_eq!(
            decode_resource_error_reply(reply.detail, reply.resource_error),
            Some(crate::ResourceErrorV1::MalformedResource)
        );

        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        let event = context
            .effect_trace
            .last()
            .expect("positioned event recorded");
        assert_eq!(event.operation, HostOpV1::FsReadAt);
        assert!(event.resource_bindings.is_empty());
        assert_eq!(
            event.outcome,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Resource(
                crate::ResourceErrorV1::MalformedResource
            ))
        );

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        let _ = std::fs::remove_dir_all(directory);
    }

    /// Promise class: durable invariant (38 §1.9). MEASURED: an allocated
    /// Mapping token mutated to a future generation reaches host dispatch and
    /// produces MalformedResource in both the wire reply and the effect trace.
    /// CLAIMED: malformed Mapping tokens retain their exact error identity at
    /// the native ABI boundary. THE GAP: checked Ken cannot manufacture such a
    /// token; this tests the host boundary directly.
    #[test]
    fn mapping_future_generation_reifies_malformed_resource() {
        let directory =
            std::env::temp_dir().join(format!("ken-mapping-malformed-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = observed_context(&directory);
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let allocate = MappingAllocateRequestV1 {
            length: 8,
            protection: 1,
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                HostOpV1::MappingAllocate as u64,
                (&allocate as *const MappingAllocateRequestV1).cast(),
                std::mem::size_of::<MappingAllocateRequestV1>(),
                (&mut reply as *mut HostReplyV1).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(reply.tag, REPLY_RESOURCE);
        let live = crate::ResourceTokenV1::from_erased_identity(reply.detail);
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        context
            .resources
            .identity(live)
            .expect("live Mapping token");
        let future = live
            .erased_identity()
            .checked_add(1_u64 << u32::BITS)
            .expect("derived future generation");
        let read = MappingReadViewRequestV1 {
            resource: future,
            start: 0,
            length: 1,
            span_origin: future,
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                HostOpV1::MappingReadView as u64,
                (&read as *const MappingReadViewRequestV1).cast(),
                std::mem::size_of::<MappingReadViewRequestV1>(),
                (&mut reply as *mut HostReplyV1).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(reply.tag, REPLY_RESOURCE_ERROR);
        assert_eq!(
            decode_resource_error_reply(reply.detail, reply.resource_error),
            Some(crate::ResourceErrorV1::MalformedResource)
        );
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        let event = context.effect_trace.last().expect("view event recorded");
        assert_eq!(event.operation, HostOpV1::MappingReadView);
        assert_eq!(
            event.outcome,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Resource(
                crate::ResourceErrorV1::MalformedResource
            ))
        );
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        let _ = std::fs::remove_dir_all(directory);
    }

    /// Promise class: durable invariant (38 §1.9). MEASURED: native errno
    /// ENOMEM becomes AllocationFailed, while other I/O failures retain their
    /// identity. CLAIMED: ProcessHost's mapping error composition preserves
    /// the exact typed distinction. THE GAP: dispatch propagation is tested
    /// independently with an injected backend failure.
    #[cfg(target_os = "linux")]
    #[test]
    fn map_anonymous_error_classifies_enomem_without_collapsing_io() {
        assert_eq!(
            map_anonymous_error_v1(IoErrorIdentityV1::Other(libc::ENOMEM)),
            crate::SemanticErrorV1::Resource(crate::ResourceErrorV1::AllocationFailed),
        );
        assert_eq!(
            map_anonymous_error_v1(IoErrorIdentityV1::Other(5)),
            crate::SemanticErrorV1::Io(IoErrorIdentityV1::Other(5)),
        );
        assert_eq!(
            map_anonymous_error_v1(IoErrorIdentityV1::InvalidInput),
            crate::SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput),
        );
    }

    /// Promise class: normative compatibility vector.
    ///
    /// MEASURED: what the decoder makes of a request for times: every kind of time in
    /// each place, a given time of one and of two limbs and either sign, the first and
    /// the last count of 128 signed bits and one more, and each word that means nothing,
    /// a nonzero unused one among them. CLAIMED: the four words of a time arrive as the
    /// count that they stand for or as no request. THE GAP: that the compiler emits these
    /// words is shown by `cat_rt_fs_set_times`.
    #[test]
    fn the_words_of_a_time_are_decoded_and_bounded() {
        use crate::FileTimeV1::{At, Now, OutOfRange, Unchanged};
        let path = b"f";
        let decoded = |accessed: [u64; 4], modified: [u64; 4], entry: u64| {
            let wire = |[kind, negative, low, high]: [u64; 4]| FileTimeWireV1 {
                kind,
                negative,
                low,
                high,
            };
            let request = FsSetTimesRequestV1 {
                capability: 1,
                path: SliceV1 {
                    data: path.as_ptr(),
                    len: path.len(),
                },
                accessed: wire(accessed),
                modified: wire(modified),
                entry,
            };
            let size = std::mem::size_of::<FsSetTimesRequestV1>();
            let request = std::ptr::from_ref(&request).cast();
            // SAFETY: the record and the slice in it live through the call.
            match unsafe { decode_native_request_v1(HostOpV1::FsSetTimes, request, size) } {
                Ok((
                    _,
                    _,
                    CanonicalRequestV1::FsSetTimes {
                        path,
                        accessed,
                        modified,
                        entry,
                    },
                )) => {
                    assert_eq!(path, b"f");
                    Some((accessed, modified, entry))
                }
                Ok(other) => panic!("another request: {:?}", other.2),
                Err(status) => {
                    assert_eq!(status, -1);
                    None
                }
            }
        };
        let at = |seconds, nanoseconds| At {
            seconds,
            nanoseconds,
        };
        let now = [1, 0, 0, 0];
        const TOP: u64 = 1 << 63;
        for (words, time) in [
            ([0, 0, 0, 0], Some(Unchanged)),
            (now, Some(Now)),
            ([2, 0, 0, 0], Some(at(0, 0))),
            ([2, 0, 7, 0], Some(at(0, 7))),
            ([2, 1, 1, 0], Some(at(-1, 999_999_999))),
            (
                [2, 0, 1_000_000_000, 1],
                Some(at(18_446_744_074, 709_551_616)),
            ),
            (
                [2, 1, 1_000_000_000, 1],
                Some(at(-18_446_744_075, 290_448_384)),
            ),
            // The ends of 128 signed bits, and one more.
            ([2, 0, u64::MAX, TOP - 1], Some(OutOfRange)),
            ([2, 0, 0, TOP], Some(OutOfRange)),
            ([2, 1, 0, TOP], Some(OutOfRange)),
            ([2, 1, 1, TOP], Some(OutOfRange)),
            ([3, 0, 0, 0], Some(OutOfRange)),
            ([4, 0, 0, 0], None),
            ([2, 2, 1, 0], None),
            ([0, 1, 0, 0], None),
            ([0, 0, 1, 0], None),
            ([1, 0, 0, 1], None),
            ([3, 0, 1, 0], None),
        ] {
            let first = time.map(|time| (time, Now, false));
            let second = time.map(|time| (Now, time, true));
            assert_eq!(decoded(words, now, 0), first, "accessed {words:?}");
            assert_eq!(decoded(now, words, 1), second, "modified {words:?}");
        }
        assert_eq!(decoded(now, now, 2), None, "a third word for the entry");
    }

    /// Promise class: normative compatibility vector.
    ///
    /// MEASURED: what the decoder makes of a request for an owner: every kind of number in
    /// each place, both ends of the range and the first number past it, and each pair of
    /// words that means nothing, and a third word for `entry`. CLAIMED: the two words of a
    /// number arrive as that number, as one that is out of range, or as no request. THE
    /// GAP: that the compiler emits these words is shown by `cat_rt_fs_change_owner`.
    #[test]
    fn the_words_of_an_owner_are_decoded_and_bounded() {
        use crate::OwnerNumberV1::{Number, OutOfRange, Unchanged};
        let id = |number| Number(crate::OwnerIdV1::new(number).unwrap());
        let path = b"f";
        let decoded = |owner: [u64; 2], group: [u64; 2], entry: u64| {
            let request = FsChangeOwnerRequestV1 {
                capability: 1,
                path: SliceV1 {
                    data: path.as_ptr(),
                    len: path.len(),
                },
                owner: owner[0],
                owner_kind: owner[1],
                group: group[0],
                group_kind: group[1],
                entry,
            };
            let size = std::mem::size_of::<FsChangeOwnerRequestV1>();
            let request = std::ptr::from_ref(&request).cast();
            // SAFETY: the record and the slice in it live through the call.
            match unsafe { decode_native_request_v1(HostOpV1::FsChangeOwner, request, size) } {
                Ok((
                    _,
                    _,
                    CanonicalRequestV1::FsChangeOwner {
                        path,
                        owner,
                        group,
                        entry,
                    },
                )) => {
                    assert_eq!(path, b"f");
                    Some((owner, group, entry))
                }
                Ok(other) => panic!("another request: {:?}", other.2),
                Err(status) => {
                    assert_eq!(status, -1);
                    None
                }
            }
        };
        for (words, number) in [
            ([0, 0], Some(Unchanged)),
            ([0, 1], Some(OutOfRange)),
            ([0, 2], Some(id(0))),
            ([4_294_967_294, 2], Some(id(4_294_967_294))),
            ([4_294_967_295, 2], Some(OutOfRange)),
            ([u64::MAX, 2], Some(OutOfRange)),
            ([1, 0], None),
            ([1, 1], None),
            ([0, 3], None),
        ] {
            let first = number.map(|number| (number, id(7), false));
            let second = number.map(|number| (id(7), number, true));
            assert_eq!(decoded(words, [7, 2], 0), first, "owner {words:?}");
            assert_eq!(decoded([7, 2], words, 1), second, "group {words:?}");
        }
        assert_eq!(decoded([0, 0], [0, 0], 2), None, "a third word for the entry");
    }

    /// Promise class: durable invariant. MEASURED: what the decoder makes of the
    /// `entry` word of a mode change for 0, 1, 2 and the largest word. CLAIMED: a
    /// word that is no `Bool` never picks one of the two operations. THE GAP: the
    /// words that generated code writes are covered by the two-lane rows.
    #[test]
    fn a_mode_change_takes_only_a_bool_for_entry() {
        let path = b"f";
        for (word, expected) in [(0, Ok(false)), (1, Ok(true)), (2, Err(-1)), (u64::MAX, Err(-1))] {
            let request = FsChangeModeRequestV1 {
                capability: 0,
                path: SliceV1 {
                    data: path.as_ptr(),
                    len: path.len(),
                },
                mode: 0o600,
                entry: word,
            };
            let decoded = unsafe {
                decode_native_request_v1(
                    HostOpV1::FsChangeMode,
                    (&request as *const FsChangeModeRequestV1).cast(),
                    std::mem::size_of::<FsChangeModeRequestV1>(),
                )
            };
            let entry = decoded.map(|(_, _, request)| match request {
                CanonicalRequestV1::FsChangeMode { entry, .. } => entry,
                other => panic!("another request: {other:?}"),
            });
            assert_eq!(entry, expected, "word {word}");
        }
    }

    /// Promise class: normative compatibility vector.
    ///
    /// MEASURED: what the decoder makes of each word for a create policy, an open mode and
    /// the flag of a directory, up to the first one that means nothing. CLAIMED: a native
    /// program's private creation arrives as one, and no word is taken for another. THE
    /// GAP: that the compiler emits these words is shown by
    /// `cat_rt_fs_create_private_entry`.
    #[test]
    fn the_words_of_a_creation_are_decoded_and_bounded() {
        use crate::FsOpenModeV1::{Metadata, Read, WriteCreate, WriteExisting};
        use CreatePolicyV1::{CreateNew, CreateNewPrivate, CreateOrKeep, CreateOrTruncate};
        fn decoded<R>(op: HostOpV1, request: &R) -> Option<CanonicalRequestV1> {
            let size = std::mem::size_of::<R>();
            let request = std::ptr::from_ref(request).cast();
            // SAFETY: the record and the slices in it live through the call.
            unsafe { decode_native_request_v1(op, request, size) }
                .ok()
                .map(|(_, _, request)| request)
        }
        let slice = |bytes: &'static [u8]| SliceV1 {
            data: bytes.as_ptr(),
            len: bytes.len(),
        };
        let policies = [CreateNew, CreateOrTruncate, CreateOrKeep, CreateNewPrivate];
        for (word, policy) in (0..).zip(policies.map(Some).into_iter().chain([None])) {
            let request = FsWriteFileRequestV1 {
                capability: 1,
                path: slice(b"f"),
                create_policy: word,
                bytes: slice(b"x"),
            };
            let expected = policy.map(|create_policy| CanonicalRequestV1::FsWriteFile {
                path: b"f".to_vec(),
                create_policy,
                bytes: b"x".to_vec(),
            });
            assert_eq!(decoded(HostOpV1::FsWriteFile, &request), expected, "{word}");
        }
        let modes = [
            Read,
            Metadata,
            WriteCreate(CreateNew),
            WriteCreate(CreateOrTruncate),
            WriteCreate(CreateOrKeep),
            WriteExisting,
            WriteCreate(CreateNewPrivate),
        ];
        for (word, mode) in (0..).zip(modes.map(Some).into_iter().chain([None])) {
            let request = FsOpenRequestV1 {
                capability: 1,
                path: slice(b"f"),
                mode: word,
            };
            let expected = mode.map(|mode| CanonicalRequestV1::FsOpen {
                path: b"f".to_vec(),
                mode,
            });
            assert_eq!(decoded(HostOpV1::FsOpen, &request), expected, "{word}");
        }
        for (word, private) in (0..).zip([Some(false), Some(true), None]) {
            let request = FsCreateDirectoryRequestV1 {
                capability: 1,
                path: slice(b"d"),
                private: word,
            };
            let expected = private.map(|private| CanonicalRequestV1::FsCreateDirectory {
                path: b"d".to_vec(),
                private,
            });
            let request = decoded(HostOpV1::FsCreateDirectory, &request);
            assert_eq!(request, expected, "{word}");
        }
    }

    #[test]
    fn change_mode_rejects_file_type_bits_before_dispatch() {
        let directory =
            std::env::temp_dir().join(format!("ken-px13-invalid-mode-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("mode.bin"), b"retained").unwrap();
        let initialized = observed_context(&directory);
        assert!(!initialized.context.is_null());
        let path = b"mode.bin";
        let request = FsChangeModeRequestV1 {
            capability: initialized.capability,
            path: SliceV1 {
                data: path.as_ptr(),
                len: path.len(),
            },
            mode: 0o10000,
            entry: 0,
        };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                HostOpV1::FsChangeMode as u64,
                (&request as *const FsChangeModeRequestV1).cast(),
                std::mem::size_of::<FsChangeModeRequestV1>(),
                (&mut reply as *mut HostReplyV1).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(reply.tag, REPLY_ERROR);
        assert_eq!(reply.detail, io_error_tag(IoErrorIdentityV1::InvalidInput));
        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        assert!(context.effect_trace.is_empty());
        assert_eq!(
            std::fs::read(directory.join("mode.bin")).unwrap(),
            b"retained"
        );
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        let _ = std::fs::remove_dir_all(directory);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn abi_s6_d5a_native_anonymous_mapping_matches_in_process_semantics() {
        struct InProcessMappingBackend;

        impl HostEffectBackendV1 for InProcessMappingBackend {
            fn console_write(
                &mut self,
                _: ConsoleStreamV1,
                _: &[u8],
            ) -> Result<(), IoErrorIdentityV1> {
                unreachable!()
            }

            fn console_flush(&mut self, _: ConsoleStreamV1) -> Result<(), IoErrorIdentityV1> {
                unreachable!()
            }

            fn console_is_terminal(&mut self, _: ConsoleStreamV1) -> bool {
                unreachable!()
            }

            fn fs_read_file(
                &mut self,
                _: &CapabilityGrantV1,
                _: &[u8],
            ) -> Result<Vec<u8>, FileErrorCauseV1> {
                unreachable!()
            }

            fn fs_write_file(
                &mut self,
                _: &CapabilityGrantV1,
                _: &[u8],
                _: CreatePolicyV1,
                _: &[u8],
            ) -> Result<(), FileErrorCauseV1> {
                unreachable!()
            }

            fn resource_map_anonymous(
                &mut self,
                length: u64,
                protection: crate::MappingProtectionV1,
            ) -> Result<crate::MappingRegionV1, crate::SemanticErrorV1> {
                crate::MappingRegionV1::try_new_anonymous(length, protection)
                    .map_err(crate::SemanticErrorV1::Resource)
            }

            fn resource_unmap(
                &mut self,
                region: crate::MappingRegionV1,
            ) -> Result<(), IoErrorIdentityV1> {
                region.release_in_process()
            }
        }

        let directory = std::env::temp_dir().join(format!(
            "ken-abi-s6-d5a-native-mapping-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let initialized = observed_context(&directory);
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let dispatch = |operation, request: *const c_void, size, reply: &mut HostReplyV1| unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                operation as u64,
                request,
                size,
                (reply as *mut HostReplyV1).cast(),
            )
        };

        let allocate = MappingAllocateRequestV1 {
            length: 8,
            protection: 1,
        };
        assert_eq!(
            dispatch(
                HostOpV1::MappingAllocate,
                (&allocate as *const MappingAllocateRequestV1).cast(),
                std::mem::size_of::<MappingAllocateRequestV1>(),
                &mut reply,
            ),
            0
        );
        assert_eq!(reply.tag, REPLY_RESOURCE);
        let resource = reply.detail;
        let token = crate::ResourceTokenV1::from_erased_identity(resource);
        let context_ref = unsafe { &*initialized.context.cast::<ProcessContext>() };
        let (region, _) = context_ref
            .resources
            .resolve_mapping(token, crate::RightSet::READ)
            .expect("native mapped region resolves only through its opaque token");
        assert!(region.is_native_mapped(), "ProcessHost must own mmap pages");
        assert_eq!(
            format!("{region:?}"),
            "MappingRegionV1 { length: 8, backing: Anonymous, protection: Writable }",
            "the host-private mapped backing must not format or return its address"
        );

        let bytes = b"map";
        let write = MappingWriteViewRequestV1 {
            resource,
            start: 2,
            bytes: SliceV1 {
                data: bytes.as_ptr(),
                len: bytes.len(),
            },
            span_origin: resource,
        };
        assert_eq!(
            dispatch(
                HostOpV1::MappingWriteView,
                (&write as *const MappingWriteViewRequestV1).cast(),
                std::mem::size_of::<MappingWriteViewRequestV1>(),
                &mut reply,
            ),
            0
        );
        assert_eq!(reply.tag, REPLY_UNIT);

        let read = MappingReadViewRequestV1 {
            resource,
            start: 2,
            length: 3,
            span_origin: resource,
        };
        assert_eq!(
            dispatch(
                HostOpV1::MappingReadView,
                (&read as *const MappingReadViewRequestV1).cast(),
                std::mem::size_of::<MappingReadViewRequestV1>(),
                &mut reply,
            ),
            0
        );
        assert_eq!(reply.tag, REPLY_BYTES);
        let native_bytes = unsafe { borrowed_slice(&reply.bytes) }
            .expect("native copied-byte reply")
            .to_vec();
        assert_eq!(native_bytes, b"map");

        let outside = MappingReadViewRequestV1 {
            resource,
            start: 7,
            length: 2,
            span_origin: resource,
        };
        assert_eq!(
            dispatch(
                HostOpV1::MappingReadView,
                (&outside as *const MappingReadViewRequestV1).cast(),
                std::mem::size_of::<MappingReadViewRequestV1>(),
                &mut reply,
            ),
            0
        );
        assert_eq!(reply.tag, REPLY_RESOURCE_ERROR);
        assert_eq!(reply.detail, 7, "InvalidBounds keeps its frozen identity");

        let release = ResourceRequestV1 { resource };
        assert_eq!(
            dispatch(
                HostOpV1::ResourceRelease,
                (&release as *const ResourceRequestV1).cast(),
                std::mem::size_of::<ResourceRequestV1>(),
                &mut reply,
            ),
            0
        );
        assert_eq!(reply.tag, REPLY_UNIT);
        assert_eq!(
            dispatch(
                HostOpV1::MappingReadView,
                (&read as *const MappingReadViewRequestV1).cast(),
                std::mem::size_of::<MappingReadViewRequestV1>(),
                &mut reply,
            ),
            0
        );
        assert_eq!(reply.tag, REPLY_RESOURCE_ERROR);
        assert_eq!(reply.detail, 0, "released mapping is Closed");

        let over_limit = MappingAllocateRequestV1 {
            length: crate::DEFAULT_BUFFER_LIMITS_V1.per_mapping_max_capacity + 1,
            protection: 0,
        };
        assert_eq!(
            dispatch(
                HostOpV1::MappingAllocate,
                (&over_limit as *const MappingAllocateRequestV1).cast(),
                std::mem::size_of::<MappingAllocateRequestV1>(),
                &mut reply,
            ),
            0
        );
        assert_eq!(reply.tag, REPLY_RESOURCE_ERROR);
        assert_eq!(
            reply.detail, 10,
            "MappingLimit is live on native allocation"
        );

        let native_trace = unsafe { &*initialized.context.cast::<ProcessContext>() }
            .effect_trace
            .clone();

        let capabilities = crate::CapabilityTableV1::default();
        let revocation = crate::RevocationDomain::default();
        let mut resources = crate::ResourceTableV1::default();
        let mut backend = InProcessMappingBackend;
        let mut model_trace = Vec::new();
        let mut model_resource = None;
        let model_calls = [
            (
                HostOpV1::MappingAllocate,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::MappingAllocate {
                    length: 8,
                    protection: crate::MappingProtectionV1::Writable,
                },
            ),
            (
                HostOpV1::MappingWriteView,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::MappingWriteView {
                    start: 2,
                    bytes: b"map".to_vec(),
                },
            ),
            (
                HostOpV1::MappingReadView,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::MappingReadView {
                    start: 2,
                    length: 3,
                },
            ),
            (
                HostOpV1::MappingReadView,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::MappingReadView {
                    start: 7,
                    length: 2,
                },
            ),
            (
                HostOpV1::ResourceRelease,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::ResourceRelease,
            ),
            (
                HostOpV1::MappingReadView,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::MappingReadView {
                    start: 2,
                    length: 3,
                },
            ),
            (
                HostOpV1::MappingAllocate,
                crate::ResourceInputsV1::None,
                CanonicalRequestV1::MappingAllocate {
                    length: crate::DEFAULT_BUFFER_LIMITS_V1.per_mapping_max_capacity + 1,
                    protection: crate::MappingProtectionV1::ReadOnly,
                },
            ),
        ];
        for (operation, _, request) in model_calls {
            let inputs = match operation {
                HostOpV1::MappingWriteView | HostOpV1::MappingReadView => {
                    let target = model_resource.expect("model mapping was acquired");
                    crate::ResourceInputsV1::MappingSpanTarget {
                        target,
                        span_origin: target,
                    }
                }
                HostOpV1::ResourceRelease => crate::ResourceInputsV1::Target(
                    model_resource.expect("model mapping was acquired"),
                ),
                _ => crate::ResourceInputsV1::None,
            };
            let model_reply = crate::dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                None,
                inputs,
                &request,
            )
            .expect("in-process mapping model dispatch");
            if operation == HostOpV1::MappingAllocate && model_resource.is_none() {
                model_resource = model_reply.resource_token;
            }
            crate::append_dispatch_events(&mut model_trace, operation, request, &model_reply);
        }
        assert_eq!(native_trace, model_trace);

        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn native_resource_open_metadata_release_and_stale_use_share_one_real_context() {
        let directory =
            std::env::temp_dir().join(format!("ken-px7r-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("held.bin"), b"held-resource").unwrap();
        let initialized = observed_context(&directory);
        let path = b"held.bin";
        let open = FsOpenRequestV1 {
            capability: initialized.capability,
            path: SliceV1 {
                data: path.as_ptr(),
                len: path.len(),
            },
            mode: 1,
        };
        let mut reply = HostReplyV1 {
            tag: u64::MAX,
            detail: u64::MAX,
            bytes: SliceV1 {
                data: std::ptr::null(),
                len: 0,
            },
            resource_error: ResourceErrorReplyV1::default(),
            effective_request: u64::MAX,
            metadata: FileMetadataReplyV1::default(),
            datagram: DatagramReceiptReplyV1::default(),
        };
        let status = unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                HostOpV1::FsOpen as u64,
                (&open as *const FsOpenRequestV1).cast(),
                std::mem::size_of::<FsOpenRequestV1>(),
                (&mut reply as *mut HostReplyV1).cast(),
            )
        };
        assert_eq!(status, 0);
        assert_eq!(reply.tag, REPLY_RESOURCE);
        let resource = reply.detail;

        let request = ResourceRequestV1 { resource };
        let dispatch_resource = |operation, reply: &mut HostReplyV1| unsafe {
            ken_host_dispatch_v1(
                initialized.context.cast_const(),
                operation as u64,
                (&request as *const ResourceRequestV1).cast(),
                std::mem::size_of::<ResourceRequestV1>(),
                (reply as *mut HostReplyV1).cast(),
            )
        };
        assert_eq!(dispatch_resource(HostOpV1::FsHandleMetadata, &mut reply), 0);
        assert_eq!(reply.tag, REPLY_METADATA);
        assert_eq!(reply.detail, 0);
        assert_eq!(reply.metadata.size, 13);
        assert_eq!(dispatch_resource(HostOpV1::ResourceRelease, &mut reply), 0);
        assert_eq!(reply.tag, REPLY_UNIT);
        assert_eq!(dispatch_resource(HostOpV1::FsHandleMetadata, &mut reply), 0);
        assert_eq!(reply.tag, REPLY_RESOURCE_ERROR);
        assert_eq!(reply.detail, 0);
        assert_eq!(reply.resource_error, ResourceErrorReplyV1::default());

        let context = unsafe { &*initialized.context.cast::<ProcessContext>() };
        assert_eq!(context.effect_trace.len(), 4);
        assert!(context.effect_trace[..3].iter().all(|event| {
            event.resource_bindings
                == vec![(
                    crate::ResourceBindingRole::Target,
                    crate::ResourceTraceIdentityV1(1),
                )]
        }));
        assert!(context.effect_trace[3].resource_bindings.is_empty());
        assert!(matches!(
            context.effect_trace[3].outcome,
            CanonicalOutcomeV1::Error(crate::SemanticErrorV1::Resource(
                crate::ResourceErrorV1::Closed
            ))
        ));
        unsafe { ken_host_invocation_v1_destroy(initialized.context) };
        std::fs::remove_dir_all(directory).unwrap();
    }
}
