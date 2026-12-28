//! `ken check` with a folder of saved modules.
//!
//! SOURCE: `docs/program/issues/LANG-CHECK-LOADS-SAVED-MODULES.md`, AC-2 and
//! AC-6, and sections 4 and 5 of the ruling `evt_5grgxa0m0t45a`.
//!
//! Durable invariants. MEASURED: exit status and output of the command, and the
//! files that it leaves in the folder. CLAIMED: whatever the folder holds, the
//! answer is the one from source. THE GAP: small modules made here; the rows
//! `cat_programs` of `ken-elaborator` compare the environments of examples.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const FAR: &str = "pub const one : Int = 1
pub fn far (x : Int) : Int = add_int x one
axiom told : Equal Int (far one) one
";
const NEAR: &str = "import Far (far)\npub fn near (x : Int) : Int = far (far x)\n";
/// The claim is wrong, so it stays open, and the answer prints declaration
/// numbers.
const PROGRAM: &str = "import Near (near)
const one : Int = 1
const four : Int = 4
fn own (x : Int) : Int = near x
prove open : Equal Int (own one) four
";

struct Place {
    folder: tempfile::TempDir,
    ken: PathBuf,
}

/// What a command printed and how it ended.
type Answer = (Option<i32>, String, String);

impl Place {
    fn new() -> Self {
        let place = Self {
            folder: tempfile::tempdir().expect("a folder"),
            ken: env!("CARGO_BIN_EXE_ken").into(),
        };
        std::fs::create_dir_all(place.module("")).expect("a catalog");
        place.write_module("Far", FAR);
        place.write_module("Near", NEAR);
        place.write("program.ken", PROGRAM);
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// A module of the catalog root that the program finds here.
    fn module(&self, file: &str) -> PathBuf {
        self.path("catalog").join("packages").join(file)
    }

    fn write_module(&self, module: &str, text: &str) {
        std::fs::write(self.module(&format!("{module}.ken")), text).expect("a module");
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path(name), text).expect("a file");
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.ken);
        command.arg("check").arg(self.path("program.ken"));
        command.env_remove("XDG_CACHE_HOME").env_remove("HOME");
        command.env_remove("KEN_MODULE_CACHE");
        command
    }

    fn check(&self, cache: impl AsRef<std::ffi::OsStr>) -> Answer {
        answer(self.command().env("KEN_MODULE_CACHE", cache))
    }

    /// The program checked with the usual folder of this place.
    fn saved(&self) -> Answer {
        self.check(self.path("cache"))
    }
}

fn answer(command: &mut Command) -> Answer {
    let output = command.output().expect("the command");
    let text = |octets| String::from_utf8(octets).expect("UTF-8");
    (
        output.status.code(),
        text(output.stdout),
        text(output.stderr),
    )
}

/// Every file below `folder`, with its octets.
fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(folder) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("an entry").path();
            match path.is_dir() {
                true => pending.push(path),
                false => {
                    let octets = std::fs::read(&path).expect("a file");
                    files.insert(path, octets);
                }
            }
        }
    }
    files
}

#[test]
fn a_change_leads_to_a_new_check_and_damage_is_not_believed() {
    let place = Place::new();
    let source = place.check("off");
    assert_eq!(source.0, Some(0), "{source:?}");
    assert!(source.2.contains("open obligation"), "{source:?}");
    assert!(files(&place.path("cache")).is_empty());

    assert_eq!(place.saved(), source);
    let saved = files(&place.path("cache"));
    assert_eq!(saved.len(), 2, "one for each module");
    assert_eq!(place.saved(), source);
    assert_eq!(files(&place.path("cache")), saved);

    // A module two steps away. The program is wrong with the new one, and right
    // again with the old one, whose files are still there.
    place.write_module("Far", &FAR.replace("x : Int) : Int", "x : Int) : Bool"));
    let wrong = place.saved();
    assert_eq!(wrong.0, Some(1));
    assert_eq!(wrong, place.check("off"));
    place.write_module("Far", &FAR.replace("add_int x one", "add_int one x"));
    let changed = place.saved();
    assert_eq!(changed, place.check("off"));
    assert_eq!(files(&place.path("cache")).len(), 4, "both are saved anew");
    place.write_module("Far", FAR);
    assert_eq!(place.saved(), source);

    // The module that the program imports itself.
    place.write_module("Near", &NEAR.replace("far (far x)", "far x"));
    assert_eq!(place.saved().0, Some(0));
    assert_eq!(files(&place.path("cache")).len(), 5, "one is saved anew");
    place.write_module("Near", NEAR);

    // Damage in each file, and each file in the place of the other.
    let paths: Vec<_> = saved.keys().cloned().collect();
    for (path, octets) in &saved {
        for at in [0, 40, 70, octets.len() - 1] {
            let mut damaged = octets.clone();
            damaged[at] ^= 1;
            std::fs::write(path, damaged).expect("a file");
            assert_eq!(place.saved(), source);
            assert_eq!(files(&place.path("cache"))[path], *octets, "octet {at}");
        }
    }
    std::fs::write(&paths[0], &saved[&paths[1]]).expect("a file");
    std::fs::write(&paths[1], &saved[&paths[0]]).expect("a file");
    assert_eq!(place.saved(), source);
    let now = files(&place.path("cache"));
    for path in &paths {
        assert_eq!(now[path], saved[path], "it is written anew");
    }
}

/// SOURCE: also the finding `evt_73t85ntzfpchw`. The octets of the module stay
/// the same, but as a literate file without a fence it declares nothing.
#[test]
fn a_file_with_another_ending_is_another_module() {
    let place = Place::new();
    assert_eq!(place.saved().0, Some(0));
    std::fs::rename(place.module("Far.ken"), place.module("Far.ken.md")).expect("a name");
    let source = place.check("off");
    assert_eq!(source.0, Some(1), "{source:?}");
    assert_eq!(place.saved(), source);
    std::fs::rename(place.module("Far.ken.md"), place.module("Far.ken")).expect("a name");
    assert_eq!(place.saved().0, Some(0));
}

/// `ken check` has no way to name a library, so it refuses a module that imports
/// one, and saves nothing of it.
#[test]
fn a_module_that_needs_a_library_is_refused_each_time() {
    let place = Place::new();
    place.write_module(
        "Near",
        "import Library (step)\npub fn near (x : Int) : Int = step x\n",
    );
    place.write(
        "program.ken",
        "import Far (far)\nimport Near (near)\nfn own (x : Int) : Int = near (far x)\n",
    );
    let source = place.check("off");
    assert_eq!(source.0, Some(1), "{source:?}");
    assert!(source.2.contains("Library"), "{source:?}");
    for _ in 0..2 {
        assert_eq!(place.saved(), source);
        assert_eq!(files(&place.path("cache")).len(), 1, "only `Far` is saved");
    }
}

#[test]
fn another_compiler_has_files_of_its_own() {
    let mut place = Place::new();
    let source = place.saved();
    let of_first = files(&place.path("cache"));
    let other = place.path("ken");
    std::fs::copy(&place.ken, &other).expect("a copy");
    // The loader of the system does not read what follows the program.
    let file = std::fs::OpenOptions::new().append(true).open(&other);
    file.expect("the copy").write_all(b"another").expect("it");
    place.ken = other;
    assert_eq!(place.saved(), source);
    let of_both = files(&place.path("cache"));
    assert_eq!(of_both.len(), 2 * of_first.len());
    let folders: std::collections::BTreeSet<_> = of_both
        .keys()
        .map(|path| path.parent().expect("a folder"))
        .collect();
    assert_eq!(folders.len(), 2);
}

#[test]
fn a_folder_that_cannot_be_used_does_no_harm() {
    let place = Place::new();
    let source = place.check("off");
    place.write("file", "");
    assert_eq!(place.check(place.path("file")), source, "it is a file");
    assert_eq!(place.check("/"), source, "it is another user's");
    assert_eq!(place.check("/ken/of/no/one"), source);

    let cache = place.path("cache");
    let mode = |path: &Path, mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(path, mode).expect("a mode");
    };
    std::fs::create_dir(&cache).expect("a folder");
    for (others, why) in [
        (0o500, "read only"),
        (0o000, "closed"),
        (0o777, "open to all"),
    ] {
        mode(&cache, others);
        assert_eq!(place.saved(), source, "{why}");
        mode(&cache, 0o700);
        assert!(files(&cache).is_empty() || why != "open to all", "{why}");
    }
    assert_eq!(place.saved(), source);
    assert_eq!(files(&cache).len(), 2);
}

/// The system ends a process that writes a longer file than its limit allows.
#[test]
fn a_limit_on_the_length_of_files_does_no_harm() {
    let place = Place::new();
    let source = place.check("off");
    let mut limited = Command::new("/bin/sh");
    limited.args(["-c", "ulimit -f 0 && exec \"$0\" check \"$1\""]);
    limited.arg(&place.ken).arg(place.path("program.ken"));
    limited.env("KEN_MODULE_CACHE", place.path("cache"));
    assert_eq!(answer(&mut limited), source);
    assert!(files(&place.path("cache")).is_empty());
    assert_eq!(place.saved(), source);
    assert_eq!(files(&place.path("cache")).len(), 2);
    assert_eq!(answer(&mut limited), source, "what is there is read");
}

#[test]
fn the_variable_names_the_folder() {
    let place = Place::new();
    let source = place.check("off");
    for wrong in ["", "on", "cache", "./cache", "OFF"] {
        let (status, stdout, stderr) = place.check(wrong);
        assert_eq!((status, stdout.as_str()), (Some(1), ""), "{wrong:?}");
        assert!(stderr.contains("KEN_MODULE_CACHE"), "{stderr}");
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
    }
    let home = place.path("home");
    std::fs::create_dir(&home).expect("a folder");
    assert_eq!(answer(place.command().env("HOME", &home)), source);
    assert_eq!(files(&home.join(".cache/ken/modules")).len(), 2);
    let cache = place.path("xdg");
    let mut command = place.command();
    command.env("HOME", &home).env("XDG_CACHE_HOME", &cache);
    assert_eq!(answer(&mut command), source);
    assert_eq!(files(&cache.join("ken/modules")).len(), 2);
    // Without a home there is no folder.
    let before = files(place.folder.path());
    assert_eq!(answer(&mut place.command()), source);
    assert_eq!(files(place.folder.path()), before);
    // A resolution report comes from a run that has no saved modules.
    let mut command = Command::new(&place.ken);
    command.env("KEN_MODULE_CACHE", place.path("report-cache"));
    let mut option = std::ffi::OsString::from("--resolution-report=");
    option.push(place.path("report"));
    command
        .arg("check")
        .arg(option)
        .arg(place.path("program.ken"));
    assert_eq!(answer(&mut command), source);
    assert!(place.path("report").exists() && !place.path("report-cache").exists());
}
