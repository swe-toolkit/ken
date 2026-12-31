# Filesystem metadata conformance

RT-FS-METADATA-WITHOUT-READ-OPEN and RT-FS-METADATA-OWNER-BLOCKS-KIND.

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.12.

## surface/ffi-io/filesystem-metadata-fifo-kind

- promise class: durable invariant.
- spec: §1.12.
- given: Place a FIFO with mode `000` under an `FS FullAccess` root. No process
  opens it for reading or writing. In separate observations, call
  `file_metadata` on the path and call `resourceMetadata` inside a
  `withResource` bracket opened in `ResourceOpenMode.ResourceMetadata` mode.
  Bound each observation by a finite deadline.
- expect: Both operations complete before their bounds with a successful
  `FileMetadata` result whose `kind` is exactly `FileKind.KFifo`. No other
  metadata field is constrained.
- why: This pins the FIFO-to-`KFifo` mapping through both metadata entry
  points without relying on FIFO reader or writer state.

The expected kind follows the explicit `STATX_TYPE` mapping in §1.12.

## surface/ffi-io/filesystem-metadata-owner-blocks-and-kind

- promise class: durable invariant.
- spec: §1.12, fields 2 and 12 to 17.
- given: Under an `FS FullAccess` root, place a regular file whose first 1048576
  bytes are a hole and whose last byte is written and then synchronized to
  storage, a directory, a symbolic link to a name that does not exist, a
  FIFO, and a bound Unix socket. Read the numeric user id, group id, count of
  512-byte blocks, preferred I/O size and type of each entry itself with an
  independent `stat` tool. Call `file_metadata` on each path, and
  `resourceMetadata` on each in `ResourceOpenMode.ResourceMetadata` mode.
- expect: For each entry, fields 12, 13 and 14 are `Some` of the tool's ids
  and block count, and field 15 is its I/O size. The kinds are `KFile`,
  `KDirectory`, `KSymlink`, `KFifo` and `KSocket`. Fields 16 and 17 are
  `None`. For the regular file, 512 times the block count is less than the
  size.
- why: The hole separates the allocated blocks from the size. The five kinds
  separate every type that an unprivileged user can create.

## surface/ffi-io/filesystem-metadata-device-node

- promise class: durable invariant.
- spec: §1.12, fields 2, 16 and 17.
- given: The root is `/`. Call `file_metadata` on the Linux null device,
  `dev/null`. Then open the same path with `ResourceMetadata` and call
  `resourceMetadata` on the handle.
- expect: Both calls succeed. In each reply the kind is
  `FileKind.KCharDevice`, field 16 is `Some 1`, and field 17 is `Some 3`.
- why: The kernel assigns 1 and 3 to the null device. The two numbers differ
  from each other and from those of the filesystem that holds the node, so an
  exchange, or a copy of fields 5 and 6, is visible.

## surface/ffi-io/filesystem-metadata-unreported-field

- promise class: durable invariant.
- spec: §1.12, the availability rules.
- given: A scripted `statx` reply with the type bits of a block device, whose
  mask sets every bit, whose numeric fields all differ, and whose four times
  each have fewer than 1000000000 nanoseconds. Three replies clear
  `STATX_UID`, `STATX_GID` and `STATX_BLOCKS` in turn, keep the block-device
  type, and leave the cleared field's value in its slot. Eight more replies
  set every bit and change only the type bits: one for each of the seven named
  types, and one with none. For each of these eleven replies, call
  `file_metadata` on the path of an existing file, and `resourceMetadata` on a
  handle opened on the same path in `ResourceOpenMode.ResourceMetadata` mode.
  The host answers the `statx` call of each operation with the reply.
- expect: Both operations succeed with the same public `FileMetadata`. With
  `STATX_UID`, `STATX_GID` or `STATX_BLOCKS` cleared, field 12, 13 or 14
  respectively is `None`. Each of the other 16 fields carries the reply's
  value: field 2 is `KBlockDevice`, and fields 16 and 17 are `Some`. In the
  eight replies with every bit set, field 2 is the kind that the type bits
  name, or `KOther` for none. Fields 16 and 17 are `Some` of their two values
  for a block device and a character device, and `None` for the other six
  types. Every other field carries the reply's value.
- why: Absence follows the mask, or the kind for the two device-node numbers,
  and never a zero in the slot. Each operation has its own path from the host
  reply to the program, so each one's result is observed.

## surface/ffi-io/directory-batch-entry-kinds

- promise class: durable invariant.
- spec: §1.12, field 2.
- given: A directory that holds one regular file, directory, symbolic link,
  FIFO and bound Unix socket. Read it with `readDirectoryBatch` to the end.
  Then read it again while the host's directory reply is scripted. That reply
  lists five entries: one with the block-device type, one with the
  character-device type, and the FIFO, the socket and the directory with their
  type unreported.
- expect: In the first reading the entries carry `KFile`, `KDirectory`,
  `KSymlink`, `KFifo` and `KSocket` respectively, the kinds that
  `file_metadata` gives the same names. In the second, the public `DirEntry`
  values carry `KBlockDevice`, `KCharDevice`, `KFifo`, `KSocket` and
  `KDirectory`, in the reply's order.
- why: The two operations read the type from different host replies. Creating a
  device node needs privilege, so a scripted reply supplies those two types. An
  unreported type is not `KOther`, because both operations report the same
  kinds and the entry's status names its type.

## Provenance and evidence boundary

The expectation is grounded in §1.12 and first principles. No reference
implementations were consulted; there was no reference contact. This is an
authored structured expectation. No test, build, or official conformance-runner
execution is claimed.
