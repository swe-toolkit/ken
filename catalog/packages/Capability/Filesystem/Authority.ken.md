# Filesystem authority manifests

A filesystem procedure states both parts of its authority surface in its
signature: the authority-indexed capability is an explicit value, and the
effect row names the world interaction. The authority-polymorphic reader below
uses the landed `read_bytes` producer without minting or wrapping a capability.

```ken
export FS,
  read_bytes,
  write_file,
  readFile,
  writeFile,
  append_file,
  change_mode,
  change_entry_mode,
  create_directory,
  create_private_directory,
  create_symbolic_link,
  create_hard_link,
  withDirectory,
  withCapabilityAt,
  withEntryCapabilityAt,
  remove_directory,
  remove_file,
  rename_file,
  file_metadata,
  read_link,
  set_times,
  set_entry_times,
  change_owner,
  change_entry_owner

proc capability_read
      (a : Auth) (cap : Cap a) (path : Bytes)
    : FS a (Result FileError Bytes)
    visits [FS] =
  read_bytes a cap path

proc full_authority_write
      (cap : Cap FullAccess) (path : Bytes) (policy : CreatePolicy) (contents : Bytes)
    : FS FullAccess (Result FileError Unit)
    visits [FS] =
  write_file FullAccess cap path policy contents
```

`full_authority_write` makes the authority index load-bearing: `Cap FullAccess` and
`Cap ReadOnly` are distinct opaque types. The package's acceptance test supplies
each in turn through otherwise identical callers; only the `FullAccess` caller
elaborates.

## A capability at a directory

`withCapabilityAt` opens a directory and gives its body a capability at it. All
operations work with it as with any other, and each name begins at that
directory. `withEntryCapabilityAt` does the same, but takes a final link for no
directory, while the first one puts it to the program's link policy.

```ken example
import Capability.System.Resource (ResourceBracketResult, resource_as_error)

import Capability.Process.Exit (host_fs)

-- Reads `name` in the directory `directory`, and nothing that a link leads to.
proc read_inside
      (cap : Cap FullAccess) (directory : Bytes) (name : Bytes)
    : HostIO FullAccess
        (Result
          FileError
          (ResourceBracketResult (Result FileError Bytes) (Result FileError Bytes)))
    visits [FS] =
  withCapabilityAt
    FullAccess
    (Result FileError Bytes)
    (Result FileError Bytes)
    cap
    directory
    (λinner.
      resource_as_error
        FullAccess
        (Result FileError Bytes)
        (host_fs FullAccess (Result FileError Bytes) (read_bytes FullAccess inner name)))
```

**It leads nowhere else.** The capability of the body follows no link, and
refuses `..` and an absolute name. Its root is the directory itself: if somebody
renames the directory, or puts a link in the place of one below it, the body
still works on what was opened. So a tool that walks a tree in which somebody
else can write uses it for all it does there.

**It is never wider than the capability that it comes from.** It has the same
authority and the same rights, but it runs no program and opens no socket.

**It ends with the bracket.** The body can return its capability, and every use
of it afterwards answers `Revoked`.

## Deliberately absent management operations

`attenuate`, `revoke`, and `strengthen` are `UnboundName` by design, not omitted
examples. Authority cannot be amplified by Ken source, and the two brackets above
are the only operations that hand out a smaller capability
(`spec/60-security/62-authority.md §3.2` and `§3.3`). Raw revocation and
attenuation operate over non-Ken-visible grant identities in the trusted
host/runner (`spec/60-security/62-authority.md §4`). The typed filesystem API
preserves that boundary (`spec/30-surface/38-ffi-io.md §1.3.1`). This entry
defines no constructor and no management binding for `Cap`.

## Checked surface and host complement

The catalog can exhibit and check:

- an explicit `Cap a` parameter beside the declared `[FS]` effect row;
- authority-index separation between `Cap FullAccess` and `Cap ReadOnly`;
- rejection of a filesystem program whose boundary supplies no FS capability;
- acceptance of the identical program when its boundary supplies that
  capability.

The complement is host/runner-side and cannot honestly appear as checked
catalog Ken: capability minting; raw attenuation and its child-lineage update;
transitive revocation over non-Ken-visible grant identities; admission
linearization; OS-operation denial and settlement; and audit-record emission.
Those properties require runtime identities or host actions that Ken source
cannot name. Their absence here preserves the authority boundary rather than
leaving the exemplar incomplete.
