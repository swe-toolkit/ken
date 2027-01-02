//! Promise class: durable invariants. SOURCE: Architect evt_29316z17r6te9 and
//! LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK AC-3. What the programs do is measured in
//! `ken-cli`, `rt_native_refused_form_has_a_way_back`.

use super::super::native_program_example_exclusion::on_native_stack;
use super::super::*;
use super::*;

fn refusal(reason: &str, refuses_the_program: bool) -> NativeProgramBuildError {
    NativeProgramBuildError::Packaging(ken_runtime::ObjectLinkerPackagingError {
        stage: ken_runtime::ObjectLinkerPackagingStage::ObjectEmission,
        field: "checked_process_object",
        reason: reason.into(),
        capacity_failure: None,
        selected_call_integrity: None,
        source_cause: Some(ken_runtime::LoweringCause::Fragment),
        refuses_the_program,
    })
}

/// What the tries come to: each finds these choices, takes these steps, and is refused or
/// fails with this text or builds.
type Try = (Choices, usize, Result<(), NativeProgramBuildError>);

fn outcome(tries: Vec<Try>) -> (Vec<(Forms, bool)>, String) {
    TRIES.take();
    let mut tries = tries.into_iter();
    let answer = with_way_back(|one| {
        let (choices, steps, answer) = tries.next().expect("a try too many");
        one.normalized(choices, steps);
        answer
    });
    let said = match answer {
        Ok(()) => "built".to_owned(),
        Err(NativeProgramBuildError::Packaging(error)) => error.reason,
        Err(error) => panic!("another error: {error}"),
    };
    (TRIES.take(), said)
}

const NONE: Choices = Choices {
    closed: false,
    folds: false,
    functions: false,
    procedures: false,
};
const FOLDS: Choices = Choices {
    folds: true,
    ..NONE
};
const FUNCTIONS: Choices = Choices {
    functions: true,
    ..NONE
};

/// MEASURED: the forms that are tried, and what is said in the end, for made-up answers.
/// CLAIMED: only a refusal leads on, only to forms that change something and while steps are
/// left, and the first refusal is the one that is told. THE GAP: that the build of a real
/// program reports its choices and steps is in the next test.
#[test]
fn only_a_refusal_leads_to_another_form() {
    use Forms::{First, InPlace, WrittenOut};
    let refused = |reason| Err(refusal(reason, true));
    let failed = |reason| Err(refusal(reason, false));
    let both = Choices {
        folds: true,
        ..FUNCTIONS
    };
    for (name, tries, forms, said) in [
        ("no choice", vec![(NONE, 9, refused("a"))], vec![First], "a"),
        ("builds", vec![(both, 9, Ok(()))], vec![First], "built"),
        ("a failure", vec![(both, 9, failed("a"))], vec![First], "a"),
        (
            "builds then",
            vec![(FOLDS, 9, refused("a")), (NONE, 9, Ok(()))],
            vec![First, InPlace],
            "built",
        ),
        (
            "fails then",
            vec![(FOLDS, 9, refused("a")), (both, 9, failed("b"))],
            vec![First, InPlace],
            "b",
        ),
        (
            "only functions",
            vec![(FUNCTIONS, 9, refused("a")), (NONE, 18, refused("b"))],
            vec![First, WrittenOut],
            "a",
        ),
        (
            "no functions after all",
            vec![(both, 9, refused("a")), (FOLDS, 9, refused("b"))],
            vec![First, InPlace],
            "a",
        ),
        (
            "all three",
            vec![
                (both, 9, refused("a")),
                (FUNCTIONS, 9, refused("b")),
                (NONE, 9, refused("c")),
            ],
            vec![First, InPlace, WrittenOut],
            "a",
        ),
        (
            "out of steps",
            vec![(both, 9, refused("a")), (both, 19, failed("unfinished"))],
            vec![First, InPlace],
            "a",
        ),
    ] {
        let forms = forms.into_iter().map(|forms| (forms, true)).collect();
        assert_eq!(outcome(tries), (forms, said.to_owned()), "{name}");
    }
}

/// MEASURED: the same for a program with a procedure that is kept. SOURCE: Architect
/// evt_4zcddmbqc1m4d. CLAIMED: the program without kept procedures is tried next and gives
/// the text of the refusal, and the other forms keep them only if that one is too large. THE
/// GAP: as above.
#[test]
fn a_refused_program_is_tried_without_kept_procedures() {
    use Forms::{First, InPlace, WrittenOut};
    let refused = |reason| Err(refusal(reason, true));
    let failed = |reason| Err(refusal(reason, false));
    let kept = |choices| Choices {
        procedures: true,
        ..choices
    };
    let too_many = STEPS_WITHOUT_PROCEDURES + 1;
    for (name, tries, forms, said) in [
        (
            "builds",
            vec![(kept(FOLDS), 9, Ok(()))],
            vec![(First, true)],
            "built",
        ),
        (
            "builds without",
            vec![(kept(NONE), 9, refused("a")), (NONE, 90, Ok(()))],
            vec![(First, true), (First, false)],
            "built",
        ),
        (
            "refused without",
            vec![(kept(NONE), 9, refused("a")), (NONE, 90, refused("b"))],
            vec![(First, true), (First, false)],
            "b",
        ),
        (
            "fails without",
            vec![(kept(FOLDS), 9, refused("a")), (FOLDS, 90, failed("b"))],
            vec![(First, true), (First, false)],
            "b",
        ),
        (
            "the steps of the try without count",
            vec![
                (kept(FOLDS), 9, refused("a")),
                (FOLDS, 90, refused("b")),
                (FUNCTIONS, 180, refused("c")),
                (NONE, 1, failed("unfinished")),
            ],
            vec![
                (First, true),
                (First, false),
                (InPlace, false),
                (WrittenOut, false),
            ],
            "b",
        ),
        (
            "too large without",
            vec![
                (kept(FOLDS), 9, refused("a")),
                (NONE, too_many, failed("unfinished")),
                (kept(FUNCTIONS), 18, refused("c")),
                (NONE, 1, failed("unfinished")),
            ],
            vec![
                (First, true),
                (First, false),
                (InPlace, true),
                (WrittenOut, true),
            ],
            "a",
        ),
    ] {
        assert_eq!(outcome(tries), (forms, said.to_owned()), "{name}");
    }
}

/// The program `act n` for `n` operands, with these `functions`.
fn built(functions: &'static str) -> (Vec<(Forms, bool)>, BuiltNativeProgramV1) {
    let text = format!(
        "program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)
fn count (xs : List Bytes) : Nat = match xs {{ Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }}
data T = Leaf Int | Node (List T) (List T)
fn row (n : Nat) : List T = match n {{ Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 5) (row m) }}
{functions}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput ws _ _ ↦
    host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (act (count ws)))) }}
"
    );
    tried(text)
}

fn tried(text: String) -> (Vec<(Forms, bool)>, BuiltNativeProgramV1) {
    let source = CompilerSource::new("main.ken", text).with_roots(native_fixture_roots());
    let elaborated = elaborate_native_program_sources(vec![source]).expect("a checked program");
    TRIES.take();
    let built = build_native_program("ways", elaborated, false).expect("no refusal of erasure");
    (TRIES.take(), built)
}

const FOLD: &str = "
fn sum (t : T) : Int = match t { Leaf k ↦ div_int 60 k; Node c d ↦ match c { Nil ↦ 1;
  Cons p _ ↦ match d { Nil ↦ (recursive result for p); Cons q _ ↦ (recursive result for q) } } }
fn act (n : Nat) : Int = sum (Node (Cons T (Leaf 4) (Nil T)) (row n))
";

const HANDED_ON: &str = "
fn chosen (n : Nat) : Int → Int = match n { Zero ↦ λx. add_int x 1; Suc _ ↦ λx. mul_int x 2 }
fn sum (f : Int → Int) (t : T) : Int = match t { Leaf k ↦ k; Node c d ↦ match c { Nil ↦ 1;
  Cons p _ ↦ match d { Nil ↦ (recursive result for p); Cons q r ↦ f (recursive result for r) } } }
fn act (n : Nat) : Int = sum (chosen n) (Node (Cons T (Leaf 2) (Nil T)) (row n))
";

/// MEASURED: the tries of a program whose definitions have one form, of one with a fold
/// that becomes a function, and of one whose fold cannot be one in native code, and whether
/// the object was made while the environment was still there. CLAIMED: a program that builds
/// at the first form is built once, and one without a choice as before. THE GAP: three
/// programs.
#[test]
fn a_program_that_builds_is_not_tried_again() {
    use Forms::{First, InPlace};
    on_native_stack(|| {
        let (tries, plain) = built("fn act (n : Nat) : Int = match n { Zero ↦ 3; Suc _ ↦ 4 }");
        assert_eq!(tries, [(First, true)]);
        assert!(matches!(plain.outcome, BuildOutcome::Prepared(_)));
        for (functions, forms) in [(FOLD, &[First][..]), (HANDED_ON, &[First, InPlace])] {
            let (tries, built) = self::built(functions);
            let forms: Vec<_> = forms.iter().map(|forms| (*forms, true)).collect();
            assert_eq!(tries, forms, "{functions}");
            assert!(
                matches!(built.outcome, BuildOutcome::Object(..)),
                "{functions}"
            );
        }
    });
}

/// A program with the large procedures `big`, which answers a number, and `tell`, which
/// answers how its write went.
fn performing(functions: &str) -> String {
    format!(
        "program capabilities FS FullAccess, RootExecution Allow
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Resource (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer)
proc put (text : Bytes) : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text)
proc tell (text : Bytes) : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) (Result IOError Unit) (put text) (λ_. put b\"!\")
proc big (text : Bytes) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) Int (put text) (λdone. match done {{
    Ok _ ↦ host_bind FullAccess (Result IOError Unit) Int (put b\".\") (λ_. host_pure FullAccess Int n);
    Err _ ↦ host_pure FullAccess Int 1 }})
fn code (n : Int) : ExitCode = match eq_int n 0 {{ True ↦ ExitCode.Success; False ↦ ExitCode.Failure 3 }}
fn ended (c : ExitCode) : HostIO FullAccess (ResourceBodyResult ExitCode ExitCode) =
  host_pure FullAccess (ResourceBodyResult ExitCode ExitCode) (ResourceBodyOk ExitCode ExitCode c)
{functions}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  go (match input {{ MkProcessInput args _ _ ↦ match args {{ Nil ↦ b\"\"; Cons name _ ↦ name }} }})
"
    )
}

/// The action is built before the first write and can fault there.
const STORED: &str = "
proc later (act : HostIO FullAccess Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode (big b\"first\" 2) (λa. host_bind FullAccess Int ExitCode act
    (λb. host_pure FullAccess ExitCode (code (sub_int a b))))
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  later (big name (div_int 6 (bytes_length name)))";

/// The inner bracket ends in a call.
const ENDING: &str = "
proc say (name : Bytes) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode (put name) (λ_.
    host_bind FullAccess (Result IOError Unit) ExitCode (put b\"?\") (λ_. host_pure FullAccess ExitCode (code n)))
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult ExitCode ExitCode)) ExitCode
    (withBuffer FullAccess ExitCode ExitCode 8 (λ_. host_bind FullAccess ExitCode (ResourceBodyResult ExitCode ExitCode)
      (host_bind FullAccess (Result ResourceError (ResourceBracketResult ExitCode ExitCode)) ExitCode
        (withBuffer FullAccess ExitCode ExitCode 8 (λ_. ended ExitCode.Success))
        (λdone. match done { Err _ ↦ say name 1; Ok _ ↦ say name 0 }))
      ended))
    (λ_. say name 2)";

/// `both` uses the answer of `tell` and is used in a bracket. It gets a constant, which is no
/// reason to write it out.
const TWICE: &str = "
proc both (name : Bytes) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) Int (tell b\"<\") (λ_. match leq_int n (bytes_length name) {
    True ↦ host_bind FullAccess (Result IOError Unit) Int (tell name) (λ_.
      host_bind FullAccess (Result IOError Unit) Int (tell b\">\") (λ_. host_pure FullAccess Int (add_int n 10)));
    False ↦ host_bind FullAccess (Result IOError Unit) Int (tell b\"none\") (λdone. match done {
      Ok _ ↦ host_pure FullAccess Int 0; Err _ ↦ host_pure FullAccess Int 1 }) })
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult ExitCode ExitCode)) ExitCode
    (withBuffer FullAccess ExitCode ExitCode 8 (λ_. host_bind FullAccess Int (ResourceBodyResult ExitCode ExitCode)
      (both name 1) (λa. ended (code a))))
    (λ_. host_bind FullAccess Int ExitCode (both name 2) (λa. host_pure FullAccess ExitCode (code a)))";

/// Called once, `both` is written out into the bracket beside the kept `tell`, which native
/// code has no code for.
fn once() -> String {
    let again = "host_bind FullAccess Int ExitCode (both name 2) (λa. host_pure FullAccess ExitCode (code a))";
    assert!(TWICE.contains(again));
    TWICE.replace(again, "host_pure FullAccess ExitCode ExitCode.Success")
}

/// MEASURED: the tries of programs that keep a procedure. SOURCE: Architect
/// evt_4zcddmbqc1m4d. CLAIMED: a call in these places needs no second try, and a program
/// that native code refuses with kept procedures builds without them. THE GAP: what the
/// programs do, which `rt_native_kept_procedures` shows.
#[test]
fn a_program_keeps_its_procedures_if_it_can() {
    use Forms::First;
    on_native_stack(|| {
        for (functions, tries) in [
            (STORED, &[(First, true)][..]),
            (ENDING, &[(First, true)]),
            (TWICE, &[(First, true)]),
            (&once(), &[(First, true), (First, false)]),
        ] {
            let (made, built) = tried(performing(functions));
            assert_eq!(made, tries, "{functions}");
            let refused = matches!(built.outcome, BuildOutcome::Refused(_));
            assert!(!refused, "{functions}: {:?}", built.outcome);
        }
    });
}

/// The order exists only when the program runs, and the functions of the plan are names that
/// wait for more arguments. A flag picks one of them.
const PLANNED: &str = "program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)
data Entry = MkEntry Int Int
data Plan = MkPlan (Int → Entry) (Entry → Entry → Bool) Bool (Int → Int)
data Order = MkOrder Int Int
data Seen = Collected (List Entry) | Checks Bool Int
fn entry_of (n : Int) (x : Int) : Entry = MkEntry (add_int n x) x
fn entry_leq (n : Int) (a : Entry) (b : Entry) : Bool =
  match a { MkEntry x _ ↦ match b { MkEntry y _ ↦ leq_int (add_int x n) y } }
fn marked (a : Int) (b : Int) (x : Int) : Int = add_int (mul_int a 2) (add_int b x)
fn plain (n : Int) (x : Int) : Int = add_int n x
fn plan_of (order : Order) (picks : Bool) : Plan = match order { MkOrder a b ↦
  MkPlan (entry_of a) (entry_leq b) picks (match picks { True ↦ marked a b; False ↦ plain 3 }) }
fn take_line (plan : Plan) (seen : Seen) (line : Int) : Seen = match plan { MkPlan read le picks mark ↦ match seen {
  Collected entries ↦ Collected (Cons Entry (read (mark line)) entries);
  Checks ok n ↦ Checks (match le (read n) (read line) { True ↦ ok; False ↦ picks }) line } }
fn take_lines (plan : Plan) (seen : Seen) (lines : List Int) : Seen =
  match lines { Nil ↦ seen; Cons line more ↦ take_lines plan (take_line plan seen line) more }
fn size (xs : List Entry) : Int = match xs { Nil ↦ 0; Cons e r ↦ match e { MkEntry a b ↦ add_int a (size r) } }
fn value (s : Seen) : Int = match s { Collected es ↦ size es; Checks ok n ↦ match ok { True ↦ n; False ↦ add_int 100 n } }
fn lens (xs : List Bytes) : List Int = match xs { Nil ↦ Nil Int; Cons x r ↦ Cons Int (bytes_length x) (lens r) }
fn count (xs : List Bytes) : Int = match xs { Nil ↦ 0; Cons _ r ↦ add_int 1 (count r) }
fn start (xs : List Bytes) : Seen = match leq_int (count xs) 1 { True ↦ Checks True 0; False ↦ Collected (Nil Entry) }
fn orders (a : List Bytes) : List Order = match a {
  Nil ↦ Cons Order (MkOrder 5 6) (Nil Order); Cons x r ↦ Cons Order (MkOrder (bytes_length x) 2) (orders r) }
proc turns (step : Seen → HostIO FullAccess Seen) (k : Nat) (s : Seen) : HostIO FullAccess Seen visits [FS, Console] =
  match k { Zero ↦ host_pure FullAccess Seen s; Suc m ↦ host_bind FullAccess Seen Seen (step s) (λt. turns step m t) }
proc chunk (plan : Plan) (a : List Int) (s : Seen) : HostIO FullAccess Seen visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) Seen
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b\".\"))
    (λ_. host_pure FullAccess Seen (take_lines plan s a))
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput a _ _ ↦ match orders a {
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons order _ ↦ host_bind FullAccess Seen ExitCode
      (turns (chunk (plan_of order (leq_int (count a) 2)) (lens a)) (Suc (Suc Zero)) (start a))
      (λs. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 1 (value s))))) } }
";

/// MEASURED: the tries of a program that makes a plan of functions out of a value of the run.
/// SOURCE: Architect evt_267y1mpcbpgck. CLAIMED: the plan is built around the kept fields of
/// that value at once, also where a match picks one of its functions. A later try builds such
/// a program too, so no native row sees this. THE GAP: what such programs do, which
/// `rt_native_plan_from_a_value_of_the_run` shows.
#[test]
fn a_plan_of_waiting_calls_is_built_at_once() {
    on_native_stack(|| {
        let (made, built) = tried(PLANNED.to_owned());
        assert_eq!(made, [(Forms::First, true)]);
        let refused = matches!(built.outcome, BuildOutcome::Refused(_));
        assert!(!refused, "{:?}", built.outcome);
    });
}

/// `count` actions that are built, and can fault, before the first write.
fn stored_in_a_row(count: usize) -> String {
    let join = |part: &dyn Fn(usize) -> String| (0..count).map(part).collect::<String>();
    let parameters = join(&|i| format!(" (a{i} : HostIO FullAccess Int)"));
    let performed = join(&|i| format!("host_bind FullAccess Int ExitCode a{i} (λ_. "));
    let actions = join(&|i| format!(" (big name (add_int {i} (div_int 6 (bytes_length name))))"));
    let ends = ")".repeat(count);
    format!(
        "
proc all{parameters} : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode (put b\"all\") (λ_.
    {performed}host_pure FullAccess ExitCode ExitCode.Success{ends})
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] = all{actions}"
    )
}

/// MEASURED: how many bodies are reduced for four stored actions in a row and for eight.
/// SOURCE: Architect evt_5gn0rsvcydtdn. CLAIMED: the work grows with the square of their
/// number at most, and does not double with each. THE GAP: one shape, and the bodies are
/// counted, not their size.
#[test]
fn stored_actions_in_a_row_do_not_double_the_work() {
    on_native_stack(|| {
        let [four, eight] = [4, 8].map(|count| {
            let text = performing(&stored_in_a_row(count));
            let source = CompilerSource::new("main.ken", text).with_roots(native_fixture_roots());
            let bodies = &crate::omega_erasure::BODIES_REDUCED;
            bodies.set(0);
            prepare_native_program_sources("row", vec![source]).expect("a program that builds");
            bodies.get()
        });
        assert!(eight <= 4 * four, "{four} bodies, then {eight}");
    });
}
