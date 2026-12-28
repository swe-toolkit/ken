//! The folder of saved modules (`LANG-CHECK-LOADS-SAVED-MODULES`).
//!
//! `KEN_MODULE_CACHE` names it: an absolute path, or `off`. Without the variable
//! it is `ken/modules` in the user's cache folder. In it, each compiler has a
//! folder named by the digest of its executable, and in that each module has a
//! file named by its key.
//!
//! Whoever can write such a file decides what a program means, so a folder or a
//! file counts only if it belongs to this user and no one else can write to it.
//! Every check is made on an opened descriptor, and what lies inside a folder is
//! opened relative to it. Nothing here can fail a command: a folder that cannot
//! be used is no folder, and a file that cannot be read is no file.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::path::{Component, Path, PathBuf};

use rustix::fs::{
    fchmod, fstat, futimens, mkdirat, openat, renameat, statat, unlinkat, AtFlags, Dir, FileType,
    Mode, OFlags, Stat, Timespec, Timestamps, CWD, UTIME_NOW,
};
use rustix::io::{Errno, Result};
use rustix::process::{getrlimit, Resource};
use sha2::{Digest, Sha256};

const VARIABLE: &str = "KEN_MODULE_CACHE";

/// All compilers together may use this much.
const LIMIT: u64 = 1 << 30;

/// Which folder the user chose. The error is a value that names none.
pub(crate) fn chosen() -> std::result::Result<Option<PathBuf>, OsString> {
    let absolute = |name: &str| {
        let path = PathBuf::from(std::env::var_os(name)?);
        path.is_absolute().then_some(path)
    };
    match std::env::var_os(VARIABLE) {
        None => {
            let cache = absolute("XDG_CACHE_HOME");
            let cache = cache.or_else(|| Some(absolute("HOME")?.join(".cache")));
            Ok(cache.map(|cache| cache.join("ken/modules")))
        }
        Some(value) if value == "off" => Ok(None),
        Some(value) if Path::new(&value).is_absolute() => Ok(Some(value.into())),
        Some(value) => Err(value),
    }
}

/// The folder of one compiler.
pub(crate) struct ModuleFolder {
    all: OwnedFd,
    own: OwnedFd,
}

impl ModuleFolder {
    /// The folder of this executable in `path`.
    pub(crate) fn open(path: &Path) -> Option<Self> {
        Self::of_compiler(path, &this_compiler().ok()?)
    }

    fn of_compiler(path: &Path, compiler: &str) -> Option<Self> {
        let all = open_or_make(path).ok()?;
        let own = child(&all, OsStr::new(compiler)).ok()?;
        // The folder that was used last is thrown away last.
        let now = Timespec {
            tv_sec: 0,
            tv_nsec: UTIME_NOW,
        };
        let now = Timestamps {
            last_access: now,
            last_modification: now,
        };
        let _ = futimens(&own, &now);
        Some(Self { all, own })
    }

    pub(crate) fn read(&self, name: &str) -> Option<Vec<u8>> {
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let file = openat(&self.own, name, flags, Mode::empty()).ok()?;
        let stat = fstat(&file).ok()?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile || !is_ours(&stat) {
            return None;
        }
        let mut octets = Vec::new();
        let mut file = std::fs::File::from(file).take(LIMIT);
        file.read_to_end(&mut octets).ok()?;
        Some(octets)
    }

    /// Write a file. Another process sees all of it or nothing.
    pub(crate) fn write(&self, name: &str, octets: &[u8]) {
        let unfinished = format!("{UNFINISHED}{}-{name}", std::process::id());
        let written = self.write_new(&unfinished, octets);
        let written = written.and_then(|()| {
            renameat(&self.own, &unfinished, &self.own, name).map_err(std::io::Error::from)
        });
        if written.is_err() {
            let _ = unlinkat(&self.own, &unfinished, AtFlags::empty());
        }
    }

    fn write_new(&self, name: &str, octets: &[u8]) -> std::io::Result<()> {
        // The system ends a process that writes more than its limit.
        let limit = getrlimit(Resource::Fsize).current;
        if limit.is_some_and(|limit| octets.len() as u64 > limit) {
            return Err(Errno::FBIG.into());
        }
        let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC;
        let mode = Mode::RUSR | Mode::WUSR;
        let file = openat(&self.own, name, flags, mode)?;
        fchmod(&file, mode)?;
        std::fs::File::from(file).write_all(octets)
    }

    /// Throw compilers away until the rest is small enough, the longest unused
    /// first.
    pub(crate) fn trim(&self) {
        self.trim_to(LIMIT);
    }

    fn trim_to(&self, limit: u64) {
        let mut compilers = Vec::new();
        for name in names(&self.all).unwrap_or_default() {
            if !is_digest(&name) {
                continue;
            }
            let Ok(folder) = open_folder(&self.all, &name) else {
                continue;
            };
            let Ok(stat) = fstat(&folder) else { continue };
            let files = names(&folder).unwrap_or_default();
            let sizes = files.iter().filter_map(|name| {
                let stat = statat(&folder, name.as_os_str(), AtFlags::SYMLINK_NOFOLLOW).ok()?;
                u64::try_from(stat.st_size).ok()
            });
            let size: u64 = sizes.sum();
            compilers.push((
                (stat.st_mtime, stat.st_mtime_nsec),
                name,
                folder,
                files,
                size,
            ));
        }
        compilers.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        let mut size: u64 = compilers.iter().map(|(.., size)| size).sum();
        for (_, name, folder, files, of_this) in compilers {
            if size <= limit {
                break;
            }
            // Only what this program writes. If anything else lies there, the
            // folder stays.
            for file in files.iter().filter(|file| is_file_name(file)) {
                let _ = unlinkat(&folder, file.as_os_str(), AtFlags::empty());
            }
            let _ = unlinkat(&self.all, name.as_os_str(), AtFlags::REMOVEDIR);
            size -= of_this;
        }
    }
}

/// The digest of the running executable.
fn this_compiler() -> std::io::Result<String> {
    let mut executable = std::fs::File::open("/proc/self/exe")?;
    let mut hash = Sha256::new();
    let mut octets = vec![0; 1 << 16];
    loop {
        match executable.read(&mut octets)? {
            0 => return Ok(hex(&hash.finalize())),
            count => hash.update(&octets[..count]),
        }
    }
}

/// How the name of a file starts that is still being written.
const UNFINISHED: &str = "unfinished-";

fn hex(octets: &[u8]) -> String {
    octets.iter().map(|octet| format!("{octet:02x}")).collect()
}

fn is_digest(name: &OsStr) -> bool {
    let digit = |octet: &u8| matches!(octet, b'0'..=b'9' | b'a'..=b'f');
    let name = name.as_encoded_bytes();
    name.len() == 64 && name.iter().all(digit)
}

fn is_file_name(name: &OsStr) -> bool {
    is_digest(name) || name.as_encoded_bytes().starts_with(UNFINISHED.as_bytes())
}

/// It belongs to this user, and no one else can write to it.
fn is_ours(stat: &Stat) -> bool {
    let others = Mode::WGRP | Mode::WOTH;
    stat.st_uid == rustix::process::geteuid().as_raw()
        && !Mode::from_raw_mode(stat.st_mode).intersects(others)
}

const FOLDER: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::CLOEXEC);

fn names(folder: &OwnedFd) -> Result<Vec<OsString>> {
    use std::os::unix::ffi::OsStrExt;
    let mut names = Vec::new();
    for entry in Dir::read_from(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_bytes();
        if name != b"." && name != b".." {
            names.push(OsStr::from_bytes(name).into());
        }
    }
    Ok(names)
}

/// Open a folder in `parent`, if it is ours.
fn open_folder(parent: impl AsFd, name: &OsStr) -> Result<OwnedFd> {
    let folder = openat(parent, name, FOLDER | OFlags::NOFOLLOW, Mode::empty())?;
    match is_ours(&fstat(&folder)?) {
        true => Ok(folder),
        false => Err(Errno::PERM),
    }
}

/// Open a folder in `parent`, or make it. The umask has no say in its mode.
fn child(parent: &OwnedFd, name: &OsStr) -> Result<OwnedFd> {
    match mkdirat(parent, name, Mode::RWXU) {
        Ok(()) => {
            let folder = openat(parent, name, FOLDER | OFlags::NOFOLLOW, Mode::empty())?;
            fchmod(&folder, Mode::RWXU)?;
        }
        Err(Errno::EXIST) => {}
        Err(error) => return Err(error),
    }
    open_folder(parent, name)
}

/// Open the folder that the user chose, or make it. What is missing is made only
/// in a folder of this user: `sudo ken` must not leave folders behind that the
/// user cannot use.
fn open_or_make(path: &Path) -> Result<OwnedFd> {
    let mut missing: Vec<&OsStr> = Vec::new();
    let mut existing = path;
    let mut folder = loop {
        match openat(CWD, existing, FOLDER, Mode::empty()) {
            Ok(folder) => break folder,
            Err(Errno::NOENT) => {}
            Err(error) => return Err(error),
        }
        let Some(Component::Normal(name)) = existing.components().next_back() else {
            return Err(Errno::NOENT);
        };
        missing.push(name);
        existing = existing.parent().ok_or(Errno::NOENT)?;
    };
    if missing.is_empty() {
        return match is_ours(&fstat(&folder)?) {
            true => Ok(folder),
            false => Err(Errno::PERM),
        };
    }
    if fstat(&folder)?.st_uid != rustix::process::geteuid().as_raw() {
        return Err(Errno::PERM);
    }
    while let Some(name) = missing.pop() {
        folder = child(&folder, name)?;
    }
    Ok(folder)
}

/// SOURCE: `docs/program/issues/LANG-CHECK-LOADS-SAVED-MODULES.md`, AC-6 and the
/// folder of the ruling `evt_5grgxa0m0t45a`, section 5. Promise class: durable
/// invariants.
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};

    fn mode(path: &Path) -> u32 {
        let metadata = std::fs::symlink_metadata(path).expect("an entry");
        metadata.permissions().mode() & 0o7777
    }

    fn set_mode(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("a mode");
    }

    fn name(digit: char) -> String {
        digit.to_string().repeat(64)
    }

    #[test]
    fn what_is_missing_is_made_for_this_user_alone() {
        let home = tempfile::tempdir().expect("a folder");
        set_mode(home.path(), 0o777);
        let path = home.path().join("a/b");
        let folder = ModuleFolder::of_compiler(&path, &name('1')).expect("a folder");
        folder.write(&name('2'), b"module");
        assert_eq!(folder.read(&name('2')).as_deref(), Some(&b"module"[..]));
        assert_eq!(folder.read(&name('3')), None);
        for made in ["a", "a/b"] {
            assert_eq!(mode(&home.path().join(made)), 0o700, "{made}");
        }
        assert_eq!(mode(&path.join(name('1'))), 0o700);
        assert_eq!(mode(&path.join(name('1')).join(name('2'))), 0o600);
        let left: Vec<_> = std::fs::read_dir(path.join(name('1')))
            .expect("it")
            .collect();
        assert_eq!(left.len(), 1, "no unfinished file is left: {left:?}");
    }

    #[test]
    fn a_folder_or_a_file_that_others_can_write_is_not_used() {
        let home = tempfile::tempdir().expect("a folder");
        let (path, compiler) = (home.path().join("m"), name('1'));
        let open = || ModuleFolder::of_compiler(&path, &compiler);
        open().expect("a folder").write(&name('2'), b"module");
        for changed in [path.clone(), path.join(&compiler)] {
            for others in [0o720, 0o702] {
                set_mode(&changed, others);
                assert!(open().is_none(), "{changed:?} {others:o}");
                assert_eq!(mode(&changed), others, "its mode is not changed");
            }
            set_mode(&changed, 0o755);
            assert!(open().is_some(), "others may read {changed:?}");
        }
        let file = path.join(&compiler).join(name('2'));
        for others in [0o620, 0o602] {
            set_mode(&file, others);
            assert_eq!(open().expect("a folder").read(&name('2')), None);
        }
        set_mode(&file, 0o644);
        assert!(open().expect("a folder").read(&name('2')).is_some());
    }

    #[test]
    fn a_folder_of_another_user_is_not_used() {
        let metadata = std::fs::metadata("/").expect("the root");
        if metadata.uid() == rustix::process::geteuid().as_raw() {
            return; // Only another user's folder can show it.
        }
        assert!(open_or_make(Path::new("/")).is_err());
        assert!(open_or_make(Path::new("/ken-modules-of-no-one")).is_err());
        // `/tmp` lets everyone make folders, but it is another user's.
        let below = format!("/tmp/ken-module-folder-test-{}/m", std::process::id());
        assert!(open_or_make(Path::new(&below)).is_err());
        assert!(!Path::new(&below).parent().expect("a parent").exists());
    }

    #[test]
    fn a_folder_that_cannot_be_written_or_is_none_does_no_harm() {
        let home = tempfile::tempdir().expect("a folder");
        let (path, compiler) = (home.path().join("m"), name('1'));
        let folder = ModuleFolder::of_compiler(&path, &compiler).expect("a folder");
        folder.write(&name('2'), b"module");
        set_mode(&path.join(&compiler), 0o500);
        folder.write(&name('3'), b"another");
        if rustix::process::geteuid().as_raw() != 0 {
            assert_eq!(folder.read(&name('3')), None);
        }
        assert!(folder.read(&name('2')).is_some());
        set_mode(&path.join(&compiler), 0o700);

        let file = home.path().join("file");
        std::fs::write(&file, "").expect("a file");
        set_mode(&file, 0o600);
        assert!(ModuleFolder::of_compiler(&file, &compiler).is_none());
        assert!(ModuleFolder::of_compiler(&file.join("below"), &compiler).is_none());

        // A link in place of a file or of a compiler's folder is not followed.
        symlink(&file, path.join(&compiler).join(name('4'))).expect("a link");
        assert_eq!(folder.read(&name('4')), None);
        symlink(path.join(&compiler), path.join(name('5'))).expect("a link");
        assert!(ModuleFolder::of_compiler(&path, &name('5')).is_none());
    }

    #[test]
    fn whole_compilers_are_thrown_away_and_the_longest_unused_first() {
        let home = tempfile::tempdir().expect("a folder");
        let path = home.path().join("m");
        let compilers = ['3', '1', '2'].map(name);
        for (age, compiler) in compilers.iter().enumerate() {
            let folder = ModuleFolder::of_compiler(&path, compiler).expect("a folder");
            folder.write(&name('a'), &[0; 1000]);
            folder.write(&name('b'), &[0; 1000]);
            if age == 1 {
                // A file that this program did not write keeps its folder.
                std::fs::write(path.join(compiler).join("note"), "keep").expect("a file");
            }
            let used = Timespec {
                tv_sec: 1_000_000 + age as i64,
                tv_nsec: 0,
            };
            let used = Timestamps {
                last_access: used.clone(),
                last_modification: used,
            };
            futimens(&folder.own, &used).expect("a time");
        }
        // A folder that is no compiler's is left alone and does not count.
        std::fs::create_dir(path.join("mine")).expect("a folder");
        set_mode(&path.join("mine"), 0o700);
        std::fs::write(path.join("mine/file"), [0; 9000]).expect("a file");
        let other = path.join("mine").join(name('a'));
        std::fs::write(&other, "of another program").expect("a file");

        let there = |at: usize| path.join(&compilers[at]).join(name('a')).exists();
        let folder = ModuleFolder::of_compiler(&path, &compilers[0]).expect("a folder");
        folder.trim_to(7000);
        assert!(there(0) && there(1) && there(2), "it is small enough");
        folder.trim_to(4000);
        assert!(there(0), "it was opened last");
        assert!(!there(1) && there(2));
        assert_eq!(
            std::fs::read_to_string(path.join(&compilers[1]).join("note")).expect("the note"),
            "keep"
        );
        folder.trim_to(2100);
        assert!(there(0) && !path.join(&compilers[2]).exists());
        assert!(path.join("mine/file").exists() && other.exists());
    }
}
