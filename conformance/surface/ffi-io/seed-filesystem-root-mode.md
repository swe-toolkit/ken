# Filesystem root mode change — seed case

### surface/ffi-io/filesystem-root-mode-lock-can-be-undone

- spec: `38 §1.12`.
- given: in both the interpreter and native lanes, create a fresh test-owned
  root `dir1` at decimal mode 457 (POSIX 0711) under an unprivileged
  effective user. Put file `child` with bytes `b"before"` and symlink
  `self -> .` in it. Run a program with
  `program capabilities FS FullAccess "dir1" FollowWithinScope` that calls
  `change_mode . 0`, `readFile child`, `read_directory self`,
  `file_metadata .`, `change_mode . 457`, and `readFile child` in that order.
  The harness retains a directory handle and records the outputs and final
  mode before cleanup. An unconditional cleanup guard restores mode 457
  through the handle before any assertion or fixture removal, including when
  a lane fails.
- expect: interpreter and native agree. Both `change_mode` calls return
  `Ok Unit`. With mode 0, `readFile child` and `read_directory self` return
  `PermissionDenied`, while `file_metadata .` succeeds and describes the root.
  After `change_mode . 457`, `readFile child` returns `b"before"`; the host-side
  test observes final root mode 457 outside the program.
- why: the held root needs no search permission to describe itself or change
  its mode. Taking search permission away blocks lookups below it and through
  a link back to it, but the same held root can restore that permission.
