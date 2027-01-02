//! RT-NATIVE-RECURSIVE-INVOCATION-APP-ORDER AC-4. Erasure binds each
//! recursive call to the template the collector stamped at that call's
//! checked node, whatever order the lowering arm visits operands in.
//!
//! The oracle is independent of erasure's lookup. The collector reports, by
//! the doc-hidden template audit, which template it stamped at which checked
//! preorder node. The prepared Runtime program shows which template each
//! emitted marker carries and which call that marker wraps. Each row
//! identifies a marker's call from the Runtime program alone: its callee,
//! and the de Bruijn index of its argument.
//!
//! The programs keep the function that they choose in a constructor of an
//! indexed family. A function that is chosen by a `match` and applied at once,
//! or taken out of a constructor of a family without an index, is given its
//! operands in each arm before erasure, so its recursive calls are performed
//! there and carry no marker (RT-NATIVE-NESTED-PATTERN-BEFORE-A-FIELD,
//! LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER). If a match on an
//! indexed family is taken apart too, these rows need another form that is kept.
//!
//! `repro_c_binds_and_is_refused_as_kept_data`. Promise class: transition
//! sentinel, retired when native code can keep a HostIO computation as data.
//! MEASURED: the `ping` of the Adversary's repro c, with its function kept in a
//! constructor, prepares beside a `pong` that owns an oriented frame, and every
//! marker carries the template stamped for its callee. Beside a `pong` that
//! owns none, `native-build` refuses the program because `g (pong m)` keeps a
//! performing call as data, not by `checked_recursive_invocation_mismatch`.
//! CLAIMED: binding is not the first refusal of either program. THE GAP: the
//! refusal as data is not a binding property; when it lifts, this row goes red
//! and its new first refusal is to be pinned.
//!
//! `repro_c_as_written_runs_as_in_ken_run`. Promise class: durable invariant.
//! MEASURED: output and exit code of repro c itself, and of repro c with its
//! function in a constructor without an index, native and in `ken run`.
//! CLAIMED: no call is lost or repeated. THE GAP: the lines that `pong` prints
//! are alike, so their order is not seen, and the programs hold no marker, so
//! this row says nothing about binding.
//!
//! `same_callee_twin_binds_each_occurrence_to_its_node_template`. Promise
//! class: durable invariant. MEASURED: `join (ping m) (ping k)`, with `join` a
//! function matched out of a constructor, so the generic application arm lowers
//! the operands right to left. Both calls have one callee and one arity, so a
//! swapped binding passes every callee, group, SCC and arity check. The marker
//! wrapping `ping m` (the outer binder, the larger index) carries the
//! template stamped at the earlier preorder node, and `ping k` the later
//! one. `pong` has a frame, so it returns its computation as data, as `ping`
//! does. The plain `pong` performs, and the guard refuses its call in
//! `ping`'s `Zero` arm. CLAIMED: binding follows the checked node in every
//! arm. THE GAP: one arm (generic application) and one route (the host
//! computation) are exercised here; the constructor row covers the
//! index-order arm.
//!
//! `constructor_operands_bind_their_own_callee_templates`. Promise class:
//! durable invariant. MEASURED: `MkTwo (ping m) (pong k)` prepares, and every
//! emitted marker carries the template stamped for its own callee.
//! CLAIMED: a binding that hands an occurrence another node's template is
//! refused or detected. THE GAP: `pong`-callee templates appear as markers
//! only because `pong` here owns an oriented frame.
//!
//! `withholding_one_node_seed_refuses_missing_at_that_node`. Promise class:
//! durable invariant. MEASURED: withholding the seed stamped at one twin
//! node refuses `checked_recursive_invocation_missing` naming that node.
//! CLAIMED: a consuming arm never falls back to another occurrence's seed.
//! THE GAP: the audit can only withhold, so it cannot show an injected
//! template being refused.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

use ken_elaborator::compiler_driver::{
    audit_checked_template_nodes_v1, prepare_native_program_sources, CheckedTemplateFamilyV1,
    CheckedTemplateNodeV1, CompilerSource, NativeProgramBuildError,
};
use ken_elaborator::erasure::ErasureError;

/// Stated stack for checked preparation of these small fixtures. They prepare
/// on a 16 MiB thread; 32 MiB leaves twice that as headroom rather than
/// inheriting `RUST_MIN_STACK` or the 2 MiB test default.
const PREPARATION_STACK: usize = 32 * 1024 * 1024;

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64},"persistent":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64}}"#;

const HEADER: &str = r#"program capabilities FS ReadOnly
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_program, host_pure)
data Step : Bool → Type where { MkStep : (HostIO ReadOnly Unit → HostIO ReadOnly Unit) → Step True }
"#;

/// The plain `pong` of repro c prints only when `ping` starts at an odd depth.
const MAIN: &str = r#"proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly Unit ExitCode (ping (Suc (Suc (Suc (Suc (Suc Zero))))))
    (\done. host_program ReadOnly (print_line "b"))
"#;

/// `pong` with one host-bind site of its own, so calls to `pong` own an
/// oriented frame and carry a Runtime marker.
const PONG_WITH_FRAME: &str = r#"proc pong (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  match n {
    Zero ↦ host_console ReadOnly Unit (print_line "pong") ;
    Suc m ↦ let f : Step True = match m {
        Zero ↦ MkStep (\h. h) ;
        Suc k ↦ MkStep (\h. host_bind ReadOnly Unit Unit h (\done. ping k))
      } in match f { MkStep g ↦ g (ping m) }
  }
"#;

const PLAIN_PONG: &str = r#"proc pong (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  match n {
    Zero ↦ host_console ReadOnly Unit (print_line "pong") ;
    Suc m ↦ ping m
  }
"#;

/// Adversary repro c: `f`'s operand is lowered before `f` itself.
const REPRO_C_PING: &str = r#"proc ping (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  match n {
    Zero ↦ host_pure ReadOnly Unit MkUnit ;
    Suc m ↦ let f : HostIO ReadOnly Unit → HostIO ReadOnly Unit = match m {
        Zero ↦ \h. h ;
        Suc k ↦ \h. host_bind ReadOnly Unit Unit h (\done. ping k)
      } in f (pong m)
  }
"#;

/// Repro c with its function kept in a constructor: `g`'s operand is lowered
/// before `g` itself.
const KEPT_REPRO_C_PING: &str = r#"proc ping (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  match n {
    Zero ↦ host_pure ReadOnly Unit MkUnit ;
    Suc m ↦ let f : Step True = match m {
        Zero ↦ MkStep (\h. h) ;
        Suc k ↦ MkStep (\h. host_bind ReadOnly Unit Unit h (\done. ping k))
      } in match f { MkStep g ↦ g (pong m) }
  }
"#;

/// `join` is a field of the stuck `g`, so `join (ping m) (ping k)` takes the
/// generic application arm. The `Zero` arm of `g` gives `ping` its oriented
/// frame.
const TWIN_PING: &str = r#"data Join : Bool → Type where { MkJoin : (HostIO ReadOnly Unit → HostIO ReadOnly Unit → HostIO ReadOnly Unit) → Join True }
proc ping (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  match n {
    Zero ↦ host_pure ReadOnly Unit MkUnit ;
    Suc m ↦ match m {
      Zero ↦ pong m ;
      Suc k ↦ let g : Join True = match k {
          Zero ↦ MkJoin (\x. \y. host_bind ReadOnly Unit Unit x (\done. y)) ;
          Suc j ↦ MkJoin (\x. \y. y)
        } in match g { MkJoin join ↦ join (ping m) (ping k) }
    }
  }
"#;

const CONSTRUCTOR_PING: &str = r#"data Two = MkTwo (HostIO ReadOnly Unit) (HostIO ReadOnly Unit)
data Use : Bool → Type where { MkUse : (Two → HostIO ReadOnly Unit) → Use True }
proc ping (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  match n {
    Zero ↦ host_pure ReadOnly Unit MkUnit ;
    Suc m ↦ match m {
      Zero ↦ pong m ;
      Suc k ↦ let g : Use True = match k {
          Zero ↦ MkUse (\t. match t { MkTwo x y ↦ host_bind ReadOnly Unit Unit x (\done. y) }) ;
          Suc j ↦ MkUse (\t. match t { MkTwo x y ↦ y })
        } in match g { MkUse use_two ↦ use_two (MkTwo (ping m) (pong k)) }
    }
  }
"#;

fn program(ping: &str, pong: &str) -> String {
    format!("{HEADER}{ping}{pong}{MAIN}")
}

/// One `CheckedRecursiveInvocation` marker of the prepared Runtime program.
#[derive(Debug)]
struct Marker {
    call_template_id: u64,
    callee: String,
    arguments: String,
}

/// What a preparation produced, extracted on its own thread.
struct Prepared {
    result: Result<Vec<Marker>, NativeProgramBuildError>,
    nodes: Vec<CheckedTemplateNodeV1>,
}

/// Prepare `source` under the template audit, withholding the recursive
/// seeds `withhold` selects.
fn prepare(
    package: &'static str,
    source: String,
    withhold: impl Fn(&CheckedTemplateNodeV1) -> bool + Send + 'static,
) -> Prepared {
    std::thread::Builder::new()
        .name(format!("node-identity-{package}"))
        .stack_size(PREPARATION_STACK)
        .spawn(move || {
            let roots = vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
            ];
            let (result, nodes) = audit_checked_template_nodes_v1(withhold, || {
                prepare_native_program_sources(
                    package,
                    vec![CompilerSource::new("main.ken", &source).with_roots(roots)],
                )
                .map(|preparation| markers(&format!("{:?}", preparation.runtime_program())))
            });
            Prepared {
                result,
                nodes: nodes
                    .into_iter()
                    .filter(|node| node.family == CheckedTemplateFamilyV1::RecursiveInvocation)
                    .collect(),
            }
        })
        .expect("spawn stated-stack checked preparation")
        .join()
        .expect("checked preparation must not panic")
}

/// Read every recursive-invocation marker out of the Runtime program's
/// structural rendering: its template id, the callee of the `Call` it wraps,
/// and that call's argument list.
fn markers(rendered: &str) -> Vec<Marker> {
    const MARKER: &str = "CheckedRecursiveInvocation { call_template_id: ";
    const CALLEE: &str = "body: Call { callee: DeclarationRef { symbol: \"";
    const ARGS: &str = "args: [";
    let mut found = Vec::new();
    let mut rest = rendered;
    while let Some(at) = rest.find(MARKER) {
        rest = &rest[at + MARKER.len()..];
        let digits = rest.find(|c: char| !c.is_ascii_digit()).expect("id ends");
        let call_template_id = rest[..digits].parse().expect("marker id");
        let callee_at = rest.find(CALLEE).expect("a marker wraps a declaration call") + CALLEE.len();
        let callee_len = rest[callee_at..].find('"').expect("callee symbol ends");
        let callee = rest[callee_at..callee_at + callee_len].to_string();
        let args_at = callee_at + rest[callee_at..].find(ARGS).expect("call arguments") + ARGS.len();
        let mut depth = 1usize;
        let mut end = args_at;
        for (offset, c) in rest[args_at..].char_indices() {
            match c {
                '[' | '(' | '{' => depth += 1,
                ']' | ')' | '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                end = args_at + offset;
                break;
            }
        }
        found.push(Marker {
            call_template_id,
            callee,
            arguments: rest[args_at..end].to_string(),
        });
    }
    found
}

/// The de Bruijn index of a marker call's sole `Var` argument.
fn sole_var_index(marker: &Marker) -> usize {
    marker
        .arguments
        .strip_prefix("Var(")
        .and_then(|rest| rest.strip_suffix(')'))
        .and_then(|index| index.parse().ok())
        .unwrap_or_else(|| panic!("expected one variable argument: {marker:?}"))
}

/// The recursive templates `owner` stamped for calls to `callee`, in checked
/// preorder.
fn stamped<'a>(
    nodes: &'a [CheckedTemplateNodeV1],
    package: &str,
    owner: &str,
    callee: &str,
) -> Vec<&'a CheckedTemplateNodeV1> {
    let owner = format!("decl:{package}::{owner}");
    let callee = format!("decl:{package}::{callee}");
    let mut found = nodes
        .iter()
        .filter(|node| node.owner == owner && node.callee.as_deref() == Some(callee.as_str()))
        .collect::<Vec<_>>();
    found.sort_by_key(|node| node.checked_node_id);
    found
}

fn invoke(command: &str, source: &Path, rest: &[&Path]) -> Output {
    let mut process = Command::new(env!("CARGO_BIN_EXE_ken"));
    process.arg(command).arg(source);
    for argument in rest {
        process.arg(argument);
    }
    process.output().expect("run ken")
}

/// Run `source` with `ken run`, build it with `native-build`, and run what that
/// made, if it made anything.
fn run_and_build(source: &str) -> (Output, Output, Option<Output>) {
    // Isolated sources find their catalog root by ancestor discovery, so the
    // fixture lives under this checkout's target directory.
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&scratch).expect("create fixture scratch directory");
    let dir = tempfile::tempdir_in(&scratch).expect("isolated native fixture");
    let source_path = dir.path().join("program.ken");
    std::fs::write(&source_path, source).expect("write Ken fixture");
    let run = invoke("run", &source_path, &[]);
    let artifact = dir.path().join("artifact");
    let profile = dir.path().join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).expect("write native profile");
    let build = invoke("native-build", &source_path, &[&artifact, &profile]);
    let native = build.status.success().then(|| {
        let mut native = Command::new("timeout");
        native.arg("60s").arg(artifact.join("ken-starter"));
        native.output().expect("run the native program")
    });
    (run, build, native)
}

#[test]
fn repro_c_binds_and_is_refused_as_kept_data() {
    let prepared = prepare("reproc", program(KEPT_REPRO_C_PING, PONG_WITH_FRAME), |_| false);
    let markers = prepared
        .result
        .expect("repro c binds every recursive call it consumes");
    assert!(
        markers.iter().any(|marker| marker.callee == "decl:reproc::pong"),
        "the operand `pong m` carries a marker: {markers:?}"
    );
    for marker in &markers {
        let node = prepared
            .nodes
            .iter()
            .find(|node| node.call_template_id == marker.call_template_id)
            .expect("each marker carries a stamped template");
        assert_eq!(node.callee.as_deref(), Some(marker.callee.as_str()));
    }

    let (run, build, _) = run_and_build(&program(KEPT_REPRO_C_PING, PLAIN_PONG));
    assert_eq!(run.status.code(), Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert_ne!(build.status.code(), Some(0), "the refusal as data is the pinned boundary");
    assert!(
        !stderr.contains("checked_recursive_invocation"),
        "binding must not refuse: {stderr}"
    );
    assert!(
        stderr.contains("::ping [host_computation_as_data]")
            && stderr.contains("the call at checked path [14, 20, 1, 15, 20, 0, 14, 16] performs"),
        "the first refusal is the operand `pong m`: {stderr}"
    );
}

#[test]
fn repro_c_as_written_runs_as_in_ken_run() {
    let without_index = program(KEPT_REPRO_C_PING, PLAIN_PONG)
        .replace(
            "data Step : Bool → Type where { MkStep :",
            "data Step : Type where { MkStep :",
        )
        .replace("Step True", "Step");
    for source in [program(REPRO_C_PING, PLAIN_PONG), without_index] {
        let (run, build, native) = run_and_build(&source);
        let native = native
            .unwrap_or_else(|| panic!("native-build: {}", String::from_utf8_lossy(&build.stderr)));
        for (route, output) in [("ken run", run), ("native", native)] {
            assert_eq!(output.status.code(), Some(0), "{route}: {output:?}");
            assert_eq!(
                String::from_utf8_lossy(&output.stdout),
                "pong\npong\npong\npong\nb\n",
                "{route}: {source}"
            );
        }
    }
}

#[test]
fn same_callee_twin_binds_each_occurrence_to_its_node_template() {
    let prepared = prepare("twin", program(TWIN_PING, PONG_WITH_FRAME), |_| false);
    let markers = prepared
        .result
        .expect("the twin binds both calls");
    let [first, second] = stamped(&prepared.nodes, "twin", "ping", "ping")[..] else {
        panic!("ping stamps two ping-callee templates: {:?}", prepared.nodes)
    };
    let bound = |node: &CheckedTemplateNodeV1| {
        let found = markers
            .iter()
            .filter(|marker| marker.call_template_id == node.call_template_id)
            .collect::<Vec<_>>();
        let [marker] = found[..] else {
            panic!("one marker per template {}: {markers:?}", node.call_template_id)
        };
        assert_eq!(marker.callee, "decl:twin::ping");
        sole_var_index(marker)
    };
    // `ping m` precedes `ping k` in the checked preorder, and `m` is bound
    // outside `k`, so its argument has the larger index.
    assert!(
        bound(first) > bound(second),
        "the earlier node's template wraps `ping m`, the later one `ping k`"
    );
}

#[test]
fn constructor_operands_bind_their_own_callee_templates() {
    let prepared = prepare("ctor", program(CONSTRUCTOR_PING, PONG_WITH_FRAME), |_| false);
    let markers = prepared
        .result
        .expect("the constructor operands bind their own templates");
    for callee in ["ping", "pong"] {
        assert!(
            !stamped(&prepared.nodes, "ctor", "ping", callee).is_empty(),
            "ping stamps a {callee}-callee template"
        );
    }
    for node in &prepared.nodes {
        let found = markers
            .iter()
            .filter(|marker| marker.call_template_id == node.call_template_id)
            .collect::<Vec<_>>();
        let [marker] = found[..] else {
            panic!("one marker per stamped template {node:?}: {markers:?}")
        };
        assert_eq!(node.callee.as_deref(), Some(marker.callee.as_str()), "{node:?}");
    }
}

#[test]
fn withholding_one_node_seed_refuses_missing_at_that_node() {
    let nodes = prepare("twin", program(TWIN_PING, PONG_WITH_FRAME), |_| false).nodes;
    let [_, withheld] = stamped(&nodes, "twin", "ping", "ping")[..] else {
        panic!("ping stamps two ping-callee templates: {nodes:?}")
    };
    let (owner, node_id) = (withheld.owner.clone(), withheld.checked_node_id);
    let prepared = prepare("twin", program(TWIN_PING, PONG_WITH_FRAME), move |node| {
        node.family == CheckedTemplateFamilyV1::RecursiveInvocation
            && node.owner == owner
            && node.checked_node_id == node_id
    });
    match prepared.result {
        Err(NativeProgramBuildError::Erasure(ErasureError::ExpressionLowering {
            lane,
            reason,
            ..
        })) => {
            assert_eq!(lane, "checked_recursive_invocation_missing");
            assert!(reason.contains(&format!("Some({node_id})")), "{reason}");
        }
        Err(other) => panic!("expected the missing-template refusal, got {other}"),
        Ok(_) => panic!("a withheld node seed must refuse"),
    }
}
