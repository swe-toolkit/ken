//! RT-NATIVE-LIST-WALK-FIVE-KIB-FRAME: a recursion over a full block of 4,096
//! octets fits the stack that a program usually gets.
//!
//! **Source.** `docs/program/issues/RT-NATIVE-LIST-WALK-FIVE-KIB-FRAME.md` for the
//! length and the stack: no spec section states a frame's size.
//! `spec/40-runtime/45-native-backend.md` section 4 for the agreement of the lanes.
//!
//! **Promise class.** Durable invariants. **MEASURED:** exit status and both outputs
//! of `ken run` and of the native program, which runs on 8 MiB of stack. **CLAIMED:**
//! the slots for exact integers in one frame are shared, and each integer is read
//! before its slot is used again. **GAP:** how large the frame is; a walk that is no
//! tail call still needs one for each element.

#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";
const STACK_BYTES: libc::rlim_t = 8 << 20;

struct Program {
    directory: tempfile::TempDir,
}

impl Program {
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
            .env_remove("RUST_MIN_STACK")
            .output()
            .unwrap();
        assert!(built.status.success(), "native build: {built:?}");
        program
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    /// Both lanes write `expected` and succeed. The native program has
    /// `STACK_BYTES` of stack.
    #[track_caller]
    fn writes(&self, label: &str, argument: &[u8], expected: &[u8]) {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter
            .arg("run")
            .arg(self.path("program.ken"))
            .arg("--");
        let mut native = Command::new(self.path("artifact/ken-starter"));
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
        for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
            let run = command
                .arg(OsStr::from_bytes(argument))
                .env_remove("RUST_MIN_STACK")
                .output()
                .unwrap();
            assert!(
                run.status.success() && run.stderr.is_empty(),
                "{lane}, {label}: {:?} {:?}",
                run.status,
                String::from_utf8_lossy(&run.stderr)
            );
            assert!(run.stdout == expected, "{lane}, {label}: standard output");
        }
    }
}

/// `text` over the first argument, on standard output.
fn shows(imports: &str, definitions: &str, text: &str) -> String {
    format!(
        "program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

{imports}
{definitions}
proc main (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _ _ ↦ match arguments {{
      Nil ↦ host_pure AFull ExitCode (ExitCode.Failure 99);
      Cons argument _ ↦
        host_bind AFull (Result IOError Unit) ExitCode
          (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout ({text})))
          (λ_. host_pure AFull ExitCode ExitCode.Success)
    }}
  }}
"
    )
}

/// What `cat -A` shows for `octets`.
fn shown(octets: &[u8]) -> Vec<u8> {
    let mut text = Vec::new();
    for octet in octets {
        let low = octet & 0x7f;
        if *octet == b'\n' {
            text.extend(b"$\n");
            continue;
        }
        if *octet >= 0x80 {
            text.extend(b"M-");
        }
        match low {
            0..=31 => text.extend([b'^', low + 64]),
            127 => text.extend(b"^?"),
            _ => text.push(low),
        }
    }
    text
}

#[test]
fn a_full_block_is_shown_on_the_usual_stack() {
    let program = Program::new(&shows(
        "import Data.Text.Visible (MkVisibleMode, visible_bytes)\n",
        "",
        "visible_bytes (MkVisibleMode True True True) argument",
    ));
    let block = |octet: fn(usize) -> usize| -> Vec<u8> {
        (0..4_096)
            .map(|at| u8::try_from(octet(at)).unwrap())
            .collect()
    };
    for (label, octets) in [
        ("letters", block(|_| 97)),
        ("line ends", block(|at| [13, 10][at % 2])),
        ("control octets", block(|at| at % 31 + 1)),
        ("octets above 127", block(|at| at % 128 + 128)),
        ("a mix", block(|at| at % 255 + 1)),
    ] {
        program.writes(label, &octets, &shown(&octets));
    }
}

/// Each octet makes one integer beyond 64 bits and one small one. A carried big
/// integer has its limbs in the arena, a small one in its slot.
#[test]
fn large_and_small_integers_do_not_share_a_live_slot() {
    let program = Program::new(&shows(
        "",
        "data Two = MkTwo Int Int
fn twos (octets : List UInt8) : List Two = match octets {
  Nil ↦ Nil Two;
  Cons octet rest ↦ Cons Two
    (MkTwo (mul_int (uint8_to_int octet) (100000000000000000000 : Int)) (uint8_to_int octet))
    (twos rest) }
fn sums (twos : List Two) : Two = match twos {
  Nil ↦ MkTwo (0 : Int) (0 : Int);
  Cons two rest ↦ match two {
    MkTwo large small ↦ match sums rest {
      MkTwo larges smalls ↦ MkTwo (add_int large larges) (add_int small smalls) } } }
fn digit (n : Int) : Bytes = list_to_bytes (Cons UInt8 (int_to_uint8_raw (add_int n (48 : Int))) (Nil UInt8))
fn digits (left : Nat) (n : Int) : Bytes = match left {
  Zero ↦ b\"\";
  Suc less ↦ bytes_concat (digits less (div_int n (10 : Int))) (digit (mod_int n (10 : Int))) }
const twenty_five : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc
  (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))))))))))))))))))))
fn both (two : Two) : Bytes = match two {
  MkTwo large small ↦ digits twenty_five (add_int large small) }
",
        "both (sums (twos (bytes_to_list argument)))",
    ));
    for octets in ["a", "ab", "abcdefgh"] {
        let sum: u128 = octets.bytes().map(u128::from).sum();
        let expected = format!("{:025}", sum * 100_000_000_000_000_000_000 + sum);
        program.writes(octets, octets.as_bytes(), expected.as_bytes());
    }
}
