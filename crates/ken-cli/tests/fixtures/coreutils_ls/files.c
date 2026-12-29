/* What the system says about the files, the time and the accounts, for the tests of `ls`. This
   library stands before the C library, for GNU `ls` when the fixture was recorded and for the
   tool in the test. So owners, times, inode numbers and blocks are those that a row states.

   STATED_FILES   a file of `struct stated`, one for each entry that is not to be described
                  as it is
   STATED_NOW     the time of the clock, in nanoseconds
   STATED_LOG     a file that gets a line for each request for an account
   STATED_FAULT   the number of the read of a directory that fails with EIO

   Ken's host calls `statx` without the C library. So a filter turns the two calls of
   interest into a signal, whoever makes them, and the handler makes the call and changes the
   answer. The number in the unused sixth argument tells the filter to let that call through. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <linux/stat.h>
#include <pwd.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>

#define PASS 0x5ca1ab1eul

#if defined(__x86_64__)
#define ARCH AUDIT_ARCH_X86_64
#define ARGUMENT(context, n) \
  ((context)->uc_mcontext.gregs[(int[]){REG_RDI, REG_RSI, REG_RDX, REG_R10, REG_R8}[n]])
#define RESULT(context) ((context)->uc_mcontext.gregs[REG_RAX])
#elif defined(__aarch64__)
#define ARCH AUDIT_ARCH_AARCH64
#define ARGUMENT(context, n) ((context)->uc_mcontext.regs[n])
#define RESULT(context) ((context)->uc_mcontext.regs[0])
#endif

struct stated {
  /* The inode number that the entry has, and then what is stated. */
  unsigned long file, gone, inode, mode, owner, group, links, size, blocks, major, minor;
  long times[4][2]; /* read, written, changed, made; seconds, or LONG_MIN for none, and more */
};

static void state(struct statx *answer, long *result) {
  const char *path = getenv("STATED_FILES");
  int file = path ? open(path, O_RDONLY | O_CLOEXEC) : -1;
  if (file < 0) return;
  long size = lseek(file, 0, SEEK_END);
  struct stated *all = size > 0 ? mmap(0, size, PROT_READ, MAP_PRIVATE, file, 0) : MAP_FAILED;
  close(file);
  if (all == MAP_FAILED) return;
  for (struct stated *one = all; one < all + size / sizeof *all; one++) {
    if (one->file != answer->stx_ino) continue;
    if (one->gone) *result = -ENOENT;
    answer->stx_ino = one->inode;
    answer->stx_mode = one->mode;
    answer->stx_uid = one->owner;
    answer->stx_gid = one->group;
    answer->stx_nlink = one->links;
    answer->stx_size = one->size;
    answer->stx_blocks = one->blocks;
    answer->stx_rdev_major = one->major;
    answer->stx_rdev_minor = one->minor;
    struct statx_timestamp *times[] = {&answer->stx_atime, &answer->stx_mtime, &answer->stx_ctime,
                                       &answer->stx_btime};
    for (int i = 0; i < 4; i++) {
      times[i]->tv_sec = one->times[i][0];
      times[i]->tv_nsec = one->times[i][1];
    }
    if (one->times[3][1] < 0) {
      answer->stx_mask &= ~STATX_BTIME;
      memset(&answer->stx_btime, 0, sizeof answer->stx_btime);
    }
    break;
  }
  munmap(all, size);
}

static void trapped(int signal, siginfo_t *what, void *context_) {
  ucontext_t *context = context_;
  int saved = errno;
  long a[5];
  for (int i = 0; i < 5; i++) a[i] = ARGUMENT(context, i);
  long result = syscall(what->si_syscall, a[0], a[1], a[2], a[3], a[4], PASS);
  if (result < 0) result = -errno;
  if (what->si_syscall == SYS_statx && result == 0) state((struct statx *)a[4], &result);
  if (what->si_syscall == SYS_getdents64) {
    static int reads;
    const char *fault = getenv("STATED_FAULT");
    if (fault && ++reads == atoi(fault)) result = -EIO;
  }
  RESULT(context) = result;
  errno = saved;
}

__attribute__((constructor)) static void begin(void) {
  struct sock_filter filter[] = {
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, arch)),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, ARCH, 0, 5),
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_statx, 1, 0),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_getdents64, 0, 2),
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[5])),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, PASS, 0, 1),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_TRAP),
  };
  struct sock_fprog program = {sizeof filter / sizeof *filter, filter};
  struct sigaction action = {.sa_sigaction = trapped,
                             .sa_flags = SA_SIGINFO | SA_NODEFER | SA_ONSTACK};
  if (sigaction(SIGSYS, &action, 0) || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) ||
      prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program)) {
    perror("files.c");
    _exit(99);
  }
}

int clock_gettime(clockid_t which, struct timespec *time) {
  const char *now = getenv("STATED_NOW");
  if (which != CLOCK_REALTIME || !now) return syscall(SYS_clock_gettime, which, time);
  long nanoseconds = atol(now);
  time->tv_sec = nanoseconds / 1000000000;
  time->tv_nsec = nanoseconds % 1000000000;
  return 0;
}

static void note(const char *kind, unsigned number) {
  const char *path = getenv("STATED_LOG");
  FILE *log = path ? fopen(path, "a") : 0;
  if (!log) return;
  fprintf(log, "%s %u\n", kind, number);
  fclose(log);
}

/* The accounts themselves are those of `accounts.c`, which comes next. */
#define NEXT(name) ((__typeof__(&name))dlsym(RTLD_NEXT, #name))
int getpwuid_r(uid_t number, struct passwd *record, char *text, size_t size, struct passwd **out) {
  note("user", number);
  return NEXT(getpwuid_r)(number, record, text, size, out);
}
int getgrgid_r(gid_t number, struct group *record, char *text, size_t size, struct group **out) {
  note("group", number);
  return NEXT(getgrgid_r)(number, record, text, size, out);
}
struct passwd *getpwuid(uid_t number) {
  note("user", number);
  return NEXT(getpwuid)(number);
}
struct group *getgrgid(gid_t number) {
  note("group", number);
  return NEXT(getgrgid)(number);
}
