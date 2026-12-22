# Apparent disk usage seed

## stdlib/filesystem/apparent-usage-postorder-and-identity

- spec: [§91, Apparent disk usage][contract], §§1–4.
- given: the checked fixture forest below, composed with the listed report
  choices on each row.
- expect: `ken run` exits 0 with empty stderr and writes the concatenation
  of the expected byte strings in table order. `\t` is a tab and `\n` a
  newline; no case markers or extra separators are emitted.
- why: a repeated directory and a new zero-total directory differ, and
  skipping an entry must not record any key from below it.

GNU observations are from coreutils 9.7 (Debian 9.7-3), C locale, x86-64,
on tmpfs with root order `top3,c,a` and `a` order `sym,f5,b`. In
`a`, `sym` points to `f5`, `c/hard5` is another name for `a/f5`, and `d`
holds a 4-byte file and another name for `a/b/g1500`. The fixture adds
`empty` only after the root rows and `d` only for the last GNU row. Device
is constant within this fixture; the `Int` keys name normalized inodes.

| Output name | GNU invocation | Exact bytes |
| --- | --- | --- |
| `default_root` | `du -b .` | `5\t./c\n1500\t./a/b\n1502\t./a\n1510\t.\n` |
| `across_siblings` | `du -b a c` | `1500\ta/b\n1507\ta\n0\tc\n` |
| `repeat_file` | `du -b a/f5 c/hard5` | `5\ta/f5\n` |
| `all_links_root` | `du -lb .` | `5\t./c\n1500\t./a/b\n1507\t./a\n1515\t.\n` |
| `all_root` | `du -ab .` | `3\t./top3\n5\t./c/hard5\n5\t./c\n2\t./a/sym\n1500\t./a/b/g1500\n1500\t./a/b\n1502\t./a\n1510\t.\n` |
| `summary_siblings` | `du -sb a c` | `1507\ta\n0\tc\n` |
| `total_siblings` | `du -bc a c` | `1500\ta/b\n1507\ta\n0\tc\n1507\ttotal\n` |
| `total_repeat_file` | `du -bc a/f5 c/hard5` | `5\ta/f5\n5\ttotal\n` |
| `empty_dir` | `du -b empty` | `0\tempty\n` |
| `symlink_operand` | `du -ab a/sym` | `2\ta/sym\n` |
| `repeat_dir_summary` | `du -sb a a` | `1507\ta\n` |
| `seen_dir_as_operand` | `du -b a a/b` | `1500\ta/b\n1507\ta\n` |
| `seen_dir_as_child` | `du -b a/b a` | `1500\ta/b\n7\ta\n` |
| `repeat_dir_grand` | `du -sbc a a` | `1507\ta\n1507\ttotal\n` |
| `repeat_dir_links` | `du -slb a a` | `1507\ta\n1507\ta\n` |
| `repeat_dir_links_grand` | `du -lbc a a` | `1500\ta/b\n1507\ta\n1500\ta/b\n1507\ta\n3014\ttotal\n` |
| `empty_after_other_links` | `du -b d a c` | `1504\td\n0\ta/b\n7\ta\n0\tc\n` |
| `absent_is_never_seen` | Ken-only, no GNU oracle | `3\tabsent/x\n3\tabsent/y\n6\tabsent\n` |
| `skipped_does_not_record_children` | Ken-only, hidden key control | `0\tfirst\n11\tlater\n` |

The code is a seed adapter, not the `du` client. Extract the fence to a
`.ken` file under the checkout, then run it with `ken run`. Its unary
conversion is only for the small fixture totals; the package does not
convert report totals to unary. The runner writes once to stdout and
performs no filesystem operation. It does not use its entrypoint
capability argument.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Core.Classes.LawfulClasses (DecEq_instance_Int)

import Data.Filesystem.ApparentUsage
  (Walk,
    WalkEnd,
    WalkFile,
    WalkDirectory,
    WalkLine,
    WalkRow,
    first_visits,
    walk_total,
    walk_lines)

import Data.Numeric.Binary (BinNat, bin_of_digits, nat_of_bin)

const end : Walk Bytes Int = WalkEnd Bytes Int

fn key (inode : Int) : Option Int = Some Int inode

fn count (digits : Bytes) : BinNat = bin_of_digits (bytes_to_list digits)

fn leaf (name : Bytes) (digits : Bytes) (id : Int) (next : Walk Bytes Int) : Walk Bytes Int =
  WalkFile Bytes Int name (count digits) (key id) next

fn named_b (path : Bytes) (g : Bytes) (next : Walk Bytes Int) : Walk Bytes Int =
  WalkDirectory Bytes Int path (key 4) (leaf g b"1500" 5 end) next

fn named_a
      (path : Bytes) (sym : Bytes) (f : Bytes) (b : Bytes) (g : Bytes) (next : Walk Bytes Int)
    : Walk Bytes Int =
  WalkDirectory Bytes Int path (key 1) (leaf sym b"2" 3 (leaf f b"5" 2 (named_b b g end))) next

fn named_c (path : Bytes) (hard : Bytes) (next : Walk Bytes Int) : Walk Bytes Int =
  WalkDirectory Bytes Int path (key 6) (leaf hard b"5" 2 end) next

fn dir_a (next : Walk Bytes Int) : Walk Bytes Int =
  named_a b"a" b"a/sym" b"a/f5" b"a/b" b"a/b/g1500" next

fn dir_b (next : Walk Bytes Int) : Walk Bytes Int = named_b b"a/b" b"a/b/g1500" next

fn dir_c (next : Walk Bytes Int) : Walk Bytes Int = named_c b"c" b"c/hard5" next

fn dir_d (next : Walk Bytes Int) : Walk Bytes Int =
  WalkDirectory
    Bytes
    Int
    b"d"
    (key 9)
    (leaf b"d/d4" b"4" 10 (leaf b"d/link1500" b"1500" 5 end))
    next

const root : Walk Bytes Int =
  WalkDirectory
    Bytes
    Int
    b"."
    (key 7)
    (leaf
      b"./top3"
      b"3"
      8
      (named_c
        b"./c"
        b"./c/hard5"
        (named_a b"./a" b"./a/sym" b"./a/f5" b"./a/b" b"./a/b/g1500" end)))
    end

const ac : Walk Bytes Int = dir_a (dir_c end)

const aa : Walk Bytes Int = dir_a (dir_a end)

const ab : Walk Bytes Int = dir_a (dir_b end)

const ba : Walk Bytes Int = dir_b (dir_a end)

const linked : Walk Bytes Int = leaf b"a/f5" b"5" 2 (leaf b"c/hard5" b"5" 2 end)

const empty : Walk Bytes Int = WalkDirectory Bytes Int b"empty" (key 11) end end

const absent : Walk Bytes Int =
  WalkDirectory
    Bytes
    Int
    b"absent"
    (None Int)
    (WalkFile Bytes Int b"absent/x" (count b"3") (None Int)
    (WalkFile Bytes Int b"absent/y" (count b"3") (None Int)
    end))
    end

const invisible : Walk Bytes Int =
  WalkDirectory Bytes Int b"first" (key 12) end
  (WalkDirectory Bytes Int b"repeat" (key 12) (leaf b"repeat/hidden" b"7" 13 end)
  (leaf b"later" b"11" 13 end))

data Display = Default | All | Summary

fn signed_fixture_size (n : Nat) : Int =
  match n {
    Zero ↦ (0 : Int);
    Suc rest ↦ add_int (1 : Int) (signed_fixture_size rest)
  }

fn format_line (size : BinNat) (path : Bytes) : Bytes =
  let decimal : Bytes =
    bytes_encode (list_char_to_string (render_decimal (signed_fixture_size (nat_of_bin size))))
  in
    bytes_concat decimal (bytes_concat b"\t" (bytes_concat path b"\n"))

fn show_at_depth (mode : Display) (depth : Nat) (directory : Bool) : Bool =
  match depth {
    Zero ↦ True;
    Suc more ↦
      match mode {
        Default ↦ directory;
        All ↦ True;
        Summary ↦ False
      }
  }

fn render_rows (mode : Display) (rows : List (WalkLine Bytes)) : Bytes =
  match rows {
    Nil ↦ b"";
    Cons head tail ↦
      match head {
        WalkRow depth directory size path ↦
          match show_at_depth mode depth directory {
            True ↦ bytes_concat (format_line size path) (render_rows mode tail);
            False ↦ render_rows mode tail
          }
      }
  }

fn render_walk (mode : Display) (grand : Bool) (tree : Walk Bytes Int) : Bytes =
  let lines : Bytes =
    render_rows mode (walk_lines Bytes Int tree)
  in
    match grand {
      False ↦ lines;
      True ↦ bytes_concat lines (format_line (walk_total Bytes Int tree) b"total")
    }

fn report (links : Bool) (mode : Display) (grand : Bool) (tree : Walk Bytes Int) : Bytes =
  match links {
    True ↦ render_walk mode grand tree;
    False ↦ render_walk mode grand (first_visits Bytes Int DecEq_instance_Int tree)
  }

const default_root : Bytes = report False Default False root

const across_siblings : Bytes = report False Default False ac

const repeat_file : Bytes = report False Default False linked

const all_links_root : Bytes = report True Default False root

const all_root : Bytes = report False All False root

const summary_siblings : Bytes = report False Summary False ac

const total_siblings : Bytes = report False Default True ac

const total_repeat_file : Bytes = report False Default True linked

const empty_dir : Bytes = report False Default False empty

const symlink_operand : Bytes = report False All False (leaf b"a/sym" b"2" 3 end)

const repeat_dir_summary : Bytes = report False Summary False aa

const seen_dir_as_operand : Bytes = report False Default False ab

const seen_dir_as_child : Bytes = report False Default False ba

const repeat_dir_grand : Bytes = report False Summary True aa

const repeat_dir_links : Bytes = report True Summary False aa

const repeat_dir_links_grand : Bytes = report True Default True aa

const empty_after_other_links : Bytes = report False Default False (dir_d ac)

const absent_is_never_seen : Bytes = report False All False absent

const skipped_does_not_record_children : Bytes = report False All False invisible

fn concatenate (rows : List Bytes) : Bytes =
  match rows {
    Nil ↦ b"";
    Cons row rest ↦ bytes_concat row (concatenate rest)
  }

const seed_bytes : Bytes =
  concatenate
    (Cons Bytes default_root
    (Cons Bytes across_siblings
    (Cons Bytes repeat_file
    (Cons Bytes all_links_root
    (Cons Bytes all_root
    (Cons Bytes summary_siblings
    (Cons Bytes total_siblings
    (Cons Bytes total_repeat_file
    (Cons Bytes empty_dir
    (Cons Bytes symlink_operand
    (Cons Bytes repeat_dir_summary
    (Cons Bytes seen_dir_as_operand
    (Cons Bytes seen_dir_as_child
    (Cons Bytes repeat_dir_grand
    (Cons Bytes repeat_dir_links
    (Cons Bytes repeat_dir_links_grand
    (Cons Bytes empty_after_other_links
    (Cons Bytes absent_is_never_seen
    (Cons Bytes skipped_does_not_record_children
    (Nil Bytes))))))))))))))))))))

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout seed_bytes))
    (λwritten.
      match written {
        Err reason ↦ host_pure APartial ExitCode (ExitCode.Failure 3);
        Ok done ↦ host_pure APartial ExitCode ExitCode.Success
      })
```

[contract]: ../../../spec/50-stdlib/91-apparent-usage.md
