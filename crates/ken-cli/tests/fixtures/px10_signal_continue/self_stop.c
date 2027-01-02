// px10-self-stop-then-exit: says that it stops, stops itself, and ends with 0 once it goes on.
#include <signal.h>
#include <unistd.h>

int main(void) {
    static const char ready[] = "stopped-ready\n";
    if (write(1, ready, sizeof ready - 1) != sizeof ready - 1) return 1;
    return raise(SIGSTOP);
}
