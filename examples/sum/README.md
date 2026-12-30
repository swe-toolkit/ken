# Checksum files with BSD and System V sums

Run from the filesystem grant root:

```sh
ken run examples/sum/sum.ken -- [-r|-s] FILE...
```

Each `FILE` is relative to that root. For each one, in order, `sum` prints
one line: the checksum, the number of blocks and the name as given. The name
is printed even for a single file.

- **BSD**, the default and `-r`: the checksum zero-padded to five digits, a
  space, the count of 1024-octet blocks right-aligned in five columns, a space
  and the name. `abc` and a line feed give `08288     1 a.txt`.
- **System V**, `-s` and `--sysv`, which may be shortened to `--s`, `--sy`
  or `--sys` as in GNU: the checksum, the count of 512-octet
  blocks and the name, separated by single spaces. The same file gives
  `304 1 a.txt`.

The checksums and block counts are those of `Data.Binary.Sum`: `bsd_sum_from`
for BSD, `sysv_total_from` then `sysv_finish` for System V, and `sum_blocks`
with 1024 or 512. GNU coreutils 9.7 prints the same lines for every file the
tests name, including `seq 1 20000` (108894 octets), which gives
`01918   107` under `-r` and `52859 213` under `-s`.

Each file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk is fed to `bsd_sum_from` or `sysv_total_from`
from the state the chunk before left, starting from 0. The BSD state is
already the checksum; `sysv_finish` is applied to the System V total once,
after the last chunk. Two laws of the package make this equal to the checksum
of the whole file:

- `bsd_sum_chunked`: summing two lists one after the other from any state
  reaches the same state as summing their concatenation;
- `sysv_sum_chunked`: the same for the unfinished System V total.

So where the reads split the file never changes the result. The octet count
is kept beside the state and gives the block count at the end.

- **0:** Every file was summed.
- **1:** A file could not be opened or read. Stderr names it, as
  `sum: FILE: REASON`, and the files after it are still summed. `FILE` is
  quoted as GNU quotes it, by `shell_escape_bytes` from
  `Data.Text.ShellEscape`: bare when it needs no quotes, as `a.txt`, and
  otherwise quoted, as `'a:b'` and `"it's"`.
- **2:** Invalid invocation: no file, or an option other than `-r`, `-s` and
  `--sysv` or its abbreviations. Stderr shows `usage: sum [-r|-s] FILE...`.
- **3:** A console write failed.

Options may be clustered (`-rs`), may come after the files, and may repeat; the
last one chooses the algorithm, as in GNU. The entrypoint declares `program
capabilities FS APartial FollowWithinScope`, so it can read with the supplied
capability but cannot write files, and it follows a symbolic link that stays
under the working directory. A link that leaves it is refused. `RootExecution
Allow` lets root run it. It uses the interpreter and makes no native parity
claim.

It differs from GNU `sum` in these ways:

- There is no standard input: at least one file is required, and `-` is not
  a file name. `--` is not accepted either.
- An unknown option, `--help` and `--version` included, exits 2 with usage.
  GNU exits 1 for an unknown option; this tool keeps the cksum scheme.
- `REASON` is the system's wording for the error, as in GNU. Ken's own refusals,
  such as for an absolute path, `..` or a symbolic link that leaves the working
  directory, print `Capability denied` or `Capability revoked`; GNU opens such a
  path. A failure that carries no host error is reported as `cannot read file`.

**Time and memory.** Run locally with the debug build of `ken` on a shared
machine, one run at a time, the 108894-octet file took 22 to 25 s under either
algorithm with a peak RSS of 74 MiB, and a 16384-octet file about 9 s. About
6 s of that is checking and start-up, so the cost is roughly 0.16 ms per
octet. This is an end-to-end figure; reading, conversion to a list and
summing were not timed separately. Memory stays flat, because only the
state and the octet count are carried between chunks. A file of 2^53 octets
or more is refused as exceeding the requested range.
