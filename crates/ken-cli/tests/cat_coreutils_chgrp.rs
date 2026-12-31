//! APP-COREUTILS-CHOWN: `examples/chgrp/chgrp.ken.md`, checked and run.
//!
//! `fixtures/coreutils_chgrp/gnu.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `chgrp` gave for them in that tree with `LC_ALL=C`: both streams, the exit
//! code, each change of an owner that it asked the system for, and each mode that changed.
//! No test runs a `chgrp` program.
//!
//! GNU ran behind the library `fixtures/coreutils_chown/owners.c`, and so does the tool here.
//! The library states the accounts and who has each file, and answers a change as Linux
//! does. So the rows do not depend on the user of the test, and a file can go to anyone.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

#[path = "support/recorded_rows.rs"]
mod recorded_rows;

use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};

use recorded_rows::stated_owners::is_behind_owners;
use recorded_rows::{changed_owners, check_group, check_rows, checked_tool, entries, run};
use recorded_rows::{gnu_rows, lines, refused_listings, Place, Row, STACK};

const TOOL: &str = "chgrp";

// The entries of a folder come in the order of the file system.
const IN_ORDER: bool = false;

const FIXTURES: [&str; 1] = [include_str!("fixtures/coreutils_chgrp/gnu.txt")];

/// The groups of the fixture, each with its test.
const GROUPS: [(&str, &str); 8] = [
    (
        "the_commands_of_the_frame_match_gnu",
        "commands of the frame",
    ),
    ("spellings_match_gnu", "spellings"),
    (
        "conditions_and_refusals_match_gnu",
        "--from, --reference and refusals",
    ),
    ("closed_folders_match_gnu", "closed folders"),
    ("links_and_loops_match_gnu", "links and loops"),
    ("owners_of_links_match_gnu", "owners of links"),
    ("answers_to_root_match_gnu", "as root"),
    (
        "links_that_cannot_be_followed_match_gnu",
        "links that cannot be followed",
    ),
];

fn check(test: &str) {
    if is_behind_owners(test) {
        let (_, group) = GROUPS.iter().find(|(name, _)| *name == test).unwrap();
        check_group(test, group);
    }
}

/// AC-1. Promise class: normative compatibility vector. The commands that the frame measured.
#[test]
fn the_commands_of_the_frame_match_gnu() {
    check("the_commands_of_the_frame_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. Numbers, blanks, separators and options.
#[test]
fn spellings_match_gnu() {
    check("spellings_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. `--from`, `--reference`, and which of two
/// mistakes is told.
#[test]
fn conditions_and_refusals_match_gnu() {
    check("conditions_and_refusals_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. Folders that may not be read or searched.
#[test]
fn closed_folders_match_gnu() {
    check("closed_folders_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. `-H`, `-L`, `-P` and `-h`, links into a
/// folder above, and slashes.
#[test]
fn links_and_loops_match_gnu() {
    check("links_and_loops_match_gnu");
}

/// AC-1. Promise class: normative compatibility vector. Links that belong to others than what they
/// lead to.
#[test]
fn owners_of_links_match_gnu() {
    check("owners_of_links_match_gnu");
}

/// AC-3 of APP-COREUTILS-RUN-AS-ROOT. Promise class: normative compatibility vector. Root gives a
/// file to any group, and hears of a change that the system refuses.
#[test]
fn answers_to_root_match_gnu() {
    check("answers_to_root_match_gnu");
}

/// AC-2 of APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES. Promise class: normative compatibility
/// vector. With `-L` the look at the target of a link fails, also with `-h`, and else the change.
#[test]
fn links_that_cannot_be_followed_match_gnu() {
    check("links_that_cannot_be_followed_match_gnu");
}

/// Promise class: durable invariant. A group without a test would never run.
#[test]
fn every_recorded_row_belongs_to_a_test() {
    let known = |group| GROUPS.iter().any(|(_, known)| *known == group);
    assert!(gnu_rows().iter().all(|row| known(row.group)));
}

/// Promise class: durable invariant of the comparison itself. MEASURED: each recorded row, with
/// the entries of every walked folder in every order. CLAIMED: the comparison takes each order
/// that a file system can give, so a row does not pass or fail with the machine. THE GAP: a row
/// that goes through a link is left out if it does not say the path of each call. A folder that
/// has no call, or in which one entry is met twice, keeps its order, and so does the working one.
#[test]
fn an_order_from_any_listing_is_taken() {
    let (refused, moved) = refused_listings();
    assert!(refused.is_empty(), "{}", refused.join("\n"));
    assert!(moved > 0);
}

fn row(args: &str) -> Row {
    Row::new("", args)
}

/// Promise class: normative compatibility vector for what the tool itself says, and transition
/// sentinel for the paths that the host refuses. The page states each of these differences.
#[test]
fn each_divergence_is_as_stated() {
    if !is_behind_owners("each_divergence_is_as_stated") {
        return;
    }
    let link = |name: &str, text: &str| format!("link {name} {text} 60.000000000");
    let denied = |name: &str| format!("cannot access '{name}': Capability denied");
    let nowhere = |name: &str| format!("cannot dereference '{name}': No such file or directory");
    let failed = |name: &str| format!("failed to change group of '{name}' to python");
    let rows = [
        row("--version").prints("chgrp (Ken examples)"),
        // GNU follows these.
        row("python ../else/f").fails(&denied("../else/f")),
        row("-R python d/../d").fails(&denied("d/../d")),
        row("python out-of-here")
            .given(&link("out-of-here", "../else/f"))
            .fails("cannot dereference 'out-of-here': Capability denied"),
        row("-RL python od")
            .given(&link("od/x", "../../else"))
            .fails(&denied("od/x"))
            .changes("call od/z - 996")
            .changes("call od - 996"),
        row("--reference=../else/f f")
            .fails("failed to get attributes of '../else/f': Capability denied"),
        // GNU changes the link itself here too.
        row("-h python out-of-here")
            .given(&link("out-of-here", "../else/f"))
            .changes("call out-of-here - 996"),
        // GNU prints `from` and a number that it did not set.
        row("-v python n").prints(&failed("n")).fails(&nowhere("n")),
        row("-RHv python n")
            .prints(&failed("n"))
            .fails(&nowhere("n")),
        row("-RLv python od")
            .given(&link("od/n", "none"))
            .prints("changed group of 'od/z' from node to python")
            .prints(&failed("od/n"))
            .prints("changed group of 'od' from node to python")
            .fails(&nowhere("od/n"))
            .changes("call od/z - 996")
            .changes("call od - 996"),
        row("-v python loop")
            .given(&link("loop", "loop"))
            .prints(&failed("loop"))
            .fails("cannot dereference 'loop': Too many levels of symbolic links"),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// AC-1. Promise class: durable invariant. MEASURED: the order of the calls in a tree with two
/// levels, with `-P` and through links with `-L`. CLAIMED: an entry is changed before the
/// folder that it was found in. THE GAP: the order within a folder is that of the host.
#[test]
fn contents_are_changed_before_their_folder() {
    if !is_behind_owners("contents_are_changed_before_their_folder") {
        return;
    }
    let work = || {
        let mut program = Some(checked_tool());
        for (args, above) in [
            (
                "-R python d",
                &["d/a d", "d/lo d", "d/sub/b d/sub", "d/sub d"][..],
            ),
            (
                "-RL python d",
                &["d/a d", "od/z od", "od d", "d/sub/b d/sub", "d/sub d"][..],
            ),
        ] {
            let place = Place::new(&[]);
            let before = entries(&place.inner);
            let seen = run(&mut program, &row(args), &place);
            assert_eq!(seen.exit, Ok(0), "{args}");
            let calls = changed_owners(&place, &[&before], &seen);
            let place_of = |name: &str| {
                let line = format!("call {name} - 996");
                let at = calls.iter().position(|call| *call == line);
                at.unwrap_or_else(|| panic!("{args}: no {line} in {calls:?}"))
            };
            for pair in above {
                let (entry, folder) = pair.split_once(' ').unwrap();
                assert!(
                    place_of(entry) < place_of(folder),
                    "{args}: {pair}: {calls:?}"
                );
            }
        }
    };
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        worker.join().expect("the order is as claimed");
    });
}

/// Runs the tool with `ken run` in `dir`, on the real system. A shell applies `redirection`.
/// Gives the exit code and the lines of both streams.
fn ken_run(dir: &Path, stdout: Stdio, redirection: &str, args: &[&str]) -> (i32, Vec<String>) {
    let page = format!("../../examples/{TOOL}/{TOOL}.ken.md");
    let ran = Command::new("sh")
        .args(["-c", &format!("exec \"$0\" run \"$@\" {redirection}")])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(page))
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env("LC_ALL", "C")
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
        .wait_with_output()
        .unwrap();
    let told = [lines(&ran.stdout), lines(&ran.stderr)].concat();
    (ran.status.code().expect("an exit code"), told)
}

/// AC-1. Promise class: durable invariant. MEASURED: `ken run` without the library, with the
/// user's own numbers: the exit code, the streams and the modes of a program with the set-user
/// bit and of one that a link leads to. CLAIMED: the tool asks the real system, for the target
/// or for the link, and the system clears the bit. THE GAP: no owner changes, since a user of
/// one group cannot change any.
#[test]
fn the_real_system_is_asked() {
    let folder = tempfile::tempdir_in("/tmp").unwrap();
    let folder = folder.path();
    let mode_of = |name: &str| folder.join(name).metadata().unwrap().mode() & 0o7777;
    for name in ["f", "g", "h"] {
        std::fs::write(folder.join(name), "x").unwrap();
        let mode = std::fs::Permissions::from_mode(0o4755);
        std::fs::set_permissions(folder.join(name), mode).unwrap();
    }
    symlink("g", folder.join("to-g")).unwrap();
    symlink("h", folder.join("to-h")).unwrap();
    let metadata = folder.join("f").metadata().unwrap();
    let (user, group) = (metadata.uid(), metadata.gid());
    let own = group.to_string();
    for args in [&[&own, "f", "to-g"][..], &["-h", &own, "to-h"][..]] {
        let seen = ken_run(folder, Stdio::piped(), "", args);
        assert_eq!(seen, (0, Vec::new()), "{args:?}");
    }
    assert_eq!(["f", "g", "h"].map(mode_of), [0o755, 0o755, 0o4755]);
    let after = folder.join("f").metadata().unwrap();
    assert_eq!((after.uid(), after.gid()), (user, group));
}

/// Promise class: normative compatibility vector for a full device, and transition sentinel for
/// the other two. A line that cannot be written does not stop the changes.
#[test]
fn a_lost_line_is_as_stated() {
    let folder = tempfile::tempdir_in("/tmp").unwrap();
    let file = folder.path().join("f");
    std::fs::write(&file, "x").unwrap();
    let full = std::fs::File::options()
        .write(true)
        .open("/dev/full")
        .unwrap();
    // The reader is dropped here.
    let unread = std::io::pipe().unwrap().1;
    for (stdout, redirection, code, why) in [
        (full.into(), "", 1, "No space left on device"),
        // GNU is ended by a signal, without a word.
        (unread.into(), "", 1, "Broken pipe"),
        // GNU says `Bad file descriptor` and exits with 1.
        (Stdio::null(), ">&-", 0, ""),
    ] {
        let program = std::fs::Permissions::from_mode(0o4755);
        std::fs::set_permissions(&file, program).unwrap();
        let seen = ken_run(folder.path(), stdout, redirection, &["-v", "", "f"]);
        let told = match why {
            "" => Vec::new(),
            _ => vec![format!("chgrp: write error: {why}")],
        };
        assert_eq!(seen, (code, told), "{why}{redirection}");
        assert_eq!(file.metadata().unwrap().mode() & 0o7777, 0o755, "{why}");
    }
}

/// Promise class: normative compatibility vector, for the tool's own help.
#[test]
fn the_help_comes_before_what_follows() {
    let folder = tempfile::tempdir_in("/tmp").unwrap();
    let (code, told) = ken_run(
        folder.path(),
        Stdio::piped(),
        "",
        &["-R", "--help", "--nosuch"],
    );
    assert_eq!(code, 0, "{told:?}");
    assert!(told[0].starts_with("usage: chgrp "), "{told:?}");
}
