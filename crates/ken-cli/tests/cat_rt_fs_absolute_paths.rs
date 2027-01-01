//! RT-FS-ABSOLUTE-PATHS (spec 38 §1.12.1): a program whose header declares the
//! root `/` names files as every program on Linux does, and a program with any
//! other root, or none, reaches no more than before.
//!
//! Every row runs one Ken program as `ken run` and as a native artifact. It
//! performs the operations that its arguments name and prints one line for each,
//! so one run holds many rows.
//!
//! Under `/` a wrong answer could change a file of the machine. So every run that
//! changes something goes through [`run`]. It resolves the path of each such
//! operation from the start folder, as the system does, and requires that it lies in
//! the folder that the test made. A program at fault could still read a name by
//! another rule and take `.` for `/`. So the same program, in the same lane, first
//! reads a mark by each kind of name, and changes nothing unless it finds that mark.
//! And nothing runs for a user who could change `/`.
#![cfg(target_os = "linux")]

use std::fs::{self, File, Permissions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const OPERATIONS: &str = include_str!("fixtures/rt_fs_absolute_paths/operations.ken");

/// What a run may take. One took under 10 s locally; `timeout` ends a run that
/// waits for ever.
const RUN_DEADLINE: &str = "120";

/// The whole system, asking for links.
const WHOLE: &str = r#"FS FullAccess "/" FollowWithinScope, Process"#;

/// Each verb and how the program performs it on `first` and `second`.
const VERBS: &[(&str, &str)] = &[
    ("read", "text_by (read_bytes FullAccess cap first)"),
    ("readlink", "text_by (read_link FullAccess cap first)"),
    ("kind", "described (file_metadata FullAccess cap first)"),
    ("write", "done_by (write_file FullAccess cap first CreatePolicy.CreateOrTruncate second)"),
    ("keep", "done_by (write_file FullAccess cap first CreatePolicy.CreateOrKeep second)"),
    ("new", "done_by (write_file FullAccess cap first CreatePolicy.CreateNew second)"),
    ("append", "done_by (append_file FullAccess cap first second)"),
    ("mkdir", "done_by (create_directory FullAccess cap first)"),
    ("rmdir", "done_by (remove_directory FullAccess cap False first)"),
    ("rm", "done_by (remove_file FullAccess cap first)"),
    ("mv", "done_by (rename_file FullAccess cap first second)"),
    ("symlink", "done_by (create_symbolic_link FullAccess cap second first)"),
    ("link", "done_by (create_hard_link FullAccess cap first second)"),
    ("close", "done_by (change_mode FullAccess cap first (0 : Int))"),
    ("chmod", "done_by (change_mode FullAccess cap first (448 : Int))"),
    ("touch", "done_by (set_times FullAccess cap first FileTime.Unchanged (FileTime.At (Instant.MkInstant (7000000000 : Int))))"),
    ("chown", "done_by (change_owner FullAccess cap first (None Int) (None Int))"),
    ("list", "listed cap first"),
    ("open", "opened cap first ResourceOpenMode.ResourceRead read_part"),
    ("hold", "opened cap first ResourceOpenMode.ResourceMetadata held_kind"),
    ("over", "opened cap first ResourceOpenMode.ResourceWriteExisting (write_part second)"),
    ("run", "started cap first"),
    ("within", "within cap first second"),
];

/// The verbs that only look.
const LOOKS: &[&str] = &["read", "readlink", "kind", "list", "open", "hold", "within"];

/// Those that act on the entry in its directory, and never on what a link there
/// leads to.
const OF_THE_ENTRY: &[&str] = &["new", "mkdir", "rmdir", "rm", "mv", "symlink", "link"];

/// A program with some of the verbs, checked and built for both lanes.
struct Program {
    _directory: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

impl Program {
    fn new(header: &str, verbs: &[&str]) -> Self {
        // Inside the checkout, so the program resolves the catalog.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let mut act = String::new();
        // Every program can read, for the mark that comes before a change.
        let read = ["read"];
        let verbs: Vec<_> =
            read.iter().filter(|read| !verbs.contains(read)).chain(verbs).collect();
        for verb in &verbs {
            let (_, action) = VERBS.iter().find(|(name, _)| name == *verb).expect("a known verb");
            act += &format!(
                "match bytes_deceq_eq verb (t \"{verb}\") {{ True |-> {action}; False |->\n"
            );
        }
        act += "host_pure FullAccess Bytes (t \"no such verb\")\n";
        act += &"}".repeat(verbs.len());
        let source = directory.path().join("operations.ken");
        let text = format!("program capabilities {header}\n\n{}", OPERATIONS.replace("VERBS", &act));
        fs::write(&source, text).unwrap();
        let profile = directory.path().join("profile.json");
        fs::write(&profile, PROFILE).unwrap();
        let built = Command::new(KEN)
            .arg("native-build")
            .args([&source, &directory.path().join("native"), &profile])
            .output()
            .unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
        Self {
            _directory: directory,
            source,
            artifact,
        }
    }

    /// The program in one lane, not yet with its operations.
    fn command(&self, lane: Lane) -> Command {
        let mut command = Command::new("timeout");
        command.arg(RUN_DEADLINE).env_remove("RUST_MIN_STACK");
        match lane {
            Lane::Interpreted => command.arg(KEN).arg("run").arg(&self.source).arg("--"),
            Lane::Native => command.arg(&self.artifact),
        };
        command
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lane {
    Interpreted,
    Native,
}

const LANES: [Lane; 2] = [Lane::Interpreted, Lane::Native];

/// One operation: the verb, the path, and a second path or a text.
type Operation<'a> = (&'a str, &'a str, &'a str);

/// The words of the operations, once each is known to stay in `inside`.
fn words<'a>(inside: &Path, start: &Path, operations: &[Operation<'a>]) -> Vec<&'a str> {
    for (verb, first, second) in operations {
        if LOOKS.contains(verb) {
            continue;
        }
        assert!(!may_change_the_system(), "precondition: the caller may not change `/`");
        stays_inside(inside, start, verb, first);
        if matches!(*verb, "mv" | "link") {
            stays_inside(inside, start, verb, second);
        }
    }
    operations.iter().flat_map(|(verb, first, second)| [*verb, *first, *second]).collect()
}

/// What the program prints for `operations`, from `start` in `lane`. If one of them
/// changes something, the program first shows that its names lead where the system's
/// do.
fn run(
    program: &Program,
    lane: Lane,
    tree: &Tree,
    start: &Path,
    operations: &[Operation],
) -> String {
    let words = words(&tree.top, start, operations);
    if operations.iter().any(|(verb, ..)| !LOOKS.contains(verb)) {
        finds_its_mark(program, lane, tree, start);
    }
    let mut command = program.command(lane);
    command.current_dir(start).args(&words);
    output(with_mask(command))
}

/// Panics unless the program reads a mark of this run in `start` by its relative
/// name, and by one through `..` and its whole name the same mark or a refusal. It
/// only reads, and the mark is gone afterwards.
fn finds_its_mark(program: &Program, lane: Lane, tree: &Tree, start: &Path) {
    // The name of the folder is this run's own, so nothing else has the text.
    let text = tree.whole("mark of the test");
    let mark = start.join("ken-mark-of-the-test");
    assert!(mark.starts_with(&tree.top), "{}", mark.display());
    fs::write(&mark, &text).unwrap();
    let folder = start.file_name().unwrap().to_str().unwrap();
    let back = format!("../{folder}/ken-mark-of-the-test");
    let mut command = program.command(lane);
    command
        .current_dir(start)
        .args(["read", "ken-mark-of-the-test", "", "read", &back, ""])
        .args(["read", mark.to_str().unwrap(), ""]);
    let found = output(command);
    fs::remove_file(&mark).unwrap();
    let found: Vec<_> = found.lines().collect();
    let denied = "CapabilityDenied";
    assert!(
        matches!(found[..], [first, second, third]
            if first == text && [second, third].iter().all(|line| *line == text || *line == denied)),
        "{lane:?}: names lead elsewhere, so nothing is changed: {found:?}"
    );
}

/// Whether the caller owns `/`, may write there, or has every privilege.
fn may_change_the_system() -> bool {
    // SAFETY: neither call has a precondition; the path is a C string.
    let (user, writable) =
        unsafe { (libc::geteuid(), libc::access(c"/".as_ptr(), libc::W_OK) == 0) };
    user == 0 || writable || fs::metadata("/").unwrap().uid() == user
}

/// Panics unless `path`, as the system resolves it from `start`, lies in `inside`.
fn stays_inside(inside: &Path, start: &Path, verb: &str, path: &str) {
    let whole = start.join(path);
    let resolved = match whole.canonicalize() {
        Ok(resolved) if !OF_THE_ENTRY.contains(&verb) => resolved,
        // The entry itself, which may not exist: its directory decides.
        _ => {
            assert!(
                OF_THE_ENTRY.contains(&verb) || fs::symlink_metadata(&whole).is_err(),
                "{verb} {path}: a link that leads nowhere"
            );
            let last = path.trim_end_matches('/').rsplit('/').next().unwrap();
            let folder = match last {
                "" | "." | ".." => whole.canonicalize(),
                _ => whole.parent().unwrap().canonicalize(),
            };
            folder.unwrap_or_else(|error| panic!("{verb} {path}: {error}"))
        }
    };
    assert!(resolved.starts_with(inside), "{verb} {path} is at {}", resolved.display());
}

/// What `command` prints on standard output, if it ends with 0.
fn output(mut command: Command) -> String {
    let ended = command.stdin(Stdio::null()).output().unwrap();
    assert!(
        ended.status.success(),
        "{}: {}{}",
        ended.status,
        String::from_utf8_lossy(&ended.stdout),
        String::from_utf8_lossy(&ended.stderr)
    );
    String::from_utf8(ended.stdout).unwrap()
}

/// Runs the operations of `rows` in both lanes from `start` and compares each
/// line with the row's answer.
fn both_lanes(program: &Program, tree: &Tree, start: &Path, rows: &[(Operation, &str)]) {
    let operations: Vec<_> = rows.iter().map(|(operation, _)| *operation).collect();
    for lane in LANES {
        compare(&format!("{lane:?}"), &run(program, lane, tree, start, &operations), rows);
    }
}

fn compare(lane: &str, printed: &str, rows: &[(Operation, &str)]) {
    let lines: Vec<_> = printed.lines().collect();
    let wrong: Vec<_> = rows
        .iter()
        .zip(&lines)
        .filter(|((_, answer), line)| answer != *line)
        .map(|((operation, answer), line)| format!("{operation:?}: {line}, not {answer}"))
        .collect();
    assert!(wrong.is_empty(), "{lane}: {wrong:#?}");
    assert_eq!(lines.len(), rows.len(), "{lane}: {printed}");
}

/// A folder of the test's own, by the name that has no link in it.
struct Tree {
    top: PathBuf,
    _directory: tempfile::TempDir,
}

impl Tree {
    /// With a file for each name, whose text is that name, and the directories on
    /// the way.
    fn new(files: &[&str]) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let tree = Self {
            top: directory.path().canonicalize().unwrap(),
            _directory: directory,
        };
        for file in files {
            fs::create_dir_all(tree.at(file).parent().unwrap()).unwrap();
            fs::write(tree.at(file), file).unwrap();
        }
        tree
    }

    fn at(&self, name: &str) -> PathBuf {
        self.top.join(name)
    }

    /// The whole name of an entry.
    fn whole(&self, name: &str) -> String {
        self.at(name).to_str().unwrap().to_owned()
    }

    /// Every entry below `name`: its kind, permission bits and links, and the text
    /// of a file or a link.
    fn entries(&self, name: &str) -> Vec<String> {
        fn visit(base: &Path, at: &Path, found: &mut Vec<String>) {
            for entry in fs::read_dir(at).unwrap() {
                let path = entry.unwrap().path();
                let data = fs::symlink_metadata(&path).unwrap();
                let name = path.strip_prefix(base).unwrap().display().to_string();
                let bits = data.permissions().mode() & 0o777;
                let shown = if data.is_symlink() {
                    format!("{name} -> {}", fs::read_link(&path).unwrap().display())
                } else if data.is_dir() {
                    visit(base, &path, found);
                    format!("{name}/")
                } else {
                    let text = fs::read_to_string(&path).unwrap();
                    format!("{name} {bits:o} x{} {text}", data.nlink())
                };
                found.push(shown);
            }
        }
        let mut found = Vec::new();
        visit(&self.at(name), &self.at(name), &mut found);
        found.sort();
        found
    }
}

/// Makes a directory of the test searchable again, whatever happens.
struct Opened(Vec<PathBuf>);

impl Drop for Opened {
    fn drop(&mut self) {
        for directory in &self.0 {
            let _ = fs::set_permissions(directory, Permissions::from_mode(0o700));
        }
    }
}

/// Promise class: durable invariant (spec 38 §1.12.1).
///
/// MEASURED: in both lanes, what a program prints for each path under a header
/// with `/`, `//` or `/.`, beside what GNU `cat` was recorded to answer.
/// CLAIMED: such a program reads the file that every other program reads by that
/// name. THE GAP: reading stands for the operations here; `path_walk_v1` in
/// `ken-host` compares the walk with the kernel on random trees.
///
/// The record is of 2026-12-31, by `cat (GNU coreutils) 9.7`, with
/// `LC_ALL=C cat -- PATH` in `start` of the same tree. An error stands for the
/// reason that `cat` gave: `NotFound` for "No such file or directory",
/// `IsDirectory` for "Is a directory", `NotDirectory` for "Not a directory", and
/// `ELOOP` for "Too many levels of symbolic links". For a file of the machine,
/// `cat` printed the file, so the record is the file's text.
#[test]
fn a_name_reads_what_cat_reads() {
    let tree = Tree::new(&["start/here", "beside", "far/end", "far/deep/inner"]);
    let start = tree.at("start");
    let end = tree.whole("far/deep/../end");
    for (link, text) in [
        ("start/absolute", "/etc/hostname"),
        // A relative text to an absolute one with `..` in it.
        ("start/chain", "../far/deep/second"),
        ("far/deep/second", end.as_str()),
        ("start/system", "/"),
        ("start/broken", "../far/deep/gone"),
        ("start/dot", "../far/."),
        ("start/loop", "loop"),
    ] {
        symlink(text, tree.at(link)).unwrap();
    }
    let here = tree.whole("start/here");
    let hostname = fs::read_to_string("/etc/hostname").unwrap();
    let passwd = fs::read_to_string("/etc/passwd").unwrap();
    let recorded = [
        // The six of the frame.
        ("etc/hostname".to_owned(), "NotFound"),
        ("/etc/hostname".to_owned(), hostname.as_str()),
        ("here".to_owned(), "start/here"),
        (here[1..].to_owned(), "NotFound"),
        (here.clone(), "start/here"),
        (tree.whole("start/absolute"), hostname.as_str()),
        ("absolute".to_owned(), hostname.as_str()),
        ("../beside".to_owned(), "beside"),
        ("./../start//here".to_owned(), "start/here"),
        ("chain".to_owned(), "far/end"),
        (format!("system{here}"), "start/here"),
        ("broken".to_owned(), "NotFound"),
        ("dot".to_owned(), "IsDirectory"),
        ("loop".to_owned(), "ELOOP"),
        ("loop/here".to_owned(), "ELOOP"),
        ("here/".to_owned(), "NotDirectory"),
        ("here/..".to_owned(), "NotDirectory"),
        ("gone/..".to_owned(), "NotFound"),
        ("..".to_owned(), "IsDirectory"),
        (".".to_owned(), "IsDirectory"),
        ("/".to_owned(), "IsDirectory"),
        ("/..".to_owned(), "IsDirectory"),
        ("//etc/hostname".to_owned(), hostname.as_str()),
        (format!("/../..{here}"), "start/here"),
        ("/etc/passwd".to_owned(), passwd.as_str()),
    ];
    let expected: String = recorded.iter().map(|(_, answer)| format!("{answer}\n")).collect();
    let operations: Vec<Operation> =
        recorded.iter().map(|(path, _)| ("read", path.as_str(), "")).collect();
    let words = words(&tree.top, &start, &operations);
    for root in ["/", "//", "/."] {
        let program =
            Program::new(&format!("FS FullAccess \"{root}\" FollowWithinScope, Process"), &["read"]);
        for lane in LANES {
            let mut command = program.command(lane);
            command.current_dir(&start).args(&words);
            assert_eq!(output(command), expected, "{lane:?} under {root}");
        }
    }
}

/// Promise class: durable invariant (spec 38 §1.12.1, 33 §3.2.1).
///
/// MEASURED: in both lanes, the answer for each way out of a declared smaller
/// root and out of an omitted one, while the entry outside is a FIFO without a
/// writer; and the answers for the same paths under `/`, with a file there.
/// CLAIMED: a program whose header does not say `/` opens nothing outside its
/// root. THE GAP: an open for reading would wait and be seen; one with `O_PATH`
/// would not. The unit rows of the walk see every step.
#[test]
fn under_a_smaller_root_no_name_leads_out() {
    let grown = |outside_is_a_fifo: bool| {
        let tree = Tree::new(&["root/f", "root/d/g"]);
        let outside = tree.at("outside");
        if outside_is_a_fifo {
            assert!(Command::new("mkfifo").arg(&outside).status().unwrap().success());
        } else {
            fs::write(&outside, "outside").unwrap();
        }
        let whole = tree.whole("outside");
        let root = tree.whole("root");
        for (link, text) in [
            ("root/absolute", whole.as_str()),
            ("root/up", "../outside"),
            ("root/d/two", "../../outside"),
            ("root/round", "d/../absolute"),
            ("root/through", "home/../outside"),
            ("root/home", root.as_str()),
            ("root/inside", "d/../f"),
        ] {
            symlink(text, tree.at(link)).unwrap();
        }
        tree
    };
    let operands = |tree: &Tree| {
        [
            tree.whole("outside"),
            tree.whole("root/f"),
            "absolute".to_owned(),
            "../outside".to_owned(),
            "d/../../outside".to_owned(),
            "d/../f".to_owned(),
            "up".to_owned(),
            "d/two".to_owned(),
            "round".to_owned(),
            "through".to_owned(),
            "home/f".to_owned(),
        ]
    };
    let closed = grown(true);
    let paths = operands(&closed);
    let mut rows: Vec<(Operation, &str)> =
        paths.iter().map(|path| (("read", path.as_str(), ""), "CapabilityDenied")).collect();
    // What the root does hold.
    rows.extend([(("read", "f", ""), "root/f"), (("read", "inside", ""), "root/f")]);
    let start = closed.at("root");
    for header in [
        format!("FS FullAccess \"{}\" FollowWithinScope, Process", start.display()),
        "FS FullAccess FollowWithinScope, Process".to_owned(),
    ] {
        both_lanes(&Program::new(&header, &["read"]), &closed, &start, &rows);
    }

    let open = grown(false);
    let paths = operands(&open);
    let rows: Vec<(Operation, &str)> = paths
        .iter()
        .map(|path| {
            let answer = if path.ends_with('f') { "root/f" } else { "outside" };
            (("read", path.as_str(), ""), answer)
        })
        .collect();
    both_lanes(&Program::new(WHOLE, &["read"]), &open, &open.at("root"), &rows);
}

/// Promise class: durable invariant (spec 38 §1.12.1).
///
/// MEASURED: in both lanes, the answers of every operation on names, and every
/// entry of the test's folder afterwards, for the same work spelled with whole
/// names, with names from the start folder, and with `..`. For whole names the
/// start folder holds a decoy of everything, by the same name without its first
/// slash. CLAIMED: each operation acts on the entry that the system finds by that
/// name, and on no other. THE GAP: one sequence for each spelling; the rights,
/// the policies and the refusals have their own files.
#[test]
fn every_operation_acts_where_its_path_leads() {
    let program = Program::new(
        WHOLE,
        &[
            "mkdir", "new", "append", "read", "write", "keep", "mv", "symlink", "readlink", "link",
            "touch", "chown", "chmod", "rm", "rmdir", "kind",
        ],
    );
    const BEFORE: &[&str] = &["old", "gone", "empty/gone", "tool"];
    for lane in LANES {
        for spelled in ["whole", "from the start", "with .."] {
            let tree = Tree::new(&["start/here"]);
            let start = tree.at("start");
            let (folder, path) = match spelled {
                "whole" => ("work", tree.whole("work")),
                "from the start" => ("start/work", "work".to_owned()),
                _ => ("work", "../start/../work".to_owned()),
            };
            let mut folders = vec![folder.to_owned()];
            if spelled == "whole" {
                folders.push(format!("start{}", tree.whole("work")));
            }
            for folder in &folders {
                for name in BEFORE {
                    let file = tree.at(folder).join(name);
                    fs::create_dir_all(file.parent().unwrap()).unwrap();
                    fs::write(&file, name).unwrap();
                    fs::set_permissions(&file, Permissions::from_mode(0o600)).unwrap();
                }
                fs::remove_file(tree.at(folder).join("empty/gone")).unwrap();
            }
            let decoy = folders.get(1).map(|decoy| (decoy, tree.entries(decoy)));

            let at = |name: &str| format!("{path}/{name}");
            let [made, file, old, fresh, moved, soft, twin, tool, gone, empty] = [
                "made", "made/file", "old", "fresh", "moved", "soft", "twin", "tool", "gone",
                "empty",
            ]
            .map(at);
            let rows: Vec<(Operation, &str)> = vec![
                // The operands are resolved before the run, so the folder of the next
                // ones is there, and the program makes it again.
                (("rmdir", &made, ""), "done"),
                (("mkdir", &made, ""), "done"),
                (("new", &file, "one "), "done"),
                (("append", &file, "two"), "done"),
                (("read", &file, ""), "one two"),
                (("write", &old, "new text"), "done"),
                (("keep", &old, "not this"), "done"),
                (("keep", &fresh, "kept"), "done"),
                (("mv", &file, &moved), "done"),
                (("symlink", &soft, "nowhere"), "done"),
                (("readlink", &soft, ""), "nowhere"),
                (("link", &moved, &twin), "done"),
                (("touch", &moved, ""), "done"),
                (("chown", &moved, ""), "done"),
                (("chmod", &tool, ""), "done"),
                (("rm", &gone, ""), "done"),
                (("rmdir", &empty, ""), "done"),
                (("kind", &moved, ""), "KFile"),
            ];
            let operations: Vec<_> = rows.iter().map(|(operation, _)| *operation).collect();
            fs::create_dir(tree.at(folder).join("made")).unwrap();
            compare(
                &format!("{lane:?} {spelled}"),
                &run(&program, lane, &tree, &start, &operations),
                &rows,
            );
            assert_eq!(
                tree.entries(folder),
                [
                    "fresh 644 x1 kept",
                    "made/",
                    "moved 644 x2 one two",
                    "old 600 x1 new text",
                    "soft -> nowhere",
                    "tool 700 x1 tool",
                    "twin 644 x2 one two",
                ],
                "{lane:?} {spelled}"
            );
            assert_eq!(fs::metadata(tree.at(folder).join("moved")).unwrap().mtime(), 7);
            if let Some((decoy, before)) = decoy {
                assert_eq!(tree.entries(decoy), before, "{lane:?}: the decoy");
            }
        }
    }
}

/// Runs `command` with the umask 022, so that the bits of a new file do not depend on
/// the caller.
fn with_mask(command: Command) -> Command {
    let mut masked = Command::new("sh");
    masked.args(["-c", "umask 022; exec \"$0\" \"$@\""]).arg(command.get_program());
    masked.args(command.get_args());
    masked.current_dir(command.get_current_dir().unwrap()).env_remove("RUST_MIN_STACK");
    masked
}

/// Promise class: durable invariant (spec 38 §1.12.1).
///
/// MEASURED: in both lanes, listing, opening to read, to describe and to write,
/// with a whole name, one from the start folder and one with `..`, beside a decoy
/// of the whole name. CLAIMED: the operations that open something read a name as
/// the others do. THE GAP: one entry of each kind.
#[test]
fn what_is_opened_is_where_its_path_leads() {
    let program = Program::new(WHOLE, &["list", "open", "hold", "over"]);
    let tree = Tree::new(&["start/one/entry", "far/other", "beside"]);
    let start = tree.at("start");
    let decoys = format!("start{}", tree.top.display());
    fs::create_dir_all(tree.at(&decoys).join("far/other/decoy")).unwrap();
    fs::write(tree.at(&decoys).join("beside"), "decoy").unwrap();
    symlink("one", tree.at("start/link")).unwrap();
    let [far, beside, top, other] =
        ["far", "beside", "start/..", "far/other"].map(|name| tree.whole(name));
    let rows: Vec<(Operation, &str)> = vec![
        (("list", &far, ""), "other"),
        (("list", "one", ""), "entry"),
        (("list", "link", ""), "entry"),
        (("list", "../far", ""), "other"),
        (("open", &beside, ""), "beside"),
        (("open", "one/entry", ""), "start/one/entry"),
        (("open", "../beside", ""), "beside"),
        (("open", "..", ""), "IsDirectory"),
        (("hold", &beside, ""), "KFile"),
        (("hold", "one", ""), "KDirectory"),
        (("hold", "../far/other", ""), "KFile"),
        (("hold", "/", ""), "KDirectory"),
        (("hold", &top, ""), "KDirectory"),
        (("over", &beside, "BE"), "done"),
        (("over", "one/entry", "ST"), "done"),
        (("over", "../far/other", "FA"), "done"),
        (("over", "one/..", "no"), "IsDirectory"),
        (("open", "../beside", ""), "BEside"),
        (("open", "one/entry", ""), "STart/one/entry"),
        (("open", &other, ""), "FAr/other"),
    ];
    let operations: Vec<_> = rows.iter().map(|(operation, _)| *operation).collect();
    for lane in LANES {
        for (file, text) in
            [("beside", "beside"), ("start/one/entry", "start/one/entry"), ("far/other", "far/other")]
        {
            fs::write(tree.at(file), text).unwrap();
        }
        compare(
            &format!("{lane:?}"),
            &run(&program, lane, &tree, &start, &operations),
            &rows,
        );
        assert_eq!(fs::read_to_string(tree.at(&decoys).join("beside")).unwrap(), "decoy");
    }
}

/// Promise class: durable invariant (spec 38 §1.12.1, §1.11).
///
/// MEASURED: in both lanes, a program started under `/` by its whole name and by a
/// relative one. CLAIMED: the declared root changes nothing in how a program is
/// started, because the system resolves that name itself. THE GAP: the start folder
/// was not renamed in between.
#[test]
fn starting_a_program_is_as_before() {
    let tree = Tree::new(&["start/tool"]);
    fs::write(tree.at("start/tool"), "#!/bin/sh\necho started\n").unwrap();
    fs::set_permissions(tree.at("start/tool"), Permissions::from_mode(0o700)).unwrap();
    let tool = tree.whole("start/tool");
    let start = tree.at("start");
    let operations = [("run", tool.as_str(), ""), ("run", "./tool", "")];
    for header in [WHOLE, "FS FullAccess FollowWithinScope, Process"] {
        let program = Program::new(header, &["run"]);
        for lane in LANES {
            let printed = run(&program, lane, &tree, &start, &operations);
            assert_eq!(printed, "started\nended\n".repeat(2), "{lane:?} {header}");
        }
    }
}

/// Promise class: durable invariant (spec 38 §1.12.1).
///
/// MEASURED: in both lanes, each operation that makes, removes, moves or links an
/// entry, and each write, on paths that name no entry; and that the test's folder
/// is as before. CLAIMED: the first are `InvalidInput` and the writes are
/// `IsDirectory`. THE GAP: `/` is not tried, because a fault would act on the
/// machine; its unit row is in `path_walk_v1`.
#[test]
fn a_path_that_names_no_entry_is_no_place_for_one() {
    const CHANGES: [&str; 6] = ["mkdir", "rm", "rmdir", "mv", "symlink", "link"];
    const WRITES: [&str; 4] = ["write", "keep", "new", "append"];
    let tree = Tree::new(&["start/d/f", "start/f"]);
    let start = tree.at("start");
    let whole = format!("{}/..", tree.whole("start/d"));
    let paths = ["", ".", "./", "..", "../", "d/..", "d/../", "d/../.", whole.as_str()];
    let mut rows: Vec<(Operation, &str)> = Vec::new();
    for path in paths {
        rows.extend(CHANGES.map(|verb| ((verb, path, "new"), "InvalidInput")));
        rows.extend(WRITES.map(|verb| ((verb, path, "text"), "IsDirectory")));
    }
    // The place that a rename or a second name goes to.
    rows.extend(["mv", "link"].map(|verb| ((verb, "f", "d/.."), "InvalidInput")));
    let before = tree.entries("");
    let operations: Vec<_> = rows.iter().map(|(operation, _)| *operation).collect();
    let program = Program::new(WHOLE, &[&CHANGES[..], &WRITES[..]].concat());
    for lane in LANES {
        let printed = run(&program, lane, &tree, &start, &operations);
        compare(&format!("{lane:?}"), &printed, &rows);
        assert_eq!(tree.entries(""), before, "{lane:?}");
    }
}

/// Promise class: durable invariant (spec 38 §1.12.1).
///
/// MEASURED: in both lanes, what relative names read after the start folder was
/// renamed into another folder while the program ran, with a new folder at its old
/// name. CLAIMED: a relative name starts in the folder that was open at the start,
/// and `..` is the parent it has now. THE GAP: one rename, between two operations.
#[test]
fn a_renamed_start_folder_is_still_the_start() {
    let program = Program::new(WHOLE, &["read"]);
    for lane in LANES {
        let tree = Tree::new(&["old/start/mark", "old/parent", "new/parent"]);
        let start = tree.at("old/start");
        let held_up = tree.whole("wait");
        assert!(Command::new("mkfifo").arg(&held_up).status().unwrap().success());
        let mut command = program.command(lane);
        command
            .current_dir(&start)
            .args(["read", "../parent", "", "read", &held_up, ""])
            .args(["read", "mark", "", "read", "../parent", ""])
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let mut printed = BufReader::new(child.stdout.take().unwrap());
        let mut first = String::new();
        printed.read_line(&mut first).unwrap();
        assert_eq!(first, "old/parent\n", "{lane:?}: before");
        // The program now opens the FIFO, and waits there for a writer.
        fs::rename(&start, tree.at("new/moved")).unwrap();
        fs::create_dir(&start).unwrap();
        fs::write(start.join("mark"), "another").unwrap();
        drop(File::options().write(true).open(&held_up).unwrap());
        let mut rest = String::new();
        printed.read_to_string(&mut rest).unwrap();
        assert!(child.wait().unwrap().success(), "{lane:?}");
        // The FIFO gave no octet, so its line is empty.
        assert_eq!(rest, "\nold/start/mark\nnew/parent\n", "{lane:?}: after");
    }
}

/// Promise class: durable invariant (spec 38 §1.12.1; the smaller root, §1.12).
///
/// MEASURED: in both lanes, the operations on the start folder before and after
/// the program takes the search permission from it, a `..` through a closed folder,
/// and the same on the root of a program without a written one. CLAIMED: under `/`
/// every name but an absolute one needs to search the start folder, `.` too; a
/// smaller root is held and can be described and opened again. THE GAP: only modes
/// refuse here, not access lists.
#[test]
fn a_start_folder_that_may_not_be_searched_refuses_relative_names() {
    let verbs = ["read", "kind", "list", "close", "chmod"];
    let tree = Tree::new(&["start/mark", "far/mark", "start-2/mark"]);
    let _opened = Opened(vec![tree.at("start"), tree.at("start-2"), tree.at("shut")]);
    fs::create_dir(tree.at("shut")).unwrap();
    fs::set_permissions(tree.at("shut"), Permissions::from_mode(0)).unwrap();
    assert!(
        fs::read_dir(tree.at("shut")).is_err(),
        "precondition: the caller may not go where modes forbid it"
    );
    let far = tree.whole("far/mark");
    let mut rows: Vec<(Operation, &str)> = vec![
        (("read", "../shut/..", ""), "PermissionDenied"),
        (("kind", ".", ""), "KDirectory"),
        (("list", ".", ""), "mark"),
    ];
    let folder = ["", ".", "./", "./."];
    rows.extend(folder.map(|path| (("read", path, ""), "IsDirectory")));
    rows.push((("close", ".", ""), "done"));
    rows.extend(folder.map(|path| (("read", path, ""), "PermissionDenied")));
    rows.extend([
        (("kind", ".", ""), "PermissionDenied"),
        (("list", ".", ""), "PermissionDenied"),
        (("chmod", ".", ""), "PermissionDenied"),
        (("read", "mark", ""), "PermissionDenied"),
        (("read", "../far/mark", ""), "PermissionDenied"),
        (("read", "/", ""), "IsDirectory"),
        (("read", &far, ""), "far/mark"),
    ]);
    let smaller: &[(Operation, &str)] = &[
        (("close", ".", ""), "done"),
        (("kind", ".", ""), "KDirectory"),
        (("read", "mark", ""), "PermissionDenied"),
        (("chmod", ".", ""), "done"),
        (("read", "mark", ""), "start-2/mark"),
    ];
    for (header, start, rows) in [
        (WHOLE, "start", rows.as_slice()),
        ("FS FullAccess FollowWithinScope, Process", "start-2", smaller),
    ] {
        let program = Program::new(header, &verbs);
        for lane in LANES {
            let start = tree.at(start);
            fs::set_permissions(&start, Permissions::from_mode(0o700)).unwrap();
            let operations: Vec<_> = rows.iter().map(|(operation, _)| *operation).collect();
            let printed = run(&program, lane, &tree, &start, &operations);
            compare(&format!("{lane:?} {header}"), &printed, rows);
        }
    }
}

/// Promise class: durable invariant (spec 38 §1.12.1, 62 §1).
///
/// MEASURED: in both lanes, a whole name without a link and one through a link,
/// under `/` with and without `FollowWithinScope`. CLAIMED: the policy in the
/// header holds for whole names too. THE GAP: a link in the middle and one in the
/// last place, for a read.
#[test]
fn the_whole_system_without_links_follows_none() {
    let tree = Tree::new(&["start/here", "far/mark"]);
    symlink(tree.at("far"), tree.at("folder")).unwrap();
    symlink(tree.at("far/mark"), tree.at("file")).unwrap();
    let start = tree.at("start");
    let [mark, through, file] =
        [tree.whole("far/mark"), tree.whole("folder/mark"), tree.whole("file")];
    for (policy, answer) in [("", "CapabilityDenied"), (" FollowWithinScope", "far/mark")] {
        let program = Program::new(&format!("FS FullAccess \"/\"{policy}, Process"), &["read"]);
        let rows: Vec<(Operation, &str)> = vec![
            (("read", &mark, ""), "far/mark"),
            (("read", "../far/mark", ""), "far/mark"),
            (("read", &through, ""), answer),
            (("read", &file, ""), answer),
        ];
        both_lanes(&program, &tree, &start, &rows);
    }
}

/// Promise class: normative compatibility vector for the Linux host (spec 38
/// §1.12.1, §1.18).
///
/// MEASURED: in both lanes, reads by the name `/dev/stdin` and a write by the name
/// `/dev/stdout`, with a file behind each whose name is gone, and what is in the
/// files afterwards. CLAIMED: the host follows a link on proc itself. The text of
/// such a link is no name: it ends in ` (deleted)` and reads as `NotFound`. THE
/// GAP: a file that never had a name is not tried.
#[test]
fn a_link_on_proc_leads_to_a_file_without_a_name() {
    let program = Program::new(WHOLE, &["read", "readlink", "open", "hold", "over"]);
    let tree = Tree::new(&["start/here"]);
    let nameless = |name: &str, text: &str| {
        let path = tree.at(name);
        let mut file =
            File::options().read(true).write(true).create_new(true).open(&path).unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        fs::remove_file(&path).unwrap();
        file
    };
    let texts = ["input", "output"].map(|name| tree.whole(name) + " (deleted)");
    for lane in LANES {
        // What `/dev/stdout` leads to is the test's own, by a name outside its folder.
        finds_its_mark(&program, lane, &tree, &tree.at("start"));
        // The answers follow what `over` put there, from the stream's own place.
        let input = nameless("input", "from the file");
        let mut out = nameless("output", "");
        let mut command = program.command(lane);
        command
            .current_dir(tree.at("start"))
            .args(["over", "/dev/stdout", &"0123456789".repeat(30)])
            .args(["readlink", "/proc/self/fd/0", "", "readlink", "/proc/self/fd/1", ""])
            .args(["read", &texts[0], "", "read", &texts[1], ""])
            .args(["read", "/dev/stdin", "", "open", "/dev/stdin", "", "hold", "/dev/stdin", ""])
            .stdin(input)
            .stdout(out.try_clone().unwrap());
        assert!(command.status().unwrap().success(), "{lane:?}");
        let mut found = String::new();
        out.seek(SeekFrom::Start(0)).unwrap();
        out.read_to_string(&mut found).unwrap();
        let answers = format!(
            "done\n{}\n{}\nNotFound\nNotFound\nfrom the file\nfrom the file\nKFile\n",
            texts[0], texts[1]
        );
        let rest = &"0123456789".repeat(30)[answers.len()..];
        assert_eq!(found, answers + rest, "{lane:?}");
    }
}

/// Promise class: normative compatibility vector for the Linux host (spec 38
/// §1.12.1, §1.18).
///
/// MEASURED: in both lanes, the answers for the names `/dev/stdin` and
/// `/dev/stdout` with a pipe behind each, and what is in the pipes afterwards.
/// CLAIMED: the pipe is reached, described and opened, and refuses an offset as a
/// named one does, without moving an octet. THE GAP: what reads it is in
/// `cat_rt_fs_transfers_in_order`.
#[test]
fn a_link_on_proc_leads_to_a_pipe() {
    let program =
        Program::new(WHOLE, &["hold", "open", "over", "append", "write", "keep"]);
    let tree = Tree::new(&["start/here"]);
    for lane in LANES {
        finds_its_mark(&program, lane, &tree, &tree.at("start"));
        let (mut kept, mut writer) = std::io::pipe().unwrap();
        writer.write_all(b"q").unwrap();
        let mut command = program.command(lane);
        command
            .current_dir(tree.at("start"))
            .args(["hold", "/dev/stdin", "", "open", "/dev/stdin", ""])
            .args(["over", "/dev/stdout", "x", "append", "/dev/stdout", "x"])
            .args(["write", "/dev/stdout", "x", "keep", "/dev/stdout", "x"])
            .stdin(kept.try_clone().unwrap())
            .stdout(Stdio::piped());
        let ended = command.output().unwrap();
        assert!(ended.status.success(), "{lane:?}");
        assert_eq!(
            String::from_utf8(ended.stdout).unwrap(),
            "KFifo\nESPIPE\nESPIPE\nESPIPE\nInvalidInput\ndone\n",
            "{lane:?}"
        );
        drop(writer);
        let mut queued = String::new();
        kept.read_to_string(&mut queued).unwrap();
        assert_eq!(queued, "q", "{lane:?}: the octet that was waiting");
    }
}

/// Promise class: durable invariant (spec 38 §1.12.1, §1.14.3).
///
/// MEASURED: in both lanes, what a program under `/` reads itself, and what it reads
/// by the capability of a bracket at `/`, at its start folder, and at a folder and a
/// file that links on proc lead to. CLAIMED: the bracket finds its folder by the names
/// of the whole system, and its body never has them, also not at `/`. THE GAP: the
/// body only reads; `cat_rt_fs_enter_directory` has the other operations.
#[test]
fn a_bracket_at_the_whole_system_keeps_its_body_below_its_root() {
    let tree = Tree::new(&["start/here", "beside"]);
    let whole = tree.whole("beside");
    let (start, below) = (tree.whole("start"), &whole[1..]);
    let rows: Vec<(Operation, &str)> = vec![
        (("read", &whole, ""), "beside"),
        (("read", "here", ""), "start/here"),
        (("within", "/", below), "in it: beside"),
        (("within", "/", &whole), "in it: CapabilityDenied"),
        (("within", "/", ".."), "in it: CapabilityDenied"),
        (("within", "/", "proc/self/cwd/here"), "in it: CapabilityDenied"),
        (("within", ".", "here"), "in it: start/here"),
        (("within", &start, "here"), "in it: start/here"),
        (("within", "..", "beside"), "in it: beside"),
        (("within", ".", "../beside"), "in it: CapabilityDenied"),
        (("within", ".", &whole), "in it: CapabilityDenied"),
        (("within", "/proc/self/cwd", "here"), "in it: start/here"),
        (("within", "/proc/self/cwd", "../beside"), "in it: CapabilityDenied"),
        (("within", "/proc/self/exe", "here"), "NotDirectory"),
        (("within", "here", "here"), "NotDirectory"),
    ];
    both_lanes(&Program::new(WHOLE, &["within"]), &tree, &tree.at("start"), &rows);
}

/// Promise class: durable invariant (spec 38 §1.12.1).
///
/// MEASURED: in both lanes, a program under `/` that starts in a folder which the
/// host cannot hold, because neither it nor its parent may be searched. CLAIMED:
/// the program starts, an absolute name works, and a relative one gives the error.
/// THE GAP: one reason why a folder cannot be held.
#[test]
fn without_a_start_folder_absolute_names_still_work() {
    let program = Program::new(WHOLE, &["read", "kind"]);
    let tree = Tree::new(&["shut/start/mark", "far/mark"]);
    let far = tree.whole("far/mark");
    let folders = [tree.at("shut"), tree.at("shut/start")];
    for lane in LANES {
        let _opened = Opened(folders.to_vec());
        for folder in &folders {
            fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();
        }
        let inner = program.command(lane);
        let mut command = Command::new("sh");
        command
            // The folders of the test itself, closed once the shell is in them.
            .args(["-c", "cd \"$0\" && chmod 000 .. . && exec \"$@\""])
            .arg(&folders[1])
            .arg(inner.get_program())
            .args(inner.get_args())
            .args(["read", &far, "", "read", "mark", "", "kind", ".", "", "kind", "/", ""]);
        assert_eq!(
            output(command),
            "far/mark\nPermissionDenied\nPermissionDenied\nKDirectory\n",
            "{lane:?}"
        );
    }
}
