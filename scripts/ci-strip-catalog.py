#!/usr/bin/env python3
"""Remove catalog-only inputs from a disposable language-test checkout."""

import argparse
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import sys
import tempfile

PACKAGES = "catalog/packages"
LAYER_FILE = "scripts/ci-language-layer.txt"


class ProjectionError(ValueError):
    pass


def present(path: Path) -> bool:
    return os.path.lexists(path)


def language_layer(root: Path) -> tuple[str, ...]:
    entries = tuple((root / LAYER_FILE).read_text(encoding="utf-8").splitlines())
    if not entries or len(set(entries)) != len(entries):
        raise ProjectionError("language layer is empty or contains duplicates")
    for entry in entries:
        path = PurePosixPath(entry)
        if (
            not entry.startswith(PACKAGES + "/")
            or entry.rstrip("/") != path.as_posix()
            or ".." in path.parts
            or "\\" in entry
            or any(part.isspace() for part in entry)
        ):
            raise ProjectionError(f"invalid layer entry: {entry!r}")
        target = root / path
        if any(item.is_symlink() for item in (target, *target.parents) if item != root):
            raise ProjectionError(f"symlink in layer entry: {entry!r}")
        if not (target.is_dir() if entry.endswith("/") else target.is_file()):
            raise ProjectionError(f"missing or wrong-kind layer entry: {entry!r}")
    return entries


def language_package(path: str, layer: tuple[str, ...]) -> bool:
    for entry in layer:
        if entry.endswith("/"):
            if path.startswith(entry):
                return True
            continue
        if path == entry:
            return True
        # The loader checks both source spellings and a same-stem directory.
        if entry.endswith((".ken.md", ".ken")):
            suffix = ".ken.md" if entry.endswith(".ken.md") else ".ken"
            stem = entry.removesuffix(suffix)
            if path in (stem + ".ken", stem + ".ken.md") or path.startswith(stem + "/"):
                return True
    return False


def excluded(path: str, layer: tuple[str, ...], *, directory: bool = False) -> bool:
    if path.startswith(PACKAGES + "/"):
        if language_package(path, layer):
            return False
        prefix = path + "/"
        return not (directory and (language_package(prefix, layer) or
                                   any(entry.startswith(prefix) for entry in layer)))
    if path in ("spec/50-stdlib", "conformance/stdlib", "spec/SPEC-PROGRESS.md") or path.startswith(
        ("spec/50-stdlib/", "conformance/stdlib/")
    ):
        return True
    parts = path.split("/")
    if len(parts) < 4 or parts[0] != "crates" or parts[2] != "tests":
        return False
    if len(parts) == 4:
        return parts[3].startswith("cat_") and parts[3].endswith(".rs")
    return parts[3] == "fixtures" and parts[4].startswith("cat_")


def paths_to_strip(root: Path, layer: tuple[str, ...]) -> list[Path]:
    paths = []
    # Do not traverse unrelated trees (including Cargo's target directory or
    # the object store). Remove excluded subtrees at their roots.
    for name in ("catalog", "spec", "conformance", "crates"):
        start = root / name
        if start.is_symlink():
            raise ProjectionError(f"unexpected symlink: {start}")
        for folder, dirs, files in os.walk(start, followlinks=False, onerror=raise_walk_error):
            parent = Path(folder)
            for entry in dirs[:]:
                path = parent / entry
                if excluded(path.relative_to(root).as_posix(), layer, directory=True):
                    dirs.remove(entry)
                    paths.append(path)
                elif path.is_symlink():
                    raise ProjectionError(f"unexpected symlink: {path}")
            paths.extend(
                path for entry in files
                if excluded((path := parent / entry).relative_to(root).as_posix(), layer)
            )
    return sorted(paths)


def raise_walk_error(error: OSError) -> None:
    raise error


def remove(path: Path) -> None:
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    else:
        path.unlink()


def assert_ancestors(root: Path) -> None:
    for parent in root.parents:
        for path in (parent / ".git", parent / PACKAGES):
            if present(path):
                raise ProjectionError(f"ancestor exposes {path}")


def project(root: Path, *, ci: bool) -> int:
    root = root.resolve(strict=True)
    layer = language_layer(root)
    gitdir = root / ".git"
    if ci:
        assert_ancestors(root)
    elif present(gitdir):
        raise ProjectionError("local projection requires a git archive, not a checkout")
    elif os.environ.get("GIT_CEILING_DIRECTORIES") != str(root.parent):
        raise ProjectionError("set GIT_CEILING_DIRECTORIES to the archive's parent")
    paths = paths_to_strip(root, layer)
    for path in paths:
        remove(path)
    if present(gitdir):
        remove(gitdir)
    remaining = paths_to_strip(root, layer)
    if remaining or present(gitdir):
        raise ProjectionError(f"projection still contains excluded inputs: {remaining}")
    probe = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "--git-dir"],
        capture_output=True,
        text=True,
    )
    if probe.returncode != 128 or "not a git repository" not in probe.stderr:
        raise ProjectionError(f"Git discovery did not refuse: {probe.stdout}{probe.stderr}")
    if ci:
        assert_ancestors(root)
    return len(paths)


def self_test() -> None:
    layer = (f"{PACKAGES}/Core/", f"{PACKAGES}/Data/List.ken.md", f"{PACKAGES}/Tools/Checker.ken")
    controls = ("scripts/ci-doc-only.py", "catalog/README.md", "spec/30-surface/a.md",
                "crates/x/tests/catalog.rs", "crates/x/tests/fixtures/shared/a.ken")
    removed = (f"{PACKAGES}/Algorithm/Gcd.ken.md", f"{PACKAGES}/Data/ListExtra.ken.md",
               f"{PACKAGES}/Protocol/Http1/Route.ken", f"{PACKAGES}/Data/ListExtra/Child.ken",
               "spec/50-stdlib/a.md", "spec/SPEC-PROGRESS.md", "conformance/stdlib/a.md",
               "crates/x/tests/cat_foo.rs", "crates/x/tests/fixtures/cat_foo/input.ken")
    with tempfile.TemporaryDirectory() as temp:
        parent = Path(temp)
        root = parent / "projection"
        keep = (f"{PACKAGES}/Core/Bool.ken.md", *layer[1:],
                f"{PACKAGES}/Data/List.ken", f"{PACKAGES}/Data/List/Child.ken.md",
                f"{PACKAGES}/Tools/Checker.ken.md", LAYER_FILE, *controls)
        for name in (*keep, *removed, ".git/HEAD"):
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(name, encoding="utf-8")
        (root / LAYER_FILE).write_text("\n".join(layer) + "\n", encoding="utf-8")
        parent_git = parent / ".git"
        parent_git.mkdir()
        try:
            project(root, ci=True)
        except ProjectionError as error:
            assert "ancestor exposes" in str(error), error
        else:
            raise AssertionError("Git ancestor was accepted")
        assert present(root / removed[0])
        parent_git.rmdir()

        # Test the catalog ancestor independently of the Git ancestor.
        parent_catalog = parent.resolve() / PACKAGES
        parent_catalog.mkdir(parents=True)
        try:
            project(root, ci=True)
        except ProjectionError as error:
            assert str(error) == f"ancestor exposes {parent_catalog}", error
        else:
            raise AssertionError("catalog ancestor was accepted")
        assert present(root / removed[0])
        parent_catalog.rmdir()

        assert project(root, ci=True) > 0
        assert all(present(root / name) for name in keep)
        assert not any(present(root / name) for name in (*removed, ".git"))
        assert project(root, ci=True) == 0
    print("catalog projection self-test passed")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    projection = commands.add_parser("project")
    projection.add_argument("--ci", action="store_true", help="disposable CI checkout")
    projection.add_argument("root", type=Path)
    commands.add_parser("self-test")
    args = parser.parse_args()
    try:
        if args.command == "self-test":
            self_test()
        else:
            print(f"removed {project(args.root, ci=args.ci)} catalog-only roots; projection verified")
    except (OSError, ProjectionError) as error:
        print(f"ci-strip-catalog: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
