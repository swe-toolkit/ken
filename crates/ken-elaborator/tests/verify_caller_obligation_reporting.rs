use std::fs;

use ken_elaborator::checked_core::{CheckedCorePackage, ObligationStatus, StableSymbol};
use ken_elaborator::compiler_driver::{
    compile_ken_source, CompilerSource, CompilerTargetKind, TargetSelector,
};
use ken_elaborator::{render_open_obligations, render_open_obligations_of_run, ElabEnv};
use tempfile::tempdir;

const OPEN_FILE: &str = r#"const ac0_need : String requires Equal Int 0 0 = "ac0-run"
const ac0_use : String = ac0_need
const main : String = ac0_use
"#;

const NONE_FILE: &str = "const ac0_use : String = \"ac0-run\"\nconst main : String = ac0_use\n";

const DISCHARGED_FILE: &str = r#"const ac0_need : String requires Equal Int 0 0 = "ac0-run"
fn ac0_use (p : Top) : String = ac0_need
const main : String = ac0_use Proved
"#;

const LITERATE: &str = r#"# Open obligation roles

```ken
const ac0_need : String requires Equal Int 0 0 = "ac0-run"
```

```ken example
const ac0_use : String = ac0_need
```

```ken reject
const ac0_bad : Bool = missing_ac0_name
```
"#;

/// Promise class: durable invariant.
/// MEASURED: file V1 carries one open declaration result; literate V1 includes
/// a declaration and a checked example. ID-only wrappers retain their original
/// declaration populations, excluding example-only results.
/// CLAIMED: callers can report every open V1 result without widening the
/// ID-only APIs. THE GAP: the compiler driver has separate checks for target
/// selection and package metadata.
#[test]
fn file_and_literate_v1_results_preserve_open_obligations_and_wrapper_ids() {
    let mut env = ElabEnv::new().expect("prelude");
    let results = env.elaborate_file_v1(OPEN_FILE).expect("one open call");
    let counts = results
        .iter()
        .map(|result| result.obligations.len())
        .collect::<Vec<_>>();
    assert_eq!(counts, vec![0, 1, 0]);
    let reports = render_open_obligations(&env, &results);
    assert_eq!(reports.len(), 1);
    assert!(reports[0].starts_with("unknown ac0_use.requires."));

    let mut legacy = ElabEnv::new().expect("prelude");
    let ids = legacy.elaborate_file(OPEN_FILE).expect("ID wrapper");
    assert_eq!(
        ids,
        results
            .iter()
            .map(|result| result.def_id)
            .collect::<Vec<_>>()
    );

    for source in [NONE_FILE, DISCHARGED_FILE] {
        let mut control = ElabEnv::new().expect("prelude");
        let control_results = control
            .elaborate_file_v1(source)
            .expect("control elaborates");
        assert!(control_results
            .iter()
            .all(|result| result.obligations.is_empty()));
        assert!(render_open_obligations(&control, &control_results).is_empty());
    }

    let mut literate = ElabEnv::new().expect("prelude");
    let literate_results = literate
        .elaborate_ken_md_file_v1(LITERATE)
        .expect("ken example succeeds and ken reject fails");
    assert_eq!(literate_results.len(), 2, "reject fences are excluded");
    assert_eq!(
        literate_results
            .iter()
            .map(|result| result.obligations.len())
            .sum::<usize>(),
        1
    );
    let literate_reports = render_open_obligations(&literate, &literate_results);
    assert_eq!(literate_reports.len(), 1);

    let mut literate_legacy = ElabEnv::new().expect("prelude");
    let literate_ids = literate_legacy
        .elaborate_ken_md_file(LITERATE)
        .expect("ID wrapper shares the V1 path");
    let literate_declaration_id = literate_legacy.globals["ac0_need"];
    assert_eq!(literate_ids, vec![literate_declaration_id]);
}

/// Promise class: durable invariant.
/// MEASURED: both roots V1 calls include the dependency's open call-site
/// result; ID-only roots calls return direct entry-unit declarations. The
/// loaded literate entry's example result is returned by the separate fence V1
/// operation.
/// CLAIMED: roots V1 reports dependency obligations on fresh and cached routes
/// without widening the ID-only roots population. THE GAP: the fixture has one
/// shared dependency edge, not a wide DAG.
#[test]
fn module_roots_and_loaded_literate_fences_return_their_elaboration_results() {
    let root = tempdir().expect("module root");
    fs::write(
        root.path().join("Dependency.ken"),
        "pub const ac0_need : String requires Equal Int 0 0 = \"ac0-run\"\n\
         pub const ac0_use : String = ac0_need\n",
    )
    .expect("write dependency");
    fs::write(
        root.path().join("Entry.ken"),
        "import Dependency\nconst entry_value : String = Dependency.ac0_use\n",
    )
    .expect("write entry");
    fs::write(
        root.path().join("Other.ken"),
        "import Dependency\nconst other_value : String = Dependency.ac0_use\n",
    )
    .expect("write second root sharing the cached dependency");

    let mut env = ElabEnv::new().expect("prelude");
    let results = env
        .elaborate_module_from_roots_v1(&[root.path().to_path_buf()], "Entry")
        .expect("root and dependency elaborate");
    assert_eq!(results.len(), 3, "both dependency results are included");
    assert_eq!(
        results
            .iter()
            .map(|result| result.obligations.len())
            .sum::<usize>(),
        1
    );
    assert_eq!(render_open_obligations(&env, &results).len(), 1);
    let cached_results = env
        .elaborate_module_from_roots_v1(&[root.path().to_path_buf()], "Other")
        .expect("second root retains the cached dependency's V1 results");
    assert_eq!(cached_results.len(), 3);
    assert_eq!(render_open_obligations(&env, &cached_results).len(), 1);
    let cached_ids = env
        .elaborate_module_from_roots(&[root.path().to_path_buf()], "Other")
        .expect("cached dependency ID wrapper keeps the entry-unit IDs");
    let other_declaration_id = env.globals["Other.other_value"];
    assert_eq!(cached_ids, vec![other_declaration_id]);

    let mut legacy = ElabEnv::new().expect("prelude");
    let ids = legacy
        .elaborate_module_from_roots(&[root.path().to_path_buf()], "Entry")
        .expect("ID-only roots wrapper");
    let entry_declaration_id = legacy.globals["Entry.entry_value"];
    assert_eq!(ids, vec![entry_declaration_id]);

    let literate_source = root.path().join("LiterateEntry.ken.md");
    fs::write(&literate_source, LITERATE).expect("write literate entry");
    let mut literate_env = ElabEnv::new().expect("prelude");
    let root_results = literate_env
        .elaborate_module_from_roots_v1(&[root.path().to_path_buf()], "LiterateEntry")
        .expect("literate module root loads without running fence roles");
    assert_eq!(root_results.len(), 1);
    let fence_results = literate_env
        .execute_loaded_entry_checked_fences_v1("LiterateEntry")
        .expect("loaded entry's example fence runs");
    assert_eq!(fence_results.len(), 1);
    assert_eq!(fence_results[0].obligations.len(), 1);
    assert_eq!(
        render_open_obligations(&literate_env, &fence_results).len(),
        1
    );
}

/// `ten` is open. The proof of `via` is the one that `ten` carries, so the kernel
/// has it, and it rests on the open claim. `three` is proved.
const RESTS_ON_AN_OPEN_CLAIM: &str = "\
def Small = { n : Int | Equal Bool (leq_int n (9 : Int)) True }
const ten : Small = (10 : Int)
const three : Small = (3 : Int)
const via : Int ensures Equal Bool (leq_int result (9 : Int)) True = ten
const main : Int = via
";

/// The proof of `via` is the one that it hands to `given`, and that one rests on an
/// assumption that somebody wrote down. `within` takes it from a `let`.
const RESTS_ON_A_WRITTEN_AXIOM: &str = "\
fn low (n : Int) : Bool = leq_int n (9 : Int)
def Small = { n : Int | Equal Bool (low n) True }
theorem told : (x : Int) → Equal Bool (low x) True = Axiom
fn given (x : Int) (h : Equal Bool (low x) True) : Small = x
const via : Int ensures Equal Bool (low result) True = given 12 (told 12)
fn within (x : Int) : Small = let h : Equal Bool (low x) True = told x in x
const main : Int = via
";

/// What the package `claims` says of the one claim that `id` begins.
fn status_in_package(package: &CheckedCorePackage, id: &str) -> ObligationStatus {
    let metadata = &package.artifact.semantic.obligation_metadata;
    let of_id = |symbol: &StableSymbol| symbol.components[0].starts_with(id);
    let found: Vec<_> = metadata
        .iter()
        .filter(|(symbol, _)| of_id(symbol))
        .collect();
    assert_eq!(found.len(), 1, "{id}: {metadata:?}");
    found[0].1.status.clone()
}

fn package(source: &str) -> CheckedCorePackage {
    let name = "claims";
    let target = TargetSelector::StableSymbol {
        package_identity: StableSymbol::new(
            ken_elaborator::checked_core::SymbolNamespace::Module,
            vec![name.to_string()],
        ),
        symbol: StableSymbol::declaration(name, &[], "main"),
        kind: CompilerTargetKind::Executable,
    };
    compile_ken_source(name, CompilerSource::new("main.ken", source), target)
        .expect("the package")
        .package
}

/// SOURCE: `21 §5.4` and the ruling `evt_5hpgt44c0jr19`, points 1 and 4.
/// Promise class: durable invariant. MEASURED: the reported lines and the status in
/// the package for a claim without a proof, with one, and with a proof that rests
/// on an open claim. CLAIMED: the last one is not proved, though its own hole is
/// filled. THE GAP: one step from the proof to the open claim;
/// `verify_transitive_honesty` has two.
#[test]
fn a_proof_that_rests_on_an_open_claim_proves_nothing() {
    let mut env = ElabEnv::new().expect("prelude");
    let results = env
        .elaborate_file_v1(RESTS_ON_AN_OPEN_CLAIM)
        .expect("open claims are accepted");
    let via = results.iter().find(|result| result.name == "via");
    let hole = via.expect("a result").obligations[0].hole_id;
    assert!(!env.is_open_hole(hole), "the kernel has a proof of its own");
    let reports = render_open_obligations(&env, &results);
    assert_eq!(reports.len(), 2, "{reports:?}");
    assert!(reports[0].starts_with("unknown ten.refinement."));
    assert!(reports[1].starts_with("unknown via.ensures."));

    let package = package(RESTS_ON_AN_OPEN_CLAIM);
    for (id, status) in [
        ("ten.refinement.", ObligationStatus::Unknown),
        ("three.refinement.", ObligationStatus::Proved),
        ("via.ensures.", ObligationStatus::Unknown),
    ] {
        assert_eq!(status_in_package(&package, id), status, "{id}");
    }
}

/// SOURCE: `21 §5.4`: only an open obligation hole demotes a claim. An assumption
/// that is written as `Axiom` does not; it stands in the list of what is trusted.
/// Promise class: durable invariant. MEASURED: no line and the status `Proved` for a
/// claim whose proof uses such an assumption, which the kernel still lists. CLAIMED:
/// a report of open claims is no report of assumptions. THE GAP: one form of a
/// written assumption.
#[test]
fn a_proof_that_rests_on_a_written_axiom_is_a_proof() {
    let mut env = ElabEnv::new().expect("prelude");
    let results = env
        .elaborate_file_v1(RESTS_ON_A_WRITTEN_AXIOM)
        .expect("an axiom is accepted");
    let of = |name: &str| results.iter().find(|result| result.name == name);
    let via = &of("via").expect("a result").obligations[0];
    let axioms = &of("told").expect("a result").postulate_ids;
    let hole = ken_kernel::Term::const_(via.hole_id, vec![]);
    let assumed = ken_kernel::postulates_reachable(&env.env, &hole);
    assert!(assumed.iter().eq(axioms), "the proof rests on the axiom");
    assert_eq!(render_open_obligations(&env, &results), [""; 0]);
    let package = package(RESTS_ON_A_WRITTEN_AXIOM);
    for id in ["given.refinement.", "via.ensures.", "within.refinement."] {
        let status = status_in_package(&package, id);
        assert_eq!(status, ObligationStatus::Proved, "{id}");
    }
    assert!(!package.artifact.semantic.trusted_base_delta.is_empty());
}

/// SOURCE: `22 §1` and `§3`, `46 §6` and the ruling `evt_7xrb9cq0j891r`.
/// Promise class: durable invariant. MEASURED: the lines, and the entries of the
/// package, for a function that hands an open proof on: by a `let`, and as an
/// argument of a helper. CLAIMED: a claim that follows from what is in scope is
/// proved, also when an open claim is what brought it into scope. That one keeps its
/// line, and the package lists it as trusted. THE GAP: a `match` hands a proof on
/// too.
#[test]
fn a_claim_that_follows_from_its_scope_is_proved_and_the_open_one_stays_visible() {
    const START: &str = "\
fn low (n : Int) : Bool = leq_int n (9 : Int)
def Small = { n : Int | Equal Bool (low n) True }
prove claim : (x : Int) → Equal Bool (low x) True
";
    let by_let = "fn small (x : Int) : Small = let h : Equal Bool (low x) True = claim x in x\n";
    let by_helper = "\
fn inner (x : Int) (h : Equal Bool (low x) True) : Small = x
fn small (x : Int) : Small = inner x (claim x)
";
    for (form, owner) in [(by_let, "small"), (by_helper, "inner")] {
        let source = format!("{START}{form}const main : Int = small 3\n");
        let mut env = ElabEnv::new().expect("prelude");
        let results = env
            .elaborate_file_v1(&source)
            .expect("an open claim is accepted");
        let recorded = results.iter().map(|result| result.obligations.len());
        assert_eq!(recorded.sum::<usize>(), 2, "{form}");
        let reports = render_open_obligations(&env, &results);
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(reports[0].starts_with("unknown claim.prove at "));

        let package = package(&source);
        let refinement = status_in_package(&package, &format!("{owner}.refinement."));
        assert_eq!(refinement, ObligationStatus::Proved, "{form}");
        let open = status_in_package(&package, "claim.prove");
        assert_eq!(open, ObligationStatus::Unknown, "{form}");
        let claim = StableSymbol::declaration("claims", &[], "claim");
        let trusted = &package.artifact.semantic.trusted_base_delta;
        assert!(trusted.contains_key(&claim), "{form}: {trusted:?}");
    }
}

/// SOURCE: the ruling `evt_5hpgt44c0jr19`, point 3.
/// Promise class: durable invariant. MEASURED: the lines of a program over a chain of
/// modules whose names are in the opposite order, in several environments. CLAIMED:
/// the lines come in the order of declaration, a dependency first, and each once.
/// THE GAP: the tables of the loader are only as large as four modules make them.
#[test]
fn a_run_names_each_claim_once_and_in_the_order_of_declaration() {
    let root = tempdir().expect("module root");
    let chain = ["Dan", "Cat", "Bob", "Ann"];
    let claim = "Char = (55296 : Int)\n";
    for (at, module) in chain.iter().enumerate() {
        let imports: String =
            (chain[..at].iter().map(|other| format!("import {other}\n"))).collect();
        let text = format!("{imports}pub const wrong : {claim}");
        fs::write(root.path().join(format!("{module}.ken")), text).expect("a module");
    }
    let program = format!("import Ann\nimport Cat\nconst own : {claim}");
    for _ in 0..4 {
        let mut env = ElabEnv::new().expect("prelude");
        let roots = [root.path().to_path_buf()];
        let results = env
            .elaborate_isolated_file_strict_v1(&roots, &program)
            .expect("open claims are accepted");
        assert_eq!(results.len(), 1, "the program's own results only");
        let reports = render_open_obligations_of_run(&env, &results);
        let claims = reports.iter().map(|line| line.split('.').next());
        let claims: Vec<_> = claims.map(|start| start.expect("a name")).collect();
        let expected = chain.iter().map(|module| format!("unknown {module}"));
        let expected: Vec<_> = expected.chain(["unknown own".into()]).collect();
        assert_eq!(claims, expected);
    }
}
