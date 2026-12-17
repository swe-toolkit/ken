//! APP-COREUTILS-OD: `examples/od/od.ken` on a real host, through `ken run`.
//!
//! Every expected stdout is a constant recorded from GNU coreutils 9.7
//! `od -t x1` with `LC_ALL=C` on the same argv and bytes, not computed from
//! the Ken package the tool calls. Exit codes, and the stderr of every
//! refused or failed run, are the tac scheme's and the tool's own; GNU's
//! differ, as the README records.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took 10 to 24 s locally, checking
// included; the slowest is the 4100-octet file. Five times that absorbs a
// shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in od.ken.
const CHUNK: usize = 4096;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/od/od.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs od in a fresh directory holding `files`, with `args` as its argv.
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run(files: &[(&str, &[u8])], args: &[&str], full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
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
    eprintln!("od {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("od exited with a code"),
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
    let ran = run(files, args, false);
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

/// The address and verbose options of each DUMPS constant, in order: the
/// default `-A o`, `-A x` and `-A n`, each without and with `-v`.
const MODES: [&[&str]; 6] = [
    &[],
    &["-v"],
    &["-A", "x"],
    &["-A", "x", "-v"],
    &["-A", "n"],
    &["-A", "n", "-v"],
];

/// Runs `od -t x1 MODE FILE` for every MODES entry on a file holding
/// `bytes`, and compares stdout with the matching GNU constant.
fn dumps_in_every_mode(bytes: &[u8], dumps: [&[u8]; 6]) {
    for (mode, expected) in MODES.iter().zip(dumps) {
        let mut args = vec!["-t", "x1"];
        args.extend_from_slice(mode);
        args.push("input");
        prints(&[("input", bytes)], &args, expected);
    }
}

/// 16 zero bytes, 16 `A`, 32 zero bytes, `xy`.
fn mixed() -> Vec<u8> {
    let mut bytes = vec![0; 16];
    bytes.extend([b'A'; 16]);
    bytes.extend([0; 32]);
    bytes.extend(b"xy");
    bytes
}

fn all_octets() -> Vec<u8> {
    (0..=255).collect()
}

// GNU `od -t x1` on each input, one constant per MODES entry.

const FOO_DUMPS: [&[u8]; 6] = [
    b"0000000 66 6f 6f 0a\n\
      0000004\n",
    b"0000000 66 6f 6f 0a\n\
      0000004\n",
    b"000000 66 6f 6f 0a\n\
      000004\n",
    b"000000 66 6f 6f 0a\n\
      000004\n",
    b"\x2066 6f 6f 0a\n",
    b"\x2066 6f 6f 0a\n",
];

const EMPTY_DUMPS: [&[u8]; 6] = [
    b"0000000\n",
    b"0000000\n",
    b"000000\n",
    b"000000\n",
    b"",
    b"",
];

const ZERO_17_DUMPS: [&[u8]; 6] = [
    b"0000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000020 00\n\
      0000021\n",
    b"0000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000020 00\n\
      0000021\n",
    b"000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000010 00\n\
      000011\n",
    b"000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000010 00\n\
      000011\n",
    b"\x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      \x2000\n",
    b"\x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      \x2000\n",
];

const ZERO_48_DUMPS: [&[u8]; 6] = [
    b"0000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      *\n\
      0000060\n",
    b"0000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000020 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000040 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000060\n",
    b"000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      *\n\
      000030\n",
    b"000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000010 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000020 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000030\n",
    b"\x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      *\n",
    b"\x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      \x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      \x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n",
];

const ALPHABET_DUMPS: [&[u8]; 6] = [
    b"0000000 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f 70\n\
      0000020 71 72 73 74 75\n\
      0000025\n",
    b"0000000 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f 70\n\
      0000020 71 72 73 74 75\n\
      0000025\n",
    b"000000 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f 70\n\
      000010 71 72 73 74 75\n\
      000015\n",
    b"000000 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f 70\n\
      000010 71 72 73 74 75\n\
      000015\n",
    b"\x2061 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f 70\n\
      \x2071 72 73 74 75\n",
    b"\x2061 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f 70\n\
      \x2071 72 73 74 75\n",
];

const MIXED_DUMPS: [&[u8]; 6] = [
    b"0000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000020 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41\n\
      0000040 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      *\n\
      0000100 78 79\n\
      0000102\n",
    b"0000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000020 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41\n\
      0000040 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000060 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      0000100 78 79\n\
      0000102\n",
    b"000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000010 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41\n\
      000020 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      *\n\
      000040 78 79\n\
      000042\n",
    b"000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000010 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41\n\
      000020 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000030 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      000040 78 79\n\
      000042\n",
    b"\x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      \x2041 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41\n\
      \x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      *\n\
      \x2078 79\n",
    b"\x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      \x2041 41 41 41 41 41 41 41 41 41 41 41 41 41 41 41\n\
      \x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      \x2000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
      \x2078 79\n",
];

const ALL_OCTETS_DUMPS: [&[u8]; 6] = [
    b"0000000 00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f\n\
      0000020 10 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f\n\
      0000040 20 21 22 23 24 25 26 27 28 29 2a 2b 2c 2d 2e 2f\n\
      0000060 30 31 32 33 34 35 36 37 38 39 3a 3b 3c 3d 3e 3f\n\
      0000100 40 41 42 43 44 45 46 47 48 49 4a 4b 4c 4d 4e 4f\n\
      0000120 50 51 52 53 54 55 56 57 58 59 5a 5b 5c 5d 5e 5f\n\
      0000140 60 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f\n\
      0000160 70 71 72 73 74 75 76 77 78 79 7a 7b 7c 7d 7e 7f\n\
      0000200 80 81 82 83 84 85 86 87 88 89 8a 8b 8c 8d 8e 8f\n\
      0000220 90 91 92 93 94 95 96 97 98 99 9a 9b 9c 9d 9e 9f\n\
      0000240 a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af\n\
      0000260 b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf\n\
      0000300 c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf\n\
      0000320 d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df\n\
      0000340 e0 e1 e2 e3 e4 e5 e6 e7 e8 e9 ea eb ec ed ee ef\n\
      0000360 f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 fa fb fc fd fe ff\n\
      0000400\n",
    b"0000000 00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f\n\
      0000020 10 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f\n\
      0000040 20 21 22 23 24 25 26 27 28 29 2a 2b 2c 2d 2e 2f\n\
      0000060 30 31 32 33 34 35 36 37 38 39 3a 3b 3c 3d 3e 3f\n\
      0000100 40 41 42 43 44 45 46 47 48 49 4a 4b 4c 4d 4e 4f\n\
      0000120 50 51 52 53 54 55 56 57 58 59 5a 5b 5c 5d 5e 5f\n\
      0000140 60 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f\n\
      0000160 70 71 72 73 74 75 76 77 78 79 7a 7b 7c 7d 7e 7f\n\
      0000200 80 81 82 83 84 85 86 87 88 89 8a 8b 8c 8d 8e 8f\n\
      0000220 90 91 92 93 94 95 96 97 98 99 9a 9b 9c 9d 9e 9f\n\
      0000240 a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af\n\
      0000260 b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf\n\
      0000300 c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf\n\
      0000320 d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df\n\
      0000340 e0 e1 e2 e3 e4 e5 e6 e7 e8 e9 ea eb ec ed ee ef\n\
      0000360 f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 fa fb fc fd fe ff\n\
      0000400\n",
    b"000000 00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f\n\
      000010 10 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f\n\
      000020 20 21 22 23 24 25 26 27 28 29 2a 2b 2c 2d 2e 2f\n\
      000030 30 31 32 33 34 35 36 37 38 39 3a 3b 3c 3d 3e 3f\n\
      000040 40 41 42 43 44 45 46 47 48 49 4a 4b 4c 4d 4e 4f\n\
      000050 50 51 52 53 54 55 56 57 58 59 5a 5b 5c 5d 5e 5f\n\
      000060 60 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f\n\
      000070 70 71 72 73 74 75 76 77 78 79 7a 7b 7c 7d 7e 7f\n\
      000080 80 81 82 83 84 85 86 87 88 89 8a 8b 8c 8d 8e 8f\n\
      000090 90 91 92 93 94 95 96 97 98 99 9a 9b 9c 9d 9e 9f\n\
      0000a0 a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af\n\
      0000b0 b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf\n\
      0000c0 c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf\n\
      0000d0 d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df\n\
      0000e0 e0 e1 e2 e3 e4 e5 e6 e7 e8 e9 ea eb ec ed ee ef\n\
      0000f0 f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 fa fb fc fd fe ff\n\
      000100\n",
    b"000000 00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f\n\
      000010 10 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f\n\
      000020 20 21 22 23 24 25 26 27 28 29 2a 2b 2c 2d 2e 2f\n\
      000030 30 31 32 33 34 35 36 37 38 39 3a 3b 3c 3d 3e 3f\n\
      000040 40 41 42 43 44 45 46 47 48 49 4a 4b 4c 4d 4e 4f\n\
      000050 50 51 52 53 54 55 56 57 58 59 5a 5b 5c 5d 5e 5f\n\
      000060 60 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f\n\
      000070 70 71 72 73 74 75 76 77 78 79 7a 7b 7c 7d 7e 7f\n\
      000080 80 81 82 83 84 85 86 87 88 89 8a 8b 8c 8d 8e 8f\n\
      000090 90 91 92 93 94 95 96 97 98 99 9a 9b 9c 9d 9e 9f\n\
      0000a0 a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af\n\
      0000b0 b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf\n\
      0000c0 c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf\n\
      0000d0 d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df\n\
      0000e0 e0 e1 e2 e3 e4 e5 e6 e7 e8 e9 ea eb ec ed ee ef\n\
      0000f0 f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 fa fb fc fd fe ff\n\
      000100\n",
    b"\x2000 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f\n\
      \x2010 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f\n\
      \x2020 21 22 23 24 25 26 27 28 29 2a 2b 2c 2d 2e 2f\n\
      \x2030 31 32 33 34 35 36 37 38 39 3a 3b 3c 3d 3e 3f\n\
      \x2040 41 42 43 44 45 46 47 48 49 4a 4b 4c 4d 4e 4f\n\
      \x2050 51 52 53 54 55 56 57 58 59 5a 5b 5c 5d 5e 5f\n\
      \x2060 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f\n\
      \x2070 71 72 73 74 75 76 77 78 79 7a 7b 7c 7d 7e 7f\n\
      \x2080 81 82 83 84 85 86 87 88 89 8a 8b 8c 8d 8e 8f\n\
      \x2090 91 92 93 94 95 96 97 98 99 9a 9b 9c 9d 9e 9f\n\
      \x20a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af\n\
      \x20b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf\n\
      \x20c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf\n\
      \x20d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df\n\
      \x20e0 e1 e2 e3 e4 e5 e6 e7 e8 e9 ea eb ec ed ee ef\n\
      \x20f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 fa fb fc fd fe ff\n",
    b"\x2000 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f\n\
      \x2010 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f\n\
      \x2020 21 22 23 24 25 26 27 28 29 2a 2b 2c 2d 2e 2f\n\
      \x2030 31 32 33 34 35 36 37 38 39 3a 3b 3c 3d 3e 3f\n\
      \x2040 41 42 43 44 45 46 47 48 49 4a 4b 4c 4d 4e 4f\n\
      \x2050 51 52 53 54 55 56 57 58 59 5a 5b 5c 5d 5e 5f\n\
      \x2060 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f\n\
      \x2070 71 72 73 74 75 76 77 78 79 7a 7b 7c 7d 7e 7f\n\
      \x2080 81 82 83 84 85 86 87 88 89 8a 8b 8c 8d 8e 8f\n\
      \x2090 91 92 93 94 95 96 97 98 99 9a 9b 9c 9d 9e 9f\n\
      \x20a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af\n\
      \x20b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf\n\
      \x20c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf\n\
      \x20d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df\n\
      \x20e0 e1 e2 e3 e4 e5 e6 e7 e8 e9 ea eb ec ed ee ef\n\
      \x20f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 fa fb fc fd fe ff\n",
];

/// AC-1, a short file. Promise class: normative compatibility vector; the
/// constants are GNU `od -t x1` on the same argv and bytes, as for every
/// AC-1 row below. MEASURED: stdout in the three address modes, without and
/// with `-v`. CLAIMED: each byte is two lower-case hexadecimal digits after
/// a space, and an addressed dump ends with the input length.
#[test]
fn a_short_file_dumps_as_gnu_does() {
    dumps_in_every_mode(b"foo\n", FOO_DUMPS);
}

/// AC-1, an empty file, and AC-3's second mutation. MEASURED: stdout in the
/// six modes. CLAIMED: an addressed dump of nothing is the end address
/// alone, and an addressless one is empty. THE GAP: a tool that passed
/// `Some DumpOctal` for `-A n` prints `0000000` LF in the `-A n` rows.
#[test]
fn an_empty_file_dumps_as_gnu_does() {
    dumps_in_every_mode(b"", EMPTY_DUMPS);
}

/// AC-1, 17 zero bytes. MEASURED: stdout in the six modes. CLAIMED: a
/// short last row follows a full one, and a single full row is not
/// squeezed with or without `-v`.
#[test]
fn seventeen_zero_bytes_dump_as_gnu_does() {
    dumps_in_every_mode(&[0; 17], ZERO_17_DUMPS);
}

/// AC-1, 48 zero bytes, and AC-3's first mutation. MEASURED: stdout in the
/// six modes. CLAIMED: without `-v` a run of equal full rows prints its
/// first row and `*`; with `-v` every row is printed. THE GAP: a tool that
/// ignored `-v` prints `*` in the `-v` rows.
#[test]
fn forty_eight_zero_bytes_dump_as_gnu_does() {
    dumps_in_every_mode(&[0; 48], ZERO_48_DUMPS);
}

/// AC-1, 21 letters. MEASURED: stdout in the six modes. CLAIMED: hexadecimal
/// addresses have six digits and octal ones seven, and the end address is
/// the length in that radix.
#[test]
fn twenty_one_letters_dump_as_gnu_does() {
    dumps_in_every_mode(b"abcdefghijklmnopqrstu", ALPHABET_DUMPS);
}

/// AC-1, equal rows that are not adjacent. MEASURED: stdout in the six
/// modes. CLAIMED: only a row equal to the row just before it is squeezed;
/// the zero row after the `A` row is printed although an earlier row was
/// the same.
#[test]
fn only_an_adjacent_equal_row_is_squeezed() {
    dumps_in_every_mode(&mixed(), MIXED_DUMPS);
}

/// AC-1, every octet value. MEASURED: stdout in the six modes. CLAIMED:
/// each of the 256 values is spelled as GNU spells it, in order.
#[test]
fn all_256_octets_dump_as_gnu_does() {
    dumps_in_every_mode(&all_octets(), ALL_OCTETS_DUMPS);
}

/// AC-1, a file longer than the read buffer. Promise class: normative
/// compatibility vector; the constant is GNU `od -t x1` on the same bytes.
/// MEASURED: stdout for 4096 zero bytes and `tail`. CLAIMED: the dump is of
/// the whole file, so the zero rows squeeze into one `*` across the read
/// boundary and `tail` sits at its offset in the file. THE GAP: a tool that
/// dumped each read on its own would restart the addresses at the second
/// read.
#[test]
fn a_file_longer_than_one_read_dumps_whole() {
    let mut bytes = vec![0; CHUNK];
    bytes.extend(b"tail");
    prints(
        &[("input", &bytes)],
        &["-t", "x1", "input"],
        b"0000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n\
          *\n\
          0010000 74 61 69 6c\n\
          0010004\n",
    );
}

/// AC-1, option spellings. Promise class: normative compatibility vector;
/// each constant is GNU `od` on the same argv. MEASURED: stdout per row.
/// CLAIMED: `-tx1` and `-Ax` are `-t x1` and `-A x`, `-A o` is the
/// default, options may be grouped and may follow FILE, and `--` ends the
/// options.
#[test]
fn option_spellings_match_gnu() {
    let files: &[(&str, &[u8])] = &[("foo", b"foo\n")];
    let rows: [(&[&str], &[u8]); 6] = [
        (&["-tx1", "-Ax", "foo"], b"000000 66 6f 6f 0a\n000004\n"),
        (
            &["-t", "x1", "-A", "o", "foo"],
            b"0000000 66 6f 6f 0a\n0000004\n",
        ),
        (&["-vtx1", "-An", "foo"], b" 66 6f 6f 0a\n"),
        (
            &["-t", "x1", "foo", "-A", "x"],
            b"000000 66 6f 6f 0a\n000004\n",
        ),
        (
            &["-t", "x1", "--", "foo"],
            b"0000000 66 6f 6f 0a\n0000004\n",
        ),
        (
            &["-A", "n", "-A", "x", "-tx1", "foo"],
            b"000000 66 6f 6f 0a\n000004\n",
        ),
    ];
    for (args, expected) in rows {
        prints(files, args, expected);
    }
}

/// AC-2, invalid invocations. Promise class: normative compatibility vector
/// for the tool's own scheme, not GNU's: GNU accepts several of these argv
/// and exits 1 on the rest, while the tool exits 2 with its usage line, as
/// the README records. MEASURED: exit code, stdout and stderr per row.
/// CLAIMED: an argv outside `-t x1 [-A o|x|n] [-v] FILE` prints nothing to
/// stdout, prints the usage line and exits 2, before any file is read.
#[test]
fn invalid_invocations_exit_2_with_usage() {
    let files: &[(&str, &[u8])] = &[("foo", b"foo\n")];
    let rows: [&[&str]; 14] = [
        &[],
        &["foo"],
        &["-t", "x1"],
        &["-t", "o2", "foo"],
        &["-t", "x1", "-t", "x1", "foo"],
        &["-t", "x1", "-A", "q", "foo"],
        &["-t", "x1", "-A", "d", "foo"],
        &["-t", "x1", "-j", "1", "foo"],
        &["-t", "x1", "-N", "1", "foo"],
        &["-t", "x1", "-w8", "foo"],
        &["-t", "x1", "foo", "foo"],
        &["-t", "x1", "-"],
        &["-t", "x1", "-A"],
        &["--help"],
    ];
    for args in rows {
        let ran = run(files, args, false);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(
            ran.stderr,
            b"usage: od -t x1 [-A o|x|n] [-v] FILE\n",
            "{args:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// AC-2, an unreadable file. Promise class: normative compatibility vector
/// for the tac scheme. MEASURED: exit code, stdout and stderr for a missing
/// FILE. CLAIMED: the file is named on stderr, nothing is printed, and the
/// exit is 1, as GNU's is; GNU's message differs.
#[test]
fn an_unreadable_file_exits_1_and_is_named() {
    let ran = run(&[], &["-t", "x1", "missing"], false);
    assert_eq!(ran.code, 1, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert!(ran.stdout.is_empty());
    assert_eq!(ran.stderr, b"cannot read file: missing\n");
}

/// AC-2, a failed write. Promise class: normative compatibility vector; 3
/// is the tac scheme's code for a failed console write. MEASURED: the exit
/// code with stdout on `/dev/full`. CLAIMED: a failed write is reported by
/// exit code 3, not 0.
#[test]
fn a_failed_write_exits_3() {
    let ran = run(&[("foo", b"foo\n")], &["-t", "x1", "foo"], true);
    assert_eq!(ran.code, 3, "{:?}", String::from_utf8_lossy(&ran.stderr));
}
