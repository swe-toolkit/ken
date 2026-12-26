use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Instant;

const PROFILE: &str =
    include_str!("../fixtures/rt_native_nested_inductive_recursion_trap/profile.json");

/// One execution: its arguments and environment, and what it must give.
pub(super) struct Run<'a> {
    pub args: &'a [&'a str],
    pub env: &'a [(&'a str, &'a str)],
    pub stdout: &'a str,
    pub exit: i32,
}

fn assert_run(output: Output, run: &Run<'_>, lane: &str) {
    assert_eq!(
        output.status.code(),
        Some(run.exit),
        "{lane} {:?}: {}",
        run.args,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        run.stdout,
        "{lane} {:?}: stdout",
        run.args
    );
}

pub(super) fn parity(program: &str, expected: i32, args: &[&str], env: &[(&str, &str)]) {
    parity_runs(
        program,
        &[Run {
            args,
            env,
            stdout: "",
            exit: expected,
        }],
    );
}

/// Builds `program` once and compares both lanes with every run.
pub(super) fn parity_runs(program: &str, runs: &[Run<'_>]) {
    let started = Instant::now();
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let source = dir.path().join("program.ken");
    let profile = dir.path().join("profile.json");
    let artifacts = dir.path().join("native");
    fs::write(&source, program).unwrap();
    fs::write(&profile, PROFILE).unwrap();
    fs::create_dir(&artifacts).unwrap();
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    for run in runs {
        let output = Command::new(ken)
            .arg("run")
            .arg(&source)
            .arg("--")
            .args(run.args)
            .env_clear()
            .envs(run.env.iter().copied())
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_run(output, run, "interpreter");
    }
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
    for run in runs {
        let output = Command::new(artifacts.join("ken-starter"))
            .args(run.args)
            .env_clear()
            .envs(run.env.iter().copied())
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_run(output, run, "linked native");
    }
    eprintln!(
        "borrowed lane parity wall={:.3}s",
        started.elapsed().as_secs_f64()
    );
}
