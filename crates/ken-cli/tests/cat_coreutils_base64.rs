//! APP-COREUTILS-BASE64: `examples/base64/base64.ken.md` on a real host,
//! through `ken run`.
//!
//! The expected text comes from two independent sources: `encode`, a Rust
//! reading of RFC 4648 base64 with GNU's line wrapping that does not use the
//! Ken package, and the constants GNU coreutils 9.7 `base64` printed for the
//! frame's named inputs. Each named row asserts both.
#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[path = "support/stream_rows.rs"]
mod stream_rows;
use stream_rows::{check_rows, ken_run, of, row, Folder, Stdout};

const TOOL: &str = "base64";

/// The folder of the rows in tables. `in` holds what standard input gives.
fn fill(dir: &Path) {
    let files: [(&str, &[u8]); 6] = [
        ("man", b"Man"),
        ("bad", b"!"),
        ("ma", b"Ma"),
        ("e", b""),
        ("enc", b"TWFu\n"),
        ("-d", b"Man"),
    ];
    for (name, contents) in files {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    std::fs::create_dir(dir.join("d")).unwrap();
}

// A run took about 40 s locally, one run at a time: checking the
// Protocol.Encoding.Base64 import closure is most of it, before any byte is
// read. The test binary runs its tests on parallel threads, which slows each
// run; about six times the solo time absorbs that and a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

// The short-read cap for the chunked rows. It is prime, so the reads do not
// line up with the 3-octet groups, the 4-symbol groups or the 77-octet lines.
const SHORT: usize = 61;

// GNU's default line width, in symbols.
const GNU_WIDTH: usize = 76;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// What GNU coreutils 9.7 `base64` printed for the 256 octet values in order,
// with its default wrapping: four 76-symbol lines and a 40-symbol line.
const GNU_ALL_OCTETS: &[u8] = b"\
AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4
OTo7PD0+P0BBQkNERUZHSElKS0xNTk9QUVJTVFVWV1hZWltcXV5fYGFiY2RlZmdoaWprbG1ub3Bx
cnN0dXZ3eHl6e3x9fn+AgYKDhIWGh4iJiouMjY6PkJGSk5SVlpeYmZqbnJ2en6ChoqOkpaanqKmq
q6ytrq+wsbKztLW2t7i5uru8vb6/wMHCw8TFxsfIycrLzM3Oz9DR0tPU1dbX2Nna29zd3t/g4eLj
5OXm5+jp6uvs7e7v8PHy8/T19vf4+fr7/P3+/w==
";

// What GNU `base64 -w 76` printed for `quantum_line()`: one line.
const GNU_QUANTUM_LINE: &[u8] =
    b"AwoRGB8mLTQ7QklQV15lbHN6gYiPlp2kq7K5wMfO1dzj6vH4/wYNFBsiKTA3PkVMU1phaG92fYSL\n";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/base64/base64.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs base64 in a fresh directory holding `files`, with `args` as its
/// arguments. A name ending in `/` is created as a directory. `read_cap` caps
/// every read at that many octets; `full_stdout` sends stdout to
/// `/dev/full`, so every write to it fails.
fn run(files: &[(&str, &[u8])], args: &[&str], read_cap: Option<usize>, full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        if let Some(name) = name.strip_suffix('/') {
            std::fs::create_dir(dir.path().join(name)).unwrap();
        } else {
            std::fs::write(dir.path().join(name), bytes).unwrap();
        }
    }
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(dir.path().join("stdout")).unwrap()
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(File::create(dir.path().join("stderr")).unwrap());
    if let Some(cap) = read_cap {
        command.env("LD_PRELOAD", short_read_preload(dir.path(), cap));
    }
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn ken run");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken run exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!(
        "base64 {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    Ran {
        code: status.code().expect("base64 exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

// A test-side cap on reads: every `read` transfers at most `cap` octets, so the
// host returns short chunks without any runtime change.
fn short_read_preload(dir: &Path, cap: usize) -> PathBuf {
    let source = dir.join("short_read.c");
    let library = dir.join("libshort_read.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <stddef.h>
#include <sys/types.h>
#include <unistd.h>

ssize_t read(int fd, void *buf, size_t count) {
  static ssize_t (*next)(int, void *, size_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "read");
  return next(fd, buf, count > CAP ? CAP : count);
}
"#,
    )
    .unwrap();
    let status = Command::new("cc")
        .arg(format!("-DCAP={cap}"))
        .args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source)
        .arg("-ldl")
        .status()
        .expect("compile the short-read preload");
    assert!(status.success(), "short-read preload compilation failed");
    library
}

/// RFC 4648 base64 of `bytes` with `=` padding, unwrapped.
fn symbols(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in bytes.chunks(3) {
        let mut word = [0u8; 3];
        word[..group.len()].copy_from_slice(group);
        let value = u32::from(word[0]) << 16 | u32::from(word[1]) << 8 | u32::from(word[2]);
        for i in 0..4 {
            if i <= group.len() {
                out.push(ALPHABET[(value >> (18 - 6 * i) & 63) as usize]);
            } else {
                out.push(b'=');
            }
        }
    }
    out
}

/// What GNU `base64 -w width` prints for `bytes`: lines of `width` symbols,
/// each ended by LF, or for 0 the symbols alone with no LF; nothing for an
/// empty input.
fn encode(bytes: &[u8], width: usize) -> Vec<u8> {
    let text = symbols(bytes);
    if text.is_empty() {
        return text;
    }
    if width == 0 {
        return text;
    }
    let mut out = Vec::new();
    for piece in text.chunks(width) {
        out.extend_from_slice(piece);
        out.push(b'\n');
    }
    out
}

fn all_octets() -> Vec<u8> {
    (0..=255).collect()
}

/// 57 octets, whose encoding is 76 symbols: exactly one default line.
fn quantum_line() -> Vec<u8> {
    (0..57).map(|i| ((i * 7 + 3) % 256) as u8).collect()
}

fn assert_prints(files: &[(&str, &[u8])], args: &[&str], cap: Option<usize>, expected: &[u8]) {
    let ran = run(files, args, cap, false);
    assert_eq!(
        ran.code,
        0,
        "{args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(expected),
        "{args:?}, read cap {cap:?}"
    );
    assert_eq!(ran.stdout, expected, "{args:?}, read cap {cap:?}");
    assert!(ran.stderr.is_empty(), "{args:?}");
}

/// AC-1. Promise class: normative compatibility vector. The four encodings
/// are what GNU `base64` printed for the frame's inputs, and the oracle is
/// asserted to agree with each before the tool is compared. MEASURED: stdout
/// bytes and exit code for each file encoded, and for GNU's output decoded,
/// once with `-d` after the file. CLAIMED: the tool's output is GNU's, byte
/// for byte, both ways. THE GAP: one group or less per file; the alphabet
/// and wrapping are the next tests'.
#[test]
fn named_inputs_encode_and_decode_as_gnu() {
    let named: [(&str, &[u8], &[u8]); 4] = [
        ("man", b"Man", b"TWFu\n"),
        ("ma", b"Ma", b"TWE=\n"),
        ("m", b"M", b"TQ==\n"),
        ("empty", b"", b""),
    ];
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for &(name, plain, gnu) in &named {
        assert_eq!(
            encode(plain, GNU_WIDTH),
            gnu,
            "oracle against GNU for {name}"
        );
        files.push((name.to_string(), plain.to_vec()));
        files.push((format!("{name}.b64"), gnu.to_vec()));
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    for &(name, plain, gnu) in &named {
        assert_prints(&files, &[name], None, gnu);
        let text = format!("{name}.b64");
        if name == "man" {
            assert_prints(&files, &[&text, "-d"], None, plain);
        } else {
            assert_prints(&files, &["-d", &text], None, plain);
        }
    }
}

/// AC-1, the alphabet rows. Promise class: normative compatibility vector;
/// the default-wrapped text is the 349 octets GNU printed. The 256 octets
/// encode to that text with default wrapping and to the oracle's text with
/// `-w 0`, and each text decodes back to the 256 octets; the encoding is
/// asserted to use all 64 symbols. The default-wrapped rows read at most 61
/// octets at a time. MEASURED: stdout bytes against the oracle, asserted
/// equal to GNU's text first. CLAIMED: the tool maps every symbol both ways
/// and the read size does not change the output. THE GAP: the tool's
/// 4096-octet reads are not filled here; files are at most 349 octets.
#[test]
fn all_octets_use_every_symbol_both_ways() {
    let all = all_octets();
    let wrapped = encode(&all, GNU_WIDTH);
    let flat = encode(&all, 0);
    assert_eq!(
        wrapped, GNU_ALL_OCTETS,
        "oracle against GNU for the 256 octets"
    );
    let length = 4 * all.len().div_ceil(3);
    assert_eq!(flat.len(), length, "GNU -w 0 printed no LF");
    assert_eq!(
        wrapped.len(),
        length + length.div_ceil(GNU_WIDTH),
        "one LF per started line"
    );
    let used: BTreeSet<u8> = flat.iter().copied().filter(|&b| b != b'\n').collect();
    let expected: BTreeSet<u8> = ALPHABET.iter().copied().chain([b'=']).collect();
    assert_eq!(
        used, expected,
        "every symbol, and the padding of the last octet"
    );
    let files: [(&str, &[u8]); 3] = [
        ("all.bin", &all),
        ("all.b64", &wrapped),
        ("all0.b64", &flat),
    ];
    assert_prints(&files, &["all.bin"], Some(SHORT), &wrapped);
    assert_prints(&files, &["-w", "0", "all.bin"], None, &flat);
    assert_prints(&files, &["-d", "all.b64"], Some(SHORT), &all);
    assert_prints(&files, &["-d", "all0.b64"], None, &all);
}

/// AC-1, the wrapping rows. Promise class: normative compatibility vector;
/// `TW\nFu\n` is what GNU `base64 -w 2` printed for `Man`, and
/// `GNU_QUANTUM_LINE` what it printed at `-w 76` for 57 octets. A line is broken
/// only before another symbol, so 76 symbols at `-w 76` are one line with
/// one LF, and at `-w 2` they are 38 lines. The `-w2` spelling is the
/// attached form.
#[test]
fn lines_break_only_before_another_symbol() {
    let line = quantum_line();
    assert_eq!(symbols(&line).len(), GNU_WIDTH);
    assert_eq!(
        encode(&line, GNU_WIDTH),
        GNU_QUANTUM_LINE,
        "oracle against GNU"
    );
    let files: [(&str, &[u8]); 2] = [("man", b"Man"), ("q57", &line)];
    assert_eq!(encode(b"Man", 2), b"TW\nFu\n");
    assert_prints(&files, &["-w2", "man"], None, b"TW\nFu\n");
    assert_prints(
        &files,
        &["-w", "76", "q57"],
        None,
        &encode(&line, GNU_WIDTH),
    );
    assert_eq!(encode(&line, GNU_WIDTH).len(), GNU_WIDTH + 1);
    assert_prints(&files, &["-w", "2", "q57"], None, &encode(&line, 2));
    assert_eq!(encode(&line, 2).len(), GNU_WIDTH + GNU_WIDTH / 2);
}

/// AC-1, the decoding rows. Promise class: normative compatibility vector;
/// GNU `base64 -d` printed `Man` for the first and third text and `ManMan`
/// for the second. LF is ignored wherever it falls: absent, doubled between
/// quanta, inside a quantum and at the end.
#[test]
fn decoding_ignores_line_feeds() {
    let files: [(&str, &[u8]); 3] = [
        ("nolf", b"TWFu"),
        ("twolf", b"TWFu\n\nTWFu"),
        ("split", b"TW\nFu\n"),
    ];
    assert_prints(&files, &["-d", "nolf"], None, b"Man");
    assert_prints(&files, &["-d", "twolf"], None, b"ManMan");
    assert_prints(&files, &["-d", "split"], None, b"Man");
}

/// AC-2. Promise class: normative compatibility vector for the exit code, the
/// message and the empty stdout. GNU refused each of the first three texts
/// with exit 1 and `base64: invalid input`, printing `M` for `TW=u` and
/// `TW Fu` and `Ma` for `TWF=` first. GNU decoded the last two and exited 0: `TWE` to `Ma` and
/// `TWE=TWFu` to `MaMan`. The strict decoder refuses each text whole, so the
/// tool prints nothing for any of them. The partial output and the last two
/// rows are the literate file's divergences. `short` is a last group without
/// its padding whose fill bits are clear, so it isolates the unpadded-group
/// refusal; `TWF` would also be refused for its fill bits.
#[test]
fn invalid_input_prints_nothing_and_exits_1() {
    let texts: [(&str, &[u8]); 5] = [
        ("pad_inside", b"TW=u"),
        ("space", b"TW Fu"),
        ("fill_bits", b"TWF="),
        ("short", b"TWE"),
        ("pad_midstream", b"TWE=TWFu"),
    ];
    for (name, _) in texts {
        let ran = run(&texts, &["-d", name], None, false);
        assert_eq!(ran.code, 1, "{name}");
        assert!(ran.stdout.is_empty(), "{name}");
        assert_eq!(ran.stderr, b"base64: invalid input\n", "{name}");
    }
}

/// AC-2. Promise class: normative compatibility vector. The four file messages are what GNU `base64` printed, with exit
/// 1: a missing name bare or quoted as GNU quotes it, a directory as a read
/// error, and a name of 256 octets, whose errno `IOError` does not name. A
/// failed stdout write prints GNU's message and exits 1, as GNU does.
#[test]
fn files_and_writes_have_their_codes() {
    let long = "n".repeat(256);
    let files: [(&str, &[u8]); 3] = [("man", b"Man"), ("ma", b"Ma"), ("dir/", b"")];
    for (args, message) in [
        (&["nope"][..], "base64: nope: No such file or directory\n"),
        (&["nope:x"], "base64: 'nope:x': No such file or directory\n"),
        (&["-d", "dir"], "base64: read error: Is a directory\n"),
        (&[&long], &format!("base64: {long}: File name too long\n")),
    ] {
        let ran = run(&files, args, None, false);
        assert_eq!(ran.code, 1, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(String::from_utf8_lossy(&ran.stderr), message);
    }

    let full = run(&files, &["man"], None, true);
    assert_eq!(full.code, 1, "{:?}", String::from_utf8_lossy(&full.stderr));
    assert_eq!(
        full.stderr,
        b"base64: write error: No space left on device\n"
    );
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: normative compatibility vector. MEASURED: output,
/// message and exit code for each way to write an option, a COLS and an operand. CLAIMED: the tool
/// reads its arguments as GNU does. THE GAP: what `-i` does, which the tool lacks.
#[test]
fn options_match_gnu() {
    let rows = vec![
        of("", ""),
        of("-", ""),
        of("- -", "").misuses("extra operand '-'"),
        of("man -", "").misuses("extra operand '-'"),
        of("man ma", "").misuses("extra operand 'ma'"),
        of("man ma man", "").misuses("extra operand 'ma'"),
        of("man ma -w x", "").reports(&["invalid wrap size: 'x'"]),
        of("man ma -x", "").misuses("invalid option -- 'x'"),
        of("-- man", "TWFu\n"),
        of("-- -d", "TWFu\n"),
        of("man -- -d", "").misuses("extra operand '-d'"),
        of("--", ""),
        of("--wrap=2 man", "TW\nFu\n"),
        of("--wrap 2 man", "TW\nFu\n"),
        of("--w=2 man", "TW\nFu\n"),
        of("-w 2 -w 3 man", "TWF\nu\n"),
        of("-w man", "").reports(&["invalid wrap size: 'man'"]),
        of("man -w", "").misuses("option requires an argument -- 'w'"),
        of("--wrap", "").misuses("option '--wrap' requires an argument"),
        of("--wrap= man", "").reports(&["invalid wrap size: ''"]),
        of("-w x man", "").reports(&["invalid wrap size: 'x'"]),
        of("-w -1 man", "").reports(&["invalid wrap size: '-1'"]),
        of("-w -0 man", "TWFu"),
        of("-w +5 man", "TWFu\n"),
        row(&["-w", "", "man"], "").reports(&["invalid wrap size: ''"]),
        row(&["-w", " 5", "man"], "TWFu\n"),
        row(&["-w", "5 ", "man"], "").reports(&["invalid wrap size: '5 '"]),
        of("-w 010 man", "TWFu\n"),
        of("-w 5k man", "").reports(&["invalid wrap size: '5k'"]),
        of("-w 9223372036854775807 man", "TWFu\n"),
        of("-w 9223372036854775808 man", "TWFu"),
        of("--decode enc", "Man"),
        of("--d enc", "Man"),
        of("enc -d", "Man"),
        of("-d -d enc", "Man"),
        of("-dw2 enc", "Man"),
        of("-dw enc", "").reports(&["invalid wrap size: 'enc'"]),
        of("-d enc -w x", "").reports(&["invalid wrap size: 'x'"]),
        of("-d -w 5 enc", "Man"),
        of("--decode=3 enc", "").misuses("option '--decode' doesn't allow an argument"),
        of("-x", "").misuses("invalid option -- 'x'"),
        of("-dx enc", "").misuses("invalid option -- 'x'"),
        of("-w5x man", "").reports(&["invalid wrap size: '5x'"]),
        of("--nope", "").misuses("unrecognized option '--nope'"),
        of("--wrapper=3 man", "").misuses("unrecognized option '--wrapper=3'"),
        of("--version=3", "").misuses("option '--version' doesn't allow an argument"),
        of("--he=", "").misuses("option '--help' doesn't allow an argument"),
        of("-x -w y", "").misuses("invalid option -- 'x'"),
        of("-w y -x", "").reports(&["invalid wrap size: 'y'"]),
        row(&[""], "").reports(&["'': No such file or directory"]),
        of("nope/x", "").reports(&["nope/x: No such file or directory"]),
        of("man/x", "").reports(&["man/x: Not a directory"]),
        of(". man", "").misuses("extra operand 'man'"),
        row(&["ma", "a b"], "").misuses("extra operand 'a b'"),
        of("man -d", "").posix().misuses("extra operand '-d'"),
        of("-d enc", "Man").posix(),
        of("-- man", "TWFu\n").posix(),
    ];
    check_rows("options_match_gnu", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: normative compatibility vector. MEASURED: output,
/// message and exit code with standard input, with what cannot be read, written or closed. CLAIMED:
/// the tool takes its input as GNU does. THE GAP: before the message on invalid input GNU prints
/// what came before the bad symbol, and `bad` has nothing there.
#[test]
fn inputs_and_failures_match_gnu() {
    let mut unclosed = of("man", "TWFu\n").reports(&["man: Input/output error"]);
    unclosed.closes_fail = true;
    let mut unclosed_full = of("man", "")
        .into_full()
        .reports(&["man: Input/output error", "write error"]);
    unclosed_full.closes_fail = true;
    let mut invalid = of("-d bad", "").reports(&["invalid input"]);
    invalid.closes_fail = true;
    let rows = vec![
        of("", "TWFu\n").with_in("Man"),
        of("-", "TWFu\n").with_in("Man"),
        of("-d", "Man").with_in("TWFu\n"),
        of("-d -", "Man").with_in("TWFu\n"),
        of("d", "").reports(&["read error: Is a directory"]),
        of("-d d", "").reports(&["read error: Is a directory"]),
        of("", "")
            .reads(Folder)
            .reports(&["read error: Is a directory"]),
        of("-d -", "")
            .reads(Folder)
            .reports(&["read error: Is a directory"]),
        of("nope", "").reports(&["nope: No such file or directory"]),
        of("man", "")
            .into_full()
            .reports(&["write error: No space left on device"]),
        of("e", "").into_full(),
        of("-d enc", "")
            .into_full()
            .reports(&["write error: No space left on device"]),
        of("nope", "")
            .into_full()
            .reports(&["nope: No such file or directory"]),
        of("d", "")
            .into_full()
            .reports(&["read error: Is a directory"]),
        unclosed,
        unclosed_full,
        invalid,
    ];
    check_rows("inputs_and_failures_match_gnu", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: transition sentinel for the divergences in the
/// tool's text. GNU skips what is no symbol with `-i`. A row retires when the tool has the
/// option.
#[test]
fn each_divergence_is_as_stated() {
    let rows = vec![
        of("-i man", "").misuses("invalid option -- 'i'"),
        of("--ignore-garbage man", "").misuses("unrecognized option '--ignore-garbage'"),
        of("--=3", "").misuses(
            "option '--=3' is ambiguous; possibilities: '--decode' '--wrap' '--help' '--version'",
        ),
    ];
    check_rows("each_divergence_is_as_stated", rows);
}

/// Promise class: normative compatibility vector for the tool's own texts. GNU prints others.
#[test]
fn help_and_version_print_the_tools_own_text() {
    let help = "\
usage: base64 [OPTION]... [FILE]
Encode FILE as base64, or decode it.
With no FILE, or if FILE is -, read standard input.

  -d, --decode     decode
  -w, --wrap=COLS  lines of COLS symbols, not 76; 0 for one line
      --help       print this text
      --version    print the tool's name
";
    let rows = vec![
        of("--help", help),
        of("nope --he x", help),
        of("--version", "base64 (Ken examples)\n"),
        of("--vers --nope", "base64 (Ken examples)\n"),
    ];
    check_rows("help_and_version_print_the_tools_own_text", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: transition sentinel for the divergences in the
/// tool's text. GNU ends by SIGPIPE when the reader has gone, and prints
/// `Bad file descriptor` for a closed stream. A row retires when `ken` leaves SIGPIPE alone or the
/// host reports a closed stream.
#[test]
fn closed_streams_end_as_stated() {
    let quiet = |output: &[u8]| (Some(0), output.to_vec(), String::new());
    std::thread::scope(|scope| {
        let input = scope.spawn(|| ken_run("", "<&-"));
        assert_eq!(ken_run("man", ">&-"), quiet(b""), "closed output");
        assert_eq!(input.join().unwrap(), quiet(b""), "closed input");
    });
    let mut gone = of("man", "").reports(&[]);
    gone.stdout_is = Stdout::Gone;
    check_rows("closed_streams_end_as_stated", vec![gone]);
}
