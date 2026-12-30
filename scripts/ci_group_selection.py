"""Changed paths select targets; projected execution lanes own shard jobs."""
import collections
import importlib
import json
import math
from pathlib import Path, PurePosixPath
import re
import statistics
import subprocess

from ci_audit_exclusions import read_binary_roster, read_exclusions, validate_binary_roster, validate_exclusions
from ci_read_sets import (ROOTS, artifact_declarations, covers, executor_owners, membership_rows,
                          missing_reads, owners_for, read_inventory, valid_path, validate_consumer_membership,
                          validate_inventory)
from ci_shard_lanes import binary_lane, test_lane
from ci_workspace_duration_basis import (PATH as DURATION_BASIS, TESTS_AT_ONCE, read_extra_loads,
                                          read_workspace_durations)

z3 = importlib.import_module("ci-z3-relevant")
projection = importlib.import_module("ci-strip-catalog")
doc = importlib.import_module("ci-doc-only")

PARITY = "ken-cli::rt_parity_native"
WRITE = frozenset({"ken-cli::px8f_buffer_native", "ken-verify::px8f_write_partition"})
DEDICATED = WRITE | {PARITY}
POOLS = ("core", "cli", "catalog")
WORKSPACE_SHARDS = 13
GLOBAL = {"Cargo.toml", "Cargo.lock", "Dockerfile", ".github/workflows/ci.yml",
          ".config/nextest.toml", DURATION_BASIS.as_posix()}


def pool(binary, identity):
    if test_lane(binary, identity) == "catalog":
        return "catalog"
    return "cli" if identity[0].split("::")[0] in {"ken-cli", "ken-verify"} else "core"


def accepts(selection, identity, binary, seat):
    if identity[0] in DEDICATED or test_lane(binary, identity) != seat["lane"]:
        return False
    if seat["pool"] != "mixed" and pool(binary, identity) != seat["pool"]:
        return False
    targets = selection["targets"]
    return targets is None or (
        identity[0] in targets and (targets[identity[0]] == "all" or seat["lane"] == "catalog")
    )


def matrix(groups, catalog_unit):
    seats = [{"shard": i, "lane": lane, "pool": name, "catalog_part": 0}
             for i, (lane, name) in enumerate(
                 ((lane, name) for lane, name, count in groups for _ in range(count)), 1)]
    if catalog_unit:
        # Each job with these few rows builds ken-elaborator again, so one job has them all.
        seat = [seat for seat in seats if seat["lane"] == "catalog"][-1]
        seat["catalog_part"] = seat["catalog_parts"] = 1
    return {"include": seats}


def balanced_groups(totals):
    """Give each further job to the lane whose jobs have the most to do."""
    counts = dict.fromkeys(totals, 1)
    while sum(counts.values()) < WORKSPACE_SHARDS:
        lane = max(counts, key=lambda lane: (totals[lane] / counts[lane], lane))
        counts[lane] += 1
    return lane_groups(counts)


def lane_extras(loads):
    """What the steps beside the tests add to each lane of a full run."""
    return {"language": loads["audit"].get("language", 0.0) + loads["doctests"],
            "catalog": loads["audit"].get("catalog", 0.0) + loads["catalog_unit"]}


def seat_extra(loads, seat):
    """What the steps that only some jobs have add to this job."""
    return (loads["catalog_unit"] if seat["catalog_part"] else 0.0) + (
        loads["doctests"] if seat["lane"] == "language" and seat["shard"] == 1 else 0.0)


def lane_groups(counts):
    return tuple((lane, "mixed", n) for lane, n in sorted(counts.items(), reverse=True))


def allocate(weights, fixed, extras, *, full=False):
    """Per-lane rounded budget, then rank, not a wall-time forecast."""
    totals = {lane: sum(values) for lane, values in weights.items() if values}
    if not totals:
        return (), False, 0
    whole = {lane: total + extras[lane] for lane, total in totals.items()}
    if full:
        return balanced_groups(whole), False, 0
    counts = {lane: max(1, math.ceil(total / 1520)) for lane, total in totals.items()}
    while sum(counts.values()) > 10 - fixed:
        lane = max((lane for lane in counts if counts[lane] > 1),
                   key=lambda lane: (counts[lane], totals[lane], lane))
        counts[lane] -= 1
    projected = max(380 + max(totals[lane] / (TESTS_AT_ONCE * n), max(weights[lane]))
                    for lane, n in counts.items())
    fallback = projected > 2030
    groups = balanced_groups(whole) if fallback else lane_groups(counts)
    return groups, fallback, projected


def full(root, reason, targets=None):
    # A classifier failure never narrows execution. Even without usable
    # metadata, both lanes can be sized from the committed timing roster.
    population = timing_population(root)
    if targets is None:
        targets = {binary: (package, target.removeprefix("bin/") if target else package, None)
                   for binary in population for package, _, target in [binary.partition("::")]}
    weights, _ = measured_weights(targets, dict.fromkeys(targets, "all"), population)
    if set(weights) != {"language", "catalog"}:
        raise SystemExit("full workspace duration evidence must size both lanes")
    groups, _, _ = allocate(weights, 7, lane_extras(read_extra_loads(root)), full=True)
    return {"mode": "full", "reason": reason, "targets": None, "pools": list(POOLS),
            "parity": True, "write": sorted(WRITE), "z3": True, "fallback": False,
            "matrix": matrix(groups, catalog_unit=True)}


def metadata_targets(metadata):
    targets = {}
    closures = {}
    package_dirs = {}
    for pkg in metadata["packages"]:
        if pkg["id"] not in metadata["workspace_members"]:
            continue
        name = pkg["name"]
        package_dirs[name] = z3.relative_dir(Path(pkg["manifest_path"]).parent, metadata["workspace_root"])
        closures[name], dirs, manifests = z3.closure(metadata, name)
        for target in pkg["targets"]:
            if not target["test"]:
                continue
            kinds = set(target["kind"])
            if kinds == {"test"}:
                binary_id = f'{name}::{target["name"]}'
            elif kinds == {"bin"}:
                binary_id = f'{name}::bin/{target["name"]}'
            elif kinds & {"lib", "rlib", "dylib", "staticlib", "proc-macro", "cdylib"}:
                binary_id = name
            else:
                raise ValueError(f"unsupported Cargo test target {target}")
            if binary_id in targets:
                raise ValueError(f"duplicate Cargo test target: {binary_id}")
            source = Path(target["src_path"]).relative_to(metadata["workspace_root"]).as_posix()
            targets[binary_id] = (name, target["name"], source)
    if not targets or not DEDICATED <= targets.keys():
        raise ValueError("metadata omits workspace test targets")
    return targets, closures, package_dirs, dirs, manifests


def full_run_input(path, package_dirs):
    """True if changes at or below a node necessarily force a full run."""
    node = path.rstrip("/")
    if node in ("", "."):
        return False

    def related(base):
        base = base.rstrip("/")
        return node == base or node.startswith(base + "/") or base.startswith(node + "/")

    if any(related(d) for d in package_dirs) or any(related(r) for r in ROOTS):
        return False
    if any(related(f) for f in doc.ALLOW_FILES):
        return False
    return not any(related(a) and not any(covers(d, node) for d in doc.DENY_PREFIXES)
                   for a in doc.ALLOW_PREFIXES)


def workspace_consumers(root, targets):
    ids = read_binary_roster(root, "scripts/ci-workspace-consumers.tsv", "workspace consumer")
    validate_binary_roster(ids, targets, "workspace consumer")
    return ids


def membership_changes(root, base, paths, head="HEAD"):
    if not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", base):
        raise ValueError("invalid PR base for directory membership")
    children = set()
    for path in paths:
        p = PurePosixPath(path)
        children.update(str(node) for node in (p, *p.parents) if str(node) != ".")

    def types(rev):
        data = subprocess.check_output(["git", "-C", str(root), "ls-tree", "-r", "-t", "-z", rev])
        entries = {}
        for row in data.split(b"\0"):
            if row:
                header, name = row.split(b"\t", 1)
                path = name.decode("utf-8", "surrogateescape")
                if path in children:
                    mode, kind, _ = header.split()
                    # Ignore contents and permission bits: readdir exposes
                    # child names and entry types, not blob IDs or executable bits.
                    entries[path] = b"symlink" if mode == b"120000" else kind
        return entries

    before, after = types(base), types(head)
    return {str(PurePosixPath(child).parent) for child in children if before.get(child) != after.get(child)}


def path_targets(paths, targets, closures, package_dirs, manifests, inventory, layer, dirs, consumers, *,
                 changed_membership=(), membership=None):
    selected = {owner: "all" for owner, dirs in (membership or {}).items()
                if set(changed_membership).intersection(dirs)}
    executors = executor_owners(targets, closures, package_dirs)
    declarations = artifact_declarations(inventory, targets)
    inventoried_roots = {root for root in ROOTS for entries in inventory.values()
                         for prefix, owner in entries if owner != "-" and prefix.startswith(root)}
    for path in paths:
        if (path in GLOBAL or path in manifests or path.startswith(("rust-toolchain", ".cargo/", "scripts/"))
                or projection.language_package(path, layer)):
            raise ValueError(f"global input: {path}")
        if doc.classify([path]) == "doc-only":
            continue
        read_root = next((root for root in ROOTS if path.startswith(root)), None)
        catalog_only = projection.excluded(path, layer)
        owners = owners_for(inventory, path)
        artifacts = {owner for owner in owners if any(covers(prefix, path) for prefix in declarations.get(owner, ()))}
        if read_root and read_root not in inventoried_roots:
            raise ValueError(f"uninventoried root: {read_root}")
        if not owners and not z3.under(path, dirs):
            raise ValueError(f"unmapped input: {path}")
        for binary_id, (package, name, source) in targets.items():
            hit = binary_id in owners or bool(executors[binary_id] & artifacts) or any(
                package_dirs[owner[1:]] in closures[package]
                for owner in owners if owner.startswith("@")
            )
            if catalog_only:
                # The stripped source of a catalog integration target is a
                # direct input; other readers are recorded in the inventory.
                own_source = path == source
                hit = hit or (own_source and binary_lane(name) == "catalog")
                # Currently only the elaborator lib has catalog module rows
                # in otherwise language-classified targets.
                if hit and (binary_lane(name) == "catalog" or binary_id == "ken-elaborator"):
                    selected.setdefault(binary_id, "catalog")
            elif (hit or z3.under(path, closures[package])
                  or (binary_id in consumers and z3.under(path, dirs))):
                selected[binary_id] = "all"
    return selected


def planned_loads(root):
    """Each job of a full run, with the seconds of its tests and of its other steps.

    The tests are those that the basis measured.
    """
    planner = importlib.import_module("ci-duration-shard")
    loads, selection = read_extra_loads(root), full(root, "planned loads")
    seats = selection["matrix"]["include"]
    lanes = collections.defaultdict(list)
    durations = {}
    for identity, observations in read_workspace_durations(root).items():
        binary, name = identity.split(" ", 1)
        lanes[test_lane(binary.rpartition("::")[2], (binary, name))].append((identity, binary, name))
        durations[identity], = observations.values()
    result = []
    for lane, live in lanes.items():
        own = [seat for seat in seats if seat["lane"] == lane]
        bins = planner._plan_bins(live, durations, None, "sum-lpt", lane, selection=selection,
                                  seat=own[0], extra=loads)
        for seat in own:
            result.append((seat, bins[seat["shard"] - 1][2],
                           seat_extra(loads, seat) + loads["audit"].get(lane, 0.0) / len(own)))
    return sorted(result, key=lambda row: row[0]["shard"])


def timing_population(root):
    by_target = collections.defaultdict(list)
    for identity, observations in read_workspace_durations(root).items():
        binary, testcase = identity.split(" ", 1)
        seconds, = observations.values()
        by_target[binary].append((testcase, seconds))
    if not by_target:
        raise SystemExit("no committed workspace duration observations")
    return by_target


def measured_weights(targets, selection, by_target):
    # Classification precedes the test build and live nextest listing. New
    # targets get a sizing estimate here; the live planner still assigns every
    # actual row, including rows added to existing targets since the evidence.
    weights = collections.defaultdict(list)
    pools = set()
    default = statistics.median(sec for rows in by_target.values() for _, sec in rows)
    for binary_id, coverage in selection.items():
        if binary_id in DEDICATED:
            continue
        name = targets[binary_id][1]
        rows = by_target.get(binary_id, [("unmeasured", default)])
        for testcase, seconds in rows:
            identity = (binary_id, testcase)
            lane = test_lane(name, identity)
            if coverage == "all" or lane == "catalog":
                weights[lane].append(seconds)
                pools.add(pool(name, identity))
    # Feature-only private lib rows are not in the default timing inventory.
    if "ken-elaborator" in selection:
        weights["catalog"].append(default)
        pools.add("catalog")
    return weights, pools


def classify(root, paths, metadata, *, verify_sources=True, base=None):
    targets = None
    try:
        targets, closures, package_dirs, dirs, manifests = metadata_targets(metadata)
        if not isinstance(paths, list) or not paths or not all(valid_path(p) for p in paths):
            raise ValueError("empty or malformed changed paths")
        inventory = read_inventory(root)
        for src, entries in inventory.items():
            if not (root / src).is_file():
                raise ValueError(f"read-set source absent: {src}")
        validate_inventory(inventory, targets, closures, package_dirs)
        if verify_sources:
            by_dir = {directory: closures[pkg] for pkg, directory in package_dirs.items()}
            missing = list(missing_reads(root, dirs, inventory, by_dir))
            if missing:
                raise ValueError(f"unregistered crate reads: {missing}")
        layer = projection.language_layer(root)
        consumers = workspace_consumers(root, targets)
        membership = membership_rows(inventory)
        validate_consumer_membership(membership, consumers, package_dirs.values())
        changed_membership = membership_changes(root, base, paths) if base is not None else ()
        selected = path_targets(paths, targets, closures, package_dirs, manifests, inventory, layer, dirs, consumers,
                                changed_membership=changed_membership, membership=membership)
        if not selected and doc.classify(paths) != "doc-only":
            raise ValueError("no target reached")
        # Keep the changed-input classification distinct from the mandatory
        # untraced language rows; neither doc nor catalog inputs trigger Z3.
        population = timing_population(root)
        _, changed_pools = measured_weights(targets, selected, population)
        parity = PARITY in selected
        write = sorted(WRITE & selected.keys())
        if not selected:
            mode = "doc-only"
        else:
            mode = "catalog-only" if changed_pools == {"catalog"} and not (parity or write) else "scoped"
        z3_relevant = mode == "scoped" and z3.classify(paths, metadata)[0]
        untraced = read_exclusions(root)
        validate_exclusions(untraced, targets, layer, projection.excluded, binary_lane)
        selected.update(dict.fromkeys(untraced, "all"))
        weights, pools = measured_weights(targets, selected, population)
        if parity or write:
            pools.add("cli")
        groups, fallback, projected = allocate(weights, 5 * parity + 2 * z3_relevant,
                                               lane_extras(read_extra_loads(root)))
        return {"mode": mode, "reason": "selected targets", "targets": selected,
                "pools": sorted(pools), "parity": parity, "write": write,
                "z3": z3_relevant, "fallback": fallback, "scoped_rank_seconds": projected,
                "matrix": matrix(groups, catalog_unit="ken-elaborator" in selected)}
    except Exception as exc:
        return full(root, f"{type(exc).__name__}: {exc}", targets)


def main():
    import os
    import sys
    try:
        _, paths, metadata = sys.argv
        changed = z3.load(paths)
        base = os.getenv("PR_BASE")
        if changed and not base:
            raise ValueError("PR base required for directory membership")
        result = classify(Path.cwd(), changed, z3.load(metadata), base=base)
    except Exception as exc:
        result = full(Path.cwd(), f"{type(exc).__name__}: {exc}")
    seats = result["matrix"]["include"]
    lanes = collections.Counter(seat["lane"] for seat in seats)
    target_count = "all" if result["targets"] is None else len(result["targets"])
    print(f'CI_SELECTION mode={result["mode"]} pools={result["pools"]} targets={target_count} '
          f'language_jobs={lanes["language"]} catalog_jobs={lanes["catalog"]} '
          f'parity={result["parity"]} z3={result["z3"]} fallback={result["fallback"]} '
          f'scoped_rank_s={result.get("scoped_rank_seconds", "n/a")}: {result["reason"]}', file=sys.stderr)
    encoded = lambda value: json.dumps(value, separators=(",", ":"))
    print(encoded(result))
    if output := os.getenv("GITHUB_OUTPUT"):
        with open(output, "a", encoding="utf-8") as file:
            for key, value in {"selection": result, **{key: result[key] for key in
                               ("matrix", "parity", "z3", "mode")},
                               "shards": bool(seats),
                               "verify": bool(seats or result["parity"] or result["z3"]),
                               "catalog_unit": any(s["catalog_part"] for s in seats),
                               "write": bool(result["write"])}.items():
                print(f'{key}={value if key == "mode" else encoded(value)}', file=file)


if __name__ == "__main__":
    main()
