# Datagram probe

Run the same Ken program as a loopback responder or as a client with
bounded datagram retries and stream fallback. The pure
[`DatagramProbe` package](../../catalog/packages/Capability/Net/DatagramProbe.ken.md)
checks membership, acceptance uniqueness, the send budget, and reply
destinations; the example supplies the effects.

Both invocations expect a `probe.hosts` file in the process working
directory. For this example, put `127.0.0.3 probe` on a line in that file.
Choose a free, nonzero port for both UDP and TCP on `127.0.0.3`. From the
repository root, with the checked `ken` CLI on your path:

```sh
ken run examples/datagram_probe/datagram_probe.ken -- responder 47123 answer 4096
ken run examples/datagram_probe/datagram_probe.ken -- client probe 47123 2 3 3000 10
```

Start the client after `listening 47123`. The listener binds the address
returned by the datagram socket; the status line uses the validated argv
port. The responder stops cleanly on `SIGINT` or `SIGTERM`, after printing
`stopped`. Exhausting its readiness-wake budget is an error, not a clean
stop. `mute` exercises stream fallback; `'drop 2'` drops the first two
well-formed datagrams; `replay` sends the previous answer before the current
one on datagram requests only. Stream requests do not spend the drop quota,
and each gets exactly one answer frame.

The client arguments are name, port, exchange count, datagram budget,
per-attempt deadline in milliseconds, and inter-exchange gap in
milliseconds. Each attempt draws eight fresh entropy bytes. The client
prints the attempt ordinal of a matched datagram, not the number of sends
that happened before it arrived. IDs and timing values vary between runs.

The example also builds with `ken native-build`, and the executable takes the
same arguments. On the usual 8 MiB stack a native responder has room for about
90 answers, counting those to earlier clients, and then it dies. A larger stack
takes it further: about 760 answers with 64 MiB. On the profile the tests use,
its storage ends at about 1,350, and a native client manages about 200
exchanges. Use the interpreter for more.
