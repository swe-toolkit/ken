//! Whether a native service waits for its next event, or looks for it.

use std::fs;
use std::time::Duration;

/// How long the service is watched, and how often until it must have settled.
const WINDOW: Duration = Duration::from_secs(1);
const WINDOWS: usize = 20;

/// The processor time of the process in clock ticks, and how often it has been
/// taken off the processor. Only a process that did not run at all keeps both.
fn activity(pid: u32) -> [u64; 4] {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).expect("a live process");
    // The name in parentheses may hold spaces; `utime` and `stime` are the 14th
    // and 15th fields, and the state after the name is the third.
    let (_, fields) = stat.rsplit_once(") ").expect("a process name");
    let fields: Vec<&str> = fields.split(' ').collect();
    let status = fs::read_to_string(format!("/proc/{pid}/status")).expect("a live process");
    let switches = |name: &str| {
        let line = status.lines().find_map(|line| line.strip_prefix(name));
        let count = line.expect("Linux reports it").trim();
        count.parse().expect("a number")
    };
    [
        fields[11].parse().expect("a number"),
        fields[12].parse().expect("a number"),
        switches("voluntary_ctxt_switches:"),
        switches("nonvoluntary_ctxt_switches:"),
    ]
}

/// The service has nothing to do now. It must have one thread, and it must not
/// run at all for a second. It gets a few tries, because the end of its last
/// request may still be running on a loaded machine.
#[track_caller]
pub fn assert_waits_for_an_event(pid: u32) {
    let threads = fs::read_dir(format!("/proc/{pid}/task"))
        .expect("a live process")
        .count();
    assert_eq!(threads, 1, "the service has one thread");
    let mut before = activity(pid);
    for _ in 0..WINDOWS {
        std::thread::sleep(WINDOW);
        let after = activity(pid);
        if after == before {
            return;
        }
        before = after;
    }
    panic!("the service runs without an event: {before:?} after {WINDOWS} s");
}
