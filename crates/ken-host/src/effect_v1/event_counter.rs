//! Linux eventfd leaves for nonblocking readiness counters.

#![allow(unsafe_code)]

use super::*;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

pub(super) fn open() -> Result<OwnedFd, IoErrorIdentityV1> {
    // SAFETY: no pointer arguments; success returns a fresh descriptor.
    let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
    if fd < 0 {
        return Err(crate::io_error_identity_v1(&std::io::Error::last_os_error()));
    }
    // SAFETY: the descriptor was created by the successful call above.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn transfer(result: libc::ssize_t, width: usize) -> Result<Option<()>, SemanticErrorV1> {
    if result < 0 {
        let error = std::io::Error::last_os_error();
        if error
            .raw_os_error()
            .is_some_and(|errno| errno == libc::EAGAIN || errno == libc::EWOULDBLOCK)
        {
            return Ok(None);
        }
        return Err(SemanticErrorV1::Io(crate::io_error_identity_v1(&error)));
    }
    if result as usize != width {
        return Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds));
    }
    Ok(Some(()))
}

pub(super) fn add(fd: BorrowedFd<'_>, amount: u64) -> Result<Option<()>, SemanticErrorV1> {
    let bytes = amount.to_ne_bytes();
    // SAFETY: fd is borrowed; bytes is readable for its full length.
    let result = unsafe { libc::write(fd.as_raw_fd(), bytes.as_ptr().cast(), bytes.len()) };
    transfer(result, bytes.len())
}

pub(super) fn take(fd: BorrowedFd<'_>) -> Result<Option<u64>, SemanticErrorV1> {
    let mut bytes = [0; size_of::<u64>()];
    // SAFETY: fd is borrowed; bytes is writable for its full length.
    let result = unsafe { libc::read(fd.as_raw_fd(), bytes.as_mut_ptr().cast(), bytes.len()) };
    transfer(result, bytes.len()).map(|completed| completed.map(|()| u64::from_ne_bytes(bytes)))
}

impl ResourceTableV1 {
    pub(super) fn event_counter_fd(
        &self,
        counter: ResourceTokenV1,
        bindings: &mut Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    ) -> Result<BorrowedFd<'_>, SemanticErrorV1> {
        let (owner, identity, _) = self
            .typed_owner(counter, ResourceKindV1::EventCounter)
            .map_err(SemanticErrorV1::Resource)?;
        let ResourceOwnerV1::EventCounter(fd) = owner else {
            unreachable!("validated event counter kind")
        };
        bindings.push((ResourceBindingRole::Target, identity));
        Ok(fd.as_fd())
    }
}
