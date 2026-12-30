//! Runs a test behind `owners.c`, a library that stands before the C library. It states the
//! accounts and who has each file, and notes every change of an owner. GNU's answers were
//! recorded behind the same library, so no row depends on the user of the test.
#![allow(dead_code)] // Only a test of owners starts the library.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

const OWNERS: &str = include_str!("../fixtures/coreutils_chown/owners.c");

/// Set in a process that runs behind the library.
const BEHIND_OWNERS: &str = "TEST_BEHIND_OWNERS";

/// Whether this process runs behind the library. If it does not, this starts the test of this
/// name again in one that does, and waits for it to pass.
pub fn is_behind_owners(test: &str) -> bool {
    if std::env::var_os(BEHIND_OWNERS).is_some() {
        return true;
    }
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let (source, library) = (work.path().join("owners.c"), work.path().join("owners.so"));
    std::fs::write(&source, OWNERS).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"])
        .args([&library, &source]);
    assert!(cc.status().unwrap().success(), "compile owners.c");
    let ran = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env("LD_PRELOAD", library)
        .env(BEHIND_OWNERS, "1")
        .output()
        .unwrap();
    let output = String::from_utf8_lossy(&ran.stdout);
    eprintln!("{output}{}", String::from_utf8_lossy(&ran.stderr));
    assert!(
        ran.status.success(),
        "{test} behind the library: {}",
        ran.status
    );
    assert!(output.contains("1 passed"), "{test} did not run behind it");
    false
}

/// From here on the owners in this process are those of the file `stated`, and each change is
/// noted in `log`. Without the library nothing happens.
pub fn start(stated: &Path, log: &Path) {
    // SAFETY: the name ends in a zero byte.
    let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"start_owners".as_ptr()) };
    if found.is_null() {
        return;
    }
    // SAFETY: `owners.c` defines the function with these two parameters.
    let start: extern "C" fn(*const libc::c_char, *const libc::c_char) =
        unsafe { std::mem::transmute(found) };
    let [stated, log] =
        [stated, log].map(|path| CString::new(path.as_os_str().as_bytes()).unwrap());
    start(stated.as_ptr(), log.as_ptr());
}
