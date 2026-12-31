//! APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS: `examples/cp/cp.ken.md`, checked
//! and run with `-p`, `-a` and `--preserve=ownership`.
//!
//! `fixtures/coreutils_cp/owners.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `cp` gave for them in that tree with `LC_ALL=C`: both streams, the exit code,
//! each entry that is new or has changed, and each change of an owner that it asked the system
//! for. No test runs a `cp` program.
//!
//! GNU ran behind the library `fixtures/coreutils_chown/owners.c`, and so does the tool here. The
//! library states the accounts, who asks, and who has each file, and answers a change as Linux
//! does. So the rows do not depend on the user of the test, who may have one group only.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

#[path = "support/recorded_rows.rs"]
mod recorded_rows;

use recorded_rows::stated_owners::{
    is_behind_owners, is_closed_when_it_changes_hands, no_right_is_lent,
};
use recorded_rows::{check_group, check_rights, check_rows, gnu_rows, refused_listings};
use recorded_rows::{same_order_of_calls, Row};

const TOOL: &str = "cp";

const IN_ORDER: bool = false;

const FIXTURES: [&str; 1] = [include_str!("fixtures/coreutils_cp/owners.txt")];

/// The groups of the fixture, each with its test.
const GROUPS: [(&str, &str); 6] = [
    (
        "the_commands_of_the_frame_match_gnu",
        "commands of the frame",
    ),
    ("files_match_gnu", "files"),
    ("folders_and_links_match_gnu", "folders and links"),
    ("refusals_and_errors_match_gnu", "refusals and errors"),
    ("answers_to_root_match_gnu", "as root"),
    ("folders_that_are_there_match_gnu", "folders that are there"),
];

fn check(test: &str) {
    if is_behind_owners(test) {
        let (_, group) = GROUPS.iter().find(|(name, _)| *name == test).unwrap();
        check_group(test, group);
    }
}

/// AC-1 and AC-2. Promise class: normative compatibility vector. The commands that the frame
/// measured. Its file of root was `/etc/hostname`, and here it is one in the folder.
#[test]
fn the_commands_of_the_frame_match_gnu() {
    check("the_commands_of_the_frame_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. Files of others, special bits, masks, and
/// files that are there already.
#[test]
fn files_match_gnu() {
    check("files_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. Folders, those on the way with
/// `--parents`, and links.
#[test]
fn folders_and_links_match_gnu() {
    check("folders_and_links_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. What is said, and what is left, when the
/// system refuses a change or fails.
#[test]
fn refusals_and_errors_match_gnu() {
    check("refusals_and_errors_match_gnu");
}

/// AC-4 of APP-COREUTILS-RUN-AS-ROOT. Promise class: normative compatibility vector. Root hears
/// of an owner that the system refuses, where a user hears nothing, and is never asked about a
/// file that cannot be written.
#[test]
fn answers_to_root_match_gnu() {
    check("answers_to_root_match_gnu");
}

/// AC-8 of APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES. Promise class: normative compatibility
/// vector. A folder that was there and has the right owner is not given it again, so nothing can
/// refuse that. A new one is, and so is one on the way to a copy. One that has another owner and
/// may not get the new one keeps at most the permissions of its owner, if the mode is to be kept.
#[test]
fn folders_that_are_there_match_gnu() {
    check("folders_that_are_there_match_gnu");
}

/// Promise class: durable invariant. A group without a test would never run.
#[test]
fn every_recorded_row_belongs_to_a_test() {
    let known = |group| GROUPS.iter().any(|(_, known)| *known == group);
    assert!(gnu_rows().iter().all(|row| known(row.group)));
}

/// AC-2. Promise class: durable invariant of the comparison itself. MEASURED: which other orders
/// it takes, beside the one that GNU gave for `-a d e`, for `-a other hard od`, and for
/// `--keep-directory-symlink d lod`, with and without the link `lod` to `od`; and beside one with
/// two folders in a folder. CLAIMED: only entries of one folder that was copied may change places,
/// each with all that is below it, since the host lists them; also if the folder has its call
/// under the name of a link to it, and if a link in it leads back to it. THE GAP: an operand that
/// is a folder, with a name like one of its own entries, counts as such an entry; a folder in
/// which a walk meets one entry twice need not stay together; and the call for a folder with a
/// link back to it may stand anywhere among those for its entries. The last argument names the
/// folders that were copied and have no call.
#[test]
fn the_order_of_the_calls_counts() {
    let lines = |calls: &[&str]| -> Vec<String> {
        let calls = calls.iter().map(|call| format!("call {call} 1000 996"));
        calls.collect()
    };
    let tree = lines(&["e/sub/b", "e/sub", "e/lo", "e/ld", "e"]);
    let same = |calls: &[&str]| same_order_of_calls(&lines(calls), &tree, &[], &[]);
    assert!(same(&["e/sub/b", "e/sub", "e/lo", "e/ld", "e"]));
    assert!(same(&["e/ld", "e/lo", "e/sub/b", "e/sub", "e"]));
    assert!(!same(&["e/sub", "e/sub/b", "e/lo", "e/ld", "e"]));
    assert!(!same(&["e/sub/b", "e/sub", "e/lo", "e", "e/ld"]));
    assert!(!same(&["e/sub/b", "e", "e/sub", "e/lo", "e/ld"]));

    let folders = lines(&["e/a", "e/a/x", "e/b", "e/b/y", "e"]);
    let same = |calls: &[&str]| same_order_of_calls(&lines(calls), &folders, &[], &[]);
    assert!(same(&["e/b", "e/b/y", "e/a", "e/a/x", "e"]));
    assert!(!same(&["e/a", "e/b", "e/b/y", "e/a/x", "e"]));
    assert!(!same(&["e/a", "e/b", "e/a/x", "e/b/y", "e"]));

    // The owners of `e/a` and `e/b` are right already, so neither has a call.
    let quiet = lines(&["e/a/x", "e/a/y", "e/b/z", "e"]);
    let same = |calls: &[&str]| same_order_of_calls(&lines(calls), &quiet, &[], &[]);
    assert!(same(&["e/b/z", "e/a/x", "e/a/y", "e"]));
    assert!(!same(&["e/a/x", "e/b/z", "e/a/y", "e"]));
    // Without a call for `e/a` nothing says that the tool went through it.
    assert!(!same(&["e/a/y", "e/a/x", "e/b/z", "e"]));

    let operands = lines(&["od/other", "od/hard"]);
    assert!(same_order_of_calls(&operands, &operands, &[], &[]));
    assert!(!same_order_of_calls(
        &lines(&["od/hard", "od/other"]),
        &operands,
        &[],
        &[]
    ));

    // As for `-a -T d od`: `od` was there with the right owner, so it has no call.
    let there = lines(&["od/sub/b", "od/sub", "od/a", "od/lo"]);
    let same = |calls: &[&str]| same_order_of_calls(&lines(calls), &there, &[], &["od"]);
    assert!(same(&["od/a", "od/sub/b", "od/sub", "od/lo"]));
    assert!(same(&["od/lo", "od/a", "od/sub/b", "od/sub"]));
    assert!(!same(&["od/a", "od/sub", "od/sub/b", "od/lo"]));
    assert!(!same(&["od/sub/b", "od/a", "od/sub", "od/lo"]));

    // GNU gives the second order too, if `d/sub` was made after `d/lo`.
    let linked = lines(&["od/sub/b", "od/sub", "od/lo", "lod"]);
    let links = [("lod".to_owned(), "od".to_owned())];
    let same = |calls: &[&str]| same_order_of_calls(&lines(calls), &linked, &links, &[]);
    assert!(same(&["od/sub/b", "od/sub", "od/lo", "lod"]));
    assert!(same(&["od/lo", "od/sub/b", "od/sub", "lod"]));
    assert!(!same(&["od/sub", "od/sub/b", "od/lo", "lod"]));
    assert!(!same(&["od/sub/b", "od/sub", "lod", "od/lo"]));
    assert!(!same_order_of_calls(
        &lines(&["od/lo", "od/sub/b", "od/sub", "lod"]),
        &linked,
        &[],
        &[]
    ));

    // With `d/sub/up` to `d`. The first call for `d` is made after its last entry, and it is not
    // one below `d/sub`, wherever that is in the listing.
    let back = lines(&["d/a", "d/sub/b", "d/sub/up", "d/sub", "d"]);
    let links = [("d/sub/up".to_owned(), "d".to_owned())];
    let same = |calls: &[&str]| same_order_of_calls(&lines(calls), &back, &links, &[]);
    assert!(same(&["d/sub/b", "d/sub/up", "d/sub", "d/a", "d"]));
    assert!(same(&["d/sub/up", "d/sub/b", "d/sub", "d/a", "d"]));
    assert!(!same(&["d/sub/b", "d/a", "d/sub/up", "d/sub", "d"]));
    // Without `-h` the link stands for `d`, so the call for `d` is made there.
    let back = lines(&["d", "d/sub/b", "d/sub", "d/a"]);
    let same = |calls: &[&str]| same_order_of_calls(&lines(calls), &back, &links, &[]);
    assert!(same(&["d/a", "d/sub/b", "d", "d/sub"]));
    assert!(!same(&["d", "d/sub/b", "d/a", "d/sub"]));

    let twice = ["refused c 1000 996 1", "refused c - 996 1"].map(str::to_owned);
    let turned = [twice[1].clone(), twice[0].clone()];
    let same = |calls: &[String]| same_order_of_calls(calls, &twice, &[], &[]);
    assert!(same(&twice) && !same(&turned));
}

/// Promise class: durable invariant of the comparison itself. MEASURED: each recorded row, with
/// the entries of every walked folder in every order. CLAIMED: the comparison takes each order
/// that a file system can give, so a row does not pass or fail with the machine. A row in which
/// a folder has no call, but several of its entries do, says whether the tool went through it.
/// THE GAP: a row that goes through a link is left out if it does not say the path of each call.
/// A folder in which one entry is met twice keeps its order, and so does the working one.
#[test]
fn an_order_from_any_listing_is_taken() {
    let (refused, moved) = refused_listings();
    assert!(refused.is_empty(), "{}", refused.join("\n"));
    assert!(moved > 0);
}

/// AC-2. Promise class: durable invariant. A row whose calls were recorded in the order of the
/// alphabet would pass with a tool that has no order.
#[test]
fn some_recorded_calls_are_in_another_order_than_their_names() {
    let mut rows = gnu_rows();
    for row in &mut rows {
        for answer in &mut row.answers {
            answer
                .changes
                .retain(|line| !line.starts_with("made ") && !line.starts_with("now "));
        }
    }
    let is_told = |row: &&Row| {
        let calls = &row.answers[0].changes;
        let mut sorted = calls.clone();
        sorted.sort();
        !same_order_of_calls(&sorted, calls, &[], &[])
    };
    assert!(rows.iter().filter(is_told).count() > 0);
}

fn row(args: &str) -> Row {
    Row::new("", args)
}

/// AC-3. Promise class: durable invariant. MEASURED: owner, group and mode of each new entry at
/// every change of one of them, and in the end. CLAIMED: nobody but the user who runs the tool
/// can do more with a copy for a while than in the end, and the special bits come when it has
/// changed hands. THE GAP: the mode of the source is kept in each row. The next test has rows
/// without that.
#[test]
fn no_right_is_lent_on_the_way() {
    if !is_behind_owners("no_right_is_lent_on_the_way") {
        return;
    }
    let rows = [
        row("-p s c").given("owner s 1000 996"),
        row("-p other c").given("mode other 640"),
        row("-p s c").given("owner s 1001 996").given("as 0"),
        row("-a d e")
            .given("owner d 1000 996")
            .given("mode d 2750")
            .given("owner d/sub 1000 995")
            .given("mode d/sub 770")
            .given("owner d/a 1000 996")
            .given("mode d/a 660"),
        row("-p --parents d/sub/b od")
            .given("owner d 1000 996")
            .given("mode d 2770")
            .given("owner d/sub/b 1000 996")
            .given("mode d/sub/b 6750"),
    ];
    check_rights(&rows, no_right_is_lent);
}

/// Promise class: durable invariant. MEASURED: the mode of each new entry when it changes hands,
/// with `--preserve=ownership` and without the mode. CLAIMED: until then its group and all others
/// get nothing from it. THE GAP: a file or a folder has the usual mode while it is empty, since
/// only that shows the mask. The page states it.
#[test]
fn a_copy_is_closed_when_it_changes_hands() {
    if !is_behind_owners("a_copy_is_closed_when_it_changes_hands") {
        return;
    }
    let rows = [
        row("--preserve=ownership other c"),
        row("-p --no-preserve=mode other c"),
        row("-r --preserve=ownership d e")
            .given("owner d 1000 996")
            .given("mode d 2770")
            .given("owner d/sub/b 1000 995")
            .given("mode d/sub/b 660"),
        row("-r --preserve=ownership --no-preserve=mode d e").given("owner d 1000 996"),
        row("--preserve=ownership --parents d/sub/b od")
            .given("owner d 1000 996")
            .given("owner d/sub 1000 995"),
    ];
    check_rights(&rows, is_closed_when_it_changes_hands);
}

/// Promise class: normative compatibility vector, for what the tool itself says. GNU exits with 1
/// too, without a message about the mode. The last row is a transition sentinel: with `-b` GNU
/// takes the copy away if its owner cannot be set, and gives the old file its name back.
#[test]
fn each_divergence_is_as_stated() {
    if !is_behind_owners("each_divergence_is_as_stated") {
        return;
    }
    let refused =
        |what: &str, name: &str| format!("preserving {what} for '{name}': Operation not permitted");
    let time = "60.000000000 60.000000000";
    let rows = [
        row("-p --no-preserve=timestamps f g")
            .given("owner g 1001 996")
            .given("mode g 666")
            .fails(&refused("permissions", "g"))
            .changes("now file g x 666 60.000000000 now")
            .changes("refused g 1000 1000 1")
            .changes("refused g - 1000 1"),
        row("-rpT d/sub od")
            .given("owner od 1001 996")
            .given("mode od 777")
            .fails(&refused("permissions", "od"))
            .fails(&refused("times", "od"))
            .changes(&format!("made file od/b x 644 {time}")),
        // GNU asks for the mode that is there already, and is refused.
        row("--preserve=mode f g")
            .given("owner g 1001 996")
            .changes("now file g x 644 60.000000000 now"),
        row("-bp other f")
            .given("fails 5")
            .fails("failed to preserve ownership for 'f': Input/output error")
            .changes(&format!("made file f x 600 {time}"))
            .changes(&format!("made file f~ x 644 {time}"))
            .changes("refused f 1000 996 5"),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}
