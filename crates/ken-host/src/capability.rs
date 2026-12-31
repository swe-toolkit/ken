//! Shared runtime capability representation and fail-closed FS gate.
//!
//! This is trusted Rust, exercised by both executors. It is not a Ken proof.

use std::{fmt, sync::Arc};

use crate::RootedHandle;

/// Checked filesystem-root spelling retained until executor initialization.
///
/// Resolution consumes the execution-start cwd handle once and produces the
/// ordinary handle-backed `FsScope`; no operation retains this specification.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FsRootSpec {
    Absolute(Vec<u8>),
    ExecutionStartCwd(Vec<u8>),
    EffectiveUserHome(Vec<u8>),
}

impl Default for FsRootSpec {
    fn default() -> Self {
        Self::ExecutionStartCwd(Vec::new())
    }
}

impl FsRootSpec {
    pub fn parse_declared(bytes: &[u8]) -> Option<Self> {
        if let Some(suffix) = bytes.strip_prefix(b"~/") {
            Some(Self::EffectiveUserHome(suffix.to_vec()))
        } else if let Some(suffix) = bytes.strip_prefix(b"./") {
            Some(Self::ExecutionStartCwd(suffix.to_vec()))
        } else if bytes == b"." {
            Some(Self::ExecutionStartCwd(Vec::new()))
        } else if bytes.starts_with(b"/") {
            Some(Self::Absolute(bytes.to_vec()))
        } else {
            None
        }
    }

    pub fn tag_v1(&self) -> u64 {
        match self {
            Self::Absolute(_) => 0,
            Self::ExecutionStartCwd(_) => 1,
            Self::EffectiveUserHome(_) => 2,
        }
    }

    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Absolute(bytes)
            | Self::ExecutionStartCwd(bytes)
            | Self::EffectiveUserHome(bytes) => bytes,
        }
    }
}

/// Exact startup failures while binding an effective-user home root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeRootResolutionFailureV1 {
    NoAccountRecord,
    AccountRecordTooLarge,
    AccountLookup(crate::IoErrorIdentityV1),
    InvalidAccountRecord,
    RootOpen(crate::IoErrorIdentityV1),
    ScopeEscape,
    SymlinkDenied,
}

impl fmt::Display for HomeRootResolutionFailureV1 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "effective-user home resolution failed: {self:?}")
    }
}

impl std::error::Error for HomeRootResolutionFailureV1 {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Authority(pub u8);

pub const AUTH_NO_ACCESS: Authority = Authority(0);
pub const AUTH_READ_ONLY: Authority = Authority(1);
pub const AUTH_FULL_ACCESS: Authority = Authority(2);

pub const fn authority_meet(left: Authority, right: Authority) -> Authority {
    Authority(if left.0 < right.0 { left.0 } else { right.0 })
}

pub const fn authority_flows_to(left: Authority, right: Authority) -> bool {
    left.0 <= right.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RightSet(u16);

impl RightSet {
    pub const NONE: Self = Self(0);
    pub const READ: Self = Self(1 << 0);
    pub const WRITE: Self = Self(1 << 1);
    pub const CREATE: Self = Self(1 << 2);
    pub const DELETE: Self = Self(1 << 3);
    pub const ENUMERATE: Self = Self(1 << 4);
    pub const METADATA: Self = Self(1 << 5);
    pub const CHANGE_MODE: Self = Self(1 << 6);
    /// Process execution is never implied by filesystem FullAccess.
    pub const EXECUTE: Self = Self(1 << 7);
    /// Permission to ask for another owner or group. Whether the process may
    /// give an entry away is the host's decision.
    pub const CHANGE_OWNER: Self = Self(1 << 8);
    /// Every right but `EXECUTE`.
    pub const ALL: Self = Self::READ
        .union(Self::WRITE)
        .union(Self::CREATE)
        .union(Self::DELETE)
        .union(Self::ENUMERATE)
        .union(Self::METADATA)
        .union(Self::CHANGE_MODE)
        .union(Self::CHANGE_OWNER);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub const fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
    pub const fn contains(self, right: Self) -> bool {
        self.0 & right.0 == right.0
    }
    pub const fn is_subset_of(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }
    pub const fn bits(self) -> u16 {
        self.0
    }
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits & Self::ALL.union(Self::EXECUTE).0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymlinkPolicy {
    NoFollow,
    FollowWithinScope,
}

#[derive(Clone)]
pub enum FsHandle {
    Posix(RootedHandle),
    Virtual(u64),
}

impl FsHandle {
    /// The handle, if it is one on the real file system.
    pub fn posix(&self) -> Option<RootedHandle> {
        match self {
            Self::Posix(handle) => Some(handle.clone()),
            Self::Virtual(_) => None,
        }
    }
}

impl fmt::Debug for FsHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Posix(handle) => formatter.debug_tuple("Posix").field(handle).finish(),
            Self::Virtual(id) => formatter.debug_tuple("Virtual").field(id).finish(),
        }
    }
}

impl PartialEq for FsHandle {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Posix(left), Self::Posix(right)) => left == right,
            (Self::Virtual(left), Self::Virtual(right)) => left == right,
            #[allow(unreachable_patterns)]
            _ => false,
        }
    }
}
impl Eq for FsHandle {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FsIdentity {
    Posix { device: u64, inode: u64 },
    Virtual(u64),
}

/// How a grant reads the names that a program gives (spec 38 §1.12.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsNames {
    /// From its root, which they cannot leave.
    FromRoot,
    /// As the system does: from `/`, or from the folder of the start. That is held
    /// from the start, or says why it could not be. Only
    /// `resolve_fs_root_spec_v1` makes this, for a declared root of `/`.
    WholeSystem {
        start: Result<FsHandle, crate::IoErrorIdentityV1>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsScope {
    pub rights: RightSet,
    pub root: FsHandle,
    pub names: FsNames,
    pub lineage: Vec<FsIdentity>,
    pub symlink: SymlinkPolicy,
    pub empty: bool,
}

impl FsScope {
    pub fn root(
        rights: RightSet,
        root: FsHandle,
        identity: FsIdentity,
        symlink: SymlinkPolicy,
    ) -> Self {
        Self {
            rights,
            root,
            names: FsNames::FromRoot,
            lineage: vec![identity],
            symlink,
            empty: false,
        }
    }
    pub fn child(
        &self,
        rights: RightSet,
        root: FsHandle,
        identity: FsIdentity,
        symlink: SymlinkPolicy,
    ) -> Self {
        let mut lineage = self.lineage.clone();
        lineage.push(identity);
        Self {
            rights,
            root,
            // Also at `/`: a child does not leave its root.
            names: FsNames::FromRoot,
            lineage,
            symlink,
            empty: self.empty,
        }
    }
}

pub const fn rights_for_authority(authority: Authority) -> RightSet {
    if authority.0 == AUTH_FULL_ACCESS.0 {
        RightSet::ALL
    } else if authority.0 == AUTH_READ_ONLY.0 {
        RightSet::READ
            .union(RightSet::ENUMERATE)
            .union(RightSet::METADATA)
    } else {
        RightSet::NONE
    }
}

/// The three address classes in a declared Net grant. `Inet` includes
/// loopback addresses; `Loopback` never includes wildcard or Unix addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NetClassV1 {
    Loopback,
    Inet,
    Unix,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NetScopeV1(u8);

impl NetScopeV1 {
    pub fn from_classes(classes: &[NetClassV1]) -> Self {
        let mut bits = 0;
        for class in classes {
            bits |= match class {
                NetClassV1::Loopback => 1,
                NetClassV1::Inet => 2,
                NetClassV1::Unix => 4,
            };
        }
        Self(bits)
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn from_bits_v1(bits: u64) -> Option<Self> {
        (bits <= 7).then_some(Self(bits as u8))
    }

    pub fn admits(self, address: &crate::SocketAddressV1) -> bool {
        match address {
            crate::SocketAddressV1::Unix { .. } => self.0 & 4 != 0,
            _ if address.is_loopback() => self.0 & 3 != 0,
            _ => self.0 & 2 != 0,
        }
    }
}

/// What one mint of a capability made. Copies of the capability share it and
/// two mints never do, so its address tells which mint a value comes from.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CapMint {
    effect: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cap {
    authority: Authority,
    mint: Arc<CapMint>,
    scope: FsScope,
    net: NetScopeV1,
    /// Spec 38 §1.13.3: the resolver table, or its load failure, fixed when
    /// the runner minted this capability. It travels with the declared Net
    /// scope: a fresh mint carries neither.
    resolver: Option<crate::ResolverGrantV1>,
}

impl Cap {
    pub fn mint(authority: Authority, effect: impl Into<String>) -> Self {
        Self::mint_scoped(
            authority,
            effect,
            FsScope::root(
                rights_for_authority(authority),
                FsHandle::Virtual(0),
                FsIdentity::Virtual(0),
                SymlinkPolicy::NoFollow,
            ),
        )
    }
    pub fn mint_scoped(authority: Authority, effect: impl Into<String>, scope: FsScope) -> Self {
        Self {
            authority,
            mint: Arc::new(CapMint {
                effect: effect.into(),
            }),
            scope,
            net: NetScopeV1::default(),
            resolver: None,
        }
    }
    /// Called only after checked Program admission proved `Process` plus FS
    /// `FullAccess`; existing FullAccess grants do not carry EXECUTE implicitly.
    pub fn with_declared_process_grant(mut self) -> Self {
        if self.authority == AUTH_FULL_ACCESS {
            self.scope.rights = self.scope.rights.union(RightSet::EXECUTE);
        }
        self
    }
    /// Only the runner calls this after checked Program admission.
    pub fn with_declared_net_grant(self, classes: &[NetClassV1]) -> Self {
        self.with_declared_net_scope(NetScopeV1::from_classes(classes))
    }
    pub fn with_declared_net_scope(mut self, scope: NetScopeV1) -> Self {
        self.net = scope;
        self
    }
    pub fn net_scope(&self) -> NetScopeV1 {
        self.net
    }
    /// Only the runner calls this, after checked Program admission proved a
    /// `Resolve` declaration. The grant is read once, before this call.
    pub fn with_declared_resolver(mut self, grant: crate::ResolverGrantV1) -> Self {
        self.resolver = Some(grant);
        self
    }
    pub fn resolver(&self) -> Option<&crate::ResolverGrantV1> {
        self.resolver.as_ref()
    }
    pub fn authority(&self) -> Authority {
        self.authority
    }
    pub fn effect(&self) -> &str {
        &self.mint.effect
    }
    pub(crate) fn mint_mark(&self) -> &Arc<CapMint> {
        &self.mint
    }
    pub fn scope(&self) -> &FsScope {
        &self.scope
    }
    /// The capability at a directory that was opened under this one (spec 38
    /// §1.14.3). Nothing else makes one capability from another at run time. It
    /// belongs to the same mint, and each part is at most that of `self`: the
    /// rights without `EXECUTE`, no link is followed, and no Net or resolver
    /// grant.
    pub(crate) fn at_directory(&self, root: FsHandle, identity: FsIdentity) -> Self {
        Self {
            authority: self.authority,
            mint: Arc::clone(&self.mint),
            scope: self.scope.child(
                self.scope.rights.intersect(RightSet::ALL),
                root,
                identity,
                SymlinkPolicy::NoFollow,
            ),
            net: NetScopeV1::default(),
            resolver: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsCapabilityOperation {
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
    /// Open a file that is there for writing.
    WriteExisting,
    /// Read the text of a link.
    ReadLink,
    CreateSymbolicLink,
    /// Give an entry a second name. The name passes on both the reading and the
    /// writing of the file, so the maker must hold both rights.
    CreateHardLink,
    /// Set the access and the modification time of an entry.
    SetTimes,
    /// Set the owner and the group of an entry.
    ChangeOwner,
}

impl FsCapabilityOperation {
    pub const fn required_right(self) -> RightSet {
        match self {
            Self::Read => RightSet::READ,
            Self::Write | Self::Append => RightSet::WRITE.union(RightSet::CREATE),
            Self::Metadata | Self::ReadLink => RightSet::METADATA,
            Self::Enumerate => RightSet::ENUMERATE,
            Self::CreateDirectory | Self::CreateSymbolicLink => RightSet::CREATE,
            Self::CreateHardLink => RightSet::READ
                .union(RightSet::WRITE)
                .union(RightSet::CREATE),
            Self::RemoveFile | Self::RemoveDirectory => RightSet::DELETE,
            Self::RenameSource | Self::RenameDestination => RightSet::WRITE.union(RightSet::DELETE),
            Self::ChangeMode => RightSet::CHANGE_MODE,
            Self::ChangeOwner => RightSet::CHANGE_OWNER,
            Self::SetLength | Self::Sync | Self::WriteExisting | Self::SetTimes => RightSet::WRITE,
            Self::Spawn => RightSet::EXECUTE,
        }
    }
    pub const fn resolves_parent(self) -> bool {
        matches!(
            self,
            Self::CreateDirectory
                | Self::RemoveFile
                | Self::RemoveDirectory
                | Self::RenameSource
                | Self::RenameDestination
                | Self::ReadLink
                | Self::CreateSymbolicLink
                | Self::CreateHardLink
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapabilityDenied {
    RightNotHeld {
        op: FsCapabilityOperation,
        held_rights: u16,
    },
    ScopeEscape,
    SymlinkDenied,
    AuthorityInsufficient,
    MalformedCapability,
}

/// The sole runtime FS capability gate used by interpreter and native lanes.
pub fn check_fs_capability(
    cap: &Cap,
    operation: FsCapabilityOperation,
    required_authority: Authority,
) -> Result<&FsScope, CapabilityDenied> {
    let scope = cap.scope();
    let right = operation.required_right();
    if !scope.rights.contains(right) {
        return Err(CapabilityDenied::RightNotHeld {
            op: operation,
            held_rights: scope.rights.bits(),
        });
    }
    if !authority_flows_to(required_authority, cap.authority()) {
        return Err(CapabilityDenied::AuthorityInsufficient);
    }
    if scope.empty {
        return Err(CapabilityDenied::ScopeEscape);
    }
    Ok(scope)
}
