//! The one place that asks the system's account database (ADR 0020): for the
//! home folder of the effective user at start, and for the accounts that a
//! program asks for (spec 38 §1.17).

#![allow(unsafe_code)]

use crate::{
    io_error_identity_v1, EffectiveUidSnapshotV1, HomeRootResolutionFailureV1, IoErrorIdentityV1,
};
use std::ffi::{CStr, CString};
use std::io;

/// What a program asks for: an account by its number or by its name, as given.
/// A number beyond 64 bits, or below zero, is `u64::MAX`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountKeyV1 {
    Number(u64),
    Name(Vec<u8>),
}

/// An account that a system can have: its number has 32 bits, and its name has
/// no zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountV1 {
    Number(u32),
    Name(CString),
}

impl AccountKeyV1 {
    /// `None` for what belongs to no account on any system. The name is refused
    /// whole and not cut at its zero, which could give the name of another.
    pub fn account(&self) -> Option<AccountV1> {
        match self {
            Self::Number(number) => u32::try_from(*number).ok().map(AccountV1::Number),
            Self::Name(name) => CString::new(name.as_slice()).ok().map(AccountV1::Name),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserAccountV1 {
    /// Octets. They need not be UTF-8.
    pub name: Vec<u8>,
    pub user: u32,
    /// The user's own group.
    pub group: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupAccountV1 {
    pub name: Vec<u8>,
    pub group: u32,
}

pub(crate) trait AccountHomeLookupV1 {
    fn resolve_effective_user_home(
        &self,
        uid: EffectiveUidSnapshotV1,
    ) -> Result<Vec<u8>, HomeRootResolutionFailureV1>;
}

pub(crate) struct LibcAccountHomeLookupV1;

impl AccountHomeLookupV1 for LibcAccountHomeLookupV1 {
    fn resolve_effective_user_home(
        &self,
        uid: EffectiveUidSnapshotV1,
    ) -> Result<Vec<u8>, HomeRootResolutionFailureV1> {
        resolve_with_backend(uid, &LibcAccountBackendV1)
    }
}

/// What one call of the database gave. `Record` holds the numbers of the record
/// and where in the buffer its texts start.
enum LookupAttemptV1<Record> {
    Range,
    NoAccountRecord,
    BackendError(i32),
    InvalidRecord,
    Record(Record),
}

#[derive(Clone, Copy)]
struct UserRecordV1 {
    uid: u32,
    gid: u32,
    name_offset: usize,
    directory_offset: usize,
}

#[derive(Clone, Copy)]
struct GroupRecordV1 {
    gid: u32,
    name_offset: usize,
}

/// The four look-ups of a record and the one of a list.
trait AccountBackendV1 {
    fn user(&self, account: &AccountV1, buffer: &mut [u8]) -> LookupAttemptV1<UserRecordV1>;
    fn group(&self, account: &AccountV1, buffer: &mut [u8]) -> LookupAttemptV1<GroupRecordV1>;
    /// Writes the groups of the user with this name into `list`. The answer is
    /// whether they had room there, and the count that the library gives.
    fn groups(&self, name: &CStr, own: u32, list: &mut [u32]) -> (bool, usize);
}

struct LibcAccountBackendV1;

/// Calls one of the four functions of the C library that fill a record. They
/// share their form: a record, a buffer for its texts, and a result that is the
/// record or null.
#[cfg(target_os = "linux")]
fn attempt<Raw, Record>(
    buffer: &mut [u8],
    call: impl FnOnce(*mut Raw, *mut libc::c_char, usize, *mut *mut Raw) -> libc::c_int,
    read: impl FnOnce(&Raw, usize) -> Record,
) -> LookupAttemptV1<Record> {
    let mut record = std::mem::MaybeUninit::<Raw>::zeroed();
    let mut result = std::ptr::null_mut();
    let status = call(
        record.as_mut_ptr(),
        buffer.as_mut_ptr().cast(),
        buffer.len(),
        &mut result,
    );
    if status == libc::ERANGE {
        return LookupAttemptV1::Range;
    }
    if status != 0 {
        return LookupAttemptV1::BackendError(status);
    }
    if result.is_null() {
        return LookupAttemptV1::NoAccountRecord;
    }
    if result != record.as_mut_ptr() {
        return LookupAttemptV1::InvalidRecord;
    }
    // SAFETY: success returned exactly the supplied record, which was zeroed
    // before the call. All zeros is a value of `passwd` and of `group`.
    let record = unsafe { record.assume_init() };
    LookupAttemptV1::Record(read(&record, buffer.as_ptr() as usize))
}

/// Where in the buffer at `base` a text starts. A null pointer, like any other
/// that is not in the buffer, gives a number beyond its end.
#[cfg(target_os = "linux")]
fn offset(text: *const libc::c_char, base: usize) -> usize {
    (text as usize).wrapping_sub(base)
}

#[cfg(target_os = "linux")]
impl AccountBackendV1 for LibcAccountBackendV1 {
    fn user(&self, account: &AccountV1, buffer: &mut [u8]) -> LookupAttemptV1<UserRecordV1> {
        attempt(
            buffer,
            // SAFETY: `attempt` gives a writable record and result, and a
            // writable buffer of the length that it gives. A name ends in a zero.
            |record: *mut libc::passwd, texts, length, result| unsafe {
                match account {
                    AccountV1::Number(uid) => {
                        libc::getpwuid_r(*uid, record, texts, length, result)
                    }
                    AccountV1::Name(name) => {
                        libc::getpwnam_r(name.as_ptr(), record, texts, length, result)
                    }
                }
            },
            |record, base| UserRecordV1 {
                uid: record.pw_uid,
                gid: record.pw_gid,
                name_offset: offset(record.pw_name, base),
                directory_offset: offset(record.pw_dir, base),
            },
        )
    }

    fn group(&self, account: &AccountV1, buffer: &mut [u8]) -> LookupAttemptV1<GroupRecordV1> {
        attempt(
            buffer,
            // SAFETY: as for a user.
            |record: *mut libc::group, texts, length, result| unsafe {
                match account {
                    AccountV1::Number(gid) => {
                        libc::getgrgid_r(*gid, record, texts, length, result)
                    }
                    AccountV1::Name(name) => {
                        libc::getgrnam_r(name.as_ptr(), record, texts, length, result)
                    }
                }
            },
            |record, base| GroupRecordV1 {
                gid: record.gr_gid,
                name_offset: offset(record.gr_name, base),
            },
        )
    }

    fn groups(&self, name: &CStr, own: u32, list: &mut [u32]) -> (bool, usize) {
        let mut count = libc::c_int::try_from(list.len()).unwrap_or(libc::c_int::MAX);
        // SAFETY: `name` ends in a zero, and `list` is writable for `count`
        // numbers.
        let status =
            unsafe { libc::getgrouplist(name.as_ptr(), own, list.as_mut_ptr(), &mut count) };
        (status >= 0, usize::try_from(count).unwrap_or(0))
    }
}

#[cfg(not(target_os = "linux"))]
impl AccountBackendV1 for LibcAccountBackendV1 {
    fn user(&self, _: &AccountV1, _: &mut [u8]) -> LookupAttemptV1<UserRecordV1> {
        LookupAttemptV1::BackendError(-1)
    }
    fn group(&self, _: &AccountV1, _: &mut [u8]) -> LookupAttemptV1<GroupRecordV1> {
        LookupAttemptV1::BackendError(-1)
    }
    fn groups(&self, _: &CStr, _: u32, _: &mut [u32]) -> (bool, usize) {
        (false, 0)
    }
}

const FIRST_BUFFER: usize = 1024;
/// The most room for the record of a user.
const USER_LIMIT: usize = 1024 * 1024;
/// The most room for the record of a group. The library puts the names of all
/// members into the buffer, and it needs that room also for the records that it
/// reads on the way to the one that was asked for.
const GROUP_LIMIT: usize = 16 * 1024 * 1024;
const FIRST_GROUPS: usize = 64;
/// The most groups of a user, with the user's own. Linux gives a process no more.
const GROUPS_LIMIT: usize = 65_536;

enum LookupFailureV1 {
    TooLarge,
    System(i32),
    Invalid,
}

impl From<LookupFailureV1> for IoErrorIdentityV1 {
    fn from(failure: LookupFailureV1) -> Self {
        let status = match failure {
            LookupFailureV1::TooLarge => libc::ERANGE,
            LookupFailureV1::System(status) => status,
            LookupFailureV1::Invalid => return Self::Unsupported,
        };
        io_error_identity_v1(&io::Error::from_raw_os_error(status))
    }
}

/// Asks with a larger buffer as long as the library wants one, up to `limit`.
/// `Ok(None)` is an account that the database does not have. Otherwise the
/// answer is the record and the buffer with its texts.
fn look_up<Record>(
    limit: usize,
    attempt: impl Fn(&mut [u8]) -> LookupAttemptV1<Record>,
) -> Result<Option<(Record, Vec<u8>)>, LookupFailureV1> {
    let mut capacity = FIRST_BUFFER;
    loop {
        let mut buffer = vec![0_u8; capacity];
        match attempt(&mut buffer) {
            LookupAttemptV1::Range if capacity == limit => return Err(LookupFailureV1::TooLarge),
            LookupAttemptV1::Range => capacity = (capacity * 2).min(limit),
            LookupAttemptV1::NoAccountRecord => return Ok(None),
            LookupAttemptV1::BackendError(status) => return Err(LookupFailureV1::System(status)),
            LookupAttemptV1::InvalidRecord => return Err(LookupFailureV1::Invalid),
            LookupAttemptV1::Record(record) => return Ok(Some((record, buffer))),
        }
    }
}

/// The octets from `offset` to the next zero, if both are in the buffer.
fn text_at(buffer: &[u8], offset: usize) -> Result<&[u8], LookupFailureV1> {
    CStr::from_bytes_until_nul(buffer.get(offset..).ok_or(LookupFailureV1::Invalid)?)
        .map(CStr::to_bytes)
        .map_err(|_| LookupFailureV1::Invalid)
}

/// A record found by number has to carry that number. One found by name may
/// carry another spelling of the name.
fn require_asked(account: &AccountV1, number: u32) -> Result<(), LookupFailureV1> {
    match account {
        AccountV1::Number(asked) if *asked != number => Err(LookupFailureV1::Invalid),
        _ => Ok(()),
    }
}

fn user_with_backend(
    account: &AccountV1,
    backend: &impl AccountBackendV1,
) -> Result<Option<UserAccountV1>, LookupFailureV1> {
    let Some((record, buffer)) = look_up(USER_LIMIT, |buffer| backend.user(account, buffer))?
    else {
        return Ok(None);
    };
    require_asked(account, record.uid)?;
    let name = text_at(&buffer, record.name_offset)?.to_vec();
    Ok(Some(UserAccountV1 { name, user: record.uid, group: record.gid }))
}

fn group_with_backend(
    account: &AccountV1,
    backend: &impl AccountBackendV1,
) -> Result<Option<GroupAccountV1>, LookupFailureV1> {
    let Some((record, buffer)) = look_up(GROUP_LIMIT, |buffer| backend.group(account, buffer))?
    else {
        return Ok(None);
    };
    require_asked(account, record.gid)?;
    let name = text_at(&buffer, record.name_offset)?.to_vec();
    Ok(Some(GroupAccountV1 { name, group: record.gid }))
}

fn user_groups_with_backend(
    name: &CStr,
    backend: &impl AccountBackendV1,
) -> Result<Option<Vec<u32>>, LookupFailureV1> {
    let Some(user) = user_with_backend(&AccountV1::Name(name.to_owned()), backend)? else {
        return Ok(None);
    };
    // The list of members has the database's own spelling.
    let name = CString::new(user.name).map_err(|_| LookupFailureV1::Invalid)?;
    // `getgrouplist` answers with the user's own group alone when it cannot read
    // the groups, and calls that a success. This look-up says so. What it finds
    // does not matter, nor whether its buffer has room for it.
    let own = AccountV1::Number(user.group);
    if let LookupAttemptV1::BackendError(status) = backend.group(&own, &mut [0; FIRST_BUFFER]) {
        return Err(LookupFailureV1::System(status));
    }
    let mut room = FIRST_GROUPS;
    loop {
        let mut list = vec![0; room];
        let (complete, count) = backend.groups(&name, user.group, &mut list);
        if complete {
            if count > room {
                return Err(LookupFailureV1::Invalid);
            }
            list.truncate(count);
            return Ok(Some(list));
        }
        if room == GROUPS_LIMIT {
            return Err(LookupFailureV1::TooLarge);
        }
        // A count that asks for no more room must not keep the loop going.
        room = if count > room { count } else { room * 2 }.min(GROUPS_LIMIT);
    }
}

/// The user with this number or name. `Ok(None)` is an account that the system
/// does not have, which is no failure.
pub fn user_account_v1(account: &AccountV1) -> Result<Option<UserAccountV1>, IoErrorIdentityV1> {
    user_with_backend(account, &LibcAccountBackendV1).map_err(Into::into)
}

/// The group with this number or name, as [`user_account_v1`].
pub fn group_account_v1(account: &AccountV1) -> Result<Option<GroupAccountV1>, IoErrorIdentityV1> {
    group_with_backend(account, &LibcAccountBackendV1).map_err(Into::into)
}

/// The numbers of all groups of the user with this name, the user's own among
/// them, in the order of the system. `Ok(None)` says that there is no such user.
pub fn user_groups_v1(name: &CStr) -> Result<Option<Vec<u32>>, IoErrorIdentityV1> {
    user_groups_with_backend(name, &LibcAccountBackendV1).map_err(Into::into)
}

fn resolve_with_backend(
    uid: EffectiveUidSnapshotV1,
    backend: &impl AccountBackendV1,
) -> Result<Vec<u8>, HomeRootResolutionFailureV1> {
    use HomeRootResolutionFailureV1 as Failure;
    let failure = |failure| match failure {
        LookupFailureV1::TooLarge => Failure::AccountRecordTooLarge,
        LookupFailureV1::System(_) => Failure::AccountLookup(failure.into()),
        LookupFailureV1::Invalid => Failure::InvalidAccountRecord,
    };
    let account = AccountV1::Number(uid.raw());
    let (record, buffer) = look_up(USER_LIMIT, |buffer| backend.user(&account, buffer))
        .map_err(failure)?
        .ok_or(Failure::NoAccountRecord)?;
    require_asked(&account, record.uid).map_err(failure)?;
    let directory = text_at(&buffer, record.directory_offset).map_err(failure)?;
    if !directory.starts_with(b"/") {
        return Err(Failure::InvalidAccountRecord);
    }
    Ok(directory.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    type Users = LookupAttemptV1<UserRecordV1>;
    type Groups = LookupAttemptV1<GroupRecordV1>;

    /// A database that gives its answers in order and notes what it was asked.
    /// The texts of an answer lie at the start of the buffer.
    #[derive(Default)]
    struct ScriptedBackend {
        users: RefCell<VecDeque<(Users, Vec<u8>)>>,
        groups: RefCell<VecDeque<(Groups, Vec<u8>)>>,
        lists: RefCell<VecDeque<(bool, usize, Vec<u32>)>>,
        asked: RefCell<Vec<String>>,
    }

    impl ScriptedBackend {
        fn answer<Record>(
            &self,
            answers: &RefCell<VecDeque<(LookupAttemptV1<Record>, Vec<u8>)>>,
            account: &AccountV1,
            buffer: &mut [u8],
        ) -> LookupAttemptV1<Record> {
            self.asked.borrow_mut().push(format!("{account:?} {}", buffer.len()));
            let (attempt, texts) = answers.borrow_mut().pop_front().unwrap();
            buffer[..texts.len()].copy_from_slice(&texts);
            attempt
        }

        fn asked(&self) -> Vec<String> {
            let all_given = self.users.borrow().is_empty()
                && self.groups.borrow().is_empty()
                && self.lists.borrow().is_empty();
            assert!(all_given, "an answer was not asked for");
            self.asked.take()
        }
    }

    impl AccountBackendV1 for ScriptedBackend {
        fn user(&self, account: &AccountV1, buffer: &mut [u8]) -> Users {
            self.answer(&self.users, account, buffer)
        }
        fn group(&self, account: &AccountV1, buffer: &mut [u8]) -> Groups {
            self.answer(&self.groups, account, buffer)
        }
        fn groups(&self, name: &CStr, own: u32, list: &mut [u32]) -> (bool, usize) {
            self.asked.borrow_mut().push(format!("{name:?} {own} {}", list.len()));
            let (complete, count, numbers) = self.lists.borrow_mut().pop_front().unwrap();
            list[..numbers.len()].copy_from_slice(&numbers);
            (complete, count)
        }
    }

    fn users(answers: Vec<(Users, &[u8])>) -> ScriptedBackend {
        let answers = answers.into_iter().map(|(attempt, texts)| (attempt, texts.to_vec()));
        ScriptedBackend { users: RefCell::new(answers.collect()), ..Default::default() }
    }

    fn groups(answers: Vec<(Groups, &[u8])>) -> ScriptedBackend {
        let answers = answers.into_iter().map(|(attempt, texts)| (attempt, texts.to_vec()));
        ScriptedBackend { groups: RefCell::new(answers.collect()), ..Default::default() }
    }

    fn user_record(uid: u32, gid: u32, name_offset: usize) -> Users {
        LookupAttemptV1::Record(UserRecordV1 { uid, gid, name_offset, directory_offset: 0 })
    }

    fn home_record(uid: u32, directory_offset: usize) -> Users {
        LookupAttemptV1::Record(UserRecordV1 {
            uid,
            gid: 0,
            name_offset: usize::MAX,
            directory_offset,
        })
    }

    fn group_record(gid: u32, name_offset: usize) -> Groups {
        LookupAttemptV1::Record(GroupRecordV1 { gid, name_offset })
    }

    fn named(name: &str) -> AccountV1 {
        AccountV1::Name(CString::new(name).unwrap())
    }

    fn ask_user(
        account: AccountV1,
        backend: &ScriptedBackend,
    ) -> Result<Option<UserAccountV1>, IoErrorIdentityV1> {
        user_with_backend(&account, backend).map_err(Into::into)
    }

    fn ask_group(
        account: AccountV1,
        backend: &ScriptedBackend,
    ) -> Result<Option<GroupAccountV1>, IoErrorIdentityV1> {
        group_with_backend(&account, backend).map_err(Into::into)
    }

    #[test]
    fn scripted_backend_covers_growth_cap_and_record_validation() {
        let uid = EffectiveUidSnapshotV1::scripted(1000);
        let success = users(vec![
            (LookupAttemptV1::Range, b""),
            (home_record(1000, 7), b"xxxxxxx/accounts/test\0"),
        ]);
        assert_eq!(resolve_with_backend(uid, &success).unwrap(), b"/accounts/test");
        assert_eq!(success.asked(), ["Number(1000) 1024", "Number(1000) 2048"]);

        let capped = users((0..11).map(|_| (LookupAttemptV1::Range, &b""[..])).collect());
        assert_eq!(
            resolve_with_backend(uid, &capped),
            Err(HomeRootResolutionFailureV1::AccountRecordTooLarge)
        );
        assert_eq!(capped.asked().last().unwrap(), "Number(1000) 1048576");
        let backend_error = io::Error::from_raw_os_error(5);
        for (attempt, expected) in [
            (LookupAttemptV1::NoAccountRecord, HomeRootResolutionFailureV1::NoAccountRecord),
            (
                LookupAttemptV1::BackendError(5),
                HomeRootResolutionFailureV1::AccountLookup(io_error_identity_v1(&backend_error)),
            ),
            (LookupAttemptV1::InvalidRecord, HomeRootResolutionFailureV1::InvalidAccountRecord),
            (home_record(1001, 0), HomeRootResolutionFailureV1::InvalidAccountRecord),
            (home_record(1000, usize::MAX), HomeRootResolutionFailureV1::InvalidAccountRecord),
        ] {
            assert_eq!(
                resolve_with_backend(uid, &users(vec![(attempt, b"/ok\0")])),
                Err(expected)
            );
        }
        for directory in [b"\0".as_slice(), b"relative\0", &[b'/'; 1024]] {
            assert_eq!(
                resolve_with_backend(uid, &users(vec![(home_record(1000, 0), directory)])),
                Err(HomeRootResolutionFailureV1::InvalidAccountRecord)
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn production_lookup_is_owned_and_is_success_or_exact_no_record() {
        let uid = crate::observe_effective_uid_v1().expect("Linux euid snapshot");
        match resolve_with_backend(uid, &LibcAccountBackendV1) {
            Ok(home) => assert!(home.starts_with(b"/") && !home.contains(&0)),
            Err(HomeRootResolutionFailureV1::NoAccountRecord) => {}
            Err(error) => panic!("unexpected account-database result: {error:?}"),
        }
    }

    /// Promise class: durable invariant (spec 38 §1.17). MEASURED: the accounts
    /// of the numbers and names at the edge of what a system can have. CLAIMED: a
    /// number is never cut to 32 bits and a name never at its zero, since both
    /// could give another account. THE GAP: that nothing asks the database for
    /// such a one is seen at the dispatcher.
    #[test]
    fn what_no_account_can_have_is_no_account() {
        let number = |number| AccountKeyV1::Number(number).account();
        assert_eq!(number(0), Some(AccountV1::Number(0)));
        assert_eq!(number(u64::from(u32::MAX)), Some(AccountV1::Number(u32::MAX)));
        for beyond in [1 << 32, u64::MAX] {
            assert_eq!(number(beyond), None);
        }
        let name = |name: &[u8]| AccountKeyV1::Name(name.to_vec()).account();
        assert_eq!(name(b"root"), Some(named("root")));
        assert_eq!(name(b""), Some(named("")));
        assert!(name(b"\xff").is_some());
        for zero in [&b"root\0"[..], b"root\0x", b"\0"] {
            assert_eq!(name(zero), None);
        }
    }

    /// Promise class: durable invariant (spec 38 §1.17). MEASURED: a user and a
    /// group by number and by name, whose record needs a third buffer, whose name
    /// is not UTF-8 and stands behind other texts, and, by name, is spelled in
    /// another way than asked. CLAIMED: the answer is the record of the database,
    /// each number in its place. THE GAP: the C library is not called here.
    #[test]
    fn an_account_is_the_record_of_the_database() {
        for account in [AccountV1::Number(7), named("Ann")] {
            let backend = users(vec![
                (LookupAttemptV1::Range, b""),
                (LookupAttemptV1::Range, b""),
                (user_record(7, 9, 4), b"abc\0ann\xff\0"),
            ]);
            assert_eq!(
                ask_user(account.clone(), &backend),
                Ok(Some(UserAccountV1 { name: b"ann\xff".to_vec(), user: 7, group: 9 }))
            );
            let asked = [1024, 2048, 4096].map(|room| format!("{account:?} {room}"));
            assert_eq!(backend.asked(), asked);

            let backend = groups(vec![
                (LookupAttemptV1::Range, b""),
                (LookupAttemptV1::Range, b""),
                (group_record(7, 4), b"abc\0\xfestaff\0"),
            ]);
            assert_eq!(
                ask_group(account, &backend),
                Ok(Some(GroupAccountV1 { name: b"\xfestaff".to_vec(), group: 7 }))
            );
            assert_eq!(backend.asked(), asked);
        }
    }

    /// Promise class: durable invariant (spec 38 §1.17). MEASURED: no record; the
    /// statuses `ENOENT` and `EIO`; a record over the limit; and records that the
    /// host cannot trust. CLAIMED: only an account that is not there is `None`, a
    /// failure of the database never is, and no octet beyond the buffer is read.
    #[test]
    fn a_failure_is_not_a_missing_account() {
        use IoErrorIdentityV1::{NotFound, Other, Unsupported};
        let one = || AccountV1::Number(1);
        assert_eq!(ask_user(one(), &users(vec![(LookupAttemptV1::NoAccountRecord, b"")])), Ok(None));
        assert_eq!(
            ask_group(one(), &groups(vec![(LookupAttemptV1::NoAccountRecord, b"")])),
            Ok(None)
        );
        let full = [b'x'; 1024];
        for (attempt, texts, error) in [
            (LookupAttemptV1::BackendError(libc::ENOENT), &b""[..], NotFound),
            (LookupAttemptV1::BackendError(libc::EIO), b"", Other(libc::EIO)),
            (LookupAttemptV1::InvalidRecord, b"", Unsupported),
            (user_record(2, 1, 0), b"ann\0", Unsupported),
            (user_record(1, 1, 1024), b"ann\0", Unsupported),
            (user_record(1, 1, usize::MAX), b"ann\0", Unsupported),
            (user_record(1, 1, 0), &full, Unsupported),
        ] {
            assert_eq!(ask_user(one(), &users(vec![(attempt, texts)])), Err(error));
        }
        for (attempt, texts, error) in [
            (LookupAttemptV1::BackendError(libc::ENOENT), &b""[..], NotFound),
            (LookupAttemptV1::BackendError(libc::EIO), b"", Other(libc::EIO)),
            (LookupAttemptV1::InvalidRecord, b"", Unsupported),
            (group_record(2, 0), b"ann\0", Unsupported),
            (group_record(1, 1024), b"ann\0", Unsupported),
            (group_record(1, usize::MAX), b"ann\0", Unsupported),
            (group_record(1, 0), &full, Unsupported),
        ] {
            assert_eq!(ask_group(one(), &groups(vec![(attempt, texts)])), Err(error));
        }

        let always = |times: usize| (0..times);
        let backend = users(always(11).map(|_| (LookupAttemptV1::Range, &b""[..])).collect());
        assert_eq!(ask_user(one(), &backend), Err(Other(libc::ERANGE)));
        assert_eq!(backend.asked().last().unwrap(), "Number(1) 1048576");
        let backend = groups(always(15).map(|_| (LookupAttemptV1::Range, &b""[..])).collect());
        assert_eq!(ask_group(one(), &backend), Err(Other(libc::ERANGE)));
        assert_eq!(backend.asked().last().unwrap(), "Number(1) 16777216");
    }

    /// The user `ann`, asked for as `Ann`, with the given answers for the group
    /// `9`, which is the user's own, and for the lists.
    fn ann(own: Groups, lists: Vec<(bool, usize, Vec<u32>)>) -> ScriptedBackend {
        ScriptedBackend {
            groups: RefCell::new([(own, Vec::new())].into()),
            lists: RefCell::new(lists.into()),
            ..users(vec![(user_record(7, 9, 0), b"ann\0")])
        }
    }

    fn groups_of_ann(backend: &ScriptedBackend) -> Result<Option<Vec<u32>>, IoErrorIdentityV1> {
        user_groups_with_backend(c"Ann", backend).map_err(Into::into)
    }

    /// Promise class: durable invariant (spec 38 §1.17). MEASURED: the groups of a
    /// user whom the database spells in another way than asked, with a list that
    /// fits at once, one that needs a second and a third room, one that is
    /// refused twice without a word on how much it needs, and one that never
    /// fits. CLAIMED: the list is asked for by the database's own spelling and
    /// with the user's own group, comes whole and in order, and the asking ends.
    #[test]
    fn the_groups_of_a_user_come_whole_and_in_order() {
        let before = ["Name(\"Ann\") 1024", "Number(9) 1024"].map(String::from);
        let asked = |rooms: &[usize]| {
            let rooms = rooms.iter().map(|room| format!("\"ann\" 9 {room}"));
            before.iter().cloned().chain(rooms).collect::<Vec<_>>()
        };
        let found = || group_record(9, 0);
        let long: Vec<u32> = (0..100).rev().collect();

        let backend = ann(found(), vec![(true, 3, vec![9, 5, 9])]);
        assert_eq!(groups_of_ann(&backend), Ok(Some(vec![9, 5, 9])));
        assert_eq!(backend.asked(), asked(&[64]));

        let grows = vec![(false, 90, vec![]), (false, 100, vec![]), (true, 100, long.clone())];
        let backend = ann(found(), grows);
        assert_eq!(groups_of_ann(&backend), Ok(Some(long.clone())));
        assert_eq!(backend.asked(), asked(&[64, 90, 100]));

        let silent = vec![(false, 64, vec![]), (false, 0, vec![]), (true, 100, long.clone())];
        let backend = ann(found(), silent);
        assert_eq!(groups_of_ann(&backend), Ok(Some(long)));
        assert_eq!(backend.asked(), asked(&[64, 128, 256]));

        let too_long = vec![(false, 70_000, vec![]), (false, 70_000, vec![])];
        let backend = ann(found(), too_long);
        assert_eq!(groups_of_ann(&backend), Err(IoErrorIdentityV1::Other(libc::ERANGE)));
        assert_eq!(backend.asked(), asked(&[64, 65_536]));

        let false_count = vec![(true, 65, vec![])];
        assert_eq!(
            groups_of_ann(&ann(found(), false_count)),
            Err(IoErrorIdentityV1::Unsupported)
        );
    }

    /// Promise class: durable invariant (spec 38 §1.17). MEASURED: the look-up of
    /// the user's own group before the list, once with each answer that it can
    /// give, and a user who does not exist or cannot be looked up. CLAIMED: groups
    /// that cannot be read are an error and never the user's own group alone; a
    /// group without a record, or with a large one, does not stop the list. THE
    /// GAP: a source that fails between the two calls is not seen (spec 38).
    #[test]
    fn groups_that_cannot_be_read_are_an_error() {
        for own in [
            group_record(9, 0),
            LookupAttemptV1::Range,
            LookupAttemptV1::NoAccountRecord,
        ] {
            let backend = ann(own, vec![(true, 1, vec![9])]);
            assert_eq!(groups_of_ann(&backend), Ok(Some(vec![9])));
        }
        let backend = ann(LookupAttemptV1::BackendError(libc::ENOENT), vec![]);
        assert_eq!(groups_of_ann(&backend), Err(IoErrorIdentityV1::NotFound));
        assert_eq!(backend.asked().len(), 2);

        let backend = users(vec![(LookupAttemptV1::NoAccountRecord, b"")]);
        assert_eq!(groups_of_ann(&backend), Ok(None));
        let backend = users(vec![(LookupAttemptV1::BackendError(libc::EIO), b"")]);
        assert_eq!(groups_of_ann(&backend), Err(IoErrorIdentityV1::Other(libc::EIO)));
    }
}
