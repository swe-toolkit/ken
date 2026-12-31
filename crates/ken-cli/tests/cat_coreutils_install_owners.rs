//! APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS: `examples/install/install.ken.md`,
//! checked and run with `-o` and `-g`.
//!
//! `fixtures/coreutils_install/owners.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `install` gave for them in that tree with `LC_ALL=C`: both streams, the exit code,
//! each entry that is new or has changed, and each change of an owner that it asked the system
//! for. No test runs a `install` program.
//!
//! GNU ran behind the library `fixtures/coreutils_chown/owners.c`, and so does the tool here. The
//! library states the accounts, who asks, and who has each file, and answers a change as Linux
//! does. So the rows do not depend on the user of the test, who may have one group only.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

#[path = "support/recorded_rows.rs"]
mod recorded_rows;

use recorded_rows::stated_owners::{is_behind_owners, no_right_is_lent};
use recorded_rows::{check_group, check_rights, check_rows, gnu_rows, same_order_of_calls, Row};

const TOOL: &str = "install";

const IN_ORDER: bool = true;

const FIXTURES: [&str; 1] = [include_str!("fixtures/coreutils_install/owners.txt")];

/// The groups of the fixture, each with its test.
const GROUPS: [(&str, &str); 6] = [
    (
        "the_commands_of_the_frame_match_gnu",
        "commands of the frame",
    ),
    ("words_match_gnu", "words"),
    ("the_order_of_refusals_matches_gnu", "the order of refusals"),
    ("files_and_folders_match_gnu", "files and folders"),
    ("answers_to_root_match_gnu", "as root"),
    ("names_of_folders_match_gnu", "folders and their names"),
];

fn check(test: &str) {
    if is_behind_owners(test) {
        let (_, group) = GROUPS.iter().find(|(name, _)| *name == test).unwrap();
        check_group(test, group);
    }
}

/// AC-1 and AC-2. Promise class: normative compatibility vector. The commands that the frame
/// measured, but for `-o 4294967295`.
#[test]
fn the_commands_of_the_frame_match_gnu() {
    check("the_commands_of_the_frame_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. Names, and numbers as the language C
/// writes them.
#[test]
fn words_match_gnu() {
    check("words_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. Which of two mistakes is told.
#[test]
fn the_order_of_refusals_matches_gnu() {
    check("the_order_of_refusals_matches_gnu");
}

/// AC-1. Promise class: normative compatibility vector. `-C`, `-d`, a user who may give files
/// away, and changes that the system refuses.
#[test]
fn files_and_folders_match_gnu() {
    check("files_and_folders_match_gnu");
}

/// AC-4 of APP-COREUTILS-RUN-AS-ROOT. Promise class: normative compatibility vector. A refused
/// owner is an error for root as for a user, and `-C` compares with the number of root.
#[test]
fn answers_to_root_match_gnu() {
    check("answers_to_root_match_gnu");
}

/// AC-4 of APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES. Promise class: normative compatibility
/// vector. With `-o` or `-g` every failure on a folder is told as one of its owner and its mode.
#[test]
fn names_of_folders_match_gnu() {
    check("names_of_folders_match_gnu");
}

/// Promise class: durable invariant. A group without a test would never run.
#[test]
fn every_recorded_row_belongs_to_a_test() {
    let known = |group| GROUPS.iter().any(|(_, known)| *known == group);
    assert!(gnu_rows().iter().all(|row| known(row.group)));
}

/// AC-2. Promise class: durable invariant of the comparison itself. MEASURED: each recorded row
/// with two calls that differ, against itself with these two exchanged. CLAIMED: the order in
/// which `install` asks for the changes of owners counts. THE GAP: none known.
#[test]
fn the_order_of_the_calls_counts() {
    let mut exchanged = 0;
    for row in gnu_rows() {
        for answer in &row.answers {
            let is_call = |line: &String| line.starts_with("call ") || line.starts_with("refused ");
            let calls: Vec<String> = answer
                .changes
                .iter()
                .filter(|l| is_call(l))
                .cloned()
                .collect();
            assert!(same_order_of_calls(&answer.changes, &calls, &[], &[]));
            for at in 1..calls.len() {
                let mut turned = calls.clone();
                turned.swap(at - 1, at);
                if turned != calls {
                    assert!(!same_order_of_calls(&turned, &calls, &[], &[]), "{row:?}");
                    exchanged += 1;
                }
            }
        }
    }
    assert!(exchanged > 0);
}

fn row(args: &str) -> Row {
    Row::new("", args)
}

/// Promise class: normative compatibility vector, for what the page states. GNU takes this number
/// and changes nothing.
#[test]
fn the_number_that_means_no_change_is_refused() {
    let refused = |args: &str, what: &str| row(args).fails(&format!("invalid {what}"));
    check_rows(
        "the_number_that_means_no_change_is_refused",
        &[
            refused("-o 4294967295 f c", "user '4294967295'"),
            refused("-g +4294967295 f c", "group '+4294967295'"),
            refused("-g 0xffffffff f c", "group '0xffffffff'"),
            refused("-d -o 037777777777 nd", "user '037777777777'"),
        ],
    );
}

/// AC-4 of APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES. Promise class: normative compatibility
/// vector, for a folder that nobody but its maker can enter. GNU has made it with the bits of MODE
/// for the owner and the sticky bit, so it leaves 1700, 400 and 0.
#[test]
fn a_new_folder_is_private_if_its_owner_is_refused() {
    if !is_behind_owners("a_new_folder_is_private_if_its_owner_is_refused") {
        return;
    }
    let refused = |args: &str, owner: &str| {
        row(args)
            .fails("cannot change owner and permissions of 'new': Operation not permitted")
            .changes("made dir new 700 now now")
            .changes(&format!("refused new {owner} 1"))
    };
    check_rows(
        "a_new_folder_is_private_if_its_owner_is_refused",
        &[
            refused("-d -m 1777 -g 0 new", "- 0"),
            refused("-d -m 444 -g 0 new", "- 0"),
            refused("-d -m 77 -o 0 new", "0 -"),
        ],
    );
}

/// AC-3. Promise class: durable invariant. MEASURED: owner, group and mode of each new entry at
/// every change of one of them, and in the end. CLAIMED: nobody but the user who runs the tool
/// can do more with a new file or folder for a while than in the end, and the special bits come
/// when it has changed hands. THE GAP: none known.
#[test]
fn no_right_is_lent_on_the_way() {
    if !is_behind_owners("no_right_is_lent_on_the_way") {
        return;
    }
    let rows = [
        row("-m 6755 -g python f c"),
        row("-m 640 -g python f c"),
        row("-m 4750 -o ann -g python f c").given("as 0"),
        row("-d -m 2770 -g python nd/x"),
        row("-d -m 6750 -o ann -g python nd").given("as 0"),
    ];
    check_rights(&rows, no_right_is_lent);
}
