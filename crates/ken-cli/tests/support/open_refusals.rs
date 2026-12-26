//! Reasons for which Linux refuses to open a file that is there and may be
//! written.

use std::fs::File;
use std::io::{Error, Result};
use std::os::fd::AsRawFd;
use std::path::Path;

/// Every later `openat` with `O_CREAT` fails with `EACCES`, in this process and
/// in those that it starts. In a sticky folder that others may write to,
/// `fs.protected_regular` does the same for a file of another user. The calls
/// are async-signal-safe.
pub fn refuse_to_create() -> Result<()> {
    let step = |code: u32, k: u32, jf: u8| libc::sock_filter {
        code: code as u16,
        jt: 0,
        jf,
        k,
    };
    let load = libc::BPF_LD | libc::BPF_W | libc::BPF_ABS;
    let answer = libc::BPF_RET | libc::BPF_K;
    let flags = std::mem::offset_of!(libc::seccomp_data, args) + 2 * 8;
    let filter = [
        step(load, std::mem::offset_of!(libc::seccomp_data, nr) as u32, 0),
        step(
            libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K,
            libc::SYS_openat as u32,
            3,
        ),
        // The low half of the third argument.
        step(load, flags as u32, 0),
        step(
            libc::BPF_JMP | libc::BPF_JSET | libc::BPF_K,
            libc::O_CREAT as u32,
            1,
        ),
        step(answer, libc::SECCOMP_RET_ERRNO | libc::EACCES as u32, 0),
        step(answer, libc::SECCOMP_RET_ALLOW, 0),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_ptr().cast_mut(),
    };
    // SAFETY: `program` and the filter it points to outlive the calls.
    let installed = unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
            && libc::syscall(
                libc::SYS_seccomp,
                libc::SECCOMP_SET_MODE_FILTER,
                0,
                &program,
            ) == 0
    };
    if installed {
        Ok(())
    } else {
        Err(Error::last_os_error())
    }
}

/// From Linux's `fcntl.h`; `libc` does not have it.
const F_SETSIG: libc::c_int = 10;

/// Holds a lease on the file until the answer is dropped. An open to write that
/// may not wait then fails with `EAGAIN`, and any other waits.
pub fn lease(path: &Path) -> File {
    let file = File::open(path).unwrap();
    // SAFETY: the descriptor is open, and both commands take a number. The
    // signal for a waiting open is one that is ignored by default.
    let held = unsafe {
        libc::fcntl(file.as_raw_fd(), F_SETSIG, libc::SIGURG) == 0
            && libc::fcntl(file.as_raw_fd(), libc::F_SETLEASE, libc::F_RDLCK) == 0
    };
    assert!(
        held,
        "lease on {}: {}",
        path.display(),
        Error::last_os_error()
    );
    file
}
