//! Scripted execution host over the real rooted POSIX interpreter host.
//!
//! Canonical observations are produced by `ken-interp` at its actual dispatch
//! seam. This wrapper supplies ambient behavior, descriptor operations, action
//! counters, and an independent scenario assertion script only.

use std::collections::VecDeque;
use std::ffi::CStr;
use std::io;
use std::path::Path;

use ken_elaborator::capabilities::{self, Cap};
use ken_host::{
    AccountV1, CreatePolicyV1, GroupAccountV1, HostOpV1, IoErrorIdentityV1, NicenessV1,
    ProcessIdentityV1, SystemNamesV1, SystemProcessorsV1, UserAccountV1,
};
use ken_interp::{
    CapabilityDenied, ConsoleStream, FsOpKind, FsTarget, HostCreatePolicy, HostFileMetadata,
    HostHandler, HostRead, PosixHost, Resolution, ResolveError,
};
use num_bigint::BigInt;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AmbientScript {
    pub stdin: Vec<u8>,
    pub stdin_is_terminal: bool,
    pub stdout_is_terminal: bool,
    pub stderr_is_terminal: bool,
    pub wall_clock_nanoseconds: Vec<BigInt>,
    /// Use the same real wall clock as the production native lane. Kept
    /// explicit so an accidentally unscripted deterministic fixture still
    /// fails loudly rather than acquiring nondeterminism.
    pub use_real_wall_clock: bool,
    pub monotonic_clock_nanoseconds: Vec<BigInt>,
    pub entropy_bytes: Vec<Vec<u8>>,
    /// The answers to the questions about the system (spec 38 §1.17), one for
    /// each call. The scenario states them, so a recorded run does not depend on
    /// the machine. An account that is asked for by its number or by its name
    /// gets the next answer about a user or about a group.
    pub system_names: Vec<SystemNamesV1>,
    pub system_processors: Vec<SystemProcessorsV1>,
    pub process_identities: Vec<ProcessIdentityV1>,
    pub user_accounts: Vec<Option<UserAccountV1>>,
    pub group_accounts: Vec<Option<GroupAccountV1>>,
    pub user_groups: Vec<Option<Vec<u32>>>,
    pub nicenesses: Vec<NicenessV1>,
    pub use_real_monotonic_clock: bool,
    pub use_real_sleep: bool,
    pub use_real_entropy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExpectedFsEffect {
    ReadFile {
        path: Vec<u8>,
    },
    WriteFile {
        path: Vec<u8>,
        create_policy: CreatePolicyV1,
        bytes: Vec<u8>,
    },
    AppendFile {
        path: Vec<u8>,
        bytes: Vec<u8>,
    },
    Metadata {
        path: Vec<u8>,
    },
    ReadLink {
        path: Vec<u8>,
    },
    CreateSymbolicLink {
        text: Vec<u8>,
        path: Vec<u8>,
    },
    CreateHardLink {
        existing: Vec<u8>,
        path: Vec<u8>,
    },
    CreateDirectory {
        path: Vec<u8>,
        private: bool,
    },
    RemoveFile {
        path: Vec<u8>,
    },
    RemoveDirectory {
        path: Vec<u8>,
        recursive: bool,
    },
    Rename {
        source: Vec<u8>,
        destination: Vec<u8>,
    },
    ChangeMode {
        path: Vec<u8>,
        mode: u16,
    },
    SetTimes {
        path: Vec<u8>,
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
        entry: bool,
    },
    ChangeOwner {
        path: Vec<u8>,
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
        entry: bool,
    },
}

impl ExpectedFsEffect {
    fn operation(&self) -> HostOpV1 {
        match self {
            Self::ReadFile { .. } => HostOpV1::FsReadFile,
            Self::WriteFile { .. } => HostOpV1::FsWriteFile,
            Self::AppendFile { .. } => HostOpV1::FsAppendFile,
            Self::Metadata { .. } => HostOpV1::FsMetadata,
            Self::ReadLink { .. } => HostOpV1::FsReadLink,
            Self::CreateSymbolicLink { .. } => HostOpV1::FsCreateSymbolicLink,
            Self::CreateHardLink { .. } => HostOpV1::FsCreateHardLink,
            Self::CreateDirectory { .. } => HostOpV1::FsCreateDirectory,
            Self::RemoveFile { .. } => HostOpV1::FsRemoveFile,
            Self::RemoveDirectory { .. } => HostOpV1::FsRemoveDirectory,
            Self::Rename { .. } => HostOpV1::FsRename,
            Self::ChangeMode { .. } => HostOpV1::FsChangeMode,
            Self::SetTimes { .. } => HostOpV1::FsSetTimes,
            Self::ChangeOwner { .. } => HostOpV1::FsChangeOwner,
        }
    }

    /// The path that a resolution for `operation` must name, and whether it is
    /// the last one. `second` says that the effect has resolved a path before.
    fn resolution(&self, operation: FsOpKind, second: bool) -> Option<(&[u8], bool)> {
        match (self, operation) {
            (Self::CreateHardLink { existing, path }, FsOpKind::CreateHardLink) => {
                Some(if second { (path, true) } else { (existing, false) })
            }
            (Self::ReadFile { path }, FsOpKind::Read)
            | (Self::WriteFile { path, .. }, FsOpKind::Write)
            | (Self::AppendFile { path, .. }, FsOpKind::Append)
            | (Self::Metadata { path }, FsOpKind::Metadata)
            | (Self::ReadLink { path }, FsOpKind::ReadLink)
            | (Self::CreateSymbolicLink { path, .. }, FsOpKind::CreateSymbolicLink)
            | (Self::CreateDirectory { path, .. }, FsOpKind::CreateDirectory)
            | (Self::RemoveFile { path }, FsOpKind::RemoveFile)
            | (Self::RemoveDirectory { path, .. }, FsOpKind::RemoveDirectory)
            | (Self::SetTimes { path, .. }, FsOpKind::SetTimes)
            | (Self::ChangeOwner { path, .. }, FsOpKind::ChangeOwner)
            | (Self::ChangeMode { path, .. }, FsOpKind::ChangeMode) => {
                Some((path, true))
            }
            (Self::Rename { source, .. }, FsOpKind::RenameSource) => {
                Some((source, false))
            }
            (Self::Rename { destination, .. }, FsOpKind::RenameDestination) => {
                Some((destination, true))
            }
            _ => None,
        }
    }

    /// Whether the scenario's spelling of the path resolved for `operation`
    /// requires a directory leaf. Derived here from the expected spelling,
    /// independently of the interpreter's splitter: a path whose final
    /// `/`-separated piece is empty or `.` requires one. Each rename side
    /// carries its own spelling's bit.
    fn expected_directory_leaf(&self, operation: FsOpKind, second: bool) -> bool {
        self.resolution(operation, second).is_some_and(|(path, _)| {
            matches!(path.rsplit(|byte| *byte == b'/').next(), Some([] | [b'.']))
        })
    }
}

pub struct ScriptedPosixHost {
    inner: PosixHost,
    scoped_cap: Option<(capabilities::Authority, Cap)>,
    stdin: VecDeque<u8>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    terminals: [bool; 3],
    wall_clock_nanoseconds: VecDeque<BigInt>,
    wall_clock_is_scripted: bool,
    use_real_wall_clock: bool,
    monotonic_clock_nanoseconds: VecDeque<BigInt>,
    entropy_bytes: VecDeque<Vec<u8>>,
    system_names: VecDeque<SystemNamesV1>,
    system_processors: VecDeque<SystemProcessorsV1>,
    process_identities: VecDeque<ProcessIdentityV1>,
    user_accounts: VecDeque<Option<UserAccountV1>>,
    group_accounts: VecDeque<Option<GroupAccountV1>>,
    user_groups: VecDeque<Option<Vec<u32>>>,
    nicenesses: VecDeque<NicenessV1>,
    use_real_monotonic_clock: bool,
    use_real_sleep: bool,
    use_real_entropy: bool,
    sleep_deadlines: Vec<BigInt>,
    denials: Vec<CapabilityDenied>,
    fs_actions_after_resolve: u64,
    expected_fs: VecDeque<ExpectedFsEffect>,
    pending_fs: Option<ExpectedFsEffect>,
    /// Whether the front effect has resolved the first of its two paths.
    first_path_resolved: bool,
    assertion_error: Option<String>,
}

impl ScriptedPosixHost {
    pub fn new_at(root: impl AsRef<Path>, script: AmbientScript) -> Self {
        let wall_clock_is_scripted = !script.wall_clock_nanoseconds.is_empty();
        Self {
            inner: PosixHost::new_at(root),
            scoped_cap: None,
            stdin: script.stdin.into(),
            stdout: Vec::new(),
            stderr: Vec::new(),
            terminals: [
                script.stdin_is_terminal,
                script.stdout_is_terminal,
                script.stderr_is_terminal,
            ],
            wall_clock_nanoseconds: script.wall_clock_nanoseconds.into(),
            wall_clock_is_scripted,
            use_real_wall_clock: script.use_real_wall_clock,
            monotonic_clock_nanoseconds: script.monotonic_clock_nanoseconds.into(),
            entropy_bytes: script.entropy_bytes.into(),
            system_names: script.system_names.into(),
            system_processors: script.system_processors.into(),
            process_identities: script.process_identities.into(),
            user_accounts: script.user_accounts.into(),
            group_accounts: script.group_accounts.into(),
            user_groups: script.user_groups.into(),
            nicenesses: script.nicenesses.into(),
            use_real_monotonic_clock: script.use_real_monotonic_clock,
            use_real_sleep: script.use_real_sleep,
            use_real_entropy: script.use_real_entropy,
            sleep_deadlines: Vec::new(),
            denials: Vec::new(),
            fs_actions_after_resolve: 0,
            expected_fs: VecDeque::new(),
            pending_fs: None,
            first_path_resolved: false,
            assertion_error: None,
        }
    }

    pub fn new_scoped(
        root: impl AsRef<Path>,
        script: AmbientScript,
        authority: capabilities::Authority,
        relative_root: &[u8],
        rights: capabilities::RightSet,
        symlink: capabilities::SymlinkPolicy,
        expected_fs: Vec<ExpectedFsEffect>,
    ) -> io::Result<Self> {
        let mut host = Self::new_at(root, script);
        let cap = host
            .inner
            .mint_scoped_fs_cap(authority, relative_root, rights, symlink)?;
        host.scoped_cap = Some((authority, cap));
        host.expected_fs = expected_fs.into();
        Ok(host)
    }

    pub fn stdout(&self) -> &[u8] {
        &self.stdout
    }

    pub fn stderr(&self) -> &[u8] {
        &self.stderr
    }

    pub fn denials(&self) -> &[CapabilityDenied] {
        &self.denials
    }

    pub fn fs_actions_after_resolve(&self) -> u64 {
        self.fs_actions_after_resolve
    }

    /// Completes the independent execution script assertion. No value from
    /// this script enters `EffectObservation`.
    pub fn finish_assertions(&self) -> Result<(), String> {
        if let Some(error) = &self.assertion_error {
            return Err(error.clone());
        }
        if self.pending_fs.is_some() || !self.expected_fs.is_empty() {
            return Err(format!(
                "interpreter did not consume the scenario FS assertion script: pending={:?}, remaining={:?}",
                self.pending_fs, self.expected_fs
            ));
        }
        Ok(())
    }

    fn fail_assertion(&mut self, message: impl Into<String>) {
        if self.assertion_error.is_none() {
            self.assertion_error = Some(message.into());
        }
    }

    /// An unscripted fact is a mistake in the scenario: the run fails at its end
    /// and the program gets an error, never a value of this machine.
    fn scripted_fact<T>(
        &mut self,
        operation: HostOpV1,
        fact: Option<T>,
    ) -> Result<T, IoErrorIdentityV1> {
        fact.ok_or_else(|| {
            self.fail_assertion(format!("{operation:?} requires an explicit scripted response"));
            IoErrorIdentityV1::Unsupported
        })
    }

    fn take_pending(&mut self, operation: HostOpV1) -> Option<ExpectedFsEffect> {
        let expected = self.pending_fs.take();
        if expected.as_ref().map(ExpectedFsEffect::operation) != Some(operation) {
            self.fail_assertion(format!(
                "unexpected interpreter FS leaf {operation:?}; pending={expected:?}"
            ));
            None
        } else {
            expected
        }
    }
}

impl HostHandler for ScriptedPosixHost {
    type Handle = <PosixHost as HostHandler>::Handle;

    fn mint_fs_cap(&self, authority: capabilities::Authority) -> Cap {
        match &self.scoped_cap {
            Some((expected, cap)) if *expected == authority => cap.clone(),
            _ => self.inner.mint_fs_cap(authority),
        }
    }

    fn mint_fs_cap_for_root(
        &self,
        authority: capabilities::Authority,
        root: &capabilities::FsRootSpec,
        symlink: capabilities::SymlinkPolicy,
        effective_uid: ken_host::EffectiveUidSnapshotV1,
    ) -> io::Result<Cap> {
        match &self.scoped_cap {
            Some((expected, cap))
                if *expected == authority
                    && root == &capabilities::FsRootSpec::default()
                    && cap.scope().symlink == symlink =>
            {
                Ok(cap.clone())
            }
            _ => self
                .inner
                .mint_fs_cap_for_root(authority, root, symlink, effective_uid),
        }
    }

    fn console_read(&mut self, stream: ConsoleStream, limit: usize) -> io::Result<HostRead> {
        if stream != ConsoleStream::Stdin {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stream is not readable",
            ));
        }
        if limit == 0 {
            return Ok(HostRead::Chunk(Vec::new()));
        }
        if self.stdin.is_empty() {
            return Ok(HostRead::Eof);
        }
        let count = limit.min(self.stdin.len());
        Ok(HostRead::Chunk(self.stdin.drain(..count).collect()))
    }

    fn console_write(&mut self, stream: ConsoleStream, bytes: &[u8]) -> io::Result<()> {
        match stream {
            ConsoleStream::Stdout => self.stdout.extend_from_slice(bytes),
            ConsoleStream::Stderr => self.stderr.extend_from_slice(bytes),
            ConsoleStream::Stdin => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "stream is not writable",
                ));
            }
        }
        Ok(())
    }

    fn console_flush(&mut self, stream: ConsoleStream) -> io::Result<()> {
        match stream {
            ConsoleStream::Stdout | ConsoleStream::Stderr => Ok(()),
            ConsoleStream::Stdin => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stream is not writable",
            )),
        }
    }

    fn console_is_terminal(&mut self, stream: ConsoleStream) -> bool {
        self.terminals[stream_index(stream)]
    }

    fn clock_wall_now(&mut self) -> BigInt {
        if self.wall_clock_is_scripted {
            self.wall_clock_nanoseconds
                .pop_front()
                .expect("PX6 scripted Clock.WallNow responses were exhausted")
        } else if self.use_real_wall_clock {
            self.inner.clock_wall_now()
        } else {
            panic!(
                "PX6 Clock.WallNow requires an explicit scripted response or \
                 explicit real-clock response"
            )
        }
    }

    fn clock_monotonic_now(&mut self) -> BigInt {
        if self.use_real_monotonic_clock {
            return BigInt::from(ken_host::monotonic_nanoseconds_v1());
        }
        self.monotonic_clock_nanoseconds
            .pop_front()
            .expect("PX6 Clock.MonotonicNow requires an explicit scripted response")
    }

    fn clock_sleep_until(&mut self, deadline: BigInt) {
        if self.use_real_sleep {
            ken_host::sleep_until_monotonic_v1(
                u64::try_from(&deadline).expect("the dispatcher decoded a u64 deadline"),
            );
        }
        self.sleep_deadlines.push(deadline);
    }

    fn entropy_random_bytes(&mut self, count: u64) -> std::io::Result<Vec<u8>> {
        if self.use_real_entropy {
            return ken_host::kernel_entropy_v1(count)
                .map_err(|_| std::io::ErrorKind::Unsupported.into());
        }
        // Scripted, like every other source here: an unscripted read is a
        // test authoring error, never an invented value.
        self.entropy_bytes.pop_front().ok_or_else(|| {
            std::io::Error::other(
                "ABI-S3 Entropy.RandomBytes requires an explicit scripted response",
            )
        })
    }

    fn system_names(&mut self) -> Result<SystemNamesV1, IoErrorIdentityV1> {
        let fact = self.system_names.pop_front();
        self.scripted_fact(HostOpV1::SystemNames, fact)
    }

    fn system_processors(&mut self) -> Result<SystemProcessorsV1, IoErrorIdentityV1> {
        let fact = self.system_processors.pop_front();
        self.scripted_fact(HostOpV1::SystemProcessors, fact)
    }

    fn process_identity(&mut self) -> Result<ProcessIdentityV1, IoErrorIdentityV1> {
        let fact = self.process_identities.pop_front();
        self.scripted_fact(HostOpV1::SystemIdentity, fact)
    }

    fn user_account(
        &mut self,
        _account: &AccountV1,
    ) -> Result<Option<UserAccountV1>, IoErrorIdentityV1> {
        let fact = self.user_accounts.pop_front();
        self.scripted_fact(HostOpV1::SystemUser, fact)
    }

    fn group_account(
        &mut self,
        _account: &AccountV1,
    ) -> Result<Option<GroupAccountV1>, IoErrorIdentityV1> {
        let fact = self.group_accounts.pop_front();
        self.scripted_fact(HostOpV1::SystemGroup, fact)
    }

    fn user_groups(&mut self, _name: &CStr) -> Result<Option<Vec<u32>>, IoErrorIdentityV1> {
        let fact = self.user_groups.pop_front();
        self.scripted_fact(HostOpV1::SystemUserGroups, fact)
    }

    fn niceness(&mut self) -> Result<NicenessV1, IoErrorIdentityV1> {
        let fact = self.nicenesses.pop_front();
        self.scripted_fact(HostOpV1::SystemNiceness, fact)
    }

    fn fs_denied(&mut self, denial: CapabilityDenied) {
        self.denials.push(denial.clone());
        if self.expected_fs.pop_front().is_none() {
            self.fail_assertion(format!("unexpected FS denial: {denial:?}"));
        }
    }

    fn fs_after_resolve(&mut self) {
        self.fs_actions_after_resolve += 1;
    }

    fn fs_resolve(
        &mut self,
        root: &capabilities::FsHandle,
        target: &FsTarget,
        op: FsOpKind,
        last: ken_host::LastLinkV1,
        symlink: capabilities::SymlinkPolicy,
    ) -> Result<Resolution<Self::Handle>, ResolveError> {
        let components: Vec<Vec<u8>> = target
            .steps
            .iter()
            .map(|step| match step {
                ken_host::StepV1::Name(name) => name.clone(),
                ken_host::StepV1::Up => b"..".to_vec(),
            })
            .collect();
        let expected = self.expected_fs.front().cloned();
        let mut completes_expected = true;
        let second = std::mem::take(&mut self.first_path_resolved);
        if let Some(
            ExpectedFsEffect::SetTimes { entry, .. } | ExpectedFsEffect::ChangeOwner { entry, .. },
        ) = &expected
        {
            if ken_host::LastLinkV1::of_change(*entry) != last {
                self.fail_assertion(format!(
                    "interpreter FS change of an entry takes a last link otherwise: \
                     expected={expected:?}, last={last:?}"
                ));
            }
        }
        if let Some(expected) = &expected {
            if let Some((expected_path, completes)) = expected.resolution(op, second) {
                completes_expected = completes;
                let expected_components = expected_path
                    .split(|byte| *byte == b'/')
                    .filter(|part| !part.is_empty() && *part != b".")
                    .map(ToOwned::to_owned)
                    .collect::<Vec<_>>();
                let expected_directory_leaf = expected.expected_directory_leaf(op, second);
                if expected_components != components
                    || expected_directory_leaf != target.directory_leaf()
                {
                    self.fail_assertion(format!(
                        "interpreter FS resolution diverged: expected={expected:?}, \
                         op={op:?}, components={components:?}, \
                         directory_leaf={} (expected {expected_directory_leaf})",
                        target.directory_leaf()
                    ));
                }
            } else {
                self.fail_assertion(format!(
                    "interpreter FS resolution kind diverged: expected={expected:?}, op={op:?}"
                ));
            }
        } else {
            self.fail_assertion(format!(
                "interpreter performed unplanned FS resolution: op={op:?}, components={components:?}"
            ));
        }
        let result = self.inner.fs_resolve(root, target, op, last, symlink);
        match &result {
            Ok(_) if completes_expected => {
                self.pending_fs = self.expected_fs.pop_front();
            }
            Ok(_) => self.first_path_resolved = true,
            Err(ResolveError::Io(_)) => {
                self.expected_fs.pop_front();
            }
            Err(ResolveError::Denied(_)) => {}
        }
        result
    }

    fn fs_read_at(&mut self, handle: &Self::Handle) -> io::Result<Vec<u8>> {
        self.take_pending(HostOpV1::FsReadFile);
        self.inner.fs_read_at(handle)
    }

    fn fs_write_at(
        &mut self,
        handle: &Self::Handle,
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsWriteFile);
        verify_write_assertion(self, expected.as_ref(), policy, bytes);
        self.inner.fs_write_at(handle, policy, bytes)
    }

    fn fs_create_file_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsWriteFile);
        verify_write_assertion(self, expected.as_ref(), policy, bytes);
        self.inner.fs_create_file_at(parent, leaf, policy, bytes)
    }

    fn fs_append_at(&mut self, handle: &Self::Handle, bytes: &[u8]) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsAppendFile);
        verify_append_assertion(self, expected.as_ref(), bytes);
        self.inner.fs_append_at(handle, bytes)
    }

    fn fs_create_append_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        bytes: &[u8],
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsAppendFile);
        verify_append_assertion(self, expected.as_ref(), bytes);
        self.inner.fs_create_append_at(parent, leaf, bytes)
    }

    fn fs_metadata_at(&mut self, handle: &Self::Handle) -> io::Result<HostFileMetadata> {
        self.take_pending(HostOpV1::FsMetadata);
        self.inner.fs_metadata_at(handle)
    }

    fn fs_read_link_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<Vec<u8>> {
        self.take_pending(HostOpV1::FsReadLink);
        self.inner.fs_read_link_at(parent, leaf)
    }

    fn fs_create_symbolic_link_at(
        &mut self,
        text: &[u8],
        parent: &Self::Handle,
        leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsCreateSymbolicLink);
        if !matches!(
            &expected,
            Some(ExpectedFsEffect::CreateSymbolicLink { text: expected, .. }) if expected == text
        ) {
            self.fail_assertion(format!(
                "interpreter FS link text diverged: expected={expected:?}, text={text:?}"
            ));
        }
        self.inner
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
        let expected = self.take_pending(HostOpV1::FsCreateHardLink);
        let sides = match &expected {
            Some(ExpectedFsEffect::CreateHardLink { existing, path }) => Some((existing, path)),
            _ => None,
        };
        verify_two_leaves(self, sides, from_leaf, to_leaf, &expected);
        self.inner
            .fs_create_hard_link_at(from_parent, from_leaf, to_parent, to_leaf, directory_leaf)
    }

    fn fs_create_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        private: bool,
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsCreateDirectory);
        if !matches!(expected, Some(ExpectedFsEffect::CreateDirectory { private: expected, .. }) if expected == private)
        {
            self.fail_assertion(format!(
                "interpreter FS create directory payload diverged: expected={expected:?}, private={private}"
            ));
        }
        self.inner.fs_create_directory_at(parent, leaf, private)
    }

    fn fs_remove_file_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        self.take_pending(HostOpV1::FsRemoveFile);
        self.inner.fs_remove_file_at(parent, leaf)
    }

    fn fs_remove_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        recursive: bool,
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsRemoveDirectory);
        if !matches!(
            expected,
            Some(ExpectedFsEffect::RemoveDirectory {
                recursive: expected,
                ..
            }) if expected == recursive
        ) {
            self.fail_assertion(format!(
                "interpreter FS remove-directory flag diverged: expected={expected:?}, \
                 recursive={recursive}"
            ));
        }
        self.inner.fs_remove_directory_at(parent, leaf, recursive)
    }

    fn fs_rename_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsRename);
        let sides = match &expected {
            Some(ExpectedFsEffect::Rename {
                source,
                destination,
            }) => Some((source, destination)),
            _ => None,
        };
        verify_two_leaves(self, sides, from_leaf, to_leaf, &expected);
        self.inner
            .fs_rename_at(from_parent, from_leaf, to_parent, to_leaf)
    }

    fn fs_probe_directory_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        self.inner.fs_probe_directory_at(parent, leaf)
    }

    fn fs_change_mode_at(&mut self, handle: &Self::Handle, mode: u16) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsChangeMode);
        if !matches!(expected, Some(ExpectedFsEffect::ChangeMode { mode: expected, .. }) if expected == mode)
        {
            self.fail_assertion(format!(
                "interpreter FS chmod payload diverged: expected={expected:?}, mode={mode:o}"
            ));
        }
        self.inner.fs_change_mode_at(handle, mode)
    }

    fn fs_set_times_at(
        &mut self,
        handle: &Self::Handle,
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsSetTimes);
        if !matches!(
            expected,
            Some(ExpectedFsEffect::SetTimes { accessed: first, modified: second, .. })
                if first == accessed && second == modified
        ) {
            self.fail_assertion(format!(
                "interpreter FS set times payload diverged: expected={expected:?}, \
                 accessed={accessed:?}, modified={modified:?}"
            ));
        }
        self.inner.fs_set_times_at(handle, accessed, modified)
    }

    fn fs_change_owner_at(
        &mut self,
        handle: &Self::Handle,
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
    ) -> io::Result<()> {
        let expected = self.take_pending(HostOpV1::FsChangeOwner);
        if !matches!(
            expected,
            Some(ExpectedFsEffect::ChangeOwner { owner: first, group: second, .. })
                if first == owner && second == group
        ) {
            self.fail_assertion(format!(
                "interpreter FS change owner payload diverged: expected={expected:?}, \
                 owner={owner:?}, group={group:?}"
            ));
        }
        self.inner.fs_change_owner_at(handle, owner, group)
    }
}

fn verify_write_assertion(
    host: &mut ScriptedPosixHost,
    expected: Option<&ExpectedFsEffect>,
    policy: HostCreatePolicy,
    bytes: &[u8],
) {
    let expected_policy = match policy {
        HostCreatePolicy::CreateNew => CreatePolicyV1::CreateNew,
        HostCreatePolicy::CreateOrTruncate => CreatePolicyV1::CreateOrTruncate,
        HostCreatePolicy::CreateOrKeep => CreatePolicyV1::CreateOrKeep,
        HostCreatePolicy::CreateNewPrivate => CreatePolicyV1::CreateNewPrivate,
    };
    if !matches!(
        expected,
        Some(ExpectedFsEffect::WriteFile { create_policy, bytes: expected_bytes, .. })
            if *create_policy == expected_policy && expected_bytes == bytes
    ) {
        host.fail_assertion(format!(
            "interpreter FS write payload diverged: expected={expected:?}, policy={policy:?}, bytes={bytes:?}"
        ));
    }
}

fn verify_append_assertion(
    host: &mut ScriptedPosixHost,
    expected: Option<&ExpectedFsEffect>,
    bytes: &[u8],
) {
    if !matches!(
        expected,
        Some(ExpectedFsEffect::AppendFile { bytes: expected_bytes, .. })
            if expected_bytes == bytes
    ) {
        host.fail_assertion(format!(
            "interpreter FS append payload diverged: expected={expected:?}, \
             bytes={bytes:?}"
        ));
    }
}

/// Checks the names of an operation on two paths.
fn verify_two_leaves(
    host: &mut ScriptedPosixHost,
    sides: Option<(&Vec<u8>, &Vec<u8>)>,
    from_leaf: &[u8],
    to_leaf: &[u8],
    expected: &Option<ExpectedFsEffect>,
) {
    // The leaf a spelling names is its last component; an empty or `.`
    // piece (a trailing `/` or `/.`) names no entry.
    fn named_leaf(path: &[u8]) -> Option<&[u8]> {
        path.rsplit(|byte| *byte == b'/')
            .find(|part| !part.is_empty() && *part != b".")
    }
    let matches = sides.is_some_and(|(from, to)| {
        named_leaf(from) == Some(from_leaf) && named_leaf(to) == Some(to_leaf)
    });
    if !matches {
        host.fail_assertion(format!(
            "interpreter FS names diverged: expected={expected:?}, \
             from_leaf={from_leaf:?}, to_leaf={to_leaf:?}"
        ));
    }
}

fn stream_index(stream: ConsoleStream) -> usize {
    match stream {
        ConsoleStream::Stdin => 0,
        ConsoleStream::Stdout => 1,
        ConsoleStream::Stderr => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TwinRealRoots;
    use ken_interp::FsLeafSuffix;

    #[test]
    fn scripted_console_is_execution_only() {
        let roots = TwinRealRoots::create(&[]).expect("roots");
        let mut host = ScriptedPosixHost::new_at(
            roots.interpreter(),
            AmbientScript {
                stdin: vec![0xff, b'a', 0],
                ..AmbientScript::default()
            },
        );
        assert_eq!(
            host.console_read(ConsoleStream::Stdin, 2).expect("read"),
            HostRead::Chunk(vec![0xff, b'a'])
        );
        host.console_write(ConsoleStream::Stdout, &[0, 0xfe])
            .expect("stdout");
        assert_eq!(host.stdout(), &[0, 0xfe]);
        host.finish_assertions().expect("empty assertion script");
    }

    /// Promise class: durable invariant (spec 36 section 2.1).
    ///
    /// MEASURED: a write of one octet, a write of none and a flush, on each
    /// stream. CLAIMED: the scripted host answers standard input as the hosts
    /// of the two lanes do. THE GAP: the lanes themselves have their own row.
    #[test]
    fn standard_input_takes_no_write_and_no_flush() {
        let roots = TwinRealRoots::create(&[]).expect("roots");
        let mut host = ScriptedPosixHost::new_at(roots.interpreter(), AmbientScript::default());
        for (stream, answer) in [
            (ConsoleStream::Stdin, Err(io::ErrorKind::Unsupported)),
            (ConsoleStream::Stdout, Ok(())),
            (ConsoleStream::Stderr, Ok(())),
        ] {
            let answers = [
                host.console_write(stream, b"x"),
                host.console_write(stream, b""),
                host.console_flush(stream),
            ];
            let answers = answers.map(|found| found.map_err(|error| error.kind()));
            assert_eq!(answers, [answer; 3], "{stream:?}");
        }
    }

    #[test]
    #[should_panic(expected = "explicit scripted response")]
    fn unscripted_clock_read_fails_loudly() {
        let roots = TwinRealRoots::create(&[]).expect("roots");
        let mut host = ScriptedPosixHost::new_at(roots.interpreter(), AmbientScript::default());
        let _ = host.clock_wall_now();
    }

    /// Promise class: durable invariant (spec 38 §1.17).
    ///
    /// MEASURED: two different answers stated for each of the four facts of the
    /// system and each of the three account look-ups, asked for in order, and then
    /// one more for each look-up and one fact. CLAIMED: a scenario gets
    /// the answers it states and never a fact of this machine; one that it did
    /// not state fails the run. THE GAP: the native lane asks the real system.
    #[test]
    fn the_facts_of_the_system_are_the_stated_ones() {
        let names = |node: &[u8]| SystemNamesV1 {
            system: b"S".to_vec(),
            node: node.to_vec(),
            release: b"R".to_vec(),
            version: b"V".to_vec(),
            machine: b"M".to_vec(),
        };
        let processors = |usable| SystemProcessorsV1 { usable, installed: 1000 };
        let identity = |effective_user| ProcessIdentityV1 {
            real_user: 1,
            effective_user,
            real_group: 3,
            effective_group: 4,
            groups: vec![5],
        };
        let user = || UserAccountV1 { name: b"u".to_vec(), user: 1, group: 2 };
        let group = || GroupAccountV1 { name: b"g".to_vec(), group: 2 };
        let niceness = |number| NicenessV1::new(number).unwrap();
        let one = AccountV1::Number(1);
        let roots = TwinRealRoots::create(&[]).expect("roots");
        let mut host = ScriptedPosixHost::new_at(
            roots.interpreter(),
            AmbientScript {
                system_names: vec![names(b"a"), names(b"b")],
                system_processors: vec![processors(7), processors(8)],
                process_identities: vec![identity(9), identity(10)],
                user_accounts: vec![Some(user()), None],
                group_accounts: vec![None, Some(group())],
                user_groups: vec![Some(vec![6, 5]), None],
                nicenesses: vec![niceness(-1), niceness(6)],
                ..AmbientScript::default()
            },
        );
        assert_eq!([host.system_names(), host.system_names()], [Ok(names(b"a")), Ok(names(b"b"))]);
        assert_eq!(
            [host.system_processors(), host.system_processors()],
            [Ok(processors(7)), Ok(processors(8))]
        );
        assert_eq!(
            [host.process_identity(), host.process_identity()],
            [Ok(identity(9)), Ok(identity(10))]
        );
        assert_eq!([host.user_account(&one), host.user_account(&one)], [Ok(Some(user())), Ok(None)]);
        assert_eq!(
            [host.group_account(&one), host.group_account(&one)],
            [Ok(None), Ok(Some(group()))]
        );
        assert_eq!([host.user_groups(c"u"), host.user_groups(c"u")], [Ok(Some(vec![6, 5])), Ok(None)]);
        assert_eq!([host.niceness(), host.niceness()], [Ok(niceness(-1)), Ok(niceness(6))]);
        host.finish_assertions().expect("every fact was stated");

        assert_eq!(host.user_account(&one), Err(IoErrorIdentityV1::Unsupported));
        assert_eq!(host.group_account(&one), Err(IoErrorIdentityV1::Unsupported));
        assert_eq!(host.user_groups(c"u"), Err(IoErrorIdentityV1::Unsupported));
        assert_eq!(host.niceness(), Err(IoErrorIdentityV1::Unsupported));
        assert_eq!(host.system_names(), Err(IoErrorIdentityV1::Unsupported));
        let failed = host.finish_assertions().expect_err("these were not");
        assert!(failed.contains("SystemUser"), "{failed}");
    }

    /// Promise class: durable invariant (the scenario assertion compares the
    /// whole resolution target, including the directory-leaf bit).
    ///
    /// MEASURED: with one expected FS effect, `fs_resolve` records a
    /// divergence exactly when the interpreter's target differs from the
    /// expected spelling in its directory-leaf bit: expected `x` with actual
    /// `x/` and expected `x/` with actual `x` diverge; equal spellings do
    /// not. For a rename of `d` to `moved/`, the source target matches
    /// without the bit and diverges with it: each side carries its own.
    /// CLAIMED: the scripted host no longer accepts `x/` where a scenario
    /// expects `x`, or the reverse.
    /// THE GAP: only the read and rename-source resolutions are exercised.
    #[test]
    fn expected_path_assertion_distinguishes_a_directory_leaf() {
        let check = |expected: ExpectedFsEffect, actual: FsTarget, op: FsOpKind| {
            let roots = TwinRealRoots::create(&[]).expect("roots");
            std::fs::write(roots.interpreter().join("x"), b"keep").unwrap();
            std::fs::create_dir(roots.interpreter().join("d")).unwrap();
            let mut host = ScriptedPosixHost::new_scoped(
                roots.interpreter(),
                AmbientScript::default(),
                capabilities::AUTH_FULL_ACCESS,
                b"",
                capabilities::RightSet::ALL,
                capabilities::SymlinkPolicy::NoFollow,
                vec![expected],
            )
            .expect("scoped host");
            let root = host
                .mint_fs_cap(capabilities::AUTH_FULL_ACCESS)
                .scope()
                .root
                .clone();
            let last = if op == FsOpKind::RenameSource {
                ken_host::LastLinkV1::Entry
            } else {
                ken_host::LastLinkV1::Open
            };
            let no_follow = capabilities::SymlinkPolicy::NoFollow;
            let _ = host.fs_resolve(&root, &actual, op, last, no_follow);
            host.assertion_error.clone()
        };
        let target = |path: &[u8]| {
            FsTarget::split(&capabilities::FsNames::FromRoot, path).expect("in scope")
        };
        let read = |path: &[u8]| ExpectedFsEffect::ReadFile {
            path: path.to_vec(),
        };
        for (expected, actual, diverges) in [
            (b"x".as_slice(), b"x/".as_slice(), true),
            (b"x/", b"x", true),
            (b"x/.", b"x/", false),
            (b"x", b"x", false),
        ] {
            let error = check(read(expected), target(actual), FsOpKind::Read);
            assert_eq!(
                error.is_some(),
                diverges,
                "expected {expected:?}, actual {actual:?}: {error:?}"
            );
        }
        let rename = || ExpectedFsEffect::Rename {
            source: b"d".to_vec(),
            destination: b"moved/".to_vec(),
        };
        let mut carried = target(b"d");
        carried.suffix = FsLeafSuffix::Slash;
        assert_eq!(check(rename(), target(b"d"), FsOpKind::RenameSource), None);
        assert!(check(rename(), carried, FsOpKind::RenameSource).is_some());

        // A whole scripted rename of `d/` to `moved/` resolves both sides,
        // performs the rename, and records no divergence.
        let roots = TwinRealRoots::create(&[]).expect("roots");
        std::fs::create_dir(roots.interpreter().join("d")).unwrap();
        let mut host = ScriptedPosixHost::new_scoped(
            roots.interpreter(),
            AmbientScript::default(),
            capabilities::AUTH_FULL_ACCESS,
            b"",
            capabilities::RightSet::ALL,
            capabilities::SymlinkPolicy::NoFollow,
            vec![ExpectedFsEffect::Rename {
                source: b"d/".to_vec(),
                destination: b"moved/".to_vec(),
            }],
        )
        .expect("scoped host");
        let root = host
            .mint_fs_cap(capabilities::AUTH_FULL_ACCESS)
            .scope()
            .root
            .clone();
        let no_follow = capabilities::SymlinkPolicy::NoFollow;
        let entry = ken_host::LastLinkV1::Entry;
        let source = target(b"d/");
        let destination = target(b"moved/");
        let Ok(Resolution::Parent(from_parent, from_leaf)) =
            host.fs_resolve(&root, &source, FsOpKind::RenameSource, entry, no_follow)
        else {
            panic!("rename source resolves to its parent")
        };
        let Ok(Resolution::Parent(to_parent, to_leaf)) =
            host.fs_resolve(&root, &destination, FsOpKind::RenameDestination, entry, no_follow)
        else {
            panic!("rename destination resolves to its parent")
        };
        host.fs_rename_at(&from_parent, &from_leaf, &to_parent, &to_leaf)
            .expect("rename d to moved");
        assert!(roots.interpreter().join("moved").is_dir());
        host.finish_assertions()
            .expect("no divergence for d/ to moved/");
    }
}
