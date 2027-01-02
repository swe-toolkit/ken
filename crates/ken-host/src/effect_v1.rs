//! Canonical host-effect vocabulary shared by the interpreter, native runtime,
//! and the independent differential harness.
//!
//! These values are semantic observations, not the private raw-pointer ABI.
//! They deliberately exclude descriptors, pointers, inode identities, absolute
//! host roots, and diagnostic prose.

use std::io::{self, Read};

#[path = "effect_v1/event_counter.rs"]
mod event_counter;
#[path = "effect_v1/timer.rs"]
mod timer;
pub(crate) mod signal;
pub use signal::{
    ClaimReleaseFenceV1, SignalClaimOwnerV1, SignalV1, install_claim_release_fence_v1,
};
#[path = "effect_v1/readiness.rs"]
mod readiness;
pub use readiness::{ReadinessControlV1, ReadinessEventV1, ReadinessInterestV1, ReadinessModeV1, ReadinessOutcomeV1, ReadinessRegistrationV1};

/// Nanoseconds since this process first reads its monotonic clock.
pub fn monotonic_nanoseconds_v1() -> u128 {
    static BASELINE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    BASELINE
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_nanos()
}

/// Wait until the process-local monotonic clock reaches `deadline`.
pub fn sleep_until_monotonic_v1(deadline: u64) {
    loop {
        let now = monotonic_nanoseconds_v1();
        if now >= u128::from(deadline) {
            return;
        }
        // The subtraction is bounded by the original u64 deadline.
        let remaining = deadline - now as u64;
        std::thread::sleep(std::time::Duration::from_nanos(remaining));
    }
}

/// Read the full request from the kernel source, with no substitute source.
/// The semantic dispatcher owns the request bound.
pub fn kernel_entropy_v1(count: u64) -> Result<Vec<u8>, IoErrorIdentityV1> {
    kernel_entropy_from(std::path::Path::new("/dev/urandom"), count)
}

fn kernel_entropy_from(source: &std::path::Path, count: u64) -> Result<Vec<u8>, IoErrorIdentityV1> {
    let count = usize::try_from(count).map_err(|_| IoErrorIdentityV1::Unsupported)?;
    let mut file = std::fs::File::open(source).map_err(|_| IoErrorIdentityV1::Unsupported)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(count).map_err(|_| IoErrorIdentityV1::Unsupported)?;
    bytes.resize(count, 0);
    file.read_exact(&mut bytes).map_err(|_| IoErrorIdentityV1::Unsupported)?;
    Ok(bytes)
}

/// The closed Program-I host operation catalog.
///
/// Numeric values are explicit ABI identities. Declaration order is not an
/// ABI, and unknown numeric values must be rejected rather than coerced.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HostOpV1 {
    ConsoleRead = 0x0101,
    ConsoleWrite = 0x0102,
    ConsoleFlush = 0x0103,
    ConsoleIsTerminal = 0x0104,
    ClockWallNow = 0x0201,
    ClockMonotonicNow = 0x0202,
    ClockSleepUntil = 0x0203,
    FsReadFile = 0x0301,
    FsWriteFile = 0x0302,
    FsAppendFile = 0x0303,
    FsMetadata = 0x0304,
    // 0x0305 retired with the whole-directory operation.
    FsCreateDirectory = 0x0306,
    FsRemoveFile = 0x0307,
    FsRemoveDirectory = 0x0308,
    FsRename = 0x0309,
    FsChangeMode = 0x030A,
    FsOpen = 0x030B,
    FsHandleMetadata = 0x030C,
    FsReadAt = 0x030D,
    FsWriteAt = 0x030E,
    // 0x030F retired with the cursor seek.
    FsSetLength = 0x0310,
    FsSync = 0x0311,
    // 0x0312-0x0314 retired with descriptor inheritance and duplication.
    FsOpenDirectory = 0x0315,
    FsReadDirectoryBatch = 0x0316,
    FsReadLink = 0x0317,
    FsOpenStandardStream = 0x0318,
    FsCreateSymbolicLink = 0x0319,
    FsCreateHardLink = 0x031A,
    FsSetTimes = 0x031B,
    FsChangeOwner = 0x031C,
    FsEnterDirectory = 0x031D,
    FsReadNext = 0x031E,
    FsWriteNext = 0x031F,
    ResourceRelease = 0x0401,
    BufferAllocate = 0x0402,
    BufferFreeze = 0x0403,
    MappingAllocate = 0x0404,
    MappingReadView = 0x0405,
    MappingWriteView = 0x0406,
    MappingAcquireFile = 0x0407,
    ResourceStreamRead = 0x0408,
    ResourceStreamWrite = 0x0409,
    EntropyRandomBytes = 0x0501,
    ProcessPlanOpen = 0x0601,
    ProcessPlanPush = 0x0602,
    ProcessSpawn = 0x0603,
    ProcessTakePipe = 0x0604,
    ProcessWait = 0x0605,
    ProcessSignal = 0x0606,
    ProcessChangeNiceness = 0x0607,
    NetListen = 0x0701,
    NetAccept = 0x0702,
    NetConnect = 0x0703,
    NetReceive = 0x0704,
    NetSend = 0x0705,
    NetShutdown = 0x0706,
    NetLocalAddress = 0x0707,
    NetDatagramBind = 0x0708,
    NetDatagramSendTo = 0x0709,
    NetDatagramReceiveFrom = 0x070A,
    NetDatagramLocalAddress = 0x070B,
    NetListenReusable = 0x070C,
    NetStreamOptionSet = 0x070D,
    NetStreamOptionGet = 0x070E,
    /// Spec 38 §1.13.3: the first operation of the `Resolve` family.
    ResolveName = 0x0801,
    ReadinessOpen = 0x0901,
    ReadinessRegister = 0x0902,
    ReadinessDeregister = 0x0903,
    ReadinessWait = 0x0904,
    NetAcceptNonblocking = 0x070F,
    NetReceiveNonblocking = 0x0710,
    NetSendNonblocking = 0x0711,
    NetDatagramSendToNonblocking = 0x0712,
    NetDatagramReceiveFromNonblocking = 0x0713,
    ReadinessRearm = 0x0905,
    EventCounterOpen = 0x0906,
    EventCounterAdd = 0x0907,
    EventCounterTake = 0x0908,
    MonotonicTimerOpen = 0x0909,
    MonotonicTimerArm = 0x090A,
    MonotonicTimerDisarm = 0x090B,
    MonotonicTimerTake = 0x090C,
    SignalClaimOpen = 0x090D,
    SignalClaimTake = 0x090E,
    BufferThaw = 0x040A,
    /// Spec 38 §1.17: the first operation of the `System` family.
    SystemNames = 0x0A01,
    SystemProcessors = 0x0A02,
    SystemIdentity = 0x0A03,
    SystemUser = 0x0A04,
    SystemGroup = 0x0A05,
    SystemUserGroups = 0x0A06,
    SystemNiceness = 0x0A07,
}

impl HostOpV1 {
    /// **`ABI-R3` `D1` -- the operation inventory is DERIVED FROM THE ENUM.**
    ///
    /// `ALL` used to be a hand-written `[Self; 25]` that nothing tied to
    /// `HostOpV1`. Adding a variant and stopping there compiled, left `ALL` at
    /// 25, and every downstream set agreed with every other one -- because all
    /// of them are downstream of `ALL`, and `ALL` never heard about the new
    /// variant. Measured before this change: the build passed, all 58
    /// `ken-host` tests passed, and the new operation silently received
    /// `RepresentedUnavailable`, `is_ambient() == false`, and absence from
    /// `ALL`.
    ///
    /// The inventory now walks [`Self::next_in_inventory`], whose `match` is
    /// exhaustive with no wildcard, so a new variant is a COMPILE ERROR rather
    /// than a silent omission. `COUNT` is walked from the same chain, so the
    /// length cannot drift from the contents either.
    ///
    /// This is the discipline `FsOpenModeV1::required_right` already used in
    /// this same file, applied to the enum that lacked it.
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

    /// The head of the inventory chain. ABI order, which `ALL` preserves.
    const FIRST: Self = Self::ConsoleRead;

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

    /// The successor of one operation in ABI order, or `None` at the end.
    ///
    /// Exhaustive, no wildcard: this is the single site a new operation must
    /// be threaded through, and omitting it is `error[E0004]`.
    const fn next_in_inventory(self) -> Option<Self> {
        match self {
            Self::ConsoleRead => Some(Self::ConsoleWrite),
            Self::ConsoleWrite => Some(Self::ConsoleFlush),
            Self::ConsoleFlush => Some(Self::ConsoleIsTerminal),
            Self::ConsoleIsTerminal => Some(Self::ClockWallNow),
            Self::ClockWallNow => Some(Self::ClockMonotonicNow),
            Self::ClockMonotonicNow => Some(Self::ClockSleepUntil),
            Self::ClockSleepUntil => Some(Self::FsReadFile),
            Self::FsReadFile => Some(Self::FsWriteFile),
            Self::FsWriteFile => Some(Self::FsAppendFile),
            Self::FsAppendFile => Some(Self::FsMetadata),
            Self::FsMetadata => Some(Self::FsCreateDirectory),
            Self::FsCreateDirectory => Some(Self::FsRemoveFile),
            Self::FsRemoveFile => Some(Self::FsRemoveDirectory),
            Self::FsRemoveDirectory => Some(Self::FsRename),
            Self::FsRename => Some(Self::FsChangeMode),
            Self::FsChangeMode => Some(Self::FsOpen),
            Self::FsOpen => Some(Self::FsHandleMetadata),
            Self::FsHandleMetadata => Some(Self::FsReadAt),
            Self::FsReadAt => Some(Self::FsWriteAt),
            Self::FsWriteAt => Some(Self::FsSetLength),
            Self::FsSetLength => Some(Self::FsSync),
            Self::FsSync => Some(Self::FsOpenDirectory),
            Self::FsOpenDirectory => Some(Self::FsReadDirectoryBatch),
            Self::FsReadDirectoryBatch => Some(Self::FsReadLink),
            Self::FsReadLink => Some(Self::FsOpenStandardStream),
            Self::FsOpenStandardStream => Some(Self::FsCreateSymbolicLink),
            Self::FsCreateSymbolicLink => Some(Self::FsCreateHardLink),
            Self::FsCreateHardLink => Some(Self::FsSetTimes),
            Self::FsSetTimes => Some(Self::FsChangeOwner),
            Self::FsChangeOwner => Some(Self::FsEnterDirectory),
            Self::FsEnterDirectory => Some(Self::FsReadNext),
            Self::FsReadNext => Some(Self::FsWriteNext),
            Self::FsWriteNext => Some(Self::ResourceRelease),
            Self::ResourceRelease => Some(Self::BufferAllocate),
            Self::BufferAllocate => Some(Self::BufferFreeze),
            Self::BufferFreeze => Some(Self::MappingAllocate),
            Self::MappingAllocate => Some(Self::MappingReadView),
            Self::MappingReadView => Some(Self::MappingWriteView),
            Self::MappingWriteView => Some(Self::MappingAcquireFile),
            Self::MappingAcquireFile => Some(Self::ResourceStreamRead),
            Self::ResourceStreamRead => Some(Self::ResourceStreamWrite),
            Self::ResourceStreamWrite => Some(Self::EntropyRandomBytes),
            Self::EntropyRandomBytes => Some(Self::ProcessPlanOpen),
            Self::ProcessPlanOpen => Some(Self::ProcessPlanPush),
            Self::ProcessPlanPush => Some(Self::ProcessSpawn),
            Self::ProcessSpawn => Some(Self::ProcessTakePipe),
            Self::ProcessTakePipe => Some(Self::ProcessWait),
            Self::ProcessWait => Some(Self::ProcessSignal),
            Self::ProcessSignal => Some(Self::ProcessChangeNiceness),
            Self::ProcessChangeNiceness => Some(Self::NetListen),
            Self::NetListen => Some(Self::NetAccept),
            Self::NetAccept => Some(Self::NetConnect),
            Self::NetConnect => Some(Self::NetReceive),
            Self::NetReceive => Some(Self::NetSend),
            Self::NetSend => Some(Self::NetShutdown),
            Self::NetShutdown => Some(Self::NetLocalAddress),
            Self::NetLocalAddress => Some(Self::NetDatagramBind),
            Self::NetDatagramBind => Some(Self::NetDatagramSendTo),
            Self::NetDatagramSendTo => Some(Self::NetDatagramReceiveFrom),
            Self::NetDatagramReceiveFrom => Some(Self::NetDatagramLocalAddress),
            Self::NetDatagramLocalAddress => Some(Self::NetListenReusable),
            Self::NetListenReusable => Some(Self::NetStreamOptionSet),
            Self::NetStreamOptionSet => Some(Self::NetStreamOptionGet),
            Self::NetStreamOptionGet => Some(Self::ResolveName),
            Self::ResolveName => Some(Self::ReadinessOpen),
            Self::ReadinessOpen => Some(Self::ReadinessRegister),
            Self::ReadinessRegister => Some(Self::ReadinessDeregister),
            Self::ReadinessDeregister => Some(Self::ReadinessWait),
            Self::ReadinessWait => Some(Self::NetAcceptNonblocking),
            Self::NetAcceptNonblocking => Some(Self::NetReceiveNonblocking),
            Self::NetReceiveNonblocking => Some(Self::NetSendNonblocking),
            Self::NetSendNonblocking => Some(Self::NetDatagramSendToNonblocking),
            Self::NetDatagramSendToNonblocking => Some(Self::NetDatagramReceiveFromNonblocking),
            Self::NetDatagramReceiveFromNonblocking => Some(Self::ReadinessRearm),
            Self::ReadinessRearm => Some(Self::EventCounterOpen),
            Self::EventCounterOpen => Some(Self::EventCounterAdd),
            Self::EventCounterAdd => Some(Self::EventCounterTake),
            Self::EventCounterTake => Some(Self::MonotonicTimerOpen),
            Self::MonotonicTimerOpen => Some(Self::MonotonicTimerArm),
            Self::MonotonicTimerArm => Some(Self::MonotonicTimerDisarm),
            Self::MonotonicTimerDisarm => Some(Self::MonotonicTimerTake),
            Self::MonotonicTimerTake => Some(Self::SignalClaimOpen),
            Self::SignalClaimOpen => Some(Self::SignalClaimTake),
            Self::SignalClaimTake => Some(Self::BufferThaw),
            Self::BufferThaw => Some(Self::SystemNames),
            Self::SystemNames => Some(Self::SystemProcessors),
            Self::SystemProcessors => Some(Self::SystemIdentity),
            Self::SystemIdentity => Some(Self::SystemUser),
            Self::SystemUser => Some(Self::SystemGroup),
            Self::SystemGroup => Some(Self::SystemUserGroups),
            Self::SystemUserGroups => Some(Self::SystemNiceness),
            Self::SystemNiceness => None,
        }
    }

    /// **`ABI-R3` `D2` -- exhaustive, no wildcard and no `else` fallback.**
    ///
    /// This was a membership test against the native set with an `else`
    /// fallback, so a new operation was silently classified
    /// `RepresentedUnavailable` -- a plausible-looking default, which is what
    /// let it survive review. Classification is now explicit per operation.
    ///
    /// `RepresentedUnavailable` means native parity evidence has not been
    /// produced. The native ABI requires `NativeTested`; reference-interpreter
    /// execution instead uses [`Self::executor_admits`]. PX10 B2 promoted
    /// ResourceStreamRead and five Process operations; the separate
    /// ResourceStreamWrite differential now covers the successful write and
    /// the Closed error after early close. Every interpreter-admitted operation
    /// has native parity evidence before its label is promoted.
    ///
    /// Relabelling an operation opens its native ABI path, so the label must
    /// record a tested differential rather than promise a future one.
    pub const fn availability(self) -> HostOpAvailabilityV1 {
        match self {
            Self::ConsoleRead => HostOpAvailabilityV1::NativeTested,
            Self::ConsoleWrite => HostOpAvailabilityV1::NativeTested,
            Self::ConsoleFlush => HostOpAvailabilityV1::NativeTested,
            Self::ConsoleIsTerminal => HostOpAvailabilityV1::NativeTested,
            Self::ClockWallNow => HostOpAvailabilityV1::NativeTested,
            Self::ClockMonotonicNow => HostOpAvailabilityV1::NativeTested,
            Self::ClockSleepUntil => HostOpAvailabilityV1::NativeTested,
            Self::FsReadFile => HostOpAvailabilityV1::NativeTested,
            Self::FsWriteFile => HostOpAvailabilityV1::NativeTested,
            Self::FsAppendFile => HostOpAvailabilityV1::NativeTested,
            Self::FsMetadata => HostOpAvailabilityV1::NativeTested,
            Self::FsOpenDirectory => HostOpAvailabilityV1::NativeTested,
            Self::FsReadDirectoryBatch => HostOpAvailabilityV1::NativeTested,
            Self::FsReadLink => HostOpAvailabilityV1::NativeTested,
            Self::FsOpenStandardStream => HostOpAvailabilityV1::NativeTested,
            Self::FsCreateSymbolicLink => HostOpAvailabilityV1::NativeTested,
            Self::FsCreateHardLink => HostOpAvailabilityV1::NativeTested,
            Self::FsSetTimes => HostOpAvailabilityV1::NativeTested,
            Self::FsChangeOwner => HostOpAvailabilityV1::NativeTested,
            Self::FsEnterDirectory => HostOpAvailabilityV1::NativeTested,
            Self::FsReadNext => HostOpAvailabilityV1::NativeTested,
            Self::FsWriteNext => HostOpAvailabilityV1::NativeTested,
            Self::FsCreateDirectory => HostOpAvailabilityV1::NativeTested,
            Self::FsRemoveFile => HostOpAvailabilityV1::NativeTested,
            Self::FsRemoveDirectory => HostOpAvailabilityV1::NativeTested,
            Self::FsRename => HostOpAvailabilityV1::NativeTested,
            Self::FsChangeMode => HostOpAvailabilityV1::NativeTested,
            Self::FsOpen => HostOpAvailabilityV1::NativeTested,
            Self::FsHandleMetadata => HostOpAvailabilityV1::NativeTested,
            Self::FsReadAt => HostOpAvailabilityV1::NativeTested,
            Self::FsWriteAt => HostOpAvailabilityV1::NativeTested,
            Self::FsSetLength => HostOpAvailabilityV1::NativeTested,
            Self::FsSync => HostOpAvailabilityV1::NativeTested,
            Self::ResourceRelease => HostOpAvailabilityV1::NativeTested,
            Self::BufferAllocate => HostOpAvailabilityV1::NativeTested,
            Self::BufferFreeze => HostOpAvailabilityV1::NativeTested,
            Self::MappingAllocate => HostOpAvailabilityV1::NativeTested,
            Self::MappingReadView => HostOpAvailabilityV1::NativeTested,
            Self::MappingWriteView => HostOpAvailabilityV1::NativeTested,
            Self::MappingAcquireFile => HostOpAvailabilityV1::NativeTested,
            Self::ResourceStreamRead => HostOpAvailabilityV1::NativeTested,
            Self::ResourceStreamWrite => HostOpAvailabilityV1::NativeTested,
            Self::EntropyRandomBytes => HostOpAvailabilityV1::NativeTested,
            Self::ProcessPlanOpen
            | Self::ProcessPlanPush
            | Self::ProcessSpawn
            | Self::ProcessTakePipe
            | Self::ProcessWait
            | Self::ProcessSignal
            | Self::ProcessChangeNiceness => HostOpAvailabilityV1::NativeTested,
            Self::NetListen
            | Self::NetAccept
            | Self::NetConnect
            | Self::NetReceive
            | Self::NetSend
            | Self::NetShutdown
            | Self::NetLocalAddress => HostOpAvailabilityV1::NativeTested,
            // PX11-NATIVE-DATAGRAM-OPTION-PARITY Inc B: native with parity rows.
            Self::NetDatagramBind
            | Self::NetDatagramSendTo
            | Self::NetDatagramReceiveFrom
            | Self::NetDatagramLocalAddress => HostOpAvailabilityV1::NativeTested,
            // PX11-NATIVE-DATAGRAM-OPTION-PARITY Inc A: native with parity rows.
            Self::NetListenReusable
            | Self::NetStreamOptionSet
            | Self::NetStreamOptionGet => HostOpAvailabilityV1::NativeTested,
            Self::ResolveName => HostOpAvailabilityV1::NativeTested,
            Self::SystemNames | Self::SystemProcessors | Self::SystemIdentity
            | Self::SystemUser | Self::SystemGroup | Self::SystemUserGroups
            | Self::SystemNiceness => {
                HostOpAvailabilityV1::NativeTested
            }
            Self::ReadinessOpen
            | Self::ReadinessRegister
            | Self::ReadinessDeregister
            | Self::ReadinessWait
            | Self::ReadinessRearm
            | Self::SignalClaimOpen
            | Self::SignalClaimTake
            | Self::BufferThaw
            | Self::EventCounterOpen
            | Self::EventCounterAdd
            | Self::EventCounterTake
            | Self::MonotonicTimerOpen
            | Self::MonotonicTimerArm
            | Self::MonotonicTimerDisarm
            | Self::MonotonicTimerTake
            | Self::NetAcceptNonblocking
            | Self::NetReceiveNonblocking
            | Self::NetSendNonblocking
            | Self::NetDatagramSendToNonblocking
            | Self::NetDatagramReceiveFromNonblocking => HostOpAvailabilityV1::NativeTested,
        }
    }

    /// The shared executor admits the native-tested partition. No operation is
    /// interpreter-only today. One that lands interpreter-first is admitted by
    /// naming it in the `RepresentedUnavailable` arm; the native ABI keeps its
    /// own `NativeTested` gate, so that arm never opens the native lane.
    pub const fn executor_admits(self) -> bool {
        match self.availability() {
            HostOpAvailabilityV1::NativeTested => true,
            HostOpAvailabilityV1::RepresentedUnavailable => false,
        }
    }

    /// **`ABI-R3` `D2` -- exhaustive, no wildcard.**
    ///
    /// This was a bare membership test, so a new operation silently became
    /// non-ambient.
    pub const fn is_ambient(self) -> bool {
        match self {
            Self::ConsoleRead => true,
            Self::ConsoleWrite => true,
            Self::ConsoleFlush => true,
            Self::ConsoleIsTerminal => true,
            Self::ClockWallNow => true,
            Self::ClockMonotonicNow => true,
            Self::ClockSleepUntil => true,
            Self::FsReadFile => false,
            Self::FsWriteFile => false,
            Self::FsAppendFile => false,
            Self::FsMetadata => false,
            Self::FsOpenDirectory => false,
            Self::FsReadDirectoryBatch => false,
            Self::FsReadLink => false,
            Self::FsOpenStandardStream => false,
            Self::FsCreateSymbolicLink => false,
            Self::FsCreateHardLink => false,
            Self::FsSetTimes => false,
            Self::FsChangeOwner => false,
            Self::FsEnterDirectory => false,
            Self::FsReadNext => false,
            Self::FsWriteNext => false,
            Self::FsCreateDirectory => false,
            Self::FsRemoveFile => false,
            Self::FsRemoveDirectory => false,
            Self::FsRename => false,
            Self::FsChangeMode => false,
            Self::FsOpen => false,
            Self::FsHandleMetadata => false,
            Self::FsReadAt => false,
            Self::FsWriteAt => false,
            Self::FsSetLength => false,
            Self::FsSync => false,
            Self::ResourceRelease => false,
            Self::BufferAllocate => false,
            Self::BufferFreeze => false,
            Self::MappingAllocate => true,
            Self::MappingReadView => false,
            Self::MappingWriteView => false,
            Self::MappingAcquireFile => false,
            Self::ResourceStreamRead | Self::ResourceStreamWrite => false,
            Self::EntropyRandomBytes => true,
            Self::SystemNames | Self::SystemProcessors | Self::SystemIdentity
            | Self::SystemUser | Self::SystemGroup | Self::SystemUserGroups
            | Self::SystemNiceness => true,
            Self::ProcessPlanOpen | Self::ProcessPlanPush | Self::ProcessSpawn
            | Self::ProcessTakePipe | Self::ProcessWait | Self::ProcessSignal
            | Self::ProcessChangeNiceness => false,
            Self::NetListen | Self::NetAccept | Self::NetConnect | Self::NetReceive
            | Self::NetSend | Self::NetShutdown | Self::NetLocalAddress => false,
            Self::NetDatagramBind | Self::NetDatagramSendTo | Self::NetDatagramReceiveFrom
            | Self::NetDatagramLocalAddress => false,
            Self::NetListenReusable | Self::NetStreamOptionSet | Self::NetStreamOptionGet => false,
            Self::ResolveName
            | Self::ReadinessOpen
            | Self::ReadinessRegister
            | Self::ReadinessDeregister
            | Self::ReadinessRearm
            | Self::EventCounterOpen
            | Self::EventCounterAdd
            | Self::EventCounterTake
            | Self::MonotonicTimerOpen
            | Self::MonotonicTimerArm
            | Self::MonotonicTimerDisarm
            | Self::MonotonicTimerTake
            | Self::SignalClaimTake
            | Self::BufferThaw
            | Self::SignalClaimOpen
            | Self::ReadinessWait
            | Self::NetAcceptNonblocking
            | Self::NetReceiveNonblocking
            | Self::NetSendNonblocking
            | Self::NetDatagramSendToNonblocking
            | Self::NetDatagramReceiveFromNonblocking => false,
        }
    }
}

/// Upper bound on a single kernel-entropy request. ABI-S3 D3 requires a
/// bounded requested byte count; an over-large request is refused rather
/// than truncated, so a caller never receives fewer bytes than it asked for
/// while believing it received all of them.
pub const MAX_ENTROPY_REQUEST_BYTES_V1: u64 = 1024;

/// Upper bound on the octets one console read returns (spec 38 §1.12). A larger
/// size is a shorter read, not a refusal, because a console read may already
/// return fewer octets than it was asked for. The bound applies here, below the
/// recorded request, so a trace holds the size the program asked for.
pub const MAX_CONSOLE_READ_BYTES_V1: u64 = 65_536;

/// Historical PX5 five-operation fixture vector. ABI-S3 AC-5 required
/// preserving its exact contents, not just its length. The host catalog test
/// pins those contents; Verify's five-op differential tests confirmation for
/// each member against its independently specified trace. This is not a live
/// promotion roster or evidence of availability; later promotions update
/// `NATIVE_TESTED_TARGETS_V1`, not this fixture.
pub const PX5_PLANNED_NATIVE_TARGETS: [HostOpV1; 5] = [
    HostOpV1::ConsoleWrite,
    HostOpV1::ConsoleFlush,
    HostOpV1::ConsoleIsTerminal,
    HostOpV1::FsReadFile,
    HostOpV1::FsWriteFile,
];

pub const NATIVE_TESTED_TARGETS_V1: [HostOpV1; 92] = [
    HostOpV1::ConsoleRead,
    HostOpV1::ConsoleWrite,
    HostOpV1::ConsoleFlush,
    HostOpV1::ConsoleIsTerminal,
    HostOpV1::ClockWallNow,
    HostOpV1::ClockMonotonicNow,
    HostOpV1::ClockSleepUntil,
    HostOpV1::FsReadFile,
    HostOpV1::FsWriteFile,
    HostOpV1::FsAppendFile,
    HostOpV1::FsMetadata,
    HostOpV1::FsCreateDirectory,
    HostOpV1::FsRemoveFile,
    HostOpV1::FsRemoveDirectory,
    HostOpV1::FsRename,
    HostOpV1::FsChangeMode,
    HostOpV1::FsOpen,
    HostOpV1::FsHandleMetadata,
    HostOpV1::FsReadAt,
    HostOpV1::FsWriteAt,
    HostOpV1::FsSetLength,
    HostOpV1::FsSync,
    HostOpV1::FsOpenDirectory,
    HostOpV1::FsReadDirectoryBatch,
    HostOpV1::FsReadLink,
    HostOpV1::FsOpenStandardStream,
    HostOpV1::FsCreateSymbolicLink,
    HostOpV1::FsCreateHardLink,
    HostOpV1::FsSetTimes,
    HostOpV1::FsChangeOwner,
    HostOpV1::FsEnterDirectory,
    HostOpV1::FsReadNext,
    HostOpV1::FsWriteNext,
    HostOpV1::ResourceRelease,
    HostOpV1::BufferAllocate,
    HostOpV1::BufferFreeze,
    HostOpV1::MappingAllocate,
    HostOpV1::MappingReadView,
    HostOpV1::MappingWriteView,
    HostOpV1::MappingAcquireFile,
    HostOpV1::ResourceStreamRead,
    HostOpV1::ResourceStreamWrite,
    HostOpV1::EntropyRandomBytes,
    HostOpV1::ProcessPlanOpen,
    HostOpV1::ProcessPlanPush,
    HostOpV1::ProcessSpawn,
    HostOpV1::ProcessTakePipe,
    HostOpV1::ProcessWait,
    HostOpV1::ProcessSignal,
    HostOpV1::ProcessChangeNiceness,
    HostOpV1::NetListen,
    HostOpV1::NetAccept,
    HostOpV1::NetConnect,
    HostOpV1::NetReceive,
    HostOpV1::NetSend,
    HostOpV1::NetShutdown,
    HostOpV1::NetLocalAddress,
    HostOpV1::NetDatagramBind,
    HostOpV1::NetDatagramSendTo,
    HostOpV1::NetDatagramReceiveFrom,
    HostOpV1::NetDatagramLocalAddress,
    HostOpV1::NetListenReusable,
    HostOpV1::NetStreamOptionSet,
    HostOpV1::NetStreamOptionGet,
    HostOpV1::ResolveName,
    HostOpV1::ReadinessOpen,
    HostOpV1::ReadinessRegister,
    HostOpV1::ReadinessDeregister,
    HostOpV1::ReadinessWait,
    HostOpV1::NetAcceptNonblocking,
    HostOpV1::NetReceiveNonblocking,
    HostOpV1::NetSendNonblocking,
    HostOpV1::NetDatagramSendToNonblocking,
    HostOpV1::NetDatagramReceiveFromNonblocking,
    HostOpV1::ReadinessRearm,
    HostOpV1::EventCounterOpen,
    HostOpV1::EventCounterAdd,
    HostOpV1::EventCounterTake,
    HostOpV1::MonotonicTimerOpen,
    HostOpV1::MonotonicTimerArm,
    HostOpV1::MonotonicTimerDisarm,
    HostOpV1::MonotonicTimerTake,
    HostOpV1::SignalClaimOpen,
    HostOpV1::SignalClaimTake,
    HostOpV1::BufferThaw,
    HostOpV1::SystemNames,
    HostOpV1::SystemProcessors,
    HostOpV1::SystemIdentity,
    HostOpV1::SystemUser,
    HostOpV1::SystemGroup,
    HostOpV1::SystemUserGroups,
    HostOpV1::SystemNiceness,
];

pub const HOST_EFFECT_ABI_V1_SCHEMA_VERSION: u32 = 1;
include!(concat!(env!("OUT_DIR"), "/host_effect_abi_v1.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostEffectAbiV1 {
    pub schema_version: u32,
    pub operation_count: u16,
    pub native_tested_count: u16,
    pub capability_token_size: u16,
    pub capability_token_align: u16,
    pub resource_token_size: u16,
    pub resource_token_align: u16,
    pub response_arena_lifetime_version: u16,
    pub trace_schema_version: u16,
    pub filesystem_observation_schema_version: u16,
    pub resource_observation_schema_version: u16,
    pub buffer_limits: BufferLimitsV1,
    pub manifest_hash: [u8; 32],
}

pub const HOST_EFFECT_ABI_V1: HostEffectAbiV1 = HostEffectAbiV1 {
    schema_version: HOST_EFFECT_ABI_V1_SCHEMA_VERSION,
    operation_count: HOST_EFFECT_ABI_V1_CATALOG.len() as u16,
    native_tested_count: NATIVE_TESTED_TARGETS_V1.len() as u16,
    capability_token_size: std::mem::size_of::<CapabilityTokenV1>() as u16,
    capability_token_align: std::mem::align_of::<CapabilityTokenV1>() as u16,
    resource_token_size: std::mem::size_of::<ResourceTokenV1>() as u16,
    resource_token_align: std::mem::align_of::<ResourceTokenV1>() as u16,
    response_arena_lifetime_version: 2,
    trace_schema_version: 1,
    filesystem_observation_schema_version: 3,
    resource_observation_schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
    buffer_limits: DEFAULT_BUFFER_LIMITS_V1,
    manifest_hash: HOST_EFFECT_ABI_V1_HASH,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostEffectWireLayoutV1 {
    pub request_size: u32,
    pub request_align_shift: u8,
    pub request_offsets: Vec<u32>,
    pub reply_size: u32,
    pub reply_align_shift: u8,
    pub reply_tag_offset: u32,
    pub reply_detail_offset: u32,
    pub reply_effective_request_offset: u32,
    pub reply_bytes_data_offset: u32,
    pub reply_bytes_len_offset: u32,
    pub reply_resource_error_schema_offset: u32,
    pub reply_resource_error_kind_offset: u32,
    pub reply_resource_error_identity_offset: u32,
    pub reply_resource_error_io_offset: u32,
    pub reply_resource_error_required_offset: u32,
    pub reply_resource_error_held_offset: u32,
    pub reply_resource_error_expected_kind_offset: u32,
    pub reply_resource_error_actual_kind_offset: u32,
    pub reply_unit_tag: u64,
    pub reply_bool_tag: u64,
    pub reply_bytes_tag: u64,
    pub reply_error_tag: u64,
    pub reply_resource_tag: u64,
    pub reply_metadata_tag: u64,
    pub reply_resource_error_tag: u64,
    pub reply_read_progress_tag: u64,
    pub reply_write_progress_tag: u64,
    pub reply_child_exit_tag: u64,
    pub reply_socket_address_tag: u64,
    pub reply_datagram_receipt_tag: u64,
    pub reply_socket_addresses_tag: u64,
    pub reply_readiness_tag: u64,
    pub reply_would_block_tag: u64,
    pub reply_signal_tag: u64,
    pub reply_event_count_tag: u64,
    pub reply_system_names_tag: u64,
    pub reply_system_processors_tag: u64,
    pub reply_process_identity_tag: u64,
    pub reply_user_account_tag: u64,
    pub reply_group_account_tag: u64,
    pub reply_user_groups_tag: u64,
    pub reply_niceness_tag: u64,
    pub reply_datagram_received_offset: u32,
    pub reply_datagram_span_start_offset: u32,
    pub reply_datagram_fit_offset: u32,
    pub reply_datagram_sender_offset: u32,
    pub reply_datagram_sender_address_offset: u32,
    pub resource_error_closed: u64,
    pub resource_error_malformed: u64,
    pub resource_error_right_not_held: u64,
    pub resource_error_release_failed: u64,
    pub resource_error_kind_mismatch: u64,
    pub resource_error_buffer_limit: u64,
    pub resource_error_allocation_failed: u64,
    pub resource_error_invalid_offset: u64,
    pub resource_error_invalid_bounds: u64,
    pub resource_error_no_progress: u64,
    pub resource_kinds: [(ResourceKindV1, u64); RESOURCE_KIND_COUNT_V1],
    pub resource_error_reply_schema: u64,
    pub resource_error_mapping_limit: u64,
}

/// Options in constructor field order. The times carry Instant, the rest Int.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMetadataReplyLayoutV1 {
    pub present: u32,
    pub size: u32,
    pub kind: u32,
    pub device_major: u32,
    pub device_minor: u32,
    pub block_size: u32,
    pub options: [(u64, u32); 12],
}

pub fn file_metadata_reply_layout_v1() -> Result<FileMetadataReplyLayoutV1, TerminalErrorV1> {
    let base = generated_layout_fact("OFFSET_HostReplyV1_metadata")?;
    let offset = |field: &str| {
        checked_u32(base + generated_layout_fact(&format!("OFFSET_FileMetadataReplyV1_{field}"))?)
    };
    let option = |field: &str| {
        Ok((
            generated_binding("tag", &format!("metadata_present.{field}"))?,
            offset(field)?,
        ))
    };
    Ok(FileMetadataReplyLayoutV1 {
        present: offset("present")?,
        size: offset("size")?,
        kind: offset("kind")?,
        device_major: offset("device_major")?,
        device_minor: offset("device_minor")?,
        block_size: offset("block_size")?,
        options: [
            option("mode")?,
            option("links")?,
            option("inode")?,
            option("modified")?,
            option("changed")?,
            option("accessed")?,
            option("born")?,
            option("owner")?,
            option("group")?,
            option("blocks")?,
            option("special_major")?,
            option("special_minor")?,
        ],
    })
}

fn generated_layout_fact(name: &str) -> Result<u64, TerminalErrorV1> {
    HOST_EFFECT_ABI_V1_FACTS
        .iter()
        .find_map(|(fact, value)| (*fact == name).then_some(*value))
        .ok_or(TerminalErrorV1::HostEffectAbiMismatch)
}

const fn binding_key_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut position = 0;
    while position < left.len() {
        if left[position] != right[position] {
            return false;
        }
        position += 1;
    }
    true
}

const fn find_generated_binding(kind: &str, name: &str) -> Option<u64> {
    let mut position = 0;
    while position < HOST_EFFECT_ABI_V1_BINDINGS.len() {
        let (bound_kind, bound_name, value) = HOST_EFFECT_ABI_V1_BINDINGS[position];
        if binding_key_eq(bound_kind, kind) && binding_key_eq(bound_name, name) {
            return Some(value);
        }
        position += 1;
    }
    None
}

fn generated_binding(kind: &str, name: &str) -> Result<u64, TerminalErrorV1> {
    find_generated_binding(kind, name).ok_or(TerminalErrorV1::HostEffectAbiMismatch)
}

fn checked_u32(value: u64) -> Result<u32, TerminalErrorV1> {
    u32::try_from(value).map_err(|_| TerminalErrorV1::HostEffectAbiMismatch)
}

fn align_shift(align: u64) -> Result<u8, TerminalErrorV1> {
    if align == 0 || !align.is_power_of_two() {
        return Err(TerminalErrorV1::HostEffectAbiMismatch);
    }
    u8::try_from(align.trailing_zeros()).map_err(|_| TerminalErrorV1::HostEffectAbiMismatch)
}

/// Returns the target-C-probed layout consumed by the live Cranelift emitter.
/// No request size, alignment, offset, or reply tag is restated in Runtime.
pub fn host_effect_wire_layout_v1(
    operation: HostOpV1,
) -> Result<HostEffectWireLayoutV1, TerminalErrorV1> {
    let row = HOST_EFFECT_ABI_V1_CATALOG
        .iter()
        .find(|row| row.1 == operation as u16)
        .ok_or(TerminalErrorV1::HostEffectAbiMismatch)?;
    let request = row.3;
    let size = |record: &str| generated_layout_fact(&format!("SIZE_{record}"));
    let align = |record: &str| generated_layout_fact(&format!("ALIGN_{record}"));
    let offset =
        |record: &str, field: &str| generated_layout_fact(&format!("OFFSET_{record}_{field}"));
    let slice_data = offset("SliceV1", "data")?;
    let slice_len = offset("SliceV1", "len")?;
    let field = |name: &str| offset(request, name);
    let slice = |name: &str| -> Result<[u32; 2], TerminalErrorV1> {
        let base = field(name)?;
        Ok([
            checked_u32(base + slice_data)?,
            checked_u32(base + slice_len)?,
        ])
    };
    let request_offsets = match operation {
        HostOpV1::ConsoleRead => vec![
            checked_u32(field("stream")?)?,
            checked_u32(field("limit")?)?,
        ],
        HostOpV1::ConsoleWrite => {
            let bytes = slice("bytes")?;
            vec![checked_u32(field("stream")?)?, bytes[0], bytes[1]]
        }
        HostOpV1::ConsoleFlush
        | HostOpV1::ConsoleIsTerminal
        | HostOpV1::FsOpenStandardStream => {
            vec![checked_u32(field("stream")?)?]
        }
        // The C record is nonzero-sized, but the clock reads have no request fields.
        HostOpV1::ClockWallNow | HostOpV1::ClockMonotonicNow => Vec::new(),
        HostOpV1::ClockSleepUntil => vec![checked_u32(field("deadline")?)?],
        HostOpV1::EntropyRandomBytes => vec![checked_u32(field("count")?)?],
        HostOpV1::FsReadFile
        | HostOpV1::FsMetadata
        | HostOpV1::FsOpenDirectory
        | HostOpV1::FsReadLink
        | HostOpV1::FsRemoveFile => {
            let path = slice("path")?;
            vec![checked_u32(field("capability")?)?, path[0], path[1]]
        }
        HostOpV1::FsCreateDirectory => {
            let path = slice("path")?;
            vec![
                checked_u32(field("capability")?)?,
                path[0],
                path[1],
                checked_u32(field("private")?)?,
            ]
        }
        HostOpV1::FsEnterDirectory => {
            let path = slice("path")?;
            vec![
                checked_u32(field("capability")?)?,
                path[0],
                path[1],
                checked_u32(field("entry")?)?,
            ]
        }
        HostOpV1::FsRemoveDirectory => {
            let path = slice("path")?;
            vec![
                checked_u32(field("capability")?)?,
                checked_u32(field("recursive")?)?,
                path[0],
                path[1],
            ]
        }
        HostOpV1::FsWriteFile => {
            let path = slice("path")?;
            let bytes = slice("bytes")?;
            vec![
                checked_u32(field("capability")?)?,
                path[0],
                path[1],
                checked_u32(field("create_policy")?)?,
                bytes[0],
                bytes[1],
            ]
        }
        HostOpV1::FsAppendFile => {
            let path = slice("path")?;
            let bytes = slice("bytes")?;
            vec![
                checked_u32(field("capability")?)?,
                path[0],
                path[1],
                bytes[0],
                bytes[1],
            ]
        }
        HostOpV1::FsRename | HostOpV1::FsCreateSymbolicLink | HostOpV1::FsCreateHardLink => {
            let source = slice("source")?;
            let destination = slice("destination")?;
            vec![
                checked_u32(field("capability")?)?,
                source[0],
                source[1],
                destination[0],
                destination[1],
            ]
        }
        HostOpV1::FsChangeOwner => {
            let path = slice("path")?;
            let mut offsets = vec![checked_u32(field("capability")?)?, path[0], path[1]];
            for name in ["owner", "owner_kind", "group", "group_kind", "entry"] {
                offsets.push(checked_u32(field(name)?)?);
            }
            offsets
        }
        HostOpV1::FsSetTimes => {
            let path = slice("path")?;
            let mut offsets = vec![checked_u32(field("capability")?)?, path[0], path[1]];
            for time in ["accessed", "modified"] {
                for part in ["kind", "negative", "low", "high"] {
                    offsets.push(checked_u32(field(time)? + offset("FileTimeWireV1", part)?)?);
                }
            }
            offsets.push(checked_u32(field("entry")?)?);
            offsets
        }
        HostOpV1::FsChangeMode => {
            let path = slice("path")?;
            vec![
                checked_u32(field("capability")?)?,
                path[0],
                path[1],
                checked_u32(field("mode")?)?,
                checked_u32(field("entry")?)?,
            ]
        }
        HostOpV1::FsOpen => {
            let path = slice("path")?;
            vec![
                checked_u32(field("capability")?)?,
                path[0],
                path[1],
                checked_u32(field("mode")?)?,
            ]
        }
        HostOpV1::FsHandleMetadata | HostOpV1::FsReadDirectoryBatch | HostOpV1::ResourceRelease => {
            vec![checked_u32(field("resource")?)?]
        }
        HostOpV1::FsSetLength => vec![
            checked_u32(field("resource")?)?,
            checked_u32(field("length")?)?,
        ],
        HostOpV1::FsSync => vec![
            checked_u32(field("resource")?)?,
            checked_u32(field("mode")?)?,
        ],
        HostOpV1::FsReadAt => vec![
            checked_u32(field("file")?)?,
            checked_u32(field("buffer")?)?,
            checked_u32(field("file_offset")?)?,
            checked_u32(field("buffer_start")?)?,
            checked_u32(field("length")?)?,
        ],
        // PX8-SPAN-PROV: `FsWriteAt` carries the span's originating buffer
        // acquisition (`span_origin`) so the shared dispatcher can admit it.
        HostOpV1::FsWriteAt => vec![
            checked_u32(field("file")?)?,
            checked_u32(field("buffer")?)?,
            checked_u32(field("file_offset")?)?,
            checked_u32(field("buffer_start")?)?,
            checked_u32(field("length")?)?,
            checked_u32(field("span_origin")?)?,
        ],
        HostOpV1::FsReadNext | HostOpV1::ResourceStreamRead => vec![
            checked_u32(field("stream")?)?,
            checked_u32(field("buffer")?)?,
            checked_u32(field("buffer_start")?)?,
            checked_u32(field("length")?)?,
        ],
        HostOpV1::FsWriteNext | HostOpV1::ResourceStreamWrite => vec![
            checked_u32(field("stream")?)?,
            checked_u32(field("buffer")?)?,
            checked_u32(field("buffer_start")?)?,
            checked_u32(field("length")?)?,
            checked_u32(field("span_origin")?)?,
        ],
        HostOpV1::ProcessPlanOpen => {
            let program = slice("program")?;
            vec![checked_u32(field("capability")?)?, program[0], program[1]]
        }
        HostOpV1::ProcessPlanPush => {
            let first = slice("first")?;
            let second = slice("second")?;
            vec![
                checked_u32(field("plan")?)?, checked_u32(field("field")?)?,
                first[0], first[1], second[0], second[1],
                checked_u32(field("scalar")?)?,
            ]
        }
        HostOpV1::ProcessSpawn => vec![checked_u32(field("plan")?)?],
        HostOpV1::ProcessTakePipe => vec![checked_u32(field("child")?)?, checked_u32(field("fd")?)?],
        HostOpV1::ProcessWait => vec![checked_u32(field("child")?)?],
        HostOpV1::ProcessSignal => vec![checked_u32(field("child")?)?, checked_u32(field("signal")?)?],
        HostOpV1::ProcessChangeNiceness => vec![
            checked_u32(field("capability")?)?,
            checked_u32(field("lowers")?)?,
            checked_u32(field("amount")?)?,
        ],
        HostOpV1::BufferAllocate => vec![checked_u32(field("capacity")?)?],
        HostOpV1::BufferFreeze | HostOpV1::MappingReadView => vec![
            checked_u32(field("resource")?)?,
            checked_u32(field("start")?)?,
            checked_u32(field("length")?)?,
            checked_u32(field("span_origin")?)?,
        ],
        HostOpV1::MappingAllocate => vec![
            checked_u32(field("length")?)?,
            checked_u32(field("protection")?)?,
        ],
        HostOpV1::MappingAcquireFile => vec![
            checked_u32(field("resource")?)?,
            checked_u32(field("length")?)?,
            checked_u32(field("protection")?)?,
        ],
        HostOpV1::BufferThaw => {
            let bytes = slice("bytes")?;
            vec![
                checked_u32(field("resource")?)?,
                checked_u32(field("start")?)?,
                bytes[0],
                bytes[1],
            ]
        }
        HostOpV1::MappingWriteView => {
            let bytes = slice("bytes")?;
            vec![
                checked_u32(field("resource")?)?,
                checked_u32(field("start")?)?,
                bytes[0],
                bytes[1],
                checked_u32(field("span_origin")?)?,
            ]
        }
        HostOpV1::NetListen | HostOpV1::NetConnect | HostOpV1::NetListenReusable => {
            let base = field("address")?;
            let address = |name| offset("SocketAddressRecordV1", name).map(|n| base + n);
            let bytes = address("bytes")?;
            vec![
                checked_u32(field("capability")?)?,
                checked_u32(address("family")?)?,
                checked_u32(bytes + slice_data)?,
                checked_u32(bytes + slice_len)?,
                checked_u32(address("port")?)?,
            ]
        }
        HostOpV1::NetAccept | HostOpV1::NetAcceptNonblocking => vec![checked_u32(field("listener")?)?],
        HostOpV1::NetReceive | HostOpV1::NetReceiveNonblocking => vec![
            checked_u32(field("stream")?)?,
            checked_u32(field("buffer")?)?,
            checked_u32(field("buffer_start")?)?,
            checked_u32(field("length")?)?,
        ],
        HostOpV1::NetSend | HostOpV1::NetSendNonblocking => vec![
            checked_u32(field("stream")?)?,
            checked_u32(field("buffer")?)?,
            checked_u32(field("buffer_start")?)?,
            checked_u32(field("length")?)?,
            checked_u32(field("span_origin")?)?,
        ],
        HostOpV1::NetShutdown => vec![checked_u32(field("stream")?)?, checked_u32(field("how")?)?],
        HostOpV1::NetLocalAddress => vec![checked_u32(field("target")?)?],
        HostOpV1::NetDatagramBind => {
            let base = field("address")?;
            let address = |name| offset("SocketAddressRecordV1", name).map(|n| base + n);
            let bytes = address("bytes")?;
            vec![
                checked_u32(field("capability")?)?,
                checked_u32(address("family")?)?,
                checked_u32(bytes + slice_data)?,
                checked_u32(bytes + slice_len)?,
                checked_u32(address("port")?)?,
            ]
        }
        HostOpV1::NetDatagramSendTo | HostOpV1::NetDatagramSendToNonblocking => {
            let base = field("peer")?;
            let peer = |name| offset("SocketAddressRecordV1", name).map(|n| base + n);
            let bytes = peer("bytes")?;
            vec![
                checked_u32(field("socket")?)?,
                checked_u32(field("buffer")?)?,
                checked_u32(field("buffer_start")?)?,
                checked_u32(field("length")?)?,
                checked_u32(field("span_origin")?)?,
                checked_u32(peer("family")?)?,
                checked_u32(bytes + slice_data)?,
                checked_u32(bytes + slice_len)?,
                checked_u32(peer("port")?)?,
            ]
        }
        HostOpV1::NetDatagramReceiveFrom | HostOpV1::NetDatagramReceiveFromNonblocking => vec![
            checked_u32(field("socket")?)?,
            checked_u32(field("buffer")?)?,
            checked_u32(field("buffer_start")?)?,
            checked_u32(field("length")?)?,
        ],
        HostOpV1::NetDatagramLocalAddress => vec![checked_u32(field("target")?)?],
        HostOpV1::NetStreamOptionSet => vec![
            checked_u32(field("stream")?)?,
            checked_u32(field("option")?)?,
            checked_u32(field("enabled")?)?,
        ],
        HostOpV1::NetStreamOptionGet => vec![
            checked_u32(field("stream")?)?,
            checked_u32(field("option")?)?,
        ],
        HostOpV1::ResolveName => {
            let name = slice("name")?;
            vec![checked_u32(field("capability")?)?, name[0], name[1], checked_u32(field("port")?)?]
        }
        HostOpV1::ReadinessOpen | HostOpV1::EventCounterOpen => Vec::new(),
        HostOpV1::SystemNames | HostOpV1::SystemProcessors | HostOpV1::SystemIdentity
        | HostOpV1::SystemNiceness => Vec::new(),
        HostOpV1::SystemUser | HostOpV1::SystemGroup => {
            let name = slice("name")?;
            vec![checked_u32(field("by_name")?)?, checked_u32(field("number")?)?, name[0], name[1]]
        }
        HostOpV1::SystemUserGroups => slice("name")?.to_vec(),
        HostOpV1::EventCounterAdd => vec![checked_u32(field("counter")?)?, checked_u32(field("amount")?)?],
        HostOpV1::EventCounterTake => vec![checked_u32(field("counter")?)?],
        HostOpV1::MonotonicTimerOpen => Vec::new(),
        HostOpV1::MonotonicTimerArm => ["timer", "first", "first_in_domain", "period", "period_kind"]
            .into_iter().map(|name| checked_u32(field(name)?)).collect::<Result<Vec<_>, _>>()?,
        HostOpV1::MonotonicTimerDisarm | HostOpV1::MonotonicTimerTake => vec![checked_u32(field("timer")?)?],
        HostOpV1::SignalClaimOpen => vec![checked_u32(field("signals")?)?],
        HostOpV1::SignalClaimTake => vec![checked_u32(field("claim")?)?],
        HostOpV1::ReadinessRegister => ["set", "member", "member_kind", "interest", "mode", "tag"]
            .into_iter().map(|name| checked_u32(field(name)?)).collect::<Result<_, _>>()?,
        HostOpV1::ReadinessDeregister | HostOpV1::ReadinessRearm => vec![checked_u32(field("set")?)?, checked_u32(field("tag")?)?],
        HostOpV1::ReadinessWait => vec![checked_u32(field("set")?)?, checked_u32(field("deadline")?)?, checked_u32(field("deadline_in_domain")?)?],
        // Every operation has a wire layout above. There is deliberately no
        // wildcard: a new operation is a build break here until it gets one.
    };
    let reply_bytes = offset("HostReplyV1", "bytes")?;
    let reply_resource_error = offset("HostReplyV1", "resource_error")?;
    let resource_error_field = |name: &str| offset("ResourceErrorReplyV1", name);
    let reply_datagram = offset("HostReplyV1", "datagram")?;
    let datagram_field = |name| offset("DatagramReceiptReplyV1", name);
    Ok(HostEffectWireLayoutV1 {
        request_size: checked_u32(size(request)?)?,
        request_align_shift: align_shift(align(request)?)?,
        request_offsets,
        reply_size: checked_u32(size("HostReplyV1")?)?,
        reply_align_shift: align_shift(align("HostReplyV1")?)?,
        reply_tag_offset: checked_u32(offset("HostReplyV1", "tag")?)?,
        reply_detail_offset: checked_u32(offset("HostReplyV1", "detail")?)?,
        reply_effective_request_offset: checked_u32(offset("HostReplyV1", "effective_request")?)?,
        reply_bytes_data_offset: checked_u32(reply_bytes + slice_data)?,
        reply_bytes_len_offset: checked_u32(reply_bytes + slice_len)?,
        reply_resource_error_schema_offset: checked_u32(
            reply_resource_error + resource_error_field("schema_version")?,
        )?,
        reply_resource_error_kind_offset: checked_u32(
            reply_resource_error + resource_error_field("resource_kind")?,
        )?,
        reply_resource_error_identity_offset: checked_u32(
            reply_resource_error + resource_error_field("identity")?,
        )?,
        reply_resource_error_io_offset: checked_u32(
            reply_resource_error + resource_error_field("io")?,
        )?,
        reply_resource_error_required_offset: checked_u32(
            reply_resource_error + resource_error_field("required")?,
        )?,
        reply_resource_error_held_offset: checked_u32(
            reply_resource_error + resource_error_field("held")?,
        )?,
        reply_resource_error_expected_kind_offset: checked_u32(
            reply_resource_error + resource_error_field("expected_kind")?,
        )?,
        reply_resource_error_actual_kind_offset: checked_u32(
            reply_resource_error + resource_error_field("actual_kind")?,
        )?,
        reply_unit_tag: generated_binding("tag", "reply.unit")?,
        reply_bool_tag: generated_binding("tag", "reply.bool")?,
        reply_bytes_tag: generated_binding("tag", "reply.bytes")?,
        reply_error_tag: generated_binding("tag", "reply.error")?,
        reply_resource_tag: generated_binding("tag", "reply.resource")?,
        reply_metadata_tag: generated_binding("tag", "reply.metadata")?,
        reply_resource_error_tag: generated_binding("tag", "reply.resource_error")?,
        reply_read_progress_tag: generated_binding("tag", "reply.read_progress")?,
        reply_write_progress_tag: generated_binding("tag", "reply.write_progress")?,
        reply_child_exit_tag: generated_binding("tag", "reply.child_exit")?,
        reply_socket_address_tag: generated_binding("tag", "reply.socket_address")?,
        reply_datagram_receipt_tag: generated_binding("tag", "reply.datagram_receipt")?,
        reply_socket_addresses_tag: generated_binding("tag", "reply.socket_addresses")?,
        reply_readiness_tag: generated_binding("tag", "reply.readiness")?,
        reply_would_block_tag: generated_binding("tag", "reply.would_block")?,
        reply_signal_tag: generated_binding("tag", "reply.signal")?,
        reply_event_count_tag: generated_binding("tag", "reply.event_count")?,
        reply_system_names_tag: generated_binding("tag", "reply.system_names")?,
        reply_system_processors_tag: generated_binding("tag", "reply.system_processors")?,
        reply_process_identity_tag: generated_binding("tag", "reply.process_identity")?,
        reply_user_account_tag: generated_binding("tag", "reply.user_account")?,
        reply_group_account_tag: generated_binding("tag", "reply.group_account")?,
        reply_user_groups_tag: generated_binding("tag", "reply.user_groups")?,
        reply_niceness_tag: generated_binding("tag", "reply.niceness")?,
        reply_datagram_received_offset: checked_u32(reply_datagram + datagram_field("received")?)?,
        reply_datagram_span_start_offset: checked_u32(reply_datagram + datagram_field("span_start")?)?,
        reply_datagram_fit_offset: checked_u32(reply_datagram + datagram_field("fit")?)?,
        reply_datagram_sender_offset: checked_u32(reply_datagram + datagram_field("sender")?)?,
        reply_datagram_sender_address_offset: checked_u32(reply_datagram + datagram_field("sender_address")?)?,
        resource_error_closed: generated_binding("error", "resource.Closed")?,
        resource_error_malformed: generated_binding("error", "resource.MalformedResource")?,
        resource_error_right_not_held: generated_binding("error", "resource.RightNotHeld")?,
        resource_error_release_failed: generated_binding("error", "resource.ReleaseFailed")?,
        resource_error_kind_mismatch: generated_binding("error", "resource.ResourceKindMismatch")?,
        resource_error_buffer_limit: generated_binding("error", "resource.BufferLimit")?,
        resource_error_allocation_failed: generated_binding("error", "resource.AllocationFailed")?,
        resource_error_invalid_offset: generated_binding("error", "resource.InvalidOffset")?,
        resource_error_invalid_bounds: generated_binding("error", "resource.InvalidBounds")?,
        resource_error_no_progress: generated_binding("error", "resource.NoProgress")?,
        resource_kinds: resource_kind_population_v1().ok_or(TerminalErrorV1::HostEffectAbiMismatch)?,
        resource_error_reply_schema: generated_binding("lifetime", "resource_error_reply_schema")?,
        resource_error_mapping_limit: generated_binding("error", "resource.MappingLimit")?,
    })
}

pub fn verify_host_effect_wire_layout_v1(
    operation: HostOpV1,
    candidate: &HostEffectWireLayoutV1,
) -> Result<(), TerminalErrorV1> {
    if &host_effect_wire_layout_v1(operation)? == candidate {
        Ok(())
    } else {
        Err(TerminalErrorV1::HostEffectAbiMismatch)
    }
}

pub fn verify_host_effect_inventory_v1(
    producer: &[u16],
    registry: &[u16],
    observer: &[u16],
    consumers: &[u16],
) -> Result<(), TerminalErrorV1> {
    let closed = |values: &[u16]| {
        let mut values = values.to_vec();
        values.sort_unstable();
        values.dedup();
        values
    };
    let producer = closed(producer);
    if producer.len() == HostOpV1::ALL.len()
        && producer == closed(registry)
        && producer == closed(observer)
        && producer == closed(consumers)
    {
        Ok(())
    } else {
        Err(TerminalErrorV1::HostEffectAbiMismatch)
    }
}

pub fn assert_host_effect_abi_identity(hash: [u8; 32]) -> Result<(), TerminalErrorV1> {
    if hash == HOST_EFFECT_ABI_V1_HASH {
        Ok(())
    } else {
        Err(TerminalErrorV1::HostEffectAbiMismatch)
    }
}

impl TryFrom<u16> for HostOpV1 {
    type Error = UnknownHostOpV1;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::ALL
            .into_iter()
            .find(|operation| *operation as u16 == value)
            .ok_or(UnknownHostOpV1(value))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownHostOpV1(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostOpAvailabilityV1 {
    NativeTested,
    RepresentedUnavailable,
}

/// Set in the word of a capability token that names a directory in the resource
/// table. The rest of the word is the token of that resource, so generated code
/// makes the one from the other with this bit alone.
pub const DIRECTORY_CAPABILITY_BIT_V1: u64 = 1 << 31;

/// Opaque capability carrier used at the private native host boundary.
/// Generated code may copy this value only into a dispatch request.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CapabilityTokenV1 {
    slot: u32,
    generation: u32,
}

impl CapabilityTokenV1 {
    pub fn erased_identity(self) -> u64 {
        (u64::from(self.generation) << 32) | u64::from(self.slot)
    }

    /// Rehydrates only the private host-wire representation. Ken code never
    /// receives this constructor or either component.
    pub(crate) fn from_erased_identity(identity: u64) -> Self {
        Self {
            slot: identity as u32,
            generation: (identity >> 32) as u32,
        }
    }

    /// The capability that the live directory grant `resource` stands for.
    pub fn of_directory(resource: ResourceTokenV1) -> Self {
        let identity = resource.erased_identity();
        assert_eq!(identity & DIRECTORY_CAPABILITY_BIT_V1, 0, "resource table exceeds 2^31 slots");
        Self::from_erased_identity(identity | DIRECTORY_CAPABILITY_BIT_V1)
    }

    fn directory(self) -> Option<ResourceTokenV1> {
        let identity = self.erased_identity();
        (identity & DIRECTORY_CAPABILITY_BIT_V1 != 0).then(|| {
            ResourceTokenV1::from_erased_identity(identity & !DIRECTORY_CAPABILITY_BIT_V1)
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityGrantV1 {
    pub identity: CapabilityTraceIdentity,
    pub capability: crate::Cap,
    revocation_node: crate::revocation_v1::RevocationNodeId,
}

impl CapabilityGrantV1 {
    pub fn mint_root(
        identity: CapabilityTraceIdentity,
        capability: crate::Cap,
        revocation: &mut crate::RevocationDomain,
    ) -> Self {
        Self {
            identity,
            capability,
            revocation_node: revocation.mint_root(),
        }
    }

    /// The grant for one use of `capability`. Every copy of one mint has the
    /// same node; the rights are those of the value given here.
    ///
    /// A capability that was attenuated outside a domain is a mint of its own,
    /// so it gets a root here, not a child node. `attenuate` makes a child.
    pub fn of_capability(
        identity: CapabilityTraceIdentity,
        capability: crate::Cap,
        revocation: &mut crate::RevocationDomain,
    ) -> Self {
        let revocation_node = revocation.root_of(capability.mint_mark());
        Self {
            identity,
            capability,
            revocation_node,
        }
    }

    pub fn attenuate(
        &self,
        identity: CapabilityTraceIdentity,
        capability: crate::Cap,
        revocation: &mut crate::RevocationDomain,
    ) -> Option<Self> {
        Some(Self {
            identity,
            capability,
            revocation_node: revocation.attenuate(self.revocation_node)?,
        })
    }

    pub fn copy(&self, revocation: &crate::RevocationDomain) -> Option<Self> {
        Some(Self {
            identity: self.identity.clone(),
            capability: self.capability.clone(),
            revocation_node: revocation.copy(self.revocation_node)?,
        })
    }

    pub fn revoke(&self, revocation: &mut crate::RevocationDomain) -> bool {
        revocation.revoke(self.revocation_node)
    }

    #[cfg(test)]
    pub(crate) fn provenance_for_test(&self) -> crate::revocation_v1::RevocationNodeId {
        self.revocation_node
    }
}

pub const RIGHT_READ_V1: u16 = crate::RightSet::READ.bits();
pub const RIGHT_WRITE_V1: u16 = crate::RightSet::WRITE.union(crate::RightSet::CREATE).bits();
pub const RIGHT_CHANGE_MODE_V1: u16 = crate::RightSet::CHANGE_MODE.bits();

#[derive(Clone, Debug, Default)]
pub struct CapabilityTableV1 {
    slots: Vec<CapabilitySlotV1>,
}

#[derive(Clone, Debug)]
struct CapabilitySlotV1 {
    generation: u32,
    grant: CapabilityGrantV1,
}

impl CapabilityTableV1 {
    /// Minting is runner-only. Tokens are never constructible from Ken data.
    pub fn insert(&mut self, grant: CapabilityGrantV1) -> CapabilityTokenV1 {
        let slot = u32::try_from(self.slots.len()).expect("capability table exceeds u32");
        let generation = 1;
        self.slots.push(CapabilitySlotV1 { generation, grant });
        let token = CapabilityTokenV1 { slot, generation };
        assert_eq!(token.directory(), None, "capability table exceeds 2^31 slots");
        token
    }

    pub fn resolve(
        &self,
        token: CapabilityTokenV1,
    ) -> Result<&CapabilityGrantV1, CapabilityDeniedV1> {
        self.slots
            .get(token.slot as usize)
            .filter(|slot| slot.generation == token.generation)
            .map(|slot| &slot.grant)
            .ok_or(CapabilityDeniedV1::MalformedCapability)
    }
}

/// Opaque resource carrier used only at the private host boundary.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ResourceTokenV1 {
    slot: u32,
    generation: u32,
}

impl ResourceTokenV1 {
    pub fn erased_identity(self) -> u64 {
        (u64::from(self.generation) << 32) | u64::from(self.slot)
    }

    pub(crate) fn from_erased_identity(identity: u64) -> Self {
        Self {
            slot: identity as u32,
            generation: (identity >> 32) as u32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResourceKindV1 {
    FsHandle,
    Buffer,
    Mapping,
    SpawnPlan,
    ChildProcess,
    PipeRead,
    PipeWrite,
    SocketListener,
    SocketStream,
    SocketDatagram,
    ReadinessSet,
    EventCounter,
    MonotonicTimer,
    SignalClaim,
}

impl ResourceKindV1 {
    // The encoder is independently exhaustive. This inventory binds the host
    // kinds to their generated catalog tags, in wire order.
    const fn catalog_entry(self) -> (&'static str, Option<Self>) {
        match self {
            Self::FsHandle => ("resource_kind.FsHandle", Some(Self::Buffer)),
            Self::Buffer => ("resource_kind.Buffer", Some(Self::Mapping)),
            Self::Mapping => ("resource_kind.Mapping", Some(Self::SpawnPlan)),
            Self::SpawnPlan => ("resource_kind.SpawnPlan", Some(Self::ChildProcess)),
            Self::ChildProcess => ("resource_kind.ChildProcess", Some(Self::PipeRead)),
            Self::PipeRead => ("resource_kind.PipeRead", Some(Self::PipeWrite)),
            Self::PipeWrite => ("resource_kind.PipeWrite", Some(Self::SocketListener)),
            Self::SocketListener => ("resource_kind.SocketListener", Some(Self::SocketStream)),
            Self::SocketStream => ("resource_kind.SocketStream", Some(Self::SocketDatagram)),
            Self::SocketDatagram => ("resource_kind.SocketDatagram", Some(Self::ReadinessSet)),
            Self::ReadinessSet => ("resource_kind.ReadinessSet", Some(Self::EventCounter)),
            Self::EventCounter => ("resource_kind.EventCounter", Some(Self::MonotonicTimer)),
            Self::MonotonicTimer => ("resource_kind.MonotonicTimer", Some(Self::SignalClaim)),
            Self::SignalClaim => ("resource_kind.SignalClaim", None),
        }
    }
}

const fn resource_kind_count_v1() -> usize {
    let mut count = 0;
    let mut next = Some(ResourceKindV1::FsHandle);
    while let Some(kind) = next {
        count += 1;
        next = kind.catalog_entry().1;
    }
    count
}

pub const RESOURCE_KIND_COUNT_V1: usize = resource_kind_count_v1();

/// The closed native ResourceKind population, in catalog-tag order.
pub const fn resource_kind_population_v1()
    -> Option<[(ResourceKindV1, u64); RESOURCE_KIND_COUNT_V1]>
{
    let mut population = [(ResourceKindV1::FsHandle, 0); RESOURCE_KIND_COUNT_V1];
    let mut next = Some(ResourceKindV1::FsHandle);
    let mut position = 0;
    while let Some(kind) = next {
        let (binding, successor) = kind.catalog_entry();
        let tag = match find_generated_binding("tag", binding) {
            Some(tag) => tag,
            None => return None,
        };
        if position != 0 && population[position - 1].1 >= tag {
            return None;
        }
        population[position] = (kind, tag);
        position += 1;
        next = successor;
    }
    Some(population)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResourceTraceIdentityV1(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FsOpenModeV1 {
    Read,
    Metadata,
    WriteCreate(CreatePolicyV1),
    WriteExisting,
}

/// Typed durability scope for synchronizing a held filesystem resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FsSyncModeV1 {
    SyncFull,
    SyncData,
}

impl FsOpenModeV1 {
    pub const fn required_right(self) -> crate::RightSet {
        match self {
            Self::Read => crate::RightSet::READ,
            Self::Metadata => crate::RightSet::METADATA,
            Self::WriteCreate(_) => crate::RightSet::WRITE.union(crate::RightSet::CREATE),
            Self::WriteExisting => crate::RightSet::WRITE,
        }
    }

    /// The rights that a handle opened in this mode holds, given the rights of
    /// the grant that opened it: those the mode needs, and the metadata right
    /// if the grant has it. Such a grant could open the same path for metadata,
    /// so the handle says nothing that the grant could not ask.
    pub const fn handle_rights(self, granted: crate::RightSet) -> crate::RightSet {
        self.required_right()
            .union(granted.intersect(crate::RightSet::METADATA))
    }

    const fn capability_operation(self) -> crate::FsCapabilityOperation {
        match self {
            Self::Read => crate::FsCapabilityOperation::Read,
            Self::Metadata => crate::FsCapabilityOperation::Metadata,
            Self::WriteCreate(_) => crate::FsCapabilityOperation::Write,
            Self::WriteExisting => crate::FsCapabilityOperation::WriteExisting,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceErrorV1 {
    Closed,
    MalformedResource,
    ResourceKindMismatch {
        expected: ResourceKindV1,
        actual: ResourceKindV1,
    },
    RightNotHeld {
        required: u16,
        held: u16,
    },
    ReleaseFailed {
        schema_version: u16,
        resource_kind: ResourceKindV1,
        identity: ResourceTraceIdentityV1,
        io: IoErrorIdentityV1,
    },
    BufferLimit,
    AllocationFailed,
    InvalidOffset,
    InvalidBounds,
    NoProgress,
    MappingLimit,
}

/// Per-resource maxima and the shared invocation-wide owned-byte cap.
///
/// The sealed `buffer.invocation_max_live_capacity` catalog spelling predates
/// mappings, but its value governs the aggregate held by both resource kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferLimitsV1 {
    pub per_buffer_max_capacity: u64,
    pub per_mapping_max_capacity: u64,
    pub invocation_max_live_capacity: u64,
}

pub const MAPPING_ACCOUNTING_GRANULE_V1: u64 = 4096;

pub const DEFAULT_BUFFER_LIMITS_V1: BufferLimitsV1 = BufferLimitsV1 {
    per_buffer_max_capacity: 1024 * 1024,
    per_mapping_max_capacity: 1024 * 1024,
    invocation_max_live_capacity: 16 * 1024 * 1024,
};

fn mapping_accounted_capacity(length: u64) -> Result<u64, ResourceErrorV1> {
    if length == 0 {
        return Err(ResourceErrorV1::MappingLimit);
    }
    length
        .checked_add(MAPPING_ACCOUNTING_GRANULE_V1 - 1)
        .map(|rounded| rounded / MAPPING_ACCOUNTING_GRANULE_V1 * MAPPING_ACCOUNTING_GRANULE_V1)
        .ok_or(ResourceErrorV1::MappingLimit)
}

impl BufferLimitsV1 {
    pub const fn new(
        per_buffer_max_capacity: u64,
        per_mapping_max_capacity: u64,
        invocation_max_live_capacity: u64,
    ) -> Option<Self> {
        if per_buffer_max_capacity == 0
            || per_mapping_max_capacity == 0
            || invocation_max_live_capacity == 0
            || per_buffer_max_capacity > invocation_max_live_capacity
            || per_mapping_max_capacity > invocation_max_live_capacity
        {
            None
        } else {
            Some(Self {
                per_buffer_max_capacity,
                per_mapping_max_capacity,
                invocation_max_live_capacity,
            })
        }
    }
}

impl Default for BufferLimitsV1 {
    fn default() -> Self {
        DEFAULT_BUFFER_LIMITS_V1
    }
}

fn checked_bounded_range(
    capacity: usize,
    live_start: usize,
    live_len: usize,
    start: usize,
    len: usize,
) -> Result<std::ops::Range<usize>, ResourceErrorV1> {
    let end = start
        .checked_add(len)
        .ok_or(ResourceErrorV1::InvalidBounds)?;
    let live_end = live_start
        .checked_add(live_len)
        .ok_or(ResourceErrorV1::InvalidBounds)?;
    if live_end > capacity || start < live_start || end > live_end {
        return Err(ResourceErrorV1::InvalidBounds);
    }
    Ok(start..end)
}

fn checked_span_origin(
    target: ResourceTokenV1,
    span_origin: ResourceTokenV1,
) -> Result<(), ResourceErrorV1> {
    if span_origin == target {
        Ok(())
    } else {
        Err(ResourceErrorV1::InvalidBounds)
    }
}

#[derive(Debug)]
pub struct BufferRegionV1 {
    bytes: Vec<u8>,
    initialized_start: usize,
    initialized_len: usize,
}

impl BufferRegionV1 {
    fn try_new(capacity: usize) -> Result<Self, ResourceErrorV1> {
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(capacity)
            .map_err(|_| ResourceErrorV1::AllocationFailed)?;
        bytes.resize(capacity, 0);
        Ok(Self {
            bytes,
            initialized_start: 0,
            initialized_len: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.bytes.len()
    }

    fn clear_window(&mut self) {
        self.initialized_start = 0;
        self.initialized_len = 0;
    }

    fn install_window(&mut self, start: usize, len: usize) {
        self.initialized_start = start;
        self.initialized_len = len;
    }

    fn initialized_slice(&self, start: usize, len: usize) -> Result<&[u8], ResourceErrorV1> {
        let range = checked_bounded_range(
            self.bytes.len(),
            self.initialized_start,
            self.initialized_len,
            start,
            len,
        )?;
        Ok(&self.bytes[range])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MappingBackingV1 {
    Anonymous,
    FileBacked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MappingProtectionV1 {
    ReadOnly,
    Writable,
}

impl MappingProtectionV1 {
    pub const fn rights(self) -> crate::RightSet {
        match self {
            Self::ReadOnly => crate::RightSet::READ,
            Self::Writable => crate::RightSet::READ.union(crate::RightSet::WRITE),
        }
    }
}

/// Host-private storage for an opaque mapping resource.
///
/// The in-process variant models mappings for the interpreter and represented
/// file acquisition. The mapped variant owns a Linux mapping whose address is
/// confined to `mapping_v1`; neither storage form nor the resource token
/// exposes an address to Ken, and every view still copies bytes across the
/// checked boundary.
enum MappingStorageV1 {
    InProcess(Vec<u8>),
    Mapped(crate::mapping_v1::MappedRegionV1),
}

pub struct MappingRegionV1 {
    storage: MappingStorageV1,
    backing: MappingBackingV1,
    protection: MappingProtectionV1,
}

impl std::fmt::Debug for MappingRegionV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MappingRegionV1")
            .field("length", &self.length())
            .field("backing", &self.backing)
            .field("protection", &self.protection)
            .finish()
    }
}

impl MappingRegionV1 {
    pub fn try_new_anonymous(
        length: u64,
        protection: MappingProtectionV1,
    ) -> Result<Self, ResourceErrorV1> {
        if length == 0 {
            return Err(ResourceErrorV1::InvalidBounds);
        }
        let length = usize::try_from(length).map_err(|_| ResourceErrorV1::AllocationFailed)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(length)
            .map_err(|_| ResourceErrorV1::AllocationFailed)?;
        bytes.resize(length, 0);
        Ok(Self {
            storage: MappingStorageV1::InProcess(bytes),
            backing: MappingBackingV1::Anonymous,
            protection,
        })
    }

    pub fn try_new_file_backed(
        bytes: Vec<u8>,
        protection: MappingProtectionV1,
    ) -> Result<Self, ResourceErrorV1> {
        if bytes.is_empty() {
            return Err(ResourceErrorV1::InvalidBounds);
        }
        Ok(Self {
            storage: MappingStorageV1::InProcess(bytes),
            backing: MappingBackingV1::FileBacked,
            protection,
        })
    }

    pub(crate) fn try_new_mapped_anonymous(
        length: u64,
        protection: MappingProtectionV1,
    ) -> Result<Self, IoErrorIdentityV1> {
        let length = usize::try_from(length).map_err(|_| IoErrorIdentityV1::InvalidInput)?;
        if length == 0 {
            return Err(IoErrorIdentityV1::InvalidInput);
        }
        let mapped = crate::mapping_v1::map_anonymous_v1(length, protection)?;
        Ok(Self {
            storage: MappingStorageV1::Mapped(mapped),
            backing: MappingBackingV1::Anonymous,
            protection,
        })
    }

    pub fn length(&self) -> usize {
        match &self.storage {
            MappingStorageV1::InProcess(bytes) => bytes.len(),
            MappingStorageV1::Mapped(mapped) => mapped.length(),
        }
    }

    pub fn backing(&self) -> MappingBackingV1 {
        self.backing
    }

    pub fn protection(&self) -> MappingProtectionV1 {
        self.protection
    }

    #[cfg(test)]
    pub(crate) fn is_native_mapped(&self) -> bool {
        matches!(&self.storage, MappingStorageV1::Mapped(_))
    }

    fn bytes(&self) -> &[u8] {
        match &self.storage {
            MappingStorageV1::InProcess(bytes) => bytes,
            MappingStorageV1::Mapped(mapped) => mapped.as_slice(),
        }
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        match &mut self.storage {
            MappingStorageV1::InProcess(bytes) => bytes,
            MappingStorageV1::Mapped(mapped) => mapped.as_mut_slice(),
        }
    }

    fn bounded_slice(&self, start: usize, len: usize) -> Result<&[u8], ResourceErrorV1> {
        let bytes = self.bytes();
        let range = checked_bounded_range(bytes.len(), 0, bytes.len(), start, len)?;
        Ok(&bytes[range])
    }

    fn write_bounded_slice(&mut self, start: usize, bytes: &[u8]) -> Result<(), ResourceErrorV1> {
        let target = self.bytes_mut();
        let range = checked_bounded_range(target.len(), 0, target.len(), start, bytes.len())?;
        target[range].copy_from_slice(bytes);
        Ok(())
    }

    pub fn release_in_process(self) -> Result<(), IoErrorIdentityV1> {
        match self.storage {
            MappingStorageV1::InProcess(_) => Ok(()),
            MappingStorageV1::Mapped(_) => Err(IoErrorIdentityV1::Unsupported),
        }
    }

    pub(crate) fn release_native(self) -> Result<(), IoErrorIdentityV1> {
        match self.storage {
            MappingStorageV1::Mapped(mapped) => crate::mapping_v1::unmap_v1(mapped),
            // File-backed acquisition copies into owned bytes; dropping them is the release.
            MappingStorageV1::InProcess(_) => Ok(()),
        }
    }
}

#[derive(Debug)]
pub enum ResourceOwnerV1 {
    FsHandle(crate::ResourceHandleV1),
    Directory {
        handle: crate::ResourceHandleV1,
        ended: bool,
    },
    /// A directory with the capability at it (spec 38 §1.14.3). Its grant has the
    /// revocation node of the grant that it was opened under. Closing the resource
    /// ends the capability, since only this table holds the grant.
    DirectoryGrant(Box<CapabilityGrantV1>),
    Buffer(BufferRegionV1),
    Mapping(MappingRegionV1),
    SpawnPlan(crate::SpawnPlanV1),
    Child(ChildOwnerV1),
    PipeRead(std::os::fd::OwnedFd),
    PipeWrite(std::os::fd::OwnedFd),
    /// `family` is recorded at mint from the checked address; the stream
    /// option fit check reads it and never the descriptor (spec 38 §1.13.2).
    SocketListener {
        fd: std::os::fd::OwnedFd,
        address: Option<crate::SocketAddressV1>,
        family: crate::net_v1::SocketFamilyV1,
    },
    /// `family` is the checked connect address's, or the accepting
    /// listener's record copied at NetAccept.
    SocketStream {
        fd: std::os::fd::OwnedFd,
        address: Option<crate::SocketAddressV1>,
        family: crate::net_v1::SocketFamilyV1,
    },
    /// A bound datagram socket with the originating grant's Net scope and
    /// root, against which every send's peer is admitted.
    SocketDatagram {
        socket: crate::net_v1::DatagramSocketV1,
        scope: crate::NetScopeV1,
        root: crate::FsHandle,
    },
    ReadinessSet {
        epoll: std::os::fd::OwnedFd,
        registrations: std::collections::BTreeMap<u16, ReadinessRegistrationV1>,
    },
    EventCounter(std::os::fd::OwnedFd),
    MonotonicTimer(std::os::fd::OwnedFd),
    SignalClaim(SignalClaimOwnerV1),
}

#[derive(Debug)]
pub struct ChildOwnerV1 {
    process: crate::ChildProcessV1,
    taken_pipes: Vec<ResourceTokenV1>,
}

pub const RESOURCE_OBSERVATION_SCHEMA_VERSION_V1: u16 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceSettlementOutcomeV1 {
    Released,
    ReleaseFailed(IoErrorIdentityV1),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceSettlementObservationV1 {
    pub schema_version: u16,
    pub resource_kind: ResourceKindV1,
    pub identity: ResourceTraceIdentityV1,
    pub outcome: ResourceSettlementOutcomeV1,
}

#[derive(Debug)]
enum ResourceSlotStateV1 {
    Live {
        owner: ResourceOwnerV1,
        kind: ResourceKindV1,
        rights: crate::RightSet,
        identity: ResourceTraceIdentityV1,
        provenance: Option<crate::revocation_v1::RevocationNodeId>,
        admitted_leases: usize,
    },
    Closing {
        owner: ResourceOwnerV1,
        kind: ResourceKindV1,
        identity: ResourceTraceIdentityV1,
        admitted_leases: usize,
    },
    Vacant {
        last_identity: ResourceTraceIdentityV1,
    },
    Retired {
        last_identity: Option<ResourceTraceIdentityV1>,
    },
}

#[derive(Debug)]
struct ResourceSlotV1 {
    generation: u32,
    state: ResourceSlotStateV1,
}

#[derive(Debug, Default)]
pub struct ResourceTableV1 {
    slots: Vec<ResourceSlotV1>,
    next_acquisition_identity: u64,
    buffer_limits: BufferLimitsV1,
    live_owned_capacity: u64,
}

#[derive(Debug)]
pub struct PendingResourceCloseV1 {
    owner: ResourceOwnerV1,
    kind: ResourceKindV1,
    identity: ResourceTraceIdentityV1,
}

#[must_use = "resource admission must be drained before settlement can close or reuse a slot"]
struct ResourceAdmissionLeaseV1 {
    entries: Vec<ResourceAdmissionLeaseEntryV1>,
    _revocation_leases: Vec<crate::revocation_v1::RevocationAdmissionLease>,
}

#[derive(Clone, Copy, Debug)]
struct ResourceAdmissionLeaseEntryV1 {
    slot: u32,
    generation: u32,
    identity: ResourceTraceIdentityV1,
}

#[derive(Debug)]
enum ResourceReleaseReadinessV1 {
    Ready(PendingResourceCloseV1),
    Waiting,
}

impl ResourceTableV1 {
    pub fn with_buffer_limits(limits: BufferLimitsV1) -> Self {
        Self {
            slots: Vec::new(),
            next_acquisition_identity: 0,
            buffer_limits: limits,
            live_owned_capacity: 0,
        }
    }

    fn insert_owner(
        &mut self,
        owner: ResourceOwnerV1,
        kind: ResourceKindV1,
        rights: crate::RightSet,
        provenance: Option<crate::revocation_v1::RevocationNodeId>,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        self.next_acquisition_identity = self
            .next_acquisition_identity
            .checked_add(1)
            .expect("resource acquisition identity exhausted");
        let identity = ResourceTraceIdentityV1(self.next_acquisition_identity);
        if let Some((slot_index, slot)) = self
            .slots
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| matches!(slot.state, ResourceSlotStateV1::Vacant { .. }))
        {
            slot.state = ResourceSlotStateV1::Live {
                owner,
                kind,
                rights,
                identity,
                provenance,
                admitted_leases: 0,
            };
            return (
                ResourceTokenV1 {
                    slot: slot_index as u32,
                    generation: slot.generation,
                },
                identity,
            );
        }
        let slot = u32::try_from(self.slots.len()).expect("resource table exceeds u32");
        let generation = 1;
        self.slots.push(ResourceSlotV1 {
            generation,
            state: ResourceSlotStateV1::Live {
                owner,
                kind,
                rights,
                identity,
                provenance,
                admitted_leases: 0,
            },
        });
        (ResourceTokenV1 { slot, generation }, identity)
    }

    fn insert_plan(
        &mut self,
        plan: crate::SpawnPlanV1,
        provenance: crate::revocation_v1::RevocationNodeId,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        self.insert_owner(
            ResourceOwnerV1::SpawnPlan(plan), ResourceKindV1::SpawnPlan,
            crate::RightSet::EXECUTE, Some(provenance),
        )
    }

    fn insert_socket(
        &mut self,
        fd: std::os::fd::OwnedFd,
        kind: ResourceKindV1,
        provenance: crate::revocation_v1::RevocationNodeId,
        address: Option<crate::SocketAddressV1>,
        family: crate::net_v1::SocketFamilyV1,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        let owner = match kind {
            ResourceKindV1::SocketListener => ResourceOwnerV1::SocketListener { fd, address, family },
            ResourceKindV1::SocketStream => ResourceOwnerV1::SocketStream { fd, address, family },
            _ => unreachable!("socket insertion needs a socket kind"),
        };
        self.insert_owner(owner, kind, crate::RightSet::NONE, Some(provenance))
    }

    fn insert_datagram(
        &mut self,
        socket: crate::net_v1::DatagramSocketV1,
        scope: crate::NetScopeV1,
        root: crate::FsHandle,
        provenance: crate::revocation_v1::RevocationNodeId,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        self.insert_owner(
            ResourceOwnerV1::SocketDatagram { socket, scope, root },
            ResourceKindV1::SocketDatagram,
            crate::RightSet::NONE,
            Some(provenance),
        )
    }

    fn insert_child(
        &mut self,
        child: crate::ChildProcessV1,
        provenance: crate::revocation_v1::RevocationNodeId,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        self.insert_owner(
            ResourceOwnerV1::Child(ChildOwnerV1 { process: child, taken_pipes: Vec::new() }),
            ResourceKindV1::ChildProcess, crate::RightSet::EXECUTE, Some(provenance),
        )
    }

    #[cfg(test)]
    pub(crate) fn insert_child_for_test(
        &mut self,
        child: crate::ChildProcessV1,
        provenance: crate::revocation_v1::RevocationNodeId,
    ) -> ResourceTokenV1 {
        self.insert_child(child, provenance).0
    }

    #[cfg(test)]
    pub(crate) fn child_for_test(&mut self, token: ResourceTokenV1) -> &mut crate::ChildProcessV1 {
        let (ResourceOwnerV1::Child(child), _, _) = self
            .typed_owner_mut(token, ResourceKindV1::ChildProcess)
            .expect("test child remains live")
        else {
            unreachable!("validated child kind")
        };
        &mut child.process
    }

    fn insert_fs_handle(
        &mut self,
        owner: crate::ResourceHandleV1,
        rights: crate::RightSet,
        provenance: crate::revocation_v1::RevocationNodeId,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        self.insert_owner(
            ResourceOwnerV1::FsHandle(owner),
            ResourceKindV1::FsHandle,
            rights,
            Some(provenance),
        )
    }

    /// The resource has no rights of its own: only its capability is used.
    fn insert_directory_grant(
        &mut self,
        outer: &CapabilityGrantV1,
        root: crate::FsHandle,
        identity: crate::FsIdentity,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        let number = self.next_acquisition_identity.saturating_add(1);
        let grant = CapabilityGrantV1 {
            identity: CapabilityTraceIdentity(format!("{}/{number}", outer.identity.0)),
            capability: outer.capability.at_directory(root, identity),
            revocation_node: outer.revocation_node,
        };
        self.insert_owner(
            ResourceOwnerV1::DirectoryGrant(Box::new(grant)),
            ResourceKindV1::FsHandle,
            crate::RightSet::NONE,
            Some(outer.revocation_node),
        )
    }

    /// The grant of a capability at a directory. A token whose directory is
    /// closed is `Revoked`, also when another directory has its slot by now.
    fn directory_grant(
        &self,
        token: ResourceTokenV1,
    ) -> Result<&CapabilityGrantV1, FileErrorCauseV1> {
        let revoked = FileErrorCauseV1::Io(IoErrorIdentityV1::Revoked);
        let malformed = FileErrorCauseV1::Capability(CapabilityDeniedV1::MalformedCapability);
        let slot = match self.lookup(token) {
            Ok(slot) => slot,
            Err(ResourceErrorV1::Closed) => return Err(revoked),
            Err(_) => return Err(malformed),
        };
        match &slot.state {
            ResourceSlotStateV1::Live {
                owner: ResourceOwnerV1::DirectoryGrant(grant),
                ..
            } => Ok(grant),
            ResourceSlotStateV1::Live { .. } => Err(malformed),
            ResourceSlotStateV1::Closing { .. }
            | ResourceSlotStateV1::Vacant { .. }
            | ResourceSlotStateV1::Retired { .. } => Err(revoked),
        }
    }

    #[cfg(test)]
    pub(crate) fn insert_fs_handle_without_provenance_for_test(
        &mut self,
        owner: crate::ResourceHandleV1,
        rights: crate::RightSet,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        self.insert_owner(
            ResourceOwnerV1::FsHandle(owner),
            ResourceKindV1::FsHandle,
            rights,
            None,
        )
    }

    pub fn insert_buffer(
        &mut self,
        capacity: u64,
    ) -> Result<(ResourceTokenV1, ResourceTraceIdentityV1), ResourceErrorV1> {
        let total = self
            .live_owned_capacity
            .checked_add(capacity)
            .ok_or(ResourceErrorV1::BufferLimit)?;
        if capacity == 0
            || capacity > self.buffer_limits.per_buffer_max_capacity
            || total > self.buffer_limits.invocation_max_live_capacity
        {
            return Err(ResourceErrorV1::BufferLimit);
        }
        let capacity = usize::try_from(capacity).map_err(|_| ResourceErrorV1::BufferLimit)?;
        let buffer = BufferRegionV1::try_new(capacity)?;
        let inserted = self.insert_owner(
            ResourceOwnerV1::Buffer(buffer),
            ResourceKindV1::Buffer,
            crate::RightSet::from_bits(0),
            None,
        );
        self.live_owned_capacity = total;
        Ok(inserted)
    }

    fn mapping_capacity_total(&self, length: u64) -> Result<u64, ResourceErrorV1> {
        let accounted = mapping_accounted_capacity(length)?;
        let total = self
            .live_owned_capacity
            .checked_add(accounted)
            .ok_or(ResourceErrorV1::MappingLimit)?;
        if accounted > self.buffer_limits.per_mapping_max_capacity
            || total > self.buffer_limits.invocation_max_live_capacity
        {
            return Err(ResourceErrorV1::MappingLimit);
        }
        Ok(total)
    }

    pub(crate) fn insert_mapping(
        &mut self,
        region: MappingRegionV1,
        provenance: Option<crate::revocation_v1::RevocationNodeId>,
    ) -> Result<(ResourceTokenV1, ResourceTraceIdentityV1), ResourceErrorV1> {
        let length = u64::try_from(region.length()).map_err(|_| ResourceErrorV1::MappingLimit)?;
        let total = self.mapping_capacity_total(length)?;
        let rights = region.protection().rights();
        let inserted = self.insert_owner(
            ResourceOwnerV1::Mapping(region),
            ResourceKindV1::Mapping,
            rights,
            provenance,
        );
        self.live_owned_capacity = total;
        Ok(inserted)
    }

    fn typed_owner(
        &self, token: ResourceTokenV1, expected: ResourceKindV1,
    ) -> Result<(&ResourceOwnerV1, ResourceTraceIdentityV1, Option<crate::revocation_v1::RevocationNodeId>), ResourceErrorV1> {
        let slot = self.lookup(token)?;
        match &slot.state {
            ResourceSlotStateV1::Live { owner, kind, identity, provenance, .. } => {
                if *kind != expected {
                    return Err(ResourceErrorV1::ResourceKindMismatch { expected, actual: *kind });
                }
                Ok((owner, *identity, *provenance))
            }
            ResourceSlotStateV1::Closing { .. } | ResourceSlotStateV1::Retired { .. } => Err(ResourceErrorV1::Closed),
            ResourceSlotStateV1::Vacant { .. } => Err(ResourceErrorV1::MalformedResource),
        }
    }

    fn typed_owner_mut(
        &mut self, token: ResourceTokenV1, expected: ResourceKindV1,
    ) -> Result<(&mut ResourceOwnerV1, ResourceTraceIdentityV1, Option<crate::revocation_v1::RevocationNodeId>), ResourceErrorV1> {
        self.lookup(token)?;
        let slot = &mut self.slots[token.slot as usize];
        match &mut slot.state {
            ResourceSlotStateV1::Live { owner, kind, identity, provenance, .. } => {
                if *kind != expected {
                    return Err(ResourceErrorV1::ResourceKindMismatch { expected, actual: *kind });
                }
                Ok((owner, *identity, *provenance))
            }
            ResourceSlotStateV1::Closing { .. } | ResourceSlotStateV1::Retired { .. } => Err(ResourceErrorV1::Closed),
            ResourceSlotStateV1::Vacant { .. } => Err(ResourceErrorV1::MalformedResource),
        }
    }

    fn take_plan(&mut self, token: ResourceTokenV1) -> Result<(crate::SpawnPlanV1, ResourceTraceIdentityV1, crate::revocation_v1::RevocationNodeId), ResourceErrorV1> {
        let (_, identity, provenance) = self.typed_owner(token, ResourceKindV1::SpawnPlan)?;
        let provenance = provenance.ok_or(ResourceErrorV1::MalformedResource)?;
        let pending = self.begin_release(token)?;
        let ResourceOwnerV1::SpawnPlan(plan) = pending.owner else {
            unreachable!("validated plan owner changed before release")
        };
        Ok((plan, identity, provenance))
    }

    fn take_child_pipe(
        &mut self, child_token: ResourceTokenV1, fd: u8,
    ) -> Result<(ResourceTokenV1, ResourceTraceIdentityV1, ResourceTraceIdentityV1), SemanticErrorV1> {
        let (owner, child_identity, provenance) = self
            .typed_owner_mut(child_token, ResourceKindV1::ChildProcess)
            .map_err(SemanticErrorV1::Resource)?;
        let provenance = provenance.ok_or(ResourceErrorV1::MalformedResource).map_err(SemanticErrorV1::Resource)?;
        let ResourceOwnerV1::Child(child) = owner else { unreachable!("validated child kind") };
        let pipe = child.process.take_pipe(fd).map_err(|error| SemanticErrorV1::Io(io_error_identity_v1(&error)))?;
        let kind = if fd == 0 { ResourceKindV1::PipeWrite } else { ResourceKindV1::PipeRead };
        let owner = if fd == 0 { ResourceOwnerV1::PipeWrite(pipe) } else { ResourceOwnerV1::PipeRead(pipe) };
        let (token, identity) = self.insert_owner(owner, kind, crate::RightSet::from_bits(0), Some(provenance));
        let (owner, _, _) = self.typed_owner_mut(child_token, ResourceKindV1::ChildProcess)
            .expect("child remains live while taking a pipe");
        let ResourceOwnerV1::Child(child) = owner else { unreachable!("validated child kind") };
        child.taken_pipes.push(token);
        Ok((token, identity, child_identity))
    }

    fn settle_child_pipes(
        &mut self, child_token: ResourceTokenV1, backend: &mut impl HostEffectBackendV1,
    ) -> Result<Vec<ResourceSettlementObservationV1>, ResourceErrorV1> {
        let (owner, _, _) = self.typed_owner(child_token, ResourceKindV1::ChildProcess)?;
        let ResourceOwnerV1::Child(child) = owner else { unreachable!("validated child kind") };
        let mut tokens = child.taken_pipes.clone();
        tokens.reverse();
        let mut settled = Vec::new();
        let mut first_error = None;
        for token in tokens {
            match self.begin_release(token) {
                Ok(pending) => settled.push(match Self::finish_release_with(pending, backend) {
                    Ok(observation) => observation,
                    Err(ResourceErrorV1::ReleaseFailed { schema_version, resource_kind, identity, io }) =>
                        ResourceSettlementObservationV1 {
                            schema_version, resource_kind, identity,
                            outcome: ResourceSettlementOutcomeV1::ReleaseFailed(io),
                        },
                    Err(error) => { first_error.get_or_insert(error); continue; }
                }),
                Err(ResourceErrorV1::Closed) => {} // Closed early by the body.
                Err(error) => { first_error.get_or_insert(error); }
            }
        }
        first_error.map_or(Ok(settled), Err)
    }

    fn resolve_fs_owner(
        &self,
        token: ResourceTokenV1,
        required: crate::RightSet,
    ) -> Result<(&ResourceOwnerV1, ResourceTraceIdentityV1), ResourceErrorV1> {
        let slot = self.lookup(token)?;
        let (owner, kind, rights, identity) = match &slot.state {
            ResourceSlotStateV1::Live {
                owner,
                kind,
                rights,
                identity,
                ..
            } => (owner, kind, rights, identity),
            ResourceSlotStateV1::Closing { .. } => return Err(ResourceErrorV1::Closed),
            ResourceSlotStateV1::Vacant { .. } => return Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Retired { .. } => return Err(ResourceErrorV1::Closed),
        };
        if *kind != ResourceKindV1::FsHandle {
            return Err(ResourceErrorV1::ResourceKindMismatch {
                expected: ResourceKindV1::FsHandle,
                actual: *kind,
            });
        }
        if !rights.contains(required) {
            return Err(ResourceErrorV1::RightNotHeld {
                required: required.bits(),
                held: rights.bits(),
            });
        }
        Ok((owner, *identity))
    }

    pub fn resolve_fs_handle(
        &self,
        token: ResourceTokenV1,
        required: crate::RightSet,
    ) -> Result<(&crate::ResourceHandleV1, ResourceTraceIdentityV1), ResourceErrorV1> {
        let (owner, identity) = self.resolve_fs_owner(token, required)?;
        let ResourceOwnerV1::FsHandle(handle) = owner else {
            return Err(ResourceErrorV1::MalformedResource);
        };
        Ok((handle, identity))
    }

    fn resolve_directory_mut(
        &mut self,
        token: ResourceTokenV1,
    ) -> Result<(&crate::ResourceHandleV1, &mut bool, ResourceTraceIdentityV1), ResourceErrorV1> {
        // Check rights before classifying the owner, just as on the file path.
        let (_, identity) = self.resolve_fs_owner(token, crate::RightSet::ENUMERATE)?;
        match &mut self.slots[token.slot as usize].state {
            ResourceSlotStateV1::Live {
                owner: ResourceOwnerV1::Directory { handle, ended },
                ..
            } => Ok((handle, ended, identity)),
            _ => Err(ResourceErrorV1::MalformedResource),
        }
    }

    fn resolve_fs_handle_with_provenance(
        &self,
        token: ResourceTokenV1,
        required: crate::RightSet,
    ) -> Result<
        (
            &crate::ResourceHandleV1,
            ResourceTraceIdentityV1,
            crate::RightSet,
            Option<crate::revocation_v1::RevocationNodeId>,
        ),
        ResourceErrorV1,
    > {
        let slot = self.lookup(token)?;
        let (owner, kind, rights, identity, provenance) = match &slot.state {
            ResourceSlotStateV1::Live {
                owner,
                kind,
                rights,
                identity,
                provenance,
                ..
            } => (owner, kind, rights, identity, provenance),
            ResourceSlotStateV1::Closing { .. } => return Err(ResourceErrorV1::Closed),
            ResourceSlotStateV1::Vacant { .. } => return Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Retired { .. } => return Err(ResourceErrorV1::Closed),
        };
        if *kind != ResourceKindV1::FsHandle {
            return Err(ResourceErrorV1::ResourceKindMismatch {
                expected: ResourceKindV1::FsHandle,
                actual: *kind,
            });
        }
        if !rights.contains(required) {
            return Err(ResourceErrorV1::RightNotHeld {
                required: required.bits(),
                held: rights.bits(),
            });
        }
        let ResourceOwnerV1::FsHandle(owner) = owner else {
            return Err(ResourceErrorV1::MalformedResource);
        };
        Ok((owner, *identity, *rights, *provenance))
    }

    pub fn resolve_buffer(
        &self,
        token: ResourceTokenV1,
    ) -> Result<(&BufferRegionV1, ResourceTraceIdentityV1), ResourceErrorV1> {
        let slot = self.lookup(token)?;
        let (owner, kind, identity) = match &slot.state {
            ResourceSlotStateV1::Live {
                owner,
                kind,
                identity,
                ..
            } => (owner, kind, identity),
            ResourceSlotStateV1::Closing { .. } => return Err(ResourceErrorV1::Closed),
            ResourceSlotStateV1::Vacant { .. } => return Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Retired { .. } => return Err(ResourceErrorV1::Closed),
        };
        if *kind != ResourceKindV1::Buffer {
            return Err(ResourceErrorV1::ResourceKindMismatch {
                expected: ResourceKindV1::Buffer,
                actual: *kind,
            });
        }
        let ResourceOwnerV1::Buffer(buffer) = owner else {
            return Err(ResourceErrorV1::MalformedResource);
        };
        Ok((buffer, *identity))
    }

    pub fn resolve_mapping(
        &self,
        token: ResourceTokenV1,
        required: crate::RightSet,
    ) -> Result<(&MappingRegionV1, ResourceTraceIdentityV1), ResourceErrorV1> {
        let slot = self.lookup(token)?;
        let (owner, kind, rights, identity) = match &slot.state {
            ResourceSlotStateV1::Live {
                owner,
                kind,
                rights,
                identity,
                ..
            } => (owner, kind, rights, identity),
            ResourceSlotStateV1::Closing { .. } => return Err(ResourceErrorV1::Closed),
            ResourceSlotStateV1::Vacant { .. } => return Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Retired { .. } => return Err(ResourceErrorV1::Closed),
        };
        if *kind != ResourceKindV1::Mapping {
            return Err(ResourceErrorV1::ResourceKindMismatch {
                expected: ResourceKindV1::Mapping,
                actual: *kind,
            });
        }
        if !rights.contains(required) {
            return Err(ResourceErrorV1::RightNotHeld {
                required: required.bits(),
                held: rights.bits(),
            });
        }
        let ResourceOwnerV1::Mapping(region) = owner else {
            return Err(ResourceErrorV1::MalformedResource);
        };
        Ok((region, *identity))
    }

    fn resolve_mapping_mut(
        &mut self,
        token: ResourceTokenV1,
        required: crate::RightSet,
    ) -> Result<(&mut MappingRegionV1, ResourceTraceIdentityV1), ResourceErrorV1> {
        self.lookup(token)?;
        let slot = &mut self.slots[token.slot as usize];
        let (owner, kind, rights, identity) = match &mut slot.state {
            ResourceSlotStateV1::Live {
                owner,
                kind,
                rights,
                identity,
                ..
            } => (owner, kind, rights, identity),
            ResourceSlotStateV1::Closing { .. } => return Err(ResourceErrorV1::Closed),
            ResourceSlotStateV1::Vacant { .. } => return Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Retired { .. } => return Err(ResourceErrorV1::Closed),
        };
        if *kind != ResourceKindV1::Mapping {
            return Err(ResourceErrorV1::ResourceKindMismatch {
                expected: ResourceKindV1::Mapping,
                actual: *kind,
            });
        }
        if !rights.contains(required) {
            return Err(ResourceErrorV1::RightNotHeld {
                required: required.bits(),
                held: rights.bits(),
            });
        }
        let ResourceOwnerV1::Mapping(region) = owner else {
            return Err(ResourceErrorV1::MalformedResource);
        };
        Ok((region, *identity))
    }

    fn with_mapping_view<R>(
        &mut self,
        revocation: &crate::RevocationDomain,
        target: ResourceTokenV1,
        span_origin: ResourceTokenV1,
        required: crate::RightSet,
        operation: impl FnOnce(&mut MappingRegionV1) -> Result<R, ResourceErrorV1>,
    ) -> Result<R, SemanticErrorV1> {
        let admission = self.admit_resources(revocation, &[target])?;
        let result = checked_span_origin(target, span_origin)
            .and_then(|()| {
                self.resolve_mapping_mut(target, required)
                    .map(|(region, _)| region)
            })
            .and_then(operation)
            .map_err(SemanticErrorV1::Resource);
        assert!(
            self.finish_admission(admission).is_empty(),
            "synchronous mapping view cannot overlap a release request"
        );
        result
    }

    pub(crate) fn read_mapping_view(
        &mut self,
        revocation: &crate::RevocationDomain,
        target: ResourceTokenV1,
        span_origin: ResourceTokenV1,
        start: u64,
        length: u64,
    ) -> Result<Vec<u8>, SemanticErrorV1> {
        let start = usize::try_from(start)
            .map_err(|_| SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))?;
        let length = usize::try_from(length)
            .map_err(|_| SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))?;
        self.with_mapping_view(
            revocation,
            target,
            span_origin,
            crate::RightSet::READ,
            |region| region.bounded_slice(start, length).map(<[u8]>::to_vec),
        )
    }

    pub(crate) fn write_mapping_view(
        &mut self,
        revocation: &crate::RevocationDomain,
        target: ResourceTokenV1,
        span_origin: ResourceTokenV1,
        start: u64,
        bytes: &[u8],
    ) -> Result<(), SemanticErrorV1> {
        let start = usize::try_from(start)
            .map_err(|_| SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))?;
        self.with_mapping_view(
            revocation,
            target,
            span_origin,
            crate::RightSet::WRITE,
            |region| region.write_bounded_slice(start, bytes),
        )
    }

    pub fn identity(
        &self,
        token: ResourceTokenV1,
    ) -> Result<ResourceTraceIdentityV1, ResourceErrorV1> {
        if token.generation == 0 {
            return Err(ResourceErrorV1::MalformedResource);
        }
        let Some(slot) = self.slots.get(token.slot as usize) else {
            return Err(ResourceErrorV1::MalformedResource);
        };
        match &slot.state {
            ResourceSlotStateV1::Live { identity, .. } if token.generation == slot.generation => {
                Ok(*identity)
            }
            ResourceSlotStateV1::Live { .. } if token.generation < slot.generation => {
                Err(ResourceErrorV1::Closed)
            }
            ResourceSlotStateV1::Live { .. } => Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Closing { identity, .. }
                if token.generation == slot.generation =>
            {
                Ok(*identity)
            }
            ResourceSlotStateV1::Closing { .. } if token.generation < slot.generation => {
                Err(ResourceErrorV1::Closed)
            }
            ResourceSlotStateV1::Closing { .. } => Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Vacant { last_identity }
                if token.generation.checked_add(1) == Some(slot.generation) =>
            {
                Ok(*last_identity)
            }
            ResourceSlotStateV1::Retired {
                last_identity: Some(last_identity),
            } if token.generation == slot.generation => Ok(*last_identity),
            ResourceSlotStateV1::Vacant { .. } | ResourceSlotStateV1::Retired { .. }
                if token.generation < slot.generation =>
            {
                Err(ResourceErrorV1::Closed)
            }
            ResourceSlotStateV1::Vacant { .. } => Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Retired { .. } => Err(ResourceErrorV1::MalformedResource),
        }
    }

    fn lookup(&self, token: ResourceTokenV1) -> Result<&ResourceSlotV1, ResourceErrorV1> {
        if token.generation == 0 {
            return Err(ResourceErrorV1::MalformedResource);
        }
        let Some(slot) = self.slots.get(token.slot as usize) else {
            return Err(ResourceErrorV1::MalformedResource);
        };
        if token.generation < slot.generation {
            return Err(ResourceErrorV1::Closed);
        }
        if token.generation > slot.generation {
            return Err(ResourceErrorV1::MalformedResource);
        }
        Ok(slot)
    }

    fn admit_resources(
        &mut self,
        revocation: &crate::RevocationDomain,
        tokens: &[ResourceTokenV1],
    ) -> Result<ResourceAdmissionLeaseV1, SemanticErrorV1> {
        let mut entries = Vec::with_capacity(tokens.len());
        let mut revocation_leases = Vec::new();
        for token in tokens {
            let slot = self.lookup(*token).map_err(SemanticErrorV1::Resource)?;
            let (identity, provenance) = match &slot.state {
                ResourceSlotStateV1::Live {
                    identity,
                    provenance,
                    ..
                } => (*identity, *provenance),
                ResourceSlotStateV1::Closing { .. } | ResourceSlotStateV1::Retired { .. } => {
                    return Err(SemanticErrorV1::Resource(ResourceErrorV1::Closed));
                }
                ResourceSlotStateV1::Vacant { .. } => {
                    return Err(SemanticErrorV1::Resource(
                        ResourceErrorV1::MalformedResource,
                    ));
                }
            };
            if let Some(provenance) = provenance {
                let Some(lease) = revocation.admit(provenance) else {
                    return Err(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked));
                };
                revocation_leases.push(lease);
            }
            entries.push(ResourceAdmissionLeaseEntryV1 {
                slot: token.slot,
                generation: token.generation,
                identity,
            });
        }
        for entry in &entries {
            let slot = &mut self.slots[entry.slot as usize];
            let ResourceSlotStateV1::Live {
                identity,
                admitted_leases,
                ..
            } = &mut slot.state
            else {
                unreachable!("validated resource changed before synchronous admission")
            };
            assert_eq!(slot.generation, entry.generation);
            assert_eq!(*identity, entry.identity);
            *admitted_leases = admitted_leases
                .checked_add(1)
                .expect("resource admission lease count exhausted");
        }
        Ok(ResourceAdmissionLeaseV1 {
            entries,
            _revocation_leases: revocation_leases,
        })
    }

    fn finish_admission(&mut self, lease: ResourceAdmissionLeaseV1) -> Vec<PendingResourceCloseV1> {
        let mut pending = Vec::new();
        for entry in lease.entries {
            let completed_close = {
                let slot = &mut self.slots[entry.slot as usize];
                assert_eq!(slot.generation, entry.generation);
                match &mut slot.state {
                    ResourceSlotStateV1::Live {
                        identity,
                        admitted_leases,
                        ..
                    } => {
                        assert_eq!(*identity, entry.identity);
                        *admitted_leases = admitted_leases
                            .checked_sub(1)
                            .expect("resource admission lease count underflow");
                        None
                    }
                    ResourceSlotStateV1::Closing {
                        identity,
                        admitted_leases,
                        ..
                    } => {
                        assert_eq!(*identity, entry.identity);
                        *admitted_leases = admitted_leases
                            .checked_sub(1)
                            .expect("resource admission lease count underflow");
                        (*admitted_leases == 0).then(|| {
                            std::mem::replace(
                                &mut slot.state,
                                ResourceSlotStateV1::Retired {
                                    last_identity: None,
                                },
                            )
                        })
                    }
                    ResourceSlotStateV1::Vacant { .. } | ResourceSlotStateV1::Retired { .. } => {
                        unreachable!("resource was reused before its admitted lease drained")
                    }
                }
            };
            match completed_close {
                Some(ResourceSlotStateV1::Closing {
                    owner,
                    kind,
                    identity,
                    admitted_leases: 0,
                }) => {
                    if let Some(capacity) = Self::owned_capacity(&owner) {
                        self.live_owned_capacity = self
                            .live_owned_capacity
                            .checked_sub(capacity)
                            .expect("live owned capacity accounting underflow");
                    }
                    Self::vacate_released_slot(&mut self.slots[entry.slot as usize], identity);
                    pending.push(PendingResourceCloseV1 {
                        owner,
                        kind,
                        identity,
                    });
                }
                Some(_) => unreachable!("only a fully drained closing slot can complete"),
                None => {}
            }
        }
        pending
    }

    fn vacate_released_slot(slot: &mut ResourceSlotV1, identity: ResourceTraceIdentityV1) {
        match slot.generation.checked_add(1) {
            Some(next) => {
                slot.generation = next;
                slot.state = ResourceSlotStateV1::Vacant {
                    last_identity: identity,
                };
            }
            None => {
                slot.state = ResourceSlotStateV1::Retired {
                    last_identity: Some(identity),
                }
            }
        }
    }

    fn request_release(
        &mut self,
        token: ResourceTokenV1,
    ) -> Result<ResourceReleaseReadinessV1, ResourceErrorV1> {
        if token.generation == 0 {
            return Err(ResourceErrorV1::MalformedResource);
        }
        let Some(slot) = self.slots.get_mut(token.slot as usize) else {
            return Err(ResourceErrorV1::MalformedResource);
        };
        if token.generation < slot.generation {
            return Err(ResourceErrorV1::Closed);
        }
        if token.generation > slot.generation {
            return Err(ResourceErrorV1::MalformedResource);
        }
        match &slot.state {
            ResourceSlotStateV1::Closing { .. } | ResourceSlotStateV1::Retired { .. } => {
                return Err(ResourceErrorV1::Closed);
            }
            ResourceSlotStateV1::Vacant { .. } => return Err(ResourceErrorV1::MalformedResource),
            ResourceSlotStateV1::Live { .. } => {}
        }
        let state = std::mem::replace(
            &mut slot.state,
            ResourceSlotStateV1::Retired {
                last_identity: None,
            },
        );
        let ResourceSlotStateV1::Live {
            owner,
            kind,
            identity,
            admitted_leases,
            ..
        } = state
        else {
            unreachable!("live resource changed before synchronous release")
        };
        if admitted_leases != 0 {
            slot.state = ResourceSlotStateV1::Closing {
                owner,
                kind,
                identity,
                admitted_leases,
            };
            return Ok(ResourceReleaseReadinessV1::Waiting);
        }
        if let Some(capacity) = Self::owned_capacity(&owner) {
            self.live_owned_capacity = self
                .live_owned_capacity
                .checked_sub(capacity)
                .expect("live owned capacity accounting underflow");
        }
        Self::vacate_released_slot(slot, identity);
        Ok(ResourceReleaseReadinessV1::Ready(PendingResourceCloseV1 {
            owner,
            kind,
            identity,
        }))
    }

    fn owned_capacity(owner: &ResourceOwnerV1) -> Option<u64> {
        match owner {
            ResourceOwnerV1::FsHandle(_) | ResourceOwnerV1::Directory { .. }
            | ResourceOwnerV1::DirectoryGrant(_)
            | ResourceOwnerV1::SpawnPlan(_)
            | ResourceOwnerV1::Child(_)
            | ResourceOwnerV1::PipeRead(_)
            | ResourceOwnerV1::PipeWrite(_)
            | ResourceOwnerV1::SocketListener { .. }
            | ResourceOwnerV1::SocketStream { .. }
            | ResourceOwnerV1::SocketDatagram { .. } | ResourceOwnerV1::ReadinessSet { .. } | ResourceOwnerV1::EventCounter(_)
            | ResourceOwnerV1::MonotonicTimer(_) | ResourceOwnerV1::SignalClaim(_) => None,
            ResourceOwnerV1::Buffer(buffer) => Some(buffer.capacity() as u64),
            ResourceOwnerV1::Mapping(region) => Some(
                mapping_accounted_capacity(region.length() as u64)
                    .expect("a live mapping has nonzero page-accounted capacity"),
            ),
        }
    }

    fn begin_release(
        &mut self,
        token: ResourceTokenV1,
    ) -> Result<PendingResourceCloseV1, ResourceErrorV1> {
        match self.request_release(token)? {
            ResourceReleaseReadinessV1::Ready(pending) => Ok(pending),
            ResourceReleaseReadinessV1::Waiting => {
                unreachable!("synchronous dispatcher cannot overlap release with a live borrow")
            }
        }
    }

    pub fn finish_release_with(
        pending: PendingResourceCloseV1,
        backend: &mut impl HostEffectBackendV1,
    ) -> Result<ResourceSettlementObservationV1, ResourceErrorV1> {
        let PendingResourceCloseV1 {
            owner,
            kind,
            identity,
        } = pending;
        let closed = match owner {
            ResourceOwnerV1::FsHandle(handle) | ResourceOwnerV1::Directory { handle, .. } => {
                backend.resource_close(handle)
            }
            ResourceOwnerV1::Buffer(_) => Ok(()),
            ResourceOwnerV1::Mapping(region) => backend.resource_unmap(region),
            ResourceOwnerV1::DirectoryGrant(_) => Ok(()),
            ResourceOwnerV1::SpawnPlan(_) | ResourceOwnerV1::PipeRead(_)
            | ResourceOwnerV1::PipeWrite(_) | ResourceOwnerV1::SocketListener { .. }
            | ResourceOwnerV1::SocketStream { .. }
            | ResourceOwnerV1::SocketDatagram { .. } | ResourceOwnerV1::ReadinessSet { .. } | ResourceOwnerV1::EventCounter(_)
            | ResourceOwnerV1::MonotonicTimer(_) | ResourceOwnerV1::SignalClaim(_) => Ok(()),
            ResourceOwnerV1::Child(child) => backend.process_settle(child.process, false),
        };
        match closed {
            Ok(()) => Ok(ResourceSettlementObservationV1 {
                schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: kind,
                identity,
                outcome: ResourceSettlementOutcomeV1::Released,
            }),
            Err(io) => Err(ResourceErrorV1::ReleaseFailed {
                schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: kind,
                identity,
                io,
            }),
        }
    }

    pub fn finalize_all_with(
        &mut self,
        backend: &mut impl HostEffectBackendV1,
    ) -> Vec<ResourceSettlementObservationV1> {
        self.finalize_all_with_mode(backend, false)
    }

    pub fn finalize_all_with_mode(
        &mut self,
        backend: &mut impl HostEffectBackendV1,
        terminal_error: bool,
    ) -> Vec<ResourceSettlementObservationV1> {
        let mut tokens = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(slot, entry)| {
                matches!(entry.state, ResourceSlotStateV1::Live { .. }).then_some(ResourceTokenV1 {
                    slot: slot as u32,
                    generation: entry.generation,
                })
            })
            .collect::<Vec<_>>();
        if tokens.iter().any(|token| matches!(self.typed_owner(*token, ResourceKindV1::ChildProcess), Ok(_))) {
            // Child settlement follows every taken pipe close, regardless of
            // slot reuse. Reverse acquisition order also closes untaken ends
            // before wait inside ChildProcess::settle.
            tokens.sort_by_key(|token| {
                let slot = &self.slots[token.slot as usize];
                let ResourceSlotStateV1::Live { kind, identity, .. } = &slot.state else { unreachable!() };
                (*kind == ResourceKindV1::ChildProcess, std::cmp::Reverse(identity.0))
            });
        }
        tokens
            .into_iter()
            .filter_map(|token| {
                let pending = self.begin_release(token).ok()?;
                let kind = pending.kind;
                let identity = pending.identity;
                let closed = match pending.owner {
                    ResourceOwnerV1::FsHandle(handle) | ResourceOwnerV1::Directory { handle, .. } => {
                        backend.resource_close(handle)
                    }
                    ResourceOwnerV1::Buffer(_) => Ok(()),
                    ResourceOwnerV1::Mapping(region) => backend.resource_unmap(region),
                    ResourceOwnerV1::DirectoryGrant(_) => Ok(()),
                    ResourceOwnerV1::SpawnPlan(_) | ResourceOwnerV1::PipeRead(_)
                    | ResourceOwnerV1::PipeWrite(_) | ResourceOwnerV1::SocketListener { .. }
                    | ResourceOwnerV1::SocketStream { .. }
                    | ResourceOwnerV1::SocketDatagram { .. } | ResourceOwnerV1::ReadinessSet { .. } | ResourceOwnerV1::EventCounter(_)
                    | ResourceOwnerV1::MonotonicTimer(_) | ResourceOwnerV1::SignalClaim(_) => Ok(()),
                    ResourceOwnerV1::Child(child) => backend.process_settle(child.process, terminal_error),
                };
                Some(match closed {
                    Ok(()) => ResourceSettlementObservationV1 {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: kind,
                        identity,
                        outcome: ResourceSettlementOutcomeV1::Released,
                    },
                    Err(io) => ResourceSettlementObservationV1 {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: kind,
                        identity,
                        outcome: ResourceSettlementOutcomeV1::ReleaseFailed(io),
                    },
                })
            })
            .collect()
    }

    fn two_live_slots_mut(
        &mut self,
        first: ResourceTokenV1,
        second: ResourceTokenV1,
    ) -> Result<(&mut ResourceSlotV1, &mut ResourceSlotV1), ResourceErrorV1> {
        self.lookup(first)?;
        self.lookup(second)?;
        if first.slot == second.slot {
            let slot = &self.slots[first.slot as usize];
            let ResourceSlotStateV1::Live { kind: actual, .. } = &slot.state else {
                return Err(ResourceErrorV1::Closed);
            };
            return Err(ResourceErrorV1::ResourceKindMismatch {
                expected: match actual {
                    ResourceKindV1::FsHandle => ResourceKindV1::Buffer,
                    ResourceKindV1::Buffer | ResourceKindV1::Mapping
                    | ResourceKindV1::SpawnPlan | ResourceKindV1::ChildProcess
                    | ResourceKindV1::PipeRead | ResourceKindV1::PipeWrite
                    | ResourceKindV1::SocketListener | ResourceKindV1::SocketStream
                    | ResourceKindV1::SocketDatagram | ResourceKindV1::ReadinessSet | ResourceKindV1::EventCounter
                    | ResourceKindV1::MonotonicTimer | ResourceKindV1::SignalClaim => ResourceKindV1::FsHandle,
                },
                actual: *actual,
            });
        }
        let (low, high, swapped) = if first.slot < second.slot {
            (first, second, false)
        } else {
            (second, first, true)
        };
        let (left, right) = self.slots.split_at_mut(high.slot as usize);
        let low_slot = &mut left[low.slot as usize];
        let high_slot = &mut right[0];
        if swapped {
            Ok((high_slot, low_slot))
        } else {
            Ok((low_slot, high_slot))
        }
    }

    pub fn with_fs_and_buffer_mut<R>(
        &mut self,
        file: ResourceTokenV1,
        file_right: crate::RightSet,
        buffer: ResourceTokenV1,
        f: impl FnOnce(
            &crate::ResourceHandleV1,
            ResourceTraceIdentityV1,
            &mut BufferRegionV1,
            ResourceTraceIdentityV1,
        ) -> Result<R, SemanticErrorV1>,
    ) -> Result<R, SemanticErrorV1> {
        let (file_slot, buffer_slot) = self
            .two_live_slots_mut(file, buffer)
            .map_err(SemanticErrorV1::Resource)?;
        let ResourceSlotStateV1::Live {
            owner: file_owner,
            kind: file_kind,
            rights,
            identity: file_identity,
            ..
        } = &mut file_slot.state
        else {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::Closed));
        };
        if *file_kind != ResourceKindV1::FsHandle {
            return Err(SemanticErrorV1::Resource(
                ResourceErrorV1::ResourceKindMismatch {
                    expected: ResourceKindV1::FsHandle,
                    actual: *file_kind,
                },
            ));
        }
        if !rights.contains(file_right) {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
                required: file_right.bits(),
                held: rights.bits(),
            }));
        }
        let ResourceOwnerV1::FsHandle(file_owner) = file_owner else {
            return Err(SemanticErrorV1::Resource(
                ResourceErrorV1::MalformedResource,
            ));
        };
        let ResourceSlotStateV1::Live {
            owner: buffer_owner,
            kind: buffer_kind,
            identity: buffer_identity,
            ..
        } = &mut buffer_slot.state
        else {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::Closed));
        };
        if *buffer_kind != ResourceKindV1::Buffer {
            return Err(SemanticErrorV1::Resource(
                ResourceErrorV1::ResourceKindMismatch {
                    expected: ResourceKindV1::Buffer,
                    actual: *buffer_kind,
                },
            ));
        }
        let ResourceOwnerV1::Buffer(buffer_owner) = buffer_owner else {
            return Err(SemanticErrorV1::Resource(
                ResourceErrorV1::MalformedResource,
            ));
        };
        f(file_owner, *file_identity, buffer_owner, *buffer_identity)
    }

    fn with_pipe_and_buffer_mut<R>(
        &mut self, pipe: ResourceTokenV1, kind: ResourceKindV1,
        buffer: ResourceTokenV1,
        f: impl FnOnce(&std::os::fd::OwnedFd, ResourceTraceIdentityV1,
                       &mut BufferRegionV1, ResourceTraceIdentityV1) -> Result<R, SemanticErrorV1>,
    ) -> Result<R, SemanticErrorV1> {
        let (pipe_slot, buffer_slot) = self.two_live_slots_mut(pipe, buffer).map_err(SemanticErrorV1::Resource)?;
        let ResourceSlotStateV1::Live { owner: pipe_owner, kind: pipe_kind, identity: pipe_identity, .. } = &mut pipe_slot.state else {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::Closed));
        };
        if *pipe_kind != kind {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::ResourceKindMismatch { expected: kind, actual: *pipe_kind }));
        }
        let fd = match pipe_owner {
            ResourceOwnerV1::PipeRead(fd) if kind == ResourceKindV1::PipeRead => fd,
            ResourceOwnerV1::PipeWrite(fd) if kind == ResourceKindV1::PipeWrite => fd,
            ResourceOwnerV1::SocketStream { fd, .. } if kind == ResourceKindV1::SocketStream => fd,
            _ => return Err(SemanticErrorV1::Resource(ResourceErrorV1::MalformedResource)),
        };
        let ResourceSlotStateV1::Live { owner: buffer_owner, kind: buffer_kind, identity: buffer_identity, .. } = &mut buffer_slot.state else {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::Closed));
        };
        if *buffer_kind != ResourceKindV1::Buffer {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::ResourceKindMismatch { expected: ResourceKindV1::Buffer, actual: *buffer_kind }));
        }
        let ResourceOwnerV1::Buffer(region) = buffer_owner else { return Err(SemanticErrorV1::Resource(ResourceErrorV1::MalformedResource)) };
        f(fd, *pipe_identity, region, *buffer_identity)
    }

    #[allow(clippy::type_complexity)]
    fn with_datagram_and_buffer_mut<R>(
        &mut self, socket: ResourceTokenV1, buffer: ResourceTokenV1,
        f: impl FnOnce(&crate::net_v1::DatagramSocketV1, crate::NetScopeV1, &crate::FsHandle,
                       ResourceTraceIdentityV1, &mut BufferRegionV1, ResourceTraceIdentityV1) -> Result<R, SemanticErrorV1>,
    ) -> Result<R, SemanticErrorV1> {
        let (socket_slot, buffer_slot) = self.two_live_slots_mut(socket, buffer).map_err(SemanticErrorV1::Resource)?;
        let ResourceSlotStateV1::Live { owner: socket_owner, kind: socket_kind, identity: socket_identity, .. } = &mut socket_slot.state else {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::Closed));
        };
        if *socket_kind != ResourceKindV1::SocketDatagram {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::ResourceKindMismatch { expected: ResourceKindV1::SocketDatagram, actual: *socket_kind }));
        }
        let ResourceOwnerV1::SocketDatagram { socket, scope, root } = socket_owner else {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::MalformedResource));
        };
        let ResourceSlotStateV1::Live { owner: buffer_owner, kind: buffer_kind, identity: buffer_identity, .. } = &mut buffer_slot.state else {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::Closed));
        };
        if *buffer_kind != ResourceKindV1::Buffer {
            return Err(SemanticErrorV1::Resource(ResourceErrorV1::ResourceKindMismatch { expected: ResourceKindV1::Buffer, actual: *buffer_kind }));
        }
        let ResourceOwnerV1::Buffer(region) = buffer_owner else { return Err(SemanticErrorV1::Resource(ResourceErrorV1::MalformedResource)) };
        f(socket, *scope, root, *socket_identity, region, *buffer_identity)
    }

    #[cfg(test)]
    fn force_generation_for_test(
        &mut self,
        token: ResourceTokenV1,
        generation: u32,
    ) -> ResourceTokenV1 {
        let slot = &mut self.slots[token.slot as usize];
        slot.generation = generation;
        ResourceTokenV1 {
            slot: token.slot,
            generation,
        }
    }
}

/// Host leaves behind the single semantic dispatcher.
pub trait HostEffectBackendV1 {
    fn console_read(
        &mut self,
        _stream: ConsoleStreamV1,
        _limit: u64,
    ) -> Result<CanonicalReplyV1, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn console_write(
        &mut self,
        stream: ConsoleStreamV1,
        bytes: &[u8],
    ) -> Result<(), IoErrorIdentityV1>;
    fn console_flush(&mut self, stream: ConsoleStreamV1) -> Result<(), IoErrorIdentityV1>;
    fn console_is_terminal(&mut self, stream: ConsoleStreamV1) -> bool;
    fn event_counter_open(&mut self) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
        event_counter::open()
    }
    fn event_counter_add(
        &mut self, counter: std::os::fd::BorrowedFd<'_>, amount: u64,
    ) -> Result<Option<()>, SemanticErrorV1> {
        event_counter::add(counter, amount)
    }
    fn event_counter_take(
        &mut self, counter: std::os::fd::BorrowedFd<'_>,
    ) -> Result<Option<u64>, SemanticErrorV1> {
        event_counter::take(counter)
    }
    fn monotonic_timer_open(&mut self) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
        timer::open()
    }
    fn monotonic_timer_arm(
        &mut self, timer: std::os::fd::BorrowedFd<'_>, first: u64, period: Option<u64>,
    ) -> Result<(), IoErrorIdentityV1> {
        timer::arm(timer, first, period)
    }
    fn monotonic_timer_disarm(&mut self, timer: std::os::fd::BorrowedFd<'_>) -> Result<(), IoErrorIdentityV1> {
        timer::disarm(timer)
    }
    fn monotonic_timer_take(&mut self, timer: std::os::fd::BorrowedFd<'_>) -> Result<Option<u64>, SemanticErrorV1> {
        timer::take(timer)
    }
    fn signal_claim_create_fd(&mut self, signals: u8) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
        signal::create_fd(signals)
    }
    fn readiness_open(&mut self) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
        readiness::open()
    }
    fn readiness_control(
        &mut self, epoll: std::os::fd::BorrowedFd<'_>, member: std::os::fd::BorrowedFd<'_>,
        action: ReadinessControlV1,
    ) -> Result<(), IoErrorIdentityV1> {
        readiness::control(epoll, member, action)
    }
    fn readiness_poll(
        &mut self, epoll: std::os::fd::BorrowedFd<'_>, maxevents: usize, timeout: i32,
    ) -> Result<Vec<(u64, u32)>, IoErrorIdentityV1> {
        readiness::poll(epoll, maxevents, timeout)
    }
    fn clock_wall_now(&mut self) -> Vec<u8> {
        Vec::new()
    }
    fn clock_monotonic_now(&mut self) -> Vec<u8> {
        Vec::new()
    }
    fn clock_sleep_until(&mut self, _deadline: u64) {}
    /// Read `count` bytes from the kernel CSPRNG.
    ///
    /// The default is the UNAVAILABLE outcome rather than an empty or
    /// substitute buffer: ABI-S3 D3 forbids a userspace PRNG, a seeded
    /// substitute, a cached weak source, and any silent fallback, so a
    /// backend that has not wired a kernel source must report unavailable
    /// and return no bytes at all.
    fn entropy_random_bytes(&mut self, _count: u64) -> Result<Vec<u8>, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    /// The facts of spec 38 §1.17. As for the entropy source, a backend that
    /// has no reading says so and gives no value.
    fn system_names(&mut self) -> Result<crate::SystemNamesV1, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn system_processors(&mut self) -> Result<crate::SystemProcessorsV1, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn process_identity(&mut self) -> Result<crate::ProcessIdentityV1, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    /// The three account look-ups are asked only for accounts that a system can
    /// have. The dispatcher answers for the others.
    fn user_account(
        &mut self,
        _account: &crate::AccountV1,
    ) -> Result<Option<crate::UserAccountV1>, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn group_account(
        &mut self,
        _account: &crate::AccountV1,
    ) -> Result<Option<crate::GroupAccountV1>, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn user_groups(
        &mut self,
        _name: &std::ffi::CStr,
    ) -> Result<Option<Vec<u32>>, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn niceness(&mut self) -> Result<crate::NicenessV1, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    /// Spec 38 §1.11.5. A backend that cannot change it says so.
    fn change_niceness(
        &mut self,
        _change: crate::NicenessChangeV1,
    ) -> Result<(), IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn fs_read_file(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
    ) -> Result<Vec<u8>, FileErrorCauseV1>;
    fn fs_write_file(
        &mut self,
        grant: &CapabilityGrantV1,
        path: &[u8],
        create_policy: CreatePolicyV1,
        bytes: &[u8],
    ) -> Result<(), FileErrorCauseV1>;
    fn fs_append_file(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
        _bytes: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_metadata(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
    ) -> Result<FileMetadataV1, FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    /// The whole text of the link that `path` names, or an error. A final link
    /// is followed only when the path asks for a directory, as for metadata.
    fn fs_read_link(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
    ) -> Result<Vec<u8>, FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_open_directory(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
    ) -> Result<crate::ResourceHandleV1, FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    /// Hold the directory that `path` names, without opening it for reading. Under
    /// `entry` a final link is not a directory; otherwise it is put to the policy.
    fn fs_enter_directory(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
        _entry: bool,
    ) -> Result<(crate::FsHandle, crate::FsIdentity), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_create_directory(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
        _private: bool,
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_remove_file(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_remove_directory(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
        _recursive: bool,
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_rename(
        &mut self,
        _grant: &CapabilityGrantV1,
        _source: &[u8],
        _destination: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    /// Make a symbolic link that holds `text`. It never replaces an entry.
    fn fs_create_symbolic_link(
        &mut self,
        _grant: &CapabilityGrantV1,
        _text: &[u8],
        _path: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    /// Give the entry at `existing` the second name `path`. A link there gets
    /// the name itself. It never replaces an entry.
    fn fs_create_hard_link(
        &mut self,
        _grant: &CapabilityGrantV1,
        _existing: &[u8],
        _path: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    /// Under `entry` the times of the entry that `path` names are set, also if that
    /// is a link; otherwise a final link is put to the policy. The dispatcher hands
    /// over no time that is out of range.
    fn fs_set_times(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
        _accessed: crate::FileTimeV1,
        _modified: crate::FileTimeV1,
        _entry: bool,
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    /// Under `entry` the entry that `path` names gets the owner and the group, also
    /// if that is a link; otherwise a final link is put to the policy. The
    /// dispatcher hands over no number that is out of range.
    fn fs_change_owner(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
        _owner: crate::OwnerNumberV1,
        _group: crate::OwnerNumberV1,
        _entry: bool,
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    /// Under `entry` the mode of the entry that `path` names is changed, and a
    /// link there is `Unsupported`; otherwise a final link is put to the policy.
    fn fs_change_mode(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
        _mode: u16,
        _entry: bool,
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }

    fn fs_open_resource(
        &mut self,
        _grant: &CapabilityGrantV1,
        _path: &[u8],
        _mode: FsOpenModeV1,
    ) -> Result<crate::ResourceHandleV1, FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }

    fn fs_open_standard_stream(
        &mut self,
        _stream: ConsoleStreamV1,
    ) -> Result<crate::ResourceHandleV1, IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }

    fn fs_resource_metadata(
        &mut self,
        handle: &crate::ResourceHandleV1,
    ) -> Result<FileMetadataV1, IoErrorIdentityV1> {
        crate::resource_metadata_v1(handle)
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
    }

    fn process_spawn(&mut self, plan: crate::SpawnPlanV1) -> Result<crate::ChildProcessV1, IoErrorIdentityV1> {
        crate::process_spawn_v1(plan).map_err(|error| io_error_identity_v1(&error))
    }

    fn process_wait(&mut self, child: &mut crate::ChildProcessV1) -> Result<crate::ChildExitV1, IoErrorIdentityV1> {
        crate::process_wait_v1(child).map_err(|error| io_error_identity_v1(&error))
    }

    fn process_signal(&mut self, child: &crate::ChildProcessV1, signal: libc::c_int) -> Result<(), IoErrorIdentityV1> {
        child.send_signal(signal).map_err(|error| io_error_identity_v1(&error))
    }

    fn process_settle(&mut self, child: crate::ChildProcessV1, terminal_error: bool) -> Result<(), IoErrorIdentityV1> {
        child.settle(terminal_error).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_listen(&mut self, root: &crate::FsHandle, address: &crate::SocketAddressV1) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
        crate::net_v1::listen(root, address)
    }

    fn net_accept(&mut self, listener: &std::os::fd::OwnedFd) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
        crate::net_v1::accept(listener).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_accept_nonblocking(&mut self, listener: &std::os::fd::OwnedFd) -> Result<Option<std::os::fd::OwnedFd>, IoErrorIdentityV1> {
        crate::net_v1::accept_nonblocking(listener).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_connect(&mut self, root: &crate::FsHandle, address: &crate::SocketAddressV1) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
        crate::net_v1::connect(root, address)
    }

    fn net_receive(&mut self, stream: &std::os::fd::OwnedFd, bytes: &mut [u8]) -> Result<usize, IoErrorIdentityV1> {
        crate::net_v1::receive(stream, bytes).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_receive_nonblocking(&mut self, stream: &std::os::fd::OwnedFd, bytes: &mut [u8]) -> Result<Option<usize>, IoErrorIdentityV1> {
        crate::net_v1::receive_nonblocking(stream, bytes).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_send(&mut self, stream: &std::os::fd::OwnedFd, bytes: &[u8]) -> Result<usize, IoErrorIdentityV1> {
        crate::net_v1::send(stream, bytes).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_send_nonblocking(&mut self, stream: &std::os::fd::OwnedFd, bytes: &[u8]) -> Result<Option<usize>, IoErrorIdentityV1> {
        crate::net_v1::send_nonblocking(stream, bytes).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_shutdown(&mut self, stream: &std::os::fd::OwnedFd, how: u64) -> Result<(), IoErrorIdentityV1> {
        crate::net_v1::shutdown(stream, how).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_local_address(&mut self, stream: &std::os::fd::OwnedFd) -> Result<crate::SocketAddressV1, IoErrorIdentityV1> {
        crate::net_v1::local_address(stream).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_listen_reusable(&mut self, root: &crate::FsHandle, address: &crate::SocketAddressV1) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
        crate::net_v1::listen_reusable(root, address)
    }

    fn net_set_stream_option(&mut self, stream: &std::os::fd::OwnedFd, option: crate::net_v1::StreamOptionV1, enabled: bool) -> Result<(), IoErrorIdentityV1> {
        crate::net_v1::set_stream_option(stream, option, enabled).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_stream_option(&mut self, stream: &std::os::fd::OwnedFd, option: crate::net_v1::StreamOptionV1) -> Result<bool, IoErrorIdentityV1> {
        crate::net_v1::stream_option(stream, option).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_datagram_bind(&mut self, root: &crate::FsHandle, address: &crate::SocketAddressV1) -> Result<crate::net_v1::DatagramSocketV1, IoErrorIdentityV1> {
        crate::net_v1::datagram_bind(root, address)
    }

    fn net_datagram_send_to(&mut self, socket: &crate::net_v1::DatagramSocketV1, root: &crate::FsHandle, peer: &crate::SocketAddressV1, bytes: &[u8]) -> Result<(), IoErrorIdentityV1> {
        crate::net_v1::datagram_send_to(socket, root, peer, bytes)
    }

    fn net_datagram_send_to_nonblocking(&mut self, socket: &crate::net_v1::DatagramSocketV1, root: &crate::FsHandle, peer: &crate::SocketAddressV1, bytes: &[u8]) -> Result<Option<()>, IoErrorIdentityV1> {
        crate::net_v1::datagram_send_to_nonblocking(socket, root, peer, bytes)
    }

    fn net_datagram_receive_from(&mut self, socket: &crate::net_v1::DatagramSocketV1, bytes: &mut [u8]) -> Result<crate::net_v1::DatagramReceivedV1, IoErrorIdentityV1> {
        crate::net_v1::datagram_receive_from(socket, bytes).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_datagram_receive_from_nonblocking(&mut self, socket: &crate::net_v1::DatagramSocketV1, bytes: &mut [u8]) -> Result<Option<crate::net_v1::DatagramReceivedV1>, IoErrorIdentityV1> {
        crate::net_v1::datagram_receive_from_nonblocking(socket, bytes).map_err(|error| io_error_identity_v1(&error))
    }

    fn net_datagram_local_address(&mut self, socket: &crate::net_v1::DatagramSocketV1) -> Result<crate::SocketAddressV1, IoErrorIdentityV1> {
        crate::net_v1::datagram_local_address(socket).map_err(|error| io_error_identity_v1(&error))
    }

    fn resource_stream_read(&mut self, fd: &std::os::fd::OwnedFd, bytes: &mut [u8]) -> Result<usize, IoErrorIdentityV1> {
        crate::process_stream_read_v1(fd, bytes).map_err(|error| io_error_identity_v1(&error))
    }

    fn resource_stream_write(&mut self, fd: &std::os::fd::OwnedFd, bytes: &[u8]) -> Result<usize, IoErrorIdentityV1> {
        crate::process_stream_write_v1(fd, bytes).map_err(|error| io_error_identity_v1(&error))
    }

    fn fs_resource_read_at(
        &mut self,
        handle: &crate::ResourceHandleV1,
        offset: u64,
        bytes: &mut [u8],
    ) -> Result<usize, IoErrorIdentityV1> {
        crate::resource_read_at_v1(handle, offset, bytes)
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
    }

    fn fs_resource_write_at(
        &mut self,
        handle: &crate::ResourceHandleV1,
        offset: u64,
        bytes: &[u8],
    ) -> Result<usize, IoErrorIdentityV1> {
        crate::resource_write_at_v1(handle, offset, bytes)
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
    }

    fn fs_resource_read_next(
        &mut self,
        handle: &crate::ResourceHandleV1,
        bytes: &mut [u8],
    ) -> Result<usize, IoErrorIdentityV1> {
        crate::resource_read_next_v1(handle, bytes)
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
    }

    fn fs_resource_write_next(
        &mut self,
        handle: &crate::ResourceHandleV1,
        bytes: &[u8],
    ) -> Result<usize, IoErrorIdentityV1> {
        crate::resource_write_next_v1(handle, bytes)
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
    }

    fn fs_resource_set_length(
        &mut self,
        handle: &crate::ResourceHandleV1,
        length: u64,
    ) -> Result<(), IoErrorIdentityV1> {
        crate::resource_set_length_v1(handle, length)
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
    }

    fn fs_resource_sync(
        &mut self,
        handle: &crate::ResourceHandleV1,
        mode: FsSyncModeV1,
    ) -> Result<(), IoErrorIdentityV1> {
        crate::resource_sync_v1(handle, mode)
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
    }

    fn resource_map_anonymous(
        &mut self,
        _length: u64,
        _protection: MappingProtectionV1,
    ) -> Result<MappingRegionV1, SemanticErrorV1> {
        Err(SemanticErrorV1::Io(IoErrorIdentityV1::Unsupported))
    }

    fn resource_close(&mut self, handle: crate::ResourceHandleV1) -> Result<(), IoErrorIdentityV1> {
        crate::close_resource_v1(handle)
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
    }

    fn resource_unmap(&mut self, _region: MappingRegionV1) -> Result<(), IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostDispatchReplyV1 {
    pub capability_identity: Option<CapabilityTraceIdentity>,
    pub resource_token: Option<ResourceTokenV1>,
    pub resource_bindings: Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    pub outcome: CanonicalOutcomeV1,
    /// Settlements performed by this dispatch for identities other than its
    /// own result, in the order they happened. The trace appender emits these
    /// ahead of the dispatch event.
    pub prior_settlements: Vec<ResourceSettlementObservationV1>,
    /// Settlements of an input this dispatch consumes. The trace appender emits
    /// these after the dispatch event, so the consuming use is recorded while
    /// its input is still live and the input settles exactly once afterwards.
    pub consumed_settlements: Vec<ResourceSettlementObservationV1>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceInputsV1 {
    None,
    Target(ResourceTokenV1),
    ReadinessMember { set: ResourceTokenV1, member: ResourceTokenV1 },
    FileBuffer {
        file: ResourceTokenV1,
        buffer: ResourceTokenV1,
    },
    /// `BufferFreeze`/`spanBytes` consumer: the target buffer plus the exact
    /// buffer acquisition that minted the supplied span (PX8-SPAN-PROV). The
    /// dispatcher admits only when `span_origin == target` on the full opaque
    /// token, before any byte exposure.
    BufferSpanTarget {
        target: ResourceTokenV1,
        span_origin: ResourceTokenV1,
    },
    /// Mapping view consumer: the target mapping plus the exact acquisition
    /// whose span is being viewed. The dispatcher requires exact opaque-token
    /// equality before exposing or modifying any bytes.
    MappingSpanTarget {
        target: ResourceTokenV1,
        span_origin: ResourceTokenV1,
    },
    /// `FsWriteAt` consumer: the file, the target buffer, and the span's
    /// originating buffer acquisition (PX8-SPAN-PROV). The dispatcher admits
    /// only when `span_origin == target_buffer`, after host-width admission and
    /// before any backend write.
    FileBufferSpan {
        file: ResourceTokenV1,
        target_buffer: ResourceTokenV1,
        span_origin: ResourceTokenV1,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CapabilityRequirementV1 {
    None,
    Fixed(crate::FsCapabilityOperation, crate::Authority),
    FsOpen,
    Net,
    /// Spec 38 §1.13.3: the token and revocation lease, as for `Net`, then
    /// the Cap's resolver grant.
    Resolve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResourceAdmissionRequirementV1 {
    None,
    Target,
    FileBuffer,
    FileBufferSpan,
    ReadinessMember,
}

impl HostOpV1 {
    /// Whether the checked constructor carries an explicit `Cap a` at field 0.
    /// In V1 this holds exactly when the host demands a capability. The
    /// elaborator's cross-plane test checks this against the constructor types.
    pub const fn takes_capability_operand(self) -> bool {
        !matches!(self.capability_requirement(), CapabilityRequirementV1::None)
    }

    /// Exhaustive classification at the ABI-R3 inventory boundary. A new host
    /// operation cannot silently skip capability admission: it must acquire a
    /// classification here before this crate compiles.
    const fn capability_requirement(self) -> CapabilityRequirementV1 {
        match self {
            Self::FsReadFile => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::Read,
                crate::AUTH_READ_ONLY,
            ),
            Self::FsWriteFile => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::Write,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsAppendFile => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::Append,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsMetadata => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::Metadata,
                crate::AUTH_READ_ONLY,
            ),
            Self::FsReadLink => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::ReadLink,
                crate::AUTH_READ_ONLY,
            ),
            Self::FsOpenDirectory => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::Enumerate,
                crate::AUTH_READ_ONLY,
            ),
            Self::FsEnterDirectory => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::Metadata,
                crate::AUTH_READ_ONLY,
            ),
            Self::FsCreateDirectory => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::CreateDirectory,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsRemoveFile => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::RemoveFile,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsRemoveDirectory => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::RemoveDirectory,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsRename => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::RenameSource,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsCreateSymbolicLink => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::CreateSymbolicLink,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsCreateHardLink => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::CreateHardLink,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsSetTimes => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::SetTimes,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsChangeOwner => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::ChangeOwner,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsChangeMode => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::ChangeMode,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::FsOpen => CapabilityRequirementV1::FsOpen,
            Self::NetListen | Self::NetConnect | Self::NetDatagramBind
            | Self::NetListenReusable => CapabilityRequirementV1::Net,
            Self::ResolveName => CapabilityRequirementV1::Resolve,
            Self::ProcessPlanOpen | Self::ProcessChangeNiceness => CapabilityRequirementV1::Fixed(
                crate::FsCapabilityOperation::Spawn,
                crate::AUTH_FULL_ACCESS,
            ),
            Self::ConsoleRead
            | Self::ConsoleWrite
            | Self::ConsoleFlush
            | Self::ConsoleIsTerminal
            | Self::ClockWallNow
            | Self::ClockMonotonicNow
            | Self::ClockSleepUntil
            | Self::FsOpenStandardStream
            | Self::FsHandleMetadata
            | Self::FsReadDirectoryBatch
            | Self::FsReadAt
            | Self::FsWriteAt
            | Self::FsReadNext
            | Self::FsWriteNext
            | Self::FsSetLength
            | Self::FsSync
            | Self::ResourceRelease
            | Self::BufferAllocate
            | Self::BufferFreeze
            | Self::MappingAllocate
            | Self::MappingReadView
            | Self::MappingWriteView
            | Self::MappingAcquireFile
            | Self::ResourceStreamRead
            | Self::ResourceStreamWrite
            | Self::ProcessPlanPush
            | Self::ProcessSpawn
            | Self::ProcessTakePipe
            | Self::ProcessWait
            | Self::ProcessSignal
            | Self::NetAccept
            | Self::NetReceive
            | Self::NetSend
            | Self::NetShutdown
            | Self::NetLocalAddress
            | Self::NetDatagramSendTo
            | Self::NetDatagramReceiveFrom
            | Self::NetDatagramLocalAddress
            | Self::NetStreamOptionSet
            | Self::NetStreamOptionGet
            | Self::ReadinessOpen
            | Self::ReadinessRegister
            | Self::ReadinessDeregister
            | Self::ReadinessRearm
            | Self::EventCounterOpen
            | Self::EventCounterAdd
            | Self::EventCounterTake
            | Self::MonotonicTimerOpen
            | Self::MonotonicTimerArm
            | Self::MonotonicTimerDisarm
            | Self::MonotonicTimerTake
            | Self::SignalClaimTake
            | Self::BufferThaw
            | Self::SignalClaimOpen
            | Self::ReadinessWait
            | Self::NetAcceptNonblocking
            | Self::NetReceiveNonblocking
            | Self::NetSendNonblocking
            | Self::NetDatagramSendToNonblocking
            | Self::NetDatagramReceiveFromNonblocking
            | Self::SystemNames
            | Self::SystemProcessors
            | Self::SystemIdentity
            | Self::SystemUser
            | Self::SystemGroup
            | Self::SystemUserGroups
            | Self::SystemNiceness
            | Self::EntropyRandomBytes => CapabilityRequirementV1::None,
        }
    }

    /// Exhaustive resource-borrow classification at the ABI-R3 inventory
    /// boundary. Settlement is deliberately not a borrow: revocation must not
    /// prevent an owned resource from closing.
    const fn resource_admission_requirement(self) -> ResourceAdmissionRequirementV1 {
        match self {
            Self::FsHandleMetadata
            | Self::FsReadDirectoryBatch
            | Self::BufferFreeze
            | Self::MappingReadView
            | Self::MappingWriteView
            | Self::MappingAcquireFile
            | Self::ProcessPlanPush
            | Self::ProcessTakePipe
            | Self::ProcessWait
            | Self::ProcessSignal
            | Self::NetAccept | Self::NetAcceptNonblocking
            | Self::NetShutdown
            | Self::NetLocalAddress
            | Self::NetDatagramLocalAddress
            | Self::NetStreamOptionSet
            | Self::NetStreamOptionGet
            | Self::ReadinessDeregister
            | Self::ReadinessRearm
            | Self::EventCounterAdd
            | Self::EventCounterTake
            | Self::MonotonicTimerArm
            | Self::MonotonicTimerDisarm
            | Self::MonotonicTimerTake
            | Self::SignalClaimTake
            | Self::BufferThaw
            | Self::ReadinessWait => ResourceAdmissionRequirementV1::Target,
            Self::ReadinessRegister => ResourceAdmissionRequirementV1::ReadinessMember,
            Self::FsReadAt | Self::FsReadNext | Self::ResourceStreamRead | Self::NetReceive | Self::NetReceiveNonblocking
            | Self::NetDatagramReceiveFrom | Self::NetDatagramReceiveFromNonblocking => ResourceAdmissionRequirementV1::FileBuffer,
            Self::FsWriteAt | Self::FsWriteNext | Self::ResourceStreamWrite | Self::NetSend | Self::NetSendNonblocking
            | Self::NetDatagramSendTo | Self::NetDatagramSendToNonblocking => ResourceAdmissionRequirementV1::FileBufferSpan,
            Self::FsSetLength | Self::FsSync => ResourceAdmissionRequirementV1::Target,
            Self::ConsoleRead
            | Self::ConsoleWrite
            | Self::ConsoleFlush
            | Self::ConsoleIsTerminal
            | Self::ClockWallNow
            | Self::ClockMonotonicNow
            | Self::ClockSleepUntil
            | Self::EntropyRandomBytes
            | Self::FsReadFile
            | Self::FsWriteFile
            | Self::FsAppendFile
            | Self::FsMetadata
            | Self::FsOpenDirectory
            | Self::FsReadLink
            | Self::FsOpenStandardStream
            | Self::FsCreateDirectory
            | Self::FsRemoveFile
            | Self::FsRemoveDirectory
            | Self::FsRename
            | Self::FsCreateSymbolicLink
            | Self::FsCreateHardLink
            | Self::FsSetTimes
            | Self::FsChangeOwner
            | Self::FsEnterDirectory
            | Self::FsChangeMode
            | Self::FsOpen
            | Self::ProcessPlanOpen
            | Self::ProcessSpawn
            | Self::ProcessChangeNiceness
            | Self::NetListen
            | Self::NetConnect
            | Self::NetDatagramBind
            | Self::NetListenReusable
            | Self::ResolveName
            | Self::ReadinessOpen
            | Self::EventCounterOpen
            | Self::MonotonicTimerOpen
            | Self::SignalClaimOpen
            | Self::ResourceRelease
            | Self::BufferAllocate
            | Self::SystemNames
            | Self::SystemProcessors
            | Self::SystemIdentity
            | Self::SystemUser
            | Self::SystemGroup
            | Self::SystemUserGroups
            | Self::SystemNiceness
            | Self::MappingAllocate => ResourceAdmissionRequirementV1::None,
        }
    }
}

/// The executor entry: every path by which a Ken program can cause a host
/// operation to run arrives here. An operation not admitted by
/// [`HostOpV1::executor_admits`] is refused before validation or a backend leaf.
/// Native ABI admission separately requires `NativeTested`.
///
/// The refusal is `TerminalErrorV1::OperationUnavailable`, the same variant and
/// payload the other two refusal sites produce (`host_effect_wire_layout_v1`
/// and `require_native_operation_v1`). Two paths refusing with different values
/// would hold the uniform-refusal invariant only in the weak sense.
///
/// The operation switch itself lives in
/// [`dispatch_host_op_v1_for_promotion_evidence`], which is `pub(crate)` so the
/// in-crate differential-evidence tests can reach the implemented arms of
/// operations that are not yet promoted. Out-of-crate callers cannot, and do
/// not need to.
///
/// The gate is `dispatch_host_op_v1_admitted_by`, parameterised by its predicate
/// so the refusal can be witnessed when the production predicate admits every
/// operation.
pub fn dispatch_host_op_v1<B: HostEffectBackendV1>(
    backend: &mut B,
    capabilities: &CapabilityTableV1,
    revocation: &crate::RevocationDomain,
    resources: &mut ResourceTableV1,
    operation: HostOpV1,
    capability: Option<CapabilityTokenV1>,
    resource: ResourceInputsV1,
    request: &CanonicalRequestV1,
) -> Result<HostDispatchReplyV1, TerminalErrorV1> {
    dispatch_host_op_v1_admitted_by(
        HostOpV1::executor_admits,
        backend,
        capabilities,
        revocation,
        resources,
        operation,
        capability,
        resource,
        request,
    )
}

/// The executor entry's gate. Production passes exactly
/// [`HostOpV1::executor_admits`]; the parameter exists so the refusal's
/// position (before validation and before any backend leaf) stays observable
/// when that predicate admits every operation in the inventory.
fn dispatch_host_op_v1_admitted_by<B: HostEffectBackendV1>(
    admits: fn(HostOpV1) -> bool,
    backend: &mut B,
    capabilities: &CapabilityTableV1,
    revocation: &crate::RevocationDomain,
    resources: &mut ResourceTableV1,
    operation: HostOpV1,
    capability: Option<CapabilityTokenV1>,
    resource: ResourceInputsV1,
    request: &CanonicalRequestV1,
) -> Result<HostDispatchReplyV1, TerminalErrorV1> {
    if !admits(operation) {
        return Err(TerminalErrorV1::OperationUnavailable(operation));
    }
    dispatch_host_op_v1_for_promotion_evidence(
        backend,
        capabilities,
        revocation,
        resources,
        operation,
        capability,
        resource,
        request,
    )
}

/// The only V1 semantic operation switch. Validation, live-lineage admission,
/// and capability denial happen before a backend leaf is invoked.
///
/// **This entry is not gated on [`HostOpV1::availability`], and that is its
/// purpose.** An operation stays `RepresentedUnavailable` until its artifact
/// differential gates promote it, and the differential is produced by exercising
/// the implemented arm — so the evidence path must be able to reach an arm the
/// executor entry refuses. `pub(crate)` is what keeps that reachable to
/// `ken-host`'s own evidence tests and unreachable to everyone else (`E0603`).
///
/// Callers outside that purpose want [`dispatch_host_op_v1`].
pub(crate) fn dispatch_host_op_v1_for_promotion_evidence<B: HostEffectBackendV1>(
    backend: &mut B,
    capabilities: &CapabilityTableV1,
    revocation: &crate::RevocationDomain,
    resources: &mut ResourceTableV1,
    operation: HostOpV1,
    capability: Option<CapabilityTokenV1>,
    resource: ResourceInputsV1,
    request: &CanonicalRequestV1,
) -> Result<HostDispatchReplyV1, TerminalErrorV1> {
    // A time or a number that no host can be asked for is refused before any right
    // is checked.
    let out_of_range = match (operation, request) {
        (
            HostOpV1::FsSetTimes,
            CanonicalRequestV1::FsSetTimes {
                accessed, modified, ..
            },
        ) => [accessed, modified].contains(&&crate::FileTimeV1::OutOfRange),
        (
            HostOpV1::FsChangeOwner,
            CanonicalRequestV1::FsChangeOwner { owner, group, .. },
        ) => [owner, group].contains(&&crate::OwnerNumberV1::OutOfRange),
        _ => false,
    };
    if out_of_range {
        let cause = FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput);
        return Ok(path_denied(operation, request, cause));
    }
    let required_net = match (operation.capability_requirement(), request) {
        (CapabilityRequirementV1::Net, CanonicalRequestV1::NetListen { address } | CanonicalRequestV1::NetListenReusable { address } | CanonicalRequestV1::NetConnect { address } | CanonicalRequestV1::NetDatagramBind { address }) => Some(address),
        (CapabilityRequirementV1::Net, _) => return Err(TerminalErrorV1::MalformedHostAbiField),
        _ => None,
    };
    let required_resolve = operation.capability_requirement() == CapabilityRequirementV1::Resolve;
    let required = match operation.capability_requirement() {
        CapabilityRequirementV1::None
        | CapabilityRequirementV1::Net
        | CapabilityRequirementV1::Resolve => None,
        CapabilityRequirementV1::Fixed(operation, authority) => Some((operation, authority)),
        CapabilityRequirementV1::FsOpen => {
            let CanonicalRequestV1::FsOpen { mode, .. } = request else {
                return Err(TerminalErrorV1::MalformedHostAbiField);
            };
            Some((
                mode.capability_operation(),
                match mode {
                    FsOpenModeV1::Read | FsOpenModeV1::Metadata => crate::AUTH_READ_ONLY,
                    FsOpenModeV1::WriteCreate(_) | FsOpenModeV1::WriteExisting => crate::AUTH_FULL_ACCESS,
                },
            ))
        }
    };
    let found = capability.map(|token| find_grant(capabilities, resources, token));
    let (grant, _admission_lease) = match (required, found.as_ref()) {
        // Spec 38 §1.13.3 checks 1 and 2: the originating grant's revocation
        // first, then the Cap's resolver grant. Both fail closed.
        (None, Some(found)) if required_resolve => {
            let grant = match found {
                Ok(grant) => grant.as_ref(),
                Err(cause) => return Ok(error_denied(SemanticErrorV1::Io(io_of_cause(cause)))),
            };
            let Some(lease) = revocation.admit(grant.revocation_node) else {
                return Ok(error_denied(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked)));
            };
            if grant.capability.resolver().is_none() {
                return Ok(error_denied(SemanticErrorV1::Io(IoErrorIdentityV1::CapabilityDenied)));
            }
            (Some(grant), Some(lease))
        }
        (None, None) if required_resolve => {
            return Ok(error_denied(SemanticErrorV1::Io(IoErrorIdentityV1::CapabilityDenied)));
        }
        (None, None) if required_net.is_none() => (None, None),
        (None, None) => return Ok(error_denied(SemanticErrorV1::Io(IoErrorIdentityV1::CapabilityDenied))),
        (None, Some(found)) if required_net.is_some() => {
            let address = required_net.expect("net acquisition has an address");
            let grant = match found {
                Ok(grant) => grant.as_ref(),
                Err(cause) => return Ok(error_denied(SemanticErrorV1::Io(io_of_cause(cause)))),
            };
            let Some(lease) = revocation.admit(grant.revocation_node) else {
                return Ok(error_denied(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked)));
            };
            if !grant.capability.net_scope().admits(address) {
                return Ok(error_denied(SemanticErrorV1::Io(IoErrorIdentityV1::CapabilityDenied)));
            }
            (Some(grant), Some(lease))
        }
        (None, _) if required_net.is_some() => {
            return Ok(error_denied(SemanticErrorV1::Io(IoErrorIdentityV1::CapabilityDenied)));
        }
        (None, Some(_)) | (Some(_), None) => {
            let cause = FileErrorCauseV1::Capability(CapabilityDeniedV1::MalformedCapability);
            return Ok(grant_refused(operation, request, cause));
        }
        (Some((op, authority)), Some(found)) => match found {
            Ok(grant) => {
                let grant = grant.as_ref();
                let Some(lease) = revocation.admit(grant.revocation_node) else {
                    let cause = FileErrorCauseV1::Io(IoErrorIdentityV1::Revoked);
                    return Ok(grant_refused(operation, request, cause));
                };
                match crate::capability::check_fs_capability(&grant.capability, op, authority) {
                    Ok(_) => (Some(grant), Some(lease)),
                    Err(error) => {
                        let cause = FileErrorCauseV1::Capability(map_capability_denial(error));
                        return Ok(grant_refused(operation, request, cause));
                    }
                }
            }
            Err(cause) => return Ok(grant_refused(operation, request, cause.clone())),
        },
    };
    let resource_shape_matches = matches!(
        (operation, resource),
        (
            HostOpV1::FsHandleMetadata
                | HostOpV1::FsReadDirectoryBatch
                | HostOpV1::FsSetLength
                | HostOpV1::FsSync
                | HostOpV1::ResourceRelease
                | HostOpV1::BufferThaw,
            ResourceInputsV1::Target(_)
        ) | (
            HostOpV1::BufferFreeze,
            ResourceInputsV1::BufferSpanTarget { .. }
        ) | (
            HostOpV1::MappingReadView | HostOpV1::MappingWriteView,
            ResourceInputsV1::MappingSpanTarget { .. }
        ) | (HostOpV1::MappingAcquireFile, ResourceInputsV1::Target(_))
            | (HostOpV1::FsReadAt | HostOpV1::FsReadNext | HostOpV1::ResourceStreamRead | HostOpV1::NetReceive | HostOpV1::NetReceiveNonblocking | HostOpV1::NetDatagramReceiveFrom | HostOpV1::NetDatagramReceiveFromNonblocking, ResourceInputsV1::FileBuffer { .. })
            | (HostOpV1::FsWriteAt | HostOpV1::FsWriteNext | HostOpV1::ResourceStreamWrite | HostOpV1::NetSend | HostOpV1::NetSendNonblocking | HostOpV1::NetDatagramSendTo | HostOpV1::NetDatagramSendToNonblocking, ResourceInputsV1::FileBufferSpan { .. })
            | (HostOpV1::ProcessPlanPush | HostOpV1::ProcessSpawn | HostOpV1::ProcessTakePipe | HostOpV1::ProcessWait | HostOpV1::ProcessSignal | HostOpV1::NetAccept | HostOpV1::NetAcceptNonblocking | HostOpV1::NetShutdown | HostOpV1::NetLocalAddress | HostOpV1::NetDatagramLocalAddress | HostOpV1::NetStreamOptionSet | HostOpV1::NetStreamOptionGet, ResourceInputsV1::Target(_))
            | (HostOpV1::ReadinessRegister, ResourceInputsV1::ReadinessMember { .. })
            | (HostOpV1::ReadinessDeregister | HostOpV1::ReadinessRearm | HostOpV1::ReadinessWait
                | HostOpV1::EventCounterAdd | HostOpV1::EventCounterTake
                | HostOpV1::MonotonicTimerArm | HostOpV1::MonotonicTimerDisarm | HostOpV1::MonotonicTimerTake | HostOpV1::SignalClaimTake, ResourceInputsV1::Target(_))
            | (
                HostOpV1::BufferAllocate
                    | HostOpV1::MappingAllocate
                    | HostOpV1::ConsoleRead
                    | HostOpV1::ConsoleWrite
                    | HostOpV1::ConsoleFlush
                    | HostOpV1::ConsoleIsTerminal
                    | HostOpV1::ClockWallNow
                    | HostOpV1::ClockMonotonicNow
                    | HostOpV1::ClockSleepUntil
                    | HostOpV1::EntropyRandomBytes
                    | HostOpV1::FsReadFile
                    | HostOpV1::FsWriteFile
                    | HostOpV1::FsAppendFile
                    | HostOpV1::FsMetadata
                    | HostOpV1::FsOpenDirectory
                    | HostOpV1::FsReadLink
                    | HostOpV1::FsOpenStandardStream
                    | HostOpV1::FsCreateDirectory
                    | HostOpV1::FsRemoveFile
                    | HostOpV1::FsRemoveDirectory
                    | HostOpV1::FsRename
                    | HostOpV1::FsCreateSymbolicLink
                    | HostOpV1::FsCreateHardLink
                    | HostOpV1::FsSetTimes
                    | HostOpV1::FsChangeOwner
                    | HostOpV1::FsEnterDirectory
                    | HostOpV1::FsChangeMode
                    | HostOpV1::FsOpen
                    | HostOpV1::ProcessPlanOpen
                    | HostOpV1::ProcessChangeNiceness
                    | HostOpV1::NetListen
                    | HostOpV1::NetConnect
                    | HostOpV1::NetDatagramBind
                    | HostOpV1::NetListenReusable
                    | HostOpV1::ResolveName
                    | HostOpV1::ReadinessOpen | HostOpV1::EventCounterOpen | HostOpV1::MonotonicTimerOpen | HostOpV1::SignalClaimOpen
                    | HostOpV1::SystemNames | HostOpV1::SystemProcessors | HostOpV1::SystemIdentity
                    | HostOpV1::SystemUser | HostOpV1::SystemGroup | HostOpV1::SystemUserGroups
                    | HostOpV1::SystemNiceness,
                ResourceInputsV1::None
            )
    );
    if !resource_shape_matches {
        return Ok(resource_denied(
            operation,
            request,
            ResourceErrorV1::MalformedResource,
        ));
    }
    let request_shape_matches = matches!(
        (operation, request),
        (
            HostOpV1::ConsoleRead,
            CanonicalRequestV1::ConsoleRead { .. }
        ) | (
            HostOpV1::ConsoleWrite,
            CanonicalRequestV1::ConsoleWrite { .. }
        ) | (
            HostOpV1::ConsoleFlush,
            CanonicalRequestV1::ConsoleFlush { .. }
        ) | (
            HostOpV1::ConsoleIsTerminal,
            CanonicalRequestV1::ConsoleIsTerminal { .. }
        ) | (HostOpV1::ClockWallNow, CanonicalRequestV1::ClockWallNow)
            | (
                HostOpV1::ClockMonotonicNow,
                CanonicalRequestV1::ClockMonotonicNow
            )
            | (
                HostOpV1::ClockSleepUntil,
                CanonicalRequestV1::ClockSleepUntil { .. }
            )
            | (
                HostOpV1::EntropyRandomBytes,
                CanonicalRequestV1::EntropyRandomBytes { .. }
            )
            | (HostOpV1::FsReadFile, CanonicalRequestV1::FsReadFile { .. })
            | (
                HostOpV1::FsWriteFile,
                CanonicalRequestV1::FsWriteFile { .. }
            )
            | (
                HostOpV1::FsAppendFile,
                CanonicalRequestV1::FsAppendFile { .. }
            )
            | (HostOpV1::FsMetadata, CanonicalRequestV1::FsMetadata { .. })
            | (HostOpV1::FsReadLink, CanonicalRequestV1::FsReadLink { .. })
            | (
                HostOpV1::FsOpenStandardStream,
                CanonicalRequestV1::FsOpenStandardStream { .. }
            )
            | (
                HostOpV1::FsOpenDirectory,
                CanonicalRequestV1::FsOpenDirectory { .. }
            )
            | (
                HostOpV1::FsCreateDirectory,
                CanonicalRequestV1::FsCreateDirectory { .. }
            )
            | (
                HostOpV1::FsRemoveFile,
                CanonicalRequestV1::FsRemoveFile { .. }
            )
            | (
                HostOpV1::FsRemoveDirectory,
                CanonicalRequestV1::FsRemoveDirectory { .. }
            )
            | (HostOpV1::FsRename, CanonicalRequestV1::FsRename { .. })
            | (
                HostOpV1::FsCreateSymbolicLink,
                CanonicalRequestV1::FsCreateSymbolicLink { .. }
            )
            | (
                HostOpV1::FsCreateHardLink,
                CanonicalRequestV1::FsCreateHardLink { .. }
            )
            | (HostOpV1::FsSetTimes, CanonicalRequestV1::FsSetTimes { .. })
            | (HostOpV1::FsChangeOwner, CanonicalRequestV1::FsChangeOwner { .. })
            | (HostOpV1::FsEnterDirectory, CanonicalRequestV1::FsEnterDirectory { .. })
            | (
                HostOpV1::FsChangeMode,
                CanonicalRequestV1::FsChangeMode { .. }
            )
            | (HostOpV1::FsOpen, CanonicalRequestV1::FsOpen { .. })
            | (HostOpV1::FsReadDirectoryBatch, CanonicalRequestV1::FsReadDirectoryBatch)
            | (HostOpV1::ResourceStreamRead, CanonicalRequestV1::ResourceStreamRead { .. })
            | (HostOpV1::ResourceStreamWrite, CanonicalRequestV1::ResourceStreamWrite { .. })
            | (HostOpV1::ProcessPlanOpen, CanonicalRequestV1::ProcessPlanOpen { .. })
            | (HostOpV1::ProcessPlanPush, CanonicalRequestV1::ProcessPlanPush { .. })
            | (HostOpV1::ProcessSpawn, CanonicalRequestV1::ProcessSpawn)
            | (HostOpV1::ProcessTakePipe, CanonicalRequestV1::ProcessTakePipe { .. })
            | (HostOpV1::ProcessWait, CanonicalRequestV1::ProcessWait)
            | (HostOpV1::ProcessSignal, CanonicalRequestV1::ProcessSignal { .. })
            | (HostOpV1::ProcessChangeNiceness, CanonicalRequestV1::ProcessChangeNiceness { .. })
            | (HostOpV1::NetListen, CanonicalRequestV1::NetListen { .. })
            | (HostOpV1::NetAccept, CanonicalRequestV1::NetAccept)
            | (HostOpV1::NetAcceptNonblocking, CanonicalRequestV1::NetAcceptNonblocking)
            | (HostOpV1::NetConnect, CanonicalRequestV1::NetConnect { .. })
            | (HostOpV1::NetReceive, CanonicalRequestV1::NetReceive { .. })
            | (HostOpV1::NetReceiveNonblocking, CanonicalRequestV1::NetReceiveNonblocking { .. })
            | (HostOpV1::NetSend, CanonicalRequestV1::NetSend { .. })
            | (HostOpV1::NetSendNonblocking, CanonicalRequestV1::NetSendNonblocking { .. })
            | (HostOpV1::NetShutdown, CanonicalRequestV1::NetShutdown { .. })
            | (HostOpV1::NetLocalAddress, CanonicalRequestV1::NetLocalAddress)
            | (HostOpV1::NetDatagramBind, CanonicalRequestV1::NetDatagramBind { .. })
            | (HostOpV1::NetDatagramSendTo, CanonicalRequestV1::NetDatagramSendTo { .. })
            | (HostOpV1::NetDatagramSendToNonblocking, CanonicalRequestV1::NetDatagramSendToNonblocking { .. })
            | (HostOpV1::NetDatagramReceiveFrom, CanonicalRequestV1::NetDatagramReceiveFrom { .. })
            | (HostOpV1::NetDatagramReceiveFromNonblocking, CanonicalRequestV1::NetDatagramReceiveFromNonblocking { .. })
            | (HostOpV1::NetDatagramLocalAddress, CanonicalRequestV1::NetDatagramLocalAddress)
            | (HostOpV1::NetListenReusable, CanonicalRequestV1::NetListenReusable { .. })
            | (HostOpV1::NetStreamOptionSet, CanonicalRequestV1::NetStreamOptionSet { .. })
            | (HostOpV1::NetStreamOptionGet, CanonicalRequestV1::NetStreamOptionGet { .. })
            | (HostOpV1::ResolveName, CanonicalRequestV1::ResolveName { .. })
            | (HostOpV1::ReadinessOpen, CanonicalRequestV1::ReadinessOpen)
            | (HostOpV1::ReadinessRegister, CanonicalRequestV1::ReadinessRegister { .. })
            | (HostOpV1::ReadinessDeregister, CanonicalRequestV1::ReadinessDeregister { .. })
            | (HostOpV1::ReadinessRearm, CanonicalRequestV1::ReadinessRearm { .. })
            | (HostOpV1::EventCounterOpen, CanonicalRequestV1::EventCounterOpen)
            | (HostOpV1::EventCounterAdd, CanonicalRequestV1::EventCounterAdd { .. })
            | (HostOpV1::EventCounterTake, CanonicalRequestV1::EventCounterTake)
            | (HostOpV1::MonotonicTimerOpen, CanonicalRequestV1::MonotonicTimerOpen)
            | (HostOpV1::MonotonicTimerArm, CanonicalRequestV1::MonotonicTimerArm { .. })
            | (HostOpV1::MonotonicTimerDisarm, CanonicalRequestV1::MonotonicTimerDisarm)
            | (HostOpV1::MonotonicTimerTake, CanonicalRequestV1::MonotonicTimerTake)
            | (HostOpV1::SignalClaimOpen, CanonicalRequestV1::SignalClaimOpen { .. })
            | (HostOpV1::SignalClaimTake, CanonicalRequestV1::SignalClaimTake)
            | (HostOpV1::BufferThaw, CanonicalRequestV1::BufferThaw { .. })
            | (HostOpV1::SystemNames, CanonicalRequestV1::SystemNames)
            | (HostOpV1::SystemProcessors, CanonicalRequestV1::SystemProcessors)
            | (HostOpV1::SystemIdentity, CanonicalRequestV1::SystemIdentity)
            | (HostOpV1::SystemUser, CanonicalRequestV1::SystemUser { .. })
            | (HostOpV1::SystemGroup, CanonicalRequestV1::SystemGroup { .. })
            | (HostOpV1::SystemUserGroups, CanonicalRequestV1::SystemUserGroups { .. })
            | (HostOpV1::SystemNiceness, CanonicalRequestV1::SystemNiceness)
            | (HostOpV1::ReadinessWait, CanonicalRequestV1::ReadinessWait { .. })
            | (
                HostOpV1::FsHandleMetadata,
                CanonicalRequestV1::FsHandleMetadata
            )
            | (HostOpV1::FsReadAt, CanonicalRequestV1::FsReadAt { .. })
            | (HostOpV1::FsWriteAt, CanonicalRequestV1::FsWriteAt { .. })
            | (HostOpV1::FsReadNext, CanonicalRequestV1::FsReadNext { .. })
            | (
                HostOpV1::FsWriteNext,
                CanonicalRequestV1::FsWriteNext { .. }
            )
            | (
                HostOpV1::FsSetLength,
                CanonicalRequestV1::FsSetLength { .. }
            )
            | (HostOpV1::FsSync, CanonicalRequestV1::FsSync { .. })
            | (
                HostOpV1::BufferAllocate,
                CanonicalRequestV1::BufferAllocate { .. }
            )
            | (
                HostOpV1::BufferFreeze,
                CanonicalRequestV1::BufferFreeze { .. }
            )
            | (
                HostOpV1::MappingAllocate,
                CanonicalRequestV1::MappingAllocate { .. }
            )
            | (
                HostOpV1::MappingReadView,
                CanonicalRequestV1::MappingReadView { .. }
            )
            | (
                HostOpV1::MappingWriteView,
                CanonicalRequestV1::MappingWriteView { .. }
            )
            | (
                HostOpV1::MappingAcquireFile,
                CanonicalRequestV1::MappingAcquireFile { .. }
            )
            | (
                HostOpV1::ResourceRelease,
                CanonicalRequestV1::ResourceRelease
            )
    );
    if !request_shape_matches {
        return Err(TerminalErrorV1::MalformedHostAbiField);
    }
    if let (HostOpV1::ProcessSignal, CanonicalRequestV1::ProcessSignal { signal }) =
        (operation, request)
    {
        if !matches!(*signal, 1 | 2 | 3 | 9 | 10 | 12 | 15 | 18) {
            return Err(TerminalErrorV1::MalformedHostAbiField);
        }
    }
    let admission_tokens = match (operation.resource_admission_requirement(), resource) {
        (ResourceAdmissionRequirementV1::None, _) => Vec::new(),
        (ResourceAdmissionRequirementV1::Target, ResourceInputsV1::Target(target))
        | (
            ResourceAdmissionRequirementV1::Target,
            ResourceInputsV1::BufferSpanTarget { target, .. },
        )
        | (
            ResourceAdmissionRequirementV1::Target,
            ResourceInputsV1::MappingSpanTarget { target, .. },
        ) => vec![target],
        (
            ResourceAdmissionRequirementV1::FileBuffer,
            ResourceInputsV1::FileBuffer { file, buffer },
        ) => vec![file, buffer],
        (
            ResourceAdmissionRequirementV1::FileBufferSpan,
            ResourceInputsV1::FileBufferSpan {
                file,
                target_buffer,
                ..
            },
        ) => vec![file, target_buffer],
        (ResourceAdmissionRequirementV1::ReadinessMember, ResourceInputsV1::ReadinessMember { set, member }) => vec![set, member],
        _ => unreachable!("resource shape and admission classification disagree"),
    };
    let resource_admission = if admission_tokens.is_empty() {
        None
    } else {
        match resources.admit_resources(revocation, &admission_tokens) {
            Ok(lease) => Some(lease),
            Err(error) => return Ok(error_denied(error)),
        }
    };
    let mut minted_resource = None;
    let mut resource_bindings = Vec::new();
    let mut prior_settlements = Vec::new();
    let mut consumed_settlements = Vec::new();
    let outcome = match (operation, request) {
        (HostOpV1::ConsoleRead, CanonicalRequestV1::ConsoleRead { stream, limit }) => backend
            .console_read(*stream, (*limit).min(MAX_CONSOLE_READ_BYTES_V1))
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::ConsoleWrite, CanonicalRequestV1::ConsoleWrite { stream, bytes }) => backend
            .console_write(*stream, bytes)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::ConsoleFlush, CanonicalRequestV1::ConsoleFlush { stream }) => backend
            .console_flush(*stream)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::ConsoleIsTerminal, CanonicalRequestV1::ConsoleIsTerminal { stream }) => {
            Ok(CanonicalReplyV1::Bool(backend.console_is_terminal(*stream)))
        }
        (HostOpV1::ClockWallNow, CanonicalRequestV1::ClockWallNow) => {
            Ok(CanonicalReplyV1::Instant(backend.clock_wall_now()))
        }
        (HostOpV1::ClockMonotonicNow, CanonicalRequestV1::ClockMonotonicNow) => Ok(
            CanonicalReplyV1::MonotonicInstant(backend.clock_monotonic_now()),
        ),
        (HostOpV1::ClockSleepUntil, CanonicalRequestV1::ClockSleepUntil { deadline }) => {
            backend.clock_sleep_until(*deadline);
            Ok(CanonicalReplyV1::Unit)
        }
        (HostOpV1::EntropyRandomBytes, CanonicalRequestV1::EntropyRandomBytes { count }) => {
            if *count > MAX_ENTROPY_REQUEST_BYTES_V1 {
                Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput))
            } else {
                backend
                    .entropy_random_bytes(*count)
                    .map(CanonicalReplyV1::Bytes)
                    .map_err(SemanticErrorV1::Io)
            }
        }
        (HostOpV1::SystemNames, CanonicalRequestV1::SystemNames) => backend
            .system_names()
            .map(CanonicalReplyV1::SystemNames)
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::SystemProcessors, CanonicalRequestV1::SystemProcessors) => backend
            .system_processors()
            .map(CanonicalReplyV1::SystemProcessors)
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::SystemIdentity, CanonicalRequestV1::SystemIdentity) => backend
            .process_identity()
            .map(CanonicalReplyV1::ProcessIdentity)
            .map_err(SemanticErrorV1::Io),
        // What no account can have is no account, and no one is asked for it.
        (HostOpV1::SystemUser, CanonicalRequestV1::SystemUser { account }) => account
            .account()
            .map_or(Ok(None), |account| backend.user_account(&account))
            .map(CanonicalReplyV1::UserAccount)
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::SystemGroup, CanonicalRequestV1::SystemGroup { account }) => account
            .account()
            .map_or(Ok(None), |account| backend.group_account(&account))
            .map(CanonicalReplyV1::GroupAccount)
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::SystemUserGroups, CanonicalRequestV1::SystemUserGroups { name }) => {
            std::ffi::CString::new(name.as_slice())
                .map_or(Ok(None), |name| backend.user_groups(&name))
                .map(CanonicalReplyV1::UserGroups)
                .map_err(SemanticErrorV1::Io)
        }
        (HostOpV1::SystemNiceness, CanonicalRequestV1::SystemNiceness) => backend
            .niceness()
            .map(CanonicalReplyV1::Niceness)
            .map_err(SemanticErrorV1::Io),
        (
            HostOpV1::ProcessChangeNiceness,
            CanonicalRequestV1::ProcessChangeNiceness { change },
        ) => backend
            .change_niceness(*change)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::FsReadFile, CanonicalRequestV1::FsReadFile { path }) => backend
            .fs_read_file(grant.expect("validated FS capability"), path)
            .map(CanonicalReplyV1::Bytes)
            .map_err(|cause| file_error(operation, path, cause)),
        (
            HostOpV1::FsWriteFile,
            CanonicalRequestV1::FsWriteFile {
                path,
                create_policy,
                bytes,
            },
        ) => backend
            .fs_write_file(
                grant.expect("validated FS capability"),
                path,
                *create_policy,
                bytes,
            )
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, path, cause)),
        (HostOpV1::FsAppendFile, CanonicalRequestV1::FsAppendFile { path, bytes }) => backend
            .fs_append_file(grant.expect("validated FS capability"), path, bytes)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, path, cause)),
        (HostOpV1::FsMetadata, CanonicalRequestV1::FsMetadata { path }) => backend
            .fs_metadata(grant.expect("validated FS capability"), path)
            .map(CanonicalReplyV1::FileMetadata)
            .map_err(|cause| file_error(operation, path, cause)),
        (HostOpV1::FsReadLink, CanonicalRequestV1::FsReadLink { path }) => backend
            .fs_read_link(grant.expect("validated FS capability"), path)
            .map(CanonicalReplyV1::Bytes)
            .map_err(|cause| file_error(operation, path, cause)),
        (HostOpV1::FsOpenDirectory, CanonicalRequestV1::FsOpenDirectory { path }) => {
            let grant = grant.expect("validated FS capability");
            backend.fs_open_directory(grant, path).map(|handle| {
                let (token, identity) = resources.insert_owner(
                    ResourceOwnerV1::Directory { handle, ended: false },
                    ResourceKindV1::FsHandle,
                    crate::RightSet::ENUMERATE,
                    Some(grant.revocation_node),
                );
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::FsHandle,
                    identity,
                }
            }).map_err(|cause| file_error(operation, path, cause))
        }
        (HostOpV1::FsEnterDirectory, CanonicalRequestV1::FsEnterDirectory { path, entry }) => {
            let grant = grant.expect("validated FS capability");
            backend.fs_enter_directory(grant, path, *entry).map(|(root, held)| {
                let (token, identity) = resources.insert_directory_grant(grant, root, held);
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::FsHandle,
                    identity,
                }
            }).map_err(|cause| file_error(operation, path, cause))
        }
        (HostOpV1::FsReadDirectoryBatch, CanonicalRequestV1::FsReadDirectoryBatch) => {
            let ResourceInputsV1::Target(token) = resource else {
                unreachable!("resource shape validated")
            };
            match resources.resolve_directory_mut(token) {
                Ok((handle, ended, identity)) => {
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    if *ended {
                        Ok(CanonicalReplyV1::DirectoryEnd)
                    } else {
                        crate::read_directory_batch(handle).map(|batch| match batch {
                            crate::DirectoryBatch::Entries(entries) => {
                                CanonicalReplyV1::DirectoryEntries(entries)
                            }
                            crate::DirectoryBatch::End => {
                                *ended = true;
                                CanonicalReplyV1::DirectoryEnd
                            }
                        }).map_err(|error| SemanticErrorV1::Io(io_error_identity_v1(&error)))
                    }
                }
                Err(error) => Err(SemanticErrorV1::Resource(error)),
            }
        }
        (
            HostOpV1::FsCreateDirectory,
            CanonicalRequestV1::FsCreateDirectory { path, private },
        ) => backend
            .fs_create_directory(grant.expect("validated FS capability"), path, *private)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, path, cause)),
        (HostOpV1::FsRemoveFile, CanonicalRequestV1::FsRemoveFile { path }) => backend
            .fs_remove_file(grant.expect("validated FS capability"), path)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, path, cause)),
        (
            HostOpV1::FsRemoveDirectory,
            CanonicalRequestV1::FsRemoveDirectory { recursive, path },
        ) => backend
            .fs_remove_directory(grant.expect("validated FS capability"), path, *recursive)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, path, cause)),
        (
            HostOpV1::FsRename,
            CanonicalRequestV1::FsRename {
                source,
                destination,
            },
        ) => backend
            .fs_rename(grant.expect("validated FS capability"), source, destination)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, source, cause)),
        (
            HostOpV1::FsCreateSymbolicLink,
            CanonicalRequestV1::FsCreateSymbolicLink { text, path },
        ) => {
            // The kernel cannot be given such a text, so no walk begins for it.
            if text.contains(&0) {
                Err(FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput))
            } else {
                let grant = grant.expect("validated FS capability");
                backend.fs_create_symbolic_link(grant, text, path)
            }
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, path, cause))
        }
        (
            HostOpV1::FsCreateHardLink,
            CanonicalRequestV1::FsCreateHardLink { existing, path },
        ) => backend
            .fs_create_hard_link(grant.expect("validated FS capability"), existing, path)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, existing, cause)),
        (
            HostOpV1::FsSetTimes,
            CanonicalRequestV1::FsSetTimes {
                path,
                accessed,
                modified,
                entry,
            },
        ) => {
            let grant = grant.expect("validated FS capability");
            backend.fs_set_times(grant, path, *accessed, *modified, *entry)
        }
        .map(|()| CanonicalReplyV1::Unit)
        .map_err(|cause| file_error(operation, path, cause)),
        (
            HostOpV1::FsChangeOwner,
            CanonicalRequestV1::FsChangeOwner {
                path,
                owner,
                group,
                entry,
            },
        ) => {
            let grant = grant.expect("validated FS capability");
            backend.fs_change_owner(grant, path, *owner, *group, *entry)
        }
        .map(|()| CanonicalReplyV1::Unit)
        .map_err(|cause| file_error(operation, path, cause)),
        (HostOpV1::FsChangeMode, CanonicalRequestV1::FsChangeMode { path, mode, entry }) => backend
            .fs_change_mode(grant.expect("validated FS capability"), path, *mode, *entry)
            .map(|()| CanonicalReplyV1::Unit)
            .map_err(|cause| file_error(operation, path, cause)),
        (HostOpV1::FsOpen, CanonicalRequestV1::FsOpen { path, mode }) => backend
            .fs_open_resource(grant.expect("validated FS capability"), path, *mode)
            .map(|owner| {
                let grant = grant.expect("validated FS capability");
                let (token, identity) = resources.insert_fs_handle(
                    owner,
                    mode.handle_rights(grant.capability.scope().rights),
                    grant.revocation_node,
                );
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::FsHandle,
                    identity,
                }
            })
            .map_err(|cause| file_error(operation, path, cause)),
        (
            HostOpV1::FsOpenStandardStream,
            CanonicalRequestV1::FsOpenStandardStream { stream },
        ) => backend
            .fs_open_standard_stream(*stream)
            .map(|owner| {
                // The caller handed the stream over, so no grant stands behind it.
                let (token, identity) = resources.insert_owner(
                    ResourceOwnerV1::FsHandle(owner),
                    ResourceKindV1::FsHandle,
                    stream.handle_rights(),
                    None,
                );
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::FsHandle,
                    identity,
                }
            })
            .map_err(SemanticErrorV1::Io),
        (HostOpV1::FsHandleMetadata, CanonicalRequestV1::FsHandleMetadata) => {
            let ResourceInputsV1::Target(token) = resource else {
                unreachable!("resource shape validated")
            };
            match resources.resolve_fs_handle(token, crate::RightSet::METADATA) {
                Ok((handle, identity)) => {
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    backend
                        .fs_resource_metadata(handle)
                        .map(CanonicalReplyV1::FileMetadata)
                        .map_err(SemanticErrorV1::Io)
                }
                Err(error) => Err(SemanticErrorV1::Resource(error)),
            }
        }
        (HostOpV1::FsSetLength, CanonicalRequestV1::FsSetLength { length }) => {
            let ResourceInputsV1::Target(token) = resource else {
                unreachable!("resource shape validated")
            };
            match resources.resolve_fs_handle(
                token,
                crate::FsCapabilityOperation::SetLength.required_right(),
            ) {
                Ok((handle, identity)) => {
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    if *length > FILE_POSITION_MAX_V1 {
                        Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidOffset))
                    } else {
                        backend
                            .fs_resource_set_length(handle, *length)
                            .map(|()| CanonicalReplyV1::Unit)
                            .map_err(SemanticErrorV1::Io)
                    }
                }
                Err(error) => Err(SemanticErrorV1::Resource(error)),
            }
        }
        (HostOpV1::FsSync, CanonicalRequestV1::FsSync { mode }) => {
            let ResourceInputsV1::Target(token) = resource else {
                unreachable!("resource shape validated")
            };
            match resources
                .resolve_fs_handle(token, crate::FsCapabilityOperation::Sync.required_right())
            {
                Ok((handle, identity)) => {
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    backend
                        .fs_resource_sync(handle, *mode)
                        .map(|()| CanonicalReplyV1::Unit)
                        .map_err(SemanticErrorV1::Io)
                }
                Err(error) => Err(SemanticErrorV1::Resource(error)),
            }
        }
        (HostOpV1::BufferAllocate, CanonicalRequestV1::BufferAllocate { capacity }) => {
            match resources.insert_buffer(*capacity) {
                Ok((token, identity)) => {
                    minted_resource = Some(token);
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    Ok(CanonicalReplyV1::ResourceAcquired {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: ResourceKindV1::Buffer,
                        identity,
                    })
                }
                Err(error) => Err(SemanticErrorV1::Resource(error)),
            }
        }
        (HostOpV1::BufferThaw, CanonicalRequestV1::BufferThaw { start, bytes }) => {
            let ResourceInputsV1::Target(target) = resource else {
                unreachable!("resource shape validated")
            };
            resources
                .resolve_buffer(target)
                .and_then(|(buffer, identity)| {
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    let start = usize::try_from(*start).map_err(|_| ResourceErrorV1::InvalidBounds)?;
                    let end = start
                        .checked_add(bytes.len())
                        .filter(|end| !bytes.is_empty() && *end <= buffer.capacity())
                        .ok_or(ResourceErrorV1::InvalidBounds)?;
                    Ok(start..end)
                })
                .and_then(|range| {
                    // Resolution checked this slot's token and owner; there is
                    // no intervening table mutation before the exclusive borrow.
                    let slot = &mut resources.slots[target.slot as usize];
                    let ResourceSlotStateV1::Live {
                        owner: ResourceOwnerV1::Buffer(buffer), ..
                    } = &mut slot.state else {
                        return Err(ResourceErrorV1::MalformedResource);
                    };
                    let start = range.start;
                    buffer.bytes[range].copy_from_slice(bytes);
                    buffer.install_window(start, bytes.len());
                    Ok(CanonicalReplyV1::Unit)
                })
                .map_err(SemanticErrorV1::Resource)
        }
        (HostOpV1::BufferFreeze, CanonicalRequestV1::BufferFreeze { start, length }) => {
            let ResourceInputsV1::BufferSpanTarget {
                target,
                span_origin,
            } = resource
            else {
                unreachable!("resource shape validated")
            };
            match resources.resolve_buffer(target) {
                Ok((buffer, identity)) => {
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    if let Err(error) = checked_span_origin(target, span_origin) {
                        // PX8-SPAN-PROV: the span was minted by a different
                        // buffer acquisition. Reject before exposing any bytes.
                        // Acquisition mismatch shares `InvalidBounds` with
                        // numeric live-window invalidity (`38 §1.7.1`); their
                        // relative order is not publicly observable, so the
                        // check may precede the numeric coordinate check.
                        Err(SemanticErrorV1::Resource(error))
                    } else {
                        let start =
                            usize::try_from(*start).map_err(|_| ResourceErrorV1::InvalidBounds);
                        let length =
                            usize::try_from(*length).map_err(|_| ResourceErrorV1::InvalidBounds);
                        match start.and_then(|start| length.map(|length| (start, length))) {
                            Ok((start, length)) => buffer
                                .initialized_slice(start, length)
                                .map(|bytes| CanonicalReplyV1::Bytes(bytes.to_vec()))
                                .map_err(SemanticErrorV1::Resource),
                            Err(error) => Err(SemanticErrorV1::Resource(error)),
                        }
                    }
                }
                Err(error) => Err(SemanticErrorV1::Resource(error)),
            }
        }
        (HostOpV1::MappingAllocate, CanonicalRequestV1::MappingAllocate { length, protection }) => {
            let acquired = (|| {
                resources
                    .mapping_capacity_total(*length)
                    .map_err(SemanticErrorV1::Resource)?;
                let region = backend.resource_map_anonymous(*length, *protection)?;
                resources
                    .insert_mapping(region, None)
                    .map_err(SemanticErrorV1::Resource)
            })();
            match acquired {
                Ok((token, identity)) => {
                    minted_resource = Some(token);
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    Ok(CanonicalReplyV1::ResourceAcquired {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: ResourceKindV1::Mapping,
                        identity,
                    })
                }
                Err(error) => Err(error),
            }
        }
        (
            HostOpV1::MappingAcquireFile,
            CanonicalRequestV1::MappingAcquireFile { length, protection },
        ) => {
            let ResourceInputsV1::Target(source) = resource else {
                unreachable!("resource shape validated")
            };
            let acquired = (|| {
                let (handle, source_identity, _, provenance) = resources
                    .resolve_fs_handle_with_provenance(source, crate::RightSet::READ)
                    .map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, source_identity));
                resources
                    .mapping_capacity_total(*length)
                    .map_err(SemanticErrorV1::Resource)?;
                let length = usize::try_from(*length)
                    .map_err(|_| SemanticErrorV1::Resource(ResourceErrorV1::MappingLimit))?;
                let mut bytes = Vec::new();
                bytes
                    .try_reserve_exact(length)
                    .map_err(|_| SemanticErrorV1::Resource(ResourceErrorV1::AllocationFailed))?;
                bytes.resize(length, 0);
                let mut filled = 0usize;
                while filled < length {
                    let read = backend
                        .fs_resource_read_at(handle, filled as u64, &mut bytes[filled..])
                        .map_err(SemanticErrorV1::Io)?;
                    if read == 0 || read > length - filled {
                        return Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds));
                    }
                    filled += read;
                }
                let region = MappingRegionV1::try_new_file_backed(bytes, *protection)
                    .map_err(SemanticErrorV1::Resource)?;
                resources
                    .insert_mapping(region, provenance)
                    .map_err(SemanticErrorV1::Resource)
            })();
            match acquired {
                Ok((token, identity)) => {
                    minted_resource = Some(token);
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    Ok(CanonicalReplyV1::ResourceAcquired {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: ResourceKindV1::Mapping,
                        identity,
                    })
                }
                Err(error) => Err(error),
            }
        }
        (HostOpV1::MappingReadView, CanonicalRequestV1::MappingReadView { start, length }) => {
            let ResourceInputsV1::MappingSpanTarget {
                target,
                span_origin,
            } = resource
            else {
                unreachable!("resource shape validated")
            };
            match resources.read_mapping_view(revocation, target, span_origin, *start, *length) {
                Ok(bytes) => {
                    let identity = resources
                        .identity(target)
                        .expect("successful mapping view has a live identity");
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    Ok(CanonicalReplyV1::Bytes(bytes))
                }
                Err(error) => Err(error),
            }
        }
        (HostOpV1::MappingWriteView, CanonicalRequestV1::MappingWriteView { start, bytes }) => {
            let ResourceInputsV1::MappingSpanTarget {
                target,
                span_origin,
            } = resource
            else {
                unreachable!("resource shape validated")
            };
            match resources.write_mapping_view(revocation, target, span_origin, *start, bytes) {
                Ok(()) => {
                    let identity = resources
                        .identity(target)
                        .expect("successful mapping view has a live identity");
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    Ok(CanonicalReplyV1::Unit)
                }
                Err(error) => Err(error),
            }
        }
        (
            HostOpV1::FsReadAt,
            CanonicalRequestV1::FsReadAt {
                buffer_start,
                length,
                ..
            },
        )
        | (
            HostOpV1::FsReadNext,
            CanonicalRequestV1::FsReadNext {
                buffer_start,
                length,
            },
        ) => {
            let file_offset = match request {
                CanonicalRequestV1::FsReadAt { file_offset, .. } => Some(*file_offset),
                _ => None,
            };
            let ResourceInputsV1::FileBuffer { file, buffer } = resource else {
                unreachable!("resource shape validated")
            };
            resources.with_fs_and_buffer_mut(
                file,
                crate::RightSet::READ,
                buffer,
                |handle, file_identity, region, buffer_identity| {
                    resource_bindings.extend([
                        (ResourceBindingRole::File, file_identity),
                        (ResourceBindingRole::Buffer, buffer_identity),
                    ]);
                    let (start, effective) =
                        checked_buffer_range(region.capacity(), *buffer_start, *length)
                            .map_err(SemanticErrorV1::Resource)?;
                    if let Some(offset) = file_offset {
                        offset
                            .checked_add(effective as u64)
                            .filter(|end| *end <= FILE_POSITION_MAX_V1)
                            .ok_or(ResourceErrorV1::InvalidOffset)
                            .map_err(SemanticErrorV1::Resource)?;
                    }
                    region.clear_window();
                    let bytes = &mut region.bytes[start..start + effective];
                    let read = match file_offset {
                        Some(offset) => backend.fs_resource_read_at(handle, offset, bytes),
                        None => backend.fs_resource_read_next(handle, bytes),
                    }
                    .map_err(|error| {
                        region.clear_window();
                        SemanticErrorV1::Io(error)
                    })?;
                    if read > effective {
                        region.clear_window();
                        return Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds));
                    }
                    if read == 0 {
                        Ok(CanonicalReplyV1::ReadProgress(ReadProgressV1::ReadEof))
                    } else {
                        region.install_window(start, read);
                        Ok(CanonicalReplyV1::ReadProgress(ReadProgressV1::ReadSome {
                            span: BufferSpanV1 {
                                start: start as u64,
                                length: read as u64,
                            },
                            transferred: TransferCountV1::new(read as u64, effective as u64)
                                .expect("positive bounded backend read"),
                        }))
                    }
                },
            )
        }
        (
            HostOpV1::FsWriteAt,
            CanonicalRequestV1::FsWriteAt {
                buffer_start,
                length,
                ..
            },
        )
        | (
            HostOpV1::FsWriteNext,
            CanonicalRequestV1::FsWriteNext {
                buffer_start,
                length,
            },
        ) => {
            let file_offset = match request {
                CanonicalRequestV1::FsWriteAt { file_offset, .. } => Some(*file_offset),
                _ => None,
            };
            let ResourceInputsV1::FileBufferSpan {
                file,
                target_buffer,
                span_origin,
            } = resource
            else {
                unreachable!("resource shape validated")
            };
            resources.with_fs_and_buffer_mut(
                file,
                crate::RightSet::WRITE,
                target_buffer,
                |handle, file_identity, region, buffer_identity| {
                    resource_bindings.extend([
                        (ResourceBindingRole::File, file_identity),
                        (ResourceBindingRole::Buffer, buffer_identity),
                    ]);
                    let (start, effective) =
                        checked_buffer_range(region.capacity(), *buffer_start, *length)
                            .map_err(SemanticErrorV1::Resource)?;
                    if let Some(offset) = file_offset {
                        offset
                            .checked_add(effective as u64)
                            .filter(|end| *end <= FILE_POSITION_MAX_V1)
                            .ok_or(ResourceErrorV1::InvalidOffset)
                            .map_err(SemanticErrorV1::Resource)?;
                    }
                    if let Err(error) = checked_span_origin(target_buffer, span_origin) {
                        // PX8-SPAN-PROV: foreign-acquisition span. Reject after
                        // existing host-width admission (`InvalidOffset`) and
                        // before exposing bytes or issuing any backend write, so
                        // a mismatch records zero backend calls (`38 §1.7.1`).
                        return Err(SemanticErrorV1::Resource(error));
                    }
                    let bytes = region
                        .initialized_slice(start, effective)
                        .map_err(SemanticErrorV1::Resource)?;
                    let written = match file_offset {
                        Some(offset) => backend.fs_resource_write_at(handle, offset, bytes),
                        None => backend.fs_resource_write_next(handle, bytes),
                    }
                    .map_err(SemanticErrorV1::Io)?;
                    if written == 0 {
                        return Err(SemanticErrorV1::Resource(ResourceErrorV1::NoProgress));
                    }
                    if written > effective {
                        return Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds));
                    }
                    Ok(CanonicalReplyV1::WriteProgress(WriteProgressV1::Wrote(
                        TransferCountV1::new(written as u64, effective as u64)
                            .expect("positive bounded backend write"),
                    )))
                },
            )
        }
        (HostOpV1::NetListen, CanonicalRequestV1::NetListen { address })
        | (HostOpV1::NetListenReusable, CanonicalRequestV1::NetListenReusable { address })
        | (HostOpV1::NetConnect, CanonicalRequestV1::NetConnect { address }) => {
            let grant = grant.expect("validated Net grant");
            let root = &grant.capability.scope().root;
            let acquired = match operation {
                HostOpV1::NetListen => backend.net_listen(root, address),
                // A reusable listener is IP only: a Unix address refuses
                // after Net grant admission and before any syscall or root
                // resolution (spec 38 §1.13.2).
                HostOpV1::NetListenReusable => match address {
                    crate::SocketAddressV1::Unix { .. } => Err(IoErrorIdentityV1::InvalidInput),
                    _ => backend.net_listen_reusable(root, address),
                },
                _ => backend.net_connect(root, address),
            };
            acquired.map(|fd| {
                let kind = if operation == HostOpV1::NetConnect {
                    ResourceKindV1::SocketStream
                } else {
                    ResourceKindV1::SocketListener
                };
                let requested_address = match (kind, address) {
                    (ResourceKindV1::SocketListener, crate::SocketAddressV1::Unix { .. }) =>
                        Some(address.clone()),
                    _ => None,
                };
                let (token, identity) = resources.insert_socket(
                    fd, kind, grant.revocation_node, requested_address,
                    crate::net_v1::SocketFamilyV1::of(address),
                );
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: kind,
                    identity,
                }
            }).map_err(SemanticErrorV1::Io)
        }
        (HostOpV1::NetAccept, CanonicalRequestV1::NetAccept)
        | (HostOpV1::NetAcceptNonblocking, CanonicalRequestV1::NetAcceptNonblocking) => {
            let ResourceInputsV1::Target(listener) = resource else { unreachable!("validated resource shape") };
            let accepted = (|| {
                let (owner, identity, provenance) = resources.typed_owner(listener, ResourceKindV1::SocketListener)
                    .map_err(SemanticErrorV1::Resource)?;
                let provenance = provenance.ok_or(SemanticErrorV1::Resource(ResourceErrorV1::MalformedResource))?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                let ResourceOwnerV1::SocketListener { fd, address, family } = owner else { unreachable!("validated socket kind") };
                let accepted = if operation == HostOpV1::NetAcceptNonblocking {
                    backend.net_accept_nonblocking(fd)
                } else {
                    backend.net_accept(fd).map(Some)
                }.map_err(SemanticErrorV1::Io)?;
                Ok(accepted.map(|fd| (fd, provenance, address.clone(), *family)))
            })();
            accepted.map(|accepted| {
                let Some((fd, provenance, address, family)) = accepted else {
                    return CanonicalReplyV1::WouldBlock;
                };
                let (token, identity) = resources.insert_socket(
                    fd, ResourceKindV1::SocketStream, provenance, address, family,
                );
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::File, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::SocketStream,
                    identity,
                }
            })
        }
        (HostOpV1::NetShutdown, CanonicalRequestV1::NetShutdown { how }) => {
            let ResourceInputsV1::Target(token) = resource else { unreachable!("validated resource shape") };
            (|| {
                if *how > 2 { return Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput)); }
                let (owner, identity, _) = resources.typed_owner(token, ResourceKindV1::SocketStream)
                    .map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                let ResourceOwnerV1::SocketStream { fd, .. } = owner else { unreachable!("validated socket kind") };
                backend.net_shutdown(fd, *how).map(|()| CanonicalReplyV1::Unit).map_err(SemanticErrorV1::Io)
            })()
        }
        (HostOpV1::NetStreamOptionSet, CanonicalRequestV1::NetStreamOptionSet { option, .. })
        | (HostOpV1::NetStreamOptionGet, CanonicalRequestV1::NetStreamOptionGet { option }) => {
            let ResourceInputsV1::Target(token) = resource else { unreachable!("validated resource shape") };
            let set_to = match request {
                CanonicalRequestV1::NetStreamOptionSet { enabled, .. } => Some(*enabled),
                _ => None,
            };
            (|| {
                // Spec 38 §1.13.2: a code above 1 refuses before any syscall,
                // as NetShutdown treats `how > 2`.
                let Some(option) = crate::net_v1::StreamOptionV1::from_code(*option) else {
                    return Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput));
                };
                let (owner, identity, _) = resources.typed_owner(token, ResourceKindV1::SocketStream)
                    .map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                let ResourceOwnerV1::SocketStream { fd, family, .. } = owner else { unreachable!("validated socket kind") };
                // The fit check: both families are IP stream options. It reads
                // the recorded family only, never the descriptor.
                if *family != crate::net_v1::SocketFamilyV1::Ip {
                    return Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput));
                }
                match set_to {
                    Some(enabled) => backend
                        .net_set_stream_option(fd, option, enabled)
                        .map(|()| CanonicalReplyV1::Unit),
                    None => backend.net_stream_option(fd, option).map(CanonicalReplyV1::Bool),
                }
                .map_err(SemanticErrorV1::Io)
            })()
        }
        // Spec 38 §1.13.3 checks 3 to 6, computed from the grant's table.
        // There is no backend leaf: resolution makes no syscall and
        // creates no socket.
        (HostOpV1::ResolveName, CanonicalRequestV1::ResolveName { name, port }) => {
            let grant = grant.expect("validated resolver grant");
            let table = grant.capability.resolver().expect("validated resolver grant");
            crate::resolve_name_v1(table, name, *port)
                .map(CanonicalReplyV1::SocketAddresses)
                .map_err(SemanticErrorV1::Io)
        }
        (HostOpV1::NetLocalAddress, CanonicalRequestV1::NetLocalAddress) => {
            let ResourceInputsV1::Target(token) = resource else { unreachable!("validated resource shape") };
            (|| {
                let (owner, identity, _) = resources.typed_owner(token, ResourceKindV1::SocketListener)
                    .or_else(|error| match error {
                        ResourceErrorV1::ResourceKindMismatch { .. } => resources.typed_owner(token, ResourceKindV1::SocketStream),
                        other => Err(other),
                    })
                    .map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                let address = match owner {
                    ResourceOwnerV1::SocketListener { address: Some(address), .. }
                    | ResourceOwnerV1::SocketStream { address: Some(address), .. } => address.clone(),
                    ResourceOwnerV1::SocketListener { fd, address: None, .. }
                    | ResourceOwnerV1::SocketStream { fd, address: None, .. } =>
                        backend.net_local_address(fd).map_err(SemanticErrorV1::Io)?,
                    _ => unreachable!("validated socket kind"),
                };
                address.validate().map_err(|_| SemanticErrorV1::Resource(ResourceErrorV1::MalformedResource))?;
                Ok(CanonicalReplyV1::SocketAddress(address))
            })()
        }
        (HostOpV1::NetDatagramBind, CanonicalRequestV1::NetDatagramBind { address }) => {
            let grant = grant.expect("validated Net grant");
            let root = &grant.capability.scope().root;
            backend.net_datagram_bind(root, address).map(|socket| {
                let (token, identity) = resources.insert_datagram(
                    socket, grant.capability.net_scope(), root.clone(), grant.revocation_node,
                );
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::SocketDatagram,
                    identity,
                }
            }).map_err(SemanticErrorV1::Io)
        }
        (HostOpV1::NetDatagramSendTo, CanonicalRequestV1::NetDatagramSendTo { buffer_start, length, peer })
        | (HostOpV1::NetDatagramSendToNonblocking, CanonicalRequestV1::NetDatagramSendToNonblocking { buffer_start, length, peer }) => {
            let ResourceInputsV1::FileBufferSpan { file: socket, target_buffer, span_origin } = resource else { unreachable!("validated resource shape") };
            resources.with_datagram_and_buffer_mut(socket, target_buffer, |socket, scope, root, socket_id, region, buffer_id| {
                resource_bindings.extend([(ResourceBindingRole::File, socket_id), (ResourceBindingRole::Buffer, buffer_id)]);
                // The peer is admitted against the socket's retained grant,
                // then its family and the payload bound, all before any
                // syscall (spec 38 §1.13.1).
                if !scope.admits(peer) {
                    return Err(SemanticErrorV1::Io(IoErrorIdentityV1::CapabilityDenied));
                }
                if !crate::net_v1::same_family(peer, socket.bound_address()) {
                    return Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput));
                }
                let (start, effective) = checked_buffer_range(region.capacity(), *buffer_start, *length).map_err(SemanticErrorV1::Resource)?;
                checked_span_origin(target_buffer, span_origin).map_err(SemanticErrorV1::Resource)?;
                if effective > crate::net_v1::DATAGRAM_PAYLOAD_MAX_V1 {
                    return Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput));
                }
                let bytes = region.initialized_slice(start, effective).map_err(SemanticErrorV1::Resource)?;
                let sent = if operation == HostOpV1::NetDatagramSendToNonblocking {
                    backend.net_datagram_send_to_nonblocking(socket, root, peer, bytes)
                } else {
                    backend.net_datagram_send_to(socket, root, peer, bytes).map(Some)
                }.map_err(SemanticErrorV1::Io)?;
                Ok(sent.map_or(CanonicalReplyV1::WouldBlock, |()| CanonicalReplyV1::Unit))
            })
        }
        (HostOpV1::NetDatagramReceiveFrom, CanonicalRequestV1::NetDatagramReceiveFrom { buffer_start, length })
        | (HostOpV1::NetDatagramReceiveFromNonblocking, CanonicalRequestV1::NetDatagramReceiveFromNonblocking { buffer_start, length }) => {
            let ResourceInputsV1::FileBuffer { file: socket, buffer } = resource else { unreachable!("validated resource shape") };
            resources.with_datagram_and_buffer_mut(socket, buffer, |socket, _, _, socket_id, region, buffer_id| {
                resource_bindings.extend([(ResourceBindingRole::File, socket_id), (ResourceBindingRole::Buffer, buffer_id)]);
                let (start, effective) = checked_buffer_range(region.capacity(), *buffer_start, *length).map_err(SemanticErrorV1::Resource)?;
                let nonblocking = operation == HostOpV1::NetDatagramReceiveFromNonblocking;
                if nonblocking && effective == 0 {
                    return Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds));
                }
                region.clear_window();
                let bytes = &mut region.bytes[start..start + effective];
                let received = if nonblocking {
                    backend.net_datagram_receive_from_nonblocking(socket, bytes)
                } else {
                    backend.net_datagram_receive_from(socket, bytes).map(Some)
                }.map_err(SemanticErrorV1::Io)?;
                let Some(received) = received else { return Ok(CanonicalReplyV1::WouldBlock); };
                let crate::net_v1::DatagramReceivedV1 { delivered, datagram_length, sender } = received;
                if delivered > effective || delivered > datagram_length
                    || (datagram_length > 0 && delivered == 0)
                {
                    return Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds));
                }
                if datagram_length == 0 {
                    return Ok(CanonicalReplyV1::DatagramReceipt(DatagramReceiptV1::Empty { sender }));
                }
                region.install_window(start, delivered);
                Ok(CanonicalReplyV1::DatagramReceipt(DatagramReceiptV1::Received {
                    span: BufferSpanV1 { start: start as u64, length: delivered as u64 },
                    transferred: TransferCountV1::new(delivered as u64, effective as u64)
                        .expect("positive bounded datagram receive"),
                    truncated: datagram_length > effective,
                    sender,
                }))
            })
        }
        (HostOpV1::NetDatagramLocalAddress, CanonicalRequestV1::NetDatagramLocalAddress) => {
            let ResourceInputsV1::Target(token) = resource else { unreachable!("validated resource shape") };
            (|| {
                let (owner, identity, _) = resources.typed_owner(token, ResourceKindV1::SocketDatagram)
                    .map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                let ResourceOwnerV1::SocketDatagram { socket, .. } = owner else { unreachable!("validated socket kind") };
                let address = backend.net_datagram_local_address(socket).map_err(SemanticErrorV1::Io)?;
                address.validate().map_err(|_| SemanticErrorV1::Resource(ResourceErrorV1::MalformedResource))?;
                Ok(CanonicalReplyV1::SocketAddress(address))
            })()
        }
        (HostOpV1::ProcessPlanOpen, CanonicalRequestV1::ProcessPlanOpen { program }) => {
            crate::SpawnPlanV1::new(program.clone())
                .map_err(|error| SemanticErrorV1::Io(io_error_identity_v1(&error)))
                .map(|plan| {
                    let (token, identity) = resources.insert_plan(
                        plan, grant.expect("validated Process capability").revocation_node,
                    );
                    minted_resource = Some(token);
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    CanonicalReplyV1::ResourceAcquired {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: ResourceKindV1::SpawnPlan, identity,
                    }
                })
        }
        (HostOpV1::ProcessPlanPush, CanonicalRequestV1::ProcessPlanPush { field, first, second, scalar }) => {
            let ResourceInputsV1::Target(plan) = resource else { unreachable!("validated resource shape") };
            let pushed = (|| {
                let (owner, identity, _) = resources.typed_owner_mut(plan, ResourceKindV1::SpawnPlan)
                    .map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                let ResourceOwnerV1::SpawnPlan(plan) = owner else { unreachable!("validated plan kind") };
                let invalid = || SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput);
                match *field {
                    0 if second.is_empty() && *scalar == 0 => plan.push_argument(first.clone()).map_err(|error| SemanticErrorV1::Io(io_error_identity_v1(&error))),
                    1 if *scalar == 0 => plan.push_environment(first.clone(), second.clone()).map_err(|error| SemanticErrorV1::Io(io_error_identity_v1(&error))),
                    2 if first.is_empty() && second.is_empty() && *scalar < 0x500 => {
                        let fd = (*scalar & 0xff) as u8;
                        let target = match *scalar >> 8 {
                            0 => crate::ChildStdioV1::Pipe,
                            1 => crate::ChildStdioV1::Null,
                            2..=4 => crate::ChildStdioV1::Inherit((*scalar >> 8) as u8 - 2),
                            _ => return Err(invalid()),
                        };
                        plan.set_stdio(fd, target).map_err(|error| SemanticErrorV1::Io(io_error_identity_v1(&error)))
                    }
                    _ => Err(invalid()),
                }
            })();
            pushed.map(|()| CanonicalReplyV1::Unit)
        }
        (HostOpV1::ProcessSpawn, CanonicalRequestV1::ProcessSpawn) => {
            let ResourceInputsV1::Target(token) = resource else { unreachable!("validated resource shape") };
            (|| {
                let (_, identity, provenance) = resources.typed_owner(token, ResourceKindV1::SpawnPlan)
                    .map_err(SemanticErrorV1::Resource)?;
                let provenance = provenance.ok_or(ResourceErrorV1::MalformedResource).map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                // A spawn attempt retires the live plan even when admission or
                // the backend refuses to create the child. The spawn consumes
                // the plan, so its settlement follows the spawn event.
                let (plan, _, provenance) = resources.take_plan(token).map_err(SemanticErrorV1::Resource)?;
                consumed_settlements.push(ResourceSettlementObservationV1 {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::SpawnPlan,
                    identity,
                    outcome: ResourceSettlementOutcomeV1::Released,
                });
                let _lease = revocation.admit(provenance).ok_or(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))?;
                let child = backend.process_spawn(plan).map_err(SemanticErrorV1::Io)?;
                let (child_token, child_identity) = resources.insert_child(child, provenance);
                minted_resource = Some(child_token);
                resource_bindings.push((ResourceBindingRole::File, child_identity));
                Ok(CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::ChildProcess, identity: child_identity,
                })
            })()
        }
        (HostOpV1::ProcessTakePipe, CanonicalRequestV1::ProcessTakePipe { fd }) => {
            let ResourceInputsV1::Target(child) = resource else { unreachable!("validated resource shape") };
            (|| {
                let fd = u8::try_from(*fd).map_err(|_| SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput))?;
                let (token, identity, child_identity) = resources.take_child_pipe(child, fd)?;
                minted_resource = Some(token);
                resource_bindings.extend([
                    (ResourceBindingRole::Target, child_identity),
                    (ResourceBindingRole::Buffer, identity),
                ]);
                Ok(CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: if fd == 0 { ResourceKindV1::PipeWrite } else { ResourceKindV1::PipeRead },
                    identity,
                })
            })()
        }
        (HostOpV1::ProcessWait, CanonicalRequestV1::ProcessWait) => {
            let ResourceInputsV1::Target(child) = resource else { unreachable!("validated resource shape") };
            (|| {
                let (owner, identity, _) = resources.typed_owner_mut(child, ResourceKindV1::ChildProcess)
                    .map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                let ResourceOwnerV1::Child(child) = owner else { unreachable!("validated child kind") };
                backend.process_wait(&mut child.process).map(CanonicalReplyV1::ChildExit).map_err(SemanticErrorV1::Io)
            })()
        }
        (HostOpV1::ProcessSignal, CanonicalRequestV1::ProcessSignal { signal }) => {
            // Request-shape validation checked the closed signal inventory
            // before Target admission acquired its resource lease.
            let signo = *signal as libc::c_int;
            let ResourceInputsV1::Target(child) = resource else { unreachable!("validated resource shape") };
            (|| {
                let (owner, identity, _) = resources.typed_owner(child, ResourceKindV1::ChildProcess)
                    .map_err(SemanticErrorV1::Resource)?;
                resource_bindings.push((ResourceBindingRole::Target, identity));
                let ResourceOwnerV1::Child(child) = owner else { unreachable!("validated child kind") };
                backend.process_signal(&child.process, signo)
                    .map(|()| CanonicalReplyV1::Unit).map_err(SemanticErrorV1::Io)
            })()
        }
        (HostOpV1::ResourceStreamRead, CanonicalRequestV1::ResourceStreamRead { buffer_start, length })
        | (HostOpV1::NetReceive, CanonicalRequestV1::NetReceive { buffer_start, length })
        | (HostOpV1::NetReceiveNonblocking, CanonicalRequestV1::NetReceiveNonblocking { buffer_start, length }) => {
            let ResourceInputsV1::FileBuffer { file: stream, buffer } = resource else { unreachable!("validated resource shape") };
            let kind = if matches!(operation, HostOpV1::NetReceive | HostOpV1::NetReceiveNonblocking) { ResourceKindV1::SocketStream } else { ResourceKindV1::PipeRead };
            resources.with_pipe_and_buffer_mut(stream, kind, buffer, |fd, stream_id, region, buffer_id| {
                resource_bindings.extend([(ResourceBindingRole::File, stream_id), (ResourceBindingRole::Buffer, buffer_id)]);
                let (start, effective) = checked_buffer_range(region.capacity(), *buffer_start, *length).map_err(SemanticErrorV1::Resource)?;
                region.clear_window();
                let count = match operation {
                    HostOpV1::NetReceive => backend.net_receive(fd, &mut region.bytes[start..start + effective]).map(Some),
                    HostOpV1::NetReceiveNonblocking => backend.net_receive_nonblocking(fd, &mut region.bytes[start..start + effective]),
                    _ => backend.resource_stream_read(fd, &mut region.bytes[start..start + effective]).map(Some),
                }.map_err(SemanticErrorV1::Io)?;
                let Some(count) = count else { return Ok(CanonicalReplyV1::WouldBlock); };
                if count > effective { return Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds)); }
                if count == 0 { Ok(CanonicalReplyV1::ReadProgress(ReadProgressV1::ReadEof)) }
                else {
                    region.install_window(start, count);
                    Ok(CanonicalReplyV1::ReadProgress(ReadProgressV1::ReadSome {
                        span: BufferSpanV1 { start: start as u64, length: count as u64 },
                        transferred: TransferCountV1::new(count as u64, effective as u64).expect("positive bounded stream read"),
                    }))
                }
            })
        }
        (HostOpV1::ResourceStreamWrite, CanonicalRequestV1::ResourceStreamWrite { buffer_start, length })
        | (HostOpV1::NetSend, CanonicalRequestV1::NetSend { buffer_start, length })
        | (HostOpV1::NetSendNonblocking, CanonicalRequestV1::NetSendNonblocking { buffer_start, length }) => {
            let ResourceInputsV1::FileBufferSpan { file: stream, target_buffer, span_origin } = resource else { unreachable!("validated resource shape") };
            let kind = if matches!(operation, HostOpV1::NetSend | HostOpV1::NetSendNonblocking) { ResourceKindV1::SocketStream } else { ResourceKindV1::PipeWrite };
            resources.with_pipe_and_buffer_mut(stream, kind, target_buffer, |fd, stream_id, region, buffer_id| {
                resource_bindings.extend([(ResourceBindingRole::File, stream_id), (ResourceBindingRole::Buffer, buffer_id)]);
                let (start, effective) = checked_buffer_range(region.capacity(), *buffer_start, *length).map_err(SemanticErrorV1::Resource)?;
                checked_span_origin(target_buffer, span_origin).map_err(SemanticErrorV1::Resource)?;
                let bytes = region.initialized_slice(start, effective).map_err(SemanticErrorV1::Resource)?;
                let count = match operation {
                    HostOpV1::NetSend => backend.net_send(fd, bytes).map(Some),
                    HostOpV1::NetSendNonblocking => backend.net_send_nonblocking(fd, bytes),
                    _ => backend.resource_stream_write(fd, bytes).map(Some),
                }.map_err(SemanticErrorV1::Io)?;
                let Some(count) = count else { return Ok(CanonicalReplyV1::WouldBlock); };
                if count == 0 { return Err(SemanticErrorV1::Resource(ResourceErrorV1::NoProgress)); }
                if count > effective { return Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds)); }
                Ok(CanonicalReplyV1::WriteProgress(WriteProgressV1::Wrote(
                    TransferCountV1::new(count as u64, effective as u64).expect("positive bounded stream write"),
                )))
            })
        }
        (HostOpV1::ResourceRelease, CanonicalRequestV1::ResourceRelease) => {
            let ResourceInputsV1::Target(token) = resource else {
                unreachable!("resource shape validated")
            };
            let pipe_error = if resources.typed_owner(token, ResourceKindV1::ChildProcess).is_ok() {
                match resources.settle_child_pipes(token, backend) {
                    Ok(settled) => { prior_settlements.extend(settled); None }
                    Err(error) => Some(error),
                }
            } else {
                None
            };
            match resources.begin_release(token) {
                Ok(pending) => {
                    resource_bindings.push((ResourceBindingRole::Target, pending.identity));
                    let settlement = ResourceTableV1::finish_release_with(pending, backend);
                    if let Some(error) = pipe_error {
                        Err(SemanticErrorV1::Resource(error))
                    } else {
                        settlement.map(CanonicalReplyV1::ResourceSettlement).map_err(SemanticErrorV1::Resource)
                    }
                }
                Err(error) => Err(SemanticErrorV1::Resource(error)),
            }
        }
        (HostOpV1::ReadinessOpen, CanonicalRequestV1::ReadinessOpen) => {
            resources.readiness_open(backend).map(|(token, identity)| {
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::ReadinessSet,
                    identity,
                }
            })
        }
        (HostOpV1::ReadinessRegister, CanonicalRequestV1::ReadinessRegister { kind, interest, mode, tag }) => {
            let ResourceInputsV1::ReadinessMember { set, member } = resource else { unreachable!("validated resource shape") };
            resources.readiness_register(backend, set, readiness::ReadinessRegistrationInput {
                member, kind: *kind, interest: *interest, mode: *mode, tag: *tag,
            }, &mut resource_bindings).map(|()| CanonicalReplyV1::Unit)
        }
        (HostOpV1::ReadinessDeregister, CanonicalRequestV1::ReadinessDeregister { tag }) => {
            let ResourceInputsV1::Target(set) = resource else { unreachable!("validated resource shape") };
            resources.readiness_deregister(backend, set, *tag, &mut resource_bindings).map(|()| CanonicalReplyV1::Unit)
        }
        (HostOpV1::ReadinessRearm, CanonicalRequestV1::ReadinessRearm { tag }) => {
            let ResourceInputsV1::Target(set) = resource else { unreachable!("validated resource shape") };
            resources.readiness_rearm(backend, revocation, set, *tag, &mut resource_bindings).map(|()| CanonicalReplyV1::Unit)
        }
        (HostOpV1::ReadinessWait, CanonicalRequestV1::ReadinessWait { deadline }) => {
            let ResourceInputsV1::Target(set) = resource else { unreachable!("validated resource shape") };
            resources.readiness_wait(backend, revocation, set, *deadline, &mut resource_bindings).map(CanonicalReplyV1::Readiness)
        }
        (HostOpV1::EventCounterOpen, CanonicalRequestV1::EventCounterOpen) => {
            backend.event_counter_open().map_err(SemanticErrorV1::Io).map(|fd| {
                let (token, identity) = resources.insert_owner(
                    ResourceOwnerV1::EventCounter(fd), ResourceKindV1::EventCounter,
                    crate::RightSet::NONE, None,
                );
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::EventCounter,
                    identity,
                }
            })
        }
        (HostOpV1::EventCounterAdd, request @ CanonicalRequestV1::EventCounterAdd { .. })
        | (HostOpV1::EventCounterTake, request @ CanonicalRequestV1::EventCounterTake) => {
            let ResourceInputsV1::Target(counter) = resource else { unreachable!("validated resource shape") };
            resources.event_counter_fd(counter, &mut resource_bindings).and_then(|fd| match request {
                CanonicalRequestV1::EventCounterAdd { amount } => {
                    if *amount == 0 || *amount == u64::MAX {
                        return Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput));
                    }
                    backend.event_counter_add(fd, *amount).map(|result| {
                        result.map_or(CanonicalReplyV1::WouldBlock, |()| CanonicalReplyV1::Unit)
                    })
                }
                CanonicalRequestV1::EventCounterTake => backend.event_counter_take(fd).map(|result| {
                    result.map_or(CanonicalReplyV1::WouldBlock, CanonicalReplyV1::EventCount)
                }),
                _ => unreachable!("validated event counter request"),
            })
        }
        (HostOpV1::MonotonicTimerOpen, CanonicalRequestV1::MonotonicTimerOpen) => {
            backend.monotonic_timer_open().map_err(SemanticErrorV1::Io).map(|fd| {
                let (token, identity) = resources.insert_owner(
                    ResourceOwnerV1::MonotonicTimer(fd), ResourceKindV1::MonotonicTimer,
                    crate::RightSet::NONE, None,
                );
                minted_resource = Some(token);
                resource_bindings.push((ResourceBindingRole::Target, identity));
                CanonicalReplyV1::ResourceAcquired {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::MonotonicTimer,
                    identity,
                }
            })
        }
        (HostOpV1::MonotonicTimerArm, request @ CanonicalRequestV1::MonotonicTimerArm { .. })
        | (HostOpV1::MonotonicTimerDisarm, request @ CanonicalRequestV1::MonotonicTimerDisarm)
        | (HostOpV1::MonotonicTimerTake, request @ CanonicalRequestV1::MonotonicTimerTake) => {
            let ResourceInputsV1::Target(timer) = resource else { unreachable!("validated resource shape") };
            resources.monotonic_timer_fd(timer, &mut resource_bindings).and_then(|fd| match request {
                CanonicalRequestV1::MonotonicTimerArm { first, period } => {
                    let (Some(first), None | Some(Some(1..))) = (*first, *period) else {
                        return Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput));
                    };
                    backend.monotonic_timer_arm(fd, first, period.flatten())
                        .map(|()| CanonicalReplyV1::Unit).map_err(SemanticErrorV1::Io)
                }
                CanonicalRequestV1::MonotonicTimerDisarm => backend.monotonic_timer_disarm(fd)
                    .map(|()| CanonicalReplyV1::Unit).map_err(SemanticErrorV1::Io),
                CanonicalRequestV1::MonotonicTimerTake => backend.monotonic_timer_take(fd).map(|result| {
                    result.map_or(CanonicalReplyV1::WouldBlock, CanonicalReplyV1::EventCount)
                }),
                _ => unreachable!("validated monotonic timer request"),
            })
        }
        (HostOpV1::SignalClaimOpen, CanonicalRequestV1::SignalClaimOpen { signals }) => {
            signal::open(*signals, |mask| backend.signal_claim_create_fd(mask))
                .map_err(SemanticErrorV1::Io)
                .map(|owner| {
                    let (token, identity) = resources.insert_owner(
                        ResourceOwnerV1::SignalClaim(owner), ResourceKindV1::SignalClaim,
                        crate::RightSet::NONE, None,
                    );
                    minted_resource = Some(token);
                    resource_bindings.push((ResourceBindingRole::Target, identity));
                    CanonicalReplyV1::ResourceAcquired {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: ResourceKindV1::SignalClaim,
                        identity,
                    }
                })
        }
        (HostOpV1::SignalClaimTake, CanonicalRequestV1::SignalClaimTake) => {
            let ResourceInputsV1::Target(claim) = resource else { unreachable!("validated resource shape") };
            resources.signal_claim_owner(claim, &mut resource_bindings)
                .and_then(signal::take)
                .map(|s| s.map_or(CanonicalReplyV1::WouldBlock, CanonicalReplyV1::SignalReceived))
        }
        _ => unreachable!("operation/request shape validated before resource admission"),
    };
    if let Some(lease) = resource_admission {
        assert!(
            resources.finish_admission(lease).is_empty(),
            "synchronous dispatch cannot overlap a release request with its resource borrow"
        );
    }
    Ok(HostDispatchReplyV1 {
        capability_identity: grant.map(|grant| grant.identity.clone()),
        resource_token: minted_resource,
        resource_bindings,
        outcome: match outcome {
            Ok(reply) => CanonicalOutcomeV1::Success(reply),
            Err(error) => CanonicalOutcomeV1::Error(error),
        },
        prior_settlements,
        consumed_settlements,
    })
}

/// The largest file position or length the reference host can represent.
/// Linux `off_t`/`loff_t` is signed 64-bit. The bound applies to a
/// `setLength` length, a `readAt` or `writeAt` offset, and that offset plus
/// the effective transfer length (spec 38 §1.7.1).
pub const FILE_POSITION_MAX_V1: u64 = i64::MAX as u64;

fn checked_buffer_range(
    capacity: usize,
    start: u64,
    length: u64,
) -> Result<(usize, usize), ResourceErrorV1> {
    let start = usize::try_from(start).map_err(|_| ResourceErrorV1::InvalidBounds)?;
    if start > capacity {
        return Err(ResourceErrorV1::InvalidBounds);
    }
    let requested = usize::try_from(length).unwrap_or(usize::MAX);
    let effective = requested.min(capacity - start);
    if effective == 0 {
        return Err(ResourceErrorV1::InvalidBounds);
    }
    Ok((start, effective))
}

fn map_capability_denial(error: crate::CapabilityDenied) -> CapabilityDeniedV1 {
    match error {
        crate::CapabilityDenied::RightNotHeld { op, held_rights } => {
            CapabilityDeniedV1::RightNotHeld {
                operation: match op {
                    crate::FsCapabilityOperation::Read => FsCapabilityOperationV1::Read,
                    crate::FsCapabilityOperation::Write => FsCapabilityOperationV1::Write,
                    crate::FsCapabilityOperation::Append => FsCapabilityOperationV1::Append,
                    crate::FsCapabilityOperation::Metadata => FsCapabilityOperationV1::Metadata,
                    crate::FsCapabilityOperation::Enumerate => FsCapabilityOperationV1::Enumerate,
                    crate::FsCapabilityOperation::CreateDirectory => {
                        FsCapabilityOperationV1::CreateDirectory
                    }
                    crate::FsCapabilityOperation::RemoveFile => FsCapabilityOperationV1::RemoveFile,
                    crate::FsCapabilityOperation::RemoveDirectory => {
                        FsCapabilityOperationV1::RemoveDirectory
                    }
                    crate::FsCapabilityOperation::RenameSource => {
                        FsCapabilityOperationV1::RenameSource
                    }
                    crate::FsCapabilityOperation::RenameDestination => {
                        FsCapabilityOperationV1::RenameDestination
                    }
                    crate::FsCapabilityOperation::ChangeMode => FsCapabilityOperationV1::ChangeMode,
                    crate::FsCapabilityOperation::SetLength => FsCapabilityOperationV1::SetLength,
                    crate::FsCapabilityOperation::Sync => FsCapabilityOperationV1::Sync,
                    crate::FsCapabilityOperation::Spawn => FsCapabilityOperationV1::Spawn,
                    crate::FsCapabilityOperation::WriteExisting => {
                        FsCapabilityOperationV1::WriteExisting
                    }
                    crate::FsCapabilityOperation::ReadLink => FsCapabilityOperationV1::ReadLink,
                    crate::FsCapabilityOperation::CreateSymbolicLink => {
                        FsCapabilityOperationV1::CreateSymbolicLink
                    }
                    crate::FsCapabilityOperation::CreateHardLink => {
                        FsCapabilityOperationV1::CreateHardLink
                    }
                    crate::FsCapabilityOperation::SetTimes => FsCapabilityOperationV1::SetTimes,
                    crate::FsCapabilityOperation::ChangeOwner => {
                        FsCapabilityOperationV1::ChangeOwner
                    }
                },
                held_rights,
            }
        }
        crate::CapabilityDenied::ScopeEscape => CapabilityDeniedV1::ScopeEscape,
        crate::CapabilityDenied::SymlinkDenied => CapabilityDeniedV1::SymlinkDenied,
        crate::CapabilityDenied::AuthorityInsufficient => CapabilityDeniedV1::AuthorityInsufficient,
        crate::CapabilityDenied::MalformedCapability => CapabilityDeniedV1::MalformedCapability,
    }
}

fn file_error(operation: HostOpV1, path: &[u8], cause: FileErrorCauseV1) -> SemanticErrorV1 {
    SemanticErrorV1::File(FileErrorIdentityV1 {
        operation,
        relative_path: path.to_vec(),
        cause,
    })
}

fn request_path(request: &CanonicalRequestV1) -> Vec<u8> {
    match request {
        CanonicalRequestV1::FsReadFile { path }
        | CanonicalRequestV1::FsWriteFile { path, .. }
        | CanonicalRequestV1::FsAppendFile { path, .. }
        | CanonicalRequestV1::FsMetadata { path }
        | CanonicalRequestV1::FsReadLink { path }
        | CanonicalRequestV1::FsOpenDirectory { path }
        | CanonicalRequestV1::FsEnterDirectory { path, .. }
        | CanonicalRequestV1::FsCreateDirectory { path, .. }
        | CanonicalRequestV1::FsRemoveFile { path }
        | CanonicalRequestV1::FsRemoveDirectory { path, .. } => path.clone(),
        CanonicalRequestV1::FsRename { source, .. } => source.clone(),
        CanonicalRequestV1::FsCreateSymbolicLink { path, .. } => path.clone(),
        CanonicalRequestV1::FsCreateHardLink { existing, .. } => existing.clone(),
        CanonicalRequestV1::FsSetTimes { path, .. }
        | CanonicalRequestV1::FsChangeOwner { path, .. }
        | CanonicalRequestV1::FsChangeMode { path, .. }
        | CanonicalRequestV1::FsOpen { path, .. } => path.clone(),
        _ => Vec::new(),
    }
}

fn path_denied(
    operation: HostOpV1,
    request: &CanonicalRequestV1,
    cause: FileErrorCauseV1,
) -> HostDispatchReplyV1 {
    HostDispatchReplyV1 {
        capability_identity: None,
        resource_token: None,
        resource_bindings: Vec::new(),
        outcome: CanonicalOutcomeV1::Error(file_error(operation, &request_path(request), cause)),
        prior_settlements: Vec::new(),
        consumed_settlements: Vec::new(),
    }
}

/// The grant behind a token: that of a program's own capability, or a copy of
/// that of a directory that the resource table holds open.
fn find_grant<'a>(
    capabilities: &'a CapabilityTableV1,
    resources: &ResourceTableV1,
    token: CapabilityTokenV1,
) -> Result<std::borrow::Cow<'a, CapabilityGrantV1>, FileErrorCauseV1> {
    use std::borrow::Cow;
    match token.directory() {
        Some(directory) => resources.directory_grant(directory).cloned().map(Cow::Owned),
        None => capabilities
            .resolve(token)
            .map(Cow::Borrowed)
            .map_err(FileErrorCauseV1::Capability),
    }
}

/// A refusal as an operation without a path answers it.
fn io_of_cause(cause: &FileErrorCauseV1) -> IoErrorIdentityV1 {
    match cause {
        FileErrorCauseV1::Io(error) => error.clone(),
        FileErrorCauseV1::Capability(_) => IoErrorIdentityV1::CapabilityDenied,
    }
}

/// The answer to a request that its grant does not allow. A process operation has
/// no path, so it answers with the error alone; a file operation names both.
fn grant_refused(
    operation: HostOpV1,
    request: &CanonicalRequestV1,
    cause: FileErrorCauseV1,
) -> HostDispatchReplyV1 {
    match (operation, cause) {
        (HostOpV1::ProcessPlanOpen | HostOpV1::ProcessChangeNiceness, cause) => {
            error_denied(SemanticErrorV1::Io(io_of_cause(&cause)))
        }
        (_, cause) => path_denied(operation, request, cause),
    }
}

fn error_denied(error: SemanticErrorV1) -> HostDispatchReplyV1 {
    HostDispatchReplyV1 {
        capability_identity: None,
        resource_token: None,
        resource_bindings: Vec::new(),
        outcome: CanonicalOutcomeV1::Error(error),
        prior_settlements: Vec::new(),
        consumed_settlements: Vec::new(),
    }
}

fn resource_denied(
    _operation: HostOpV1,
    _request: &CanonicalRequestV1,
    error: ResourceErrorV1,
) -> HostDispatchReplyV1 {
    error_denied(SemanticErrorV1::Resource(error))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConsoleStreamV1 {
    Stdin,
    Stdout,
    Stderr,
}

impl ConsoleStreamV1 {
    /// What a program may do with this stream while it holds it as a file. The
    /// rights are fixed: no capability of the program adds to them, and no
    /// handle to a standard stream writes, resizes or lists.
    pub const fn handle_rights(self) -> crate::RightSet {
        match self {
            Self::Stdin => crate::RightSet::READ.union(crate::RightSet::METADATA),
            Self::Stdout | Self::Stderr => crate::RightSet::METADATA,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CreatePolicyV1 {
    CreateNew,
    CreateOrTruncate,
    CreateOrKeep,
    /// `CreateNew`, and the file is made with the mode 0600.
    CreateNewPrivate,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CapabilityTraceIdentity(pub String);

pub const PROGRAM_CAPS_FS_TRACE_IDENTITY_V1: &str = "FS";

pub fn program_caps_fs_trace_identity_v1() -> CapabilityTraceIdentity {
    CapabilityTraceIdentity(PROGRAM_CAPS_FS_TRACE_IDENTITY_V1.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanonicalRequestV1 {
    ConsoleRead {
        stream: ConsoleStreamV1,
        limit: u64,
    },
    ConsoleWrite {
        stream: ConsoleStreamV1,
        bytes: Vec<u8>,
    },
    ConsoleFlush {
        stream: ConsoleStreamV1,
    },
    ConsoleIsTerminal {
        stream: ConsoleStreamV1,
    },
    ClockWallNow,
    ClockMonotonicNow,
    ClockSleepUntil {
        deadline: u64,
    },
    EntropyRandomBytes {
        count: u64,
    },
    FsReadFile {
        path: Vec<u8>,
    },
    FsWriteFile {
        path: Vec<u8>,
        create_policy: CreatePolicyV1,
        bytes: Vec<u8>,
    },
    FsAppendFile {
        path: Vec<u8>,
        bytes: Vec<u8>,
    },
    FsMetadata {
        path: Vec<u8>,
    },
    FsReadLink {
        path: Vec<u8>,
    },
    FsOpenStandardStream {
        stream: ConsoleStreamV1,
    },
    FsOpenDirectory {
        path: Vec<u8>,
    },
    FsReadDirectoryBatch,
    FsEnterDirectory {
        path: Vec<u8>,
        entry: bool,
    },
    FsCreateDirectory {
        path: Vec<u8>,
        private: bool,
    },
    FsRemoveFile {
        path: Vec<u8>,
    },
    FsRemoveDirectory {
        recursive: bool,
        path: Vec<u8>,
    },
    FsRename {
        source: Vec<u8>,
        destination: Vec<u8>,
    },
    FsCreateSymbolicLink {
        text: Vec<u8>,
        path: Vec<u8>,
    },
    FsCreateHardLink {
        existing: Vec<u8>,
        path: Vec<u8>,
    },
    FsSetTimes {
        path: Vec<u8>,
        accessed: crate::FileTimeV1,
        modified: crate::FileTimeV1,
        entry: bool,
    },
    FsChangeOwner {
        path: Vec<u8>,
        owner: crate::OwnerNumberV1,
        group: crate::OwnerNumberV1,
        entry: bool,
    },
    FsChangeMode {
        path: Vec<u8>,
        mode: u16,
        entry: bool,
    },
    FsOpen {
        path: Vec<u8>,
        mode: FsOpenModeV1,
    },
    FsHandleMetadata,
    FsReadAt {
        file_offset: u64,
        buffer_start: u64,
        length: u64,
    },
    FsWriteAt {
        file_offset: u64,
        buffer_start: u64,
        length: u64,
    },
    /// At the file's own position (spec 38 §1.7.1).
    FsReadNext {
        buffer_start: u64,
        length: u64,
    },
    FsWriteNext {
        buffer_start: u64,
        length: u64,
    },
    FsSetLength {
        length: u64,
    },
    FsSync {
        mode: FsSyncModeV1,
    },
    BufferAllocate {
        capacity: u64,
    },
    BufferFreeze {
        start: u64,
        length: u64,
    },
    MappingAllocate {
        length: u64,
        protection: MappingProtectionV1,
    },
    MappingReadView {
        start: u64,
        length: u64,
    },
    MappingWriteView {
        start: u64,
        bytes: Vec<u8>,
    },
    MappingAcquireFile {
        length: u64,
        protection: MappingProtectionV1,
    },
    ResourceStreamRead { buffer_start: u64, length: u64 },
    ResourceStreamWrite { buffer_start: u64, length: u64 },
    ProcessPlanOpen { program: Vec<u8> },
    ProcessPlanPush { field: u64, first: Vec<u8>, second: Vec<u8>, scalar: u64 },
    ProcessSpawn,
    ProcessTakePipe { fd: u64 },
    ProcessWait,
    ProcessSignal { signal: u64 },
    ProcessChangeNiceness { change: crate::NicenessChangeV1 },
    NetListen { address: crate::SocketAddressV1 },
    NetAccept,
    NetConnect { address: crate::SocketAddressV1 },
    NetReceive { buffer_start: u64, length: u64 },
    NetSend { buffer_start: u64, length: u64 },
    NetShutdown { how: u64 },
    NetLocalAddress,
    NetDatagramBind { address: crate::SocketAddressV1 },
    NetDatagramSendTo { buffer_start: u64, length: u64, peer: crate::SocketAddressV1 },
    NetDatagramReceiveFrom { buffer_start: u64, length: u64 },
    NetDatagramLocalAddress,
    NetListenReusable { address: crate::SocketAddressV1 },
    /// `option` is the wire code (0 no-delay, 1 keep-alive); a code above 1
    /// refuses `InvalidInput` in the executor before any syscall.
    NetStreamOptionSet { option: u64, enabled: bool },
    NetStreamOptionGet { option: u64 },
    /// Spec 38 §1.13.3: the name bytes as given and the requested port.
    ResolveName { name: Vec<u8>, port: u16 },
    ReadinessOpen,
    ReadinessRegister { kind: ResourceKindV1, interest: ReadinessInterestV1, mode: ReadinessModeV1, tag: u16 },
    ReadinessDeregister { tag: u16 },
    /// `None` represents a well-typed deadline outside the host domain. It
    /// remains an admitted request so set admission precedes `InvalidInput`.
    ReadinessWait { deadline: Option<u64> },
    NetAcceptNonblocking,
    NetReceiveNonblocking { buffer_start: u64, length: u64 },
    NetSendNonblocking { buffer_start: u64, length: u64 },
    NetDatagramSendToNonblocking { buffer_start: u64, length: u64, peer: crate::SocketAddressV1 },
    NetDatagramReceiveFromNonblocking { buffer_start: u64, length: u64 },
    ReadinessRearm { tag: u16 },
    ResourceRelease,
    EventCounterOpen,
    EventCounterAdd { amount: u64 },
    EventCounterTake,
    MonotonicTimerOpen,
    MonotonicTimerArm { first: Option<u64>, period: Option<Option<u64>> },
    MonotonicTimerDisarm,
    MonotonicTimerTake,
    SignalClaimOpen { signals: u8 },
    SignalClaimTake,
    BufferThaw { start: u64, bytes: Vec<u8> },
    SystemNames,
    SystemProcessors,
    SystemIdentity,
    SystemUser { account: crate::AccountKeyV1 },
    SystemGroup { account: crate::AccountKeyV1 },
    SystemUserGroups { name: Vec<u8> },
    SystemNiceness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FsCapabilityOperationV1 {
    Read,
    Write,
    Append,
    Metadata,
    Enumerate,
    CreateDirectory,
    RemoveFile,
    RemoveDirectory,
    RenameSource,
    RenameDestination,
    ChangeMode,
    SetLength,
    Sync,
    Spawn,
    WriteExisting,
    ReadLink,
    CreateSymbolicLink,
    CreateHardLink,
    SetTimes,
    ChangeOwner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IoErrorIdentityV1 {
    NotFound,
    PermissionDenied,
    CapabilityDenied,
    BrokenPipe,
    Interrupted,
    AlreadyExists,
    InvalidInput,
    IsDirectory,
    NotDirectory,
    NotEmpty,
    Unsupported,
    Revoked,
    Other(i32),
}

/// The one host-neutral mapping from Rust I/O errors into Ken's semantic
/// error identity. Both interpreter and native executors reify this value.
pub fn io_error_identity_v1(error: &io::Error) -> IoErrorIdentityV1 {
    // Rust gives EPERM and EACCES one kind. EPERM keeps its errno: the
    // operation is not allowed at all, whatever the file's permission bits.
    if error.raw_os_error() == Some(libc::EPERM) {
        return IoErrorIdentityV1::Other(libc::EPERM);
    }
    match error.kind() {
        io::ErrorKind::NotFound => IoErrorIdentityV1::NotFound,
        io::ErrorKind::PermissionDenied => IoErrorIdentityV1::PermissionDenied,
        io::ErrorKind::BrokenPipe => IoErrorIdentityV1::BrokenPipe,
        io::ErrorKind::Interrupted => IoErrorIdentityV1::Interrupted,
        io::ErrorKind::AlreadyExists => IoErrorIdentityV1::AlreadyExists,
        io::ErrorKind::InvalidInput => IoErrorIdentityV1::InvalidInput,
        io::ErrorKind::IsADirectory => IoErrorIdentityV1::IsDirectory,
        io::ErrorKind::NotADirectory => IoErrorIdentityV1::NotDirectory,
        io::ErrorKind::DirectoryNotEmpty => IoErrorIdentityV1::NotEmpty,
        io::ErrorKind::Unsupported => IoErrorIdentityV1::Unsupported,
        _ => IoErrorIdentityV1::Other(error.raw_os_error().unwrap_or(0)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapabilityDeniedV1 {
    RightNotHeld {
        operation: FsCapabilityOperationV1,
        held_rights: u16,
    },
    AuthorityInsufficient,
    ScopeEscape,
    SymlinkDenied,
    MalformedCapability,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileErrorIdentityV1 {
    pub operation: HostOpV1,
    pub relative_path: Vec<u8>,
    pub cause: FileErrorCauseV1,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileErrorCauseV1 {
    Io(IoErrorIdentityV1),
    Capability(CapabilityDeniedV1),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticErrorV1 {
    Io(IoErrorIdentityV1),
    File(FileErrorIdentityV1),
    Capability(CapabilityDeniedV1),
    Resource(ResourceErrorV1),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanonicalReplyV1 {
    Unit,
    Bool(bool),
    Bytes(Vec<u8>),
    ReadChunk(Vec<u8>),
    ReadEof,
    Instant(Vec<u8>),
    FileMetadata(FileMetadataV1),
    DirectoryEntries(Vec<DirEntryV1>),
    DirectoryEnd,
    ResourceAcquired {
        schema_version: u16,
        resource_kind: ResourceKindV1,
        identity: ResourceTraceIdentityV1,
    },
    ResourceSettlement(ResourceSettlementObservationV1),
    ReadProgress(ReadProgressV1),
    WriteProgress(WriteProgressV1),
    ChildExit(crate::ChildExitV1),
    SocketAddress(crate::SocketAddressV1),
    MonotonicInstant(Vec<u8>),
    DatagramReceipt(DatagramReceiptV1),
    /// Spec 38 §1.13.3: a resolver answer, in table order.
    SocketAddresses(Vec<crate::SocketAddressV1>),
    Readiness(ReadinessOutcomeV1),
    WouldBlock,
    EventCount(u64),
    SignalReceived(SignalV1),
    SystemNames(crate::SystemNamesV1),
    SystemProcessors(crate::SystemProcessorsV1),
    ProcessIdentity(crate::ProcessIdentityV1),
    /// `None` is an account that the system does not have.
    UserAccount(Option<crate::UserAccountV1>),
    GroupAccount(Option<crate::GroupAccountV1>),
    UserGroups(Option<Vec<u32>>),
    Niceness(crate::NicenessV1),
}

/// One received datagram (spec 38 §1.13.1). A zero-length datagram is
/// `Empty`; otherwise `Received` carries the live span of the delivered
/// prefix and whether the datagram exceeded the effective window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatagramReceiptV1 {
    Empty {
        sender: Option<crate::SocketAddressV1>,
    },
    Received {
        span: BufferSpanV1,
        transferred: TransferCountV1,
        truncated: bool,
        sender: Option<crate::SocketAddressV1>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferSpanV1 {
    pub(crate) start: u64,
    pub(crate) length: u64,
}

impl BufferSpanV1 {
    pub fn start(self) -> u64 {
        self.start
    }

    pub fn length(self) -> u64 {
        self.length
    }
}

/// Inseparable validated carrier (Architect ruling `dec_1m6xdwjp2ttyn`,
/// Option 1): the effective (post-clamp) request travels inside the count
/// itself, never as a loose sibling value that can drift from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferCountV1 {
    transferred: u64,
    effective_request: u64,
}

impl TransferCountV1 {
    pub(crate) fn new(transferred: u64, effective_request: u64) -> Option<Self> {
        (transferred > 0 && transferred <= effective_request).then_some(Self {
            transferred,
            effective_request,
        })
    }

    pub fn get(self) -> u64 {
        self.transferred
    }

    /// The post-clamp request this count was minted against. `remaining`
    /// (both reifiers) is `effective_request - get()` — never derived from
    /// the raw pre-clamp request length.
    pub fn effective_request(self) -> u64 {
        self.effective_request
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadProgressV1 {
    ReadSome {
        span: BufferSpanV1,
        transferred: TransferCountV1,
    },
    ReadEof,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteProgressV1 {
    Wrote(TransferCountV1),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMetadataV1 {
    pub size: u64,
    pub kind: FsNodeKindV1,
    pub mode: Option<u64>,
    pub links: Option<u64>,
    pub device_major: u64,
    pub device_minor: u64,
    pub inode: Option<u64>,
    /// Signed nanoseconds since the Unix epoch, as for wall-clock Instant.
    pub modified: Option<i128>,
    pub changed: Option<i128>,
    pub accessed: Option<i128>,
    pub born: Option<i128>,
    pub owner: Option<u64>,
    pub group: Option<u64>,
    /// Allocated blocks of 512 bytes, whatever `block_size` says.
    pub blocks: Option<u64>,
    /// Preferred I/O size. Linux always supplies it.
    pub block_size: u64,
    /// The device a block or character device node stands for. Both are
    /// `None` for every other kind.
    pub special_major: Option<u64>,
    pub special_minor: Option<u64>,
}

impl FileMetadataV1 {
    /// Starting point for a synthetic metadata observation, not a host
    /// fallback. The I/O size is an arbitrary 4096.
    pub fn without_optional_fields(
        size: u64,
        kind: FsNodeKindV1,
        device_major: u64,
        device_minor: u64,
    ) -> Self {
        Self {
            size,
            kind,
            device_major,
            device_minor,
            mode: None,
            links: None,
            inode: None,
            modified: None,
            changed: None,
            accessed: None,
            born: None,
            owner: None,
            group: None,
            blocks: None,
            block_size: 4096,
            special_major: None,
            special_minor: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntryV1 {
    pub name: Vec<u8>,
    pub kind: FsNodeKindV1,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanonicalOutcomeV1 {
    Success(CanonicalReplyV1),
    Error(SemanticErrorV1),
}

/// Sole population classifier for BUDGET-EXHAUST (`dec_7kcbc14ybndbq`): the
/// set of outcome shapes that carry a `TransferCountV1` budget to bound. No
/// arm at any level (`CanonicalOutcomeV1`, `CanonicalReplyV1`,
/// `ReadProgressV1`, `WriteProgressV1`, `SemanticErrorV1`) is a `_`
/// catch-all, so a future budget-carrying reply variant is a compile error
/// here rather than an absence a reviewer must notice. Population is one
/// fact; `effect_wire`'s and `ken-interp`'s validators stay independent
/// consumers of it (wire admission and interpreter reification are two
/// boundaries).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferRequestBoundV1 {
    ReadAt(TransferCountV1),
    WriteAt(TransferCountV1),
}

impl CanonicalOutcomeV1 {
    pub fn transfer_request_bound(&self) -> Option<TransferRequestBoundV1> {
        match self {
            CanonicalOutcomeV1::Success(reply) => match reply {
                CanonicalReplyV1::Unit
                | CanonicalReplyV1::Bool(_)
                | CanonicalReplyV1::Bytes(_)
                | CanonicalReplyV1::ReadChunk(_)
                | CanonicalReplyV1::ReadEof
                | CanonicalReplyV1::Instant(_)
                | CanonicalReplyV1::FileMetadata(_)
                | CanonicalReplyV1::DirectoryEntries(_)
                | CanonicalReplyV1::DirectoryEnd
                | CanonicalReplyV1::ResourceAcquired { .. }
                | CanonicalReplyV1::ResourceSettlement(_)
                | CanonicalReplyV1::ChildExit(_)
                | CanonicalReplyV1::SocketAddress(_)
                | CanonicalReplyV1::MonotonicInstant(_)
                | CanonicalReplyV1::SocketAddresses(_)
                | CanonicalReplyV1::Readiness(_)
                | CanonicalReplyV1::WouldBlock
                | CanonicalReplyV1::EventCount(_)
                | CanonicalReplyV1::SignalReceived(_)
                | CanonicalReplyV1::SystemNames(_)
                | CanonicalReplyV1::SystemProcessors(_)
                | CanonicalReplyV1::ProcessIdentity(_)
                | CanonicalReplyV1::UserAccount(_)
                | CanonicalReplyV1::GroupAccount(_)
                | CanonicalReplyV1::UserGroups(_)
                | CanonicalReplyV1::Niceness(_)
                | CanonicalReplyV1::DatagramReceipt(DatagramReceiptV1::Empty { .. }) => None,
                CanonicalReplyV1::DatagramReceipt(DatagramReceiptV1::Received { transferred, .. }) => {
                    Some(TransferRequestBoundV1::ReadAt(*transferred))
                }
                CanonicalReplyV1::ReadProgress(progress) => match progress {
                    ReadProgressV1::ReadEof => None,
                    ReadProgressV1::ReadSome { transferred, .. } => {
                        Some(TransferRequestBoundV1::ReadAt(*transferred))
                    }
                },
                CanonicalReplyV1::WriteProgress(progress) => match progress {
                    WriteProgressV1::Wrote(transferred) => {
                        Some(TransferRequestBoundV1::WriteAt(*transferred))
                    }
                },
            },
            CanonicalOutcomeV1::Error(error) => match error {
                SemanticErrorV1::Io(_)
                | SemanticErrorV1::File(_)
                | SemanticErrorV1::Capability(_)
                | SemanticErrorV1::Resource(_) => None,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResourceBindingRole {
    File,
    Buffer,
    Target,
    Member,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectEvent {
    pub sequence: u64,
    pub operation: HostOpV1,
    pub capability: Option<CapabilityTraceIdentity>,
    pub resource_bindings: Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    pub request: CanonicalRequestV1,
    pub outcome: CanonicalOutcomeV1,
}

/// Append each settlement performed by a dispatch before the dispatch event,
/// and each settlement of an input it consumed after it. This is the sole
/// dispatch-to-trace conversion for both executors.
pub fn append_dispatch_events(
    trace: &mut Vec<EffectEvent>,
    operation: HostOpV1,
    request: CanonicalRequestV1,
    reply: &HostDispatchReplyV1,
) {
    for settlement in &reply.prior_settlements {
        append_settlement_event(trace, settlement);
    }
    trace.push(EffectEvent {
        sequence: trace.len() as u64,
        operation,
        capability: reply.capability_identity.clone(),
        resource_bindings: reply.resource_bindings.clone(),
        request,
        outcome: reply.outcome.clone(),
    });
    for settlement in &reply.consumed_settlements {
        append_settlement_event(trace, settlement);
    }
}

/// Append a target-bound ResourceRelease event for an observed settlement.
/// Dispatch-time and terminal-finalization settlements use this same form.
pub fn append_settlement_event(
    trace: &mut Vec<EffectEvent>,
    settlement: &ResourceSettlementObservationV1,
) {
    let outcome = match &settlement.outcome {
        ResourceSettlementOutcomeV1::Released =>
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(settlement.clone())),
        ResourceSettlementOutcomeV1::ReleaseFailed(io) =>
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::ReleaseFailed {
                schema_version: settlement.schema_version,
                resource_kind: settlement.resource_kind,
                identity: settlement.identity,
                io: *io,
            })),
    };
    trace.push(EffectEvent {
        sequence: trace.len() as u64,
        operation: HostOpV1::ResourceRelease,
        capability: None,
        resource_bindings: vec![(ResourceBindingRole::Target, settlement.identity)],
        request: CanonicalRequestV1::ResourceRelease,
        outcome,
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FsNodeKindV1 {
    File,
    Directory,
    Symlink,
    /// A type the host does not name, such as an eventfd's.
    Other,
    Fifo,
    Socket,
    BlockDevice,
    CharDevice,
}

impl FsNodeKindV1 {
    /// Every kind, each at the index of its tag.
    pub const ALL: [Self; 8] = [
        Self::File,
        Self::Directory,
        Self::Symlink,
        Self::Other,
        Self::Fifo,
        Self::Socket,
        Self::BlockDevice,
        Self::CharDevice,
    ];

    /// The kind's number in the trace wire, the metadata reply record and the
    /// directory reply.
    pub const fn tag(self) -> u8 {
        match self {
            Self::File => 0,
            Self::Directory => 1,
            Self::Symlink => 2,
            Self::Other => 3,
            Self::Fifo => 4,
            Self::Socket => 5,
            Self::BlockDevice => 6,
            Self::CharDevice => 7,
        }
    }

    /// The kind with this `tag`, if there is one.
    pub fn from_tag(tag: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.tag() == tag)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsNodeObservationV1 {
    pub kind: FsNodeKindV1,
    pub file_bytes: Option<Vec<u8>>,
    pub symlink_target: Option<Vec<u8>>,
    pub mode: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FsDeltaV1 {
    Created {
        relative_path: Vec<u8>,
        node: FsNodeObservationV1,
    },
    Removed {
        relative_path: Vec<u8>,
        node: FsNodeObservationV1,
    },
    Modified {
        relative_path: Vec<u8>,
        before: FsNodeObservationV1,
        after: FsNodeObservationV1,
    },
}

/// The planner-owned meaning of one runtime trap.
///
/// This value is the catalog element itself, not a process status or a second
/// runtime code namespace. Linked native reporting carries it only after the
/// signed root token has been resolved against the catalog bound to the exact
/// artifact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeTrap {
    pub code: RuntimeTrapCode,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeTrapCode {
    UnsupportedErasure,
    UnsupportedPrimitivePartiality,
    MissingRuntimeMetadata,
    PatternMatchFailure,
    ExplicitTrap,
}

/// A decoded planner trap identity and the exact catalog value it names.
///
/// Identity zero is never representable here. Construction belongs to the
/// linked artifact boundary after catalog lookup; generated code transports
/// only the signed root token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeTrapProvenanceV1 {
    pub planned_identity: u32,
    pub trap: RuntimeTrap,
}

/// Reserved negative generated-root status for a typed, owner-backed
/// capacity refusal. The observer must reject this status without its exact
/// typed terminal record, and must reject that record with any other status.
pub const CAPACITY_EXHAUSTED_STATUS_V1: i64 = -7;

/// Reserved generated-root status for `div_int` or `mod_int` by zero.
///
/// It is a status of the root. Helpers of the runtime number their own answers
/// with the same values (`BOUNDARY_ERR_CAPACITY` is -6 too), so a helper's
/// status must never be returned from generated code unchanged.
pub const DIVISION_BY_ZERO_STATUS_V1: i64 = -6;

/// The native dispatch status base for an operation the host refuses as
/// unavailable: the status is `-(base + op)`. The band lies below every
/// starter status (-1 to -4), the -6 of a division by zero, the -7/-8
/// activation statuses, and, since no operation code ends in 0xff, every
/// planned trap token.
pub const OPERATION_UNAVAILABLE_STATUS_BASE_V1: i64 = 0x1_0000;

/// The native dispatch status for `operation` refused as unavailable.
pub const fn operation_unavailable_status_v1(operation: HostOpV1) -> i64 {
    -(OPERATION_UNAVAILABLE_STATUS_BASE_V1 + operation as u16 as i64)
}

/// Reserved generated-root status for an owner-recorded call-ticket integrity
/// fault. This is not a planner trap or a capacity refusal.
pub const SELECTED_CALL_INTEGRITY_STATUS_V1: i64 = -8;

/// Failed one-use authentication at the activation-owned consuming gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectedCallIntegrityFaultV1 {
    WrongActivation,
    InvalidSlot,
    StaleGeneration,
    Spent,
    WrongTarget,
}

/// What a person reads on standard error of a program whose runtime refused one
/// of its calls.
impl std::fmt::Display for SelectedCallIntegrityFaultV1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::WrongActivation => "selected call refused: wrong activation",
            Self::InvalidSlot => "selected call refused: invalid slot",
            Self::StaleGeneration => "selected call refused: stale generation",
            Self::Spent => "selected call refused: spent",
            Self::WrongTarget => "selected call refused: wrong target",
        })
    }
}

/// Scope of a declared native-runtime capacity. Only advertised resources
/// belong here; adding a resource must extend the linked-wire codec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityScopeV1 {
    Runtime,
    Invocation,
    Persistent,
}

/// A named, actually metered capacity, not an allocator error or planner trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityResourceV1 {
    InvocationEpochs,
    EventGenerations,
    LivePendingSlots,
    Nodes,
    Words,
    DataBytes,
    NativeIntLimbs,
    ControlStackWords,
}

/// Exact refusal of a named finite resource. `requested` is wider than the
/// counter and the platform's `usize`; `limit` is the actual enforceable bound
/// (the profile bound for tickets, or physical backing bound for a region whose
/// declared grant cannot be represented). The artifact retains the profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapacityExhaustedV1 {
    pub scope: CapacityScopeV1,
    pub resource: CapacityResourceV1,
    pub limit: u128,
    pub requested: u128,
}

/// What a person reads on standard error of a program that ran out of a resource.
impl std::fmt::Display for CapacityExhaustedV1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let scope = match self.scope {
            CapacityScopeV1::Runtime => "runtime",
            CapacityScopeV1::Invocation => "invocation",
            CapacityScopeV1::Persistent => "persistent",
        };
        let resource = match self.resource {
            CapacityResourceV1::InvocationEpochs => "invocation epochs",
            CapacityResourceV1::EventGenerations => "event generations",
            CapacityResourceV1::LivePendingSlots => "live pending slots",
            CapacityResourceV1::Nodes => "nodes",
            CapacityResourceV1::Words => "words",
            CapacityResourceV1::DataBytes => "data bytes",
            CapacityResourceV1::NativeIntLimbs => "native int limbs",
            CapacityResourceV1::ControlStackWords => "control stack words",
        };
        let (limit, requested) = (self.limit, self.requested);
        write!(
            f,
            "capacity exhausted: {scope} {resource}: limit {limit}, requested {requested}"
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalErrorV1 {
    UnknownFamily {
        family: String,
    },
    UnknownOperation {
        family: String,
        raw_operation_id: u16,
    },
    UnknownTree,
    MalformedTree,
    MalformedHostAbiField,
    TargetAbiMismatch,
    HostEffectAbiMismatch,
    OperationUnavailable(HostOpV1),
    RuntimeTrap(RuntimeTrapProvenanceV1),
    CapacityExhausted(CapacityExhaustedV1),
    SelectedCallIntegrity(SelectedCallIntegrityFaultV1),
    DriverFailure,
    RootExecutionDenied,
    HomeRootResolutionFailed(crate::HomeRootResolutionFailureV1),
}

/// Observed process termination, computed before exit-code normalization.
///
/// This is an exported observation, never a Ward verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TerminalExitClass {
    NormalReturn,
    ReturnedError,
    ControlledTrap,
}

pub fn terminal_exit_class(
    terminal_value: i64,
    terminal_error: Option<&TerminalErrorV1>,
) -> TerminalExitClass {
    if terminal_error.is_some() || terminal_value < 0 {
        TerminalExitClass::ControlledTrap
    } else if terminal_value == 0 {
        TerminalExitClass::NormalReturn
    } else {
        TerminalExitClass::ReturnedError
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectObservation {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub filesystem_delta: Vec<FsDeltaV1>,
    pub terminal_error: Option<TerminalErrorV1>,
    pub effect_trace: Vec<EffectEvent>,
    pub terminal_exit: TerminalExitClass,
    /// The program's exit code, or 1 when a signal ended it; `terminal_error`
    /// then names the cause.
    pub exit_status: i32,
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod px10_tests;

#[cfg(all(test, target_os = "linux"))]
mod px11_datagram_tests;

#[cfg(all(test, target_os = "linux"))]
mod px11_option_tests;

#[cfg(all(test, target_os = "linux"))]
mod px11_resolver_tests;

#[cfg(test)]
#[path = "effect_v1/px12_readiness_tests.rs"]
mod px12_readiness_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RevocationDomain;
    use sha2::{Digest, Sha256};

    impl<F> HostEffectBackendV1 for F
    where
        F: FnMut(crate::ResourceHandleV1) -> Result<(), IoErrorIdentityV1>,
    {
        fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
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

        fn resource_close(
            &mut self,
            handle: crate::ResourceHandleV1,
        ) -> Result<(), IoErrorIdentityV1> {
            self(handle)
        }
    }

    #[derive(Default)]
    struct MappingReleaseBackend {
        map_error: Option<SemanticErrorV1>,
        unmap_calls: usize,
        close_calls: usize,
        unmap_error: Option<IoErrorIdentityV1>,
        observed: Option<(usize, MappingBackingV1, MappingProtectionV1)>,
        file_bytes: Vec<u8>,
        read_chunk_limit: Option<usize>,
        read_calls: usize,
    }

    impl HostEffectBackendV1 for MappingReleaseBackend {
        fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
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

        fn fs_resource_read_at(
            &mut self,
            _handle: &crate::ResourceHandleV1,
            offset: u64,
            bytes: &mut [u8],
        ) -> Result<usize, IoErrorIdentityV1> {
            self.read_calls += 1;
            let offset = usize::try_from(offset).map_err(|_| IoErrorIdentityV1::InvalidInput)?;
            let available = self.file_bytes.get(offset..).unwrap_or(&[]);
            let count = self
                .read_chunk_limit
                .unwrap_or(bytes.len())
                .min(bytes.len())
                .min(available.len());
            bytes[..count].copy_from_slice(&available[..count]);
            Ok(count)
        }

        fn resource_map_anonymous(
            &mut self,
            length: u64,
            protection: MappingProtectionV1,
        ) -> Result<MappingRegionV1, SemanticErrorV1> {
            if let Some(error) = self.map_error.clone() {
                return Err(error);
            }
            MappingRegionV1::try_new_anonymous(length, protection)
                .map_err(SemanticErrorV1::Resource)
        }

        fn resource_close(
            &mut self,
            handle: crate::ResourceHandleV1,
        ) -> Result<(), IoErrorIdentityV1> {
            self.close_calls += 1;
            drop(handle);
            Ok(())
        }

        fn resource_unmap(&mut self, region: MappingRegionV1) -> Result<(), IoErrorIdentityV1> {
            self.unmap_calls += 1;
            self.observed = Some((region.length(), region.backing(), region.protection()));
            match self.unmap_error.take() {
                Some(error) => Err(error),
                None => Ok(()),
            }
        }
    }

    #[derive(Default)]
    struct AllOpsBackend(Vec<HostOpV1>, EntropySource);

    /// Whether the test backend has a kernel entropy source wired.
    /// `Unavailable` returns the exact value the production default returns,
    /// so the unavailable path under test is the real one.
    #[derive(Default, Clone, Copy, PartialEq, Eq)]
    enum EntropySource {
        #[default]
        Wired,
        Unavailable,
    }

    impl HostEffectBackendV1 for AllOpsBackend {
        fn console_read(
            &mut self,
            _: ConsoleStreamV1,
            _: u64,
        ) -> Result<CanonicalReplyV1, IoErrorIdentityV1> {
            self.0.push(HostOpV1::ConsoleRead);
            Ok(CanonicalReplyV1::ReadEof)
        }
        fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
            self.0.push(HostOpV1::ConsoleWrite);
            Ok(())
        }
        fn console_flush(&mut self, _: ConsoleStreamV1) -> Result<(), IoErrorIdentityV1> {
            self.0.push(HostOpV1::ConsoleFlush);
            Ok(())
        }
        fn console_is_terminal(&mut self, _: ConsoleStreamV1) -> bool {
            self.0.push(HostOpV1::ConsoleIsTerminal);
            false
        }
        fn clock_wall_now(&mut self) -> Vec<u8> {
            self.0.push(HostOpV1::ClockWallNow);
            vec![1]
        }
        fn clock_monotonic_now(&mut self) -> Vec<u8> {
            self.0.push(HostOpV1::ClockMonotonicNow);
            vec![1]
        }
        fn clock_sleep_until(&mut self, _deadline: u64) {
            self.0.push(HostOpV1::ClockSleepUntil);
        }
        fn entropy_random_bytes(&mut self, count: u64) -> Result<Vec<u8>, IoErrorIdentityV1> {
            self.0.push(HostOpV1::EntropyRandomBytes);
            if self.1 == EntropySource::Unavailable {
                return Err(IoErrorIdentityV1::Unsupported);
            }
            Ok((0..count).map(|index| index as u8).collect())
        }
        fn system_names(&mut self) -> Result<crate::SystemNamesV1, IoErrorIdentityV1> {
            self.0.push(HostOpV1::SystemNames);
            Err(IoErrorIdentityV1::Unsupported)
        }
        fn system_processors(&mut self) -> Result<crate::SystemProcessorsV1, IoErrorIdentityV1> {
            self.0.push(HostOpV1::SystemProcessors);
            Err(IoErrorIdentityV1::Unsupported)
        }
        fn process_identity(&mut self) -> Result<crate::ProcessIdentityV1, IoErrorIdentityV1> {
            self.0.push(HostOpV1::SystemIdentity);
            Err(IoErrorIdentityV1::Unsupported)
        }
        fn user_account(
            &mut self,
            _: &crate::AccountV1,
        ) -> Result<Option<crate::UserAccountV1>, IoErrorIdentityV1> {
            self.0.push(HostOpV1::SystemUser);
            Ok(None)
        }
        fn group_account(
            &mut self,
            _: &crate::AccountV1,
        ) -> Result<Option<crate::GroupAccountV1>, IoErrorIdentityV1> {
            self.0.push(HostOpV1::SystemGroup);
            Ok(None)
        }
        fn user_groups(
            &mut self,
            _: &std::ffi::CStr,
        ) -> Result<Option<Vec<u32>>, IoErrorIdentityV1> {
            self.0.push(HostOpV1::SystemUserGroups);
            Ok(None)
        }
        fn niceness(&mut self) -> Result<crate::NicenessV1, IoErrorIdentityV1> {
            self.0.push(HostOpV1::SystemNiceness);
            Err(IoErrorIdentityV1::Unsupported)
        }
        fn change_niceness(&mut self, _: crate::NicenessChangeV1) -> Result<(), IoErrorIdentityV1> {
            self.0.push(HostOpV1::ProcessChangeNiceness);
            Ok(())
        }
        fn resource_map_anonymous(
            &mut self,
            length: u64,
            protection: MappingProtectionV1,
        ) -> Result<MappingRegionV1, SemanticErrorV1> {
            MappingRegionV1::try_new_anonymous(length, protection)
                .map_err(SemanticErrorV1::Resource)
        }
        fn resource_unmap(&mut self, region: MappingRegionV1) -> Result<(), IoErrorIdentityV1> {
            region.release_in_process()
        }
        fn fs_read_file(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
        ) -> Result<Vec<u8>, FileErrorCauseV1> {
            self.0.push(HostOpV1::FsReadFile);
            Ok(Vec::new())
        }
        fn fs_write_file(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: CreatePolicyV1,
            _: &[u8],
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsWriteFile);
            Ok(())
        }
        fn fs_append_file(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: &[u8],
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsAppendFile);
            Ok(())
        }
        fn fs_metadata(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
        ) -> Result<FileMetadataV1, FileErrorCauseV1> {
            self.0.push(HostOpV1::FsMetadata);
            Ok(FileMetadataV1::without_optional_fields(
                0,
                FsNodeKindV1::File,
                0,
                0,
            ))
        }
        fn fs_read_link(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
        ) -> Result<Vec<u8>, FileErrorCauseV1> {
            self.0.push(HostOpV1::FsReadLink);
            Ok(b"text".to_vec())
        }
        fn fs_open_directory(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
        ) -> Result<crate::ResourceHandleV1, FileErrorCauseV1> {
            self.0.push(HostOpV1::FsOpenDirectory);
            Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
        }
        fn fs_enter_directory(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: bool,
        ) -> Result<(crate::FsHandle, crate::FsIdentity), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsEnterDirectory);
            Ok((crate::FsHandle::Virtual(1), crate::FsIdentity::Virtual(1)))
        }
        fn fs_create_directory(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: bool,
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsCreateDirectory);
            Ok(())
        }
        fn fs_remove_file(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsRemoveFile);
            Ok(())
        }
        fn fs_remove_directory(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: bool,
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsRemoveDirectory);
            Ok(())
        }
        fn fs_rename(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: &[u8],
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsRename);
            Ok(())
        }
        fn fs_create_symbolic_link(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: &[u8],
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsCreateSymbolicLink);
            Ok(())
        }
        fn fs_create_hard_link(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: &[u8],
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsCreateHardLink);
            Ok(())
        }
        fn fs_set_times(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: crate::FileTimeV1,
            _: crate::FileTimeV1,
            _: bool,
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsSetTimes);
            Ok(())
        }
        fn fs_change_owner(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: crate::OwnerNumberV1,
            _: crate::OwnerNumberV1,
            _: bool,
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsChangeOwner);
            Ok(())
        }
        fn fs_change_mode(
            &mut self,
            _: &CapabilityGrantV1,
            _: &[u8],
            _: u16,
            _: bool,
        ) -> Result<(), FileErrorCauseV1> {
            self.0.push(HostOpV1::FsChangeMode);
            Ok(())
        }
        fn net_listen(
            &mut self,
            _: &crate::FsHandle,
            _: &crate::SocketAddressV1,
        ) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
            self.0.push(HostOpV1::NetListen);
            Err(IoErrorIdentityV1::Unsupported)
        }
        fn net_connect(
            &mut self,
            _: &crate::FsHandle,
            _: &crate::SocketAddressV1,
        ) -> Result<std::os::fd::OwnedFd, IoErrorIdentityV1> {
            self.0.push(HostOpV1::NetConnect);
            Err(IoErrorIdentityV1::Unsupported)
        }
    }

    fn read_grant_fixture(
        authority: crate::Authority,
    ) -> (RevocationDomain, CapabilityTableV1, CapabilityTokenV1) {
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let token = capabilities.insert(CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("test:revocation".to_string()),
            crate::Cap::mint(authority, "FS"),
            &mut revocation,
        ));
        (revocation, capabilities, token)
    }

    #[derive(Default)]
    struct ReadFailureBackend {
        calls: usize,
    }

    impl HostEffectBackendV1 for ReadFailureBackend {
        fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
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
            self.calls += 1;
            Err(FileErrorCauseV1::Io(IoErrorIdentityV1::NotFound))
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
    }

    /// Promise class: durable invariant. MEASURED: the texts of every scope with every
    /// resource, and of every refusal of a call, differ from each other, and a capacity
    /// failure reads with its own two numbers. CLAIMED: a person learns from the line
    /// which limit was reached. THE GAP: the words are pinned by the native rows that
    /// print them, and here only their difference.
    #[test]
    fn typed_failures_read_differently() {
        use CapacityResourceV1 as Resource;
        use CapacityScopeV1 as Scope;
        use SelectedCallIntegrityFaultV1 as Fault;
        let mut texts = std::collections::BTreeSet::new();
        for scope in [Scope::Runtime, Scope::Invocation, Scope::Persistent] {
            for resource in [
                Resource::InvocationEpochs,
                Resource::EventGenerations,
                Resource::LivePendingSlots,
                Resource::Nodes,
                Resource::Words,
                Resource::DataBytes,
                Resource::NativeIntLimbs,
                Resource::ControlStackWords,
            ] {
                let text = CapacityExhaustedV1 {
                    scope,
                    resource,
                    limit: 70,
                    requested: 91,
                }
                .to_string();
                assert!(text.ends_with(": limit 70, requested 91"), "{text}");
                assert!(texts.insert(text.clone()), "twice: {text}");
            }
        }
        for fault in [
            Fault::WrongActivation,
            Fault::InvalidSlot,
            Fault::StaleGeneration,
            Fault::Spent,
            Fault::WrongTarget,
        ] {
            assert!(texts.insert(fault.to_string()), "twice: {fault}");
        }
    }

    /// Promise class: durable invariant. MEASURED: table-resolved root, child,
    /// and copied grants retain their exact domain nodes; revoking the root
    /// denies the child and its copy through those stored links. CLAIMED: capability
    /// attenuation creates lineage while copy preserves it. THE GAP: this test
    /// covers capability grants only; the resource oracle independently checks
    /// that acquired slots retain and consult those nodes.
    #[test]
    fn capability_grants_thread_attenuated_and_copied_lineage() {
        let mut revocation = RevocationDomain::default();
        let root = CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("root".to_string()),
            crate::Cap::mint(crate::AUTH_FULL_ACCESS, "FS"),
            &mut revocation,
        );
        let child = root
            .attenuate(
                CapabilityTraceIdentity("child".to_string()),
                crate::Cap::mint(crate::AUTH_READ_ONLY, "FS"),
                &mut revocation,
            )
            .expect("a live root accepts attenuation");
        let copied = child.copy(&revocation).expect("a live child is copyable");
        assert!(root.revocation_node != child.revocation_node);
        assert!(child.revocation_node == copied.revocation_node);

        let mut capabilities = CapabilityTableV1::default();
        let root_token = capabilities.insert(root);
        let child_token = capabilities.insert(child);
        let copy_token = capabilities.insert(copied);
        assert!(
            capabilities.resolve(child_token).unwrap().revocation_node
                == capabilities.resolve(copy_token).unwrap().revocation_node
        );
        assert!(capabilities
            .resolve(root_token)
            .unwrap()
            .revoke(&mut revocation));
        assert!(
            !revocation.is_admissible(capabilities.resolve(root_token).unwrap().revocation_node)
        );
        assert!(
            !revocation.is_admissible(capabilities.resolve(child_token).unwrap().revocation_node)
        );
        assert!(
            !revocation.is_admissible(capabilities.resolve(copy_token).unwrap().revocation_node)
        );
    }

    /// Promise class: normative compatibility vector. MEASURED: the exhaustive
    /// dispatcher classifier's capability-gated set equals the locked path-op
    /// set and every member occurs in ABI-R3's generated catalog. CLAIMED: a
    /// capability-guarded operation cannot silently skip admission. THE GAP:
    /// Resource-token operations have their own exhaustive D2 classifier;
    /// ProcessSpawn admits its typed plan and provenance in its own arm.
    #[test]
    fn capability_admission_inventory_is_exact_and_abi_r3_closed() {
        let expected = vec![
            HostOpV1::FsReadFile,
            HostOpV1::FsWriteFile,
            HostOpV1::FsAppendFile,
            HostOpV1::FsMetadata,
            HostOpV1::FsCreateDirectory,
            HostOpV1::FsRemoveFile,
            HostOpV1::FsRemoveDirectory,
            HostOpV1::FsRename,
            HostOpV1::FsChangeMode,
            HostOpV1::FsOpen,
            HostOpV1::FsOpenDirectory,
            HostOpV1::FsReadLink,
            HostOpV1::FsCreateSymbolicLink,
            HostOpV1::FsCreateHardLink,
            HostOpV1::FsSetTimes,
            HostOpV1::FsChangeOwner,
            HostOpV1::FsEnterDirectory,
            HostOpV1::ProcessPlanOpen,
            HostOpV1::ProcessChangeNiceness,
            HostOpV1::NetListen,
            HostOpV1::NetConnect,
            HostOpV1::NetDatagramBind,
            HostOpV1::NetListenReusable,
            HostOpV1::ResolveName,
        ];
        let classified = HostOpV1::ALL
            .into_iter()
            .filter(|operation| {
                !matches!(
                    operation.capability_requirement(),
                    CapabilityRequirementV1::None
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(classified, expected);

        const RESOURCE_SIDE_D2: &[HostOpV1] = &[
            HostOpV1::FsReadDirectoryBatch,
            HostOpV1::FsOpenStandardStream,
            HostOpV1::FsHandleMetadata,
            HostOpV1::FsReadAt,
            HostOpV1::FsWriteAt,
            HostOpV1::FsReadNext,
            HostOpV1::FsWriteNext,
            HostOpV1::FsSetLength,
            HostOpV1::FsSync,
            HostOpV1::ResourceRelease,
            HostOpV1::BufferAllocate,
            HostOpV1::BufferFreeze,
            HostOpV1::MappingAllocate,
            HostOpV1::MappingReadView,
            HostOpV1::MappingWriteView,
            HostOpV1::MappingAcquireFile,
            HostOpV1::ResourceStreamRead,
            HostOpV1::ResourceStreamWrite,
            HostOpV1::ProcessPlanPush,
            HostOpV1::ProcessTakePipe,
            HostOpV1::ProcessWait,
            HostOpV1::ProcessSignal,
            HostOpV1::NetAccept,
            HostOpV1::NetReceive,
            HostOpV1::NetSend,
            HostOpV1::NetShutdown,
            HostOpV1::NetLocalAddress,
            HostOpV1::NetDatagramSendTo,
            HostOpV1::NetDatagramReceiveFrom,
            HostOpV1::NetDatagramLocalAddress,
            HostOpV1::NetStreamOptionSet,
            HostOpV1::NetStreamOptionGet,
            HostOpV1::ReadinessOpen,
            HostOpV1::ReadinessRegister,
            HostOpV1::ReadinessDeregister,
            HostOpV1::ReadinessWait,
            HostOpV1::NetAcceptNonblocking,
            HostOpV1::NetReceiveNonblocking,
            HostOpV1::NetSendNonblocking,
            HostOpV1::NetDatagramSendToNonblocking,
            HostOpV1::NetDatagramReceiveFromNonblocking,
            HostOpV1::ReadinessRearm,
            HostOpV1::EventCounterOpen,
            HostOpV1::EventCounterAdd,
            HostOpV1::EventCounterTake,
            HostOpV1::MonotonicTimerOpen,
            HostOpV1::MonotonicTimerArm,
            HostOpV1::MonotonicTimerDisarm,
            HostOpV1::MonotonicTimerTake,
            HostOpV1::SignalClaimOpen,
            HostOpV1::SignalClaimTake,
            HostOpV1::BufferThaw,
        ];
        for operation in HostOpV1::ALL {
            let capability_admitted = expected.contains(&operation);
            assert_eq!(
                capability_admitted,
                !matches!(
                    operation.capability_requirement(),
                    CapabilityRequirementV1::None
                ),
                "operation {operation:?} disagrees with the admission classifier"
            );
            assert!(
                capability_admitted
                    || operation.is_ambient()
                    || RESOURCE_SIDE_D2.contains(&operation)
                    // Spawn consumes a typed plan and admits its provenance
                    // in its own arm before handing the plan to the backend.
                    || operation == HostOpV1::ProcessSpawn,
                "operation {operation:?} has no admission owner"
            );
        }
        for operation in classified {
            assert!(
                HOST_EFFECT_ABI_V1_CATALOG
                    .iter()
                    .any(|row| row.1 == operation as u16),
                "capability-admitted operation {operation:?} is absent from ABI-R3"
            );
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: the sealed
    /// ABI-R3 operation inventory classifies exactly the operations that borrow
    /// existing resources; settlement and ambient allocation are explicitly
    /// outside that set. CLAIMED: every resource borrow crosses provenance
    /// admission before backend access. THE GAP: the behavioral lineage and
    /// no-backend-effect implications are exercised by the resource oracle;
    /// ProcessSpawn's consuming plan has its own typed-owner and lease check.
    #[test]
    fn resource_admission_inventory_is_exact_and_abi_r3_closed() {
        let expected = vec![
            HostOpV1::FsHandleMetadata,
            HostOpV1::FsReadAt,
            HostOpV1::FsWriteAt,
            HostOpV1::FsSetLength,
            HostOpV1::FsSync,
            HostOpV1::FsReadDirectoryBatch,
            HostOpV1::FsReadNext,
            HostOpV1::FsWriteNext,
            HostOpV1::BufferFreeze,
            HostOpV1::MappingReadView,
            HostOpV1::MappingWriteView,
            HostOpV1::MappingAcquireFile,
            HostOpV1::ResourceStreamRead,
            HostOpV1::ResourceStreamWrite,
            HostOpV1::ProcessPlanPush,
            HostOpV1::ProcessTakePipe,
            HostOpV1::ProcessWait,
            HostOpV1::ProcessSignal,
            HostOpV1::NetAccept,
            HostOpV1::NetReceive,
            HostOpV1::NetSend,
            HostOpV1::NetShutdown,
            HostOpV1::NetLocalAddress,
            HostOpV1::NetDatagramSendTo,
            HostOpV1::NetDatagramReceiveFrom,
            HostOpV1::NetDatagramLocalAddress,
            HostOpV1::NetStreamOptionSet,
            HostOpV1::NetStreamOptionGet,
            HostOpV1::ReadinessRegister,
            HostOpV1::ReadinessDeregister,
            HostOpV1::ReadinessWait,
            HostOpV1::NetAcceptNonblocking,
            HostOpV1::NetReceiveNonblocking,
            HostOpV1::NetSendNonblocking,
            HostOpV1::NetDatagramSendToNonblocking,
            HostOpV1::NetDatagramReceiveFromNonblocking,
            HostOpV1::ReadinessRearm,
            HostOpV1::EventCounterAdd,
            HostOpV1::EventCounterTake,
            HostOpV1::MonotonicTimerArm,
            HostOpV1::MonotonicTimerDisarm,
            HostOpV1::MonotonicTimerTake,
            HostOpV1::SignalClaimTake,
            HostOpV1::BufferThaw,
        ];
        let classified = HostOpV1::ALL
            .into_iter()
            .filter(|operation| {
                !matches!(
                    operation.resource_admission_requirement(),
                    ResourceAdmissionRequirementV1::None
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(classified, expected);
        for operation in classified {
            assert!(
                HOST_EFFECT_ABI_V1_CATALOG
                    .iter()
                    .any(|row| row.1 == operation as u16),
                "resource-admitted operation {operation:?} is absent from ABI-R3"
            );
        }
        assert_eq!(
            HostOpV1::ResourceRelease.resource_admission_requirement(),
            ResourceAdmissionRequirementV1::None,
            "revocation must not prevent settlement"
        );
        assert_eq!(
            HostOpV1::BufferAllocate.resource_admission_requirement(),
            ResourceAdmissionRequirementV1::None,
            "a fresh ambient buffer has no acquiring capability"
        );
        assert_eq!(
            HostOpV1::MappingAllocate.resource_admission_requirement(),
            ResourceAdmissionRequirementV1::None,
            "a fresh ambient anonymous mapping has no acquiring capability"
        );
    }

    /// Promise class: durable capability invariant (spec 38 §1.12).
    ///
    /// MEASURED: at the dispatcher, under both symlink policies and with
    /// `AUTH_READ_ONLY`, the answer to `FsReadLink` and the calls that reach the
    /// backend, for a grant with the metadata right alone, with every right, and with
    /// every right but that one. CLAIMED: reading a link's text needs the metadata
    /// right and no other. THE GAP: the backend is a recorder;
    /// `the_text_of_a_link_needs_no_other_right_and_no_trusted_owner` in `abi_v1`
    /// reads a real link.
    #[test]
    fn a_link_text_needs_the_metadata_right_alone() {
        use crate::{RightSet, SymlinkPolicy};
        let request = CanonicalRequestV1::FsReadLink {
            path: b"link".to_vec(),
        };
        let text = CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(b"text".to_vec()));
        let all_but_metadata =
            RightSet::from_bits(RightSet::ALL.bits() & !RightSet::METADATA.bits());
        let refused = CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
            operation: HostOpV1::FsReadLink,
            relative_path: b"link".to_vec(),
            cause: FileErrorCauseV1::Capability(CapabilityDeniedV1::RightNotHeld {
                operation: FsCapabilityOperationV1::ReadLink,
                held_rights: all_but_metadata.bits(),
            }),
        }));
        for policy in [SymlinkPolicy::NoFollow, SymlinkPolicy::FollowWithinScope] {
            for (rights, expected, calls) in [
                (RightSet::METADATA, &text, vec![HostOpV1::FsReadLink]),
                (RightSet::ALL, &text, vec![HostOpV1::FsReadLink]),
                (all_but_metadata, &refused, vec![]),
            ] {
                let mut revocation = RevocationDomain::default();
                let mut capabilities = CapabilityTableV1::default();
                let token = capabilities.insert(CapabilityGrantV1::mint_root(
                    CapabilityTraceIdentity("test:link-text".to_string()),
                    crate::Cap::mint_scoped(
                        crate::AUTH_READ_ONLY,
                        "FS",
                        crate::FsScope::root(
                            rights,
                            crate::FsHandle::Virtual(0),
                            crate::FsIdentity::Virtual(0),
                            policy,
                        ),
                    ),
                    &mut revocation,
                ));
                let mut backend = AllOpsBackend::default();
                let reply = dispatch_host_op_v1(
                    &mut backend,
                    &capabilities,
                    &revocation,
                    &mut ResourceTableV1::default(),
                    HostOpV1::FsReadLink,
                    Some(token),
                    ResourceInputsV1::None,
                    &request,
                )
                .unwrap();
                assert_eq!(&reply.outcome, expected, "{policy:?}, {rights:?}");
                assert_eq!(backend.0, calls, "{policy:?}, {rights:?}");
            }
        }
    }

    /// Promise class: durable capability invariant (spec 38 §1.12).
    ///
    /// MEASURED: at the dispatcher, the answer to a request for the times of an entry and
    /// the calls that reach the backend, for a grant with the write right alone, with every
    /// right but that to change a mode, with every right but the write right, with partial
    /// authority, and without any right; for a time of each kind, and for one out of range
    /// in each of the two places. CLAIMED: the write right is needed and enough, and a time
    /// out of range is refused before any right is looked at. THE GAP: the backend is a
    /// recorder; no time is set.
    #[test]
    fn setting_times_needs_the_write_right_alone() {
        use crate::FileTimeV1::{At, Now, OutOfRange, Unchanged};
        use crate::RightSet;
        let operation = HostOpV1::FsSetTimes;
        let set = CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit);
        let refused = |cause| {
            CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                operation,
                relative_path: b"f".to_vec(),
                cause,
            }))
        };
        let without = |right: RightSet| RightSet::from_bits(RightSet::ALL.bits() & !right.bits());
        let not_held = |rights: RightSet| {
            refused(FileErrorCauseV1::Capability(
                CapabilityDeniedV1::RightNotHeld {
                    operation: FsCapabilityOperationV1::SetTimes,
                    held_rights: rights.bits(),
                },
            ))
        };
        let given = At {
            seconds: -1,
            nanoseconds: 999_999_999,
        };
        let insufficient = CapabilityDeniedV1::AuthorityInsufficient;
        let invalid = FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput);
        for (rights, authority, times, answer) in [
            (RightSet::WRITE, crate::AUTH_FULL_ACCESS, [given, Now], set.clone()),
            (
                without(RightSet::CHANGE_MODE),
                crate::AUTH_FULL_ACCESS,
                [Unchanged, given],
                set,
            ),
            (
                without(RightSet::WRITE),
                crate::AUTH_FULL_ACCESS,
                [Now, Now],
                not_held(without(RightSet::WRITE)),
            ),
            (
                RightSet::ALL,
                crate::AUTH_READ_ONLY,
                [Now, Now],
                refused(FileErrorCauseV1::Capability(insufficient)),
            ),
            (
                RightSet::NONE,
                crate::AUTH_FULL_ACCESS,
                [OutOfRange, Now],
                refused(invalid.clone()),
            ),
            (
                RightSet::NONE,
                crate::AUTH_FULL_ACCESS,
                [Unchanged, OutOfRange],
                refused(invalid),
            ),
        ] {
            let request = CanonicalRequestV1::FsSetTimes {
                path: b"f".to_vec(),
                accessed: times[0],
                modified: times[1],
                entry: false,
            };
            let (outcome, calls) = answer_of_a_grant(rights, authority, operation, &request);
            assert_eq!(outcome, answer, "{rights:?} {authority:?} {times:?}");
            let reached = matches!(answer, CanonicalOutcomeV1::Success(_));
            assert_eq!(calls.len(), usize::from(reached), "{rights:?} {times:?}");
        }
    }

    /// Promise class: durable capability invariant (spec 38 §1.12).
    ///
    /// MEASURED: at the dispatcher, the answer to a request for an owner and a group and
    /// the calls that reach the backend, for a grant with the change-owner right alone,
    /// with every right, with every right but that one, with partial authority, and
    /// without any right; for a number and none in each of the two places, and for one out
    /// of range in each. CLAIMED: this right is needed and enough, and a number out of
    /// range is refused before any right is looked at. THE GAP: the backend is a recorder;
    /// no owner is changed.
    #[test]
    fn changing_an_owner_needs_the_change_owner_right_alone() {
        use crate::OwnerNumberV1::{Number, OutOfRange, Unchanged};
        use crate::RightSet;
        let one = Number(crate::OwnerIdV1::new(1).unwrap());
        let operation = HostOpV1::FsChangeOwner;
        let changed = CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit);
        let refused = |cause| {
            CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                operation,
                relative_path: b"f".to_vec(),
                cause,
            }))
        };
        let all_but_this = RightSet::from_bits(
            RightSet::ALL.union(RightSet::EXECUTE).bits() & !RightSet::CHANGE_OWNER.bits(),
        );
        let not_held = refused(FileErrorCauseV1::Capability(
            CapabilityDeniedV1::RightNotHeld {
                operation: FsCapabilityOperationV1::ChangeOwner,
                held_rights: 0xff,
            },
        ));
        let insufficient = CapabilityDeniedV1::AuthorityInsufficient;
        let invalid = refused(FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput));
        for (rights, authority, numbers, answer) in [
            (
                RightSet::CHANGE_OWNER,
                crate::AUTH_FULL_ACCESS,
                [one, Unchanged],
                changed.clone(),
            ),
            (
                RightSet::ALL,
                crate::AUTH_FULL_ACCESS,
                [Unchanged, one],
                changed,
            ),
            (
                all_but_this,
                crate::AUTH_FULL_ACCESS,
                [Unchanged, Unchanged],
                not_held,
            ),
            (
                RightSet::ALL,
                crate::AUTH_READ_ONLY,
                [Unchanged, Unchanged],
                refused(FileErrorCauseV1::Capability(insufficient)),
            ),
            (
                RightSet::NONE,
                crate::AUTH_FULL_ACCESS,
                [OutOfRange, Unchanged],
                invalid.clone(),
            ),
            (
                RightSet::NONE,
                crate::AUTH_FULL_ACCESS,
                [one, OutOfRange],
                invalid,
            ),
        ] {
            let request = CanonicalRequestV1::FsChangeOwner {
                path: b"f".to_vec(),
                owner: numbers[0],
                group: numbers[1],
                entry: false,
            };
            let (outcome, calls) = answer_of_a_grant(rights, authority, operation, &request);
            assert_eq!(outcome, answer, "{rights:?} {authority:?} {numbers:?}");
            let reached = matches!(answer, CanonicalOutcomeV1::Success(_));
            assert_eq!(calls.len(), usize::from(reached), "{rights:?} {numbers:?}");
        }
    }

    /// Promise class: durable capability invariant (spec 38 §1.12).
    ///
    /// MEASURED: at the dispatcher, the answer to each request that makes a link and
    /// the calls that reach the backend, for a grant with exactly the rights of the
    /// operation, with every right, with every right but one of them, once for each,
    /// and with every right but only partial authority. CLAIMED: a symbolic link needs
    /// the right to create, and a hard link those to read, to write and to create,
    /// because its second name passes on both the reading and the writing.
    /// THE GAP: the backend is a recorder; no link is made.
    #[test]
    fn making_a_link_needs_exactly_its_rights() {
        use crate::RightSet;
        let symbolic = CanonicalRequestV1::FsCreateSymbolicLink {
            text: b"text".to_vec(),
            path: b"new".to_vec(),
        };
        let hard = CanonicalRequestV1::FsCreateHardLink {
            existing: b"old".to_vec(),
            path: b"new".to_vec(),
        };
        let made = CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit);
        for (operation, request, asked, named, needed) in [
            (
                HostOpV1::FsCreateSymbolicLink,
                symbolic,
                FsCapabilityOperationV1::CreateSymbolicLink,
                "new",
                vec![RightSet::CREATE],
            ),
            (
                HostOpV1::FsCreateHardLink,
                hard,
                FsCapabilityOperationV1::CreateHardLink,
                "old",
                vec![RightSet::READ, RightSet::WRITE, RightSet::CREATE],
            ),
        ] {
            let refused = |cause| {
                CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                    operation,
                    relative_path: named.as_bytes().to_vec(),
                    cause: FileErrorCauseV1::Capability(cause),
                }))
            };
            let exactly = needed
                .iter()
                .fold(RightSet::NONE, |rights, right| rights.union(*right));
            let mut rows = vec![
                (exactly, crate::AUTH_FULL_ACCESS, made.clone(), vec![operation]),
                (RightSet::ALL, crate::AUTH_FULL_ACCESS, made.clone(), vec![operation]),
                (
                    RightSet::ALL,
                    crate::AUTH_READ_ONLY,
                    refused(CapabilityDeniedV1::AuthorityInsufficient),
                    vec![],
                ),
            ];
            for right in &needed {
                let rights = RightSet::from_bits(RightSet::ALL.bits() & !right.bits());
                let cause = CapabilityDeniedV1::RightNotHeld {
                    operation: asked,
                    held_rights: rights.bits(),
                };
                rows.push((rights, crate::AUTH_FULL_ACCESS, refused(cause), vec![]));
            }
            for (rights, authority, expected, calls) in rows {
                let (outcome, reached) = answer_of_a_grant(rights, authority, operation, &request);
                assert_eq!(outcome, expected, "{operation:?}, {rights:?}, {authority:?}");
                assert_eq!(reached, calls, "{operation:?}, {rights:?}, {authority:?}");
            }
        }
    }

    /// What the dispatcher answers a grant with these rights, and which calls reach
    /// the backend.
    fn answer_of_a_grant(
        rights: crate::RightSet,
        authority: crate::Authority,
        operation: HostOpV1,
        request: &CanonicalRequestV1,
    ) -> (CanonicalOutcomeV1, Vec<HostOpV1>) {
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let scope = crate::FsScope::root(
            rights,
            crate::FsHandle::Virtual(0),
            crate::FsIdentity::Virtual(0),
            crate::SymlinkPolicy::NoFollow,
        );
        let token = capabilities.insert(CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("test:make-a-link".to_string()),
            crate::Cap::mint_scoped(authority, "FS", scope),
            &mut revocation,
        ));
        let mut backend = AllOpsBackend::default();
        let reply = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut ResourceTableV1::default(),
            operation,
            (!operation.is_ambient()).then_some(token),
            ResourceInputsV1::None,
            request,
        )
        .unwrap();
        (reply.outcome, backend.0)
    }

    /// Promise class: durable invariant (spec 38 §1.17).
    ///
    /// MEASURED: at the dispatcher both lanes share, the answer to a number beyond 32
    /// bits and to a name with a zero octet, and which calls
    /// reach the backend; and beside them the greatest number and an empty name. CLAIMED:
    /// what no account can have is no account, and the database is not asked for it.
    /// THE GAP: that each lane gives a number it cannot hold as the greatest one of 64
    /// bits is seen in `ken-cli`.
    #[test]
    fn no_one_is_asked_for_an_account_that_cannot_be() {
        use crate::AccountKeyV1::{Name, Number};
        let ask = |request: CanonicalRequestV1, operation| {
            answer_of_a_grant(crate::RightSet::NONE, crate::AUTH_NO_ACCESS, operation, &request)
        };
        let none = |reply| CanonicalOutcomeV1::Success(reply);
        for account in [Number(1 << 32), Number(u64::MAX), Name(b"root\0".to_vec())] {
            let user = CanonicalRequestV1::SystemUser { account: account.clone() };
            let answer = (none(CanonicalReplyV1::UserAccount(None)), vec![]);
            assert_eq!(ask(user, HostOpV1::SystemUser), answer);
            let group = CanonicalRequestV1::SystemGroup { account };
            let answer = (none(CanonicalReplyV1::GroupAccount(None)), vec![]);
            assert_eq!(ask(group, HostOpV1::SystemGroup), answer);
        }
        for (name, asked) in [(&b"root\0x"[..], 0), (b"", 1), (b"\xff", 1)] {
            let request = CanonicalRequestV1::SystemUserGroups { name: name.to_vec() };
            let (_, calls) = ask(request, HostOpV1::SystemUserGroups);
            assert_eq!(calls, vec![HostOpV1::SystemUserGroups; asked], "{name:?}");
        }
        for account in [Number(u32::MAX.into()), Name(Vec::new())] {
            let user = CanonicalRequestV1::SystemUser { account: account.clone() };
            assert_eq!(ask(user, HostOpV1::SystemUser).1, [HostOpV1::SystemUser]);
            let group = CanonicalRequestV1::SystemGroup { account };
            assert_eq!(ask(group, HostOpV1::SystemGroup).1, [HostOpV1::SystemGroup]);
        }
    }

    /// Promise class: durable invariant (spec 38 §1.12).
    ///
    /// MEASURED: the answer to a symbolic link whose text has a zero octet, with and
    /// without the right to create, and that no call reaches the backend. CLAIMED: the
    /// right is asked first, and such a text is refused before any walk.
    /// THE GAP: a host that is called directly has its own refusal.
    #[test]
    fn a_link_text_with_a_zero_octet_reaches_no_host() {
        let operation = HostOpV1::FsCreateSymbolicLink;
        let request = CanonicalRequestV1::FsCreateSymbolicLink {
            text: b"a\0b".to_vec(),
            path: b"new".to_vec(),
        };
        for (rights, cause) in [
            (
                crate::RightSet::CREATE,
                FileErrorCauseV1::Io(IoErrorIdentityV1::InvalidInput),
            ),
            (
                crate::RightSet::READ,
                FileErrorCauseV1::Capability(CapabilityDeniedV1::RightNotHeld {
                    operation: FsCapabilityOperationV1::CreateSymbolicLink,
                    held_rights: crate::RightSet::READ.bits(),
                }),
            ),
        ] {
            let (outcome, reached) =
                answer_of_a_grant(rights, crate::AUTH_FULL_ACCESS, operation, &request);
            let refused = SemanticErrorV1::File(FileErrorIdentityV1 {
                operation,
                relative_path: b"new".to_vec(),
                cause,
            });
            assert_eq!(outcome, CanonicalOutcomeV1::Error(refused), "{rights:?}");
            assert_eq!(reached, [], "{rights:?}");
        }
    }

    /// Promise class: durable discriminator. MEASURED: two otherwise-identical
    /// ReadFile requests flip only at admission: revoke-first yields the exact
    /// Revoked file cause with no backend visit, while admit-first returns real
    /// bytes and remains unchanged after revoke. Live insufficient, malformed,
    /// and host-I/O neighbours retain distinct causes. CLAIMED: admission is
    /// the path-side revocation linearization point. THE GAP: concurrent leases
    /// and resource settlement are reserved for PX12 and D2 respectively.
    #[test]
    fn revoked_path_admission_is_distinct_and_preserves_an_admitted_result() {
        let request = CanonicalRequestV1::FsReadFile {
            path: b"shared".to_vec(),
        };

        let (mut live_revocation, live_capabilities, live_token) =
            read_grant_fixture(crate::AUTH_READ_ONLY);
        let mut live_backend = AllOpsBackend::default();
        let live = dispatch_host_op_v1(
            &mut live_backend,
            &live_capabilities,
            &live_revocation,
            &mut ResourceTableV1::default(),
            HostOpV1::FsReadFile,
            Some(live_token),
            ResourceInputsV1::None,
            &request,
        )
        .unwrap();
        assert!(live_capabilities
            .resolve(live_token)
            .unwrap()
            .revoke(&mut live_revocation));
        assert_eq!(
            live.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(Vec::new()))
        );
        assert_eq!(live_backend.0, vec![HostOpV1::FsReadFile]);

        // Current dispatch is synchronous, so this isolates its exact segment:
        // acquire through the same `admit` call, revoke before the backend
        // returns, then finish under the already-minted lease without a second
        // liveness check or result rewrite.
        let (mut admitted_domain, admitted_capabilities, admitted_token) =
            read_grant_fixture(crate::AUTH_READ_ONLY);
        let admitted_grant = admitted_capabilities.resolve(admitted_token).unwrap();
        let _lease = admitted_domain
            .admit(admitted_grant.revocation_node)
            .expect("live ancestry admits the operation");
        assert!(admitted_grant.revoke(&mut admitted_domain));
        let mut admitted_backend = AllOpsBackend::default();
        let admitted_result = admitted_backend
            .fs_read_file(admitted_grant, b"shared")
            .expect("an admitted operation reports its real result");
        assert_eq!(admitted_result, Vec::<u8>::new());
        assert_eq!(admitted_backend.0, vec![HostOpV1::FsReadFile]);

        let (mut revoked_domain, revoked_capabilities, revoked_token) =
            read_grant_fixture(crate::AUTH_READ_ONLY);
        assert!(revoked_capabilities
            .resolve(revoked_token)
            .unwrap()
            .revoke(&mut revoked_domain));
        let mut revoked_backend = AllOpsBackend::default();
        let revoked = dispatch_host_op_v1(
            &mut revoked_backend,
            &revoked_capabilities,
            &revoked_domain,
            &mut ResourceTableV1::default(),
            HostOpV1::FsReadFile,
            Some(revoked_token),
            ResourceInputsV1::None,
            &request,
        )
        .unwrap();
        assert_eq!(
            revoked.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                operation: HostOpV1::FsReadFile,
                relative_path: b"shared".to_vec(),
                cause: FileErrorCauseV1::Io(IoErrorIdentityV1::Revoked),
            }))
        );
        assert!(
            revoked_backend.0.is_empty(),
            "revoke-before-admission must not visit the backend"
        );

        let (insufficient_domain, insufficient_capabilities, insufficient_token) =
            read_grant_fixture(crate::AUTH_NO_ACCESS);
        let insufficient = dispatch_host_op_v1(
            &mut AllOpsBackend::default(),
            &insufficient_capabilities,
            &insufficient_domain,
            &mut ResourceTableV1::default(),
            HostOpV1::FsReadFile,
            Some(insufficient_token),
            ResourceInputsV1::None,
            &request,
        )
        .unwrap();
        assert!(matches!(
            insufficient.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                cause: FileErrorCauseV1::Capability(CapabilityDeniedV1::RightNotHeld { .. }),
                ..
            }))
        ));

        let malformed = dispatch_host_op_v1(
            &mut AllOpsBackend::default(),
            &CapabilityTableV1::default(),
            &RevocationDomain::default(),
            &mut ResourceTableV1::default(),
            HostOpV1::FsReadFile,
            Some(CapabilityTokenV1::from_erased_identity(u64::MAX)),
            ResourceInputsV1::None,
            &request,
        )
        .unwrap();
        assert!(matches!(
            malformed.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                cause: FileErrorCauseV1::Capability(CapabilityDeniedV1::MalformedCapability),
                ..
            }))
        ));

        let (io_domain, io_capabilities, io_token) = read_grant_fixture(crate::AUTH_READ_ONLY);
        let mut io_backend = ReadFailureBackend::default();
        let io_failure = dispatch_host_op_v1(
            &mut io_backend,
            &io_capabilities,
            &io_domain,
            &mut ResourceTableV1::default(),
            HostOpV1::FsReadFile,
            Some(io_token),
            ResourceInputsV1::None,
            &request,
        )
        .unwrap();
        assert!(matches!(
            io_failure.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                cause: FileErrorCauseV1::Io(IoErrorIdentityV1::NotFound),
                ..
            }))
        ));
        assert_eq!(io_backend.calls, 1);
    }

    #[test]
    fn all_pre_resource_operations_share_one_semantic_dispatch() {
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let token = capabilities.insert(CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("test:all".to_string()),
            crate::Cap::mint_scoped(
                crate::AUTH_FULL_ACCESS,
                "FS",
                crate::FsScope::root(
                    crate::RightSet::ALL.union(crate::RightSet::EXECUTE),
                    crate::FsHandle::Virtual(0),
                    crate::FsIdentity::Virtual(0),
                    crate::SymlinkPolicy::NoFollow,
                ),
            ),
            &mut revocation,
        ));
        let requests = [
            (
                HostOpV1::ConsoleRead,
                CanonicalRequestV1::ConsoleRead {
                    stream: ConsoleStreamV1::Stdin,
                    limit: 1,
                },
            ),
            (
                HostOpV1::ConsoleWrite,
                CanonicalRequestV1::ConsoleWrite {
                    stream: ConsoleStreamV1::Stdout,
                    bytes: vec![],
                },
            ),
            (
                HostOpV1::ConsoleFlush,
                CanonicalRequestV1::ConsoleFlush {
                    stream: ConsoleStreamV1::Stdout,
                },
            ),
            (
                HostOpV1::ConsoleIsTerminal,
                CanonicalRequestV1::ConsoleIsTerminal {
                    stream: ConsoleStreamV1::Stdout,
                },
            ),
            (HostOpV1::ClockWallNow, CanonicalRequestV1::ClockWallNow),
            (
                HostOpV1::ClockMonotonicNow,
                CanonicalRequestV1::ClockMonotonicNow,
            ),
            (
                HostOpV1::ClockSleepUntil,
                CanonicalRequestV1::ClockSleepUntil { deadline: 0 },
            ),
            (
                HostOpV1::FsReadFile,
                CanonicalRequestV1::FsReadFile {
                    path: b"a".to_vec(),
                },
            ),
            (
                HostOpV1::FsWriteFile,
                CanonicalRequestV1::FsWriteFile {
                    path: b"a".to_vec(),
                    create_policy: CreatePolicyV1::CreateNew,
                    bytes: vec![],
                },
            ),
            (
                HostOpV1::FsAppendFile,
                CanonicalRequestV1::FsAppendFile {
                    path: b"a".to_vec(),
                    bytes: vec![],
                },
            ),
            (
                HostOpV1::FsMetadata,
                CanonicalRequestV1::FsMetadata {
                    path: b"a".to_vec(),
                },
            ),
            (
                HostOpV1::FsCreateDirectory,
                CanonicalRequestV1::FsCreateDirectory {
                    path: b"a".to_vec(),
                    private: false,
                },
            ),
            (
                HostOpV1::FsRemoveFile,
                CanonicalRequestV1::FsRemoveFile {
                    path: b"a".to_vec(),
                },
            ),
            (
                HostOpV1::FsRemoveDirectory,
                CanonicalRequestV1::FsRemoveDirectory {
                    recursive: false,
                    path: b"a".to_vec(),
                },
            ),
            (
                HostOpV1::FsRename,
                CanonicalRequestV1::FsRename {
                    source: b"a".to_vec(),
                    destination: b"b".to_vec(),
                },
            ),
            (
                HostOpV1::FsChangeMode,
                CanonicalRequestV1::FsChangeMode {
                    path: b"a".to_vec(),
                    mode: 0o640,
                    entry: false,
                },
            ),
            (
                HostOpV1::FsReadLink,
                CanonicalRequestV1::FsReadLink {
                    path: b"a".to_vec(),
                },
            ),
            (
                HostOpV1::FsCreateSymbolicLink,
                CanonicalRequestV1::FsCreateSymbolicLink {
                    text: b"a".to_vec(),
                    path: b"b".to_vec(),
                },
            ),
            (
                HostOpV1::FsCreateHardLink,
                CanonicalRequestV1::FsCreateHardLink {
                    existing: b"a".to_vec(),
                    path: b"b".to_vec(),
                },
            ),
            (
                HostOpV1::FsSetTimes,
                CanonicalRequestV1::FsSetTimes {
                    path: b"a".to_vec(),
                    accessed: crate::FileTimeV1::Unchanged,
                    modified: crate::FileTimeV1::Now,
                    entry: false,
                },
            ),
            (
                HostOpV1::FsChangeOwner,
                CanonicalRequestV1::FsChangeOwner {
                    path: b"a".to_vec(),
                    owner: crate::OwnerNumberV1::Unchanged,
                    group: crate::OwnerNumberV1::of(Some(Some(1))),
                    entry: false,
                },
            ),
            (
                HostOpV1::FsEnterDirectory,
                CanonicalRequestV1::FsEnterDirectory {
                    path: b"a".to_vec(),
                    entry: true,
                },
            ),
            (
                HostOpV1::EntropyRandomBytes,
                CanonicalRequestV1::EntropyRandomBytes { count: 8 },
            ),
            (
                HostOpV1::ProcessChangeNiceness,
                CanonicalRequestV1::ProcessChangeNiceness {
                    change: crate::NicenessChangeV1::of(false, 3).unwrap(),
                },
            ),
            (HostOpV1::SystemNames, CanonicalRequestV1::SystemNames),
            (HostOpV1::SystemProcessors, CanonicalRequestV1::SystemProcessors),
            (HostOpV1::SystemIdentity, CanonicalRequestV1::SystemIdentity),
            (
                HostOpV1::SystemUser,
                CanonicalRequestV1::SystemUser { account: crate::AccountKeyV1::Number(0) },
            ),
            (
                HostOpV1::SystemGroup,
                CanonicalRequestV1::SystemGroup {
                    account: crate::AccountKeyV1::Name(b"a".to_vec()),
                },
            ),
            (
                HostOpV1::SystemUserGroups,
                CanonicalRequestV1::SystemUserGroups { name: b"a".to_vec() },
            ),
            (HostOpV1::SystemNiceness, CanonicalRequestV1::SystemNiceness),
        ];
        // The explicit request inventory is independent of HostOpV1::ALL.
        // A newly native-tested pre-resource operation must gain a request
        // here rather than entering the expected set by enumeration alone.
        let requested = requests.iter().map(|(operation, _)| *operation).collect::<Vec<_>>();
        let mut backend = AllOpsBackend::default();
        let mut resources = ResourceTableV1::default();
        for (operation, request) in requests {
            let capability = (!operation.is_ambient()).then_some(token);
            dispatch_host_op_v1_for_promotion_evidence(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                capability,
                ResourceInputsV1::None,
                &request,
            )
            .unwrap();
        }
        const RESOURCE_BEARING: &[HostOpV1] = &[
            HostOpV1::FsOpenDirectory,
            HostOpV1::FsReadDirectoryBatch,
            HostOpV1::FsOpen,
            HostOpV1::FsOpenStandardStream,
            HostOpV1::FsHandleMetadata,
            HostOpV1::FsReadAt,
            HostOpV1::FsWriteAt,
            HostOpV1::FsReadNext,
            HostOpV1::FsWriteNext,
            HostOpV1::FsSetLength,
            HostOpV1::FsSync,
            HostOpV1::ResourceRelease,
            HostOpV1::BufferAllocate,
            HostOpV1::BufferFreeze,
            HostOpV1::MappingAllocate,
            HostOpV1::MappingReadView,
            HostOpV1::MappingWriteView,
            HostOpV1::MappingAcquireFile,
            HostOpV1::ReadinessOpen,
            HostOpV1::ReadinessRegister,
            HostOpV1::ReadinessDeregister,
            HostOpV1::ReadinessWait,
            HostOpV1::NetAcceptNonblocking,
            HostOpV1::NetReceiveNonblocking,
            HostOpV1::NetSendNonblocking,
            HostOpV1::NetDatagramSendToNonblocking,
            HostOpV1::NetDatagramReceiveFromNonblocking,
            HostOpV1::ReadinessRearm,
            HostOpV1::EventCounterOpen,
            HostOpV1::EventCounterAdd,
            HostOpV1::EventCounterTake,
            HostOpV1::MonotonicTimerOpen,
            HostOpV1::MonotonicTimerArm,
            HostOpV1::MonotonicTimerDisarm,
            HostOpV1::MonotonicTimerTake,
            HostOpV1::SignalClaimOpen,
            HostOpV1::SignalClaimTake,
            HostOpV1::BufferThaw,
        ];
        let px10_process = [
            HostOpV1::ResourceStreamRead,
            HostOpV1::ResourceStreamWrite,
            HostOpV1::ProcessPlanOpen,
            HostOpV1::ProcessPlanPush,
            HostOpV1::ProcessSpawn,
            HostOpV1::ProcessTakePipe,
            HostOpV1::ProcessWait,
            HostOpV1::ProcessSignal,
        ];
        // PX11's socket operations acquire or borrow SocketListener,
        // SocketStream and SocketDatagram resources, so none is a
        // pre-resource operation; the option families are among them.
        let px11_net = [
            HostOpV1::NetListen,
            HostOpV1::NetAccept,
            HostOpV1::NetConnect,
            HostOpV1::NetReceive,
            HostOpV1::NetSend,
            HostOpV1::NetShutdown,
            HostOpV1::NetLocalAddress,
            HostOpV1::NetDatagramBind,
            HostOpV1::NetDatagramSendTo,
            HostOpV1::NetDatagramReceiveFrom,
            HostOpV1::NetDatagramLocalAddress,
            HostOpV1::NetListenReusable,
            HostOpV1::NetStreamOptionSet,
            HostOpV1::NetStreamOptionGet,
        ];
        // Spec 38 §1.13.3: resolution is answered from the grant's table in
        // dispatch with no backend leaf, so this backend never records it;
        // px11_resolver_tests measure its dispatch.
        let px11_resolve = [HostOpV1::ResolveName];
        let pre_resource = HostOpV1::ALL
            .into_iter()
            .filter(|operation| {
                !RESOURCE_BEARING.contains(operation)
                    && !px10_process.contains(operation)
                    && !px11_net.contains(operation)
                    && !px11_resolve.contains(operation)
            })
            .collect::<Vec<_>>();
        assert_eq!(backend.0, requested, "every listed request uses the shared dispatch");
        assert_eq!(requested, pre_resource,
            "the explicit requests cover the pre-resource inventory apart from the process plan");
    }

    /// ABI-S3 AC-4. The two halves are not equally load-bearing.
    ///
    /// "two requests do not return identical bytes" passes for a userspace
    /// PRNG too, so it cannot on its own establish the D3 trust boundary. The
    /// half that matters is the second: when the secure source is
    /// UNAVAILABLE, the operation must report unavailable and return no bytes
    /// -- never a substitute, a cached weak source, or a silent downgrade.
    #[test]
    fn ac4_entropy_reports_unavailable_rather_than_supplying_bytes_from_elsewhere() {
        let revocation = RevocationDomain::default();
        let capabilities = CapabilityTableV1::default();

        let dispatch = |source: EntropySource, count: u64| {
            let mut backend = AllOpsBackend(Vec::new(), source);
            let mut resources = ResourceTableV1::default();
            dispatch_host_op_v1_for_promotion_evidence(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::EntropyRandomBytes,
                None,
                ResourceInputsV1::None,
                &CanonicalRequestV1::EntropyRandomBytes { count },
            )
            .expect("entropy dispatch is total")
            .outcome
        };

        // Weak half, recorded for completeness: distinct requests differ.
        let CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(eight)) =
            dispatch(EntropySource::Wired, 8)
        else {
            panic!("a wired kernel source yields bytes");
        };
        let CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(four)) =
            dispatch(EntropySource::Wired, 4)
        else {
            panic!("a wired kernel source yields bytes");
        };
        assert_ne!(eight, four);

        // THE LOAD-BEARING HALF: an unavailable source reports unavailable and
        // yields no bytes at all.
        let unavailable = dispatch(EntropySource::Unavailable, 8);
        assert!(
            matches!(
                unavailable,
                CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Unsupported))
            ),
            "an unavailable secure source must report unavailable, got {unavailable:?}"
        );
        assert!(
            !matches!(unavailable, CanonicalOutcomeV1::Success(_)),
            "an unavailable secure source must not return bytes from anywhere else"
        );

        // D3 also bounds the requested byte count: an over-large request is
        // refused rather than truncated, so a caller never silently receives
        // fewer bytes than it asked for.
        assert!(matches!(
            dispatch(EntropySource::Wired, MAX_ENTROPY_REQUEST_BYTES_V1 + 1),
            CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput))
        ));
        assert!(matches!(
            dispatch(EntropySource::Wired, MAX_ENTROPY_REQUEST_BYTES_V1),
            CanonicalOutcomeV1::Success(_)
        ));
    }

    /// ABI-S3 AC-3c, host half. Entropy is ambient AT DISPATCH: no capability
    /// token appears in the host request, and no ProgramCaps/EntropyCap field
    /// gates it.
    ///
    /// MEASURED: the entropy operation dispatches successfully with NO
    /// capability token, its probed C record is exactly one u64 (the count),
    /// and its wire image is exactly a tag plus that count.
    /// CLAIMED: nothing capability-shaped rides the entropy request.
    /// THE GAP: "dispatch succeeded without a token" is only meaningful if the
    /// dispatcher can refuse for want of a token at all -- so the positive
    /// control below withholds the token from an operation that DOES require
    /// one and shows it is denied.
    ///
    /// The other half of AC-3c -- that Entropy is VISIBLE in the program
    /// effect row -- is not observable from this crate and is discharged by
    /// ken-elaborator's abi_s3_entropy_effect_row test. Both halves are
    /// required: showing only this one is compatible with a hidden ambient
    /// read, which the ruling forbids.
    #[test]
    fn ac3c_entropy_needs_no_capability_token_while_a_gated_op_still_does() {
        let revocation = RevocationDomain::default();
        let capabilities = CapabilityTableV1::default();
        let dispatch = |operation, request: &CanonicalRequestV1| {
            let mut backend = AllOpsBackend::default();
            let mut resources = ResourceTableV1::default();
            dispatch_host_op_v1_for_promotion_evidence(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                // No capability token supplied, for either operation.
                None,
                ResourceInputsV1::None,
                request,
            )
            .expect("dispatch is total")
            .outcome
        };

        // Entropy carries no token and is served.
        assert!(
            matches!(
                dispatch(
                    HostOpV1::EntropyRandomBytes,
                    &CanonicalRequestV1::EntropyRandomBytes { count: 8 },
                ),
                CanonicalOutcomeV1::Success(_)
            ),
            "entropy is ambient at dispatch and must need no capability token"
        );

        // POSITIVE CONTROL -- the dispatcher CAN refuse for want of a token, so
        // the success above is evidence about entropy rather than about a
        // dispatcher that never checks.
        let gated = dispatch(
            HostOpV1::FsReadFile,
            &CanonicalRequestV1::FsReadFile {
                path: b"a".to_vec(),
            },
        );
        assert!(
            !matches!(gated, CanonicalOutcomeV1::Success(_)),
            "a capability-gated operation must be refused without a token, \
             otherwise the entropy result proves nothing; got {gated:?}"
        );

        // Entropy is in the ambient class, the same class the wall clock is in.
        assert!(HostOpV1::EntropyRandomBytes.is_ambient());
        assert!(!HostOpV1::FsReadFile.is_ambient());

        // The request record is exactly the count: no token field rides along.
        let fact = |name: &str| {
            HOST_EFFECT_ABI_V1_FACTS
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
                .unwrap_or_else(|| panic!("probed layout fact {name}"))
        };
        assert_eq!(fact("OFFSET_EntropyRequestV1_count"), 0);
        assert_eq!(
            fact("SIZE_EntropyRequestV1"),
            8,
            "the entropy request record is exactly its count; a capability \
             token field would enlarge it"
        );
        // Control: the probe distinguishes sizes, so 8 is a reading and not a
        // constant it would report for anything.
        assert!(fact("SIZE_FsReadFileRequestV1") > fact("SIZE_EntropyRequestV1"));
    }

    /// Promise class: durable invariant (§38.1.15). The three named clock and
    /// entropy operations retain native availability. Promoting another
    /// operation leaves this green; demoting any of these three fails it.
    /// This checks catalog availability, not artifact behavior.
    #[test]
    fn clock_and_entropy_keep_native_availability() {
        for operation in [
            HostOpV1::ClockMonotonicNow,
            HostOpV1::ClockSleepUntil,
            HostOpV1::EntropyRandomBytes,
        ] {
            assert_eq!(operation.availability(), HostOpAvailabilityV1::NativeTested);
            assert!(NATIVE_TESTED_TARGETS_V1.contains(&operation));
        }
    }

    /// Durable invariant. MEASURED: the actual source reader returns exactly
    /// the contents of a finite fixture, but no bytes on a missing source or
    /// a short read. CLAIMED: no fallback or partial reply survives a source
    /// failure. THE GAP: this does not measure the quality of kernel entropy.
    #[test]
    fn kernel_entropy_source_failure_publishes_no_bytes() {
        let root = std::env::temp_dir().join(format!(
            "ken-kernel-entropy-source-{}", std::process::id(),
        ));
        std::fs::create_dir(&root).expect("fresh entropy source fixture");
        let source = root.join("source");
        let missing = kernel_entropy_from(&source, 2);
        std::fs::write(&source, [0x91]).unwrap();
        let full = kernel_entropy_from(&source, 1);
        let short = kernel_entropy_from(&source, 2);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(full, Ok(vec![0x91]));
        assert_eq!(missing, Err(IoErrorIdentityV1::Unsupported));
        assert_eq!(short, Err(IoErrorIdentityV1::Unsupported));
    }

    /// `AC-GATE` + `AC-PREDICATE`. Durable invariant. MEASURED: the executor
    /// entry refuses each production-unadmitted operation, and the gate refuses
    /// every operation under a deny-all predicate without touching the backend.
    /// CLAIMED: refusal precedes validation and dispatch.
    /// THE GAP: bypassing the helper in the public entry is observationally
    /// equivalent when all operations are admitted. P1 turns red for such a
    /// bypass once an operation is unadmitted.
    ///
    /// **The population is DERIVED from `availability()`, never named.** An
    /// eleventh unavailable operation is covered by this test with zero edits;
    /// naming even one operation here would reproduce the enumeration defect
    /// filed against `AC-AVAIL`, because a list cannot fail for a member it
    /// does not contain. That is also why `AC-NATIVE-UNTOUCHED` needs no
    /// allow-list: `NativeTested` operations are excluded by the
    /// predicate's shape rather than by an exception.
    ///
    /// **The request is the same for every operation and matches almost none of
    /// them, and that is an assertion rather than a shortcut.** The gate sits
    /// above the capability match and above request-shape validation, so an
    /// unavailable operation must be refused before anything else in the
    /// function can have an opinion. A gate that refused only well-formed
    /// requests would leave the malformed path executing.
    #[test]
    fn every_executor_unadmitted_operation_is_refused_by_the_executor_entry() {
        let capabilities = CapabilityTableV1::default();
        let revocation = RevocationDomain::default();
        let mut backend = AllOpsBackend::default();

        // P1. This population is derived and may be empty: after
        // RT-CLOCK-OP-NATIVE-PROMOTION every operation is executor-admitted.
        // It is kept so that a future unadmitted operation is covered with
        // zero edits; the mechanism is witnessed by the loop below.
        for operation in HostOpV1::ALL {
            if operation.executor_admits() {
                continue;
            }
            let mut resources = ResourceTableV1::default();
            let result = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                None,
                ResourceInputsV1::None,
                &CanonicalRequestV1::ClockMonotonicNow,
            );
            assert_eq!(
                result,
                Err(TerminalErrorV1::OperationUnavailable(operation)),
                "{operation:?} is not executor-admitted, so dispatch_host_op_v1 \
                 must refuse it before any other check"
            );
        }

        // P2. Witness the refusal mechanism independently of the production
        // population, using real operations and the same uniform request.
        let mut refused_by_gate = 0;
        for operation in HostOpV1::ALL {
            let mut resources = ResourceTableV1::default();
            let result = dispatch_host_op_v1_admitted_by(
                |_| false,
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                None,
                ResourceInputsV1::None,
                &CanonicalRequestV1::ClockMonotonicNow,
            );
            assert_eq!(
                result,
                Err(TerminalErrorV1::OperationUnavailable(operation)),
                "P2: the gate must refuse {operation:?} before validation"
            );
            refused_by_gate += 1;
        }

        // Vacuity control: P2 must witness the entire inventory.
        assert_eq!(refused_by_gate, HostOpV1::ALL.len());

        // The refusal happens ABOVE the backend, not inside it. AllOpsBackend
        // records every leaf it is asked to perform; the gate must mean it was
        // asked for none of them.
        assert!(
            backend.0.is_empty(),
            "the gate must refuse before a backend leaf runs, but the backend \
             observed {:?}",
            backend.0
        );
    }

    /// SOURCE: spec/40-runtime/45-native-backend.md §3; spec/40-runtime/42-evaluation.md §6;
    /// spec/30-surface/38-ffi-io.md §1.13.1.
    /// spec/30-surface/38-ffi-io.md §1.13.2; §1.13.3.
    /// Promise class: durable invariant plus a transition sentinel. MEASURED:
    /// over the full HostOp inventory the executor admits every NativeTested
    /// operation, and no operation is interpreter-only.
    /// CLAIMED: no native-unavailable operation gains executor admission
    /// unnoticed. THE GAP:
    /// the shared dispatcher must use executor_admits for each operation.
    /// The sentinel retires when an operation lands interpreter-first.
    #[test]
    fn executor_admits_exactly_native_tested_plus_interpreter_only_set() {
        use std::collections::BTreeSet;
        let expected_interpreter_only = BTreeSet::new();
        let interpreter_only = HostOpV1::ALL
            .into_iter()
            .filter(|op| {
                op.executor_admits()
                    && op.availability() == HostOpAvailabilityV1::RepresentedUnavailable
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(interpreter_only, expected_interpreter_only, "exact interpreter-only set");
        for op in HostOpV1::ALL {
            if op.availability() == HostOpAvailabilityV1::NativeTested {
                assert!(op.executor_admits(), "executor admission of {op:?}");
            }
        }
        for op in expected_interpreter_only {
            assert!(!NATIVE_TESTED_TARGETS_V1.contains(&op), "{op:?} is not native tested");
        }
        for op in [
            HostOpV1::NetListen,
            HostOpV1::NetAccept,
            HostOpV1::NetConnect,
            HostOpV1::NetReceive,
            HostOpV1::NetSend,
            HostOpV1::NetShutdown,
            HostOpV1::NetLocalAddress,
            HostOpV1::NetDatagramBind,
            HostOpV1::NetDatagramSendTo,
            HostOpV1::NetDatagramReceiveFrom,
            HostOpV1::NetDatagramLocalAddress,
            HostOpV1::NetListenReusable,
            HostOpV1::NetStreamOptionSet,
            HostOpV1::NetStreamOptionGet,
            HostOpV1::ResolveName,
        ] {
            assert!(NATIVE_TESTED_TARGETS_V1.contains(&op), "missing {op:?}");
            assert!(op.executor_admits(), "unavailable {op:?}");
        }
    }

    #[cfg(target_os = "linux")]
    mod socket_local_address_tests {
        use super::*;
        use crate::SocketAddressV1;
        use std::os::unix::fs::DirBuilderExt;
        use std::os::unix::net::UnixStream;
        use std::path::PathBuf;

        struct TestDir(PathBuf);

        impl TestDir {
            fn new() -> Self {
                let path = std::env::temp_dir().join(format!(
                    "ken-net-local-{}-{:?}",
                    std::process::id(),
                    std::thread::current().id()
                ));
                std::fs::DirBuilder::new()
                    .mode(0o700)
                    .create(&path)
                    .unwrap();
                Self(path)
            }
        }

        impl Drop for TestDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        struct Sockets {
            backend: RealResourceBackend,
            revocation: RevocationDomain,
            capabilities: CapabilityTableV1,
            grant: CapabilityTokenV1,
            resources: ResourceTableV1,
            jail: PathBuf,
            _dir: TestDir,
        }

        impl Sockets {
            fn new() -> Self {
                let dir = TestDir::new();
                let jail = std::fs::canonicalize(&dir.0).unwrap().join("jail");
                std::fs::create_dir(&jail).unwrap();
                let root = crate::open_root(&crate::RootPath::new(&jail).unwrap()).unwrap();
                let identity = crate::metadata(&root).unwrap().identity;
                let scope = crate::FsScope::root(
                    crate::RightSet::ALL,
                    crate::FsHandle::Posix(root.clone()),
                    crate::FsIdentity::Posix {
                        device: identity.device,
                        inode: identity.inode,
                    },
                    crate::SymlinkPolicy::NoFollow,
                );
                let mut revocation = RevocationDomain::default();
                let mut capabilities = CapabilityTableV1::default();
                let grant = capabilities.insert(CapabilityGrantV1::mint_root(
                    CapabilityTraceIdentity("net:local-address".into()),
                    crate::Cap::mint_scoped(crate::AUTH_FULL_ACCESS, "FS", scope).with_declared_net_grant(&[
                        crate::NetClassV1::Unix,
                        crate::NetClassV1::Loopback,
                    ]),
                    &mut revocation,
                ));
                Self {
                    backend: RealResourceBackend {
                        root,
                        metadata_calls: 0,
                        metadata_error: None,
                    },
                    revocation,
                    capabilities,
                    grant,
                    resources: ResourceTableV1::default(),
                    jail,
                    _dir: dir,
                }
            }

            fn unix(&self, leaf: &str) -> SocketAddressV1 {
                SocketAddressV1::Unix {
                    path: self.jail.join(leaf).into_os_string().into_encoded_bytes(),
                }
            }

            fn dispatch(
                &mut self,
                operation: HostOpV1,
                request: CanonicalRequestV1,
                target: Option<ResourceTokenV1>,
            ) -> HostDispatchReplyV1 {
                dispatch_host_op_v1(
                    &mut self.backend,
                    &self.capabilities,
                    &self.revocation,
                    &mut self.resources,
                    operation,
                    target.is_none().then_some(self.grant),
                    target.map_or(ResourceInputsV1::None, ResourceInputsV1::Target),
                    &request,
                )
                .expect("well-shaped socket request")
            }

            fn listen(&mut self, address: SocketAddressV1) -> ResourceTokenV1 {
                acquired(
                    self.dispatch(
                        HostOpV1::NetListen,
                        CanonicalRequestV1::NetListen { address },
                        None,
                    ),
                    ResourceKindV1::SocketListener,
                )
            }

            fn connect(&mut self, address: SocketAddressV1) -> ResourceTokenV1 {
                acquired(
                    self.dispatch(
                        HostOpV1::NetConnect,
                        CanonicalRequestV1::NetConnect { address },
                        None,
                    ),
                    ResourceKindV1::SocketStream,
                )
            }

            fn accept(&mut self, listener: ResourceTokenV1) -> ResourceTokenV1 {
                acquired(
                    self.dispatch(
                        HostOpV1::NetAccept,
                        CanonicalRequestV1::NetAccept,
                        Some(listener),
                    ),
                    ResourceKindV1::SocketStream,
                )
            }

            fn local_outcome(&mut self, token: ResourceTokenV1) -> CanonicalOutcomeV1 {
                self.dispatch(
                    HostOpV1::NetLocalAddress,
                    CanonicalRequestV1::NetLocalAddress,
                    Some(token),
                )
                .outcome
            }

            fn local_address(&mut self, token: ResourceTokenV1) -> SocketAddressV1 {
                let outcome = self.local_outcome(token);
                let CanonicalOutcomeV1::Success(CanonicalReplyV1::SocketAddress(address)) = outcome
                else {
                    panic!("expected a socket address reply");
                };
                address
            }
        }

        fn acquired(reply: HostDispatchReplyV1, kind: ResourceKindV1) -> ResourceTokenV1 {
            assert!(
                matches!(reply.outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired { resource_kind, .. })
                    if resource_kind == kind),
                "expected {kind:?} acquisition, got {:?}",
                reply.outcome
            );
            reply.resource_token.expect("acquisition mints a token")
        }

        /// Promise class: durable invariant. MEASURED: with both listeners and
        /// accepted streams live, each stream returns its own listener's
        /// exact input path and the reply itself reconnects. CLAIMED: accepted
        /// Unix stream readback is per listener and usable. THE GAP: this
        /// exercises the shared host dispatcher, not Ken's surface projection.
        #[test]
        fn accepted_unix_local_address_matches_each_listener_and_reconnects() {
            let mut sockets = Sockets::new();
            let expected = [sockets.unix("svc.sock"), sockets.unix("other.sock")];
            let listeners = expected.clone().map(|address| sockets.listen(address));
            let _clients = expected.clone().map(|address| sockets.connect(address));
            let streams = listeners.map(|listener| sockets.accept(listener));
            let observed = streams.map(|stream| sockets.local_address(stream));
            assert!(
                observed == expected,
                "each accepted stream must return its own listener's exact path"
            );
            for address in observed {
                sockets.connect(address);
            }
        }

        /// Promise class: durable invariant. MEASURED: the acquired client's
        /// Linux endpoint is unnamed and its host reply carries no address.
        /// CLAIMED: a connected Unix client does not publish a pathname.
        /// THE GAP: the current address type cannot represent unnamed endpoints;
        /// the reply is an I/O error, with no particular error identity pinned.
        #[test]
        fn connected_unix_local_address_is_unnamed() {
            let mut sockets = Sockets::new();
            let address = sockets.unix("svc.sock");
            sockets.listen(address.clone());
            let client = sockets.connect(address);
            let (owner, ..) = sockets
                .resources
                .typed_owner(client, ResourceKindV1::SocketStream)
                .unwrap();
            let ResourceOwnerV1::SocketStream { fd, .. } = owner else {
                unreachable!()
            };
            let client_socket = UnixStream::from(fd.try_clone().unwrap());
            assert!(client_socket.local_addr().unwrap().is_unnamed());
            assert!(
                matches!(
                    sockets.local_outcome(client),
                    CanonicalOutcomeV1::Error(SemanticErrorV1::Io(_))
                ),
                "unnamed client must return no address in the current reply type"
            );
        }

        /// Promise class: durable invariant. MEASURED: both IP families connect
        /// to the listener's assigned port and the accepted stream returns the
        /// same nonzero port and loopback octets. CLAIMED: accepted IP readback
        /// still reflects the bound endpoint. THE GAP: only loopback is tested.
        #[test]
        fn accepted_ip_local_address_keeps_os_assigned_port() {
            let mut sockets = Sockets::new();
            let ipv4 = [127, 0, 0, 1];
            let ipv6 = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
            for requested in [
                SocketAddressV1::Inet4 {
                    octets: ipv4,
                    port: 0,
                },
                SocketAddressV1::Inet6 {
                    octets: ipv6,
                    port: 0,
                },
            ] {
                let listener = sockets.listen(requested.clone());
                let bound = sockets.local_address(listener);
                let mut without_port = bound.clone();
                let port = match &mut without_port {
                    SocketAddressV1::Inet4 { port, .. } | SocketAddressV1::Inet6 { port, .. } => {
                        std::mem::take(port)
                    }
                    SocketAddressV1::Unix { .. } => panic!("expected an IP address"),
                };
                assert_ne!(port, 0);
                assert_eq!(without_port, requested);
                sockets.connect(bound.clone());
                let stream = sockets.accept(listener);
                assert_eq!(sockets.local_address(stream), bound);
            }
        }
    }

    /// Promise class: durable invariant. MEASURED: the real NetReceive
    /// dispatcher sees a seven-byte queued stream and a capacity-16 buffer,
    /// but returns at most four bytes and an effective request of four for a
    /// bound-4 window. CLAIMED: a caller's receive bound survives dispatch.
    /// THE GAP: a scheduler may return fewer than four; the test asserts a
    /// maximum and checks the actual count rather than assuming TCP chunks.
    #[test]
    fn px11_net_receive_respects_bound_below_buffer_capacity() {
        let root = crate::FsHandle::Virtual(0);
        let listener = crate::net_v1::listen(&root, &crate::SocketAddressV1::Inet4 {
            octets: [127, 0, 0, 1],
            port: 0,
        })
        .unwrap();
        let connected = crate::net_v1::connect(&root, &crate::net_v1::local_address(&listener).unwrap())
            .unwrap();
        let accepted = crate::net_v1::accept(&listener).unwrap();
        assert_eq!(crate::net_v1::send(&connected, b"abcdefg").unwrap(), 7);
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let grant = capabilities.insert(CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("px11:receive-grant".into()),
            crate::Cap::mint(crate::AUTH_FULL_ACCESS, "Net")
                .with_declared_net_grant(&[crate::NetClassV1::Loopback]),
            &mut revocation,
        ));
        let provenance = capabilities.resolve(grant).unwrap().revocation_node;
        let mut resources = ResourceTableV1::default();
        let (stream, _) = resources.insert_socket(
            accepted,
            ResourceKindV1::SocketStream,
            provenance,
            None,
            crate::net_v1::SocketFamilyV1::Ip,
        );
        let (buffer, _) = resources.insert_buffer(16).unwrap();
        let mut backend = AllOpsBackend::default();
        let outcome = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::NetReceive,
            None,
            ResourceInputsV1::FileBuffer { file: stream, buffer },
            &CanonicalRequestV1::NetReceive { buffer_start: 0, length: 4 },
        )
        .expect("real bounded socket read is a valid host request");
        let CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(
            ReadProgressV1::ReadSome { span, transferred },
        )) = outcome.outcome else {
            panic!("expected a positive socket read, got {:?}", outcome.outcome);
        };
        assert!(
            transferred.get() <= 4,
            "NetReceive returned {} bytes for a bound of four",
            transferred.get()
        );
        assert_eq!(span.start, 0);
        assert_eq!(span.length, transferred.get());
        assert_eq!(transferred.effective_request(), 4);
    }

    /// Promise class: durable invariant. MEASURED: both acquisition ops
    /// return CapabilityDenied for a Unix address under Loopback and call no
    /// backend leaf; the same grant reaches each backend on an IPv4 loopback
    /// address. CLAIMED: Net class denial happens before both socket syscalls.
    /// THE GAP: the backend spy observes only this dispatch seam; the CLI
    /// wrong-grant case separately reaches it through a checked Ken program.
    #[test]
    fn px11_socket_acquisition_denies_wrong_class_before_backend_call() {
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let token = capabilities.insert(CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("px11:net-grant".into()),
            crate::Cap::mint(crate::AUTH_FULL_ACCESS, "Net")
                .with_declared_net_grant(&[crate::NetClassV1::Loopback]),
            &mut revocation,
        ));
        let forbidden = crate::SocketAddressV1::Unix {
            path: b"/tmp/ken-px11-unauthorized.sock".to_vec(),
        };
        let permitted = crate::SocketAddressV1::Inet4 {
            octets: [127, 0, 0, 1],
            port: 0,
        };
        let mut backend = AllOpsBackend::default();
        let mut resources = ResourceTableV1::default();
        for operation in [HostOpV1::NetListen, HostOpV1::NetConnect] {
            let request = |address| match operation {
                HostOpV1::NetListen => CanonicalRequestV1::NetListen { address },
                HostOpV1::NetConnect => CanonicalRequestV1::NetConnect { address },
                _ => unreachable!("closed acquisition fixture"),
            };
            let denied = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                Some(token),
                ResourceInputsV1::None,
                &request(forbidden.clone()),
            )
            .expect("semantic denial is not a terminal ABI failure");
            assert_eq!(
                denied.outcome,
                CanonicalOutcomeV1::Error(SemanticErrorV1::Io(
                    IoErrorIdentityV1::CapabilityDenied
                )),
            );
            assert!(backend.0.is_empty(), "{operation:?} reached a syscall leaf");

            let permitted_result = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                Some(token),
                ResourceInputsV1::None,
                &request(permitted.clone()),
            )
            .expect("valid address reaches the backend");
            assert_eq!(
                permitted_result.outcome,
                CanonicalOutcomeV1::Error(SemanticErrorV1::Io(
                    IoErrorIdentityV1::Unsupported
                )),
            );
            assert_eq!(backend.0, [operation]);
            backend.0.clear();
        }
    }

    /// Spec 38 §1.13, AC-2. Promise class: durable invariant. MEASURED:
    /// Loopback rejects non-loopback IPv4 before either acquisition backend
    /// call; Inet reaches the same backend with the identical address.
    /// CLAIMED: a Loopback grant does not overgrant Internet addresses.
    /// THE GAP: the backend spy observes dispatch, not a real Linux socket;
    /// the separate three-family test exercises actual socket acquisition.
    fn px11_non_loopback_ipv4_requires_inet(operation: HostOpV1) {
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let grant =
            |classes, capabilities: &mut CapabilityTableV1, revocation: &mut RevocationDomain| {
                capabilities.insert(CapabilityGrantV1::mint_root(
                    CapabilityTraceIdentity(format!("px11:{classes:?}:{operation:?}")),
                    crate::Cap::mint(crate::AUTH_FULL_ACCESS, "Net").with_declared_net_grant(classes),
                    revocation,
                ))
            };
        let loopback = grant(
            &[crate::NetClassV1::Loopback],
            &mut capabilities,
            &mut revocation,
        );
        let inet = grant(
            &[crate::NetClassV1::Inet],
            &mut capabilities,
            &mut revocation,
        );
        let address = crate::SocketAddressV1::Inet4 {
            octets: [192, 0, 2, 1],
            port: 4242,
        };
        let request = match operation {
            HostOpV1::NetListen => CanonicalRequestV1::NetListen { address },
            HostOpV1::NetConnect => CanonicalRequestV1::NetConnect { address },
            _ => unreachable!("only socket acquisitions are tested"),
        };
        let mut backend = AllOpsBackend::default();
        let mut resources = ResourceTableV1::default();
        let denied = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            operation,
            Some(loopback),
            ResourceInputsV1::None,
            &request,
        )
        .expect("class denial is a semantic outcome");
        assert_eq!(
            denied.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::CapabilityDenied)),
        );
        assert!(
            backend.0.is_empty(),
            "{operation:?} reached a syscall leaf on Loopback"
        );

        let permitted = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            operation,
            Some(inet),
            ResourceInputsV1::None,
            &request,
        )
        .expect("Inet grant reaches the same address and backend");
        assert_eq!(
            permitted.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Unsupported)),
        );
        assert_eq!(backend.0, [operation]);
    }

    #[test]
    fn px11_non_loopback_ipv4_listen_requires_inet() {
        px11_non_loopback_ipv4_requires_inet(HostOpV1::NetListen);
    }

    #[test]
    fn px11_non_loopback_ipv4_connect_requires_inet() {
        px11_non_loopback_ipv4_requires_inet(HostOpV1::NetConnect);
    }

    #[test]
    fn catalog_is_closed_and_availability_is_exact() {
        // **`ABI-R3` `D3`** -- this was a length assertion over the inventory
        // against the literal 25. `ALL` is declared with a fixed length, so
        // that length was a COMPILE-TIME CONSTANT and the assertion read
        // `25 == 25`. It could never fail, and no edit to the catalog could
        // make it fail.
        //
        // The quoted spelling is deliberately not reproduced here: `AC-3`'s
        // control greps for it, and a comment quoting the removed code is a
        // hit a reviewer must open to dismiss.
        //
        // A count is also a proxy that a compensating duplicate defeats: an
        // inventory listing one operation twice and omitting another has the
        // same length and passes. So assert the two properties the count was
        // standing in for, both of which survive the inventory growing.
        for named in [
            HostOpV1::ConsoleRead,
            HostOpV1::FsReadAt,
            HostOpV1::FsWriteAt,
            HostOpV1::FsReadNext,
            HostOpV1::FsWriteNext,
            HostOpV1::FsSetLength,
            HostOpV1::FsSync,
            HostOpV1::ResourceRelease,
            HostOpV1::BufferAllocate,
            HostOpV1::BufferFreeze,
            HostOpV1::EntropyRandomBytes,
        ] {
            assert!(
                HostOpV1::ALL.contains(&named),
                "{named:?} must appear in the derived inventory"
            );
        }
        let mut seen: Vec<HostOpV1> = Vec::new();
        for operation in HostOpV1::ALL {
            assert!(
                !seen.contains(&operation),
                "{operation:?} appears twice in the derived inventory, which is exactly \
                 the defect a length check cannot see"
            );
            seen.push(operation);
        }
        assert_eq!(
            HostOpV1::ALL
                .into_iter()
                .filter(|operation| operation.availability() == HostOpAvailabilityV1::NativeTested)
                .collect::<Vec<_>>(),
            NATIVE_TESTED_TARGETS_V1
        );
        assert_eq!(
            PX5_PLANNED_NATIVE_TARGETS,
            [
                HostOpV1::ConsoleWrite,
                HostOpV1::ConsoleFlush,
                HostOpV1::ConsoleIsTerminal,
                HostOpV1::FsReadFile,
                HostOpV1::FsWriteFile,
            ]
        );
        for operation in HostOpV1::ALL {
            assert_eq!(HostOpV1::try_from(operation as u16), Ok(operation));
        }
        assert_eq!(HostOpV1::try_from(0), Err(UnknownHostOpV1(0)));
    }

    /// Promise class: normative compatibility vector. The numeric values are
    /// the public ABI identities, independent of declaration order or catalog
    /// formatting. Renumbering an operation requires an ABI decision.
    #[test]
    fn abi_s1_descriptor_operation_ids_are_explicit_and_distinct() {
        assert_eq!(HostOpV1::try_from(0x030f), Err(UnknownHostOpV1(0x030f)));
        assert!(!HostOpV1::ALL.iter().any(|op| *op as u16 == 0x030f));
        for code in 0x0312..=0x0314 {
            assert_eq!(HostOpV1::try_from(code), Err(UnknownHostOpV1(code)));
            assert!(!HostOpV1::ALL.iter().any(|op| *op as u16 == code));
        }
        // This is the generated ABI manifest, not a source-format pin.
        for line in HOST_EFFECT_ABI_V1_CANONICAL.lines() {
            if let Some(operation) = line.strip_prefix("operation=") {
                let mut fields = operation.split('|');
                let name = fields.next().unwrap();
                let code = u16::from_str_radix(fields.next().unwrap(), 16).unwrap();
                assert!(
                    !matches!(name, "FsSeek" | "FsGetInheritance" | "FsSetInheritance" | "FsDuplicate")
                        && !matches!(code, 0x030f | 0x0312..=0x0314),
                    "retired descriptor operation in the ABI: {line}"
                );
            }
            assert!(!line.starts_with("tag=inheritance_policy."), "{line}");
        }
        assert_eq!(HostOpV1::FsSetLength as u16, 0x0310);
        assert_eq!(HostOpV1::FsSync as u16, 0x0311);
        assert_ne!(HostOpV1::FsSetLength as u16, HostOpV1::FsSync as u16);
        assert_eq!(generated_binding("tag", "seek_origin.start"), Ok(0));
        assert_eq!(generated_binding("tag", "seek_origin.current"), Ok(1));
        assert_eq!(generated_binding("tag", "seek_origin.end"), Ok(2));
        assert_eq!(generated_binding("tag", "sync_mode.full"), Ok(0));
        assert_eq!(generated_binding("tag", "sync_mode.data"), Ok(1));
    }

    /// Promise class: normative compatibility vector. MEASURED: the existing
    /// `FsHandleMetadata` operation has the descriptor-metadata ABI identity,
    /// native catalog profile, target-resource admission, and a live wire layout.
    /// CLAIMED: D6's reused operation keeps its ABI contract. THE GAP: this
    /// does not exercise native dispatch or the field-availability contract.
    #[test]
    fn abi_s1_d6_preserves_native_fs_handle_metadata_abi() {
        let operation = HostOpV1::FsHandleMetadata;
        assert_eq!(operation as u16, 0x030c);
        assert_eq!(operation.availability(), HostOpAvailabilityV1::NativeTested);
        assert!(!operation.is_ambient());
        assert!(NATIVE_TESTED_TARGETS_V1.contains(&operation));
        assert_eq!(
            operation.resource_admission_requirement(),
            ResourceAdmissionRequirementV1::Target
        );
        assert_eq!(
            HOST_EFFECT_ABI_V1_CATALOG
                .iter()
                .filter(|row| row.1 == operation as u16)
                .copied()
                .collect::<Vec<_>>(),
            vec![(
                "FsHandleMetadata",
                0x030c,
                "native",
                "ResourceRequestV1",
                1,
                "HostReplyV1",
                1,
            )]
        );
        assert!(host_effect_wire_layout_v1(operation).is_ok());
    }

    /// Promise class: transition sentinel. MEASURED: the three successor
    /// links through the directory operations. CLAIMED: ABI-S2 inserts the
    /// open and batch operations between descriptor sync and `FsReadLink`
    /// in the inventory. THE GAP: wire identities and dispatch are separate
    /// tests.
    #[test]
    fn abi_s2_directory_operations_follow_sync_in_inventory() {
        assert_eq!(
            HostOpV1::FsSync.next_in_inventory(),
            Some(HostOpV1::FsOpenDirectory)
        );
        assert_eq!(
            HostOpV1::FsOpenDirectory.next_in_inventory(),
            Some(HostOpV1::FsReadDirectoryBatch)
        );
        assert_eq!(
            HostOpV1::FsReadDirectoryBatch.next_in_inventory(),
            Some(HostOpV1::FsReadLink)
        );
    }

    /// Promise class: durable catalog partition. D5b retires the D5a sentinel
    /// that deliberately held file acquisition unavailable until this native
    /// differential existed. Later promotions keep the partition and derived
    /// manifest count green without freezing today's unavailable count.
    #[test]
    fn abi_s6_d5b_file_acquisition_joins_native_catalog_partition() {
        assert_eq!(
            HostOpV1::MappingAcquireFile.availability(),
            HostOpAvailabilityV1::NativeTested
        );
        assert!(NATIVE_TESTED_TARGETS_V1.contains(&HostOpV1::MappingAcquireFile));
        assert!(host_effect_wire_layout_v1(HostOpV1::MappingAcquireFile).is_ok());
        assert_eq!(
            HostOpV1::ALL
                .into_iter()
                .filter(|op| op.availability() == HostOpAvailabilityV1::NativeTested)
                .collect::<Vec<_>>(),
            NATIVE_TESTED_TARGETS_V1
        );
        assert_eq!(
            HOST_EFFECT_ABI_V1.native_tested_count as usize,
            NATIVE_TESTED_TARGETS_V1.len(),
            "the manifest count remains derived from the promoted roster"
        );
    }

    /// Promise class: normative compatibility vector (ADR 0018, AC-0).
    /// MEASURED: generated ABI descriptors and the lowering layout expose
    /// exactly the two-field path record and three-word create vector.
    /// CLAIMED: the native descriptor contains no create flag. THE GAP:
    /// execution of those offsets is tested by the real native artifact.
    #[test]
    fn fs_create_directory_uses_a_record_with_a_path_and_a_flag() {
        let row = HOST_EFFECT_ABI_V1_CATALOG
            .iter()
            .find(|row| row.1 == 0x0306)
            .expect("create ABI operation is present");
        assert_eq!((row.3, row.4), ("FsCreateDirectoryRequestV1", 3));
        let create = host_effect_wire_layout_v1(HostOpV1::FsCreateDirectory).unwrap();
        assert_eq!(create.request_offsets, [0, 8, 16, 24], "capability, pointer, length, flag");
    }

    #[test]
    fn generated_manifest_closes_catalog_observer_and_consumer_sets() {
        let producer = HOST_EFFECT_ABI_V1_CATALOG
            .iter()
            .map(|row| row.1)
            .collect::<std::collections::BTreeSet<_>>();
        let registry = HostOpV1::ALL
            .into_iter()
            .map(|operation| operation as u16)
            .collect::<std::collections::BTreeSet<_>>();
        let observer = HOST_EFFECT_ABI_V1_CANONICAL
            .lines()
            .filter_map(|line| line.strip_prefix("operation="))
            .map(|line| u16::from_str_radix(line.split('|').nth(1).unwrap(), 16).unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        let consumers = HostOpV1::ALL
            .into_iter()
            .map(|operation| operation as u16)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(producer, registry);
        assert_eq!(producer, observer);
        assert_eq!(producer, consumers);
        let as_vec =
            |set: &std::collections::BTreeSet<u16>| set.iter().copied().collect::<Vec<_>>();
        assert_eq!(
            verify_host_effect_inventory_v1(
                &as_vec(&producer),
                &as_vec(&registry),
                &as_vec(&observer),
                &as_vec(&consumers),
            ),
            Ok(())
        );
        for row in HOST_EFFECT_ABI_V1_CATALOG {
            assert!(HOST_EFFECT_ABI_V1_FACTS
                .iter()
                .any(|(name, _)| *name == format!("SIZE_{}", row.3)));
            assert!(HOST_EFFECT_ABI_V1_FACTS
                .iter()
                .any(|(name, _)| *name == format!("ALIGN_{}", row.3)));
            assert!(HOST_EFFECT_ABI_V1_FACTS
                .iter()
                .any(|(name, _)| *name == format!("SIZE_{}", row.5)));
            assert!(HOST_EFFECT_ABI_V1_FACTS
                .iter()
                .any(|(name, _)| *name == format!("ALIGN_{}", row.5)));
        }

        let mut producer_only = producer.clone();
        producer_only.insert(0x7fff);
        assert!(verify_host_effect_inventory_v1(
            &as_vec(&producer_only),
            &as_vec(&registry),
            &as_vec(&observer),
            &as_vec(&consumers),
        )
        .is_err());
        let mut registry_only = registry.clone();
        registry_only.remove(&(HostOpV1::ConsoleWrite as u16));
        assert!(verify_host_effect_inventory_v1(
            &as_vec(&producer),
            &as_vec(&registry_only),
            &as_vec(&observer),
            &as_vec(&consumers),
        )
        .is_err());
        let mut observer_only = observer.clone();
        observer_only.insert(0x7ffe);
        assert!(verify_host_effect_inventory_v1(
            &as_vec(&producer),
            &as_vec(&registry),
            &as_vec(&observer_only),
            &as_vec(&consumers),
        )
        .is_err());
        let mut consumer_only = consumers.clone();
        consumer_only.remove(&(HostOpV1::FsRename as u16));
        assert!(verify_host_effect_inventory_v1(
            &as_vec(&producer),
            &as_vec(&registry),
            &as_vec(&observer),
            &as_vec(&consumer_only),
        )
        .is_err());
    }

    #[test]
    fn every_catalog_or_layout_value_mutation_changes_the_manifest_hash() {
        assert_eq!(
            <[u8; 32]>::from(Sha256::digest(HOST_EFFECT_ABI_V1_CANONICAL.as_bytes())),
            HOST_EFFECT_ABI_V1_HASH
        );
        for needle in [
            "ConsoleWrite|0102|native|ConsoleWriteRequestV1|2|HostReplyV1|1",
            "FsRename|0309|native|FsRenameRequestV1|3|HostReplyV1|1",
            "FsCreateDirectory|0306|native|FsCreateDirectoryRequestV1|3|HostReplyV1|1",
            "FsChangeMode|030a|native|FsChangeModeRequestV1|4|HostReplyV1|1",
            "FsOpen|030b|native|FsOpenRequestV1|3|HostReplyV1|1",
            "FsHandleMetadata|030c|native|ResourceRequestV1|1|HostReplyV1|1",
            "FsReadAt|030d|native|FsPositionedRequestV1|5|HostReplyV1|1",
            "FsWriteAt|030e|native|FsWriteAtRequestV1|6|HostReplyV1|1",
            "FsSetLength|0310|native|FsSetLengthRequestV1|2|HostReplyV1|1",
            "FsSync|0311|native|FsSyncRequestV1|2|HostReplyV1|1",
            "FsReadLink|0317|native|FsPathRequestV1|2|HostReplyV1|1",
            "FsOpenStandardStream|0318|native|ConsoleStreamRequestV1|1|HostReplyV1|1",
            "FsCreateSymbolicLink|0319|native|FsRenameRequestV1|3|HostReplyV1|1",
            "FsCreateHardLink|031a|native|FsRenameRequestV1|3|HostReplyV1|1",
            "FsSetTimes|031b|native|FsSetTimesRequestV1|5|HostReplyV1|1",
            "FsChangeOwner|031c|native|FsChangeOwnerRequestV1|5|HostReplyV1|1",
            "FsEnterDirectory|031d|native|FsEnterDirectoryRequestV1|3|HostReplyV1|1",
            "FsReadNext|031e|native|ResourceStreamReadRequestV1|4|HostReplyV1|1",
            "FsWriteNext|031f|native|ResourceStreamWriteRequestV1|5|HostReplyV1|1",
            "ResourceRelease|0401|native|ResourceRequestV1|1|HostReplyV1|1",
            "BufferAllocate|0402|native|BufferAllocateRequestV1|1|HostReplyV1|1",
            "BufferFreeze|0403|native|BufferFreezeRequestV1|4|HostReplyV1|1",
            "MappingAllocate|0404|native|MappingAllocateRequestV1|2|HostReplyV1|1",
            "MappingReadView|0405|native|MappingReadViewRequestV1|4|HostReplyV1|1",
            "MappingWriteView|0406|native|MappingWriteViewRequestV1|4|HostReplyV1|1",
            "MappingAcquireFile|0407|native|MappingAcquireFileRequestV1|3|HostReplyV1|1",
            "lifetime=filesystem_observation_schema|3",
            "lifetime=resource_observation_schema|1",
            "lifetime=resource_error_reply_schema|1",
            "limit=buffer.per_buffer_max_capacity|1048576",
            "limit=buffer.invocation_max_live_capacity|16777216",
            "limit=mapping.per_mapping_max_capacity|1048576",
            "layout=OFFSET_FsCreateDirectoryRequestV1_private|24",
            "layout=OFFSET_FsChangeModeRequestV1_mode|24",
            "layout=OFFSET_FsChangeModeRequestV1_entry|32",
            "layout=OFFSET_FsSetTimesRequestV1_modified|56",
            "layout=OFFSET_FsChangeOwnerRequestV1_group|40",
            "layout=OFFSET_FsEnterDirectoryRequestV1_entry|24",
            "layout=OFFSET_FileTimeWireV1_negative|8",
            "layout=OFFSET_ResourceRequestV1_resource|0",
            "layout=SIZE_HostReplyV1|",
            "layout=SIZE_ResourceErrorReplyV1|64",
            "layout=OFFSET_HostReplyV1_resource_error|32",
            "layout=OFFSET_HostReplyV1_effective_request|96",
            "error=io.BrokenPipe|3",
            "error=resource.ReleaseFailed|3",
            "error=resource.ResourceKindMismatch|4",
            "error=resource.AllocationFailed|9",
            "error=resource.MappingLimit|10",
            "tag=reply.error|3",
            "tag=reply.resource_error|6",
            "tag=resource_kind.FsHandle|0",
            "tag=resource_kind.Buffer|1",
            "tag=resource_kind.Mapping|2",
            "tag=mapping_protection.read_only|0",
            "tag=mapping_protection.writable|1",
            "tag=seek_origin.start|0",
            "tag=seek_origin.current|1",
            "tag=seek_origin.end|2",
        ] {
            assert!(HOST_EFFECT_ABI_V1_CANONICAL.contains(needle));
            let mutated = HOST_EFFECT_ABI_V1_CANONICAL.replacen(needle, "MUTATED", 1);
            assert_ne!(
                <[u8; 32]>::from(Sha256::digest(mutated.as_bytes())),
                HOST_EFFECT_ABI_V1_HASH
            );
        }
    }

    #[test]
    fn generated_manifest_binds_the_opaque_capability_layout() {
        let fact = |name: &str| {
            HOST_EFFECT_ABI_V1_FACTS
                .iter()
                .find_map(|(fact, value)| (*fact == name).then_some(*value))
                .unwrap()
        };
        assert_eq!(
            fact("SIZE_CapabilityTokenV1"),
            std::mem::size_of::<CapabilityTokenV1>() as u64
        );
        assert_eq!(
            fact("ALIGN_CapabilityTokenV1"),
            std::mem::align_of::<CapabilityTokenV1>() as u64
        );
        assert_eq!(
            fact("OFFSET_CapabilityTokenV1_slot"),
            std::mem::offset_of!(CapabilityTokenV1, slot) as u64
        );
        assert_eq!(
            fact("OFFSET_CapabilityTokenV1_generation"),
            std::mem::offset_of!(CapabilityTokenV1, generation) as u64
        );
        assert_eq!(
            fact("SIZE_ResourceTokenV1"),
            std::mem::size_of::<ResourceTokenV1>() as u64
        );
        assert_eq!(
            fact("ALIGN_ResourceTokenV1"),
            std::mem::align_of::<ResourceTokenV1>() as u64
        );
        assert_eq!(
            fact("OFFSET_ResourceTokenV1_slot"),
            std::mem::offset_of!(ResourceTokenV1, slot) as u64
        );
        assert_eq!(
            fact("OFFSET_ResourceTokenV1_generation"),
            std::mem::offset_of!(ResourceTokenV1, generation) as u64
        );
    }

    #[test]
    fn canonical_payloads_and_unknown_identities_preserve_discriminators() {
        assert_ne!(
            CanonicalReplyV1::FileMetadata(FileMetadataV1::without_optional_fields(
                1,
                FsNodeKindV1::File,
                0,
                0
            )),
            CanonicalReplyV1::FileMetadata(FileMetadataV1::without_optional_fields(
                2,
                FsNodeKindV1::File,
                0,
                0
            ))
        );
        assert_ne!(
            CanonicalReplyV1::FileMetadata(FileMetadataV1::without_optional_fields(
                1,
                FsNodeKindV1::File,
                0,
                0
            )),
            CanonicalReplyV1::FileMetadata(FileMetadataV1::without_optional_fields(
                1,
                FsNodeKindV1::Directory,
                0,
                0
            ))
        );
        assert_ne!(
            CanonicalReplyV1::DirectoryEntries(vec![DirEntryV1 {
                name: b"a".to_vec(),
                kind: FsNodeKindV1::File,
            }]),
            CanonicalReplyV1::DirectoryEntries(vec![DirEntryV1 {
                name: b"b".to_vec(),
                kind: FsNodeKindV1::File,
            }])
        );
        assert_ne!(
            CanonicalReplyV1::DirectoryEntries(vec![DirEntryV1 {
                name: b"a".to_vec(),
                kind: FsNodeKindV1::File,
            }]),
            CanonicalReplyV1::DirectoryEntries(vec![DirEntryV1 {
                name: b"a".to_vec(),
                kind: FsNodeKindV1::Directory,
            }])
        );
        assert_ne!(
            TerminalErrorV1::UnknownFamily {
                family: "FS".to_owned(),
            },
            TerminalErrorV1::UnknownFamily {
                family: "Console".to_owned(),
            }
        );
        assert_ne!(
            TerminalErrorV1::UnknownOperation {
                family: "FS".to_owned(),
                raw_operation_id: 1,
            },
            TerminalErrorV1::UnknownOperation {
                family: "FS".to_owned(),
                raw_operation_id: 2,
            }
        );
    }

    #[cfg(target_os = "linux")]
    fn resource_fixture(name: &str) -> (std::path::PathBuf, crate::ResourceHandleV1) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let root = std::env::temp_dir().join(format!(
            "ken-px7r-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            name
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(name), b"resource-bytes").unwrap();
        let root_path = crate::RootPath::new(&root).unwrap();
        let parent = crate::open_root(&root_path).unwrap();
        let leaf = crate::PathComponent::new(name.as_bytes()).unwrap();
        let handle = crate::open_resource_at_v1(&parent, &leaf, crate::OpenRequest::Read).unwrap();
        (root, handle)
    }

    #[cfg(target_os = "linux")]
    #[test]
    /// Caller-control only: the injected error proves invalidation, mapping,
    /// and no retry; it is not evidence that the OS produced a close error.
    fn caller_control_release_invalidates_before_close_and_never_retries() {
        let (root, owner) = resource_fixture("first");
        let mut table = ResourceTableV1::default();
        let (token, identity) =
            table.insert_fs_handle_without_provenance_for_test(owner, crate::RightSet::METADATA);
        assert_eq!(identity, ResourceTraceIdentityV1(1));
        assert!(table
            .resolve_fs_handle(token, crate::RightSet::METADATA)
            .is_ok());

        let pending = table.begin_release(token).unwrap();
        assert!(matches!(
            table.resolve_fs_handle(token, crate::RightSet::METADATA),
            Err(ResourceErrorV1::Closed)
        ));
        let calls = std::cell::Cell::new(0);
        let result = ResourceTableV1::finish_release_with(pending, &mut |owner| {
            calls.set(calls.get() + 1);
            drop(owner);
            Err(IoErrorIdentityV1::Other(5))
        });
        assert_eq!(calls.get(), 1);
        assert_eq!(
            result,
            Err(ResourceErrorV1::ReleaseFailed {
                schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: ResourceKindV1::FsHandle,
                identity,
                io: IoErrorIdentityV1::Other(5),
            })
        );
        assert!(matches!(
            table.begin_release(token),
            Err(ResourceErrorV1::Closed)
        ));
        assert_eq!(calls.get(), 1, "closed descriptors are never retried");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Promise class: durable invariant. MEASURED: an anonymous writable mapping
    /// owns host-private bytes, carries READ|WRITE under one explicit lineage,
    /// becomes inadmissible when that lineage is revoked, and releases through
    /// exactly one by-value backend unmap before its token stays closed. CLAIMED:
    /// ABI-S6 D1 reuses the resource table's opacity, rights, revocation, and
    /// terminal release state machine for a distinct Mapping kind. THE GAP: D1
    /// has no live MappingAllocate operation or byte view; D3 and D2 own those.
    #[test]
    fn abi_s6_d1_mapping_is_opaque_lineage_bound_and_terminally_unmapped() {
        let mut revocation = RevocationDomain::default();
        let lineage = revocation.mint_root();
        assert!(matches!(
            MappingRegionV1::try_new_anonymous(0, MappingProtectionV1::Writable),
            Err(ResourceErrorV1::InvalidBounds)
        ));
        let region = MappingRegionV1::try_new_anonymous(32, MappingProtectionV1::Writable)
            .expect("represented anonymous mapping");
        assert_eq!(region.length(), 32);
        assert_eq!(region.backing(), MappingBackingV1::Anonymous);
        assert_eq!(region.protection(), MappingProtectionV1::Writable);

        let mut table = ResourceTableV1::default();
        let (token, identity) = table
            .insert_mapping(region, Some(lineage))
            .expect("mapping fits owned-byte limits");
        assert_eq!(identity, ResourceTraceIdentityV1(1));
        assert!(table.resolve_mapping(token, crate::RightSet::READ).is_ok());
        assert!(table.resolve_mapping(token, crate::RightSet::WRITE).is_ok());
        assert!(matches!(
            table.resolve_mapping(token, crate::RightSet::CHANGE_MODE),
            Err(ResourceErrorV1::RightNotHeld { required, held })
                if required == crate::RightSet::CHANGE_MODE.bits()
                    && held == crate::RightSet::READ.union(crate::RightSet::WRITE).bits()
        ));
        assert!(matches!(
            table.resolve_buffer(token),
            Err(ResourceErrorV1::ResourceKindMismatch {
                expected: ResourceKindV1::Buffer,
                actual: ResourceKindV1::Mapping,
            })
        ));
        let admitted = table
            .admit_resources(&revocation, &[token])
            .expect("live lineage admits the mapping");
        assert!(table.finish_admission(admitted).is_empty());
        assert!(revocation.revoke(lineage));
        assert!(matches!(
            table.admit_resources(&revocation, &[token]),
            Err(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))
        ));

        let pending = table
            .begin_release(token)
            .expect("revoked owners remain releasable");
        let mut backend = MappingReleaseBackend::default();
        let settlement =
            ResourceTableV1::finish_release_with(pending, &mut backend).expect("mapping release");
        assert_eq!(backend.unmap_calls, 1);
        assert_eq!(backend.close_calls, 0);
        assert_eq!(
            backend.observed,
            Some((
                32,
                MappingBackingV1::Anonymous,
                MappingProtectionV1::Writable,
            ))
        );
        assert_eq!(
            settlement,
            ResourceSettlementObservationV1 {
                schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: ResourceKindV1::Mapping,
                identity,
                outcome: ResourceSettlementOutcomeV1::Released,
            }
        );
        assert!(matches!(
            table.resolve_mapping(token, crate::RightSet::READ),
            Err(ResourceErrorV1::Closed)
        ));
        assert!(matches!(
            table.begin_release(token),
            Err(ResourceErrorV1::Closed)
        ));
        assert_eq!(backend.unmap_calls, 1, "terminal release is never retried");
    }

    /// Promise class: durable invariant. MEASURED: Buffer and Mapping route
    /// through one overflow-checked range helper while supplying distinct live
    /// windows; Mapping read/write additionally enforce exact origin, rights,
    /// lineage admission, kind, and terminal lifetime before exposing bytes.
    /// CLAIMED: ABI-S6 D2 reuses the PX8 bounded-view discipline without
    /// inventing a Mapping window, right, or refusal. THE GAP: D2 deliberately
    /// has no Mapping producer or native lowering; test-inserted mappings drive
    /// this resource-model boundary until D3 makes it reachable.
    #[test]
    fn abi_s6_d2_mapping_views_share_bounds_and_enforce_origin_rights_and_lifetime() {
        let mut buffer = BufferRegionV1::try_new(8).expect("buffer backing");
        buffer.bytes[2..5].copy_from_slice(b"buf");
        buffer.install_window(2, 3);
        assert_eq!(buffer.initialized_slice(2, 3), Ok(&b"buf"[..]));
        assert_eq!(
            buffer.initialized_slice(1, 1),
            Err(ResourceErrorV1::InvalidBounds)
        );
        assert_eq!(
            buffer.initialized_slice(4, 2),
            Err(ResourceErrorV1::InvalidBounds)
        );

        let mut revocation = RevocationDomain::default();
        let writable_lineage = revocation.mint_root();
        let other_lineage = revocation.mint_root();
        let read_only_lineage = revocation.mint_root();
        let mut table = ResourceTableV1::default();
        let (writable, _) = table
            .insert_mapping(
                MappingRegionV1::try_new_anonymous(8, MappingProtectionV1::Writable)
                    .expect("writable mapping"),
                Some(writable_lineage),
            )
            .expect("writable mapping fits owned-byte limits");
        let (other, _) = table
            .insert_mapping(
                MappingRegionV1::try_new_anonymous(8, MappingProtectionV1::Writable)
                    .expect("second mapping"),
                Some(other_lineage),
            )
            .expect("second mapping fits owned-byte limits");
        let (read_only, _) = table
            .insert_mapping(
                MappingRegionV1::try_new_anonymous(8, MappingProtectionV1::ReadOnly)
                    .expect("read-only mapping"),
                Some(read_only_lineage),
            )
            .expect("read-only mapping fits owned-byte limits");
        let (buffer_token, _) = table.insert_buffer(8).expect("wrong-kind buffer");

        table
            .write_mapping_view(&revocation, writable, writable, 2, b"map")
            .expect("own-origin writable view");
        assert_eq!(
            table.read_mapping_view(&revocation, writable, writable, 0, 8),
            Ok(vec![0, 0, b'm', b'a', b'p', 0, 0, 0])
        );
        assert_eq!(
            table.read_mapping_view(&revocation, writable, writable, 7, 2),
            Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );
        assert_eq!(
            table.read_mapping_view(&revocation, writable, writable, u64::MAX, 2),
            Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );

        assert_eq!(
            table.read_mapping_view(&revocation, writable, other, 2, 3),
            Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );
        assert_eq!(
            table.write_mapping_view(&revocation, writable, other, 2, b"bad"),
            Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );
        assert_eq!(
            table.write_mapping_view(&revocation, writable, writable, 7, b"xx"),
            Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );
        assert_eq!(
            table.read_mapping_view(&revocation, writable, writable, 2, 3),
            Ok(b"map".to_vec()),
            "rejected foreign-origin and out-of-bounds writes mutate no bytes"
        );
        assert_eq!(
            table.read_mapping_view(&revocation, read_only, read_only, 0, 1),
            Ok(vec![0]),
            "a read-only mapping still carries READ"
        );
        assert_eq!(
            table.write_mapping_view(&revocation, read_only, read_only, 0, b"x"),
            Err(SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
                required: crate::RightSet::WRITE.bits(),
                held: crate::RightSet::READ.bits(),
            }))
        );
        assert_eq!(
            table.read_mapping_view(&revocation, buffer_token, buffer_token, 0, 1),
            Err(SemanticErrorV1::Resource(
                ResourceErrorV1::ResourceKindMismatch {
                    expected: ResourceKindV1::Mapping,
                    actual: ResourceKindV1::Buffer,
                }
            ))
        );

        assert!(revocation.revoke(writable_lineage));
        assert_eq!(
            table.read_mapping_view(&revocation, writable, writable, 0, 1),
            Err(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))
        );
        let pending = table
            .begin_release(other)
            .expect("live mapping can be released");
        let mut backend = MappingReleaseBackend::default();
        ResourceTableV1::finish_release_with(pending, &mut backend).expect("test mapping unmaps");
        assert_eq!(
            table.read_mapping_view(&revocation, other, other, 0, 1),
            Err(SemanticErrorV1::Resource(ResourceErrorV1::Closed))
        );
    }

    /// Promise class: normative compatibility vector. The three anonymous
    /// Mapping identities retain their pinned append-only values and move as one
    /// NativeTested set, without adding a capability seat or promoting the
    /// adjacent file-backed operation.
    #[test]
    fn abi_s6_d5a_promotes_the_atomic_anonymous_mapping_operation_set() {
        assert_eq!(HostOpV1::try_from(0x0404), Ok(HostOpV1::MappingAllocate));
        assert_eq!(HostOpV1::try_from(0x0405), Ok(HostOpV1::MappingReadView));
        assert_eq!(HostOpV1::try_from(0x0406), Ok(HostOpV1::MappingWriteView));
        assert_eq!(
            HostOpV1::BufferFreeze.next_in_inventory(),
            Some(HostOpV1::MappingAllocate)
        );
        assert_eq!(
            HostOpV1::MappingAllocate.next_in_inventory(),
            Some(HostOpV1::MappingReadView)
        );
        assert_eq!(
            HostOpV1::MappingReadView.next_in_inventory(),
            Some(HostOpV1::MappingWriteView)
        );
        assert_eq!(
            HostOpV1::MappingWriteView.next_in_inventory(),
            Some(HostOpV1::MappingAcquireFile)
        );
        for operation in [
            HostOpV1::MappingAllocate,
            HostOpV1::MappingReadView,
            HostOpV1::MappingWriteView,
        ] {
            assert_eq!(operation.availability(), HostOpAvailabilityV1::NativeTested);
            assert_eq!(
                operation.capability_requirement(),
                CapabilityRequirementV1::None
            );
            assert!(NATIVE_TESTED_TARGETS_V1.contains(&operation));
            assert!(host_effect_wire_layout_v1(operation).is_ok());
        }
        assert!(HostOpV1::MappingAllocate.is_ambient());
        assert!(!HostOpV1::MappingReadView.is_ambient());
        assert!(!HostOpV1::MappingWriteView.is_ambient());
        assert!(!HostOpV1::MappingAcquireFile.is_ambient());
    }

    /// Durable invariant: the table that both executors and the native bounds
    /// read. MEASURED: each kind's tag is its index in `ALL`, `from_tag` gives
    /// that kind back, and the first tag after the table names none. CLAIMED:
    /// no kind has a tag outside the bound the native lane takes from the
    /// table. THE GAP: `ALL` is written by hand, so a kind missing from it is
    /// only visible here if a listed kind's tag moved.
    #[test]
    fn the_kind_table_is_ordered_by_tag_and_closed() {
        for (index, kind) in FsNodeKindV1::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(kind.tag()), index, "{kind:?}");
            assert_eq!(FsNodeKindV1::from_tag(kind.tag()), Some(kind));
        }
        let after = u8::try_from(FsNodeKindV1::ALL.len()).unwrap();
        assert_eq!(FsNodeKindV1::from_tag(after), None);
    }

    /// Promise class: normative compatibility vector (38 §1.8 (4)).
    /// MEASURED: the identity of four errors. CLAIMED: EPERM is told apart by
    /// its errno, so an error of the same Rust kind with no errno, such as a
    /// scope escape, keeps `PermissionDenied`. THE GAP: no system call is
    /// made here; `cat_rt_host_eperm_identity` in ken-cli takes both errnos from
    /// the kernel.
    #[test]
    fn eperm_keeps_its_errno_and_eacces_is_permission_denied() {
        let raw = |errno| io_error_identity_v1(&io::Error::from_raw_os_error(errno));
        assert_eq!(raw(libc::EPERM), IoErrorIdentityV1::Other(1));
        assert_eq!(raw(libc::EACCES), IoErrorIdentityV1::PermissionDenied);
        assert_eq!(raw(libc::ENAMETOOLONG), IoErrorIdentityV1::Other(36));
        let refused = io::Error::new(io::ErrorKind::PermissionDenied, "ScopeEscape");
        assert_eq!(
            io_error_identity_v1(&refused),
            IoErrorIdentityV1::PermissionDenied
        );
    }

    /// Promise class: normative compatibility vector. MEASURED: D4 retains its
    /// assigned 0x0407 Mapping identity, is native-tested and non-ambient, admits one
    /// Target resource, and has no capability seat. CLAIMED: file-backed
    /// acquisition is a native Mapping operation. THE GAP: the real-artifact
    /// differential independently exercises its admission and trace.
    #[test]
    fn abi_s6_d5b_file_acquire_identity_and_available_posture_are_pinned() {
        assert_eq!(HostOpV1::try_from(0x0407), Ok(HostOpV1::MappingAcquireFile));
        assert_eq!(
            HostOpV1::MappingAcquireFile.availability(),
            HostOpAvailabilityV1::NativeTested
        );
        assert!(!HostOpV1::MappingAcquireFile.is_ambient());
        assert_eq!(
            HostOpV1::MappingAcquireFile.capability_requirement(),
            CapabilityRequirementV1::None
        );
        assert_eq!(
            HostOpV1::MappingAcquireFile.resource_admission_requirement(),
            ResourceAdmissionRequirementV1::Target
        );
        assert!(NATIVE_TESTED_TARGETS_V1.contains(&HostOpV1::MappingAcquireFile));
        let layout = host_effect_wire_layout_v1(HostOpV1::MappingAcquireFile)
            .expect("file acquisition has a native wire layout");
        assert_eq!(layout.request_offsets.len(), 3);
    }

    /// Promise class: durable invariant. MEASURED: the three represented D3
    /// operations allocate anonymous Mapping bytes with no lineage node, route
    /// reads and writes through the landed exact-origin view discipline, and
    /// preserve the ReadOnly/Writable rights split. CLAIMED: the raw canonical
    /// host surface is usable by the interpreter without a checked Ken producer
    /// or native admission. THE GAP: native reachability is independently
    /// refused by availability and the runtime no-seat census.
    #[test]
    fn abi_s6_d3_mapping_dispatch_is_ambient_non_minting_and_view_bounded() {
        let mut backend = AllOpsBackend::default();
        let capabilities = CapabilityTableV1::default();
        let revocation = RevocationDomain::default();
        let mut resources = ResourceTableV1::default();

        let allocate = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::MappingAllocate,
            None,
            ResourceInputsV1::None,
            &CanonicalRequestV1::MappingAllocate {
                length: 8,
                protection: MappingProtectionV1::Writable,
            },
        )
        .expect("represented MappingAllocate dispatch");
        let target = allocate.resource_token.expect("mapping token");
        assert_eq!(allocate.capability_identity, None);
        assert_eq!(
            allocate.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
                schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: ResourceKindV1::Mapping,
                identity: ResourceTraceIdentityV1(1),
            })
        );

        let write = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::MappingWriteView,
            None,
            ResourceInputsV1::MappingSpanTarget {
                target,
                span_origin: target,
            },
            &CanonicalRequestV1::MappingWriteView {
                start: 2,
                bytes: b"map".to_vec(),
            },
        )
        .expect("represented MappingWriteView dispatch");
        assert_eq!(
            write.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit)
        );
        assert_eq!(
            write.resource_bindings,
            vec![(ResourceBindingRole::Target, ResourceTraceIdentityV1(1))]
        );

        let read = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::MappingReadView,
            None,
            ResourceInputsV1::MappingSpanTarget {
                target,
                span_origin: target,
            },
            &CanonicalRequestV1::MappingReadView {
                start: 2,
                length: 3,
            },
        )
        .expect("represented MappingReadView dispatch");
        assert_eq!(
            read.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(b"map".to_vec()))
        );

        let read_only = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::MappingAllocate,
            None,
            ResourceInputsV1::None,
            &CanonicalRequestV1::MappingAllocate {
                length: 4,
                protection: MappingProtectionV1::ReadOnly,
            },
        )
        .expect("represented read-only mapping allocation")
        .resource_token
        .expect("read-only mapping token");
        let refused = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::MappingWriteView,
            None,
            ResourceInputsV1::MappingSpanTarget {
                target: read_only,
                span_origin: read_only,
            },
            &CanonicalRequestV1::MappingWriteView {
                start: 0,
                bytes: vec![1],
            },
        )
        .expect("typed read-only refusal");
        assert_eq!(
            refused.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
                required: crate::RightSet::WRITE.bits(),
                held: crate::RightSet::READ.bits(),
            }))
        );

        let foreign_origin = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::MappingReadView,
            None,
            ResourceInputsV1::MappingSpanTarget {
                target,
                span_origin: read_only,
            },
            &CanonicalRequestV1::MappingReadView {
                start: 0,
                length: 1,
            },
        )
        .expect("typed foreign-origin refusal");
        assert_eq!(
            foreign_origin.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );
    }

    /// Promise class: durable invariant. MEASURED: per-mapping and shared
    /// aggregate excess each return exact MappingLimit before insertion, Buffer
    /// and Mapping draw from one counter, and terminal release restores exactly
    /// the released canonical charge. CLAIMED: mappings cannot bypass the
    /// invocation's owned-byte governor through a parallel resource channel.
    /// THE GAP: process
    /// allocator failure remains independently pinned as AllocationFailed.
    #[test]
    fn abi_s6_d5a_mapping_limits_share_page_charges_and_release_restores_capacity() {
        assert!(BufferLimitsV1::new(4, 0, 4096).is_none());
        assert!(BufferLimitsV1::new(4, 4097, 4096).is_none());
        let limits = BufferLimitsV1::new(4, 4096, 4096).expect("valid shared limits");
        let mut resources = ResourceTableV1::with_buffer_limits(limits);
        let capabilities = CapabilityTableV1::default();
        let revocation = RevocationDomain::default();
        let mut backend = AllOpsBackend::default();
        let mut allocate_mapping = |resources: &mut ResourceTableV1, length| {
            dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                resources,
                HostOpV1::MappingAllocate,
                None,
                ResourceInputsV1::None,
                &CanonicalRequestV1::MappingAllocate {
                    length,
                    protection: MappingProtectionV1::ReadOnly,
                },
            )
            .expect("represented mapping allocation dispatch")
        };

        for length in [0, 4097] {
            assert_eq!(
                allocate_mapping(&mut resources, length).outcome,
                CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::MappingLimit))
            );
        }
        assert_eq!(resources.live_owned_capacity, 0);

        let (buffer, _) = resources
            .insert_buffer(4)
            .expect("buffer within shared cap");
        assert_eq!(resources.live_owned_capacity, 4);
        assert_eq!(
            allocate_mapping(&mut resources, 3).outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::MappingLimit)),
            "a Buffer and Mapping must contend on one shared aggregate"
        );
        assert_eq!(resources.live_owned_capacity, 4);

        let pending = resources
            .begin_release(buffer)
            .expect("release governed buffer");
        let mut release_backend = MappingReleaseBackend::default();
        ResourceTableV1::finish_release_with(pending, &mut release_backend)
            .expect("buffer release is total");
        assert_eq!(resources.live_owned_capacity, 0);

        let mapping = allocate_mapping(&mut resources, 4)
            .resource_token
            .expect("mapping fits after buffer release");
        assert_eq!(resources.live_owned_capacity, 4096);
        assert_eq!(
            resources.insert_buffer(3),
            Err(ResourceErrorV1::BufferLimit),
            "a Buffer must also observe Mapping bytes in the shared aggregate"
        );
        let pending = resources
            .begin_release(mapping)
            .expect("release governed mapping");
        ResourceTableV1::finish_release_with(pending, &mut release_backend)
            .expect("mapping unmap succeeds");
        assert_eq!(resources.live_owned_capacity, 0);
        assert_eq!(release_backend.unmap_calls, 1);

        let delayed = allocate_mapping(&mut resources, 2)
            .resource_token
            .expect("mapping fits for delayed settlement");
        let lease = resources
            .admit_resources(&revocation, &[delayed])
            .expect("mapping admits before release");
        assert!(matches!(
            resources.request_release(delayed),
            Ok(ResourceReleaseReadinessV1::Waiting)
        ));
        assert_eq!(
            resources.live_owned_capacity, 4096,
            "admitted Mapping bytes remain page-charged until the lease drains"
        );
        let mut pending = resources.finish_admission(lease);
        assert_eq!(pending.len(), 1);
        assert_eq!(resources.live_owned_capacity, 0);
        ResourceTableV1::finish_release_with(pending.pop().unwrap(), &mut release_backend)
            .expect("drained mapping unmaps");
        assert_eq!(release_backend.unmap_calls, 2);
    }

    /// Promise class: normative compatibility vector. The fixed 4 KiB charge is
    /// shared by every backing and independent of the host's page size, while
    /// Buffer remains byte-granular in the same invocation aggregate.
    #[test]
    fn abi_s6_d5a_mapping_accounting_is_fixed_4kib_and_buffer_is_byte_granular() {
        assert_eq!(mapping_accounted_capacity(1), Ok(4096));
        assert_eq!(mapping_accounted_capacity(4096), Ok(4096));
        assert_eq!(mapping_accounted_capacity(4097), Ok(8192));
        assert_eq!(
            mapping_accounted_capacity(0),
            Err(ResourceErrorV1::MappingLimit)
        );

        let limits = BufferLimitsV1::new(1, 8192, 16385).expect("mixed byte/page limits");
        let mut resources = ResourceTableV1::with_buffer_limits(limits);
        resources.insert_buffer(1).expect("one-byte Buffer");
        assert_eq!(resources.live_owned_capacity, 1);
        let region = MappingRegionV1::try_new_anonymous(4097, MappingProtectionV1::ReadOnly)
            .expect("modeled 4097-byte mapping");
        resources
            .insert_mapping(region, None)
            .expect("8192-byte canonical Mapping charge");
        assert_eq!(resources.live_owned_capacity, 8193);
    }

    /// Promise class: durable discriminator. MEASURED: otherwise-identical
    /// file acquisitions admit a read-only source with writable private
    /// protection, refuse a source without read rights before any file read,
    /// and distinguish over-cap length from a short source. The admitted
    /// request loops exact reads from offset zero, owns FileBacked bytes,
    /// inherits source lineage, and returns capacity on release. CLAIMED: D4
    /// composes source read authority with private Mapping rights and lifetime.
    /// THE GAP: external changes after copy-in are not witnessed here.
    #[cfg(target_os = "linux")]
    #[test]
    fn abi_s6_d4_file_acquire_enforces_rights_exact_length_lineage_and_capacity() {
        let (read_root, read_owner) = resource_fixture("mapping-read-source");
        let (write_root, write_owner) = resource_fixture("mapping-write-source");
        let (full_root, full_owner) = resource_fixture("mapping-full-source");
        let mut revocation = RevocationDomain::default();
        let read_lineage = revocation.mint_root();
        let write_lineage = revocation.mint_root();
        let full_lineage = revocation.mint_root();
        let mut resources = ResourceTableV1::with_buffer_limits(
            BufferLimitsV1::new(8, 4096, 4096).expect("valid mapping limits"),
        );
        let (read_source, read_source_identity) =
            resources.insert_fs_handle(read_owner, crate::RightSet::READ, read_lineage);
        let (write_source, _) = resources.insert_fs_handle(
            write_owner,
            crate::RightSet::WRITE.union(crate::RightSet::CREATE),
            write_lineage,
        );
        let (full_source, full_source_identity) = resources.insert_fs_handle(
            full_owner,
            crate::RightSet::READ.union(crate::RightSet::WRITE),
            full_lineage,
        );
        let capabilities = CapabilityTableV1::default();
        let mut backend = MappingReleaseBackend {
            file_bytes: b"abcdefgh".to_vec(),
            read_chunk_limit: Some(3),
            ..MappingReleaseBackend::default()
        };
        let acquire = |backend: &mut MappingReleaseBackend,
                       resources: &mut ResourceTableV1,
                       source,
                       length,
                       protection| {
            dispatch_host_op_v1_for_promotion_evidence(
                backend,
                &capabilities,
                &revocation,
                resources,
                HostOpV1::MappingAcquireFile,
                None,
                ResourceInputsV1::Target(source),
                &CanonicalRequestV1::MappingAcquireFile { length, protection },
            )
            .expect("represented file mapping dispatch")
        };

        let admitted = acquire(
            &mut backend,
            &mut resources,
            read_source,
            8,
            MappingProtectionV1::Writable,
        );
        let mapping = admitted
            .resource_token
            .expect("READ-only source admits private write");
        assert!(matches!(admitted.outcome, CanonicalOutcomeV1::Success(_)));
        assert_eq!(admitted.resource_bindings[0].1, read_source_identity);
        assert_eq!(backend.read_calls, 3, "copy-in reads only from the source");
        let (region, _) = resources
            .resolve_mapping(mapping, crate::RightSet::WRITE)
            .expect("private mapping retains destination write right");
        assert_eq!(region.backing(), MappingBackingV1::FileBacked);
        let pending = resources
            .begin_release(mapping)
            .expect("release private mapping");
        ResourceTableV1::finish_release_with(pending, &mut backend)
            .expect("READ-only source mapping releases");
        assert_eq!(resources.live_owned_capacity, 0);
        backend.read_calls = 0;

        assert_eq!(
            acquire(
                &mut backend,
                &mut resources,
                write_source,
                8,
                MappingProtectionV1::Writable,
            )
            .outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
                required: crate::RightSet::READ.bits(),
                held: crate::RightSet::WRITE.union(crate::RightSet::CREATE).bits(),
            }))
        );
        assert_eq!(
            backend.read_calls, 0,
            "missing READ refuses before file I/O"
        );

        assert_eq!(
            acquire(
                &mut backend,
                &mut resources,
                full_source,
                4097,
                MappingProtectionV1::ReadOnly,
            )
            .outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::MappingLimit))
        );
        assert_eq!(
            backend.read_calls, 0,
            "governor refuses before allocation/read"
        );

        backend.file_bytes = b"short".to_vec();
        assert_eq!(
            acquire(
                &mut backend,
                &mut resources,
                full_source,
                8,
                MappingProtectionV1::ReadOnly,
            )
            .outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );
        assert_eq!(resources.live_owned_capacity, 0);
        assert!(
            backend.read_calls > 0,
            "short-source control reaches read loop"
        );

        backend.file_bytes = b"abcdefgh".to_vec();
        backend.read_calls = 0;
        let acquired = acquire(
            &mut backend,
            &mut resources,
            full_source,
            8,
            MappingProtectionV1::Writable,
        );
        let mapping = acquired.resource_token.expect("file mapping token");
        let mapping_identity = acquired.resource_bindings[1].1;
        assert_eq!(
            acquired.resource_bindings,
            vec![
                (ResourceBindingRole::Target, full_source_identity),
                (ResourceBindingRole::Target, mapping_identity),
            ]
        );
        assert_eq!(
            backend.read_calls, 3,
            "partial reads fill the exact request"
        );
        assert_eq!(resources.live_owned_capacity, 4096);
        let (region, _) = resources
            .resolve_mapping(mapping, crate::RightSet::WRITE)
            .expect("writable file mapping");
        assert_eq!(region.backing(), MappingBackingV1::FileBacked);
        assert_eq!(region.bounded_slice(0, 8), Ok(&b"abcdefgh"[..]));

        assert!(revocation.revoke(full_lineage));
        assert!(matches!(
            resources.admit_resources(&revocation, &[mapping]),
            Err(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))
        ));
        let pending = resources
            .begin_release(mapping)
            .expect("revoked mapping remains releasable");
        ResourceTableV1::finish_release_with(pending, &mut backend)
            .expect("file-backed unmap succeeds");
        assert_eq!(resources.live_owned_capacity, 0);
        assert_eq!(
            backend.observed,
            Some((
                8,
                MappingBackingV1::FileBacked,
                MappingProtectionV1::Writable,
            ))
        );

        let replacement = MappingRegionV1::try_new_anonymous(8, MappingProtectionV1::ReadOnly)
            .expect("replacement mapping bytes");
        resources
            .insert_mapping(replacement, None)
            .expect("released capacity is reusable");
        assert_eq!(resources.live_owned_capacity, 4096);

        drop(resources);
        std::fs::remove_dir_all(read_root).unwrap();
        std::fs::remove_dir_all(write_root).unwrap();
        std::fs::remove_dir_all(full_root).unwrap();
    }

    /// Promise class: durable invariant (38 §1.9, typed resource failure).
    /// MEASURED: either injected backend mapping error is preserved as its
    /// exact variant, without minting a mapping or charging capacity. CLAIMED:
    /// dispatch does not collapse allocation failure into host I/O or vice
    /// versa. THE GAP: the native errno classifier is pinned separately.
    #[test]
    fn backend_map_failure_reifies_exact_variant_and_mints_nothing() {
        for error in [
            SemanticErrorV1::Resource(ResourceErrorV1::AllocationFailed),
            SemanticErrorV1::Io(IoErrorIdentityV1::Other(5)),
        ] {
            let mut backend = MappingReleaseBackend {
                map_error: Some(error.clone()),
                ..MappingReleaseBackend::default()
            };
            let capabilities = CapabilityTableV1::default();
            let revocation = RevocationDomain::default();
            let mut resources = ResourceTableV1::with_buffer_limits(
                BufferLimitsV1::new(8, 4096, 4096).expect("valid mapping limits"),
            );
            let dispatched = dispatch_host_op_v1_for_promotion_evidence(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::MappingAllocate,
                None,
                ResourceInputsV1::None,
                &CanonicalRequestV1::MappingAllocate {
                    length: 8,
                    protection: MappingProtectionV1::Writable,
                },
            )
            .expect("represented mapping dispatch");
            assert_eq!(dispatched.outcome, CanonicalOutcomeV1::Error(error));
            assert_eq!(dispatched.resource_token, None, "no mapping minted");
            assert_eq!(resources.live_owned_capacity, 0, "no capacity charged");
        }
    }

    /// Promise class: durable invariant. MEASURED: the production read-at seam
    /// copies the exact requested prefix from offset zero into a read-only
    /// FileBacked region. CLAIMED: D4's represented file path uses the existing
    /// real held-handle read rather than a test-only acquisition backend. THE
    /// GAP: native zero-copy mmap remains a separately gated promotion.
    #[cfg(target_os = "linux")]
    #[test]
    fn abi_s6_d4_file_acquire_reads_real_source_from_offset_zero() {
        let (root, owner) = resource_fixture("mapping-real-source");
        let mut revocation = RevocationDomain::default();
        let lineage = revocation.mint_root();
        let mut resources = ResourceTableV1::with_buffer_limits(
            BufferLimitsV1::new(16, 4096, 4096).expect("valid mapping limits"),
        );
        let (source, _) = resources.insert_fs_handle(owner, crate::RightSet::READ, lineage);
        let mut backend = AllOpsBackend::default();
        let acquired = dispatch_host_op_v1_for_promotion_evidence(
            &mut backend,
            &CapabilityTableV1::default(),
            &revocation,
            &mut resources,
            HostOpV1::MappingAcquireFile,
            None,
            ResourceInputsV1::Target(source),
            &CanonicalRequestV1::MappingAcquireFile {
                length: 8,
                protection: MappingProtectionV1::ReadOnly,
            },
        )
        .expect("represented real-file mapping dispatch");
        let mapping = acquired.resource_token.expect("file-backed mapping token");
        let (region, _) = resources
            .resolve_mapping(mapping, crate::RightSet::READ)
            .expect("read-only file mapping resolves");
        assert_eq!(region.backing(), MappingBackingV1::FileBacked);
        assert_eq!(region.bounded_slice(0, 8), Ok(&b"resource"[..]));

        let pending = resources.begin_release(mapping).expect("mapping release");
        ResourceTableV1::finish_release_with(pending, &mut MappingReleaseBackend::default())
            .expect("represented mapping release");
        assert_eq!(resources.live_owned_capacity, 0);
        drop(resources);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Promise class: durable invariant. MEASURED: a backend that has not
    /// implemented native unmap returns exact `Unsupported` and does not treat
    /// dropping the in-process representation as a successful unmap. CLAIMED:
    /// a backend without native unmap fails closed rather than treating a drop
    /// as an unmap. THE GAP: later native promotion replaces this default and
    /// must independently prove the real syscall path.
    #[test]
    fn abi_s6_d1_default_backend_unmap_is_unavailable_not_a_silent_drop() {
        let region = MappingRegionV1::try_new_anonymous(4, MappingProtectionV1::ReadOnly)
            .expect("represented anonymous mapping");
        let mut backend = |_handle: crate::ResourceHandleV1| Ok(());
        assert_eq!(
            HostEffectBackendV1::resource_unmap(&mut backend, region),
            Err(IoErrorIdentityV1::Unsupported)
        );
    }

    /// Promise class: durable invariant. MEASURED: a backend unmap error becomes
    /// exact Mapping `ReleaseFailed`, the generation-checked token is already
    /// closed, and a second release makes no backend call. CLAIMED: Mapping and
    /// FsHandle share terminal fallible release rather than a retry transition.
    /// THE GAP: the error is injected; native munmap promotion is later work.
    #[test]
    fn abi_s6_d1_unmap_failure_is_typed_and_terminal() {
        let mut revocation = RevocationDomain::default();
        let lineage = revocation.mint_root();
        let region = MappingRegionV1::try_new_anonymous(8, MappingProtectionV1::ReadOnly)
            .expect("represented anonymous mapping");
        let mut table = ResourceTableV1::default();
        let (token, identity) = table
            .insert_mapping(region, Some(lineage))
            .expect("mapping fits owned-byte limits");
        assert!(matches!(
            table.resolve_mapping(token, crate::RightSet::WRITE),
            Err(ResourceErrorV1::RightNotHeld { required, held })
                if required == crate::RightSet::WRITE.bits()
                    && held == crate::RightSet::READ.bits()
        ));
        let pending = table.begin_release(token).expect("mapping release begins");
        let mut backend = MappingReleaseBackend {
            unmap_error: Some(IoErrorIdentityV1::Other(22)),
            ..MappingReleaseBackend::default()
        };

        assert_eq!(
            ResourceTableV1::finish_release_with(pending, &mut backend),
            Err(ResourceErrorV1::ReleaseFailed {
                schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: ResourceKindV1::Mapping,
                identity,
                io: IoErrorIdentityV1::Other(22),
            })
        );
        assert_eq!(backend.unmap_calls, 1);
        assert!(matches!(
            table.begin_release(token),
            Err(ResourceErrorV1::Closed)
        ));
        assert_eq!(backend.unmap_calls, 1, "failed unmap is terminal");
    }

    /// Promise class: durable invariant. MEASURED: finalizing one Buffer and
    /// one Mapping drops the Buffer without any backend call and sends only the
    /// Mapping through `resource_unmap`. CLAIMED: Mapping cannot be conflated
    /// with Buffer's total in-process release arm. THE GAP: filesystem close is
    /// independently covered by the established finalizer tests.
    #[test]
    fn abi_s6_d1_finalizer_distinguishes_mapping_unmap_from_buffer_drop() {
        let mut revocation = RevocationDomain::default();
        let lineage = revocation.mint_root();
        let mut table = ResourceTableV1::default();
        let (_, buffer_identity) = table.insert_buffer(4).expect("buffer");
        let region = MappingRegionV1::try_new_anonymous(16, MappingProtectionV1::ReadOnly)
            .expect("represented anonymous mapping");
        let (_, mapping_identity) = table
            .insert_mapping(region, Some(lineage))
            .expect("mapping fits owned-byte limits");
        let mut backend = MappingReleaseBackend {
            unmap_error: Some(IoErrorIdentityV1::Other(29)),
            ..MappingReleaseBackend::default()
        };

        assert_eq!(
            table.finalize_all_with(&mut backend),
            vec![
                ResourceSettlementObservationV1 {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::Buffer,
                    identity: buffer_identity,
                    outcome: ResourceSettlementOutcomeV1::Released,
                },
                ResourceSettlementObservationV1 {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::Mapping,
                    identity: mapping_identity,
                    outcome: ResourceSettlementOutcomeV1::ReleaseFailed(IoErrorIdentityV1::Other(
                        29,
                    )),
                },
            ]
        );
        assert_eq!(backend.unmap_calls, 1);
        assert_eq!(backend.close_calls, 0);
        assert_eq!(table.live_owned_capacity, 0);
    }

    /// Promise class: durable invariant. MEASURED: two independently admitted
    /// leases on one owned file keep a requested close pending after the first
    /// drain; the second drain yields exactly one close owner, and the retired
    /// token cannot settle again. CLAIMED: settlement waits for every admitted
    /// lease rather than merely one. THE GAP: this is the explicitly
    /// single-threaded drain mechanism; PX12 owns concurrent linearization.
    #[cfg(target_os = "linux")]
    #[test]
    fn resource_close_waits_for_the_last_of_multiple_admitted_leases() {
        let (root, owner) = resource_fixture("multi-lease");
        let mut revocation = RevocationDomain::default();
        let grant = CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("multi-lease".to_string()),
            crate::Cap::mint(crate::AUTH_FULL_ACCESS, "FS"),
            &mut revocation,
        );
        let mut table = ResourceTableV1::default();
        let (token, identity) =
            table.insert_fs_handle(owner, crate::RightSet::METADATA, grant.revocation_node);
        let first = table.admit_resources(&revocation, &[token]).unwrap();
        let second = table.admit_resources(&revocation, &[token]).unwrap();
        assert!(grant.revoke(&mut revocation));
        assert!(matches!(
            table.request_release(token),
            Ok(ResourceReleaseReadinessV1::Waiting)
        ));
        assert!(table.finish_admission(first).is_empty());
        assert!(matches!(
            table.resolve_fs_handle(token, crate::RightSet::METADATA),
            Err(ResourceErrorV1::Closed)
        ));
        let mut pending = table.finish_admission(second);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].identity, identity);
        let calls = std::cell::Cell::new(0);
        ResourceTableV1::finish_release_with(pending.pop().unwrap(), &mut |owner| {
            calls.set(calls.get() + 1);
            crate::close_resource_v1(owner)
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        })
        .unwrap();
        assert_eq!(calls.get(), 1);
        assert!(matches!(
            table.request_release(token),
            Err(ResourceErrorV1::Closed)
        ));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Caller-control only: this proves explicit finalization preserves every
    /// close result after invalidation; it does not claim the OS produced the
    /// injected error.
    #[cfg(target_os = "linux")]
    #[test]
    fn explicit_finalizer_settles_every_live_owner_once_and_records_failure() {
        let (root_a, owner_a) = resource_fixture("final-a");
        let (root_b, owner_b) = resource_fixture("final-b");
        let mut table = ResourceTableV1::default();
        let (token_a, identity_a) =
            table.insert_fs_handle_without_provenance_for_test(owner_a, crate::RightSet::METADATA);
        let (token_b, identity_b) =
            table.insert_fs_handle_without_provenance_for_test(owner_b, crate::RightSet::METADATA);
        let calls = std::cell::Cell::new(0);
        let settlements = table.finalize_all_with(&mut |owner| {
            let call = calls.get();
            calls.set(call + 1);
            drop(owner);
            if call == 0 {
                Ok(())
            } else {
                Err(IoErrorIdentityV1::Other(5))
            }
        });
        assert_eq!(calls.get(), 2);
        assert_eq!(
            settlements,
            vec![
                ResourceSettlementObservationV1 {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::FsHandle,
                    identity: identity_a,
                    outcome: ResourceSettlementOutcomeV1::Released,
                },
                ResourceSettlementObservationV1 {
                    schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                    resource_kind: ResourceKindV1::FsHandle,
                    identity: identity_b,
                    outcome: ResourceSettlementOutcomeV1::ReleaseFailed(IoErrorIdentityV1::Other(
                        5
                    ),),
                },
            ]
        );
        for token in [token_a, token_b] {
            assert!(matches!(
                table.resolve_fs_handle(token, crate::RightSet::METADATA),
                Err(ResourceErrorV1::Closed)
            ));
        }
        assert!(table.finalize_all_with(&mut |_| unreachable!()).is_empty());
        assert_eq!(calls.get(), 2, "explicit finalization never retries");
        for root in [root_a, root_b] {
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn stale_slot_reuse_wrap_retirement_and_real_consumer_are_distinct() {
        let (root_a, owner_a) = resource_fixture("a");
        let (root_b, owner_b) = resource_fixture("b");
        let (root_c, owner_c) = resource_fixture("c");
        let mut table = ResourceTableV1::default();
        let (stale, _) =
            table.insert_fs_handle_without_provenance_for_test(owner_a, crate::RightSet::METADATA);
        let metadata = crate::resource_metadata_v1(
            table
                .resolve_fs_handle(stale, crate::RightSet::METADATA)
                .unwrap()
                .0,
        )
        .unwrap();
        assert_eq!(metadata.size, 14);
        let pending = table.begin_release(stale).unwrap();
        ResourceTableV1::finish_release_with(pending, &mut |owner| {
            crate::close_resource_v1(owner)
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        })
        .unwrap();
        assert!(matches!(
            table.resolve_fs_handle(stale, crate::RightSet::METADATA),
            Err(ResourceErrorV1::Closed)
        ));

        let never_minted = ResourceTokenV1 {
            slot: stale.slot,
            generation: stale.generation + 1,
        };
        assert_eq!(
            table.identity(never_minted),
            Err(ResourceErrorV1::MalformedResource)
        );
        assert!(matches!(
            table.resolve_fs_handle(never_minted, crate::RightSet::METADATA),
            Err(ResourceErrorV1::MalformedResource)
        ));
        assert!(matches!(
            table.begin_release(never_minted),
            Err(ResourceErrorV1::MalformedResource)
        ));

        let (reused, second_identity) =
            table.insert_fs_handle_without_provenance_for_test(owner_b, crate::RightSet::METADATA);
        assert_eq!(reused.slot, stale.slot);
        assert_ne!(reused.generation, stale.generation);
        assert_eq!(second_identity, ResourceTraceIdentityV1(2));
        assert!(matches!(
            table.resolve_fs_handle(reused, crate::RightSet::READ),
            Err(ResourceErrorV1::RightNotHeld { .. })
        ));

        let wrapped = table.force_generation_for_test(reused, u32::MAX);
        let pending = table.begin_release(wrapped).unwrap();
        ResourceTableV1::finish_release_with(pending, &mut |owner| {
            crate::close_resource_v1(owner)
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        })
        .unwrap();
        let (after_wrap, third_identity) =
            table.insert_fs_handle_without_provenance_for_test(owner_c, crate::RightSet::METADATA);
        assert_ne!(
            after_wrap.slot, wrapped.slot,
            "wrapped slots retire permanently"
        );
        assert_eq!(third_identity, ResourceTraceIdentityV1(3));
        assert_eq!(
            table.identity(ResourceTokenV1 {
                slot: u32::MAX,
                generation: 1,
            }),
            Err(ResourceErrorV1::MalformedResource)
        );
        assert_eq!(
            table.identity(ResourceTokenV1 {
                slot: after_wrap.slot,
                generation: 0,
            }),
            Err(ResourceErrorV1::MalformedResource)
        );
        let pending = table.begin_release(after_wrap).unwrap();
        ResourceTableV1::finish_release_with(pending, &mut |owner| {
            crate::close_resource_v1(owner)
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        })
        .unwrap();
        for root in [root_a, root_b, root_c] {
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[cfg(target_os = "linux")]
    struct RealResourceBackend {
        root: crate::RootedHandle,
        metadata_calls: usize,
        metadata_error: Option<IoErrorIdentityV1>,
    }

    #[cfg(target_os = "linux")]
    impl HostEffectBackendV1 for RealResourceBackend {
        fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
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

        fn fs_open_resource(
            &mut self,
            _: &CapabilityGrantV1,
            path: &[u8],
            _: FsOpenModeV1,
        ) -> Result<crate::ResourceHandleV1, FileErrorCauseV1> {
            crate::open_resource_at_v1(
                &self.root,
                &crate::PathComponent::new(path).map_err(|error| {
                    FileErrorCauseV1::Io(io_error_identity_v1(&error.into_io_error()))
                })?,
                crate::OpenRequest::Read,
            )
            .map_err(|error| FileErrorCauseV1::Io(io_error_identity_v1(&error.into_io_error())))
        }

        /// `held.bin` stands for every stream.
        fn fs_open_standard_stream(
            &mut self,
            _: ConsoleStreamV1,
        ) -> Result<crate::ResourceHandleV1, IoErrorIdentityV1> {
            crate::open_resource_at_v1(
                &self.root,
                &crate::PathComponent::new(b"held.bin").unwrap(),
                crate::OpenRequest::Read,
            )
            .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        }

        fn fs_open_directory(
            &mut self,
            _: &CapabilityGrantV1,
            path: &[u8],
        ) -> Result<crate::ResourceHandleV1, FileErrorCauseV1> {
            crate::open_resource_at_v1(
                &self.root,
                &crate::PathComponent::new(path).map_err(|error| {
                    FileErrorCauseV1::Io(io_error_identity_v1(&error.into_io_error()))
                })?,
                crate::OpenRequest::ReadDirectory,
            )
            .map_err(|error| FileErrorCauseV1::Io(io_error_identity_v1(&error.into_io_error())))
        }

        fn fs_resource_metadata(
            &mut self,
            handle: &crate::ResourceHandleV1,
        ) -> Result<FileMetadataV1, IoErrorIdentityV1> {
            self.metadata_calls += 1;
            if let Some(error) = self.metadata_error {
                return Err(error);
            }
            crate::resource_metadata_v1(handle)
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        }
    }

    #[cfg(target_os = "linux")]
    struct DirectoryDispatchFixture {
        root: std::path::PathBuf,
        backend: RealResourceBackend,
        capabilities: CapabilityTableV1,
        revocation: RevocationDomain,
        resources: ResourceTableV1,
        capability: CapabilityTokenV1,
    }

    #[cfg(target_os = "linux")]
    impl DirectoryDispatchFixture {
        fn new(case: &str) -> Self {
            let root = std::env::temp_dir().join(format!("ken-abi-s2-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("directory")).unwrap();
            std::fs::write(root.join("file"), b"file data").unwrap();
            let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
            let metadata = crate::metadata(&rooted).unwrap();
            let cap = crate::Cap::mint_scoped(
                crate::AUTH_READ_ONLY,
                "FS",
                crate::FsScope::root(
                    crate::RightSet::READ.union(crate::RightSet::ENUMERATE),
                    crate::FsHandle::Posix(rooted.clone()),
                    crate::FsIdentity::Posix {
                        device: metadata.identity.device,
                        inode: metadata.identity.inode,
                    },
                    crate::SymlinkPolicy::NoFollow,
                ),
            );
            let mut revocation = RevocationDomain::default();
            let mut capabilities = CapabilityTableV1::default();
            let capability = capabilities.insert(CapabilityGrantV1::mint_root(
                crate::program_caps_fs_trace_identity_v1(), cap, &mut revocation,
            ));
            Self {
                root,
                backend: RealResourceBackend { root: rooted, metadata_calls: 0, metadata_error: None },
                capabilities,
                revocation,
                resources: ResourceTableV1::default(),
                capability,
            }
        }

        fn call(
            &mut self,
            op: HostOpV1,
            resource: ResourceInputsV1,
            request: CanonicalRequestV1,
        ) -> HostDispatchReplyV1 {
            let capability = matches!(op, HostOpV1::FsOpenDirectory | HostOpV1::FsOpen)
                .then_some(self.capability);
            dispatch_host_op_v1(
                &mut self.backend, &self.capabilities, &self.revocation, &mut self.resources,
                op, capability, resource, &request,
            )
            .expect("shared dispatch returns a typed reply")
        }

        fn open_directory(&mut self) -> ResourceTokenV1 {
            self.call(
                HostOpV1::FsOpenDirectory,
                ResourceInputsV1::None,
                CanonicalRequestV1::FsOpenDirectory { path: b"directory".to_vec() },
            )
            .resource_token
            .expect("the directory is acquired")
        }

        fn batch(&mut self, target: ResourceTokenV1) -> CanonicalOutcomeV1 {
            self.call(
                HostOpV1::FsReadDirectoryBatch,
                ResourceInputsV1::Target(target),
                CanonicalRequestV1::FsReadDirectoryBatch,
            ).outcome
        }
    }

    #[cfg(target_os = "linux")]
    impl Drop for DirectoryDispatchFixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// Durable invariant: the two crossed reads fail at rights admission,
    /// and both descriptor populations still settle normally.
    #[cfg(target_os = "linux")]
    #[test]
    fn directory_stream_and_positioned_read_rights_are_disjoint() {
        let mut f = DirectoryDispatchFixture::new("partition");
        let directory = f.open_directory();
        let file = f.call(
            HostOpV1::FsOpen,
            ResourceInputsV1::None,
            CanonicalRequestV1::FsOpen { path: b"file".to_vec(), mode: FsOpenModeV1::Read },
        ).resource_token.expect("the read file is acquired");
        let buffer = f.call(
            HostOpV1::BufferAllocate,
            ResourceInputsV1::None,
            CanonicalRequestV1::BufferAllocate { capacity: 4 },
        ).resource_token.expect("the positioned read has a valid buffer");
        let denied = |required: crate::RightSet, held: crate::RightSet| {
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
                required: required.bits(), held: held.bits(),
            }))
        };
        assert_eq!(
            f.call(
                HostOpV1::FsReadAt,
                ResourceInputsV1::FileBuffer { file: directory, buffer },
                CanonicalRequestV1::FsReadAt { file_offset: 0, buffer_start: 0, length: 4 },
            ).outcome,
            denied(crate::RightSet::READ, crate::RightSet::ENUMERATE),
        );
        assert_eq!(f.batch(file), denied(crate::RightSet::ENUMERATE, crate::RightSet::READ));
        for token in [directory, file, buffer] {
            assert!(matches!(
                f.call(HostOpV1::ResourceRelease, ResourceInputsV1::Target(token),
                    CanonicalRequestV1::ResourceRelease).outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_))
            ));
        }
    }

    /// Promise class: durable invariant (spec 38 §1.14.2).
    ///
    /// MEASURED: after a removal, the batch of a handle that has not been read
    /// and of one that has ended; and with the file offset of the held
    /// directory set back to its start, the batch of a handle that has not
    /// ended and of one that has. CLAIMED: a removed directory is at its end,
    /// and a handle that has ended stays so whatever a read would give. THE
    /// GAP: Ken has no operation that sets the offset back; the test does it
    /// to make a second read find entries.
    #[cfg(target_os = "linux")]
    #[test]
    fn directory_end_is_sticky_and_a_removed_directory_is_at_its_end() {
        use std::io::Seek;
        let end = CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEnd);
        let mut f = DirectoryDispatchFixture::new("removed");
        let exhausted = f.open_directory();
        let unread = f.open_directory();
        assert_eq!(f.batch(exhausted), end);
        std::fs::remove_dir(f.root.join("directory")).unwrap();
        assert_eq!(f.batch(unread), end, "unread handle");
        assert_eq!(f.batch(exhausted), end, "handle already at End");

        let mut f = DirectoryDispatchFixture::new("rewound");
        std::fs::write(f.root.join("directory/x"), b"").unwrap();
        let [begun, ended] = [(); 2].map(|()| f.open_directory());
        let entries = f.batch(begun);
        assert_ne!(entries, end, "precondition: the directory has an entry");
        assert_eq!(f.batch(ended), entries);
        assert_eq!(f.batch(ended), end);
        for token in [begun, ended] {
            let (handle, _, _) = f.resources.resolve_directory_mut(token).unwrap();
            (&handle.inner.0).rewind().unwrap();
        }
        assert_eq!(f.batch(begun), entries, "read again from the start");
        assert_eq!(f.batch(ended), end, "not read again");
    }

    /// Promise class: durable invariant (spec 38 §1.18).
    ///
    /// MEASURED: beside a handle that a grant opened, a held standard input: its
    /// rights, a description of each after the grant is revoked, and a mapping of
    /// the held input. CLAIMED: no grant stands behind a held stream or a mapping of
    /// it, so revoking one ends neither. THE GAP: the stream is a file of the test,
    /// and a program cannot revoke a grant.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_held_standard_stream_has_no_grant_to_revoke() {
        let root =
            std::env::temp_dir().join(format!("ken-held-stream-grant-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"resource-bytes").unwrap();
        let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
        let identity = crate::metadata(&rooted).unwrap().identity;
        let mut revocation = RevocationDomain::default();
        let scope = crate::FsScope::root(
            crate::RightSet::METADATA,
            crate::FsHandle::Posix(rooted.clone()),
            crate::FsIdentity::Posix {
                device: identity.device,
                inode: identity.inode,
            },
            crate::SymlinkPolicy::NoFollow,
        );
        let grant = CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("held-stream".to_string()),
            crate::Cap::mint_scoped(crate::AUTH_READ_ONLY, "FS", scope),
            &mut revocation,
        );
        let node = grant.revocation_node;
        let mut capabilities = CapabilityTableV1::default();
        let capability = capabilities.insert(grant);
        let mut resources = ResourceTableV1::default();
        let mut backend = RealResourceBackend {
            root: rooted,
            metadata_calls: 0,
            metadata_error: None,
        };
        let mut dispatch = |revocation: &RevocationDomain, operation, capability, input, request| {
            dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                revocation,
                &mut resources,
                operation,
                capability,
                input,
                &request,
            )
            .unwrap()
        };
        let opened = dispatch(
            &revocation,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            CanonicalRequestV1::FsOpen {
                path: b"held.bin".to_vec(),
                mode: FsOpenModeV1::Metadata,
            },
        )
        .resource_token
        .unwrap();
        let held = dispatch(
            &revocation,
            HostOpV1::FsOpenStandardStream,
            None,
            ResourceInputsV1::None,
            CanonicalRequestV1::FsOpenStandardStream {
                stream: ConsoleStreamV1::Stdin,
            },
        )
        .resource_token
        .unwrap();
        assert!(revocation.revoke(node));
        let mut describe = |token| {
            dispatch(
                &revocation,
                HostOpV1::FsHandleMetadata,
                None,
                ResourceInputsV1::Target(token),
                CanonicalRequestV1::FsHandleMetadata,
            )
            .outcome
        };
        assert_eq!(
            describe(opened),
            CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))
        );
        assert!(matches!(
            describe(held),
            CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(_))
        ));
        let mapping = dispatch(
            &revocation,
            HostOpV1::MappingAcquireFile,
            None,
            ResourceInputsV1::Target(held),
            CanonicalRequestV1::MappingAcquireFile {
                length: 8,
                protection: MappingProtectionV1::Writable,
            },
        );
        assert!(mapping.resource_token.is_some(), "{:?}", mapping.outcome);
        std::fs::remove_dir_all(root).unwrap();
        let [input, output, error] = [
            ConsoleStreamV1::Stdin,
            ConsoleStreamV1::Stdout,
            ConsoleStreamV1::Stderr,
        ]
        .map(ConsoleStreamV1::handle_rights);
        let metadata = crate::RightSet::METADATA;
        assert_eq!(input, crate::RightSet::READ.union(metadata));
        assert_eq!([output, error], [metadata, metadata]);
    }

    /// Promise class: durable discriminator. MEASURED: a metadata resource
    /// acquired under a grandchild is denied with exact canonical `Revoked` and
    /// zero backend visits after its parent is revoked, while a sibling-backed
    /// resource remains live. Clearing only the denied slot's provenance makes
    /// the same token reach a known backend I/O error; released, never-minted,
    /// insufficient-right, and wrong-kind controls retain their old identities.
    /// CLAIMED: a token-only resource operation admits through the acquiring
    /// node's full ancestry without conflating withdrawal with lifetime, rights,
    /// kind, or host-I/O errors. THE GAP: this is the current single-process,
    /// single-threaded domain; distributed and concurrent revocation are out of
    /// contract.
    #[cfg(target_os = "linux")]
    #[test]
    fn resource_tokens_admit_through_acquiring_lineage_without_error_collapse() {
        let root =
            std::env::temp_dir().join(format!("ken-revoke-d2-resource-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"resource-bytes").unwrap();
        let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
        let metadata = crate::metadata(&rooted).unwrap();
        let capability = || {
            crate::Cap::mint_scoped(
                crate::AUTH_READ_ONLY,
                "FS",
                crate::FsScope::root(
                    crate::RightSet::READ.union(crate::RightSet::METADATA),
                    crate::FsHandle::Posix(rooted.clone()),
                    crate::FsIdentity::Posix {
                        device: metadata.identity.device,
                        inode: metadata.identity.inode,
                    },
                    crate::SymlinkPolicy::NoFollow,
                ),
            )
        };

        let mut revocation = RevocationDomain::default();
        let root_grant = CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("resource-root".to_string()),
            capability(),
            &mut revocation,
        );
        let child = root_grant
            .attenuate(
                CapabilityTraceIdentity("resource-child".to_string()),
                capability(),
                &mut revocation,
            )
            .unwrap();
        let grandchild = child
            .attenuate(
                CapabilityTraceIdentity("resource-grandchild".to_string()),
                capability(),
                &mut revocation,
            )
            .unwrap();
        let sibling = root_grant
            .attenuate(
                CapabilityTraceIdentity("resource-sibling".to_string()),
                capability(),
                &mut revocation,
            )
            .unwrap();
        let mut capabilities = CapabilityTableV1::default();
        let grandchild_capability = capabilities.insert(grandchild);
        let sibling_capability = capabilities.insert(sibling);
        let mut resources = ResourceTableV1::default();
        let mut backend = RealResourceBackend {
            root: rooted,
            metadata_calls: 0,
            metadata_error: None,
        };
        let open = |backend: &mut RealResourceBackend,
                    resources: &mut ResourceTableV1,
                    capability,
                    mode| {
            dispatch_host_op_v1(
                backend,
                &capabilities,
                &revocation,
                resources,
                HostOpV1::FsOpen,
                Some(capability),
                ResourceInputsV1::None,
                &CanonicalRequestV1::FsOpen {
                    path: b"held.bin".to_vec(),
                    mode,
                },
            )
            .unwrap()
            .resource_token
            .unwrap()
        };
        let grandchild_resource = open(
            &mut backend,
            &mut resources,
            grandchild_capability,
            FsOpenModeV1::Metadata,
        );
        let read_only_resource = open(
            &mut backend,
            &mut resources,
            grandchild_capability,
            FsOpenModeV1::Read,
        );
        let sibling_resource = open(
            &mut backend,
            &mut resources,
            sibling_capability,
            FsOpenModeV1::Metadata,
        );
        let metadata_request = CanonicalRequestV1::FsHandleMetadata;
        let metadata_operation =
            |backend: &mut RealResourceBackend, resources: &mut ResourceTableV1, token| {
                dispatch_host_op_v1(
                    backend,
                    &capabilities,
                    &revocation,
                    resources,
                    HostOpV1::FsHandleMetadata,
                    None,
                    ResourceInputsV1::Target(token),
                    &metadata_request,
                )
                .unwrap()
            };

        let live = metadata_operation(&mut backend, &mut resources, grandchild_resource);
        let CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(live_metadata)) =
            live.outcome
        else {
            panic!("expected live resource metadata: {:?}", live.outcome);
        };
        assert_eq!(
            (live_metadata.size, live_metadata.kind),
            (14, FsNodeKindV1::File)
        );
        assert_eq!(backend.metadata_calls, 1);

        assert!(child.revoke(&mut revocation));
        let metadata_operation =
            |backend: &mut RealResourceBackend, resources: &mut ResourceTableV1, token| {
                dispatch_host_op_v1(
                    backend,
                    &capabilities,
                    &revocation,
                    resources,
                    HostOpV1::FsHandleMetadata,
                    None,
                    ResourceInputsV1::Target(token),
                    &metadata_request,
                )
                .unwrap()
            };
        let copied_resource_token = grandchild_resource;
        let denied = metadata_operation(&mut backend, &mut resources, copied_resource_token);
        assert_eq!(
            denied.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))
        );
        assert!(denied.resource_bindings.is_empty());
        assert_eq!(backend.metadata_calls, 1, "revocation precedes the backend");

        let sibling_live = metadata_operation(&mut backend, &mut resources, sibling_resource);
        assert!(matches!(
            sibling_live.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(_))
        ));
        assert_eq!(backend.metadata_calls, 2, "sibling lineage remains live");

        let ResourceSlotStateV1::Live { provenance, .. } =
            &mut resources.slots[grandchild_resource.slot as usize].state
        else {
            panic!("the denied resource remains live until settlement")
        };
        *provenance = None;
        backend.metadata_error = Some(IoErrorIdentityV1::NotFound);
        let bypass_control = metadata_operation(&mut backend, &mut resources, grandchild_resource);
        assert_eq!(
            bypass_control.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::NotFound))
        );
        assert_eq!(
            backend.metadata_calls, 3,
            "clearing only resource provenance must make the denial vanish"
        );
        backend.metadata_error = None;

        let ResourceSlotStateV1::Live { provenance, .. } =
            &mut resources.slots[read_only_resource.slot as usize].state
        else {
            panic!("the read-only resource remains live")
        };
        *provenance = None;
        let insufficient = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsSetLength,
            None,
            ResourceInputsV1::Target(read_only_resource),
            &CanonicalRequestV1::FsSetLength { length: 0 },
        )
        .unwrap();
        assert_eq!(
            insufficient.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
                required: crate::RightSet::WRITE.bits(),
                held: crate::RightSet::READ.union(crate::RightSet::METADATA).bits(),
            }))
        );

        let buffer = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::BufferAllocate,
            None,
            ResourceInputsV1::None,
            &CanonicalRequestV1::BufferAllocate { capacity: 1 },
        )
        .unwrap()
        .resource_token
        .unwrap();
        assert!(matches!(
            metadata_operation(&mut backend, &mut resources, buffer).outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                ResourceErrorV1::ResourceKindMismatch {
                    expected: ResourceKindV1::FsHandle,
                    actual: ResourceKindV1::Buffer,
                }
            ))
        ));
        assert_eq!(
            metadata_operation(
                &mut backend,
                &mut resources,
                ResourceTokenV1 {
                    slot: u32::MAX,
                    generation: 1,
                },
            )
            .outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                ResourceErrorV1::MalformedResource
            ))
        );

        let release =
            |backend: &mut RealResourceBackend, resources: &mut ResourceTableV1, token| {
                dispatch_host_op_v1(
                    backend,
                    &capabilities,
                    &revocation,
                    resources,
                    HostOpV1::ResourceRelease,
                    None,
                    ResourceInputsV1::Target(token),
                    &CanonicalRequestV1::ResourceRelease,
                )
                .unwrap()
            };
        assert!(matches!(
            release(&mut backend, &mut resources, grandchild_resource).outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_))
        ));
        assert_eq!(
            metadata_operation(&mut backend, &mut resources, grandchild_resource).outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::Closed))
        );
        for token in [read_only_resource, sibling_resource, buffer] {
            assert!(matches!(
                release(&mut backend, &mut resources, token).outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_))
            ));
        }
        assert_eq!(backend.metadata_calls, 3);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    fn resource_lane(root: &std::path::Path) -> Vec<EffectEvent> {
        let root_path = crate::RootPath::new(root).unwrap();
        let root_handle = crate::open_root(&root_path).unwrap();
        let metadata = crate::metadata(&root_handle).unwrap();
        let cap = crate::Cap::mint_scoped(
            crate::AUTH_READ_ONLY,
            "FS",
            crate::FsScope::root(
                crate::RightSet::METADATA,
                crate::FsHandle::Posix(root_handle.clone()),
                crate::FsIdentity::Posix {
                    device: metadata.identity.device,
                    inode: metadata.identity.inode,
                },
                crate::SymlinkPolicy::NoFollow,
            ),
        );
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let capability = capabilities.insert(CapabilityGrantV1::mint_root(
            crate::program_caps_fs_trace_identity_v1(),
            cap,
            &mut revocation,
        ));
        let mut resources = ResourceTableV1::default();
        let mut backend = RealResourceBackend {
            root: root_handle,
            metadata_calls: 0,
            metadata_error: None,
        };
        let mut events = Vec::new();
        let open_request = CanonicalRequestV1::FsOpen {
            path: b"held.bin".to_vec(),
            mode: FsOpenModeV1::Metadata,
        };
        let open = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            &open_request,
        )
        .unwrap();
        let token = open.resource_token.unwrap();
        append_dispatch_events(&mut events, HostOpV1::FsOpen, open_request, &open);
        for (sequence, operation, request) in [
            (
                1,
                HostOpV1::FsHandleMetadata,
                CanonicalRequestV1::FsHandleMetadata,
            ),
            (
                2,
                HostOpV1::ResourceRelease,
                CanonicalRequestV1::ResourceRelease,
            ),
        ] {
            let reply = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                None,
                ResourceInputsV1::Target(token),
                &request,
            )
            .unwrap();
            assert_eq!(events.len() as u64, sequence);
            append_dispatch_events(&mut events, operation, request, &reply);
        }
        events
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn distinct_host_roots_have_byte_identical_resource_lifecycle_observations() {
        let left = std::env::temp_dir().join(format!("ken-px7r-left-{}", std::process::id()));
        let right = std::env::temp_dir().join(format!("ken-px7r-right-{}", std::process::id()));
        for root in [&left, &right] {
            let _ = std::fs::remove_dir_all(root);
            std::fs::create_dir_all(root).unwrap();
        }
        // Share the metadata subject, not the scope or resource identity.
        // Distinct file copies would legitimately disagree on inode and times.
        std::fs::write(left.join("held.bin"), b"same-bytes").unwrap();
        std::fs::hard_link(left.join("held.bin"), right.join("held.bin")).unwrap();
        let left_events = resource_lane(&left);
        let right_events = resource_lane(&right);
        assert_eq!(left_events, right_events);
        assert_eq!(
            left_events
                .iter()
                .map(|event| event.resource_bindings.clone())
                .collect::<Vec<_>>(),
            vec![vec![(ResourceBindingRole::Target, ResourceTraceIdentityV1(1))]; 3]
        );
        std::fs::remove_dir_all(left).unwrap();
        std::fs::remove_dir_all(right).unwrap();
    }

    #[test]
    fn fs_open_denial_remains_a_capability_error_before_resource_mint() {
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let capability = capabilities.insert(CapabilityGrantV1::mint_root(
            crate::program_caps_fs_trace_identity_v1(),
            crate::Cap::mint(crate::AUTH_NO_ACCESS, "FS"),
            &mut revocation,
        ));
        let mut resources = ResourceTableV1::default();
        let mut backend = AllOpsBackend::default();
        let request = CanonicalRequestV1::FsOpen {
            path: b"denied".to_vec(),
            mode: FsOpenModeV1::Metadata,
        };
        let reply = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            &request,
        )
        .unwrap();
        assert!(matches!(
            reply.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                cause: FileErrorCauseV1::Capability(_),
                ..
            }))
        ));
        assert!(reply.resource_token.is_none());
        assert!(backend.0.is_empty(), "denial precedes every host leaf");
    }

    /// Promise class: durable invariant (ADR 0021, "Ken surface and authority";
    /// spec 38 §1.3.1).
    ///
    /// MEASURED: for a grant and an open mode, the answer to one operation on
    /// the handle, with both numbers of a refusal. CLAIMED: a handle holds the
    /// right of its mode, the metadata right if and only if its grant has it,
    /// and no other right of the grant. THE GAP: the backend here opens every
    /// mode for reading; `rt_fs_metadata_of_an_open_file` has the real opens.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_handle_holds_its_mode_right_and_the_metadata_right_of_its_grant() {
        use crate::RightSet;
        let root =
            std::env::temp_dir().join(format!("ken-handle-rights-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"held-resource").unwrap();
        let read = FsOpenModeV1::Read;
        let write = FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep);
        let existing = FsOpenModeV1::WriteExisting;
        let metadata = CanonicalRequestV1::FsHandleMetadata;
        let set_length = CanonicalRequestV1::FsSetLength { length: 0 };
        let read_at = CanonicalRequestV1::FsReadAt {
            file_offset: 0,
            buffer_start: 0,
            length: 4,
        };
        let with_metadata = RightSet::READ.union(RightSet::METADATA);
        let (partial, full) = (crate::AUTH_READ_ONLY, crate::AUTH_FULL_ACCESS);
        // The refusal, or the size in the record.
        for (authority, granted, mode, request, expected) in [
            (partial, RightSet::READ, read, &metadata, Err((32, 1))),
            (partial, with_metadata, read, &metadata, Ok(13)),
            (full, RightSet::ALL, write, &metadata, Ok(13)),
            (full, RightSet::ALL, read, &set_length, Err((2, 33))),
            (full, RightSet::ALL, write, &read_at, Err((1, 38))),
            (full, RightSet::ALL, existing, &metadata, Ok(13)),
            (full, RightSet::WRITE, existing, &metadata, Err((32, 2))),
            (full, RightSet::ALL, existing, &read_at, Err((1, 34))),
        ] {
            let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
            let identity = crate::metadata(&rooted).unwrap().identity;
            let cap = crate::Cap::mint_scoped(
                authority,
                "FS",
                crate::FsScope::root(
                    granted,
                    crate::FsHandle::Posix(rooted.clone()),
                    crate::FsIdentity::Posix {
                        device: identity.device,
                        inode: identity.inode,
                    },
                    crate::SymlinkPolicy::NoFollow,
                ),
            );
            let mut revocation = RevocationDomain::default();
            let mut capabilities = CapabilityTableV1::default();
            let capability = capabilities.insert(CapabilityGrantV1::mint_root(
                crate::program_caps_fs_trace_identity_v1(),
                cap,
                &mut revocation,
            ));
            let mut resources = ResourceTableV1::default();
            let mut backend = RealResourceBackend {
                root: rooted,
                metadata_calls: 0,
                metadata_error: None,
            };
            let mut call = |operation, capability, resource, request: &CanonicalRequestV1| {
                dispatch_host_op_v1(
                    &mut backend,
                    &capabilities,
                    &revocation,
                    &mut resources,
                    operation,
                    capability,
                    resource,
                    request,
                )
                .unwrap()
            };
            let path = b"held.bin".to_vec();
            let file = call(
                HostOpV1::FsOpen,
                Some(capability),
                ResourceInputsV1::None,
                &CanonicalRequestV1::FsOpen { path, mode },
            )
            .resource_token
            .expect("the file opens");
            let (operation, resource) = match request {
                CanonicalRequestV1::FsReadAt { .. } => {
                    let buffer = call(
                        HostOpV1::BufferAllocate,
                        None,
                        ResourceInputsV1::None,
                        &CanonicalRequestV1::BufferAllocate { capacity: 4 },
                    )
                    .resource_token
                    .expect("a buffer");
                    (
                        HostOpV1::FsReadAt,
                        ResourceInputsV1::FileBuffer { file, buffer },
                    )
                }
                CanonicalRequestV1::FsSetLength { .. } => {
                    (HostOpV1::FsSetLength, ResourceInputsV1::Target(file))
                }
                _ => (HostOpV1::FsHandleMetadata, ResourceInputsV1::Target(file)),
            };
            let answer = match call(operation, None, resource, request).outcome {
                CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(record)) => {
                    Ok(record.size)
                }
                CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                    ResourceErrorV1::RightNotHeld { required, held },
                )) => Err((required, held)),
                other => panic!("{granted:?} {mode:?} {request:?}: {other:?}"),
            };
            assert_eq!(answer, expected, "{granted:?} {mode:?} {request:?}");
            let released = call(
                HostOpV1::ResourceRelease,
                None,
                ResourceInputsV1::Target(file),
                &CanonicalRequestV1::ResourceRelease,
            );
            assert!(matches!(
                released.outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_))
            ));
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Promise class: durable invariant. MEASURED: set-length changes the
    /// extent of a held WRITE descriptor, preserves its prefix, zero-fills
    /// extension and refuses a READ descriptor. CLAIMED: real host extent
    /// semantics and WRITE admission. THE GAP: surface parity is tested in Verify.
    #[cfg(target_os = "linux")]
    #[test]
    fn descriptor_set_length_preserves_extent_and_rights() {
        let root =
            std::env::temp_dir().join(format!("ken-abi-s1-descriptors-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"abcdef").unwrap();
        let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
        let leaf = crate::PathComponent::new(b"held.bin").unwrap();
        let read = crate::open_resource_at_v1(&rooted, &leaf, crate::OpenRequest::Read).unwrap();
        let write =
            crate::open_resource_at_v1(&rooted, &leaf, crate::OpenRequest::CreateOrKeep).unwrap();
        let mut resources = ResourceTableV1::default();
        let (read_token, _) =
            resources.insert_fs_handle_without_provenance_for_test(read, crate::RightSet::READ);
        let (write_token, _) =
            resources.insert_fs_handle_without_provenance_for_test(write, crate::RightSet::WRITE);
        let capabilities = CapabilityTableV1::default();
        let revocation = RevocationDomain::default();
        let mut backend = RealResourceBackend {
            root: rooted,
            metadata_calls: 0,
            metadata_error: None,
        };

        let truncate_without_write = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsSetLength,
            None,
            ResourceInputsV1::Target(read_token),
            &CanonicalRequestV1::FsSetLength { length: 3 },
        )
        .unwrap();
        assert_eq!(
            truncate_without_write.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
                required: crate::RightSet::WRITE.bits(),
                held: crate::RightSet::READ.bits(),
            }))
        );

        for (length, expected) in [(3, b"abc".as_slice()), (5, b"abc\0\0".as_slice())] {
            let reply = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::FsSetLength,
                None,
                ResourceInputsV1::Target(write_token),
                &CanonicalRequestV1::FsSetLength { length },
            )
            .unwrap();
            assert_eq!(
                reply.outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit)
            );
            assert_eq!(std::fs::read(root.join("held.bin")).unwrap(), expected);
        }

        drop(resources);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Promise class: durable invariant. MEASURED: both typed sync modes reach
    /// the held-handle helper successfully with WRITE, while the same request
    /// on an otherwise-live READ handle is denied before host access. CLAIMED:
    /// ABI-S1 D3 preserves the full/data distinction under one WRITE-gated
    /// operation. THE GAP: this does not establish filesystem durability.
    #[cfg(target_os = "linux")]
    #[test]
    fn abi_s1_sync_modes_execute_and_share_the_write_right() {
        let root = std::env::temp_dir().join(format!("ken-abi-s1-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"payload").unwrap();
        let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
        let leaf = crate::PathComponent::new(b"held.bin").unwrap();
        let read = crate::open_resource_at_v1(&rooted, &leaf, crate::OpenRequest::Read).unwrap();
        let write =
            crate::open_resource_at_v1(&rooted, &leaf, crate::OpenRequest::CreateOrKeep).unwrap();
        let mut resources = ResourceTableV1::default();
        let (read_token, _) =
            resources.insert_fs_handle_without_provenance_for_test(read, crate::RightSet::READ);
        let (write_token, _) =
            resources.insert_fs_handle_without_provenance_for_test(write, crate::RightSet::WRITE);
        let capabilities = CapabilityTableV1::default();
        let revocation = RevocationDomain::default();
        let mut backend = RealResourceBackend {
            root: rooted,
            metadata_calls: 0,
            metadata_error: None,
        };

        for mode in [FsSyncModeV1::SyncFull, FsSyncModeV1::SyncData] {
            let reply = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::FsSync,
                None,
                ResourceInputsV1::Target(write_token),
                &CanonicalRequestV1::FsSync { mode },
            )
            .unwrap();
            assert_eq!(
                reply.outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit)
            );
        }

        let denied = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsSync,
            None,
            ResourceInputsV1::Target(read_token),
            &CanonicalRequestV1::FsSync {
                mode: FsSyncModeV1::SyncData,
            },
        )
        .unwrap();
        assert_eq!(
            denied.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
                required: crate::RightSet::WRITE.bits(),
                held: crate::RightSet::READ.bits(),
            }))
        );

        drop(resources);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[derive(Default)]
    struct DescriptorErrorBackend {
        set_length_calls: usize,
        sync_modes: Vec<FsSyncModeV1>,
    }

    impl HostEffectBackendV1 for DescriptorErrorBackend {
        fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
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

        fn fs_resource_set_length(
            &mut self,
            _: &crate::ResourceHandleV1,
            _: u64,
        ) -> Result<(), IoErrorIdentityV1> {
            self.set_length_calls += 1;
            Err(IoErrorIdentityV1::Other(902))
        }

        fn fs_resource_sync(
            &mut self,
            _: &crate::ResourceHandleV1,
            mode: FsSyncModeV1,
        ) -> Result<(), IoErrorIdentityV1> {
            self.sync_modes.push(mode);
            Err(IoErrorIdentityV1::Other(match mode {
                FsSyncModeV1::SyncFull => 903,
                FsSyncModeV1::SyncData => 904,
            }))
        }
    }

    /// Promise class: durable invariant. MEASURED: dispatch on a live writable
    /// handle returns InvalidOffset and makes zero backend calls for 2^63.
    /// CLAIMED: direct dispatch cannot bypass the setLength width check.
    /// THE GAP: this exercises the shared executor, not either lane's seat.
    #[cfg(target_os = "linux")]
    #[test]
    fn set_length_host_width_refuses_before_backend() {
        let (root, owner) = resource_fixture("set-length-host-width");
        let mut resources = ResourceTableV1::default();
        let mut revocation = RevocationDomain::default();
        let lineage = revocation.mint_root();
        let (token, _) = resources.insert_fs_handle(owner, crate::RightSet::WRITE, lineage);
        let mut backend = DescriptorErrorBackend::default();
        let reply = dispatch_host_op_v1(
            &mut backend,
            &CapabilityTableV1::default(),
            &revocation,
            &mut resources,
            HostOpV1::FsSetLength,
            None,
            ResourceInputsV1::Target(token),
            &CanonicalRequestV1::FsSetLength { length: 1 << 63 },
        )
        .unwrap();
        drop(resources);
        std::fs::remove_dir_all(root).unwrap();

        assert_eq!(
            (reply.outcome, backend.set_length_calls),
            (CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::InvalidOffset)), 0),
            "dispatch outcome and backend setLength calls"
        );
    }

    /// Promise class: durable invariant. MEASURED: distinct injected I/O
    /// failures cross setLength and both sync modes as Io. CLAIMED: exact
    /// cause and error class survive dispatch. THE GAP: injected failures
    /// prove error mapping, not OS errno origin.
    #[cfg(target_os = "linux")]
    #[test]
    fn descriptor_failures_preserve_their_error_classes() {
        let (root, owner) = resource_fixture("descriptor-error");
        let mut resources = ResourceTableV1::default();
        let rights = crate::RightSet::WRITE;
        let mut revocation = RevocationDomain::default();
        let lineage = revocation.mint_root();
        let (token, _) = resources.insert_fs_handle(owner, rights, lineage);
        let capabilities = CapabilityTableV1::default();
        let mut backend = DescriptorErrorBackend::default();

        let set_length = dispatch_host_op_v1_for_promotion_evidence(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsSetLength,
            None,
            ResourceInputsV1::Target(token),
            &CanonicalRequestV1::FsSetLength { length: 11 },
        )
        .unwrap();
        assert_eq!(
            set_length.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Other(902)))
        );
        for (mode, raw) in [(FsSyncModeV1::SyncFull, 903), (FsSyncModeV1::SyncData, 904)] {
            let sync = dispatch_host_op_v1_for_promotion_evidence(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::FsSync,
                None,
                ResourceInputsV1::Target(token),
                &CanonicalRequestV1::FsSync { mode },
            )
            .unwrap();
            assert_eq!(
                sync.outcome,
                CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Other(raw)))
            );
        }
        assert_eq!(backend.set_length_calls, 1);
        assert_eq!(
            backend.sync_modes,
            [FsSyncModeV1::SyncFull, FsSyncModeV1::SyncData]
        );

        drop(resources);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    struct PositionedBackend {
        root: crate::RootedHandle,
        write_limit: Option<usize>,
        write_calls: usize,
    }

    #[cfg(target_os = "linux")]
    impl HostEffectBackendV1 for PositionedBackend {
        fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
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

        fn fs_open_resource(
            &mut self,
            _: &CapabilityGrantV1,
            path: &[u8],
            mode: FsOpenModeV1,
        ) -> Result<crate::ResourceHandleV1, FileErrorCauseV1> {
            let leaf = crate::PathComponent::new(path).map_err(|error| {
                FileErrorCauseV1::Io(io_error_identity_v1(&error.into_io_error()))
            })?;
            let request = match mode {
                FsOpenModeV1::Read | FsOpenModeV1::Metadata => crate::OpenRequest::Read,
                FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNew) => {
                    crate::OpenRequest::CreateNew
                }
                FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNewPrivate) => {
                    crate::OpenRequest::CreateNewPrivate
                }
                FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate) => {
                    crate::OpenRequest::CreateOrTruncate
                }
                FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep) => {
                    crate::OpenRequest::CreateOrKeep
                }
                FsOpenModeV1::WriteExisting => crate::OpenRequest::WriteExisting,
            };
            crate::open_resource_at_v1(&self.root, &leaf, request)
                .map_err(|error| FileErrorCauseV1::Io(io_error_identity_v1(&error.into_io_error())))
        }

        fn fs_resource_write_at(
            &mut self,
            handle: &crate::ResourceHandleV1,
            offset: u64,
            bytes: &[u8],
        ) -> Result<usize, IoErrorIdentityV1> {
            self.write_calls += 1;
            let limit = self.write_limit.unwrap_or(bytes.len()).min(bytes.len());
            if limit == 0 {
                return Ok(0);
            }
            crate::resource_write_at_v1(handle, offset, &bytes[..limit])
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        }
    }

    /// Promise class: durable invariant (spec 38 §1.3.1).
    ///
    /// MEASURED: for a grant and a write mode, whether an existing file opens
    /// or the capability is refused, through the dispatcher and a real open.
    /// CLAIMED: opening an existing file for writing needs full authority and
    /// the write right, and not the create right, which a write that may
    /// create needs too. THE GAP: the refusal's own numbers are not compared.
    #[cfg(target_os = "linux")]
    #[test]
    fn writing_an_existing_file_needs_no_right_to_create() {
        use crate::RightSet;
        let root = std::env::temp_dir().join(format!("ken-write-existing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("held.bin"), b"held").unwrap();
        let existing = FsOpenModeV1::WriteExisting;
        let creating = FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep);
        let (partial, full) = (crate::AUTH_READ_ONLY, crate::AUTH_FULL_ACCESS);
        let both = RightSet::WRITE.union(RightSet::CREATE);
        for (authority, granted, mode, opens) in [
            (full, RightSet::WRITE, existing, true),
            (full, RightSet::WRITE, creating, false),
            (full, both, creating, true),
            (full, RightSet::CREATE, existing, false),
            (partial, both, existing, false),
        ] {
            let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
            let identity = crate::metadata(&rooted).unwrap().identity;
            let cap = crate::Cap::mint_scoped(
                authority,
                "FS",
                crate::FsScope::root(
                    granted,
                    crate::FsHandle::Posix(rooted.clone()),
                    crate::FsIdentity::Posix {
                        device: identity.device,
                        inode: identity.inode,
                    },
                    crate::SymlinkPolicy::NoFollow,
                ),
            );
            let mut revocation = RevocationDomain::default();
            let mut capabilities = CapabilityTableV1::default();
            let capability = capabilities.insert(CapabilityGrantV1::mint_root(
                crate::program_caps_fs_trace_identity_v1(),
                cap,
                &mut revocation,
            ));
            let reply = dispatch_host_op_v1(
                &mut PositionedBackend {
                    root: rooted,
                    write_limit: None,
                    write_calls: 0,
                },
                &capabilities,
                &revocation,
                &mut ResourceTableV1::default(),
                HostOpV1::FsOpen,
                Some(capability),
                ResourceInputsV1::None,
                &CanonicalRequestV1::FsOpen {
                    path: b"held.bin".to_vec(),
                    mode,
                },
            )
            .unwrap();
            let refused = matches!(
                reply.outcome,
                CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                    cause: FileErrorCauseV1::Capability(_),
                    ..
                }))
            );
            assert_eq!(
                (reply.resource_token.is_some(), refused),
                (opens, !opens),
                "{authority:?} {granted:?} {mode:?}: {:?}",
                reply.outcome
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Promise class: durable discriminator. MEASURED: two otherwise-identical
    /// positioned writes flip at resource admission. Revoke-before-admission
    /// returns exact canonical `Revoked` with zero backend calls; admit-before-
    /// revoke commits `AB`, preserves the backend result, denies a later write,
    /// and defers close until the owned lease drains. Both close success and a
    /// configured `ReleaseFailed` settle exactly once and leave the token closed.
    /// CLAIMED: resource admission is the linearization point and settlement is
    /// close-after-drain without rollback or reopening. THE GAP: the schedule is
    /// staged deterministically through the same host-internal lease primitives;
    /// concurrent linearization remains PX12 work.
    #[cfg(target_os = "linux")]
    #[test]
    fn revoke_admission_order_preserves_write_and_exactly_once_settlement() {
        for (suffix, close_error) in [
            ("success", None),
            ("failure", Some(IoErrorIdentityV1::Other(77))),
        ] {
            let root = std::env::temp_dir().join(format!(
                "ken-revoke-d2-settlement-{}-{suffix}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join("target.bin"), b"0000").unwrap();
            let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
            let metadata = crate::metadata(&rooted).unwrap();
            let cap = crate::Cap::mint_scoped(
                crate::AUTH_FULL_ACCESS,
                "FS",
                crate::FsScope::root(
                    crate::RightSet::ALL,
                    crate::FsHandle::Posix(rooted.clone()),
                    crate::FsIdentity::Posix {
                        device: metadata.identity.device,
                        inode: metadata.identity.inode,
                    },
                    crate::SymlinkPolicy::NoFollow,
                ),
            );
            let mut revocation = RevocationDomain::default();
            let mut capabilities = CapabilityTableV1::default();
            let capability = capabilities.insert(CapabilityGrantV1::mint_root(
                CapabilityTraceIdentity(format!("settlement:{suffix}")),
                cap,
                &mut revocation,
            ));
            let mut resources = ResourceTableV1::default();
            let mut backend = PositionedBackend {
                root: rooted,
                write_limit: None,
                write_calls: 0,
            };
            let mut open_write = || {
                dispatch_host_op_v1(
                    &mut backend,
                    &capabilities,
                    &revocation,
                    &mut resources,
                    HostOpV1::FsOpen,
                    Some(capability),
                    ResourceInputsV1::None,
                    &CanonicalRequestV1::FsOpen {
                        path: b"target.bin".to_vec(),
                        mode: FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep),
                    },
                )
                .unwrap()
            };
            let admitted_open = open_write();
            let admitted_file = admitted_open.resource_token.unwrap();
            let admitted_identity = admitted_open.resource_bindings[0].1;
            let revoke_wins_file = open_write().resource_token.unwrap();
            drop(open_write);

            let allocate_buffer =
                |resources: &mut ResourceTableV1| resources.insert_buffer(2).unwrap().0;
            let admitted_buffer = allocate_buffer(&mut resources);
            let revoke_wins_buffer = allocate_buffer(&mut resources);
            for buffer in [admitted_buffer, revoke_wins_buffer] {
                let ResourceSlotStateV1::Live {
                    owner: ResourceOwnerV1::Buffer(region),
                    ..
                } = &mut resources.slots[buffer.slot as usize].state
                else {
                    panic!("fresh buffer has a live buffer owner")
                };
                region.bytes[..2].copy_from_slice(b"AB");
                region.install_window(0, 2);
            }

            let write_lease = resources
                .admit_resources(&revocation, &[admitted_file, admitted_buffer])
                .expect("live ancestry admits the positioned write");
            assert!(capabilities
                .resolve(capability)
                .unwrap()
                .revoke(&mut revocation));

            let revoke_wins = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::FsWriteAt,
                None,
                ResourceInputsV1::FileBufferSpan {
                    file: revoke_wins_file,
                    target_buffer: revoke_wins_buffer,
                    span_origin: revoke_wins_buffer,
                },
                &CanonicalRequestV1::FsWriteAt {
                    file_offset: 0,
                    buffer_start: 0,
                    length: 2,
                },
            )
            .unwrap();
            assert_eq!(
                revoke_wins.outcome,
                CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))
            );
            assert_eq!(backend.write_calls, 0);

            let admitted_result = resources
                .with_fs_and_buffer_mut(
                    admitted_file,
                    crate::RightSet::WRITE,
                    admitted_buffer,
                    |handle, _, region, _| {
                        let bytes = region
                            .initialized_slice(0, 2)
                            .map_err(SemanticErrorV1::Resource)?;
                        backend
                            .fs_resource_write_at(handle, 0, bytes)
                            .map_err(SemanticErrorV1::Io)
                    },
                )
                .unwrap();
            assert_eq!(admitted_result, 2);
            assert_eq!(backend.write_calls, 1);
            assert_eq!(std::fs::read(root.join("target.bin")).unwrap(), b"AB00");

            let later = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::FsWriteAt,
                None,
                ResourceInputsV1::FileBufferSpan {
                    file: admitted_file,
                    target_buffer: admitted_buffer,
                    span_origin: admitted_buffer,
                },
                &CanonicalRequestV1::FsWriteAt {
                    file_offset: 2,
                    buffer_start: 0,
                    length: 2,
                },
            )
            .unwrap();
            assert_eq!(
                later.outcome,
                CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))
            );
            assert_eq!(backend.write_calls, 1);

            assert!(matches!(
                resources.request_release(admitted_file),
                Ok(ResourceReleaseReadinessV1::Waiting)
            ));
            assert!(matches!(
                resources.resolve_fs_handle(admitted_file, crate::RightSet::WRITE),
                Err(ResourceErrorV1::Closed)
            ));
            let mut pending = resources.finish_admission(write_lease);
            assert_eq!(pending.len(), 1, "the admitted write drains exactly once");
            let pending = pending.pop().unwrap();
            assert_eq!(pending.identity, admitted_identity);
            let close_calls = std::cell::Cell::new(0);
            let settlement = ResourceTableV1::finish_release_with(pending, &mut |owner| {
                close_calls.set(close_calls.get() + 1);
                if let Some(error) = close_error {
                    drop(owner);
                    Err(error)
                } else {
                    crate::close_resource_v1(owner)
                        .map_err(|error| io_error_identity_v1(&error.into_io_error()))
                }
            });
            assert_eq!(close_calls.get(), 1);
            match close_error {
                None => assert_eq!(
                    settlement,
                    Ok(ResourceSettlementObservationV1 {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: ResourceKindV1::FsHandle,
                        identity: admitted_identity,
                        outcome: ResourceSettlementOutcomeV1::Released,
                    })
                ),
                Some(io) => assert_eq!(
                    settlement,
                    Err(ResourceErrorV1::ReleaseFailed {
                        schema_version: RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                        resource_kind: ResourceKindV1::FsHandle,
                        identity: admitted_identity,
                        io,
                    })
                ),
            }
            assert!(matches!(
                resources.request_release(admitted_file),
                Err(ResourceErrorV1::Closed)
            ));
            assert_eq!(close_calls.get(), 1, "settlement is never retried");

            for token in [revoke_wins_file, admitted_buffer, revoke_wins_buffer] {
                let reply = dispatch_host_op_v1(
                    &mut backend,
                    &capabilities,
                    &revocation,
                    &mut resources,
                    HostOpV1::ResourceRelease,
                    None,
                    ResourceInputsV1::Target(token),
                    &CanonicalRequestV1::ResourceRelease,
                )
                .unwrap();
                assert!(matches!(
                    reply.outcome,
                    CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_))
                ));
            }
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    /// Durable invariant (`PX8-ERRID-ALLOC` AC-2 through AC-4): policy
    /// rejection precedes reservation failure, and either failure is atomic.
    ///
    /// The permissive case reaches the production `BufferAllocate` dispatch
    /// and `Vec::try_reserve_exact` path with a capacity that the allocator
    /// cannot represent. The restrictive case changes only the admitted
    /// policy, so the same request must stop earlier as `BufferLimit`.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn buffer_allocation_failure_is_reachable_ordered_and_atomic() {
        fn allocate(resources: &mut ResourceTableV1, capacity: u64) -> HostDispatchReplyV1 {
            dispatch_host_op_v1(
                &mut AllOpsBackend::default(),
                &CapabilityTableV1::default(),
                &RevocationDomain::default(),
                resources,
                HostOpV1::BufferAllocate,
                None,
                ResourceInputsV1::None,
                &CanonicalRequestV1::BufferAllocate { capacity },
            )
            .expect("BufferAllocate dispatch remains a canonical host operation")
        }

        let impossible_capacity = usize::MAX as u64;
        let mut admitted = ResourceTableV1::with_buffer_limits(
            BufferLimitsV1::new(u64::MAX, u64::MAX, u64::MAX).unwrap(),
        );
        let admitted_before = (
            admitted.slots.len(),
            admitted.next_acquisition_identity,
            admitted.live_owned_capacity,
        );
        let allocation_failed = allocate(&mut admitted, impossible_capacity);
        assert_eq!(
            allocation_failed.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::AllocationFailed))
        );
        assert_eq!(
            (
                admitted.slots.len(),
                admitted.next_acquisition_identity,
                admitted.live_owned_capacity,
            ),
            admitted_before
        );
        assert!(allocation_failed.resource_bindings.is_empty());
        assert!(allocation_failed.resource_token.is_none());

        let mut policy_rejected =
            ResourceTableV1::with_buffer_limits(BufferLimitsV1::new(1, 1, 1).unwrap());
        let rejected_before = (
            policy_rejected.slots.len(),
            policy_rejected.next_acquisition_identity,
            policy_rejected.live_owned_capacity,
        );
        let buffer_limit = allocate(&mut policy_rejected, impossible_capacity);
        assert_eq!(
            buffer_limit.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::BufferLimit))
        );
        assert_eq!(
            (
                policy_rejected.slots.len(),
                policy_rejected.next_acquisition_identity,
                policy_rejected.live_owned_capacity,
            ),
            rejected_before
        );
        assert!(buffer_limit.resource_bindings.is_empty());
        assert!(buffer_limit.resource_token.is_none());
    }

    /// Durable invariant: even a canonical caller that bypasses the surface
    /// admission cannot clamp, partially write, or change the live window.
    #[test]
    fn buffer_thaw_dispatch_rejects_invalid_ranges_without_write_or_window_change() {
        let mut resources = ResourceTableV1::default();
        let (target, identity) = resources.insert_buffer(16).unwrap();
        let mut backend = AllOpsBackend::default();
        let mut thaw = |resources: &mut ResourceTableV1, start, bytes: &[u8]| {
            dispatch_host_op_v1(
                &mut backend,
                &CapabilityTableV1::default(),
                &crate::RevocationDomain::default(),
                resources,
                HostOpV1::BufferThaw,
                None,
                ResourceInputsV1::Target(target),
                &CanonicalRequestV1::BufferThaw { start, bytes: bytes.to_vec() },
            )
            .unwrap()
        };
        let seed = thaw(&mut resources, 11, b"hello");
        assert_eq!(seed.outcome, CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit));
        assert_eq!(seed.resource_bindings, [(ResourceBindingRole::Target, identity)]);
        for (start, bytes) in [(12, &b"WRONG"[..]), (0, &b""[..]), (u64::MAX, &b"x"[..])] {
            let reply = thaw(&mut resources, start, bytes);
            assert_eq!(reply.outcome, CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds)));
            assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, identity)]);
            let (region, _) = resources.resolve_buffer(target).unwrap();
            assert_eq!((region.initialized_start, region.initialized_len), (11, 5));
            assert_eq!(&region.bytes[..], b"\0\0\0\0\0\0\0\0\0\0\0hello");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn bounded_positioned_io_reaches_progress_mismatch_and_ordered_bindings() {
        let root = std::env::temp_dir().join(format!("ken-px8r-positioned-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("source.bin"), b"abcdefghij").unwrap();
        std::fs::write(root.join("target.bin"), b"0123456789").unwrap();
        let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
        let metadata = crate::metadata(&rooted).unwrap();
        let cap = crate::Cap::mint_scoped(
            crate::AUTH_FULL_ACCESS,
            "FS",
            crate::FsScope::root(
                crate::RightSet::ALL,
                crate::FsHandle::Posix(rooted.clone()),
                crate::FsIdentity::Posix {
                    device: metadata.identity.device,
                    inode: metadata.identity.inode,
                },
                crate::SymlinkPolicy::NoFollow,
            ),
        );
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let capability = capabilities.insert(CapabilityGrantV1::mint_root(
            crate::program_caps_fs_trace_identity_v1(),
            cap,
            &mut revocation,
        ));
        let mut resources =
            ResourceTableV1::with_buffer_limits(BufferLimitsV1::new(4, 4, 6).unwrap());
        let mut backend = PositionedBackend {
            root: rooted,
            write_limit: None,
            write_calls: 0,
        };

        let source = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            &CanonicalRequestV1::FsOpen {
                path: b"source.bin".to_vec(),
                mode: FsOpenModeV1::Read,
            },
        )
        .unwrap();
        let source_token = source.resource_token.unwrap();
        let source_identity = source.resource_bindings[0].1;
        let buffer = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::BufferAllocate,
            None,
            ResourceInputsV1::None,
            &CanonicalRequestV1::BufferAllocate { capacity: 4 },
        )
        .unwrap();
        let buffer_token = buffer.resource_token.unwrap();
        let buffer_identity = buffer.resource_bindings[0].1;
        assert_eq!(
            buffer.resource_bindings,
            vec![(ResourceBindingRole::Target, buffer_identity)]
        );
        let over_limit = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::BufferAllocate,
            None,
            ResourceInputsV1::None,
            &CanonicalRequestV1::BufferAllocate { capacity: 3 },
        )
        .unwrap();
        assert_eq!(
            over_limit.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::BufferLimit))
        );
        assert!(over_limit.resource_bindings.is_empty());

        let read_request = CanonicalRequestV1::FsReadAt {
            file_offset: 3,
            buffer_start: 0,
            length: 8,
        };
        let read = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsReadAt,
            None,
            ResourceInputsV1::FileBuffer {
                file: source_token,
                buffer: buffer_token,
            },
            &read_request,
        )
        .unwrap();
        assert!(matches!(
            read.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(
                ReadProgressV1::ReadSome { ref span, ref transferred }
            )) if span.start == 0
               && span.length == 4
               && transferred.get() == 4
               && transferred.effective_request() == 4
        ));
        assert_eq!(
            read.resource_bindings,
            vec![
                (ResourceBindingRole::File, source_identity),
                (ResourceBindingRole::Buffer, buffer_identity),
            ]
        );
        let mut events = Vec::new();
        append_dispatch_events(&mut events, HostOpV1::FsReadAt, read_request, &read);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].sequence, 0);
        assert_eq!(events[0].resource_bindings, read.resource_bindings);

        let freeze = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::BufferFreeze,
            None,
            ResourceInputsV1::BufferSpanTarget {
                target: buffer_token,
                span_origin: buffer_token,
            },
            &CanonicalRequestV1::BufferFreeze {
                start: 0,
                length: 4,
            },
        )
        .unwrap();
        assert_eq!(
            freeze.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(b"defg".to_vec()))
        );

        let target = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            &CanonicalRequestV1::FsOpen {
                path: b"target.bin".to_vec(),
                mode: FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep),
            },
        )
        .unwrap();
        let target_token = target
            .resource_token
            .unwrap_or_else(|| panic!("target open failed: {:?}", target.outcome));
        let target_identity = target.resource_bindings[0].1;
        let write_request = CanonicalRequestV1::FsWriteAt {
            file_offset: 2,
            buffer_start: 0,
            length: 4,
        };
        let full_write = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsWriteAt,
            None,
            ResourceInputsV1::FileBufferSpan {
                file: target_token,
                target_buffer: buffer_token,
                span_origin: buffer_token,
            },
            &write_request,
        )
        .unwrap();
        assert!(matches!(
            full_write.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::WriteProgress(
                WriteProgressV1::Wrote(ref count)
            )) if count.get() == 4
        ));
        assert_eq!(
            full_write.resource_bindings,
            vec![
                (ResourceBindingRole::File, target_identity),
                (ResourceBindingRole::Buffer, buffer_identity),
            ]
        );
        assert_eq!(
            std::fs::read(root.join("target.bin")).unwrap(),
            b"01defg6789"
        );

        std::fs::write(root.join("truncate.bin"), b"must-disappear").unwrap();
        let truncate = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            &CanonicalRequestV1::FsOpen {
                path: b"truncate.bin".to_vec(),
                mode: FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate),
            },
        )
        .unwrap();
        let truncate_token = truncate.resource_token.unwrap();
        assert!(std::fs::read(root.join("truncate.bin")).unwrap().is_empty());
        for (file_offset, buffer_start) in [(0, 0), (2, 2)] {
            let reply = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::FsWriteAt,
                None,
                ResourceInputsV1::FileBufferSpan {
                    file: truncate_token,
                    target_buffer: buffer_token,
                    span_origin: buffer_token,
                },
                &CanonicalRequestV1::FsWriteAt {
                    file_offset,
                    buffer_start,
                    length: 2,
                },
            )
            .unwrap();
            assert!(matches!(
                reply.outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::WriteProgress(
                    WriteProgressV1::Wrote(count)
                )) if count.get() == 2
            ));
        }
        assert_eq!(std::fs::read(root.join("truncate.bin")).unwrap(), b"defg");

        backend.write_limit = Some(2);
        let short_write = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsWriteAt,
            None,
            ResourceInputsV1::FileBufferSpan {
                file: target_token,
                target_buffer: buffer_token,
                span_origin: buffer_token,
            },
            &CanonicalRequestV1::FsWriteAt {
                file_offset: 6,
                buffer_start: 0,
                length: 4,
            },
        )
        .unwrap();
        assert!(matches!(
            short_write.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::WriteProgress(
                WriteProgressV1::Wrote(ref count)
            )) if count.get() == 2 && count.effective_request() == 4
        ));
        backend.write_limit = Some(0);
        let zero_write = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsWriteAt,
            None,
            ResourceInputsV1::FileBufferSpan {
                file: target_token,
                target_buffer: buffer_token,
                span_origin: buffer_token,
            },
            &CanonicalRequestV1::FsWriteAt {
                file_offset: 8,
                buffer_start: 0,
                length: 4,
            },
        )
        .unwrap();
        assert_eq!(
            zero_write.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::NoProgress))
        );
        assert_eq!(
            zero_write.resource_bindings,
            vec![
                (ResourceBindingRole::File, target_identity),
                (ResourceBindingRole::Buffer, buffer_identity),
            ]
        );

        let short_read = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsReadAt,
            None,
            ResourceInputsV1::FileBuffer {
                file: source_token,
                buffer: buffer_token,
            },
            &CanonicalRequestV1::FsReadAt {
                file_offset: 9,
                buffer_start: 0,
                length: 4,
            },
        )
        .unwrap();
        assert!(matches!(
            short_read.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(
                ReadProgressV1::ReadSome { ref transferred, .. }
            )) if transferred.get() == 1 && transferred.effective_request() == 4
        ));
        let eof = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsReadAt,
            None,
            ResourceInputsV1::FileBuffer {
                file: source_token,
                buffer: buffer_token,
            },
            &CanonicalRequestV1::FsReadAt {
                file_offset: 10,
                buffer_start: 0,
                length: 4,
            },
        )
        .unwrap();
        assert_eq!(
            eof.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(ReadProgressV1::ReadEof))
        );

        let buffer_on_file = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::BufferFreeze,
            None,
            ResourceInputsV1::BufferSpanTarget {
                target: source_token,
                span_origin: source_token,
            },
            &CanonicalRequestV1::BufferFreeze {
                start: 0,
                length: 1,
            },
        )
        .unwrap();
        assert_eq!(
            buffer_on_file.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                ResourceErrorV1::ResourceKindMismatch {
                    expected: ResourceKindV1::Buffer,
                    actual: ResourceKindV1::FsHandle,
                }
            ))
        );
        assert!(buffer_on_file.resource_bindings.is_empty());
        let file_on_buffer = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsHandleMetadata,
            None,
            ResourceInputsV1::Target(buffer_token),
            &CanonicalRequestV1::FsHandleMetadata,
        )
        .unwrap();
        assert_eq!(
            file_on_buffer.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                ResourceErrorV1::ResourceKindMismatch {
                    expected: ResourceKindV1::FsHandle,
                    actual: ResourceKindV1::Buffer,
                }
            ))
        );
        assert!(file_on_buffer.resource_bindings.is_empty());
        let right_denied = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsWriteAt,
            None,
            ResourceInputsV1::FileBufferSpan {
                file: source_token,
                target_buffer: buffer_token,
                span_origin: buffer_token,
            },
            &write_request,
        )
        .unwrap();
        assert!(matches!(
            right_denied.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                ResourceErrorV1::RightNotHeld { .. }
            ))
        ));

        let released = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::ResourceRelease,
            None,
            ResourceInputsV1::Target(buffer_token),
            &CanonicalRequestV1::ResourceRelease,
        )
        .unwrap();
        assert_eq!(
            released.resource_bindings,
            vec![(ResourceBindingRole::Target, buffer_identity)]
        );
        let closed = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::BufferFreeze,
            None,
            ResourceInputsV1::BufferSpanTarget {
                target: buffer_token,
                span_origin: buffer_token,
            },
            &CanonicalRequestV1::BufferFreeze {
                start: 0,
                length: 1,
            },
        )
        .unwrap();
        assert_eq!(
            closed.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::Closed))
        );
        assert!(closed.resource_bindings.is_empty());
        resources.finalize_all_with(&mut |owner| {
            crate::close_resource_v1(owner)
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn foreign_acquisition_span_rejects_on_both_consumers_before_bytes_or_backend() {
        // PX8-SPAN-PROV: two capacity-8 buffers A and B receive the same numeric
        // window [2,6) but distinct bytes (AAAA vs BBBB). A span minted from A
        // (`span_origin = token_a`) applied to a B-targeted freeze/write is a
        // foreign-acquisition span: the shared dispatcher rejects it with
        // InvalidBounds before exposing any bytes (freeze) or issuing any backend
        // write (write), while the own-span control (`span_origin = token_b`)
        // succeeds on the identical numeric shape. Acquisition is the only varied
        // field: capacity, start, length, and live window are all equal, so this
        // fails a numeric-only admission and its own-span controls fail an
        // always-reject one (AC-8 discriminator).
        let root = std::env::temp_dir().join(format!("ken-spanprov-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("source.bin"), b"AAAABBBB").unwrap();
        std::fs::write(root.join("target.bin"), b"00000000").unwrap();
        let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
        let metadata = crate::metadata(&rooted).unwrap();
        let cap = crate::Cap::mint_scoped(
            crate::AUTH_FULL_ACCESS,
            "FS",
            crate::FsScope::root(
                crate::RightSet::ALL,
                crate::FsHandle::Posix(rooted.clone()),
                crate::FsIdentity::Posix {
                    device: metadata.identity.device,
                    inode: metadata.identity.inode,
                },
                crate::SymlinkPolicy::NoFollow,
            ),
        );
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let capability = capabilities.insert(CapabilityGrantV1::mint_root(
            crate::program_caps_fs_trace_identity_v1(),
            cap,
            &mut revocation,
        ));
        let mut resources =
            ResourceTableV1::with_buffer_limits(BufferLimitsV1::new(8, 8, 16).unwrap());
        let mut backend = PositionedBackend {
            root: rooted,
            write_limit: None,
            write_calls: 0,
        };

        let source = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            &CanonicalRequestV1::FsOpen {
                path: b"source.bin".to_vec(),
                mode: FsOpenModeV1::Read,
            },
        )
        .unwrap();
        let source_token = source.resource_token.unwrap();
        let target = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            &CanonicalRequestV1::FsOpen {
                path: b"target.bin".to_vec(),
                mode: FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep),
            },
        )
        .unwrap();
        let target_token = target.resource_token.unwrap();

        let allocate = |resources: &mut ResourceTableV1, backend: &mut PositionedBackend| {
            dispatch_host_op_v1(
                backend,
                &capabilities,
                &revocation,
                resources,
                HostOpV1::BufferAllocate,
                None,
                ResourceInputsV1::None,
                &CanonicalRequestV1::BufferAllocate { capacity: 8 },
            )
            .unwrap()
            .resource_token
            .unwrap()
        };
        let token_a = allocate(&mut resources, &mut backend);
        let token_b = allocate(&mut resources, &mut backend);

        // Install the same window [2,6) in both buffers with distinct bytes.
        for (buffer, file_offset) in [(token_a, 0u64), (token_b, 4u64)] {
            let read = dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                HostOpV1::FsReadAt,
                None,
                ResourceInputsV1::FileBuffer {
                    file: source_token,
                    buffer,
                },
                &CanonicalRequestV1::FsReadAt {
                    file_offset,
                    buffer_start: 2,
                    length: 4,
                },
            )
            .unwrap();
            assert!(matches!(
                read.outcome,
                CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(
                    ReadProgressV1::ReadSome { .. }
                ))
            ));
        }

        let freeze = |resources: &mut ResourceTableV1,
                      backend: &mut PositionedBackend,
                      span_origin: ResourceTokenV1| {
            dispatch_host_op_v1(
                backend,
                &capabilities,
                &revocation,
                resources,
                HostOpV1::BufferFreeze,
                None,
                ResourceInputsV1::BufferSpanTarget {
                    target: token_b,
                    span_origin,
                },
                &CanonicalRequestV1::BufferFreeze {
                    start: 2,
                    length: 4,
                },
            )
            .unwrap()
            .outcome
        };
        // Foreign freeze: InvalidBounds, no bytes exposed.
        assert_eq!(
            freeze(&mut resources, &mut backend, token_a),
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );
        // Own-span control: exactly B's window bytes.
        assert_eq!(
            freeze(&mut resources, &mut backend, token_b),
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(b"BBBB".to_vec()))
        );

        let write = |resources: &mut ResourceTableV1,
                     backend: &mut PositionedBackend,
                     in_order: bool,
                     span_origin: ResourceTokenV1| {
            let (operation, request) = if in_order {
                let request = CanonicalRequestV1::FsWriteNext {
                    buffer_start: 2,
                    length: 4,
                };
                (HostOpV1::FsWriteNext, request)
            } else {
                let request = CanonicalRequestV1::FsWriteAt {
                    file_offset: 0,
                    buffer_start: 2,
                    length: 4,
                };
                (HostOpV1::FsWriteAt, request)
            };
            dispatch_host_op_v1(
                backend,
                &capabilities,
                &revocation,
                resources,
                operation,
                None,
                ResourceInputsV1::FileBufferSpan {
                    file: target_token,
                    target_buffer: token_b,
                    span_origin,
                },
                &request,
            )
            .unwrap()
            .outcome
        };
        // Foreign write: InvalidBounds and zero backend writes (target unchanged).
        for in_order in [false, true] {
            assert_eq!(
                write(&mut resources, &mut backend, in_order, token_a),
                CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                    ResourceErrorV1::InvalidBounds
                ))
            );
        }
        assert_eq!(
            std::fs::read(root.join("target.bin")).unwrap(),
            b"00000000",
            "foreign-span write must issue zero backend writes"
        );
        // Own-span control: one backend write of exactly B's bytes. The write at offset
        // 0 leaves the position at 0, and the first one in order moves it to 4.
        for (in_order, written) in [
            (false, b"BBBB0000"),
            (true, b"BBBB0000"),
            (true, b"BBBBBBBB"),
        ] {
            assert!(matches!(
                write(&mut resources, &mut backend, in_order, token_b),
                CanonicalOutcomeV1::Success(CanonicalReplyV1::WriteProgress(
                    WriteProgressV1::Wrote(ref count)
                )) if count.get() == 4
            ));
            assert_eq!(std::fs::read(root.join("target.bin")).unwrap(), written);
        }

        resources.finalize_all_with(&mut |owner| {
            crate::close_resource_v1(owner)
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn released_acquisition_span_is_not_revived_by_slot_reuse() {
        // PX8-SPAN-PROV / SP-C: acquire buffer A (`token_a`), release it, then
        // allocate B which reuses A's vacated resource-table slot with a newer
        // acquisition generation. A span minted from A (`span_origin = token_a`)
        // applied to the reused B is rejected with InvalidBounds: slot identity
        // alone aliases the two acquisitions, but the full acquisition token
        // (slot+generation) does not, so release/reallocation is a permanent
        // verdict flip. A fresh span from B (`span_origin = token_b`) succeeds.
        let root = std::env::temp_dir().join(format!("ken-spanprov-reuse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("source.bin"), b"AAAABBBB").unwrap();
        let rooted = crate::open_root(&crate::RootPath::new(&root).unwrap()).unwrap();
        let metadata = crate::metadata(&rooted).unwrap();
        let cap = crate::Cap::mint_scoped(
            crate::AUTH_FULL_ACCESS,
            "FS",
            crate::FsScope::root(
                crate::RightSet::ALL,
                crate::FsHandle::Posix(rooted.clone()),
                crate::FsIdentity::Posix {
                    device: metadata.identity.device,
                    inode: metadata.identity.inode,
                },
                crate::SymlinkPolicy::NoFollow,
            ),
        );
        let mut revocation = RevocationDomain::default();
        let mut capabilities = CapabilityTableV1::default();
        let capability = capabilities.insert(CapabilityGrantV1::mint_root(
            crate::program_caps_fs_trace_identity_v1(),
            cap,
            &mut revocation,
        ));
        let mut resources =
            ResourceTableV1::with_buffer_limits(BufferLimitsV1::new(8, 8, 16).unwrap());
        let mut backend = PositionedBackend {
            root: rooted,
            write_limit: None,
            write_calls: 0,
        };
        let source = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsOpen,
            Some(capability),
            ResourceInputsV1::None,
            &CanonicalRequestV1::FsOpen {
                path: b"source.bin".to_vec(),
                mode: FsOpenModeV1::Read,
            },
        )
        .unwrap();
        let source_token = source.resource_token.unwrap();

        let token_a = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::BufferAllocate,
            None,
            ResourceInputsV1::None,
            &CanonicalRequestV1::BufferAllocate { capacity: 8 },
        )
        .unwrap()
        .resource_token
        .unwrap();
        dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::ResourceRelease,
            None,
            ResourceInputsV1::Target(token_a),
            &CanonicalRequestV1::ResourceRelease,
        )
        .unwrap();
        let token_b = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::BufferAllocate,
            None,
            ResourceInputsV1::None,
            &CanonicalRequestV1::BufferAllocate { capacity: 8 },
        )
        .unwrap()
        .resource_token
        .unwrap();
        // The reused acquisition inhabits A's vacated slot with a newer
        // generation, so it is a distinct opaque token.
        assert_ne!(
            token_b, token_a,
            "reallocation mints a distinct acquisition token"
        );
        assert_eq!(
            token_b.erased_identity() & 0xffff_ffff,
            token_a.erased_identity() & 0xffff_ffff,
            "the vacated resource-table slot is reused"
        );
        assert_ne!(
            token_b.erased_identity(),
            token_a.erased_identity(),
            "the reused acquisition has a newer generation"
        );

        // Install B's live window [2,6) = BBBB so the own-span control has bytes.
        let read = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::FsReadAt,
            None,
            ResourceInputsV1::FileBuffer {
                file: source_token,
                buffer: token_b,
            },
            &CanonicalRequestV1::FsReadAt {
                file_offset: 4,
                buffer_start: 2,
                length: 4,
            },
        )
        .unwrap();
        assert!(matches!(
            read.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(
                ReadProgressV1::ReadSome { .. }
            ))
        ));

        let freeze = |resources: &mut ResourceTableV1,
                      backend: &mut PositionedBackend,
                      span_origin: ResourceTokenV1| {
            dispatch_host_op_v1(
                backend,
                &capabilities,
                &revocation,
                resources,
                HostOpV1::BufferFreeze,
                None,
                ResourceInputsV1::BufferSpanTarget {
                    target: token_b,
                    span_origin,
                },
                &CanonicalRequestV1::BufferFreeze {
                    start: 2,
                    length: 4,
                },
            )
            .unwrap()
            .outcome
        };
        // The old acquisition's span does not survive release/reallocation.
        assert_eq!(
            freeze(&mut resources, &mut backend, token_a),
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        );
        // A fresh span from the reused acquisition succeeds.
        assert_eq!(
            freeze(&mut resources, &mut backend, token_b),
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(b"BBBB".to_vec()))
        );

        resources.finalize_all_with(&mut |owner| {
            crate::close_resource_v1(owner)
                .map_err(|error| io_error_identity_v1(&error.into_io_error()))
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
