//! The niceness of the program (spec 38 §1.11.5 and §1.17): a number from -20 to 19, where a
//! higher one is a lower priority.
//!
//! Linux keeps it per thread. Both lanes run a program on one thread, which reads the number,
//! changes it and starts the children, and a child begins with the number of that thread.

#![allow(unsafe_code)]

use std::io;

use crate::{IoErrorIdentityV1, io_error_identity_v1};

const LEAST: i64 = -20;
const GREATEST: i64 = 19;

/// From one end of the range to the other.
const LARGEST_CHANGE: u64 = 39;

/// A number that a niceness can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NicenessV1(i64);

impl NicenessV1 {
    pub fn new(number: i64) -> Option<Self> {
        (LEAST..=GREATEST).contains(&number).then_some(Self(number))
    }

    pub fn get(self) -> i64 {
        self.0
    }

    /// The sum, cut to the range.
    fn changed_by(self, change: NicenessChangeV1) -> Self {
        Self((self.0 + change.0).clamp(LEAST, GREATEST))
    }
}

/// What a change of the niceness adds to it, from -39 to 39. That goes from any niceness to
/// either end of the range, so Ken cuts a larger change to it before it asks the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NicenessChangeV1(i64);

impl NicenessChangeV1 {
    /// Both lanes and the reader of a trace make the value here. A size beyond the largest and
    /// a lowering by nothing are not what Ken sends.
    pub fn of(lowers: bool, amount: u64) -> Option<Self> {
        let size = i64::try_from(amount).ok().filter(|_| amount <= LARGEST_CHANGE)?;
        match (lowers, size) {
            (true, 0) => None,
            (true, size) => Some(Self(-size)),
            (false, size) => Some(Self(size)),
        }
    }

    pub fn lowers(self) -> bool {
        self.0 < 0
    }

    pub fn amount(self) -> u64 {
        self.0.unsigned_abs()
    }
}

pub fn niceness_v1() -> Result<NicenessV1, IoErrorIdentityV1> {
    // SAFETY: the call takes no pointer.
    niceness_from(|| unsafe { libc::getpriority(libc::PRIO_PROCESS, 0) })
}

/// The answer -1 is a niceness and also the sign of an error. Only `errno` tells them apart,
/// and a call that succeeds leaves an older error there.
fn niceness_from(ask: impl FnOnce() -> libc::c_int) -> Result<NicenessV1, IoErrorIdentityV1> {
    set_errno(0);
    let answer = ask();
    let error = io::Error::last_os_error();
    if answer == -1 && error.raw_os_error() != Some(0) {
        return Err(io_error_identity_v1(&error));
    }
    NicenessV1::new(answer.into()).ok_or(IoErrorIdentityV1::Unsupported)
}

fn set_errno(number: libc::c_int) {
    // SAFETY: the C library gives a writable place that belongs to this thread.
    unsafe { *libc::__errno_location() = number };
}

/// The system is asked also for the number that the thread has already, so that a refusal does
/// not depend on it.
pub fn change_niceness_v1(change: NicenessChangeV1) -> Result<(), IoErrorIdentityV1> {
    let changed = niceness_v1()?.changed_by(change).0 as libc::c_int;
    // SAFETY: the call takes no pointer. The zero stands for this thread alone.
    match unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, changed) } {
        0 => Ok(()),
        _ => Err(io_error_identity_v1(&io::Error::last_os_error())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Promise class: durable invariant (spec 38 §1.17).
    ///
    /// MEASURED: answers of the call with and without an error of its own, each after an
    /// older error. CLAIMED: -1 is a niceness unless the call itself failed, an answer that is
    /// no niceness is `Unsupported`, and an error keeps its kind. THE GAP: the call is stated
    /// here; `cat_host_niceness` asks the system.
    #[test]
    fn minus_one_is_a_niceness_unless_the_call_failed() {
        let ask = |errno: Option<libc::c_int>, answer| {
            set_errno(libc::EACCES);
            niceness_from(|| {
                errno.into_iter().for_each(set_errno);
                answer
            })
        };
        assert_eq!(ask(None, -1), Ok(NicenessV1(-1)));
        assert_eq!(ask(Some(libc::EACCES), -1), Err(IoErrorIdentityV1::PermissionDenied));
        assert_eq!(ask(Some(libc::EPERM), -1), Err(IoErrorIdentityV1::Other(libc::EPERM)));
        for number in [-20, 0, 6, 19] {
            assert_eq!(ask(None, number), Ok(NicenessV1(number.into())));
        }
        for number in [-21, 20] {
            assert_eq!(ask(None, number), Err(IoErrorIdentityV1::Unsupported), "{number}");
        }
    }

    /// Promise class: durable invariant (spec 38 §1.11.5).
    ///
    /// MEASURED: the one way to make a change, at both ends and beyond them, and the sums that
    /// changes give at both ends of the niceness and between them. CLAIMED: a change keeps its
    /// sign and size, and every sum is a niceness. THE GAP: that Ken cuts a larger change is
    /// seen in `cat_host_niceness`.
    #[test]
    fn a_change_is_added_and_the_sum_is_cut() {
        for (lowers, amount) in [(false, 0), (false, 1), (false, 39), (true, 1), (true, 39)] {
            let change = NicenessChangeV1::of(lowers, amount).unwrap();
            assert_eq!((change.lowers(), change.amount()), (lowers, amount));
        }
        for (lowers, amount) in [(true, 0), (false, 40), (true, 40), (false, u64::MAX)] {
            assert_eq!(NicenessChangeV1::of(lowers, amount), None, "{lowers} {amount}");
        }
        for (from, lowers, amount, to) in [
            (4, false, 3, 7),
            (4, true, 3, 1),
            (4, false, 0, 4),
            (0, true, 1, -1),
            (18, false, 2, 19),
            (-19, true, 2, -20),
            (-20, false, 39, 19),
            (19, true, 39, -20),
        ] {
            let change = NicenessChangeV1::of(lowers, amount).unwrap();
            assert_eq!(NicenessV1(from).changed_by(change), NicenessV1(to), "{from} {change:?}");
        }
    }
}
