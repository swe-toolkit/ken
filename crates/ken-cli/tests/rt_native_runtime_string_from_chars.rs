//! RT-NATIVE-RUNTIME-STRING-FROM-CHARS: a native program makes text at run time
//! exactly as the interpreter does.
//!
//! One fixture picks its job from its arguments, so one native build serves
//! every row. Each row runs the artifact and `ken run` with the same arguments
//! and compares both with bytes written down here.
//!
//! **Promise classes.** Agreement between the two lanes is a durable invariant.
//! The expected bytes are normative compatibility vectors: a `String` is the
//! NFC form of its scalars (`spec/30-surface/37` §2.1, §2.3), and Unicode fixes
//! those forms.
//!
//! **MEASURED:** standard output and exit status of both lanes. **CLAIMED:**
//! `list_char_to_string`, `string_to_list_char` and `bytes_decode` agree with
//! the interpreter on run-time operands. **GAP:** the rows reach 10,000
//! scalars and every UTF-8 width, not every scalar.
//!
//! **Control.** Before this change the build stopped with "BoundaryCarrier: a
//! primitive-call operand is a specialized-only surface".

#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ken_host::{CapacityExhaustedV1, CapacityResourceV1, CapacityScopeV1, TerminalErrorV1};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn run(command: &mut Command) -> Output {
    command
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"))
}

struct Program {
    source: PathBuf,
    directory: tempfile::TempDir,
}

impl Program {
    /// Build the fixture under a profile whose persistent region holds
    /// `data_bytes` bytes.
    fn build(data_bytes: u64) -> Self {
        let source = fixture("runtime_string_from_chars.ken");
        let directory = tempfile::tempdir().unwrap();
        let profile = directory.path().join("profile.json");
        let region = |data_bytes: u64| {
            format!(
                r#"{{"nodes":65536,"words":262144,"data_bytes":{data_bytes},"native_int_limbs":65536}}"#
            )
        };
        std::fs::write(
            &profile,
            format!(
                r#"{{"runtime":{{"invocation_epochs":{max}}},"call_events":{{"event_generations":{max},"live_pending_slots":256}},"invocation":{},"persistent":{}}}"#,
                region(1_048_576),
                region(data_bytes),
                max = u64::MAX,
            ),
        )
        .unwrap();
        let build = run(Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&source)
            .arg(directory.path())
            .arg(&profile));
        assert_eq!(
            build.status.code(),
            Some(0),
            "native build: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        Self { source, directory }
    }

    fn native(&self, arguments: &[&[u8]]) -> Output {
        run(Command::new(self.directory.path().join("ken-starter"))
            .args(arguments.iter().map(|argument| OsStr::from_bytes(argument))))
    }

    /// The typed fault a native run ends with, read from its trace.
    fn native_fault(&self, arguments: &[&[u8]]) -> Option<TerminalErrorV1> {
        let trace = self.directory.path().join("trace");
        let output = run(Command::new(self.directory.path().join("ken-starter"))
            .env("KEN_HOST_OBSERVATION_PATH", &trace)
            .args(arguments.iter().map(|argument| OsStr::from_bytes(argument))));
        assert_eq!(output.status.signal(), Some(libc::SIGABRT), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        let trace = std::fs::read(trace).expect("the run records a trace");
        ken_runtime::decode_linked_effect_trace(&trace)
            .expect("the trace decodes")
            .terminal_error
    }

    fn interpreted(&self, arguments: &[&[u8]]) -> Output {
        run(Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&self.source)
            .arg("--")
            .args(arguments.iter().map(|argument| OsStr::from_bytes(argument))))
    }
}

fn assert_text(lane: &str, row: &str, output: &Output, expected: &[u8]) {
    assert!(
        output.status.code() == Some(0) && output.stdout == expected && output.stderr.is_empty(),
        "{row}: {lane}: want {:?}, got {:?} {:?} {:?}",
        String::from_utf8_lossy(expected),
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

#[test]
fn text_made_at_run_time_equals_the_interpreter() {
    let long = "x".repeat(10_000);
    // Every width in turn, so a sequence that is split or misplaced shows.
    let mixed = "a\u{e9}\u{4e2d}\u{1f600}".repeat(500);
    let mixed_codes = "97 233 20013 128512 ".repeat(500);
    let rows: &[(&str, &[&[u8]], &[u8])] = &[
        ("render zero", &[b"r", b"0"], b"0"),
        ("render a negative", &[b"r", b"-17"], b"-17"),
        (
            "render 2^128",
            &[b"r", b"340282366920938463463374607431768211456"],
            b"340282366920938463463374607431768211456",
        ),
        (
            "render -2^64",
            &[b"r", b"-18446744073709551616"],
            b"-18446744073709551616",
        ),
        ("a literal before run-time digits", &[b"k", b"42"], b"=42"),
        // NFC composes these two scalars into one.
        ("compose", &[b"c", b"101", b"769"], "\u{e9}".as_bytes()),
        // A composition exclusion: NFC is twice as long as the input.
        ("expand", &[b"c", b"2392"], "\u{915}\u{93c}".as_bytes()),
        (
            "above the first plane",
            &[b"c", b"128512"],
            "\u{1f600}".as_bytes(),
        ),
        (
            "the edges of each UTF-8 width",
            &[
                b"c", b"127", b"128", b"2047", b"2048", b"55295", b"57344", b"65535", b"65536",
                b"1114111",
            ],
            "\u{7f}\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}".as_bytes(),
        ),
        ("no scalars", &[b"c"], b""),
        // One element of a fixed-length list is chosen at run time, and the two
        // choices differ in width.
        (
            "a fixed-length list, the wide choice",
            &[b"o", b"3"],
            "<\u{4e2d}>".as_bytes(),
        ),
        (
            "a fixed-length list, the narrow choice",
            &[b"o", b"4"],
            b"<n>",
        ),
        (
            "10,000 scalars",
            &[b"l", b"120", long.as_bytes()],
            long.as_bytes(),
        ),
        ("append", &[b"a", b"alpha", b"beta"], b"alphabeta"),
        // Viewing 10,000 scalars and rebuilding them.
        (
            "append 10,000 scalars to nothing",
            &[b"a", b"", long.as_bytes()],
            long.as_bytes(),
        ),
        ("append two empty strings", &[b"a", b"", b""], b""),
        // The join is what is not normalized, not either side.
        (
            "append across a join",
            &[b"a", b"e", "\u{301}".as_bytes()],
            "\u{e9}".as_bytes(),
        ),
        ("view the empty string", &[b"v", b""], b""),
        (
            "view every width",
            &[b"v", "a\u{e9}\u{4e2d}\u{1f600}".as_bytes()],
            b"97 233 20013 128512 ",
        ),
        (
            "view 2,000 scalars",
            &[b"v", mixed.as_bytes()],
            mixed_codes.as_bytes(),
        ),
        ("decode nothing", &[b"d", b""], b""),
        ("decode", &[b"d", b"plain"], b"plain"),
        (
            "decode normalizes",
            &[b"d", "e\u{301}".as_bytes()],
            "\u{e9}".as_bytes(),
        ),
        (
            "decode a byte that is never UTF-8",
            &[b"d", b"\xff"],
            b"invalid",
        ),
        (
            "decode an encoded surrogate",
            &[b"d", b"\xed\xa0\x80"],
            b"invalid",
        ),
    ];
    let program = Program::build(1_048_576);
    let interpreted: Vec<Output> = std::thread::scope(|scope| {
        // The interpreter elaborates the program again for each row.
        rows.chunks(rows.len().div_ceil(4))
            .map(|rows| {
                let program = &program;
                scope.spawn(move || {
                    rows.iter()
                        .map(|(_, arguments, _)| program.interpreted(arguments))
                        .collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .flat_map(|lane| lane.join().unwrap())
            .collect()
    });
    for ((row, arguments, expected), interpreted) in rows.iter().zip(&interpreted) {
        assert_text("interpreter", row, interpreted, expected);
        assert_text("native", row, &program.native(arguments), expected);
    }
}

/// Running out of the declared bytes is a typed fault at either claim
/// `list_char_to_string` makes, never a shorter string.
///
/// Promise class: durable invariant for the fault's scope and resource. The
/// requested totals follow from U+0958: three bytes encoded, six normalized.
///
/// MEASURED: the fault each run records under a 3,000 byte region. CLAIMED: the
/// first program stops at the scratch claim and the second at the String's.
/// THE GAP: the claims are told apart by the total each one asks for.
#[test]
fn text_too_large_for_the_profile_is_a_typed_capacity_fault() {
    const LIMIT: u64 = 3_000;
    let program = Program::build(LIMIT);
    let copies = |count: usize| "y".repeat(count);
    // 600 encoded, 1,200 normalized and 1,200 for `bytes_encode`: the limit.
    let most = copies(200);
    let expected = "\u{915}\u{93c}".repeat(200);
    assert_text(
        "native",
        "exactly the limit",
        &program.native(&[b"l", b"2392", most.as_bytes()]),
        expected.as_bytes(),
    );
    for (claim, count, requested) in [("scratch", 1_001, 3_003), ("String", 400, 1_200 + 2_400)] {
        assert_eq!(
            program.native_fault(&[b"l", b"2392", copies(count).as_bytes()]),
            Some(TerminalErrorV1::CapacityExhausted(CapacityExhaustedV1 {
                scope: CapacityScopeV1::Persistent,
                resource: CapacityResourceV1::DataBytes,
                limit: u128::from(LIMIT),
                requested,
            })),
            "the {claim} claim"
        );
    }
}
