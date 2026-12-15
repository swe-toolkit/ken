# Checksum files with CRC-32

Run from the filesystem grant root:

```sh
ken run examples/cksum/cksum.ken -- -a crc32b FILE...
```

Each `FILE` is relative to that root. For each one, in order, `cksum` prints
`CRC SIZE FILE`, separated by single spaces: the CRC-32 of the file's bytes in
decimal, the file's size in bytes, and its name as given. The CRC is the
reflected IEEE CRC-32 of `Protocol.Encoding.Crc32`, the one GNU `cksum -a
crc32b` prints; for the nine bytes `123456789` it is `3421780262`, which is
`0xCBF43926`, and for an empty file it is `0`.

Each file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk is fed to `crc32_update` from the register the
chunk before left, starting from `crc32_init`, and `crc32_final` is applied
once, after the last chunk. Two laws of the package make this equal to the
checksum of the whole file:

- `crc32_update_append`: updating over two lists one after the other reaches
  the same register as updating over their concatenation, from any register,
  so where the reads split the file never changes the result;
- `crc32_append`: the one-shot `crc32` of a concatenation equals the chunked
  update finished once.

The `List UInt8 → List Octet` adapter (`octet_of`, LSB-first, matching
`MkOctet b0 … b7`) duplicates `Application.Service.Connection.from_host`,
the catalog's only public provider. It is local because importing that
module's closure raised `ken check` on this file from 6.3 s to 79.9 s.
It retires, by import, when `from_host` moves to `Protocol.Encoding`
beside `Octet`.

- **0:** Every file was summed.
- **1:** A file could not be opened or read. Stderr names it as given, as
  `cannot read file: FILE`, and the files after it are still summed.
- **2:** Invalid invocation: no file, no `-a crc32b`, or any other option or
  algorithm.
- **3:** A console write failed.

`-a crc32b` may be written `-acrc32b`, may come after the files, and may be
repeated. The entrypoint declares `program capabilities FS APartial`, so it
can read with the supplied capability but cannot write files. It uses the
interpreter and makes no native parity claim.

It differs from GNU `cksum` in these ways:

- Only `-a crc32b` is supported. Plain `cksum`, which prints the POSIX CRC,
  every other algorithm and every other option, `--tag` and `--untagged`
  included, exit 2 with usage. GNU exits 1 for an unknown option; this tool
  keeps head's scheme.
- There is no standard input: at least one file is required, and `-` is not a
  file name.
- An unreadable file is reported as `cannot read file: FILE`, the wording of
  the other example tools, where GNU prints `cksum: FILE: No such file or
  directory` or the system's reason.

**Time grows with the file (GAP).** On a 64 KiB file of varied bytes, read in
sixteen 4096-octet chunks, run locally with the debug build of `ken` on a shared
machine (load average about 2), `cksum` took 823 s with a peak RSS of 75 MiB,
and its line equalled GNU's. A 1 KiB file took 19 s and the four small files of
the tests about 11 s together, so the cost is about 12.5 ms per byte beyond some
6 s of checking and start-up. This is an end-to-end figure: reading, the
conversion to `Octet` and `crc32_update` were not timed separately, so no share
of it is attributed to one stage. Memory stays flat, because only the 32-bit
register and the size are carried between chunks. The fix belongs to the package
or the runtime, not to this tool. The tests therefore read their multi-chunk
files 61 octets at a time, on files of 256 and 600 octets. A file of 2^53 octets
or more is refused as exceeding the requested range.
