# Sort dependency pairs

Run:

```sh
ken run examples/tsort/tsort.ken -- FILE
```

`FILE` is any path. It holds tokens separated by spaces, tabs and line feeds,
read as pairs `x y`: x comes before y. `tsort` prints every distinct token once,
one per line, in the order GNU `tsort` prints them. A pair `x x` names x and
adds no edge.

The tokens are numbered in order of first appearance, and those numbers,
`Fin n`, are the vertices of an `Algorithm.Graphs.Dependency` graph. The order
is GNU's: a queue starts with the tokens that have no predecessor, in byte
order; the head of the queue is printed, and its successors are visited in
reverse input order, each joining the end of the queue once its last
predecessor is printed.

When the queue empties with tokens left, the input has a loop. The tool finds
the loop GNU reports, prints it to stderr as GNU does, removes the edge from
the loop's last member to its first, and continues. GNU's search, measured on
coreutils 9.7, starts at the first unprinted token in byte order. From the
current token it scans the unprinted tokens in byte order, cyclically from
just after the last one found, for one with the current token among its
successors, until the found token is already on the chain.

**What is checked, and what is not.** The queue and the loop search are
computed, not proved. What the tool prints is checked. Each reported loop is
built as a `Cycle` of the input graph, every edge of it checked, and the exit
status 1 rests on those `Cycle`s. The printed order is a `TopoOrder` of the
input graph less the edges the loops removed: no token twice, every token
present, every remaining edge forward. If any check fails, the tool prints
nothing to stdout and reports `tsort: internal error: order not certified`
with exit status 1.

- **0:** The order was printed; the input has no loop.
- **1:** The input has a loop (the order is still printed), the file holds an
  odd number of tokens, the file cannot be read, or a check failed.
- **2:** Invalid invocation.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS ReadOnly "/"
FollowWithinScope`, so it can read any file that its user can read and cannot
write one, and it follows every symbolic link. `RootExecution Allow` lets root
run it.

**The tool builds natively.** `ken native-build` took 19 s of processor time. For ten
inputs the program ends and writes as `ken run` does: orders, loops, an odd number of
tokens, an empty file and a missing one. The rows of this tool's test run it in the
interpreter only.

**Time grows with the cube of the token count (GAP).** The checks behind the
`TopoOrder` compare tokens through `DecEq (Fin n)`, which walks the unary
position, and `no_duplicates`, `contains` and `before` scan the order for each
token or edge. On the chain `i i+1`, run alone with the debug build of `ken` on
a shared machine, 20 edges took 17 s, 40 edges 43 s and 100 edges 454 s; 300
edges did not finish in 900 s. Without the checks, the same build printed 40
edges in 15 s, about the time it takes to check the program. GNU prints the
frame's 1000-edge chain at once; the tool's test keeps the chain at 40 edges.
The fix belongs to the package's checks or the runtime, not to this tool.

**Divergences from GNU.**

- Exactly one FILE. There is no standard input, `-` is not a file name, and
  `--`, `--help` and every other option are usage errors.
- A usage error exits 2 where GNU exits 1, and a failed write exits 3 where
  GNU exits 1; the tool keeps head's exit-code scheme.
- A NUL octet is part of a token. GNU ends a token's text at the NUL.
- A file that cannot be opened or read is reported with GNU's wording and the
  system's reason. A failure that carries no host error says `read error`.
- A file that has not ended after 2^54 reads is refused as exceeding the
  requested range. A read takes at least a microsecond, so that is more than 500
  years away.
