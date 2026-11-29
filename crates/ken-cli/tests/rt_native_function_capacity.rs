//! RT-NATIVE-LOWERING-FUNCTION-CAPACITY AC-1. The same checked program
//! reaches the CLI worker with the default bound and with lowered test
//! bounds, so the refusal exercises production lowering without making a
//! multi-million-entity function.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LIMIT_ENV: &str = "KEN_TEST_NATIVE_FUNCTION_ENTITY_LIMIT";
const SIZE_LOG_ENV: &str = "KEN_TEST_NATIVE_FUNCTION_ENTITY_SIZE_LOG";
const CHECK_LOG_ENV: &str = "KEN_TEST_NATIVE_FUNCTION_ENTITY_CHECK_LOG";
const LOW_LIMIT: usize = 64;
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn build(
    root: &Path,
    row: &str,
    limit: Option<usize>,
    log: Option<&Path>,
    check_log: Option<&Path>,
) -> (Output, PathBuf) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_nonroot_hostio_effect_answer/e0_three.ken");
    let artifact_dir = root.join(row);
    std::fs::create_dir(&artifact_dir).unwrap();
    let profile = root.join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("native-build")
        .arg(fixture)
        .arg(&artifact_dir)
        .arg(profile)
        .env_remove(LIMIT_ENV)
        .env_remove(SIZE_LOG_ENV)
        .env_remove(CHECK_LOG_ENV);
    if let Some(limit) = limit {
        command.env(LIMIT_ENV, limit.to_string());
    }
    if let Some(log) = log {
        command.env(SIZE_LOG_ENV, log);
    }
    if let Some(check_log) = check_log {
        command.env(CHECK_LOG_ENV, check_log);
    }
    (
        command.output().expect("run ken native-build"),
        artifact_dir,
    )
}

fn assert_built(output: &Output, dir: &Path) -> PathBuf {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let artifact = PathBuf::from(std::str::from_utf8(&output.stdout).unwrap().trim());
    assert!(
        artifact.starts_with(dir) && artifact.is_file(),
        "{artifact:?}"
    );
    artifact
}

fn assert_capacity<'a>(output: &'a Output, dir: &Path, limit: usize) -> (&'a str, usize, usize) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        dir.read_dir().unwrap().next().is_none(),
        "artifact in {dir:?}"
    );
    let stderr = std::str::from_utf8(&output.stderr).unwrap();
    // The CLI renders diagnostic codes, not their ledger labels. N0002 is
    // native.capacity; require the function-entity refusal, not any N0002.
    let detail = stderr
        .lines()
        .find(|line| line.starts_with("error[N0002]: "))
        .and_then(|line| line.split_once("NativeFunctionEntities: function "))
        .map(|(_, detail)| detail)
        .unwrap_or_else(|| panic!("missing native function capacity refusal: {stderr}"));
    let (name, reached) = detail.split_once(" reached ").unwrap();
    let (namespace, index) = name.strip_prefix('u').unwrap().split_once(':').unwrap();
    assert!(
        namespace.parse::<u32>().is_ok() && index.parse::<u32>().is_ok(),
        "{name}"
    );
    let (count_and_kind, reported_limit) = reached
        .split_once("; the native function entity limit is ")
        .unwrap();
    assert_eq!(reported_limit.parse::<usize>().unwrap(), limit);
    let (count, kind) = count_and_kind.split_once(' ').unwrap();
    let count = count.parse::<usize>().unwrap();
    assert!(count >= limit, "{detail}");
    let slot = match kind {
        "instructions" => 0,
        "values" => 1,
        "blocks" => 2,
        _ => panic!("unexpected entity kind: {kind}"),
    };
    eprintln!("{detail}");
    (name, count, slot)
}

fn final_sizes(root: &Path) -> BTreeMap<String, [usize; 3]> {
    let log = root.join("entity-sizes.log");
    let (output, dir) = build(root, "record", None, Some(&log), None);
    assert_built(&output, &dir);
    let rows = std::fs::read_to_string(log).expect("CLI worker wrote final function sizes");
    let mut sizes = BTreeMap::new();
    for line in rows.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [name, insts, values, blocks] = fields.as_slice() else {
            panic!("expected a function name and three entity counts: {line}");
        };
        let counts = [insts, values, blocks].map(|word| word.parse::<usize>().unwrap());
        assert!(
            sizes.insert((*name).to_owned(), counts).is_none(),
            "duplicate {name}"
        );
    }
    assert!(!sizes.is_empty());
    sizes
}

fn assert_fixture_run(artifact: &Path, cwd: &Path) {
    let ran = Command::new(artifact)
        .arg("x")
        .current_dir(cwd)
        .output()
        .unwrap();
    assert_eq!(ran.status.code(), Some(3), "{ran:?}");
    assert_eq!(ran.stdout, b"w", "{ran:?}");
}

/// Durable invariant. MEASURED: the default-bound artifact writes `w` and
/// exits 3. CLAIMED: the guard preserves this under-bound program's result.
/// THE GAP: this observes one program, not all lowered bytes or programs.
#[test]
fn r_under_preserves_fixture_output_and_exit() {
    let root = tempfile::tempdir().unwrap();
    let (output, dir) = build(root.path(), "under", None, None, None);
    assert_fixture_run(&assert_built(&output, &dir), root.path());
}

/// Durable invariant. MEASURED: with limit 64 the worker returns N0002 for a
/// named function and emits no artifact. CLAIMED: this oversized build fails
/// closed by typed cause. THE GAP: this row alone cannot locate the refusal.
#[test]
fn r_over_refuses_without_artifact() {
    let root = tempfile::tempdir().unwrap();
    let (output, dir) = build(root.path(), "over", Some(LOW_LIMIT), None, None);
    assert_capacity(&output, &dir, LOW_LIMIT);
}

/// Durable invariant. MEASURED: the fixture builds and runs at S+1 but
/// refuses at S, its largest final count. CLAIMED: equality is not admitted.
/// THE GAP: this witnesses one fixture's largest kind, not all three kinds.
#[test]
fn r_boundary_refuses_at_measured_maximum() {
    let root = tempfile::tempdir().unwrap();
    let sizes = final_sizes(root.path());
    let max = *sizes.values().flatten().max().unwrap();
    eprintln!("largest final entity count: {max}");
    let (output, dir) = build(
        root.path(),
        "above_max",
        Some(max.checked_add(1).unwrap()),
        None,
        None,
    );
    assert_fixture_run(&assert_built(&output, &dir), root.path());
    let (output, dir) = build(root.path(), "at_max", Some(max), None, None);
    let (name, count, kind) = assert_capacity(&output, &dir, max);
    assert_eq!(count, max);
    assert_eq!(sizes[name][kind], max);
}

/// Durable invariant. MEASURED: at the low bound, the refusal count is below
/// the final count of the same function and entity kind. CLAIMED: this
/// refusal happens before the define backstop. THE GAP: a function that
/// crosses the bound wholly in its unit result code is covered only by the
/// backstop. This row does not attribute the refusal to a seam;
/// r_seam_attribution does.
#[test]
fn r_seam_refuses_before_final_size() {
    let root = tempfile::tempdir().unwrap();
    let sizes = final_sizes(root.path());
    let (output, dir) = build(root.path(), "seam", Some(LOW_LIMIT), None, None);
    let (name, count, kind) = assert_capacity(&output, &dir, LOW_LIMIT);
    let final_count = sizes[name][kind];
    eprintln!("{name} final count for refused kind: {final_count}");
    assert!(
        count < final_count,
        "{name}: refused at {count}, final count {final_count}"
    );
}

const SEAMS: [&str; 5] = [
    "expression-entry",
    "expression-exit",
    "source-machine-step",
    "carrier-transfer",
    "define",
];

fn checks(log: &Path) -> Vec<(String, String, [usize; 3])> {
    let rows = std::fs::read_to_string(log).expect("CLI worker wrote entity checks");
    rows.lines()
        .map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let [seam, name, insts, values, blocks] = fields.as_slice() else {
                panic!("expected a seam, a function name and three entity counts: {line}");
            };
            assert!(SEAMS.contains(seam), "unknown seam: {line}");
            let counts = [insts, values, blocks].map(|word| word.parse::<usize>().unwrap());
            ((*seam).to_owned(), (*name).to_owned(), counts)
        })
        .collect()
}

/// Durable invariant. MEASURED: in an unbounded build, take each seam's first
/// check that reaches a new largest entity count; a build bounded at that
/// count refuses at that same check. CLAIMED: each such seam's check runs and
/// its refusal propagates. THE GAP: a seam whose checks never reach a new
/// largest count on this fixture is not witnessed; expression exit and
/// carrier transfer are required to be.
#[test]
fn r_seam_attribution_refuses_at_each_seams_first_maximum() {
    let root = tempfile::tempdir().unwrap();
    let trace = root.path().join("entity-checks.log");
    let (output, dir) = build(root.path(), "trace", None, None, Some(&trace));
    assert_built(&output, &dir);
    let trace = checks(&trace);
    assert!(!trace.is_empty());
    let mut largest = 0;
    let mut first_maximum = BTreeMap::new();
    for (seam, _, counts) in &trace {
        let score = *counts.iter().max().unwrap();
        if score > largest {
            first_maximum.entry(seam.clone()).or_insert(score);
            largest = score;
        }
    }
    for required in ["expression-exit", "carrier-transfer"] {
        assert!(
            first_maximum.contains_key(required),
            "{required} never reached a new largest count: {first_maximum:?}"
        );
    }
    for (seam, limit) in first_maximum {
        let log = root.path().join(format!("{seam}.log"));
        let (output, dir) = build(root.path(), &seam, Some(limit), None, Some(&log));
        let (name, count, kind) = assert_capacity(&output, &dir, limit);
        assert_eq!(count, limit, "{seam}");
        let refused = checks(&log);
        let (last_seam, last_name, last_counts) = refused.last().unwrap();
        assert_eq!(
            (last_seam.as_str(), last_name.as_str()),
            (seam.as_str(), name),
            "{seam}"
        );
        assert_eq!(last_counts[kind], count, "{seam}");
        eprintln!("{seam}: {name} refused at {count}");
    }
}
