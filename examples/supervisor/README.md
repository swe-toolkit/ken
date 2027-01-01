# Process supervisor

This Linux example starts children from a plan, restarts failed children up to
their budgets, and reaps them. The program interprets actions from
[`Capability.Process.Supervisor`](../../catalog/packages/Capability/Process/Supervisor.ken.md),
which proves the restart bound, no spawning after a stop request, exit only
when no slot is live, and that every spawn index is in the plan.

## Run

```sh
ken run examples/supervisor/supervisor.ken -- \
  never /bin/sleep sleep 5 -- restart 2 /bin/false false
```

Separate child groups with `--`. Each group is `never PROG ARGV0 ARGS...`
or `restart N PROG ARGV0 ARGS...`, where `N` is a nonempty decimal restart
budget after the initial launch. Give the executable path explicitly; there
is no PATH search. `ARGV0` is passed as the child's first argument. The
reserved separator cannot appear in a child's arguments. An empty plan exits
successfully. A malformed plan or more than 65,534 children exits 2.

A nonzero exit, a signal exit, or a spawn or wait error counts as failure.
A successful exit always retires the slot. Child streams default to null. The
program prints `supervising` after the start actions and before the first wait
for a nonempty plan. Send SIGTERM or SIGINT to the `ken run` **PID**, not its
process group. The program stops restarting, sends SIGTERM to the live
children and reaps them before releasing the signal claim. Normal settlement
exits 0; a failed bracket exits 70.

## Limits

- No escalation: a child that ignores SIGTERM can keep shutdown waiting.
- A process-group signal can reach both the worker and the CLI parent. The
  forwarded copy can arrive after claim release restores the program mask, so
  exit 0 is not guaranteed for group delivery.
- Spurious wakes spend fuel. Ctrl-Z and `fg` don't: the supervisor is stopped
  with its children and goes on with them, however often. The initial fuel is
  twice the sum of each plan entry's restart bound plus one, then two more.
  Exhaustion requests shutdown through the same transition function and returns
  through bracket settlement.
- The example also builds with `ken native-build`, and the executable takes the
  same arguments. On a stack of 8 MiB it has room for about 370 launches,
  counting restarts. A longer run fails and can leave children running. A
  larger stack gains little, because the run then reaches the build profile's
  limit on words of invocation data. Use the interpreter for a longer run.
