//! A folder that a program takes for `/`: a library that is loaded before all others
//! (`LD_PRELOAD`). A seccomp filter hands each `statx` of the program to a handler. Where the
//! answer would be about `/`, the handler asks about the folder that `STATED_ROOT` names. All
//! else stays as it is, so a tool that does not keep its hands off this root changes that folder
//! and nothing beside it.

#![allow(dead_code)] // `cat_coreutils_chmod` compiles SOURCE itself.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Compiles the library into `folder`, and gives its path.
pub fn library(folder: &Path) -> PathBuf {
    let (source, library) = (folder.join("root.c"), folder.join("root.so"));
    std::fs::write(&source, SOURCE).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"])
        .args([&library, &source]);
    assert!(cc.status().unwrap().success(), "compile root.c");
    library
}

pub const SOURCE: &str = r#"
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <ucontext.h>
#include <unistd.h>

// Marks the handler's own calls in the argument that `statx` does not have.
#define OURS 0x524f4f54

static struct statx root;

static long ask(long folder, const char *path, long flags, long mask, struct statx *seen) {
  return syscall(SYS_statx, folder, path, flags, mask, seen, (long)OURS);
}

static void on_call(int signal, siginfo_t *info, void *context) {
  int saved = errno;
  greg_t *has = ((ucontext_t *)context)->uc_mcontext.gregs;
  struct statx *seen = (struct statx *)has[REG_R8];
  long mask = has[REG_R10];
  long result = ask(has[REG_RDI], (const char *)has[REG_RSI], has[REG_RDX], mask, seen);
  if (!result && seen->stx_ino == root.stx_ino && seen->stx_dev_major == root.stx_dev_major &&
      seen->stx_dev_minor == root.stx_dev_minor)
    result = ask(AT_FDCWD, getenv("STATED_ROOT"), AT_SYMLINK_NOFOLLOW, mask, seen);
  has[REG_RAX] = result < 0 ? -errno : result;
  errno = saved;
}

__attribute__((constructor)) static void start(void) {
  // A filter outlives an `exec` and the handler does not. So only the process that runs the
  // program gets one: `ken run` starts it as a second `ken`.
  char parent[64], name[4] = "";
  snprintf(parent, sizeof parent, "/proc/%d/comm", (int)getppid());
  FILE *file = fopen(parent, "r");
  if (!file || !fgets(name, sizeof name, file) || fclose(file)) return;
  if (strcmp(name, "ken") || !getenv("STATED_ROOT")) return;
  if (ask(AT_FDCWD, "/", 0, STATX_ALL, &root)) _exit(99);
  struct sock_filter filter[] = {
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_statx, 0, 2),
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[5])),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, OURS, 0, 1),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_TRAP),
  };
  struct sock_fprog program = {sizeof filter / sizeof *filter, filter};
  struct sigaction action = {.sa_sigaction = on_call, .sa_flags = SA_SIGINFO};
  if (sigaction(SIGSYS, &action, 0) || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) ||
      prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program))
    _exit(99);
}
"#;
