//! APP-COREUTILS-WHOAMI-GROUPS: `examples/whoami/whoami.ken.md` and
//! `examples/groups/groups.ken.md`, checked and run.
//!
//! `fixtures/coreutils_whoami_groups/gnu.txt` has the command lines, and what GNU coreutils
//! 9.7 gave for them with `LC_ALL=C`, behind the accounts of `support/stated_accounts.rs`,
//! which also runs the rows. The tests named `*_as_stated` pin the tools' own answers and say
//! what GNU does.
#![cfg(target_os = "linux")]

#[path = "support/stated_accounts.rs"]
mod stated_accounts;

use stated_accounts::{accounts, check_groups, check_rows, ken_run, Out, Row};

const FIXTURE: &str = include_str!("fixtures/coreutils_whoami_groups/gnu.txt");

/// AC-1. Promise class: normative compatibility vector. The effective user, with a real one
/// that differs, a user without a name, a database that fails, arguments that are refused,
/// and an output that is full.
#[test]
fn whoami_matches_gnu() {
    check_groups("whoami_matches_gnu", FIXTURE, &["whoami"]);
}

/// AC-1. Promise class: normative compatibility vector. A real and an effective group that
/// differ, lists that hold a number twice or lack the effective group, and groups without a
/// name.
#[test]
fn groups_of_the_process_match_gnu() {
    let groups = ["groups of the process"];
    check_groups("groups_of_the_process_match_gnu", FIXTURE, &groups);
}

/// AC-1. Promise class: normative compatibility vector. One user and more of them, some of
/// them missing, a name of digits, a number that is no name, another spelling, a hundred
/// groups, and the order of messages when the output is lost.
#[test]
fn groups_of_users_match_gnu() {
    let groups = ["groups of users"];
    check_groups("groups_of_users_match_gnu", FIXTURE, &groups);
}

/// AC-1. Promise class: normative compatibility vector. Options that are refused before a
/// line is written, `--`, and `POSIXLY_CORRECT`.
#[test]
fn groups_and_options_match_gnu() {
    let groups = ["groups and options"];
    check_groups("groups_and_options_match_gnu", FIXTURE, &groups);
}

/// AC-1. Promise class: normative compatibility vector, for what the tool itself says. The
/// account database fails. MEASURED: the look-up of a user, of the names of groups, of the
/// groups of a user and of the process. CLAIMED: none of them is reported as a missing user
/// or as a list of groups that is whole. THE GAP: the failure is stated by a library.
#[test]
fn groups_with_a_failing_database_are_as_stated() {
    let failed = "Input/output error";
    let row = |line| Row::new("", line);
    let rows = [
        // GNU says `'ann': no such user`.
        row("broken=u groups ann").fails(&format!("cannot look up user 'ann': {failed}")),
        row("groups broken ann")
            .fails(&format!("cannot look up user 'broken': {failed}"))
            .prints("ann : ann sudo docker users"),
        // GNU leaves the reason out.
        row("broken=g groups")
            .fails(&format!("cannot find name for group ID 1000: {failed}"))
            .fails(&format!("cannot find name for group ID 27: {failed}"))
            .fails(&format!("cannot find name for group ID 998: {failed}"))
            .prints("1000 27 998"),
        // GNU prints a line with the groups that the C library still has.
        row("broken=g groups ann nosuch")
            .fails(&format!("failed to get groups for user 'ann': {failed}"))
            .fails("'nosuch': no such user"),
        // GNU prints `ann` and says `failed to get groups for the current process`.
        row("broken=l groups").fails(&format!(
            "cannot get the users and groups of this process: {failed}"
        )),
    ];
    check_rows("groups_with_a_failing_database_are_as_stated", &rows);
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page of
/// `whoami` states each of these differences from GNU.
#[test]
fn each_divergence_of_whoami_is_as_stated() {
    let row = |line| Row::new("", line);
    let rows = [
        row("whoami --version").prints("whoami (Ken examples)"),
        row("whoami x --ver -x").prints("whoami (Ken examples)"),
        // GNU prints `ann`, for it does not ask for the groups.
        row("broken=l whoami")
            .fails("cannot get the users and groups of this process: Input/output error"),
        // GNU is ended by SIGPIPE.
        row("whoami")
            .into(Out::Gone)
            .fails("write error: Broken pipe"),
        // GNU reports `Bad file descriptor` and exits 1.
        row("whoami").into(Out::Closed),
    ];
    check_rows("each_divergence_of_whoami_is_as_stated", &rows);
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page of
/// `groups` states each of these differences from GNU, beside those of a failing database.
#[test]
fn each_divergence_of_groups_is_as_stated() {
    let row = |line| Row::new("", line);
    let mut merged = row("groups bob").into(Out::WithErrors);
    merged.output = b"groups: cannot find name for group ID 5555\nbob : users 5555 sudo\n".into();
    merged.exit = 1;
    let rows = [
        row("groups --version").prints("groups (Ken examples)"),
        row("groups ann --ver -x").prints("groups (Ken examples)"),
        // GNU prints `toor : sudo root docker`, for `root` has the same number.
        row("groups toor").prints("toor : sudo docker"),
        // GNU writes `bob : users `, then the message, then `5555 sudo`.
        merged,
        // GNU is ended by SIGPIPE.
        row("groups ann")
            .into(Out::Gone)
            .fails("write error: Broken pipe"),
        // GNU reports `Bad file descriptor` and exits 1.
        row("groups ann").into(Out::Closed),
    ];
    check_rows("each_divergence_of_groups_is_as_stated", &rows);
}

/// Promise class: durable invariant. Through `ken run`: the operands arrive, a missing user is
/// reported, and `--help` ends a run before the rest is read.
#[test]
fn ken_run_prints_names_and_the_help() {
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let library = accounts(work.path());
    let (exit, output, errors) = ken_run("groups", &["ann", "nosuch"], &library);
    assert_eq!(
        String::from_utf8_lossy(&output),
        "ann : ann sudo docker users\n"
    );
    let missing = "groups: 'nosuch': no such user\n";
    assert_eq!((exit, errors.as_str()), (Some(1), missing));

    let (exit, output, errors) = ken_run("whoami", &["--help", "--nosuch"], &library);
    let help = String::from_utf8(output).unwrap();
    assert!(help.starts_with("usage: whoami "), "{help}");
    assert_eq!((exit, errors.as_str()), (Some(0), ""));
}
