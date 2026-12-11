use std::path::Path;

/// The shell redirect and the Rust probe both create the file before writing
/// the PID. Leave missing, empty, or invalid records to the caller's existing
/// readiness poll. Only a positive PID can identify the child to signal.
pub fn read_ready_pid(path: &Path) -> Option<libc::pid_t> {
    let text = std::fs::read_to_string(path).ok()?;
    let pid = text.trim().parse::<libc::pid_t>().ok()?;
    (pid > 0).then_some(pid)
}
