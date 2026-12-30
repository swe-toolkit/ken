//! The most memory that a program had in use, measured from a process that needs
//! less than the program itself.
//!
//! The kernel starts a child's peak at that of the process that made it. A test
//! process holds what the rows before the one that measures have left, which can be
//! more than a small program needs. So the row starts the test binary once more,
//! for [`HELPER`] alone, and that fresh process starts the program.

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Linux's default soft limit, which every measured program gets
/// (`agent/playbooks/tools/stated-stacks.md`).
const STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

/// Names the file that holds the request.
const REQUEST: &str = "KEN_TEST_PEAK_MEMORY_REQUEST";

/// The row below, without the path of this module.
const HELPER: &str = "helper_that_starts_the_measured_program";

/// The most memory, in KiB, that `program` had in use. It runs in `directory`
/// with `arguments` and `input`, and has to end with status 7. `directory` also
/// takes the request and the answer of the helper.
pub fn most_memory(program: &Path, directory: &Path, arguments: &[&str], input: &Path) -> i64 {
    let [request, answer] = ["peak-request", "peak-answer"].map(|name| directory.join(name));
    let _ = std::fs::remove_file(&answer);
    // Arguments of the test binary would be filters, and there can be thousands.
    let paths = [program, directory, input, &answer].map(|path| path.to_str().unwrap());
    let lines = paths.iter().chain(arguments).copied().collect::<Vec<_>>();
    std::fs::write(&request, lines.join("\0")).unwrap();
    // The name of this module inside the test binary.
    let module = module_path!().split_once("::").unwrap().1;
    let helper = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("{module}::{HELPER}"), "--nocapture"])
        .env(REQUEST, &request)
        .output()
        .unwrap();
    // A name that matches no row ends well too, so the answer has to be there.
    let peak = std::fs::read_to_string(&answer).ok();
    let peak = peak.and_then(|peak| peak.parse().ok());
    match peak {
        Some(peak) if helper.status.success() => peak,
        _ => panic!(
            "no measurement: {}\n{}{}",
            helper.status,
            String::from_utf8_lossy(&helper.stdout),
            String::from_utf8_lossy(&helper.stderr)
        ),
    }
}

/// No test of its own: without a request it returns at once.
#[test]
fn helper_that_starts_the_measured_program() {
    let Some(request) = std::env::var_os(REQUEST) else {
        return;
    };
    let request = std::fs::read_to_string(request).unwrap();
    let mut lines = request.split('\0');
    let [program, directory, input, answer] = [(); 4].map(|()| lines.next().unwrap());
    let mut command = Command::new(program);
    command
        .current_dir(directory)
        .args(lines)
        .stdin(File::open(input).unwrap())
        .stdout(Stdio::null());
    // SAFETY: the forked process alone gets the stated stack, through two
    // async-signal-safe calls.
    unsafe {
        command.pre_exec(|| {
            let mut limit = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::getrlimit(libc::RLIMIT_STACK, &mut limit) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            limit.rlim_cur = STACK_BYTES;
            if libc::setrlimit(libc::RLIMIT_STACK, &limit) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let id = libc::pid_t::try_from(command.spawn().unwrap().id()).unwrap();
    let mut status = 0;
    // SAFETY: a `rusage` of zeros is valid. The child is this process's own and is
    // waited for only here, and both pointers are valid for the call.
    let (waited, usage) = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        (libc::wait4(id, &mut status, 0, &mut usage), usage)
    };
    assert_eq!(waited, id, "wait4: {}", std::io::Error::last_os_error());
    assert!(libc::WIFEXITED(status), "status {status}");
    assert_eq!(libc::WEXITSTATUS(status), 7);
    // The number is the program's own only if this process has needed less.
    // `getrusage` would not do here: it also counts what cargo needed.
    let own = std::fs::read_to_string("/proc/self/status").unwrap();
    let own = own.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let own = own.and_then(|own| own.trim().strip_suffix(" kB")?.parse().ok());
    let own: i64 = own.expect("the peak of this process");
    assert!(
        own < usage.ru_maxrss,
        "the helper used {own} KiB, and the program no more than {}",
        usage.ru_maxrss
    );
    std::fs::write(answer, usage.ru_maxrss.to_string()).unwrap();
}
