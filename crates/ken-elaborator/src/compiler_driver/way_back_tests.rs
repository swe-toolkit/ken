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

fn outcome(tries: Vec<Try>) -> (Vec<Forms>, String) {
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
        assert_eq!(outcome(tries), (forms, said.to_owned()), "{name}");
    }
}

/// The program `act n` for `n` operands, with these `functions`.
fn built(functions: &'static str) -> (Vec<Forms>, BuiltNativeProgramV1) {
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
        assert_eq!(tries, [First]);
        assert!(matches!(plain.outcome, BuildOutcome::Prepared(_)));
        for (functions, forms) in [(FOLD, &[First][..]), (HANDED_ON, &[First, InPlace])] {
            let (tries, built) = self::built(functions);
            assert_eq!(tries, forms, "{functions}");
            assert!(
                matches!(built.outcome, BuildOutcome::Object(..)),
                "{functions}"
            );
        }
    });
}
