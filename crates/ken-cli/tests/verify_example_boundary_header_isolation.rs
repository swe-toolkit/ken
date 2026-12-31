//! A checked `ken example` may have its own header without changing the
//! program's admitted boundary (spec 33 §3.2.1; 62 §3.2).
//! Promise class: durable invariant. The fixture's declared authority, not
//! checked-only source, determines runner and native admission.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use ken_elaborator::compiler_driver::{
    prepare_native_program_sources, CompilerSource, NativeProgramBuildError,
};
use ken_elaborator::program_admission::{admit_checked_main, ProgramAdmissionError};
use ken_elaborator::ElabEnv;
use tempfile::{tempdir, tempdir_in, TempDir};

const FULL_EXAMPLE: &str = "program capabilities FS FullAccess\nconst zz_example_probe : Nat = Zero";
const BARE_EXAMPLE: &str = "const zz_example_probe : Nat = Zero";
const WRONG_ABI: &str = "program capabilities FS NoAccess\n\
    import Capability.Process.Exit (host_pure)\n\
    fn main (_input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode = host_pure FullAccess ExitCode ExitCode.Success";
const OWN_ABI: &str = "program capabilities FS NoAccess\n\
    import Capability.Process.Exit (host_pure)\n\
    fn main (_input : ProcessInput) (_caps : ProgramCaps NoAccess) : HostIO NoAccess ExitCode = host_pure NoAccess ExitCode ExitCode.Success";
const PRINT_OWN_ABI: &str = "program capabilities FS NoAccess\n\
    import Capability.Console.Text (print_line)\n\
    import Capability.Process.Exit (host_program)\n\
    proc main (_input : ProcessInput) (_caps : ProgramCaps NoAccess) : HostIO NoAccess ExitCode visits [Console] = host_program NoAccess (print_line \"own authority\")";
const HEADERLESS_ABI: &str = "import Capability.Process.Exit (host_pure)\nfn main (_input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode = host_pure FullAccess ExitCode ExitCode.Success";
const FULL_WRITER_UNDER_ANONE: &str = r#"program capabilities FS NoAccess
import Capability.Filesystem.Authority (writeFile)
import Capability.Process.Exit (host_bind, host_fs, host_pure)
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match input {
    MkProcessInput arguments _environment _cwd |->
      match arguments {
        Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 30) ;
        Cons path _ |-> match caps {
          ProgramCaps.MkProgramCaps cap |->
            host_bind FullAccess (Result FileError Unit) ExitCode
              (host_fs FullAccess (Result FileError Unit) (writeFile cap path CreatePolicy.CreateNew path))
              (\written. match written {
                Err _ |-> host_pure FullAccess ExitCode (ExitCode.Failure 31) ;
                Ok _ |-> host_pure FullAccess ExitCode ExitCode.Success
              })
        }
      }
  }
"#;

fn catalog_roots() -> Vec<std::path::PathBuf> {
    vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn rooted_tempdir() -> TempDir {
    let parent = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    fs::create_dir_all(&parent).expect("fixture parent under catalog root");
    tempdir_in(parent).expect("rooted fixture directory")
}

fn literate(program: &str, example: Option<&str>) -> String {
    let mut text = format!("```ken\n{program}\n```\n");
    if let Some(example) = example {
        text.push_str(&format!("```ken example\n{example}\n```\n"));
    }
    text
}

fn run(path: &Path, source: &str) -> Output {
    fs::write(path, source).expect("write literate program");
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(path)
        .output()
        .expect("spawn production ken run")
}

fn assert_same_run(without: &Output, with: &Output) {
    assert_eq!(with.status.code(), without.status.code(), "exit status");
    assert_eq!(with.stdout, without.stdout, "stdout");
    assert_eq!(with.stderr, without.stderr, "stderr");
}

/// MEASURED: a real filesystem write requiring FullAccess cannot execute under
/// an NoAccess program boundary, with or without an FullAccess checked fence.
/// CLAIMED: example authority cannot be minted into a runner capability.
/// THE GAP: InvalidMainAbi is the narrow observable; the guarded path's
/// absence makes an incidental exit error unable to mask a live write.
#[test]
fn ken_run_example_header_cannot_mint_a_full_fs_write() {
    let dir = rooted_tempdir();
    let source = dir.path().join("entry.ken.md");
    let target = dir.path().join("forbidden.txt");
    let run_writer = |example| {
        fs::write(&source, literate(FULL_WRITER_UNDER_ANONE, example)).expect("write program");
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .current_dir(dir.path())
            .arg("run")
            .arg(&source)
            .arg("--")
            .arg("forbidden.txt")
            .output()
            .expect("run writer through CLI")
    };
    let control = run_writer(None);
    assert!(!target.exists(), "NoAccess control must not write the target");
    let with = run_writer(Some(FULL_EXAMPLE));
    assert!(
        !target.exists(),
        "checked-only FullAccess must not write the target"
    );
    assert!(!control.status.success(), "NoAccess cannot admit FullAccess writer");
    assert!(
        String::from_utf8_lossy(&control.stderr).contains("ProgramCaps NoAccess"),
        "the mismatch must name the program boundary: {:?}",
        control.stderr
    );
    assert_same_run(&control, &with);
}

/// MEASURED: a runnable NoAccess header with an FullAccess-shaped main stays an
/// InvalidMainAbi refusal despite an FullAccess checked fence. CLAIMED: the
/// checked fence cannot mint the runner's authority. THE GAP: the paired
/// positive row also measures a valid NoAccess main so unconditional rejection
/// cannot satisfy both.
#[test]
fn ken_run_cannot_admit_a_full_main_from_an_example_header() {
    let dir = rooted_tempdir();
    let path = dir.path().join("entry.ken.md");
    let control = run(&path, &literate(WRONG_ABI, None));
    let with = run(&path, &literate(WRONG_ABI, Some(FULL_EXAMPLE)));
    assert!(!control.status.success(), "unmatched NoAccess ABI must refuse");
    assert!(
        String::from_utf8_lossy(&control.stderr).contains("ProgramCaps NoAccess"),
        "refusal must name the program's NoAccess ABI: {:?}",
        control.stderr
    );
    assert_same_run(&control, &with);
}

/// MEASURED: an NoAccess main with an FullAccess checked fence runs identically to
/// the no-example program. CLAIMED: checked-only authority does not widen
/// the runner's own authority. THE GAP: the mismatched-main row above is the
/// opposing discriminator for an illegitimate FullAccess substitution.
#[test]
fn ken_run_keeps_its_own_anone_main_with_a_full_example() {
    let dir = rooted_tempdir();
    let path = dir.path().join("entry.ken.md");
    let control = run(&path, &literate(PRINT_OWN_ABI, None));
    let with = run(&path, &literate(PRINT_OWN_ABI, Some(FULL_EXAMPLE)));
    assert!(
        control.status.success(),
        "own-authority run must succeed: {:?}",
        control.stderr
    );
    assert_eq!(control.stdout, b"own authority\n");
    assert_same_run(&control, &with);
}

fn native_error(program: &str, example: Option<&str>, dependency: bool) -> NativeProgramBuildError {
    let mut sources = Vec::new();
    if dependency {
        sources.push(CompilerSource::new(
            "dependency.ken.md",
            literate("const zz_dependency : Nat = Zero", example),
        ));
        sources.push(CompilerSource::new("entry.ken", program));
    } else {
        sources.push(CompilerSource::new(
            "entry.ken.md",
            literate(program, example),
        ));
    }
    let sources = sources
        .into_iter()
        .map(|source| source.with_roots(catalog_roots()))
        .collect();
    prepare_native_program_sources("example_boundary_isolation", sources)
        .expect_err("native admission must refuse without a valid program boundary")
}

/// MEASURED: native preparation refuses the FullAccess main under the NoAccess
/// program header both with and without a checked FullAccess header. CLAIMED:
/// native authority follows the program, not the example. THE GAP: the
/// second native row catches laundering a header from a dependency.
#[test]
fn native_refuses_a_full_main_under_anone_despite_a_full_example() {
    for example in [None, Some(FULL_EXAMPLE)] {
        assert!(
            matches!(native_error(WRONG_ABI, example, false),
                NativeProgramBuildError::Admission(ProgramAdmissionError::InvalidMainAbi { authority })
                    if authority == "NoAccess"),
            "native must report the program's NoAccess authority"
        );
    }
}

/// MEASURED: a header only in a dependency's checked example does not
/// provide the later entry source's missing boundary. CLAIMED: a dependency
/// cannot supply runtime authority through checked-only content. THE GAP:
/// neither case has a real program header; both must reach typed admission.
#[test]
fn native_dependency_example_cannot_supply_missing_program_boundary() {
    for example in [None, Some(FULL_EXAMPLE)] {
        assert!(
            matches!(
                native_error(HEADERLESS_ABI, example, true),
                NativeProgramBuildError::Admission(ProgramAdmissionError::MissingProgramBoundary)
            ),
            "native must refuse the missing program boundary"
        );
    }
}

/// MEASURED: roots loading plus executing the entry's checked fences leaves
/// its program header equal to the header before the fence, even with FullAccess
/// in the fence. CLAIMED: the catalog-path route reaches the restoration
/// choke. THE GAP: root names are qualified and cannot use the direct CLI's
/// unqualified main admission; that admission is covered by the CLI rows.
#[test]
fn roots_entry_checked_example_cannot_replace_entry_boundary() {
    let root = tempdir().expect("catalog-like module root");
    let path = root.path().join("Entry.ken.md");
    let provider_dir = root.path().join("Capability/Process");
    fs::create_dir_all(&provider_dir).expect("create checked provider module path");
    fs::copy(
        catalog_roots()[0].join("Capability/Process/Exit.ken.md"),
        provider_dir.join("Exit.ken.md"),
    )
    .expect("copy the exact checked Exit provider into the one fixture root");
    let console_dir = root.path().join("Capability/Console");
    fs::create_dir_all(&console_dir).expect("create Exit's Console.Text dependency path");
    fs::copy(
        catalog_roots()[0].join("Capability/Console/Text.ken.md"),
        console_dir.join("Text.ken.md"),
    )
    .expect("copy Exit's checked Console.Text dependency into the one fixture root");
    for example in [None, Some(FULL_EXAMPLE)] {
        fs::write(&path, literate(OWN_ABI, example)).expect("write catalog-like entry");
        let mut env = ElabEnv::new().expect("prelude");
        env.elaborate_module_from_roots_v1(&[root.path().to_path_buf()], "Entry")
            .expect("entry with its own NoAccess program header");
        let program_header = env
            .boundary_header()
            .cloned()
            .expect("root program boundary");
        assert_eq!(
            program_header.capabilities.as_ref().expect("FS manifest")[0].authority,
            "NoAccess"
        );
        let results = env
            .execute_loaded_entry_checked_fences_v1("Entry")
            .expect("a checked FullAccess example is legal and executed");
        assert_eq!(results.len(), usize::from(example.is_some()));
        assert_eq!(env.boundary_header(), Some(&program_header));
    }
}

/// MEASURED: an example without a header preserves CLI exit/stdout/stderr,
/// including the successful NoAccess run. CLAIMED: restoration does not change
/// ordinary checked examples. THE GAP: this is one direct literate route;
/// the roots route above exercises another caller of the shared executor.
#[test]
fn headerless_example_keeps_ken_run_result_unchanged() {
    let dir = rooted_tempdir();
    let path = dir.path().join("entry.ken.md");
    let control = run(&path, &literate(PRINT_OWN_ABI, None));
    let with = run(&path, &literate(PRINT_OWN_ABI, Some(BARE_EXAMPLE)));
    assert!(control.status.success(), "valid NoAccess program must run");
    assert_same_run(&control, &with);
}

/// MEASURED: when a successfully checked headed example precedes a failing
/// example, the environment still retains the NoAccess program descriptor.
/// CLAIMED: restoration surrounds both Ok and Err executor exits. THE GAP:
/// the first example must succeed and write FullAccess before the second fails;
/// a single failing headed example would leave the header untouched anyway.
#[test]
fn failed_after_headed_example_restores_program_boundary() {
    let mut source = literate(OWN_ABI, Some(FULL_EXAMPLE));
    let bad_start = source.len();
    source.push_str("```ken example\nconst zz_bad : Nat = zz_unbound\n```\n");
    let mut env = ElabEnv::new().expect("prelude");
    env.set_catalog_roots_v1(&catalog_roots())
        .expect("checked catalog root");
    match env.elaborate_ken_md_file_v1(&source) {
        Err(ken_elaborator::ElabError::ParseError { span, .. }) => assert!(
            span.start >= bad_start && span.end <= source.len(),
            "the refusal must be the appended bad example fence, got {span:?}"
        ),
        other => panic!("expected the appended example fence to fail, got {other:?}"),
    }
    let descriptor = admit_checked_main(&env).expect("retained program authority");
    assert_eq!(descriptor.authority_name, "NoAccess");
}
