//! Native body-view inspection must expose canonical opaque type heads without
//! erasing the aliases that keep neutral type heads readable.

#![cfg(target_os = "linux")]

use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEADER: &str = r#"program capabilities FS AFull
import Capability.Process.Exit (host_pure)
fn code (n : Nat) : UInt8 =
  match n {
    Zero |-> (10 : UInt8);
    Suc a |-> match a {
      Zero |-> (11 : UInt8);
      Suc _b |-> (12 : UInt8)
    }
  }
"#;

const UNSUPPORTED_DEPENDENT_MOTIVE: &str = concat!(
    "error[E0075]: ken native-build: checked-core body view for checked computational IH ",
    "authoritative runtime body at decl:native-program::g failed in lane ",
    "unsupported_dependent_motive: declaration decl:native-program::g uses unsupported ",
    "dependent motive for decl:native-program::Nat\n",
);

fn check_row(definitions: &str, exit_byte: &str, refusal: Option<&str>) {
    // The CLI resolves imports from the source's ancestors, not its cwd.
    // Put the generated source in the checkout so it finds the checked-in catalog.
    let tmp = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let source = tmp.path().join("program.ken");
    let profile = tmp.path().join("profile.json");
    let artifacts = tmp.path().join("artifacts");
    std::fs::create_dir(&artifacts).unwrap();
    std::fs::write(&profile, PROFILE).unwrap();
    std::fs::write(
        &source,
        format!(
            "{HEADER}{definitions}\n\
             proc main (_input : ProcessInput) (_caps : ProgramCaps AFull)\n  \
               : HostIO AFull ExitCode visits [FS] =\n  \
               host_pure AFull ExitCode (ExitCode.Failure ({exit_byte}))\n"
        ),
    )
    .unwrap();
    let ken = env!("CARGO_BIN_EXE_ken");
    let interpreted = Command::new(ken).arg("run").arg(&source).output().unwrap();
    assert_eq!(interpreted.status.code(), Some(12), "{interpreted:?}");
    assert!(interpreted.stdout.is_empty(), "{interpreted:?}");
    assert!(interpreted.stderr.is_empty(), "{interpreted:?}");

    let built = Command::new(ken)
        .arg("native-build")
        .arg(&source)
        .arg(&artifacts)
        .arg(&profile)
        .output()
        .unwrap();
    if let Some(expected) = refusal {
        assert_eq!(built.status.code(), Some(1), "{built:?}");
        assert_eq!(built.stderr, expected.as_bytes(), "{built:?}");
        assert!(built.stdout.is_empty(), "{built:?}");
        assert!(std::fs::read_dir(&artifacts).unwrap().next().is_none());
        return;
    }
    assert!(built.status.success(), "{built:?}");
    let native = Command::new(artifacts.join("ken-starter"))
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert_eq!(native.status.code(), Some(12), "{native:?}");
    assert_eq!(native.stdout, interpreted.stdout);
    assert_eq!(native.stderr, interpreted.stderr);
}

const INT_EXIT: &str = "match eq_int (g (Suc (Suc Zero))) (3 : Int) { \
    True |-> (12 : UInt8); False |-> (13 : UInt8) }";

// Durable invariant. MEASURED: recursive IntOf and ByteOf functions execute
// like the interpreter. CLAIMED: spelling these primitive result types via
// a transparent alias preserves native admission. THE GAP: the opaque
// postulate case is structural only (covered by the kernel inspection pin).
#[test]
fn int_alias_preserves_native_execution() {
    check_row(
        "fn IntOf (n : Nat) : Type = Int\n\
         fn g (n : Nat) : IntOf n = match n { Zero |-> (3 : Int); Suc k |-> g k }",
        INT_EXIT,
        None,
    );
}

#[test]
fn uint8_alias_preserves_native_execution() {
    check_row(
        "fn ByteOf (n : Nat) : Type = UInt8\n\
         fn g (n : Nat) : ByteOf n = match n { Zero |-> (12 : UInt8); Suc k |-> g k }",
        "g (Suc (Suc Zero))",
        None,
    );
}

// Durable controls. MEASURED: these four shapes retain exit 12 in both
// lanes. CLAIMED: the repair preserves admission for these other motives.
// THE GAP: these are representative programs, not a census of motive forms.
#[test]
fn direct_int_preserves_native_execution() {
    check_row(
        "fn g (n : Nat) : Int = match n { Zero |-> (3 : Int); Suc k |-> g k }",
        INT_EXIT,
        None,
    );
}

#[test]
fn nat_alias_preserves_native_execution() {
    check_row(
        "fn NatOf (n : Nat) : Type = Nat\n\
         fn g (n : Nat) : NatOf n = match n { Zero |-> Suc (Suc Zero); Suc k |-> g k }",
        "code (g (Suc (Suc Zero)))",
        None,
    );
}

#[test]
fn variable_alias_independent_of_scrutinee_preserves_native_execution() {
    check_row(
        "const Same (a : Type) : Type = a\n\
         fn walk3 (a : Type) (x : a) (n : Nat) : Same a =\n  \
           match n { Zero |-> x; Suc k |-> walk3 a x k }",
        "code (walk3 Nat (Suc (Suc Zero)) (Suc (Suc (Suc Zero))))",
        None,
    );
}

#[test]
fn stuck_type_family_preserves_native_execution() {
    check_row(
        "fn Fam (n : Nat) : Type = match n { Zero |-> Nat; Suc _j |-> Nat }\n\
         fn g (n : Nat) : Fam n = match n { Zero |-> Suc (Suc Zero); Suc k |-> Suc (Suc Zero) }",
        "code (g (Suc Zero))",
        None,
    );
}

// Transition sentinel until native admission for this dependent-motive
// shape is deliberately revised. MEASURED: the refusal is the dependent
// motive lane, not the unreadable-sort lane, with no artifacts. CLAIMED:
// inspection retains the declared sort of this variable-headed family.
// THE GAP: an exact refusal does not establish native execution.
#[test]
fn variable_headed_dependent_motive_refuses_at_checked_body_view() {
    check_row(
        "fn Id (a : Type) (n : Nat) : Type = a\n\
         fn g (a : Type) (x : a) (n : Nat) : Id a n = match n { Zero |-> x; Suc k |-> g a x k }",
        "code (g Nat (Suc (Suc Zero)) (Suc (Suc Zero)))",
        Some(UNSUPPORTED_DEPENDENT_MOTIVE),
    );
}
