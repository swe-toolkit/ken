//! APP-COREUTILS-BASE32: `examples/base32/base32.ken.md` on a real host,
//! through `ken run`.
//!
//! The expected text comes from two independent sources: `encode`, a Rust
//! reading of RFC 4648 base32 with GNU's line wrapping that does not use the
//! Ken package, and the constants GNU coreutils 9.7 `base32` printed for the
//! frame's named inputs. Each named row asserts both. The harness is the
//! base64 test's.
#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[path = "support/stream_rows.rs"]
mod stream_rows;
use stream_rows::{check_rows, ken_run, of, row, Folder, Stdout};

const TOOL: &str = "base32";

/// The folder of the rows in tables. `in` holds what standard input gives.
fn fill(dir: &Path) {
    let files: [(&str, &[u8]); 6] = [
        ("man", b"Man"),
        ("bad", b"!"),
        ("ma", b"Ma"),
        ("e", b""),
        ("enc", b"JVQW4===\n"),
        ("-d", b"Man"),
    ];
    for (name, contents) in files {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    std::fs::create_dir(dir.join("d")).unwrap();
}

// A run took about 52 s locally, one run at a time: checking the
// Protocol.Encoding.Base32 import closure is most of it, before any byte is
// read. The test binary runs its tests on parallel threads, which slows each
// run; about seven times the solo time absorbs that and a shared CI runner.
const RUN: Duration = Duration::from_secs(360);

// The short-read cap for the chunked rows. It is prime, so the reads do not
// line up with the 5-octet groups, the 8-symbol groups or the 77-octet lines.
const SHORT: usize = 61;

// GNU's default line width, in symbols.
const GNU_WIDTH: usize = 76;

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

// What GNU coreutils 9.7 `base32` printed for the 256 octet values in order,
// with its default wrapping: five 76-symbol lines and a 36-symbol line.
const GNU_ALL_OCTETS: &[u8] = b"\
AAAQEAYEAUDAOCAJBIFQYDIOB4IBCEQTCQKRMFYYDENBWHA5DYPSAIJCEMSCKJRHFAUSUKZMFUXC
6MBRGIZTINJWG44DSOR3HQ6T4P2AIFBEGRCFIZDUQSKKJNGE2TSPKBIVEU2UKVLFOWCZLJNVYXK6
L5QGCYTDMRSWMZ3INFVGW3DNNZXXA4LSON2HK5TXPB4XU634PV7H7AEBQKBYJBMGQ6EITCULRSGY
5D4QSGJJHFEVS2LZRGM2TOOJ3HU7UCQ2FI5EUWTKPKFJVKV2ZLNOV6YLDMVTWS23NN5YXG5LXPF5
X274BQOCYPCMLRWHZDE4VS6MZXHM7UGR2LJ5JVOW27MNTWW33TO55X7A4HROHZHF43T6R2PK5PWO
33XP6DY7F47U6X3PP6HZ7L57Z7P674======
";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/base32/base32.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs base32 in a fresh directory holding `files`, with `args` as its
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
        "base32 {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    Ran {
        code: status.code().expect("base32 exited with a code"),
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

/// RFC 4648 base32 of `bytes` with `=` padding, unwrapped.
fn symbols(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in bytes.chunks(5) {
        let mut word = [0u8; 5];
        word[..group.len()].copy_from_slice(group);
        let value = word.iter().fold(0u64, |acc, &b| acc << 8 | u64::from(b));
        let used = (group.len() * 8).div_ceil(5);
        for i in 0..8 {
            if i < used {
                out.push(ALPHABET[(value >> (35 - 5 * i) & 31) as usize]);
            } else {
                out.push(b'=');
            }
        }
    }
    out
}

/// What GNU `base32 -w width` prints for `bytes`: lines of `width` symbols,
/// each ended by LF, or for 0 the symbols alone with no LF; nothing for an
/// empty input.
fn encode(bytes: &[u8], width: usize) -> Vec<u8> {
    let text = symbols(bytes);
    if text.is_empty() || width == 0 {
        return text;
    }
    let mut out = Vec::new();
    for piece in text.chunks(width) {
        out.extend_from_slice(piece);
        out.push(b'\n');
    }
    out
}

fn line_lengths(text: &[u8]) -> Vec<usize> {
    text.split(|&b| b == b'\n').map(<[u8]>::len).collect()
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

/// AC-1. Promise class: normative compatibility vector. The six encodings
/// are what GNU `base32` printed for the frame's inputs, and the oracle is
/// asserted to agree with each before the tool is compared. MEASURED: stdout
/// bytes and exit code for each file encoded, and for GNU's output decoded,
/// once with `-d` after the file. CLAIMED: the tool's output is GNU's, byte
/// for byte, both ways, for every length of a last group and for the empty
/// file. THE GAP: one or two groups per file; the alphabet and wrapping are
/// the next tests'.
#[test]
fn named_inputs_encode_and_decode_as_gnu() {
    let named: [(&str, &[u8], &[u8]); 7] = [
        ("f", b"f", b"MY======\n"),
        ("fo", b"fo", b"MZXQ====\n"),
        ("foo", b"foo", b"MZXW6===\n"),
        ("foob", b"foob", b"MZXW6YQ=\n"),
        ("fooba", b"fooba", b"MZXW6YTB\n"),
        ("foobar", b"foobar", b"MZXW6YTBOI======\n"),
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
        files.push((format!("{name}.b32"), gnu.to_vec()));
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    for &(name, plain, gnu) in &named {
        assert_prints(&files, &[name], None, gnu);
        let text = format!("{name}.b32");
        if name == "foobar" {
            assert_prints(&files, &[&text, "-d"], None, plain);
        } else {
            assert_prints(&files, &["-d", &text], None, plain);
        }
    }
}

/// AC-1, the alphabet rows. Promise class: normative compatibility vector;
/// the default-wrapped text is the 422 octets GNU printed, lines of 76 x 5
/// then 36. The 256 octets encode to that text with default wrapping and to
/// the oracle's text with `-w 0`, and each text decodes back to the 256
/// octets; the encoding is asserted to use all 32 symbols. The
/// default-wrapped rows read at most 61 octets at a time. MEASURED: stdout
/// bytes against the oracle, asserted equal to GNU's text first. CLAIMED:
/// the tool maps every symbol both ways and the read size does not change
/// the output. THE GAP: the tool's 4096-octet reads are not filled here;
/// files are at most 422 octets.
#[test]
fn all_octets_use_every_symbol_both_ways() {
    let all: Vec<u8> = (0..=255).collect();
    let wrapped = encode(&all, GNU_WIDTH);
    let flat = encode(&all, 0);
    assert_eq!(
        wrapped, GNU_ALL_OCTETS,
        "oracle against GNU for the 256 octets"
    );
    assert_eq!(line_lengths(&wrapped), [76, 76, 76, 76, 76, 36, 0]);
    let length = 8 * all.len().div_ceil(5);
    assert_eq!(flat.len(), length, "GNU -w 0 printed no LF");
    let used: BTreeSet<u8> = flat.iter().copied().collect();
    let expected: BTreeSet<u8> = ALPHABET.iter().copied().chain([b'=']).collect();
    assert_eq!(
        used, expected,
        "every symbol, and the padding of the last octet"
    );
    let files: [(&str, &[u8]); 3] = [
        ("all.bin", &all),
        ("all.b32", &wrapped),
        ("all0.b32", &flat),
    ];
    assert_prints(&files, &["all.bin"], Some(SHORT), &wrapped);
    assert_prints(&files, &["-w", "0", "all.bin"], None, &flat);
    assert_prints(&files, &["-d", "all.b32"], Some(SHORT), &all);
    assert_prints(&files, &["-d", "all0.b32"], None, &all);
}

/// AC-1, the wrapping rows. Promise class: normative compatibility vector;
/// each expected text is what GNU `base32` printed. 100 zero octets wrap at
/// 76 across group boundaries into lines of 76, 76 and 8, and `-w 0` prints
/// them as one line with no LF. A line is broken only before another symbol,
/// so `foobar` at `-w8` (the attached form) is two full lines with one LF
/// each, and `foob` at `-w 2` is four lines.
#[test]
fn lines_break_only_before_another_symbol() {
    let zeros = [0u8; 100];
    let default = encode(&zeros, GNU_WIDTH);
    assert_eq!(line_lengths(&default), [76, 76, 8, 0], "GNU's line lengths");
    assert_eq!(encode(b"foobar", 8), b"MZXW6YTB\nOI======\n");
    assert_eq!(encode(b"foob", 2), b"MZ\nXW\n6Y\nQ=\n");
    let files: [(&str, &[u8]); 3] = [("z100", &zeros), ("foobar", b"foobar"), ("foob", b"foob")];
    assert_prints(&files, &["z100"], None, &default);
    assert_prints(&files, &["-w", "0", "z100"], None, &encode(&zeros, 0));
    assert!(
        !encode(&zeros, 0).contains(&b'\n'),
        "GNU -w 0 printed no LF"
    );
    assert_prints(&files, &["-w8", "foobar"], None, b"MZXW6YTB\nOI======\n");
    assert_prints(&files, &["-w", "2", "foob"], None, b"MZ\nXW\n6Y\nQ=\n");
}

/// AC-1, the decoding rows. Promise class: normative compatibility vector;
/// GNU `base32 -d` printed `foob` for the first two texts and `foobar` for
/// the third. LF is ignored wherever it falls: at the end, inside a group and
/// doubled between groups.
#[test]
fn decoding_ignores_line_feeds() {
    let files: [(&str, &[u8]); 3] = [
        ("trailing", b"MZXW6YQ=\n"),
        ("split", b"MZXW\n6YQ="),
        ("twolf", b"MZXW6YTB\n\nOI======"),
    ];
    assert_prints(&files, &["-d", "trailing"], None, b"foob");
    assert_prints(&files, &["-d", "split"], None, b"foob");
    assert_prints(&files, &["-d", "twolf"], None, b"foobar");
}

/// AC-2. Promise class: normative compatibility vector for the exit code, the
/// message and the empty stdout. GNU refused each of the first five texts
/// with exit 1 and `base32: invalid input`, printing `foob`, nothing, `fo`,
/// `f` and `foo` first. GNU decoded the last three and exited 0: `MZXW6YQ` to
/// `foob` and the two mid-stream paddings to `foobfoob`. The strict decoder
/// refuses each text whole, so the tool prints nothing for any of them. The
/// partial output and the last three rows are the literate file's
/// divergences. `unpadded` has clear fill bits, so it isolates the
/// unpadded-group refusal.
#[test]
fn invalid_input_prints_nothing_and_exits_1() {
    let texts: [(&str, &[u8]); 8] = [
        ("fill_bits", b"MZXW6YR="),
        ("lowercase", b"mzxw6yq="),
        ("space", b"MZXW 6YQ="),
        ("pad_inside", b"MZ=W6YQ="),
        ("digit_1", b"MZXW61Q="),
        ("unpadded", b"MZXW6YQ"),
        ("pad_midstream", b"MZXW6YQ=MZXW6YQ="),
        ("pad_midstream_lf", b"MZXW6YQ=\nMZXW6YQ="),
    ];
    for (name, _) in texts {
        let ran = run(&texts, &["-d", name], None, false);
        assert_eq!(ran.code, 1, "{name}");
        assert!(ran.stdout.is_empty(), "{name}");
        assert_eq!(ran.stderr, b"base32: invalid input\n", "{name}");
    }
}

/// AC-2. Promise class: normative compatibility vector. The four file messages are what GNU
/// `base32` printed, with exit 1: a missing name bare or quoted as GNU
/// quotes it, a directory as a read error, and a name of 256 octets, whose
/// errno `IOError` does not name. A failed stdout write prints GNU's message
/// and exits 1, as GNU does.
#[test]
fn files_and_writes_have_their_codes() {
    let long = "n".repeat(256);
    let files: [(&str, &[u8]); 3] = [("foo", b"foo"), ("bar", b"bar"), ("dir/", b"")];
    for (args, message) in [
        (&["nope"][..], "base32: nope: No such file or directory\n"),
        (&["nope:x"], "base32: 'nope:x': No such file or directory\n"),
        (&["-d", "dir"], "base32: read error: Is a directory\n"),
        (&[&long], &format!("base32: {long}: File name too long\n")),
    ] {
        let ran = run(&files, args, None, false);
        assert_eq!(ran.code, 1, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(String::from_utf8_lossy(&ran.stderr), message);
    }

    let full = run(&files, &["foo"], None, true);
    assert_eq!(full.code, 1, "{:?}", String::from_utf8_lossy(&full.stderr));
    assert_eq!(
        full.stderr,
        b"base32: write error: No space left on device\n"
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
        of("-- man", "JVQW4===\n"),
        of("-- -d", "JVQW4===\n"),
        of("man -- -d", "").misuses("extra operand '-d'"),
        of("--", ""),
        of("--wrap=2 man", "JV\nQW\n4=\n==\n"),
        of("--wrap 2 man", "JV\nQW\n4=\n==\n"),
        of("--w=2 man", "JV\nQW\n4=\n==\n"),
        of("-w 2 -w 3 man", "JVQ\nW4=\n==\n"),
        of("-w man", "").reports(&["invalid wrap size: 'man'"]),
        of("man -w", "").misuses("option requires an argument -- 'w'"),
        of("--wrap", "").misuses("option '--wrap' requires an argument"),
        of("--wrap= man", "").reports(&["invalid wrap size: ''"]),
        of("-w x man", "").reports(&["invalid wrap size: 'x'"]),
        of("-w -1 man", "").reports(&["invalid wrap size: '-1'"]),
        of("-w -0 man", "JVQW4==="),
        of("-w +5 man", "JVQW4\n===\n"),
        row(&["-w", "", "man"], "").reports(&["invalid wrap size: ''"]),
        row(&["-w", " 5", "man"], "JVQW4\n===\n"),
        row(&["-w", "5 ", "man"], "").reports(&["invalid wrap size: '5 '"]),
        of("-w 010 man", "JVQW4===\n"),
        of("-w 5k man", "").reports(&["invalid wrap size: '5k'"]),
        of("-w 9223372036854775807 man", "JVQW4===\n"),
        of("-w 9223372036854775808 man", "JVQW4==="),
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
        of("-- man", "JVQW4===\n").posix(),
    ];
    check_rows("options_match_gnu", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: normative compatibility vector. MEASURED: output,
/// message and exit code with standard input, with what cannot be read, written or closed. CLAIMED:
/// the tool takes its input as GNU does. THE GAP: before the message on invalid input GNU prints
/// what came before the bad symbol, and `bad` has nothing there.
#[test]
fn inputs_and_failures_match_gnu() {
    let mut unclosed = of("man", "JVQW4===\n").reports(&["man: Input/output error"]);
    unclosed.closes_fail = true;
    let mut unclosed_full = of("man", "")
        .into_full()
        .reports(&["man: Input/output error", "write error"]);
    unclosed_full.closes_fail = true;
    let mut invalid = of("-d bad", "").reports(&["invalid input"]);
    invalid.closes_fail = true;
    let rows = vec![
        of("", "JVQW4===\n").with_in("Man"),
        of("-", "JVQW4===\n").with_in("Man"),
        of("-d", "Man").with_in("JVQW4===\n"),
        of("-d -", "Man").with_in("JVQW4===\n"),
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
usage: base32 [OPTION]... [FILE]
Encode FILE as base32, or decode it.
With no FILE, or if FILE is -, read standard input.

  -d, --decode     decode
  -w, --wrap=COLS  lines of COLS symbols, not 76; 0 for one line
      --help       print this text
      --version    print the tool's name
";
    let rows = vec![
        of("--help", help),
        of("nope --he x", help),
        of("--version", "base32 (Ken examples)\n"),
        of("--vers --nope", "base32 (Ken examples)\n"),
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
