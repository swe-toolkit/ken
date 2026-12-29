//! RT-HOST-ACCOUNT-NAMES: the names and numbers of users and groups (spec 38
//! §1.17), through `Capability.System.Host`.
//!
//! One program asks for every account that its arguments name; `ken run` and the
//! native executable run it. The answers about this machine are held against what
//! the C library tells this test, for the accounts of a CI machine are not ours.
//! What no machine shows by itself, such as a database that fails, comes from a
//! library that stands before the C library and answers in its place.
//!
//! Seeds: `conformance/surface/ffi-io/seed-system-host-facts.md`.

#![cfg(target_os = "linux")]

use std::ffi::{CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

const KEN: &str = env!("CARGO_BIN_EXE_ken");
/// The native program has room for a list of 65,536 groups.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":1048576,"words":8388608,"data_bytes":67108864,"native_int_limbs":1048576},"persistent":{"nodes":1048576,"words":8388608,"data_bytes":67108864,"native_int_limbs":1048576}}"#;

const BUILD_DEADLINE: Duration = Duration::from_secs(600);
const RUN_DEADLINE: Duration = Duration::from_secs(120);

/// Runs the command and ends it, with all its children, at the deadline; its
/// status then has no exit code. This is not the tool `timeout`, because that of
/// uutils takes no argument that is not UTF-8, and some names here are not.
fn within(deadline: Duration, command: &mut Command) -> Output {
    let child = command
        .env_remove("RUST_MIN_STACK")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let group = child.id() as libc::pid_t;
    let (ended, end) = channel::<()>();
    let watch = thread::spawn(move || {
        if end.recv_timeout(deadline) == Err(RecvTimeoutError::Timeout) {
            // SAFETY: the group is that of the child, which nobody has waited for.
            unsafe { libc::kill(-group, libc::SIGKILL) };
        }
    });
    let output = child.wait_with_output().unwrap();
    drop(ended);
    watch.join().unwrap();
    output
}

/// The program in both lanes, built once for each test process.
struct Lanes {
    _work: tempfile::TempDir,
    source: PathBuf,
    native: PathBuf,
}

fn lanes() -> &'static Lanes {
    static LANES: OnceLock<Lanes> = OnceLock::new();
    LANES.get_or_init(|| {
        let work = tempfile::tempdir().unwrap();
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/system_accounts.ken");
        let (artifact, profile) = (work.path().join("artifact"), work.path().join("profile.json"));
        std::fs::write(&profile, PROFILE).unwrap();
        std::fs::create_dir(&artifact).unwrap();
        let mut build = Command::new(KEN);
        build.arg("native-build").args([&source, &artifact, &profile]);
        let built = within(BUILD_DEADLINE, &mut build);
        assert!(built.status.success(), "{built:?}");
        let native = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
        Lanes { _work: work, source, native }
    })
}

/// One question, as the program takes it, and the line that answers it.
type Row = (&'static str, Vec<u8>, Vec<u8>);

fn row(way: &'static str, what: impl AsRef<[u8]>, answer: impl AsRef<[u8]>) -> Row {
    (way, what.as_ref().to_vec(), answer.as_ref().to_vec())
}

/// Asks all the questions in one run of each lane, with `prepare` applied to the
/// process before it starts, and compares every answer. An answer may have more
/// than one line, as that of `fixed` has, and may contain any octet.
fn both_lanes_answer(rows: &[Row], prepare: impl Fn(&mut Command)) {
    let lanes = lanes();
    let mut interpreted = Command::new(KEN);
    interpreted.arg("run").arg(&lanes.source).arg("--");
    for (lane, mut command) in
        [("ken run", interpreted), ("native", Command::new(&lanes.native))]
    {
        prepare(&mut command);
        for (way, what, _) in rows {
            command.args(way.split(' ')).arg(OsStr::from_bytes(what));
        }
        let output = within(RUN_DEADLINE, &mut command);
        assert_eq!(output.status.code(), Some(0), "{lane}: {output:?}");
        assert!(output.stderr.is_empty(), "{lane}: {output:?}");
        let mut rest = &output.stdout[..];
        for (way, what, answer) in rows {
            let line = [&answer[..], b"\n"].concat();
            rest = rest.strip_prefix(&line[..]).unwrap_or_else(|| {
                let (what, answer) = (what.escape_ascii(), answer.escape_ascii());
                panic!("{lane}: {way} {what}: not {answer}: {}", rest.escape_ascii())
            });
        }
        assert!(rest.is_empty(), "{lane}: {}", rest.escape_ascii());
    }
}

/// What the C library says here, without Ken. The buffer is large, so a record of
/// this machine fits at once.
mod told {
    use super::*;

    fn record<Raw>(
        call: impl FnOnce(*mut Raw, *mut libc::c_char, usize, *mut *mut Raw) -> libc::c_int,
        read: impl FnOnce(&Raw) -> Vec<u8>,
    ) -> Option<Vec<u8>> {
        let mut buffer = vec![0 as libc::c_char; 1 << 24];
        let mut record = std::mem::MaybeUninit::<Raw>::zeroed();
        let mut result = std::ptr::null_mut();
        let status = call(record.as_mut_ptr(), buffer.as_mut_ptr(), buffer.len(), &mut result);
        assert_eq!(status, 0, "the C library fails: {}", std::io::Error::from_raw_os_error(status));
        // SAFETY: a result that is not null points to the record above, whose
        // texts lie in the buffer above.
        unsafe { result.as_ref() }.map(read)
    }

    fn text(name: *const libc::c_char) -> Vec<u8> {
        // SAFETY: the C library ends each name with a zero.
        unsafe { CStr::from_ptr(name) }.to_bytes().to_vec()
    }

    fn user(raw: &libc::passwd) -> Vec<u8> {
        let numbers = format!(" {} {}", raw.pw_uid, raw.pw_gid);
        [b"user ", &text(raw.pw_name)[..], numbers.as_bytes()].concat()
    }

    fn group(raw: &libc::group) -> Vec<u8> {
        [b"group ", &text(raw.gr_name)[..], format!(" {}", raw.gr_gid).as_bytes()].concat()
    }

    // SAFETY of the four: `record` gives writable memory of the lengths that it
    // passes on, and each name ends in a zero.
    pub fn user_by_number(number: u32) -> Option<Vec<u8>> {
        record(|r, b, l, out| unsafe { libc::getpwuid_r(number, r, b, l, out) }, user)
    }
    pub fn user_by_name(name: &CStr) -> Option<Vec<u8>> {
        record(|r, b, l, out| unsafe { libc::getpwnam_r(name.as_ptr(), r, b, l, out) }, user)
    }
    pub fn group_by_number(number: u32) -> Option<Vec<u8>> {
        record(|r, b, l, out| unsafe { libc::getgrgid_r(number, r, b, l, out) }, group)
    }
    pub fn group_by_name(name: &CStr) -> Option<Vec<u8>> {
        record(|r, b, l, out| unsafe { libc::getgrnam_r(name.as_ptr(), r, b, l, out) }, group)
    }

    /// The groups of the user in this answer, with the user's own group first.
    pub fn groups(user: &[u8]) -> (CString, Vec<u32>) {
        let fields: Vec<_> = user.rsplitn(3, |&octet| octet == b' ').collect();
        let own = std::str::from_utf8(fields[0]).unwrap().parse().unwrap();
        let name = CString::new(fields[2].strip_prefix(b"user ").unwrap()).unwrap();
        let mut list = vec![0; 1 << 17];
        let mut count = list.len() as libc::c_int;
        // SAFETY: `list` is writable for `count` numbers.
        let status =
            unsafe { libc::getgrouplist(name.as_ptr(), own, list.as_mut_ptr(), &mut count) };
        assert!(status >= 0, "more than {} groups", list.len());
        list.truncate(count as usize);
        assert!(list.contains(&own));
        (name, list)
    }
}

fn groups_line(groups: &[u32]) -> String {
    groups.iter().fold("groups".to_string(), |line, group| format!("{line} {group}"))
}

/// Durable invariant (spec 38 §1.17). MEASURED: user 0 and group 0 by number and
/// by name, the user of this process with all groups, and a number and a name that
/// nobody has here, in both lanes and beside the C library. CLAIMED: an account is
/// the one that the system knows, a missing one is `None`, and a list of groups is
/// whole, in the order of the system. THE GAP: a machine may have the user of this
/// process in no further group; the stated accounts below have a hundred.
#[test]
fn the_accounts_of_this_machine_are_those_of_the_c_library() {
    let none = || b"none".to_vec();
    let mut rows = vec![
        row("user-number", "0", told::user_by_number(0).unwrap_or_else(none)),
        row("user-name", "root", told::user_by_name(c"root").unwrap_or_else(none)),
        row("group-number", "0", told::group_by_number(0).unwrap_or_else(none)),
        row("group-name", "root", told::group_by_name(c"root").unwrap_or_else(none)),
    ];
    // SAFETY: the two calls take nothing and cannot fail.
    let (uid, gid) = unsafe { (libc::geteuid(), libc::getegid()) };
    let own = told::group_by_number(gid).unwrap_or_else(none);
    rows.push(row("group-number", gid.to_string(), own));
    // The process may run as a number that has no name; root nearly always has one.
    for number in [uid, 0] {
        let user = told::user_by_number(number);
        rows.push(row("user-number", number.to_string(), user.clone().unwrap_or_else(none)));
        if let Some(user) = user {
            let (name, groups) = told::groups(&user);
            let named = told::user_by_name(&name).expect("a user has a name");
            rows.push(row("user-name", name.to_bytes(), named));
            rows.push(row("groups", name.to_bytes(), groups_line(&groups)));
        }
    }
    let absent = |found: &dyn Fn(u32) -> Option<Vec<u8>>| {
        (1_234_567..).find(|&number| found(number).is_none()).unwrap().to_string()
    };
    rows.push(row("user-number", absent(&told::user_by_number), "none"));
    rows.push(row("group-number", absent(&told::group_by_number), "none"));
    let nobody = c"no-such-account-here";
    assert!(told::user_by_name(nobody).is_none() && told::group_by_name(nobody).is_none());
    for way in ["user-name", "group-name", "groups"] {
        rows.push(row(way, nobody.to_bytes(), "none"));
    }
    both_lanes_answer(&rows, |_| {});
}

/// Stands before the C library in both lanes and is the whole database. Each call
/// adds a letter to the file `ACCOUNTS_RECORD`: `U` and `u` for a user by number
/// and by name, `G` and `g` for a group, `l` for a list.
const DATABASE: &str = r#"
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <pwd.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void note(const char *what) {
  int file = open(getenv("ACCOUNTS_RECORD"), O_WRONLY | O_APPEND | O_CREAT, 0600);
  if (file < 0 || write(file, what, 1) != 1 || close(file)) _exit(99);
}

struct account { const char *asked, *name; unsigned number, group; size_t room; int status; };

/* A record needs `room` octets; its name stands at their end. */
static const struct account users[] = {
    {"root", "root", 0, 0, 100, 0},
    {"Ann", "ann", 7, 9, 100, 0},
    {"\xff\xfe", "\xff\xfe", 8, 9, 5000, 0},
    {"most", "most", 10, 9, 1 << 20, 0},
    {"wide", "wide", 11, 9, (1 << 20) + 1, 0},
    {"broken", "broken", 12, 9, 100, EIO},
    {"gone", "gone", 13, 9, 100, ENOENT},
    {"outside", 0, 14, 9, 100, 0},
    {"other", "other", 15, 9, 100, 0},
    {"bob", "bob", 20, 12, 100, 0},
    {"cyd", "cyd", 21, 99, 100, 0},
    {"many", "many", 22, 9, 100, 0},
    {"", "", 23, 9, 100, 0},
    {"last", "last", 4294967295u, 4294967295u, 100, 0},
    {"open", "open", 17, 9, 100, 0},
    {"apart", "apart", 18, 9, 100, 0},
    {"new", "new", 30, 100, 100, 0},
    {"member", "member", 31, 9, 100, 0},
    {"full", "full", 32, 9, 100, 0},
    {0}};
static const struct account groups[] = {
    {"wheel", "wheel", 0, 0, 100, 0},
    {"seven", "seven", 7, 0, 100, 0},
    {"\xfe\xff", "\xfe\xff", 8, 0, 5000, 0},
    {"Staff", "staff", 9, 0, 3 << 20, 0},
    {"wide", "wide", 11, 0, (16 << 20) + 1, 0},
    {"broken", "broken", 12, 0, 100, EIO},
    {"gone", "gone", 13, 0, 100, ENOENT},
    {"outside", 0, 14, 0, 100, 0},
    {"other", "other", 15, 0, 100, 0},
    {"last", "last", 4294967295u, 0, 100, 0},
    {"open", "open", 17, 0, 100, 0},
    {"apart", "apart", 18, 0, 100, 0},
    {"new", "new", 30, 0, 100, 0},
    {"most", "most", 10, 0, 16 << 20, 0},
    {0}};

static char elsewhere[] = "elsewhere";

/* `new` differs at every call, `outside` has its name in no buffer, that of `open`
   has no end there, and `other` has another number than the one asked for. `apart` is
   filled in as any other, but the result points to a copy and not to the record given.
   `*found` is null for an account that is not there. */
static int find(const struct account *all, const char *name, unsigned number, char *buffer,
                size_t length, const struct account **found, char **text) {
  *found = 0;
  for (const struct account *one = all; one->asked; one++) {
    if (name ? strcmp(one->asked, name) : one->number != number) continue;
    if (one->status) return one->status;
    if (one->room > length) return ERANGE;
    *text = elsewhere;
    if (one->name) *text = strcpy(buffer + one->room - strlen(one->name) - 1, one->name);
    if (one->number == 17) *text = memset(buffer, 'x', length);
    *found = one;
    return 0;
  }
  return 0;
}

static int user(const char *name, unsigned number, struct passwd *record, char *buffer,
                size_t length, struct passwd **result) {
  const struct account *found;
  char *text;
  int status = find(users, name, number, buffer, length, &found, &text);
  *result = 0;
  if (!found) return status;
  record->pw_name = text;
  record->pw_uid = found->number + (found->number == 15);
  static unsigned turn;
  record->pw_gid = found->group + (found->number == 30 ? turn++ : 0);
  static struct passwd copy;
  copy = *record;
  *result = found->number == 18 ? &copy : record;
  return 0;
}

int getpwuid_r(uid_t n, struct passwd *r, char *b, size_t l, struct passwd **out) {
  return note("U"), user(0, n, r, b, l, out);
}
int getpwnam_r(const char *n, struct passwd *r, char *b, size_t l, struct passwd **out) {
  return note("u"), user(n, 0, r, b, l, out);
}

static int group(const char *name, unsigned number, struct group *record, char *buffer,
                 size_t length, struct group **result) {
  const struct account *found;
  char *text;
  int status = find(groups, name, number, buffer, length, &found, &text);
  *result = 0;
  if (!found) return status;
  record->gr_name = text;
  record->gr_gid = found->number + (found->number == 15);
  static unsigned turn;
  if (found->number == 30) {
    strcpy(buffer, "new0");
    buffer[3] += turn;
    record->gr_name = buffer;
    if (name) record->gr_gid += turn;
    turn++;
  }
  static struct group copy;
  copy = *record;
  *result = found->number == 18 ? &copy : record;
  return 0;
}

int getgrgid_r(gid_t n, struct group *r, char *b, size_t l, struct group **out) {
  return note("G"), group(0, n, r, b, l, out);
}
int getgrnam_r(const char *n, struct group *r, char *b, size_t l, struct group **out) {
  return note("g"), group(n, 0, r, b, l, out);
}

/* As the C library: the given group first, and that one alone for a user who is in
   no list, also when the lists cannot be read. */
int getgrouplist(const char *name, gid_t own, gid_t *list, int *count) {
  static unsigned turn;
  int room = *count, all = 1;
  if (!strcmp(name, "ann")) all = 100;
  if (!strcmp(name, "member")) all = 2;
  if (!strcmp(name, "full")) all = 65536;
  if (!strcmp(name, "many")) all = 65537;
  note("l");
  for (int i = 0; i < all && i < room; i++) list[i] = i ? 1100 - i : own;
  if (all == 2) list[1] = 200 + turn++;
  if (all > 2 && room > 1) list[1] = own;
  if (all == 65536 && room == all) list[all - 1] = 7;
  *count = all;
  return all > room ? -1 : all;
}
"#;

/// The stated database, compiled, and the record of its calls.
struct Database {
    work: tempfile::TempDir,
}

impl Database {
    fn new() -> Self {
        let work = tempfile::tempdir().unwrap();
        let source = work.path().join("accounts.c");
        std::fs::write(&source, DATABASE).unwrap();
        let mut cc = Command::new("cc");
        cc.args(["-shared", "-fPIC", "-o"]).args([&work.path().join("accounts.so"), &source]);
        assert!(cc.status().unwrap().success(), "compile accounts.c");
        Self { work }
    }

    /// Both lanes answer the questions with this database, and each makes these
    /// calls.
    fn answers(&self, rows: &[Row], calls: &str) {
        let record = self.work.path().join("record");
        std::fs::write(&record, "").unwrap();
        both_lanes_answer(rows, |command| {
            command
                .env("LD_PRELOAD", self.work.path().join("accounts.so"))
                .env("ACCOUNTS_RECORD", &record);
        });
        assert_eq!(std::fs::read_to_string(&record).unwrap(), calls.repeat(2));
    }
}

/// Durable invariant (spec 38 §1.17). MEASURED: stated users and groups, by number
/// and by name: names that are not UTF-8 or are empty, a spelling other than the
/// one asked for, the greatest number, records that need a second buffer and the
/// largest one allowed, and one number that a user and a group both have. CLAIMED:
/// each part of the record arrives in its place, octet by octet, and nothing is
/// kept between two questions. THE GAP: the database is not the C library's.
#[test]
fn a_record_arrives_as_the_database_has_it() {
    Database::new().answers(
        &[
            row("user-number", "7", "user ann 7 9"),
            row("group-number", "7", "group seven 7"),
            row("user-name", "Ann", "user ann 7 9"),
            row("user-name", "Ann", "user ann 7 9"),
            row("user-name", "", "user  23 9"),
            row("user-number", "4294967295", "user last 4294967295 4294967295"),
            row("group-number", "4294967295", "group last 4294967295"),
            row("user-number", "8", b"user \xff\xfe 8 9"),
            row("user-name", b"\xff\xfe", b"user \xff\xfe 8 9"),
            row("group-number", "8", b"group \xfe\xff 8"),
            row("group-name", b"\xfe\xff", b"group \xfe\xff 8"),
            row("user-number", "10", "user most 10 9"),
            row("group-name", "Staff", "group staff 9"),
            row("group-number", "10", "group most 10"),
        ],
        // The buffer starts at 1 KiB and doubles: four calls for 5,000 octets,
        // eleven for 1 MiB, thirteen for 3 MiB and fifteen for 16 MiB.
        &[
            "UGuuuUGUUUUuuuuGGGGgggg",
            &"U".repeat(11),
            &"g".repeat(13),
            &"G".repeat(15),
        ]
        .concat(),
    );
}

/// Durable invariant (spec 38 §1.17). MEASURED: each of the five questions asked
/// twice in one process, with a database whose answer changes from one call to the
/// next. CLAIMED: the second answer is the new one, for nothing is kept. THE GAP: what
/// the C library itself keeps is its own matter.
#[test]
fn a_question_asked_again_gets_the_new_answer() {
    Database::new().answers(
        &[
            row("user-number", "30", "user new 30 100"),
            row("user-number", "30", "user new 30 101"),
            row("user-name", "new", "user new 30 102"),
            row("user-name", "new", "user new 30 103"),
            row("group-number", "30", "group new0 30"),
            row("group-number", "30", "group new1 30"),
            row("group-name", "new", "group new2 32"),
            row("group-name", "new", "group new3 33"),
            row("groups", "member", "groups 9 200"),
            row("groups", "member", "groups 9 201"),
        ],
        "UUuuGGgguGluGl",
    );
}

/// Durable invariant (spec 38 §1.17). MEASURED: stated failures of the database for
/// a user and a group by number and by name, records over the limits, records that
/// point outside the buffer, have no end there or have another number, and a result
/// that is not the record given; beside them accounts that nobody has. CLAIMED: a
/// failure is the system's error and never `None`, and a missing account is `None` and
/// never an error. THE GAP: which failures the C library reports is its own matter
/// (spec 38).
#[test]
fn a_failure_is_an_error_and_a_missing_account_is_not() {
    let failures = |by_number, by_name| {
        [
            row(by_number, "12", "error Other 5"),
            row(by_name, "broken", "error Other 5"),
            row(by_number, "13", "error NotFound"),
            row(by_name, "gone", "error NotFound"),
            row(by_number, "14", "error Unsupported"),
            row(by_name, "outside", "error Unsupported"),
            row(by_number, "17", "error Unsupported"),
            row(by_name, "open", "error Unsupported"),
            row(by_number, "15", "error Unsupported"),
            row(by_number, "18", "error Unsupported"),
            row(by_name, "apart", "error Unsupported"),
            row(by_number, "16", "none"),
            row(by_name, "nobody", "none"),
            row(by_number, "11", "error Other 34"),
        ]
    };
    let mut rows = failures("user-number", "user-name").to_vec();
    rows.extend(failures("group-number", "group-name"));
    // Eleven buffers up to 1 MiB for a user, fifteen up to 16 MiB for a group.
    let calls = ["UuUuUuUuUUuUu", &"U".repeat(11), "GgGgGgGgGGgGg", &"G".repeat(15)].concat();
    Database::new().answers(&rows, &calls);
}

/// Durable invariant (spec 38 §1.17). MEASURED: the numbers -1, 2^32 and 2^64, as
/// arguments and in the text of the program, and names with a zero octet, for a
/// user and for a group, with a database that has user 0, group 0 and `root`.
/// CLAIMED: what no account can have is `None`; it never becomes the account of a
/// number or a name that was cut; and the database is not asked. THE GAP: none known.
#[test]
fn what_no_account_can_have_is_no_account_and_no_question() {
    let mut rows = Vec::new();
    for way in ["user-number", "group-number"] {
        for number in ["-1", "4294967296", "18446744073709551615", "18446744073709551616"] {
            rows.push(row(way, number, "none"));
        }
    }
    rows.push(row("zero user-name", "root", "none"));
    rows.push(row("zero group-name", "wheel", "none"));
    rows.push(row("zero groups", "root", "none"));
    let database = Database::new();
    database.answers(&rows, "");
    let fixed = "none\nnone\nnone\nuser root 0 0\ngroup wheel 0";
    database.answers(&[row("fixed", "", fixed)], "uG");
}

/// Durable invariant (spec 38 §1.17). MEASURED: the groups of a user whom the
/// database spells in another way than asked and who has a hundred, more than the
/// first list holds; of one whose own group has no record; of one with as many groups
/// as the limit and of one with one more; of one whose groups cannot be read, where `getgrouplist` calls
/// the user's own group alone a success; and of nobody. CLAIMED: a list is whole, in
/// the order of the system, with the user's own group; and groups that cannot be
/// read are an error. THE GAP: a source that fails between the two calls is not
/// seen (spec 38).
#[test]
fn the_groups_of_a_user_are_whole_or_an_error() {
    let ann: Vec<u32> = [9, 9].into_iter().chain((1001..=1098).rev()).collect();
    Database::new().answers(
        &[
            row("groups", "Ann", groups_line(&ann)),
            row("groups", "cyd", "groups 99"),
            row("count", "full", "count 65536 7"),
            row("groups", "many", "error Other 34"),
            row("groups", "bob", "error Other 5"),
            row("groups", "gone", "error NotFound"),
            row("groups", "nobody", "none"),
        ],
        "uGlluGluGlluGlluGuu",
    );
}
