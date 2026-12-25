//! Starts a program with an environment of raw entries. `Command` cannot: it
//! keeps one entry for each name, sorts them, and takes none without `=`.

use std::ffi::{CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::Command;

/// Makes `command` start with exactly `entries` as its environment, in that
/// order. Call it last: it takes the program, which must be an absolute path,
/// and the arguments as they are now.
pub fn set_exact_environment(command: &mut Command, entries: &[&[u8]]) {
    let string = |text: &OsStr| CString::new(text.as_bytes()).unwrap();
    let argv: Vec<CString> = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(string)
        .collect();
    let entries: Vec<CString> = entries
        .iter()
        .map(|entry| CString::new(*entry).unwrap())
        .collect();
    // The addresses of the strings, and the null pointer that ends them.
    let addresses = |all: &[CString]| -> Vec<usize> {
        let each = all.iter().map(|one| one.as_ptr() as usize);
        each.chain([0]).collect()
    };
    let (argv_at, entries_at) = (addresses(&argv), addresses(&entries));
    // SAFETY: the forked child calls only `execve`, which is async-signal-safe.
    // Both lists end with a null pointer, and the closure owns the strings that
    // they point to, so the addresses stay valid.
    unsafe {
        command.pre_exec(move || {
            let _owned = (&argv, &entries);
            let argv = argv_at.as_ptr().cast::<*const libc::c_char>();
            libc::execve(*argv, argv, entries_at.as_ptr().cast());
            Err(std::io::Error::last_os_error())
        });
    }
}
