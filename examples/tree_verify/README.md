# Verify a finished tree mirror

Run from the same filesystem grant root used for `tree_mirror`:

```sh
ken run examples/tree_verify/tree_verify.ken -- DEST WORK
```

`DEST` and `WORK` are relative to that root. The verifier reads
`WORK/MANIFEST`, checks the `tree_mirror` header and parses every action line
before opening any published file. It decodes the path on each `copy` line,
rereads that file under `DEST`, and compares its rolling checksum with the
manifest's decimal checksum. Other action lines are checked for syntax but do
not trigger reads. The manifest does not record the expected size, and the
verifier neither accepts a source tree nor compares sizes.

- **0:** All listed copies matched. Stdout reports `verified copies: N`.
- **1:** A published file could not be read or its checksum differed. Stderr
  names the path as written in the manifest.
- **2:** Invalid invocation or unreadable or malformed manifest. A malformed
  line is reported by its 1-based line number, with the header at line 1.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS ReadOnly` and receives
`ProgramCaps ReadOnly`. It can read with the supplied capability but cannot
pass it to a filesystem writer requiring `Cap FullAccess`. The verifier uses the
interpreter; it makes no native parity claim.

The verifier checks the copies listed in a finished, stable mirror. It does
not check for unlisted files, authenticate the manifest, or make reads into an
atomic snapshot. The checksum is not cryptographic.
