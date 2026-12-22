//! RT-INTERP-FUNCTION-TYPE-CAST AC-1 and AC-3: programs whose answers pass
//! through a cast between function types run to the kernel's value under
//! `ken run` and in the native build.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROGRAM: &str = include_str!("fixtures/rt_interp_function_type_cast.ken");
const PROFILE: &str = concat!(
    r#"{"runtime":{"invocation_epochs":18446744073709551615},"#,
    r#""call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"#,
    r#""invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"#,
    r#""persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#,
);
/// Each answer's name and value. The program proves the same values by `Refl`,
/// so it is refused if the kernel computes anything else.
const ANSWERS: [(&str, usize); 7] = [
    ("framed", 1),
    ("twin", 2),
    ("both sides", 1),
    ("proof argument", 2),
    ("in option", 2),
    ("in two options", 2),
    ("respelled", 1),
];

fn run(root: &Path, program: &str, args: &[&str]) -> Output {
    Command::new("timeout")
        .args(["--kill-after=5s", "120s", program])
        .args(args)
        .current_dir(root)
        .env_remove("RUST_MIN_STACK")
        .env_remove("KEN_CLI_DEBUG_WORKER_STACK_KIB")
        .output()
        .unwrap_or_else(|error| panic!("run {program} {args:?}: {error}"))
}

/// Promise: durable invariant. MEASURED: seven answers, each cast at a function
/// type or at a type holding one, print the value the program proves, under
/// `ken run` and in the native build. CLAIMED: the interpreter evaluates such a
/// cast as the kernel reduces it. THE GAP: in these programs the cast does not
/// change what is printed, so a cast that was dropped would also pass; the row
/// that sees that is in `ken-interp`.
#[test]
fn function_type_casts_print_the_kernels_values() {
    let scratch = tempfile::tempdir().expect("scratch directory");
    let root = scratch.path();
    // `ken` finds the catalog only by walking up from the source file.
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let link = root.join("catalog/packages");
    fs::create_dir_all(link.parent().unwrap()).expect("create the catalog directory");
    symlink(packages, link).expect("link the checkout's packages");
    fs::write(root.join("main.ken"), PROGRAM).expect("write the program");
    fs::write(root.join("profile.json"), PROFILE).expect("write the resource profile");
    fs::create_dir(root.join("native")).expect("create the native output directory");

    let mut expected = String::new();
    for (name, count) in ANSWERS {
        expected += &format!("{name}\n{}", "tick\n".repeat(count));
    }
    expected += "end\n";

    let interpreted = run(root, KEN, &["run", "main.ken"]);
    assert!(interpreted.status.success(), "ken run: {interpreted:?}");
    assert_eq!(String::from_utf8_lossy(&interpreted.stdout), expected);

    let built = run(
        root,
        KEN,
        &["native-build", "main.ken", "native", "profile.json"],
    );
    assert!(built.status.success(), "native-build: {built:?}");
    let native = run(root, "./native/ken-starter", &[]);
    assert!(native.status.success(), "native: {native:?}");
    assert_eq!(String::from_utf8_lossy(&native.stdout), expected);
}
