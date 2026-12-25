/* close(2) of a file whose path ends in the text of FAIL_CLOSE reports EIO.
   The program closes with a direct system call, so a seccomp filter traps it;
   the handler closes with close_range(2), which the filter lets through. */
#define _GNU_SOURCE
#include <errno.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <ucontext.h>
#include <unistd.h>
static char suffix[256];
static void on_close(int signal, siginfo_t *info, void *context) {
  greg_t *registers = ((ucontext_t *)context)->uc_mcontext.gregs;
  int fd = (int)registers[REG_RDI], kept = errno;
  char link[64], path[4096];
  (void)signal, (void)info;
  snprintf(link, sizeof link, "/proc/self/fd/%d", fd);
  ssize_t length = readlink(link, path, sizeof path);
  size_t wanted = strlen(suffix);
  int fails = length >= (ssize_t)wanted &&
              !memcmp(path + length - wanted, suffix, wanted);
  long closed = length < 0 ? -EBADF
                : syscall(SYS_close_range, fd, fd, 0) ? -errno : 0;
  registers[REG_RAX] = fails ? -EIO : closed;
  errno = kept;
}
__attribute__((constructor)) static void fail_close(void) {
  struct sock_filter code[] = {
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_close, 0, 1),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_TRAP),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW)};
  struct sock_fprog program = {sizeof code / sizeof code[0], code};
  /* No SA_ONSTACK: a Rust thread's signal stack can be 8 KiB, which `path`,
     snprintf and a large saved CPU state overrun. The thread's own has room. */
  struct sigaction action = {.sa_sigaction = on_close,
                             .sa_flags = SA_SIGINFO | SA_NODEFER};
  const char *named = getenv("FAIL_CLOSE");
  /* `ken` runs its work in a second process, and a filter outlives an exec
     while its handler does not. So the first process is left alone. */
  const char *worker = getenv("FAIL_CLOSE_WORKER");
  if (worker && !getenv(worker)) return;
  if (!named || strlen(named) >= sizeof suffix) _exit(126);
  strcpy(suffix, named);
  if (sigaction(SIGSYS, &action, 0) ||
      prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) ||
      prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program))
    _exit(126);
}
