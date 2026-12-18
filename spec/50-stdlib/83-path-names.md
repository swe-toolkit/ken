# 83. Last component and parent prefix of a path

`Capability.Filesystem.Path.Name` provides the raw-byte operations behind
`basename` and `dirname`. They do not inspect the filesystem or decode
bytes as text. `dir_name` is not
`path_render (path_parent (path_parse p))`: for `//usr/lib`, `dir_name`
returns `//usr`, while the structured `Path` loses the leading slash
multiplicity and renders the parent as `/usr`.

## 1. Operations

```ken
pub fn base_name (path : Bytes) : Bytes
pub fn dir_name (path : Bytes) : Bytes
pub fn strip_suffix (suffix : Bytes) (name : Bytes) : Bytes
```

A slash is the byte `0x2F`. For an empty operand, `base_name` returns
empty bytes and `dir_name` returns `.`. If the operand consists of one
or more slashes only, both return a single `/`.

For every other operand, discard its trailing slashes. `base_name`
returns the last nonempty run of bytes other than slash. `dir_name`
removes that run and the entire slash run immediately before it:

- If there was no separator run, return `.`.
- If the separator run was the whole prefix before the last component,
  return `/`.
- Otherwise return the remaining prefix byte for byte, including any
  leading slashes and internal repeated slashes.

Neither operation treats `.` or `..` as special components. In
particular, `base_name` of `x/..` is `..`, not an empty component,
and `dir_name` of `x/..` is `x`.

`strip_suffix suffix name` removes a matching suffix only if the
remainder is nonempty. It leaves the name unchanged if the suffix is
absent or is the whole name; an empty suffix never changes the result.
Matching is byte-exact. This is a basename rule, not a general list
operation. A client that requests suffix removal calls it on the result
of `base_name`, after trailing slashes have already been removed.

Parsing options (`-a`, `-s`, `-z`), counting operands, reporting errors,
and writing the result terminator are client work.

## 2. Side conditions

The law types below use private notation. `list_all` is from
`Data.Collections.Derived`; `And` is the Omega conjunction from
`Core.Logic.Conjunction`. Use the structural `Bytes` view in
[§37.2.6](../30-surface/37-strings-collections.md).
The two single-byte results are written using `list_to_bytes` so their
structural views follow from `list_bytes_roundtrip`, without an extra
fact about conversion of a `Bytes` literal.

```ken
const name_slash_byte : UInt8 = path_slash_byte

const name_slash : Bytes = list_to_bytes (Cons UInt8 name_slash_byte (Nil UInt8))

const name_dot : Bytes = list_to_bytes (Cons UInt8 (46 : UInt8) (Nil UInt8))

fn name_is_slash (byte : UInt8) : Omega = Equal UInt8 byte name_slash_byte

fn name_is_not_slash (byte : UInt8) : Omega = name_is_slash byte → Bottom

fn name_all_slash (path : Bytes) : Omega =
  list_all UInt8 name_is_slash (bytes_to_list path)

fn name_no_slash (path : Bytes) : Omega =
  list_all UInt8 name_is_not_slash (bytes_to_list path)

fn name_nonempty (path : Bytes) : Omega =
  match bytes_to_list path {
    Nil ↦ Bottom;
    Cons _ _ ↦ Top
  }

fn name_last_non_slash (bytes : List UInt8) : Omega =
  match bytes {
    Nil ↦ Bottom;
    Cons byte rest ↦
      match rest {
        Nil ↦ name_is_not_slash byte;
        Cons _ _ ↦ name_last_non_slash rest
      }
  }

fn name_suffix_match (s : Bytes) (n : Bytes) (m : Bytes) : Omega =
  And (name_nonempty m) (Equal Bytes n (bytes_concat m s))
```

`name_last_non_slash (bytes_to_list d)` entails that `d` is nonempty and
its final byte is not a slash. A path contains a non-slash byte exactly
when `name_all_slash path → Bottom`: the list is finite and byte equality
is decidable. This premise excludes empty and all-slash paths.

The future package uses the existing byte conversions and concatenation
view. Its byte classifier reuses the Posix slash test when its visibility
is provided; the constant above denotes the slash byte in the law types,
not a second classifier. No existing Posix signature or law changes here.
The package must prove the laws without adding a primitive, class or
trusted fact.

## 3. Completion laws

```ken
pub theorem name_split (d : Bytes) (s : Bytes) (b : Bytes)
  (d_end : name_last_non_slash (bytes_to_list d))
  (s_nonempty : name_nonempty s) (s_slashes : name_all_slash s)
  (b_nonempty : name_nonempty b) (b_no_slash : name_no_slash b)
  : And
      (Equal Bytes (base_name (bytes_concat (bytes_concat d s) b)) b)
      (Equal Bytes (dir_name (bytes_concat (bytes_concat d s) b)) d)

pub theorem name_bare (b : Bytes)
  (b_nonempty : name_nonempty b) (b_no_slash : name_no_slash b)
  : And (Equal Bytes (base_name b) b) (Equal Bytes (dir_name b) name_dot)

pub theorem name_root (s : Bytes) (b : Bytes)
  (s_nonempty : name_nonempty s) (s_slashes : name_all_slash s)
  (b_nonempty : name_nonempty b) (b_no_slash : name_no_slash b)
  : And
      (Equal Bytes (base_name (bytes_concat s b)) b)
      (Equal Bytes (dir_name (bytes_concat s b)) name_slash)

pub theorem trailing_slash_inert (p : Bytes)
  (has_non_slash : name_all_slash p → Bottom)
  : And
      (Equal Bytes (base_name (bytes_concat p name_slash)) (base_name p))
      (Equal Bytes (dir_name (bytes_concat p name_slash)) (dir_name p))

pub theorem suffix_strip (s : Bytes) (n : Bytes)
  : And
      ((m : Bytes) → name_suffix_match s n m → Equal Bytes (strip_suffix s n) m)
      (((m : Bytes) → name_suffix_match s n m → Bottom) → Equal Bytes (strip_suffix s n) n)
```

`name_split` lets the client recover the component and the exact prefix
on either side of a nonempty separator run. `name_bare` fixes the current
parent for an operand with no separator. `name_root` distinguishes a name
attached to the root from a bare name. `trailing_slash_inert` lets a
client append a slash without affecting either operation when the path
contains a non-slash byte. `suffix_strip` gives the client the stripped
name when the nonempty remainder exists, and the original name otherwise.
For fixed `n` and `s` there is at most one such remainder, so the two
arms determine the operation outright.

The first four laws determine both name operations on every operand
containing a non-slash byte. Apply the trailing-slash law repeatedly to
reduce the operand to its longest prefix ending in a non-slash byte.
Its final slash-free run is nonempty and unique. With no prefix before
that run, `name_bare` applies. Otherwise the prefix ends in a unique
nonempty slash run. If nothing precedes that slash run, `name_root`
applies; otherwise `name_split` applies. Exactly one of these three
cases applies to the stripped operand. Empty and all-slash operands are
specified in §1 and pinned by the measured vectors, not by these laws.

## 4. Measured examples and refused alternatives

The table records GNU coreutils 9.7 `basename` and `dirname` output in
the C locale, without the command's final output newline. Empty denotes
zero bytes. Where two outputs are listed, they match the input order.

| Operand | `base_name` | `dir_name` |
|---|---|---|
| Empty | Empty | `.` |
| `/`, `//`, `///` | `/` | `/` |
| `a`, `a/`, `a//` | `a` | `.` |
| `/a`, `/a/`, `//a`, `///a` | `a` | `/` |
| `a/b`, `a/b/` | `b` | `a` |
| `/a/b//` | `b` | `/a` |
| `a/b/c` | `c` | `a/b` |
| `a//b/c` | `c` | `a//b` |
| `//usr/lib`, `//usr//lib//` | `lib` | `//usr` |
| `.`, `..` | `.`, `..` | `.` |
| `a/.`, `x/..` | `.`, `..` | `a`, `x` |
| `a//b` | `b` | `a` |
| `a///b//c///` | `c` | `a///b` |

| Operand | Suffix | Result after `base_name` then `strip_suffix` |
|---|---|---|
| `a.txt` | `.txt` | `a` |
| `.txt` | `.txt` | `.txt` |
| `/x/y.c/` | `.c` | `y` |
| `x.c` | Empty | `x.c` |
| `/` | `/` | `/` |

| Alternate behavior | Operand | Required | Refused | Law |
|---|---|---|---|---|
| Render the structured parent | `//usr/lib` | `//usr` | `/usr` | `name_split` |
| Remove the whole name as a suffix | `.txt` with suffix `.txt` | `.txt` | Empty | `suffix_strip` |
| Remove only the last separator slash | `a//b` | `a` | `a/` | `name_split` |
| Treat a root-attached name as bare | `/a` | `/` | `.` | `name_root` |
