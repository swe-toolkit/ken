#!/usr/bin/env python3
"""Audit repo inputs observed by executed test targets and rustc dep-info.

This checks file syscalls made in a CI run, including failed probes and child
processes, not paths reachable only under other cfgs, envs or test filters.
The literal preflight census is separate from this runtime boundary.
"""
import argparse
import ast
from bisect import bisect_left
import collections
from dataclasses import dataclass, replace
import itertools
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile

from ci_audit_exclusions import read_exclusions, validate_exclusions
from ci_group_selection import (GLOBAL, binary_lane, full_run_input, metadata_targets,
                                projection, workspace_consumers, z3)
from ci_read_sets import (MEMBERSHIP, ROOTS, artifact_declarations, covers, executor_owners, membership_rows,
                          read_inventory, validate_consumer_membership, validate_inventory)


class AuditError(ValueError):
    pass


class TraceAuditError(AuditError):
    def __init__(self, trace, detail):
        super().__init__(detail)
        self.trace = trace


class OpaqueRecordError(AuditError):
    """An identity-free entry that no recorded fact shows did not execute."""
    def __init__(self, line, source, group, members):
        super().__init__(f"audit inconclusive (opaque record) without known group exit: {line!r}")
        self.line, self.source, self.group, self.members = line, source, group, members


ERROR_TRACE_BYTES = 8 * 1024 * 1024
# How many records to print around an inconclusive opaque record.
CONTEXT_BEFORE, CONTEXT_AFTER, CONTEXT_LAST = 20, 60, 20


def save_error_trace(trace, report):
    """Keep one offending trace per report in the existing artifact directory."""
    out = report.with_name(report.name + '.error-trace')
    fd = os.open(trace, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, 'rb') as raw:
        info = os.fstat(raw.fileno())
        if not stat.S_ISREG(info.st_mode):
            raise AuditError('offending trace is not a regular file')
        if info.st_size <= ERROR_TRACE_BYTES:
            out.write_bytes(raw.read(ERROR_TRACE_BYTES))
        else:
            # Keep the producer header and trace tail; say what was omitted.
            marker = f'\n# truncated raw trace (original {info.st_size} bytes)\n'.encode()
            head = (ERROR_TRACE_BYTES - len(marker)) // 2
            tail = ERROR_TRACE_BYTES - len(marker) - head
            with out.open('wb') as evidence:
                evidence.write(raw.read(head))
                evidence.write(marker)
                raw.seek(-tail, os.SEEK_END)
                evidence.write(raw.read(tail))
    return out


# (path argument, associated dirfd argument if any). Do not search arbitrary
# quoted strings (exec argv, symlink payloads, readlink results) for paths.
DIRECT = frozenset("access acct chdir chmod chown chroot creat execve getxattr "
                   "lchown lgetxattr link listxattr llistxattr lremovexattr lsetxattr "
                   "lstat mkdir mknod open readlink removexattr rename rmdir setxattr "
                   "stat statfs swapoff swapon truncate umount2 unlink uselib utime utimes".split())
AT = frozenset("execveat faccessat faccessat2 fchmodat fchmodat2 fchownat "
               "fstatat64 futimesat mkdirat mknodat name_to_handle_at newfstatat openat "
               "openat2 readlinkat statx unlinkat utimensat".split())
PATH_ARGS = {**{name: ((0, None),) for name in DIRECT},
             **{name: ((1, 0),) for name in AT},
             "rename": ((0, None), (1, None)), "link": ((0, None), (1, None)),
             "renameat": ((1, 0), (3, 2)), "renameat2": ((1, 0), (3, 2)),
             "linkat": ((1, 0), (3, 2)), "symlink": ((1, None),), "symlinkat": ((2, 1),),
             "inotify_add_watch": ((1, None),), "fanotify_mark": ((4, 3),)}
CALL = re.compile(r"(?:\[pid\s+(\d+)\]|(\d+))?\s*(\w+)\((.*)\)\s+=\s+(.*)$")
PROBES = frozenset("chdir readlink readlinkat stat lstat newfstatat fstatat64 statx access faccessat faccessat2".split())
START = re.compile(r"(\d+)\s+(\w+)\((.*)\s*<unfinished \.\.\.>$")
RESUME = re.compile(r"(\d+)\s+<\.\.\. (\w+) resumed>(.*)$")
DETACHED = re.compile(r"(\d+)\s+(\w+)\((.*)\s*<detached \.\.\.>$")
NONRETURN = {"?", "? <unavailable>"}
OPAQUE_CALL = re.compile(r"(\d+)\s+\?\?\?\(\)\s+=\s+(\?|\? <unavailable>)$")
# What each call says that sends SIGKILL to one process. A pidfd names its process
# only if strace could look it up, which it does for each call anew.
KILL_ARGS = {"kill": re.compile(r"(\d+), SIGKILL$"),
             "pidfd_send_signal": re.compile(r"\d+<pid:(\d+)>, SIGKILL, NULL, 0$")}
OPAQUE_START = re.compile(r"(\d+)\s+\?\?\?\(\s*<unfinished \.\.\.>$")
OPAQUE_END = re.compile(r"(\d+)\s+<\.\.\. \?\?\? resumed>\)\s+= \?$")
EXITED = re.compile(r"(\d+)\s+\+\+\+ exited with \d+ \+\+\+$")
KILLED = re.compile(r"(\d+)\s+\+\+\+ killed by (SIG[A-Z0-9_]+)(?: \(core dumped\))? \+\+\+$")
SUPERSEDED = re.compile(r"(\d+)\s+\+\+\+ superseded by execve in pid (\d+) \+\+\+$")
TID_PREFIX = re.compile(r"(?:\[pid\s+(\d+)\]|(\d+))\s+")
# Group 1: a signal-delivery stop's signal; group 2: a group-stop's signal.
SIGNAL = re.compile(r"\d+\s+--- (?:(SIG[A-Z0-9_]+) \{.*\}|stopped by (SIG[A-Z0-9_]+)) ---$")
CHILD_TID = re.compile(r"[1-9]\d*$")
CLONE_FLAG = re.compile(r"[A-Z][A-Z0-9_]*")
ERRNO_RESULT = re.compile(r"-1 [A-Z][A-Z0-9_]*(?: \(.*\))?$")
# What strace prints for a call that a signal ended before it did anything. The kernel
# then ends it with EINTR or makes it again, which has a record of its own.
RESTART_RESULT = re.compile(
    r"\? (?:ERESTARTSYS|ERESTARTNOINTR|ERESTARTNOHAND|ERESTART_RESTARTBLOCK)(?: \(.*\))?$")
FILE_RESULT = re.compile(r"-?\d+(?:<.*>(?:\(deleted\))?)?$")
C_STRING = re.compile(r'"(?:[^"\\]|\\.)*"\Z')
# How strace prints a path of 4,096 octets or more. The kernel refuses such a path
# as a whole, before it looks up any part of it. A path with one component that is
# too long is printed uncut: there the directories in front of it were looked up.
CUT_PATH = re.compile(r'"(?:[^"\\]|\\.)*"\.\.\.\Z')


def arguments(text):
    """Split only the outer call arguments, not the kernel data structures."""
    start = 0
    depths = []
    quote = False
    skip = False
    for i, c in enumerate(text):
        if skip:
            skip = False
        elif quote:
            if c == '"':
                quote = False
            elif c == "\\":
                skip = True
        elif depths and depths[-1] == ">":
            if c == ">":
                depths.pop()
        elif c == '"':
            quote = True
        elif c in "[{(<":
            depths.append("]})>"["[{(<".index(c)])
        elif depths and c == depths[-1]:
            depths.pop()
        elif c == "," and not depths:
            yield text[start:i].strip()
            start = i + 1
    if quote or depths:
        raise AuditError(f"unbalanced syscall arguments: {text}")
    yield text[start:].strip()


def file_name(arg):
    if not C_STRING.fullmatch(arg):
        raise AuditError(f"undecodable file argument: {arg}")
    # strace emits octal bytes for non-ASCII filenames.
    return os.fsdecode(ast.literal_eval("b" + arg))


def path_operands(syscall, args, cwd, *, completed=False, null_statx=None, parse_error=None, too_long=False):
    # A bad operand must not hide independently decoded siblings. Still fail
    # the record after yielding those reads if any operand was unresolved.
    error = parse_error
    for index, fd in PATH_ARGS[syscall]:
        try:
            arg = args[index]
            descriptor = args[fd] if fd is not None else None
            if too_long and CUT_PATH.fullmatch(arg):
                continue  # This operand was never looked up. Its siblings are judged as usual.
            if arg == "NULL":
                # Only tolerate statx with decoded zero flags. AT_EMPTY_PATH
                # can access the dirfd itself even when pathname is NULL.
                if (syscall == "statx" and null_statx is not None and len(args) >= 4
                        and args[2] in {"0", "AT_STATX_SYNC_AS_STAT"}):
                    null_statx()
                    continue
                flag_index = {"statx": 2, "newfstatat": 3, "fstatat64": 3}.get(syscall)
                # A completed utimensat with a NULL pathname is futimens: it
                # acts on its numeric fd, which is checked here as the
                # operand. AT_FDCWD and unfinished records stay undecodable.
                fd_only = (completed and syscall == "utimensat" and descriptor is not None
                           and re.fullmatch(r"\d+(?:<.*)?", descriptor))
                if not (fd_only or completed and flag_index is not None
                        and "AT_EMPTY_PATH" in args[flag_index].split("|")):
                    raise AuditError("undecodable file argument: NULL")
                path = ""
            else:
                path = file_name(arg)
            if completed and not path and descriptor and re.fullmatch(r"\d+<(?!/)[^>]+>", descriptor):
                continue  # AT_EMPTY_PATH on pipes, sockets, and anonymous descriptors.
            resolved = absolute(path, descriptor, cwd)
        except (ValueError, SyntaxError, IndexError) as detail:
            if error is None:
                error = detail
            continue
        yield path, descriptor, resolved
    if error is not None:
        raise error


def unfinished_reads(syscall, prefix, cwd, *, include_dirfd=False, null_statx=None):
    # A tracee reaped inside a syscall may lack a result. Consume only the
    # arguments needed for the input: trailing argv/flags may be absent.
    if syscall in FD_READS:
        descriptor = next(arguments(prefix))
        path = descriptor_path(descriptor)
        if path is None:
            raise AuditError(f"undecoded unfinished {syscall} fd: {descriptor}")
        yield Read(syscall, os.path.normpath(path), "?", fd_path=path)
        return
    if syscall not in PATH_ARGS:
        raise AuditError(f"unsupported unfinished file syscall: {syscall}")
    indexes = PATH_ARGS[syscall]
    needed = max(max(index, fd if fd is not None else index) for index, fd in indexes) + 1
    fields = arguments(prefix)
    args, parse_error = [], None
    try:
        args.extend(itertools.islice(fields, needed))
        # Read through the flag delimiter only for a NULL statx operand.
        # A normal pathname still needs no decoded trailing fields.
        if syscall == "statx" and null_statx is not None and args[1:] == ["NULL"]:
            args.extend(itertools.islice(fields, 2))
    except AuditError as error:
        parse_error = error
    try:
        for _, descriptor, resolved in path_operands(syscall, args, cwd, null_statx=null_statx,
                                                     parse_error=parse_error):
            if include_dirfd and descriptor is not None and (base := descriptor_path(descriptor)):
                yield Read(syscall, os.path.normpath(base), "?")
            yield Read(syscall, resolved, "?")
    except IndexError as error:
        raise AuditError(f"missing unfinished {syscall} path argument") from error


def descriptor_path(descriptor):
    # strace marks an unlinked file: after the brackets on an fd argument, inside
    # them on AT_FDCWD (the kernel's " (deleted)" readlink suffix).
    match = re.fullmatch(r"(?:AT_FDCWD|\d+)<(/.*?)(?: \(deleted\))?>(?:\(deleted\))?", descriptor)
    return match[1] if match else None


def absolute(path, dirfd, cwd):
    if os.path.isabs(path):
        return os.path.normpath(path)
    base = cwd if dirfd is None else descriptor_path(dirfd)
    if base is None:
        raise AuditError(f"undecoded dirfd for {path!r}: {dirfd}")
    return os.path.normpath(os.path.join(base, path))


def below(path, top):
    """`path` relative to the directory `top`, "." for `top` itself, or None if it is not in there.

    The answer of `Path.is_relative_to` with `Path.relative_to`, which reads the
    two as text too. Since Python 3.12 the first builds every parent of `path`,
    in a time that grows with the square of the depth.
    """
    path, top = str(Path(path)), str(top)
    if path == top:
        return "."
    prefix = top if top.endswith("/") else top + "/"
    return path[len(prefix):] if path.startswith(prefix) else None


@dataclass(frozen=True)
class Read:
    syscall: str
    path: str
    result: str
    flags: frozenset = frozenset()
    fd_path: str | None = None
    pid: str | None = None
    image: str | None = None
    parents: tuple = ()
    is_dir: bool = False
    empty_path: bool = False
    fd: int | None = None
    from_directory_open: bool = False


FD_READS = {"fstat", "getdents", "getdents64"}
LISTINGS = {"getdents", "getdents64"}


CREATION = {"clone", "clone3", "fork", "vfork"}
PROCESS = CREATION | {"exit", "exit_group", "wait4", "waitid", "waitpid", "kill", "tkill", "tgkill", "pidfd_send_signal"}
EXECS = {"execve", "execveat"}
ATTEMPTED_INPUT = PATH_ARGS.keys() | FD_READS
NEEDS_RESULT = ATTEMPTED_INPUT | CREATION | {"getcwd"}
FD_INVALIDATORS = {"close", "close_range", "dup2", "dup3", "io_uring_setup"}
TRACE_HEADER = "# ken-read-trace: "
FD_PROOF_SYSCALLS = FD_INVALIDATORS | {"%file", "%process", "fstat"}
DIRECTORY_OPEN_FLAGS = {"O_RDONLY", "O_DIRECTORY", "O_CLOEXEC", "O_NONBLOCK", "O_NOFOLLOW", "O_LARGEFILE", "O_PATH"}


def fd_number(descriptor):
    match = re.match(r"(\d+)(?:<|$)", descriptor)
    return int(match[1]) if match else None


def directory_open(read):
    return (read.syscall == "openat" and read.fd is not None and read.fd_path == read.path
            and {"O_RDONLY", "O_DIRECTORY"} <= read.flags <= DIRECTORY_OPEN_FLAGS)


ALL_FDS = (0, (1 << 32) - 1)


def invalidated_fds(syscall, argtext, *, unfinished):
    if syscall == "io_uring_setup":
        return ALL_FDS
    args = arguments(argtext)
    try:
        first = fd_number(next(args))
        if syscall == "close_range":
            last = next(args)
            end = ALL_FDS[1] if last == "~0U" else fd_number(last)
        else:
            if syscall in {"dup2", "dup3"}:
                first = fd_number(next(args))
            end = first
    except (AuditError, StopIteration):
        if not unfinished:
            raise
        return ALL_FDS
    if first is None or end is None:
        return ALL_FDS if unfinished or syscall == "close_range" else (1, 0)
    return first, end


def forget_fds(table, span):
    first, end = span
    for fd in tuple(table):
        if fd is not None and first <= fd <= end:
            del table[fd]


def creation_traces_child(syscall, args, line):
    # ptrace attaches a traced creator's child in copy_process unless
    # CLONE_UNTRACED, so any child that ran is recorded under its own TID.
    if syscall in {"fork", "vfork"}:
        return
    found = re.search(r"\bflags=([^,})]*)", args)
    names = found[1].split("|") if found else []
    decoded = names == ["0"] or (names and all(CLONE_FLAG.fullmatch(name) for name in names))
    if not decoded or "CLONE_UNTRACED" in names:
        raise AuditError(f"missing result for {syscall} without decoded traced-child flags: {line!r}")


def trace_records(lines, *, require_closed=True):
    # Hold records behind an unfinished creation. A child can report calls
    # before the parent's clone result names its TID. Emit fd invalidators at
    # entry too; ordinary unfinished reads still resolve at completion or EOF.
    pending = {}
    # Taking the first entry out of a plain dict walks over every entry taken
    # out before it, so a long queue would drain in quadratic time.
    queued = collections.OrderedDict()
    creations = set()
    opaque = {}
    paired, terminal = set(), set()
    root = None
    population, reaped, awaiting_reap, crossed = set(), set(), set(), set()
    unreturned, first_seen, named = {}, {}, set()
    for index, raw in enumerate(lines):
        detached = False
        line = raw.strip()
        if not line:
            continue
        if require_closed:
            # Count in raw order: queued calls can be yielded out of order
            # after a clone resumes. Only strace's reap records close a TID.
            if not (prefix := TID_PREFIX.match(line)) or prefix[1] is not None:
                raise AuditError(f"unrecognized strace record: {line!r}")
            tid = prefix[2]
            if root is None:
                root = tid
                named.add(tid)
            population.add(tid)
            if tid in reaped:
                raise AuditError(f"record after reap of TID {tid}: {line!r}")
            reap = EXITED.fullmatch(line) or SUPERSEDED.fullmatch(line) or KILLED.fullmatch(line)
            if not reap:
                first_seen.setdefault(tid, index)
            if tid in awaiting_reap and not reap:
                raise AuditError(f"record before reap after result placeholder of TID {tid}: {line!r}")
            if reap:
                reaped.add(tid)
            if signal := SIGNAL.fullmatch(line):
                if tid in pending or tid in opaque:
                    crossed.add(tid)
                stop = ("delivered", signal[1]) if signal[1] else ("stopped", signal[2])
                queued[index] = (tid, *stop, None, line)
                continue
            if OPAQUE_CALL.fullmatch(line):
                if tid in pending or tid in opaque:
                    raise AuditError(f"identity-free call after known unfinished entry: {line!r}")
                awaiting_reap.add(tid)
                queued[index] = (tid, "opaque call", "", None, line)
                continue
            if match := DETACHED.fullmatch(line):
                detached = True
                pid, syscall, args = match.groups()
                line = f"{pid} {syscall}({args.rstrip()}) = ?"
        if require_closed and (EXITED.fullmatch(line) or SUPERSEDED.fullmatch(line)):
            if tid in opaque:
                terminal.add(tid)
            queued[index] = (tid, "exited", "", None, line)
            while queued and (first := next(iter(queued))) not in creations:
                yield queued.pop(first)
            continue
        if (match := OPAQUE_START.fullmatch(line)) or (killed := KILLED.fullmatch(line)):
            if match:
                pid = match[1]
                if pid in pending or pid in opaque:
                    raise AuditError(f"second unfinished syscall: {line!r}")
                opaque[pid] = line
                # Name the TIDs with an exec entry still in flight. A
                # successful exec kills every other thread of its group.
                in_exec = frozenset(other for other, entry in pending.items() if entry[1] in EXECS)
                # Likewise each SIGKILL still being sent, by its sender.
                in_kill = frozenset((other, sent[1]) for other, entry in pending.items()
                                    if entry[1] in KILL_ARGS and (sent := KILL_ARGS[entry[1]].fullmatch(entry[2])))
                queued[index] = (pid, "???", (in_exec, in_kill), None, line)
            else:
                if killed[1] in opaque:
                    terminal.add(killed[1])
                queued[index] = (killed[1], "killed", killed[2], None, line)
            while queued and (first := next(iter(queued))) not in creations:
                yield queued.pop(first)
            continue
        if match := OPAQUE_END.fullmatch(line):
            pid = match[1]
            if pid not in opaque or pid in paired or pid in terminal:
                raise AuditError(f"unpaired, repeated, or late identity-free resume: {line!r}")
            paired.add(pid)
            if require_closed:
                crossed.discard(pid)
                awaiting_reap.add(pid)
            queued[index] = (pid, "??? resumed", "", None, line)
            while queued and (first := next(iter(queued))) not in creations:
                yield queued.pop(first)
            continue
        if opaque and (number := re.match(r"(?:\[pid\s+(\d+)\]|(\d+))\s+", line)):
            pid = number[1] or number[2]
            if original := opaque.get(pid):
                if EXITED.fullmatch(line):
                    terminal.add(pid)
                    queued[index] = (pid, "exited", "", None, line)
                    continue
                raise AuditError(f"syscall after identity-free unfinished record {original!r}: {line!r}")
        if match := START.fullmatch(line):
            pid, syscall, prefix = match.groups()
            if pid in pending:
                raise AuditError(f"second unfinished syscall: {line!r}")
            pending[pid] = (index, syscall, prefix.rstrip(), line)
            if syscall in CREATION:
                queued[index] = None
                creations.add(index)
            elif syscall in FD_INVALIDATORS or syscall == "exit_group":
                queued[index] = (pid, syscall, prefix.rstrip(), None, line)
                while queued and (first := next(iter(queued))) not in creations:
                    yield queued.pop(first)
            continue
        if match := RESUME.fullmatch(line):
            pid, syscall, suffix = match.groups()
            if pid not in pending or pending[pid][1] != syscall:
                raise AuditError(f"unpaired resumed call: {line!r}")
            began, _, prefix, _ = pending.pop(pid)
            crossed.discard(pid)
            if began in creations:
                index = began
                creations.remove(began)
            line = f"{pid} {syscall}({prefix}{suffix}"
        match = CALL.fullmatch(line)
        if not match:
            raise AuditError(f"unrecognized strace record: {line!r}")
        pid = match[1] or match[2] or "main"
        if pid in pending:
            raise AuditError(f"syscall before pending call resumed: {line!r}")
        syscall, args, result = match[3], match[4], match[5]
        if RESTART_RESULT.fullmatch(result):
            # It named its path, and gave no descriptor and no child: an error.
            result = "-1" + result[1:]
        if require_closed:
            if result in NONRETURN:
                if syscall in {"exit", "exit_group"} and not re.fullmatch(r"-?\d+", args):
                    raise AuditError(f"unrecognized terminal call: {line!r}")
                if syscall in CREATION:
                    if detached:
                        raise AuditError(f"missing result for detached {syscall}: {line!r}")
                    creation_traces_child(syscall, args, line)
                    unreturned[index] = pid
                    creations.add(index)  # hold later records for EOF attribution
                awaiting_reap.add(pid)
                result = "?"  # one census class, regardless of printed ending
            elif syscall in CREATION:
                if CHILD_TID.fullmatch(result):
                    population.add(result)
                    named.add(result)
                elif not ERRNO_RESULT.fullmatch(result):
                    raise AuditError(f"unrecognized creation result: {line!r}")
            elif syscall in NEEDS_RESULT and not (
                    FILE_RESULT.fullmatch(result) or ERRNO_RESULT.fullmatch(result)):
                raise AuditError(f"unrecognized file result: {line!r}")
        queued[index] = (pid, syscall, args, result, line)
        while queued and (first := next(iter(queued))) not in creations:
            yield queued.pop(first)
    if require_closed:
        if root is None or root not in reaped:
            raise AuditError(f"incomplete trace: root TID {root} missing reap record")
        if missing := population - reaped:
            raise AuditError(f"incomplete trace: missing reap records for TIDs {', '.join(sorted(missing))}")
        if crossed:
            raise AuditError(f"record before reap after unresumed call of TIDs {', '.join(sorted(crossed))}")
    unfinished = []
    for pid, (index, syscall, prefix, line) in pending.items():
        if require_closed and syscall in CREATION:
            creation_traces_child(syscall, prefix, line)
            unreturned[index] = pid
        record = (pid, syscall, prefix, "?" if require_closed else None, line)
        if index in creations:
            queued[index] = record
        elif syscall not in FD_INVALIDATORS and syscall != "exit_group":
            unfinished.append(record)
    if require_closed:
        adopted = {}
        for tid, first in first_seen.items():  # insertion order is trace order
            if tid in named:
                continue
            candidates = [i for i in unreturned if i < first and i not in adopted]
            if len(candidates) != 1:
                raise AuditError(f"unattributed TID {tid}: {len(candidates)} unreturned creations precede it")
            adopted[candidates[0]] = tid
        for index, child in adopted.items():
            pid, syscall, args, _, line = queued[index]
            queued[index] = (pid, syscall, args, child, line)
    yield from queued.values()
    yield from unfinished


def trace_body(lines):
    lines = iter(lines)
    first = next(lines, "")
    if first.startswith(TRACE_HEADER):
        return lines, set(first.removeprefix(TRACE_HEADER).strip().split(","))
    return itertools.chain([first], lines), set()


def trace_events(lines, initial_cwd, *, root=None, group_exit_unfinished=None,
                 tolerated_null_statx=None, require_closed=True):
    cwds, images, parents = {}, {}, {}
    fd_tables = {}
    pending_fds = {}
    groups, group_exits, killed_groups, discharged = {}, collections.defaultdict(set), set(), {}
    # Opaque entries without a prior group witness, in record order. Each may
    # still be discharged by its own fatal-signal reap (see the "killed" arm).
    # pid -> (entry line, group, group records since, signals delivered before, TIDs in exec,
    #         senders of a SIGKILL to the group, those of them whose signal is known to be sent)
    undischarged = {}

    def opaque_error(line, source, group, tid):
        members = {other for other, known in groups.items() if known == group} if group is not None else set()
        return OpaqueRecordError(line, source, group, frozenset(members | {tid}))

    reaped = set()
    delivered = collections.defaultdict(set)  # group -> signals with a delivery stop so far
    null_statx_tids = []
    first_record = True
    lines, traced = trace_body(lines)
    fd_protocol = FD_PROOF_SYSCALLS <= traced
    for pid, syscall, args, result, line in trace_records(lines, require_closed=require_closed):
        try:
            for _, pending_group, seen, *_ in undischarged.values():
                if groups.get(pid) == pending_group:
                    # Of another opaque entry, the thread that made it is what matters.
                    seen.append((syscall, pid if syscall == "???" else args))
            if syscall == "exited":
                reaped.add(pid)
            if syscall == "delivered" and (group := groups.get(pid)) is not None:
                delivered[group].add(args)
            if syscall in {"exited", "delivered", "stopped", "opaque call"}:
                continue  # census-only records, surfaced for the checks above
            if first_record and syscall in EXECS and pid.isdecimal():
                groups[pid] = pid
            first_record = False
            group = groups.get(pid)
            if syscall == "exit_group" and group is not None:
                group_exits[group].add(pid)
            if syscall == "killed":
                if (entry := undischarged.get(pid)) is not None:
                    # Discharge only if the group saw a delivery stop for this
                    # catchable signal before the entry, the entry's next
                    # record is this reap, and every group record since the
                    # entry, this one included, is a reap by the same signal.
                    _, _, since, before, _, _, sent = entry
                    if (args in before and args != "SIGKILL"
                            and all(seen == ("killed", args) for seen in since)):
                        del undischarged[pid]
                        discharged[pid] = "killed"
                    # SIGKILL has no delivery stop. Its witness is the sender:
                    # a kill of this process was in flight at the entry and,
                    # before the entry ended, returned 0 or, sent by the
                    # process itself, did not return (see "??? resumed"). All
                    # that is before this reap, and the group shows only that
                    # end and SIGKILL reaps in between. The kernel skips a call
                    # whose entry stop a fatal signal ends.
                    elif (args == "SIGKILL" and sent
                            and all(seen in {("killed", args), ("??? resumed", "")} for seen in since)):
                        del undischarged[pid]
                        discharged[pid] = "sigkill"
                if group is not None:
                    killed_groups.add(group)
                elif not require_closed:
                    raise AuditError(f"unrecognized strace record without known thread group: {line!r}")
                continue
            if syscall == "???":
                if group is None:
                    raise opaque_error(line, "thread group unknown", None, pid)
                if group in killed_groups or group_exits[group] - {pid}:
                    discharged[pid] = "unpaired"
                else:
                    # No prior witness shows that this entry did not execute.
                    in_exec, in_kill = args
                    undischarged[pid] = (line, group, [], frozenset(delivered[group]), in_exec,
                                         {sender for sender, target in in_kill if target == group}, set())
                continue
            if syscall == "??? resumed":
                if pid in discharged:
                    discharged[pid] = "paired"
                elif (entry := undischarged.get(pid)) is not None and not entry[-1]:
                    # The call ended with no kill known to have succeeded, so
                    # it may have run. A kill that returns later proves nothing.
                    entry[-2].clear()
                continue
            if syscall in KILL_ARGS and result in {"0", "?"}:
                for _, entry_group, since, *_, senders, sent in undischarged.values():
                    # A sender that kills its own process gets no result. It
                    # died inside the call, and SIGKILL ends a process as a
                    # whole, so it was pending for the entry as well. The
                    # record of this call, which the loop above has just put
                    # last, is then no sign that the process still ran.
                    own = group == entry_group
                    if pid in senders and own == (result == "?"):
                        senders.discard(pid)
                        sent.add(pid)
                        if own:
                            since.pop()
            if syscall in EXECS and result == "0" and group is not None:
                # A successful exec kills every other thread of its group
                # before it returns, the same kill exit_group makes. Discharge
                # an entry only if this exec was already in flight at the
                # entry, the entry's thread is reaped before the exec returns,
                # and every group record between them is an exit reap or an
                # entry of another thread that this exec discharges too.
                ended = {other: since[:-1] for other, (_, entry_group, since, _, in_exec, *_)
                         in undischarged.items()
                         if entry_group == group and other != pid and pid in in_exec and other in reaped}
                for other, since in ended.items():
                    if all(seen == ("exited", "") or (seen[0] == "???" and seen[1] in ended) for seen in since):
                        del undischarged[other]
                        discharged[other] = "exec"
            table = fd_tables.get(pid)
            if syscall in FD_INVALIDATORS:
                # Keep the table identity from entry to resume. A sibling may
                # reopen an affected fd while this call is still in flight.
                span = invalidated_fds(syscall, args, unfinished=result is None)
                if (pending := pending_fds.pop(pid, None)) is not None:
                    tables, _ = pending
                elif table is not None:
                    tables = (table,)
                else:
                    tables = tuple({id(known): known for known in fd_tables.values()}.values())
                if result is None:
                    pending_fds[pid] = (tables, span)
                if result is None or syscall != "io_uring_setup" or fd_number(result) is not None:
                    for affected in tables:
                        forget_fds(affected, span)
                        if syscall == "io_uring_setup" and result is not None:
                            affected[None] = None  # opaque fd operations may now occur
                continue
            null_statx = (lambda: null_statx_tids.append(pid)) if require_closed and syscall == "statx" else None
            if require_closed and result == "?" and syscall in ATTEMPTED_INPUT:
                reads = unfinished_reads(syscall, args.removesuffix("<unfinished ...>").rstrip(),
                                         cwds.get(pid, initial_cwd), include_dirfd=True, null_statx=null_statx)
            else:
                reads = record_reads(pid, syscall, args, result, cwds, initial_cwd, root, null_statx=null_statx)
            for read in reads:
                if syscall in EXECS and result == "0":
                    if (old := images.get(pid)) and old != read.path:
                        parents[pid] = (*parents.get(pid, ()), old)
                    images[pid] = read.path
                    fd_tables[pid] = {None: None} if table is not None and None in table else {}
                if table is not None and read.fd is not None and syscall in {"open", "openat", "openat2"}:
                    table.pop(read.fd, None)
                    if fd_protocol and None not in table and directory_open(read) and not any(
                        first <= read.fd <= end and any(affected is table for affected in tables)
                        for tables, (first, end) in pending_fds.values()
                    ):
                        table[read.fd] = read.path
                yield replace(read, pid=pid, image=images.get(pid), parents=parents.get(pid, ()),
                              from_directory_open=(table is not None and read.fd_path is not None
                                                   and table.get(read.fd) == read.fd_path))
            if syscall in CREATION and result is not None and re.fullmatch(r"[1-9][0-9]*", result):
                child = result
                groups.pop(child, None)
                if pid in groups:
                    if re.search(r"\bflags=[\w|]*\bCLONE_THREAD\b", args):
                        groups[child] = groups[pid]
                    else:
                        group_exits.pop(child, None)
                        killed_groups.discard(child)
                        groups[child] = child
                images[child] = images.get(pid)
                parents[child] = parents.get(pid, ())
                cwds[child] = cwds.get(pid, initial_cwd)
                fd_tables.pop(child, None)
                if table is not None:
                    fd_tables[child] = (table if re.search(r"\bCLONE_FILES\b", args) else
                                        {None: None} if None in table else {})
            elif syscall in {"exit", "exit_group"} and result is not None:
                images.pop(pid, None)
                parents.pop(pid, None)
                cwds.pop(pid, None)
                fd_tables.pop(pid, None)
        except OpaqueRecordError as error:
            error.args = (f"{error}: {line!r}",)
            raise
        except (ValueError, SyntaxError, IndexError, StopIteration) as error:
            raise AuditError(f"{error}: {line!r}") from error
    if undischarged:
        tid, (first, group, *_) = next(iter(undischarged.items()))
        raise opaque_error(first, "nothing discharged the record by the end of the trace", group, tid)
    if tolerated_null_statx is not None:
        for pid in null_statx_tids:
            tolerated_null_statx(pid)
    if group_exit_unfinished is not None:
        for pid, form in discharged.items():
            group_exit_unfinished(pid, form)


def opaque_context(lines, error):
    """The records that decide an inconclusive opaque record, read from the whole trace.

    They are those of its thread group, and those by which another thread
    created, signalled or waited for a member.
    """
    names = CREATION | KILL_ARGS.keys() | {"tkill", "tgkill", "wait4", "waitid"}
    before = collections.deque(maxlen=CONTEXT_BEFORE)
    after, last, omitted = [], collections.deque(maxlen=CONTEXT_LAST), 0
    following = set()  # threads whose unfinished call names a member
    found = False
    for raw in trace_body(lines)[0]:
        line = raw.strip()
        if not (prefix := TID_PREFIX.match(line)):
            continue
        tid, rest = prefix[1] or prefix[2], line[prefix.end():]
        relevant = tid in error.members
        if not relevant:
            relevant = tid in following
            following.discard(tid)
            if (call := re.match(r"(?:<\.\.\. )?(\w+)", rest)) and call[1] in names:
                if error.members & set(re.findall(r"\d+", rest)):
                    relevant = True
                    if rest.endswith("<unfinished ...>"):
                        following.add(tid)
        if not relevant:
            continue
        if not found:
            before.append(line)
            found = line == error.line  # a TID has one opaque entry and is never reused
        elif len(after) < CONTEXT_AFTER:
            after.append(line)
        else:
            omitted += len(last) == last.maxlen
            last.append(line)
    yield f"{error.source}; group {error.group or 'unknown'}; record {error.line!r}"
    yield from before
    yield from after
    if omitted:
        yield f"({omitted} records omitted)"
    yield from last


def record_reads(pid, syscall, argtext, result, cwds, initial_cwd, root, *, null_statx=None):
    if syscall in PROCESS:
        return
    cwd = cwds.get(pid, initial_cwd)
    if result is None:
        yield from unfinished_reads(syscall, argtext, cwd)
        return
    # A killed syscall can be completed by strace with a result placeholder
    # before its remaining arguments were printed.
    if (result == "?" and (syscall in PATH_ARGS or syscall in FD_READS)
            and argtext.endswith("<unfinished ...>")):
        yield from unfinished_reads(syscall, argtext.removesuffix("<unfinished ...>").rstrip(), cwd)
        return
    if syscall == "getcwd" and result == "?":
        return  # no cwd update was observed
    if syscall == "getcwd":
        # getcwd returns process state, not a read dependency.
        arg = next(arguments(argtext))
        if C_STRING.fullmatch(arg):
            cwds[pid] = file_name(arg)
        return
    args, parse_error = [], None
    try:
        args.extend(arguments(argtext))
    except AuditError as error:
        if syscall not in PATH_ARGS:
            raise
        parse_error = error
    if syscall in FD_READS:
        fd_path = descriptor_path(args[0])
        if fd_path is None:
            if syscall == "fstat" and re.fullmatch(r"\d+<(?!/)[^>]+>", args[0]):
                return  # pipes, sockets, and anonymous descriptors
            if re.fullmatch(r"\d+", args[0]) and result.startswith("-1 EBADF"):
                return  # a closed descriptor names no file
            raise AuditError(f"undecoded {syscall} fd")
        is_dir = syscall == "fstat" and bool(re.search(r"\bst_mode=S_IFDIR\b", args[1]))
        yield Read(syscall, os.path.normpath(fd_path), result, fd_path=fd_path, fd=fd_number(args[0]), is_dir=is_dir)
        return
    if syscall not in PATH_ARGS:
        raise AuditError(f"unsupported file syscall: {syscall}")
    write_only = syscall == "creat" or (syscall in {"open", "openat", "openat2"} and
            re.search(r"\bO_WRONLY\b|\bO_CREAT\b.*\bO_EXCL\b|\bO_EXCL\b.*\bO_CREAT\b",
                      args[1 if syscall == "open" else 2]))
    if write_only and root is None:
        if parse_error is not None:
            raise parse_error
        return
    if null_statx is not None and not re.fullmatch(r"-1 EFAULT(?: \(.*\))?", result):
        null_statx = None
    for path, descriptor, resolved in path_operands(syscall, args, cwd, completed=True, null_statx=null_statx,
                                                    parse_error=parse_error,
                                                    too_long=result_class(result) == "ENAMETOOLONG"):
        if write_only and resolved != str(root):
            continue
        flags = frozenset()
        fd_path = None
        is_dir = False
        fd_num = None
        if syscall in {"open", "openat", "openat2"}:
            fd_num = fd_number(result)
        if syscall in {"open", "openat"}:
            flags = frozenset(args[1 if syscall == "open" else 2].split("|"))
            fd_path = descriptor_path(result)
        elif syscall in {"statx", "newfstatat"}:
            flag_arg, data = (2, 4) if syscall == "statx" else (3, 2)
            flags = frozenset(args[flag_arg].split("|"))
            fd_path = descriptor_path(descriptor)
            fd_num = fd_number(descriptor)
            is_dir = bool(re.search(r"\bstx?_mode=S_IFDIR\b", args[data]))
        elif syscall == "readlinkat":
            fd_path = descriptor_path(descriptor)
            fd_num = fd_number(descriptor)
        yield Read(syscall, resolved, result, flags, fd_path, is_dir=is_dir, empty_path=not path, fd=fd_num)
        if syscall == "chdir" and result == "0":
            cwds[pid] = resolved


def trace_paths(lines, initial_cwd, *, require_closed=True):
    for read in trace_events(lines, initial_cwd, require_closed=require_closed):
        yield read.path


READ_ONLY_FLAGS = {"O_RDONLY", "O_CLOEXEC", "O_NOFOLLOW", "O_DIRECTORY"}


def directory_hold(read):
    """A directory opened with O_PATH. Its descriptor can neither read nor list;
    a later open through it is audited on its own path."""
    return "O_PATH" in read.flags and directory_open(read)


def entry_hold(read):
    """The hold that a path walk takes on each entry before it knows its kind,
    so without O_DIRECTORY. As with `directory_hold`, the descriptor can
    neither read nor list."""
    return (read.syscall == "openat" and read.fd is not None and read.fd_path == read.path
            and {"O_RDONLY", "O_PATH", "O_NOFOLLOW"} <= read.flags <= READ_ONLY_FLAGS | {"O_LARGEFILE", "O_PATH"})


def held_not_a_link(read):
    """An empty-path readlinkat that found its own descriptor to be no link.

    The kernel answers ENOENT there, and EINVAL for a named entry. ENOENT for
    a named entry says that the entry is absent, which is a different fact.
    """
    return (read.syscall == "readlinkat" and read.empty_path and read.fd is not None
            and read.fd_path == read.path and result_class(read.result) == "ENOENT")


def root_fd_probe(read, root):
    if read.syscall == "chdir":
        return read.path == str(root) and read.result == "0"
    # The checkout root is a directory under the tested-tree mount. Its
    # identity is fixed, but enumeration is not: never admit getdents here.
    if read.path != str(root) or read.fd_path != str(root):
        return False
    if read.syscall in {"open", "openat"}:
        # The walk of a whole path, or of one with `..`, also comes through the root.
        return (directory_hold(read) or entry_hold(read)
                or "O_RDONLY" in read.flags and read.flags <= READ_ONLY_FLAGS)
    if read.result not in {"0", "?"}:
        return False
    return (read.syscall == "fstat" or
            read.syscall in {"statx", "newfstatat"} and read.empty_path and "AT_EMPTY_PATH" in read.flags)


def git_tree(root):
    return subprocess.check_output(["git", "-C", str(root), "ls-tree", "-r", "-t", "-z", "HEAD"])


def tracked_inputs(tree):
    directories = {"."}
    inputs = []
    for row in tree.split(b"\0"):
        if row:
            entry, path = row.split(b"\t", 1)
            kind = entry.split()[1]
            (directories.add if kind == b"tree" else inputs.append)(os.fsdecode(path))
    if not inputs:
        raise AuditError("no tracked paths in candidate Git tree")
    return directories, sorted(inputs)


class Policy:
    def __init__(self, root, metadata, tree=None, *, projected=False, full_metadata=None):
        self.root = Path(root).resolve()
        if projected and (tree is None or full_metadata is None):
            raise AuditError("projected audit requires the pre-projection Git tree and Cargo metadata")
        self.target = Path(metadata["target_directory"]).resolve()
        self.build = Path(metadata.get("build_directory", self.target)).resolve()
        active = metadata_targets(metadata)
        self.targets, self.closures, self.members, _, self.manifests = active
        self.trees, self.tracked = tracked_inputs(git_tree(root) if tree is None else tree)
        self.structural_cache = {}
        self.inventory = read_inventory(self.root)
        full_targets, full_closures, full_members, _, _ = (
            active if full_metadata is None else metadata_targets(full_metadata))
        validate_inventory(self.inventory, full_targets, full_closures, full_members)
        self.layer = layer = projection.language_layer(self.root)
        self.consumers = workspace_consumers(self.root, full_targets)
        self.membership = membership_rows(self.inventory)
        validate_consumer_membership(self.membership, self.consumers, full_members.values())
        self.cargo = frozenset(os.getenv("KEN_READ_AUDIT_CARGO", "").splitlines())
        self.rustc = frozenset(os.getenv("KEN_READ_AUDIT_RUSTC", "").splitlines())
        self.untraced = read_exclusions(self.root)
        validate_exclusions(self.untraced, self.targets, layer, projection.excluded, binary_lane)
        if projected:
            tracked = set(self.tracked)
            stripped = full_targets.keys() - self.targets.keys()
            for owner in sorted(stripped):
                _, _, source = full_targets[owner]
                if not (source in tracked and projection.excluded(source, layer)
                        and not projection.present(self.root / source)):
                    raise AuditError(f"missing projected audit owner {owner}: {source}")
            # The read may be in a surviving helper shared with a stripped
            # binary; only the compiler's target source proves owner removal.
            self.inventory = {source: rows for source, entries in self.inventory.items()
                              if (rows := {(path, owner) for path, owner in entries if owner not in stripped})}
        validate_inventory(self.inventory, self.targets, self.closures, self.members)
        self.prefixes = collections.defaultdict(set)
        for entries in self.inventory.values():
            for prefix, owner in entries:
                if not prefix.startswith(MEMBERSHIP):
                    self.prefixes[owner].add(prefix)
        declarations = artifact_declarations(self.inventory, self.targets)
        edges = executor_owners(self.targets, self.closures, self.members)
        self.inherited = {owner: set().union(*(declarations[artifact] for artifact in artifacts))
                          for owner, artifacts in edges.items()}

    def read_prefixes(self, binary, package):
        return self.prefixes[binary] | self.prefixes["@" + package] | self.inherited.get(binary, set())

    def input(self, path, package):
        rel = below(path, self.root)
        if rel is None or below(path, self.target) is not None or below(path, self.build) is not None:
            return None
        if any(covers(d + "/", rel) for d in self.closures[package]) or self.global_input(rel):
            return None
        return rel

    def global_input(self, path):
        return (path in GLOBAL or path in self.manifests
                or path.startswith(("rust-toolchain", ".cargo/", "scripts/")))

    def selecting_descendant(self, binary, package, relative):
        prefix = "" if relative == "." else relative + "/"
        start = bisect_left(self.tracked, prefix)
        owners = self.read_prefixes(binary, package)
        for i in range(start, len(self.tracked)):
            path = self.tracked[i]
            if not path.startswith(prefix):
                break
            if (self.global_input(path) or z3.under(path, self.closures[package])
                    or any(covers(owner, path) for owner in owners)):
                return True
        return False

    def root_probe_role(self, binary, read, executable):
        if (read.path != str(self.root) or read.syscall not in {"statx", "newfstatat"}
                or read.result != "0" or not read.is_dir or read.image is None):
            return None
        if read.image == executable:
            return "R"
        if binary in self.consumers:
            if read.image in self.cargo:
                return "W"
            if self.cargo.intersection(read.parents) and (
                read.image in self.rustc or
                re.fullmatch(r"/.+/(?:debug|release)/build/[^/]+-[0-9a-f]+/build-script-build", read.image)
            ):
                return "W"
        return None

    def ancestor_open(self, binary, package, read):
        if not directory_hold(read) and (
                read.syscall != "openat" or read.fd_path != read.path
                or "O_RDONLY" not in read.flags
                # A path walk holds an entry before it knows its kind, so it
                # cannot ask for O_DIRECTORY. An O_PATH handle can do less than
                # the read-only handle admitted here.
                or not read.flags <= READ_ONLY_FLAGS | {"O_LARGEFILE", "O_PATH"}):
            return False
        relative = below(read.path, self.root)
        if relative is None or relative == ".":
            return False
        return (relative in self.trees and any(prefix.startswith(relative + "/") and prefix != relative + "/"
                                              for prefix in self.read_prefixes(binary, package)))

    def runtime_input(self, binary, package, read, *, executable=None):
        if root_fd_probe(read, self.root):
            print(f"CI_READ_AUDIT checkout root identity: {binary}\t{read.syscall}")
            return None
        if role := self.root_probe_role(binary, read, executable):
            print(f"CI_READ_AUDIT checkout root {role}: {binary}\t{read.syscall}\t{read.image}")
            return None
        # Keep the existing structural readlink proof at the root; it is
        # independent of the new fd admission and does not reveal entries.
        if ((read.path != str(self.root) or read.syscall in {"readlink", "readlinkat"})
                and read.syscall not in LISTINGS
                and self.structural(binary, package, read.syscall, read.path, read.result,
                                    held=held_not_a_link(read))):
            return None
        if self.membership_handle(binary, package, read) or self.ancestor_open(binary, package, read):
            return None
        return self.input(read.path, package)

    def negative_lookup_directory(self, binary, read, path):
        if read.syscall not in PROBES or result_class(read.result) not in {"ENOENT", "ENOTDIR"}:
            return None
        for parent in Path(path).parents:
            directory = parent.as_posix()
            if directory in self.trees:
                return directory if directory in self.membership.get(binary, ()) else None
            # A directory absent from HEAD cannot be a selector key. Do not
            # fall back to a higher row if the lookup traversed such a tree.
            if (self.root / parent).is_dir() or (self.root / parent).is_symlink():
                return None
        return None

    def listing_covered(self, binary, package, directory):
        # Scope to directory membership; an exact membership row never
        # authorizes the contents of an entry opened by the reader.
        path = directory + "/"
        return (directory in self.membership.get(binary, ())
                or (binary in self.consumers and z3.under(path, self.members.values())
                    and not projection.excluded(directory, self.layer, directory=True))
                or any(prefix.endswith("/") and covers(prefix, path)
                       for prefix in self.read_prefixes(binary, package)))

    def membership_handle(self, binary, package, read):
        if not directory_open(read):
            if (read.result != "0" or not read.is_dir or not read.from_directory_open or read.fd_path != read.path
                    or not (read.syscall == "fstat" or
                            read.syscall in {"statx", "newfstatat"} and read.empty_path and "AT_EMPTY_PATH" in read.flags)):
                return False
        directory = below(read.path, self.root)
        return directory in self.trees and self.listing_covered(binary, package, directory)

    def structural(self, binary, package, syscall, path, result, *, held=False):
        if syscall not in PROBES or (syscall == "chdir" and result != "0"):
            return False
        # A probe with no result ("?") inherits the path-only proof below: no
        # non-selecting diff changes this tracked directory's result, whatever
        # that result was. The gate only checks that a printed result is consistent.
        if result != "?" and not held and not re.match(r"(?:0|[1-9][0-9]*)(?:\s|$)|-1 EINVAL(?:\s|$)", result):
            return False
        relative = below(path, self.root)
        if relative not in self.trees:
            return False
        key = binary, relative
        if key not in self.structural_cache:
            self.structural_cache[key] = self.selecting_descendant(binary, package, relative)
        if not self.structural_cache[key]:
            return False
        # A checkout directory is not a Git entry. To change its observed
        # directory/type result a diff must remove every tracked descendant,
        # including the one whose change already selects this binary.
        print(f"CI_READ_AUDIT structural: {binary}\t{syscall}\t{relative}")
        return True

    def uncovered(self, path, owners, *, inherited=()):
        if full_run_input(path, self.members.values()):
            return None
        if (any(owner in self.consumers for owner in owners)
                and z3.under(path, self.members.values())
                and not projection.excluded(path.rstrip("/"), self.layer)):
            return None
        prefixes = itertools.chain(inherited, *(self.prefixes[owner] for owner in owners))
        if any(covers(prefix, path) for prefix in prefixes):
            return None
        return "uncovered read" if path.startswith("crates/") or any(covers(root, path) for root in ROOTS) else "unmapped read root"


def suites(listing):
    result = {}
    for suite in listing["rust-suites"].values():
        name = Path(suite["binary-path"]).name
        binary = suite["binary-id"]
        if name in result or not name or not binary:
            raise AuditError(f"ambiguous nextest basename: {name}")
        result[name] = (binary, suite)
    return result


def untraced_paths(policy, full_listing):
    by_id = collections.defaultdict(list)
    for binary, suite in suites(full_listing).values():
        by_id[binary].append(suite["binary-path"])
    selected = {}
    for binary in sorted(policy.untraced):
        if len(by_id[binary]) != 1:
            raise AuditError(f"missing or ambiguous untraced binary in full nextest listing: {binary}")
        path = by_id[binary][0]
        if not os.path.isabs(path) or os.path.normpath(path) != path or "\n" in path:
            raise AuditError(f"invalid nextest path for untraced binary: {binary}")
        selected[binary] = path
    return selected


def result_class(result):
    if match := re.match(r"-1 (E[A-Z0-9_]+)\b", result):
        return match[1]
    return "ok" if re.match(r"\d", result) else "attempted" if result == "?" else "unknown"


class RuntimeFindings(collections.defaultdict):
    def __init__(self):
        super().__init__(set)
        self.provenance = collections.defaultdict(set)
        self.tolerated_null_statx = 0

    def record(self, key, read):
        result = result_class(read.result)
        self[key].add((read.syscall, result))
        self.provenance[key].add((read.syscall, result, read.pid, read.image,
                                  tuple(sorted(read.flags)), read.fd_path))


def record_read(policy, binary, package, read, findings, kept, *, executable=None):
    if (read.syscall in EXECS and read.path in policy.cargo and binary not in policy.consumers):
        findings.record(("nested cargo outside roster", binary, read.path), read)
    path = policy.runtime_input(binary, package, read, executable=executable)
    if path is None:
        return
    if read.syscall in LISTINGS:
        kept.add((binary, MEMBERSHIP + path))
        if not policy.listing_covered(binary, package, path):
            findings.record(("uncovered listing", binary, path), read)
        return
    if kind := policy.uncovered(path, (binary, "@" + package), inherited=policy.inherited.get(binary, ())):
        if (directory := policy.negative_lookup_directory(binary, read, path)) is not None:
            kept.add((binary, MEMBERSHIP + directory))
            return
        findings.record((kind, binary, path), read)
    kept.add((binary, path))


def audit_runtime(policy, listing, directory, expected=None, scope=None):
    binaries = suites(listing)
    if expected is None:
        expected = {binary for binary, suite in binaries.values() if any(
            not case.get("ignored", False) and case["filter-match"]["status"] == "matches"
            for case in suite["testcases"].values())}
    allowed = untraced_paths(policy, scope) if scope is not None else {}
    for binary, suite in binaries.values():
        if binary in policy.untraced and allowed.get(binary) != suite["binary-path"]:
            raise AuditError(f"untraced binary without matching full listing: {binary}")
    if not expected <= {binary for binary, _ in binaries.values()}:
        raise AuditError("executed target missing from nextest inventory")
    directory = Path(directory)
    observed = set()
    kept = set()
    findings = RuntimeFindings()
    for trace in sorted(directory.iterdir()):
        name, sep, pid = trace.name.rpartition(".")
        if not sep or not pid.isdecimal() or name not in binaries:
            raise TraceAuditError(trace, f"unknown trace basename: {trace.name}")
        binary, suite = binaries[name]
        if binary in allowed:
            raise TraceAuditError(trace, f"unexpected trace for untraced binary: {binary}")
        package, _, _ = policy.targets[binary]
        saw_call = audit_trace(policy, binary, package, trace, suite["cwd"], findings, kept,
                               executable=suite["binary-path"])
        if not saw_call:
            raise TraceAuditError(trace, f"empty syscall trace for executed binary {binary}: {trace.name}")
        observed.add(binary)
    if missing := expected - observed - allowed.keys():
        raise AuditError("missing trace for executed binaries: " + ", ".join(sorted(missing)))
    return findings, kept


def audit_trace(policy, binary, package, trace, cwd, findings, kept, *, executable=None):
    try:
        with trace.open(encoding="utf-8") as lines:
            saw_call = False
            def note_null_statx(tid):
                findings.tolerated_null_statx += 1
                print(f"CI_READ_AUDIT tolerated NULL statx: {binary}\t{tid}")

            for read in trace_events(lines, cwd, root=policy.root, group_exit_unfinished=lambda tid, form: print(
                f"CI_READ_AUDIT group-exit unfinished: {binary}\t{tid}\t{form}"
            ), tolerated_null_statx=note_null_statx):
                saw_call = True
                record_read(policy, binary, package, read, findings, kept, executable=executable)
            return saw_call
    except (AuditError, OSError, UnicodeError) as error:
        if isinstance(error, OpaqueRecordError):
            with trace.open(encoding="utf-8", errors="backslashreplace") as lines:
                for line in opaque_context(lines, error):
                    print(f"CI_READ_AUDIT opaque {binary}: {line}")
        raise TraceAuditError(trace, f"{binary}: {trace.name}: {error}") from error


DOCTEST_HEADER = re.compile(r"^\s*Doc-tests (\S+)$")
DOCTEST_RESULT = re.compile(r"^test (.+) \.\.\. (ok|FAILED)$")


def doctest_executions(policy, log):
    """Packages whose doctest section ran at least one doctest binary."""
    by_lib = {}
    for binary, (package, name, _) in policy.targets.items():
        if binary == package:
            by_lib.setdefault(name.replace("-", "_"), set()).add(package)
    executed, section = set(), None
    for line in log.splitlines():
        if m := DOCTEST_HEADER.match(line):
            owners = by_lib.get(m.group(1), set())
            if len(owners) != 1:
                raise AuditError(f"unmapped doctest section: {m.group(1)}")
            section = next(iter(owners))
        elif (m := DOCTEST_RESULT.match(line)) and section is not None:
            # no_run and compile_fail doctests never execute a binary.
            if not m.group(1).endswith((" - compile", " - compile fail")):
                executed.add(section)
    return executed


def audit_doctest(policy, packages_file, log_file, directory):
    requested = Path(packages_file).read_text(encoding="utf-8").split()
    libs = {binary for binary, (package, _, _) in policy.targets.items() if binary == package}
    ran = libs if requested == ["*"] else set(requested)
    if not ran <= libs:
        raise AuditError("doctest package without a lib target: " + ", ".join(sorted(ran - libs)))
    executed = doctest_executions(policy, Path(log_file).read_text(encoding="utf-8"))
    if not executed <= ran:
        raise AuditError("doctest section outside the requested packages: " + ", ".join(sorted(executed - ran)))
    observed, kept = set(), set()
    findings = RuntimeFindings()
    for trace in sorted(Path(directory).iterdir()):
        stem, sep, pid = trace.name.rpartition(".")
        prefix, dot, package = stem.partition(".")
        if not sep or not pid.isdecimal() or prefix != "doctest" or not dot or package not in executed:
            raise TraceAuditError(trace, f"unknown doctest trace: {trace.name}")
        cwd = (policy.root / policy.members[package]).as_posix()
        saw_call = audit_trace(policy, package, package, trace, cwd, findings, kept)
        if not saw_call:
            raise TraceAuditError(trace, f"empty syscall trace for doctest of {package}: {trace.name}")
        observed.add(package)
    if missing := executed - observed:
        raise AuditError("doctest trace missing for: " + ", ".join(sorted(missing)))
    return findings, kept


MAKE_TOKEN = re.compile(r"(?:\\.|[^\s\\])+")


def dep_inputs(text):
    line = text.replace("\\\n", " ").split("\n", 1)[0]
    _, sep, dependencies = line.partition(": ")
    if not sep:
        raise AuditError("malformed rustc dep-info rule")
    return [re.sub(r"\\(.)", r"\1", token[0]) for token in MAKE_TOKEN.finditer(dependencies)]


def dep_records(policy, profile_dir):
    # Cargo's original layout kept dep-info beside final artifacts in deps/.
    # In the new layout rustc writes each compilation unit into its own out/,
    # under the separately configurable build-directory, not target-directory.
    yield from sorted((policy.target / profile_dir / "deps").glob("*.d"))
    yield from sorted((policy.build / profile_dir / "build").glob("*/*/out/*.d"))


def audit_build(policy, profile_dir, listings=()):
    test_artifacts = {}
    for listing in listings:
        for name, (binary, suite) in suites(listing).items():
            if name in test_artifacts and test_artifacts[name][0] != binary:
                raise AuditError(f"conflicting test artifact owner for {name}")
            test_artifacts[name] = (binary, suite)
    findings = collections.defaultdict(set)
    kept = set()
    seen = set()
    for dep in dep_records(policy, profile_dir):
        paths = dep_inputs(dep.read_text(encoding="utf-8"))
        if not paths:
            continue
        # The first dependency is rustc's root crate source; third-party
        # registry and Git dependencies are not workspace crates.
        relative = below(absolute(paths[0], None, str(policy.root)), policy.root)
        if relative is None:
            continue
        package = next((name for name, directory in policy.members.items()
                        if relative.startswith(directory + "/")), None)
        if package is None:
            continue
        seen.add(package)
        owner = "@" + package
        if dep.stem in test_artifacts:
            binary, _ = test_artifacts[dep.stem]
            if policy.targets[binary][0] != package:
                raise AuditError(f"dep-info owner disagrees with nextest for {dep}")
            owner = binary
        owners = (owner, "@" + package)
        for raw in paths:
            path = policy.input(absolute(raw, None, str(policy.root)), package)
            if path is None:
                continue
            kept.add((owner, path))
            if kind := policy.uncovered(path, owners):
                findings[kind, owner, path].add(("dep-info", "ok"))
    if not seen:
        raise AuditError("no workspace crate dep-info records")
    return findings, kept


def shortened(payload, limit):
    """`payload` in at most `limit` octets: its two ends, and how many octets are missing."""
    if len(payload) <= limit:
        return payload
    room = limit - len(f" [... {len(payload)} octets left out ...] ")
    head, tail = room // 2, len(payload) - (room - room // 2)
    # Do not cut a character of several octets in two.
    while payload[head] & 0xC0 == 0x80:
        head -= 1
    while payload[tail] & 0xC0 == 0x80:
        tail += 1
    return payload[:head] + f" [... {tail - head} octets left out ...] ".encode() + payload[tail:]


def write_line(fd, text):
    # Flush the preceding text stream in main before emitting to the merged
    # pipe. A complete line <= PIPE_BUF cannot be split by another writer.
    payload = (text.replace("\r", "\\r").replace("\n", "\\n") + "\n").encode("utf-8", "backslashreplace")
    payload = shortened(payload, os.fpathconf(fd, "PC_PIPE_BUF"))
    if os.write(fd, payload) != len(payload):
        raise AuditError("short write emitting audit diagnostic")


def emit_findings(fd, findings):
    provenance = getattr(findings, "provenance", {})
    for (kind, owner, path), observations in sorted(findings.items()):
        prefix = f"CI_READ_AUDIT {kind}: {owner}\t{path}\t"
        for syscall, result in sorted(observations):
            matching = sorted((json.dumps({"pid": pid, "image": image, "flags": flags, "fd": fd_path})
                               for op, outcome, pid, image, flags, fd_path in provenance.get((kind, owner, path), ())
                               if (op, outcome) == (syscall, result)))
            for detail in matching or ['{"source":"dep-info"}']:
                write_line(fd, f"{prefix}{syscall}={result}\t{detail}")


def unfinished_selftest():
    for lines, expected in (
        (['1 execve("/snap/bin/sleep"  <unfinished ...>',
          '1 <... execve resumed>, ["sleep"], 0x123) = -1 ENOENT (No such file or directory)'],
         [('1', 'execve', '/snap/bin/sleep', 'ENOENT')]),
        (['2 execve("/snap/bin/sleep"  <unfinished ...>'],
         [('2', 'execve', '/snap/bin/sleep', 'attempted')]),
        (['1 execve("/snap/bin/sleep"  <unfinished ...>',
          '2 openat(AT_FDCWD</checkout>, "other", O_RDONLY <unfinished ...>',
          '1 <... execve resumed>, ["sleep"], 0x123) = -1 ENOENT (No such file or directory)',
          '2 <... openat resumed>) = 3</checkout/other>'],
         [('1', 'execve', '/snap/bin/sleep', 'ENOENT'), ('2', 'openat', '/checkout/other', 'ok')]),
    ):
        observed = [(r.pid, r.syscall, r.path, result_class(r.result)) for r in trace_events(lines, "/checkout", require_closed=False)]
        if observed != expected:
            raise AuditError(f"strace-selftest unfinished calls: {observed!r} != {expected!r}")


def long_line_selftest():
    rd, wr = os.pipe()
    try:
        limit = os.fpathconf(wr, "PC_PIPE_BUF")
        write_line(wr, "CI_READ_AUDIT error: " + "n/" * limit + " end")
        line = os.read(rd, 2 * limit)
    finally:
        os.close(rd)
        os.close(wr)
    if not (len(line) <= limit and line.startswith(b"CI_READ_AUDIT error: n/") and line.endswith(b" end\n")
            and b" octets left out ...] " in line):
        raise AuditError("strace-selftest: a long diagnostic is not printed shortened")


def strace_selftest():
    unfinished_selftest()
    long_line_selftest()
    fixture = '''
import os, signal, tempfile, time
d = tempfile.mkdtemp(); sub = os.path.join(d, "gone"); os.mkdir(sub)
fd = os.open(sub, os.O_RDONLY | os.O_DIRECTORY); os.rmdir(sub); os.listdir(fd)
os.dup2(fd, 55); os.close(55); os.close(fd)
pid = os.fork()
if pid == 0: os.abort()
os.waitpid(pid, 0)
fifo = os.path.join(d, "f"); os.mkfifo(fifo)
pid = os.fork()
if pid == 0: open(fifo); os._exit(0)
time.sleep(0.2); os.kill(pid, signal.SIGKILL); os.waitpid(pid, 0)
for path in ("/n" * 2048, os.path.join(d, "x" * 256)):
    try: os.open(path, os.O_RDONLY)
    except OSError: pass
print(sub)
'''
    wrapper = Path(__file__).resolve().with_name("ci-read-audit-run")
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch).resolve()
        traces = root / "trace"
        traces.mkdir()
        env = {**os.environ, "TMPDIR": str(root), "KEN_READ_AUDIT_DIR": str(traces)}
        env.pop("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER", None)
        env.pop("KEN_READ_AUDIT_UNTRACED", None)
        result = subprocess.run([wrapper, "python3", "-I", "-c", fixture],
                                cwd=root, env=env, stdout=subprocess.PIPE,
                                text=True, check=True, timeout=15)
        files = list(traces.iterdir())
        if len(files) != 1:
            raise AuditError(f"strace-selftest expected exactly one trace, found {len(files)}")
        with files[0].open(encoding="utf-8") as lines:
            body, syscalls = trace_body(lines)
            if not FD_PROOF_SYSCALLS <= syscalls:
                raise AuditError("strace-selftest missing fd-lifecycle metadata")
            events = set()
            for _, call, args, _, _ in trace_records(body):
                if call == "close" and fd_number(next(arguments(args))) == 55:
                    events.add(call)
                if call == "dup2" and fd_number(list(arguments(args))[1]) == 55:
                    events.add(call)
            if events != {"close", "dup2"}:
                raise AuditError(f"strace-selftest missing decoded fd lifecycle: {events}")
            lines.seek(0)
            reads = list(trace_events(lines, str(root)))
        gone = result.stdout.rstrip("\n")
        if not any(read.syscall == "getdents64" and read.fd_path == gone for read in reads):
            raise AuditError(f"strace-selftest missing deleted directory listing: {gone!r}")
        fifo = str(Path(gone).with_name("f"))
        if not any(read.syscall == "openat" and read.path == fifo and read.result == "?"
                   and read.fd is None and read.fd_path is None and not read.from_directory_open for read in reads):
            raise AuditError(f"strace-selftest missing reaped FIFO open attempt: {fifo!r}")
        # The first path was refused whole. The second was looked up as far as its directory.
        long_names = [read.path for read in reads if result_class(read.result) == "ENAMETOOLONG"]
        if long_names != [str(Path(gone).with_name("x" * 256))]:
            raise AuditError(f"strace-selftest: reads refused with a name too long: {long_names!r}")
        print(f"CI_READ_AUDIT strace-selftest: {len(reads)} reads; deleted directory listing and FIFO attempt decoded")


def group_exit_selftest():
    # Emission is a strace scheduling observation, not a guaranteed spelling
    # on every kernel/strace. Exercise it explicitly, outside shard setup.
    fixture = '''
import os, threading

def probe():
    while True: os.stat(".")
for i in range(4): threading.Thread(target=probe).start()
os._exit(0)
'''
    wrapper = Path(__file__).resolve().with_name("ci-read-audit-run")
    with tempfile.TemporaryDirectory() as scratch:
        env = {**os.environ, "KEN_READ_AUDIT_DIR": scratch}
        env.pop("KEN_READ_AUDIT_UNTRACED", None)
        for attempt in range(1, 129):
            subprocess.run([wrapper, "python3", "-I", "-c", fixture], cwd=scratch,
                           env=env, check=True, timeout=5)
            trace, = Path(scratch).iterdir()
            lines = trace.read_text().splitlines()
            trace.unlink()
            if not any(OPAQUE_START.fullmatch(line.strip()) for line in lines):
                continue
            discharged = []
            reads = list(trace_events(lines, scratch, group_exit_unfinished=lambda *item: discharged.append(item)))
            if not any(form == "paired" for _, form in discharged):
                continue
            attempts = sum(r.syscall == "newfstatat" and r.path == scratch and r.result == "?" for r in reads)
            if not attempts:
                continue  # witness the neighboring A1 path in the same run
            print(f"CI_READ_AUDIT group-exit-selftest: {discharged!r}; {attempts} attempted stat records "
                  f"on attempt {attempt}")
            return
    raise AuditError("group-exit-selftest: installed producer did not emit an identity-free record")


def main(argv=None, *, diagnostic_fd=2):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--report", type=Path,
                        help="write observed owner/path pairs as TSV, or bounded raw trace evidence on a trace error")
    parser.add_argument("--tree", type=Path, default=os.getenv("KEN_READ_AUDIT_TREE"), help="candidate git ls-tree -r -t -z HEAD snapshot")
    parser.add_argument("--projected", action="store_true", default=os.getenv("KEN_READ_AUDIT_PROJECTED") == "1",
                        help="use the inventory view for a projected language checkout")
    parser.add_argument("--full-metadata", default=os.getenv("KEN_READ_AUDIT_FULL_METADATA"),
                        help="Cargo metadata snapshot taken before projection")
    parser.add_argument("metadata", nargs="?")
    sub = parser.add_subparsers(dest="mode", required=True)
    sub.add_parser("strace-selftest", help="verify the installed strace via the real runner")
    sub.add_parser("group-exit-selftest", help="witness a real identity-free record with the installed strace")
    runtime = sub.add_parser("runtime")
    runtime.add_argument("listing")
    runtime.add_argument("trace_dir")
    runtime.add_argument("--scope-listing", help="Unfiltered nextest listing for the workspace shard")
    untraced = sub.add_parser("untraced-paths")
    untraced.add_argument("scope_listing")
    build = sub.add_parser("build")
    build.add_argument("profile_dir", choices=("debug", "release"),
                       help="Cargo output profile directory (debug for the test profile)")
    build.add_argument("--listing", action="append", default=[])
    doctest = sub.add_parser("doctest")
    doctest.add_argument("packages")
    doctest.add_argument("log")
    doctest.add_argument("trace_dir")
    args = parser.parse_args(argv)
    if args.mode not in {"strace-selftest", "group-exit-selftest"} and args.metadata is None:
        parser.error("metadata is required for this mode")
    try:
        if args.mode in {"strace-selftest", "group-exit-selftest"}:
            (strace_selftest if args.mode == "strace-selftest" else group_exit_selftest)()
            return 0
        policy = Policy(args.root, z3.load(args.metadata), args.tree.read_bytes() if args.tree else None,
                        projected=args.projected,
                        full_metadata=z3.load(args.full_metadata) if args.full_metadata else None)
        if args.mode == "untraced-paths":
            for path in untraced_paths(policy, z3.load(args.scope_listing)).values():
                print(path)
            return 0
        if args.mode == "runtime":
            listing = z3.load(args.listing)
            findings, kept = audit_runtime(policy, listing, args.trace_dir,
                                           scope=z3.load(args.scope_listing) if args.scope_listing else None)
        elif args.mode == "doctest":
            findings, kept = audit_doctest(policy, args.packages, args.log, args.trace_dir)
        else:
            findings, kept = audit_build(policy, args.profile_dir, [z3.load(path) for path in args.listing])
        if args.report:
            args.report.write_text("".join(f"{owner}\t{path}\n" for owner, path in sorted(kept)), encoding="utf-8")
        if getattr(findings, "tolerated_null_statx", 0):
            print(f"CI_READ_AUDIT {args.mode}: {findings.tolerated_null_statx} NULL statx records tolerated")
        if findings:
            sys.stdout.flush()
            emit_findings(diagnostic_fd, findings)
            write_line(diagnostic_fd, "CI_READ_AUDIT failed: review the input and owner above.")
            return 1
        print(f"CI_READ_AUDIT {args.mode}: {len(kept)} cross-root inputs covered")
        return 0
    except (OSError, ValueError, KeyError, IndexError, SyntaxError, TypeError, subprocess.SubprocessError) as exc:
        sys.stdout.flush()
        if args.report and isinstance(exc, TraceAuditError):
            try:
                evidence = save_error_trace(exc.trace, args.report)
                write_line(diagnostic_fd, f"CI_READ_AUDIT raw trace: {exc.trace.name} -> {evidence.name}")
            except (OSError, AuditError) as error:
                write_line(diagnostic_fd, f"CI_READ_AUDIT could not retain raw trace: {error}")
        try:
            write_line(diagnostic_fd, f"CI_READ_AUDIT error: {exc}")
        except AuditError as detail:
            write_line(diagnostic_fd, f"CI_READ_AUDIT error: {detail}")
        return 2


if __name__ == "__main__":
    sys.exit(main())
