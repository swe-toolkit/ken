//! Makes the system refuse to start one program with a stated error, for errors that a test
//! cannot bring about, such as those of a file server that is gone.

use std::path::Path;
use std::process::Command;

/// Stands before the C library. A start of the path `REFUSED_PATH` gives the error
/// `REFUSED_ERROR`, and any other one is real.
const LIBRARY: &str = r#"
#define _GNU_SOURCE
#include <dlfcn.h>
#include <spawn.h>
#include <stdlib.h>
#include <string.h>

typedef int start(pid_t *, const char *, const posix_spawn_file_actions_t *,
                  const posix_spawnattr_t *, char *const[], char *const[]);

int posix_spawn(pid_t *child, const char *path, const posix_spawn_file_actions_t *actions,
                const posix_spawnattr_t *attributes, char *const arguments[],
                char *const environment[]) {
  const char *refused = getenv("REFUSED_PATH");
  if (refused && !strcmp(path, refused)) return atoi(getenv("REFUSED_ERROR"));
  start *real = (start *)dlsym(RTLD_NEXT, "posix_spawn");
  return real(child, path, actions, attributes, arguments, environment);
}
"#;

/// Lets `command`, a `ken run`, get `error` when it starts `path`. The library is made in `dir`.
pub fn refuse_start(command: &mut Command, dir: &Path, path: &str, error: i32) {
    let library = dir.join("refused_start.so");
    if !library.exists() {
        let source = library.with_extension("c");
        std::fs::write(&source, LIBRARY).unwrap();
        let mut cc = Command::new("cc");
        cc.args(["-shared", "-fPIC", "-o"]).args([&library, &source]).arg("-ldl");
        assert!(cc.status().unwrap().success(), "compile refused_start.c");
    }
    command
        .env("LD_PRELOAD", library)
        .env("REFUSED_PATH", path)
        .env("REFUSED_ERROR", error.to_string());
}
