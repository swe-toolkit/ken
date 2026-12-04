//! Shared launch and report lookup for CLI resolution tests.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub(super) fn base(label: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(label);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

pub(super) fn invoke(route: &str, root: &Path, dir: &Path, report: Option<&Path>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ken"));
    cmd.arg(route);
    if let Some(path) = report {
        let mut option = OsString::from("--resolution-report=");
        option.push(path.as_os_str());
        cmd.arg(option);
    }
    cmd.arg(root);
    if route == "native-build" {
        cmd.arg(dir.join("artifact")).arg(dir.join("profile.json"));
    }
    cmd.output().expect("invoke real ken CLI")
}

pub(super) fn refs<'a>(doc: &'a serde_json::Value, declaration: &str) -> &'a [serde_json::Value] {
    doc["declarations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["declaration"] == declaration)
        .unwrap_or_else(|| panic!("missing {declaration}"))["references"]
        .as_array()
        .unwrap()
}

pub(super) fn has(refs: &[serde_json::Value], class: &str, field: &str, name: &str) -> bool {
    refs.iter().any(|r| r["class"] == class && r[field] == name)
}
