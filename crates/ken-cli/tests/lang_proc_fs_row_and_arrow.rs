//! Spec 36 §2.5, FSRA Increment 1: a non-space proc's final non-tree
//! result carries the applicable effect signature, indexed by a *written*
//! checked Cap. Promise class: durable invariant. MEASURED: core-type
//! conversion on seven discriminating shapes, a checked FS bind with
//! read_bytes as its computation argument, exact CLI diagnostics, and
//! executed output for FS-plus-Console and arrow-final lets. CLAIMED: the
//! returned tree has the right signature, authority index and placement,
//! with the FS action sequenced into that tree. THE GAP: the FS bind pin
//! relies on the separately checked bind/read_bytes definitions; these
//! examples do not enumerate every nested arrow or host op, though the
//! summand classifier's HostOpV1 match is exhaustive.

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{convert_type, Context, Decl, Term};
use std::process::{Command, Output};

fn assert_core_type(case: &str, source: &str, name: &str, expected: &str) -> ElabEnv {
    let mut env = ElabEnv::new().expect("checked prelude");
    env.set_catalog_roots_v1(&[
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
    ])
    .expect("checked catalog root");
    let source = format!("{source}\ndef Expected = {expected}\n");
    env.elaborate_file(&source)
        .unwrap_or_else(|error| panic!("{case}: {error:?}"));
    let id = env.globals[name];
    let expected_id = env.globals["Expected"];
    let Some(Decl::Transparent { ty: actual, .. }) = env.env.lookup(id) else {
        panic!("{case}: tested declaration is not a checked definition");
    };
    let Some(Decl::Transparent { body: expected, .. }) = env.env.lookup(expected_id) else {
        panic!("{case}: expected type is not a checked definition");
    };
    assert!(
        convert_type(&env.env, &Context::new(), actual, expected),
        "{case}: emitted core type {actual:?} differs from separately checked {expected:?}"
    );
    env
}

fn app_spine(mut term: &Term) -> (&Term, Vec<&Term>) {
    let mut arguments = Vec::new();
    while let Term::App(function, argument) = term {
        arguments.push(argument.as_ref());
        term = function;
    }
    arguments.reverse();
    (term, arguments)
}

fn cli(case: &str, subcommand: &str, source: &str) -> Output {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp")
        .join(format!("ken-fsra-inc1-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("create rooted fixture directory");
    let path = root.join(format!("{case}.ken"));
    let identifiers: std::collections::BTreeSet<_> = source
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .collect();
    let console = ["IO", "print_line"]
        .into_iter()
        .filter(|name| identifiers.contains(name))
        .collect::<Vec<_>>();
    let mut imports = String::new();
    if !console.is_empty() {
        imports.push_str(&format!(
            "import Capability.Console.Text ({})\n",
            console.join(", ")
        ));
    }
    if source.contains("read_bytes") {
        imports.push_str("import Capability.Filesystem.Authority (read_bytes)\n");
    }
    if source.contains("host_program") {
        imports.push_str("import Capability.Process.Exit (host_program)\n");
    }
    let selected = if let Some(header_end) = source.find('\n') {
        if source.starts_with("program capabilities FS ") {
            format!(
                "{}\n{imports}{}",
                &source[..header_end],
                &source[header_end + 1..]
            )
        } else {
            format!("{imports}{source}")
        }
    } else {
        format!("{imports}{source}")
    };
    std::fs::write(&path, selected).expect("write fixture");
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg(subcommand)
        .arg(path)
        .output()
        .expect("invoke Ken CLI")
}

fn assert_check_error(case: &str, source: &str, code: &str, reason: &str) {
    let output = cli(case, "check", source);
    assert_eq!(output.status.code(), Some(1), "{case}: {output:?}");
    assert!(output.stdout.is_empty(), "{case}: check cannot run effects");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(code), "{case}: wrong code: {stderr}");
    assert!(stderr.contains(reason), "{case}: wrong refusal: {stderr}");
}

#[test]
fn written_cap_binds_fs_tree_at_final_value() {
    assert_core_type(
        "P1 written dependent authority",
        "import Capability.Filesystem.Authority (FS)\n\
         proc f (a : Auth) (c : Cap a) (x : Nat) : Nat visits [FS] = x",
        "f",
        "(a : Auth) -> Cap a -> Nat -> FS a Nat",
    );
}

#[test]
fn fs_action_with_written_cap_sequences_in_returned_tree() {
    // A real FS action, not merely a row label: the let must bind its
    // Result payload into the returned FS tree, not hold or erase the action.
    let source = "import Capability.Filesystem.Authority (FS, read_bytes)\n\
                  proc f (c : Cap FullAccess) : Nat visits [FS] =\n\
                  let r = read_bytes FullAccess c (bytes_encode \"missing\") in Suc Zero";
    let env = assert_core_type(
        "P1 performed FS let",
        source,
        "f",
        "Cap FullAccess -> FS FullAccess Nat",
    );
    let Some(Decl::Transparent {
        body: Term::Lam(_, body),
        ..
    }) = env.env.lookup(env.globals["f"])
    else {
        panic!("P1: expected checked parameter lambda");
    };
    // Inspect the emitted tree, not its declared type: read_bytes must be
    // the computation argument of the checked FS bind, with a continuation.
    let (head, arguments) = app_spine(body);
    assert!(
        matches!(head, Term::Const { id, .. } if *id == env.globals["bind"]),
        "P1: the returned body must sequence via checked bind, got {body:?}"
    );
    assert_eq!(
        arguments.len(),
        6,
        "P1: bind's signature arguments and continuation"
    );
    let (action, action_args) = app_spine(arguments[4]);
    assert!(
        matches!(action, Term::Const { id, .. } if *id == env.globals["read_bytes"]),
        "P1: read_bytes must be the bound FS action, got {:?}",
        arguments[4]
    );
    assert_eq!(
        action_args.len(),
        3,
        "P1: read_bytes receives Auth, Cap and path"
    );
    assert!(
        matches!(arguments[5], Term::Lam(..)),
        "P1: bind must carry its continuation"
    );
}

#[test]
fn fs_plus_console_cap_gives_hostio_and_runs_one_action_before_result() {
    assert_core_type(
        "P2 closed authority and ambient",
        "import Capability.Console.Text (print_line)\n\
         proc f (c : Cap FullAccess) : String visits [FS, Console] =\n\
           let r = print_line \"x\" in \"one\"",
        "f",
        "Cap FullAccess -> HostIO FullAccess String",
    );
    let source = "program capabilities FS FullAccess\n\
        proc f (c : Cap FullAccess) : String visits [FS, Console] =\n\
          let r = print_line \"x\" in \"one\"\n\
        proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)\n\
          : HostIO FullAccess ExitCode visits [FS, Console] =\n\
          match caps {\n\
            ProgramCaps.MkProgramCaps cap |->\n\
              let selected : String = f cap in\n\
              host_program FullAccess (print_line selected)\n\
          }\n";
    let run = cli("P2-fs-console", "run", source);
    assert_eq!(
        run.status.code(),
        Some(0),
        "P2: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.stdout, b"x\none\n");
}

#[test]
fn host_operation_labels_select_their_family_summand() {
    assert_core_type(
        "P3 Process plus Console",
        "proc p (c : Cap ReadOnly) : Nat visits [Process, Console] = Suc Zero",
        "p",
        "Cap ReadOnly -> HostIO ReadOnly Nat",
    );
    for label in ["FsOpen", "MappingAllocate", "ResourceRelease"] {
        assert_core_type(
            &format!("P3 {label}"),
            &format!("import Capability.Filesystem.Authority (FS)\nproc p (c : Cap FullAccess) : Nat visits [{label}] = Suc Zero"),
            "p",
            "Cap FullAccess -> FS FullAccess Nat",
        );
    }
}

#[test]
fn fs_label_without_written_cap_contributes_no_host_summand() {
    assert_core_type(
        "P4 FS only without Cap",
        "proc p (x : Nat) : Nat visits [FS] = x",
        "p",
        "Nat -> Nat",
    );
    assert_core_type(
        "P4 FS and Console without Cap",
        "import Capability.Console.Text (IO)\n\
         proc p (x : Nat) : Nat visits [FS, Console] = x",
        "p",
        "Nat -> IO Nat",
    );
    // An authority extracted inside the body is not a written Cap parameter.
    // It cannot retrofit an FS signature onto the declaration's plain result.
    assert_check_error(
        "P4 FS action without written Cap",
        "proc p (caps : ProgramCaps FullAccess) : Nat visits [FS] =\n\
           match caps { ProgramCaps.MkProgramCaps cap |->\n\
             let r = read_bytes FullAccess cap (bytes_encode \"missing\") in Suc Zero }",
        "error[E0038]",
        "cannot be sequenced (36 §2.4)",
    );
}

#[test]
fn written_cap_indices_must_convert_in_the_written_context() {
    let mut env = ElabEnv::new().expect("checked prelude");
    env.set_catalog_roots_v1(&[
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
    ])
    .expect("checked catalog root");
    let err = env
        .elaborate_file(
            "import Capability.Filesystem.Authority (FS)\n\
             proc p (a : Auth) (first : Cap a) (second : Cap FullAccess)\n\
               : Nat visits [FS] = Suc Zero",
        )
        .expect_err("two distinct written Auth indices cannot share an FS tree");
    assert!(
        matches!(&err, ElabError::TypeMismatch { reason, .. }
            if reason.contains("written FS capabilities with different Auth indices")),
        "P5 must reject the index mismatch: {err:?}"
    );
    assert_core_type(
        "P5 equal bound Auth indices",
        "import Capability.Filesystem.Authority (FS)\n\
         proc p (a : Auth) (first : Cap a) (second : Cap a)\n\
           : Nat visits [FS] = Suc Zero",
        "p",
        "(a : Auth) -> Cap a -> Cap a -> FS a Nat",
    );
}

#[test]
fn arrow_final_result_wraps_only_inside_the_last_lambda() {
    assert_core_type(
        "P6 arrow-final",
        "import Capability.Console.Text (IO, print_line)\n\
         proc h : Unit -> Nat visits [Console] =\n\
           \\_. let r = print_line \"x\" in Suc Zero",
        "h",
        "Unit -> IO Nat",
    );
    assert_core_type(
        "P6 two final arrows",
        "import Capability.Console.Text (IO, print_line)\n\
         proc h : Unit -> Unit -> Nat visits [Console] =\n\
           \\_. \\_. let r = print_line \"x\" in Suc Zero",
        "h",
        "Unit -> Unit -> IO Nat",
    );
    let source = "program capabilities FS ReadOnly\n\
        proc h : Unit -> Nat visits [Console] =\n\
          \\_. let r = print_line \"x\" in Suc Zero\n\
        proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)\n\
          : HostIO ReadOnly ExitCode visits [Console] =\n\
          let n : Nat = h MkUnit in host_program ReadOnly (print_line \"y\")\n";
    let run = cli("P6-arrow-inner", "run", source);
    assert_eq!(
        run.status.code(),
        Some(0),
        "P6: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.stdout, b"x\ny\n");
    assert_check_error(
        "P6-arrow-outer",
        "proc outer : Unit -> IO Unit visits [Console] =\n\
         let r = print_line \"x\" in\n\
         \\_. ITree.Ret ConsoleOp console_resp Unit MkUnit",
        "error[E0038]",
        "cannot be sequenced (36 §2.4)",
    );
}

#[test]
fn user_rebound_cap_name_does_not_supply_prelude_authority() {
    assert_core_type(
        "P7 shadowed Cap",
        "import Capability.Console.Text (IO)\n\
         data Cap (a : Auth) : Type where { MkCap : Cap a }\n\
         proc p (c : Cap FullAccess) : Nat visits [FS, Console] = Suc Zero",
        "p",
        "Cap FullAccess -> IO Nat",
    );
}
