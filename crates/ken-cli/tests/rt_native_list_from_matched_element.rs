//! `list_to_bytes` and `list_char_to_string` on a list that the program builds
//! from parts of another run-time list.
//!
//! Durable invariant for every row here. MEASURED: the interpreter and the
//! linked native binary both print the stated bytes and exit 0, for each of
//! four arguments. CLAIMED: both primitives accept a list whatever part of it
//! came out of a matched list. THE GAP: a match on a list of characters also
//! gets an arm for lists of the process input, which hold no characters. That
//! arm ends in an abort. No row reaches it, since every row's output is
//! compared; that it cannot be reached rests on the type of `ProcessInput`. A
//! match on a list of bytes has no such arm.
//!
//! Without the check for borrowed parts, `the_first_character` and
//! `characters_in_a_recursive_fold` are refused at build with
//! "list_char_to_string requires a List Char".

#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// ASCII, nothing, a byte that is no text, and a letter of two bytes.
const ARGUMENTS: [&[u8]; 4] = [b"a/b\\c", b"", b"\xffz", b"\xc3\xa9x"];

fn fixture(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(file)
}

/// The program prints `printed[i]` for `ARGUMENTS[i]`, in both lanes.
fn assert_prints(name: &str, printed: [&[u8]; 4]) {
    let source = fixture("rt_native_list_from_matched_element").join(name);
    let out = tempfile::tempdir().unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(out.path())
        .arg(fixture("rt_native_result_join_phase/profile.json"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{name}: {built:?}");
    for (argument, expected) in ARGUMENTS.into_iter().zip(printed) {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(&source).arg("--");
        let native = Command::new(out.path().join("ken-starter"));
        for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
            let output = command
                .arg(OsStr::from_bytes(argument))
                .current_dir(out.path())
                .output()
                .unwrap();
            let row = format!("{name} {lane} {:?}", argument.escape_ascii().to_string());
            assert_eq!(output.status.code(), Some(0), "{row}: {output:?}");
            assert_eq!(output.stdout, expected, "{row}: {output:?}");
        }
    }
}

macro_rules! rows {
    ($($name:ident: $file:literal, $printed:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_prints($file, $printed);
        }
    )*};
}

rows! {
    the_first_byte: "first.ken", [b"a", b"none", b"\xff", b"\xc3"];
    behind_a_parameter: "param.ken", [b"a", b"none", b"\xff", b"\xc3"];
    in_a_list_a_function_returns: "viafn.ken", [b"a", b"none", b"\xff", b"\xc3"];
    second_in_the_list: "two.ken", [b"Aa", b"none", b"A\xff", b"A\xc3"];
    in_a_recursive_fold: "single.ken", [b"a/b\\c", b"", b"\xffz", b"\xc3\xa9x"];
    before_the_rest_of_its_own_list: "headrest.ken", [b"a/b\\c", b"", b"\xffz", b"\xc3\xa9x"];
    the_rest_alone: "tailonly.ken", [b"/b\\c", b"none", b"z", b"\xa9x"];
    the_rest_behind_a_known_byte: "knownhead.ken", [b"A/b\\c", b"none", b"Az", b"A\xa9x"];
    two_bytes_swapped: "both.ken", [b"/a", b"none", b"z\xff", b"\xa9\xc3"];
    the_first_character: "charl.ken", [b"a", b"none", b"b", b"\xc3\xa9"];
    characters_in_a_recursive_fold: "charfold.ken", [b"a/b\\c", b"", b"bad", b"\xc3\xa9x"];
}

// These built before: no part of the list comes from a match on a list.
rows! {
    control_a_byte_read_by_index: "optbyte.ken", [b"/", b"none", b"z", b"\xa9"];
    control_a_byte_chosen_at_run_time: "choose_head.ken", [b"B", b"B", b"B", b"A"];
    control_a_known_byte_before_a_run_time_list: "consrun.ken", [b"Aa/b\\c", b"A", b"A\xffz", b"A\xc3\xa9x"];
    control_the_list_is_only_counted: "lenrun.ken", [b"one", b"none", b"one", b"one"];
}
