//! A function parameter can be passed on: to another function, unchanged and by
//! itself, and the program still builds natively (`42 §3`).
//!
//! Native code has no word for a function argument. Each function that calls
//! its parameter is specialized per closure it receives. Every row compares the
//! artifact with the interpreter: exit status and output. Sources are inline;
//! the catalog is read for `main`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

const HEADER: &str = "\
program capabilities FS FullAccess
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)
";

/// Recursive, so it is specialized and never inlined.
const TWICE: &str = "\
fn twice (fuel : Nat) (n : Int) (f : Int → Int) : Int =
  match fuel { Zero ↦ f n; Suc s ↦ twice s (f n) f }
";

/// Prints between two calls. `say` prints and goes on; `line` is recursive, so
/// native lowering lifts its last argument into a function of its own, which
/// receives every variable in scope there.
const LINES: &str = r#"proc say (t : String) (next : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  host_bind FullAccess Unit ExitCode (host_console FullAccess Unit (print_line t)) (λ_. next)
proc line (fuel : Nat) (t : String) (rest : HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ host_bind FullAccess Unit ExitCode (host_console FullAccess Unit (print_line t)) (λ_. rest); Suc s ↦ line s t rest }
"#;

/// A program whose effects can fail, so each has a response: `body` writes to a
/// buffer of 16 bytes. `handle` writes `t` twice and then goes on.
const RESPONSE_HEADER: &str = r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Buffer (BufferHandle, thaw)
import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult,
    ResourceBracketOk, withBuffer)
proc done (n : Int) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  host_pure FullAccess (ResourceBodyResult Unit UInt8) (ResourceBodyOk Unit UInt8 (int_to_uint8_raw n))
"#;

const HANDLE: &str = r#"proc handle (buffer : BufferHandle) (fuel : Nat) (t : String) (go : Int → HostIO FullAccess (ResourceBodyResult Unit UInt8)) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  match fuel {
    Zero ↦ go (0 : Int);
    Suc s ↦ host_bind FullAccess (Result ResourceError BufferSpan) (ResourceBodyResult Unit UInt8) (thaw FullAccess buffer (0 : Int) (bytes_encode t)) (λa. match a { Err _ ↦ go (50 : Int); Ok _ ↦ handle buffer s t go })
  }
"#;

const RESPONSE_START: &str = "
proc start (first : Int) (second : Int) : HostIO FullAccess ExitCode visits [FS] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit UInt8)) ExitCode
    (withBuffer FullAccess Unit UInt8 (16 : Int) (body first second))
    (λo. match o {
      Ok (ResourceBracketOk v) ↦ host_pure FullAccess ExitCode (ExitCode.Failure v);
      Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (71 : UInt8));
      Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (72 : UInt8)) })
";

/// Runs `start` on the lengths of the two arguments, 1 and 4.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {
    MkProcessInput arguments _environment _cwd ↦ match arguments {
      Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
      Cons first later ↦ match later {
        Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
        Cons second _ ↦ start (bytes_length first) (bytes_length second)
      }
    }
  }
";

const ARGUMENTS: [&str; 2] = ["x", "four"];

/// A program that exits with `answer`, a function of the first length.
fn pure_program(declarations: &str) -> String {
    format!(
        "{HEADER}{TWICE}{declarations}\n\
         proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =\n  \
         host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (answer n)))\n{MAIN}"
    )
}

fn effect_program(declarations: &str) -> String {
    format!("{HEADER}{LINES}{declarations}\n{MAIN}")
}

fn response_program(declarations: &str) -> String {
    format!("{RESPONSE_HEADER}{declarations}{RESPONSE_START}{MAIN}")
}

fn catalog_roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn run_reference(name: &str, source: &str) -> (i32, String) {
    let dir = tempfile::tempdir().expect("isolated interpreter directory");
    let mut host = ken_interp::CaptureHost::new(Vec::new());
    let outcome = ken_cli::run_program(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        &ARGUMENTS.map(|argument| argument.as_bytes().to_vec()),
        &[],
        dir.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .unwrap_or_else(|error| panic!("{name}: {error:?}"));
    let stdout = String::from_utf8(host.stdout().to_vec()).expect("text output");
    (outcome.exit_status, stdout)
}

/// The native run's exit status and output, or the refusal's text.
fn native(source: &str) -> Result<(i32, String), String> {
    let dir = tempfile::tempdir().expect("isolated artifact directory");
    // The starter profile's 64 nodes are fewer than the last response row needs.
    let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
    profile.invocation.nodes = 1024;
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        "native-program",
        dir.path(),
        profile,
    )
    .map_err(|error| error.to_string())?;
    let run = std::process::Command::new(&built.artifact.executable_path)
        .args(ARGUMENTS)
        .current_dir(dir.path())
        .output()
        .expect("native executable runs");
    assert!(run.stderr.is_empty(), "{run:?}");
    let stdout = String::from_utf8(run.stdout).expect("text output");
    Ok((run.status.code().expect("exit status"), stdout))
}

/// The interpreter gives `expected`, and the artifact does the same.
fn assert_native_matches(name: &str, source: &str, expected: (i32, &str)) {
    let expected = (expected.0, expected.1.to_string());
    assert_eq!(run_reference(name, source), expected, "{name}");
    assert_eq!(native(source), Ok(expected), "{name}");
}

/// Promise class: durable invariant. MEASURED: each program passes a function
/// parameter on, and the artifact exits as the interpreter does. CLAIMED: a
/// parameter passed on by itself reaches the closure that the caller received,
/// for every specialization of the caller. THE GAP: one function type, and
/// sources that are a closure or a declared function.
#[test]
fn a_parameter_passed_on_reaches_its_caller_s_closure() {
    for (name, expected, declarations) in [
        (
            "called and passed on, with a closure over it",
            7,
            r#"fn chunkr (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ twice (Suc Zero) n (λm. next (add_int m (1 : Int))); Suc s ↦ match eq_int n (3 : Int) { True ↦ twice Zero n next; False ↦ chunkr s n next } }
fn answer (n : Int) : Int = chunkr (Suc (Suc Zero)) n (λm. add_int (mul_int m (0 : Int)) (7 : Int))"#,
        ),
        (
            "called and passed on",
            7,
            r#"fn chunkr (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ next n; Suc s ↦ match eq_int n (99999 : Int) { True ↦ twice Zero n next; False ↦ chunkr s n next } }
fn answer (n : Int) : Int = chunkr (Suc (Suc Zero)) n (λm. add_int (mul_int m (0 : Int)) (7 : Int))"#,
        ),
        (
            "a chain whose middle only passes on",
            7,
            r#"fn mid (fuel : Nat) (n : Int) (g : Int → Int) : Int =
  match fuel { Zero ↦ twice (Suc Zero) n g; Suc s ↦ mid s (add_int n (1 : Int)) g }
fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ mid (Suc Zero) n next; Suc s ↦ top s n next }
fn answer (n : Int) : Int = top (Suc Zero) n (λm. add_int (mul_int m (0 : Int)) (7 : Int))"#,
        ),
        (
            "one parameter to two functions",
            7,
            r#"fn thrice (fuel : Nat) (n : Int) (f : Int → Int) : Int =
  match fuel { Zero ↦ f (f n); Suc s ↦ thrice s (f n) f }
fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ add_int (twice (Suc Zero) n next) (sub_int (thrice (Suc Zero) n next) (7 : Int)); Suc s ↦ top s n next }
fn answer (n : Int) : Int = top (Suc Zero) n (λm. add_int (mul_int m (0 : Int)) (7 : Int))"#,
        ),
        (
            "one parameter to two positions",
            7,
            r#"fn both (fuel : Nat) (n : Int) (f : Int → Int) (g : Int → Int) : Int =
  match fuel { Zero ↦ sub_int (f n) (g n); Suc s ↦ both s (g n) f g }
fn top (fuel : Nat) (n : Int) (next : Int → Int) (other : Int → Int) : Int =
  match fuel { Zero ↦ add_int (both (Suc Zero) n next next) (both Zero n other next); Suc s ↦ top s n next other }
fn answer (n : Int) : Int = top (Suc Zero) n (λm. add_int (mul_int m (0 : Int)) (3 : Int)) (λm. add_int (mul_int m (0 : Int)) (10 : Int))"#,
        ),
        (
            "two sources for one function",
            7,
            r#"fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ twice (Suc Zero) n next; Suc s ↦ top s n next }
fn answer (n : Int) : Int = sub_int (top (Suc Zero) n (λm. add_int (mul_int m (0 : Int)) (12 : Int))) (top Zero n (λm. add_int (mul_int m (0 : Int)) (5 : Int)))"#,
        ),
        (
            "mutual recursion",
            7,
            r#"fn even_step (fuel : Nat) (n : Int) (f : Int → Int) : Int =
  match fuel { Zero ↦ f n; Suc s ↦ odd_step s (f n) f }
fn odd_step (fuel : Nat) (n : Int) (g : Int → Int) : Int =
  match fuel { Zero ↦ twice Zero n g; Suc s ↦ even_step s n g }
fn answer (n : Int) : Int = even_step (Suc (Suc (Suc Zero))) n (λm. add_int (mul_int m (0 : Int)) (7 : Int))"#,
        ),
        (
            "mutual recursion that swaps two",
            7,
            r#"fn ping (fuel : Nat) (n : Int) (f : Int → Int) (g : Int → Int) : Int =
  match fuel { Zero ↦ sub_int (f n) (g n); Suc s ↦ pong s n g f }
fn pong (fuel : Nat) (n : Int) (p : Int → Int) (q : Int → Int) : Int =
  match fuel { Zero ↦ sub_int (p n) (q n); Suc s ↦ ping s n q p }
fn pinged (fuel : Nat) (n : Int) : Int = ping fuel n (λm. add_int (mul_int m (0 : Int)) (10 : Int)) (λm. add_int (mul_int m (0 : Int)) (17 : Int))
fn answer (n : Int) : Int = add_int (pinged (Suc Zero) n) (add_int (pinged (Suc (Suc Zero)) n) (pinged (Suc (Suc (Suc Zero))) n))"#,
        ),
        (
            "a source that is a declared function",
            9,
            r#"fn bump (fuel : Nat) (m : Int) : Int = match fuel { Zero ↦ add_int m (1 : Int); Suc s ↦ bump s (add_int m (1 : Int)) }
fn inc (m : Int) : Int = add_int m (1 : Int)
fn drop_it (fuel : Nat) (n : Int) (f : Int → Int) : Int =
  match fuel { Zero ↦ (7 : Int); Suc s ↦ drop_it s n f }
fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ add_int (drop_it (Suc Zero) n next) (next n); Suc s ↦ top s n next }
fn answer (n : Int) : Int = top (Suc Zero) n inc"#,
        ),
        (
            "a callee that never uses it",
            7,
            r#"fn drop_it (fuel : Nat) (n : Int) (f : Int → Int) : Int =
  match fuel { Zero ↦ (7 : Int); Suc s ↦ drop_it s n f }
fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ add_int (drop_it (Suc Zero) n next) (sub_int (next n) (next n)); Suc s ↦ top s n next }
fn answer (n : Int) : Int = top (Suc Zero) n (λm. add_int (mul_int m (0 : Int)) (7 : Int))"#,
        ),
        (
            "a closure that captured a run-time value",
            7,
            r#"fn mid (fuel : Nat) (n : Int) (g : Int → Int) : Int =
  match fuel { Zero ↦ twice (Suc Zero) n g; Suc s ↦ mid s (g n) g }
fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ mid (Suc Zero) n next; Suc s ↦ add_int (top s n next) (sub_int (next n) (next n)) }
fn answer (n : Int) : Int = top (Suc Zero) n (λm. add_int (sub_int n n) (add_int (mul_int m (0 : Int)) (sub_int (add_int n (7 : Int)) n)))"#,
        ),
        (
            "passed on beside a closure over it",
            7,
            r#"fn both (fuel : Nat) (n : Int) (f : Int → Int) (g : Int → Int) : Int =
  match fuel { Zero ↦ sub_int (g n) (f n); Suc s ↦ both s (g n) f g }
fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ both (Suc Zero) n next (λm. add_int (next m) (7 : Int)); Suc s ↦ top s n next }
fn answer (n : Int) : Int = top (Suc Zero) n (λm. add_int (mul_int m (0 : Int)) (3 : Int))"#,
        ),
    ] {
        assert_native_matches(name, &pure_program(declarations), (expected, ""));
    }
}

/// Calls its last parameter once, after `fuel` lines and with 10 more for each.
const INNER: &str = r#"
fn code (n : Int) : ExitCode = ExitCode.Failure (int_to_uint8_raw n)
proc inner (fuel : Nat) (n : Int) (k : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ k n; Suc s ↦ say "inner" (inner s (add_int n (10 : Int)) k) }
"#;

/// Promise class: durable invariant. MEASURED: each program passes a parameter
/// that performs effects on by its name, and the artifact prints and exits as
/// the interpreter does. CLAIMED: `inner fuel n next` builds wherever
/// `inner fuel n (λm. next m)` does. The statuses differ when two parameters
/// are exchanged or a call is left out. THE GAP: one effect, and callees that
/// recur; a callee that does not is unfolded before native lowering.
#[test]
fn a_parameter_that_performs_is_passed_on_by_its_name() {
    for (name, expected, declarations) in [
        (
            "after an effect",
            (15, "outer\nzero\ninner\nlast\n"),
            r#"proc outer (fuel : Nat) (n : Int) (next : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ say "zero" (inner (Suc Zero) n next); Suc s ↦ say "outer" (outer s (add_int n (1 : Int)) next) }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  outer (Suc Zero) n (λm. say "last" (host_pure FullAccess ExitCode (code (add_int m (3 : Int)))))"#,
        ),
        (
            "called in one arm and passed on in another",
            (15, "outer\nouter\ninner\nlast\n"),
            r#"proc outer (fuel : Nat) (n : Int) (next : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ next n; Suc s ↦ say "outer" (match eq_int n (2 : Int) { True ↦ inner (Suc Zero) n next; False ↦ outer s (add_int n (1 : Int)) next }) }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  outer (Suc (Suc Zero)) n (λm. say "last" (host_pure FullAccess ExitCode (code (add_int m (3 : Int)))))"#,
        ),
        (
            "through a function that only passes it on",
            (15, "mid\ninner\nlast\n"),
            r#"proc mid (fuel : Nat) (n : Int) (g : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ inner (Suc Zero) n g; Suc s ↦ say "mid" (mid s (add_int n (1 : Int)) g) }
proc outer (fuel : Nat) (n : Int) (next : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ mid (Suc Zero) n next; Suc s ↦ outer s n next }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  outer (Suc Zero) n (λm. say "last" (host_pure FullAccess ExitCode (code (add_int m (3 : Int)))))"#,
        ),
        (
            "between two functions that call each other",
            (17, "ping\npong\ninner\nlast\n"),
            r#"proc ping (fuel : Nat) (n : Int) (f : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ inner (Suc Zero) n f; Suc s ↦ say "ping" (pong s (add_int n (1 : Int)) f) }
proc pong (fuel : Nat) (n : Int) (g : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ g n; Suc s ↦ say "pong" (ping s (add_int n (2 : Int)) g) }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  ping (Suc (Suc Zero)) n (λm. say "last" (host_pure FullAccess ExitCode (code (add_int m (3 : Int)))))"#,
        ),
        (
            "two parameters, exchanged",
            (52, "one\ntwo\n"),
            r#"proc both (fuel : Nat) (n : Int) (k : Int → HostIO FullAccess ExitCode) (l : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ host_bind FullAccess ExitCode ExitCode (k n) (λ_. l (add_int n (1 : Int))); Suc s ↦ both s n k l }
proc outer (fuel : Nat) (n : Int) (a : Int → HostIO FullAccess ExitCode) (b : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ both (Suc Zero) n b a; Suc s ↦ outer s n a b }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  outer (Suc Zero) n (λm. say "two" (host_pure FullAccess ExitCode (code (add_int m (50 : Int))))) (λm. say "one" (host_pure FullAccess ExitCode (code (add_int m (90 : Int)))))"#,
        ),
        (
            "one of one argument, then one of two",
            (32, "outer\none\ntwo\n"),
            r#"proc pair (fuel : Nat) (n : Int) (k : Int → Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ k n (2 : Int); Suc s ↦ pair s (add_int n (1 : Int)) k }
proc outer (fuel : Nat) (n : Int) (a : Int → HostIO FullAccess ExitCode) (b : Int → Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ host_bind FullAccess ExitCode ExitCode (inner Zero n a) (λ_. pair (Suc Zero) n b); Suc s ↦ say "outer" (outer s (add_int n (1 : Int)) a b) }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  outer (Suc Zero) n (λm. say "one" (host_pure FullAccess ExitCode (code m))) (λx. λy. say "two" (host_pure FullAccess ExitCode (code (add_int (mul_int x (10 : Int)) y))))"#,
        ),
        (
            "in an argument that is lifted into a function",
            (14, "line\ninner\nlast\n"),
            r#"proc outer (fuel : Nat) (n : Int) (next : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ line (Suc Zero) "line" (inner (Suc Zero) n next); Suc s ↦ outer s n next }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  outer (Suc Zero) n (λm. say "last" (host_pure FullAccess ExitCode (code (add_int m (3 : Int)))))"#,
        ),
        (
            "in a closure that is passed on itself",
            (16, "handle\ninner\nlast\n"),
            r#"proc handle (fuel : Nat) (go : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ say "handle" (go (2 : Int)); Suc s ↦ handle s go }
proc outer (fuel : Nat) (n : Int) (next : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ handle (Suc Zero) (λd. inner (Suc Zero) (add_int n d) next); Suc s ↦ outer s n next }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  outer (Suc Zero) n (λm. say "last" (host_pure FullAccess ExitCode (code (add_int m (3 : Int)))))"#,
        ),
    ] {
        let source = effect_program(&format!("{INNER}{declarations}"));
        assert_native_matches(name, &source, expected);
    }
}

/// Promise class: durable invariant. MEASURED: `walk` recurses inside the last
/// argument of `line`, on one branch only, and prints and exits as the
/// interpreter does. CLAIMED: a function lifted by native lowering, which
/// receives `next` whether or not it uses it, does not stop the build. THE GAP:
/// one lifted argument per branch.
#[test]
fn a_lifted_function_that_ignores_the_parameter_still_builds() {
    let declarations = r#"proc walk (fuel : Nat) (n : Int) (next : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [FS, Console] =
  match fuel { Zero ↦ next n; Suc s ↦ match eq_int n (99 : Int) { True ↦ line (Suc Zero) "stop" (host_pure FullAccess ExitCode ExitCode.Success); False ↦ line (Suc Zero) "walk" (walk s (add_int n (1 : Int)) next) } }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] = walk (Suc Zero) n (λm. say "last" (host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int m (3 : Int))))))"#;
    assert_native_matches(
        "lifted and unused",
        &effect_program(declarations),
        (5, "walk\nlast\n"),
    );
}

/// Promise class: durable invariant. MEASURED: `go` is a closure over `next`,
/// passed on and then called after `line` has printed. CLAIMED: a closure over
/// another function parameter survives an effect. THE GAP: one level of
/// nesting; `a_nested_closure_keeps_its_captured_words_in_order` adds words.
#[test]
fn a_closure_over_a_parameter_survives_an_effect() {
    let declarations = r#"proc handle (fuel : Nat) (go : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ line Zero "no" (go (2 : Int)); Suc s ↦ handle s go }
proc walk (fuel : Nat) (n : Int) (next : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [FS, Console] =
  match fuel { Zero ↦ next n; Suc s ↦ handle (Suc Zero) (λd. walk s (add_int n d) next) }
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] = walk (Suc Zero) n (λm. say "last" (host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int m (3 : Int))))))"#;
    assert_native_matches(
        "closure over a parameter",
        &effect_program(declarations),
        (6, "no\nlast\n"),
    );
}

/// Promise class: durable invariant. MEASURED: the closure keeps `u` = 1 and
/// `v` = 2, passes on `next`, which captured 4, and calls back into the
/// function that made it after an effect. The exit status is
/// `100 * u + 10 * v + 4`. CLAIMED: each captured word is read from its own
/// place, since any two of them exchanged give another status. An exchange made
/// at every call undoes itself when the closure is handed on an even number of
/// times, so both parities run. THE GAP: three words of one type.
#[test]
fn a_nested_closure_keeps_its_captured_words_in_order() {
    let declarations = r#"proc handle (fuel : Nat) (go : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel { Zero ↦ line Zero "handle" (go (0 : Int)); Suc s ↦ handle s go }
proc walk (fuel : Nat) (u : Int) (v : Int) (next : Int → HostIO FullAccess ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  match fuel {
    Zero ↦ next (add_int (mul_int u (100 : Int)) (mul_int v (10 : Int)));
    Suc s ↦ handle TIMES (λd. walk s (add_int u d) v next)
  }
proc start (first : Int) (second : Int) : HostIO FullAccess ExitCode visits [Console] =
  walk (Suc Zero) first (add_int first (1 : Int)) (λm. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int m second))))"#;
    for times in ["Zero", "(Suc Zero)"] {
        assert_native_matches(
            &format!("word order, handle {times}"),
            &effect_program(&declarations.replace("TIMES", times)),
            (124, "handle\n"),
        );
    }
}

/// Promise class: durable invariant. MEASURED: each program passes closures to
/// a function that uses them after an operation answers, and exits as the
/// interpreter does. In the last one the closure computes the offset that the
/// operation writes at, 8, from three captured words; `u` and `v` exchanged put
/// the write past the end of the buffer, and the program exits with 170.
/// CLAIMED: a closure over a function parameter reaches an operation's
/// arguments and its response. THE GAP: one operation.
#[test]
fn a_closure_over_a_parameter_reaches_an_operation_and_its_response() {
    for (name, expected, handle, declarations) in [
        (
            "a closure over data",
            120,
            HANDLE,
            r#"proc walk (buffer : BufferHandle) (fuel : Nat) (u : Int) (v : Int) (t : String) (next : Int → HostIO FullAccess (ResourceBodyResult Unit UInt8)) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  match fuel { Zero ↦ next (add_int (mul_int u (100 : Int)) (mul_int v (10 : Int))); Suc s ↦ handle buffer (Suc (Suc Zero)) t (λd. done (add_int (add_int (mul_int u (100 : Int)) (mul_int v (10 : Int))) d)) }
proc body (n : Int) (w : Int) (buffer : BufferHandle) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  walk buffer (Suc Zero) n (add_int n (1 : Int)) "text" (λm. done (add_int m w))"#,
        ),
        (
            "a closure over a parameter",
            124,
            HANDLE,
            r#"proc walk (buffer : BufferHandle) (fuel : Nat) (u : Int) (v : Int) (t : String) (next : Int → HostIO FullAccess (ResourceBodyResult Unit UInt8)) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  match fuel { Zero ↦ next (add_int (mul_int u (100 : Int)) (mul_int v (10 : Int))); Suc s ↦ handle buffer (Suc (Suc Zero)) t (λd. walk buffer s (add_int u d) v t next) }
proc body (n : Int) (w : Int) (buffer : BufferHandle) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  walk buffer (Suc Zero) n (add_int n (1 : Int)) "text" (λm. done (add_int m w))"#,
        ),
        (
            "two closures over a parameter",
            124,
            "",
            r#"proc handle (buffer : BufferHandle) (fuel : Nat) (t : String) (go : Int → HostIO FullAccess (ResourceBodyResult Unit UInt8)) (stop : Int → HostIO FullAccess (ResourceBodyResult Unit UInt8)) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  match fuel {
    Zero ↦ stop (0 : Int);
    Suc s ↦ host_bind FullAccess (Result ResourceError BufferSpan) (ResourceBodyResult Unit UInt8) (thaw FullAccess buffer (0 : Int) (bytes_encode t)) (λa. match a { Err _ ↦ go (50 : Int); Ok _ ↦ handle buffer s t go stop })
  }
proc walk (buffer : BufferHandle) (fuel : Nat) (u : Int) (v : Int) (t : String) (next : Int → HostIO FullAccess (ResourceBodyResult Unit UInt8)) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  match fuel { Zero ↦ next (add_int (mul_int u (100 : Int)) (mul_int v (10 : Int))); Suc s ↦ handle buffer (Suc (Suc Zero)) t (λd. walk buffer s (add_int u d) v t next) (λd. walk buffer s (add_int u d) (add_int v d) t next) }
proc body (n : Int) (w : Int) (buffer : BufferHandle) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  walk buffer (Suc Zero) n (add_int n (1 : Int)) "text" (λm. done (add_int m w))"#,
        ),
        (
            "a closure over a parameter in the operation",
            120,
            "",
            r#"proc handle (buffer : BufferHandle) (fuel : Nat) (t : String) (go : Int → HostIO FullAccess (ResourceBodyResult Unit UInt8)) (f : Int → Int) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  match fuel {
    Zero ↦ go (0 : Int);
    Suc s ↦ host_bind FullAccess (Result ResourceError BufferSpan) (ResourceBodyResult Unit UInt8) (thaw FullAccess buffer (f (0 : Int)) (bytes_encode t)) (λa. match a { Err _ ↦ go (50 : Int); Ok _ ↦ handle buffer s t go f })
  }
proc walk (buffer : BufferHandle) (fuel : Nat) (u : Int) (v : Int) (t : String) (g : Int → Int) (next : Int → HostIO FullAccess (ResourceBodyResult Unit UInt8)) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  match fuel { Zero ↦ next (add_int (mul_int u (100 : Int)) (mul_int v (10 : Int))); Suc s ↦ match s { Suc q ↦ walk buffer s u v t g next; Zero ↦ handle buffer (Suc (Suc Zero)) t (λd. done (add_int (add_int (mul_int u (100 : Int)) (mul_int v (10 : Int))) d)) (λd. add_int (mul_int u (11 : Int)) (add_int (mul_int v (6 : Int)) (g d))) } }
proc body (n : Int) (w : Int) (buffer : BufferHandle) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  walk buffer (Suc (Suc Zero)) n (add_int n (1 : Int)) "text" (λe. add_int e (sub_int w (19 : Int))) (λm. done (add_int m w))"#,
        ),
    ] {
        let source = response_program(&format!("{handle}{declarations}"));
        assert_native_matches(name, &source, (expected, ""));
    }
}

/// LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME. Promise class: durable invariant.
/// MEASURED: a function that the run chooses, and one that is handed through a field of data,
/// in both lanes. CLAIMED: a function that is stored reaches the call that it is passed to.
/// THE GAP: two shapes; lists and other data stand in `rt_native_functions_in_a_list.rs`.
#[test]
fn a_parameter_out_of_data_is_passed_on() {
    for (name, declarations) in [
        (
            "chosen at run time",
            r#"fn choose (n : Int) : Option (Int → Int) =
  match eq_int n (99999 : Int) { True ↦ None (Int → Int); False ↦ Some (Int → Int) (λm. add_int (mul_int m (0 : Int)) (7 : Int)) }
fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ twice (Suc Zero) n next; Suc s ↦ top s n next }
fn apply_it (fuel : Nat) (n : Int) (o : Option (Int → Int)) : Int =
  match fuel { Zero ↦ match o { None ↦ (1 : Int); Some f ↦ top (Suc Zero) n f }; Suc s ↦ apply_it s n (choose n) }
fn answer (n : Int) : Int = apply_it (Suc Zero) n (None (Int → Int))"#,
        ),
        (
            "stored in data",
            r#"fn pick (fuel : Nat) (n : Int) (prefix : Int → Int) : Option (Int → Int) =
  match fuel { Zero ↦ Some (Int → Int) prefix; Suc s ↦ pick s n prefix }
fn answer (n : Int) : Int =
  match pick (Suc Zero) n (λseed. add_int (mul_int seed (0 : Int)) (7 : Int)) { None ↦ 1; Some build ↦ build n }"#,
        ),
    ] {
        assert_native_matches(name, &pure_program(declarations), (7, ""));
    }
}

/// Promise class: durable refusal, for a parameter changed at the recursive call as well as
/// passed on; it names the function and the parameter. MEASURED: the interpreter runs the
/// program and the native build refuses it. CLAIMED: passing on does not admit a function that
/// has no static source. THE GAP: one shape.
#[test]
fn a_parameter_without_a_static_source_is_refused_by_name() {
    let source = pure_program(
        r#"fn top (fuel : Nat) (n : Int) (next : Int → Int) : Int =
  match fuel { Zero ↦ twice (Suc Zero) n next; Suc s ↦ top s n (λm. next (add_int m (1 : Int))) }
fn answer (n : Int) : Int = top (Suc Zero) n (λm. add_int (mul_int m (0 : Int)) (7 : Int))"#,
    );
    assert_eq!(run_reference("changed", &source), (7, String::new()));
    let text = native(&source).expect_err("changed and passed on");
    let refusal =
        "parameter 2 of decl:native-program::top is not passed unchanged at a recursive call";
    assert!(text.contains(refusal), "{text}");
}
