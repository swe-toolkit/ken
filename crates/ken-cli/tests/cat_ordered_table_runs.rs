//! CAT-COLLECTIONS-BALANCED-MAP: `Data.Collections.OrderedTable` when it runs, in `ken run`
//! and natively, with lists of octets as keys. The laws are proved in the package; this test
//! holds the two lanes and the order of the octets against a map of Rust.

#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":4194304,"words":33554432,"data_bytes":67108864,"native_int_limbs":4194304},"persistent":{"nodes":4194304,"words":33554432,"data_bytes":67108864,"native_int_limbs":4194304}}"#;

/// The arguments of the program: `+key` stores itself under the key, `=key` adds a `=` to
/// the value of the key or stores itself if there is none, `-key` deletes the key, `?key`
/// asks for it, `<one,other` asks both orders of octet lists whether the first key is at most
/// the second, and `!` asks for the size, the depth and all values in order.
struct Script {
    arguments: Vec<Vec<u8>>,
    /// The table as it is after the arguments so far.
    table: BTreeMap<Vec<u8>, Vec<u8>>,
    answers: Vec<Answer>,
}

enum Answer {
    Line(Vec<u8>),
    Whole { size: usize, values: Vec<u8> },
}

impl Script {
    fn compare(&mut self, one: &[u8], other: &[u8]) {
        let answer: &[u8] = if one <= other { b"++" } else { b"--" };
        self.answers.push(Answer::Line(answer.to_vec()));
        self.arguments.push([b"<", one, b",", other].concat());
    }

    fn ask(&mut self, what: u8, key: &[u8]) {
        let argument = [&[what], key].concat();
        match what {
            b'+' => drop(self.table.insert(key.to_vec(), argument.clone())),
            b'=' => drop(
                self.table
                    .entry(key.to_vec())
                    .and_modify(|value| value.push(b'='))
                    .or_insert(argument.clone()),
            ),
            b'-' => drop(self.table.remove(key)),
            b'?' => {
                let found = self.table.get(key).cloned();
                self.answers
                    .push(Answer::Line(found.unwrap_or_else(|| b"none".to_vec())));
            }
            _ => {
                let values = self
                    .table
                    .values()
                    .flat_map(|value| [b" ", &value[..]].concat());
                let (size, values) = (self.table.len(), values.collect());
                self.answers.push(Answer::Whole { size, values });
            }
        }
        self.arguments.push(argument);
    }

    /// Holds the output against the answers. The depth is not that of a reference tree: it
    /// must be within the bound that the package proves.
    fn check(&self, lane: &str, output: &Output) {
        assert_eq!(output.status.code(), Some(0), "{lane}: {output:?}");
        let mut lines = output.stdout.split(|&octet| octet == b'\n');
        for (at, answer) in self.answers.iter().enumerate() {
            let line = lines
                .next()
                .unwrap_or_else(|| panic!("{lane}: no answer {at}"));
            let shown = line.escape_ascii();
            match answer {
                Answer::Line(expected) => {
                    assert_eq!(line, expected, "{lane}, answer {at}: {shown}");
                }
                Answer::Whole { size, values } => {
                    let line = line.strip_prefix(format!("{size} ").as_bytes());
                    let line = line.unwrap_or_else(|| panic!("{lane}, {at}: not {size}: {shown}"));
                    let digits = line
                        .iter()
                        .take_while(|octet| octet.is_ascii_digit())
                        .count();
                    let (depth, listed) = line.split_at(digits);
                    let depth: u32 = std::str::from_utf8(depth).unwrap().parse().unwrap();
                    assert_eq!(listed, values, "{lane}, answer {at}: {shown}");
                    assert!(
                        2usize.pow(depth / 2) <= size + 1,
                        "{lane}, {at}: {depth} of {size}"
                    );
                }
            }
        }
        assert_eq!(
            lines.collect::<Vec<_>>(),
            [b""],
            "{lane}: more than the answers"
        );
    }
}

/// Keys in ascending and in descending order, which turn an unbalanced tree into a list;
/// removals from one end, from the other and from the middle; then a mixture over few keys,
/// so that most of its insertions and updates meet a value and most of its removals find
/// their key. The keys
/// of the mixture have octets on both sides of 128 and are prefixes of each other.
fn script() -> Script {
    let mut script = Script {
        arguments: vec![],
        table: BTreeMap::new(),
        answers: vec![],
    };
    let numbered = |number: usize| format!("{number:03}").into_bytes();
    (0..100).for_each(|number| script.ask(b'+', &numbered(number)));
    script.ask(b'!', b"");
    (0..60).for_each(|number| script.ask(b'-', &numbered(number)));
    script.ask(b'!', b"");
    (0..60)
        .rev()
        .for_each(|number| script.ask(b'+', &numbered(number)));
    script.ask(b'!', b"");
    (40..100)
        .rev()
        .for_each(|number| script.ask(b'-', &numbered(number)));
    script.ask(b'!', b"");
    (10..30).for_each(|number| script.ask(b'-', &numbered(number)));
    script.ask(b'!', b"");
    let pool: Vec<&[u8]> = vec![
        b"",
        b"\x01",
        b"\x7f",
        b"\x80",
        b"\xff",
        b"\x01\xff",
        b"\x7f\x01",
        b"\x80\x01",
        b"\xfe\xff",
        b"\xff\x01",
        b"\xff\xff",
        b"a",
        b"aa",
        b"ab",
        b"b",
        b"ba",
        b"005",
        b"0050",
        b"\xc3\xa4",
    ];
    let mut state = 20_261_229_u64;
    let mut next = |below: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % below
    };
    for _ in 0..200 {
        let what = b"++==--?"[next(7)];
        script.ask(what, pool[next(pool.len())]);
    }
    script.ask(b'!', b"");
    // One empty, one the beginning of the other, both equal, and a first difference that has
    // 127 on one side and 128 on the other, in front of octets that differ the other way.
    let pairs: [(&[u8], &[u8]); 5] = [
        (b"", b"a"),
        (b"a", b"ab"),
        (b"", b""),
        (b"ab", b"ab"),
        (b"a\x7f\xff", b"a\x80\x01"),
    ];
    for (one, other) in pairs {
        script.compare(one, other);
        script.compare(other, one);
    }
    script
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ordered_table.ken")
}

fn arguments(script: &Script) -> impl Iterator<Item = &OsStr> {
    script
        .arguments
        .iter()
        .map(|argument| OsStr::from_bytes(argument))
}

/// Durable invariant (spec 52 §3). MEASURED: some 500 operations and the answers to them under
/// `ken run`, held against `BTreeMap` with the keys as lists of octets; and five pairs of keys,
/// both ways round, that `octets_order` and the instance for lists compare as Rust does.
/// CLAIMED: a table does what a map does, lists its entries by the order of their octets, and
/// stays as shallow as proved, for keys that arrive in order as well; the two orders are the
/// same when they run. THE GAP: one script; the laws of the table, and that the two orders
/// agree, are proved in the packages for all.
#[test]
fn a_table_is_a_map_under_ken_run() {
    let script = script();
    let mut command = Command::new(KEN);
    command
        .arg("run")
        .arg(fixture())
        .arg("--")
        .args(arguments(&script));
    script.check("ken run", &command.output().unwrap());
}

/// The same natively.
#[test]
fn a_table_is_a_map_natively() {
    let script = script();
    let work = tempfile::tempdir().unwrap();
    let (artifact, profile) = (
        work.path().join("artifact"),
        work.path().join("profile.json"),
    );
    std::fs::write(&profile, PROFILE).unwrap();
    std::fs::create_dir(&artifact).unwrap();
    let mut build = Command::new(KEN);
    let built = build
        .arg("native-build")
        .args([&fixture(), &artifact, &profile])
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let native = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    let output = Command::new(native)
        .args(arguments(&script))
        .output()
        .unwrap();
    script.check("native", &output);
}
