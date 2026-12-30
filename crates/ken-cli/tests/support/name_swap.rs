//! Another process that changes names, at an exact point of a run: C functions
//! for a library that is loaded before all others (`LD_PRELOAD`). A seccomp
//! filter hands each `openat`, `fchmodat`, `utimensat` and `fchownat` of the
//! program to a handler, which makes the call itself and can act right before and
//! right after it.

/// The C text, with `before` and `after` as the statements at those points. They
/// have `call`, `path` and `flags`, the conditions `opens`, `gives_mode`,
/// `sets_times`, where `times` holds the two times, and `sets_owner`, where `owner`
/// and `group` are the two numbers, and `swap`, which exchanges two names in the
/// working directory. If `before` sets `answer` to an errno, the program gets that
/// and the call is not made.
pub fn functions(before: &str, after: &str) -> String {
    FUNCTIONS.replace("BEFORE", before).replace("AFTER", after)
}

const FUNCTIONS: &str = r#"
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <signal.h>
#include <stddef.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <time.h>
#include <ucontext.h>

// Marks the handler's own calls in the argument that none of these calls has.
#define OURS 0x53574150

static void swap(const char *one, const char *other) {
  syscall(SYS_renameat2, AT_FDCWD, one, AT_FDCWD, other, 2 /* RENAME_EXCHANGE */);
}

// Whether the call opens `name` to read or write it, with these access flags.
#define opens(name, access)                                                    \
  (call == SYS_openat && !(flags & O_PATH) && (flags & O_ACCMODE) == (access) && \
   strcmp(path, name) == 0)
#define gives_mode (call == SYS_fchmodat)
#define sets_times (call == SYS_utimensat)
#define sets_owner (call == SYS_fchownat)

static int answer;
static const struct timespec *times;
static unsigned owner, group;

static void before(long call, const char *path, int flags) { BEFORE }
static void after(long call, const char *path, int flags) { AFTER }

static void on_call(int signal, siginfo_t *info, void *context) {
  int saved = errno;
  greg_t *registers = ((ucontext_t *)context)->uc_mcontext.gregs;
  long call = info->si_syscall;
  const char *path = (const char *)registers[REG_RSI];
  int flags = call == SYS_openat ? registers[REG_RDX]
              : sets_owner       ? registers[REG_R8]
                                 : 0;
  answer = 0;
  times = call == SYS_utimensat ? (const struct timespec *)registers[REG_RDX] : 0;
  owner = sets_owner ? registers[REG_RDX] : 0;
  group = sets_owner ? registers[REG_R10] : 0;
  before(call, path, flags);
  long result = -answer;
  if (!answer) {
    result = syscall(call, registers[REG_RDI], path, registers[REG_RDX],
                     registers[REG_R10], registers[REG_R8], (long)OURS);
    if (result < 0) result = -errno;
  }
  after(call, path, flags);
  registers[REG_RAX] = result;
  errno = saved;
}

__attribute__((constructor)) static void start(void) {
  // A filter outlives an `exec` and the handler does not. So only the process
  // that runs the program gets one: `ken run` starts it as a second `ken`.
  char parent[64], name[4] = "";
  snprintf(parent, sizeof parent, "/proc/%d/comm", (int)getppid());
  FILE *file = fopen(parent, "r");
  if (!file || !fgets(name, sizeof name, file) || fclose(file)) return;
  if (strcmp(name, "ken") || strncmp(program_invocation_short_name, "ken", 3)) return;
  struct sock_filter filter[] = {
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_openat, 3, 0),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_fchmodat, 2, 0),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_utimensat, 1, 0),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_fchownat, 0, 2),
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[5])),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, OURS, 0, 1),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_TRAP),
  };
  struct sock_fprog program = {sizeof filter / sizeof *filter, filter};
  struct sigaction action = {.sa_sigaction = on_call, .sa_flags = SA_SIGINFO};
  if (sigaction(SIGSYS, &action, 0) || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) ||
      prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program)) {
    perror("name_swap");
    _exit(99);
  }
}
"#;
