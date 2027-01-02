// px10-running-continue-observer: says so for each SIGCONT, until its standard input ends.
#include <errno.h>
#include <signal.h>
#include <unistd.h>

static void seen(int signal) {
    static const char text[] = "continue-seen\n";
    int before = errno;
    (void)signal;
    if (write(1, text, sizeof text - 1) != sizeof text - 1) _exit(1);
    errno = before;
}

int main(void) {
    static const char ready[] = "continue-ready\n";
    struct sigaction action = {0};
    action.sa_handler = seen;
    if (sigaction(SIGCONT, &action, 0) != 0) return 1;
    if (write(1, ready, sizeof ready - 1) != sizeof ready - 1) return 1;
    char octet;
    for (;;) {
        ssize_t got = read(0, &octet, 1);
        if (got == 0) return 0;
        if (got < 0 && errno != EINTR) return 1;
    }
}
