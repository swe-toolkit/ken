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
import os
from pathlib import Path
import re
import subprocess
import sys

from ci_group_selection import GLOBAL, metadata_targets, projection, z3
from ci_read_sets import ROOTS, covers, read_inventory, validate_inventory


class AuditError(ValueError):
    pass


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
PROBES = frozenset("readlink readlinkat stat lstat newfstatat fstatat64 statx access faccessat faccessat2".split())
START = re.compile(r"(\d+)\s+(\w+)\((.*)\s*<unfinished \.\.\.>$")
RESUME = re.compile(r"(\d+)\s+<\.\.\. (\w+) resumed>(.*)$")
C_STRING = re.compile(r'"(?:[^"\\]|\\.)*"\Z')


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


def absolute(path, dirfd, cwd):
    if os.path.isabs(path):
        return os.path.normpath(path)
    if dirfd is None:
        base = cwd
    else:
        match = re.fullmatch(r"(?:AT_FDCWD|-?\d+)<(/.*)>", dirfd)
        if not match:
            raise AuditError(f"undecoded dirfd for {path!r}: {dirfd}")
        base = match[1]
    return os.path.normpath(os.path.join(base, path))


def trace_events(lines, initial_cwd):
    pending = {}
    cwds = {}
    for raw in lines:
        line = raw.strip()
        if not line or re.match(r"(?:\d+\s+)?(?:--- SIG|\+\+\+ exited|\+\+\+ killed)", line):
            continue
        if match := START.fullmatch(line):
            pid, syscall, prefix = match.groups()
            if pid in pending:
                raise AuditError(f"second unfinished syscall for {pid}")
            pending[pid] = (syscall, prefix)
            continue
        if match := RESUME.fullmatch(line):
            pid, syscall, suffix = match.groups()
            if pid not in pending or pending[pid][0] != syscall:
                raise AuditError(f"unpaired resumed call: {line}")
            line = f"{pid} {syscall}({pending.pop(pid)[1]}{suffix}"
        match = CALL.fullmatch(line)
        if not match:
            raise AuditError(f"unrecognized strace record: {line}")
        pid = match[1] or match[2] or "main"
        syscall = match[3]
        if syscall == "getcwd":
            # getcwd returns process state, not a read dependency.
            arg = next(arguments(match[4]))
            if C_STRING.fullmatch(arg):
                cwds[pid] = file_name(arg)
            continue
        if syscall not in PATH_ARGS:
            raise AuditError(f"unsupported file syscall: {syscall}")
        args = list(arguments(match[4]))
        if syscall == "creat" or (syscall in {"open", "openat", "openat2"} and
                re.search(r"\bO_WRONLY\b|\bO_CREAT\b.*\bO_EXCL\b|\bO_EXCL\b.*\bO_CREAT\b",
                          args[1 if syscall == "open" else 2])):
            continue
        for index, fd in PATH_ARGS[syscall]:
            # A NULL probe without AT_EMPTY_PATH has no pathname (EFAULT).
            if args[index] == "NULL" and (fd is None or not any("AT_EMPTY_PATH" in arg for arg in args)):
                continue
            path = "" if args[index] == "NULL" else file_name(args[index])
            descriptor = args[fd] if fd is not None else None
            if not path and descriptor and re.fullmatch(r"\d+<(?!/)[^>]+>", descriptor):
                # AT_EMPTY_PATH on pipes, sockets, and anonymous descriptors.
                continue
            resolved = absolute(path, descriptor, cwds.get(pid, initial_cwd))
            yield syscall, resolved, match[5]
            if syscall == "chdir" and match[5] == "0":
                cwds[pid] = resolved
    if pending:
        raise AuditError(f"unterminated file syscalls for pids {sorted(pending)}")


def trace_paths(lines, initial_cwd):
    for _, path, _ in trace_events(lines, initial_cwd):
        yield path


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
        active = metadata_targets(metadata)
        self.targets, self.closures, self.members, _, self.manifests = active
        self.trees, self.tracked = tracked_inputs(git_tree(root) if tree is None else tree)
        self.structural_cache = {}
        self.inventory = read_inventory(self.root)
        full_targets, full_closures, full_members, _, _ = (
            active if full_metadata is None else metadata_targets(full_metadata))
        validate_inventory(self.inventory, full_targets, full_closures, full_members)
        if projected:
            layer = projection.language_layer(self.root)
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
                self.prefixes[owner].add(prefix)

    def input(self, path, package):
        absolute_path = Path(path)
        if absolute_path.is_relative_to(self.target) or not absolute_path.is_relative_to(self.root):
            return None
        rel = absolute_path.relative_to(self.root).as_posix()
        if any(covers(d + "/", rel) for d in self.closures[package]) or self.global_input(rel):
            return None
        return rel

    def global_input(self, path):
        return (path in GLOBAL or path in self.manifests
                or path.startswith(("rust-toolchain", ".cargo/", "scripts/")))

    def selecting_descendant(self, binary, package, relative):
        prefix = "" if relative == "." else relative + "/"
        start = bisect_left(self.tracked, prefix)
        owners = self.prefixes[binary] | self.prefixes["@" + package]
        for i in range(start, len(self.tracked)):
            path = self.tracked[i]
            if not path.startswith(prefix):
                break
            if (self.global_input(path) or z3.under(path, self.closures[package])
                    or any(covers(owner, path) for owner in owners)):
                return True
        return False

    def structural(self, binary, package, syscall, path, result):
        if syscall not in PROBES:
            return False
        if not re.match(r"(?:0|[1-9][0-9]*)(?:\s|$)|-1 EINVAL(?:\s|$)", result):
            return False
        absolute_path = Path(path)
        if not absolute_path.is_relative_to(self.root):
            return False
        relative = absolute_path.relative_to(self.root).as_posix()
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

    def uncovered(self, path, owners):
        if any(covers(prefix, path) for owner in owners for prefix in self.prefixes[owner]):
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


def audit_runtime(policy, listing, directory, expected=None):
    binaries = suites(listing)
    if expected is None:
        expected = {binary for binary, suite in binaries.values() if any(
            not case.get("ignored", False) and case["filter-match"]["status"] == "matches"
            for case in suite["testcases"].values())}
    if not expected <= {binary for binary, _ in binaries.values()}:
        raise AuditError("executed target missing from nextest inventory")
    directory = Path(directory)
    observed = set()
    kept = set()
    findings = set()
    for trace in sorted(directory.iterdir()):
        name, sep, pid = trace.name.rpartition(".")
        if not sep or not pid.isdecimal() or name not in binaries:
            raise AuditError(f"unknown trace basename: {trace.name}")
        binary, suite = binaries[name]
        package, _, _ = policy.targets[binary]
        with trace.open(encoding="utf-8") as lines:
            saw_call = False
            for syscall, absolute_path, result in trace_events(lines, suite["cwd"]):
                saw_call = True
                if policy.structural(binary, package, syscall, absolute_path, result):
                    continue
                path = policy.input(absolute_path, package)
                if path is None:
                    continue
                kept.add((binary, path))
                if kind := policy.uncovered(path, (binary, "@" + package)):
                    findings.add((kind, binary, path))
        if not saw_call:
            raise AuditError(f"empty syscall trace for executed binary {binary}: {trace.name}")
        observed.add(binary)
    if missing := expected - observed:
        raise AuditError("missing trace for executed binaries: " + ", ".join(sorted(missing)))
    return findings, kept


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
    observed, kept, findings = set(), set(), set()
    for trace in sorted(Path(directory).iterdir()):
        stem, sep, pid = trace.name.rpartition(".")
        prefix, dot, package = stem.partition(".")
        if not sep or not pid.isdecimal() or prefix != "doctest" or not dot or package not in executed:
            raise AuditError(f"unknown doctest trace: {trace.name}")
        cwd = (policy.root / policy.members[package]).as_posix()
        with trace.open(encoding="utf-8") as lines:
            saw_call = False
            for syscall, absolute_path, result in trace_events(lines, cwd):
                saw_call = True
                if policy.structural(package, package, syscall, absolute_path, result):
                    continue
                path = policy.input(absolute_path, package)
                if path is None:
                    continue
                kept.add((package, path))
                if kind := policy.uncovered(path, (package, "@" + package)):
                    findings.add((kind, package, path))
        if not saw_call:
            raise AuditError(f"empty syscall trace for doctest of {package}: {trace.name}")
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


def audit_build(policy, deps, listings=()):
    test_artifacts = {}
    for listing in listings:
        for name, (binary, suite) in suites(listing).items():
            if name in test_artifacts and test_artifacts[name][0] != binary:
                raise AuditError(f"conflicting test artifact owner for {name}")
            test_artifacts[name] = (binary, suite)
    findings = set()
    kept = set()
    seen = set()
    for dep in sorted(Path(deps).glob("*.d")):
        paths = dep_inputs(dep.read_text(encoding="utf-8"))
        if not paths:
            continue
        # The first dependency is rustc's root crate source; third-party
        # registry and Git dependencies are not workspace crates.
        crate_source = Path(absolute(paths[0], None, str(policy.root)))
        if not crate_source.is_relative_to(policy.root):
            continue
        relative = crate_source.relative_to(policy.root).as_posix()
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
                findings.add((kind, owner, path))
    if not seen:
        raise AuditError("no workspace crate dep-info records")
    return findings, kept


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--report", type=Path, help="write observed owner/path pairs as TSV")
    parser.add_argument("--tree", type=Path, default=os.getenv("KEN_READ_AUDIT_TREE"), help="candidate git ls-tree -r -t -z HEAD snapshot")
    parser.add_argument("--projected", action="store_true", default=os.getenv("KEN_READ_AUDIT_PROJECTED") == "1",
                        help="use the inventory view for a projected language checkout")
    parser.add_argument("--full-metadata", default=os.getenv("KEN_READ_AUDIT_FULL_METADATA"),
                        help="Cargo metadata snapshot taken before projection")
    parser.add_argument("metadata")
    sub = parser.add_subparsers(dest="mode", required=True)
    runtime = sub.add_parser("runtime")
    runtime.add_argument("listing")
    runtime.add_argument("trace_dir")
    build = sub.add_parser("build")
    build.add_argument("dep_dir")
    build.add_argument("--listing", action="append", default=[])
    doctest = sub.add_parser("doctest")
    doctest.add_argument("packages")
    doctest.add_argument("log")
    doctest.add_argument("trace_dir")
    args = parser.parse_args(argv)
    try:
        policy = Policy(args.root, z3.load(args.metadata), args.tree.read_bytes() if args.tree else None,
                        projected=args.projected,
                        full_metadata=z3.load(args.full_metadata) if args.full_metadata else None)
        if args.mode == "runtime":
            findings, kept = audit_runtime(policy, z3.load(args.listing), args.trace_dir)
        elif args.mode == "doctest":
            findings, kept = audit_doctest(policy, args.packages, args.log, args.trace_dir)
        else:
            findings, kept = audit_build(policy, args.dep_dir, [z3.load(path) for path in args.listing])
        if args.report:
            args.report.write_text("".join(f"{owner}\t{path}\n" for owner, path in sorted(kept)), encoding="utf-8")
        for kind, owner, path in sorted(findings):
            print(f"CI_READ_AUDIT {kind}: {owner}\t{path}", file=sys.stderr)
        if findings:
            print("Register the identified input and owner in scripts/ci-read-sets.tsv.", file=sys.stderr)
            return 1
        print(f"CI_READ_AUDIT {args.mode}: {len(kept)} cross-root inputs covered")
        return 0
    except (OSError, ValueError, KeyError, IndexError, SyntaxError, TypeError, subprocess.SubprocessError) as exc:
        print(f"CI_READ_AUDIT error: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
