//! The host calls that look at an entry before an operation acts on it, by
//! name, so that a test can make one of them fail. Outside tests `looked`
//! gives back the answer that it is given.
//!
//! This is not in `lib.rs` because the build script reads that file for the
//! system calls it uses, and stops at the first part that is only for tests.

use std::io;

use rustix::fs::{FileType, RawDirEntry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// `held_link_at` holds the entry.
    Hold,
    /// It asks the held entry whether it is a link.
    Kind,
    /// It reads the text of the link.
    Text,
    /// It asks for the owner of the link.
    Owner,
    /// It asks for the mode and owner of the directory with the link.
    Directory,
    /// `remove_directory_tree` asks whether the entry is a directory.
    Removal,
    /// `read_directory_batch` takes the next entry, which may read the
    /// directory.
    Read,
    /// It asks for the kind of an entry that was read without one.
    EntryKind,
}

pub(crate) fn looked<T>(look: Look, answer: io::Result<T>) -> io::Result<T> {
    #[cfg(test)]
    if let Some(errno) = take_failure(look) {
        return Err(io::Error::from_raw_os_error(errno));
    }
    let _ = look;
    answer
}

#[cfg(test)]
thread_local! {
    static FAILURE: std::cell::Cell<Option<(Look, i32)>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn take_failure(look: Look) -> Option<i32> {
    FAILURE.with(|slot| {
        let (failing, errno) = slot.get()?;
        (failing == look).then(|| {
            slot.set(None);
            errno
        })
    })
}

/// Runs `run` with the first `look` on this thread answering `errno`.
#[cfg(test)]
pub(crate) fn with_failing_look<T>(look: Look, errno: i32, run: impl FnOnce() -> T) -> T {
    FAILURE.with(|slot| slot.set(Some((look, errno))));
    let result = run();
    let left = FAILURE.with(std::cell::Cell::take);
    assert!(left.is_none(), "nothing came to {look:?}");
    result
}

/// The kind that the directory read gave for `entry`. Some file systems give
/// none, and a test can say so for one that does.
pub(crate) fn reported_kind(entry: &RawDirEntry<'_>) -> FileType {
    #[cfg(test)]
    if hide_kind(entry.file_name().to_bytes()) {
        return FileType::Unknown;
    }
    entry.file_type()
}

#[cfg(test)]
thread_local! {
    static ON_ENTRY: std::cell::RefCell<Option<Box<dyn FnMut(&[u8])>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn hide_kind(name: &[u8]) -> bool {
    ON_ENTRY.with(|slot| slot.borrow_mut().as_mut().map(|run| run(name)).is_some())
}

/// Runs `run` with every directory read on this thread giving no kinds. Each
/// entry's name goes to `on_entry` before its kind is asked for.
#[cfg(test)]
pub(crate) fn with_no_kinds<T>(
    on_entry: impl FnMut(&[u8]) + 'static,
    run: impl FnOnce() -> T,
) -> T {
    ON_ENTRY.with(|slot| *slot.borrow_mut() = Some(Box::new(on_entry)));
    let result = run();
    ON_ENTRY.with(|slot| *slot.borrow_mut() = None);
    result
}
