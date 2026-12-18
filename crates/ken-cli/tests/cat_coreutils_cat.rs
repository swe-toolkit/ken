//! APP-COREUTILS-CAT: `examples/cat/cat.ken` on a real host, through
//! `ken run`.
//!
//! Every expected stdout is a constant recorded from GNU coreutils 9.7 `cat`
//! with `LC_ALL=C` on the same argv and bytes, not computed from the Ken
//! package the tool calls. Exit codes, and the stderr of every refused or
//! failed run, are the head scheme's and the tool's own; GNU's differ, as the
//! README records.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took 7 to 17 s locally, checking
// included. Five times that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in cat.ken.
const CHUNK: usize = 4096;

const USAGE: &[u8] = b"usage: cat [-AvTEetu] FILE...\n";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cat/cat.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs cat in a fresh directory holding `files` and the empty directories
/// `dirs`, with `args` as its argv. `full_stdout` sends stdout to
/// `/dev/full`, so every write to it fails.
fn run(files: &[(&str, &[u8])], dirs: &[&str], args: &[&str], full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    for name in dirs {
        std::fs::create_dir(dir.path().join(name)).unwrap();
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
    eprintln!("cat {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("cat exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

/// Runs one row and asserts a successful exit, exactly `expected` on stdout,
/// and nothing on stderr.
fn prints(files: &[(&str, &[u8])], args: &[&str], expected: &[u8]) {
    let ran = run(files, &[], args, false);
    assert_eq!(
        ran.code,
        0,
        "{args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        ran.stdout,
        expected,
        "{args:?}: {:?}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert!(ran.stderr.is_empty(), "{args:?}");
}

/// The options of each RENDERINGS constant, in order.
const MODES: [&[&str]; 7] = [&[], &["-v"], &["-T"], &["-E"], &["-A"], &["-e"], &["-t"]];

/// Runs `cat MODE input` for every MODES entry on a file holding `bytes`,
/// and compares stdout with the matching GNU constant.
fn renders_in_every_mode(bytes: &[u8], renderings: [&[u8]; 7]) {
    for (mode, expected) in MODES.iter().zip(renderings) {
        let mut args = mode.to_vec();
        args.push("input");
        prints(&[("input", bytes)], &args, expected);
    }
}

/// HT, a CRLF, a bare CR before a letter, and a CR before a CRLF.
const TEXT: &[u8] = b"a\tb\r\nbare\rcr\r\r\nend\n";

/// No final LF; the file ends in a CR, which -E holds until the end.
const NO_FINAL_LF: &[u8] = b"one\ntwo\r";

// GNU `cat` on each input, one constant per MODES entry.

const ALL_OCTETS_RENDERINGS: [&[u8]; 7] = [
    b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\t\n\
      \x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\
      \x1d\x1e\x1f !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWX\
      YZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\x7f\x80\x81\x82\x83\x84\x85\
      \x86\x87\x88\x89\x8a\x8b\x8c\x8d\x8e\x8f\x90\x91\x92\x93\x94\x95\x96\
      \x97\x98\x99\x9a\x9b\x9c\x9d\x9e\x9f\xa0\xa1\xa2\xa3\xa4\xa5\xa6\xa7\
      \xa8\xa9\xaa\xab\xac\xad\xae\xaf\xb0\xb1\xb2\xb3\xb4\xb5\xb6\xb7\xb8\
      \xb9\xba\xbb\xbc\xbd\xbe\xbf\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\
      \xca\xcb\xcc\xcd\xce\xcf\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\
      \xdb\xdc\xdd\xde\xdf\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\
      \xec\xed\xee\xef\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\
      \xfd\xfe\xff",
    b"^@^A^B^C^D^E^F^G^H\t\n^K^L^M^N^O^P^Q^R^S^T^U^V^W^X^Y^Z^[^\\^]^^^_ !\
      \"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcde\
      fghijklmnopqrstuvwxyz{|}~^?M-^@M-^AM-^BM-^CM-^DM-^EM-^FM-^GM-^HM-^IM-^\
      JM-^KM-^LM-^MM-^NM-^OM-^PM-^QM-^RM-^SM-^TM-^UM-^VM-^WM-^XM-^YM-^ZM-^[M\
      -^\\M-^]M-^^M-^_M- M-!M-\"M-#M-$M-%M-&M-'M-(M-)M-*M-+M-,M--M-.M-/M-0M-\
      1M-2M-3M-4M-5M-6M-7M-8M-9M-:M-;M-<M-=M->M-?M-@M-AM-BM-CM-DM-EM-FM-GM-H\
      M-IM-JM-KM-LM-MM-NM-OM-PM-QM-RM-SM-TM-UM-VM-WM-XM-YM-ZM-[M-\\M-]M-^M-_\
      M-`M-aM-bM-cM-dM-eM-fM-gM-hM-iM-jM-kM-lM-mM-nM-oM-pM-qM-rM-sM-tM-uM-vM\
      -wM-xM-yM-zM-{M-|M-}M-~M-^?",
    b"\x00\x01\x02\x03\x04\x05\x06\x07\x08^I\n\
      \x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\
      \x1d\x1e\x1f !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWX\
      YZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\x7f\x80\x81\x82\x83\x84\x85\
      \x86\x87\x88\x89\x8a\x8b\x8c\x8d\x8e\x8f\x90\x91\x92\x93\x94\x95\x96\
      \x97\x98\x99\x9a\x9b\x9c\x9d\x9e\x9f\xa0\xa1\xa2\xa3\xa4\xa5\xa6\xa7\
      \xa8\xa9\xaa\xab\xac\xad\xae\xaf\xb0\xb1\xb2\xb3\xb4\xb5\xb6\xb7\xb8\
      \xb9\xba\xbb\xbc\xbd\xbe\xbf\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\
      \xca\xcb\xcc\xcd\xce\xcf\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\
      \xdb\xdc\xdd\xde\xdf\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\
      \xec\xed\xee\xef\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\
      \xfd\xfe\xff",
    b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\t$\n\
      \x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\
      \x1d\x1e\x1f !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWX\
      YZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\x7f\x80\x81\x82\x83\x84\x85\
      \x86\x87\x88\x89\x8a\x8b\x8c\x8d\x8e\x8f\x90\x91\x92\x93\x94\x95\x96\
      \x97\x98\x99\x9a\x9b\x9c\x9d\x9e\x9f\xa0\xa1\xa2\xa3\xa4\xa5\xa6\xa7\
      \xa8\xa9\xaa\xab\xac\xad\xae\xaf\xb0\xb1\xb2\xb3\xb4\xb5\xb6\xb7\xb8\
      \xb9\xba\xbb\xbc\xbd\xbe\xbf\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\
      \xca\xcb\xcc\xcd\xce\xcf\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\
      \xdb\xdc\xdd\xde\xdf\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\
      \xec\xed\xee\xef\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\
      \xfd\xfe\xff",
    b"^@^A^B^C^D^E^F^G^H^I$\n^K^L^M^N^O^P^Q^R^S^T^U^V^W^X^Y^Z^[^\\^]^^^_ !\
      \"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcde\
      fghijklmnopqrstuvwxyz{|}~^?M-^@M-^AM-^BM-^CM-^DM-^EM-^FM-^GM-^HM-^IM-^\
      JM-^KM-^LM-^MM-^NM-^OM-^PM-^QM-^RM-^SM-^TM-^UM-^VM-^WM-^XM-^YM-^ZM-^[M\
      -^\\M-^]M-^^M-^_M- M-!M-\"M-#M-$M-%M-&M-'M-(M-)M-*M-+M-,M--M-.M-/M-0M-\
      1M-2M-3M-4M-5M-6M-7M-8M-9M-:M-;M-<M-=M->M-?M-@M-AM-BM-CM-DM-EM-FM-GM-H\
      M-IM-JM-KM-LM-MM-NM-OM-PM-QM-RM-SM-TM-UM-VM-WM-XM-YM-ZM-[M-\\M-]M-^M-_\
      M-`M-aM-bM-cM-dM-eM-fM-gM-hM-iM-jM-kM-lM-mM-nM-oM-pM-qM-rM-sM-tM-uM-vM\
      -wM-xM-yM-zM-{M-|M-}M-~M-^?",
    b"^@^A^B^C^D^E^F^G^H\t$\n^K^L^M^N^O^P^Q^R^S^T^U^V^W^X^Y^Z^[^\\^]^^^_ !\
      \"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcde\
      fghijklmnopqrstuvwxyz{|}~^?M-^@M-^AM-^BM-^CM-^DM-^EM-^FM-^GM-^HM-^IM-^\
      JM-^KM-^LM-^MM-^NM-^OM-^PM-^QM-^RM-^SM-^TM-^UM-^VM-^WM-^XM-^YM-^ZM-^[M\
      -^\\M-^]M-^^M-^_M- M-!M-\"M-#M-$M-%M-&M-'M-(M-)M-*M-+M-,M--M-.M-/M-0M-\
      1M-2M-3M-4M-5M-6M-7M-8M-9M-:M-;M-<M-=M->M-?M-@M-AM-BM-CM-DM-EM-FM-GM-H\
      M-IM-JM-KM-LM-MM-NM-OM-PM-QM-RM-SM-TM-UM-VM-WM-XM-YM-ZM-[M-\\M-]M-^M-_\
      M-`M-aM-bM-cM-dM-eM-fM-gM-hM-iM-jM-kM-lM-mM-nM-oM-pM-qM-rM-sM-tM-uM-vM\
      -wM-xM-yM-zM-{M-|M-}M-~M-^?",
    b"^@^A^B^C^D^E^F^G^H^I\n^K^L^M^N^O^P^Q^R^S^T^U^V^W^X^Y^Z^[^\\^]^^^_ !\
      \"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcde\
      fghijklmnopqrstuvwxyz{|}~^?M-^@M-^AM-^BM-^CM-^DM-^EM-^FM-^GM-^HM-^IM-^\
      JM-^KM-^LM-^MM-^NM-^OM-^PM-^QM-^RM-^SM-^TM-^UM-^VM-^WM-^XM-^YM-^ZM-^[M\
      -^\\M-^]M-^^M-^_M- M-!M-\"M-#M-$M-%M-&M-'M-(M-)M-*M-+M-,M--M-.M-/M-0M-\
      1M-2M-3M-4M-5M-6M-7M-8M-9M-:M-;M-<M-=M->M-?M-@M-AM-BM-CM-DM-EM-FM-GM-H\
      M-IM-JM-KM-LM-MM-NM-OM-PM-QM-RM-SM-TM-UM-VM-WM-XM-YM-ZM-[M-\\M-]M-^M-_\
      M-`M-aM-bM-cM-dM-eM-fM-gM-hM-iM-jM-kM-lM-mM-nM-oM-pM-qM-rM-sM-tM-uM-vM\
      -wM-xM-yM-zM-{M-|M-}M-~M-^?",
];

const TEXT_RENDERINGS: [&[u8]; 7] = [
    b"a\tb\r\nbare\rcr\r\r\nend\n",
    b"a\tb^M\nbare^Mcr^M^M\nend\n",
    b"a^Ib\r\nbare\rcr\r\r\nend\n",
    b"a\tb^M$\nbare\rcr\r^M$\nend$\n\
      ",
    b"a^Ib^M$\nbare^Mcr^M^M$\nend$\n\
      ",
    b"a\tb^M$\nbare^Mcr^M^M$\nend$\n\
      ",
    b"a^Ib^M\nbare^Mcr^M^M\nend\n",
];

const EMPTY_RENDERINGS: [&[u8]; 7] = [b"", b"", b"", b"", b"", b"", b""];

const NO_FINAL_LF_RENDERINGS: [&[u8]; 7] = [
    b"one\ntwo\r",
    b"one\ntwo^M",
    b"one\ntwo\r",
    b"one$\ntwo\r",
    b"one$\ntwo^M",
    b"one$\ntwo^M",
    b"one\ntwo^M",
];
#[test]
fn all_256_octets_render_as_gnu_does() {
    let octets: Vec<u8> = (0..=255).collect();
    renders_in_every_mode(&octets, ALL_OCTETS_RENDERINGS);
}

#[test]
fn a_text_file_with_tab_crlf_and_bare_cr_renders_as_gnu_does() {
    renders_in_every_mode(TEXT, TEXT_RENDERINGS);
}

#[test]
fn an_empty_file_renders_as_gnu_does() {
    renders_in_every_mode(b"", EMPTY_RENDERINGS);
}

#[test]
fn a_file_without_a_final_lf_renders_as_gnu_does() {
    renders_in_every_mode(NO_FINAL_LF, NO_FINAL_LF_RENDERINGS);
}

/// §85 §3's example: a CR that ends one file and an LF that starts the next
/// are a CRLF, shown as `^M$` under -E.
#[test]
fn a_held_cr_crosses_a_file_boundary() {
    prints(
        &[("a", b"a\r"), ("b", b"\nb\n")],
        &["-E", "a", "b"],
        b"a^M$\nb$\n",
    );
}

/// A CR at octet 4096, the last of the first read, and an LF at octet 4097,
/// the first of the second, are a CRLF under -E.
#[test]
fn a_held_cr_crosses_a_chunk_boundary() {
    let mut bytes = vec![b'x'; CHUNK - 1];
    bytes.extend(b"\r\n");
    assert_eq!(bytes[CHUNK - 1], b'\r');
    let mut expected = vec![b'x'; CHUNK - 1];
    expected.extend(b"^M$\n");
    prints(&[("input", &bytes)], &["-E", "input"], &expected);
}

/// A CR that is the last octet of a file's first 4096-octet read, and of the
/// file, joins an LF that starts the next file: the state leaves readRange
/// at end of file, passes the close, and reaches the next file's first read.
#[test]
fn a_held_cr_at_a_chunk_end_crosses_into_the_next_file() {
    let mut first = vec![b'x'; CHUNK - 1];
    first.push(b'\r');
    let mut expected = vec![b'x'; CHUNK - 1];
    expected.extend(b"^M$\nb$\n");
    prints(
        &[("a", &first), ("b", b"\nb\n")],
        &["-E", "a", "b"],
        &expected,
    );
}

/// Grouped, repeated, permuted and ignored option spellings select the
/// same mode as their GNU equivalents.
#[test]
fn option_spellings_match_gnu() {
    let rows: [(&[&str], &[u8]); 7] = [
        (&["-vET", "input"], TEXT_RENDERINGS[4]),
        (&["-et", "input"], TEXT_RENDERINGS[4]),
        (&["-T", "-v", "input"], TEXT_RENDERINGS[6]),
        (&["-Eu", "input"], TEXT_RENDERINGS[3]),
        (&["input", "-E"], TEXT_RENDERINGS[3]),
        (&["-E", "--", "input"], TEXT_RENDERINGS[3]),
        (&["-u", "input"], TEXT_RENDERINGS[0]),
    ];
    for (args, expected) in rows {
        prints(&[("input", TEXT)], args, expected);
    }
}

/// A missing file and a directory are named on stderr, the files around them
/// are still written, the held CR passes over them, and the exit is 1. The
/// stdout is GNU's for the same argv.
#[test]
fn an_unreadable_file_exits_1_and_is_named() {
    let ran = run(
        &[("a", b"a\r"), ("b", b"\nb\n")],
        &["d"],
        &["-E", "a", "missing", "d", "b"],
        false,
    );
    assert_eq!(ran.code, 1);
    assert_eq!(ran.stdout, b"a^M$\nb$\n");
    assert_eq!(
        ran.stderr,
        b"cannot read file: missing\ncannot read file: d\n"
    );
}

/// Unsupported options, standard input and no operand exit 2 with the usage
/// line, before any file is read.
#[test]
fn invalid_invocations_exit_2_with_usage() {
    let rows: [&[&str]; 9] = [
        &[],
        &["-E"],
        &["-"],
        &["input", "-"],
        &["--", "-"],
        &["-n", "input"],
        &["-vb", "input"],
        &["-s", "input"],
        &["--number", "input"],
    ];
    for args in rows {
        let ran = run(&[("input", TEXT)], &[], args, false);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(ran.stderr, USAGE, "{args:?}");
    }
}

#[test]
fn a_failed_write_exits_3() {
    let ran = run(&[("input", TEXT)], &[], &["-E", "input"], true);
    assert_eq!(ran.code, 3);
}
