"""Workspace read-set inventory for CI target selection.

Inventory rows bind a source file, a repo-relative file/directory prefix, and
an owner: a nextest binary ID, or @PACKAGE for a crate build input. Directory
prefixes end in '/'. Multiple sources can testify to the same ownership.

The pre-run source check covers literal paths only: includes, path joins and
walks can expose literals, but do not provide Rust dataflow. The runtime and
rustc dep-info audits in ci_read_audit.py check the actual inputs reached in CI.
"""
from collections import defaultdict
from pathlib import Path, PurePosixPath
import posixpath
import re

ROOTS = ("spec/", "conformance/", "examples/", "library/",
         "crates/ken-cli/tests/fixtures/", "catalog/")
INVENTORY = "scripts/ci-read-sets.tsv"
# One file per test source keeps concurrent WPs path-disjoint: a WP that adds
# a test adds its own fragment instead of editing the shared inventory.
FRAGMENTS = "scripts/ci-read-sets.d"
MEMBERSHIP = "membership:"
CENSUS_ROOTS = (*ROOTS, "crates/")


def valid_path(path):
    return (isinstance(path, str) and bool(path) and "\\" not in path
            and not any(ord(c) < 32 or ord(c) == 127 for c in path)
            and all(part not in ("", ".", "..") for part in path.split("/")))


def module_key(path, stem=None):
    """Catalog module spellings share the declared module's stem."""
    if stem is None:
        if path.startswith("catalog/packages/"):
            for suffix in (".ken.md", ".ken"):
                if path.endswith(suffix):
                    return path.removesuffix(suffix)
    elif path in (stem, stem + ".ken", stem + ".ken.md") or path.startswith(stem + "/"):
        return stem
    return None


def covers(prefix, path):
    if prefix.startswith(MEMBERSHIP):
        return False
    if prefix.endswith("/"):
        return path == prefix[:-1] or path.startswith(prefix)
    stem = module_key(prefix)
    return prefix == path or (stem is not None and module_key(path, stem) == stem)


def executor_owners(targets, closures, package_dirs):
    """Conservative Cargo edges, not an inventory of test names.

    Normal library artifacts can be linked by package/dependency targets.
    Cargo builds the package bins for integration tests (CARGO_BIN_EXE_*).
    Only declarations on the artifact's own entry source are inherited;
    inventory rows on libtest modules/helpers are not linkage declarations.
    """
    libraries = {package_dirs[pkg]: owner for owner, (pkg, _, _) in targets.items() if owner == pkg}
    bins = defaultdict(set)
    for owner, (pkg, _, _) in targets.items():
        if owner.startswith(pkg + "::bin/"):
            bins[pkg].add(owner)
    return {owner: ({libraries[d] for d in closures[pkg] if d in libraries} - {owner})
                   | (bins[pkg] if owner.startswith(pkg + "::") and "::bin/" not in owner else set())
            for owner, (pkg, _, _) in targets.items()}


def artifact_declarations(inventory, targets):
    return {owner: {prefix for prefix, declared_owner in inventory.get(source, ()) if owner == declared_owner}
            for owner, (_, _, source) in targets.items()}


def inventory_files(root):
    """The shared inventory, then every fragment in name order.

    A fragment directory entry that is not a regular *.tsv file is an error,
    not skipped: a misnamed fragment would otherwise drop its rows silently.
    """
    files = [root / INVENTORY]
    fragments = root / FRAGMENTS
    if fragments.exists():
        if not fragments.is_dir() or fragments.is_symlink():
            raise ValueError(f"read-set fragment path is not a directory: {FRAGMENTS}")
        for entry in sorted(fragments.iterdir(), key=lambda e: e.name):
            if entry.suffix != ".tsv" or entry.is_symlink() or not entry.is_file():
                raise ValueError(f"read-set fragment is not a regular .tsv file: {FRAGMENTS}/{entry.name}")
            files.append(entry)
    return files


def read_inventory(root):
    inventory = defaultdict(set)
    seen = set()
    for path in inventory_files(root):
        with path.open(encoding="utf-8") as handle:
            read_rows(handle, inventory, seen)
    return dict(inventory)


def read_rows(handle, inventory, seen):
    for line in handle:
        if not line.strip() or line.startswith("#"):
            continue
        source, prefix, owner = line.rstrip("\n").split("\t")
        if prefix.startswith(MEMBERSHIP):
            directory = prefix.removeprefix(MEMBERSHIP)
            valid_input = (directory == "." or valid_path(directory)) and owner not in {"-", ""} and not owner.startswith("@")
        else:
            valid_input = (valid_path(prefix.removesuffix("/"))
                           and any(prefix.startswith(base) for base in CENSUS_ROOTS)
                           and Path(prefix.rstrip("/")).name != "Cargo.toml")
        if (not valid_path(source) or not source.startswith("crates/")
                or not source.endswith(".rs") or not valid_input
                or not (owner == "-" or re.fullmatch(r"@?[\w-]+(?:::(?:bin/)?[\w-]+)?", owner))
                or (owner.startswith("@") and "::" in owner)):
            raise ValueError(f"invalid read-set row: {line.rstrip()}")
        item = (source, prefix, owner)
        if item in seen:
            raise ValueError(f"duplicate read-set row: {line.rstrip()}")
        seen.add(item)
        inventory[source].add((prefix, owner))


def validate_inventory(inventory, targets, closures, package_dirs):
    for source, entries in inventory.items():
        for path, owner in entries:
            if owner == "-":
                package = next((pkg for pkg, directory in package_dirs.items()
                                if covers(directory + "/", source)), None)
            elif owner.startswith("@"):
                package = owner[1:]
            else:
                package = targets[owner][0]
            if package not in closures:
                raise ValueError(f"unknown read-set owner {owner}: {source}")
            if path.startswith(MEMBERSHIP) and targets[owner][2] != source:
                raise ValueError(f"membership row does not name {owner}'s target source: {source}")
            if path.startswith("crates/"):
                if not any(path.startswith(directory + "/") for directory in package_dirs.values()):
                    raise ValueError(f"cross-crate row must name a member input: {path}")
                if any(covers(directory + "/", path.rstrip("/")) for directory in closures[package]):
                    raise ValueError(f"read-set row inside {owner} package closure: {path}")


def membership_rows(inventory):
    rows = defaultdict(set)
    for entries in inventory.values():
        for prefix, owner in entries:
            if prefix.startswith(MEMBERSHIP):
                rows[owner].add(prefix.removeprefix(MEMBERSHIP))
    return dict(rows)


def validate_consumer_membership(rows, consumers, package_dirs):
    required = {str(parent) for directory in package_dirs for parent in PurePosixPath(directory).parents}
    for owner in sorted(consumers):
        if missing := required - rows.get(owner, set()):
            raise ValueError(f"missing membership rows for {owner}: {', '.join(sorted(missing))}")


# Tokenize comments, Rust literals, identifiers, and punctuation before
# looking at paths. Whitespace, multiline calls, and commented-out code do
# not alter the read set. The nested comment case is handled by tokens().
TOKEN = re.compile(r'''\s+|//[^\n]*|/\*|(?:br|cr|r)(\#*)".*?"\1|(?:b|c)?"(?:[^"\\]|\\.)*"|b?'(?:[^'\\\n]|\\(?:x[\da-fA-F]{2}|u\{[\da-fA-F]+\}|.))'|\w+|.''', re.DOTALL)
BLOCK = re.compile(r"/\*|\*/")
STR = re.compile(r'''(?:br|cr|r)(\#*)"(.*)"\1|(?:b|c)?"(.*)"''', re.DOTALL)
PATH_CHARS = re.compile(r"[a-zA-Z0-9_./-]+\Z")
# Build these from mechanisms, not a roster of reader filenames. Files with
# directory-walking or repo-root helpers can store path arguments separately
# from the call (arrays, consts, paths passed through helper functions).
INCLUDE = {"include_str", "include_bytes"}
CONSTRUCT = {"join", "push", "new", "from", "read", "read_to_string", "read_dir", "open"}
IO = INCLUDE | {"CARGO_MANIFEST_DIR", "repo_root", "workspace_root", "read_dir",
                "read_to_string", "read", "WalkDir", "open", "metadata", "join"}


def tokens(source):
    cursor = 0
    while cursor < len(source):
        token = TOKEN.match(source, cursor)
        text = token[0]
        cursor = token.end()
        if text == "/*":
            depth = 1
            while depth:
                delimiter = BLOCK.search(source, cursor)
                if delimiter is None:
                    raise ValueError("unterminated Rust comment")
                cursor = delimiter.end()
                depth += 1 if delimiter[0] == "/*" else -1
        elif not text.isspace() and not text.startswith("//"):
            yield text


def string(token):
    match = STR.fullmatch(token)
    if match is None:
        return None
    if match.group(1) is not None:
        return match.group(2)
    text = match.group(3)
    # Decode ASCII path characters escaped in an ordinary Rust string. Leave
    # other escapes alone; e.g. a full Ken program is not a filesystem path.
    return re.sub(r"\\x([\da-fA-F]{2})|\\u\{([\da-fA-F_]{1,8})\}",
                  lambda m: chr(int(m[1] or m[2], 16)), text)


def candidates(path, source, closure=(), members=()):
    """Return candidate read paths, bound to this source (never to cwd)."""
    parts = PurePosixPath(path).parts
    if not PATH_CHARS.fullmatch(path) or len(parts) < 4:
        return set()
    crate = "/".join(parts[:2])
    stream = list(tokens(source))
    if not IO.intersection(stream) and '"CARGO_MANIFEST_DIR"' not in stream:
        return set()
    walks = "read_dir" in stream or "WalkDir" in stream
    bare_roots = {root.rstrip("/") for root in ROOTS}
    result = set()
    for index, token in enumerate(stream):
        # A literal root (not a filename) also counts when it is a path
        # argument or a data-driven directory-walk root.
        value = string(token)
        if value is None or not PATH_CHARS.fullmatch(value):
            continue
        before = stream[max(0, index - 3):index]
        include = len(before) == 3 and before[0] in INCLUDE and before[1] == "!"
        direct = len(before) >= 2 and before[-2] in CONSTRUCT and before[-1] == "("
        if not (include or direct or walks or "/" in value or value in bare_roots):
            continue
        # For .join("a").join("b"), observe a/b. For a standalone
        # .join("a"), observe a. This avoids treating chained file reads
        # as walks of their initial directory component.
        end = index + 1
        while stream[end:end + 4] == [")", ".", "join", "("] and end + 4 < len(stream):
            fragment = string(stream[end + 4])
            if fragment is None or not PATH_CHARS.fullmatch(fragment):
                break
            value = posixpath.join(value, fragment)
            end += 5
        if include:
            aliases = [posixpath.join(posixpath.dirname(path), value)]
        else:
            # Use the explicit repository suffix where present. Test code
            # constructs paths from cwd, CARGO_MANIFEST_DIR, or a helper;
            # fixtures/ relative to a CLI test source need rebasing.
            aliases = [value]
            if value.startswith(".") or (crate == "crates/ken-cli" and value.startswith(("fixtures", "tests/fixtures"))):
                aliases += [posixpath.join(root, value)
                            for root in (crate, posixpath.dirname(path), crate + "/tests")]
            aliases += [value.lstrip("./")]
        for alias in aliases:
            clean = posixpath.normpath(alias)
            if ((any(covers(base, clean) for base in ROOTS)
                    or any(covers(directory + "/", clean) for directory in members))
                    and not any(covers(directory + "/", clean) for directory in closure)
                    and Path(clean).name != "Cargo.toml"):
                result.add(clean)
    return result


def source_inputs(root, source_dirs, closures_by_dir=None):
    """Scan crate source and test files, including test-support modules."""
    for directory in sorted(source_dirs):
        crate = root / directory
        files = set()
        for area in ("src", "tests"):
            files.update((crate / area).rglob("*.rs"))
        if (crate / "build.rs").exists():
            files.add(crate / "build.rs")
        for file in sorted(files):
            if file.is_symlink():
                raise ValueError(f"symlink at source input: {file}")
            path = file.relative_to(root).as_posix()
            closure = (closures_by_dir or {}).get(directory, ())
            paths = candidates(path, file.read_text(encoding="utf-8"), closure, source_dirs)
            if paths:
                yield path, paths


def missing_reads(root, source_dirs, inventory, closures_by_dir=None):
    for source, paths in source_inputs(root, source_dirs, closures_by_dir):
        for path in sorted(paths):
            if not any(covers(prefix, path) for prefix, _ in inventory.get(source, ())):
                yield source, path


def owners_for(inventory, path):
    return {owner for entries in inventory.values() for prefix, owner in entries
            if owner != "-" and covers(prefix, path)}
