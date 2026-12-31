# Injected resolver native parity

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.13.3 and the
PX11-NATIVE-RESOLVER-PARITY native-parity contract.

These are structured expectations for the post-promotion contract. Run each
source-level row against the checked interpreter and native lanes with the
same source, capability manifest, table bytes, and host fixture. These are not
seed execution, official conformance, CI, publication, landing, or trust
measurements. The resolver cases use a fixed table, not DNS.

## Ordered results and native admission

### surface/ffi-io/resolve-name-returns-ordered-table-results

- promise class: durable invariant.
- spec: §1.13.3 resolution and native-parity contract.
- platform: runner provides IPv4 loopback addresses in `127.0.0.0/8` and
  IPv6 loopback at `::1`. A runner that cannot bind all three local endpoints
  does not execute this case; that is not a pass.
- given: in each lane, place this table at
  `./px11-resolver.hosts` in the execution-start working directory:

  ```text
  127.0.0.3 svc
  ::1 svc
  127.0.0.2 svc alias
  ```

  Declare `Resolve Table "./px11-resolver.hosts"` and `Net Loopback`.
  Bind local listeners on `127.0.0.3`, `::1`, and `127.0.0.2` at the same
  port `p`. Use the same checked source in both lanes. Substitute `p` into
  the source as a `UInt16` literal; choose the selected result position by
  argument count, not by parsing a numeric argument. Resolve `SVC`; the
  source returns a distinct failure status for an error. On success, for each
  of positions zero, one, and two, select that list element, connect to it,
  and return process status `20 +` the answer length. Build each native
  artifact once and use it for all three selectors. No external DNS or
  non-loopback endpoint is involved.
- measured: native build acceptance, process status, and which local listener
  accepts the connection for each selected list position; the same
  observations from the interpreter lane.
- expect: both lanes return a successful list of length three and process
  status `23`. Selecting position zero reaches only `127.0.0.3:p`; position
  one reaches only `[::1]:p`; position two reaches only `127.0.0.2:p`. The
  result order is the table's file order, including IPv4 and IPv6 entries,
  and every entry uses the requested port. The uppercase query matches the
  lowercase table name. Native build and execution succeed; no diagnostic
  code is pinned.
- claimed: the public resolver returns the same ordered addresses and
  requested ports on both lanes, including the case-insensitive name match.
  A successful native operation call distinguishes native admission from the
  former `N0001` refusal by its observed behavior, not a diagnostic string.
- gap: `SocketAddress` values are observed through the public connection
  consumer and the listener reached, not through private address fields. The
  selection branches must consume the returned list in order; process status
  independently checks its length.
- controls: the interpreter run is the behavioral oracle for the same source
  and table. All three listeners are positive endpoint controls; the two
  unselected listeners must remain untouched in each run. The order puts
  `127.0.0.3` before numerically smaller `127.0.0.2`, so sorting is observable.
  A native program that only declares `Resolve Table` and does not call
  `resolve_name` also builds and runs; that declaration-only control does not
  substitute for the operation-call case above.
- why: each list position has a distinct listener, so a reordered, omitted,
  wrong-family, or wrong-port address changes an external observation. The
  successful native call exercises the resolver operation, not just its
  declaration, and cannot pass by retaining the old native refusal.

### surface/ffi-io/resolve-name-does-not-require-net-or-program-fs

- promise class: durable invariant.
- spec: §1.13.3 capability declaration and operation signature.
- given: the harness creates this table at the declared resolver path before
  each run:

  ```text
  127.0.0.3 svc
  ```

  A source program declares `Resolve Table` but no `Net` class and no program
  `FS` authority, calls `resolve_name` for `svc` at port `4242`, and returns
  `20 +` the result list length. The program performs no socket or filesystem
  operation.
  Run the identical source and table in both lanes.
- measured: source admission, the typed resolver result, and process status
  in each lane.
- expect: each lane accepts the program, returns a successful non-empty
  list, and exits with status `21` for the one-entry table. The resolver call
  requires neither `Net` authority nor program filesystem authority.
- claimed: the resolver's independent `Resolve` grant is sufficient for a
  lookup; the runner, not the Ken program, reads the table.
- gap: the harness's pre-run table creation is setup, not a Ken filesystem
  read. No connection is attempted, so this case makes no claim about socket
  behavior.
- controls: use a one-entry table and a present name so the result is
  non-empty. The ordered-results case separately observes the address
  contents through local listeners.
- why: omitting both `Net` and program `FS` authority isolates the resolver's
  own capability from adjacent host facilities.

### surface/ffi-io/resolve-table-does-not-follow-fs-policy

- promise class: durable invariant.
- spec: `33 §3.2.1` and `38 §1.13.3`.
- given: create a real directory `./data`, place a valid one-entry table
  `127.0.0.3 svc` at `./real.hosts`, and make `./hosts-link` a symlink to it.
  Run a program that declares `FS FullAccess "./data" FollowWithinScope` and
  `Resolve Table
  "./hosts-link"`, then queries `svc`. Run the same program with
  `Resolve Table "./real.hosts"` as the control.
- measured: whether grant-time table loading makes a successful resolver
  result available to the source program in each run.
- expect: the direct-path control resolves one address. The symlinked path is
  refused; the query does not return the table entry. The exact host error
  identity is not pinned by this symlink-refusal rule.
- claimed: following authority on the program's FS capability does not extend
  to the separate `Resolve Table` path.
- gap: this pins the stated refusal and result absence, not an unspecified
  error payload for resolving the table symlink.
- controls: the table contents, name, query and other capabilities are the
  same; only the resolver path changes from the regular file to its symlink.
- why: the Resolve table is a distinct grant-time input, not an FS operation
  on the program's capability.

## Result and error checks

### surface/ffi-io/resolve-name-checks-three-through-five

- promise class: durable invariant.
- spec: §1.13.3 resolution checks 3, 4, and 5, in order.
- given: run each input separately in both lanes. For check 3, use a valid
  table and each of an empty name, `bad name`, and `bad/name`, at port
  `4242`. Also use an invalid name with a missing table path. For check 4,
  use a missing table file, the malformed table `127.0.0.3 svc bad/name`,
  and a 65537-byte file containing `#` bytes; query each with a valid name
  at port `4242`. For check 5, use a valid table containing `svc` and query
  the valid but absent name `missing` at port `4242`. Keep the declared
  resolver path and all other inputs fixed within each paired-lane case.
- measured: the typed `Result ResourceError (List SocketAddress)` constructor
  and error variant returned by each lane.
- expect: each invalid name returns
  `Err (ResourceHostIO IOError.InvalidInput)`, including when the table
  failed to load. A missing table file returns
  `Err (ResourceHostIO IOError.NotFound)`. A malformed or oversized table
  returns `Err (ResourceHostIO IOError.InvalidInput)`. A valid table with no
  matching name returns `Err (ResourceHostIO IOError.NotFound)`. Interpreter
  and native results agree for every case.
- claimed: invalid-name validation precedes the fixed table-load failure;
  load failures and absent names produce the specified typed outcomes on both
  lanes.
- gap: assert typed error variants only. Do not pin diagnostic text, refusal
  stage, or an output file. The missing-file row pins the specified read
  identity `NotFound`; it does not generalize to unspecified host errors.
- controls: the valid present-name row in the ordered-results case proves
  that the same resolver call and table format can succeed. Invalid-name
  inputs vary independently; the invalid-name/missing-table pair distinguishes
  check 3 from check 4.
- why: the rows reach checks 3, 4, and 5 with separate valid, failed-load,
  malformed, oversized, and absent-name inputs, rather than treating any
  resolver error as equivalent.

### surface/ffi-io/resolve-name-fixes-loaded-table-and-load-failure-at-grant

- promise class: durable invariant.
- spec: §1.13.3 grant time and resolution check 4.
- given: for the loaded-table case, start with the one-entry table
  `127.0.0.3 svc`. Declare `Resolve Table "./px11-resolver.hosts"`,
  `Net Loopback`, and `FS FullAccess` rooted at the same execution-start
  directory. Bind a local listener at `127.0.0.3:p` in both lanes; use `p` as
  a `UInt16` literal in the source. After `main` begins, the source replaces
  the table with valid contents that do not carry `svc`, then calls
  `resolve_name` and connects to its first result. For failed-load cases,
  start separately with the declared table path missing, containing
  `127.0.0.3 svc bad/name`, or containing 65537 `#` bytes. After `main`
  begins, create or replace each with a valid table carrying `svc`, then call
  `resolve_name`. Run each source-level case in both lanes.
- measured: the resolver's typed result after the post-start file change, and
  the selected listener for the loaded-table case.
- expect: the loaded-table case returns the original grant-time answer and
  reaches `127.0.0.3` at the requested port. The missing-file case still
  returns `Err (ResourceHostIO IOError.NotFound)`. The malformed and oversized
  cases still return `Err (ResourceHostIO IOError.InvalidInput)`. The
  interpreter and native lanes agree; neither observes later table contents.
- claimed: each runner fixes the parsed table or its load failure when it
  mints the resolver capability, before `main`.
- gap: the file write is a public FS operation performed after `main` starts;
  the claim concerns the resolver snapshot, not the timing or result of the
  write operation itself.
- controls: in a fresh run with the replacement table present before grant
  time and no post-start rewrite, the `svc` lookup returns `NotFound`. In
  fresh runs with each repaired valid table present before grant time and no
  post-start write, the `svc` lookup succeeds. These controls establish that
  the resolver observes the changed contents when they precede grant time.
- why: the paired fresh-start controls distinguish a grant-time snapshot from
  an implementation that lazily reads the path at the call.

## Admission boundary and host-complement checks

### surface/ffi-io/resolve-name-use-without-declared-grant-is-refused-at-admission

- promise class: durable invariant.
- spec: §1.13.3 capability declaration and admission rule.
- given: a source program's checked effect row performs `Resolve` and calls
  `resolve_name`, but its capability manifest omits `Resolve Table`. Pair it
  with the otherwise identical program that declares the resolver grant.
- measured: whether each source program is admitted to `main`.
- expect: the program without the declared resolver grant is refused at
  admission before `main`; the granted control reaches the operation and is
  covered by the ordered-results case. Do not assert that the admission
  refusal is `IOError.CapabilityDenied`.
- claimed: source use of the `Resolve` effect requires a declared resolver
  capability.
- gap: this observes the admission rule only. It does not reach resolution
  check 2 or observe a runtime `CapabilityDenied` result.
- controls: the sole source difference is the resolver grant declaration.
- why: the refusal occurs before a `Cap` reaches the operation, so it cannot
  serve as a runtime result test.

Checks 1 and 2 of §1.13.3 are host-complement cells, not black-box source
rows. Ken source receives only the root `Cap` minted by the runner; it cannot
construct, attenuate, strengthen, or revoke a `Cap`. When `Resolve` is
undeclared, admission refuses before `main`; when it is declared, the runner
mints the resolver onto that root `Cap`. Thus no well-formed Ken source can
call `resolve_name` with either a revoked originating grant (check 1) or a
`Cap` without a resolver grant (check 2). The admission case above is not
evidence for check 2. These normative sentences remain unchanged; the source
corpus does not measure them.

The host-layer test in
`crates/ken-host/src/effect_v1/px11_resolver_tests.rs`, named
`resolution_checks_revocation_grant_name_and_load_in_ruled_order`, exercises
these checks: revoked grants return `Revoked`, including before a missing
resolver-grant check, and a `Cap` without a resolver grant returns
`CapabilityDenied`. Native and interpreter dispatch reach the shared
`dispatch_host_op_v1_admitted_by` executor, which is the structural basis for
parity on checks 1 and 2, not a black-box observation in this seed. This seed
makes no claim that the host test or any conformance runner was executed.
