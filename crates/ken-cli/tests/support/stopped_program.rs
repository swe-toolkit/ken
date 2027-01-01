//! Stops a program and lets it go on, as Ctrl-Z and `fg` do.

use std::fs;
use std::io::{self, Read};
use std::thread;
use std::time::{Duration, Instant};

/// For each step. A loaded machine may take long to come to rest.
const PATIENCE: Duration = Duration::from_secs(120);

/// A group at rest has not run for this long.
const REST: Duration = Duration::from_millis(300);

/// For each process of the group: its state, and its processor time in clock ticks. The state is
/// that of the first thread, and the time is that of all of them.
fn processes(group: u32) -> Vec<(u32, char, u64)> {
    let mut found = Vec::new();
    for entry in fs::read_dir("/proc").expect("read /proc").flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse().ok())
        else {
            continue;
        };
        // A process may end between the two reads.
        let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        // The name in parentheses may hold spaces. After it stand the state, the parent and the
        // group, and the two times are the 12th and the 13th field.
        let (_, fields) = stat.rsplit_once(") ").expect("a process name");
        let fields: Vec<&str> = fields.split(' ').collect();
        if fields[2].parse() == Ok(group) {
            let ticks = |index: usize| fields[index].parse::<u64>().expect("a number");
            let state = fields[0].chars().next().expect("a state");
            found.push((pid, state, ticks(11) + ticks(12)));
        }
    }
    found.sort_unstable();
    found
}

fn send(group: u32, signal: i32) {
    // SAFETY: the callers pass the group that their own child leads, and have not reaped it.
    let sent = unsafe { libc::kill(-(group as i32), signal) };
    assert_eq!(sent, 0, "{}", io::Error::last_os_error());
}

/// Stops the process group of `leader` once all of it waits.
#[track_caller]
pub fn stop_the_waiting(leader: u32) {
    let started = Instant::now();
    let mut before = processes(leader);
    loop {
        thread::sleep(REST);
        let now = processes(leader);
        if now == before && now.iter().all(|(_, state, _)| matches!(state, 'S' | 'Z')) {
            break;
        }
        assert!(
            started.elapsed() < PATIENCE,
            "the program does not come to rest: {now:?}"
        );
        before = now;
    }
    send(leader, libc::SIGSTOP);
    loop {
        // A tracer, as in CI, makes the letter a small one.
        let now = processes(leader);
        if now
            .iter()
            .all(|(_, state, _)| matches!(state, 'T' | 't' | 'Z'))
        {
            return;
        }
        assert!(
            started.elapsed() < PATIENCE,
            "the program is not stopped: {now:?}"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// Lets the process group of `leader` go on.
#[track_caller]
pub fn go_on(leader: u32) {
    send(leader, libc::SIGCONT);
}

/// Reads once, and again for as long as a signal ends the read.
///
/// The parent is told when its child stops and when it goes on. It ignores that signal, but
/// under a tracer, as in CI, the signal reaches it all the same, and a read from a socket with a
/// timeout then ends as interrupted. `Read::read` hands that on. The other readers of `std`, such
/// as `read_exact` and `read_until`, go on by themselves.
#[allow(
    dead_code,
    reason = "not every test that stops a program reads by itself"
)]
pub fn read_past_signals(from: &mut impl Read, into: &mut [u8]) -> io::Result<usize> {
    loop {
        match from.read(into) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            done => return done,
        }
    }
}
