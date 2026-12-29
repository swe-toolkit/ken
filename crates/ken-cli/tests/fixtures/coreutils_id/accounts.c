/* The accounts for the tests of `id`, and what the process is. This library stands before
   the C library, for GNU `id` when `gnu.txt` was recorded and for the tool in the test, so
   that no answer comes from the machine.

   ACCOUNTS_PROCESS  the real and the effective user, the real and the effective group, and
                     the further groups of the process
   ACCOUNTS_BROKEN   a letter for each kind of call that fails with EIO: `u` for users, `g`
                     for groups, `l` for the groups of the process */
#define _GNU_SOURCE
#include <errno.h>
#include <grp.h>
#include <pwd.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

/* A user is found by both spellings of the name. `groups` has the own group first and ends
   with NONE. Without it a user has a hundred more. */
#define NONE 77777
struct user { const char *asked, *name; unsigned number, group; unsigned groups[8]; };
static const struct user users[] = {
    {"root", "root", 0, 0, {0, NONE}},
    {"toor", "toor", 0, 27, {27, 998, NONE}},
    {"ann", "ann", 1000, 1000, {1000, 27, 998, 100, NONE}},
    {"bob", "bob", 1001, 100, {100, 5555, 27, NONE}},
    {"cyd", "cyd", 1002, 4999, {4999, NONE}},
    {"dee", "dee", 2007, 100, {100, NONE}},
    {"2007", "2007", 3000, 100, {100, 998, NONE}},
    {"+2007", "+2007", 3001, 100, {100, NONE}},
    {"-1", "-1", 3002, 100, {100, NONE}},
    {"Eve", "eve", 3003, 100, {100, NONE}},
    {"o'neil \xff\n", "o'neil \xff\n", 3004, 3004, {3004, NONE}},
    {"twice", "twice", 3005, 100, {100, 998, 100, 998, 998, 27, 27, NONE}},
    {"many", "many", 3006, 100, {0}},
    {"last", "last", 4294967295u, 4294967295u, {4294967295u, NONE}},
    {0}};
struct group_line { const char *name; unsigned number; };
static const struct group_line groups[] = {
    {"root", 0},   {"sudo", 27},     {"users", 100},   {"docker", 998}, {"whale", 998},
    {"ann", 1000}, {"o'neil \xff\n", 3004}, {"last", 4294967295u}, {0}};

static int is_broken(char kind) {
  const char *kinds = getenv("ACCOUNTS_BROKEN");
  return kinds && strchr(kinds, kind);
}

static int find_user(const char *name, unsigned number, struct passwd *record, char *buffer,
                     size_t length, struct passwd **result) {
  *result = 0;
  if (is_broken('u') || (name ? !strcmp(name, "broken") : number == 6666)) return EIO;
  for (const struct user *one = users; one->asked; one++) {
    if (name ? strcmp(one->asked, name) && strcmp(one->name, name) : one->number != number) continue;
    if (strlen(one->name) >= length) return ERANGE;
    memset(record, 0, sizeof *record);
    record->pw_name = strcpy(buffer, one->name);
    record->pw_uid = one->number;
    record->pw_gid = one->group;
    *result = record;
    break;
  }
  return 0;
}

static int find_group(unsigned number, struct group *record, char *buffer, size_t length,
                      struct group **result) {
  *result = 0;
  if (is_broken('g') || number == 6666) return EIO;
  for (const struct group_line *one = groups; one->name; one++) {
    if (one->number != number) continue;
    if (strlen(one->name) >= length) return ERANGE;
    memset(record, 0, sizeof *record);
    record->gr_name = strcpy(buffer, one->name);
    record->gr_gid = number;
    *result = record;
    break;
  }
  return 0;
}

int getpwuid_r(uid_t n, struct passwd *r, char *b, size_t l, struct passwd **out) {
  return find_user(0, n, r, b, l, out);
}
int getpwnam_r(const char *n, struct passwd *r, char *b, size_t l, struct passwd **out) {
  return find_user(n, 0, r, b, l, out);
}
int getgrgid_r(gid_t n, struct group *r, char *b, size_t l, struct group **out) {
  return find_group(n, r, b, l, out);
}

/* The three that GNU `id` calls. */
struct passwd *getpwuid(uid_t number) {
  static struct passwd record, *result;
  static char text[100];
  int status = find_user(0, number, &record, text, sizeof text, &result);
  errno = status;
  return result;
}
struct passwd *getpwnam(const char *name) {
  static struct passwd record, *result;
  static char text[100];
  int status = find_user(name, 0, &record, text, sizeof text, &result);
  errno = status;
  return result;
}
struct group *getgrgid(gid_t number) {
  static struct group record, *result;
  static char text[100];
  int status = find_group(number, &record, text, sizeof text, &result);
  errno = status;
  return result;
}

/* As the C library does: the given group first, and then the others that the user is in,
   without the given one. */
int getgrouplist(const char *name, gid_t given, gid_t *list, int *count) {
  int room = *count, all = 1;
  const struct user *one = users;
  if (room > 0) list[0] = given;
  while (one->asked && strcmp(one->name, name)) one++;
  if (one->asked && one->groups[1] == 0) {
    for (; all < 101; all++)
      if (all < room) list[all] = 9000 - all;
  } else if (one->asked) {
    for (const unsigned *group = one->groups + 1; *group != NONE; group++) {
      if (*group == given) continue;
      if (all < room) list[all] = *group;
      all++;
    }
  }
  *count = all;
  return all > room ? -1 : all;
}

/* The numbers of the process, one after the other. */
static int process_numbers(unsigned *numbers, int room) {
  const char *text = getenv("ACCOUNTS_PROCESS");
  int count = 0;
  while (text && *text) {
    char *end;
    unsigned long number = strtoul(text, &end, 10);
    if (end == text) break;
    if (count < room) numbers[count] = number;
    count++;
    text = *end ? end + 1 : end;
  }
  return count;
}

static unsigned process_number(int which) {
  unsigned numbers[4] = {0};
  process_numbers(numbers, 4);
  return numbers[which];
}
uid_t getuid(void) { return process_number(0); }
uid_t geteuid(void) { return process_number(1); }
gid_t getgid(void) { return process_number(2); }
gid_t getegid(void) { return process_number(3); }

static int three(int first, unsigned *real, unsigned *effective, unsigned *saved) {
  *real = process_number(first);
  *effective = *saved = process_number(first + 1);
  return 0;
}
int getresuid(uid_t *real, uid_t *effective, uid_t *saved) {
  return three(0, real, effective, saved);
}
int getresgid(gid_t *real, gid_t *effective, gid_t *saved) {
  return three(2, real, effective, saved);
}

int getgroups(int room, gid_t *list) {
  static unsigned numbers[70000];
  if (is_broken('l')) return errno = EIO, -1;
  int count = process_numbers(numbers, 70000) - 4;
  if (count < 0) count = 0;
  if (!room) return count;
  if (count > room) return errno = EINVAL, -1;
  memcpy(list, numbers + 4, count * sizeof *list);
  return count;
}
