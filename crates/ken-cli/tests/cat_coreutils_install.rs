//! APP-COREUTILS-INSTALL: `examples/install/install.ken.md`, checked and run.
//!
//! `fixtures/coreutils_install/gnu.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `install` gave for them in that tree with `LC_ALL=C`. No test runs an
//! `install` program. The tests named `*_as_stated` pin the tool's own answers and say what
//! GNU does.
//!
//! `support/recorded_rows.rs` runs the rows and says what is compared.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Stdio};

#[path = "support/recorded_rows.rs"]
mod recorded_rows;

use recorded_rows::{check_group, check_rows, checked_tool, entries, held, run};
use recorded_rows::{Entry, Place, Row, STACK};

const TOOL: &str = "install";

const IN_ORDER: bool = true;

const FIXTURES: [&str; 1] = [include_str!("fixtures/coreutils_install/gnu.txt")];

/// AC-1. Promise class: normative compatibility vector. The commands that the frame measured,
/// each in the state that it met there.
#[test]
fn the_commands_of_the_frame_match_gnu() {
    check_group(
        "the_commands_of_the_frame_match_gnu",
        "commands of the frame",
    );
}

/// AC-1. Promise class: normative compatibility vector. `-m` for files and for new
/// directories, with other masks.
#[test]
fn modes_match_gnu() {
    check_group("modes_match_gnu", "modes");
}

/// AC-1. Promise class: normative compatibility vector. `-d`.
#[test]
fn directories_match_gnu() {
    check_group("directories_match_gnu", "directories");
}

/// AC-1. Promise class: normative compatibility vector. `-d` with `-m` for a directory that is
/// there, or whose parent hands on a bit.
#[test]
fn modes_of_directories_match_gnu() {
    check_group("modes_of_directories_match_gnu", "modes of directories");
}

/// AC-1. Promise class: normative compatibility vector. What DEST can be, `-t`, `-T` and `-D`.
#[test]
fn files_match_gnu() {
    check_group("files_match_gnu", "files");
}

/// AC-1. Promise class: normative compatibility vector. Links on the way and at the end, and
/// directories that may not be searched.
#[test]
fn links_and_closed_folders_match_gnu() {
    check_group(
        "links_and_closed_folders_match_gnu",
        "links and closed folders",
    );
}

/// AC-1. Promise class: normative compatibility vector. When source and copy are one file.
#[test]
fn names_of_one_file_match_gnu() {
    check_group("names_of_one_file_match_gnu", "one file");
}

/// AC-1. Promise class: normative compatibility vector. Letters, long names, and values.
#[test]
fn options_match_gnu() {
    check_group("options_match_gnu", "options");
}

/// AC-1. Promise class: normative compatibility vector. Which of two mistakes is told, and which
/// warnings come before it.
#[test]
fn the_order_of_refusals_matches_gnu() {
    check_group("the_order_of_refusals_matches_gnu", "order of refusals");
}

/// AC-1. Promise class: normative compatibility vector. `-b`, `-S` and the two variables.
#[test]
fn backups_match_gnu() {
    check_group("backups_match_gnu", "backups");
}

/// AC-1. Promise class: normative compatibility vector. `-C`.
#[test]
fn comparison_matches_gnu() {
    check_group("comparison_matches_gnu", "comparison");
}

/// AC-1. Promise class: normative compatibility vector. `-p`.
#[test]
fn times_match_gnu() {
    check_group("times_match_gnu", "times");
}

/// AC-1. Promise class: normative compatibility vector. How each message writes a name.
#[test]
fn quoting_matches_gnu() {
    check_group("quoting_matches_gnu", "quoting");
}

/// AC-1. Promise class: normative compatibility vector. What is said and what is left when a
/// system call fails.
#[test]
fn faults_match_gnu() {
    check_group("faults_match_gnu", "faults");
}

/// AC-1. Promise class: normative compatibility vector. Random commands with several options.
#[test]
fn mixed_options_match_gnu() {
    check_group("mixed_options_match_gnu", "mixed");
}

fn row(args: &str) -> Row {
    Row::new("", args)
}

/// Promise class: normative compatibility vector, for what the tool itself says. MEASURED:
/// commands whose destination GNU removes or renames before it finds that the source does not
/// open. CLAIMED: the tool has opened the source by then. If that fails, nothing changes, and
/// otherwise the copy is made. THE GAP: none known.
#[test]
fn the_source_is_opened_first_as_stated() {
    let closed = "cannot open 'zero' for reading: Permission denied";
    let copy_of_a = "made file la aaa 755 now now";
    let anew = "made file d/x xx 755 now now";
    let rows = [
        // GNU has removed `b`, or has renamed it and gives it its name back.
        row("zero b").fails(closed),
        row("-v zero b").prints("'zero' -> 'b'").fails(closed),
        row("-bv zero b").prints("'zero' -> 'b'").fails(closed),
        row("-Cv -m 0 zero n")
            .given("file n \"\" 0 60.000000000 60.000000000")
            .prints("'zero' -> 'n'")
            .fails(closed),
        // GNU has removed the link that leads to the source.
        row("la la").changes(copy_of_a),
        row("-v la la")
            .prints("removed 'la'")
            .prints("'la' -> 'la'")
            .changes(copy_of_a),
        row("-bv la la")
            .prints("'la' -> 'la' (backup: 'la~')")
            .changes(copy_of_a)
            .changes("made link la~ a now 60.000000000"),
        row("lla la")
            .given("link lla la 60.000000000")
            .changes(copy_of_a),
        // GNU has removed the source. `d/hx` is its other name.
        row("d/x ld/x").changes(anew),
        row("-v ld/x d")
            .prints("removed 'd/x'")
            .prints("'ld/x' -> 'd/x'")
            .changes(anew),
        row("-m 600 -T d/x ld/x").changes("made file d/x xx 600 now now"),
        row("-C ld/x -t ld").changes(anew),
        row("-bv d/x ld/x")
            .prints("'d/x' -> 'ld/x' (backup: 'ld/x~')")
            .changes(anew)
            .changes("made same d/x~ d/hx"),
        // GNU puts the backup in the place of the source, and the text `older` is lost.
        row("-b l a")
            .given("file a~ older 644 60.000000000 60.000000000")
            .given("link l a~ 60.000000000")
            .changes("made file a older 755 now now")
            .changes("made same a~ ha"),
    ];
    check_rows("the_source_is_opened_first_as_stated", &rows);
}

/// Promise class: transition sentinel for the divergences in the tool's text. Each row says what
/// GNU does. A row retires when the host gains what it lacks here.
#[test]
fn each_divergence_is_as_stated() {
    let refused = |option: &str| format!("unsupported option '{option}'");
    let pipe = "not copying special file 'p'";
    let denied = |what: &str| format!("{what}: Capability denied");
    let plain = "copy offload: avoided, reflink: no, sparse detection: no";
    let long = "n".repeat(255);
    let made = "made file n aaa 755 now now";
    let rows = [
        // GNU changes the owner or the group, or says that it may not.
        row("-o node a n").fails(&refused("-o")),
        row("--owner=node a n").fails(&refused("--owner")),
        row("-g node a b").fails(&refused("-g")),
        row("--group node a n").fails(&refused("--group")),
        row("-d -o node n").fails(&refused("-o")),
        // GNU runs `strip`.
        row("-s a n").fails(&refused("-s")),
        row("--strip a b").fails(&refused("--strip")),
        row("--compare --strip a n").fails(&refused("--strip")),
        // GNU waits for a writer.
        row("p n").fails(pipe),
        row("-v p b").fails(pipe),
        row("-b p b").fails(pipe),
        row("-C p n")
            .given("file n \"\" 755 60.000000000 60.000000000")
            .fails(pipe),
        row("-v a p e")
            .prints("'a' -> 'e/a'")
            .fails(pipe)
            .changes("made file e/a aaa 755 now now"),
        // GNU removes `b` and then cannot open the socket.
        row("s b")
            .given("socket s 644 60.000000000 60.000000000")
            .fails("not copying special file 's'"),
        // GNU follows these.
        row("../else/f n").fails(&denied("cannot stat '../else/f'")),
        row("a ../else/n").fails(&denied("cannot stat '../else/n'")),
        row("out n")
            .given("link out ../else/f 60.000000000")
            .fails(&denied("cannot stat 'out'")),
        row("d/../a n").fails(&denied("cannot stat 'd/../a'")),
        row("/dev/null n").fails(&denied("cannot stat '/dev/null'")),
        row("-t /dev a").fails(&denied("failed to access '/dev'")),
        row("a b ../else").fails(&denied("target '../else'")),
        row("-d ../else/n").fails(&denied("cannot create directory '..'")),
        row("-d /dev/n").fails(&denied("cannot create directory '/dev'")),
        row("-dv n/../m")
            .prints("install: creating directory 'n'")
            .fails(&denied("cannot create directory 'n/..'"))
            .changes("made dir n 755 now now"),
        row("-D a n/../m")
            .fails(&denied("cannot create directory 'n/..'"))
            .changes("made dir n 755 now now"),
        // GNU says that it cannot open `a`.
        Row::new("", "-D -t \"\" a").fails("failed to access '': No such file or directory"),
        // GNU has made each directory with its mode, and does not ask for a change.
        row("-d n/m")
            .given("fault chmod 1")
            .fails("cannot change permissions of 'n': Operation not permitted")
            .fails("cannot change permissions of 'n/m': Operation not permitted")
            .changes("made dir n 700 now now")
            .changes("made dir n/m 700 now now"),
        // GNU copies in another way and says so.
        row("--debug a n")
            .prints("'a' -> 'n'")
            .prints(plain)
            .changes(made),
        row("--debug a b")
            .prints("removed 'b'")
            .prints("'a' -> 'b'")
            .prints(plain)
            .changes("made file b aaa 755 now now"),
        // GNU cuts the name and makes a backup.
        row(&format!("-b a {long}"))
            .given(&format!("file {long} k 644 60.000000000 60.000000000"))
            .fails(&format!("cannot backup '{long}': File name too long")),
        // GNU does not end.
        row("--backup=numbered a shut/a")
            .given("dir shut 300 60.000000000 60.000000000")
            .given("file shut/a k 644 60.000000000 60.000000000")
            .given("file shut/a.~1~ older 644 60.000000000 60.000000000")
            .fails("cannot backup 'shut/a': File exists"),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// AC-3. Promise class: durable invariant. MEASURED: what is in the folder when the run is ended
/// at each system call that changes it: the removal of the old file, the first octet, the
/// times, and the mode. CLAIMED: the new file has the rights of its owner only until it is
/// whole, whatever the mask is, so it never has a right for others that MODE does not give.
/// With `-m 600` it has never another mode. THE GAP: the moment inside the call that makes the
/// file is not seen. The host gives that call the mode 600.
#[test]
fn a_new_file_is_private_until_it_is_whole() {
    let work = || {
        let mut program = Some(checked_tool());
        for mode in ["600", "644", "755", "4755"] {
            let args = format!("-p -m {mode} a b");
            for (call, exists, text, bits) in [
                ("remove", true, &b"bbbbb"[..], 0o755),
                ("write", false, b"", 0o600),
                ("utimensat", false, b"aaa", 0o600),
                ("chmod", false, b"aaa", 0o600),
                ("", false, b"aaa", u32::from_str_radix(mode, 8).unwrap()),
            ] {
                let mut row = row(&args);
                row.umask = 0;
                if !call.is_empty() {
                    row = row.given(&format!("fault {call} 0"));
                }
                let place = Place::new(&row.given);
                let before = entries(&place.inner);
                let kept = held(&place.inner, &before);
                let seen = run(&mut program, &row, &place);
                drop(kept);
                let after = entries(&place.inner);
                let (old, new): (&Entry, &Entry) = (&before[&b"b"[..]], &after[&b"b"[..]]);
                let at = format!("{args} at {call:?}");
                assert_eq!(seen.exit.is_ok(), call.is_empty(), "{at}: {:?}", seen.exit);
                assert_eq!(old.file == new.file, exists, "{at}: the old file");
                assert_eq!(new.text, text, "{at}");
                assert_eq!(new.mode, bits, "{at}: {:o}", new.mode);
                let dated = matches!(call, "chmod" | "");
                // The look at the folder has read the source, so its access time is new.
                let of_source = new.times[1] == before[&b"a"[..]].times[1];
                assert_eq!(of_source, dated, "{at}: {:?}", new.times);
            }
        }
        // A new directory is private too until it has its mode.
        let row = row("-d -m 711 n/m").given("fault chmod 0");
        let place = Place::new(&row.given);
        run(&mut program, &row, &place).exit.unwrap_err();
        let after = entries(&place.inner);
        assert_eq!(after[&b"n"[..]].mode, 0o700);
    };
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        worker.join().expect("every state is as claimed");
    });
}

/// Runs the tool with `ken run` in `dir`. Gives the exit code and standard error. A shell
/// applies `redirection`.
fn ken_run(dir: &Path, stdout: Stdio, redirection: &str, args: &[&str]) -> (Option<i32>, String) {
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
    let errors = String::from_utf8_lossy(&ran.stderr).into_owned();
    (ran.status.code(), errors)
}

/// Promise class: normative compatibility vector for a full device, and transition sentinel for
/// the other two. A line that cannot be written does not stop the copies.
#[test]
fn a_lost_line_is_as_stated() {
    let place = tempfile::tempdir_in("/tmp").unwrap();
    std::fs::write(place.path().join("a"), "aaa").unwrap();
    std::fs::create_dir(place.path().join("e")).unwrap();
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
        let seen = ken_run(place.path(), stdout, redirection, &["-v", "a", "e"]);
        let errors = match why {
            "" => String::new(),
            _ => format!("install: write error: {why}\n"),
        };
        assert_eq!(seen, (Some(code), errors), "{why}{redirection}");
        let copy = place.path().join("e/a");
        assert_eq!(std::fs::read(&copy).unwrap(), b"aaa", "{why}{redirection}");
        std::fs::remove_file(&copy).unwrap();
    }
}
