//! A tool checked from source, and again with the modules that this saved.

use std::path::{Path, PathBuf};

use ken_elaborator::modules::{
    check_with_saved_modules, discover_source_path, Program, SourcePathKind, Sources, Way,
};
use ken_elaborator::{ElabEnv, ElabResult};

/// Checks the literate file `tool` the way `ken run` does, first without a saved
/// module and then with all that the first run saved. The second program has only
/// the imported declarations that it needs.
pub(super) fn checked_both_ways(tool: &Path) -> [(&'static str, (ElabEnv, Vec<ElabResult>)); 2] {
    let found = discover_source_path(tool).expect("the tool exists");
    let source = std::fs::read_to_string(&found.canonical).expect("read the tool");
    let SourcePathKind::Isolated(root) = found.kind else {
        panic!("the tool is not a catalog package");
    };
    let roots: Vec<PathBuf> = root.into_iter().collect();
    let check = |files| {
        let program = Program::Isolated {
            text: &source,
            literate: true,
        };
        let run = check_with_saved_modules(Sources::read(&roots, program), files, |env| {
            env.elaborate_isolated_ken_md_file_strict_v1(&roots, &source)
        });
        let run = run.expect("elaborator starts");
        let results = run.results;
        let results = results.unwrap_or_else(|error| panic!("the tool does not check: {error:?}"));
        (run.ways, run.elab, results)
    };
    let saved_by = |env: &ElabEnv| env.module_state.saved_modules.clone().expect("the modules");

    let (ways, from_source, source_results) = check(Default::default());
    assert_eq!(ways, [Way::Source]);
    let made = saved_by(&from_source);
    assert!(made.unsaved.is_empty(), "{:?}", made.unsaved);
    let files = made
        .made_now()
        .map(|(name, file)| (name.clone(), file.clone()));

    let (ways, loaded, loaded_results) = check(files.collect());
    assert_eq!(ways, [Way::Needed]);
    let used = saved_by(&loaded);
    assert_eq!(used.made_now().count(), 0, "every module was loaded");
    assert!(used.left_out > 0);
    [
        ("from source", (from_source, source_results)),
        ("from saved modules", (loaded, loaded_results)),
    ]
}
