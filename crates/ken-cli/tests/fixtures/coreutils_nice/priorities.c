/* Stands before the C library, and states what the system answers about the niceness.
 * GET: a number, or `e` and an errno. SET: an errno, or 0 for a change that is taken. */
#include <errno.h>
#include <stdlib.h>
#include <sys/resource.h>

int getpriority(__priority_which_t which, id_t who) {
  const char *answer = getenv("GET");
  (void)which, (void)who;
  if (!answer) abort();
  if (*answer != 'e') return atoi(answer);
  errno = atoi(answer + 1);
  return -1;
}

int setpriority(__priority_which_t which, id_t who, int niceness) {
  const char *answer = getenv("SET");
  (void)which, (void)who, (void)niceness;
  if (!answer) abort();
  errno = atoi(answer);
  return errno ? -1 : 0;
}
