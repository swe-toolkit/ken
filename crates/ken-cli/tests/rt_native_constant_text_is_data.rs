//! RT-NATIVE-LONG-TEXT-WRITTEN-IN-PLACE: a constant text is data of a native
//! program, so its length does not decide the size of the code that uses it.
//!
//! **Source.** `docs/program/issues/RT-NATIVE-LONG-TEXT-WRITTEN-IN-PLACE.md` for
//! the size: no spec section states a compiler's cost. The agreement of the lanes
//! is `spec/40-runtime/45-native-backend.md` section 4.
//!
//! **Promise classes.** Both properties are durable invariants: the lanes agree,
//! and a longer text adds its own octets to the program and no code.
//!
//! **MEASURED:** exit status and standard output of `ken run` and of the native
//! program, and the size of the object file that holds the program's own code and
//! data, for texts of 1, 50 and 400 octets. **CLAIMED:** every place that needs
//! the octets of a constant text reads them from data. **GAP:** a list that is
//! written out in the source or by the checker, and a large `Int`.

#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// What an object file may grow by beyond the texts: a longer number in an
/// instruction, and the padding of a section. The smallest growth without the
/// repair is 4,304 octets, of a text of 400 octets given to `write`.
const SLACK: u64 = 256;

struct Program {
    directory: tempfile::TempDir,
}

impl Program {
    /// Builds `text` natively.
    #[track_caller]
    fn new(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let program = Self { directory };
        std::fs::write(program.path("program.ken"), text).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args(["program.ken", "artifact"].map(|name| program.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        assert!(built.status.success(), "native build: {built:?}");
        program
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    /// The octets of the object file with the program's own code and data.
    fn object_size(&self) -> u64 {
        std::fs::metadata(self.path("artifact/ken-entrypoint.o"))
            .unwrap()
            .len()
    }

    /// Both lanes write `stdout` and `stderr`, given `arguments`, and end with
    /// `status`.
    #[track_caller]
    fn ends(&self, arguments: &[&str], stdout: &[u8], stderr: &str, status: i32) {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter
            .arg("run")
            .arg(self.path("program.ken"))
            .arg("--");
        let native = Command::new(self.path("artifact/ken-starter"));
        for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
            let run = command.args(arguments).output().unwrap();
            let holds = run.stdout == stdout
                && run.stderr == stderr.as_bytes()
                && run.status.code() == Some(status);
            assert!(holds, "{lane}, {arguments:?}, expected {stdout:?}: {run:?}");
        }
    }
}

/// `length` octets, among them zero and octets that are not UTF-8. `first`
/// tells two texts apart.
fn octets(first: u8, length: usize) -> Vec<u8> {
    (0..length)
        .map(|at| (at as u8).wrapping_mul(7).wrapping_add(first))
        .collect()
}

/// `octets` as a `Bytes` of the source.
fn bytes(octets: &[u8]) -> String {
    let digits: String = octets
        .iter()
        .map(|octet| format!("\\x{octet:02x}"))
        .collect();
    format!("b\"{digits}\"")
}

/// A text of `length` octets with characters of one to four octets.
fn characters(first: char, length: usize) -> String {
    if length == 0 {
        return String::new();
    }
    let mut text = String::from(first);
    for next in ['ß', '€', '𝄞'].into_iter().cycle() {
        if text.len() + next.len_utf8() > length {
            break;
        }
        text.push(next);
    }
    while text.len() < length {
        text.push('.');
    }
    text
}

/// A program that writes the `Bytes` `answer`, which may use the length of the
/// second argument, `size`, and `definitions`.
fn program(definitions: &str, answer: &str) -> String {
    format!(
        r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

fn second (input : ProcessInput) : Bytes =
  match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ b""; Cons _ rest ↦ match rest {{ Nil ↦ b""; Cons argument _ ↦ argument }}
  }} }}

{definitions}

proc say (size : Int) (argument : Bytes) : HostIO AFull (Result IOError Unit) visits [FS, Console] =
  host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout ({answer}))

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull (Result IOError Unit) ExitCode (say (bytes_length (second input)) (second input))
    (λ_. host_pure AFull ExitCode ExitCode.Success)
"#
    )
}

/// A program with a text of 1, 50 and 400 octets grows by its texts alone, and
/// runs in both lanes with these lengths and with none. `build` gives the program
/// for a length, how many such texts it holds, and what it writes for some
/// arguments.
#[track_caller]
fn grows_by_its_texts(build: impl Fn(usize) -> (String, usize, Vec<(&'static str, Vec<u8>)>)) {
    let mut short = None;
    for length in [0, 1, 50, 400] {
        let (source, texts, runs) = build(length);
        let program = Program::new(&source);
        for (argument, stdout) in runs {
            program.ends(&["x", argument], &stdout, "", 0);
        }
        if length > 0 {
            let size = program.object_size();
            let short = *short.get_or_insert(size);
            let allowed = short + (texts * (length - 1)) as u64 + SLACK;
            assert!(
                size <= allowed,
                "{length} octets: {size}, and {short} for one octet; at most {allowed}"
            );
        }
    }
}

#[test]
fn a_text_chosen_by_a_match() {
    grows_by_its_texts(|length| {
        let [yes, no] = [1, 2].map(|first| octets(first, length));
        let answer = format!(
            "match eq_int size (3 : Int) {{ True ↦ {}; False ↦ {} }}",
            bytes(&yes),
            bytes(&no)
        );
        (program("", &answer), 2, vec![("abc", yes), ("ab", no)])
    });
}

#[test]
fn a_string_chosen_by_a_match() {
    grows_by_its_texts(|length| {
        let [yes, no] = ['y', 'n'].map(|first| characters(first, length));
        let answer = format!(
            "bytes_encode (match eq_int size (3 : Int) {{ True ↦ \"{yes}\"; False ↦ \"{no}\" }})"
        );
        let runs = vec![("abc", yes.into_bytes()), ("ab", no.into_bytes())];
        (program("", &answer), 2, runs)
    });
}

#[test]
fn a_text_in_a_constructor_that_a_loop_answers() {
    grows_by_its_texts(|length| {
        let text = octets(1, length);
        let definitions = format!(
            "data Box = MkBox Bytes Int\n\n\
             fn box (size : Int) (left : Nat) : Box =\n  \
             match left {{ Zero ↦ MkBox {} size; Suc less ↦ box (add_int size (1 : Int)) less }}",
            bytes(&text)
        );
        let answer = "match box size (Suc Zero) { MkBox text more ↦ \
                      match eq_int more (4 : Int) { True ↦ text; False ↦ bytes_concat text text } }";
        let twice = [text.as_slice(), &text].concat();
        let runs = vec![("abc", text), ("ab", twice)];
        (program(&definitions, answer), 1, runs)
    });
}

#[test]
fn the_list_of_a_text() {
    grows_by_its_texts(|length| {
        let text = octets(1, length);
        let answer = format!("list_to_bytes (bytes_to_list {})", bytes(&text));
        (program("", &answer), 1, vec![("", text)])
    });
}

/// The string comes from `bytes_decode`, because the checker itself turns
/// `string_to_list_char` of a literal into a list written out node by node, and
/// native code then never sees the text.
#[test]
fn the_characters_of_a_string() {
    grows_by_its_texts(|length| {
        let text = characters('a', length);
        let answer = format!(
            "match bytes_decode {} {{ Err _ ↦ b\"no text\"; \
             Ok text ↦ bytes_encode (list_char_to_string (string_to_list_char text)) }}",
            bytes(text.as_bytes())
        );
        (program("", &answer), 1, vec![("", text.into_bytes())])
    });
}

#[test]
fn a_text_joined_to_an_argument() {
    grows_by_its_texts(|length| {
        let [before, after] = [1, 2].map(|first| octets(first, length));
        let answer = format!(
            "bytes_concat {} (bytes_concat argument {})",
            bytes(&before),
            bytes(&after)
        );
        let whole = |argument: &str| [&before, argument.as_bytes(), &after].concat();
        let runs = vec![("abc", whole("abc")), ("", whole(""))];
        (program("", &answer), 2, runs)
    });
}

#[test]
fn a_part_of_a_text_with_bounds_known_at_run_time() {
    grows_by_its_texts(|length| {
        let text = octets(1, length);
        // From the length of the argument, all but as many octets again.
        let answer = format!(
            "match bytes_slice {} size (sub_int ({length} : Int) (add_int size size)) \
             {{ None ↦ b\"outside\"; Some part ↦ part }}",
            bytes(&text)
        );
        let part = |cut: usize| match length.checked_sub(2 * cut) {
            Some(wanted) => text[cut..cut + wanted].to_vec(),
            None => b"outside".to_vec(),
        };
        let runs = vec![("", part(0)), ("a", part(1)), ("abc", part(3))];
        (program("", &answer), 1, runs)
    });
}

#[test]
fn a_text_that_is_written() {
    grows_by_its_texts(|length| {
        let text = octets(1, length);
        (program("", &bytes(&text)), 1, vec![("", text)])
    });
}

/// The program of the frame: three texts of an error, asked for in three arms
/// after a bracket. The largest of its functions held the texts at first.
#[test]
fn the_text_of_an_error_after_a_bracket() {
    let source = include_str!("fixtures/rt_native_constant_text_is_data/error.ken");
    let mut short = None;
    for length in [1, 50, 200, 400] {
        let text = ["a", "b", "c"]
            .iter()
            .fold(source.to_string(), |text, name| {
                text.replace(&format!("@{name}@"), &name.repeat(length))
            });
        let program = Program::new(&text);
        program.ends(&["path"], b"path", "none", 2);
        let size = program.object_size();
        let short = *short.get_or_insert(size);
        let allowed = short + 3 * (length as u64 - 1) + SLACK;
        assert!(
            size <= allowed,
            "{length} octets: {size}, at most {allowed}"
        );
    }
}

/// A text that two places use is in the program once.
#[test]
fn the_same_text_at_two_places() {
    const LENGTH: usize = 4000;
    let [text, other] = [1, 2].map(|first| octets(first, LENGTH));
    let size = |after: &[u8]| {
        let answer = format!(
            "bytes_concat {} (bytes_concat argument {})",
            bytes(&text),
            bytes(after)
        );
        let program = Program::new(&program("", &answer));
        program.ends(
            &["x", "abc"],
            &[&text, b"abc".as_slice(), after].concat(),
            "",
            0,
        );
        program.object_size()
    };
    let (same, different) = (size(&text), size(&other));
    assert!(
        same + LENGTH as u64 <= different + SLACK,
        "{same} with one text, {different} with two"
    );
}

/// A text that is the end or the middle of another one is read right.
#[test]
fn a_text_that_is_a_part_of_another() {
    let whole = octets(1, 100);
    let [end, middle] = [&whole[60..], &whole[20..50]];
    let answer = format!(
        "bytes_concat {} (bytes_concat argument (bytes_concat {} (bytes_concat argument {})))",
        bytes(end),
        bytes(&whole),
        bytes(middle)
    );
    let program = Program::new(&program("", &answer));
    let between = b"abc".as_slice();
    let stdout = [end, between, &whole, between, middle].concat();
    program.ends(&["x", "abc"], &stdout, "", 0);
}

/// The compiler still knows a constant text where it needs one: the index of
/// `bytes_at` and the length of a `String` are read at compile time.
#[test]
fn a_text_that_the_compiler_reads() {
    let answer = "match bytes_at (bytes_concat b\"ab\" b\"cd\") (2 : Int) {\n    \
                  None ↦ b\"none\";\n    \
                  Some octet ↦ bytes_concat (list_to_bytes (Cons UInt8 octet (bytes_to_list b\"!\")))\n      \
                  (match eq_int (byte_length \"aß\") size { True ↦ b\" three\"; False ↦ b\" other\" })\n  }";
    let program = Program::new(&program("", answer));
    program.ends(&["x", "abc"], b"c! three", "", 0);
    program.ends(&["x", "ab"], b"c! other", "", 0);
}

/// A loop whose last turn reads a constant text stays a loop. The octets of the
/// text go into nodes, and the address that they are read from is no stack address
/// (`StackAddressPin` in `self_tail_call.rs`). Otherwise every call that the loop
/// makes to itself would stay a call, also in the turns that read no text, and
/// 60,000 of them do not fit on this stack.
#[test]
fn a_loop_that_ends_with_a_constant_text_keeps_its_stack() {
    const TURNS: usize = 60_000;
    const STACK_BYTES: libc::rlim_t = 512 * 1024;
    let definitions = "\
fn turn (left : List UInt8) (last : UInt8) : List UInt8 = match left {
  Nil ↦ Cons UInt8 last (bytes_to_list b\"the end\"); Cons octet rest ↦ turn rest octet }";
    let program = Program::new(&program(
        definitions,
        "list_to_bytes (turn (bytes_to_list argument) (65 : UInt8))",
    ));
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreter
        .arg("run")
        .arg(program.path("program.ken"))
        .arg("--");
    let mut native = Command::new(program.path("artifact/ken-starter"));
    // With this stack, Linux gives the arguments and the environment 128 KiB
    // together, and CI's environment alone can take half of that.
    native.env_clear();
    let limits = [(libc::RLIMIT_STACK, STACK_BYTES), (libc::RLIMIT_CORE, 0)];
    // SAFETY: `setrlimit` may be called between fork and exec.
    unsafe {
        native.pre_exec(move || {
            for (resource, limit) in limits {
                let limit = libc::rlimit {
                    rlim_cur: limit,
                    rlim_max: limit,
                };
                if libc::setrlimit(resource, &limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let argument = "b".repeat(TURNS - 1) + "a";
    for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
        let run = command.args(["x", &argument]).output().unwrap();
        assert_eq!(run.stdout, b"athe end", "{lane}: {run:?}");
        assert!(run.status.success(), "{lane}: {run:?}");
    }
}
