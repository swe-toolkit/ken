//! Linux timerfd leaves for process-local monotonic deadlines.

#![allow(unsafe_code)]

use super::*;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

fn last_error() -> IoErrorIdentityV1 {
    crate::io_error_identity_v1(&io::Error::last_os_error())
}

pub(super) fn open() -> Result<OwnedFd, IoErrorIdentityV1> {
    // SAFETY: no pointer arguments; success returns a fresh descriptor.
    let fd = unsafe {
        libc::timerfd_create(
            libc::CLOCK_MONOTONIC,
            libc::TFD_NONBLOCK | libc::TFD_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(last_error());
    }
    // SAFETY: the successful call transferred ownership of the descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn timespec(ns: i128) -> Result<libc::timespec, IoErrorIdentityV1> {
    const SECOND: i128 = 1_000_000_000;
    Ok(libc::timespec {
        tv_sec: (ns / SECOND)
            .try_into()
            .map_err(|_| IoErrorIdentityV1::InvalidInput)?,
        tv_nsec: (ns % SECOND) as _,
    })
}

fn set(
    fd: BorrowedFd<'_>,
    flags: libc::c_int,
    spec: libc::itimerspec,
) -> Result<(), IoErrorIdentityV1> {
    // SAFETY: fd is borrowed, spec is initialized, and no old value is requested.
    if unsafe { libc::timerfd_settime(fd.as_raw_fd(), flags, &spec, std::ptr::null_mut()) } < 0 {
        return Err(last_error());
    }
    Ok(())
}

pub(super) fn arm(
    fd: BorrowedFd<'_>,
    first: u64,
    period: Option<u64>,
) -> Result<(), IoErrorIdentityV1> {
    // Read the process clock first: sampling skew can delay expiry, not advance it.
    let ken_now = monotonic_nanoseconds_v1() as i128;
    let mut raw_now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: raw_now is writable for one timespec.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut raw_now) } < 0 {
        return Err(last_error());
    }
    let raw_now = i128::from(raw_now.tv_sec) * 1_000_000_000 + i128::from(raw_now.tv_nsec);
    let absolute = (raw_now + i128::from(first) - ken_now).max(1);
    set(
        fd,
        libc::TFD_TIMER_ABSTIME,
        libc::itimerspec {
            it_value: timespec(absolute)?,
            it_interval: timespec(i128::from(period.unwrap_or(0)))?,
        },
    )
}

pub(super) fn disarm(fd: BorrowedFd<'_>) -> Result<(), IoErrorIdentityV1> {
    set(
        fd,
        0,
        libc::itimerspec {
            it_value: timespec(0)?,
            it_interval: timespec(0)?,
        },
    )
}

pub(super) fn take(fd: BorrowedFd<'_>) -> Result<Option<u64>, SemanticErrorV1> {
    event_counter::take(fd)
}

impl ResourceTableV1 {
    pub(super) fn monotonic_timer_fd(
        &self,
        timer: ResourceTokenV1,
        bindings: &mut Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    ) -> Result<BorrowedFd<'_>, SemanticErrorV1> {
        let (owner, identity, _) = self
            .typed_owner(timer, ResourceKindV1::MonotonicTimer)
            .map_err(SemanticErrorV1::Resource)?;
        let ResourceOwnerV1::MonotonicTimer(fd) = owner else {
            unreachable!("validated monotonic timer kind")
        };
        bindings.push((ResourceBindingRole::Target, identity));
        Ok(fd.as_fd())
    }
}
