//! LANG-MOD-STRICT-RESOLUTION D0 buildability and migration census.
//!
//! D0 measures Legacy fallback and the catalog's independent Strict-era
//! floor/home migration census. Resolution enforcement lives in the loader.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ken_elaborator::modules::{
    catalog_module_from_path, is_prelude_floor_name, PRELUDE_COMPANION_BINDING_NAMES,
    PRELUDE_FLOOR_NAMES, PRELUDE_PACKAGE_HOMES,
};
use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::Term;

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct FixtureRoot(PathBuf);

impl FixtureRoot {
    fn new(label: &str) -> Self {
        let serial = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ken-strict-d0-{label}-{}-{serial}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create D0 fixture root");
        Self(path)
    }

    fn write(&self, relative: &str, source: &str) {
        fs::write(self.0.join(relative), source).expect("write D0 fixture");
    }
}

impl Drop for FixtureRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Durable D0 measurement: the floor predicate is exactly the installer's
/// closed set, and a floor former plus kernel syntax elaborate in a root-loaded
/// unit without any user-declared ambient convenience.
#[test]
fn closed_floor_and_kernel_vocabulary_are_buildable_from_roots() {
    assert_eq!(
        PRELUDE_FLOOR_NAMES.as_slice(),
        [
            "Auth",
            "Bool",
            "Bottom",
            "BufferSpan",
            "Decimal",
            "Deadline",
            "Char",
            "ChildExit",
            "ConsoleOp",
            "ConsoleStream",
            "Coproduct",
            "CreatePolicy",
            "DirEntry",
            "DirectoryHandle",
            "DirectoryProgress",
            "Equal",
            "ExitCode",
            "FileError",
            "FileKind",
            "FileMetadata",
            "FileOperation",
            "FileTime",
            "GroupAccount",
            "HostIO",
            "IOError",
            "ITree",
            "Instant",
            "List",
            "MappingProt",
            "MonotonicInstant",
            "Nat",
            "Option",
            "Pair",
            "ProcessIdentity",
            "ProcessInput",
            "Prod",
            "ProgramCaps",
            "Prop",
            "Proved",
            "ReadProgress",
            "Nonblocking",
            "ReadResult",
            "ResourceError",
            "ResourceKind",
            "ResourceOpenMode",
            "Result",
            "SocketAddress",
            "StateOp",
            "SystemNames",
            "SystemProcessors",
            "Top",
            "TransferCount",
            "Unit",
            "UserAccount",
            "Utf8Error",
            "WriteProgress",
            "eqChar",
            "console_resp",
            "itree_bind",
            "resp_coproduct",
            "resp_state",
            "run_state",
            "state_get",
            "state_put",
        ]
        .as_slice()
    );
    for name in PRELUDE_FLOOR_NAMES {
        assert!(is_prelude_floor_name(name));
    }
    for name in [
        "True", "Int", "Ordering", "And", "mk_pair", "pair_fst", "pair_snd",
    ] {
        assert!(!is_prelude_floor_name(name));
    }

    let root = FixtureRoot::new("floor");
    root.write(
        "Entry.ken",
        "fn bool_id (x : Bool) : Bool = x \
         data Identity (a : Type) : Type where { MkIdentity : a -> Identity a }",
    );
    let mut env = strict_floor_env(&BTreeSet::new());
    env.elaborate_module_from_roots(&[root.0.clone()], "Entry")
        .expect("closed floor member and kernel Type syntax resolve from roots");
}

fn source_leaves(root: &Path) -> Vec<PathBuf> {
    fn visit(dir: &Path, leaves: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("read census directory") {
            let path = entry.expect("read census entry").path();
            if path.is_dir() {
                visit(&path, leaves);
            } else if path.to_string_lossy().ends_with(".ken")
                || path.to_string_lossy().ends_with(".ken.md")
            {
                leaves.push(path);
            }
        }
    }
    let mut leaves = Vec::new();
    visit(root, &mut leaves);
    leaves.sort();
    leaves
}

fn strict_floor_env(extra_names: &BTreeSet<String>) -> ElabEnv {
    let mut env = ElabEnv::new().expect("base environment");
    let mut admitted = env.prelude_env.native_trusted_base.clone();
    for name in PRELUDE_FLOOR_NAMES {
        let id = env.globals[name];
        admitted.insert(id);
        if let Some(inductive) = env.env.inductive(id) {
            admitted.extend(inductive.constructors.iter().map(|ctor| ctor.id));
        }
    }
    admitted.extend(PRELUDE_COMPANION_BINDING_NAMES.map(|name| env.globals[name]));
    // Checked home identities are in scope in their owning unit (33 §3.3).
    // The strict frontier separately refuses the same bare names outside home.
    for (home, name) in PRELUDE_PACKAGE_HOMES {
        let id = *env
            .globals
            .get(name)
            .unwrap_or_else(|| panic!("{home} home row `{name}` has no checked global"));
        admitted.insert(id);
    }
    env.globals
        .retain(|name, id| admitted.contains(id) || extra_names.contains(name));
    env
}

fn ambient_dependencies(root: &Path, entry: &str) -> Result<Vec<String>, String> {
    let full_initial = ElabEnv::new().map_err(|error| error.to_string())?;
    let available = full_initial
        .globals
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut admitted = BTreeSet::new();

    for _ in 0..available.len() {
        let mut env = strict_floor_env(&admitted);
        match env.elaborate_module_from_roots(&[root.to_path_buf()], entry) {
            Ok(_) => return Ok(admitted.into_iter().collect()),
            Err(ElabError::UnresolvedCon { name, .. }) if available.contains(&name) => {
                if !admitted.insert(name.clone()) {
                    return Err(format!("repeated unresolved convenience `{name}`"));
                }
            }
            Err(error) => return Err(format!("{error}")),
        }
    }
    Err("ambient dependency census exceeded the initial global inventory".to_string())
}

/// Promise class: durable provider-edge invariant.
/// MEASURED: strict-floor roots loading of both direct consumers reaches no
/// ambient `And` family or `is_sorted` convenience. CLAIMED: their checked
/// imports supply these names. THE GAP: the two measured modules are the
/// import-withdrawal controls, not the entire 19-module catalog population;
/// the full-corpus census below checks that population independently.
#[test]
fn conjunction_and_sorted_imports_avoid_ambient_fallback() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages");
    let compare = ambient_dependencies(&root, "Core.Logic.Compare")
        .expect("Compare must load against the strict floor");
    assert!(
        compare.is_empty(),
        "Compare must be strict-floor clean: {compare:?}"
    );
    let sort = ambient_dependencies(&root, "Algorithm.Sorting.InsertionSort")
        .expect("InsertionSort must load against the strict floor");
    assert!(
        !sort.iter().any(|name| name == "is_sorted"),
        "InsertionSort must import Derived.is_sorted: {sort:?}"
    );
}

fn expected_vector_strict_floor_names() -> Vec<String> {
    vec![]
}

/// Promise class: transition sentinel for Vector's amended provider imports.
/// Retire or rebaseline when a separately authorized Vector provider changes.
/// MEASURED: strict roots loading of the real Vector module consumes no
/// ambient conveniences after its checked provider closure and current
/// closed floor load. CLAIMED: Vector enters the census's clean partition.
/// THE GAP: this is one row, not a substitute for the full-corpus census in CI.
#[test]
fn vector_strict_floor_provider_transition_sentinel() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages");
    let names = ambient_dependencies(&root, "Data.Vector.Vector")
        .expect("Vector must resolve against the strict floor");
    assert_eq!(names, expected_vector_strict_floor_names());
}

/// Durable provider-edge check. MEASURED: both homes and all five direct
/// catalog consumers elaborate with only the floor and declared imports.
/// CLAIMED: each Console/Char identity loses its old ambient dependency.
/// THE GAP: this does not prove every inherited transitive client; the
/// transition census below checks the full exact set independently.
#[test]
fn console_char_homes_and_all_direct_catalog_consumers_need_no_ambient_names() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages");
    for entry in [
        "Application.CommandLine.ArgParse",
        "Capability.Console.Text",
        "Capability.Parsing.Numeric",
        "Capability.Parsing.Parsing",
        "Core.Classes.LawfulClasses",
        "Data.Binary.BytesPrimitiveContracts",
        "Data.Collections.Derived",
    ] {
        let names = ambient_dependencies(&root, entry)
            .unwrap_or_else(|e| panic!("{entry}: root-loaded import closure must work: {e}"));
        assert!(names.is_empty(), "{entry}: still relies on {names:?}");
    }
}

const CENSUS_PARTS: usize = 4;
const SYSTEM_ERROR_MODULE: &str = "Capability.System.Error";

fn discover_catalog_addresses(root: &Path) -> BTreeMap<String, PathBuf> {
    let mut units = BTreeMap::new();
    for path in source_leaves(root) {
        let address = catalog_module_from_path(&path).expect("catalog leaf has a module address");
        assert!(
            units.insert(address.entry.clone(), address.root).is_none(),
            "duplicate catalog module address: {}",
            address.entry
        );
    }
    units
}

fn census_part(units: &BTreeMap<String, PathBuf>, index: usize) -> BTreeSet<String> {
    units
        .keys()
        .skip(index)
        .step_by(CENSUS_PARTS)
        .cloned()
        .collect()
}

fn expected_ambient_dependencies() -> Vec<(String, Vec<String>)> {
    // Preserve the last-cut exact baseline as an independent behavioral
    // census oracle. This catalog flip closes the five remaining Strict
    // refusals by checked package homes; its exact post-flip ambient set is
    // empty. The pre-flip ledger below still pins the migration's members.
    let prior: Vec<(String, Vec<String>)> = vec![
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.FormalLanguages.Dfa".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.FormalLanguages.Minimisation".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.FormalLanguages.Nfa".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.FormalLanguages.Reachability".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.FormalLanguages.Regex".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // NatBox reuses the checked Boolean and natural-order providers;
            // conjunction is now imported from its checked package.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Geometry.NatBox".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // Graph reachability reuses the formal-languages search and
            // Finite provider; order reuses Derived.sort. Strict mode retains
            // the inherited compiler conveniences of those provider closures.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Graphs.Dependency".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Numeric.Gcd".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // RationalInterval reuses checked rational and conjunction
            // providers; only the inherited Char bridge is still ambient.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Numeric.RationalInterval".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // Argmin imports NonEmpty, Derived membership, Nat Arithmetic, Nat Order and Or.
            // The provider closure retains four compiler conveniences under
            // the strict-floor probe; neither Nat bridge adds an assumption.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Optimization.Argmin".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // BoundedSearch imports Nat Order, Transport and Conjunction;
            // only the inherited Char bridge remains ambient.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Optimization.BoundedSearch".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // OrderedSearch's Dec-family and Conjunction imports reach the
            // strict-floor census; only the inherited Char bridge is ambient.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Searching.OrderedSearch".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Sorting.InsertionSort".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Empirical statistics reuse Exact, NonEmpty, Derived and
            // transport; their provider closures retain four unrelated
            // prelude conveniences measured by the strict-floor probe.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Statistics.Empirical".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Exact natural-weight distributions inherit the arithmetic,
            // lawful Boolean, transport and composition provider closures.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.Statistics.Exact".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Algorithm.SymbolicAlgebra.NatPolynomial".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // ArgParse now declares its exact Schema, diagnostics, formatting,
            // parsing, and collection dependencies. Its ordinary package
            // boundary loads while strict mode retains only provider compiler
            // conveniences.
            "Application.CommandLine.ArgParse".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Configuration.Decoder now declares its exact Schema,
            // diagnostics, formatting, process-environment, lawful byte,
            // NonEmpty, and Validation dependencies. Its ordinary package
            // boundary loads while strict mode retains provider compiler
            // conveniences; the entrypoint carriers are now floor members.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Application.Configuration.Decoder".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Schema now declares its exact Formatting.Doc, Derived,
            // NonEmpty, and Validation dependencies. Its ordinary package
            // boundary loads while strict mode retains only provider compiler
            // conveniences.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Application.Input.Schema".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            "Capability.Console.Text".to_string(),
            ["IO", "Stderr", "Stdout", "write"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Capability.Diagnostics.Core".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // Diagnostics.Render now declares its exact Diagnostics.Core and
            // Formatting.Doc dependencies. Its ordinary package boundary
            // loads while strict mode retains only provider compiler
            // conveniences.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Capability.Diagnostics.Render".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            "Capability.Filesystem.Authority".to_string(),
            ["FS", "read_bytes", "write_file"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Filesystem.Path.Posix now declares its exact Compare,
            // LawfulClasses, and Derived dependencies. Its ordinary package
            // boundary loads while strict mode retains only compiler
            // conveniences.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Capability.Filesystem.Path.Posix".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Formatting.Doc now declares its exact Transport and Derived
            // value dependencies. Its ordinary package boundary loads while
            // strict mode retains only compiler conveniences.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Capability.Formatting.Doc".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Parsing.Cursor now declares its exact lower-tier value closure,
            // including the sole intra-slice Diagnostics.Core edge. Its
            // ordinary package boundary loads while strict mode retains only
            // compiler conveniences.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Capability.Parsing.Cursor".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Parsing.Decoder now declares its exact six-name Cursor value
            // dependency. Its ordinary package boundary loads while strict
            // mode retains the compiler conveniences of that provider closure.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Capability.Parsing.Decoder".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Lexer imports Dfa and Cursor in one direction; strict mode
            // measures the inherited compiler conveniences of both providers.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Capability.Parsing.Lexer".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Parsing.Numeric now declares its exact Diagnostics.Core and
            // Transport dependencies. Its ordinary package boundary loads
            // while strict mode retains compiler conveniences.
            "Capability.Parsing.Numeric".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // Parsing.Parsing declares its exact package dependencies; its
            // byte bridges use provider-less prelude builtin charToInt.
            // Strict mode retains that name and the compiler conveniences.
            "Capability.Parsing.Parsing".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Process.Arguments now declares its exact LawfulClasses, Derived,
            // and Cursor dependencies. Its ordinary package boundary loads
            // while strict mode retains provider compiler conveniences.
            // ProcessInput and MkProcessInput are now floor.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Capability.Process.Arguments".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            "Capability.System.Buffer".to_string(),
            [
                "BufferWindow",
                "MkBufferWindow",
                "buffer_span_budget",
                "buffer_span_length",
                "transfer_count_int",
                "transfer_count_nat",
                "transfer_count_positive",
                "transfer_count_positive_prop",
                "transfer_count_remaining",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        ),
        (
            // FileOperation's former package names now enter the scoped floor;
            // this historical census row must clear without an Error import.
            "Capability.System.Error".to_string(),
            [
                "FileOperation",
                "OpAppendFile",
                "OpChangeMode",
                "OpCreateDirectory",
                "OpMetadata",
                "OpReadDirectory",
                "OpReadFile",
                "OpRemoveDirectory",
                "OpRemoveFile",
                "OpRename",
                "OpWriteFile",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        ),
        (
            // The standalone theorem no longer shadows its native-prelude
            // subject, so the ordinary package boundary loads. The remaining
            // vector is the exact compiler-native proof vocabulary it uses.
            // prelude-intrinsic: projections/witness over constructor-private TransferCount/BufferSpan; no catalog provider is possible without exposing the constructor (Architect, CAT-SYSTEM-IO-LAWS)
            "Capability.System.IO".to_string(),
            [
                "buffer_span_budget",
                "transfer_count_nat",
                "transfer_count_nat_succ",
                "transfer_count_predecessor",
                "transfer_count_remaining",
                "write_all_exact_prefix_prop",
                "write_all_exact_prefix_prop::exact_prefix",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        ),
        (
            "Capability.System.Resource".to_string(),
            [
                "ResourceBodyErr",
                "ResourceBodyOk",
                "ResourceBodyResult",
                "ResourceBracketBodyAndReleaseError",
                "ResourceBracketBodyError",
                "ResourceBracketOk",
                "ResourceBracketReleaseError",
                "ResourceBracketResult",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        ),
        (
            // EffectfulClasses now declares its complete LF, Derived, and
            // Transport closure. Its ordinary package boundary loads; strict
            // mode records only the remaining compiler-convenience floor.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Core.Classes.EffectfulClasses".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: introduced by this
            // package's own checked Char laws and instances.
            "Core.Classes.LawfulClasses".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // Migrated to declared imports by CAT-LAWFULFUNCTORS-STANDALONE-IMPORT
            // (list_append attached-proof migration): its strict-floor baseline
            // now loads, so it leaves the baseline-red residual set and enters
            // the ambient-passthrough census with its remaining floor deps.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Core.Classes.LawfulFunctors".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Membership explicitly imports IsTrue and contributes no ambient
            // name beyond its LawfulClasses provider's existing residual.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Core.Classes.Membership".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Core.Logic.EmptyDec".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // The operator facade declares the standard bindings and inherits
            // its one ambient Char bridge from checked provider closures.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Core.Operators.Standard".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // The historical package now imports the canonical class owner and
            // declares no local instance. Its remaining convenience set is
            // inherited from that provider's checked proof vocabulary.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Binary.BytesKeys".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // AC-5: Derived closure set plus charToInt, this package's own provider-less builtin use.
            "Data.Binary.BytesPrimitiveContracts".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Collections.Deque".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Derived now owns both structural list operations directly.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Collections.Derived".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Collections.Map".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // NonEmpty now declares its exact LawfulFunctors, Transport, and
            // Derived dependencies. Its ordinary package boundary loads while
            // the strict-floor census retains the compiler convenience names.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Collections.NonEmpty".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // PriorityQueue declares LawfulClasses plus the Derived length and
            // canonical Nat min/sub dependencies used by its private law suite.
            // Its ordinary package boundary loads while this transition
            // sentinel records the providers' compiler-convenience aliases.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Collections.PriorityQueue".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Finite.Finite".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Numeric.Nat.Order".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // Rational imports checked Nat, Order and Transport providers;
            // only the inherited Char bridge remains ambient.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Numeric.Rational".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // Json now declares its exact Derived and Cursor dependencies. Its
            // ordinary package boundary loads while strict mode retains only
            // the compiler conveniences inherited through that provider closure.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Serialization.Json".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // JsonCodec imports the canonical Json carrier, Derived's list
            // laws, and Transport. Strict mode retains the same compiler
            // conveniences inherited through that provider closure.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Serialization.JsonCodec".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Validation now declares its EffectfulClasses, LawfulFunctors,
            // Transport, and NonEmpty dependencies. Its transparent package
            // boundary loads while the census retains compiler conveniences.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Sums.Validation".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // Equality and order moved to their canonical class owner. The
            // historical package imports that owner and adds no local instance;
            // this is the provider's remaining checked proof vocabulary.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Text.StringKeys".to_string(),
            ["charToInt"].into_iter().map(str::to_string).collect(),
        ),
        (
            // EventTrace imports generic Derived list proofs and sortedness;
            // four unrelated compiler conveniences remain ambient in Strict.
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Data.Time.EventTrace".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        (
            // SUBSET-SIGMA K-a Char projection: inherited from
            // Core.Classes.LawfulClasses in this import closure.
            "Tooling.Testing.Property".to_string(),
            ["charToInt", "eqChar", "leqChar"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
    ];
    let removed = [
        "IO",
        "Stderr",
        "Stdout",
        "write",
        "charToInt",
        "eqChar",
        "leqChar",
        "FS",
        "read_bytes",
        "write_file",
        "BufferWindow",
        "MkBufferWindow",
        "buffer_span_budget",
        "buffer_span_length",
        "transfer_count_int",
        "transfer_count_nat",
        "transfer_count_positive",
        "transfer_count_positive_prop",
        "transfer_count_remaining",
        "transfer_count_nat_succ",
        "transfer_count_predecessor",
        "FileOperation",
        "OpReadFile",
        "OpWriteFile",
        "OpAppendFile",
        "OpMetadata",
        "OpReadDirectory",
        "OpCreateDirectory",
        "OpRemoveFile",
        "OpRemoveDirectory",
        "OpRename",
        "OpChangeMode",
        "write_all_exact_prefix_prop",
        "write_all_exact_prefix_prop::exact_prefix",
        "ResourceBodyResult",
        "ResourceBodyOk",
        "ResourceBodyErr",
        "ResourceBracketResult",
        "ResourceBracketOk",
        "ResourceBracketBodyError",
        "ResourceBracketReleaseError",
        "ResourceBracketBodyAndReleaseError",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    prior
        .into_iter()
        .filter_map(|(entry, names)| {
            let remaining = names
                .into_iter()
                .filter(|name| !removed.contains(name.as_str()))
                .collect::<Vec<_>>();
            (!remaining.is_empty()).then_some((entry, remaining))
        })
        .collect()
}

/// Promise class: durable invariant.
/// MEASURED: every unit in this part loads against the floor plus home
/// identities without requiring an ambient convenience. CLAIMED: no unit
/// in the part depends on a bare ambient prelude name. THE GAP: home identities
/// are admitted globally here; the strict frontier owns their non-home refusal.
fn check_catalog_ambient_passthrough_census_part(index: usize) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let units = discover_catalog_addresses(&repo.join("catalog/packages"));
    let part = census_part(&units, index);
    let mut census = Vec::new();
    let mut clean = Vec::new();
    let mut residuals = Vec::new();

    for entry in &part {
        let root = &units[entry];
        let mut baseline = ElabEnv::new().expect("base environment");
        if let Err(error) = baseline.elaborate_module_from_roots(std::slice::from_ref(root), entry)
        {
            residuals.push((entry.clone(), format!("baseline: {error}")));
            continue;
        }
        match ambient_dependencies(root, entry) {
            Ok(names) if !names.is_empty() => census.push((entry.clone(), names)),
            Ok(_) => clean.push(entry.clone()),
            Err(error) => residuals.push((entry.clone(), error)),
        }
    }

    let expected: Vec<_> = expected_ambient_dependencies()
        .into_iter()
        .filter(|(entry, _)| part.contains(entry))
        .collect();
    assert_eq!(
        census, expected,
        "checked-home catalog flip: exact ambient pairs must all disappear"
    );
    assert!(
        residuals.is_empty(),
        "unexpected census residuals: {residuals:?}"
    );
    if part.contains(SYSTEM_ERROR_MODULE) {
        assert!(
            clean.iter().any(|entry| entry == SYSTEM_ERROR_MODULE),
            "scoped FileOperation floor must clear Error's former census row"
        );
    }

    let ambient = census
        .iter()
        .map(|(entry, _)| entry.clone())
        .collect::<BTreeSet<_>>();
    let clean = clean.into_iter().collect::<BTreeSet<_>>();
    let residual_names = residuals
        .iter()
        .map(|(entry, _)| entry.clone())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        clean, part,
        "every discovered catalog unit in the part must be floor/home clean"
    );
    assert!(
        residual_names.is_empty(),
        "no discovered catalog unit may retain a census residual"
    );
    assert!(ambient.is_disjoint(&clean));
    assert!(ambient.is_disjoint(&residual_names));
    assert!(clean.is_disjoint(&residual_names));
    let partition = ambient
        .union(&clean)
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&residual_names)
        .cloned()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        partition, part,
        "ambient, clean, and residual sets exhaust the part's catalog addresses"
    );

    println!("D0 residuals = {residuals:#?}");
}

#[test]
fn catalog_ambient_passthrough_migration_census_part_1_of_4() {
    check_catalog_ambient_passthrough_census_part(0);
}

#[test]
fn catalog_ambient_passthrough_migration_census_part_2_of_4() {
    check_catalog_ambient_passthrough_census_part(1);
}

#[test]
fn catalog_ambient_passthrough_migration_census_part_3_of_4() {
    check_catalog_ambient_passthrough_census_part(2);
}

#[test]
fn catalog_ambient_passthrough_migration_census_part_4_of_4() {
    check_catalog_ambient_passthrough_census_part(3);
}

/// Promise class: durable invariant.
/// MEASURED: the four parts cover every discovered catalog address exactly
/// once, including the named System.Error control; library paths have no
/// catalog module address. CLAIMED: partitioning preserves the catalog and
/// library discovery boundaries. THE GAP: this test does not elaborate units.
#[test]
fn catalog_ambient_passthrough_census_parts_cover_discovery_exactly_once() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let units = discover_catalog_addresses(&repo.join("catalog/packages"));
    let mut seen = BTreeSet::new();
    let mut system_error_parts = 0;
    for index in 0..CENSUS_PARTS {
        let part = census_part(&units, index);
        assert!(seen.is_disjoint(&part), "census parts overlap at {index}");
        system_error_parts += usize::from(part.contains(SYSTEM_ERROR_MODULE));
        seen.extend(part);
    }
    assert_eq!(seen, units.keys().cloned().collect());
    assert_eq!(
        system_error_parts, 1,
        "System.Error must be in exactly one part"
    );
    for (entry, _) in expected_ambient_dependencies() {
        assert!(
            seen.contains(&entry),
            "expected catalog address not discovered: {entry}"
        );
    }

    let library = repo.join("library");
    for path in source_leaves(&library) {
        assert!(
            catalog_module_from_path(&path).is_none(),
            "library guide remains on the isolated legacy path: {}",
            path.display()
        );
    }
}
