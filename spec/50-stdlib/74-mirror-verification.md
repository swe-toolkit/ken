# Checksums and mirror manifests

> **Status: DRAFT v0 (APP-TREE-VERIFY).** QA checked the checksum fold
> and manifest line laws across the split packages (§3). The plain-path
> proof stopped at `intToChar` at existing trust. No path-text round-trip
> law is exported, and no trusted fact was added.

These packages serve `tree_verify`, a read-only consumer of the
`WORK/MANIFEST` written by `tree_mirror`. A copy line records a display
path and a checksum, not a size. The checksum fold is independent of the
manifest, and the manifest codec is independent of the mirror plan. The
packages add neither filesystem authority nor a host operation.

## 1. Data.Binary.Checksum

The `Data.Binary.Checksum` package exports three pure operations over
`List UInt8` and an `Int` accumulator:

```ken
pub fn checksum_step (sum : Int) (byte : UInt8) : Int
pub fn checksum_from (sum : Int) (bytes : List UInt8) : Int
pub fn checksum (bytes : List UInt8) : Int
```

`checksum_step` computes the existing mirror checksum update:

```ken
mod_int (add_int (mul_int sum (257 : Int)) (uint8_to_int byte)) (4294967291 : Int)
```

`checksum_from` returns the supplied accumulator on empty input.
Otherwise it steps on the first byte and folds the rest with the new
accumulator, in input order. `checksum` supplies an initial accumulator
of zero. The checksum is a comparison value, not a claim of content
identity or cryptographic integrity.

### 1.1 Completion laws

`checksum_from_append` lets a reader checksum successive chunks without
joining them. It holds for every starting accumulator and both lists,
including empty chunks. `list_append` is from Data Collections Derived.

```ken
pub theorem checksum_from_append
      (sum : Int) (xs : List UInt8) (ys : List UInt8)
    : Equal Int (checksum_from sum (list_append UInt8 xs ys)) (checksum_from (checksum_from sum xs) ys)
```

Induct on `xs` with the accumulator general. The empty case is reflexive;
the nonempty case reduces to the induction hypothesis at the updated
accumulator. This does not require reducing the arithmetic or observing
bits of a `UInt8` in the kernel.

## 2. Capability.Filesystem.MirrorManifest

This package owns the text codec for a single mirror-manifest line, not
line splitting, the `TreeMirror` plan model, or path admission. Its line
codec works on `List Char`, not on opaque `Bytes`. The path-text adapter
has separate byte-list input and output.

```ken
pub data ManifestLine : Type where {
  ManifestPruneFile : (display : List Char) → ManifestLine;
  ManifestPruneDirectory : (display : List Char) → ManifestLine;
  ManifestMakeDirectory : (display : List Char) → ManifestLine;
  ManifestDirectoryMode : (display : List Char) → ManifestLine;
  ManifestRefuse : (display : List Char) → ManifestLine;
  ManifestCopy : (display : List Char) → (checksum_text : List Char) → ManifestLine
}

export ManifestPruneFile,
  ManifestPruneDirectory,
  ManifestMakeDirectory,
  ManifestDirectoryMode,
  ManifestRefuse,
  ManifestCopy

pub fn render_manifest_line (line : ManifestLine) : List Char
pub fn parse_manifest_line (text : List Char) : Option ManifestLine
pub fn manifest_checksum_decimal (line : ManifestLine) : Bool

pub fn display_path (path : List UInt8) : List Char
pub fn unescape_path (display : List Char) : Option (List UInt8)
pub fn path_plain (path : List UInt8) : Bool
```

### 2.1 Line format

`render_manifest_line` concatenates the literal prefix and display text,
without a terminating newline. The prefixes, each ending in one ASCII
space, are `prune-file `, `prune-directory `, `mkdir `, `directory-mode `,
`refuse ` and `copy `, in constructor order. A copy line additionally
appends ` checksum=` and the checksum text unchanged. The line codec
neither escapes nor validates the display field.

`parse_manifest_line` recognizes those exact prefixes. The five non-copy
kinds return the remaining text as the display field. For a copy line,
read the maximal trailing run of ASCII decimal digits and require the
literal separator ` checksum=` immediately before it. The checksum text
is that run; the display is all text between `copy ` and this separator.
Thus earlier occurrences of ` checksum=` are part of the display.
An unknown prefix or missing copy separator returns `None`.

`manifest_checksum_decimal` returns `True` on the five non-copy kinds
and `all_decimal` of the checksum text on a copy. The empty digit list
satisfies `all_decimal`; correspondingly `copy p checksum=` parses with
an empty checksum field. This is a syntactic round trip, not assurance
that a field is the rendering of a checksum. A verifier compares the
field with its own rendering; it does not parse it as an `Int`.

### 2.2 Path text

`path_plain` holds exactly when every byte is printable ASCII (32 through
126 inclusive) and is not a backslash (92). This includes the empty list.
`display_path` emits such bytes as their corresponding characters and
encodes every other byte as literal backslash, `x`, and two lowercase
hex digits, high digit first. Thus the display is printable ASCII.
`unescape_path` reads the literal characters and `\xHH` escapes back into
bytes. Malformed escapes and non-printable characters return `None`.
This text conversion does not admit a filesystem path or grant access.

### 2.3 Completion laws

`parse_render_manifest_line` lets a reader recover every field supplied
by a writer, under the decimal checksum predicate. It checks neither
that the display names a file nor that the file matches the checksum.

```ken
pub theorem parse_render_manifest_line
      (line : ManifestLine)
    : IsTrue (manifest_checksum_decimal line)
      → Equal (Option ManifestLine) (parse_manifest_line (render_manifest_line line)) (Some ManifestLine line)
```

The five non-copy cases reduce after recognizing the fixed prefix. In
the copy case, the decimal premise establishes the trailing digit run,
then the fixed separator is recognized, then all remaining display
characters are preserved. The `render_decimal_digits` law in
[§59 §10](59-parsing-syntax-diagnostics.md#10-decimal-rendering) supplies
the premise for a copy line constructed with `render_decimal`.

No path-text round-trip law is exported. The attempted plain-path proof
stopped at conversion of an open `intToChar` application and did not close
at existing trust. The `\xHH` arm would additionally need facts about
`Int` division and remainder. No trusted fact was added. A later work
package must not introduce a trusted fact to prove either arm.

## 3. Client use and evidence boundary

The planned verifier reads `WORK/MANIFEST` under read-only authority and
parses all lines before giving a verdict. It unescapes copy displays and
compares the manifest's text with `render_decimal` of its checksum of the
corresponding published contents. Other line kinds are parsed, not checked
against file contents. The checksum and text laws do not establish that
files were opened, compared, or left unchanged by a program run.

Architect AC-0 (`evt_3779x1qh0v41`) checked `checksum_from_append`,
`render_decimal_digits`, and `parse_render_manifest_line` together in
scratch on `93570cfe8`: the exact trusted `GlobalId` set stayed unchanged
(114 → 114) across the load and client prefix. The parser accepted
`copy a checksum=5 checksum=7` as path display `a checksum=5` with
checksum `7`, and refused the first-separator claim under the same `Refl`
terminal.

Ergo QA ran `cat_mirror_manifest` at child `7ca1284` (`evt_12cb8x2jbw2m4`),
whose seven Ergo paths match the assembled candidate byte for byte. Both
tests passed. The open client composes `render_decimal_digits` with
`parse_render_manifest_line` across the split packages. The exact trusted
`GlobalId` set (114 entries) was unchanged at each of the three package
loads and after elaborating the client.
This is package-test evidence, not a CLI or official conformance run.
The plain-path law was not delivered.
