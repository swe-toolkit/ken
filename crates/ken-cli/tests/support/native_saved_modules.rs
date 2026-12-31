//! One program built natively from source, and again with the modules that this saved.
//!
//! It does what `ken native-build` does with a folder, with a map in place of the folder,
//! and says which modules were loaded. That the command itself loads them is in the rows
//! of `rt_native_build_saved_modules` that change a saved module.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ken_elaborator::compiler_driver::{
    complete_native_program_preparation, Companions, CompilerSource, LibraryImport, NativeSourceV1,
};
use ken_elaborator::modules::{
    check_with_saved_modules, discover_source_path, Program, SourcePathKind, Sources, Way,
};
use ken_runtime::boundary_resource_profile::starter_smoke_profile;

/// Provisioning, not a repair: a preparation overflows the 2 MiB of a test's thread. The
/// analogous control in `ken-elaborator` measured 3,936 KiB on such a stack.
const STACK: usize = 256 * 1024 * 1024;

/// The files that a build writes, or the text of its refusal.
pub type Answer = Result<BTreeMap<String, Vec<u8>>, String>;

/// Saved modules by their key, sealed as in a folder.
#[derive(Default)]
pub struct Store(BTreeMap<String, Vec<u8>>);

struct Build {
    ways: Vec<Way>,
    /// The modules that may be loaded from a file. The entry of a catalog never is.
    keys: Vec<String>,
    loaded: Vec<String>,
    /// How many declarations were left out.
    left_out: usize,
    answer: Answer,
}

fn digest(text: &str) -> [u8; 32] {
    let octets = (0..32).map(|at| u8::from_str_radix(&text[2 * at..2 * at + 2], 16).unwrap());
    octets.collect::<Vec<_>>().try_into().unwrap()
}

fn build(main: &Path, libraries: &[(PathBuf, String)], store: &mut Store, load: bool) -> Build {
    let found = discover_source_path(main).unwrap();
    let text = std::fs::read_to_string(&found.canonical).unwrap();
    let literate = main.to_str().unwrap().ends_with(".md");
    let name = if literate {
        "src/main.ken.md"
    } else {
        "src/main.ken"
    };
    let source = CompilerSource::new(name, &text);
    let entry = match &found.kind {
        SourcePathKind::CatalogUnit(unit) => Some(unit.entry.clone()),
        SourcePathKind::Isolated(_) => None,
    };
    let (roots, program, source) = match &found.kind {
        SourcePathKind::CatalogUnit(unit) => {
            let (root, entry) = (unit.root.clone(), unit.entry.clone());
            let source = NativeSourceV1::Unit {
                source,
                root,
                entry,
            };
            (vec![unit.root.clone()], Program::Unit(&unit.entry), source)
        }
        SourcePathKind::Isolated(root) => {
            let roots: Vec<_> = root.iter().cloned().collect();
            let source = NativeSourceV1::Isolated(source.with_roots(roots.clone()));
            let text = &text;
            (roots, Program::Isolated { text, literate }, source)
        }
    };
    let imports = libraries.iter().map(|(companion, hash)| LibraryImport {
        companion: companion.clone(),
        companion_hash: digest(hash),
    });
    let companions = Companions::read(&imports.collect::<Vec<_>>()).unwrap();
    let sources = Sources::read(&roots, program).with_libraries(companions.modules());
    let keys = sources.keys();
    let files = keys.iter().filter(|_| load).filter_map(|(module, key)| {
        let file = store.0.get(&key.hex())?;
        Some((module.clone(), key.open(file).expect("its own file")))
    });
    let run = check_with_saved_modules(sources, files.collect(), |env| {
        source.prepare_in("native-program", env, &companions, false)
    });
    let run = run.expect("the prelude");
    let saved = run.elab.module_state.saved_modules.as_ref().unwrap();
    assert!(load || saved.loaded.is_empty());
    for (module, octets) in saved.made_now() {
        if let Some(key) = keys.get(module) {
            store.0.insert(key.hex(), key.seal(octets));
        }
    }
    let built = run.results.and_then(|preparation| {
        let folder = tempfile::tempdir().unwrap();
        complete_native_program_preparation(preparation, folder.path(), starter_smoke_profile())?;
        let entries = std::fs::read_dir(folder.path()).unwrap().map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            (name, std::fs::read(entry.path()).unwrap())
        });
        Ok(entries.collect())
    });
    Build {
        ways: run.ways,
        keys: keys
            .into_keys()
            .filter(|module| Some(module) != entry.as_ref())
            .collect(),
        loaded: saved.loaded.clone(),
        left_out: saved.left_out,
        answer: built.map_err(|error| error.to_string()),
    }
}

/// `main` from source, and then with everything that this saved, which has to go the
/// `ways` and to load each module that can have a file. Both answers are the same.
#[track_caller]
pub fn both_ways_of(main: &Path, libraries: &[(PathBuf, String)], ways: &[Way]) -> Answer {
    both_ways_in(&mut Store::default(), main, libraries, ways)
}

/// The same with a `store` that may hold files of other builds.
#[track_caller]
pub fn both_ways_in(
    store: &mut Store,
    main: &Path,
    libraries: &[(PathBuf, String)],
    ways: &[Way],
) -> Answer {
    let (from_source, loaded) = std::thread::scope(|scope| {
        let both = || {
            let from_source = build(main, libraries, store, false);
            (from_source, build(main, libraries, store, true))
        };
        let worker = std::thread::Builder::new().stack_size(STACK);
        worker.spawn_scoped(scope, both).unwrap().join().unwrap()
    });
    assert_eq!(from_source.ways, [Way::Source]);
    assert_eq!(loaded.ways, ways);
    let mut modules = loaded.loaded.clone();
    modules.sort();
    assert_eq!(modules, loaded.keys, "every module was loaded");
    assert!(!modules.is_empty());
    let leaves_out = ways.last() == Some(&Way::Needed);
    assert_eq!(loaded.left_out > 0, leaves_out, "{}", loaded.left_out);
    match (&from_source.answer, &loaded.answer) {
        (Ok(expected), Ok(found)) => {
            assert!(expected.contains_key("ken-entrypoint.o"));
            assert!(expected.keys().eq(found.keys()));
            for (name, octets) in expected {
                assert!(found[name] == *octets, "{name} is another file");
            }
        }
        (expected, found) => assert_eq!(found.as_ref().err(), expected.as_ref().err()),
    }
    loaded.answer
}
