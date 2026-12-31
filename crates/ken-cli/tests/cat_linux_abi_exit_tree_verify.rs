//! APP-TREE-VERIFY: interpreter behavior on the frozen writer's manifest.
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use ken_elaborator::{capabilities::AUTH_READ_ONLY, program_admission::admit_checked_main, ElabEnv};
use ken_host::CanonicalRequestV1 as Request;
use ken_interp::eval::PosixHost;
use ken_runtime::EffectObservation;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const VERIFY: &str = include_str!("../../../examples/tree_verify/tree_verify.ken");

fn run_verifier(root: &Path) -> EffectObservation {
    std::thread::scope(|scope| {
        // This calls the CLI library directly, so supply the CLI worker stack.
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn_scoped(scope, || {
                ken_cli::run_program_effect_observation(
                    VERIFY,
                    ken_cli::SourceFormat::Ken,
                    &[Path::new(REPO).join("catalog/packages")],
                    &[b"dst".to_vec(), b"work".to_vec()],
                    &[],
                    root.as_os_str().as_encoded_bytes(),
                    &mut PosixHost::new_at(root),
                )
                .expect("checked verifier interpreter run")
            })
            .unwrap()
            .join()
            .unwrap()
    })
}

fn fresh_mirror(root: &Path) {
    // The frozen mirror's fresh fixture: buffered, mapped, and empty copies.
    fs::create_dir_all(root.join("src/sub/deeper")).unwrap();
    for (path, mode) in [("src/sub", 0o750), ("src/sub/deeper", 0o710)] {
        fs::set_permissions(root.join(path), fs::Permissions::from_mode(mode)).unwrap();
    }
    let mapped: Vec<_> = (0..4099).map(|i| (i % 251) as u8).collect();
    for (path, bytes, mode) in [
        ("src/private", &[0, 1, 255, 13][..], 0o600),
        ("src/sub/deeper/mapped", mapped.as_slice(), 0o755),
        ("src/sub/empty", &[][..], 0o640),
    ] {
        fs::write(root.join(path), bytes).unwrap();
        fs::set_permissions(root.join(path), fs::Permissions::from_mode(mode)).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(root)
        .arg("run")
        .arg(Path::new(REPO).join("examples/tree_mirror/tree_mirror.ken"))
        .args(["--", "src", "dst", "work"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

type Snapshot = BTreeMap<PathBuf, (u32, Option<Vec<u8>>)>;

fn snapshot(root: &Path) -> Snapshot {
    fn visit(root: &Path, path: &Path, entries: &mut Snapshot) {
        let meta = fs::symlink_metadata(path).unwrap();
        let contents = if meta.is_dir() {
            for child in fs::read_dir(path).unwrap() {
                visit(root, &child.unwrap().path(), entries);
            }
            None
        } else {
            assert!(meta.is_file(), "unexpected node {path:?}");
            Some(fs::read(path).unwrap())
        };
        entries.insert(
            path.strip_prefix(root).unwrap().to_owned(),
            (meta.permissions().mode(), contents),
        );
    }
    let mut entries = Snapshot::new();
    visit(root, root, &mut entries);
    entries
}

fn assert_read_count(observed: &EffectObservation, count: usize) {
    assert!(observed.terminal_error.is_none(), "{observed:?}");
    let mut reads = 0;
    for event in &observed.effect_trace {
        match &event.request {
            Request::FsReadFile { .. } => reads += 1,
            Request::ConsoleWrite { .. } => {}
            other => panic!("non-read/non-report effect: {other:?}"),
        }
    }
    assert_eq!(reads, count, "published-file reads plus the manifest read");
}

/// Count the real writer's copy records independently. Corrupt exactly one
/// byte, then leave that corruption in place for the malformed-final-line
/// control so a verifier that checks copies first would report the wrong error.
#[test]
fn actual_mirror_verifies_then_refuses_corruption_and_malformed_tail() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path();
    fresh_mirror(root);
    let manifest_path = root.join("work/MANIFEST");
    let manifest = fs::read_to_string(&manifest_path).unwrap();
    assert!(manifest.starts_with("tree_mirror\n") && manifest.ends_with('\n'));
    let copy_count = manifest
        .lines()
        .filter(|line| line.starts_with("copy "))
        .count();
    assert_eq!(copy_count, 3);

    let before = snapshot(root);
    let success = run_verifier(root);
    assert_eq!(success.exit_status, 0, "{success:?}");
    assert_eq!(
        success.stdout,
        format!("verified copies: {copy_count}\n").as_bytes()
    );
    assert!(success.stderr.is_empty());
    assert_read_count(&success, copy_count + 1);
    assert_eq!(snapshot(root), before);

    let payload_path = root.join("dst/private");
    let mut payload = fs::read(&payload_path).unwrap();
    assert_eq!(payload, [0, 1, 255, 13]);
    payload[1] ^= 1;
    fs::write(&payload_path, payload).unwrap();
    let before_failure = snapshot(root);
    let failure = run_verifier(root);
    assert_eq!(failure.exit_status, 1, "{failure:?}");
    assert!(failure.stdout.is_empty());
    assert_eq!(failure.stderr, b"checksum mismatch: private\n");
    assert_eq!(snapshot(root), before_failure);

    fs::write(&manifest_path, format!("{manifest}copy truncated checksu")).unwrap();
    let before_malformed = snapshot(root);
    let malformed = run_verifier(root);
    assert_eq!(malformed.exit_status, 2, "{malformed:?}");
    assert!(malformed.stdout.is_empty());
    assert_eq!(
        malformed.stderr,
        format!("malformed manifest line {}\n", manifest.lines().count() + 1).as_bytes()
    );
    assert_read_count(&malformed, 1);
    assert_eq!(snapshot(root), before_malformed);
}

#[test]
fn escaped_path_is_decoded_before_a_published_file_is_read() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path();
    fs::create_dir(root.join("dst")).unwrap();
    fs::create_dir(root.join("work")).unwrap();
    let path = std::ffi::OsStr::from_bytes(b"a\\\xff checksum=5");
    fs::write(root.join("dst").join(path), [7]).unwrap();
    let manifest = root.join("work/MANIFEST");
    fs::write(
        &manifest,
        b"tree_mirror\ncopy a\\x5c\\xff checksum=5 checksum=7\n",
    )
    .unwrap();
    let before = snapshot(root);
    let accepted = run_verifier(root);
    assert_eq!(accepted.exit_status, 0, "{accepted:?}");
    assert_eq!(accepted.stdout, b"verified copies: 1\n");
    assert_read_count(&accepted, 2);
    assert_eq!(snapshot(root), before);

    fs::write(
        &manifest,
        b"tree_mirror\ncopy a\\x5c\\xfz checksum=5 checksum=7\n",
    )
    .unwrap();
    let refused = run_verifier(root);
    assert_eq!(refused.exit_status, 2, "{refused:?}");
    assert_eq!(refused.stderr, b"malformed manifest line 2\n");
    assert_read_count(&refused, 1);
}

/// The same writer typechecks with a full cap and fails with the verifier's
/// partial cap. The successful control rules out an unrelated syntax/import
/// failure in the attempted write.
#[test]
fn verifier_capability_cannot_be_passed_to_write_file() {
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(|| {
            let mut env = ElabEnv::new().unwrap();
            env.elaborate_isolated_file_strict_v1(
                &[Path::new(REPO).join("catalog/packages")],
                VERIFY,
            )
            .expect("elaborate the actual verifier");
            assert_eq!(admit_checked_main(&env).unwrap().authority, AUTH_READ_ONLY);
        })
        .unwrap()
        .join()
        .unwrap();

    let fixture = tempfile::tempdir().unwrap();
    fs::create_dir(fixture.path().join("catalog")).unwrap();
    symlink(
        Path::new(REPO).join("catalog/packages"),
        fixture.path().join("catalog/packages"),
    )
    .unwrap();
    let source = fixture.path().join("authority.ken");
    for authority in ["FullAccess", "ReadOnly"] {
        fs::write(
            &source,
            format!(
                "import Capability.Filesystem.Authority (FS, write_file)\n\
                 proc attempt_write (cap : Cap {authority}) (path : Bytes) \
                   (policy : CreatePolicy) (contents : Bytes)\n\
                 : FS FullAccess (Result FileError Unit) visits [FS] =\n\
                 write_file FullAccess cap path policy contents\n"
            ),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .current_dir(REPO)
            .arg("check")
            .arg(&source)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), authority == "FullAccess", "{output:?}");
        if authority == "ReadOnly" {
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(
                error.contains("KernelRejected { error: TypeMismatch"),
                "{error}"
            );
        }
    }
}
