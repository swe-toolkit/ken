use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Instant;

const PROFILE: &str =
    include_str!("../fixtures/rt_native_nested_inductive_recursion_trap/profile.json");

fn assert_exit(output: Output, expected: i32, lane: &str) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{lane}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "{lane}: unexpected stdout");
}

pub(super) fn parity(program: &str, expected: i32, args: &[&str], env: &[(&str, &str)]) {
    let started = Instant::now();
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let source = dir.path().join("program.ken");
    let profile = dir.path().join("profile.json");
    let artifacts = dir.path().join("native");
    fs::write(&source, program).unwrap();
    fs::write(&profile, PROFILE).unwrap();
    fs::create_dir(&artifacts).unwrap();
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let run = Command::new(ken)
        .arg("run")
        .arg(&source)
        .arg("--")
        .args(args)
        .env_clear()
        .envs(env.iter().copied())
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_exit(run, expected, "interpreter");
    let build = Command::new(ken)
        .arg("native-build")
        .arg(&source)
        .arg(&artifacts)
        .arg(&profile)
        .env_remove("RUST_MIN_STACK")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "native-build: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let native = Command::new(artifacts.join("ken-starter"))
        .args(args)
        .env_clear()
        .envs(env.iter().copied())
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_exit(native, expected, "linked native");
    eprintln!(
        "borrowed lane parity wall={:.3}s",
        started.elapsed().as_secs_f64()
    );
}
