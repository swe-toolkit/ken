//! The host calls that look at an entry before an operation acts on it, by
//! name, so that a test can make one of them fail. Outside tests `looked`
//! gives back the answer that it is given.
//!
//! This is not in `lib.rs` because the build script reads that file for the
//! system calls it uses, and stops at the first part that is only for tests.

use std::io;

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
