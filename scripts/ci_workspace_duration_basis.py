"""The measured test times that size and fill the workspace test jobs.

To take them from a newer run, give its id to the one command

    python3 scripts/ci_workspace_duration_basis.py refresh RUN

and commit what it changed: the snapshot of that run, which replaces the old one, and
the two pins below. It reads the run with `gh`, refuses a run that is not green or did
not run every workspace test, and prints the load that the plan then gives each job.
"""
import contextlib
import hashlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from ci_workspace_timings import validate_artifact

RUN = "52742958916"
SNAPSHOT_SHA256 = "465a20e945b0b5d542ef39b54d0efcd9408b3887d1bec9bed870d89ae3eb8b53"
EVIDENCE = "docs/program/evidence/ci-workspace-run-{}/duration-basis.jsonl"
PATH = Path(EVIDENCE.format(RUN))
RULE = "passed terminal records only; exclude all fallback estimates"
# A test job runs four tests at once, so a second of one of its other steps takes the
# place of four seconds of tests.
TESTS_AT_ONCE = 4
# The steps of a test job, beside its build, that take time and are not workspace tests.
EXTRA_STEPS = {
    "catalog_unit": "Test catalog unit rows with crate-private access",
    "doctests": "Doctests",
    "audit": "Audit executed test reads and build inputs",
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def seconds(value, what):
    if type(value) not in (int, float) or not math.isfinite(value) or value < 0:
        raise ValueError(f"invalid duration: {what}")
    return value


def check_steps(extra_steps, lanes):
    """Refuse a step that no job had: it would count as no load, and nobody would see it."""
    jobs = {str(shard) for shard in range(1, len(lanes) + 1)}
    catalog = {str(shard) for shard, lane in enumerate(lanes, 1) if lane == "catalog"}
    found = {name: by_shard.keys() for name, by_shard in extra_steps.items()}
    for name, complete in (("audit", found["audit"] == jobs),
                           ("doctests", found["doctests"] == {"1"}),
                           ("catalog_unit", found["catalog_unit"] and found["catalog_unit"] <= catalog)):
        if not complete:
            raise ValueError(f"the step {EXTRA_STEPS[name]!r} ran in jobs {sorted(found[name], key=int)}")


def validate(path, digest=None):
    """The header and the rows of a snapshot, checked against its pin."""
    try:
        data = path.read_bytes()
        if sha256(data) != (digest or SNAPSHOT_SHA256):
            raise ValueError("the snapshot does not match its pin")
        return parse(data)
    except (OSError, KeyError, TypeError, AttributeError, ValueError, OverflowError) as exc:
        raise SystemExit(f"{path}: invalid workspace duration basis: {exc}") from exc


def parse(data):
    """The header and the rows of a snapshot; a fault in either is an error."""
    first, body = data.split(b"\n", 1)
    header = json.loads(first)
    if header["exclusion"] != RULE or header["extra_steps"].keys() != EXTRA_STEPS.keys():
        raise ValueError("incorrect provenance")
    if len(header["lanes"]) != len(header["passed"]):
        raise ValueError("wrong number of lanes")
    check_steps(header["extra_steps"], header["lanes"])
    for step, by_shard in header["extra_steps"].items():
        for value in by_shard.values():
            seconds(value, step)
    seen = {}
    counts = [0] * len(header["passed"])
    for line in body.splitlines():
        shard, identity, value = json.loads(line)
        if type(shard) is not int or not 1 <= shard <= len(counts):
            raise ValueError("invalid shard number")
        if not isinstance(identity, str) or not re.fullmatch(r"\S+ \S(?:.*\S)?", identity):
            raise ValueError("invalid canonical terminal identity")
        if identity in seen:
            raise ValueError(f"duplicate terminal identity: {identity}")
        seen[identity] = (seconds(value, identity), shard)
        counts[shard - 1] += 1
    if counts != header["passed"]:
        raise ValueError("wrong per-shard passed population")
    return header, seen


def read_workspace_durations(root, source_shards=None):
    samples = {}
    source = f"run:{RUN}"
    for identity, (value, shard) in validate(root / PATH)[1].items():
        samples[identity] = {source: value}
        if source_shards is not None:
            source_shards[(identity, source)] = shard
    return samples


def read_extra_loads(root):
    """The load of the steps beside the tests, in seconds of tests.

    `catalog_unit` and `doctests` are that of one job that has the step. `audit` is that
    of all jobs of a lane together, since each test adds to it.
    """
    header, _ = validate(root / PATH)
    steps = header["extra_steps"]
    mean = lambda values: TESTS_AT_ONCE * math.fsum(values) / len(values)
    audit = {}
    for shard, value in steps["audit"].items():
        lane = header["lanes"][int(shard) - 1]
        audit[lane] = audit.get(lane, 0.0) + TESTS_AT_ONCE * value
    return {"catalog_unit": mean(steps["catalog_unit"].values()),
            "doctests": mean(steps["doctests"].values()), "audit": audit}


def step_seconds(jobs, count):
    """The extra steps that ran, by test job."""
    from datetime import datetime

    at = lambda text: datetime.fromisoformat(text.replace("Z", "+00:00"))
    found, extra = set(), {name: {} for name in EXTRA_STEPS}
    for job in jobs:
        match = re.match(rf"test shard (\d+)/{count} ", job["name"])
        if not match:
            continue
        found.add(int(match[1]))
        for step in job["steps"]:
            for name, title in EXTRA_STEPS.items():
                if step["name"] == title and step["conclusion"] == "success":
                    extra[name][match[1]] = (
                        at(step["completed_at"]) - at(step["started_at"])).total_seconds()
    if found != set(range(1, count + 1)):
        raise ValueError("the run has other test jobs than its artifacts")
    return extra


def derive(source, output):
    """Write the snapshot of the run whose artifacts, `run.json` and `jobs.json` are in `source`."""
    import importlib

    planner = importlib.import_module("ci-duration-shard")
    run = json.loads((source / "run.json").read_text())
    if run["conclusion"] != "success":
        raise ValueError(f"run {run['id']} did not end green")
    paths = {path.parent.name: path for path in source.glob("realized-shard-*/workspace-timings.json")}
    count = len(paths)
    if not count or set(paths) != {f"realized-shard-{i}" for i in range(1, count + 1)}:
        raise ValueError("the timing artifacts are not those of every test job")
    raw_hashes, rows, passed, lanes, identities, live = [], [], [], [], set(), set()
    for shard in range(1, count + 1):
        path = paths[f"realized-shard-{shard}"]
        raw = path.read_bytes()
        raw_hashes.append(sha256(raw))
        observed = validate_artifact(json.loads(raw), expected_run_id=run["id"],
                                     expected_shard=shard, expected_shard_count=count)
        listing = json.loads((path.parent / "unfiltered-inventory.json").read_text())
        names = {suite["binary-id"]: suite["binary-name"] for suite in listing["rust-suites"].values()}
        live |= {f"{binary} {name}" for binary, name in planner.tests(listing)}
        own, passes = set(), 0
        for record in observed["records"]:
            identity = record["test_id"]
            if identity in identities:
                raise ValueError(f"duplicate terminal identity: {identity}")
            identities.add(identity)
            binary, name = identity.split(" ", 1)
            own.add(planner.test_lane(names[binary], (binary, name)))
            if record["result"] == "PASS":
                rows.append((shard, identity, record["seconds"]))
                passes += 1
        if len(own) != 1:
            raise ValueError(f"test job {shard} does not have one lane")
        passed.append(passes)
        lanes.extend(own)
    if identities != live:
        raise ValueError(f"{len(live ^ identities)} workspace tests differ from those that ran")
    body = "".join(json.dumps(row, separators=(",", ":")) + "\n" for row in sorted(rows)).encode()
    header = {"run_id": str(run["id"]), "head": run["head_sha"], "exclusion": RULE,
              "passed": passed, "lanes": lanes, "raw_sha256": raw_hashes,
              "extra_steps": step_seconds(json.loads((source / "jobs.json").read_text()), count)}
    data = json.dumps(header, sort_keys=True).encode() + b"\n" + body
    parse(data)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(data)
    return sha256(data)


def download(run, target):
    api = f"repos/{{owner}}/{{repo}}/actions/runs/{run}"
    (target / "run.json").write_bytes(subprocess.check_output(["gh", "api", api]))
    jobs = subprocess.check_output(["gh", "api", f"{api}/jobs?per_page=100"])
    (target / "jobs.json").write_text(json.dumps(json.loads(jobs)["jobs"]))
    subprocess.run(["gh", "run", "download", run, "--pattern", "realized-shard-*", "--dir", target],
                   check=True)


def refresh(root, run, source=None):
    if not re.fullmatch(r"[0-9]+", run):
        raise ValueError("a run is named by its number")
    with contextlib.ExitStack() if source else tempfile.TemporaryDirectory() as scratch:
        if source is None:
            source = Path(scratch)
            download(run, source)
        if str(json.loads((source / "run.json").read_text())["id"]) != run:
            raise ValueError("the folder holds another run")
        digest = derive(source, root / EVIDENCE.format(run))
    script = root / "scripts/ci_workspace_duration_basis.py"
    text = script.read_text()
    for name, value in (("RUN", run), ("SNAPSHOT_SHA256", digest)):
        text, changed = re.subn(rf'^{name} = "[^"]*"$', f'{name} = "{value}"', text, flags=re.M)
        if changed != 1:
            raise ValueError(f"no single pin {name}")
    script.write_text(text)
    old = root / PATH
    if run != RUN and old.is_file():
        old.unlink()
        with contextlib.suppress(OSError):
            old.parent.rmdir()


def main(arguments):
    root = Path(__file__).resolve().parent.parent
    if arguments == ["loads"]:
        import ci_group_selection

        loads = ci_group_selection.planned_loads(root)
        for seat, tests, extra in loads:
            print(f"test job {seat['shard']:2} {seat['lane']:8} tests {tests / TESTS_AT_ONCE:5.0f} s, "
                  f"other steps {extra / TESTS_AT_ONCE:4.0f} s")
        whole = [tests + extra for _, tests, extra in loads]
        print(f"smallest and largest load differ by {1 - min(whole) / max(whole):.1%}")
    elif arguments[:1] == ["refresh"] and len(arguments) in (2, 3):
        refresh(root, arguments[1], *map(Path, arguments[2:]))
        # The pins of this process are the old ones.
        os.execv(sys.executable, [sys.executable, __file__, "loads"])
    else:
        raise SystemExit(f"usage: {sys.argv[0]} refresh RUN [FOLDER OF ITS ARTIFACTS] | loads")


if __name__ == "__main__":
    main(sys.argv[1:])
