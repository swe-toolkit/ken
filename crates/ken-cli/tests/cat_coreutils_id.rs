//! APP-COREUTILS-ID: `examples/id/id.ken.md`, checked and run.
//!
//! `fixtures/coreutils_id/gnu.txt` has the command lines, and what GNU coreutils 9.7 `id`
//! gave for them with `LC_ALL=C`, behind the accounts of `support/stated_accounts.rs`, which
//! also runs the rows. The tests named `*_as_stated` pin the tool's own answers and say what
//! GNU does.
#![cfg(target_os = "linux")]

#[path = "support/stated_accounts.rs"]
mod stated_accounts;

use std::ffi::CString;

use stated_accounts::{accounts, check_groups, check_rows, is_behind_accounts, ken_run, Out, Row};

const FIXTURE: &str = include_str!("fixtures/coreutils_id/gnu.txt");

/// AC-1. Promise class: normative compatibility vector. What the process is: each option
/// alone and with the others, a real and an effective number that differ, and lists of
/// groups that hold a number twice or lack the effective one.
#[test]
fn the_process_matches_gnu() {
    check_groups("the_process_matches_gnu", FIXTURE, &["process"]);
}

/// AC-1. Promise class: normative compatibility vector. Numbers that have no name, and
/// names that cannot be looked up where GNU does not mind.
#[test]
fn numbers_without_a_name_match_gnu() {
    check_groups("numbers_without_a_name_match_gnu", FIXTURE, &["nameless"]);
}

/// AC-1. Promise class: normative compatibility vector. One user and more of them, some of
/// them missing, with several groups, a group on two lines, another spelling of the name, a
/// shared number, a hundred groups and names of any octets.
#[test]
fn users_match_gnu() {
    check_groups("users_match_gnu", FIXTURE, &["users"]);
}

/// AC-1. Promise class: normative compatibility vector. How a USER is written: as a number,
/// as a name of digits, and as neither.
#[test]
fn numbers_match_gnu() {
    check_groups("numbers_match_gnu", FIXTURE, &["numbers"]);
}

/// AC-1. Promise class: normative compatibility vector. Options that are refused, alone or
/// together, long names and their beginnings, and an output that is full.
#[test]
fn options_and_streams_match_gnu() {
    let groups = ["options", "long", "streams"];
    check_groups("options_and_streams_match_gnu", FIXTURE, &groups);
}

/// AC-2. Promise class: normative compatibility vector, for what the tool itself says. The
/// account database fails. MEASURED: look-ups of a user by name and by number, of a name for
/// a number, and of the groups of a user. CLAIMED: none of them is reported as a missing
/// user or as a list of groups that is whole. THE GAP: the failure is stated by a library.
#[test]
fn a_failing_database_is_reported_as_stated() {
    let failed = "Input/output error";
    let row = |line| Row::new("", line);
    let rows = [
        // GNU says `'ann': no such user`, and for a number `no such user: Input/output error`.
        row("broken=u id ann").fails(&format!("cannot look up user 'ann': {failed}")),
        row("broken=u id -u +1000").fails(&format!("cannot look up user '+1000': {failed}")),
        row("id 6666").fails(&format!("cannot look up user '6666': {failed}")),
        row("id broken ann -u")
            .fails(&format!("cannot look up user 'broken': {failed}"))
            .prints("1000"),
        // GNU leaves the reason out.
        row("broken=u id -un")
            .fails(&format!("cannot find name for user ID 1000: {failed}"))
            .prints("1000"),
        row("broken=g id -Gn")
            .fails(&format!("cannot find name for group ID 1000: {failed}"))
            .fails(&format!("cannot find name for group ID 27: {failed}"))
            .fails(&format!("cannot find name for group ID 998: {failed}"))
            .prints("1000 27 998"),
        // GNU prints the user's own group as the only one, or what the C library has kept.
        row("broken=g id ann").fails(&format!("failed to get groups for user 'ann': {failed}")),
        row("broken=g id -G ann +0")
            .fails(&format!("failed to get groups for user 'ann': {failed}"))
            .fails(&format!("failed to get groups for user '+0': {failed}")),
        // These need no group.
        row("broken=g id -u ann").prints("1000"),
        row("broken=g id -g ann").prints("1000"),
        // GNU prints `1000`, for it does not ask for the groups here.
        row("broken=l id -u").fails(&format!(
            "cannot get the users and groups of this process: {failed}"
        )),
    ];
    check_rows("a_failing_database_is_reported_as_stated", &rows);
}

/// ID-OF-USERS-THAT-SHARE-A-NUMBER AC-1. Promise class: normative compatibility vector.
/// MEASURED: what the stated `getgrouplist` gives for a user with the own group, with another
/// one that the user is in and with one that the user is not in, for an unknown name, and
/// with too little room, just enough, and more; and that nothing is written past the room or
/// past the last group. The answers are those of glibc 2.41 with the same users and groups
/// in its files. CLAIMED: so GNU, when it was recorded here, got the groups that it gets on
/// a system. THE GAP: another C library, and accounts that do not come from files.
#[test]
fn the_stated_groups_are_those_of_the_c_library() {
    if !is_behind_accounts("the_stated_groups_are_those_of_the_c_library") {
        return;
    }
    let calls: [(&str, u32, &[u32]); 9] = [
        ("toor", 27, &[27, 998]),
        // GNU asks for `toor` with the group of `root`.
        ("toor", 0, &[0, 998]),
        ("root", 0, &[0]),
        ("ann", 1000, &[1000, 27, 998, 100]),
        ("ann", 998, &[998, 27, 100]),
        ("ann", 12345, &[12345, 27, 998, 100]),
        ("twice", 100, &[100, 998, 998, 998, 27, 27]),
        ("nosuch", 27, &[27]),
        ("nosuch", 12345, &[12345]),
    ];
    for (user, group, expected) in calls {
        let name = CString::new(user).unwrap();
        for room in 0..=expected.len() + 1 {
            // One slot more than the call is told of, to see a write past the room.
            let mut list = vec![4242; room + 1];
            let mut count = room as libc::c_int;
            // SAFETY: the name ends in a zero byte, and `list` has room for `count` numbers.
            let returned =
                unsafe { libc::getgrouplist(name.as_ptr(), group, list.as_mut_ptr(), &mut count) };
            let whole = expected.len() as libc::c_int;
            let answer = if room < expected.len() { -1 } else { whole };
            assert_eq!((returned, count), (answer, whole), "{user} {group}: {room}");
            let (given, rest) = list.split_at(room.min(expected.len()));
            assert_eq!(given, &expected[..given.len()], "{user} {group}: {room}");
            assert!(
                rest.iter().all(|slot| *slot == 4242),
                "{user} {group}: {room}: {rest:?}"
            );
        }
    }
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let row = |line| Row::new("", line);
    let nobody = "'': no such user: No such file or directory";
    let mut merged = row("id -Gn bob").into(Out::WithErrors);
    merged.output = b"id: cannot find name for group ID 5555\nusers 5555 sudo\n".to_vec();
    merged.exit = 1;
    let mut gone = row("id").into(Out::Gone);
    gone.exit = 1;
    let rows = [
        row("id --version").prints("id (Ken examples)"),
        row("id ann --ver -x").prints("id (Ken examples)"),
        // `toor` has the number of `root`, and GNU takes the group of `root` for the own one:
        // `groups=0(root),998(docker)`, `27 0 998` and `sudo root docker`.
        row("id toor").prints("uid=0(root) gid=27(sudo) groups=27(sudo),998(docker)"),
        row("id -G toor").prints("27 998"),
        row("id -Gn toor").prints("sudo docker"),
        // GNU gives the reason only if no user was looked up before.
        row("id -u ann \"\"").prints("1000").fails(nobody),
        // GNU writes `users `, then the message, then `5555 sudo`.
        merged,
        // GNU is ended by SIGPIPE.
        gone,
        // GNU reports `Bad file descriptor` and exits 1.
        row("id").into(Out::Closed),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// Promise class: durable invariant. Through `ken run`: the options and the users arrive, a
/// missing user is reported, and `--help` ends a run before the rest is read.
#[test]
fn ken_run_prints_users_and_the_help() {
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let library = accounts(work.path());
    let (exit, output, errors) = ken_run("id", &["ann", "nosuch", "-u"], &library);
    assert_eq!(String::from_utf8_lossy(&output), "1000\n");
    let missing = "id: 'nosuch': no such user\n";
    assert_eq!((exit, errors.as_str()), (Some(1), missing));

    let (exit, output, errors) = ken_run("id", &["-u", "--help", "--nosuch"], &library);
    let help = String::from_utf8(output).unwrap();
    assert!(help.starts_with("usage: id "), "{help}");
    assert_eq!((exit, errors.as_str()), (Some(0), ""));
}
