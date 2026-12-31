/* The accounts, and the owner and the group of each file, for the tests of `chown`, `chgrp`,
   `cp` and `install`. This library stands before the C library, for GNU's tools when the
   answers were recorded and for ours in the test. So no answer depends on the user of the
   test, and a file can go to anyone.

   A seccomp filter hands each call that sets or reads an owner to a handler. The handler
   knows the owners by device and inode number, and decides as Linux does whether the user may
   change them. If so, it makes the real call with both numbers left. That call clears the
   bits of the mode, and no file really changes hands. A mode and times are set by the real
   call, if the file is the user's own.

   OWNERS_STATED  a file with a line for each thing that is not as usual:
                    owner DEVICE INODE USER GROUP   who has this file. Without such a line it
                                                    is a new one, and belongs to who asks
                    as USER                         who asks, not 1000. 0 is the user 1000 with
                                                    the right to change any file, as a process
                                                    with `CAP_CHOWN` has it
                    as root                         root asks
                    fails ERRNO                     what every change gives
                    root                            `/` is the working directory
                    broken                          no account can be looked up
   OWNERS_LOG     gets a line for each change that is asked for. For an owner it has DEVICE
                  INODE USER GROUP, the errno and the mode before. 4294967295 leaves a number
                  as it is. For a mode it has `mode` DEVICE INODE MODE, the errno and the mode
                  before. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <pwd.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/sysmacros.h>
#include <ucontext.h>
#include <unistd.h>

struct account { const char *name; unsigned number, group; };
static const struct account users[] = {
    {"root", 0, 0},      {"node", 1000, 1000}, {"ann", 1001, 996}, {"a.b", 1002, 999},
    {"1003", 1004, 996}, {"o'x \n", 1005, 5555}, {0}};
static const struct account groups[] = {
    {"root", 0, 0},      {"node", 1000, 0},    {"python", 996, 0}, {"npm", 999, 0},
    {"997", 998, 0},     {"b.c", 995, 0},      {"o'x \n", 1005, 0}, {0}};
/* The groups of the user 1000. */
static const unsigned own_groups[] = {1000, 994, 995, 996, 997, 998, 999};

#define LEFT 4294967295u
/* `fchmodat2`. */
#define CALL_FCHMODAT2 452
#define LENGTH(list) (sizeof(list) / sizeof *(list))

struct owner { unsigned long long device, inode; unsigned user, group; };
static struct owner owners[1000];
static int known, fails, root_is_here, broken, log_file = -1;
static unsigned asker = 1000, asker_group = 1000, may_do_all;

/* Accounts. */

static const struct account *find(const struct account *list, const char *name, unsigned number) {
  for (; list->name; list++)
    if (name ? !strcmp(list->name, name) : list->number == number) return list;
  return 0;
}

static int user(const char *name, unsigned number, struct passwd *record, char *text,
                size_t length, struct passwd **result) {
  *result = 0;
  if (broken) return EIO;
  const struct account *found = find(users, name, number);
  if (!found) return 0;
  if (strlen(found->name) >= length) return ERANGE;
  memset(record, 0, sizeof *record);
  record->pw_name = strcpy(text, found->name);
  record->pw_uid = found->number;
  record->pw_gid = found->group;
  *result = record;
  return 0;
}

static int group(const char *name, unsigned number, struct group *record, char *text,
                 size_t length, struct group **result) {
  *result = 0;
  if (broken) return EIO;
  const struct account *found = find(groups, name, number);
  if (!found) return 0;
  if (strlen(found->name) >= length) return ERANGE;
  memset(record, 0, sizeof *record);
  record->gr_name = strcpy(text, found->name);
  record->gr_gid = found->number;
  *result = record;
  return 0;
}

int getpwnam_r(const char *n, struct passwd *r, char *b, size_t l, struct passwd **out) {
  return user(n, 0, r, b, l, out);
}
int getpwuid_r(uid_t n, struct passwd *r, char *b, size_t l, struct passwd **out) {
  return user(0, n, r, b, l, out);
}
int getgrnam_r(const char *n, struct group *r, char *b, size_t l, struct group **out) {
  return group(n, 0, r, b, l, out);
}
int getgrgid_r(gid_t n, struct group *r, char *b, size_t l, struct group **out) {
  return group(0, n, r, b, l, out);
}

/* The four that GNU's tools call. */
static struct passwd one_user;
static struct group one_group;
static char user_text[100], group_text[100];
struct passwd *getpwnam(const char *name) {
  struct passwd *result;
  errno = user(name, 0, &one_user, user_text, sizeof user_text, &result);
  return result;
}
struct passwd *getpwuid(uid_t number) {
  struct passwd *result;
  errno = user(0, number, &one_user, user_text, sizeof user_text, &result);
  return result;
}
struct group *getgrnam(const char *name) {
  struct group *result;
  errno = group(name, 0, &one_group, group_text, sizeof group_text, &result);
  return result;
}
struct group *getgrgid(gid_t number) {
  struct group *result;
  errno = group(0, number, &one_group, group_text, sizeof group_text, &result);
  return result;
}

/* Owners. */

static struct owner *owner_of(unsigned long long device, unsigned long long inode) {
  for (int at = 0; at < known; at++)
    if (owners[at].device == device && owners[at].inode == inode) return &owners[at];
  if (known == LENGTH(owners)) abort();
  owners[known] = (struct owner){device, inode, asker, asker_group};
  return &owners[known++];
}

/* Marks the handler's own calls in the argument that none of these calls has. */
#define OURS 0x4f574e53
#define ask(call, one, two, three, four, five) \
  syscall(call, (long)(one), (long)(two), (long)(three), (long)(four), (long)(five), (long)OURS)

static int in_group(unsigned number) {
  for (size_t at = 0; at < LENGTH(own_groups); at++)
    if (own_groups[at] == number) return 1;
  return 0;
}

static int may_change(const struct owner *file, unsigned to_user, unsigned to_group) {
  if (may_do_all) return 1;
  int is_own = file->user == asker;
  return (to_user == LEFT || (is_own && to_user == file->user)) &&
         (to_group == LEFT || (is_own && (to_group == file->group || in_group(to_group))));
}

static void note(const char *what, const struct owner *file, unsigned one, long other,
                 long error, unsigned mode) {
  char line[200], second[30] = "";
  if (other >= 0) snprintf(second, sizeof second, " %ld", other);
  int length = snprintf(line, sizeof line, "%s%llu %llu %u%s %ld %u\n", what, file->device,
                        file->inode, one, second, error, mode & 07777);
  if (write(log_file, line, length) != length) abort();
}

/* Makes the call of this process, for a mode or for times, unless the file is another's.
   `path` is 0 for the open file `folder`, and `mode` is below 0 for times. */
static long touch(int call, const greg_t *has, int folder, const char *path, int flags,
                  long mode) {
  struct stat seen;
  if (ask(SYS_newfstatat, folder, path ? path : "", &seen,
          path ? flags & AT_SYMLINK_NOFOLLOW : AT_EMPTY_PATH, 0) < 0)
    return -errno;
  struct owner *file = owner_of(seen.st_dev, seen.st_ino);
  long answer = !may_do_all && file->user != asker ? -EPERM : 0;
  if (!answer && ask(call, has[REG_RDI], has[REG_RSI], has[REG_RDX], has[REG_R10],
                     has[REG_R8]) < 0)
    answer = -errno;
  if (mode >= 0) note("mode ", file, mode & 07777, -1, -answer, seen.st_mode);
  return answer;
}

/* Gives 0, or an errno below 0. */
static long change(int folder, const char *path, unsigned to_user, unsigned to_group, int flags) {
  struct stat seen;
  if (ask(SYS_newfstatat, folder, path, &seen, flags, 0) < 0) return -errno;
  struct owner *file = owner_of(seen.st_dev, seen.st_ino);
  long answer = fails ? -fails : may_change(file, to_user, to_group) ? 0 : -EPERM;
  if (!answer && ask(SYS_fchownat, folder, path, LEFT, LEFT, flags) < 0) answer = -errno;
  note("", file, to_user, to_group, -answer, seen.st_mode);
  if (!answer && to_user != LEFT) file->user = to_user;
  if (!answer && to_group != LEFT) file->group = to_group;
  return answer;
}

/* Our tools hold `/` open and ask about that. */
static struct statx root;

static int is_root(const struct statx *seen) {
  return root_is_here && seen->stx_ino == root.stx_ino &&
         seen->stx_dev_major == root.stx_dev_major && seen->stx_dev_minor == root.stx_dev_minor;
}

static const char *place(const char *path) {
  return root_is_here && path && !strcmp(path, "/") ? "." : path;
}

static void on_call(int signal, siginfo_t *info, void *context) {
  int saved = errno;
  greg_t *has = ((ucontext_t *)context)->uc_mcontext.gregs;
  long one = has[REG_RDI], two = has[REG_RSI], three = has[REG_RDX], four = has[REG_R10],
       five = has[REG_R8], result = 0;
  switch (info->si_syscall) {
  case SYS_chown: result = change(AT_FDCWD, (char *)one, two, three, 0); break;
  case SYS_lchown:
    result = change(AT_FDCWD, (char *)one, two, three, AT_SYMLINK_NOFOLLOW);
    break;
  case SYS_fchown: result = change(one, "", two, three, AT_EMPTY_PATH); break;
  case SYS_fchownat: result = change(one, (char *)two, three, four, five); break;
  case SYS_chmod: result = touch(SYS_chmod, has, AT_FDCWD, (char *)one, 0, two); break;
  case SYS_fchmod: result = touch(SYS_fchmod, has, one, 0, 0, two); break;
  case SYS_fchmodat: result = touch(SYS_fchmodat, has, one, (char *)two, 0, three); break;
  case CALL_FCHMODAT2:
    result = touch(CALL_FCHMODAT2, has, one, (char *)two, four, three);
    break;
  case SYS_utimensat: result = touch(SYS_utimensat, has, one, (char *)two, four, -1); break;
  /* An access control list, with which GNU's tools set some modes. */
  case SYS_fsetxattr: result = touch(SYS_fsetxattr, has, one, 0, 0, -1); break;
  case SYS_setxattr: result = touch(SYS_setxattr, has, AT_FDCWD, (char *)one, 0, -1); break;
  case SYS_getuid:
  case SYS_geteuid: result = asker; break;
  case SYS_getgid:
  case SYS_getegid: result = asker_group; break;
  case SYS_getresuid: *(uid_t *)one = *(uid_t *)two = *(uid_t *)three = asker; break;
  case SYS_getresgid: *(gid_t *)one = *(gid_t *)two = *(gid_t *)three = asker_group; break;
  case SYS_statx: {
    struct statx *seen = (struct statx *)five;
    result = ask(SYS_statx, one, place((char *)two), three, four, five);
    if (!result && is_root(seen))
      result = ask(SYS_statx, AT_FDCWD, ".", 0, four, five);
    if (result < 0) { result = -errno; break; }
    struct owner *file =
        owner_of(makedev(seen->stx_dev_major, seen->stx_dev_minor), seen->stx_ino);
    seen->stx_uid = file->user;
    seen->stx_gid = file->group;
    break;
  }
  default: { /* newfstatat and fstat */
    int by_path = info->si_syscall == SYS_newfstatat;
    struct stat *seen = (struct stat *)(by_path ? three : two);
    result = by_path ? ask(SYS_newfstatat, one, place((char *)two), three, four, 0)
                     : ask(SYS_fstat, one, two, 0, 0, 0);
    if (result < 0) { result = -errno; break; }
    struct owner *file = owner_of(seen->st_dev, seen->st_ino);
    seen->st_uid = file->user;
    seen->st_gid = file->group;
  }
  }
  has[REG_RAX] = result;
  errno = saved;
}

static void read_stated(const char *name) {
  FILE *file = fopen(name, "r");
  char line[200];
  if (!file) return;
  while (fgets(line, sizeof line, file)) {
    struct owner one;
    if (sscanf(line, "owner %llu %llu %u %u", &one.device, &one.inode, &one.user, &one.group) == 4)
      *owner_of(one.device, one.inode) = one;
    else if (!strcmp(line, "as root\n")) asker = asker_group = 0, may_do_all = 1;
    else if (sscanf(line, "as %u", &asker) == 1) {
      may_do_all = !asker;
      if (may_do_all) asker = 1000;
      const struct account *found = find(users, 0, asker);
      asker_group = found ? found->group : asker;
    } else if (sscanf(line, "fails %d", &fails) == 1) continue;
    else if (!strcmp(line, "root\n")) root_is_here = 1;
    else if (!strcmp(line, "broken\n")) broken = 1;
    else abort();
  }
  fclose(file);
}

/* From here on the owners of this process are the stated ones. The test calls this in the
   child process that runs the program. */
void start_owners(const char *stated, const char *log) {
  read_stated(stated);
  if (ask(SYS_statx, AT_FDCWD, "/", 0, STATX_ALL, &root) < 0) _exit(99);
  int opened = open(log, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0600);
  log_file = fcntl(opened, F_DUPFD_CLOEXEC, 500);
  close(opened);
  static const int trapped[] = {
      SYS_statx,      SYS_newfstatat, SYS_fstat,     SYS_fchownat,  SYS_fchown,
      SYS_lchown,     SYS_chown,      SYS_chmod,     SYS_fchmod,    SYS_fchmodat,
      CALL_FCHMODAT2, SYS_utimensat,  SYS_setxattr,  SYS_fsetxattr, SYS_getuid,
      SYS_geteuid,    SYS_getgid,     SYS_getegid,   SYS_getresuid, SYS_getresgid};
  enum { CALLS = LENGTH(trapped) };
  struct sock_filter filter[CALLS + 6] = {
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr))};
  for (int at = 0; at < CALLS; at++)
    filter[at + 1] = (struct sock_filter)BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, trapped[at],
                                                  CALLS - at, 0);
  const struct sock_filter end[] = {
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
      BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[5])),
      BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, OURS, 0, 1),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
      BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_TRAP),
  };
  memcpy(filter + CALLS + 1, end, sizeof end);
  struct sock_fprog program = {LENGTH(filter), filter};
  struct sigaction action = {.sa_sigaction = on_call, .sa_flags = SA_SIGINFO};
  if (log_file < 0 || sigaction(SIGSYS, &action, 0) || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) ||
      prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program)) {
    perror("owners");
    _exit(99);
  }
}

/* GNU's tools have the owners from their start. */
__attribute__((constructor)) static void start(void) {
  const char *stated = getenv("OWNERS_STATED"), *log = getenv("OWNERS_LOG");
  if (stated && log) start_owners(stated, log);
}
