//! RT-FS-NAMES-FROM-AN-OPEN-FOLDER: with `-R`, `chmod`, `chown` and `chgrp` go from the open
//! folder of their operand, so nobody can lead them to other files by putting a link in the
//! place of a folder.
//!
//! The other process is a library that is loaded before all others. It exchanges two names at
//! one system call of the tool, so no row depends on time. A user cannot give a file away, so
//! `chown` and `chgrp` are asked for the user's own numbers: the system then takes the set-user
//! bit from a program, and a file that was not reached still has it.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

#[path = "support/name_swap.rs"]
mod name_swap;

use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The limit for a run, which takes a few seconds, checking included. It leaves room for a
/// shared CI runner.
const LIMIT: Duration = Duration::from_secs(120);

const TOOLS: [&str; 3] = ["chmod", "chown", "chgrp"];

/// `d` with `a`, and with `x` and `y` in its folder `s`; `other` with `x`, `y` and `z`; and
/// `swapped`, a link to `other` with the text `link`.
struct World {
    folder: tempfile::TempDir,
}

const PROGRAM: u32 = 0o4755;

impl World {
    fn new(link: &str) -> Self {
        let folder = tempfile::tempdir_in("/tmp").unwrap();
        for directory in ["d/s", "other"] {
            std::fs::create_dir_all(folder.path().join(directory)).unwrap();
        }
        for file in ["d/a", "d/s/x", "d/s/y", "other/x", "other/y", "other/z"] {
            let path = folder.path().join(file);
            std::fs::write(&path, "").unwrap();
            std::fs::set_permissions(&path, PermissionsExt::from_mode(PROGRAM)).unwrap();
        }
        for directory in ["d", "d/s", "other"] {
            let path = folder.path().join(directory);
            std::fs::set_permissions(&path, PermissionsExt::from_mode(0o755)).unwrap();
        }
        symlink(link, folder.path().join("swapped")).unwrap();
        Self { folder }
    }

    fn modes<const N: usize>(&self, names: [&str; N]) -> [u32; N] {
        names.map(|name| {
            let entry = std::fs::symlink_metadata(self.folder.path().join(name)).unwrap();
            entry.mode() & 0o7777
        })
    }

    /// Whether nothing in `other` was reached, and not `other` itself.
    fn other_is_as_it_was(&self) -> bool {
        self.modes(["other", "other/x", "other/y", "other/z"]) == [0o755, PROGRAM, PROGRAM, PROGRAM]
    }

    /// Runs `ken run TOOL -R... d`, and gives its exit code and what it wrote to stderr, in
    /// order. `after` is C text for right after a system call, as `name_swap` has it.
    fn run(&self, tool: &str, options: &str, after: &str) -> (Option<i32>, Vec<String>) {
        let scratch = tempfile::tempdir_in("/tmp").unwrap();
        let (source, library) = (scratch.path().join("lib.c"), scratch.path().join("lib.so"));
        let start = "#define _GNU_SOURCE\n#include <errno.h>\n#include <fcntl.h>\n\
                     #include <stdio.h>\n#include <unistd.h>\n";
        let functions = name_swap::functions("", after);
        std::fs::write(&source, format!("{start}{functions}")).unwrap();
        let mut cc = Command::new("cc");
        cc.args(["-shared", "-fPIC", "-o"])
            .arg(&library)
            .arg(&source);
        assert!(cc.status().unwrap().success(), "compile lib.c");
        // The handler is only for a program that a `ken` starts, as `ken run` does.
        let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(page(tool))
            .args(["--", options, &self.what(tool), "d"])
            .current_dir(self.folder.path())
            .env("LC_ALL", "C")
            .env("LD_PRELOAD", &library)
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let started = Instant::now();
        // The tool writes a few lines, so the pipe cannot fill.
        while child.try_wait().unwrap().is_none() {
            if started.elapsed() > LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{tool}: no end after {LIMIT:?}");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let output = child.wait_with_output().unwrap();
        let told = String::from_utf8(output.stderr).unwrap();
        let mut told: Vec<String> = told.lines().map(str::to_owned).collect();
        told.sort();
        (output.status.code(), told)
    }

    /// The first operand: a mode, or the number that the files have already.
    fn what(&self, tool: &str) -> String {
        let about = self.folder.path().join("d/a").metadata().unwrap();
        match tool {
            "chmod" => "755".to_owned(),
            "chown" => about.uid().to_string(),
            _ => about.gid().to_string(),
        }
    }
}

/// How the message of a tool begins for an entry that it could not reach. `chown` and `chgrp`
/// do not look at an entry first if nothing depends on what it is.
fn could_not(tool: &str) -> &'static str {
    match tool {
        "chmod" => "chmod: cannot access",
        "chown" => "chown: changing ownership of",
        _ => "chgrp: changing group of",
    }
}

fn page(tool: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(match tool {
        "chmod" => "../../examples/chmod/chmod.ken.md",
        "chown" => "../../examples/chown/chown.ken.md",
        _ => "../../examples/chgrp/chgrp.ken.md",
    })
}

/// Exchanges the folder `d/s` and the link once the tool has opened `s` to list it.
const THE_FOLDER_IT_IS_IN: &str = r#"static int seen;
  if (opens("s", O_RDONLY) && !seen++) swap("d/s", "swapped");"#;

/// AC-1. Promise class: durable invariant (62 §3.3).
///
/// MEASURED: for each of the three tools with `-R`: the exit code, stderr and all modes when
/// the folder that the walk is in and a link to another folder change places, right after the
/// tool has opened the folder to list it. CLAIMED: nothing in the other folder is reached,
/// and the tool says what it could not reach. THE GAP: `ken run` only; that a native program
/// has the same answers from the bracket is a row of `cat_rt_fs_enter_directory`.
#[test]
fn a_folder_that_becomes_a_link_leads_nowhere() {
    for tool in TOOLS {
        let world = World::new("../other");
        let told =
            ["x", "y"].map(|name| format!("{} 'd/s/{name}': Capability denied", could_not(tool)));
        let ran = world.run(tool, "-R", THE_FOLDER_IT_IS_IN);
        assert_eq!(ran, (Some(1), told.to_vec()), "{tool}");
        assert!(world.other_is_as_it_was(), "{tool}");
        assert!(
            world.folder.path().join("d/s").is_symlink(),
            "{tool}: they changed places"
        );
        assert_eq!(
            world.modes(["d/a"]),
            [0o755],
            "{tool}: the rest of the tree is changed"
        );
    }
}

/// AC-1. Promise class: durable invariant (62 §3.3).
///
/// MEASURED: the same where the operand itself and the link change places: right after the
/// tool's first look at it, and right after it has opened the operand to go on from there.
/// CLAIMED: what the operand's name has come to stand for is neither walked nor changed, and a
/// list of the wrong folder does no harm. THE GAP: the operand is no link; one that is a link
/// may lead anywhere that its owner likes, before the start as well.
#[test]
fn an_operand_that_becomes_a_link_leads_nowhere() {
    const AFTER_THE_LOOK: &str = r#"static int seen;
      if (call == SYS_openat && !strcmp(path, "d") && !seen++) swap("d", "swapped");"#;
    const AFTER_IT_WAS_OPENED: &str = r#"static int seen;
      if (call == SYS_openat && !strcmp(path, "d") && flags & O_PATH && flags & O_DIRECTORY
          && !seen++) swap("d", "swapped");"#;
    for tool in TOOLS {
        let world = World::new("other");
        let refused = match tool {
            "chmod" => "cannot access 'd': Not a directory",
            _ => "cannot read directory 'd': Not a directory",
        };
        let ran = world.run(tool, "-R", AFTER_THE_LOOK);
        assert_eq!(ran, (Some(1), vec![format!("{tool}: {refused}")]), "{tool}");
        assert!(world.other_is_as_it_was(), "{tool}");
        let kept = [PROGRAM, PROGRAM, PROGRAM];
        assert_eq!(
            world.modes(["swapped/a", "swapped/s/x", "swapped/s/y"]),
            kept,
            "{tool}"
        );

        let world = World::new("other");
        let told = ["x", "y", "z"]
            .map(|name| format!("{} 'd/{name}': No such file or directory", could_not(tool)));
        let ran = world.run(tool, "-R", AFTER_IT_WAS_OPENED);
        assert_eq!(ran, (Some(1), told.to_vec()), "{tool}");
        assert!(world.other_is_as_it_was(), "{tool}");
    }
}

/// Promise class: the first part is a control, and the second a transition sentinel for a
/// divergence that the pages state: with `-L` the tools can still be led elsewhere.
///
/// MEASURED: the modes after a run in which nothing changes places, and for `chown` and `chgrp`
/// with `-RL` after one in which the walk's folder and the link do. CLAIMED: the bits show what
/// was reached. THE GAP: none.
#[test]
fn a_walk_that_is_left_alone_or_follows_links_reaches_the_files() {
    let changed = [0o755, 0o755, 0o755];
    for tool in TOOLS {
        let world = World::new("../other");
        assert_eq!(world.run(tool, "-R", ""), (Some(0), Vec::new()), "{tool}");
        assert_eq!(world.modes(["d/a", "d/s/x", "d/s/y"]), changed, "{tool}");
        assert!(world.other_is_as_it_was(), "{tool}");
    }
    for tool in ["chown", "chgrp"] {
        let world = World::new("../other");
        assert_eq!(
            world.run(tool, "-RL", THE_FOLDER_IT_IS_IN),
            (Some(0), Vec::new()),
            "{tool}"
        );
        let [x, y, z] = world.modes(["other/x", "other/y", "other/z"]);
        assert_eq!([x, y, z], [0o755, 0o755, PROGRAM], "{tool}");
    }
}
