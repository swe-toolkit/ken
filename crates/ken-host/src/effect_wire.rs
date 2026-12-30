//! Total private wire codec for one completed linked-artifact effect trace.

use crate::{
    CanonicalOutcomeV1, CanonicalReplyV1, CanonicalRequestV1, CapabilityDeniedV1,
    CapabilityTraceIdentity, ConsoleStreamV1, CreatePolicyV1, DirEntryV1, EffectEvent,
    FileErrorCauseV1, FileErrorIdentityV1, FileMetadataV1, FsCapabilityOperationV1, FsNodeKindV1,
    FsOpenModeV1, FsSyncModeV1, HostOpV1, IoErrorIdentityV1, MappingProtectionV1,
    ResourceBindingRole, ResourceErrorV1, ResourceKindV1, ResourceSettlementObservationV1,
    ResourceSettlementOutcomeV1, ResourceTraceIdentityV1, SemanticErrorV1, TerminalExitClass,
};

const MAGIC: &[u8; 8] = b"KETRACE5";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedEffectTrace {
    pub plan_hash: u64,
    pub target_abi_hash: [u8; 32],
    pub host_effect_abi_hash: [u8; 32],
    pub terminal_value: i64,
    pub terminal_error: Option<crate::TerminalErrorV1>,
    pub effect_trace: Vec<EffectEvent>,
    pub terminal_exit: TerminalExitClass,
    /// Both regions' counts when the generated entry returned, or `None` when no
    /// activation ran (a startup or pre-launch terminal).
    pub region_end: Option<ActivationRegionEndV1>,
}

/// One count for each table of a boundary region.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegionCountsV1 {
    pub nodes: u64,
    pub words: u64,
    pub data_bytes: u64,
    pub native_int_limbs: u64,
}

/// One region when the generated entry returned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegionEndV1 {
    /// What the region's published header still counts, so never more than its
    /// limit. It is the most the region ever held only if `released` is zero.
    pub live: RegionCountsV1,
    /// What loops released. No limit bounds it. The stress build of loop
    /// release moves survivors up, so there it wraps below zero.
    pub released: RegionCountsV1,
}

impl RegionEndV1 {
    /// All that generated code allocated in the region.
    pub fn allocated(self) -> RegionCountsV1 {
        let RegionEndV1 { live, released } = self;
        RegionCountsV1 {
            nodes: live.nodes.wrapping_add(released.nodes),
            words: live.words.wrapping_add(released.words),
            data_bytes: live.data_bytes.wrapping_add(released.data_bytes),
            native_int_limbs: live.native_int_limbs.wrapping_add(released.native_int_limbs),
        }
    }
}

/// The invocation and persistent regions at activation end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivationRegionEndV1 {
    pub invocation: RegionEndV1,
    pub persistent: RegionEndV1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectTraceWireError;

fn put_role(out: &mut Vec<u8>, role: ResourceBindingRole) {
    put_u8(
        out,
        match role {
            ResourceBindingRole::File => 0,
            ResourceBindingRole::Buffer => 1,
            ResourceBindingRole::Target => 2,
            ResourceBindingRole::Member => 3,
        },
    );
}

fn put_terminal_exit(out: &mut Vec<u8>, class: TerminalExitClass) {
    put_u8(
        out,
        match class {
            TerminalExitClass::NormalReturn => 0,
            TerminalExitClass::ReturnedError => 1,
            TerminalExitClass::ControlledTrap => 2,
        },
    );
}

fn put_u8(out: &mut Vec<u8>, value: u8) {
    out.push(value);
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_i64(out: &mut Vec<u8>, value: i64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), EffectTraceWireError> {
    put_u64(
        out,
        u64::try_from(bytes.len()).map_err(|_| EffectTraceWireError)?,
    );
    out.extend_from_slice(bytes);
    Ok(())
}

fn put_string(out: &mut Vec<u8>, value: &str) -> Result<(), EffectTraceWireError> {
    put_bytes(out, value.as_bytes())
}

fn stream_tag(stream: ConsoleStreamV1) -> u8 {
    match stream {
        ConsoleStreamV1::Stdin => 0,
        ConsoleStreamV1::Stdout => 1,
        ConsoleStreamV1::Stderr => 2,
    }
}

fn put_mapping_protection(out: &mut Vec<u8>, protection: MappingProtectionV1) {
    match protection {
        MappingProtectionV1::ReadOnly => put_u8(out, 0),
        MappingProtectionV1::Writable => put_u8(out, 1),
    }
}

fn put_request(
    out: &mut Vec<u8>,
    request: &CanonicalRequestV1,
) -> Result<(), EffectTraceWireError> {
    match request {
        CanonicalRequestV1::ConsoleRead { stream, limit } => {
            put_u8(out, 0);
            put_u8(out, stream_tag(*stream));
            put_u64(out, *limit);
        }
        CanonicalRequestV1::ConsoleWrite { stream, bytes } => {
            put_u8(out, 1);
            put_u8(out, stream_tag(*stream));
            put_bytes(out, bytes)?;
        }
        CanonicalRequestV1::ConsoleFlush { stream } => {
            put_u8(out, 2);
            put_u8(out, stream_tag(*stream));
        }
        CanonicalRequestV1::ConsoleIsTerminal { stream } => {
            put_u8(out, 3);
            put_u8(out, stream_tag(*stream));
        }
        CanonicalRequestV1::ClockWallNow => put_u8(out, 4),
        CanonicalRequestV1::ClockMonotonicNow => put_u8(out, 22),
        CanonicalRequestV1::ClockSleepUntil { deadline } => {
            put_u8(out, 23);
            put_u64(out, *deadline);
        }
        CanonicalRequestV1::EntropyRandomBytes { count } => {
            put_u8(out, 24);
            put_u64(out, *count);
        }
        CanonicalRequestV1::FsReadFile { path } => {
            put_u8(out, 5);
            put_bytes(out, path)?;
        }
        CanonicalRequestV1::FsWriteFile {
            path,
            create_policy,
            bytes,
        } => {
            put_u8(out, 6);
            put_bytes(out, path)?;
            put_u8(
                out,
                match create_policy {
                    CreatePolicyV1::CreateNew => 0,
                    CreatePolicyV1::CreateOrTruncate => 1,
                    CreatePolicyV1::CreateOrKeep => 2,
                    CreatePolicyV1::CreateNewPrivate => 3,
                },
            );
            put_bytes(out, bytes)?;
        }
        CanonicalRequestV1::FsAppendFile { path, bytes } => {
            put_u8(out, 7);
            put_bytes(out, path)?;
            put_bytes(out, bytes)?;
        }
        CanonicalRequestV1::FsMetadata { path } => {
            put_u8(out, 8);
            put_bytes(out, path)?;
        }
        CanonicalRequestV1::FsOpenDirectory { path } => {
            put_u8(out, 50);
            put_bytes(out, path)?;
        }
        CanonicalRequestV1::FsReadDirectoryBatch => put_u8(out, 51),
        CanonicalRequestV1::FsEnterDirectory { path, entry } => {
            put_u8(out, 94);
            put_bytes(out, path)?;
            put_u8(out, u8::from(*entry));
        }
        CanonicalRequestV1::FsReadLink { path } => {
            put_u8(out, 80);
            put_bytes(out, path)?;
        }
        CanonicalRequestV1::FsCreateDirectory { path, private } => {
            put_u8(out, 10);
            put_bytes(out, path)?;
            put_u8(out, u8::from(*private));
        }
        CanonicalRequestV1::FsRemoveFile { path } => {
            put_u8(out, 11);
            put_bytes(out, path)?;
        }
        CanonicalRequestV1::FsRemoveDirectory { recursive, path } => {
            put_u8(out, 12);
            put_u8(out, u8::from(*recursive));
            put_bytes(out, path)?;
        }
        CanonicalRequestV1::FsRename {
            source,
            destination,
        } => {
            put_u8(out, 13);
            put_bytes(out, source)?;
            put_bytes(out, destination)?;
        }
        CanonicalRequestV1::FsCreateSymbolicLink { text, path } => {
            put_u8(out, 85);
            put_bytes(out, text)?;
            put_bytes(out, path)?;
        }
        CanonicalRequestV1::FsCreateHardLink { existing, path } => {
            put_u8(out, 86);
            put_bytes(out, existing)?;
            put_bytes(out, path)?;
        }
        CanonicalRequestV1::FsSetTimes {
            path,
            accessed,
            modified,
            entry,
        } => {
            put_u8(out, 87);
            put_bytes(out, path)?;
            put_file_time(out, *accessed);
            put_file_time(out, *modified);
            put_u8(out, u8::from(*entry));
        }
        CanonicalRequestV1::FsChangeOwner {
            path,
            owner,
            group,
            entry,
        } => {
            put_u8(out, 91);
            put_bytes(out, path)?;
            put_owner_number(out, *owner);
            put_owner_number(out, *group);
            put_u8(out, u8::from(*entry));
        }
        CanonicalRequestV1::FsChangeMode { path, mode, entry } => {
            put_u8(out, 14);
            put_bytes(out, path)?;
            put_u16(out, *mode);
            put_u8(out, u8::from(*entry));
        }
        CanonicalRequestV1::FsOpen { path, mode } => {
            put_u8(out, 15);
            put_bytes(out, path)?;
            put_u8(
                out,
                match mode {
                    FsOpenModeV1::Read => 0,
                    FsOpenModeV1::Metadata => 1,
                    FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNew) => 2,
                    FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate) => 3,
                    FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep) => 4,
                    FsOpenModeV1::WriteExisting => 5,
                    FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNewPrivate) => 6,
                },
            );
        }
        CanonicalRequestV1::FsHandleMetadata => put_u8(out, 16),
        CanonicalRequestV1::ResourceRelease => put_u8(out, 17),
        CanonicalRequestV1::FsReadAt {
            file_offset,
            buffer_start,
            length,
        } => {
            put_u8(out, 18);
            put_u64(out, *file_offset);
            put_u64(out, *buffer_start);
            put_u64(out, *length);
        }
        CanonicalRequestV1::FsWriteAt {
            file_offset,
            buffer_start,
            length,
        } => {
            put_u8(out, 19);
            put_u64(out, *file_offset);
            put_u64(out, *buffer_start);
            put_u64(out, *length);
        }
        CanonicalRequestV1::FsSetLength { length } => {
            put_u8(out, 26);
            put_u64(out, *length);
        }
        CanonicalRequestV1::FsSync { mode } => {
            put_u8(out, 27);
            put_u8(
                out,
                match mode {
                    FsSyncModeV1::SyncFull => 0,
                    FsSyncModeV1::SyncData => 1,
                },
            );
        }
        CanonicalRequestV1::BufferAllocate { capacity } => {
            put_u8(out, 20);
            put_u64(out, *capacity);
        }
        CanonicalRequestV1::BufferFreeze { start, length } => {
            put_u8(out, 21);
            put_u64(out, *start);
            put_u64(out, *length);
        }
        CanonicalRequestV1::MappingAllocate { length, protection } => {
            put_u8(out, 31);
            put_u64(out, *length);
            put_mapping_protection(out, *protection);
        }
        CanonicalRequestV1::MappingReadView { start, length } => {
            put_u8(out, 32);
            put_u64(out, *start);
            put_u64(out, *length);
        }
        CanonicalRequestV1::MappingWriteView { start, bytes } => {
            put_u8(out, 33);
            put_u64(out, *start);
            put_bytes(out, bytes)?;
        }
        CanonicalRequestV1::MappingAcquireFile { length, protection } => {
            put_u8(out, 34);
            put_u64(out, *length);
            put_mapping_protection(out, *protection);
        }
        CanonicalRequestV1::FsReadNext {
            buffer_start,
            length,
        } => {
            put_u8(out, 95);
            put_u64(out, *buffer_start);
            put_u64(out, *length);
        }
        CanonicalRequestV1::FsWriteNext {
            buffer_start,
            length,
        } => {
            put_u8(out, 96);
            put_u64(out, *buffer_start);
            put_u64(out, *length);
        }
        CanonicalRequestV1::ResourceStreamRead { buffer_start, length } => {
            put_u8(out, 35); put_u64(out, *buffer_start); put_u64(out, *length);
        }
        CanonicalRequestV1::ResourceStreamWrite { buffer_start, length } => {
            put_u8(out, 36); put_u64(out, *buffer_start); put_u64(out, *length);
        }
        CanonicalRequestV1::ProcessPlanOpen { program } => { put_u8(out, 37); put_bytes(out, program)?; }
        CanonicalRequestV1::ProcessPlanPush { field, first, second, scalar } => {
            put_u8(out, 38); put_u64(out, *field); put_bytes(out, first)?;
            put_bytes(out, second)?; put_u64(out, *scalar);
        }
        CanonicalRequestV1::ProcessSpawn => put_u8(out, 39),
        CanonicalRequestV1::ProcessTakePipe { fd } => { put_u8(out, 40); put_u64(out, *fd); }
        CanonicalRequestV1::ProcessWait => put_u8(out, 41),
        CanonicalRequestV1::ProcessSignal { signal } => { put_u8(out, 42); put_u64(out, *signal); },
        CanonicalRequestV1::ProcessChangeNiceness { change } => {
            put_u8(out, 92);
            put_u8(out, u8::from(change.lowers()));
            put_u64(out, change.amount());
        }
        CanonicalRequestV1::NetListen { address } => { put_u8(out, 43); put_socket_address(out, address)?; }
        CanonicalRequestV1::NetAccept => put_u8(out, 44),
        CanonicalRequestV1::NetConnect { address } => { put_u8(out, 45); put_socket_address(out, address)?; }
        CanonicalRequestV1::NetReceive { buffer_start, length } => { put_u8(out, 46); put_u64(out, *buffer_start); put_u64(out, *length); }
        CanonicalRequestV1::NetSend { buffer_start, length } => { put_u8(out, 47); put_u64(out, *buffer_start); put_u64(out, *length); }
        CanonicalRequestV1::NetShutdown { how } => { put_u8(out, 48); put_u64(out, *how); }
        CanonicalRequestV1::NetLocalAddress => put_u8(out, 49),
        CanonicalRequestV1::NetDatagramBind { address } => { put_u8(out, 52); put_socket_address(out, address)?; }
        CanonicalRequestV1::NetDatagramSendTo { buffer_start, length, peer } => {
            put_u8(out, 53); put_u64(out, *buffer_start); put_u64(out, *length); put_socket_address(out, peer)?;
        }
        CanonicalRequestV1::NetDatagramReceiveFrom { buffer_start, length } => { put_u8(out, 54); put_u64(out, *buffer_start); put_u64(out, *length); }
        CanonicalRequestV1::NetDatagramLocalAddress => put_u8(out, 55),
        CanonicalRequestV1::NetListenReusable { address } => { put_u8(out, 56); put_socket_address(out, address)?; }
        CanonicalRequestV1::NetStreamOptionSet { option, enabled } => {
            put_u8(out, 57); put_u64(out, *option); put_u8(out, u8::from(*enabled));
        }
        CanonicalRequestV1::NetStreamOptionGet { option } => { put_u8(out, 58); put_u64(out, *option); }
        CanonicalRequestV1::ResolveName { name, port } => {
            put_u8(out, 59); put_bytes(out, name)?; put_u16(out, *port);
        }
        CanonicalRequestV1::SystemNames => put_u8(out, 81),
        CanonicalRequestV1::SystemProcessors => put_u8(out, 82),
        CanonicalRequestV1::SystemIdentity => put_u8(out, 83),
        CanonicalRequestV1::SystemUser { account } => {
            put_u8(out, 88);
            put_account_key(out, account)?;
        }
        CanonicalRequestV1::SystemGroup { account } => {
            put_u8(out, 89);
            put_account_key(out, account)?;
        }
        CanonicalRequestV1::SystemUserGroups { name } => {
            put_u8(out, 90);
            put_bytes(out, name)?;
        }
        CanonicalRequestV1::SystemNiceness => put_u8(out, 93),
        CanonicalRequestV1::FsOpenStandardStream { stream } => {
            put_u8(out, 84);
            put_u8(out, stream_tag(*stream));
        }
        CanonicalRequestV1::ReadinessOpen => put_u8(out, 60),
        CanonicalRequestV1::ReadinessRegister { kind, interest, mode, tag } => {
            put_u8(out, 61);
            put_resource_kind(out, *kind);
            put_u8(out, *interest as u8);
            put_u8(out, *mode as u8);
            put_u16(out, *tag);
        }
        CanonicalRequestV1::EventCounterOpen => put_u8(out, 70),
        CanonicalRequestV1::EventCounterAdd { amount } => {
            put_u8(out, 71);
            put_u64(out, *amount);
        }
        CanonicalRequestV1::EventCounterTake => put_u8(out, 72),
        CanonicalRequestV1::MonotonicTimerOpen => put_u8(out, 73),
        CanonicalRequestV1::MonotonicTimerArm { first, period } => {
            put_u8(out, 74);
            put_option(out, *first, put_u64);
            put_option(out, *period, |out, inner| put_option(out, inner, put_u64));
        }
        CanonicalRequestV1::MonotonicTimerDisarm => put_u8(out, 75),
        CanonicalRequestV1::MonotonicTimerTake => put_u8(out, 76),
        CanonicalRequestV1::SignalClaimOpen { signals } => { put_u8(out, 77); put_u8(out, *signals); }
        CanonicalRequestV1::SignalClaimTake => put_u8(out, 78),
        CanonicalRequestV1::BufferThaw { start, bytes } => {
            put_u8(out, 79);
            put_u64(out, *start);
            put_bytes(out, bytes)?;
        }
        CanonicalRequestV1::ReadinessRearm { tag } => {
            put_u8(out, 69); put_u16(out, *tag);
        }
        CanonicalRequestV1::ReadinessDeregister { tag } => {
            put_u8(out, 62);
            put_u16(out, *tag);
        }
        CanonicalRequestV1::NetAcceptNonblocking => put_u8(out, 64),
        CanonicalRequestV1::NetReceiveNonblocking { buffer_start, length } => { put_u8(out, 65); put_u64(out, *buffer_start); put_u64(out, *length); }
        CanonicalRequestV1::NetSendNonblocking { buffer_start, length } => { put_u8(out, 66); put_u64(out, *buffer_start); put_u64(out, *length); }
        CanonicalRequestV1::NetDatagramSendToNonblocking { buffer_start, length, peer } => {
            put_u8(out, 67); put_u64(out, *buffer_start); put_u64(out, *length); put_socket_address(out, peer)?;
        }
        CanonicalRequestV1::NetDatagramReceiveFromNonblocking { buffer_start, length } => { put_u8(out, 68); put_u64(out, *buffer_start); put_u64(out, *length); }
        CanonicalRequestV1::ReadinessWait { deadline } => {
            put_u8(out, 63);
            put_option(out, *deadline, put_u64);
        }
    }
    Ok(())
}

fn put_socket_address(out: &mut Vec<u8>, address: &crate::SocketAddressV1) -> Result<(), EffectTraceWireError> {
    address.validate().map_err(|_| EffectTraceWireError)?;
    match address {
        crate::SocketAddressV1::Inet4 { octets, port } => {
            put_u8(out, 0);
            out.extend_from_slice(octets);
            put_u16(out, *port);
        }
        crate::SocketAddressV1::Inet6 { octets, port } => {
            put_u8(out, 1);
            out.extend_from_slice(octets);
            put_u16(out, *port);
        }
        crate::SocketAddressV1::Unix { path } => {
            put_u8(out, 2);
            put_bytes(out, path)?;
        }
    }
    Ok(())
}

fn put_node_kind(out: &mut Vec<u8>, kind: FsNodeKindV1) {
    put_u8(out, kind.tag());
}

fn put_option<T>(out: &mut Vec<u8>, value: Option<T>, put: impl FnOnce(&mut Vec<u8>, T)) {
    put_u8(out, u8::from(value.is_some()));
    if let Some(value) = value {
        put(out, value);
    }
}

fn put_reply(out: &mut Vec<u8>, reply: &CanonicalReplyV1) -> Result<(), EffectTraceWireError> {
    match reply {
        CanonicalReplyV1::Unit => put_u8(out, 0),
        CanonicalReplyV1::Bool(value) => {
            put_u8(out, 1);
            put_u8(out, u8::from(*value));
        }
        CanonicalReplyV1::Bytes(bytes) => {
            put_u8(out, 2);
            put_bytes(out, bytes)?;
        }
        CanonicalReplyV1::ReadChunk(bytes) => {
            put_u8(out, 3);
            put_bytes(out, bytes)?;
        }
        CanonicalReplyV1::ReadEof => put_u8(out, 4),
        CanonicalReplyV1::Instant(bytes) => {
            put_u8(out, 5);
            put_bytes(out, bytes)?;
        }
        CanonicalReplyV1::MonotonicInstant(bytes) => {
            put_u8(out, 12);
            put_bytes(out, bytes)?;
        }
        CanonicalReplyV1::FileMetadata(metadata) => {
            put_u8(out, 6);
            put_u64(out, metadata.size);
            put_node_kind(out, metadata.kind);
            if metadata.mode.is_some_and(|mode| mode > 0o7777) {
                return Err(EffectTraceWireError);
            }
            put_option(out, metadata.mode, put_u64);
            put_option(out, metadata.links, put_u64);
            put_u64(out, metadata.device_major);
            put_u64(out, metadata.device_minor);
            put_option(out, metadata.inode, put_u64);
            for time in [
                metadata.modified,
                metadata.changed,
                metadata.accessed,
                metadata.born,
            ] {
                put_option(out, time, |out, value| out.extend(value.to_be_bytes()));
            }
            put_option(out, metadata.owner, put_u64);
            put_option(out, metadata.group, put_u64);
            put_option(out, metadata.blocks, put_u64);
            put_u64(out, metadata.block_size);
            put_option(out, metadata.special_major, put_u64);
            put_option(out, metadata.special_minor, put_u64);
        }
        CanonicalReplyV1::DirectoryEnd => put_u8(out, 17),
        CanonicalReplyV1::DirectoryEntries(entries) => {
            if entries.is_empty() {
                return Err(EffectTraceWireError);
            }
            put_u8(out, 7);
            put_u64(
                out,
                u64::try_from(entries.len()).map_err(|_| EffectTraceWireError)?,
            );
            for entry in entries {
                put_bytes(out, &entry.name)?;
                put_node_kind(out, entry.kind);
            }
        }
        CanonicalReplyV1::ResourceAcquired {
            schema_version,
            resource_kind,
            identity,
        } => {
            put_u8(out, 8);
            put_u16(out, *schema_version);
            put_resource_kind(out, *resource_kind);
            put_u64(out, identity.0);
        }
        CanonicalReplyV1::ResourceSettlement(settlement) => {
            put_u8(out, 9);
            put_settlement(out, settlement);
        }
        CanonicalReplyV1::ReadProgress(progress) => {
            put_u8(out, 10);
            match progress {
                crate::ReadProgressV1::ReadSome { span, transferred } => {
                    put_u8(out, 0);
                    put_u64(out, span.start());
                    put_u64(out, span.length());
                    put_u64(out, transferred.get());
                    put_u64(out, transferred.effective_request());
                }
                crate::ReadProgressV1::ReadEof => put_u8(out, 1),
            }
        }
        CanonicalReplyV1::WriteProgress(crate::WriteProgressV1::Wrote(transferred)) => {
            put_u8(out, 11);
            put_u64(out, transferred.get());
            put_u64(out, transferred.effective_request());
        }
        CanonicalReplyV1::SocketAddress(address) => {
            put_u8(out, 16);
            put_socket_address(out, address)?;
        }
        // Spec 38 §1.13.3: a resolver answer is never empty and never Unix.
        CanonicalReplyV1::SocketAddresses(addresses) => {
            if addresses.is_empty()
                || addresses.iter().any(|address| matches!(address, crate::SocketAddressV1::Unix { .. }))
            {
                return Err(EffectTraceWireError);
            }
            put_u8(out, 19);
            put_u64(out, u64::try_from(addresses.len()).map_err(|_| EffectTraceWireError)?);
            for address in addresses {
                put_socket_address(out, address)?;
            }
        }
        CanonicalReplyV1::SignalReceived(signal) => { put_u8(out, 23); put_u8(out, signal.index()); }
        CanonicalReplyV1::EventCount(count) => {
            put_u8(out, 22);
            put_u64(out, *count);
        }
        CanonicalReplyV1::SystemNames(names) => {
            put_u8(out, 24);
            for text in [&names.system, &names.node, &names.release, &names.version, &names.machine] {
                put_bytes(out, text)?;
            }
        }
        CanonicalReplyV1::SystemProcessors(processors) => {
            put_u8(out, 25);
            put_u64(out, processors.usable);
            put_u64(out, processors.installed);
        }
        CanonicalReplyV1::ProcessIdentity(identity) => {
            put_u8(out, 26);
            for number in [
                identity.real_user,
                identity.effective_user,
                identity.real_group,
                identity.effective_group,
            ] {
                put_u64(out, u64::from(number));
            }
            put_group_numbers(out, &identity.groups)?;
        }
        CanonicalReplyV1::UserAccount(account) => {
            put_u8(out, 27);
            put_u8(out, u8::from(account.is_some()));
            if let Some(account) = account {
                put_bytes(out, &account.name)?;
                put_u64(out, account.user.into());
                put_u64(out, account.group.into());
            }
        }
        CanonicalReplyV1::GroupAccount(account) => {
            put_u8(out, 28);
            put_u8(out, u8::from(account.is_some()));
            if let Some(account) = account {
                put_bytes(out, &account.name)?;
                put_u64(out, account.group.into());
            }
        }
        CanonicalReplyV1::UserGroups(groups) => {
            put_u8(out, 29);
            put_u8(out, u8::from(groups.is_some()));
            if let Some(groups) = groups {
                put_group_numbers(out, groups)?;
            }
        }
        CanonicalReplyV1::Niceness(niceness) => {
            put_u8(out, 30);
            put_u64(out, niceness.get() as u64);
        }
        CanonicalReplyV1::WouldBlock => put_u8(out, 21),
        CanonicalReplyV1::Readiness(outcome) => {
            put_u8(out, 20);
            match outcome {
                crate::ReadinessOutcomeV1::Expired => put_u8(out, 0),
                crate::ReadinessOutcomeV1::Ready(head, tail) => {
                    put_u8(out, 1);
                    let count = 1 + tail.len();
                    if count > usize::from(u16::MAX) + 1 {
                        return Err(EffectTraceWireError);
                    }
                    put_u64(out, count as u64);
                    let mut last = None;
                    for &event in std::iter::once(head).chain(tail) {
                        if last.is_some_and(|prev| prev >= event.tag()) {
                            return Err(EffectTraceWireError);
                        }
                        last = Some(event.tag());
                        match event {
                            crate::ReadinessEventV1::MemberReady(tag, interest) => {
                                put_u8(out, 0); put_u16(out, tag); put_u8(out, interest as u8);
                            }
                            crate::ReadinessEventV1::MemberReleased(tag) => {
                                put_u8(out, 1); put_u16(out, tag);
                            }
                        }
                    }
                }
            }
        }
        CanonicalReplyV1::DatagramReceipt(receipt) => {
            put_u8(out, 18);
            let put_sender = |out: &mut Vec<u8>, sender: &Option<crate::SocketAddressV1>| match sender {
                None => { put_u8(out, 0); Ok(()) }
                Some(address) => { put_u8(out, 1); put_socket_address(out, address) }
            };
            match receipt {
                crate::DatagramReceiptV1::Empty { sender } => {
                    put_u8(out, 0);
                    put_sender(out, sender)?;
                }
                crate::DatagramReceiptV1::Received { span, transferred, truncated, sender } => {
                    put_u8(out, 1);
                    put_u64(out, span.start());
                    put_u64(out, span.length());
                    put_u64(out, transferred.get());
                    put_u64(out, transferred.effective_request());
                    put_u8(out, u8::from(*truncated));
                    put_sender(out, sender)?;
                }
            }
        }
        CanonicalReplyV1::ChildExit(exit) => {
            put_u8(out, 15);
            match exit {
                crate::ChildExitV1::Exited(code) => { put_u8(out, 0); put_u8(out, *code); }
                crate::ChildExitV1::Signaled(signal) => { put_u8(out, 1); put_u8(out, *signal); }
            }
        }
    }
    Ok(())
}

fn put_resource_kind(out: &mut Vec<u8>, kind: ResourceKindV1) {
    match kind {
        ResourceKindV1::FsHandle => put_u8(out, 0),
        ResourceKindV1::Buffer => put_u8(out, 1),
        ResourceKindV1::Mapping => put_u8(out, 2),
        ResourceKindV1::SpawnPlan => put_u8(out, 3),
        ResourceKindV1::ChildProcess => put_u8(out, 4),
        ResourceKindV1::PipeRead => put_u8(out, 5),
        ResourceKindV1::PipeWrite => put_u8(out, 6),
        ResourceKindV1::SocketListener => put_u8(out, 7),
        ResourceKindV1::SocketStream => put_u8(out, 8),
        ResourceKindV1::SocketDatagram => put_u8(out, 9),
        ResourceKindV1::ReadinessSet => put_u8(out, 10),
        ResourceKindV1::EventCounter => put_u8(out, 11),
        ResourceKindV1::MonotonicTimer => put_u8(out, 12),
        ResourceKindV1::SignalClaim => put_u8(out, 13),
    }
}

fn put_settlement(out: &mut Vec<u8>, settlement: &ResourceSettlementObservationV1) {
    put_u16(out, settlement.schema_version);
    put_resource_kind(out, settlement.resource_kind);
    put_u64(out, settlement.identity.0);
    match settlement.outcome {
        ResourceSettlementOutcomeV1::Released => put_u8(out, 0),
        ResourceSettlementOutcomeV1::ReleaseFailed(io) => {
            put_u8(out, 1);
            put_io_error(out, io);
        }
    }
}

fn put_io_error(out: &mut Vec<u8>, error: IoErrorIdentityV1) {
    let (tag, raw) = match error {
        IoErrorIdentityV1::NotFound => (0, None),
        IoErrorIdentityV1::PermissionDenied => (1, None),
        IoErrorIdentityV1::CapabilityDenied => (12, None),
        IoErrorIdentityV1::BrokenPipe => (2, None),
        IoErrorIdentityV1::Interrupted => (3, None),
        IoErrorIdentityV1::AlreadyExists => (4, None),
        IoErrorIdentityV1::InvalidInput => (5, None),
        IoErrorIdentityV1::IsDirectory => (6, None),
        IoErrorIdentityV1::NotDirectory => (7, None),
        IoErrorIdentityV1::NotEmpty => (8, None),
        IoErrorIdentityV1::Unsupported => (9, None),
        IoErrorIdentityV1::Other(raw) => (10, Some(raw)),
        IoErrorIdentityV1::Revoked => (11, None),
    };
    put_u8(out, tag);
    if let Some(raw) = raw {
        put_i32(out, raw);
    }
}

fn fs_operation_tag(operation: FsCapabilityOperationV1) -> u8 {
    match operation {
        FsCapabilityOperationV1::Read => 0,
        FsCapabilityOperationV1::Write => 1,
        FsCapabilityOperationV1::Append => 2,
        FsCapabilityOperationV1::Metadata => 3,
        FsCapabilityOperationV1::Enumerate => 4,
        FsCapabilityOperationV1::CreateDirectory => 5,
        FsCapabilityOperationV1::RemoveFile => 6,
        FsCapabilityOperationV1::RemoveDirectory => 7,
        FsCapabilityOperationV1::RenameSource => 8,
        FsCapabilityOperationV1::RenameDestination => 9,
        FsCapabilityOperationV1::ChangeMode => 10,
        FsCapabilityOperationV1::SetLength => 12,
        FsCapabilityOperationV1::Sync => 13,
        FsCapabilityOperationV1::Spawn => 17,
        FsCapabilityOperationV1::WriteExisting => 18,
        FsCapabilityOperationV1::ReadLink => 19,
        FsCapabilityOperationV1::CreateSymbolicLink => 20,
        FsCapabilityOperationV1::CreateHardLink => 21,
        FsCapabilityOperationV1::SetTimes => 22,
        FsCapabilityOperationV1::ChangeOwner => 23,
    }
}

fn put_denial(out: &mut Vec<u8>, denial: &CapabilityDeniedV1) {
    match denial {
        CapabilityDeniedV1::RightNotHeld {
            operation,
            held_rights,
        } => {
            put_u8(out, 0);
            put_u8(out, fs_operation_tag(*operation));
            put_u16(out, *held_rights);
        }
        CapabilityDeniedV1::AuthorityInsufficient => put_u8(out, 1),
        CapabilityDeniedV1::ScopeEscape => put_u8(out, 2),
        CapabilityDeniedV1::SymlinkDenied => put_u8(out, 3),
        CapabilityDeniedV1::MalformedCapability => put_u8(out, 4),
    }
}

fn put_cause(out: &mut Vec<u8>, cause: &FileErrorCauseV1) {
    match cause {
        FileErrorCauseV1::Io(error) => {
            put_u8(out, 0);
            put_io_error(out, *error);
        }
        FileErrorCauseV1::Capability(error) => {
            put_u8(out, 1);
            put_denial(out, error);
        }
    }
}

fn put_error(out: &mut Vec<u8>, error: &SemanticErrorV1) -> Result<(), EffectTraceWireError> {
    match error {
        SemanticErrorV1::Io(error) => {
            put_u8(out, 0);
            put_io_error(out, *error);
        }
        SemanticErrorV1::File(error) => {
            put_u8(out, 1);
            put_u16(out, error.operation as u16);
            put_bytes(out, &error.relative_path)?;
            put_cause(out, &error.cause);
        }
        SemanticErrorV1::Capability(error) => {
            put_u8(out, 2);
            put_denial(out, error);
        }
        SemanticErrorV1::Resource(error) => {
            put_u8(out, 3);
            match error {
                ResourceErrorV1::Closed => put_u8(out, 0),
                ResourceErrorV1::MalformedResource => put_u8(out, 1),
                ResourceErrorV1::RightNotHeld { required, held } => {
                    put_u8(out, 2);
                    put_u16(out, *required);
                    put_u16(out, *held);
                }
                ResourceErrorV1::ReleaseFailed {
                    schema_version,
                    resource_kind,
                    identity,
                    io,
                } => {
                    put_u8(out, 3);
                    put_u16(out, *schema_version);
                    put_resource_kind(out, *resource_kind);
                    put_u64(out, identity.0);
                    put_io_error(out, *io);
                }
                ResourceErrorV1::ResourceKindMismatch { expected, actual } => {
                    put_u8(out, 4);
                    put_resource_kind(out, *expected);
                    put_resource_kind(out, *actual);
                }
                ResourceErrorV1::BufferLimit => put_u8(out, 5),
                ResourceErrorV1::InvalidOffset => put_u8(out, 6),
                ResourceErrorV1::InvalidBounds => put_u8(out, 7),
                ResourceErrorV1::NoProgress => put_u8(out, 8),
                ResourceErrorV1::AllocationFailed => put_u8(out, 9),
                ResourceErrorV1::MappingLimit => put_u8(out, 10),
            }
        }
    }
    Ok(())
}

fn capacity_scope_resource_is_valid(
    scope: crate::CapacityScopeV1,
    resource: crate::CapacityResourceV1,
) -> bool {
    use crate::{CapacityResourceV1 as Resource, CapacityScopeV1 as Scope};
    match (scope, resource) {
        (Scope::Runtime, Resource::InvocationEpochs)
        | (Scope::Invocation, Resource::EventGenerations | Resource::LivePendingSlots | Resource::ControlStackWords)
        | (
            Scope::Invocation | Scope::Persistent,
            Resource::Nodes | Resource::Words | Resource::DataBytes | Resource::NativeIntLimbs,
        ) => true,
        _ => false,
    }
}

pub fn encode_linked_effect_trace(
    trace: &LinkedEffectTrace,
) -> Result<Vec<u8>, EffectTraceWireError> {
    if trace.terminal_exit
        != crate::terminal_exit_class(trace.terminal_value, trace.terminal_error.as_ref())
    {
        return Err(EffectTraceWireError);
    }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u64(&mut out, trace.plan_hash);
    out.extend_from_slice(&trace.target_abi_hash);
    out.extend_from_slice(&trace.host_effect_abi_hash);
    put_i64(&mut out, trace.terminal_value);
    match &trace.terminal_error {
        None => put_u8(&mut out, 0),
        Some(crate::TerminalErrorV1::RootExecutionDenied) => put_u8(&mut out, 1),
        Some(crate::TerminalErrorV1::SelectedCallIntegrity(fault)) => {
            if trace.terminal_value != crate::SELECTED_CALL_INTEGRITY_STATUS_V1 {
                return Err(EffectTraceWireError);
            }
            put_u8(&mut out, 4);
            put_u8(
                &mut out,
                match fault {
                    crate::SelectedCallIntegrityFaultV1::WrongActivation => 0,
                    crate::SelectedCallIntegrityFaultV1::InvalidSlot => 1,
                    crate::SelectedCallIntegrityFaultV1::StaleGeneration => 2,
                    crate::SelectedCallIntegrityFaultV1::Spent => 3,
                    crate::SelectedCallIntegrityFaultV1::WrongTarget => 4,
                },
            );
        }
        Some(crate::TerminalErrorV1::CapacityExhausted(failure)) => {
            if !capacity_scope_resource_is_valid(failure.scope, failure.resource)
                || trace.terminal_value != crate::CAPACITY_EXHAUSTED_STATUS_V1
                || failure.requested <= failure.limit
            {
                return Err(EffectTraceWireError);
            }
            put_u8(&mut out, 3);
            put_u8(
                &mut out,
                match failure.scope {
                    crate::CapacityScopeV1::Runtime => 0,
                    crate::CapacityScopeV1::Invocation => 1,
                    crate::CapacityScopeV1::Persistent => 2,
                },
            );
            put_u8(
                &mut out,
                match failure.resource {
                    crate::CapacityResourceV1::InvocationEpochs => 0,
                    crate::CapacityResourceV1::EventGenerations => 1,
                    crate::CapacityResourceV1::LivePendingSlots => 2,
                    crate::CapacityResourceV1::Nodes => 3,
                    crate::CapacityResourceV1::Words => 4,
                    crate::CapacityResourceV1::DataBytes => 5,
                    crate::CapacityResourceV1::NativeIntLimbs => 6,
                    crate::CapacityResourceV1::ControlStackWords => 7,
                },
            );
            out.extend_from_slice(&failure.limit.to_le_bytes());
            out.extend_from_slice(&failure.requested.to_le_bytes());
        }
        Some(crate::TerminalErrorV1::HomeRootResolutionFailed(failure)) => {
            put_u8(&mut out, 2);
            match failure {
                crate::HomeRootResolutionFailureV1::NoAccountRecord => put_u8(&mut out, 0),
                crate::HomeRootResolutionFailureV1::AccountRecordTooLarge => put_u8(&mut out, 1),
                crate::HomeRootResolutionFailureV1::AccountLookup(error) => {
                    put_u8(&mut out, 2);
                    put_io_error(&mut out, *error);
                }
                crate::HomeRootResolutionFailureV1::InvalidAccountRecord => put_u8(&mut out, 3),
                crate::HomeRootResolutionFailureV1::RootOpen(error) => {
                    put_u8(&mut out, 4);
                    put_io_error(&mut out, *error);
                }
                crate::HomeRootResolutionFailureV1::ScopeEscape => put_u8(&mut out, 5),
                crate::HomeRootResolutionFailureV1::SymlinkDenied => put_u8(&mut out, 6),
            }
        }
        Some(_) => return Err(EffectTraceWireError),
    }
    put_terminal_exit(&mut out, trace.terminal_exit);
    put_u64(
        &mut out,
        u64::try_from(trace.effect_trace.len()).map_err(|_| EffectTraceWireError)?,
    );
    for event in &trace.effect_trace {
        put_u64(&mut out, event.sequence);
        put_u16(&mut out, event.operation as u16);
        match &event.capability {
            None => put_u8(&mut out, 0),
            Some(identity) => {
                put_u8(&mut out, 1);
                put_string(&mut out, &identity.0)?;
            }
        }
        put_u64(
            &mut out,
            u64::try_from(event.resource_bindings.len()).map_err(|_| EffectTraceWireError)?,
        );
        for (role, identity) in &event.resource_bindings {
            put_role(&mut out, *role);
            put_u64(&mut out, identity.0);
        }
        validate_nonblocking_shape(event.operation, &event.request, &event.outcome)?;
        put_request(&mut out, &event.request)?;
        match &event.outcome {
            CanonicalOutcomeV1::Success(reply) => {
                put_u8(&mut out, 0);
                put_reply(&mut out, reply)?;
            }
            CanonicalOutcomeV1::Error(error) => {
                put_u8(&mut out, 1);
                put_error(&mut out, error)?;
            }
        }
    }
    match trace.region_end {
        None => put_u8(&mut out, 0),
        Some(end) => {
            put_u8(&mut out, 1);
            for counts in [
                end.invocation.live,
                end.invocation.released,
                end.persistent.live,
                end.persistent.released,
            ] {
                put_u64(&mut out, counts.nodes);
                put_u64(&mut out, counts.words);
                put_u64(&mut out, counts.data_bytes);
                put_u64(&mut out, counts.native_int_limbs);
            }
        }
    }
    Ok(out)
}

struct Cursor<'a> {
    bytes: &'a [u8],
    position: usize,
}
impl<'a> Cursor<'a> {
    fn remaining(&self) -> usize {
        self.bytes.len() - self.position
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], EffectTraceWireError> {
        let end = self.position.checked_add(len).ok_or(EffectTraceWireError)?;
        let value = self
            .bytes
            .get(self.position..end)
            .ok_or(EffectTraceWireError)?;
        self.position = end;
        Ok(value)
    }
    fn u8(&mut self) -> Result<u8, EffectTraceWireError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, EffectTraceWireError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, EffectTraceWireError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn i64(&mut self) -> Result<i64, EffectTraceWireError> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, EffectTraceWireError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn bytes(&mut self) -> Result<Vec<u8>, EffectTraceWireError> {
        let len = usize::try_from(self.u64()?).map_err(|_| EffectTraceWireError)?;
        Ok(self.take(len)?.to_vec())
    }
    fn string(&mut self) -> Result<String, EffectTraceWireError> {
        String::from_utf8(self.bytes()?).map_err(|_| EffectTraceWireError)
    }
}

fn get_stream(cursor: &mut Cursor<'_>) -> Result<ConsoleStreamV1, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(ConsoleStreamV1::Stdin),
        1 => Ok(ConsoleStreamV1::Stdout),
        2 => Ok(ConsoleStreamV1::Stderr),
        _ => Err(EffectTraceWireError),
    }
}
fn get_role(cursor: &mut Cursor<'_>) -> Result<ResourceBindingRole, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(ResourceBindingRole::File),
        1 => Ok(ResourceBindingRole::Buffer),
        2 => Ok(ResourceBindingRole::Target),
        3 => Ok(ResourceBindingRole::Member),
        _ => Err(EffectTraceWireError),
    }
}
fn get_terminal_exit(cursor: &mut Cursor<'_>) -> Result<TerminalExitClass, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(TerminalExitClass::NormalReturn),
        1 => Ok(TerminalExitClass::ReturnedError),
        2 => Ok(TerminalExitClass::ControlledTrap),
        _ => Err(EffectTraceWireError),
    }
}
fn get_bool(cursor: &mut Cursor<'_>) -> Result<bool, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(EffectTraceWireError),
    }
}
fn get_mapping_protection(
    cursor: &mut Cursor<'_>,
) -> Result<MappingProtectionV1, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(MappingProtectionV1::ReadOnly),
        1 => Ok(MappingProtectionV1::Writable),
        _ => Err(EffectTraceWireError),
    }
}
fn get_node_kind(cursor: &mut Cursor<'_>) -> Result<FsNodeKindV1, EffectTraceWireError> {
    FsNodeKindV1::from_tag(cursor.u8()?).ok_or(EffectTraceWireError)
}
fn get_request(cursor: &mut Cursor<'_>) -> Result<CanonicalRequestV1, EffectTraceWireError> {
    Ok(match cursor.u8()? {
        0 => CanonicalRequestV1::ConsoleRead {
            stream: get_stream(cursor)?,
            limit: cursor.u64()?,
        },
        1 => CanonicalRequestV1::ConsoleWrite {
            stream: get_stream(cursor)?,
            bytes: cursor.bytes()?,
        },
        2 => CanonicalRequestV1::ConsoleFlush {
            stream: get_stream(cursor)?,
        },
        3 => CanonicalRequestV1::ConsoleIsTerminal {
            stream: get_stream(cursor)?,
        },
        4 => CanonicalRequestV1::ClockWallNow,
        22 => CanonicalRequestV1::ClockMonotonicNow,
        23 => CanonicalRequestV1::ClockSleepUntil {
            deadline: cursor.u64()?,
        },
        24 => CanonicalRequestV1::EntropyRandomBytes {
            count: cursor.u64()?,
        },
        5 => CanonicalRequestV1::FsReadFile {
            path: cursor.bytes()?,
        },
        6 => {
            let path = cursor.bytes()?;
            let create_policy = match cursor.u8()? {
                0 => CreatePolicyV1::CreateNew,
                1 => CreatePolicyV1::CreateOrTruncate,
                2 => CreatePolicyV1::CreateOrKeep,
                3 => CreatePolicyV1::CreateNewPrivate,
                _ => return Err(EffectTraceWireError),
            };
            CanonicalRequestV1::FsWriteFile {
                path,
                create_policy,
                bytes: cursor.bytes()?,
            }
        }
        7 => CanonicalRequestV1::FsAppendFile {
            path: cursor.bytes()?,
            bytes: cursor.bytes()?,
        },
        8 => CanonicalRequestV1::FsMetadata {
            path: cursor.bytes()?,
        },
        // Request tag 9 retired with the whole-directory operation.
        50 => CanonicalRequestV1::FsOpenDirectory { path: cursor.bytes()? },
        51 => CanonicalRequestV1::FsReadDirectoryBatch,
        94 => CanonicalRequestV1::FsEnterDirectory {
            path: cursor.bytes()?,
            entry: get_bool(cursor)?,
        },
        80 => CanonicalRequestV1::FsReadLink { path: cursor.bytes()? },
        85 => CanonicalRequestV1::FsCreateSymbolicLink {
            text: cursor.bytes()?,
            path: cursor.bytes()?,
        },
        86 => CanonicalRequestV1::FsCreateHardLink {
            existing: cursor.bytes()?,
            path: cursor.bytes()?,
        },
        87 => CanonicalRequestV1::FsSetTimes {
            path: cursor.bytes()?,
            accessed: get_file_time(cursor)?,
            modified: get_file_time(cursor)?,
            entry: get_bool(cursor)?,
        },
        91 => CanonicalRequestV1::FsChangeOwner {
            path: cursor.bytes()?,
            owner: get_owner_number(cursor)?,
            group: get_owner_number(cursor)?,
            entry: get_bool(cursor)?,
        },
        10 => CanonicalRequestV1::FsCreateDirectory {
            path: cursor.bytes()?,
            private: get_bool(cursor)?,
        },
        11 => CanonicalRequestV1::FsRemoveFile {
            path: cursor.bytes()?,
        },
        12 => CanonicalRequestV1::FsRemoveDirectory {
            recursive: get_bool(cursor)?,
            path: cursor.bytes()?,
        },
        13 => CanonicalRequestV1::FsRename {
            source: cursor.bytes()?,
            destination: cursor.bytes()?,
        },
        14 => CanonicalRequestV1::FsChangeMode {
            path: cursor.bytes()?,
            mode: cursor.u16()?,
            entry: get_bool(cursor)?,
        },
        15 => CanonicalRequestV1::FsOpen {
            path: cursor.bytes()?,
            mode: match cursor.u8()? {
                0 => FsOpenModeV1::Read,
                1 => FsOpenModeV1::Metadata,
                2 => FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNew),
                3 => FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate),
                4 => FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep),
                5 => FsOpenModeV1::WriteExisting,
                6 => FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNewPrivate),
                _ => return Err(EffectTraceWireError),
            },
        },
        16 => CanonicalRequestV1::FsHandleMetadata,
        17 => CanonicalRequestV1::ResourceRelease,
        18 => CanonicalRequestV1::FsReadAt {
            file_offset: cursor.u64()?,
            buffer_start: cursor.u64()?,
            length: cursor.u64()?,
        },
        19 => CanonicalRequestV1::FsWriteAt {
            file_offset: cursor.u64()?,
            buffer_start: cursor.u64()?,
            length: cursor.u64()?,
        },
        26 => CanonicalRequestV1::FsSetLength {
            length: cursor.u64()?,
        },
        27 => CanonicalRequestV1::FsSync {
            mode: match cursor.u8()? {
                0 => FsSyncModeV1::SyncFull,
                1 => FsSyncModeV1::SyncData,
                _ => return Err(EffectTraceWireError),
            },
        },
        20 => CanonicalRequestV1::BufferAllocate {
            capacity: cursor.u64()?,
        },
        21 => CanonicalRequestV1::BufferFreeze {
            start: cursor.u64()?,
            length: cursor.u64()?,
        },
        31 => CanonicalRequestV1::MappingAllocate {
            length: cursor.u64()?,
            protection: get_mapping_protection(cursor)?,
        },
        32 => CanonicalRequestV1::MappingReadView {
            start: cursor.u64()?,
            length: cursor.u64()?,
        },
        33 => CanonicalRequestV1::MappingWriteView {
            start: cursor.u64()?,
            bytes: cursor.bytes()?,
        },
        34 => CanonicalRequestV1::MappingAcquireFile {
            length: cursor.u64()?,
            protection: get_mapping_protection(cursor)?,
        },
        95 => CanonicalRequestV1::FsReadNext {
            buffer_start: cursor.u64()?,
            length: cursor.u64()?,
        },
        96 => CanonicalRequestV1::FsWriteNext {
            buffer_start: cursor.u64()?,
            length: cursor.u64()?,
        },
        35 => CanonicalRequestV1::ResourceStreamRead { buffer_start: cursor.u64()?, length: cursor.u64()? },
        36 => CanonicalRequestV1::ResourceStreamWrite { buffer_start: cursor.u64()?, length: cursor.u64()? },
        37 => CanonicalRequestV1::ProcessPlanOpen { program: cursor.bytes()? },
        38 => CanonicalRequestV1::ProcessPlanPush { field: cursor.u64()?, first: cursor.bytes()?, second: cursor.bytes()?, scalar: cursor.u64()? },
        39 => CanonicalRequestV1::ProcessSpawn,
        40 => CanonicalRequestV1::ProcessTakePipe { fd: cursor.u64()? },
        41 => CanonicalRequestV1::ProcessWait,
        42 => CanonicalRequestV1::ProcessSignal { signal: cursor.u64()? },
        43 => CanonicalRequestV1::NetListen { address: get_socket_address(cursor)? },
        44 => CanonicalRequestV1::NetAccept,
        45 => CanonicalRequestV1::NetConnect { address: get_socket_address(cursor)? },
        46 => CanonicalRequestV1::NetReceive { buffer_start: cursor.u64()?, length: cursor.u64()? },
        47 => CanonicalRequestV1::NetSend { buffer_start: cursor.u64()?, length: cursor.u64()? },
        48 => CanonicalRequestV1::NetShutdown { how: cursor.u64()? },
        49 => CanonicalRequestV1::NetLocalAddress,
        52 => CanonicalRequestV1::NetDatagramBind { address: get_socket_address(cursor)? },
        53 => CanonicalRequestV1::NetDatagramSendTo {
            buffer_start: cursor.u64()?, length: cursor.u64()?, peer: get_socket_address(cursor)?,
        },
        54 => CanonicalRequestV1::NetDatagramReceiveFrom { buffer_start: cursor.u64()?, length: cursor.u64()? },
        55 => CanonicalRequestV1::NetDatagramLocalAddress,
        56 => CanonicalRequestV1::NetListenReusable { address: get_socket_address(cursor)? },
        57 => CanonicalRequestV1::NetStreamOptionSet { option: cursor.u64()?, enabled: get_bool(cursor)? },
        58 => CanonicalRequestV1::NetStreamOptionGet { option: cursor.u64()? },
        59 => CanonicalRequestV1::ResolveName { name: cursor.bytes()?, port: cursor.u16()? },
        60 => CanonicalRequestV1::ReadinessOpen,
        61 => CanonicalRequestV1::ReadinessRegister {
            kind: get_resource_kind(cursor)?,
            interest: get_readiness_interest(cursor)?,
            mode: crate::ReadinessModeV1::from_code(cursor.u8()?).ok_or(EffectTraceWireError)?,
            tag: cursor.u16()?,
        },
        62 => CanonicalRequestV1::ReadinessDeregister { tag: cursor.u16()? },
        63 => CanonicalRequestV1::ReadinessWait { deadline: get_option(cursor, Cursor::u64)? },
        64 => CanonicalRequestV1::NetAcceptNonblocking,
        65 => CanonicalRequestV1::NetReceiveNonblocking { buffer_start: cursor.u64()?, length: cursor.u64()? },
        66 => CanonicalRequestV1::NetSendNonblocking { buffer_start: cursor.u64()?, length: cursor.u64()? },
        67 => CanonicalRequestV1::NetDatagramSendToNonblocking {
            buffer_start: cursor.u64()?, length: cursor.u64()?, peer: get_socket_address(cursor)?,
        },
        68 => CanonicalRequestV1::NetDatagramReceiveFromNonblocking { buffer_start: cursor.u64()?, length: cursor.u64()? },
        69 => CanonicalRequestV1::ReadinessRearm { tag: cursor.u16()? },
        70 => CanonicalRequestV1::EventCounterOpen,
        71 => CanonicalRequestV1::EventCounterAdd { amount: cursor.u64()? },
        72 => CanonicalRequestV1::EventCounterTake,
        73 => CanonicalRequestV1::MonotonicTimerOpen,
        74 => CanonicalRequestV1::MonotonicTimerArm {
            first: get_option(cursor, Cursor::u64)?,
            period: get_option(cursor, |c| get_option(c, Cursor::u64))?,
        },
        75 => CanonicalRequestV1::MonotonicTimerDisarm,
        76 => CanonicalRequestV1::MonotonicTimerTake,
        77 => CanonicalRequestV1::SignalClaimOpen { signals: cursor.u8()? },
        78 => CanonicalRequestV1::SignalClaimTake,
        79 => CanonicalRequestV1::BufferThaw { start: cursor.u64()?, bytes: cursor.bytes()? },
        81 => CanonicalRequestV1::SystemNames,
        82 => CanonicalRequestV1::SystemProcessors,
        83 => CanonicalRequestV1::SystemIdentity,
        88 => CanonicalRequestV1::SystemUser { account: get_account_key(cursor)? },
        89 => CanonicalRequestV1::SystemGroup { account: get_account_key(cursor)? },
        90 => CanonicalRequestV1::SystemUserGroups { name: cursor.bytes()? },
        92 => CanonicalRequestV1::ProcessChangeNiceness {
            change: crate::NicenessChangeV1::of(get_bool(cursor)?, cursor.u64()?)
                .ok_or(EffectTraceWireError)?,
        },
        93 => CanonicalRequestV1::SystemNiceness,
        84 => CanonicalRequestV1::FsOpenStandardStream {
            stream: get_stream(cursor)?,
        },
        _ => return Err(EffectTraceWireError),
    })
}

fn get_socket_address(cursor: &mut Cursor<'_>) -> Result<crate::SocketAddressV1, EffectTraceWireError> {
    let address = match cursor.u8()? {
        0 => crate::SocketAddressV1::Inet4 {
            octets: cursor.take(4)?.try_into().map_err(|_| EffectTraceWireError)?,
            port: cursor.u16()?,
        },
        1 => crate::SocketAddressV1::Inet6 {
            octets: cursor.take(16)?.try_into().map_err(|_| EffectTraceWireError)?,
            port: cursor.u16()?,
        },
        2 => crate::SocketAddressV1::Unix { path: cursor.bytes()? },
        _ => return Err(EffectTraceWireError),
    };
    address.validate().map_err(|_| EffectTraceWireError)?;
    Ok(address)
}

/// Fail-closed correlation the reply decoder cannot perform on its own: it
/// sees only a cursor, so `TransferCountV1::new` can prove `0 < count <=
/// effective_request` but nothing bounds `effective_request` against the
/// caller's own raw request length. A crafted trace with a valid count/
/// effective pair but an inflated `effective_request` would otherwise
/// decode. Reject mismatched request/reply shapes outright rather than
/// inferring a budget from a request the reply doesn't correspond to.
fn validate_transfer_request_bound(
    request: &CanonicalRequestV1,
    outcome: &CanonicalOutcomeV1,
) -> Result<(), EffectTraceWireError> {
    match outcome.transfer_request_bound() {
        None => Ok(()),
        Some(crate::TransferRequestBoundV1::ReadAt(transferred)) => match request {
            CanonicalRequestV1::FsReadAt { length, .. }
            | CanonicalRequestV1::FsReadNext { length, .. }
            | CanonicalRequestV1::ResourceStreamRead { length, .. }
            | CanonicalRequestV1::NetReceive { length, .. }
            | CanonicalRequestV1::NetReceiveNonblocking { length, .. }
            | CanonicalRequestV1::NetDatagramReceiveFrom { length, .. }
            | CanonicalRequestV1::NetDatagramReceiveFromNonblocking { length, .. }
                if transferred.effective_request() <= *length =>
            {
                Ok(())
            }
            _ => Err(EffectTraceWireError),
        },
        Some(crate::TransferRequestBoundV1::WriteAt(transferred)) => match request {
            CanonicalRequestV1::FsWriteAt { length, .. }
            | CanonicalRequestV1::FsWriteNext { length, .. }
            | CanonicalRequestV1::ResourceStreamWrite { length, .. }
            | CanonicalRequestV1::NetSend { length, .. }
            | CanonicalRequestV1::NetSendNonblocking { length, .. }
                if transferred.effective_request() <= *length =>
            {
                Ok(())
            }
            _ => Err(EffectTraceWireError),
        },
    }
}

fn get_option<'a, T>(
    cursor: &mut Cursor<'a>,
    get: impl FnOnce(&mut Cursor<'a>) -> Result<T, EffectTraceWireError>,
) -> Result<Option<T>, EffectTraceWireError> {
    if get_bool(cursor)? {
        Ok(Some(get(cursor)?))
    } else {
        Ok(None)
    }
}

/// An account is asked for by its number (0) or by its name (1).
fn put_account_key(
    out: &mut Vec<u8>,
    account: &crate::AccountKeyV1,
) -> Result<(), EffectTraceWireError> {
    match account {
        crate::AccountKeyV1::Number(number) => {
            put_u8(out, 0);
            put_u64(out, *number);
        }
        crate::AccountKeyV1::Name(name) => {
            put_u8(out, 1);
            put_bytes(out, name)?;
        }
    }
    Ok(())
}

fn get_account_key(cursor: &mut Cursor<'_>) -> Result<crate::AccountKeyV1, EffectTraceWireError> {
    Ok(match cursor.u8()? {
        0 => crate::AccountKeyV1::Number(cursor.u64()?),
        1 => crate::AccountKeyV1::Name(cursor.bytes()?),
        _ => return Err(EffectTraceWireError),
    })
}

fn get_account_number(cursor: &mut Cursor<'_>) -> Result<u32, EffectTraceWireError> {
    u32::try_from(cursor.u64()?).map_err(|_| EffectTraceWireError)
}

fn put_group_numbers(out: &mut Vec<u8>, groups: &[u32]) -> Result<(), EffectTraceWireError> {
    put_u64(out, u64::try_from(groups.len()).map_err(|_| EffectTraceWireError)?);
    for group in groups {
        put_u64(out, u64::from(*group));
    }
    Ok(())
}

fn get_group_numbers(cursor: &mut Cursor<'_>) -> Result<Vec<u32>, EffectTraceWireError> {
    let count = usize::try_from(cursor.u64()?).map_err(|_| EffectTraceWireError)?;
    if count > cursor.remaining() / 8 {
        return Err(EffectTraceWireError);
    }
    (0..count).map(|_| get_account_number(cursor)).collect()
}

/// A given time is its signed seconds and then its nanoseconds, both big-endian as
/// the times of a metadata row are.
fn put_file_time(out: &mut Vec<u8>, time: crate::FileTimeV1) {
    match time {
        crate::FileTimeV1::Unchanged => put_u8(out, 0),
        crate::FileTimeV1::Now => put_u8(out, 1),
        crate::FileTimeV1::At {
            seconds,
            nanoseconds,
        } => {
            put_u8(out, 2);
            out.extend_from_slice(&seconds.to_be_bytes());
            out.extend_from_slice(&nanoseconds.to_be_bytes());
        }
        crate::FileTimeV1::OutOfRange => put_u8(out, 3),
    }
}

fn get_file_time(cursor: &mut Cursor<'_>) -> Result<crate::FileTimeV1, EffectTraceWireError> {
    fn octets<const N: usize>(cursor: &mut Cursor<'_>) -> Result<[u8; N], EffectTraceWireError> {
        cursor.take(N)?.try_into().map_err(|_| EffectTraceWireError)
    }
    Ok(match cursor.u8()? {
        0 => crate::FileTimeV1::Unchanged,
        1 => crate::FileTimeV1::Now,
        2 => crate::FileTimeV1::At {
            seconds: i64::from_be_bytes(octets(cursor)?),
            nanoseconds: match u32::from_be_bytes(octets(cursor)?) {
                nanoseconds @ 0..=999_999_999 => nanoseconds,
                _ => return Err(EffectTraceWireError),
            },
        },
        3 => crate::FileTimeV1::OutOfRange,
        _ => return Err(EffectTraceWireError),
    })
}

/// A given number is its four octets, high octet first.
fn put_owner_number(out: &mut Vec<u8>, number: crate::OwnerNumberV1) {
    match number {
        crate::OwnerNumberV1::Unchanged => put_u8(out, 0),
        crate::OwnerNumberV1::Number(number) => {
            put_u8(out, 1);
            out.extend_from_slice(&number.get().to_be_bytes());
        }
        crate::OwnerNumberV1::OutOfRange => put_u8(out, 2),
    }
}

fn get_owner_number(
    cursor: &mut Cursor<'_>,
) -> Result<crate::OwnerNumberV1, EffectTraceWireError> {
    Ok(match cursor.u8()? {
        0 => crate::OwnerNumberV1::Unchanged,
        1 => {
            let octets = cursor.take(4)?.try_into().map_err(|_| EffectTraceWireError)?;
            let number = crate::OwnerIdV1::new(u32::from_be_bytes(octets));
            crate::OwnerNumberV1::Number(number.ok_or(EffectTraceWireError)?)
        }
        2 => crate::OwnerNumberV1::OutOfRange,
        _ => return Err(EffectTraceWireError),
    })
}

fn get_metadata_time(cursor: &mut Cursor<'_>) -> Result<i128, EffectTraceWireError> {
    Ok(i128::from_be_bytes(
        cursor
            .take(16)?
            .try_into()
            .map_err(|_| EffectTraceWireError)?,
    ))
}

fn get_reply(cursor: &mut Cursor<'_>) -> Result<CanonicalReplyV1, EffectTraceWireError> {
    Ok(match cursor.u8()? {
        0 => CanonicalReplyV1::Unit,
        1 => CanonicalReplyV1::Bool(get_bool(cursor)?),
        2 => CanonicalReplyV1::Bytes(cursor.bytes()?),
        3 => CanonicalReplyV1::ReadChunk(cursor.bytes()?),
        4 => CanonicalReplyV1::ReadEof,
        5 => CanonicalReplyV1::Instant(cursor.bytes()?),
        12 => CanonicalReplyV1::MonotonicInstant(cursor.bytes()?),
        16 => CanonicalReplyV1::SocketAddress(get_socket_address(cursor)?),
        15 => CanonicalReplyV1::ChildExit(match cursor.u8()? {
            0 => crate::ChildExitV1::Exited(cursor.u8()?),
            1 => crate::ChildExitV1::Signaled(cursor.u8()?),
            _ => return Err(EffectTraceWireError),
        }),
        6 => {
            let size = cursor.u64()?;
            let kind = get_node_kind(cursor)?;
            let mode = get_option(cursor, Cursor::u64)?;
            if mode.is_some_and(|mode| mode > 0o7777) {
                return Err(EffectTraceWireError);
            }
            CanonicalReplyV1::FileMetadata(FileMetadataV1 {
                size,
                kind,
                mode,
                links: get_option(cursor, Cursor::u64)?,
                device_major: cursor.u64()?,
                device_minor: cursor.u64()?,
                inode: get_option(cursor, Cursor::u64)?,
                modified: get_option(cursor, get_metadata_time)?,
                changed: get_option(cursor, get_metadata_time)?,
                accessed: get_option(cursor, get_metadata_time)?,
                born: get_option(cursor, get_metadata_time)?,
                owner: get_option(cursor, Cursor::u64)?,
                group: get_option(cursor, Cursor::u64)?,
                blocks: get_option(cursor, Cursor::u64)?,
                block_size: cursor.u64()?,
                special_major: get_option(cursor, Cursor::u64)?,
                special_minor: get_option(cursor, Cursor::u64)?,
            })
        }
        17 => CanonicalReplyV1::DirectoryEnd,
        7 => {
            let count = usize::try_from(cursor.u64()?).map_err(|_| EffectTraceWireError)?;
            if count == 0 || count > cursor.remaining() / 9 {
                return Err(EffectTraceWireError);
            }
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                entries.push(DirEntryV1 {
                    name: cursor.bytes()?,
                    kind: get_node_kind(cursor)?,
                });
            }
            CanonicalReplyV1::DirectoryEntries(entries)
        }
        8 => CanonicalReplyV1::ResourceAcquired {
            schema_version: cursor.u16()?,
            resource_kind: get_resource_kind(cursor)?,
            identity: ResourceTraceIdentityV1(cursor.u64()?),
        },
        9 => CanonicalReplyV1::ResourceSettlement(get_settlement(cursor)?),
        10 => {
            let progress = match cursor.u8()? {
                0 => {
                    let start = cursor.u64()?;
                    let length = cursor.u64()?;
                    let transferred = cursor.u64()?;
                    let effective_request = cursor.u64()?;
                    if length != transferred {
                        return Err(EffectTraceWireError);
                    }
                    let transferred = crate::TransferCountV1::new(transferred, effective_request)
                        .ok_or(EffectTraceWireError)?;
                    crate::ReadProgressV1::ReadSome {
                        span: crate::BufferSpanV1 { start, length },
                        transferred,
                    }
                }
                1 => crate::ReadProgressV1::ReadEof,
                _ => return Err(EffectTraceWireError),
            };
            CanonicalReplyV1::ReadProgress(progress)
        }
        11 => {
            let count = cursor.u64()?;
            let effective_request = cursor.u64()?;
            let transferred = crate::TransferCountV1::new(count, effective_request)
                .ok_or(EffectTraceWireError)?;
            CanonicalReplyV1::WriteProgress(crate::WriteProgressV1::Wrote(transferred))
        }
        18 => {
            let get_sender = |cursor: &mut Cursor<'_>| get_option(cursor, get_socket_address);
            let receipt = match cursor.u8()? {
                0 => crate::DatagramReceiptV1::Empty { sender: get_sender(cursor)? },
                1 => {
                    let start = cursor.u64()?;
                    let length = cursor.u64()?;
                    let transferred = cursor.u64()?;
                    let effective_request = cursor.u64()?;
                    if length != transferred {
                        return Err(EffectTraceWireError);
                    }
                    let transferred = crate::TransferCountV1::new(transferred, effective_request)
                        .ok_or(EffectTraceWireError)?;
                    crate::DatagramReceiptV1::Received {
                        span: crate::BufferSpanV1 { start, length },
                        transferred,
                        truncated: get_bool(cursor)?,
                        sender: get_sender(cursor)?,
                    }
                }
                _ => return Err(EffectTraceWireError),
            };
            CanonicalReplyV1::DatagramReceipt(receipt)
        }
        19 => {
            // Seven bytes is the shortest IP address encoding.
            let count = usize::try_from(cursor.u64()?).map_err(|_| EffectTraceWireError)?;
            if count == 0 || count > cursor.remaining() / 7 {
                return Err(EffectTraceWireError);
            }
            let mut addresses = Vec::with_capacity(count);
            for _ in 0..count {
                let address = get_socket_address(cursor)?;
                if matches!(address, crate::SocketAddressV1::Unix { .. }) {
                    return Err(EffectTraceWireError);
                }
                addresses.push(address);
            }
            CanonicalReplyV1::SocketAddresses(addresses)
        }
        21 => CanonicalReplyV1::WouldBlock,
        22 => CanonicalReplyV1::EventCount(cursor.u64()?),
        23 => CanonicalReplyV1::SignalReceived(*crate::SignalV1::ALL.get(usize::from(cursor.u8()?)).ok_or(EffectTraceWireError)?),
        24 => CanonicalReplyV1::SystemNames(crate::SystemNamesV1 {
            system: cursor.bytes()?,
            node: cursor.bytes()?,
            release: cursor.bytes()?,
            version: cursor.bytes()?,
            machine: cursor.bytes()?,
        }),
        25 => CanonicalReplyV1::SystemProcessors(crate::SystemProcessorsV1 {
            usable: cursor.u64()?,
            installed: cursor.u64()?,
        }),
        26 => {
            let number = get_account_number;
            let (real_user, effective_user) = (number(cursor)?, number(cursor)?);
            let (real_group, effective_group) = (number(cursor)?, number(cursor)?);
            let groups = get_group_numbers(cursor)?;
            CanonicalReplyV1::ProcessIdentity(crate::ProcessIdentityV1 {
                real_user,
                effective_user,
                real_group,
                effective_group,
                groups,
            })
        }
        27 => CanonicalReplyV1::UserAccount(get_option(cursor, |cursor| {
            Ok(crate::UserAccountV1 {
                name: cursor.bytes()?,
                user: get_account_number(cursor)?,
                group: get_account_number(cursor)?,
            })
        })?),
        28 => CanonicalReplyV1::GroupAccount(get_option(cursor, |cursor| {
            Ok(crate::GroupAccountV1 {
                name: cursor.bytes()?,
                group: get_account_number(cursor)?,
            })
        })?),
        29 => CanonicalReplyV1::UserGroups(get_option(cursor, get_group_numbers)?),
        30 => CanonicalReplyV1::Niceness(
            crate::NicenessV1::new(cursor.u64()? as i64).ok_or(EffectTraceWireError)?,
        ),
        20 => CanonicalReplyV1::Readiness(match cursor.u8()? {
            0 => crate::ReadinessOutcomeV1::Expired,
            1 => {
                let count = usize::try_from(cursor.u64()?).map_err(|_| EffectTraceWireError)?;
                if count == 0 || count > usize::from(u16::MAX) + 1 || count > cursor.remaining() / 3 {
                    return Err(EffectTraceWireError);
                }
                let head = get_readiness_event(cursor)?;
                let mut last = head.tag();
                let mut tail = Vec::with_capacity(count - 1);
                for _ in 1..count {
                    let event = get_readiness_event(cursor)?;
                    if last >= event.tag() { return Err(EffectTraceWireError); }
                    last = event.tag();
                    tail.push(event);
                }
                crate::ReadinessOutcomeV1::Ready(head, tail)
            }
            _ => return Err(EffectTraceWireError),
        }),
        _ => return Err(EffectTraceWireError),
    })
}

fn get_readiness_interest(cursor: &mut Cursor<'_>) -> Result<crate::ReadinessInterestV1, EffectTraceWireError> {
    crate::ReadinessInterestV1::from_code(cursor.u8()?).ok_or(EffectTraceWireError)
}

fn get_readiness_event(cursor: &mut Cursor<'_>) -> Result<crate::ReadinessEventV1, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(crate::ReadinessEventV1::MemberReady(cursor.u16()?, get_readiness_interest(cursor)?)),
        1 => Ok(crate::ReadinessEventV1::MemberReleased(cursor.u16()?)),
        _ => Err(EffectTraceWireError),
    }
}

fn get_resource_kind(cursor: &mut Cursor<'_>) -> Result<ResourceKindV1, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(ResourceKindV1::FsHandle),
        1 => Ok(ResourceKindV1::Buffer),
        2 => Ok(ResourceKindV1::Mapping),
        3 => Ok(ResourceKindV1::SpawnPlan),
        4 => Ok(ResourceKindV1::ChildProcess),
        5 => Ok(ResourceKindV1::PipeRead),
        6 => Ok(ResourceKindV1::PipeWrite),
        7 => Ok(ResourceKindV1::SocketListener),
        8 => Ok(ResourceKindV1::SocketStream),
        9 => Ok(ResourceKindV1::SocketDatagram),
        10 => Ok(ResourceKindV1::ReadinessSet),
        11 => Ok(ResourceKindV1::EventCounter),
        12 => Ok(ResourceKindV1::MonotonicTimer),
        13 => Ok(ResourceKindV1::SignalClaim),
        _ => Err(EffectTraceWireError),
    }
}

fn get_settlement(
    cursor: &mut Cursor<'_>,
) -> Result<ResourceSettlementObservationV1, EffectTraceWireError> {
    let schema_version = cursor.u16()?;
    let resource_kind = get_resource_kind(cursor)?;
    let identity = ResourceTraceIdentityV1(cursor.u64()?);
    let outcome = match cursor.u8()? {
        0 => ResourceSettlementOutcomeV1::Released,
        1 => ResourceSettlementOutcomeV1::ReleaseFailed(get_io_error(cursor)?),
        _ => return Err(EffectTraceWireError),
    };
    Ok(ResourceSettlementObservationV1 {
        schema_version,
        resource_kind,
        identity,
        outcome,
    })
}
fn get_io_error(cursor: &mut Cursor<'_>) -> Result<IoErrorIdentityV1, EffectTraceWireError> {
    Ok(match cursor.u8()? {
        0 => IoErrorIdentityV1::NotFound,
        1 => IoErrorIdentityV1::PermissionDenied,
        2 => IoErrorIdentityV1::BrokenPipe,
        3 => IoErrorIdentityV1::Interrupted,
        4 => IoErrorIdentityV1::AlreadyExists,
        5 => IoErrorIdentityV1::InvalidInput,
        6 => IoErrorIdentityV1::IsDirectory,
        7 => IoErrorIdentityV1::NotDirectory,
        8 => IoErrorIdentityV1::NotEmpty,
        9 => IoErrorIdentityV1::Unsupported,
        10 => IoErrorIdentityV1::Other(cursor.i32()?),
        11 => IoErrorIdentityV1::Revoked,
        12 => IoErrorIdentityV1::CapabilityDenied,
        _ => return Err(EffectTraceWireError),
    })
}
fn get_fs_operation(
    cursor: &mut Cursor<'_>,
) -> Result<FsCapabilityOperationV1, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(FsCapabilityOperationV1::Read),
        1 => Ok(FsCapabilityOperationV1::Write),
        2 => Ok(FsCapabilityOperationV1::Append),
        3 => Ok(FsCapabilityOperationV1::Metadata),
        4 => Ok(FsCapabilityOperationV1::Enumerate),
        5 => Ok(FsCapabilityOperationV1::CreateDirectory),
        6 => Ok(FsCapabilityOperationV1::RemoveFile),
        7 => Ok(FsCapabilityOperationV1::RemoveDirectory),
        8 => Ok(FsCapabilityOperationV1::RenameSource),
        9 => Ok(FsCapabilityOperationV1::RenameDestination),
        10 => Ok(FsCapabilityOperationV1::ChangeMode),
        12 => Ok(FsCapabilityOperationV1::SetLength),
        13 => Ok(FsCapabilityOperationV1::Sync),
        17 => Ok(FsCapabilityOperationV1::Spawn),
        18 => Ok(FsCapabilityOperationV1::WriteExisting),
        19 => Ok(FsCapabilityOperationV1::ReadLink),
        20 => Ok(FsCapabilityOperationV1::CreateSymbolicLink),
        21 => Ok(FsCapabilityOperationV1::CreateHardLink),
        22 => Ok(FsCapabilityOperationV1::SetTimes),
        23 => Ok(FsCapabilityOperationV1::ChangeOwner),
        _ => Err(EffectTraceWireError),
    }
}
fn get_denial(cursor: &mut Cursor<'_>) -> Result<CapabilityDeniedV1, EffectTraceWireError> {
    Ok(match cursor.u8()? {
        0 => CapabilityDeniedV1::RightNotHeld {
            operation: get_fs_operation(cursor)?,
            held_rights: cursor.u16()?,
        },
        1 => CapabilityDeniedV1::AuthorityInsufficient,
        2 => CapabilityDeniedV1::ScopeEscape,
        3 => CapabilityDeniedV1::SymlinkDenied,
        4 => CapabilityDeniedV1::MalformedCapability,
        _ => return Err(EffectTraceWireError),
    })
}
fn get_cause(cursor: &mut Cursor<'_>) -> Result<FileErrorCauseV1, EffectTraceWireError> {
    match cursor.u8()? {
        0 => Ok(FileErrorCauseV1::Io(get_io_error(cursor)?)),
        1 => Ok(FileErrorCauseV1::Capability(get_denial(cursor)?)),
        _ => Err(EffectTraceWireError),
    }
}
fn get_error(cursor: &mut Cursor<'_>) -> Result<SemanticErrorV1, EffectTraceWireError> {
    Ok(match cursor.u8()? {
        0 => SemanticErrorV1::Io(get_io_error(cursor)?),
        1 => SemanticErrorV1::File(FileErrorIdentityV1 {
            operation: HostOpV1::try_from(cursor.u16()?).map_err(|_| EffectTraceWireError)?,
            relative_path: cursor.bytes()?,
            cause: get_cause(cursor)?,
        }),
        2 => SemanticErrorV1::Capability(get_denial(cursor)?),
        3 => SemanticErrorV1::Resource(match cursor.u8()? {
            0 => ResourceErrorV1::Closed,
            1 => ResourceErrorV1::MalformedResource,
            2 => ResourceErrorV1::RightNotHeld {
                required: cursor.u16()?,
                held: cursor.u16()?,
            },
            3 => ResourceErrorV1::ReleaseFailed {
                schema_version: cursor.u16()?,
                resource_kind: get_resource_kind(cursor)?,
                identity: ResourceTraceIdentityV1(cursor.u64()?),
                io: get_io_error(cursor)?,
            },
            4 => ResourceErrorV1::ResourceKindMismatch {
                expected: get_resource_kind(cursor)?,
                actual: get_resource_kind(cursor)?,
            },
            5 => ResourceErrorV1::BufferLimit,
            6 => ResourceErrorV1::InvalidOffset,
            7 => ResourceErrorV1::InvalidBounds,
            8 => ResourceErrorV1::NoProgress,
            9 => ResourceErrorV1::AllocationFailed,
            10 => ResourceErrorV1::MappingLimit,
            _ => return Err(EffectTraceWireError),
        }),
        _ => return Err(EffectTraceWireError),
    })
}

pub fn decode_linked_effect_trace(bytes: &[u8]) -> Result<LinkedEffectTrace, EffectTraceWireError> {
    let mut cursor = Cursor { bytes, position: 0 };
    if cursor.take(MAGIC.len())? != MAGIC {
        return Err(EffectTraceWireError);
    }
    let plan_hash = cursor.u64()?;
    let target_abi_hash = cursor.take(32)?.try_into().unwrap();
    let host_effect_abi_hash = cursor.take(32)?.try_into().unwrap();
    let terminal_value = cursor.i64()?;
    let terminal_error = match cursor.u8()? {
        0 => None,
        1 => Some(crate::TerminalErrorV1::RootExecutionDenied),
        4 => {
            if terminal_value != crate::SELECTED_CALL_INTEGRITY_STATUS_V1 {
                return Err(EffectTraceWireError);
            }
            Some(crate::TerminalErrorV1::SelectedCallIntegrity(
                match cursor.u8()? {
                    0 => crate::SelectedCallIntegrityFaultV1::WrongActivation,
                    1 => crate::SelectedCallIntegrityFaultV1::InvalidSlot,
                    2 => crate::SelectedCallIntegrityFaultV1::StaleGeneration,
                    3 => crate::SelectedCallIntegrityFaultV1::Spent,
                    4 => crate::SelectedCallIntegrityFaultV1::WrongTarget,
                    _ => return Err(EffectTraceWireError),
                },
            ))
        }
        3 => {
            let scope = match cursor.u8()? {
                0 => crate::CapacityScopeV1::Runtime,
                1 => crate::CapacityScopeV1::Invocation,
                2 => crate::CapacityScopeV1::Persistent,
                _ => return Err(EffectTraceWireError),
            };
            let resource = match cursor.u8()? {
                0 => crate::CapacityResourceV1::InvocationEpochs,
                1 => crate::CapacityResourceV1::EventGenerations,
                2 => crate::CapacityResourceV1::LivePendingSlots,
                3 => crate::CapacityResourceV1::Nodes,
                4 => crate::CapacityResourceV1::Words,
                5 => crate::CapacityResourceV1::DataBytes,
                6 => crate::CapacityResourceV1::NativeIntLimbs,
                7 => crate::CapacityResourceV1::ControlStackWords,
                _ => return Err(EffectTraceWireError),
            };
            if !capacity_scope_resource_is_valid(scope, resource) {
                return Err(EffectTraceWireError);
            }
            let limit = u128::from_le_bytes(cursor.take(16)?.try_into().unwrap());
            let requested = u128::from_le_bytes(cursor.take(16)?.try_into().unwrap());
            if terminal_value != crate::CAPACITY_EXHAUSTED_STATUS_V1 || requested <= limit {
                return Err(EffectTraceWireError);
            }
            Some(crate::TerminalErrorV1::CapacityExhausted(
                crate::CapacityExhaustedV1 {
                    scope,
                    resource,
                    limit,
                    requested,
                },
            ))
        }
        2 => Some(crate::TerminalErrorV1::HomeRootResolutionFailed(
            match cursor.u8()? {
                0 => crate::HomeRootResolutionFailureV1::NoAccountRecord,
                1 => crate::HomeRootResolutionFailureV1::AccountRecordTooLarge,
                2 => crate::HomeRootResolutionFailureV1::AccountLookup(get_io_error(&mut cursor)?),
                3 => crate::HomeRootResolutionFailureV1::InvalidAccountRecord,
                4 => crate::HomeRootResolutionFailureV1::RootOpen(get_io_error(&mut cursor)?),
                5 => crate::HomeRootResolutionFailureV1::ScopeEscape,
                6 => crate::HomeRootResolutionFailureV1::SymlinkDenied,
                _ => return Err(EffectTraceWireError),
            },
        )),
        _ => return Err(EffectTraceWireError),
    };
    let terminal_exit = get_terminal_exit(&mut cursor)?;
    let count = usize::try_from(cursor.u64()?).map_err(|_| EffectTraceWireError)?;
    // Minimum event: sequence + operation + capability tag + binding count +
    // request tag + outcome tag + reply/error tag.
    if count > cursor.remaining() / 22 {
        return Err(EffectTraceWireError);
    }
    let mut effect_trace = Vec::with_capacity(count);
    for _ in 0..count {
        let sequence = cursor.u64()?;
        let operation = HostOpV1::try_from(cursor.u16()?).map_err(|_| EffectTraceWireError)?;
        let capability = match cursor.u8()? {
            0 => None,
            1 => Some(CapabilityTraceIdentity(cursor.string()?)),
            _ => return Err(EffectTraceWireError),
        };
        let binding_count = usize::try_from(cursor.u64()?).map_err(|_| EffectTraceWireError)?;
        if binding_count > cursor.remaining() / 9 {
            return Err(EffectTraceWireError);
        }
        let mut resource_bindings = Vec::with_capacity(binding_count);
        for _ in 0..binding_count {
            resource_bindings.push((
                get_role(&mut cursor)?,
                ResourceTraceIdentityV1(cursor.u64()?),
            ));
        }
        let request = get_request(&mut cursor)?;
        let outcome = match cursor.u8()? {
            0 => CanonicalOutcomeV1::Success(get_reply(&mut cursor)?),
            1 => CanonicalOutcomeV1::Error(get_error(&mut cursor)?),
            _ => return Err(EffectTraceWireError),
        };
        validate_nonblocking_shape(operation, &request, &outcome)?;
        validate_transfer_request_bound(&request, &outcome)?;
        effect_trace.push(EffectEvent {
            sequence,
            operation,
            capability,
            resource_bindings,
            request,
            outcome,
        });
    }
    let region_end = match cursor.u8()? {
        0 => None,
        1 => {
            let mut counts = || -> Result<RegionCountsV1, EffectTraceWireError> {
                Ok(RegionCountsV1 {
                    nodes: cursor.u64()?,
                    words: cursor.u64()?,
                    data_bytes: cursor.u64()?,
                    native_int_limbs: cursor.u64()?,
                })
            };
            let mut region = || -> Result<RegionEndV1, EffectTraceWireError> {
                Ok(RegionEndV1 { live: counts()?, released: counts()? })
            };
            let invocation = region()?;
            let persistent = region()?;
            Some(ActivationRegionEndV1 { invocation, persistent })
        }
        _ => return Err(EffectTraceWireError),
    };
    if cursor.position != bytes.len()
        || terminal_exit != crate::terminal_exit_class(terminal_value, terminal_error.as_ref())
    {
        return Err(EffectTraceWireError);
    }
    Ok(LinkedEffectTrace {
        plan_hash,
        target_abi_hash,
        host_effect_abi_hash,
        terminal_value,
        terminal_error,
        effect_trace,
        terminal_exit,
        region_end,
    })
}

fn validate_nonblocking_shape(
    op: HostOpV1,
    request: &CanonicalRequestV1,
    outcome: &CanonicalOutcomeV1,
) -> Result<(), EffectTraceWireError> {
    use CanonicalReplyV1 as Reply;
    use CanonicalRequestV1 as Request;
    let request_op = match request {
        Request::EventCounterAdd { .. } => Some(HostOpV1::EventCounterAdd),
        Request::EventCounterTake => Some(HostOpV1::EventCounterTake),
        Request::MonotonicTimerTake => Some(HostOpV1::MonotonicTimerTake),
        Request::SignalClaimTake => Some(HostOpV1::SignalClaimTake),
        Request::BufferThaw { .. } => Some(HostOpV1::BufferThaw),
        Request::NetAcceptNonblocking => Some(HostOpV1::NetAcceptNonblocking),
        Request::NetReceiveNonblocking { .. } => Some(HostOpV1::NetReceiveNonblocking),
        Request::NetSendNonblocking { .. } => Some(HostOpV1::NetSendNonblocking),
        Request::NetDatagramSendToNonblocking { .. } => Some(HostOpV1::NetDatagramSendToNonblocking),
        Request::NetDatagramReceiveFromNonblocking { .. } => Some(HostOpV1::NetDatagramReceiveFromNonblocking),
        _ => None,
    };
    let nonblocking = matches!(op,
        HostOpV1::NetAcceptNonblocking
        | HostOpV1::NetReceiveNonblocking
        | HostOpV1::NetSendNonblocking
        | HostOpV1::NetDatagramSendToNonblocking
        | HostOpV1::NetDatagramReceiveFromNonblocking
        | HostOpV1::EventCounterAdd
        | HostOpV1::EventCounterTake
        | HostOpV1::MonotonicTimerTake
        | HostOpV1::SignalClaimTake
    );
    if (nonblocking || request_op.is_some()) && request_op != Some(op) {
        return Err(EffectTraceWireError);
    }
    let CanonicalOutcomeV1::Success(reply) = outcome else { return Ok(()); };
    let valid = match (op, reply) {
        (_, Reply::WouldBlock) => nonblocking,
        (_, Reply::EventCount(_)) => matches!(op, HostOpV1::EventCounterTake | HostOpV1::MonotonicTimerTake),
        (_, Reply::SignalReceived(_)) => matches!(op, HostOpV1::SignalClaimTake),
        (HostOpV1::EventCounterAdd, Reply::Unit) => true,
        (HostOpV1::NetAcceptNonblocking, Reply::ResourceAcquired {
            resource_kind: ResourceKindV1::SocketStream, ..
        })
        | (HostOpV1::NetReceiveNonblocking, Reply::ReadProgress(_))
        | (HostOpV1::NetSendNonblocking, Reply::WriteProgress(_))
        | (HostOpV1::NetDatagramSendToNonblocking, Reply::Unit)
        | (HostOpV1::NetDatagramReceiveFromNonblocking, Reply::DatagramReceipt(_)) => true,
        _ => !nonblocking,
    };
    if valid { Ok(()) } else { Err(EffectTraceWireError) }
}

#[cfg(test)]
mod tests {
    use super::*;

/// MEASURED: absent time consumes only its tag; Some(0) adds 16 payload
    /// bytes and malformed tags do not decode. CLAIMED: wire absence has no
    /// numeric representation. THE GAP: both execution lanes must honor it.
    #[test]
    fn abi_s4_metadata_wire_distinguishes_absence_and_zero() {
        let mut row = FileMetadataV1::without_optional_fields(5, FsNodeKindV1::File, 71, 72);
        row.mode = Some(0o755);
        row.modified = Some(-1);
        let reply = CanonicalReplyV1::FileMetadata(row.clone());
        let mut absent = Vec::new();
        put_reply(&mut absent, &reply).unwrap();
        let mut cursor = Cursor {
            bytes: &absent,
            position: 0,
        };
        assert_eq!(get_reply(&mut cursor).unwrap(), reply);
        assert_eq!(cursor.remaining(), 0);
        // After the birth time: three absent options, the I/O size, and two
        // absent options.
        let born = absent.len() - (3 + 8 + 2) - 1;
        assert_eq!(absent[born], 0);

        row.born = Some(0);
        let mut zero = Vec::new();
        let reply = CanonicalReplyV1::FileMetadata(row);
        put_reply(&mut zero, &reply).unwrap();
        let mut cursor = Cursor {
            bytes: &zero,
            position: 0,
        };
        assert_eq!(get_reply(&mut cursor).unwrap(), reply);
        assert_eq!(cursor.remaining(), 0);
        assert_eq!(&zero[..born], &absent[..born]);
        assert_eq!(
            &zero[born..][..17],
            &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(&zero[born + 17..], &absent[born + 1..]);

        let mut malformed = absent.clone();
        malformed[born] = 2;
        assert_eq!(
            get_reply(&mut Cursor {
                bytes: &malformed,
                position: 0
            }),
            Err(EffectTraceWireError)
        );
        malformed = absent.clone();
        malformed[9] = 0xff; // unknown FileKind
        assert_eq!(
            get_reply(&mut Cursor {
                bytes: &malformed,
                position: 0
            }),
            Err(EffectTraceWireError)
        );
        malformed = absent;
        malformed[11..19].copy_from_slice(&0o10000_u64.to_le_bytes());
        assert_eq!(
            get_reply(&mut Cursor {
                bytes: &malformed,
                position: 0
            }),
            Err(EffectTraceWireError)
        );
    }

    /// Promise: normative compatibility vector for the reserved typed terminal
    /// tag and durable invariant for unknown/malformed refusal. The positive
    /// image exercises the same decoder as the negative one-byte mutations.
    #[test]
    fn capacity_terminal_round_trips_and_rejects_forged_wire_tags() {
        let failure = crate::CapacityExhaustedV1 {
            scope: crate::CapacityScopeV1::Runtime,
            resource: crate::CapacityResourceV1::InvocationEpochs,
            limit: 0,
            requested: 1,
        };
        let trace = LinkedEffectTrace {
            plan_hash: 11,
            target_abi_hash: crate::TARGET_ABI_MANIFEST_HASH,
            host_effect_abi_hash: crate::HOST_EFFECT_ABI_V1_HASH,
            terminal_value: crate::CAPACITY_EXHAUSTED_STATUS_V1,
            terminal_error: Some(crate::TerminalErrorV1::CapacityExhausted(failure)),
            effect_trace: Vec::new(),
            terminal_exit: crate::TerminalExitClass::ControlledTrap,
            region_end: None,
        };
        let encoded = encode_linked_effect_trace(&trace).expect("typed capacity encodes");
        assert_eq!(decode_linked_effect_trace(&encoded).unwrap(), trace);
        let tag_at = MAGIC.len() + 8 + 32 + 32 + 8;
        for (offset, replacement) in [(tag_at, 0xff), (tag_at + 1, 1), (tag_at + 2, 1), (tag_at + 2, 8)] {
            let mut malformed = encoded.clone();
            malformed[offset] = replacement;
            assert_eq!(
                decode_linked_effect_trace(&malformed),
                Err(EffectTraceWireError)
            );
        }
        let mut truncated = encoded.clone();
        truncated.truncate(tag_at + 3 + 16);
        assert_eq!(
            decode_linked_effect_trace(&truncated),
            Err(EffectTraceWireError)
        );
        let mut wrong_status = encoded.clone();
        let status_at = MAGIC.len() + 8 + 32 + 32;
        wrong_status[status_at..status_at + 8].copy_from_slice(&(-8i64).to_le_bytes());
        assert_eq!(
            decode_linked_effect_trace(&wrong_status),
            Err(EffectTraceWireError)
        );
        let mut control_stack = trace.clone();
        control_stack.terminal_error = Some(crate::TerminalErrorV1::CapacityExhausted(
            crate::CapacityExhaustedV1 {
                scope: crate::CapacityScopeV1::Invocation,
                resource: crate::CapacityResourceV1::ControlStackWords,
                ..failure
            },
        ));
        let mut stack_wire = encode_linked_effect_trace(&control_stack).unwrap();
        assert_eq!(stack_wire[tag_at + 2], 7);
        assert_eq!(decode_linked_effect_trace(&stack_wire).unwrap(), control_stack);
        for wrong_scope in [0, 2] {
            stack_wire[tag_at + 1] = wrong_scope;
            assert_eq!(decode_linked_effect_trace(&stack_wire), Err(EffectTraceWireError));
        }
        let mut inconsistent = trace;
        inconsistent.terminal_value = -8;
        assert_eq!(
            encode_linked_effect_trace(&inconsistent),
            Err(EffectTraceWireError)
        );
        inconsistent.terminal_value = crate::CAPACITY_EXHAUSTED_STATUS_V1;
        inconsistent.terminal_error = Some(crate::TerminalErrorV1::CapacityExhausted(
            crate::CapacityExhaustedV1 {
                requested: 0,
                ..failure
            },
        ));
        assert_eq!(
            encode_linked_effect_trace(&inconsistent),
            Err(EffectTraceWireError)
        );
    }

    /// Normative wire vector for the selected-call integrity terminal; the
    /// discriminator is a full typed round-trip plus negative tag/status/cause.
    #[test]
    fn selected_call_integrity_tag_round_trips_and_fails_closed() {
        let trace = LinkedEffectTrace {
            plan_hash: 12,
            target_abi_hash: crate::TARGET_ABI_MANIFEST_HASH,
            host_effect_abi_hash: crate::HOST_EFFECT_ABI_V1_HASH,
            terminal_value: crate::SELECTED_CALL_INTEGRITY_STATUS_V1,
            terminal_error: Some(crate::TerminalErrorV1::SelectedCallIntegrity(
                crate::SelectedCallIntegrityFaultV1::WrongTarget,
            )),
            effect_trace: Vec::new(),
            terminal_exit: crate::TerminalExitClass::ControlledTrap,
            region_end: None,
        };
        let encoded = encode_linked_effect_trace(&trace).expect("integrity wire");
        assert_eq!(decode_linked_effect_trace(&encoded), Ok(trace.clone()));
        let tag_at = MAGIC.len() + 8 + 32 + 32 + 8;
        let mut malformed = encoded.clone();
        malformed[tag_at] = 5;
        assert_eq!(
            decode_linked_effect_trace(&malformed),
            Err(EffectTraceWireError)
        );
        malformed[tag_at] = 4;
        malformed[tag_at + 1] = 5;
        assert_eq!(
            decode_linked_effect_trace(&malformed),
            Err(EffectTraceWireError)
        );
        let mut wrong_status = encoded;
        let status_at = MAGIC.len() + 8 + 32 + 32;
        wrong_status[status_at..status_at + 8].copy_from_slice(&(-1i64).to_le_bytes());
        assert_eq!(
            decode_linked_effect_trace(&wrong_status),
            Err(EffectTraceWireError)
        );
        let mut inconsistent = trace;
        inconsistent.terminal_value = -1;
        assert_eq!(
            encode_linked_effect_trace(&inconsistent),
            Err(EffectTraceWireError)
        );
    }

    /// ABI-S3 AC-3b. No cancellation surface exists on the sleep operation --
    /// no field, token, or status, INCLUDING an unused or reserved one (D2;
    /// PX12 owns cancellation).
    ///
    /// MEASURED: (a) the complete wire image of a ClockSleepUntil request is
    /// exactly one tag byte plus one little-endian u64, with every byte
    /// attributed; (b) the probed C record holds exactly one u64; and (c) the
    /// variant destructures with an exhaustive struct pattern binding exactly
    /// one field.
    /// CLAIMED: the request carries a deadline and nothing else.
    /// THE GAP: (a) alone would miss a field that exists but is not encoded,
    /// and (b) alone would miss one carried outside the C record. (c) closes
    /// the reserved/unused case, because a struct pattern with no `..` fails
    /// to COMPILE if any field is added. The three together leave no shape for
    /// a cancellation surface to occupy.
    ///
    /// ⚠ This is a NEGATIVE claim, so every part carries a positive control:
    /// the probe is shown to find the field that IS present, otherwise "found
    /// no cancellation surface" would be indistinguishable from a probe that
    /// inspects nothing.
    #[test]
    fn ac3b_the_sleep_request_carries_a_deadline_and_no_cancellation_surface() {
        const DEADLINE: u64 = 0x0102_0304_0506_0708;

        let encode = |deadline: u64| {
            let mut out = Vec::new();
            put_request(&mut out, &CanonicalRequestV1::ClockSleepUntil { deadline })
                .expect("the sleep request encodes");
            out
        };

        // POSITIVE CONTROL 1 -- the probe finds the field that IS present: the
        // deadline appears in the image, and changing it changes the image.
        let image = encode(DEADLINE);
        assert_eq!(image[0], 23, "sleep carries its wire tag");
        assert_eq!(
            &image[1..9],
            &DEADLINE.to_le_bytes(),
            "the deadline is present in the wire image"
        );
        assert_ne!(image, encode(0), "the image tracks the deadline");

        // Every byte is now attributed to the tag or the deadline, so an
        // encoded cancellation token or status has nowhere to sit.
        assert_eq!(
            image.len(),
            1 + 8,
            "the sleep request is exactly a tag and a deadline; any additional \
             encoded cancellation field would lengthen this image"
        );

        // POSITIVE CONTROL 2 -- the layout probe reads real records, shown by a
        // record that is genuinely larger.
        let fact = |name: &str| {
            crate::HOST_EFFECT_ABI_V1_FACTS
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
                .unwrap_or_else(|| panic!("probed layout fact {name}"))
        };
        assert_eq!(fact("OFFSET_ClockDeadlineRequestV1_deadline"), 0);
        assert!(
            fact("SIZE_HostReplyV1") > fact("SIZE_ClockDeadlineRequestV1"),
            "the layout probe distinguishes record sizes"
        );
        assert_eq!(
            fact("SIZE_ClockDeadlineRequestV1"),
            8,
            "the deadline record is exactly one u64; a cancellation token or \
             status field would enlarge it"
        );

        // POSITIVE CONTROL 3 + the reserved-field closure. This pattern has no
        // `..`, so it binds the fields that exist -- proving it inspects the
        // variant -- and adding ANY field, including an unused or reserved
        // one, makes this fail to compile.
        let CanonicalRequestV1::ClockSleepUntil { deadline } = encode_roundtrip(&image) else {
            panic!("the sleep request decodes to its own variant");
        };
        assert_eq!(deadline, DEADLINE);
    }

    fn encode_roundtrip(bytes: &[u8]) -> CanonicalRequestV1 {
        let mut cursor = Cursor { bytes, position: 0 };
        get_request(&mut cursor).expect("decodes")
    }

    /// ABI-S3 AC-1. Encode -> decode returns the identical canonical request
    /// for every operation added by this WP.
    ///
    /// The existing arity assert is explicitly NOT this test: a catalog closed
    /// at 25 says nothing about whether a request survives a round trip. The
    /// deadline and count are given distinct non-zero values so a codec that
    /// dropped a payload, or crossed the two u64 fields, cannot pass.
    #[test]
    fn ac1_every_new_request_survives_an_encode_decode_round_trip() {
        let requests = [
            CanonicalRequestV1::ClockMonotonicNow,
            CanonicalRequestV1::ClockSleepUntil {
                deadline: 0x0123_4567_89ab_cdef,
            },
            CanonicalRequestV1::EntropyRandomBytes { count: 977 },
        ];

        for request in &requests {
            let mut encoded = Vec::new();
            put_request(&mut encoded, request).expect("new requests encode");
            let mut cursor = Cursor {
                bytes: &encoded,
                position: 0,
            };
            let decoded = get_request(&mut cursor).expect("new requests decode");
            assert_eq!(&decoded, request);
        }

        // Non-vacuity: the three encodings are mutually distinct, so the
        // round trip above is not passing because every request encodes to
        // the same bytes.
        let encodings = requests
            .iter()
            .map(|request| {
                let mut out = Vec::new();
                put_request(&mut out, request).expect("encodes");
                out
            })
            .collect::<Vec<_>>();
        for (index, left) in encodings.iter().enumerate() {
            for right in &encodings[index + 1..] {
                assert_ne!(left, right);
            }
        }

        // And the wall clock, whose request carries no payload, does not
        // collide with the new monotonic read -- D1 on the wire.
        let mut wall = Vec::new();
        put_request(&mut wall, &CanonicalRequestV1::ClockWallNow).expect("encodes");
        assert_ne!(wall, encodings[0]);
    }

    /// Promise class: normative compatibility vector (AC-0 retirement).
    /// MEASURED: trace request tag 10 emits and consumes the path bytes and one
    /// octet for the flag, and refuses a third value and a missing flag.
    /// CLAIMED: a private creation differs from a plain one in every trace.
    /// THE GAP: this isolates the request codec, not raw ABI dispatch.
    #[test]
    fn fs_create_directory_tag_ten_has_a_path_and_a_flag() {
        let encoding = |flag: u8| [10, 3, 0, 0, 0, 0, 0, 0, 0, b'a', b'/', b'b', flag];
        for private in [false, true] {
            let expected = encoding(u8::from(private));
            let request = CanonicalRequestV1::FsCreateDirectory {
                path: b"a/b".to_vec(),
                private,
            };
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            assert_eq!(encoded, expected);

            let mut cursor = Cursor { bytes: &expected, position: 0 };
            assert_eq!(get_request(&mut cursor).unwrap(), request);
            assert_eq!(cursor.position, expected.len());
        }
        for refused in [&encoding(2)[..], &encoding(0)[..12]] {
            let mut cursor = Cursor { bytes: refused, position: 0 };
            assert!(get_request(&mut cursor).is_err(), "{refused:?}");
        }
    }

    /// MEASURED: request tag 6 encodes the four create policies as 0 to 3, and
    /// refuses 4. CLAIMED: the codec neither moves nor merges a policy. THE GAP:
    /// `FsOpen` has its own table, which its own row covers.
    #[test]
    fn fs_write_file_has_a_tag_for_each_create_policy() {
        for (create_policy, tag) in [
            (CreatePolicyV1::CreateNew, 0),
            (CreatePolicyV1::CreateOrTruncate, 1),
            (CreatePolicyV1::CreateOrKeep, 2),
            (CreatePolicyV1::CreateNewPrivate, 3),
        ] {
            let request = CanonicalRequestV1::FsWriteFile {
                path: b"f".to_vec(),
                create_policy,
                bytes: b"x".to_vec(),
            };
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            assert_eq!(encoded[10], tag, "{create_policy:?}");
            let mut cursor = Cursor { bytes: &encoded, position: 0 };
            assert_eq!(get_request(&mut cursor).unwrap(), request);
            encoded[10] = 4;
            let mut cursor = Cursor { bytes: &encoded, position: 0 };
            assert!(get_request(&mut cursor).is_err());
        }
    }

    /// Promise class: normative compatibility vector. Canonical ProcessSignal
    /// uses append-only tag 42 with a full u64 signal field, including unknown
    /// numbers for terminal dispatch validation rather than wire truncation.
    #[test]
    fn process_signal_request_round_trips_exact_append_only_tag() {
        for signal in [0_u64, 1, 3, 4, 9, 15, u64::MAX] {
            let request = CanonicalRequestV1::ProcessSignal { signal };
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes[0], 42);
            assert_eq!(&bytes[1..], signal.to_le_bytes());
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor).unwrap(), request);
            assert_eq!(cursor.position, bytes.len());
        }
    }

    /// Normative compatibility vector: tag 79, little-endian start and a
    /// length-delimited payload. Unit is the existing success reply.
    #[test]
    fn buffer_thaw_uses_append_only_request_tag_and_preserves_payload() {
        let request = CanonicalRequestV1::BufferThaw {
            start: 258,
            bytes: vec![0, 0xff, b'K'],
        };
        let mut bytes = Vec::new();
        put_request(&mut bytes, &request).unwrap();
        let expected = [79, 2, 1, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, b'K'];
        assert_eq!(bytes, expected);
        let mut cursor = Cursor { bytes: &expected, position: 0 };
        assert_eq!(get_request(&mut cursor).unwrap(), request);
        assert_eq!(cursor.position, expected.len());
        let mut truncated = Cursor { bytes: &expected[..expected.len() - 1], position: 0 };
        assert!(get_request(&mut truncated).is_err());
    }

    /// Promise class: normative compatibility vector. MEASURED: the octets of the
    /// request for each stream, both ways, and that a request without a stream
    /// octet or with another one is refused. CLAIMED: the
    /// trace names the stream that was asked for, with append-only tag 84. THE GAP:
    /// this is the request codec, not the native call.
    #[test]
    fn opening_a_standard_stream_has_tag_eighty_four_and_names_the_stream() {
        for (stream, octet) in [
            (ConsoleStreamV1::Stdin, 0),
            (ConsoleStreamV1::Stdout, 1),
            (ConsoleStreamV1::Stderr, 2),
        ] {
            let request = CanonicalRequestV1::FsOpenStandardStream { stream };
            let expected = [84, octet];
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            assert_eq!(encoded, expected);
            let mut cursor = Cursor { bytes: &expected, position: 0 };
            assert_eq!(get_request(&mut cursor).unwrap(), request);
            assert_eq!(cursor.position, expected.len());
        }
        for refused in [&[84][..], &[84, 3], &[84, u8::MAX]] {
            let mut cursor = Cursor { bytes: refused, position: 0 };
            assert!(get_request(&mut cursor).is_err(), "{refused:?}");
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: each of the
    /// three trace-wire address family bytes equals its separately authored
    /// catalog binding. CLAIMED: trace and native ABI agree on family tags.
    /// THE GAP: this does not test native decoding or address byte lengths;
    /// those have independent native request known-answer tests.
    #[test]
    fn px11_trace_socket_families_equal_catalog_tags() {
        let cases = [
            (
                crate::SocketAddressV1::Inet4 {
                    octets: [127, 0, 0, 1],
                    port: 37,
                },
                "socket_family.inet4",
                0_u64,
            ),
            (
                crate::SocketAddressV1::Inet6 {
                    octets: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
                    port: 37,
                },
                "socket_family.inet6",
                1,
            ),
            (
                crate::SocketAddressV1::Unix {
                    path: b"/tmp/px11-family".to_vec(),
                },
                "socket_family.unix",
                2,
            ),
        ];
        for (address, name, expected) in cases {
            let tag = crate::HOST_EFFECT_ABI_V1_BINDINGS
                .iter()
                .find_map(|(kind, binding, value)| {
                    (*kind == "tag" && *binding == name).then_some(*value)
                })
                .unwrap_or_else(|| panic!("missing catalog tag {name}"));
            assert_eq!(tag, expected, "catalog {name}");
            let mut wire = Vec::new();
            put_socket_address(&mut wire, &address).unwrap();
            assert_eq!(u64::from(wire[0]), tag, "trace family {name}");
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: seven Net
    /// request tags and two address families have independent known-answer
    /// bytes, decode consumes the whole request, and an invalid Unix path
    /// refuses instead of round-tripping. CLAIMED: the trace wire preserves
    /// typed socket requests and rejects invalid decoded addresses. THE GAP:
    /// the dispatcher independently verifies operation/request compatibility.
    #[test]
    fn px11_socket_wire_request_and_reply_tags_are_typed_and_fail_closed() {
        let ipv4 = crate::SocketAddressV1::Inet4 {
            octets: [127, 0, 0, 1],
            port: 0x0123,
        };
        let unix = crate::SocketAddressV1::Unix {
            path: b"/tmp/s".to_vec(),
        };
        let cases = [
            (CanonicalRequestV1::NetListen { address: ipv4.clone() }, 43),
            (CanonicalRequestV1::NetAccept, 44),
            (CanonicalRequestV1::NetConnect { address: unix.clone() }, 45),
            (CanonicalRequestV1::NetReceive { buffer_start: 3, length: 7 }, 46),
            (CanonicalRequestV1::NetSend { buffer_start: 5, length: 9 }, 47),
            (CanonicalRequestV1::NetShutdown { how: 2 }, 48),
            (CanonicalRequestV1::NetLocalAddress, 49),
        ];
        for (request, tag) in cases {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes[0], tag, "{request:?} tag");
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, bytes.len());
        }
        let mut ipv4_wire = Vec::new();
        put_request(&mut ipv4_wire, &CanonicalRequestV1::NetListen { address: ipv4 }).unwrap();
        assert_eq!(ipv4_wire, [43, 0, 127, 0, 0, 1, 0x23, 0x01]);
        let mut unix_wire = Vec::new();
        put_request(&mut unix_wire, &CanonicalRequestV1::NetConnect { address: unix }).unwrap();
        assert_eq!(&unix_wire[..10], &[45, 2, 6, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&unix_wire[10..], b"/tmp/s");
        unix_wire[10] = b'x';
        let mut cursor = Cursor { bytes: &unix_wire, position: 0 };
        assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
        let reply = CanonicalReplyV1::SocketAddress(crate::SocketAddressV1::Inet6 {
            octets: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            port: 0x1234,
        });
        let mut bytes = Vec::new();
        put_reply(&mut bytes, &reply).unwrap();
        assert_eq!(&bytes[..2], &[16, 1]);
        assert_eq!(&bytes[2..18], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(&bytes[18..], &[0x34, 0x12]);
        let mut cursor = Cursor { bytes: &bytes, position: 0 };
        assert_eq!(get_reply(&mut cursor), Ok(reply));
        assert_eq!(cursor.position, bytes.len());
    }

    /// Promise class: normative compatibility vector. MEASURED: the four
    /// datagram requests take tags 52 to 55 in operation order after the
    /// stream tags and the directory batch's 51, and round-trip; the receipt
    /// reply takes tag 18 and round-trips in both arms with and without a
    /// sender; a receipt whose span length differs from its count, or whose
    /// fit byte is not 0 or 1, is rejected. CLAIMED: the datagram trace wire
    /// extends the tag tables without renumbering and fails closed. THE GAP:
    /// opaque resource tokens travel in resource bindings, covered by
    /// dispatch tests.
    #[test]
    fn px11_datagram_wire_tags_extend_without_renumbering_and_fail_closed() {
        let ipv4 = crate::SocketAddressV1::Inet4 { octets: [127, 0, 0, 1], port: 0x0123 };
        let unix = crate::SocketAddressV1::Unix { path: b"/tmp/d".to_vec() };
        for (request, tag) in [
            (CanonicalRequestV1::NetDatagramBind { address: unix.clone() }, 52),
            (CanonicalRequestV1::NetDatagramSendTo { buffer_start: 2, length: 7, peer: ipv4.clone() }, 53),
            (CanonicalRequestV1::NetDatagramReceiveFrom { buffer_start: 1, length: 6 }, 54),
            (CanonicalRequestV1::NetDatagramLocalAddress, 55),
        ] {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes[0], tag, "{request:?} tag");
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, bytes.len());
        }
        let received = |truncated, sender| CanonicalReplyV1::DatagramReceipt(crate::DatagramReceiptV1::Received {
            span: crate::BufferSpanV1 { start: 3, length: 6 },
            transferred: crate::TransferCountV1::new(6, 6).unwrap(),
            truncated,
            sender,
        });
        for reply in [
            CanonicalReplyV1::DatagramReceipt(crate::DatagramReceiptV1::Empty { sender: None }),
            CanonicalReplyV1::DatagramReceipt(crate::DatagramReceiptV1::Empty { sender: Some(unix.clone()) }),
            received(true, Some(ipv4.clone())),
            received(false, None),
        ] {
            let mut bytes = Vec::new();
            put_reply(&mut bytes, &reply).unwrap();
            assert_eq!(bytes[0], 18, "{reply:?} tag");
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_reply(&mut cursor), Ok(reply));
            assert_eq!(cursor.position, bytes.len());
        }
        let mut bytes = Vec::new();
        put_reply(&mut bytes, &received(true, None)).unwrap();
        // tag, arm, start (8), length (8), count (8), effective (8), fit, sender.
        assert_eq!(bytes.len(), 1 + 1 + 32 + 1 + 1);
        let mut bad_fit = bytes.clone();
        bad_fit[34] = 2;
        assert_eq!(get_reply(&mut Cursor { bytes: &bad_fit, position: 0 }), Err(EffectTraceWireError));
        let mut bad_length = bytes;
        bad_length[10] = 5;
        assert_eq!(get_reply(&mut Cursor { bytes: &bad_length, position: 0 }), Err(EffectTraceWireError));
    }

    /// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2.
    /// Promise class: normative compatibility vector. MEASURED: the three
    /// option-family requests take tags 56 to 58 after the datagram tags and
    /// round-trip; the set request is the tag, the little-endian u64 option
    /// code and one enabled byte; an enabled byte other than 0 or 1 is
    /// rejected; the get reply is the existing Bool reply. CLAIMED: the
    /// option-family trace wire extends the tag tables without renumbering
    /// and fails closed. THE GAP: opaque resource tokens travel in resource
    /// bindings, covered by dispatch tests.
    #[test]
    fn px11_option_family_wire_tags_extend_without_renumbering_and_fail_closed() {
        let ipv6 = crate::SocketAddressV1::Inet6 {
            octets: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            port: 0x0456,
        };
        for (request, tag) in [
            (CanonicalRequestV1::NetListenReusable { address: ipv6 }, 56),
            (CanonicalRequestV1::NetStreamOptionSet { option: 0, enabled: true }, 57),
            (CanonicalRequestV1::NetStreamOptionSet { option: 1, enabled: false }, 57),
            (CanonicalRequestV1::NetStreamOptionGet { option: 1 }, 58),
        ] {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes[0], tag, "{request:?} tag");
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, bytes.len());
        }
        let mut set = Vec::new();
        put_request(&mut set, &CanonicalRequestV1::NetStreamOptionSet { option: 1, enabled: true }).unwrap();
        assert_eq!(set, [57, 1, 0, 0, 0, 0, 0, 0, 0, 1]);
        let mut bad_enabled = set.clone();
        bad_enabled[9] = 2;
        assert_eq!(get_request(&mut Cursor { bytes: &bad_enabled, position: 0 }), Err(EffectTraceWireError));
        for value in [true, false] {
            let reply = CanonicalReplyV1::Bool(value);
            let mut bytes = Vec::new();
            put_reply(&mut bytes, &reply).unwrap();
            assert_eq!(bytes, [1, u8::from(value)]);
            assert_eq!(get_reply(&mut Cursor { bytes: &bytes, position: 0 }), Ok(reply));
        }
    }

    /// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3.
    /// Promise class: normative compatibility vector. MEASURED: the resolver
    /// request takes tag 59 after the option tags and is the tag, the
    /// length-prefixed name bytes and the little-endian u16 port; it
    /// round-trips, including an empty name. The answer reply takes tag 19,
    /// a u64 count and each address in the socket-address codec; it
    /// round-trips mixed IPv4 and IPv6 answers; a zero count, a count
    /// beyond the bytes present, a bad family byte and a Unix answer are
    /// rejected, and an empty or Unix answer does not encode. CLAIMED: the
    /// resolver wire extends both tag tables without renumbering and fails
    /// closed. THE GAP: the capability token travels outside the request,
    /// covered by dispatch tests.
    #[test]
    fn px11_resolver_wire_tags_extend_without_renumbering_and_fail_closed() {
        for request in [
            CanonicalRequestV1::ResolveName { name: b"svc".to_vec(), port: 0x0102 },
            CanonicalRequestV1::ResolveName { name: Vec::new(), port: 0 },
        ] {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes[0], 59, "{request:?} tag");
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, bytes.len());
        }
        let mut svc = Vec::new();
        put_request(&mut svc, &CanonicalRequestV1::ResolveName { name: b"svc".to_vec(), port: 0x0102 })
            .unwrap();
        assert_eq!(svc, [59, 3, 0, 0, 0, 0, 0, 0, 0, b's', b'v', b'c', 2, 1]);
        let mut loopback6 = [0u8; 16];
        loopback6[15] = 1;
        let reply = CanonicalReplyV1::SocketAddresses(vec![
            crate::SocketAddressV1::Inet4 { octets: [127, 0, 0, 3], port: 9 },
            crate::SocketAddressV1::Inet6 { octets: loopback6, port: 9 },
        ]);
        let mut bytes = Vec::new();
        put_reply(&mut bytes, &reply).unwrap();
        assert_eq!(&bytes[..9], [19, 2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&bytes[9..16], [0, 127, 0, 0, 3, 9, 0]);
        let mut cursor = Cursor { bytes: &bytes, position: 0 };
        assert_eq!(get_reply(&mut cursor), Ok(reply));
        assert_eq!(cursor.position, bytes.len());
        let mut zero = bytes.clone();
        zero[1] = 0;
        assert_eq!(get_reply(&mut Cursor { bytes: &zero, position: 0 }), Err(EffectTraceWireError));
        let mut inflated = bytes.clone();
        inflated[1] = 3;
        assert_eq!(get_reply(&mut Cursor { bytes: &inflated, position: 0 }), Err(EffectTraceWireError));
        let mut bad_family = bytes.clone();
        bad_family[9] = 7;
        assert_eq!(get_reply(&mut Cursor { bytes: &bad_family, position: 0 }), Err(EffectTraceWireError));
        let mut unix = vec![19, 1, 0, 0, 0, 0, 0, 0, 0];
        put_socket_address(&mut unix, &crate::SocketAddressV1::Unix { path: b"/x".to_vec() }).unwrap();
        assert_eq!(get_reply(&mut Cursor { bytes: &unix, position: 0 }), Err(EffectTraceWireError));
        for refused in [
            CanonicalReplyV1::SocketAddresses(Vec::new()),
            CanonicalReplyV1::SocketAddresses(vec![crate::SocketAddressV1::Unix { path: b"/x".to_vec() }]),
        ] {
            assert_eq!(put_reply(&mut Vec::new(), &refused), Err(EffectTraceWireError));
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: all three D3
    /// Mapping requests round-trip with distinct append-only request tags,
    /// ReadOnly/Writable encode as 0/1, and an unknown protection byte is
    /// rejected. CLAIMED: the represented Mapping trace wire is typed and
    /// fail-closed without widening the protection alphabet. THE GAP: opaque
    /// resource tokens live in EffectEvent resource bindings rather than this
    /// canonical request payload and are covered by dispatch tests.
    #[test]
    fn abi_s6_d3_mapping_requests_round_trip_and_protection_fails_closed() {
        let requests = [
            CanonicalRequestV1::MappingAllocate {
                length: 0x0123_4567_89ab_cdef,
                protection: MappingProtectionV1::ReadOnly,
            },
            CanonicalRequestV1::MappingAllocate {
                length: 0xfedc_ba98_7654_3210,
                protection: MappingProtectionV1::Writable,
            },
            CanonicalRequestV1::MappingReadView {
                start: 17,
                length: 31,
            },
            CanonicalRequestV1::MappingWriteView {
                start: 23,
                bytes: b"mapping".to_vec(),
            },
            CanonicalRequestV1::MappingAcquireFile {
                length: 64,
                protection: MappingProtectionV1::Writable,
            },
        ];
        let mut encodings = Vec::new();
        for request in &requests {
            let mut encoded = Vec::new();
            put_request(&mut encoded, request).expect("mapping request encodes");
            let mut cursor = Cursor {
                bytes: &encoded,
                position: 0,
            };
            assert_eq!(get_request(&mut cursor).unwrap(), *request);
            assert_eq!(cursor.position, encoded.len());
            encodings.push(encoded);
        }
        assert_eq!(
            encodings.iter().map(|bytes| bytes[0]).collect::<Vec<_>>(),
            vec![31, 31, 32, 33, 34]
        );
        assert_eq!(encodings[0].last(), Some(&0));
        assert_eq!(encodings[1].last(), Some(&1));
        assert_ne!(encodings[0], encodings[1]);
        assert_ne!(encodings[2], encodings[3]);

        let mut unknown = vec![31];
        put_u64(&mut unknown, 8);
        put_u8(&mut unknown, 2);
        let mut cursor = Cursor {
            bytes: &unknown,
            position: 0,
        };
        assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
    }

    /// Promise class: normative compatibility vector. MEASURED: length keeps
    /// tag 26 and its full unsigned payload; retired tags 25, 13 (reply), and
    /// 11 (right denial) reject well-formed former payloads. CLAIMED: the
    /// decoder does not admit the retired operation through another tag.
    /// THE GAP: this exercises the codec, not execution of either live lane.
    #[test]
    fn set_length_round_trips_and_retired_seek_wire_tags_refuse() {
        let request = CanonicalRequestV1::FsSetLength {
            length: 0xfedc_ba98_7654_3210,
        };
        let mut encoded = Vec::new();
        put_request(&mut encoded, &request).unwrap();
        assert_eq!(encoded, [26, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe]);
        let mut cursor = Cursor { bytes: &encoded, position: 0 };
        assert_eq!(get_request(&mut cursor).unwrap(), request);
        assert_eq!(cursor.position, encoded.len());
        for bytes in [&[25, 0, 1, 0, 0, 0, 0, 0, 0, 0][..], &[26, 1, 2, 3]] {
            let mut cursor = Cursor { bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
        }
        let mut cursor = Cursor { bytes: &[13, 1, 0, 0, 0, 0, 0, 0, 0], position: 0 };
        assert_eq!(get_reply(&mut cursor), Err(EffectTraceWireError));
        let mut cursor = Cursor { bytes: &[0, 11, 0x55], position: 0 };
        assert_eq!(get_denial(&mut cursor), Err(EffectTraceWireError));
        for (tag, operation) in [
            (12, FsCapabilityOperationV1::SetLength),
            (13, FsCapabilityOperationV1::Sync),
            (17, FsCapabilityOperationV1::Spawn),
            (18, FsCapabilityOperationV1::WriteExisting),
            (19, FsCapabilityOperationV1::ReadLink),
            (20, FsCapabilityOperationV1::CreateSymbolicLink),
            (21, FsCapabilityOperationV1::CreateHardLink),
            (22, FsCapabilityOperationV1::SetTimes),
            (23, FsCapabilityOperationV1::ChangeOwner),
        ] {
            let denial = CapabilityDeniedV1::RightNotHeld { operation, held_rights: 0x0155 };
            let mut encoded = Vec::new();
            put_denial(&mut encoded, &denial);
            assert_eq!(encoded, [0, tag, 0x55, 0x01]);
            let mut cursor = Cursor { bytes: &encoded, position: 0 };
            assert_eq!(get_denial(&mut cursor).unwrap(), denial);
            assert_eq!(cursor.position, encoded.len());
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: the request to
    /// read a link's text has its own wire tag and comes back with the same
    /// octets, and without a path it is rejected. CLAIMED: an observed read names
    /// its operand exactly at the canonical wire boundary. THE GAP: the codec
    /// does not read a link.
    #[test]
    fn a_link_text_request_round_trips() {
        let request = CanonicalRequestV1::FsReadLink {
            path: vec![b'l', 0xff],
        };
        let mut encoded = Vec::new();
        put_request(&mut encoded, &request).unwrap();
        assert_eq!(encoded, [80, 2, 0, 0, 0, 0, 0, 0, 0, b'l', 0xff]);
        let mut cursor = Cursor { bytes: &encoded, position: 0 };
        assert_eq!(get_request(&mut cursor), Ok(request));
        assert_eq!(cursor.position, encoded.len());
        let mut cursor = Cursor { bytes: &[80], position: 0 };
        assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
    }

    /// Promise class: normative compatibility vector. MEASURED: a request for the times
    /// of an entry has its own wire tag, each of the four kinds of time has its own octet,
    /// and a given time has twelve more; each comes back the same, and a fifth kind, a
    /// second of a billion nanoseconds and a missing flag are rejected. CLAIMED: an
    /// observed request keeps each time in its place at the canonical wire boundary. THE
    /// GAP: the codec sets no time.
    #[test]
    fn requests_for_times_round_trip() {
        use crate::FileTimeV1::{At, Now, OutOfRange, Unchanged};
        let given = At {
            seconds: -2,
            nanoseconds: 1,
        };
        let octets = |time| match time {
            Unchanged => vec![0],
            Now => vec![1],
            At { .. } => [
                &[2, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xfe][..],
                &[0, 0, 0, 1],
            ]
            .concat(),
            OutOfRange => vec![3],
        };
        for (accessed, modified, entry) in [
            (given, Unchanged, false),
            (Now, given, true),
            (OutOfRange, Now, false),
        ] {
            let request = CanonicalRequestV1::FsSetTimes {
                path: b"f".to_vec(),
                accessed,
                modified,
                entry,
            };
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            let start = [87, 1, 0, 0, 0, 0, 0, 0, 0, b'f'];
            let expected = [
                &start[..],
                &octets(accessed),
                &octets(modified),
                &[u8::from(entry)],
            ]
            .concat();
            assert_eq!(encoded, expected);
            let mut cursor = Cursor {
                bytes: &encoded,
                position: 0,
            };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, encoded.len());
            let mut cursor = Cursor {
                bytes: &encoded[..encoded.len() - 1],
                position: 0,
            };
            assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
        }
        let billion = 1_000_000_000_u32.to_be_bytes();
        for time in [
            vec![4],
            [&[2, 0, 0, 0, 0, 0, 0, 0, 0][..], &billion].concat(),
        ] {
            let mut cursor = Cursor {
                bytes: &time,
                position: 0,
            };
            assert!(get_file_time(&mut cursor).is_err(), "{time:?}");
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: each transfer at the
    /// file's own position has a wire tag of its own, with the range after it, and a cut
    /// request is rejected. CLAIMED: an observed transfer keeps its direction and range at
    /// the canonical wire boundary. THE GAP: the codec moves no octet.
    #[test]
    fn requests_for_a_transfer_in_order_round_trip() {
        let range = [3, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0];
        for (tag, request) in [
            (
                95,
                CanonicalRequestV1::FsReadNext {
                    buffer_start: 3,
                    length: 5,
                },
            ),
            (
                96,
                CanonicalRequestV1::FsWriteNext {
                    buffer_start: 3,
                    length: 5,
                },
            ),
        ] {
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            assert_eq!(encoded, [&[tag][..], &range].concat());
            let mut cursor = Cursor {
                bytes: &encoded,
                position: 0,
            };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, encoded.len());
            let mut cut = Cursor {
                bytes: &encoded[..16],
                position: 0,
            };
            assert_eq!(get_request(&mut cut), Err(EffectTraceWireError));
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: a request for a
    /// capability at a directory has its own wire tag, with the path and the flag after it;
    /// both flags come back, and a third one and a missing one are rejected. CLAIMED: an
    /// observed request keeps its path and its form at the canonical wire boundary. THE
    /// GAP: the codec opens no directory.
    #[test]
    fn requests_for_a_directory_capability_round_trip() {
        let start = [94, 1, 0, 0, 0, 0, 0, 0, 0, b'd'];
        for entry in [false, true] {
            let request = CanonicalRequestV1::FsEnterDirectory {
                path: b"d".to_vec(),
                entry,
            };
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            assert_eq!(encoded, [&start[..], &[u8::from(entry)]].concat());
            let mut cursor = Cursor {
                bytes: &encoded,
                position: 0,
            };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, encoded.len());
        }
        for bytes in [&start[..], &[&start[..], &[2]].concat()] {
            let mut cursor = Cursor { bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: a request for the owner
    /// of an entry has its own wire tag, each of the three kinds of number has its own
    /// octet, and a given number has four more; each comes back the same, and a fourth
    /// kind, the number that Linux reads as "leave it" and a missing flag are rejected.
    /// CLAIMED: an observed request keeps each number in its place at the canonical wire
    /// boundary. THE GAP: the codec changes no owner.
    #[test]
    fn requests_for_an_owner_round_trip() {
        use crate::OwnerNumberV1::{Number, OutOfRange, Unchanged};
        let number = |number| Number(crate::OwnerIdV1::new(number).unwrap());
        for (owner, group, entry, octets) in [
            (Unchanged, number(0x0102_0304), false, &[0, 1, 1, 2, 3, 4, 0][..]),
            (
                number(4_294_967_294),
                Unchanged,
                true,
                &[1, 0xff, 0xff, 0xff, 0xfe, 0, 1],
            ),
            (OutOfRange, number(0), false, &[2, 1, 0, 0, 0, 0, 0]),
        ] {
            let request = CanonicalRequestV1::FsChangeOwner {
                path: b"f".to_vec(),
                owner,
                group,
                entry,
            };
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            let start = [91, 1, 0, 0, 0, 0, 0, 0, 0, b'f'];
            assert_eq!(encoded, [&start[..], octets].concat());
            let mut cursor = Cursor {
                bytes: &encoded,
                position: 0,
            };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, encoded.len());
            let mut cursor = Cursor {
                bytes: &encoded[..encoded.len() - 1],
                position: 0,
            };
            assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
        }
        for bytes in [&[3][..], &[1, 0xff, 0xff, 0xff, 0xff]] {
            let mut cursor = Cursor { bytes, position: 0 };
            assert!(get_owner_number(&mut cursor).is_err(), "{bytes:?}");
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: each request to make
    /// a link has its own wire tag and comes back with the same two strings in their
    /// places, and with one string it is rejected. CLAIMED: an observed link names both
    /// operands exactly at the canonical wire boundary. THE GAP: the codec makes no
    /// link.
    #[test]
    fn requests_to_make_a_link_round_trip() {
        let (first, second) = (vec![b'a', 0xff], vec![b'b']);
        for (tag, request) in [
            (
                85,
                CanonicalRequestV1::FsCreateSymbolicLink {
                    text: first.clone(),
                    path: second.clone(),
                },
            ),
            (
                86,
                CanonicalRequestV1::FsCreateHardLink {
                    existing: first,
                    path: second,
                },
            ),
        ] {
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            let one = [tag, 2, 0, 0, 0, 0, 0, 0, 0, b'a', 0xff];
            assert_eq!(encoded, [&one[..], &[1, 0, 0, 0, 0, 0, 0, 0, b'b']].concat());
            let mut cursor = Cursor { bytes: &encoded, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.position, encoded.len());
            let mut cursor = Cursor { bytes: &one, position: 0 };
            assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: every open mode
    /// has its own wire tag and comes back as the same mode, and the first tag
    /// that no mode has is rejected. CLAIMED: an observed open keeps its mode
    /// at the canonical wire boundary. THE GAP: the codec alone does not
    /// establish how a mode opens a file.
    #[test]
    fn open_modes_round_trip_distinct_and_fail_closed() {
        let mut encoded = Vec::new();
        for (mode, tag) in [
            (FsOpenModeV1::Read, 0),
            (FsOpenModeV1::Metadata, 1),
            (FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNew), 2),
            (
                FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrTruncate),
                3,
            ),
            (FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateOrKeep), 4),
            (FsOpenModeV1::WriteExisting, 5),
            (
                FsOpenModeV1::WriteCreate(CreatePolicyV1::CreateNewPrivate),
                6,
            ),
        ] {
            let request = CanonicalRequestV1::FsOpen {
                path: b"f".to_vec(),
                mode,
            };
            encoded.clear();
            put_request(&mut encoded, &request).expect("an open encodes");
            assert_eq!(encoded.last(), Some(&tag), "{mode:?}");
            assert_eq!(encode_roundtrip(&encoded), request);
        }
        *encoded.last_mut().unwrap() = 7;
        let mut cursor = Cursor {
            bytes: &encoded,
            position: 0,
        };
        assert!(get_request(&mut cursor).is_err());
    }

    /// Promise class: normative compatibility vector. MEASURED: full and data
    /// sync use distinct typed mode tags, round-trip without conflation, the
    /// exact sync I/O cause survives, and unknown or absent
    /// modes are rejected. CLAIMED: ABI-S1 D3 preserves the
    /// fsync/fdatasync distinction at the canonical wire boundary. THE GAP:
    /// the codec alone does not establish OS behavior.
    #[test]
    fn abi_s1_sync_modes_round_trip_distinct_and_fail_closed() {
        for (mode, bytes) in [
            (FsSyncModeV1::SyncFull, [27, 0]),
            (FsSyncModeV1::SyncData, [27, 1]),
        ] {
            let request = CanonicalRequestV1::FsSync { mode };
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).expect("sync request encodes");
            assert_eq!(encoded, bytes);
            let mut cursor = Cursor {
                bytes: &encoded,
                position: 0,
            };
            assert_eq!(get_request(&mut cursor).unwrap(), request);
            assert_eq!(cursor.position, encoded.len());
        }

        let denial = CapabilityDeniedV1::RightNotHeld {
            operation: FsCapabilityOperationV1::Sync,
            held_rights: 0x0155,
        };
        let mut encoded = Vec::new();
        put_denial(&mut encoded, &denial);
        assert_eq!(encoded, [0, 13, 0x55, 0x01]);
        let mut cursor = Cursor {
            bytes: &encoded,
            position: 0,
        };
        assert_eq!(get_denial(&mut cursor).unwrap(), denial);
        assert_eq!(cursor.position, encoded.len());

        let io_error = SemanticErrorV1::Io(IoErrorIdentityV1::Other(77));
        let mut encoded = Vec::new();
        put_error(&mut encoded, &io_error).expect("sync I/O error encodes");
        let mut cursor = Cursor {
            bytes: &encoded,
            position: 0,
        };
        assert_eq!(get_error(&mut cursor).unwrap(), io_error);
        assert_eq!(cursor.position, encoded.len());

        for malformed in [&[27, 2][..], &[27][..]] {
            let mut cursor = Cursor {
                bytes: malformed,
                position: 0,
            };
            assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: both sets of
    /// rights in a resource denial take two octets, low octet first, and come
    /// back as they were. CLAIMED: a right above the eighth bit reaches the
    /// reader of the trace. THE GAP: no resource asks for such a right today.
    #[test]
    fn a_resource_denial_holds_two_sets_of_sixteen_rights() {
        let denial = SemanticErrorV1::Resource(ResourceErrorV1::RightNotHeld {
            required: 0x0102,
            held: 0x0304,
        });
        let mut encoded = Vec::new();
        put_error(&mut encoded, &denial).expect("resource denial encodes");
        assert_eq!(encoded, [3, 2, 0x02, 0x01, 0x04, 0x03]);
        let mut cursor = Cursor { bytes: &encoded, position: 0 };
        assert_eq!(get_error(&mut cursor).unwrap(), denial);
        assert_eq!(cursor.position, encoded.len());
    }

    /// Promise class: normative compatibility vector. MEASURED: the request,
    /// reply and denial decoders reject complete former inheritance/duplication
    /// payloads. CLAIMED: the decoder does not admit a retired operation through
    /// another tag. THE GAP: these vectors pin the former bytes; the remaining
    /// typed request, reply, and denial alternatives have no retired variant.
    #[test]
    fn retired_inheritance_and_duplication_wire_tags_refuse() {
        for bytes in [&[28][..], &[29, 0], &[30, 1]] {
            let mut cursor = Cursor { bytes, position: 0 };
            assert_eq!(
                get_request(&mut cursor),
                Err(EffectTraceWireError),
                "{bytes:?}"
            );
        }
        let mut reply = Cursor {
            bytes: &[14, 0],
            position: 0,
        };
        assert_eq!(get_reply(&mut reply), Err(EffectTraceWireError));
        for tag in [14, 15, 16] {
            let bytes = [0, tag, 0x55, 0x01]; // RightNotHeld, former operation, held rights.
            let mut cursor = Cursor {
                bytes: &bytes,
                position: 0,
            };
            assert_eq!(
                get_denial(&mut cursor),
                Err(EffectTraceWireError),
                "{bytes:?}"
            );
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: Mapping's
    /// failure and mismatch payloads remain exact; all seven resource-kind
    /// byte tags agree with their generated ABI bindings, and unassigned tags
    /// refuse. CLAIMED: ABI-S6 D1 and PX10 extend the resource-kind wire
    /// append-only without conflating identities. THE GAP: this is codec
    /// evidence; resource release behavior is pinned in `effect_v1`.
    #[test]
    fn abi_s6_d1_mapping_resource_kind_wire_is_distinct_and_fail_closed() {
        let failure = SemanticErrorV1::Resource(ResourceErrorV1::ReleaseFailed {
            schema_version: crate::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
            resource_kind: ResourceKindV1::Mapping,
            identity: ResourceTraceIdentityV1(0x0102_0304_0506_0708),
            io: IoErrorIdentityV1::Unsupported,
        });
        let mut encoded = Vec::new();
        put_error(&mut encoded, &failure).unwrap();
        assert_eq!(encoded[0..5], [3, 3, 1, 0, 2]);
        let mut cursor = Cursor {
            bytes: &encoded,
            position: 0,
        };
        assert_eq!(get_error(&mut cursor).unwrap(), failure);
        assert_eq!(cursor.position, encoded.len());

        let mismatch = SemanticErrorV1::Resource(ResourceErrorV1::ResourceKindMismatch {
            expected: ResourceKindV1::Mapping,
            actual: ResourceKindV1::Buffer,
        });
        encoded.clear();
        put_error(&mut encoded, &mismatch).unwrap();
        assert_eq!(encoded, [3, 4, 2, 1]);
        let mut cursor = Cursor {
            bytes: &encoded,
            position: 0,
        };
        assert_eq!(get_error(&mut cursor).unwrap(), mismatch);
        assert_eq!(cursor.position, encoded.len());

        // Independent byte vectors and build-generated catalog bindings pin
        // the tag, so swapping encoder and decoder together cannot pass.
        let kinds = [
            (ResourceKindV1::FsHandle, "resource_kind.FsHandle", 0),
            (ResourceKindV1::Buffer, "resource_kind.Buffer", 1),
            (ResourceKindV1::Mapping, "resource_kind.Mapping", 2),
            (ResourceKindV1::SpawnPlan, "resource_kind.SpawnPlan", 3),
            (
                ResourceKindV1::ChildProcess,
                "resource_kind.ChildProcess",
                4,
            ),
            (ResourceKindV1::PipeRead, "resource_kind.PipeRead", 5),
            (ResourceKindV1::PipeWrite, "resource_kind.PipeWrite", 6),
            (ResourceKindV1::SocketListener, "resource_kind.SocketListener", 7),
            (ResourceKindV1::SocketStream, "resource_kind.SocketStream", 8),
            (ResourceKindV1::SocketDatagram, "resource_kind.SocketDatagram", 9),
            (ResourceKindV1::ReadinessSet, "resource_kind.ReadinessSet", 10),
            (ResourceKindV1::EventCounter, "resource_kind.EventCounter", 11),
            (ResourceKindV1::MonotonicTimer, "resource_kind.MonotonicTimer", 12),
            (ResourceKindV1::SignalClaim, "resource_kind.SignalClaim", 13),
        ];
        for (kind, name, tag) in kinds {
            match kind {
                ResourceKindV1::FsHandle
                | ResourceKindV1::Buffer
                | ResourceKindV1::Mapping
                | ResourceKindV1::SpawnPlan
                | ResourceKindV1::ChildProcess
                | ResourceKindV1::PipeRead
                | ResourceKindV1::PipeWrite
                | ResourceKindV1::SocketListener
                | ResourceKindV1::SocketStream
                | ResourceKindV1::SocketDatagram | ResourceKindV1::ReadinessSet | ResourceKindV1::EventCounter
                | ResourceKindV1::MonotonicTimer | ResourceKindV1::SignalClaim => {}
            }
            let catalog_tag = crate::HOST_EFFECT_ABI_V1_BINDINGS
                .iter()
                .find_map(|(binding_kind, binding_name, value)| {
                    (*binding_kind == "tag" && *binding_name == name).then_some(*value)
                })
                .unwrap_or_else(|| panic!("missing generated ABI binding {name}"));
            assert_eq!(catalog_tag, u64::from(tag), "catalog {name}");
            let mut encoded = Vec::new();
            put_resource_kind(&mut encoded, kind);
            assert_eq!(encoded, [tag], "encoder {kind:?}");
            let mut cursor = Cursor {
                bytes: &[tag],
                position: 0,
            };
            assert_eq!(get_resource_kind(&mut cursor), Ok(kind), "decoder {kind:?}");
            assert_eq!(cursor.position, 1);
        }
        let mut assigned_tags = kinds.map(|(_, _, tag)| tag).to_vec();
        assigned_tags.sort_unstable();
        assigned_tags.dedup();
        assert_eq!(assigned_tags.len(), kinds.len(), "distinct wire tags");
        let first_unassigned = assigned_tags[assigned_tags.len() - 1] + 1;
        for invalid in [first_unassigned, u8::MAX] {
            let mut cursor = Cursor {
                bytes: &[invalid],
                position: 0,
            };
            assert_eq!(get_resource_kind(&mut cursor), Err(EffectTraceWireError));
        }
    }

    /// Normative compatibility vector. MEASURED: appended bytes and
    /// operation/request/reply admission. CLAIMED: existing WouldBlock and
    /// EventCount stay distinct; only the two Take operations admit EventCount.
    /// GAP: dispatch is tested
    /// independently against eventfd.
    #[test]
    fn event_counter_wire_tags_and_nonblocking_reply_shapes_are_closed() {
        use CanonicalReplyV1 as Reply;
        use CanonicalRequestV1 as Request;
        use HostOpV1 as Op;
        let amount = 0xf1_e2_d3_c4_b5_a6_97_88;
        let counter = [
            (Op::EventCounterOpen, 0x0906, Request::EventCounterOpen, vec![70]),
            (Op::EventCounterAdd, 0x0907, Request::EventCounterAdd { amount },
                vec![71, 0x88, 0x97, 0xa6, 0xb5, 0xc4, 0xd3, 0xe2, 0xf1]),
            (Op::EventCounterTake, 0x0908, Request::EventCounterTake, vec![72]),
        ];
        for (op, code, req, expected) in &counter {
            assert_eq!(*op as u16, *code);
            let mut bytes = Vec::new();
            put_request(&mut bytes, req).unwrap();
            assert_eq!(&bytes, expected);
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor).as_ref(), Ok(req));
            assert_eq!(cursor.position, bytes.len());
        }
        for (reply, expected) in [(Reply::WouldBlock, vec![21]),
            (Reply::EventCount(amount), vec![22, 0x88, 0x97, 0xa6, 0xb5, 0xc4, 0xd3, 0xe2, 0xf1])] {
            let mut bytes = Vec::new();
            put_reply(&mut bytes, &reply).unwrap();
            assert_eq!(bytes, expected);
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_reply(&mut cursor), Ok(reply));
            assert_eq!(cursor.position, bytes.len());
        }
        for (op, _, req, _) in &counter {
            for (reply, allowed) in [(Reply::WouldBlock, *op != Op::EventCounterOpen),
                (Reply::EventCount(amount), *op == Op::EventCounterTake)] {
                let outcome = CanonicalOutcomeV1::Success(reply);
                assert_eq!(validate_nonblocking_shape(*op, req, &outcome).is_ok(), allowed);
                assert!(validate_nonblocking_shape(Op::ReadinessOpen, &Request::ReadinessOpen, &outcome).is_err());
            }
        }
        assert!(validate_nonblocking_shape(Op::EventCounterAdd, &Request::EventCounterTake,
            &CanonicalOutcomeV1::Success(Reply::WouldBlock)).is_err());
        assert!(validate_nonblocking_shape(Op::MonotonicTimerTake, &Request::MonotonicTimerTake,
            &CanonicalOutcomeV1::Success(Reply::EventCount(amount))).is_ok());
    }

    /// Normative compatibility vector. Measured: timer request bytes and
    /// operation-local reply acceptance. Claimed: no existing tag is reused
    /// for a different reply shape. Gap: dispatch is checked separately.
    #[test]
    fn monotonic_timer_wire_preserves_operand_and_reply_boundaries() {
        use {CanonicalReplyV1 as Reply, CanonicalRequestV1 as Request, HostOpV1 as Op};
        let rows = [
            (Op::MonotonicTimerOpen, Request::MonotonicTimerOpen, vec![73]),
            (Op::MonotonicTimerArm, Request::MonotonicTimerArm { first: None, period: None }, vec![74, 0, 0]),
            (Op::MonotonicTimerArm, Request::MonotonicTimerArm { first: None, period: Some(None) }, vec![74, 0, 1, 0]),
            (Op::MonotonicTimerArm, Request::MonotonicTimerArm { first: Some(0), period: Some(Some(1)) },
                vec![74, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0]),
            (Op::MonotonicTimerDisarm, Request::MonotonicTimerDisarm, vec![75]),
            (Op::MonotonicTimerTake, Request::MonotonicTimerTake, vec![76]),
        ];
        for (op, request, expected) in rows {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes, expected);
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(request.clone()));
            assert_eq!(cursor.position, bytes.len());
            for reply in [Reply::WouldBlock, Reply::EventCount(u64::MAX)] {
                assert_eq!(validate_nonblocking_shape(op, &request, &CanonicalOutcomeV1::Success(reply)).is_ok(),
                    op == Op::MonotonicTimerTake);
            }
            if op == Op::MonotonicTimerTake {
                assert!(validate_nonblocking_shape(op, &request, &CanonicalOutcomeV1::Success(Reply::Unit)).is_err());
                assert!(validate_nonblocking_shape(Op::EventCounterTake, &request,
                    &CanonicalOutcomeV1::Success(Reply::EventCount(1))).is_err());
            }
        }
        let mut cursor = Cursor { bytes: &[74, 0, 1, 2], position: 0 };
        assert_eq!(get_request(&mut cursor), Err(EffectTraceWireError));
    }

    /// Normative compatibility vector: only claim take carries signal replies.
    #[test]
    fn signal_claim_wire_appends_tags_and_refuses_cross_operation_replies() {
        use {CanonicalReplyV1 as Reply, CanonicalRequestV1 as Request, HostOpV1 as Op};
        for (req, expected) in [
            (Request::SignalClaimOpen { signals: 0xff }, vec![77, 0xff]),
            (Request::SignalClaimTake, vec![78]),
        ] {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &req).unwrap();
            assert_eq!(bytes, expected);
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(req));
            assert_eq!(cursor.position, bytes.len());
        }
        for (index, signal) in crate::SignalV1::ALL.into_iter().enumerate() {
            let reply = Reply::SignalReceived(signal);
            let mut bytes = Vec::new();
            put_reply(&mut bytes, &reply).unwrap();
            assert_eq!(bytes, [23, index as u8]);
            assert_eq!(get_reply(&mut Cursor { bytes: &bytes, position: 0 }), Ok(reply.clone()));
            let success = CanonicalOutcomeV1::Success(reply);
            for op in Op::ALL {
                let req = match op {
                    Op::SignalClaimTake => Request::SignalClaimTake,
                    Op::EventCounterTake => Request::EventCounterTake,
                    Op::MonotonicTimerTake => Request::MonotonicTimerTake,
                    _ => Request::SignalClaimOpen { signals: 4 },
                };
                assert_eq!(validate_nonblocking_shape(op, &req, &success).is_ok(), op == Op::SignalClaimTake, "{op:?}");
            }
        }
        assert_eq!(get_reply(&mut Cursor { bytes: &[23, 5], position: 0 }), Err(EffectTraceWireError));
        let blocked = CanonicalOutcomeV1::Success(Reply::WouldBlock);
        assert!(validate_nonblocking_shape(Op::SignalClaimTake, &Request::SignalClaimTake, &blocked).is_ok());
        assert!(validate_nonblocking_shape(Op::SignalClaimOpen, &Request::SignalClaimOpen { signals: 4 }, &blocked).is_err());
        assert!(validate_nonblocking_shape(Op::SignalClaimTake, &Request::EventCounterTake, &blocked).is_err());
    }

    /// Normative compatibility vector. MEASURED: the three requests of spec 38
    /// §1.17 and their answers round-trip under appended tags, with texts that
    /// are not UTF-8, the largest numbers, and a list of groups that is empty or
    /// repeats one. A group count beyond the payload and a number beyond 32 bits
    /// fail closed. THE GAP: the values are written here, not read from a system.
    #[test]
    fn the_facts_of_the_system_round_trip_fail_closed() {
        use crate::{ProcessIdentityV1, SystemNamesV1, SystemProcessorsV1};
        for (tag, request) in [
            (81, CanonicalRequestV1::SystemNames),
            (82, CanonicalRequestV1::SystemProcessors),
            (83, CanonicalRequestV1::SystemIdentity),
        ] {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes, [tag]);
            assert_eq!(get_request(&mut Cursor { bytes: &bytes, position: 0 }), Ok(request));
        }
        let identity = |groups| ProcessIdentityV1 {
            real_user: 1,
            effective_user: u32::MAX,
            real_group: 3,
            effective_group: 4,
            groups,
        };
        for (tag, reply) in [
            (24, CanonicalReplyV1::SystemNames(SystemNamesV1 {
                system: b"s".to_vec(),
                node: b"\xff\xfe".to_vec(),
                release: Vec::new(),
                version: b"#1 v".to_vec(),
                machine: b"m".to_vec(),
            })),
            (25, CanonicalReplyV1::SystemProcessors(SystemProcessorsV1 { usable: 2, installed: u64::MAX })),
            (26, CanonicalReplyV1::ProcessIdentity(identity(Vec::new()))),
            (26, CanonicalReplyV1::ProcessIdentity(identity(vec![9, u32::MAX, 9]))),
        ] {
            let mut bytes = Vec::new();
            put_reply(&mut bytes, &reply).unwrap();
            assert_eq!(bytes[0], tag);
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_reply(&mut cursor), Ok(reply));
            assert_eq!(cursor.remaining(), 0);
        }
        let mut good = Vec::new();
        put_reply(&mut good, &CanonicalReplyV1::ProcessIdentity(identity(vec![7]))).unwrap();
        // The count of groups is the fifth number after the tag.
        let mut long = good.clone();
        long[1 + 4 * 8] = 2;
        let mut wide = good;
        wide[1 + 4] = 1;
        for bytes in [long, wide] {
            assert_eq!(get_reply(&mut Cursor { bytes: &bytes, position: 0 }), Err(EffectTraceWireError));
        }
    }

    /// Promise class: normative compatibility vector (spec 38 §1.11.5 and §1.17).
    ///
    /// MEASURED: a change of either sign, of nothing and of the largest size, both ends of
    /// the niceness, and the malformed neighbours of each. CLAIMED: an observed change keeps
    /// its sign and its size, and no trace holds a change or a niceness that cannot be. THE
    /// GAP: the system is not asked here.
    #[test]
    fn a_niceness_and_its_change_round_trip_fail_closed() {
        use crate::{NicenessChangeV1, NicenessV1};
        let whole = |bytes: &[u8]| {
            let mut cursor = Cursor { bytes, position: 0 };
            let request = get_request(&mut cursor)?;
            assert_eq!(cursor.remaining(), 0);
            Ok::<_, EffectTraceWireError>(request)
        };
        let words = |head: &[u8], word: i64| [head, &word.to_le_bytes()].concat();
        for (lowers, amount) in [(false, 0), (false, 39), (true, 1), (true, 39)] {
            let change = NicenessChangeV1::of(lowers, amount).unwrap();
            let request = CanonicalRequestV1::ProcessChangeNiceness { change };
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes, words(&[92, u8::from(lowers)], amount as i64));
            assert_eq!(whole(&bytes), Ok(request));
            assert_eq!(whole(&bytes[..bytes.len() - 1]), Err(EffectTraceWireError));
        }
        for malformed in [words(&[92, 0], 40), words(&[92, 1], 0), words(&[92, 2], 1)] {
            assert_eq!(whole(&malformed), Err(EffectTraceWireError), "{malformed:?}");
        }
        let mut bytes = Vec::new();
        put_request(&mut bytes, &CanonicalRequestV1::SystemNiceness).unwrap();
        assert_eq!(bytes, [93]);
        assert_eq!(whole(&bytes), Ok(CanonicalRequestV1::SystemNiceness));

        let answer = |bytes: &[u8]| get_reply(&mut Cursor { bytes, position: 0 });
        for niceness in [-20, -1, 0, 19] {
            let reply = CanonicalReplyV1::Niceness(NicenessV1::new(niceness).unwrap());
            let mut bytes = Vec::new();
            put_reply(&mut bytes, &reply).unwrap();
            assert_eq!(bytes, words(&[30], niceness));
            assert_eq!(answer(&bytes), Ok(reply));
        }
        for beyond in [-21, 20, 255] {
            assert_eq!(answer(&words(&[30], beyond)), Err(EffectTraceWireError), "{beyond}");
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: the three account
    /// requests of spec 38 §1.17, by number and by name, and their answers, with
    /// an account and without one, round-trip under appended tags; each cut short
    /// by one octet, a third way of asking, a third kind of answer, a number
    /// beyond 32 bits and a count beyond the payload fail closed. CLAIMED: an
    /// observed look-up keeps what was asked and what was answered, and no account
    /// is not an account with an empty name. THE GAP: no database is asked here.
    #[test]
    fn account_look_ups_round_trip_fail_closed() {
        use crate::{AccountKeyV1, GroupAccountV1, UserAccountV1};
        let get = |bytes: &[u8]| {
            let mut cursor = Cursor { bytes, position: 0 };
            let request = get_request(&mut cursor)?;
            assert_eq!(cursor.remaining(), 0);
            Ok::<_, EffectTraceWireError>(request)
        };
        let number = || AccountKeyV1::Number(258);
        let name = || AccountKeyV1::Name(b"\xff\0".to_vec());
        let by_number: &[u8] = &[0, 2, 1, 0, 0, 0, 0, 0, 0];
        let octets: &[u8] = &[2, 0, 0, 0, 0, 0, 0, 0, 0xff, 0];
        let by_name = [&[1][..], octets].concat();
        for (request, tag, rest) in [
            (CanonicalRequestV1::SystemUser { account: number() }, 88, by_number),
            (CanonicalRequestV1::SystemUser { account: name() }, 88, &by_name[..]),
            (CanonicalRequestV1::SystemGroup { account: number() }, 89, by_number),
            (CanonicalRequestV1::SystemGroup { account: name() }, 89, &by_name[..]),
            (CanonicalRequestV1::SystemUserGroups { name: b"\xff\0".to_vec() }, 90, octets),
        ] {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes, [&[tag][..], rest].concat());
            assert_eq!(get(&bytes), Ok(request));
            assert_eq!(get(&bytes[..bytes.len() - 1]), Err(EffectTraceWireError));
        }
        assert_eq!(get(&[88, 2, 0, 0, 0, 0, 0, 0, 0, 0]), Err(EffectTraceWireError));

        let get = |bytes: &[u8]| {
            let mut cursor = Cursor { bytes, position: 0 };
            let reply = get_reply(&mut cursor)?;
            assert_eq!(cursor.remaining(), 0);
            Ok::<_, EffectTraceWireError>(reply)
        };
        let user = |name: &[u8]| UserAccountV1 { name: name.to_vec(), user: u32::MAX, group: 3 };
        let group = |name: &[u8]| GroupAccountV1 { name: name.to_vec(), group: 3 };
        for (tag, reply) in [
            (27, CanonicalReplyV1::UserAccount(Some(user(b"\xff")))),
            (27, CanonicalReplyV1::UserAccount(Some(user(b"")))),
            (27, CanonicalReplyV1::UserAccount(None)),
            (28, CanonicalReplyV1::GroupAccount(Some(group(b"\xff")))),
            (28, CanonicalReplyV1::GroupAccount(None)),
            (29, CanonicalReplyV1::UserGroups(Some(vec![9, u32::MAX, 9]))),
            (29, CanonicalReplyV1::UserGroups(Some(Vec::new()))),
            (29, CanonicalReplyV1::UserGroups(None)),
        ] {
            let mut bytes = Vec::new();
            put_reply(&mut bytes, &reply).unwrap();
            assert_eq!(bytes[0], tag);
            assert_eq!(get(&bytes), Ok(reply));
            assert_eq!(get(&bytes[..bytes.len() - 1]), Err(EffectTraceWireError));
            bytes[1] = 2;
            assert_eq!(get(&bytes), Err(EffectTraceWireError));
        }
        let mut wide = Vec::new();
        put_reply(&mut wide, &CanonicalReplyV1::UserGroups(Some(vec![7]))).unwrap();
        let mut long = wide.clone();
        // The tag, whether there is a user, the count, the number.
        long[2] = 2;
        wide[2 + 8 + 4] = 1;
        for bytes in [long, wide] {
            assert_eq!(get(&bytes), Err(EffectTraceWireError));
        }
    }

    /// Normative compatibility vector. MEASURED: readiness requests and a
    /// mixed, ordered result round-trip; unknown mode and reordered tags fail.
    /// CLAIMED: tags append without weakening the codec's typed bounds.
    /// GAP: registry/interest semantics are exercised by executor rows.
    #[test]
    fn readiness_requests_and_ordered_results_round_trip_fail_closed() {
        use crate::{ReadinessEventV1 as E, ReadinessInterestV1 as I, ReadinessModeV1 as M, ReadinessOutcomeV1 as O};
        let register = CanonicalRequestV1::ReadinessRegister {
            kind: ResourceKindV1::SocketStream, interest: I::PeerClosed, mode: M::LevelTriggered, tag: 258,
        };
        for (tag, request) in [
            (60, CanonicalRequestV1::ReadinessOpen), (61, register.clone()),
            (62, CanonicalRequestV1::ReadinessDeregister { tag: 65535 }),
            (69, CanonicalRequestV1::ReadinessRearm { tag: 258 }),
            (63, CanonicalRequestV1::ReadinessWait { deadline: Some(u64::MAX) }),
            (63, CanonicalRequestV1::ReadinessWait { deadline: None }),
        ] {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes[0], tag);
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(request));
            assert_eq!(cursor.remaining(), 0);
        }
        let mut bytes = Vec::new();
        put_request(&mut bytes, &register).unwrap();
        assert_eq!(bytes, [61, 8, 2, 0, 2, 1]);
        for (code, mode) in [(0, M::LevelTriggered), (1, M::EdgeTriggered), (2, M::OneShot)] {
            let request = CanonicalRequestV1::ReadinessRegister {
                kind: ResourceKindV1::SocketStream, interest: I::PeerClosed, mode, tag: 258,
            };
            let mut encoded = Vec::new();
            put_request(&mut encoded, &request).unwrap();
            assert_eq!(encoded, [61, 8, 2, code, 2, 1]);
            assert_eq!(get_request(&mut Cursor { bytes: &encoded, position: 0 }), Ok(request));
        }
        bytes[3] = 3;
        assert_eq!(get_request(&mut Cursor { bytes: &bytes, position: 0 }), Err(EffectTraceWireError));
        let mut bytes = Vec::new();
        let reply = CanonicalReplyV1::Readiness(O::Ready(E::MemberReady(0, I::Readable), vec![E::MemberReleased(65535)]));
        put_reply(&mut bytes, &reply).unwrap();
        assert_eq!(bytes[0], 20);
        assert_eq!(get_reply(&mut Cursor { bytes: &bytes, position: 0 }), Ok(reply));
        bytes[15..17].copy_from_slice(&[0, 0]);
        assert_eq!(get_reply(&mut Cursor { bytes: &bytes, position: 0 }), Err(EffectTraceWireError));
    }

    /// Normative compatibility vector: §1.13.4 tags and operation-local replies.
    #[test]
    fn nonblocking_tags_round_trip_and_reply_shapes_are_operation_local() {
        use CanonicalReplyV1 as Reply;
        use CanonicalRequestV1 as Request;
        use HostOpV1 as Op;
        let rows = [
            (Op::NetAcceptNonblocking, 64, Request::NetAcceptNonblocking),
            (Op::NetReceiveNonblocking, 65, Request::NetReceiveNonblocking { buffer_start: 3, length: 7 }),
            (Op::NetSendNonblocking, 66, Request::NetSendNonblocking { buffer_start: 4, length: 8 }),
            (Op::NetDatagramSendToNonblocking, 67, Request::NetDatagramSendToNonblocking {
                buffer_start: 5, length: 9, peer: crate::SocketAddressV1::Inet4 { octets: [127, 0, 0, 1], port: 1234 },
            }),
            (Op::NetDatagramReceiveFromNonblocking, 68, Request::NetDatagramReceiveFromNonblocking { buffer_start: 6, length: 10 }),
        ];
        let mut trace = representative_trace();
        trace.effect_trace.clear();
        for (operation, tag, request) in rows {
            let mut bytes = Vec::new();
            put_request(&mut bytes, &request).unwrap();
            assert_eq!(bytes[0], tag);
            let mut cursor = Cursor { bytes: &bytes, position: 0 };
            assert_eq!(get_request(&mut cursor), Ok(request.clone()));
            assert_eq!(cursor.remaining(), 0);
            trace.effect_trace.push(EffectEvent {
                sequence: trace.effect_trace.len() as u64, operation, request,
                capability: None, resource_bindings: vec![],
                outcome: CanonicalOutcomeV1::Success(Reply::WouldBlock),
            });
        }
        let mut reply = Vec::new();
        put_reply(&mut reply, &Reply::WouldBlock).unwrap();
        assert_eq!(reply, [21]);
        assert_eq!(decode_linked_effect_trace(&encode_linked_effect_trace(&trace).unwrap()), Ok(trace.clone()));
        trace.effect_trace[0].request = Request::NetAccept;
        assert!(encode_linked_effect_trace(&trace).is_err());
        trace.effect_trace[0].operation = Op::NetAccept;
        assert!(encode_linked_effect_trace(&trace).is_err());
        trace.effect_trace[0].operation = Op::NetAcceptNonblocking;
        trace.effect_trace[0].request = Request::NetAcceptNonblocking;
        trace.effect_trace[0].outcome = CanonicalOutcomeV1::Success(Reply::Unit);
        assert!(encode_linked_effect_trace(&trace).is_err());
    }

    fn representative_trace() -> LinkedEffectTrace {
        LinkedEffectTrace {
            plan_hash: 7,
            target_abi_hash: [3; 32],
            host_effect_abi_hash: [5; 32],
            terminal_value: 61,
            terminal_error: None,
            terminal_exit: TerminalExitClass::ReturnedError,
            region_end: None,
            effect_trace: vec![
                EffectEvent {
                    sequence: 0,
                    operation: HostOpV1::ConsoleWrite,
                    capability: None,
                    resource_bindings: Vec::new(),
                    request: CanonicalRequestV1::ConsoleWrite {
                        stream: ConsoleStreamV1::Stdout,
                        bytes: vec![0, 0xff],
                    },
                    outcome: CanonicalOutcomeV1::Error(SemanticErrorV1::Io(
                        IoErrorIdentityV1::BrokenPipe,
                    )),
                },
                EffectEvent {
                    sequence: 1,
                    operation: HostOpV1::FsReadFile,
                    capability: Some(CapabilityTraceIdentity("declared:FS".into())),
                    resource_bindings: Vec::new(),
                    request: CanonicalRequestV1::FsReadFile {
                        path: vec![b'f', 0xff],
                    },
                    outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(vec![1, 2])),
                },
                EffectEvent {
                    sequence: 2,
                    operation: HostOpV1::FsChangeMode,
                    capability: Some(CapabilityTraceIdentity("declared:FS".into())),
                    resource_bindings: Vec::new(),
                    request: CanonicalRequestV1::FsChangeMode {
                        path: vec![b'm', 0xfe],
                        mode: 0o640,
                        entry: true,
                    },
                    outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit),
                },
                EffectEvent {
                    sequence: 3,
                    operation: HostOpV1::FsOpen,
                    capability: Some(CapabilityTraceIdentity("declared:FS".into())),
                    resource_bindings: vec![(
                        ResourceBindingRole::Target,
                        ResourceTraceIdentityV1(1),
                    )],
                    request: CanonicalRequestV1::FsOpen {
                        path: vec![b'r', 0xff],
                        mode: FsOpenModeV1::Metadata,
                    },
                    outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
                        schema_version: 1,
                        resource_kind: ResourceKindV1::FsHandle,
                        identity: ResourceTraceIdentityV1(1),
                    }),
                },
                EffectEvent {
                    sequence: 4,
                    operation: HostOpV1::ResourceRelease,
                    capability: None,
                    resource_bindings: vec![(
                        ResourceBindingRole::Target,
                        ResourceTraceIdentityV1(1),
                    )],
                    request: CanonicalRequestV1::ResourceRelease,
                    outcome: CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                        ResourceErrorV1::ReleaseFailed {
                            schema_version: 1,
                            resource_kind: ResourceKindV1::FsHandle,
                            identity: ResourceTraceIdentityV1(1),
                            io: IoErrorIdentityV1::Other(5),
                        },
                    )),
                },
                EffectEvent {
                    sequence: 5,
                    operation: HostOpV1::BufferAllocate,
                    capability: None,
                    resource_bindings: vec![(
                        ResourceBindingRole::Target,
                        ResourceTraceIdentityV1(2),
                    )],
                    request: CanonicalRequestV1::BufferAllocate { capacity: 8 },
                    outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
                        schema_version: 1,
                        resource_kind: ResourceKindV1::Buffer,
                        identity: ResourceTraceIdentityV1(2),
                    }),
                },
                EffectEvent {
                    sequence: 6,
                    operation: HostOpV1::FsReadAt,
                    capability: None,
                    resource_bindings: vec![
                        (ResourceBindingRole::File, ResourceTraceIdentityV1(1)),
                        (ResourceBindingRole::Buffer, ResourceTraceIdentityV1(2)),
                    ],
                    request: CanonicalRequestV1::FsReadAt {
                        file_offset: 9,
                        buffer_start: 1,
                        length: 4,
                    },
                    outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(
                        crate::ReadProgressV1::ReadSome {
                            span: crate::BufferSpanV1 {
                                start: 1,
                                length: 2,
                            },
                            transferred: crate::TransferCountV1::new(2, 3)
                                .expect("2 <= effective 3"),
                        },
                    )),
                },
                EffectEvent {
                    sequence: 7,
                    operation: HostOpV1::FsWriteAt,
                    capability: None,
                    resource_bindings: Vec::new(),
                    request: CanonicalRequestV1::FsWriteAt {
                        file_offset: u64::MAX,
                        buffer_start: 0,
                        length: 1,
                    },
                    outcome: CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                        ResourceErrorV1::ResourceKindMismatch {
                            expected: ResourceKindV1::FsHandle,
                            actual: ResourceKindV1::Buffer,
                        },
                    )),
                },
                EffectEvent {
                    sequence: 8,
                    operation: HostOpV1::BufferFreeze,
                    capability: None,
                    resource_bindings: vec![(
                        ResourceBindingRole::Target,
                        ResourceTraceIdentityV1(2),
                    )],
                    request: CanonicalRequestV1::BufferFreeze {
                        start: 1,
                        length: 2,
                    },
                    outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::Bytes(vec![0xff, 0])),
                },
            ],
        }
    }

    #[test]
    fn linked_trace_codec_roundtrips_identity_bytes_and_outcomes() {
        let expected = representative_trace();
        let encoded = encode_linked_effect_trace(&expected).unwrap();
        assert_eq!(decode_linked_effect_trace(&encoded), Ok(expected));
    }

    /// Promise class: normative compatibility vector. MEASURED: the sole
    /// effect-trace codec round-trips the canonical Revoked I/O identity inside
    /// a file error. CLAIMED: observation transport cannot collapse revocation
    /// into a capability or neighboring I/O identity. THE GAP: this is codec
    /// evidence; the dispatcher and both reifiers have independent controls.
    #[test]
    fn linked_trace_codec_preserves_file_origin_canonical_revoked_identity() {
        let mut expected = representative_trace();
        expected.effect_trace.push(EffectEvent {
            sequence: 9,
            operation: HostOpV1::FsReadFile,
            capability: Some(CapabilityTraceIdentity("revoked".to_string())),
            resource_bindings: Vec::new(),
            request: CanonicalRequestV1::FsReadFile {
                path: b"shared".to_vec(),
            },
            outcome: CanonicalOutcomeV1::Error(SemanticErrorV1::File(FileErrorIdentityV1 {
                operation: HostOpV1::FsReadFile,
                relative_path: b"shared".to_vec(),
                cause: FileErrorCauseV1::Io(IoErrorIdentityV1::Revoked),
            })),
        });

        let encoded = encode_linked_effect_trace(&expected).unwrap();
        assert_eq!(decode_linked_effect_trace(&encoded), Ok(expected));
    }

    /// Promise class: normative compatibility vector. MEASURED: the sole
    /// effect-trace codec round-trips the same canonical Revoked I/O identity
    /// from a resource operation. CLAIMED: observation transport unifies both
    /// origins without collapsing to a lifetime or neighboring I/O identity.
    /// THE GAP: the dispatcher and checked reifiers independently pin production.
    #[test]
    fn linked_trace_codec_preserves_resource_origin_canonical_revoked_identity() {
        let mut expected = representative_trace();
        expected.effect_trace.push(EffectEvent {
            sequence: 9,
            operation: HostOpV1::FsHandleMetadata,
            capability: None,
            resource_bindings: Vec::new(),
            request: CanonicalRequestV1::FsHandleMetadata,
            outcome: CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked)),
        });

        let encoded = encode_linked_effect_trace(&expected).unwrap();
        assert_eq!(decode_linked_effect_trace(&encoded), Ok(expected));
    }

    #[test]
    fn linked_trace_codec_preserves_allocation_failure_identity() {
        let mut expected = representative_trace();
        expected.effect_trace.push(EffectEvent {
            sequence: 9,
            operation: HostOpV1::BufferAllocate,
            capability: None,
            resource_bindings: Vec::new(),
            request: CanonicalRequestV1::BufferAllocate { capacity: u64::MAX },
            outcome: CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                ResourceErrorV1::AllocationFailed,
            )),
        });

        let encoded = encode_linked_effect_trace(&expected).unwrap();
        assert_eq!(decode_linked_effect_trace(&encoded), Ok(expected));
    }

    /// Promise class: normative compatibility vector. MEASURED: the sole trace
    /// codec round-trips file-backed Mapping acquisition with request tag 34 and
    /// the append-only MappingLimit error identity. CLAIMED: D4's request and
    /// governor refusal remain distinct from anonymous allocation and
    /// AllocationFailed on the wire. THE GAP: raw C layout and dispatch behavior
    /// are pinned independently.
    #[test]
    fn abi_s6_d4_file_acquire_and_mapping_limit_round_trip_typed_wire() {
        let mut expected = representative_trace();
        expected.effect_trace.push(EffectEvent {
            sequence: 9,
            operation: HostOpV1::MappingAcquireFile,
            capability: None,
            resource_bindings: Vec::new(),
            request: CanonicalRequestV1::MappingAcquireFile {
                length: 1024 * 1024 + 1,
                protection: MappingProtectionV1::ReadOnly,
            },
            outcome: CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                ResourceErrorV1::MappingLimit,
            )),
        });

        let encoded = encode_linked_effect_trace(&expected).unwrap();
        assert_eq!(decode_linked_effect_trace(&encoded), Ok(expected));
    }

    #[test]
    fn home_failure_wire_distinguishes_lookup_from_root_open_and_keeps_identity() {
        let mut lookup = representative_trace();
        lookup.terminal_error = Some(crate::TerminalErrorV1::HomeRootResolutionFailed(
            crate::HomeRootResolutionFailureV1::AccountLookup(IoErrorIdentityV1::Other(5)),
        ));
        lookup.terminal_exit = TerminalExitClass::ControlledTrap;
        let mut root_open = representative_trace();
        root_open.terminal_error = Some(crate::TerminalErrorV1::HomeRootResolutionFailed(
            crate::HomeRootResolutionFailureV1::RootOpen(IoErrorIdentityV1::Other(5)),
        ));
        root_open.terminal_exit = TerminalExitClass::ControlledTrap;

        let lookup_wire = encode_linked_effect_trace(&lookup).unwrap();
        let root_open_wire = encode_linked_effect_trace(&root_open).unwrap();
        assert_ne!(lookup_wire, root_open_wire);
        assert_eq!(decode_linked_effect_trace(&lookup_wire), Ok(lookup));
        assert_eq!(decode_linked_effect_trace(&root_open_wire), Ok(root_open));
    }

    /// Promise: normative compatibility vector for the KETRACE5 optional
    /// region-end suffix; durable invariant for malformed-tag and stale-version
    /// refusal. Distinct fields pin the order of the regions, of live and released,
    /// and of the counts.
    #[test]
    fn region_end_wire_round_trips_both_tags_and_refuses_unknown_and_old_magic() {
        let absent = representative_trace();
        let encoded_absent = encode_linked_effect_trace(&absent).expect("encode absent record");
        assert_eq!(encoded_absent.last(), Some(&0));
        assert_eq!(decode_linked_effect_trace(&encoded_absent), Ok(absent.clone()));

        let end = ActivationRegionEndV1 {
            invocation: RegionEndV1 {
                live: RegionCountsV1 {
                    nodes: 11,
                    words: 22,
                    data_bytes: 33,
                    native_int_limbs: 44,
                },
                released: RegionCountsV1 {
                    nodes: 55,
                    words: 66,
                    data_bytes: 77,
                    native_int_limbs: 88,
                },
            },
            persistent: RegionEndV1 {
                live: RegionCountsV1 {
                    nodes: 111,
                    words: 122,
                    data_bytes: 133,
                    native_int_limbs: 144,
                },
                released: RegionCountsV1 {
                    nodes: 155,
                    words: 166,
                    data_bytes: 177,
                    native_int_limbs: 188,
                },
            },
        };
        let present = LinkedEffectTrace {
            region_end: Some(end),
            ..absent
        };
        let encoded_present = encode_linked_effect_trace(&present).expect("encode present record");
        let suffix_at = encoded_absent.len() - 1;
        assert_eq!(&encoded_present[..suffix_at], &encoded_absent[..suffix_at]);
        assert_eq!(encoded_present[suffix_at], 1);
        assert_eq!(encoded_present.len(), encoded_absent.len() + 16 * 8);
        assert_eq!(decode_linked_effect_trace(&encoded_present), Ok(present));

        let mut bad_tag = encoded_absent.clone();
        bad_tag[suffix_at] = 2;
        assert_eq!(decode_linked_effect_trace(&bad_tag), Err(EffectTraceWireError));
        let mut stale = encoded_absent;
        stale[..8].copy_from_slice(b"KETRACE4");
        assert_eq!(decode_linked_effect_trace(&stale), Err(EffectTraceWireError));
    }

    #[test]
    fn linked_trace_decoder_rejects_magic_truncation_trailing_and_count_drift() {
        let encoded = encode_linked_effect_trace(&representative_trace()).unwrap();

        let mut wrong_magic = encoded.clone();
        wrong_magic[0] ^= 1;
        assert_eq!(
            decode_linked_effect_trace(&wrong_magic),
            Err(EffectTraceWireError)
        );
        assert_eq!(
            decode_linked_effect_trace(&encoded[..encoded.len() - 1]),
            Err(EffectTraceWireError)
        );
        let mut trailing = encoded.clone();
        trailing.push(0);
        assert_eq!(
            decode_linked_effect_trace(&trailing),
            Err(EffectTraceWireError)
        );
        let mut impossible_count = encoded;
        impossible_count[88..96].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(
            decode_linked_effect_trace(&impossible_count),
            Err(EffectTraceWireError)
        );
    }

    #[test]
    fn sole_codec_rejects_terminal_role_length_and_class_drift() {
        let trace = LinkedEffectTrace {
            plan_hash: 7,
            target_abi_hash: [3; 32],
            host_effect_abi_hash: [5; 32],
            terminal_value: 0,
            terminal_error: None,
            effect_trace: vec![EffectEvent {
                sequence: 0,
                operation: HostOpV1::ResourceRelease,
                capability: None,
                resource_bindings: vec![(ResourceBindingRole::Target, ResourceTraceIdentityV1(19))],
                request: CanonicalRequestV1::ResourceRelease,
                outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit),
            }],
            terminal_exit: TerminalExitClass::NormalReturn,
            region_end: None,
        };
        let encoded = encode_linked_effect_trace(&trace).unwrap();

        let mut wrong_terminal_tag = encoded.clone();
        wrong_terminal_tag[89] = 3;
        assert_eq!(
            decode_linked_effect_trace(&wrong_terminal_tag),
            Err(EffectTraceWireError)
        );

        let mut wrong_role = encoded.clone();
        // No resource binding role is assigned u8::MAX.
        wrong_role[117] = u8::MAX;
        assert_eq!(
            decode_linked_effect_trace(&wrong_role),
            Err(EffectTraceWireError)
        );

        let mut impossible_bindings = encoded.clone();
        impossible_bindings[109..117].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(
            decode_linked_effect_trace(&impossible_bindings),
            Err(EffectTraceWireError)
        );

        let mut mismatched_class = trace;
        mismatched_class.terminal_exit = TerminalExitClass::ReturnedError;
        assert_eq!(
            encode_linked_effect_trace(&mismatched_class),
            Err(EffectTraceWireError)
        );
    }

    fn single_read_some_trace(request_length: u64) -> LinkedEffectTrace {
        LinkedEffectTrace {
            plan_hash: 7,
            target_abi_hash: [3; 32],
            host_effect_abi_hash: [5; 32],
            terminal_value: 0,
            terminal_error: None,
            effect_trace: vec![EffectEvent {
                sequence: 0,
                operation: HostOpV1::FsReadAt,
                capability: None,
                resource_bindings: Vec::new(),
                request: CanonicalRequestV1::FsReadAt {
                    file_offset: 0,
                    buffer_start: 0,
                    length: request_length,
                },
                outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadProgress(
                    crate::ReadProgressV1::ReadSome {
                        span: crate::BufferSpanV1 {
                            start: 0,
                            length: 4,
                        },
                        transferred: crate::TransferCountV1::new(4, 4).expect("4 <= effective 4"),
                    },
                )),
            }],
            terminal_exit: TerminalExitClass::NormalReturn,
            region_end: None,
        }
    }

    /// The gap the Architect found in `dec_3fz801fangyp`'s first review: the
    /// reply decoder alone can only prove `0 < count <= effective_request`
    /// (`TransferCountV1::new`'s own invariant, exercised by the first two
    /// mutations below); it cannot bound `effective_request` against the
    /// caller's own raw request length without `validate_transfer_request_
    /// bound` correlating the decoded request. `effective_request` is the
    /// last 8 bytes of this single-event trace's `ReadSome` payload,
    /// immediately before the KETRACE5 region-end tag, so mutating those
    /// bytes exercises exactly that field.
    #[test]
    fn wire_decoder_rejects_read_some_effective_request_zero_below_count_and_above_raw() {
        let encoded = encode_linked_effect_trace(&single_read_some_trace(8)).unwrap();
        assert!(
            decode_linked_effect_trace(&encoded).is_ok(),
            "baseline must be valid"
        );
        let tail = encoded.len() - 1 - 8;

        let mut effective_zero = encoded.clone();
        effective_zero[tail..tail + 8].copy_from_slice(&0u64.to_le_bytes());
        assert_eq!(
            decode_linked_effect_trace(&effective_zero),
            Err(EffectTraceWireError),
            "effective_request == 0"
        );

        let mut effective_below_count = encoded.clone();
        effective_below_count[tail..tail + 8].copy_from_slice(&3u64.to_le_bytes());
        assert_eq!(
            decode_linked_effect_trace(&effective_below_count),
            Err(EffectTraceWireError),
            "effective_request(3) < count(4)"
        );

        let mut effective_above_raw = encoded;
        effective_above_raw[tail..tail + 8].copy_from_slice(&9u64.to_le_bytes());
        assert_eq!(
            decode_linked_effect_trace(&effective_above_raw),
            Err(EffectTraceWireError),
            "effective_request(9) > raw request.length(8) — the fold-in fix"
        );
    }

    /// Boundary constraint 4 (`dec_1m6xdwjp2ttyn`): applies to both
    /// `ReadSome` and `Wrote`. Confirms the `effective_request > raw`
    /// correlation fix is symmetric, not `ReadSome`-only.
    #[test]
    fn wire_decoder_rejects_wrote_effective_request_above_raw_request() {
        let trace = LinkedEffectTrace {
            plan_hash: 7,
            target_abi_hash: [3; 32],
            host_effect_abi_hash: [5; 32],
            terminal_value: 0,
            terminal_error: None,
            effect_trace: vec![EffectEvent {
                sequence: 0,
                operation: HostOpV1::FsWriteAt,
                capability: None,
                resource_bindings: Vec::new(),
                request: CanonicalRequestV1::FsWriteAt {
                    file_offset: 0,
                    buffer_start: 0,
                    length: 8,
                },
                outcome: CanonicalOutcomeV1::Success(CanonicalReplyV1::WriteProgress(
                    crate::WriteProgressV1::Wrote(
                        crate::TransferCountV1::new(4, 4).expect("4 <= effective 4"),
                    ),
                )),
            }],
            terminal_exit: TerminalExitClass::NormalReturn,
            region_end: None,
        };
        let encoded = encode_linked_effect_trace(&trace).unwrap();
        assert!(
            decode_linked_effect_trace(&encoded).is_ok(),
            "baseline must be valid"
        );

        let mut effective_above_raw = encoded;
        let tail = effective_above_raw.len() - 1 - 8;
        effective_above_raw[tail..tail + 8].copy_from_slice(&9u64.to_le_bytes());
        assert_eq!(
            decode_linked_effect_trace(&effective_above_raw),
            Err(EffectTraceWireError),
            "effective_request(9) > raw request.length(8)"
        );
    }
}
