//! Runs a test behind `owners.c`, a library that stands before the C library. It states the
//! accounts and who has each file, and notes every change of an owner or a mode. GNU's answers
//! were recorded behind the same library, so no row depends on the user of the test.
#![allow(dead_code)] // Only a test of owners starts the library.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

use super::{Entry, Seen};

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

/// Who has a file, and its mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rights {
    pub user: u32,
    pub group: u32,
    pub mode: u32,
}

impl Rights {
    /// What the mode allows to a user who is in these groups.
    fn allow(self, user: u32, groups: &[u32]) -> u32 {
        let class = match (user == self.user, groups.contains(&self.group)) {
            (true, _) => 6,
            (false, true) => 3,
            (false, false) => 0,
        };
        self.mode >> class & 0o7
    }

    /// Whether these rights allow nothing to anybody, and let nobody act as another, unless
    /// `last` does so too. Only `maker`, who runs the tool, may do more for a while.
    fn are_within(self, last: Rights, maker: u32) -> bool {
        let nobody = 65_534;
        let users = [self.user, last.user, nobody];
        let groups = [
            &[][..],
            &[self.group],
            &[last.group],
            &[self.group, last.group],
        ];
        let reached = users.iter().filter(|user| **user != maker).all(|user| {
            let more = |groups| self.allow(*user, groups) & !last.allow(*user, groups);
            groups.iter().all(|groups| more(groups) == 0)
        });
        let acts_as = |bit, same| self.mode & bit == 0 || same && last.mode & bit != 0;
        reached
            && acts_as(0o4000, self.user == last.user)
            && acts_as(0o2000, self.group == last.group)
    }
}

/// Whether nobody could do more with a file for a while than in the end, but for the user of the
/// tool.
pub fn no_right_is_lent(states: &[Rights]) -> bool {
    let (maker, last) = (states[0].user, states[states.len() - 1]);
    states.iter().all(|state| state.are_within(last, maker))
}

/// Whether a file gave nothing to its group and to others at the moment when it changed hands.
pub fn is_closed_when_it_changes_hands(states: &[Rights]) -> bool {
    let stays = |one: Rights, next: Rights| (one.user, one.group) == (next.user, next.group);
    let mut steps = states.windows(2);
    steps.all(|step| stays(step[0], step[1]) || step[0].mode & 0o077 == 0)
}

/// The rights that the new file `entry` had one after the other, from the first change on. The
/// file belonged to `maker` and to its group then.
pub fn rights_of(entry: &Entry, seen: &Seen, maker: (u32, u32)) -> Vec<Rights> {
    let (mut user, mut group) = maker;
    let mut states = Vec::new();
    for line in String::from_utf8(seen.owners.clone()).unwrap().lines() {
        let (is_mode, line) = match line.strip_prefix("mode ") {
            Some(line) => (true, line),
            None => (false, line),
        };
        let words: Vec<u64> = line.split(' ').map(|word| word.parse().unwrap()).collect();
        if (words[0], words[1]) != entry.file {
            continue;
        }
        let mode = *words.last().unwrap() as u32;
        states.push(Rights { user, group, mode });
        let left = u64::from(u32::MAX);
        if let (false, [_, _, to_user, to_group, 0, _]) = (is_mode, &words[..]) {
            user = if *to_user == left {
                user
            } else {
                *to_user as u32
            };
            group = if *to_group == left {
                group
            } else {
                *to_group as u32
            };
        }
    }
    let mode = entry.mode;
    states.push(Rights { user, group, mode });
    states
}
