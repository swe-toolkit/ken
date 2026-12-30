//! The whole-file operations on an entry that a link on the proc file system led
//! to (`ResolvedV1::Reached`, spec 38 §1.12.1). The entry may have no name, so
//! each opens the held entry itself. Both executors call these.
//!
//! A FIFO answers as one that a path names does, and it is asked for before the
//! open, which could wait for the other end.

use std::io;

use crate::{CreatePolicyV1, FileKind, HostResult, OpenRequest, RootedHandle};

/// The entry opened to be read as a whole.
pub fn open_reached_v1(entry: &RootedHandle) -> HostResult<RootedHandle> {
    if crate::holds_fifo(entry)? {
        return Err(crate::fifo_has_no_offset_v1().into());
    }
    crate::open_held(entry, OpenRequest::Read)
}

pub fn write_reached_v1(
    entry: &RootedHandle,
    policy: CreatePolicyV1,
    bytes: &[u8],
) -> HostResult<()> {
    let refused = |kind: io::ErrorKind| Err(io::Error::from(kind).into());
    match policy {
        CreatePolicyV1::CreateNew | CreatePolicyV1::CreateNewPrivate => {
            refused(io::ErrorKind::AlreadyExists)
        }
        // An existing file is kept without being opened.
        CreatePolicyV1::CreateOrKeep => match crate::metadata(entry)?.kind {
            FileKind::Directory => refused(io::ErrorKind::IsADirectory),
            FileKind::File | FileKind::Symlink | FileKind::Other => Ok(()),
        },
        CreatePolicyV1::CreateOrTruncate if crate::holds_fifo(entry)? => {
            refused(io::ErrorKind::InvalidInput)
        }
        CreatePolicyV1::CreateOrTruncate => {
            crate::write_new(&crate::open_held(entry, OpenRequest::CreateOrTruncate)?, bytes)
        }
    }
}

pub fn append_reached_v1(entry: &RootedHandle, bytes: &[u8]) -> HostResult<()> {
    if crate::holds_fifo(entry)? {
        return Err(crate::fifo_has_no_offset_v1().into());
    }
    crate::append(&crate::open_held(entry, OpenRequest::AppendOrCreate)?, bytes)
}
