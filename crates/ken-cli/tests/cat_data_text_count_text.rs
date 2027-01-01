//! CAT-DATA-TEXT-COUNT-TEXT: what the readers of `Data.Text.CountText` give, through `ken run`.
//! Its laws are checked in `ken-elaborator`'s test of the same name. That the answers are GNU's
//! is shown by the rows of the tools, such as `head`.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

/// One answer for each text.
fn answers(reader: &str, texts: &[String]) -> Vec<String> {
    let fixture = "tests/fixtures/count_text/readers.ken";
    let ran = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture))
        .args(["--", reader])
        .args(texts)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(0), "{reader}: {errors}");
    let output = String::from_utf8(ran.stdout).unwrap();
    output.split_terminator('\n').map(str::to_owned).collect()
}

/// Compares the answers of one reader with the rows, each a text and its answer.
fn reads(reader: &str, rows: &[(&str, &str)]) {
    let (texts, expected): (Vec<_>, Vec<_>) = rows
        .iter()
        .map(|(text, answer)| (text.to_string(), answer.to_string()))
        .unzip();
    let given = answers(reader, &texts);
    assert_eq!(given.len(), rows.len(), "{reader}");
    for ((text, answer), expected) in texts.iter().zip(&given).zip(&expected) {
        assert_eq!(answer, expected, "{reader} {text:?}");
    }
}

/// AC-1. Promise class: normative compatibility vector for the package's own answers.
///
/// MEASURED: the number and the rest, or nothing, for each reader, with blanks, signs, zeros in
/// front, no digit, and octets after the digits. CLAIMED: what may stand before the digits and
/// after them is as the table of the page says. THE GAP: single texts; the laws are for all.
#[test]
fn each_reader_takes_what_its_row_of_the_table_says() {
    reads(
        "digits",
        &[
            ("12 x", "12| x"),
            ("007", "7|"),
            (" 1", "-"),
            ("+1", "-"),
            ("x", "-"),
            ("", "-"),
        ],
    );
    reads(
        "count",
        &[
            ("12 x", "12| x"),
            (" \t\u{b}\u{c}\r+12+1", "12|+1"),
            ("+ 1", "-"),
            ("++1", "-"),
            ("-1", "-"),
            (" ", "-"),
        ],
    );
    reads(
        "whole",
        &[
            ("+5", "5"),
            (" 007", "7"),
            ("18446744073709551616", "18446744073709551616"),
            ("5 ", "-"),
            ("5K", "-"),
            ("-5", "-"),
            ("+", "-"),
            ("", "-"),
            ("\u{663}", "-"),
        ],
    );
    reads(
        "signed",
        &[
            ("-0", "m0"),
            ("-5", "m-5"),
            (" -007", "m-7"),
            ("0", "0"),
            (" +5", "5"),
            ("- 5", "-"),
            ("-+5", "-"),
            ("--5", "-"),
            ("-5x", "-"),
            ("-", "-"),
        ],
    );
}

/// AC-1, the factors. Promise class: normative compatibility vector: the values are the contract.
///
/// MEASURED: two of each unit of `size_units`, in every spelling, and the unit alone, against
/// powers computed by Rust. CLAIMED: the n-th letter is 1024^n, or 1000^n before `B` and `D`,
/// and `b` is 512. THE GAP: the numbers 1 and 2 only.
#[test]
fn a_unit_is_worth_its_power() {
    let mut rows = vec![("2b".to_owned(), 1024), ("b".to_owned(), 512_u128)];
    for (power, letters) in (1..).zip(["Kk", "Mm", "G", "T", "P", "E", "Z", "Y", "R", "Q"]) {
        let (large, small) = (1024_u128.pow(power), 1000_u128.pow(power));
        for letter in letters.chars() {
            for (ending, worth) in [("", large), ("iB", large), ("B", small), ("D", small)] {
                rows.push((format!("2{letter}{ending}"), 2 * worth));
                rows.push((format!("{letter}{ending}"), worth));
            }
        }
    }
    let (texts, worth): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
    let expected: Vec<String> = worth.iter().map(u128::to_string).collect();
    assert_eq!(answers("size", &texts), expected, "{texts:?}");
}

/// AC-1, "a unit that is not named is refused", and the ruling's rows. Promise class: normative
/// compatibility vector for the package's own answers.
///
/// MEASURED: names that no unit has, and a list in which a name follows a power with its first
/// letter, one power has no letter, and two units have one name. CLAIMED: a unit is found by its
/// whole name, the first one counts, and a power without a letter keeps its place. THE GAP:
/// single texts; the law `named_only` says for every list which names are taken.
#[test]
fn a_unit_is_found_by_its_whole_name() {
    let refused = [
        "+K", " K", "1KBB", "1Kx", "1KiBx", "1Ki", "1iB", "1B", "1bB", "1g", "1KK", "1 K", "",
    ];
    reads("size", &refused.map(|text| (text, "-")));
    reads(
        "size",
        &[
            ("10K", "10240"),
            ("3MB", "3000000"),
            ("0Q", "0"),
            (" +7KiB", "7168"),
        ],
    );
    reads(
        "mixed",
        &[
            ("3K", "3072"),
            ("3KB", "3000"),
            ("3Kx", "21"),
            ("G", "1073741824"),
            ("GB", "1000000000"),
            ("M", "-"),
            ("Kxx", "-"),
        ],
    );
}

/// AC-1, the round trip when it runs, and the frame's 5,000 digits. Promise class: durable
/// invariant.
///
/// MEASURED: numbers of 1 to 5,000 digits, read, printed and read again. CLAIMED: printing and
/// reading keep the number and its sign. THE GAP: the numbers listed here; that it holds for
/// every number is not proved, as the page says.
#[test]
fn a_printed_number_is_read_again() {
    let nines = "9".repeat(5000);
    let one_and_zeros = format!("1{}", "0".repeat(4999));
    let digits: String = (0..5000)
        .map(|place| char::from(b'1' + place as u8 % 9))
        .collect();
    for number in [
        "0",
        "9",
        "10",
        "100",
        "4294967295",
        &nines,
        &one_and_zeros,
        &digits,
    ] {
        reads("printed", &[(number, number)]);
        if number != "0" {
            reads(
                "printed",
                &[(&format!("-{number}"), &format!("m-{number}"))],
            );
        }
    }
}
