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
- controls: In each lane, call the actual `system_processors` operation
  four times in one process, keeping the affinity count fixed at one.
  At the raw `sysconf(_SC_NPROCESSORS_CONF)` boundary, supply `2`, `3`,
  `0`, and `-1` for the four calls in that order. Record a fresh raw
  reading on each call; the fixture supplies no final replies. The first
  two replies must be `Ok (SystemProcessors.MkSystemProcessors 1 2)` and
  `Ok (SystemProcessors.MkSystemProcessors 1 3)`, respectively. The last
  two must both be `Err IOError.Unsupported`, without a partial answer.
- why: using the configured count as the available count or caching the
  affinity count fails the live affinity-change case. Caching a successful
  configured count would instead make the second control report `2` rather
  than `3`, even if both nonpositive results were handled correctly.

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
  606), and supplementary IDs `[808, 707]` in that order. In each lane,
  drive two calls to the real operation in one process with these raw
  readings supplied at the host boundary. After the first reply, change
  only the effective user reading to 203; the second call must return
  that value. Record that both calls read the user IDs, group IDs, and
  supplementary list. The replies have fields
  `101, 202, 404, 505, [808, 707]` and
  `101, 203, 404, 505, [808, 707]`, respectively. Inject only the raw host
  readings, not the constructed reply; no credential change is needed.
- why: a live user's real and effective IDs can coincide. That live
  observation alone does not distinguish swapped IDs or the saved ID.
  Reusing the first answer would report 202 rather than 203.

### surface/ffi-io/account-lookups-return-full-records-and-raw-name-octets

- promise class: durable host-behavior invariant.
- spec: §38 §1.17.
- given: in each lane, query user and group records by number and by name
  against the same account database. A user query for number `7` and the
  spelling `Ann` returns the same record, with name `ann`, user ID `7`, and
  own group `9`. A group query for number `7` returns `seven`; group number
  `9` and name `Staff` return the same record, with name `staff` and group
  ID `9`. Also include an empty name, number `4294967295`, and non-UTF-8
  user and group names.
  Compare the answers with the database records.
- expect: a successful user lookup is
  `Ok (Some (UserAccount.MkUserAccount name user_id own_group))`; a
  successful group lookup is
  `Ok (Some (GroupAccount.MkGroupAccount name group_id))`.
  `UserAccount.MkUserAccount` has ordered fields `Bytes`, `Int`, `Int`;
  `GroupAccount.MkGroupAccount` has ordered fields `Bytes`, `Int`. The
  returned `name` is the record's exact octet sequence, not the query
  spelling and not decoded text. Number and name lookups agree when they
  identify the same record.
- controls: provide a present record for each admitted boundary input so
  `4294967295` and the empty name are shown to reach the database. Replace
  the non-UTF-8 name with a terminated ASCII name as the conversion
  control. A known absent user and group return `Ok None`, not an error.
- why: a name lookup returns the full system record. Matching only the
  queried spelling, decoding name bytes, or reducing the answer to an ID
  loses specified information.

### surface/ffi-io/account-lookup-answers-are-fresh

- promise class: durable host-behavior invariant.
- spec: §38 §1.17.
- given: for each of `user_by_number`, `user_by_name`, `group_by_number`,
  `group_by_name`, and `user_groups`, call the operation twice in one
  process with identical arguments. Between calls, keep each lookup key
  stable and change one returned field of its valid record; for `user_groups`,
  change only the membership list. Keep both records well-formed and retain
  the user's own group in both lists.
- expect: the first reply contains the first database answer and the second
  reply contains the updated answer. The second user/group record reflects
  the changed field; the second `user_groups` reply reflects the changed
  complete list in its supplied order.
- controls: the same query key and operation are used twice; only the
  database answer changes between calls. The first result is the control for
  the second, so a cached first answer differs observably.
- why: the host must not reuse a prior account record or group list across
  calls.

### surface/ffi-io/account-lookup-failures-are-not-missing-accounts

- promise class: durable host-error invariant.
- spec: §38 §1.17; §38 §1.8.
- given: exercise user and group lookups by both number and name with a
  present database, `ENOENT` for a missing database, and an `EIO` database
  read failure. Also return a record pointer outside the supplied buffer and
  a record name not terminated in the buffer; for a lookup by number, return
  a record with a different numeric ID from the key. Pair each failure with a
  well-formed control and a distinct, well-formed absent-account query.
- expect: an absent account is `Ok None`. An `EIO` lookup is
  `Err (IOError.Other 5)`; `ENOENT` for the database is
  `Err IOError.NotFound`. A malformed or mismatched record is
  `Err IOError.Unsupported`, not `Ok None` or a partial record. A record
  whose returned name differs from the requested name remains valid.
- controls: the present record and the absent account are separate controls
  for database failure. The same-name well-formed record controls the
  malformed-record refusals; the different-name record controls against an
  erroneous name-equality requirement.
- why: `Ok None` means no account, not a failed lookup or an untrusted
  record.

### surface/ffi-io/account-key-refusals-return-none-without-a-lookup

- promise class: durable host-behavior invariant.
- spec: §38 §1.17.
- given: for both `user_by_number` and `group_by_number`, supply `-1`,
  `4294967296`, `18446744073709551615`, and
  `18446744073709551616`. For both name operations and `user_groups`,
  supply a byte sequence containing an embedded zero, such as
  `b"root\0x"`. Record calls at the account-database boundary. Keep
  controls with valid number `0`, valid number `4294967295`, valid empty
  name, and the terminated name `b"root"`.
- expect: each out-of-range number and zero-containing name returns
  `Ok None` without an account-database call. Each control reaches its
  lookup; the `b"root\0x"` input must not become a lookup for `root`.
- controls: the valid controls differ from refusals only by the range or
  embedded-zero condition. Their recorded database calls prove the
  no-lookup result is not a broken fixture or an ignored operation.
- why: truncating an invalid number or C string could select a real,
  different account.

### surface/ffi-io/user-groups-preserve-database-order-and-own-group

- promise class: durable host-behavior invariant.
- spec: §38 §1.17.
- given: call `user_groups` with `Ann`. The name lookup returns the user
  record `ann`, ID `7`, own group `9`. The database gives `ann` the list
  `[9, 12, 9, 4]`; a direct list query for the different spelling `Ann`
  would give `[9, 6]`. Also exercise a user whose only group is its own, an
  absent user, and a user whose own-group lookup fails before `getgrouplist`;
  the latter call would otherwise return only the own group.
- expect: `user_groups Ann` returns `Ok (Some [9, 12, 9, 4])`, the complete
  list for the user record selected by the name lookup. It includes the own
  group and retains the database's order and duplicate ID, rather than
  selecting a different same-spelled record. A user with only its own group
  returns that group; an absent user is `Ok None`. A failed own-group
  database check returns `Err` with the mapped error, never a successful
  own-group-only list.
- controls: the distinct `[9, 6]` list makes using the requested spelling
  observable. A user with a readable group database controls the precheck
  failure; the absent user and own-group-only user distinguish `None` from
  a successful one-element list.
- why: the API preserves the system's list rather than sorting,
  de-duplicating, or manufacturing a partial answer.

### surface/ffi-io/account-database-limits-are-inclusive

- promise class: normative compatibility vector.
- spec: §38 §1.17.
- given: use records whose required buffers are exactly 1 MiB and
  1 MiB + 1 for a user, and exactly 16 MiB and 16 MiB + 1 for a group.
  For `user_groups`, supply lists of exactly 65,536 and 65,537 IDs,
  counting the user's own group in each list. Keep the account, key and
  other fields fixed within each boundary pair.
- expect: each record at its limit and a list of 65,536 IDs is returned
  completely. Each record one byte over its limit and a list of 65,537
  IDs returns `Err (IOError.Other 34)`, with no partial answer.
- controls: the exact-limit member is the positive control for each
  one-over refusal.
- why: the record and list limits are inclusive; a truncated list or an
  off-by-one boundary would change the specified account answer.

### surface/ffi-io/system-names-preserves-host-eperm

- promise class: durable host-error invariant.
- spec: §38 §1.8(4) and §1.17.
- given: In each lane, run a client that calls `system_names` with a
  system-call filter scoped to the fixture that makes `uname` fail with
  `EPERM`. Observe the operation's reply, not a refusal of the program
  by the launcher. Compare with the identical client without that denial.
- expect: The filtered call returns `Err (IOError.Other 1)`, not
  `PermissionDenied` or `Ok` with empty, partial or default fields. The
  unfiltered call returns the five host fields as in the names case.
- why: a host denial is an error for the whole operation, not a value
  for one field or a reason to fabricate a successful answer.

### surface/ffi-io/system-calls-require-the-declared-effect-row

- promise class: durable effect-tracking invariant.
- spec: §38 §1.17; §36 §§1.4, 2.5.
- given: For each of `system_names`, `system_processors`,
  `process_identity`, `user_by_number`, `user_by_name`, `group_by_number`,
  `group_by_name`, and `user_groups`, check a separate procedure that takes
  `(a : Auth)`, returns the operation's declared `HostIO a (Result IOError …)`
  type, and whose body calls only that operation on `a`. Check it with
  `visits [System]` and again with only
  `System` removed from the declared row (`visits []`). Use the actual
  imported operations and leave the body, types and imports fixed.
- expect: Each `[System]` client accepts with no `Cap` argument; its
  empty-row twin rejects statically with `EFFECT-ESCAPE` naming `System`
  and the operation call as the witness. An import or type error does
  not qualify.
- why: ambient admission does not suppress effect tracking. Dropping
  an operation's latent `System` row would wrongly accept its empty-row
  client, even if its `HostIO` result type remained unchanged.
