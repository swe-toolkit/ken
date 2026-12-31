//! APP-COREUTILS-CP-LINKS-AND-ATTRIBUTES and APP-COREUTILS-CP-REPLACING:
//! `examples/cp/cp.ken.md`, checked and run with the options for links, modes and times, and
//! with those about a file that is there already.
//!
//! `fixtures/coreutils_cp/gnu.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `cp` gave for them in that tree with `LC_ALL=C`. `replacing.txt` and `pipes.txt`
//! have more rows in the same tree. No test runs a `cp` program. The tests named `*_as_stated`
//! pin the tool's own answers and say what GNU does.
//!
//! GNU copies two names of one file in the order in which the file system lists them. Where
//! that shows, a row has two answers, one for each order, and the tool must give one of them.
//!
//! `support/recorded_rows.rs` runs the rows and says what is compared.
//! `cat_coreutils_cp.rs` has the rows for the options that came first.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;

#[path = "support/recorded_rows.rs"]
mod recorded_rows;

use recorded_rows::{agree, check_group, check_rows, checked_tool, entries, gnu_rows, run};
use recorded_rows::{Answer, Entry, Place, Row, STACK};

const TOOL: &str = "cp";

const IN_ORDER: bool = false;

const FIXTURES: [&str; 3] = [
    include_str!("fixtures/coreutils_cp/gnu.txt"),
    include_str!("fixtures/coreutils_cp/replacing.txt"),
    include_str!("fixtures/coreutils_cp/pipes.txt"),
];

/// AC-1. Promise class: normative compatibility vector. How a link in the way of a file is
/// treated without any of the new options.
#[test]
fn files_match_gnu() {
    check_group("files_match_gnu", "files");
}

/// AC-1. Promise class: normative compatibility vector. `-P`, and `-r` alone.
#[test]
fn copied_links_match_gnu() {
    check_group("copied_links_match_gnu", "copied links");
}

/// AC-1. Promise class: normative compatibility vector. `-L` and `-H`, also where a link leads
/// back up.
#[test]
fn followed_links_match_gnu() {
    check_group("followed_links_match_gnu", "followed links");
}

/// AC-1. Promise class: normative compatibility vector. AC-2: `-d` and `--preserve=links`.
#[test]
fn names_of_one_file_match_gnu() {
    check_group("names_of_one_file_match_gnu", "names of one file");
}

/// AC-1. Promise class: normative compatibility vector. `-l`.
#[test]
fn hard_links_match_gnu() {
    check_group("hard_links_match_gnu", "hard links");
}

/// AC-1. Promise class: normative compatibility vector. `-s`.
#[test]
fn symbolic_links_match_gnu() {
    check_group("symbolic_links_match_gnu", "symbolic links");
}

/// AC-1. Promise class: normative compatibility vector. `--preserve` and `--no-preserve`.
#[test]
fn attributes_match_gnu() {
    check_group("attributes_match_gnu", "attributes");
}

/// AC-1. Promise class: normative compatibility vector. `-p`, and AC-3 for a folder without
/// write permission.
#[test]
fn modes_and_times_match_gnu() {
    check_group("modes_and_times_match_gnu", "modes and times");
}

/// AC-1. Promise class: normative compatibility vector. `-a`, with AC-2 and AC-3.
#[test]
fn archives_match_gnu() {
    check_group("archives_match_gnu", "archives");
}

/// AC-1. Promise class: normative compatibility vector. The order of options, long names, and
/// what is refused.
#[test]
fn options_match_gnu() {
    check_group("options_match_gnu", "options");
}

/// AC-1. Promise class: normative compatibility vector. What is said and what is left when a
/// system call fails.
#[test]
fn faults_match_gnu() {
    check_group("faults_match_gnu", "faults");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `--remove-destination`,
/// and `-f`.
#[test]
fn removal_first_matches_gnu() {
    check_group("removal_first_matches_gnu", "removed first");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `-i`, and what an answer is.
#[test]
fn questions_match_gnu() {
    check_group("questions_match_gnu", "questions");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `-u`, `--update` and `-n`.
#[test]
fn updates_match_gnu() {
    check_group("updates_match_gnu", "updates");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `-b`, `-S`, the two
/// variables, and `cp -bf a a`.
#[test]
fn backups_match_gnu() {
    check_group("backups_match_gnu", "backups");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `-b` and
/// `--remove-destination` when both names lead to one file.
#[test]
fn names_of_backups_match_gnu() {
    check_group("names_of_backups_match_gnu", "two names and a backup");
}

/// APP-COREUTILS-CP-AND-INSTALL-READ-PIPES-AND-DEVICES, AC-1 and AC-4. Promise class: normative
/// compatibility vector. What a pipe gives is copied, also where the copy fails in the middle.
#[test]
fn pipes_as_a_source_match_gnu() {
    check_group("pipes_as_a_source_match_gnu", "pipes as a source");
}

/// The same package, AC-1. Promise class: normative compatibility vector. If links are not
/// followed, what a pipe gives is not written into a file that is there, nor into what a link
/// leads to. With `-H` and `-L`, and from a plain file, it is.
#[test]
fn what_is_there_is_replaced_without_following_links_as_by_gnu() {
    check_group(
        "what_is_there_is_replaced_without_following_links_as_by_gnu",
        "what is there when links are not followed",
    );
}

/// The same package, AC-1. Promise class: normative compatibility vector. What goes into a pipe,
/// and when a file takes its place.
#[test]
fn pipes_as_the_copy_match_gnu() {
    check_group("pipes_as_the_copy_match_gnu", "pipes as the copy");
}

/// The same package, AC-1. Promise class: normative compatibility vector. Two names of one pipe.
#[test]
fn one_pipe_twice_matches_gnu() {
    check_group("one_pipe_twice_matches_gnu", "one pipe twice");
}

/// The same package, AC-1. Promise class: normative compatibility vector. `/dev/null`,
/// `/dev/stdin` and `/dev/stdout`. A test writes to no other device.
#[test]
fn devices_and_standard_streams_match_gnu() {
    check_group(
        "devices_and_standard_streams_match_gnu",
        "devices and standard streams",
    );
}

/// APP-COREUTILS-ABSOLUTE-PATHS, AC-1. Promise class: normative compatibility vector. Operands
/// through `..` and through links that lead out of the working directory and back, `-l`, `-s`
/// and `--parents` included. Whole paths are in `cat_coreutils_follow_links.rs`.
#[test]
fn paths_that_lead_anywhere_match_gnu() {
    check_group("paths_that_lead_anywhere_match_gnu", "anywhere");
}

/// Promise class: normative compatibility vector. The copy of a source that ends in `..` is the
/// target itself, as for one that ends in `.`, and never what is above it. The file `e/a` beside
/// the target has the name of one in the source, and stays.
#[test]
fn a_source_that_ends_in_two_dots_matches_gnu() {
    check_group(
        "a_source_that_ends_in_two_dots_matches_gnu",
        "a source that ends in two dots",
    );
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `--parents` and
/// `--strip-trailing-slashes`.
#[test]
fn parents_match_gnu() {
    check_group("parents_match_gnu", "parents");
}

/// CP-PIPE-AND-PASSED-DIRECTORIES AC-1. Promise class: normative compatibility vector. A
/// link to a pipe or a socket, with `-l` and `-s`, where something has the name already.
/// Links to a symbolic link and to a plain file are the controls.
#[test]
fn special_files_match_gnu() {
    check_group("special_files_match_gnu", "special files");
}

/// CP-PIPE-AND-PASSED-DIRECTORIES AC-1. Promise class: normative compatibility vector. The
/// modes and times of the directories that `--parents` makes when a file or nothing stands
/// on the way, with other modes and masks. The controls get as far as the copy.
#[test]
fn ways_that_end_match_gnu() {
    check_group("ways_that_end_match_gnu", "ways that end");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `--attributes-only`,
/// `--sparse`, `--reflink`, `--debug`, `-x`, `--copy-contents` and `--keep-directory-symlink`.
#[test]
fn contents_match_gnu() {
    check_group("contents_match_gnu", "contents");
}

/// CP-REPLACING AC-3. Promise class: normative compatibility vector. Pairs of options that
/// the groups above do not have. With them, each two of the 14 options about a file that is
/// there stand together in a row.
#[test]
fn pairs_of_options_match_gnu() {
    check_group("pairs_of_options_match_gnu", "pairs of options");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. What excludes what, and
/// short beginnings of names and words.
#[test]
fn words_match_gnu() {
    check_group("words_match_gnu", "words");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. Random commands with two
/// or more of these options.
#[test]
fn mixed_options_match_gnu() {
    check_group("mixed_options_match_gnu", "mixed");
}

/// CP-INTO-A-LINK-TO-ITS-FOLDER AC-1 and AC-2. Promise class: normative compatibility vector.
/// The target folder is named by a link, and the copy takes the place of that link or of one
/// beside it. The rows compare every name that is left, so a spare name would show.
#[test]
fn a_link_to_the_folder_matches_gnu() {
    check_group("a_link_to_the_folder_matches_gnu", "a link to the folder");
}

/// CP-KEEPS-A-FILE-NAMED-THROUGH-A-LINK AC-1 to AC-3. Promise class: normative compatibility
/// vector. The file is named through a link to a folder, and a new file would take its place.
/// Then `--keep-directory-symlink` with `--remove-destination`.
#[test]
fn a_file_onto_itself_matches_gnu() {
    check_group(
        "a_file_onto_itself_matches_gnu",
        "a file onto itself through a link",
    );
}

/// RT-FS-NAMES-FROM-AN-OPEN-FOLDER. Promise class: normative compatibility vector. What goes on
/// inside an open folder and what by its path: second names in two operands and over a link,
/// links that lead to the file in the way, and a DEST that is a link or the copy itself.
#[test]
fn copies_from_an_open_folder_match_gnu() {
    check_group(
        "copies_from_an_open_folder_match_gnu",
        "from an open folder",
    );
}

/// Promise class: durable invariant of the comparison itself. MEASURED: which access times it
/// takes for the folder `n/ls` of `-aL d n`, whose source is `d/s`. CLAIMED: only GNU's `now`
/// and the time of that source. Three other folders have the same modification time.
#[test]
fn an_access_time_is_that_of_the_source() {
    let rows = gnu_rows();
    let row = rows
        .iter()
        .find(|row| row.args == [&b"-aL"[..], b"d", b"n"]);
    let changes = &row.expect("the row").answers[0].changes;
    let at = changes
        .iter()
        .position(|line| line.starts_with("made dir n/ls "));
    let at = at.expect("the folder");
    let takes = |accessed: &str| {
        let mut found: Vec<String> = changes.iter().map(|line| one_time(line)).collect();
        found[at] = format!("made dir n/ls 755 {accessed} 140.000000000");
        agree(&found, changes)
    };
    assert!(takes("now") && takes("99.000000010"));
    for other in [
        "97.000000008",
        "98.000000009",
        "106.000000016",
        "140.000000000",
    ] {
        assert!(!takes(other), "{other}");
    }
}

/// Promise class: durable invariant of the comparison itself. MEASURED: every row with two
/// answers, against each of them and against both mixtures of their changes. CLAIMED: a run
/// may copy two names in either order, and a mixture passes only if no source shows that it
/// was read, as in a file system that keeps no access times. THE GAP: none known.
#[test]
fn a_row_takes_each_order_and_no_mixture() {
    let rows = gnu_rows();
    let two = |row: &&Row| row.answers.len() > 1;
    let mut mixtures = 0;
    for row in rows.iter().filter(two) {
        let takes = |gave: &Answer| row.answers.iter().any(|answer| answer.takes(gave));
        let told = |answer: &Answer| Answer {
            changes: answer.changes.iter().map(|line| one_time(line)).collect(),
            ..answer.clone()
        };
        let [first, second] = &row.answers[..] else {
            panic!("{row:?}");
        };
        let (first, second) = (told(first), told(second));
        assert!(takes(&first) && takes(&second), "{row:?}");
        // What is made of one of the two names, and all else from the other answer.
        let of_one = |line: &&String| {
            let name = line.split(' ').nth(2).unwrap_or_default();
            name.ends_with("/x") || name.ends_with("/1")
        };
        for (one, other) in [(&first, &second), (&second, &first)] {
            let mut mixed = one.clone();
            mixed.changes.retain(|line| !of_one(&line));
            mixed
                .changes
                .extend(other.changes.iter().filter(of_one).cloned());
            if mixed.takes(one) || mixed.takes(other) {
                continue;
            }
            // An access time that shows the reading, or a link to the other name.
            let shows = |line: &String| {
                let common = first.changes.contains(line) && second.changes.contains(line);
                !common && (line.contains(" now ") || line.starts_with("made same "))
            };
            let order_shows = mixed.changes.iter().any(shows);
            assert!(!takes(&mixed) || !order_shows, "{row:?}: {mixed:?}");
            mixtures += 1;
        }
    }
    assert!(mixtures > 0);
}

/// A line of the fixture with the first of two times.
fn one_time(line: &str) -> String {
    let words = line.split(' ');
    let words = words.map(|word| match word.strip_prefix("now/") {
        Some(_) => "now",
        None => word,
    });
    words.collect::<Vec<_>>().join(" ")
}

/// Promise class: normative compatibility vector, GNU coreutils 9.7 `cp` with `LC_ALL=C`. The
/// working folder has the mode 755. A copy onto it gives it the mode and the times of the
/// source, if they are kept, by every name that it has. If they are not kept, its access time
/// stays as it was or is that of a reading.
#[test]
fn a_copy_onto_the_working_folder_matches_gnu() {
    let row = |args: &str, mode: &str| {
        Row::new("", args)
            .given(&format!("dir t {mode} 60.000000000 60.000000000"))
            .given("file t/k k 600 60.000000000 60.000000000")
            .given("link here . 60.000000000")
            .given("times . 50.000000000 50.000000000")
    };
    let kept = "made file k k 600 60.000000000 60.000000000";
    let becomes = |mode: &str| format!("now dir . {mode} 60.000000000 60.000000000");
    let mut rows = Vec::new();
    for mode in ["700", "755", "555", "1777"] {
        rows.push(row("-a t/. .", mode).changes(kept).changes(&becomes(mode)));
    }
    for args in ["-rp t/. .", "-a t/. ./", "-a t/. ./.", "-a t/. here/"] {
        rows.push(row(args, "700").changes(kept).changes(&becomes("700")));
    }
    // Neither is kept, the mode, or the times.
    let now = "made file k k 600 now now";
    let fresh = |args: &str| row(args, "700");
    rows.push(fresh("-r t/. .").changes(now));
    rows.push(
        fresh("-r --preserve=mode t/. .")
            .changes(now)
            .changes("now dir . 700 now/50.000000000 now"),
    );
    rows.push(
        fresh("-r --preserve=timestamps t/. .")
            .changes(kept)
            .changes(&becomes("755")),
    );
    check_rows("a_copy_onto_the_working_folder_matches_gnu", &rows);
}

/// Promise class: transition sentinel for the divergences in the tool's text that belong to
/// these options. Each row says what GNU does. A row retires when the host gains what it
/// lacks here.
#[test]
fn each_divergence_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let pipe = "not copying special file 'p'";
    let inside =
        |from: &str, to: &str| format!("cannot copy a directory, '{from}', into itself, '{to}'");
    let no_times = |name: &str| format!("preserving times for '{name}': Operation not permitted");
    let folder = |name: &str| format!("dir {name} 755 60.000000000 60.000000000");
    let rows = [
        // GNU makes a pipe.
        row("-a p n").fails(pipe),
        row("-rp p n").fails(pipe),
        row("-a p b").fails(pipe),
        row("-a a p e")
            .fails(pipe)
            .changes("made file e/a aaa 640 90.000000001 100.123456789"),
        // GNU is silent too, since something has the name.
        row("-an p b"),
        // GNU copies its own copy until the path is too long: `c/o` leads to the folder
        // that the copy goes into.
        row("-rL c e")
            .given("dir c 755 60.000000000 60.000000000")
            .given("link c/o ../e 60.000000000")
            .fails(&inside("c", "e/c"))
            .changes("made dir e/c 755 now now")
            .changes("made dir e/c/o 755 now now")
            .changes("made dir e/c/o/s 755 now now")
            .changes("made file e/c/o/x ex 644 now now"),
        row("-rL d d/n").fails(&inside("d", "d/n")),
        row("-a d d").fails(&inside("d", "d/d")),
        // GNU gives `d/n/s` the access time 103.000000013. Here the tool has read `e/s`
        // before, unless the file system does not keep access times.
        row("-a e ld/n")
            .changes("made dir d/n 755 98.000000009 140.000000000")
            .changes("made dir d/n/s 755 now/103.000000013 150.000000000")
            .changes("made file d/n/x ex 644 104.000000014 400.000000000"),
        // GNU gives no mode if the times cannot be set: 600 for `a`, and 700 for `ro_d`.
        row("-p a n")
            .given("fault utimensat 1")
            .fails(&no_times("n"))
            .changes("made file n aaa 640 now now"),
        row("-p su n")
            .given("fault utimensat 1")
            .fails(&no_times("n"))
            .changes("made file n su 751 now now"),
        row("-p a b")
            .given("fault utimensat 1")
            .fails(&no_times("b"))
            .changes("now file b aaa 640 91.000000002 now"),
        row("-a ro_d n")
            .given("fault utimensat 1")
            .fails(&no_times("n"))
            .fails(&no_times("n/q"))
            .changes("made dir n 555 now now")
            .changes("made file n/q q 644 now now"),
        // GNU has made `h/g` for the way and makes it once more for the copy: `cannot create
        // directory 'h/g/.': File exists`, exit 1, and `h/g` stays empty.
        row("-r --parents g/. h")
            .given(&folder("g"))
            .given(&folder("h"))
            .given("file g/f one 644 60.000000000 60.000000000")
            .changes("made dir h/g 755 now now")
            .changes("made file h/g/f one 644 now now"),
        // GNU gives `h/a` its name back and ends with 1: `cannot create hard link 'h/a' to 'h/a':
        // No such file or directory`.
        row("-dvb --backup=numbered a a h")
            .given(&folder("h"))
            .prints("'a' -> 'h/a'")
            .prints("'a' -> 'h/a' (backup: 'h/a.~1~')")
            .changes("made file h/a aaa 640 now now")
            .changes("made same h/a.~1~ h/a"),
        // GNU: `cannot remove 'h/ld/': Not a directory`.
        row("-T -f -b a h/ld/")
            .given(&folder("h"))
            .given("link h/ld ../d 60.000000000")
            .fails("cannot remove 'h/ld/': Is a directory"),
        // GNU has renamed `h/g/up` first, and gives it its name back with one more line, `'h/g/up~'
        // -> 'h/g/up' (unbackup)`.
        row("-rvub -L g h")
            .given(&folder("g"))
            .given("link g/up . 60.000000000")
            .given(&folder("h"))
            .given(&folder("h/g"))
            .given("file h/g/up old 644 50.000000000 50.000000000")
            .fails("cannot copy cyclic symbolic link 'g/up'"),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// CP-INTO-A-LINK-TO-ITS-FOLDER AC-1. Promise class: normative compatibility vector, for what
/// the tool itself says.
///
/// MEASURED: the exit, both streams and all that is left when a copy takes the place of the link
/// `cur`, which leads to the working folder. CLAIMED: the copy is made where GNU loses the
/// link, and a folder in the place of the link gets its own mode, and no entry in it does. THE
/// GAP: GNU's answers are in the comments, as recorded.
#[test]
fn a_link_to_the_folder_is_as_stated() {
    let old = "60.000000000 60.000000000";
    let row = |args: &str| {
        Row::new("", args)
            .given(&format!("dir in 755 {old}"))
            .given("link cur . 60.000000000")
    };
    let file = |args: &str| row(args).given(&format!("file in/cur n 644 {old}"));
    let closed = |args: &str| {
        Row::new("", args)
            .given(&format!("dir in 755 {old}"))
            .given(&format!("file in/cur n 644 {old}"))
            .given("link cur e 60.000000000")
            .given(&format!("file e/cur o 644 {old}"))
            .given("mode e 555")
    };
    let line = "'in/cur' -> 'cur/cur'";
    let mut rows = vec![
        // GNU removes `cur`, cannot make the copy, and exits with 1.
        file("-vT --remove-destination in/cur cur/cur")
            .prints(line)
            .prints("removed 'cur/cur'")
            .changes("made file cur n 644 now now"),
        file("-lvT --remove-destination in/cur cur/cur")
            .prints(line)
            .prints("removed 'cur/cur'")
            .changes("made same cur in/cur"),
        file("-svT --remove-destination in/cur cur/cur")
            .prints(line)
            .prints("removed 'cur/cur'")
            .changes("made link cur in/cur now now"),
        row("-PvT in/cur cur/cur")
            .given("link in/cur q 60.000000000")
            .prints(line)
            .prints("removed 'cur/cur'")
            .changes("made link cur q now now"),
        file("-rvT --remove-destination in cur/.")
            .prints("'in/cur' -> 'cur/./cur'")
            .prints("removed 'cur/./cur'")
            .changes("made file cur n 644 now now"),
        file("-rvT --remove-destination in cur/.")
            .given(&format!("file in/z zz 644 {old}"))
            .prints("'in/cur' -> 'cur/./cur'")
            .prints("removed 'cur/./cur'")
            .prints("'in/z' -> 'cur/./z'")
            .changes("made file cur n 644 now now")
            .changes("made file z zz 644 now now"),
        // GNU renames `cur`, then finds neither the way to the copy nor the one back to the
        // backup, and exits with 1.
        file("-rbvT in cur/.")
            .prints("'in/cur' -> 'cur/./cur' (backup: 'cur/./cur~')")
            .changes("made file cur n 644 now now")
            .changes("made link cur~ . now 60.000000000"),
        // GNU does the same and then says `preserving permissions for 'cur/.': Not a directory`.
        file("-abv in/. cur")
            .prints("'in/./cur' -> 'cur/./cur' (backup: 'cur/./cur~')")
            .changes(&format!("made file cur n 644 {old}"))
            .changes("made link cur~ . now 60.000000000")
            .changes(&format!("now dir . 755 {old}")),
        // GNU copies `d` into itself first, as without the link.
        Row::new("", "-rbv a d d/cur")
            .given("link d/cur . 60.000000000")
            .prints("'a' -> 'd/cur/a'")
            .fails("cannot copy a directory, 'd', into itself, 'd/cur/d'")
            .changes("made file d/a aaa 640 now now"),
        file("-rbv in/cur d d/cur")
            .given("link d/cur . 60.000000000")
            .prints("'in/cur' -> 'd/cur/cur' (backup: 'd/cur/cur~')")
            .fails("cannot copy a directory, 'd', into itself, 'd/cur/d'")
            .changes("made file d/cur n 644 now now")
            .changes("made link d/cur~ . now 60.000000000"),
        // GNU does not print the line of the copy that cannot be made.
        closed("-bv in/cur cur")
            .prints("'in/cur' -> 'cur/cur' (backup: 'cur/cur~')")
            .fails("cannot backup 'cur/cur': Permission denied"),
        closed("-v --remove-destination in/cur cur")
            .prints(line)
            .fails("cannot remove 'cur/cur': Permission denied"),
    ];
    for (args, backup, times) in [
        ("-abv in/cur cur", "cur~", old),
        ("-rbpv in/cur cur", "cur~", old),
        ("-rbv --preserve=mode in/cur cur", "cur~", "now now"),
        ("-av --backup=numbered in/cur cur", "cur.~1~", old),
    ] {
        let folder = |mode: &str| {
            row(args)
                .given(&format!("dir in/cur {mode} {old}"))
                .prints(line)
                .changes(&format!("made dir cur {mode} {times}"))
                .changes(&format!("made link {backup} . now 60.000000000"))
        };
        // GNU says `preserving permissions for 'cur/cur': No such file or directory`, exits with
        // 1, and leaves the folder with the mode that it was made with: 700 where the owner is
        // kept too.
        rows.push(
            folder("750")
                .given(&format!("file in/cur/q q 644 {old}"))
                .prints("'in/cur/q' -> 'cur/cur/q'")
                .changes(&format!("made file cur/q q 644 {times}")),
        );
        // GNU exits with 0, and gives the mode of the folder to the private file in it.
        rows.push(
            folder("755")
                .given(&format!("file in/cur/cur in 600 {old}"))
                .prints("'in/cur/cur' -> 'cur/cur/cur'")
                .changes(&format!("made file cur/cur in 600 {times}")),
        );
    }
    // GNU looks for `d/s` too at a name inside the new folder, `cur/s`, does not find it, and
    // leaves it with 700.
    rows.push(
        row("-abv in/cur d/s cur")
            .given(&format!("dir in/cur 750 {old}"))
            .prints(line)
            .prints("'d/s' -> 'cur/s'")
            .prints("'d/s/y' -> 'cur/s/y'")
            .changes(&format!("made dir cur 750 {old}"))
            .changes("made link cur~ . now 60.000000000")
            .changes("made dir s 755 99.000000010 140.000000000")
            .changes("made file s/y yy 644 102.000000012 120.000000000"),
    );
    check_rows("a_link_to_the_folder_is_as_stated", &rows);
}

/// CP-KEEPS-A-FILE-NAMED-THROUGH-A-LINK AC-1. Promise class: normative compatibility vector,
/// for what the tool itself says. MEASURED: a file that is named through a link to its folder
/// and copied onto itself, where GNU removes or renames it before it looks for the source.
/// CLAIMED: with two names the tool refuses and changes nothing, and with `-b` it makes the
/// copy and the backup. THE GAP: GNU's answers are in the comments, as recorded.
#[test]
fn a_file_onto_itself_is_as_stated() {
    let old = "60.000000000 60.000000000";
    let one = |args: &str| {
        Row::new("", args)
            .given("bare")
            .given(&format!("file f ff 600 {old}"))
            .given("link l . 60.000000000")
            .given(&format!("dir s 755 {old}"))
            .given(&format!("file s/f sf 644 {old}"))
            .given("link cur s 60.000000000")
    };
    let two = |args: &str| one(args).given("same g f");
    let refused = |args: &str, source: &str, name: &str| {
        two(args).fails(&format!("'{source}' and '{name}' are the same file"))
    };
    let below = |args: &str, name: &str| {
        let row = one(args).given("same s/g s/f");
        row.fails(&format!("'cur/f' and '{name}' are the same file"))
    };
    let question = "cp: overwrite './f'? cp: 'l/f' and './f' are the same file";
    let mut asked = two("-i --remove-destination l/f .").answers("y\n");
    asked.answer().errors.push(question.to_owned());
    asked.answer().exit = 1;
    let backup = |accessed: &str| format!("made file f~ ff 600 {accessed} 60.000000000");
    // The copy is made first, so this file has been read.
    let read = backup("now/60.000000000");
    let rows = [
        // GNU removes `f`, says `cannot open 'l/f' for reading`, and exits with 1.
        refused("--remove-destination l/f .", "l/f", "./f"),
        refused("-r --remove-destination l/f l", "l/f", "l/f"),
        refused("--attributes-only --remove-destination l/f .", "l/f", "./f"),
        refused("-a --remove-destination l/f .", "l/f", "./f"),
        refused("-T --remove-destination f l/f", "f", "l/f"),
        asked,
        below("--remove-destination cur/f s", "s/f"),
        below("--remove-destination cur/f cur", "cur/f"),
        // GNU does the same with `l/f`. Then `g` is the only name, and it refuses `l/g`.
        refused("--remove-destination l/f l/g .", "l/f", "./f")
            .fails("'l/g' and './g' are the same file"),
        // GNU does the same with `l/f`, and then makes the second copy.
        refused("-v --remove-destination l/f cur/f .", "l/f", "./f")
            .prints("'cur/f' -> './f'")
            .prints("removed './f'")
            .changes("made file f sf 644 now now"),
        // GNU does the same with `ke/f`.
        two("-v --remove-destination g ke/f e")
            .given(&format!("dir e 755 {old}"))
            .given("link ke e 60.000000000")
            .given("same e/f f")
            .prints("'g' -> 'e/g'")
            .fails("'ke/f' and 'e/f' are the same file")
            .changes("made file e/g ff 600 now now"),
        // GNU says this of each entry in the folder.
        one("-r --remove-destination l/s .").fails("'l/s' and './s' are the same file"),
        one("-rs --remove-destination cur/. s").fails("'cur/.' and 's/.' are the same file"),
        // GNU renames `f`, does not find `l/f`, gives `f` its name back, and exits with 1.
        one("-b --remove-destination l/f .")
            .changes("made file f ff 600 now now")
            .changes(&read),
        one("-b l/f .")
            .changes("made file f ff 600 now now")
            .changes(&read),
        one("-b --attributes-only --remove-destination l/f .")
            .changes("made file f \"\" 600 now now")
            .changes(&backup("60.000000000")),
        two("-b --remove-destination l/f .")
            .changes("made file f ff 600 now now")
            .changes("made same f~ g"),
    ];
    check_rows("a_file_onto_itself_is_as_stated", &rows);
}

/// Promise class: transition sentinel for the divergences in the tool's text that belong to
/// the options about a file that is there. Each row says what GNU does.
#[test]
fn each_divergence_in_replacing_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let denied = "cannot open 'zero' for reading: Permission denied";
    let no_clone = |to: &str| format!("failed to clone '{to}' from 'a': Operation not supported");
    let full = |name: &str| format!("error writing '{name}': No space left on device");
    let plain = "copy offload: avoided, reflink: no, sparse detection: no";
    let destroys = "backing up 'a' might destroy source;  'a~' not copied";
    let made_b = "made file b aaa 640 now now";
    let old = "file e/a q 644 60.000000000 60.000000000";
    let long = |count: usize| "n".repeat(count);
    let rows = [
        // GNU has removed or emptied the old file by then.
        row("--remove-destination zero a").fails(denied),
        row("--remove-destination -v zero a")
            .fails(denied)
            .prints("'zero' -> 'a'"),
        row("-adv zero a").fails(denied).prints("'zero' -> 'a'"),
        row("--remove-destination b a")
            .given("fault write 28")
            .fails(&full("a")),
        row("--preserve=links b a")
            .given("fault write 28")
            .fails(&full("a")),
        row("-f b ro").given("fault write 28").fails(&full("ro")),
        row("--remove-destination -s a e/x")
            .fails("e/x: can make relative symbolic links only in current directory"),
        row("-P la b")
            .given("fault symlink 28")
            .fails("cannot create symbolic link 'b': No space left on device"),
        row("-sdv b e/ha")
            .given("same e/ha a")
            .fails("e/ha: can make relative symbolic links only in current directory")
            .prints("'b' -> 'e/ha'"),
        row("-rs d/s/. e/s")
            .given("fifo d/s/p 644 60.000000000 60.000000000")
            .given("file e/s/p P 600 60.000000000 60.000000000")
            .fails("e/s/./p: can make relative symbolic links only in current directory")
            .fails("e/s/./y: can make relative symbolic links only in current directory"),
        // GNU does not print the line of the copy.
        row("-Pv la ro_d/q")
            .fails("cannot remove 'ro_d/q': Permission denied")
            .prints("'la' -> 'ro_d/q'"),
        row("-dv a ro_d/q")
            .given("same q ro_d/q")
            .fails("cannot remove 'ro_d/q': Permission denied")
            .prints("'a' -> 'ro_d/q'"),
        // GNU removes the old file in a step of its own, and says the same if that fails.
        row("-P la b")
            .given("fault rename 16")
            .fails("cannot remove 'b': Device or resource busy"),
        row("-d b a")
            .given("fault rename 16")
            .fails("cannot remove 'a': Device or resource busy"),
        row("--remove-destination b a")
            .given("fault rename 13")
            .fails("cannot remove 'a': Permission denied"),
        row("--reflink=always a b").fails(&no_clone("b")),
        row("--reflink=always -f a ro").fails(&no_clone("ro")),
        row("--reflink --remove-destination a b").fails(&no_clone("b")),
        // GNU names the missing folder.
        row("--reflink a no/n").fails(&no_clone("no/n")),
        // GNU removes the link and then finds no source.
        row("--remove-destination la la").changes("made file la aaa 640 now now"),
        row("--remove-destination -l la la").changes("made same la a"),
        // GNU replaces the link `a~` by the backup and then cannot read it.
        row("-bP a~ a")
            .given("link a~ b 60.000000000")
            .fails(destroys),
        // GNU cuts these names and makes a backup.
        row(&format!("-b b {}", long(255)))
            .given(&format!(
                "file {} k 644 60.000000000 60.000000000",
                long(255)
            ))
            .fails(&format!(
                "cannot backup '{}': File name too long",
                long(255)
            )),
        row(&format!("-S {} b a", long(255))).fails("cannot backup 'a': File name too long"),
        // GNU fails with `File exists` for `e/a`, since it has made a folder before.
        row("--parents d/x a e")
            .given(old)
            .changes("made dir e/d 700 now now")
            .changes("made file e/d/x xx 600 now now")
            .changes("now file e/a aaa 644 60.000000000 now"),
        row("--parents -n d/x a e")
            .given(old)
            .changes("made dir e/d 700 now now")
            .changes("made file e/d/x xx 600 now now"),
        row("--parents -b d/x a e")
            .given(old)
            .changes("made dir e/d 700 now now")
            .changes("made file e/d/x xx 600 now now")
            .changes("made file e/a aaa 640 now now")
            .changes("made file e/a~ q 644 60.000000000 60.000000000"),
        row("--parents -r d/s/. e")
            .changes("made dir e/d 700 now now")
            .changes("made dir e/d/s 755 now now")
            .changes("made file e/d/s/y yy 644 now now"),
        // GNU says `failed to preserve times for`.
        row("--parents -p d/s/y e")
            .given("fault utimensat 1")
            .fails("preserving times for 'e/d/s': Operation not permitted")
            .fails("preserving times for 'e/d/s/y': Operation not permitted")
            .changes("made dir e/d 700 now now")
            .changes("made dir e/d/s 700 now now")
            .changes("made file e/d/s/y yy 644 now now"),
        // GNU copies in another way and says so.
        row("--debug a n")
            .prints("'a' -> 'n'")
            .prints(plain)
            .changes("made file n aaa 640 now now"),
        row("--debug --sparse=always --remove-destination a b")
            .prints("'a' -> 'b'")
            .prints("removed 'b'")
            .prints(plain)
            .changes(made_b),
        row("--debug zero n").prints("'zero' -> 'n'").fails(denied),
        // GNU copies what is in `d`, since `e/d/s` was there.
        row("-r --parents d/s/.. e")
            .given("dir e/d 755 60.000000000 60.000000000")
            .given("dir e/d/s 755 60.000000000 60.000000000")
            .fails("cannot create directory 'e/d/s/..': File exists"),
        // GNU copies what is in `d` beside `e/k`, over the `e/a` that is there.
        row("-r --parents .. k")
            .given("dir e/k 755 60.000000000 60.000000000")
            .given("file e/a other 644 60.000000000 60.000000000")
            .given("link d/s/k ../../e/k 60.000000000")
            .given("in d/s")
            .fails("cannot create directory 'k/..': File exists"),
        // GNU has other words for a pipe: `Invalid argument`.
        row("--reflink=always p n")
            .given("writer p \"\"")
            .fails("failed to clone 'n' from 'p': Operation not supported"),
        row("--reflink=always a p")
            .given("reader p")
            .fails("failed to clone 'p' from 'a': Operation not supported")
            .changes("read p \"\""),
        // GNU makes a pipe and a backup, or asks first.
        row("-rb p a").fails("not copying special file 'p'"),
        row("-ri p b")
            .answers(
                "y
",
            )
            .fails("overwrite 'b'? cp: not copying special file 'p'"),
        // GNU removes `b` and makes no backup.
        row("-rb d/s/. b")
            .changes("made dir b 755 now now")
            .changes("made file b/y yy 644 now now")
            .changes("made file b~ bbbbb 755 91.000000002 200.000000000"),
        // GNU says this of each entry in the folder.
        row("-a --remove-destination ld/. d").fails("'ld/.' and 'd/.' are the same file"),
        row("-ab ld/. d").fails("'ld/.' and 'd/.' are the same file"),
        // GNU removes the newer `e/ha` and makes it another name of `e/a`.
        row("-u a ha e")
            .given("file e/a new 644 60.000000000 500.000000000")
            .given("file e/ha neu 644 60.000000000 500.000000000"),
    ];
    check_rows("each_divergence_in_replacing_is_as_stated", &rows);
}

/// CP-REPLACING AC-2. Promise class: normative compatibility vector, for what the tool itself
/// says. With `-b` the copy is made before the old file is renamed. MEASURED: commands that
/// fail with an older backup there, or whose source is a link to one. CLAIMED: after each of
/// them every old text is there, and the first part has those where GNU loses one. THE GAP:
/// the last rename may fail, and no row has that.
#[test]
fn a_backup_loses_no_text_as_stated() {
    let older = "file a~ older 644 60.000000000 60.000000000";
    let to_older = "link l a~ 60.000000000";
    let kept_a = "made same a~ ha";
    let row = |args: &str| Row::new("", args).given(older);
    let denied = "cannot open 'zero' for reading: Permission denied";
    let elsewhere = "can make relative symbolic links only in current directory";
    let destroys = "backing up 'a' might destroy source;  'l' not copied";
    let first_number = |folder: &str, mode: &str| {
        Row::new("", &format!("--backup=numbered b {folder}/a"))
            .given(&format!("dir {folder} {mode} 60.000000000 60.000000000"))
            .given(&format!(
                "file {folder}/a old 644 60.000000000 60.000000000"
            ))
            .given(&format!(
                "file {folder}/a.~1~ older 644 60.000000000 60.000000000"
            ))
    };
    let rows = [
        // GNU does not end.
        first_number("shut", "300").fails("cannot backup 'shut/a': File exists"),
        Row::new("", "-bf --backup=numbered shut/a shut/a")
            .given("dir shut 300 60.000000000 60.000000000")
            .given("file shut/a old 644 60.000000000 60.000000000")
            .given("file shut/a.~1~ older 644 60.000000000 60.000000000")
            .fails("cannot backup 'shut/a': File exists"),
        Row::new("", "-r --backup=numbered d/s shut/a")
            .given("dir shut 300 60.000000000 60.000000000")
            .given("file shut/a old 644 60.000000000 60.000000000")
            .given("file shut/a.~1~ older 644 60.000000000 60.000000000")
            .fails("cannot backup 'shut/a': File exists"),
        // As with GNU, if the folder can be listed.
        first_number("open", "755")
            .changes("made file open/a bbbbb 755 now now")
            .changes("made file open/a.~2~ old 644 60.000000000 60.000000000"),
        // GNU loses the source, or the older backup. `a` has its text now.
        row("-b l a")
            .given(to_older)
            .changes("made file a older 644 now now")
            .changes(kept_a),
        row("-bl l a")
            .given(to_older)
            .changes("made file a older 644 60.000000000 60.000000000")
            .changes(kept_a),
        row("-bs l a").given(to_older).fails(destroys),
        // The older backup has another name, so its text stays.
        row("-bs l a")
            .given(to_older)
            .given("same more a~")
            .changes("made link a l now now")
            .changes(kept_a),
        // GNU loses the older backup.
        row("-b zero a").fails(denied),
        row("-bf zero a").fails(denied),
        row("-b b a")
            .given("fault write 28")
            .fails("error writing 'a': No space left on device"),
        row("-b -s b e/x")
            .given("file e/x~ older 644 60.000000000 60.000000000")
            .fails(&format!("e/x: {elsewhere}")),
        // GNU gives the old file its name back, and says so.
        Row::new("", "-bv -s a e/x")
            .prints("'a' -> 'e/x' (backup: 'e/x~')")
            .fails(&format!("e/x: {elsewhere}")),
        // GNU does not print the line of the copy.
        Row::new("", "-bv a ro_d/q")
            .prints("'a' -> 'ro_d/q' (backup: 'ro_d/q~')")
            .fails("cannot backup 'ro_d/q': Permission denied"),
        Row::new("", "-bv b a")
            .given("dir a~ 755 60.000000000 60.000000000")
            .prints("'b' -> 'a' (backup: 'a~')")
            .fails("cannot backup 'a': Is a directory"),
        // GNU keeps the old file and not the copy.
        Row::new("", "-b -p b a")
            .given("fault utimensat 1")
            .fails("preserving times for 'a': Operation not permitted")
            .changes("made file a bbbbb 755 now now")
            .changes(kept_a),
    ];
    check_rows("a_backup_loses_no_text_as_stated", &rows);
}

/// Promise class: normative compatibility vector, for what the tool itself says. MEASURED:
/// commands with `-b` whose way to the source, or whose earlier copy, is the file that gets
/// another name. CLAIMED: the tool copies there, while GNU renames that file first and then
/// fails. THE GAP: none known.
#[test]
fn a_backup_of_the_way_to_the_source_is_as_stated() {
    let row = |args: &str| {
        let row = Row::new("", args).given("link lla la 60.000000000");
        row.given("same hla la")
    };
    let mut asked = row("--no-preserve=mode -i -bu d/lx ld")
        .answers("y\n")
        .changes("made file d/lx xx 644 now now")
        .changes("made link d/lx~ x now/60.000000000 60.000000000");
    let question = "cp: overwrite 'ld/lx'?\\s\\c".to_owned();
    asked.answer().errors.push(question);
    let through = |args: &str| {
        row(args)
            .prints("'lla' -> 'la' (backup: 'la~')")
            .changes("made file la aaa 640 now now")
            .changes("made same la~ hla")
    };
    let rows = [
        through("-bv lla la"),
        through("-bfv lla la"),
        through("-uvb lla la"),
        row("-lvb la la")
            .prints("'la' -> 'la' (backup: 'la~')")
            .changes("made same la a")
            .changes("made same la~ hla"),
        row("-lvb hla hla")
            .prints("'hla' -> 'hla' (backup: 'hla~')")
            .changes("made same hla a")
            .changes("made same hla~ la"),
        row("-lvb lla lla")
            .prints("'lla' -> 'lla' (backup: 'lla~')")
            .changes("made link lla~ la now/60.000000000 60.000000000")
            .changes("made same lla a"),
        asked,
        // GNU says `File exists`.
        row("-b b ha")
            .given("same ha~ ha")
            .changes("made file ha bbbbb 755 now now"),
        // GNU finds no `e/a` for the second name.
        row("-a --backup=t a ha a e")
            .changes("made file e/a aaa 640 90.000000001 100.123456789")
            .changes("made same e/ha e/a")
            .changes("made same e/a.~1~ e/a"),
    ];
    check_rows("a_backup_of_the_way_to_the_source_is_as_stated", &rows);
}

/// CP-REPLACING AC-2. Promise class: durable invariant. A run that is killed in the middle of
/// a copy that takes the place of a file leaves the old text, under its own name or under
/// that of the backup.
#[test]
fn a_killed_run_leaves_the_old_file() {
    // The arguments, the call at which the process ends, where the text of `a` is then, and
    // the other names that are new.
    let cases: [(&str, &str, &str, &[&str]); 9] = [
        ("--remove-destination b a", "write", "a", &[".cp-*"]),
        ("--remove-destination b a", "rename", "a", &[".cp-*"]),
        ("--preserve=links b a", "write", "a", &[".cp-*"]),
        ("-P la2 a", "rename", "a", &[".cp-*"]),
        ("-lf b a", "rename", "a", &[".cp-*"]),
        ("-b b a", "rename", "a", &[".cp-*"]),
        ("-b b a", "write", "a", &[".cp-*"]),
        ("--backup=numbered b a", "write", "a", &[".cp-*"]),
        ("-b -P la2 a", "symlink", "a", &[]),
    ];
    let work = || {
        let mut program = Some(checked_tool());
        for (args, call, old, new) in cases {
            let row = Row::new("", args)
                .given("link la2 b 60.000000000")
                .given(&format!("fault {call} 0"));
            let place = Place::new(&row.given);
            let before = entries(&place.inner);
            let seen = run(&mut program, &row, &place);
            let after = entries(&place.inner);
            let name = |name: &Vec<u8>| {
                let name = String::from_utf8(name.clone()).unwrap();
                match name.strip_prefix(".cp-") {
                    Some(letters) if letters.len() == 16 => ".cp-*".to_owned(),
                    _ => name,
                }
            };
            let of = |found: &BTreeMap<Vec<u8>, Entry>, key: &str| {
                let entry = found.get(key.as_bytes()).map(|entry| entry.text.clone());
                entry.unwrap_or_default()
            };
            assert!(seen.exit.is_err(), "{args} at {call}: {:?}", seen.exit);
            assert_eq!(of(&after, old), b"aaa", "{args} at {call}: {old}");
            let was = |key: &&Vec<u8>| match before.get(*key) {
                Some(entry) => entry.file == after[*key].file,
                None => false,
            };
            let fresh: Vec<String> = after.keys().filter(|key| !was(key)).map(name).collect();
            assert_eq!(fresh, new, "{args} at {call}");
            assert_eq!(of(&after, "b"), b"bbbbb", "{args} at {call}: the source");
        }
    };
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        worker.join().expect("every old text is there");
    });
}
