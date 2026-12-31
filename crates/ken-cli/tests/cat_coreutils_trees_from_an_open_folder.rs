//! RT-FS-NAMES-FROM-AN-OPEN-FOLDER: with `-R`, `chmod`, `chown` and `chgrp` go from the open
//! folder of their operand, and `cp -r` from those of its source and its target, so nobody can
//! lead them to other files by putting a link in the place of a folder.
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

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

/// The limit for a run, which takes a few seconds, checking included. It leaves room for a
/// shared CI runner.
const LIMIT: Duration = Duration::from_secs(120);

const TOOLS: [&str; 3] = ["chmod", "chown", "chgrp"];

/// `d` with `a`, and with `x` and `y` in its folder `s`; `other` with `x`, `y` and `z`; and
/// `swapped`, a link to `other` with the text `link`. The text of a file is its name here. For
/// `cp` there is an empty folder `to`.
struct World {
    folder: tempfile::TempDir,
}

const PROGRAM: u32 = 0o4755;

impl World {
    fn new(link: &str) -> Self {
        let folder = tempfile::tempdir_in("/tmp").unwrap();
        for directory in ["d/s", "other", "to"] {
            std::fs::create_dir_all(folder.path().join(directory)).unwrap();
        }
        for file in ["d/a", "d/s/x", "d/s/y", "other/x", "other/y", "other/z"] {
            let path = folder.path().join(file);
            std::fs::write(&path, file).unwrap();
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
        self.run_with(tool, &[options, &self.what(tool), "d"], after)
    }

    fn run_with(&self, tool: &str, args: &[&str], after: &str) -> (Option<i32>, Vec<String>) {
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
            .arg("--")
            .args(args)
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

    /// Each entry of a folder and the text that it has; a folder in it has none.
    fn texts(&self, folder: &str) -> Vec<(String, String)> {
        let entries = std::fs::read_dir(self.folder.path().join(folder)).unwrap();
        let mut texts: Vec<_> = entries
            .map(|entry| entry.unwrap())
            .map(|entry| {
                let name = entry.file_name().into_string().unwrap();
                (
                    name,
                    std::fs::read_to_string(entry.path()).unwrap_or_default(),
                )
            })
            .collect();
        texts.sort();
        texts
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
        "cp" => "../../examples/cp/cp.ken.md",
        "rm" => "../../examples/rm/rm.ken.md",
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

/// APP-COREUTILS-ABSOLUTE-PATHS. Promise class: durable invariant.
///
/// MEASURED: the exit code, the messages and what is left after `rm -r d`, when the folder
/// `d/s` and a link change places right after the tool has listed `d/s`. The link leads to a
/// folder that has the names `x` and `y` too. CLAIMED: `rm` removes nothing behind a link that
/// takes the place of a folder, although its root is the whole file system. THE GAP: the other
/// moments of a run.
#[test]
fn a_folder_that_becomes_a_link_while_rm_empties_it_loses_nothing_else() {
    const AFTER_THE_LIST: &str = r#"static int seen;
      if (call == SYS_openat && !strcmp(path, "s") && flags & O_DIRECTORY && !(flags & O_PATH)
          && !seen++) swap("d/s", "swapped");"#;
    let world = World::new("../other");
    let ran = world.run_with("rm", &["-r", "d"], AFTER_THE_LIST);
    let told = ["x", "y"].map(|name| format!("rm: cannot remove 'd/s/{name}': Capability denied"));
    assert_eq!(ran, (Some(1), told.to_vec()));
    assert!(world.other_is_as_it_was());
    assert_eq!(world.modes(["swapped/x", "swapped/y"]), [PROGRAM; 2]);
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

/// Promise class: durable invariant (62 §3.3).
///
/// MEASURED: with `chmod -Rv` and a set-user bit, stderr and the modes when the operand and a
/// link change places right after the operand has got its mode. CLAIMED: the look at the bits
/// that the line reports is at the folder that was changed, so there is no message about it. The
/// list goes by the name, and its names are looked for in the folder that is open. THE GAP: the
/// lines of `-v` themselves are not compared.
#[test]
fn a_report_is_about_the_folder_that_was_changed() {
    const ONCE_IT_HAS_ITS_MODE: &str = r#"static int seen;
      if (gives_mode && !seen++) swap("d", "swapped");"#;
    let world = World::new("other");
    let ran = world.run_with("chmod", &["-Rv", "4711", "d"], ONCE_IT_HAS_ITS_MODE);
    let told = ["x", "y", "z"]
        .map(|name| format!("chmod: cannot access 'd/{name}': No such file or directory"));
    assert_eq!(ran, (Some(1), told.to_vec()));
    assert_eq!(world.modes(["swapped"]), [0o4711], "the folder");
    assert!(world.other_is_as_it_was());
}

fn texts(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    let own = |(name, text): &(&str, &str)| (name.to_string(), text.to_string());
    entries.iter().map(own).collect()
}

/// Runs `cp`, which must leave `other` as it was, and then looks at what it told and at the
/// folder `at`.
fn copies(link: &str, args: &[&str], after: &str, told: &[&str], at: &str, has: &[(&str, &str)]) {
    let world = World::new(link);
    let ran = world.run_with("cp", args, after);
    let told: Vec<String> = told.iter().map(|line| format!("cp: {line}")).collect();
    let code = i32::from(!told.is_empty());
    assert_eq!(ran, (Some(code), told), "{args:?}");
    let other = [("x", "other/x"), ("y", "other/y"), ("z", "other/z")];
    assert_eq!(world.texts("other"), texts(&other), "{args:?}");
    assert_eq!(world.texts(at), texts(has), "{args:?}");
}

/// AC-1 for `cp`. Promise class: durable invariant (62 §3.3).
///
/// MEASURED: exit code, stderr, the copy, and the other folder with all its texts when the
/// folder `d/s` and a link to the other folder change places after the tool has opened `d/s`
/// to list it, and when `d` itself does. CLAIMED: no file of another folder is copied. THE GAP:
/// `ken run` only, as above. With `-L` the tool can be led, and the last test has a row.
#[test]
fn a_source_folder_that_becomes_a_link_gives_nothing_else() {
    let refused = [
        "cannot stat 'd/s/x': Capability denied",
        "cannot stat 'd/s/y': Capability denied",
    ];
    for options in ["-r", "-a"] {
        let args = [options, "d", "to"];
        copies(
            "../other",
            &args,
            THE_FOLDER_IT_IS_IN,
            &refused,
            "to/d/s",
            &[],
        );
    }
    const THE_OPERAND: &str = r#"static int seen;
      if (call == SYS_openat && !strcmp(path, "d") && flags & O_PATH && flags & O_DIRECTORY
          && !seen++) swap("d", "swapped");"#;
    // The list is that of the other folder, and its names are looked for in `d`.
    let refused =
        ["x", "y", "z"].map(|name| format!("cannot stat 'd/{name}': No such file or directory"));
    let refused = refused.each_ref().map(String::as_str);
    copies(
        "other",
        &["-r", "d", "to"],
        THE_OPERAND,
        &refused,
        "to/d",
        &[],
    );
}

/// AC-1 for `cp`. Promise class: durable invariant (62 §3.3).
///
/// MEASURED: the same when a folder of the copy and the link change places once the tool has
/// opened the first file to read it: a folder below the one that was made for the operand, and
/// that one. CLAIMED: nothing is written elsewhere. THE GAP: as above.
#[test]
fn a_target_folder_that_becomes_a_link_takes_nothing() {
    let after = |folder: &str| {
        format!(
            r#"static int seen; if (opens("x", O_RDONLY) && !seen++) swap("{folder}", "swapped");"#
        )
    };
    let refused = [
        "cannot create regular file 'to/d/s/x': Capability denied",
        "cannot create regular file 'to/d/s/y': Capability denied",
    ];
    let a = [("a", "d/a"), ("s", "")];
    copies(
        "../../other",
        &["-r", "d", "to"],
        &after("to/d/s"),
        &refused,
        "to/d",
        &a,
    );
    let refused = [
        "cannot create regular file 'to/d/a': Capability denied",
        refused[0],
        refused[1],
    ];
    copies(
        "../other",
        &["-r", "d", "to"],
        &after("to/d"),
        &refused,
        "swapped",
        &[("s", "")],
    );
}

/// AC-1 for `cp`. Promise class: durable invariant (62 §3.3).
///
/// MEASURED: the same where DEST is the name of the copy. It changes places with a link, or
/// with the other folder itself, after the tool has made it and looked at it, or when it has
/// been opened. CLAIMED: the tool goes on only in the folder that it has made. THE GAP: as above.
#[test]
fn a_copy_that_is_replaced_takes_nothing_or_stays_the_copy() {
    const ONCE_IT_IS_THERE: &str = r#"static int seen;
      if (call == SYS_openat && !strcmp(path, "new") && !access("new", F_OK) && !seen++)
        swap("new", "WITH");"#;
    let args = ["-rT", "d", "new"];
    let after = ONCE_IT_IS_THERE.replace("WITH", "swapped");
    copies(
        "other",
        &args,
        &after,
        &["cannot stat 'new': Not a directory"],
        "swapped",
        &[],
    );

    let world = World::new("other");
    let ran = world.run_with("cp", &args, &ONCE_IT_IS_THERE.replace("WITH", "other"));
    assert_eq!(
        ran,
        (
            Some(1),
            vec!["cp: skipping file 'new', as it was replaced while being copied".to_owned()]
        )
    );
    let other = [("x", "other/x"), ("y", "other/y"), ("z", "other/z")];
    assert_eq!(world.texts("new"), texts(&other), "the other folder");
    assert_eq!(world.texts("other"), [], "the copy");

    const WHEN_IT_IS_OPEN: &str = r#"static int seen;
      if (call == SYS_openat && !strcmp(path, "new") && flags & O_PATH && flags & O_DIRECTORY
          && !seen++) swap("new", "swapped");"#;
    copies(
        "other",
        &args,
        WHEN_IT_IS_OPEN,
        &[],
        "swapped",
        &[("a", "d/a"), ("s", "")],
    );
}

/// Promise class: the first part is a control, and the second a transition sentinel for what the
/// page says: with `-L` and with `-l`, `cp` can still be led to other files.
///
/// MEASURED: what is copied when nothing changes places, and with `-rL` and `-rl` when the
/// source folder and the link do. CLAIMED: the texts show which file was reached. THE GAP: the
/// page names more such cases, which have no row: a link that `cp` writes through, `--parents`
/// over a link, `--copy-contents` with `--keep-directory-symlink`, and one file as DEST.
#[test]
fn a_copy_that_is_left_alone_or_follows_links_has_the_files() {
    let copied = [("x", "d/s/x"), ("y", "d/s/y")];
    copies("../other", &["-r", "d", "to"], "", &[], "to/d/s", &copied);
    copies("../other", &["-rT", "d", "new"], "", &[], "new/s", &copied);
    let led = [("x", "other/x"), ("y", "other/y")];
    copies(
        "../other",
        &["-rL", "d", "to"],
        THE_FOLDER_IT_IS_IN,
        &[],
        "to/d/s",
        &led,
    );
    const ONCE_IT_WAS_LOOKED_AT: &str = r#"static int seen;
      if (call == SYS_openat && !strcmp(path, "y") && !seen++) swap("d/s", "swapped");"#;
    copies(
        "../other",
        &["-rl", "d", "to"],
        ONCE_IT_WAS_LOOKED_AT,
        &[],
        "to/d/s",
        &led,
    );
}

/// APP-COREUTILS-ABSOLUTE-PATHS. Promise class: normative compatibility vector.
///
/// MEASURED: `one_last_slash` and `name_below` of `Capability.Filesystem.TreeWalk`, evaluated.
/// GNU's answers were recorded in a folder that was `/` for it. CLAIMED: the tools show an
/// operand and name a copy as GNU does, also below `/`. THE GAP: no row lets a tool work on `/`
/// itself, since no test may. That the tools use these functions is shown by their other rows.
#[test]
fn slashes_at_the_end_match_gnu() {
    let shown = [
        ("one_last_slash b\"d\"", "d"),
        ("one_last_slash b\"d/\"", "d/"),
        ("one_last_slash b\"a//d///\"", "a//d/"),
        ("one_last_slash b\"/\"", "/"),
        ("one_last_slash b\"//\"", "//"),
        ("one_last_slash b\"///\"", "/"),
        ("one_last_slash b\"\"", ""),
        ("name_below b\"d\" b\"f\"", "d/f"),
        ("name_below b\"a//d//\" b\"f\"", "a//d/f"),
        ("name_below b\"/\" b\"f\"", "/f"),
        ("name_below b\"//\" b\"f\"", "//f"),
        ("name_below b\"///\" b\"f\"", "///f"),
        ("name_below b\"\" b\"f\"", "f"),
    ];
    let module = "Capability.Filesystem.TreeWalk";
    let numbered = || shown.iter().enumerate();
    let questions = numbered().map(|(at, (call, _))| format!("const q{at} : Bytes = {call}\n"));
    let client = format!("import {module} (name_below, one_last_slash)\n\n")
        + &questions.collect::<Vec<_>>().join("\n");
    let answer = move || {
        let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        let mut env = ElabEnv::new().expect("prelude");
        env.elaborate_module_from_roots(&[catalog], module)
            .expect("the module loads");
        env.elaborate_file(&client).expect("the client checks");
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        for (id, literal) in &env.num_values {
            let value = match literal {
                NumericLitVal::Int(number) => EvalVal::from(number.clone()),
                NumericLitVal::Bytes(octets) => EvalVal::Bytes(octets.clone()),
                _ => continue,
            };
            store.num_values.insert(*id, value);
        }
        store.list_char_ids = Some(ListCharIds {
            nil_id: env.prelude_env.nil_id,
            cons_id: env.prelude_env.cons_id,
        });
        let mut answers = Vec::new();
        for at in 0..client.matches("const ").count() {
            let Some(Decl::Transparent { body, ty, .. }) =
                env.env.lookup(env.globals[&format!("q{at}")])
            else {
                panic!("q{at} has no body");
            };
            match eval_checked(body, ty, &env.env, &mut store) {
                Ok(EvalVal::Bytes(answer)) => answers.push(String::from_utf8(answer).unwrap()),
                other => panic!("q{at}: {other:?}"),
            }
        }
        answers
    };
    // The evaluator is recursive.
    let worker = std::thread::Builder::new().stack_size(256 * 1024 * 1024);
    let answers = worker.spawn(answer).unwrap().join().unwrap();
    for ((call, expected), answer) in shown.iter().zip(&answers) {
        assert_eq!(answer, expected, "{call}");
    }
    assert_eq!(answers.len(), shown.len());
}
