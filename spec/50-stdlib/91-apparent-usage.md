# 91. Apparent disk usage

`Data.Filesystem.ApparentUsage` computes the apparent sizes and ordered
report lines of a walk supplied by a caller. It never reads filesystem
metadata or inspects path labels.

## 1. Walk and operations

```ken
pub data Walk p k = WalkEnd
  | WalkFile p BinNat (Option k) (Walk p k)
  | WalkDirectory p (Option k) (Walk p k) (Walk p k)

pub data WalkLine p = WalkRow Nat Bool BinNat p

pub fn first_visits (p : Type) (k : Type) (d : DecEq k) (w : Walk p k) : Walk p k
pub fn walk_total (p : Type) (k : Type) (w : Walk p k) : BinNat
pub fn walk_lines (p : Type) (k : Type) (w : Walk p k) : List (WalkLine p)
```

`p` is the label type. With byte paths, labels are supplied byte for byte
by the caller, including any leading `./`. The last field is the next
sibling, and the penultimate field of a directory is its children. The
outer siblings are the operands, in command order, and siblings within a
directory are in the order supplied by the walk. The functions do not
sort. `WalkFile` represents any non-directory entry. In the measured
physical walk a symlink is a leaf supplied with its own length. A
directory has no size field: only its retained children contribute.

`k` is the identity type; `d` compares it. With `MkFileMetadata`
([§38](../30-surface/38-ffi-io.md)), a present key comprises device major,
device minor, and inode. `first_visits` starts with an empty seen list and
shares it across operands. An already seen key skips the entry, including
any children, without adding a key or producing a row. Otherwise the
entry is retained. Record a present key before processing its children,
then pass their resulting state to the next sibling. A key found only
under a skipped directory may never be visited.

`None` never matches and is never recorded. The entry survives identity
filtering, but normal report selection still applies. Missing identity
may count bytes twice rather than concealing an entry. This is a Ken
choice, not a claim based on a GNU observation.

## 2. Totals and row selection

`walk_total` adds the non-directory sizes from the supplied forest as
binary naturals ([§90](90-binary-naturals.md)). Each directory contributes
only its children. `walk_lines` emits each non-directory row at the point
of visit, and each directory row after its children, before the next
sibling. A row holds depth (`Zero` at an operand), a directory flag, the
entry's total, and its unchanged label. An empty retained directory has
a row at zero bytes; a skipped directory has no row.

For the measured apparent-size modes, select one forest and use it for
both row selection and the grand total:

- Without `-l`, use `first_visits d w`. With `-l`, use `w` unchanged.
- With `-a`, keep all rows. Without `-a` or `-s`, keep directories and
  depth-zero rows. With `-s`, keep only depth-zero rows, one per operand
  not skipped. Option conflicts and diagnostics are outside this package.
- With `-c`, append a `total` row with `walk_total` of the selected
  forest, not the sum of all displayed rows. The depth-zero sum already
  accounts for its descendants.

In the C-locale `-b` reports pinned by the seed, decimal bytes precede a
tab, the path label, and a newline. A human-size client can supply a
binary total to [§89](89-human-size.md) when it satisfies that domain.
The package itself has no options, output policy, or path construction.
Walking, metadata acquisition, and diagnostics are client work. Under
`NoFollow`, `file_metadata` on a final symlink without a trailing `/` or
`/.` reports the link's own kind and length. The disallowed suffixes and
any earlier-component symlink yield `CapabilityDenied` (see
[§38 §1.12](../30-surface/38-ffi-io.md#112-strict-isolated-io-vocabulary-increment-3a)).

## 3. Proof notation

The law statements use `visit_from`, the operation with an incoming seen
list, and `WalkVisited kept seen`, its two results. `kept_walk` and
`kept_seen` select those results. `walk_seen` tests identity membership;
`remember` prepends a present identity and leaves the list unchanged for
`None`. The keep equations abbreviate the following two reconstructions:

- `keep_file p k path size id tail` places the current file before
  `kept_walk p k tail` and returns `kept_seen p k tail`.
- `keep_from_directory p k d path id children rest seen` visits the
  children from `remember k id seen`, visits `rest` from the children's
  final seen list, and rebuilds the directory with both surviving forests
  and the final seen list from `rest`.

`walk_distinct` runs a separate preorder check starting with no keys;
it rejects at a repeated present identity without pruning and succeeds
only if every entry passes. `walk_lines_at` gives the starting depth
used internally by `walk_lines`. `operand_line_total` adds just the
size fields at depth zero. `walk_nat_sum` adds file sizes via `nat_of_bin`
and has no directory own-size term; it is for reasoning, not execution on
large inputs.

## 4. Completion laws

**L1 — Skip.** A seen entry acts exactly like its next sibling with the
original seen list, so a repeated directory cannot leak a descendant.

```ken
pub theorem walk_skip_file
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (size : BinNat)
      (id : Option k)
      (rest : Walk p k)
      (seen : List k)
      (known : Equal Bool (walk_seen k d id seen) True)
    : Equal
        (WalkVisit p k)
        (visit_from p k d (WalkFile p k path size id rest) seen)
        (visit_from p k d rest seen)

pub theorem walk_skip_directory
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (seen : List k)
      (known : Equal Bool (walk_seen k d id seen) True)
    : Equal
        (WalkVisit p k)
        (visit_from p k d (WalkDirectory p k path id children rest) seen)
        (visit_from p k d rest seen)
```

**L2 — Keep.** Keep a first visit and record its key before processing
children or siblings.

```ken
pub theorem walk_keep_file
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (size : BinNat)
      (id : Option k)
      (rest : Walk p k)
      (seen : List k)
      (known : Equal Bool (walk_seen k d id seen) False)
    : Equal
        (WalkVisit p k)
        (visit_from p k d (WalkFile p k path size id rest) seen)
        ((keep_file p k path size id (visit_from p k d rest (remember k id seen))))

pub theorem walk_keep_directory
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (seen : List k)
      (known : Equal Bool (walk_seen k d id seen) False)
    : Equal
        (WalkVisit p k)
        (visit_from p k d (WalkDirectory p k path id children rest) seen)
        ((keep_from_directory p k d path id children rest seen))
```

**L3 — Distinct.** The filtered forest passes the no-repeat check.

```ken
pub theorem walk_first_visits_distinct
      (p : Type) (k : Type) (d : DecEq k) (w : Walk p k)
    : IsTrue (walk_distinct p k d (first_visits p k d w))
```

**L4 — Fixed point.** A duplicate-free input is unchanged; the filter
may not discard an eligible entry.

```ken
pub theorem walk_first_visits_fixed
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (w : Walk p k)
      (distinct : IsTrue (walk_distinct p k d w))
    : Equal (Walk p k) (first_visits p k d w) w
```

**L5 — Directory total.** The postorder directory row carries exactly
the sum of the children as supplied to reporting.

```ken
pub theorem walk_directory_line
      (p : Type)
      (k : Type)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (depth : Nat)
    : Equal
        (List (WalkLine p))
        (walk_lines_at p k (WalkDirectory p k path id children rest) depth)
        (list_append
          (WalkLine p)
          (walk_lines_at p k children (Suc depth))
          (Cons
            (WalkLine p)
            (WalkRow p depth True (walk_total p k children) path)
            (walk_lines_at p k rest depth)))
```

**L6 — Operand sum.** Summarizing does not change the grand total.

```ken
pub theorem walk_operand_sum
      (p : Type) (k : Type) (w : Walk p k)
    : Equal BinNat (operand_line_total p (walk_lines p k w)) (walk_total p k w)
```

**L7 — Meaning.** The binary total denotes the plain `Nat` sum of the
file sizes.

```ken
pub theorem walk_total_meaning
      (p : Type) (k : Type) (w : Walk p k)
    : Equal Nat (nat_of_bin (walk_total p k w)) (walk_nat_sum p k w)
```

## 5. Evidence and cost

The [byte seed][seed] uses GNU coreutils 9.7 in the C locale, including
both orders of a parent and its already visited subdirectory. In
`du -b a/b a`, the subdirectory's row and its 1500 bytes occur only under
the first operand; the later `a` row has 7 bytes. A new directory with
already counted children still reports zero. These are observations on
the supplied fixtures, not a specification of the filesystem walk.

Identity lookup with a list takes quadratic work in the worst case for
constant-cost comparisons. Row construction can also revisit child
lists and totals at multiple depths. There is no new host operation,
primitive, or trust assumption.

[seed]: ../../conformance/stdlib/filesystem/seed-apparent-usage.md
