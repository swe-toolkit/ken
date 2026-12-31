//! The starter profile with a stack that the test states
//! (`agent/playbooks/tools/stated-stacks.md`). Without one a native program has 1 GiB,
//! and a row about the use of the stack would show nothing.

use std::path::{Path, PathBuf};

/// Writes the profile to `directory` and returns its path.
pub fn starter_profile(directory: &Path, stack_bytes: usize) -> PathBuf {
    let starter = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_result_join_phase/profile.json");
    let mut profile: serde_json::Value =
        serde_json::from_slice(&std::fs::read(starter).unwrap()).unwrap();
    profile["stack"] = serde_json::json!({ "bytes": stack_bytes });
    let path = directory.join("profile.json");
    std::fs::write(&path, profile.to_string()).unwrap();
    path
}
