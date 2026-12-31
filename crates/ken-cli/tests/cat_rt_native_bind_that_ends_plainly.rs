//! RT-NATIVE-READLINK-LINK-TEXT: a bind whose last step is a pure answer or a
//! plain operation stands in one arm of a choice, and another bind over the choice.
//!
//! **Source.** `spec/40-runtime/45-native-backend.md` section 4: a native program
//! ends as `ken run` does, or its build is refused.
//!
//! **Promise class of every row.** Durable invariant: the two lanes agree, and
//! the program builds.
//!
//! **MEASURED:** exit status and both outputs of the two lanes, for arguments that
//! take each arm, with standard output normal and full. **CLAIMED:** a step that is
//! performed in its place leaves the steps after it once, and in their order.
//! **GAP:** the whole of `readlink` is not built here, since that build takes
//! minutes on a loaded machine. Its page says what was compared.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// `walk` performs a step that stands behind a match, for each word. `chosen` is
/// the choice, and `after` says what comes after the walk.
const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (print_line, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

const Act : Type = HostIO FullAccess Int

data Job = MkJob Int

data Wanted = Itself | Whole

fn leave (n : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))

proc say (text : String) (n : Int) : Act visits [Console] =
  host_bind FullAccess Unit Int (host_console FullAccess Unit (print_line text)) (λ_. host_pure FullAccess Int n)

proc tell (text : Bytes) (n : Int) : Act visits [Console] =
  host_bind FullAccess (Result IOError Unit) Int
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λ_. host_pure FullAccess Int n)

proc look (job : Job) (text : String) (n : Int) : Act visits [FS, Console] =
  match job { MkJob k ↦ say text (add_int n k) }

proc walk (job : Job) (left : List Bytes) (n : Int) : Act visits [FS, Console] = match left {
  Nil ↦ host_pure FullAccess Int n;
  Cons _ rest ↦ host_bind FullAccess Int Int (look job "walk" n) (λm. walk job rest m)
}
"#;

struct Program {
    directory: tempfile::TempDir,
}

impl Program {
    fn from_text(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let program = Self { directory };
        std::fs::write(program.path("program.ken"), text).unwrap();
        program
    }

    /// `body` sees the arguments as `words`.
    fn new(definitions: &str, body: &str) -> Self {
        Self::from_text(&format!(
            "{PRELUDE}
{definitions}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput words _ _ ↦ {body} }}
"
        ))
    }

    /// One word takes the arm `itself`, two take the other one, which is a pure
    /// answer. `after` is the step after the walk, and both see its answer as `m`.
    fn chosen(after: &str, itself: &str) -> Self {
        Self::new(
            &format!(
                "proc after (job : Job) (left : List Bytes) (n : Int) : Act visits [FS, Console] =
  host_bind FullAccess Int Int (walk job left n) (λm. {after})

proc chosen (job : Job) (w : Wanted) (left : List Bytes) (n : Int) : Act visits [FS, Console] =
  match w {{
    Itself ↦ host_bind FullAccess Int Int (after job left n) (λm. {itself});
    Whole ↦ host_pure FullAccess Int (5 : Int)
  }}"
            ),
            "match words {
    Nil ↦ leave (3 : Int);
    Cons _ more ↦
      host_bind FullAccess Int ExitCode
        (chosen (MkJob (0 : Int)) (match more { Nil ↦ Itself; Cons _ _ ↦ Whole }) words (1 : Int))
        (λm. host_bind FullAccess Int ExitCode (say \"end\" m) (λn. leave n)) }",
        )
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn build(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args(["program.ken", "artifact"].map(|name| self.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap()
    }

    fn interpreter(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(self.path("program.ken")).arg("--");
        command
    }

    /// The program builds. Both lanes, started in the program's directory, write
    /// `stdout` and end with `status` for each list of words, and agree when
    /// standard output is full.
    #[track_caller]
    fn ends(&self, rows: &[(&[&str], &str, i32)]) {
        let built = self.build();
        assert!(built.status.success(), "native build: {built:?}");
        let lanes = || {
            [
                self.interpreter(),
                Command::new(self.path("artifact/ken-starter")),
            ]
            .map(|mut lane| {
                lane.current_dir(self.directory.path());
                lane
            })
        };
        for (words, stdout, status) in rows {
            let [interpreted, run] = lanes().map(|mut lane| lane.args(*words).output().unwrap());
            for (lane, run) in [("ken run", &interpreted), ("native", &run)] {
                assert_eq!(
                    (
                        String::from_utf8_lossy(&run.stdout).as_ref(),
                        run.status.code()
                    ),
                    (*stdout, Some(*status)),
                    "{lane}, {words:?}: {run:?}"
                );
            }
            assert_eq!(interpreted.stderr, run.stderr, "{words:?}");
            let [interpreted, run] = lanes().map(|mut lane| {
                let full = std::fs::File::options()
                    .write(true)
                    .open("/dev/full")
                    .unwrap();
                lane.args(*words)
                    .stdout(Stdio::from(full))
                    .output()
                    .unwrap()
            });
            assert_eq!(
                (interpreted.status.code(), interpreted.stderr),
                (run.status.code(), run.stderr),
                "{words:?}, standard output full"
            );
        }
    }
}

/// Each plain ending is a pure answer: the step after the walk stands behind a match
/// on `job`, which the loop hands on and which is therefore not known.
#[test]
fn a_bind_that_ends_in_an_answer() {
    Program::new(
        "proc after (job : Job) (left : List Bytes) (n : Int) : Act visits [FS, Console] =
  host_bind FullAccess Int Int (walk job left n)
    (λm. host_bind FullAccess Int Int (look job \"after\" m) (λk. host_pure FullAccess Int k))

proc chosen (job : Job) (w : Wanted) (left : List Bytes) (n : Int) : Act visits [FS, Console] =
  match w {
    Itself ↦ host_bind FullAccess Int Int (after job left n) (λm. host_pure FullAccess Int (add_int m (1 : Int)));
    Whole ↦ host_pure FullAccess Int (5 : Int)
  }

proc each (job : Job) (w : Wanted) (left : List Bytes) (n : Int) : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match left {
    Nil ↦ leave n;
    Cons _ rest ↦ host_bind FullAccess Int ExitCode
      (host_bind FullAccess Int Int (chosen job w left n) (λm. say \"end\" m)) (λm. each job w rest m)
  }",
        "each (MkJob (0 : Int)) (match words { Nil ↦ Itself; Cons first _ ↦
      match eq_int (bytes_length first) (1 : Int) { True ↦ Itself; False ↦ Whole } })
    words (1 : Int)",
    )
    .ends(&[
        (&[], "", 1),
        (&["a"], "walk\nafter\nend\n", 2),
        (&["a", "b"], "walk\nwalk\nafter\nend\nwalk\nafter\nend\n", 3),
        (&["long"], "end\n", 5),
    ]);
}

/// Only the inner bind ends plainly: the outer one ends in a choice.
#[test]
fn a_bind_that_ends_in_an_operation() {
    Program::chosen(
        "say \"after\" m",
        "match leq_int m (0 : Int) {
      True ↦ host_pure FullAccess Int m;
      False ↦ host_pure FullAccess Int (add_int m (1 : Int)) }",
    )
    .ends(&[
        (&[], "", 3),
        (&["a"], "walk\nafter\nend\n", 2),
        (&["a", "b"], "end\n", 5),
    ]);
}

/// As `readlink` prints its operands: the choice is made for each one, and what is
/// printed depends on its answer.
#[test]
fn a_choice_for_each_turn_of_a_loop() {
    Program::new(
        "proc after (job : Job) (left : List Bytes) (n : Int) : Act visits [FS, Console] =
  host_bind FullAccess Int Int (walk job left n) (λm. say \"after\" m)

proc chosen (job : Job) (w : Wanted) (left : List Bytes) (n : Int) : Act visits [FS, Console] =
  match w {
    Itself ↦ host_bind FullAccess Int Int (after job left n) (λm. host_pure FullAccess Int (add_int m (1 : Int)));
    Whole ↦ host_pure FullAccess Int (5 : Int)
  }

proc print (n : Int) : Act visits [Console] =
  match eq_int n (2 : Int) { True ↦ say \"two\" n; False ↦ say \"other\" n }

proc each (job : Job) (w : Wanted) (left : List Bytes) (n : Int) : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match left {
    Nil ↦ leave n;
    Cons _ rest ↦ host_bind FullAccess Int ExitCode
      (host_bind FullAccess Int Int (chosen job w left n) (λm. print m)) (λm. each job w rest m)
  }",
        "each (MkJob (0 : Int))
    (match words { Nil ↦ Itself; Cons first _ ↦
      match eq_int (bytes_length first) (1 : Int) { True ↦ Itself; False ↦ Whole } })
    words (1 : Int)",
    )
    .ends(&[
        (&[], "", 1),
        (&["a"], "walk\nafter\ntwo\n", 2),
        (
            &["a", "b"],
            "walk\nwalk\nafter\ntwo\nwalk\nafter\nother\n",
            3,
        ),
        (&["long"], "other\n", 5),
    ]);
}

/// The outer bind of `pick` stays data, since its choice calls no function that
/// performs. The bind in the second arm of that choice is performed all the same.
/// If the one with the plain ending inside it were performed too, a closure would be
/// left in the data that no call can reach, and the build would be refused.
#[test]
fn a_plain_ending_inside_a_bind_that_stays_data() {
    Program::from_text(
        r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr)

const Said : Type = Result IOError Unit

const Body : Type = ResourceBodyResult Unit Unit

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

proc say (text : Bytes) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (write ConsoleStream.Stdout text)) (λ_. next)

proc look (left : List Bytes) (text : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left { Nil ↦ say b"0" passed; Cons _ _ ↦ say text passed }

proc pick (left : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Body Body
    (match left {
      Nil ↦ passed;
      Cons word rest ↦ host_bind FullAccess Body Body
        (match rest {
          Nil ↦ say word passed;
          Cons _ more ↦
            host_bind FullAccess Body Body (look more b"s") (λseen. host_pure FullAccess Body seen)
        })
        (λseen. match seen {
          ResourceBodyOk _ ↦ say word passed;
          ResourceBodyErr _ ↦ say b"t" passed })
    })
    (λseen. match seen { ResourceBodyOk _ ↦ failed; ResourceBodyErr _ ↦ failed })

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦
    host_bind FullAccess Body ExitCode (pick words) (λseen.
      host_bind FullAccess Said ExitCode
        (host_console FullAccess Said (write ConsoleStream.Stdout b"."))
        (λ_. host_pure FullAccess ExitCode (match seen {
          ResourceBodyOk _ ↦ ExitCode.Failure 7;
          ResourceBodyErr _ ↦ ExitCode.Failure 8 }))) }
"#,
    )
    .ends(&[
        (&[], ".", 8),
        (&["a"], "aa.", 8),
        (&["a", "b"], "0a.", 8),
        (&["a", "b", "c"], "sa.", 8),
    ]);
}

/// The text of a link, asked for as `readlink` does it.
#[test]
fn the_text_of_a_link_behind_a_choice() {
    let program = Program::from_text(
        r#"program capabilities FS ReadOnly, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Filesystem.Path.Resolve
  (Job, LastMayMiss, LinkText, TextOf, NoText, OutOfSight, job_in, link_text)

import Capability.Process.Exit (host_bind, host_console, host_pure)

data Wanted = Itself | Whole

proc wanted_for (job : Job ReadOnly) (wanted : Wanted) (file : Bytes)
    : HostIO ReadOnly LinkText visits [FS] =
  match wanted {
    Itself ↦ host_bind ReadOnly LinkText LinkText
      (link_text ReadOnly job file) (λtext. host_pure ReadOnly LinkText text);
    Whole ↦ host_pure ReadOnly LinkText OutOfSight
  }

proc say (text : Bytes) (n : Int) : HostIO ReadOnly Int visits [Console] =
  host_bind ReadOnly (Result IOError Unit) Int
    (host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λ_. host_pure ReadOnly Int n)

proc print (sum : Int) (text : LinkText) : HostIO ReadOnly Int visits [Console] =
  match text {
    TextOf octets ↦ say (bytes_concat octets b"\n") (add_int sum (1 : Int));
    NoText _ ↦ say b"no link\n" (add_int sum (10 : Int));
    OutOfSight ↦ say b"out of sight\n" (add_int sum (100 : Int))
  }

proc each (wanted : Wanted) (job : Job ReadOnly) (files : List Bytes) (sum : Int)
    : HostIO ReadOnly ExitCode visits [FS, Console] =
  match files {
    Nil ↦ host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw sum));
    Cons file rest ↦ host_bind ReadOnly Int ExitCode
      (host_bind ReadOnly LinkText Int (wanted_for job wanted file) (λtext. print sum text))
      (λnext. each wanted job rest next)
  }

proc main (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode visits [FS, Console] =
  match caps { ProgramCaps.MkProgramCaps cap ↦ match input { MkProcessInput words _ directory ↦
    each (match words { Nil ↦ Whole; Cons _ _ ↦ Itself })
      (job_in ReadOnly cap LastMayMiss directory) words (0 : Int) } }
"#,
    );
    let link = |target: &str, name: &str| {
        std::os::unix::fs::symlink(target, program.path(name)).unwrap();
    };
    std::fs::create_dir(program.path("d")).unwrap();
    std::fs::write(program.path("file"), "").unwrap();
    link("a text", "link");
    link("link", "second");
    link("../file", "d/up");
    link("d", "way");
    program.ends(&[
        (&["link"], "a text\n", 1),
        (&["second", "way/up"], "link\n../file\n", 2),
        (
            &["file", "missing", "link/"],
            "no link\nno link\nno link\n",
            30,
        ),
        (&["/", "/usr/link"], "no link\nout of sight\n", 110),
    ]);
}
