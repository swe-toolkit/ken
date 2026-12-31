//! RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND: a choice between plain steps is
//! performed where it stands, and so is the bind around it. The rows of
//! `a_bracket_after_a_choice` are those of
//! RT-NATIVE-BUILDS-LOST-AFTER-A-PERFORMED-CHOICE, those of
//! `a_choice_that_answers_a_record` of
//! RT-NATIVE-A-CHOICE-THAT-WRITES-ANSWERS-A-RECORD, those of
//! `a_field_read_from_a_match` in it of
//! RT-NATIVE-A-CHOICE-ANSWERS-A-FIELD-READ-FROM-A-MATCH, and those of
//! `a_loop_that_reads_twice` of RT-NATIVE-LOOP-THAT-READS-TWICE-LOST-A-BUILD: programs
//! that this had refused (Architect `evt_3tharaspqqq1`, `evt_7tmesgat2sck1`,
//! `evt_40zwecjf68n9v`, `evt_4k8ckw3893nj4`).
//!
//! **Source.** `spec/40-runtime/45-native-backend.md` section 4: a native program
//! ends as `ken run` does, or its build is refused.
//!
//! **Promise class.** Durable invariant for every row that runs a program: it
//! builds, and the two lanes agree. `what_follows_a_choice_is_there_once` is one
//! for the size of a build: it compares two builds, and states no size. The rows that
//! call `are_refused` are transition sentinels.
//!
//! **MEASURED:** exit status and both outputs of the two lanes, for words that take
//! each arm, with standard output normal and full; and the sizes of two objects.
//! **CLAIMED:** a step runs when the program performs it, as often as it does, and
//! in that order. What follows a choice of plain values is compiled once and not
//! once for each arm. **GAP:** a kept write is only looked at here. A program that
//! performs one that it took out of data is refused.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// `passed` and `failed` answer without a step, and `say` writes one text.
const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult, withBuffer)

const Said : Type = Result IOError Unit

const Body : Type = ResourceBodyResult Unit Unit

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

fn size (text : Bytes) : Int = bytes_length text

proc say (text : Bytes) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (write ConsoleStream.Stdout text)) (λ_. next)
"#;

/// Exits with 7 if `pick` passed, and with 8 if it failed.
const MAIN: &str = r#"proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦
    host_bind FullAccess Body ExitCode (pick words) (λseen.
      host_bind FullAccess Said ExitCode
        (host_console FullAccess Said (write ConsoleStream.Stdout b"."))
        (λ_. host_pure FullAccess ExitCode (match seen {
          ResourceBodyOk _ ↦ ExitCode.Failure 7;
          ResourceBodyErr _ ↦ ExitCode.Failure 8 }))) }
"#;

struct Program {
    directory: tempfile::TempDir,
}

impl Program {
    /// `definitions` has `pick`, which gets the words of the command line.
    fn new(definitions: &str) -> Self {
        Self::whole(&format!("{PRELUDE}\n{definitions}\n\n{MAIN}"))
    }

    fn whole(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let program = Self { directory };
        std::fs::write(program.path("program.ken"), text).unwrap();
        program.reads("");
        program
    }

    /// Each run of either lane finds `input` on its standard input.
    fn reads(&self, input: &str) {
        std::fs::write(self.path("input"), input).unwrap();
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn native_build(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args(["program.ken", "artifact"].map(|name| self.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap()
    }

    #[track_caller]
    fn build(&self) {
        let built = self.native_build();
        assert!(built.status.success(), "native build: {built:?}");
    }

    /// What the compiler says if it refuses the program; `None` if it builds.
    #[track_caller]
    fn refusal(&self) -> Option<String> {
        let built = self.native_build();
        let said = String::from_utf8(built.stderr).unwrap();
        assert!(
            built.status.success() || said.lines().any(|line| line.starts_with("error[")),
            "{said}"
        );
        (!built.status.success()).then_some(said)
    }

    /// `ken run` and the native program, with `words` and this standard output.
    fn lanes(&self, words: &[&str], stdout: impl Fn() -> Stdio) -> [Output; 2] {
        let native = Command::new(self.path("artifact/ken-starter"));
        [
            self.interpreted(words, stdout()),
            self.run(native, words, stdout()),
        ]
    }

    fn interpreted(&self, words: &[&str], stdout: Stdio) -> Output {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter
            .arg("run")
            .arg(self.path("program.ken"))
            .arg("--");
        self.run(interpreter, words, stdout)
    }

    fn run(&self, mut lane: Command, words: &[&str], stdout: Stdio) -> Output {
        lane.args(words)
            .stdin(std::fs::File::open(self.path("input")).unwrap())
            .stdout(stdout)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
            .wait_with_output()
            .unwrap()
    }

    /// The program builds. Both lanes write `stdout` and end with `status` for each
    /// list of words, and agree when standard output is full.
    #[track_caller]
    fn ends(&self, rows: &[(&[&str], &str, i32)]) {
        self.build();
        for (words, stdout, status) in rows {
            let [interpreted, native] = self.lanes(words, Stdio::piped);
            for (lane, run) in [("ken run", &interpreted), ("native", &native)] {
                assert_eq!(
                    (
                        String::from_utf8_lossy(&run.stdout).as_ref(),
                        run.status.code()
                    ),
                    (*stdout, Some(*status)),
                    "{lane}, {words:?}: {run:?}"
                );
            }
            assert_eq!(interpreted.stderr, native.stderr, "{words:?}");
            let [interpreted, native] = self.lanes(words, || {
                let full = std::fs::File::options().write(true).open("/dev/full");
                Stdio::from(full.unwrap())
            });
            assert_eq!(
                (interpreted.status.code(), interpreted.stderr),
                (native.status.code(), native.stderr),
                "{words:?}, standard output full"
            );
        }
    }
}

/// `look` chooses between two writes, and `pick` chooses on what it answers.
#[test]
fn a_choice_on_the_answer_of_a_call_that_chooses() {
    Program::new(
        r#"proc look (left : List Bytes) (text : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ say b"0" passed;
    Cons _ _ ↦ say text passed
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      host_bind FullAccess Body Body
        (look rest b"s")
        (λseen.
          match seen {
            ResourceBodyOk _ ↦ say b"o" passed;
            ResourceBodyErr _ ↦ say b"t" passed
          })
  }"#,
    )
    .ends(&[(&[], ".", 7), (&["a"], "0o.", 7), (&["a", "b"], "so.", 7)]);
}

/// The bind around the choice has a second one around it, which changes the answer.
#[test]
fn the_same_beneath_another_bind() {
    Program::new(
        r#"proc look (left : List Bytes) (text : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ say b"0" passed;
    Cons _ _ ↦ say text passed
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Body Body
    (match words {
      Nil ↦ passed;
      Cons word rest ↦
        host_bind FullAccess Body Body
          (match rest {
            Nil ↦ say word passed;
            Cons _ more ↦ look more b"s"
          })
          (λseen.
            match seen {
              ResourceBodyOk _ ↦ say word passed;
              ResourceBodyErr _ ↦ say b"t" passed
            })
    })
    (λseen.
      match seen {
        ResourceBodyOk _ ↦ failed;
        ResourceBodyErr _ ↦ failed
      })"#,
    )
    .ends(&[
        (&[], ".", 8),
        (&["ab"], "abab.", 8),
        (&["a", "b"], "0a.", 8),
        (&["a", "b", "c"], "sa.", 8),
    ]);
}

/// As above, and the bind in the inner arm ends in a pure answer.
#[test]
fn a_plain_ending_beside_a_choice() {
    Program::new(
        r#"proc look (left : List Bytes) (text : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ say b"0" passed;
    Cons _ _ ↦ say text passed
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Body Body
    (match words {
      Nil ↦ passed;
      Cons word rest ↦
        host_bind FullAccess Body Body
          (match rest {
            Nil ↦ say word passed;
            Cons _ more ↦
              host_bind FullAccess Body Body (look more b"s") (λseen. host_pure FullAccess Body seen)
          })
          (λseen.
            match seen {
              ResourceBodyOk _ ↦ say word passed;
              ResourceBodyErr _ ↦ say b"t" passed
            })
    })
    (λseen.
      match seen {
        ResourceBodyOk _ ↦ failed;
        ResourceBodyErr _ ↦ failed
      })"#,
    )
    .ends(&[
        (&[], ".", 8),
        (&["ab"], "abab.", 8),
        (&["a", "b"], "0a.", 8),
        (&["a", "b", "c"], "sa.", 8),
    ]);
}

/// As above, and the other arm opens a bracket.
#[test]
fn a_bracket_in_the_arm_beside_it() {
    Program::new(
        r#"proc look (left : List Bytes) (text : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ say b"0" passed;
    Cons _ _ ↦ say text passed
  }

proc turns (left : List Bytes) (text : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ passed;
    Cons _ more ↦ host_bind FullAccess Body Body (look left text) (λ_. turns more text)
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Body Body
    (match words {
      Nil ↦
        host_bind FullAccess Body Body
          (match words {
            Nil ↦
              host_bind FullAccess Bracket Body
                (withBuffer FullAccess Unit Unit (1 : Int) (λ_. say b"i" passed))
                (λ_. passed);
            Cons _ _ ↦ host_bind FullAccess Body Body (turns words b"l") (λ_. passed)
          })
          (λ_. say b"m" passed);
      Cons word rest ↦
        host_bind FullAccess Body Body
          (match rest {
            Nil ↦ say word passed;
            Cons _ more ↦
              host_bind FullAccess Body Body (look more b"s") (λseen. host_pure FullAccess Body seen)
          })
          (λseen.
            match seen {
              ResourceBodyOk _ ↦ say word passed;
              ResourceBodyErr _ ↦ say b"t" passed
            })
    })
    (λseen.
      match seen {
        ResourceBodyOk _ ↦ failed;
        ResourceBodyErr _ ↦ failed
      })"#,
    )
    .ends(&[
        (&[], "im.", 8),
        (&["ab"], "abab.", 8),
        (&["a", "b"], "0a.", 8),
        (&["a", "b", "c"], "sa.", 8),
    ]);
}

/// `pick` hands a chosen step on. It runs when the callee performs it, and each time.
#[test]
fn a_step_that_is_performed_twice() {
    Program::new(
        r#"const Act : Type = HostIO FullAccess Body

proc twice (act : Act) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Body Body (say b"1" passed) (λ_. host_bind FullAccess Body Body act (λ_. act))

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      twice
        (host_bind FullAccess Body Body
          (match leq_int 2 (size word) {
            True ↦ say b"L" passed;
            False ↦ say b"S" failed
          })
          (λseen.
            match seen {
              ResourceBodyOk _ ↦ say b"o" passed;
              ResourceBodyErr _ ↦ say b"t" failed
            }))
  }"#,
    )
    .ends(&[(&[], ".", 7), (&["a"], "1StSt.", 8), (&["ab"], "1LoLo.", 7)]);
}

#[test]
fn a_step_that_is_perhaps_never_performed() {
    Program::new(
        r#"const Act : Type = HostIO FullAccess Body

proc perhaps (act : Act) (rest : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match rest {
    Nil ↦ say b"1" passed;
    Cons _ _ ↦ act
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      perhaps
        (host_bind FullAccess Body Body
          (match leq_int 2 (size word) {
            True ↦ say b"L" passed;
            False ↦ say b"S" failed
          })
          (λseen.
            match seen {
              ResourceBodyOk _ ↦ say b"o" passed;
              ResourceBodyErr _ ↦ say b"t" failed
            }))
        rest
  }"#,
    )
    .ends(&[
        (&[], ".", 7),
        (&["a"], "1.", 7),
        (&["a", "b"], "St.", 8),
        (&["abc", "d"], "Lo.", 7),
    ]);
}

#[test]
fn a_step_that_is_performed_in_each_turn() {
    Program::new(
        r#"const Act : Type = HostIO FullAccess Body

proc each (act : Act) (left : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ say b"z" passed;
    Cons _ more ↦ host_bind FullAccess Body Body act (λ_. each act more)
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      each
        (host_bind FullAccess Body Body
          (match leq_int 2 (size word) {
            True ↦ say b"L" passed;
            False ↦ say b"S" failed
          })
          (λseen.
            match seen {
              ResourceBodyOk _ ↦ say b"o" passed;
              ResourceBodyErr _ ↦ say b"t" failed
            }))
        words
  }"#,
    )
    .ends(&[
        (&[], ".", 7),
        (&["a"], "Stz.", 7),
        (&["a", "b", "c"], "StStStz.", 7),
        (&["abc", "d"], "LoLoz.", 7),
    ]);
}

#[test]
fn one_of_three_constructors() {
    Program::new(
        r#"data Color = Red | Green | Blue Int

fn color (word : Bytes) : Color =
  match leq_int 13 (size word) {
    True ↦ Red;
    False ↦
      match leq_int 4 (size word) {
        True ↦ Green;
        False ↦
          match leq_int 2 (size word) {
            True ↦ Blue (size word);
            False ↦ Red
          }
      }
  }

proc walk (left : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ passed;
    Cons word more ↦
      match color word {
        Red ↦
          host_bind FullAccess Body Body
            (match leq_int 3 (size word) {
              True ↦ say b"r" passed;
              False ↦ say b"u" passed
            })
            (λseen.
              match seen {
                ResourceBodyOk _ ↦ walk more;
                ResourceBodyErr _ ↦ failed
              });
        Green ↦
          host_bind FullAccess Body Body
            (match leq_int 3 (size word) {
              True ↦ say b"g" passed;
              False ↦ say b"u" passed
            })
            (λseen.
              match seen {
                ResourceBodyOk _ ↦ walk more;
                ResourceBodyErr _ ↦ failed
              });
        Blue n ↦
          match leq_int n 3 {
            True ↦
              host_bind FullAccess Body Body
                (match leq_int 3 (size word) {
                  True ↦ say b"b" passed;
                  False ↦ say b"u" passed
                })
                (λseen.
                  match seen {
                    ResourceBodyOk _ ↦ walk more;
                    ResourceBodyErr _ ↦ failed
                  });
            False ↦ failed
          }
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] = walk words"#,
    )
    .ends(&[
        (&[], ".", 7),
        (&["thirteenchars"], "r.", 7),
        (&["abcde"], "g.", 7),
        (&["abc"], "b.", 7),
        (&["ab"], "u.", 7),
        (&["abc", "d"], "bu.", 7),
    ]);
}

#[test]
fn a_choice_on_a_choice() {
    Program::new(
        r#"data Color = Red | Green | Blue Int

fn color (word : Bytes) : Color =
  match leq_int 13 (size word) {
    True ↦ Red;
    False ↦
      match leq_int 4 (size word) {
        True ↦ Green;
        False ↦
          match leq_int 2 (size word) {
            True ↦ Blue (size word);
            False ↦ Red
          }
      }
  }

fn warm (word : Bytes) : Option Int =
  match color word {
    Red ↦ Some Int 1;
    Green ↦ None Int;
    Blue n ↦ Some Int n
  }

proc walk (left : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ passed;
    Cons word more ↦
      match warm word {
        None ↦
          host_bind FullAccess Body Body
            (match leq_int 3 (size word) {
              True ↦ say b"0" passed;
              False ↦ say b"u" passed
            })
            (λseen.
              match seen {
                ResourceBodyOk _ ↦ walk more;
                ResourceBodyErr _ ↦ failed
              });
        Some n ↦
          match leq_int n 2 {
            True ↦
              host_bind FullAccess Body Body
                (match leq_int 3 (size word) {
                  True ↦ say b"1" passed;
                  False ↦ say b"u" passed
                })
                (λseen.
                  match seen {
                    ResourceBodyOk _ ↦ walk more;
                    ResourceBodyErr _ ↦ failed
                  });
            False ↦
              host_bind FullAccess Body Body
                (match leq_int 3 (size word) {
                  True ↦ say b"2" passed;
                  False ↦ say b"u" passed
                })
                (λseen.
                  match seen {
                    ResourceBodyOk _ ↦ walk more;
                    ResourceBodyErr _ ↦ failed
                  })
          }
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] = walk words"#,
    )
    .ends(&[
        (&[], ".", 7),
        (&["abc"], "2.", 7),
        (&["abcde"], "0.", 7),
        (&["ab"], "u.", 7),
        (&["abc", "d"], "2u.", 7),
    ]);
}

/// Exit codes have a lane of their own.
#[test]
fn an_exit_code() {
    Program::new(
        r#"fn code (word : Bytes) : ExitCode =
  match leq_int 5 (size word) {
    True ↦ ExitCode.Failure 3;
    False ↦
      match leq_int 3 (size word) {
        True ↦ ExitCode.Success;
        False ↦
          match leq_int 2 (size word) {
            True ↦ ExitCode.Success;
            False ↦ ExitCode.Failure 4
          }
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      match code word {
        ExitCode.Success ↦
          host_bind FullAccess Body Body
            (match leq_int 3 (size word) {
              True ↦ say b"3" passed;
              False ↦ say b"2" passed
            })
            (λ_. passed);
        ExitCode.Failure _ ↦ say b"f" passed
      }
  }"#,
    )
    .ends(&[
        (&["a"], "f.", 7),
        (&["ab"], "2.", 7),
        (&["abc"], "3.", 7),
        (&["abcde"], "f.", 7),
    ]);
}

#[test]
fn a_list() {
    Program::new(
        r#"fn texts (rest : List Bytes) (word : Bytes) : List Bytes =
  match leq_int 5 (size word) {
    True ↦ rest;
    False ↦
      match leq_int 3 (size word) {
        True ↦ Cons Bytes word rest;
        False ↦
          match leq_int 2 (size word) {
            True ↦ Cons Bytes b"q" rest;
            False ↦ Nil Bytes
          }
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      match texts rest word {
        Nil ↦ say b"n" passed;
        Cons first more ↦
          host_bind FullAccess Body Body
            (match leq_int 3 (size first) {
              True ↦ say first passed;
              False ↦ say b"s" passed
            })
            (λ_.
              match more {
                Nil ↦ passed;
                Cons next _ ↦ say next passed
              })
      }
  }"#,
    )
    .ends(&[
        (&["a"], "n.", 7),
        (&["ab"], "s.", 7),
        (&["abc"], "abc.", 7),
        (&["abc", "d"], "abcd.", 7),
        (&["abcde"], "n.", 7),
        (&["abcde", "f"], "s.", 7),
    ]);
}

#[test]
fn a_natural_number() {
    Program::new(
        r#"fn count (left : List Bytes) : Nat =
  match left {
    Nil ↦ Zero;
    Cons _ rest ↦ Suc (count rest)
  }

proc steps (left : Nat) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Zero ↦ passed;
    Suc rest ↦ say b"s" (steps rest)
  }

fn turns (words : List Bytes) (rest : List Bytes) (word : Bytes) : Nat =
  match leq_int 5 (size word) {
    True ↦ count words;
    False ↦
      match leq_int 3 (size word) {
        True ↦ Suc (count rest);
        False ↦ Suc (Suc (count rest))
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      match turns words rest word {
        Zero ↦ say b"0" passed;
        Suc n ↦
          host_bind FullAccess Body Body
            (match n {
              Zero ↦ say b"1" passed;
              Suc _ ↦ say b"m" passed
            })
            (λ_. steps n)
      }
  }"#,
    )
    .ends(&[
        (&["a"], "ms.", 7),
        (&["abc"], "1.", 7),
        (&["abcde"], "1.", 7),
        (&["a", "b", "c"], "msss.", 7),
    ]);
}

#[test]
fn the_answer_of_a_write() {
    Program::new(
        r#"fn judged (word : Bytes) (said : Said) : Said =
  match leq_int 5 (size word) {
    True ↦ said;
    False ↦
      match leq_int 3 (size word) {
        True ↦ Ok IOError Unit MkUnit;
        False ↦ Err IOError Unit (IOError.Other 3)
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      host_bind FullAccess Said Body
        (host_console FullAccess Said (write ConsoleStream.Stdout b"w"))
        (λsaid.
          match judged word said {
            Err _ ↦ say b"r" failed;
            Ok _ ↦
              host_bind FullAccess Body Body
                (match rest {
                  Nil ↦ say b"1" passed;
                  Cons _ _ ↦ say b"m" passed
                })
                (λ_. passed)
          })
  }"#,
    )
    .ends(&[
        (&["a"], "wr.", 8),
        (&["abc"], "w1.", 7),
        (&["abcde", "f"], "wm.", 7),
    ]);
}

/// A word can hold no function, so a choice of functions is not joined as one.
#[test]
fn a_function_for_a_pure_caller() {
    Program::new(
        r#"const F : Type = Int → Int

fn chosen (word : Bytes) : Option F =
  match leq_int 5 (size word) {
    True ↦ Some F (λx. add_int x (size word));
    False ↦
      match leq_int 3 (size word) {
        True ↦ Some F (λx. add_int x 9);
        False ↦ None F
      }
  }

fn sum (word : Bytes) (left : List Bytes) : Int =
  match left {
    Nil ↦ 1;
    Cons next more ↦
      match chosen word {
        None ↦ sum word more;
        Some f ↦ add_int (f (size next)) (sum word more)
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      match leq_int (sum word words) 11 {
        True ↦ say b"l" passed;
        False ↦ say b"g" passed
      }
  }"#,
    )
    .ends(&[
        (&["a"], "l.", 7),
        (&["abc"], "g.", 7),
        (&["abcde"], "l.", 7),
        (&["abc", "d"], "g.", 7),
    ]);
}

#[test]
fn a_function() {
    Program::new(
        r#"const F : Type = Int → Int

fn chosen (word : Bytes) : Option F =
  match leq_int 5 (size word) {
    True ↦ Some F (λx. add_int x (size word));
    False ↦
      match leq_int 3 (size word) {
        True ↦ Some F (λx. add_int x 9);
        False ↦ None F
      }
  }

proc go (left : List Bytes) (word : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ passed;
    Cons _ more ↦
      match chosen word {
        None ↦ failed;
        Some held ↦
          host_bind FullAccess Said Body
            (host_console
              FullAccess
              Said
              (write
                ConsoleStream.Stdout
                (match leq_int (held 1) 7 {
                  True ↦ b"l";
                  False ↦ b"g"
                })))
            (λ_. go more word)
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦ go words word
  }"#,
    )
    .ends(&[
        (&["a"], ".", 8),
        (&["abc"], "g.", 7),
        (&["abcde"], "l.", 7),
        (&["abc", "d"], "gg.", 7),
    ]);
}

#[test]
fn a_named_function() {
    Program::new(
        r#"const F : Type = Int → Int

fn one_more (x : Int) : Int = add_int x 1

fn chosen (word : Bytes) : Option F =
  match leq_int 5 (size word) {
    True ↦ Some F one_more;
    False ↦
      match leq_int 3 (size word) {
        True ↦ Some F (λx. add_int x 9);
        False ↦ None F
      }
  }

proc go (left : List Bytes) (word : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ passed;
    Cons _ more ↦
      match chosen word {
        None ↦ failed;
        Some held ↦
          host_bind FullAccess Said Body
            (host_console
              FullAccess
              Said
              (write
                ConsoleStream.Stdout
                (match leq_int (held 1) 7 {
                  True ↦ b"l";
                  False ↦ b"g"
                })))
            (λ_. go more word)
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦ go words word
  }"#,
    )
    .ends(&[
        (&["a"], ".", 8),
        (&["abc"], "g.", 7),
        (&["abcde"], "l.", 7),
        (&["abc", "d"], "gg.", 7),
    ]);
}

#[test]
fn a_function_deeper_in_the_answer() {
    Program::new(
        r#"const F : Type = Int → Int

data Held = MkHeld (Prod F Int)

fn ask (held : Held) : Int =
  match held {
    MkHeld pair ↦
      match pair {
        MkProd f _ ↦ f 1
      }
  }

fn chosen (word : Bytes) : Option Held =
  match leq_int 5 (size word) {
    True ↦ Some Held (MkHeld (MkProd F Int (λx. add_int x 1) 2));
    False ↦
      match leq_int 3 (size word) {
        True ↦ Some Held (MkHeld (MkProd F Int (λx. add_int x 9) 2));
        False ↦ None Held
      }
  }

proc go (left : List Bytes) (word : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Nil ↦ passed;
    Cons _ more ↦
      match chosen word {
        None ↦ failed;
        Some held ↦
          host_bind FullAccess Said Body
            (host_console
              FullAccess
              Said
              (write
                ConsoleStream.Stdout
                (match leq_int (ask held) 7 {
                  True ↦ b"l";
                  False ↦ b"g"
                })))
            (λ_. go more word)
      }
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦ go words word
  }"#,
    )
    .ends(&[
        (&["a"], ".", 8),
        (&["abc"], "g.", 7),
        (&["abcde"], "l.", 7),
        (&["abc", "d"], "gg.", 7),
    ]);
}

#[test]
fn a_kept_write_behind_a_name() {
    Program::new(
        r#"const Kept : Type = Option (HostIO FullAccess Said)

fn nat_of (octets : List UInt8) : Nat =
  match octets {
    Nil ↦ Zero;
    Cons _ rest ↦ Suc (nat_of rest)
  }

proc make (word : Bytes) (left : Nat) : HostIO FullAccess Kept visits [FS, Console] =
  match left {
    Zero ↦
      let kept : Kept =
        match eq_int (div_int 8 (size word)) 8 {
          True ↦
            Some
              (HostIO FullAccess Said)
              (host_console FullAccess Said (write ConsoleStream.Stdout b"never"));
          False ↦ None (HostIO FullAccess Said)
        }
      in
        host_pure FullAccess Kept kept;
    Suc more ↦
      host_bind FullAccess Said Kept
        (host_console FullAccess Said (write ConsoleStream.Stdout b"c"))
        (λ_. make word more)
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      host_bind FullAccess Kept Body
        (make word (nat_of (bytes_to_list word)))
        (λheld.
          match held {
            None ↦ say b"n" passed;
            Some _ ↦ say b"s" passed
          })
  }"#,
    )
    .ends(&[
        (&["a"], "cs.", 7),
        (&["ab"], "ccn.", 7),
        (&["a", "b"], "cs.", 7),
    ]);
}

#[test]
fn a_kept_write_in_one_arm() {
    Program::new(
        r#"const Kept : Type = Option (HostIO FullAccess Said)

fn nat_of (octets : List UInt8) : Nat =
  match octets {
    Nil ↦ Zero;
    Cons _ rest ↦ Suc (nat_of rest)
  }

proc make (word : Bytes) (left : Nat) : HostIO FullAccess Kept visits [FS, Console] =
  match left {
    Zero ↦
      let kept : Kept =
        match eq_int (div_int 8 (size word)) 8 {
          True ↦
            Some
              (HostIO FullAccess Said)
              (host_console FullAccess Said (write ConsoleStream.Stdout b"never"));
          False ↦ None (HostIO FullAccess Said)
        }
      in
        host_pure
          FullAccess
          Kept
          (match leq_int (size word) 2 {
            True ↦ kept;
            False ↦ None (HostIO FullAccess Said)
          });
    Suc more ↦
      host_bind FullAccess Said Kept
        (host_console FullAccess Said (write ConsoleStream.Stdout b"c"))
        (λ_. make word more)
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      host_bind FullAccess Kept Body
        (make word (nat_of (bytes_to_list word)))
        (λheld.
          match held {
            None ↦ say b"n" passed;
            Some _ ↦ say b"s" passed
          })
  }"#,
    )
    .ends(&[
        (&["a"], "cs.", 7),
        (&["ab"], "ccn.", 7),
        (&["abc"], "cccn.", 7),
    ]);
}

#[test]
fn a_kept_write_behind_two_names() {
    Program::new(
        r#"const Kept : Type = Option (HostIO FullAccess Said)

fn nat_of (octets : List UInt8) : Nat =
  match octets {
    Nil ↦ Zero;
    Cons _ rest ↦ Suc (nat_of rest)
  }

proc make (word : Bytes) (left : Nat) : HostIO FullAccess Kept visits [FS, Console] =
  match left {
    Zero ↦
      let
        kept : Kept =
          match eq_int (div_int 8 (size word)) 8 {
            True ↦
              Some
                (HostIO FullAccess Said)
                (host_console FullAccess Said (write ConsoleStream.Stdout b"never"));
            False ↦ None (HostIO FullAccess Said)
          };
        more : Int = div_int 9 (size word)
      in
        host_pure
          FullAccess
          Kept
          (match leq_int 2 more {
            True ↦ kept;
            False ↦ None (HostIO FullAccess Said)
          });
    Suc more ↦
      host_bind FullAccess Said Kept
        (host_console FullAccess Said (write ConsoleStream.Stdout b"c"))
        (λ_. make word more)
  }

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match words {
    Nil ↦ passed;
    Cons word rest ↦
      host_bind FullAccess Kept Body
        (make word (nat_of (bytes_to_list word)))
        (λheld.
          match held {
            None ↦ say b"n" passed;
            Some _ ↦ say b"s" passed
          })
  }"#,
    )
    .ends(&[
        (&["a"], "cs.", 7),
        (&["ab"], "ccn.", 7),
        (&["abc"], "cccn.", 7),
    ]);
}

/// `hinder` answers `None` in `leaves` places, and all that `walk` does for a word
/// follows on that answer.
fn walk_behind(leaves: usize) -> Program {
    let last = "match leq_int 9 (size word) { True ↦ Some Unit MkUnit; False ↦ None Unit }";
    let hinder = (0..leaves - 1).fold(last.to_string(), |rest, at| {
        let least = 13 + at;
        format!("match leq_int {least} (size word) {{ True ↦ None Unit; False ↦ {rest} }}")
    });
    Program::new(&format!(
        "fn hinder (word : Bytes) : Option Unit = {hinder}

proc look (left : List Bytes) (text : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match left {{ Nil ↦ say b\"0\" passed; Cons _ _ ↦ say text passed }}

proc walk (left : List Bytes) : HostIO FullAccess Body visits [FS, Console] = match left {{
  Nil ↦ passed;
  Cons word more ↦ match hinder word {{
    Some _ ↦ failed;
    None ↦ host_bind FullAccess Body Body (look more word)
      (λseen. match seen {{ ResourceBodyOk _ ↦ walk more; ResourceBodyErr _ ↦ failed }})
  }}
}}

proc pick (words : List Bytes) : HostIO FullAccess Body visits [FS, Console] = walk words"
    ))
}

/// Eight leaves and not one: an object that had all that follows once for each of
/// them would be more than twice as large.
#[test]
fn what_follows_a_choice_is_there_once() {
    let [one, eight] = [1, 8].map(walk_behind);
    one.build();
    eight.ends(&[
        (&[], ".", 7),
        (&["thirteenchars", "b"], "thirteenchars0.", 7),
        (&["0123456789"], ".", 8),
        (&["a", "b"], "a0.", 7),
    ]);
    let [one, eight] = [one, eight].map(|program| {
        let object = program.path("artifact/ken-entrypoint.o");
        std::fs::metadata(object).unwrap().len()
    });
    assert!(eight < 2 * one, "one leaf: {one}, eight: {eight}");
}

/// A bracket follows a choice between steps, or stands in an arm of one.
mod a_bracket_after_a_choice {
    use super::*;

    const DEFINITIONS: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer)

const Said : Type = Result IOError Unit

const Body : Type = ResourceBodyResult Int Int

const Closed : Type = Result ResourceError (ResourceBracketResult Int Int)

fn many (words : List Bytes) : Int = match words { Nil ↦ 0; Cons _ rest ↦ add_int 1 (many rest) }

fn code (n : Int) : ExitCode = ExitCode.Failure (int_to_uint8_raw (add_int n 3))

proc say (text : Bytes) : HostIO FullAccess Said visits [Console] =
  host_console FullAccess Said (write ConsoleStream.Stdout text)

proc says (text : Bytes) (n : Int) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess Said Int (say text) (λ_. host_pure FullAccess Int n)

proc writes (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (say b"body,") (λ_. host_pure FullAccess Body (ResourceBodyOk Int Int n))

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦ go (many words) }
"#;

    /// `go` gets the number of words.
    #[track_caller]
    fn ends(go: &str, rows: [(&str, i32); 4]) {
        let words: [&[&str]; 4] = [&[], &["1"], &["1", "2"], &["1", "2", "3"]];
        let rows: Vec<_> = std::iter::zip(words, rows)
            .map(|(words, (stdout, status))| (words, stdout, status))
            .collect();
        Program::whole(&format!("{DEFINITIONS}\n{go}")).ends(&rows);
    }

    /// `choice` answers `k`, then a buffer is opened for `body`.
    fn then_a_buffer(choice: &str, body: &str) -> String {
        format!(
            "proc go (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode ({choice})
    (λk. host_bind FullAccess Closed ExitCode (withBuffer FullAccess Int Int 8 (λ_. {body}))
      (λ_. host_pure FullAccess ExitCode (code k)))"
        )
    }

    /// Both arms answer `n`, so what follows holds one value under two names.
    const ANSWERS_N: &str =
        r#"match leq_int n 1 { True ↦ says b"few," n; False ↦ host_pure FullAccess Int n }"#;

    #[test]
    fn both_arms_answer_the_same_variable() {
        let expected = [
            ("few,body,", 3),
            ("few,body,", 4),
            ("body,", 5),
            ("body,", 6),
        ];
        ends(&then_a_buffer(ANSWERS_N, "writes n"), expected);
    }

    /// The body uses both names, each in a step of its own.
    #[test]
    fn the_body_uses_both_names() {
        let body = "host_bind FullAccess Body Body (writes n) (λ_. writes k)";
        let expected = [
            ("few,body,body,", 3),
            ("few,body,body,", 4),
            ("body,body,", 5),
            ("body,body,", 6),
        ];
        ends(&then_a_buffer(ANSWERS_N, body), expected);
    }

    /// A text is owned in another way than a number.
    #[test]
    fn both_arms_answer_the_same_text() {
        let go = r#"proc says_text (text : Bytes) (n : Bytes) : HostIO FullAccess Bytes visits [Console] =
  host_bind FullAccess Said Bytes (say text) (λ_. host_pure FullAccess Bytes n)

proc with_text (m : Int) (n : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Bytes ExitCode
    (match leq_int m 1 { True ↦ says_text b"few," n; False ↦ host_pure FullAccess Bytes n })
    (λk. host_bind FullAccess Closed ExitCode
      (withBuffer FullAccess Int Int 8 (λ_. host_bind FullAccess Said Body (say n) (λ_. writes m)))
      (λ_. host_bind FullAccess Said ExitCode (say k)
        (λ_. host_pure FullAccess ExitCode (code (add_int (bytes_length k) (bytes_length n))))))

proc go (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  with_text n (bytes_concat b"t" (match leq_int n 0 { True ↦ b"none,"; False ↦ b"some," }))"#;
        let expected = [
            ("few,tnone,body,tnone,", 15),
            ("few,tsome,body,tsome,", 15),
            ("tsome,body,tsome,", 15),
            ("tsome,body,tsome,", 15),
        ];
        ends(go, expected);
    }

    /// Control: the arms answer different values, so the answer always had a slot of its
    /// own.
    #[test]
    fn the_arms_answer_different_values() {
        let choice =
            r#"match leq_int n 1 { True ↦ says b"few," 1; False ↦ host_pure FullAccess Int n }"#;
        let expected = [
            ("few,body,", 4),
            ("few,body,", 4),
            ("body,", 5),
            ("body,", 6),
        ];
        ends(&then_a_buffer(choice, "writes n"), expected);
    }

    /// The arm for few words is `few`, the other one writes.
    fn beside_a_write(few: &str) -> String {
        format!(
            r#"proc go (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode
    (match leq_int n 1 {{ True ↦ {few}; False ↦ says b"many," n }})
    (λk. host_pure FullAccess ExitCode (code k))"#
        )
    }

    const PLAIN: &str =
        "match eq_int n 0 { True ↦ host_pure FullAccess Int 1; False ↦ host_pure FullAccess Int 2 }";
    const QUIET: &str =
        "withBuffer FullAccess Int Int 8 (λ_. host_pure FullAccess Body (ResourceBodyOk Int Int n))";

    /// The bracket ends a bind that is the scrutinee of another bind.
    #[test]
    fn a_bracket_at_the_end_of_an_inner_bind() {
        let few = format!(
            "host_bind FullAccess Closed Int (host_bind FullAccess Int Closed ({PLAIN}) (λ_. {QUIET}))
        (λ_. host_pure FullAccess Int n)"
        );
        ends(
            &beside_a_write(&few),
            [("", 3), ("", 4), ("many,", 5), ("many,", 6)],
        );
    }

    /// The same in a function of its own, with a choice and a body that write.
    #[test]
    fn a_function_that_ends_in_a_bracket() {
        let opens = r#"proc opens (n : Int) : HostIO FullAccess Closed visits [FS, Console] =
  host_bind FullAccess Int Closed
    (match eq_int n 0 { True ↦ says b"none," 1; False ↦ host_pure FullAccess Int 2 })
    (λ_. withBuffer FullAccess Int Int 8 (λ_. writes n))
"#;
        let go = beside_a_write("host_bind FullAccess Closed Int (opens n) (λ_. host_pure FullAccess Int n)");
        let expected = [("none,body,", 3), ("body,", 4), ("many,", 5), ("many,", 6)];
        ends(&format!("{opens}\n{go}"), expected);
    }

    /// Control: the same steps, with the binds nested to the right.
    #[test]
    fn a_bracket_in_the_middle_of_an_arm() {
        let few = format!(
            "host_bind FullAccess Int Int ({PLAIN})
        (λ_. host_bind FullAccess Closed Int ({QUIET}) (λ_. host_pure FullAccess Int n))"
        );
        ends(
            &beside_a_write(&few),
            [("", 3), ("", 4), ("many,", 5), ("many,", 6)],
        );
    }
}

/// A choice writes in one arm and answers a record or a pair, and a bracket follows. The
/// answer is judged field by field, as that of a constructor is.
mod a_choice_that_answers_a_record {
    use super::*;

    const DEFINITIONS: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer, withResource)

const Said : Type = Result IOError Unit

const Body : Type = ResourceBodyResult Int Int

const Closed : Type = Result ResourceError (ResourceBracketResult Int Int)

record Two { one : Int, other : Int }

fn many (words : List Bytes) : Int = match words { Nil ↦ 0; Cons _ rest ↦ add_int 1 (many rest) }

fn count (words : List Bytes) : Nat = match words { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }

fn code (n : Int) : ExitCode = ExitCode.Failure (int_to_uint8_raw (add_int n 3))

proc say (text : Bytes) : HostIO FullAccess Said visits [Console] =
  host_console FullAccess Said (write ConsoleStream.Stdout text)

proc writes (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (say b"body,") (λ_. host_pure FullAccess Body (ResourceBodyOk Int Int n))

proc buffer (n : Int) : HostIO FullAccess Closed visits [FS, Console] =
  withBuffer FullAccess Int Int 8 (λ_. writes n)
"#;

    const MAIN: &str = r#"proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps { ProgramCaps.MkProgramCaps cap ↦
    match input { MkProcessInput words _ _ ↦ go cap (count words) (many words) } }
"#;

    /// `more` is what a program defines. `go` gets a capability, and the number of words
    /// twice, as `i` and as `m`.
    fn program(more: &str, go: &str) -> Program {
        Program::whole(&format!(
            "{DEFINITIONS}
{more}

proc go (cap : Cap FullAccess) (i : Nat) (m : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  {go}

{MAIN}"
        ))
    }

    const WORDS: [&[&str]; 4] = [&[], &["1"], &["1", "2"], &["1", "2", "3"]];

    #[track_caller]
    fn ends(more: &str, go: &str, rows: [(&str, i32); 4]) {
        let rows: Vec<_> = std::iter::zip(WORDS, rows)
            .map(|(words, (stdout, status))| (words, stdout, status))
            .collect();
        program(more, go).ends(&rows);
    }

    /// For few words an arm writes and answers `first`, and else it answers `second`.
    fn choice(answer: &str, first: &str, second: &str) -> String {
        format!(
            r#"match leq_int m 1 {{
      True ↦ host_bind FullAccess Said ({answer}) (say b"few,") (λ_. host_pure FullAccess ({answer}) ({first}));
      False ↦ host_pure FullAccess ({answer}) ({second}) }}"#
        )
    }

    /// `choice` answers `k`, then a buffer is opened, and the program ends with `status`.
    fn then_a_buffer(answer: &str, choice: &str, status: &str) -> String {
        then("Closed", "buffer m", answer, choice, status)
    }

    /// The same with `bracket`, which answers a `closed`.
    fn then(closed: &str, bracket: &str, answer: &str, choice: &str, status: &str) -> String {
        format!(
            "host_bind FullAccess ({answer}) ExitCode ({choice})
    (λk. host_bind FullAccess ({closed}) ExitCode ({bracket})
      (λ_. host_pure FullAccess ExitCode (code ({status}))))"
        )
    }

    const M_THEN: [(&str, i32); 4] = [
        ("few,body,", 3),
        ("few,body,", 4),
        ("body,", 5),
        ("body,", 6),
    ];

    const TWO: &str = "{ one = m, other = 5 } : Two";
    const PAIR: &str = "mk_pair Int Int m 5";

    #[test]
    fn a_record() {
        let go = then_a_buffer("Two", &choice("Two", TWO, TWO), "k.one");
        ends("", &go, M_THEN);
    }

    #[test]
    fn a_pair() {
        let pair = choice("Pair Int Int", PAIR, PAIR);
        let go = then_a_buffer("Pair Int Int", &pair, "pair_fst Int Int k");
        ends("", &go, M_THEN);
    }

    /// Nothing reads the answer.
    #[test]
    fn a_pair_that_nothing_reads() {
        let pair = choice("Pair Int Int", PAIR, PAIR);
        ends("", &then_a_buffer("Pair Int Int", &pair, "m"), M_THEN);
    }

    #[test]
    fn a_constant() {
        let start = "const start : Pair Int Int = mk_pair Int Int 4 5";
        let pair = choice("Pair Int Int", "start", "start");
        let go = then_a_buffer("Pair Int Int", &pair, "pair_fst Int Int k");
        let expected = [
            ("few,body,", 7),
            ("few,body,", 7),
            ("body,", 7),
            ("body,", 7),
        ];
        ends(start, &go, expected);
    }

    #[test]
    fn a_pair_in_an_option() {
        let some = format!("Some (Pair Int Int) ({PAIR})");
        let option = choice("Option (Pair Int Int)", &some, &some);
        let status = "match k { None ↦ 9; Some p ↦ pair_fst Int Int p }";
        let go = then_a_buffer("Option (Pair Int Int)", &option, status);
        ends("", &go, M_THEN);
    }

    /// The file does not exist, so the body does not run.
    #[test]
    fn a_file_in_place_of_the_buffer() {
        let file = r#"withResource FullAccess Int Int cap b"zz_absent" ResourceOpenMode.ResourceRead
      (λ_. writes m)"#;
        let go = then(
            "Result FileError (ResourceBracketResult Int Int)",
            file,
            "Two",
            &choice("Two", TWO, TWO),
            "k.one",
        );
        ends("", &go, [("few,", 3), ("few,", 4), ("", 5), ("", 6)]);
    }

    /// The program of the report: each turn hands on the record, changed in one arm.
    #[test]
    fn a_loop_that_hands_it_on() {
        let rounds = r#"proc rounds (i : Nat) (n : Two) : HostIO FullAccess ExitCode visits [FS, Console] =
  match i {
    Zero ↦ host_pure FullAccess ExitCode (code (add_int n.one n.other));
    Suc r ↦ host_bind FullAccess Two ExitCode
      (match leq_int n.one 1 {
        True ↦ host_bind FullAccess Said Two (say b"few,")
          (λ_. host_pure FullAccess Two { n | one = add_int n.one 1 });
        False ↦ host_pure FullAccess Two n })
      (λk. host_bind FullAccess Closed ExitCode (buffer k.one) (λ_. rounds r k))
  }"#;
        let expected = [
            ("", 8),
            ("few,body,", 9),
            ("few,body,few,body,", 10),
            ("few,body,few,body,body,", 10),
        ];
        ends(rounds, "rounds i ({ one = 0, other = 5 } : Two)", expected);
    }

    /// A `let` keeps the record, since one field calls a function that `on` receives.
    #[test]
    fn a_kept_record_with_a_call_in_a_field() {
        let on = r#"proc on (i : Nat) (m : Int) (f : Int → Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  match i {
    Zero ↦ host_pure FullAccess ExitCode (code m);
    Suc r ↦ let k : Two = ({ one = m, other = f m } : Two) in host_bind FullAccess Two ExitCode
      (match leq_int m 1 {
        True ↦ host_bind FullAccess Said Two (say b"few,") (λ_. host_pure FullAccess Two k);
        False ↦ host_pure FullAccess Two k })
      (λj. host_bind FullAccess Closed ExitCode (buffer m) (λ_. on r j.other f))
  }"#;
        let expected = [
            ("", 3),
            ("few,body,", 5),
            ("body,body,", 7),
            ("body,body,body,", 9),
        ];
        ends(on, "on i m (λx. add_int x 1)", expected);
    }

    /// No choice: a record that is built between two buffers is bound as it stands.
    #[test]
    fn a_record_built_between_two_buffers() {
        let rounds = r#"proc rounds (i : Nat) (n : Two) : HostIO FullAccess ExitCode visits [FS, Console] =
  match i {
    Zero ↦ host_pure FullAccess ExitCode (code n.one);
    Suc r ↦ host_bind FullAccess Two ExitCode
      (host_bind FullAccess Closed Two (buffer n.one)
        (λ_. host_pure FullAccess Two { one = n.other, other = n.one }))
      (λk. host_bind FullAccess Closed ExitCode (buffer k.one) (λ_. rounds r k))
  }"#;
        let expected = [
            ("", 3),
            ("body,body,", 8),
            ("body,body,body,body,", 5),
            ("body,body,body,body,body,body,", 8),
        ];
        ends(rounds, &format!("rounds i ({TWO})"), expected);
    }

    /// A second choice answers what the first one answered, or what stood before both.
    #[test]
    fn two_choices() {
        let on = r#"proc on (m : Int) (n : Two) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Two ExitCode
    (match leq_int m 1 {
      True ↦ host_bind FullAccess Closed Two (buffer m) (λ_. host_pure FullAccess Two n);
      False ↦ host_pure FullAccess Two n })
    (λk. host_bind FullAccess Two ExitCode
      (match leq_int m 2 {
        True ↦ host_bind FullAccess Said Two (say b"again,") (λ_. host_pure FullAccess Two k);
        False ↦ host_pure FullAccess Two n })
      (λj. host_bind FullAccess Closed ExitCode (buffer m)
        (λ_. host_pure FullAccess ExitCode (code j.one))))"#;
        let expected = [
            ("body,again,body,", 3),
            ("body,again,body,", 4),
            ("again,body,", 5),
            ("body,", 6),
        ];
        ends(on, &format!("on m ({TWO})"), expected);
    }

    /// A program whose choice answers a value of `kind`. `first` and `second` stand in its
    /// first field, and `after` uses that field of `k`.
    fn with_field(record: bool, kind: &str, first: &str, second: &str, after: &str) -> Program {
        let (definition, field) = if record {
            (
                format!("record Held {{ held : {kind}, other : Int }}"),
                "k.held",
            )
        } else {
            (
                format!("data Held = MkHeld ({kind}) Int"),
                "(match k { MkHeld a _ ↦ a })",
            )
        };
        let of = |value: &str| {
            if record {
                format!("{{ held = ({value}), other = 5 }} : Held")
            } else {
                format!("MkHeld ({value}) 5")
            }
        };
        let go = format!(
            "host_bind FullAccess Held ExitCode ({})
    (λk. host_bind FullAccess Closed ExitCode (buffer m) (λ_. {}))",
            choice("Held", &of(first), &of(second)),
            after.replace("FIELD", field),
        );
        program(&definition, &go)
    }

    /// `ken run` ends both programs with `rows`. The record is refused with the words that
    /// refuse the constructor of the same fields, or it builds and ends as `ken run` does.
    #[track_caller]
    fn is_judged_as_a_constructor(
        kind: &str,
        [first, second]: [&str; 2],
        after: &str,
        rows: [(&str, i32); 4],
    ) {
        let [record, constructor] =
            [true, false].map(|record| with_field(record, kind, first, second, after));
        for program in [&record, &constructor] {
            for (words, (stdout, status)) in std::iter::zip(WORDS, rows) {
                let run = program.interpreted(words, Stdio::piped());
                let output = String::from_utf8_lossy(&run.stdout);
                assert_eq!(
                    (&*output, run.status.code()),
                    (stdout, Some(status)),
                    "{run:?}"
                );
            }
        }
        let [refused, expected] = [&record, &constructor].map(Program::refusal);
        assert_eq!(refused, expected);
        if refused.is_none() {
            for words in WORDS {
                let [interpreted, native] = record.lanes(words, Stdio::piped);
                assert_eq!(native, interpreted, "{words:?}");
            }
        }
    }

    #[test]
    fn a_field_that_holds_a_function() {
        let after = "host_pure FullAccess ExitCode (code (FIELD 1))";
        let rows = [
            ("few,body,", 4),
            ("few,body,", 5),
            ("body,", 4),
            ("body,", 4),
        ];
        is_judged_as_a_constructor("Int → Int", ["λx. add_int x m", "λx. x"], after, rows);
    }

    #[test]
    fn a_field_that_holds_an_action() {
        let after = "host_bind FullAccess Said ExitCode FIELD (λ_. host_pure FullAccess ExitCode (code m))";
        let rows = [
            ("few,body,A", 3),
            ("few,body,A", 4),
            ("body,B", 5),
            ("body,B", 6),
        ];
        is_judged_as_a_constructor(
            "HostIO FullAccess Said",
            [r#"say b"A""#, r#"say b"B""#],
            after,
            rows,
        );
    }

    /// The answer of the choice holds a field that is read from the result of a `match` or
    /// an `if`. The read is judged by the record under it.
    mod a_field_read_from_a_match {
        use super::*;

        const KEPT: &str = r#"const start : Two = { one = 2, other = 7 }

record Outer { inner : Two, more : Int }

fn kept (n : Int) : Two = ({ one = add_int n 1, other = 6 } : Two)

fn pick (o : Option Two) : Two = match o { None ↦ start; Some s ↦ s }

fn maybe (n : Int) : Option Two = match leq_int n 2 { True ↦ Some Two (kept n); False ↦ None Two }

fn grow (i : Nat) (t : Two) : Two =
  match i { Zero ↦ t; Suc r ↦ ({ one = add_int (grow r t).one 1, other = 4 } : Two) }"#;

        /// For few words the choice writes and answers a record that holds `read`.
        fn in_the_answer(read: &str) -> String {
            let first = format!("{{ one = {read}, other = 5 }} : Two");
            let answer = choice("Two", &first, "{ one = 7, other = m } : Two");
            then_a_buffer("Two", &answer, "add_int k.one k.other")
        }

        #[track_caller]
        fn ends_with(go: &str, [none, one]: [i32; 2]) {
            let expected = [
                ("few,body,", none),
                ("few,body,", one),
                ("body,", 12),
                ("body,", 13),
            ];
            ends(KEPT, go, expected);
        }

        const CHOICE: &str = "(match leq_int m 0 { True ↦ kept m; False ↦ start })";

        #[test]
        fn a_match() {
            ends_with(&in_the_answer(&format!("{CHOICE}.one")), [9, 10]);
        }

        #[test]
        fn an_if() {
            let read = "(if leq_int m 0 then kept m else start).one";
            ends_with(&in_the_answer(read), [9, 10]);
        }

        #[test]
        fn a_match_on_an_option() {
            ends_with(&in_the_answer("(pick (maybe m)).one"), [9, 10]);
        }

        /// The field is bound before the choice, and the answer holds the bound number.
        #[test]
        fn a_field_that_a_let_keeps() {
            let go = format!(
                "let n : Int = (pick (maybe m)).one in {}",
                in_the_answer("n")
            );
            ends_with(&go, [9, 10]);
        }

        #[test]
        fn the_number_alone_is_the_answer() {
            let read = choice("Int", "(pick (maybe m)).one", "m");
            ends(
                KEPT,
                &then_a_buffer("Int", &read, "k"),
                [
                    ("few,body,", 4),
                    ("few,body,", 5),
                    ("body,", 5),
                    ("body,", 6),
                ],
            );
        }

        #[test]
        fn a_read_of_a_read() {
            let outer = |inner: &str| format!("({{ inner = {inner}, more = 1 }} : Outer)");
            let read = format!(
                "(match leq_int m 0 {{ True ↦ {}; False ↦ {} }}).inner.one",
                outer("kept m"),
                outer("start"),
            );
            ends_with(&in_the_answer(&read), [9, 10]);
        }

        #[test]
        fn either_half_of_a_pair() {
            let pair =
                "(match leq_int m 0 { True ↦ mk_pair Int Int 1 3; False ↦ mk_pair Int Int 2 m })";
            ends_with(&in_the_answer(&format!("{pair}.1")), [9, 10]);
            ends_with(&in_the_answer(&format!("{pair}.2")), [11, 9]);
        }

        /// The record is the result of a call.
        #[test]
        fn a_result_of_a_function_that_calls_itself() {
            ends_with(&in_the_answer("(grow i (kept m)).one"), [9, 11]);
        }

        /// One program for each of `reads`, which both arms of the choice answer. `ken run`
        /// ends each with `rows`, so a refusal says nothing about the program itself.
        #[track_caller]
        fn runs<const N: usize>(
            kind: &str,
            reads: [&str; N],
            after: &str,
            rows: [(&str, i32); 4],
        ) -> [Program; N] {
            let held = format!(
                "record Held {{ held : {kind}, size : Int }}

fn holds (value : {kind}) (n : Int) : Held = ({{ held = value, size = n }} : Held)

fn later (i : Nat) (value : {kind}) (n : Int) : Held =
  match i {{ Zero ↦ holds value n; Suc r ↦ later r value n }}"
            );
            reads.map(|read| {
                let answer = if read.ends_with(".held") { kind } else { "Int" };
                let go = format!(
                    "host_bind FullAccess ({answer}) ExitCode ({})
    (λk. host_bind FullAccess Closed ExitCode (buffer m) (λ_. {after}))",
                    choice(answer, read, read),
                );
                let program = program(&held, &go);
                for (words, (stdout, status)) in std::iter::zip(WORDS, rows) {
                    let run = program.interpreted(words, Stdio::piped());
                    let output = String::from_utf8_lossy(&run.stdout);
                    assert_eq!(
                        (&*output, run.status.code()),
                        (stdout, Some(status)),
                        "{run:?}"
                    );
                }
                program
            })
        }

        /// A transition sentinel: it ends when native code hands a function or an action
        /// out of a choice.
        #[track_caller]
        fn are_refused<const N: usize>(programs: [Program; N]) {
            for program in programs {
                assert!(program.refusal().is_some());
            }
        }

        #[test]
        fn a_field_that_holds_a_function() {
            let reads = [
                "(match leq_int m 0 { True ↦ holds (λx. add_int x 1) m; False ↦ holds (λx. x) m }).held",
                "(if leq_int m 0 then holds (λx. add_int x 1) m else holds (λx. x) m).held",
            ];
            let after = "host_pure FullAccess ExitCode (code (k 1))";
            let rows = [
                ("few,body,", 5),
                ("few,body,", 4),
                ("body,", 4),
                ("body,", 4),
            ];
            are_refused(runs("Int → Int", reads, after, rows));
        }

        #[test]
        fn a_function_read_from_the_result_of_a_call() {
            let reads = ["(later i (λx. add_int x 1) m).held"];
            let after = "host_pure FullAccess ExitCode (code (k m))";
            let rows = [
                ("few,body,", 4),
                ("few,body,", 5),
                ("body,", 6),
                ("body,", 7),
            ];
            are_refused(runs("Int → Int", reads, after, rows));
        }

        /// Refused, or right: the function is not what the program reads.
        #[test]
        fn a_number_beside_a_function() {
            let reads = [
                "(match leq_int m 0 { True ↦ holds (λx. add_int x 1) m; False ↦ holds (λx. x) 4 }).size",
                "(if leq_int m 0 then holds (λx. add_int x 1) m else holds (λx. x) 4).size",
            ];
            let after = "host_pure FullAccess ExitCode (code k)";
            let rows = [
                ("few,body,", 3),
                ("few,body,", 7),
                ("body,", 7),
                ("body,", 7),
            ];
            for program in runs("Int → Int", reads, after, rows) {
                if program.refusal().is_none() {
                    for words in WORDS {
                        let [interpreted, native] = program.lanes(words, Stdio::piped);
                        assert_eq!(native, interpreted, "{words:?}");
                    }
                }
            }
        }

        #[test]
        fn a_field_that_holds_an_action() {
            let reads = [
                r#"(match leq_int m 0 { True ↦ holds (say b"A") m; False ↦ holds (say b"B") m }).held"#,
                r#"(if leq_int m 0 then holds (say b"A") m else holds (say b"B") m).held"#,
            ];
            let after = "host_bind FullAccess Said ExitCode k (λ_. host_pure FullAccess ExitCode (code m))";
            let rows = [
                ("few,body,A", 3),
                ("few,body,B", 4),
                ("body,B", 5),
                ("body,B", 6),
            ];
            are_refused(runs("HostIO FullAccess Said", reads, after, rows));
        }
    }
}

/// A procedure that calls itself performs two steps in sequence that each hold a match. If
/// a bind around them or between them is performed, both matches are roots of the procedure,
/// and one call runs both. Such a bind stays data, with one match above the two.
mod a_loop_that_reads_twice {
    use super::*;

    /// `get` reads up to three octets, and `get_or_keep` only if there is a word.
    const DEFINITIONS: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc get : HostIO FullAccess Bytes visits [Console] =
  host_bind FullAccess (Result IOError ReadResult) Bytes
    (host_console FullAccess (Result IOError ReadResult) (read ConsoleStream.Stdin 3))
    (λanswer. match answer {
      Err _ ↦ host_pure FullAccess Bytes b"E";
      Ok ReadResult.Eof ↦ host_pure FullAccess Bytes b"F";
      Ok (ReadResult.Chunk octets) ↦ host_pure FullAccess Bytes octets
    })

proc get_or_keep (words : List Bytes) (kept : Bytes) : HostIO FullAccess Bytes visits [Console] =
  match words {
    Nil ↦ host_pure FullAccess Bytes kept;
    Cons _ _ ↦ host_bind FullAccess Bytes Bytes get (λoctets. host_pure FullAccess Bytes octets)
  }

proc end (last : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout last))
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure 7))

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [Console] =
  match input { MkProcessInput words _ _ ↦ go words b"start" }
"#;

    /// `go` takes the words and what it kept, first `start`. The outputs are those for no,
    /// one, two and three words.
    #[track_caller]
    fn ends(go: &str, outputs: [&str; 4]) {
        let words: [&[&str]; 4] = [&[], &["1"], &["1", "2"], &["1", "2", "3"]];
        let rows: Vec<_> = std::iter::zip(words, outputs)
            .map(|(words, stdout)| (words, stdout, 7))
            .collect();
        let program = Program::whole(&format!("{DEFINITIONS}\n{go}"));
        program.reads("abcdefghijklmnopqrstuvwxyz");
        program.ends(&rows);
    }

    /// `go` performs `turn` for each word, which ends in a call of `go`.
    fn go(turn: &str) -> String {
        format!(
            "proc go (words : List Bytes) (last : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  match words {{ Nil ↦ end last; Cons _ more ↦ {turn} }}"
        )
    }

    #[test]
    fn a_choice_and_a_match() {
        let turn = "host_bind FullAccess Bytes ExitCode (get_or_keep more last)
    (λa. host_bind FullAccess Bytes ExitCode get (λb. go more (bytes_concat a b)))";
        ends(&go(turn), ["start", "startabc", "abcdefghi", "ghijklmno"]);
    }

    #[test]
    fn two_choices() {
        let turn = "host_bind FullAccess Bytes ExitCode (get_or_keep more last)
    (λa. host_bind FullAccess Bytes ExitCode (get_or_keep more last)
      (λb. go more (bytes_concat a b)))";
        ends(
            &go(turn),
            ["start", "startstart", "abcdefabcdef", "ghijklghijkl"],
        );
    }

    #[test]
    fn three_choices() {
        let turn = "host_bind FullAccess Bytes ExitCode (get_or_keep more last)
    (λa. host_bind FullAccess Bytes ExitCode (get_or_keep more last)
      (λb. host_bind FullAccess Bytes ExitCode (get_or_keep more last)
        (λc. go more (bytes_concat a (bytes_concat b c)))))";
        let outputs = [
            "start",
            "startstartstart",
            "abcdefghiabcdefghiabcdefghi",
            "jklmnopqrjklmnopqrjklmnopqr",
        ];
        ends(&go(turn), outputs);
    }

    /// Each arm has two in sequence, so two binds stay data.
    #[test]
    fn two_in_each_of_two_arms() {
        let turn = r#"match last {
    b"start" ↦ host_bind FullAccess Bytes ExitCode (get_or_keep more last)
      (λa. host_bind FullAccess Bytes ExitCode get (λb. go more (bytes_concat a b)));
    _ ↦ host_bind FullAccess Bytes ExitCode (get_or_keep more b"z")
      (λa. host_bind FullAccess Bytes ExitCode get (λb. go more (bytes_concat b a)))
  }"#;
        ends(&go(turn), ["start", "startabc", "ghiz", "mnoz"]);
    }

    /// One arm is `get` itself and holds no match of its own.
    const OR_GET: &str =
        "proc or_get (words : List Bytes) (kept : Bytes) : HostIO FullAccess Bytes visits [Console] =
  match words { Nil ↦ host_pure FullAccess Bytes kept; Cons _ _ ↦ get }";

    /// A bind around a bind.
    const MARKED: &str =
        r#"host_bind FullAccess Bytes Bytes get (λv. host_pure FullAccess Bytes (bytes_concat v b"-"))"#;

    /// Both matches come after the choice.
    #[test]
    fn two_after_a_choice() {
        let turn = format!(
            "host_bind FullAccess Bytes ExitCode (or_get more last)
    (λa. host_bind FullAccess Bytes ExitCode ({MARKED})
      (λb. host_bind FullAccess Bytes ExitCode get
        (λc. go more (bytes_concat a (bytes_concat b c)))))"
        );
        ends(
            &format!("{OR_GET}\n\n{}", go(&turn)),
            [
                "start",
                "startabc-def",
                "abcdef-ghijkl-mno",
                "jklmno-pqrstu-vwx",
            ],
        );
    }

    #[test]
    fn two_binds_around_binds_after_a_choice() {
        let turn = format!(
            "host_bind FullAccess Bytes ExitCode (or_get more last)
    (λa. host_bind FullAccess Bytes ExitCode ({MARKED})
      (λb. host_bind FullAccess Bytes ExitCode ({MARKED})
        (λc. go more (bytes_concat a (bytes_concat b c)))))"
        );
        ends(
            &format!("{OR_GET}\n\n{}", go(&turn)),
            [
                "start",
                "startabc-def-",
                "abcdef-ghi-jkl-mno-",
                "jklmno-pqr-stu-vwx-",
            ],
        );
    }

    /// Both matches stand in one arm of the choice.
    #[test]
    fn two_in_a_choice() {
        let turn = format!(
            "host_bind FullAccess Bytes ExitCode (match more {{
      Nil ↦ host_pure FullAccess Bytes last;
      Cons _ _ ↦ host_bind FullAccess Bytes Bytes ({MARKED})
        (λx. host_bind FullAccess Bytes Bytes get (λy. host_pure FullAccess Bytes (bytes_concat x y)))
    }})
    (λa. go more (bytes_concat last a))"
        );
        ends(
            &go(&turn),
            [
                "start",
                "startstart",
                "startabc-defstartabc-def",
                "startabc-defghi-jklstartabc-defghi-jkl",
            ],
        );
    }

    #[test]
    fn a_let_before_them() {
        let turn = r#"let kept : Bytes = bytes_concat last b"-" in
    host_bind FullAccess Bytes ExitCode (get_or_keep more kept)
      (λa. host_bind FullAccess Bytes ExitCode get (λb. go more (bytes_concat a b)))"#;
        ends(
            &go(turn),
            ["start", "start-abc", "abcdef-ghi", "ghijkl-mno"],
        );
    }

    #[test]
    fn two_procedures_that_call_each_other() {
        let back = "proc back (words : List Bytes) (last : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  match words {
    Nil ↦ end last;
    Cons _ more ↦ host_bind FullAccess Bytes ExitCode get (λa. go more (bytes_concat last a))
  }";
        let turn = "host_bind FullAccess Bytes ExitCode (get_or_keep more last)
    (λa. host_bind FullAccess Bytes ExitCode get (λb. back more (bytes_concat a b)))";
        ends(
            &format!("{back}\n\n{}", go(turn)),
            ["start", "startabc", "abcdefghi", "abcdefghijkl"],
        );
    }
}
