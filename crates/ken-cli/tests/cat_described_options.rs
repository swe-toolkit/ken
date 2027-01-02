//! CAT-COMMAND-LINE-DESCRIBED-OPTIONS: options that a tool describes as data
//! (`Capability.Process.Options`), read and shown in its help, through `ken run`.
//!
//! The reading is that of GNU's `getopt_long`: values, letters that share an argument, shortened
//! names, `--`, and its messages. The layout of the help is the package's own.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> PathBuf {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/described_options");
    fixtures.join(name)
}

/// The message of the program, which is all that these programs say, without the end of its line.
fn said(program: &Path, args: &[&str]) -> String {
    let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
    ken.arg("run")
        .arg(program)
        .arg("--")
        .args(args)
        .stdin(Stdio::null());
    let ran = ken.env_remove("POSIXLY_CORRECT").output().unwrap();
    assert_eq!(
        ran.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let said = String::from_utf8(ran.stderr).unwrap();
    said.strip_suffix('\n').expect("a whole line").to_owned()
}

const TRY: &str = "\nTry 'tool --help' for more information.";

/// Promise class: normative compatibility vector. MEASURED: what the step of a tool gets for a
/// value in the same or the next argument, for one that may follow, for several names of one
/// option, and for operands. CLAIMED: a description is read as `getopt_long` reads its table.
/// THE GAP: one table; the reading below it has rows of its own in the tools.
#[test]
fn a_description_is_read_as_getopt_reads_its_table() {
    let rows: [(&[&str], &str); 9] = [
        // `--u` fits two names of one option.
        (&["--u", "--uni", "-u"], "universal universal universal "),
        (
            &["-n5", "-n", "6", "--lines=7", "--li", "8"],
            "lines<5> lines<6> lines<7> lines<8> ",
        ),
        (&["-n", "--help"], "lines<--help> "),
        (
            &["--backup", "x", "--backup=y", "--back="],
            "backup <x> backup<y> backup<> ",
        ),
        (&["-f", "x", "-fy"], "follow <x> follow<y> "),
        (
            &["-sSn", "1", "-Sfs"],
            "shell shell lines<1> shell follow<s> ",
        ),
        (&["--sh", "--bourne"], "shell shell "),
        (
            &["a", "-s", "-", "--", "-s", "--help"],
            "<a> shell <-> <-s> <--help> ",
        ),
        (&[], ""),
    ];
    for (args, words) in rows {
        assert_eq!(said(&fixture("tool.ken"), args), words, "{args:?}");
    }
}

/// AC-4. Promise class: normative compatibility vector. MEASURED: the message for an option that
/// is not described, that lacks its value, or that has one it does not take. CLAIMED: the run ends
/// there with the message of GNU. THE GAP: as above.
#[test]
fn an_option_that_is_not_described_is_refused() {
    let rows: [(&[&str], &str); 8] = [
        (&["--u=1"], "option '--utc' doesn't allow an argument"),
        (
            &["--uni=1"],
            "option '--universal' doesn't allow an argument",
        ),
        (&["-sz", "--help"], "invalid option -- 'z'"),
        (&["--shell"], "unrecognized option '--shell'"),
        (
            &["--b=3"],
            "option '--b=3' is ambiguous; possibilities: '--backup' '--bourne-shell-and-relatives'",
        ),
        (&["-sn"], "option requires an argument -- 'n'"),
        (&["--lin"], "option '--lines' requires an argument"),
        (&["--sh=1"], "option '--sh' doesn't allow an argument"),
    ];
    for (args, problem) in rows {
        assert_eq!(
            said(&fixture("tool.ken"), args),
            format!("{problem}{TRY}"),
            "{args:?}"
        );
    }
}

/// Promise class: normative compatibility vector; the words are the package's own, and GNU has
/// the options. MEASURED: the message for an option that is described as refused, given by each
/// letter and name, shortened, with and without a value, and after an option that is read.
/// CLAIMED: the run ends there with the form that was given, a shortened name in full, unless
/// its value is missing or not allowed, or the name fits several options. THE GAP: one table.
#[test]
fn a_refused_option_is_named_in_the_form_that_was_given() {
    let rows: [(&[&str], &str); 14] = [
        (&["-q"], "-q"),
        (&["-sqz", "--nope"], "-q"),
        (&["a", "-n5", "-q"], "-q"),
        (&["-xa"], "-x"),
        (&["-x", "a"], "-x"),
        (&["-sX", "--help"], "-X"),
        (&["--exclude=a"], "--exclude"),
        (&["--exclude-dir", "a"], "--exclude-dir"),
        // It fits both names of one option, and stands for the first.
        (&["--ex", "a"], "--exclude"),
        (&["--exclude-", "--help"], "--exclude-dir"),
        (&["--ref"], "--reflink"),
        (&["--reflink=a"], "--reflink"),
        (&["--reset"], "--reset"),
        (&["--res", "-z"], "--reset"),
    ];
    for (args, option) in rows {
        let message = format!("unsupported option '{option}'");
        assert_eq!(said(&fixture("tool.ken"), args), message, "{args:?}");
    }
    let rows: [(&[&str], &str); 6] = [
        (&["-x"], "option requires an argument -- 'x'"),
        (&["-sX"], "option requires an argument -- 'X'"),
        (&["--ex"], "option '--exclude' requires an argument"),
        (
            &["--exclude-dir"],
            "option '--exclude-dir' requires an argument",
        ),
        (&["--res=1"], "option '--reset' doesn't allow an argument"),
        (
            &["--re"],
            "option '--re' is ambiguous; possibilities: '--reflink' '--reset'",
        ),
    ];
    for (args, problem) in rows {
        assert_eq!(
            said(&fixture("tool.ken"), args),
            format!("{problem}{TRY}"),
            "{args:?}"
        );
    }
    // After `--` nothing is an option, and a value is none either.
    let words = said(&fixture("tool.ken"), &["-n", "-q", "--", "-q", "--reset"]);
    assert_eq!(words, "lines<-q> <-q> <--reset> ");
}

/// AC-4. Promise class: durable invariant for the order and the labels, and transition sentinel
/// for the columns, until the layout is changed on purpose. MEASURED: the whole help of a tool
/// with one label that is too long for the column, and with options that are refused, which have
/// no line. THE GAP: one table.
#[test]
fn the_help_has_each_option_in_the_order_of_the_description() {
    let help = "  -n, --lines=NUM         so many lines
      --backup[=CONTROL]  keep the old one
  -s, -S, --sh, --bourne-shell-and-relatives
                          for that shell
                          and its relatives
  -f[HOW]                 go on
  -u, --utc, --universal  that time
      --help              print this text
";
    assert_eq!(said(&fixture("tool.ken"), &["--help"]), help);
}

/// Promise class: durable invariant. MEASURED: `ken check` on the fixture with one letter given
/// twice. CLAIMED: a tool that states `letters_once` cannot describe a letter twice. THE GAP: a
/// tool that does not state it, and names, which the kernel does not compute with.
#[test]
fn a_letter_that_is_described_twice_is_refused_by_the_checker() {
    let source = std::fs::read_to_string(fixture("tool.ken")).unwrap();
    let dir = with_catalog();
    for (letter, accepted) in [("'f'", true), ("'n'", false)] {
        let program = dir.path().join("tool.ken");
        let described = source.replace("Name 'f' ", &format!("Name {letter} "));
        assert_eq!(
            described == source,
            accepted,
            "the fixture has the letter in this form"
        );
        std::fs::write(&program, described).unwrap();
        check(&program, accepted, letter);
    }
}

/// Promise class: durable invariant. MEASURED: `ken check` and `ken run` on the fixture with a
/// letter outside ASCII, a dash or a blank in the place of `f`. CLAIMED: a description cannot
/// state a letter that its option does not get from an argument, such as `\u{e9}`, which is two
/// octets in UTF-8, or `\u{161}`, whose number is no octet at all. THE GAP: a tool that builds a
/// `MkDescribed` from octets of its own.
#[test]
fn a_letter_that_cannot_be_given_is_refused_by_the_checker() {
    let source = std::fs::read_to_string(fixture("tool.ken")).unwrap();
    let dir = with_catalog();
    for letter in ["'\u{e9}'", "'\u{161}'", "'-'", "' '"] {
        let program = dir.path().join("tool.ken");
        let described = source.replace("Name 'f' ", &format!("Name {letter} "));
        assert_ne!(described, source, "the fixture has the letter in this form");
        std::fs::write(&program, described).unwrap();
        check(&program, false, letter);
        let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
        let ran = ken
            .arg("run")
            .arg(&program)
            .args(["--", "--help"])
            .output()
            .unwrap();
        assert!(
            !ran.status.success() && ran.stdout.is_empty(),
            "{letter}: {ran:?}"
        );
        assert!(
            String::from_utf8_lossy(&ran.stderr).contains("K0004"),
            "{letter}: {ran:?}"
        );
    }
}

/// Promise class: durable invariant. MEASURED: `ken check` on the fixture with theorems that use
/// three laws of the reader for the fixture's own table, and on three variants with one false
/// statement each. CLAIMED: a tool can use the laws, and only for what its table says: `-q` is
/// refused and `-n` is not, `--` takes itself away, and a first operand stays. THE GAP: the laws
/// about long names, as the kernel does not compute with names.
#[test]
fn the_laws_of_the_reader_speak_about_a_tool() {
    let source = ["tool.ken", "laws.ken"].map(|f| std::fs::read_to_string(fixture(f)).unwrap());
    let source = source.concat();
    let dir = with_catalog();
    let program = dir.path().join("tool.ken");
    let accepted = |source: &str| {
        std::fs::write(&program, source).unwrap();
        let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
        let checked = ken.arg("check").arg(&program).output().unwrap();
        let said = String::from_utf8_lossy(&checked.stderr).into_owned();
        (checked.status.success(), said)
    };
    let (holds, said) = accepted(&source);
    assert!(holds, "{said}");
    let false_statements = [
        ("mark : UInt8 = letter 'q'", "mark : UInt8 = letter 'n'"),
        (
            "(told_end seen (EndedByDashes rest)) =",
            "(told_end seen (EndedByOperand rest)) =",
        ),
        (
            "(told_end seen (EndedByOperand (Cons Bytes first rest))) =",
            "(told_end seen (EndedByDashes (Cons Bytes first rest))) =",
        ),
    ];
    for (truth, falsehood) in false_statements {
        assert_eq!(source.matches(truth).count(), 1, "{truth}");
        let (holds, said) = accepted(&source.replace(truth, falsehood));
        assert!(
            !holds && said.contains("TypeMismatch"),
            "{falsehood}: {said}"
        );
    }
}

fn check(program: &Path, accepted: bool, letter: &str) {
    let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
    let checked = ken.arg("check").arg(program).output().unwrap();
    let said = String::from_utf8_lossy(&checked.stderr);
    assert_eq!(checked.status.success(), accepted, "{letter}: {said}");
    assert_eq!(said.contains("K0004"), !accepted, "{letter}: {said}");
}

/// A folder from which `ken` finds the catalog of the repository.
fn with_catalog() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let catalog = repository().canonicalize().unwrap().join("catalog");
    std::os::unix::fs::symlink(catalog, dir.path().join("catalog")).unwrap();
    dir
}

/// Promise class: durable invariant. MEASURED: what the example with subcommands makes of a
/// command line. CLAIMED: options before the subcommand are those of the tool, options after it
/// those of the subcommand, and a refusal names the one that was read. THE GAP: one example.
#[test]
fn a_subcommand_has_options_of_its_own() {
    let page = repository().join("catalog/examples/CommandLine/Forge.ken.md");
    let page = std::fs::read_to_string(page).unwrap();
    let fences = page
        .split("```ken\n")
        .skip(1)
        .map(|part| part.split("```").next().unwrap());
    let mut program = "program capabilities FS NoAccess\n\n".to_owned();
    program.extend(fences);
    program += &std::fs::read_to_string(fixture("forge_client.ken")).unwrap();
    let dir = with_catalog();
    let forge = dir.path().join("forge.ken");
    std::fs::write(&forge, program).unwrap();

    let refused =
        |tool: &str, problem: &str| format!("{problem}\nTry '{tool} --help' for more information.");
    let rows: [(&[&str], String); 9] = [
        (
            &["-v", "build", "-o", "out", "in"],
            "build yes out in".into(),
        ),
        (
            &["inspect", "-qf", "json", "--", "-x"],
            "inspect no json yes -x".into(),
        ),
        (
            &["build", "-v", "in"],
            refused("forge build", "invalid option -- 'v'"),
        ),
        (
            &["-q", "inspect", "a"],
            refused("forge", "invalid option -- 'q'"),
        ),
        (&[], refused("forge", "missing command")),
        (&["frob"], refused("forge", "unrecognized command 'frob'")),
        (&["build"], refused("forge build", "missing operand")),
        (
            &["--help"],
            "usage: forge [OPTION]... COMMAND [ARGUMENT]...

  build    build one input
  inspect  report on one artifact

  -v, --verbose  show each step
      --help     print this text
"
            .into(),
        ),
        (
            &["build", "--help"],
            "usage: forge build [OPTION]... INPUT

  -o, --output=FILE  write to FILE
      --help         print this text
"
            .into(),
        ),
    ];
    for (args, answer) in rows {
        assert_eq!(said(&forge, args), answer, "{args:?}");
    }
}
