//! What the system says about itself and about this process (spec 38 §1.17):
//! its names, its processors, and the numbers of the process's user and groups.
//!
//! Each fact has one reading, which the native host and the interpreter share.
//! Every call asks the system again, because the node name and the processors
//! that the process may use can change while a program runs.

#![allow(unsafe_code)]

use std::io;

use crate::{IoErrorIdentityV1, io_error_identity_v1};

/// The five texts of `uname`. They are octets: a node name need not be UTF-8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemNamesV1 {
    pub system: Vec<u8>,
    pub node: Vec<u8>,
    pub release: Vec<u8>,
    pub version: Vec<u8>,
    pub machine: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemProcessorsV1 {
    /// How many processors this process may run on.
    pub usable: u64,
    /// How many processors the system has.
    pub installed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessIdentityV1 {
    pub real_user: u32,
    pub effective_user: u32,
    pub real_group: u32,
    pub effective_group: u32,
    /// The further groups, in the order that the system gives.
    pub groups: Vec<u32>,
}

/// The largest processor mask that is asked for, in octets: 8,388,608
/// processors. The first request has room for 1,024.
const MAX_AFFINITY_BYTES: usize = 1 << 20;
const FIRST_AFFINITY_BYTES: usize = 128;

pub fn system_names_v1() -> Result<SystemNamesV1, IoErrorIdentityV1> {
    let mut names = std::mem::MaybeUninit::<libc::utsname>::zeroed();
    // SAFETY: `names` is a writable `utsname`. All zeros is a value of it, so it
    // is initialized whatever the call writes.
    let names = unsafe {
        if libc::uname(names.as_mut_ptr()) != 0 {
            return Err(io_error_identity_v1(&io::Error::last_os_error()));
        }
        names.assume_init()
    };
    Ok(SystemNamesV1 {
        system: text(&names.sysname),
        node: text(&names.nodename),
        release: text(&names.release),
        version: text(&names.version),
        machine: text(&names.machine),
    })
}

/// The octets up to the first zero, or all of them if there is none.
fn text(field: &[libc::c_char]) -> Vec<u8> {
    field
        .iter()
        .take_while(|&&octet| octet != 0)
        .map(|&octet| octet as u8)
        .collect()
}

pub fn system_processors_v1() -> Result<SystemProcessorsV1, IoErrorIdentityV1> {
    let usable = usable_processors(|mask| {
        // SAFETY: `mask` is writable for the length that is given, and it is
        // aligned for `cpu_set_t`, which is an array of the same words.
        let status = unsafe {
            libc::sched_getaffinity(0, std::mem::size_of_val(mask), mask.as_mut_ptr().cast())
        };
        if status == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    })
    .map_err(|error| io_error_identity_v1(&error))?;
    // SAFETY: `sysconf` takes no pointer.
    let installed = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_CONF) };
    Ok(SystemProcessorsV1 { usable, installed: installed_processors(installed)? })
}

/// Counts the processors in the mask that `read` fills. The system refuses a
/// mask that is too small for it with `EINVAL`; then a larger one is tried.
fn usable_processors(
    mut read: impl FnMut(&mut [libc::c_ulong]) -> io::Result<()>,
) -> io::Result<u64> {
    let mut size = FIRST_AFFINITY_BYTES;
    loop {
        let mut mask = vec![0; size / std::mem::size_of::<libc::c_ulong>()];
        match read(&mut mask) {
            Ok(()) => return Ok(mask.iter().map(|word| u64::from(word.count_ones())).sum()),
            Err(error)
                if error.raw_os_error() == Some(libc::EINVAL) && size < MAX_AFFINITY_BYTES =>
            {
                size *= 2;
            }
            Err(error) => return Err(error),
        }
    }
}

/// `sysconf` answers -1 where it does not know, and a system without a
/// processor runs no program.
fn installed_processors(answer: libc::c_long) -> Result<u64, IoErrorIdentityV1> {
    u64::try_from(answer)
        .ok()
        .filter(|&count| count > 0)
        .ok_or(IoErrorIdentityV1::Unsupported)
}

pub fn process_identity_v1() -> Result<ProcessIdentityV1, IoErrorIdentityV1> {
    let last_error = |status: libc::c_int| {
        if status == 0 { Ok(()) } else { Err(io_error_identity_v1(&io::Error::last_os_error())) }
    };
    let [mut user, mut group] = [[0; 3]; 2];
    // `getuid` and its like have no way to say that they failed.
    // SAFETY: each pointer names a writable number.
    last_error(unsafe {
        let [real, effective, saved] = &mut user;
        libc::getresuid(real, effective, saved)
    })?;
    // SAFETY: as above.
    last_error(unsafe {
        let [real, effective, saved] = &mut group;
        libc::getresgid(real, effective, saved)
    })?;
    let groups = further_groups(|list| {
        let room = libc::c_int::try_from(list.len()).map_err(|_| io::ErrorKind::Unsupported)?;
        // SAFETY: `list` is writable for `room` numbers; for none, the call
        // writes nothing.
        let count = unsafe { libc::getgroups(room, list.as_mut_ptr()) };
        usize::try_from(count).map_err(|_| io::Error::last_os_error())
    })
    .map_err(|error| io_error_identity_v1(&error))?;
    Ok(identity(user, group, groups))
}

/// The answer from the real, effective and saved number of each kind, in that
/// order. The saved ones are not part of it.
fn identity(user: [u32; 3], group: [u32; 3], groups: Vec<u32>) -> ProcessIdentityV1 {
    ProcessIdentityV1 {
        real_user: user[0],
        effective_user: user[1],
        real_group: group[0],
        effective_group: group[1],
        groups,
    }
}

/// `read` writes the list and gives its length. For a list without room it only
/// gives the length, and it refuses one that is too short with `EINVAL`: then
/// the list has grown since its length was asked for, and both are asked again.
fn further_groups(
    mut read: impl FnMut(&mut [libc::gid_t]) -> io::Result<usize>,
) -> io::Result<Vec<u32>> {
    loop {
        let mut list = vec![0; read(&mut [])?];
        if list.is_empty() {
            return Ok(list);
        }
        match read(&mut list) {
            Ok(count) => {
                list.truncate(count);
                return Ok(list);
            }
            Err(error) if error.raw_os_error() == Some(libc::EINVAL) => {}
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused<T>(errno: i32) -> io::Result<T> {
        Err(io::Error::from_raw_os_error(errno))
    }

    /// Promise class: durable invariant. MEASURED: three different numbers of
    /// each kind, given to the function that makes the answer. CLAIMED: the real
    /// and the effective number are not exchanged and the saved one is not
    /// given for either. THE GAP: which call fills the three numbers is not
    /// seen here; the rows in `ken-cli` compare with `id`.
    #[test]
    fn the_real_and_the_effective_numbers_keep_their_places() {
        assert_eq!(
            identity([1, 2, 3], [4, 5, 6], vec![9, 7, 9]),
            ProcessIdentityV1 {
                real_user: 1,
                effective_user: 2,
                real_group: 4,
                effective_group: 5,
                groups: vec![9, 7, 9],
            }
        );
    }

    /// Promise class: durable invariant. MEASURED: a list that grows from two
    /// groups to three between the two calls, one that shrinks, one that is
    /// empty, and another error. CLAIMED: the answer is a whole list as the
    /// system gave it, never one that is cut or padded with zeros.
    #[test]
    fn a_list_of_groups_that_changes_is_read_again() {
        let mut lengths = [2usize, 3].into_iter();
        let grown = further_groups(|list| {
            if list.is_empty() {
                Ok(lengths.next().expect("asked at most twice"))
            } else if list.len() < 3 {
                refused(libc::EINVAL)
            } else {
                list.copy_from_slice(&[30, 10, 20]);
                Ok(3)
            }
        });
        assert_eq!(grown.unwrap(), [30, 10, 20]);

        let shrunk = further_groups(|list| {
            if let Some(first) = list.first_mut() {
                *first = 5;
                Ok(1)
            } else {
                Ok(4)
            }
        });
        assert_eq!(shrunk.unwrap(), [5]);

        let mut calls = 0;
        let empty = further_groups(|list| {
            calls += 1;
            assert!(list.is_empty());
            Ok(0)
        });
        assert_eq!((empty.unwrap(), calls), (vec![], 1));

        let denied = further_groups(|list| if list.is_empty() { Ok(1) } else { refused(libc::EPERM) });
        assert_eq!(denied.unwrap_err().raw_os_error(), Some(libc::EPERM));
    }

    /// Promise class: durable invariant. MEASURED: a system that wants a mask
    /// of 4,096 processors, one that refuses every size, and another error.
    /// CLAIMED: a system with more than 1,024 processors gets a count, the
    /// search ends, and no refusal becomes a number.
    #[test]
    fn a_processor_mask_that_is_too_small_is_enlarged() {
        let mut sizes = Vec::new();
        let large = usable_processors(|mask| {
            sizes.push(std::mem::size_of_val(mask));
            if std::mem::size_of_val(mask) < 512 {
                return refused(libc::EINVAL);
            }
            mask[0] = 0b1011;
            *mask.last_mut().unwrap() = 1;
            Ok(())
        });
        assert_eq!(large.unwrap(), 4);
        assert_eq!(sizes, [128, 256, 512]);

        let mut largest = 0;
        let never = usable_processors(|mask| {
            largest = std::mem::size_of_val(mask);
            refused(libc::EINVAL)
        });
        assert_eq!(never.unwrap_err().raw_os_error(), Some(libc::EINVAL));
        assert_eq!(largest, MAX_AFFINITY_BYTES);

        let mut calls = 0;
        let denied = usable_processors(|_| {
            calls += 1;
            refused(libc::EPERM)
        });
        assert_eq!((denied.unwrap_err().raw_os_error(), calls), (Some(libc::EPERM), 1));
    }

    /// Leaves this thread with the first of its processors. The mask grows until
    /// the kernel takes it, so any number of processors will do.
    fn keep_one_processor() {
        let bits = libc::c_ulong::BITS as usize;
        let mut mask: Vec<libc::c_ulong> = vec![0; FIRST_AFFINITY_BYTES / (bits / 8)];
        // SAFETY: the mask is writable for the length that is given.
        while unsafe {
            let size = std::mem::size_of_val(&mask[..]);
            libc::sched_getaffinity(0, size, mask.as_mut_ptr().cast()) != 0
        } {
            let error = io::Error::last_os_error();
            assert_eq!(error.raw_os_error(), Some(libc::EINVAL), "{error}");
            assert!(std::mem::size_of_val(&mask[..]) < MAX_AFFINITY_BYTES, "{error}");
            mask = vec![0; mask.len() * 2];
        }
        let word = mask.iter().position(|&word| word != 0).unwrap();
        let first = mask[word] & mask[word].wrapping_neg();
        mask.fill(0);
        mask[word] = first;
        // SAFETY: the mask is readable for the length that is given, and the call
        // changes only this thread.
        let status = unsafe {
            libc::sched_setaffinity(0, std::mem::size_of_val(&mask[..]), mask.as_ptr().cast())
        };
        assert_eq!(status, 0, "{}", io::Error::last_os_error());
    }

    /// Promise class: durable invariant. MEASURED: the answer before and after
    /// this thread gives up all its processors but one. CLAIMED: the system is
    /// asked at every call and nothing is kept, and the first number is that of
    /// the caller. THE GAP: the names and the numbers of the user take a right to
    /// change; their readings are the same plain calls.
    #[test]
    fn a_change_of_the_processors_shows_in_the_next_answer() {
        let answers = std::thread::spawn(|| {
            let before = system_processors_v1().unwrap();
            keep_one_processor();
            (before, system_processors_v1().unwrap())
        });
        let (before, after) = answers.join().unwrap();
        assert!(before.usable > 1, "this row needs a machine with more than one processor");
        assert_eq!(after, SystemProcessorsV1 { usable: 1, installed: before.installed });
    }

    /// Promise class: durable invariant. CLAIMED: an answer of `sysconf` that
    /// is not a number of processors is an error.
    #[test]
    fn an_unknown_number_of_installed_processors_is_unsupported() {
        assert_eq!(installed_processors(-1), Err(IoErrorIdentityV1::Unsupported));
        assert_eq!(installed_processors(0), Err(IoErrorIdentityV1::Unsupported));
        assert_eq!(installed_processors(1), Ok(1));
    }

    /// Promise class: durable invariant. MEASURED: a field with octets after
    /// its first zero, an empty one, a full one, and octets that are not UTF-8.
    #[test]
    fn a_text_ends_at_its_first_zero_and_is_not_decoded() {
        let field = |octets: &[u8]| octets.iter().map(|&o| o as libc::c_char).collect::<Vec<_>>();
        assert_eq!(text(&field(b"ab\0cd\0")), b"ab");
        assert_eq!(text(&field(b"\0ab")), b"");
        assert_eq!(text(&field(b"\xff\xc3")), b"\xff\xc3");
    }
}
