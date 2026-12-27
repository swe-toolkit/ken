# Host system facts

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.17; `36` §§1.4 and 2.5.

Run the host-behavior cases in the checked interpreter and in a native
artifact on Linux. Import the operation under test from
`Capability.System.Host`. Do not declare a `System` capability or supply a
`Cap` to the operation. Compare typed responses; successful compilation,
exit status and diagnostic text are not substitutes for the returned value.
These are authored expectations, not execution results.

### surface/ffi-io/system-names-return-five-ordered-octet-fields

- promise class: durable host-behavior invariant.
- given: Call `system_names` in the same UTS namespace as the oracle. In
  stable host state, record the bytes printed by `uname -s`, `uname -n`,
  `uname -r`, `uname -v` and `uname -m`, removing only the final newline
  added by each command. Require at least two unequal fields and use an
  unequal pair for the field-swap control.
- expect: `Ok` with `SystemNames.MkSystemNames` and those five byte
  sequences in that order, without any text conversion.
- controls: At the raw-name conversion boundary, provide a node field
  containing `6E FF 0A 00 78` in hex and an ordinary terminated ASCII
  field as a control. The node field must be exactly `6E FF 0A`: retain
  the non-UTF-8 octet and the newline, but not the zero or the bytes
  after it. This fixture exercises conversion of host fields, not the
  kernel's ability to set such a name.
- why: an otherwise successful result may swap fields, decode or replace
  an octet, trim a newline, or expose bytes past the terminator.

### surface/ffi-io/system-processors-separate-affinity-from-configured-count

- promise class: durable host-behavior invariant.
- given: Use a machine with more than one configured processor and a test
  thread whose affinity mask initially allows at least two. Independently
  record the mask cardinality and the configured count (for example,
  `getconf _NPROCESSORS_CONF` on the same host). In one process, call
  `system_processors`, change the calling thread's affinity to a single
  processor chosen from its allowed mask, and call again. Confirm the mask
  change before the second call; a fixture that cannot establish it does
  not witness this case.
- expect: Both replies are `Ok` with `SystemProcessors.MkSystemProcessors`.
  The first count initially equals the original mask cardinality and then
  equals one. The second count equals the independently observed configured
  count on both calls and is greater than one.
- why: a configured count used as the available count fails the second
  observation; a count cached across calls also fails it. An unaffected
  configured count controls that the change was to the calling thread.

### surface/ffi-io/process-identity-keeps-real-effective-and-group-order

- promise class: durable host-behavior invariant.
- given: Call `process_identity` with stable credentials and equal real
  and effective group IDs for the live comparison. Compare the four scalar
  values with `id -ru`, `id -u`, `id -rg` and `id -g` observed with those
  same credentials. Compare the supplementary list to an independent
  `getgroups` observation with those credentials, in the returned order.
  For the `id -G` cross-check, build the comparison sequence with the
  effective group first, then the supplementary groups in order, omitting
  repeats. Do not apply this normalization to the API's answer itself.
- expect: `Ok` with `ProcessIdentity.MkProcessIdentity` carrying the real
  user, effective user, real group, effective group and raw supplementary
  list, in that order. The transformed `id -G` comparison agrees.
- controls: At the answer-construction boundary, supply three distinct
  values in `getresuid` order (real 101, effective 202, saved 303), three
  distinct group IDs in `getresgid` order (real 404, effective 505, saved
  606), and supplementary IDs `[808, 707]` in that order. The answer has
  fields `101`, `202`, `404`, `505`, `[808, 707]`. This control does not
  require the test process to change its credentials.
- why: a live user's real and effective IDs can coincide. That live
  observation alone does not distinguish swapped IDs or the saved ID.

### surface/ffi-io/system-names-propagates-host-permission-denial

- promise class: durable host-error invariant.
- given: In each lane, run a client that calls `system_names` with a
  system-call filter scoped to the fixture that makes `uname` fail with
  `EPERM`. Observe the operation's reply, not a refusal of the program
  by the launcher. Compare with the identical client without that denial.
- expect: The filtered call returns `Err IOError.PermissionDenied`, not
  `Ok` with empty, partial or default fields. The unfiltered call returns
  the five host fields as in the names case.
- why: a host denial is an error for the whole operation, not a value
  for one field or a reason to fabricate a successful answer.

### surface/ffi-io/system-calls-require-the-declared-effect-row

- promise class: durable effect-tracking invariant.
- given: For each of the three imported operations, check a separate
  procedure that takes `(a : Auth)`, returns the operation's declared
  `HostIO a (Result IOError …)` type, and whose body calls only that
  operation on `a`. Check it with `visits [System]` and again with only
  `System` removed from the declared row (`visits []`). Use the actual
  imported operations and leave the body, types and imports fixed.
- expect: Each `[System]` client accepts with no `Cap` argument; its
  empty-row twin rejects statically with `EFFECT-ESCAPE` naming `System`
  and the operation call as the witness. An import or type error does
  not qualify.
- why: ambient admission does not suppress effect tracking. Dropping
  an operation's latent `System` row would wrongly accept its empty-row
  client, even if its `HostIO` result type remained unchanged.
