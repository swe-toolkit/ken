# Bounded line service

Run the interpreter from the repository root with an unused absolute Unix
socket path beneath the current directory and a decimal event budget:

```sh
ken run examples/line_service/line_service.ken -- "$PWD/line.sock" 64
```

Wait for `serving`, then connect a Unix-stream client to `line.sock`. Send a
line of one to 64 bytes followed by LF. Each connection numbers its replies
from one: `hello` followed by LF gets `1 hello` followed by LF. A line may
span several receives; one receive may also contain several lines. An empty
line or a 65th byte before LF closes only that connection, without replying
to the invalid request.

The [LineService package](../../catalog/packages/Capability/Net/LineService.ken.md)
decides the actions and proves the policy laws. The example interprets the
actions, using one 128-byte buffer: freeze each read before stepping the
policy, then thaw each reply and send it to completion before waiting again.
Short writes re-thaw only the remaining suffix.

SIGTERM or SIGINT stops the service when observed through its signal claim.
Budget exhaustion takes the same shutdown path. Shutdown closes the listener and
all connections, dropping partial requests. The budget counts loop events, not
requests. A service that is stopped and goes on, as with Ctrl-Z and `fg`, serves
on, and that is no loop event. An invalid argument list, path syntax or decimal
budget exits 2; a failure to establish or settle the brackets exits 70.

Each accept nests the rest of the run within its bracket; use a small budget.
The signal claim covers the process, not a process group. The Unix path must
be under the execution-start working directory. There is no idle timeout.
The readiness tags allow at most 65534 lifetime accepts: zero-based indices
0 through 65533 use tags 2 through 65535. A tag overflow feeds `StopRequested`.
This bounds tag allocation, not end-to-end service capacity. The shared buffer
holds a reply of at most 66 bytes plus the ordinal's digits; this is not a
large-transfer example.

The example also builds with `ken native-build`, and the executable takes the
same two arguments. Requests do not use up its storage: one connection has
served 1,000 on the profile the tests use. Connections do, because each one runs
the rest of the service inside its bracket. That profile has room for about 200,
counting closed ones, and then the service dies. Use the interpreter for more.
