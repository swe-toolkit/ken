//! LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL: `host_bind (step x) (λv. ...)`
//! inside a recursive function, where `step` is that function's own parameter,
//! builds natively and equals the interpreter.
//!
//! This is the shape of a loop that reads a file and hands each piece to its
//! caller's step. Before the repair the bind did not recognise the call as one
//! that performs its I/O, and read the step's answer as a tree of operations.
//! With a step of one argument the build was refused. With two or more it
//! succeeded, and the program trapped once the step had run, until
//! LANG-NATIVE-HOST-CALL-AS-DATA refused every such call by name.
//!
//! **Promise classes.** That both lanes agree is a durable invariant
//! (`spec/40-runtime/42-evaluation.md` §6.4). Each output and status is a
//! normative compatibility vector, read off the program. The refusal at the
//! end is a transition sentinel, and names what retires it.
//!
//! **MEASURED:** the status, standard output and standard error of both lanes,
//! with a one-byte and with a two-byte argument. **CLAIMED:** a bind reads the
//! answer of such a call wherever the call stands in its first half: alone, in
//! an arm or a `let` at any depth of binders, or before another bind; and the
//! arms may belong to a type that holds itself in a list or an option, with every
//! field of the arm read as the interpreter reads it
//! (LANG-NATIVE-BIND-MATCH-ON-LISTED-CHILDREN). **GAP:** a parameter of two or
//! three arguments only where the call stands alone; one that changes from turn
//! to turn belongs to
//! `RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION`.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// `tell t n` writes `t` and answers `n + 1`. `say t n` writes `t` and exits
/// with `n`. `half` is `Some 4` for 1 and `None` otherwise.
const PRELUDE: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Buffer (BufferHandle)
import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBracketResult, ResourceBracketOk,
    withBuffer, withResource)

fn half (n : Int) : Option Int =
  match eq_int n (1 : Int) { True ↦ Some Int (4 : Int); False ↦ None Int }

proc tell (text : Bytes) (n : Int) : HostIO AFull Int visits [FS, Console] =
  host_bind AFull (Result IOError Unit) Int
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λw. host_pure AFull Int (add_int n (1 : Int)))

proc say (text : Bytes) (n : Int) : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull (Result IOError Unit) ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λw. host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw n)))

proc plain (n : Int) : HostIO AFull Int visits [FS, Console] = tell (bytes_encode "x") n

proc many (fuel : Nat) (n : Int) : HostIO AFull Int visits [FS, Console] =
  match fuel {
    Zero ↦ host_pure AFull Int n;
    Suc less ↦ host_bind AFull Int Int (tell (bytes_encode "r") n) (λv. many less v)
  }

proc plus_ten (n : Int) (buffer : BufferHandle)
  : HostIO AFull (ResourceBodyResult Unit Int) visits [FS] =
  host_pure AFull (ResourceBodyResult Unit Int) (ResourceBodyOk Unit Int (add_int n (10 : Int)))

proc step_plus_ten (step : Int → HostIO AFull Int) (n : Int) (buffer : BufferHandle)
  : HostIO AFull (ResourceBodyResult Unit Int) visits [FS, Console] =
  host_bind AFull Int (ResourceBodyResult Unit Int) (step n)
    (λv. host_pure AFull (ResourceBodyResult Unit Int) (ResourceBodyOk Unit Int (add_int v (10 : Int))))
"#;

const EXIT_V: &str = r"(λv. host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw v)))";
const ON_TO_THE_END: &str = "loop step fuel less n";
const PLAIN_STEP: &str = r#"(λq. tell (bytes_encode "x") q)"#;

/// A program whose `loop` takes two turns before it runs `last`. `n` starts at
/// the length of the argument and `fuel` stays 2.
fn looping(last: &str, turn: &str, step: &str) -> String {
    let main = main(&format!(
        "loop {step} (Suc (Suc Zero)) (Suc (Suc Zero)) (bytes_length argument)"
    ));
    format!(
        r#"
proc loop (step : Int → HostIO AFull Int) (fuel : Nat) (turns : Nat) (n : Int)
  : HostIO AFull ExitCode visits [FS, Console] =
  match turns {{ Zero ↦ {last}; Suc less ↦ {turn} }}
{main}"#
    )
}

fn main(body: &str) -> String {
    format!(
        r#"
proc main (input : ProcessInput) (caps : ProgramCaps AFull)
  : HostIO AFull ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _environment _cwd ↦ match arguments {{
      Nil ↦ host_pure AFull ExitCode ExitCode.Success;
      Cons argument _rest ↦ {body}
    }}
  }}
"#
    )
}

/// `first` bound to an exit with its answer.
fn exit_with(first: &str) -> String {
    format!("host_bind AFull Int ExitCode ({first}) {EXIT_V}")
}

/// What the interpreter and the native program do with "a" and with "aa": the
/// status, standard output and standard error, or the native refusal.
fn lanes(program: &str) -> [String; 2] {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    std::fs::write(&source, format!("{PRELUDE}{program}")).unwrap();
    std::fs::write(directory.path().join("input.bin"), "payload").unwrap();
    let ken = |command: &str| {
        let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
        ken.arg(command).arg(&source);
        ken
    };
    let run = |command: &dyn Fn() -> Command| {
        ["a", "aa"]
            .map(|argument| {
                let output = command()
                    .arg(argument)
                    .current_dir(directory.path())
                    .output()
                    .unwrap();
                let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
                answer(output.status.code(), &stdout, &stderr)
            })
            .join("; ")
    };
    let interpreted = run(&|| {
        let mut command = ken("run");
        command.arg("--");
        command
    });
    let built = ken("native-build")
        .arg(directory.path().join("artifact"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    let native = if built.status.success() {
        run(&|| Command::new(directory.path().join("artifact/ken-starter")))
    } else {
        format!("refused: {}", String::from_utf8_lossy(&built.stderr))
    };
    [interpreted, native]
}

fn answer(status: Option<i32>, stdout: &str, stderr: &str) -> String {
    format!("{status:?} {stdout:?} {stderr:?}")
}

/// Both lanes exit with the status and write the text given for "a" and "aa".
#[track_caller]
fn assert_lanes_agree(program: &str, expected: [(i32, &str); 2]) {
    let both = expected
        .map(|(status, stdout)| answer(Some(status), stdout, ""))
        .join("; ");
    assert_eq!(lanes(program), [both.clone(), both]);
}

#[test]
fn a_step_after_the_last_turn() {
    let program = looping(&exit_with("step n"), ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(2, "x"), (3, "x")]);
}

#[test]
fn a_step_given_by_name() {
    let program = looping(&exit_with("step n"), ON_TO_THE_END, "plain");
    assert_lanes_agree(&program, [(2, "x"), (3, "x")]);
}

/// Each turn hands its answer to the next.
#[test]
fn a_step_on_every_turn() {
    let turn = r"host_bind AFull Int ExitCode (step n) (λv. loop step fuel less v)";
    let program = looping(&exit_with("step n"), turn, PLAIN_STEP);
    assert_lanes_agree(&program, [(4, "xxx"), (5, "xxx")]);
}

#[test]
fn a_step_that_writes_nothing() {
    let turn = r"host_bind AFull Int ExitCode (step n) (λv. loop step fuel less v)";
    let step = r"(λq. host_pure AFull Int (add_int q (3 : Int)))";
    let program = looping(&exit_with("step n"), turn, step);
    assert_lanes_agree(&program, [(10, ""), (11, "")]);
}

#[test]
fn a_step_that_is_itself_a_loop() {
    let turn = r"host_bind AFull Int ExitCode (step n) (λv. loop step fuel less v)";
    let program = looping(&exit_with("step n"), turn, r"(λq. many (Suc (Suc Zero)) q)");
    assert_lanes_agree(&program, [(7, "rrrrrr"), (8, "rrrrrr")]);
}

/// The next turn's step calls this turn's.
#[test]
fn a_step_that_grows_on_every_turn() {
    let turn = r#"loop (λq. host_bind AFull Int Int (tell (bytes_encode "y") q) (λr. step r))
      fuel less n"#;
    let program = looping(&exit_with("step n"), turn, PLAIN_STEP);
    assert_lanes_agree(&program, [(4, "yyx"), (5, "yyx")]);
}

#[test]
fn two_steps_one_after_the_other() {
    let last = format!(
        r"host_bind AFull Int ExitCode (step n) (λu. {})",
        exit_with("step (mul_int u (2 : Int))")
    );
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(5, "xx"), (7, "xx")]);
}

/// The first half of the bind is a bind of its own.
#[test]
fn a_step_in_a_bind_inside_the_first_half() {
    let last = exit_with(r"host_bind AFull Int Int (step n) (λu. step (mul_int u (2 : Int)))");
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(5, "xx"), (7, "xx")]);
}

#[test]
fn a_step_in_one_arm() {
    let last =
        exit_with("match eq_int n (1 : Int) { True ↦ step n; False ↦ host_pure AFull Int n }");
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(2, "x"), (2, "")]);
}

/// The arm binds one name between `step`'s binder and its call.
#[test]
fn a_step_under_a_field_of_its_arm() {
    let last = exit_with("match half n { Some k ↦ step k; None ↦ step (add_int n (3 : Int)) }");
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(5, "x"), (6, "x")]);
}

/// The arm of a recursive type binds a hypothesis beside its field.
#[test]
fn a_step_under_a_recursive_field() {
    let last = exit_with("match fuel { Suc k ↦ step n; Zero ↦ host_pure AFull Int n }");
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(2, "x"), (3, "x")]);
}

/// Normalization keeps this `let`, because a division can fault, and moves it in
/// front of the bind.
#[test]
fn a_step_after_a_let() {
    let last = exit_with("let k : Int = div_int (12 : Int) n in step (add_int k k)");
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(25, "x"), (13, "x")]);
}

/// In an arm the `let` stays where it is, and binds one more name between
/// `step`'s binder and its call.
#[test]
fn a_step_under_a_let_in_an_arm() {
    let last = exit_with(
        "match half n {
        Some j ↦ let k : Int = div_int (12 : Int) n in step (add_int k j);
        None ↦ host_pure AFull Int n }",
    );
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(17, "x"), (2, "")]);
}

#[test]
fn a_step_under_two_arms() {
    let last = exit_with(
        "match half n {
        Some k ↦ match fuel { Suc j ↦ step (add_int k n); Zero ↦ step k };
        None ↦ host_pure AFull Int n }",
    );
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(6, "x"), (2, "")]);
}

/// A tree `T` whose `Node` has these fields, in front of `rest`. `mk 1` is
/// `Leaf 4`; `mk n` is the given node for any other `n`.
fn with_tree(fields: &str, node: &str, rest: &str) -> String {
    format!(
        "
data T = Node {fields} | Leaf Int

fn mk (n : Int) : T = match eq_int n (1 : Int) {{ True ↦ Leaf (4 : Int); False ↦ {node} }}
{rest}"
    )
}

/// `first` is bound to the exit after two turns.
fn on_a_tree(fields: &str, node: &str, first: &str) -> String {
    with_tree(
        fields,
        node,
        &looping(&exit_with(first), ON_TO_THE_END, PLAIN_STEP),
    )
}

const STEP_IN_BOTH_ARMS: &str =
    "match mk n { Node k r ↦ step k; Leaf k ↦ step (add_int k (30 : Int)) }";

/// The control for the two rows after it: a field that is the type itself.
#[test]
fn a_step_chosen_by_a_match_on_a_tree() {
    let program = on_a_tree("Int T", "Node n (Leaf n)", STEP_IN_BOTH_ARMS);
    assert_lanes_agree(&program, [(35, "x"), (3, "x")]);
}

/// An arm binds a result for a field that holds the type inside a list too. A
/// bind that does not count it takes the arm for a function, not for a call.
#[test]
fn a_step_chosen_by_a_match_on_a_tree_with_a_list_of_children() {
    let program = on_a_tree("Int (List T)", "Node n (Nil T)", STEP_IN_BOTH_ARMS);
    assert_lanes_agree(&program, [(35, "x"), (3, "x")]);
}

#[test]
fn a_step_chosen_by_a_match_on_a_tree_with_an_optional_child() {
    let program = on_a_tree("Int (Option T)", "Node n (None T)", STEP_IN_BOTH_ARMS);
    assert_lanes_agree(&program, [(35, "x"), (3, "x")]);
}

/// The arms call a recursive function, and the loop takes no function at all.
/// First the control, then a list of children.
#[test]
fn a_loop_chosen_by_a_match_on_a_tree() {
    let rest = format!(
        "
proc loop (turns : Nat) (n : Int) : HostIO AFull ExitCode visits [FS, Console] =
  match turns {{
    Zero ↦ {};
    Suc less ↦ loop less n
  }}
{}",
        exit_with("match mk n { Node k r ↦ many (Suc (Suc Zero)) k; Leaf k ↦ many (Suc Zero) k }"),
        main("loop (Suc (Suc Zero)) (bytes_length argument)")
    );
    for (fields, node) in [
        ("Int T", "Node n (Leaf n)"),
        ("Int (List T)", "Node n (Nil T)"),
    ] {
        assert_lanes_agree(&with_tree(fields, node, &rest), [(5, "r"), (4, "rr")]);
    }
}

/// The arm reads every field: the number before the list, the first child, and
/// the number after the list. With one name too few or too many between them,
/// it would read a neighbour.
#[test]
fn a_step_reads_the_fields_around_a_list_of_children() {
    let program = on_a_tree(
        "Int (List T) Int",
        "Node n (Cons T (Leaf (5 : Int)) (Nil T)) (mul_int n (10 : Int))",
        "match mk (add_int n (1 : Int)) {
        Node k cs j ↦ match cs {
          Cons c _ ↦ match c { Leaf l ↦ step (add_int j (add_int k l)); Node _ _ _ ↦ step k };
          Nil ↦ step j };
        Leaf k ↦ step k }",
    );
    assert_lanes_agree(&program, [(28, "x"), (39, "x")]);
}

/// Two fields hold the type in a container, and one is the type itself.
#[test]
fn a_step_reads_the_fields_around_two_containers_and_a_child() {
    let program = on_a_tree(
        "Int (List T) Int (Option T) T Int",
        "Node n (Nil T) (mul_int n (10 : Int)) (Some T (Leaf n)) (Leaf (7 : Int)) (mul_int n (20 : Int))",
        "match mk (add_int n (1 : Int)) {
        Node a cs b o t c ↦ match t {
          Leaf l ↦ step (add_int (add_int a (add_int b c)) l);
          Node _ _ _ _ _ _ ↦ step b };
        Leaf k ↦ step k }",
    );
    assert_lanes_agree(&program, [(70, "x"), (101, "x")]);
}

#[test]
fn two_steps_in_a_bind_under_an_arm() {
    let last = exit_with(
        r"match half n {
        Some k ↦ host_bind AFull Int Int (step k) (λz. step (add_int z k));
        None ↦ host_pure AFull Int n }",
    );
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(10, "xx"), (2, "")]);
}

/// A buffer opened in the last turn; `body` is its body and `last` what
/// follows its answer `r`.
fn bracket(body: &str, last: &str) -> String {
    format!(
        r"host_bind AFull (Result ResourceError (ResourceBracketResult Unit Int)) ExitCode
      (withBuffer AFull Unit Int (16 : Int) ({body}))
      (λo. match o {{
        Ok (ResourceBracketOk r) ↦ {last};
        Ok _ ↦ host_pure AFull ExitCode (ExitCode.Failure (60 : UInt8));
        Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (61 : UInt8)) }})"
    )
}

const EXIT_R: &str = "host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw r))";

#[test]
fn a_step_before_a_bracket() {
    let last = format!(
        r"host_bind AFull Int ExitCode (step n) (λv. {})",
        bracket("plus_ten v", EXIT_R)
    );
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(12, "x"), (13, "x")]);
}

#[test]
fn a_step_after_a_bracket() {
    let last = bracket("plus_ten n", &exit_with("step r"));
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(12, "x"), (13, "x")]);
}

#[test]
fn a_step_inside_a_bracket() {
    let last = bracket("step_plus_ten step n", EXIT_R);
    let program = looping(&last, ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(12, "x"), (13, "x")]);
}

/// The buffer's outcome is settled in an inner bind, and the outer bind calls
/// the step. Erasure runs the outer bind inside the inner one's arm
/// (RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET), away from where it was written.
#[test]
fn a_step_after_a_bracket_settled_in_an_inner_bind() {
    let settled = |answer: &str| {
        format!(
            r"host_bind AFull Int ExitCode
      (host_bind AFull (Result ResourceError (ResourceBracketResult Unit Int)) Int
        (withBuffer AFull Unit Int (16 : Int) (plus_ten n))
        (λo. match o {{
          Ok (ResourceBracketOk r) ↦ {answer};
          Ok _ ↦ host_pure AFull Int (60 : Int);
          Err _ ↦ host_pure AFull Int (61 : Int) }}))
      (λz. {})",
            exit_with("step (add_int z n)")
        )
    };
    let program = looping(&settled("host_pure AFull Int r"), ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(13, "x"), (15, "x")]);
    let program = looping(&settled("step r"), ON_TO_THE_END, PLAIN_STEP);
    assert_lanes_agree(&program, [(14, "xx"), (16, "xx")]);
}

/// The loop of a program that reads a file: it runs inside the file's and the
/// buffer's brackets, and a helper matches the step's `Result`.
#[test]
fn a_loop_inside_a_file_and_a_buffer() {
    let program = format!(
        r#"
proc note (buffer : BufferHandle) (seen : Int) : HostIO AFull (Result Unit Int) visits [FS, Console] =
  host_bind AFull Int (Result Unit Int) (tell (bytes_encode "n") seen)
    (λv. host_pure AFull (Result Unit Int) (Ok Unit Int v))

proc chunk (step : Int → HostIO AFull (Result Unit Int)) (n : Int)
  : HostIO AFull (ResourceBodyResult Unit Int) visits [FS, Console] =
  host_bind AFull (Result Unit Int) (ResourceBodyResult Unit Int) (step (add_int n (3 : Int)))
    (λstepped. match stepped {{
      Err _ ↦ host_pure AFull (ResourceBodyResult Unit Int) (ResourceBodyOk Unit Int (91 : Int));
      Ok updated ↦ host_pure AFull (ResourceBodyResult Unit Int) (ResourceBodyOk Unit Int updated) }})

proc loop (file : Resource ResourceKind.FsHandle) (step : Int → HostIO AFull (Result Unit Int)) (turns : Nat) (n : Int)
  : HostIO AFull (ResourceBodyResult Unit Int) visits [FS, Console] =
  match turns {{ Zero ↦ chunk step n; Suc less ↦ loop file step less n }}

proc buffer_body (n : Int) (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle)
  : HostIO AFull (ResourceBodyResult Unit Int) visits [FS, Console] =
  loop file (note buffer) (Suc (Suc Zero)) n

proc file_body (n : Int) (file : Resource ResourceKind.FsHandle)
  : HostIO AFull (ResourceBodyResult Unit Int) visits [FS, Console] =
  host_bind AFull (Result ResourceError (ResourceBracketResult Unit Int)) (ResourceBodyResult Unit Int)
    (withBuffer AFull Unit Int (16 : Int) (buffer_body n file))
    (λo. match o {{
      Ok (ResourceBracketOk v) ↦ host_pure AFull (ResourceBodyResult Unit Int) (ResourceBodyOk Unit Int v);
      Ok _ ↦ host_pure AFull (ResourceBodyResult Unit Int) (ResourceBodyOk Unit Int (60 : Int));
      Err _ ↦ host_pure AFull (ResourceBodyResult Unit Int) (ResourceBodyOk Unit Int (61 : Int)) }})
{}"#,
        main(
            r#"match caps {
        ProgramCaps.MkProgramCaps cap ↦
          host_bind AFull (Result FileError (ResourceBracketResult Unit Int)) ExitCode
            (withResource AFull Unit Int cap (bytes_encode "input.bin")
              ResourceOpenMode.ResourceRead (file_body (bytes_length argument)))
            (λo. match o {
              Ok (ResourceBracketOk v) ↦ host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw v));
              Ok _ ↦ host_pure AFull ExitCode (ExitCode.Failure (71 : UInt8));
              Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (72 : UInt8)) })
      }"#
        )
    );
    assert_lanes_agree(&program, [(5, "n"), (6, "n")]);
}

/// As `looping`, with a step of type `ty` that takes more than `n`.
fn looping_curried(ty: &str, last: &str, turn: &str, step: &str) -> String {
    let main = main(&format!(
        "loop {step} (Suc (Suc Zero)) (bytes_length argument)"
    ));
    format!(
        r#"
proc loop (step : {ty}) (turns : Nat) (n : Int) : HostIO AFull ExitCode visits [FS, Console] =
  match turns {{ Zero ↦ {last}; Suc less ↦ {turn} }}
{main}"#
    )
}

const TWO: &str = "Int → Bytes → HostIO AFull Int";
const TWO_STEP: &str = "(λq. λt. tell t q)";
const NEXT_TURN: &str = "loop step less n";

#[test]
fn a_step_of_two_arguments() {
    let last = exit_with(r#"step n (bytes_encode "end")"#);
    let program = looping_curried(TWO, &last, NEXT_TURN, TWO_STEP);
    assert_lanes_agree(&program, [(2, "end"), (3, "end")]);
}

#[test]
fn a_step_of_two_arguments_that_writes_nothing() {
    let step = "(λq. λr. host_pure AFull Int (add_int q r))";
    let program = looping_curried(
        "Int → Int → HostIO AFull Int",
        &exit_with("step n (add_int n (1 : Int))"),
        NEXT_TURN,
        step,
    );
    assert_lanes_agree(&program, [(3, ""), (5, "")]);
}

#[test]
fn a_step_of_two_arguments_whose_answer_is_not_read() {
    let last = r#"host_bind AFull Int ExitCode (step n (bytes_encode "end"))
      (λv. host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw n)))"#;
    let program = looping_curried(TWO, last, NEXT_TURN, TWO_STEP);
    assert_lanes_agree(&program, [(1, "end"), (2, "end")]);
}

#[test]
fn a_step_of_two_arguments_on_every_turn() {
    let turn = r#"host_bind AFull Int ExitCode (step n (bytes_encode "t")) (λv. loop step less v)"#;
    let last = exit_with(r#"step n (bytes_encode "end")"#);
    let program = looping_curried(TWO, &last, turn, TWO_STEP);
    assert_lanes_agree(&program, [(4, "ttend"), (5, "ttend")]);
}

#[test]
fn a_step_of_two_arguments_given_by_name() {
    let last = exit_with(r#"step (bytes_encode "end") n"#);
    let ty = "Bytes → Int → HostIO AFull Int";
    let program = looping_curried(ty, &last, NEXT_TURN, "tell");
    assert_lanes_agree(&program, [(2, "end"), (3, "end")]);
}

#[test]
fn a_step_of_three_arguments() {
    let last = exit_with(r#"step n (bytes_encode "end") (add_int n (3 : Int))"#);
    let ty = "Int → Bytes → Int → HostIO AFull Int";
    let program = looping_curried(ty, &last, NEXT_TURN, "(λq. λt. λr. tell t (add_int q r))");
    assert_lanes_agree(&program, [(6, "end"), (8, "end")]);
}

/// `go`'s step is a new closure whose own bind calls the outer step first.
fn wrapping(turn: &str) -> String {
    let wrapped = r#"(λa. host_bind AFull ExitCode ExitCode (k a) (λq. say (bytes_encode "x") a))"#;
    let turn = turn.replace("WRAPPED", wrapped);
    let main = main(r#"go (Suc (Suc Zero)) (λa. say (bytes_encode "end") (4 : Int))"#);
    format!(
        r#"
proc go (fuel : Nat) (k : Int → HostIO AFull ExitCode)
  : HostIO AFull ExitCode visits [FS, Console] =
  match fuel {{ Zero ↦ k (2 : Int); Suc smaller ↦ {turn} }}
{main}"#
    )
}

#[test]
fn a_closure_that_binds_the_outer_step() {
    let program = wrapping("go smaller WRAPPED");
    assert_lanes_agree(&program, [(2, "endxx"), (2, "endxx")]);
}

/// The recursive call comes first in a bind, and the outer step runs after it.
#[test]
fn a_closure_that_binds_the_outer_step_before_more_work() {
    let program =
        wrapping("host_bind AFull ExitCode ExitCode (go smaller WRAPPED) (λw. k (5 : Int))");
    let wrote = "endxxendxend";
    assert_lanes_agree(&program, [(4, wrote), (4, wrote)]);
}

/// A recursive function that passes its parameter on to a second one, which
/// binds its call, is still refused by name. Retired by
/// `LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON`.
#[test]
fn a_step_passed_on_to_a_second_loop_is_refused_by_name() {
    let main = main(&format!(
        "relay {PLAIN_STEP} (Suc (Suc Zero)) (bytes_length argument)"
    ));
    let last = exit_with("step n");
    let program = format!(
        r#"
proc loop (step : Int → HostIO AFull Int) (turns : Nat) (n : Int)
  : HostIO AFull ExitCode visits [FS, Console] =
  match turns {{ Zero ↦ {last}; Suc less ↦ loop step less n }}

proc relay (step : Int → HostIO AFull Int) (turns : Nat) (n : Int)
  : HostIO AFull ExitCode visits [FS, Console] =
  match turns {{ Zero ↦ loop step (Suc Zero) n; Suc less ↦ relay step less n }}
{main}"#
    );
    let [interpreted, native] = lanes(&program);
    let agreed = [answer(Some(2), "x", ""), answer(Some(3), "x", "")].join("; ");
    assert_eq!(interpreted, agreed);
    let named = "decl:native-program::loop requires a host-lowered closure at formal parameter 1";
    assert!(
        native.starts_with("refused: ") && native.contains(named),
        "{native}"
    );
}
