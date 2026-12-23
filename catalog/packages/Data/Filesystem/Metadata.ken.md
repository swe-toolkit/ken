# File metadata readers

Read one field of a `FileMetadata` by name.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

`file_metadata` and `resourceMetadata` answer with a `FileMetadata`, a
record of seventeen fields without names. A program that matches on the
record names every position to reach one field, and stops elaborating when
the record gains a field. A reader names the field instead, and only this
package has to follow the record.

## Definition

There is one reader for each field, in the order of the record.

| Reader | Field |
| --- | --- |
| `metadata_size` | size in bytes |
| `metadata_kind` | file kind |
| `metadata_mode` | permission and special bits, at most `0o7777` |
| `metadata_links` | hard links |
| `metadata_device_major`, `metadata_device_minor` | device that holds the file |
| `metadata_inode` | inode number |
| `metadata_modified` | last change of the contents |
| `metadata_changed` | last change of the status |
| `metadata_accessed` | last access |
| `metadata_born` | creation |
| `metadata_owner`, `metadata_group` | numeric user and group ids |
| `metadata_blocks` | allocated blocks of 512 bytes |
| `metadata_block_size` | preferred size of one read or write |
| `metadata_special_major`, `metadata_special_minor` | device that a block or character device node stands for |

A reader of an `Option` type gives `None` when the host did not supply the
field. The last two are `None` for every kind but the two device kinds.

```ken
pub fn metadata_size (metadata : FileMetadata) : Int =
  match metadata {
    FileMetadata.MkFileMetadata size _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ ↦ size
  }

pub fn metadata_kind (metadata : FileMetadata) : FileKind =
  match metadata {
    FileMetadata.MkFileMetadata _ kind _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ ↦ kind
  }

pub fn metadata_mode (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ mode _ _ _ _ _ _ _ _ _ _ _ _ _ _ ↦ mode
  }

pub fn metadata_links (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ links _ _ _ _ _ _ _ _ _ _ _ _ _ ↦ links
  }

pub fn metadata_device_major (metadata : FileMetadata) : Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ device_major _ _ _ _ _ _ _ _ _ _ _ _ ↦ device_major
  }

pub fn metadata_device_minor (metadata : FileMetadata) : Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ device_minor _ _ _ _ _ _ _ _ _ _ _ ↦ device_minor
  }

pub fn metadata_inode (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ inode _ _ _ _ _ _ _ _ _ _ ↦ inode
  }

pub fn metadata_modified (metadata : FileMetadata) : Option Instant =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ modified _ _ _ _ _ _ _ _ _ ↦ modified
  }

pub fn metadata_changed (metadata : FileMetadata) : Option Instant =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ changed _ _ _ _ _ _ _ _ ↦ changed
  }

pub fn metadata_accessed (metadata : FileMetadata) : Option Instant =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ _ accessed _ _ _ _ _ _ _ ↦ accessed
  }

pub fn metadata_born (metadata : FileMetadata) : Option Instant =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ _ _ born _ _ _ _ _ _ ↦ born
  }

pub fn metadata_owner (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ _ _ _ owner _ _ _ _ _ ↦ owner
  }

pub fn metadata_group (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ _ _ _ _ group _ _ _ _ ↦ group
  }

pub fn metadata_blocks (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ _ _ _ _ _ blocks _ _ _ ↦ blocks
  }

pub fn metadata_block_size (metadata : FileMetadata) : Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ _ _ _ _ _ _ block_size _ _ ↦ block_size
  }

pub fn metadata_special_major (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ special_major _ ↦ special_major
  }

pub fn metadata_special_minor (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ special_minor ↦ special_minor
  }
```

## Using it

A program compares or prints a field and does not mention the others.
`metadata_blocks` counts blocks of 512 bytes whatever `metadata_block_size`
says, so the allocated bytes of a file are 512 times its blocks:

```ken example
fn allocated_bytes (metadata : FileMetadata) : Option Int =
  match metadata_blocks metadata {
    None ↦ None Int;
    Some blocks ↦ Some Int (mul_int blocks (512 : Int))
  }
```

A file with a hole can have a size far above its allocated bytes.

## Laws & proofs

Each law builds a record from seventeen variables and states which of them
the reader returns. Several neighbouring fields have the same type, so the
types alone would accept two exchanged readers. The laws do not: each holds
by computation, and for exchanged fields the two sides are different
variables.

```ken
pub proof reads for metadata_size
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal Int
        (metadata_size
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        size =
  Refl

pub proof reads for metadata_kind
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal FileKind
        (metadata_kind
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        kind =
  Refl

pub proof reads for metadata_mode
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Int)
        (metadata_mode
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        mode =
  Refl

pub proof reads for metadata_links
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Int)
        (metadata_links
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        links =
  Refl

pub proof reads for metadata_device_major
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal Int
        (metadata_device_major
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        device_major =
  Refl

pub proof reads for metadata_device_minor
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal Int
        (metadata_device_minor
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        device_minor =
  Refl

pub proof reads for metadata_inode
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Int)
        (metadata_inode
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        inode =
  Refl

pub proof reads for metadata_modified
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Instant)
        (metadata_modified
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        modified =
  Refl

pub proof reads for metadata_changed
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Instant)
        (metadata_changed
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        changed =
  Refl

pub proof reads for metadata_accessed
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Instant)
        (metadata_accessed
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        accessed =
  Refl

pub proof reads for metadata_born
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Instant)
        (metadata_born
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        born =
  Refl

pub proof reads for metadata_owner
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Int)
        (metadata_owner
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        owner =
  Refl

pub proof reads for metadata_group
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Int)
        (metadata_group
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        group =
  Refl

pub proof reads for metadata_blocks
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Int)
        (metadata_blocks
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        blocks =
  Refl

pub proof reads for metadata_block_size
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal Int
        (metadata_block_size
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        block_size =
  Refl

pub proof reads for metadata_special_major
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Int)
        (metadata_special_major
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        special_major =
  Refl

pub proof reads for metadata_special_minor
      (size : Int)
      (kind : FileKind)
      (mode : Option Int)
      (links : Option Int)
      (device_major : Int)
      (device_minor : Int)
      (inode : Option Int)
      (modified : Option Instant)
      (changed : Option Instant)
      (accessed : Option Instant)
      (born : Option Instant)
      (owner : Option Int)
      (group : Option Int)
      (blocks : Option Int)
      (block_size : Int)
      (special_major : Option Int)
      (special_minor : Option Int)
    : Equal
        (Option Int)
        (metadata_special_minor
          (FileMetadata.MkFileMetadata
            size
            kind
            mode
            links
            device_major
            device_minor
            inode
            modified
            changed
            accessed
            born
            owner
            group
            blocks
            block_size
            special_major
            special_minor))
        special_minor =
  Refl
```

## Design notes

The constructor `FileMetadata.MkFileMetadata` stays public, and a program
can still match on it by position. That is the right form for code that
must account for every field, such as a test of the record itself. Such
code stops elaborating when the record grows, which is then what it wants.

The readers do not interpret a field. `Data.Filesystem.ModeText` renders a
mode, and a client decides what an absent field means for it.

## References

- [File metadata](../../../../spec/30-surface/38-ffi-io.md) §1.12 defines
  each field, its unit, and when it is absent.
- [File mode text](../../../../spec/50-stdlib/93-file-mode-text.md) renders
  the mode and the kind.
- [statx(2)](https://man7.org/linux/man-pages/man2/statx.2.html), the Linux
  man-pages project: the system call that supplies the fields.

## Trust & derivation

Each reader is one match on a prelude constructor, and each law is `Refl`.
The package adds no postulate, primitive or host call, so its
`trusted_base()` delta is empty. That a field holds what the kernel
reported is a property of the host and outside these laws.
