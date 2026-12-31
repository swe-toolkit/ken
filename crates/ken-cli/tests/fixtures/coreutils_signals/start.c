// Stands before the C library in a `ken run`. A start of a program says so with the file `seen`,
// and waits until the file `HELD` is there. `NO_SET` leaves no room for a readiness set. Once the
// file `STREAM` is there, a process that has claimed HUP gets one from itself before each wait.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <spawn.h>
#include <stdlib.h>
#include <sys/epoll.h>
#include <unistd.h>

typedef int start(pid_t *, const char *, const posix_spawn_file_actions_t *,
                  const posix_spawnattr_t *, char *const[], char *const[]);

int posix_spawn(pid_t *child, const char *path, const posix_spawn_file_actions_t *actions,
                const posix_spawnattr_t *attributes, char *const arguments[],
                char *const environment[]) {
  const char *held = getenv("HELD");
  if (held) {
    close(open("seen", O_CREAT | O_WRONLY | O_CLOEXEC, 0600));
    while (access(held, F_OK)) usleep(2000);
  }
  start *real = (start *)dlsym(RTLD_NEXT, "posix_spawn");
  return real(child, path, actions, attributes, arguments, environment);
}

int epoll_create1(int flags) {
  if (getenv("NO_SET")) {
    errno = EMFILE;
    return -1;
  }
  int (*real)(int) = (int (*)(int))dlsym(RTLD_NEXT, "epoll_create1");
  return real(flags);
}

int epoll_wait(int set, struct epoll_event *events, int most, int timeout) {
  const char *stream = getenv("STREAM");
  sigset_t blocked;
  if (stream && !access(stream, F_OK) && !pthread_sigmask(SIG_SETMASK, NULL, &blocked) &&
      sigismember(&blocked, SIGHUP) == 1)
    kill(getpid(), SIGHUP);
  typedef int wait_for(int, struct epoll_event *, int, int);
  wait_for *real = (wait_for *)dlsym(RTLD_NEXT, "epoll_wait");
  return real(set, events, most, timeout);
}
