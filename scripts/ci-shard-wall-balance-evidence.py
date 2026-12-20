#!/usr/bin/env python3
"""Offline held-out evidence for the pinned duration basis.

Not run by CI, and nothing imports it. It reads already-fetched, read-only CI
material and the pinned duration basis, and prints what CI-SHARD-WALL-BALANCE
AC-1 asks for:

  report LOG_ROOT [--exponent K]
      Plan each held-out population from the pinned basis weights, as CI
      does, and score the plan against that run's realized test durations.
      Realized seconds are first normalized by the held-out run's own
      lane-relative build factor, (build / lane median build) ** k, at each
      evaluation exponent k in EVALUATION_EXPONENTS (plus K if given). The
      planner applies no such factor; it exists here only so that runner
      speed on the held-out run does not masquerade as plan imbalance.

LOG_ROOT holds job-<run>/shard-<n>.log.gz for the held-out runs: the complete
per-job logs, read for CI_SHARD_LANE, the workspace-test-build phase lines and
the CI_TEST_PROGRESS PASS rows of the Test step.
"""
import gzip
import importlib.util
import json
import math
from pathlib import Path
import re
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ci_workspace_duration_basis as basis  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "ci_duration_shard", Path(__file__).with_name("ci-duration-shard.py")
)
planner = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(planner)

HELD_OUT_RUNS = ("50574794826", "50576612358")
LANES = ("language", "catalog")
# Evaluation exponents for the held-out normalization: the identity, and the
# within-lane log slope of the per-shard test-duration ratio on the build
# ratio across the two held-out runs (slope 1.777, r 0.884 over 13 shard
# pairs, tests of at least 5 s in both runs; `report` reprints the fit).
EVALUATION_EXPONENTS = (1.0, 1.777)
LANE_LINE = re.compile(r"\bCI_SHARD_LANE: (\S+)$")
PHASE_LINE = re.compile(
    r"CI_PHASE_TIMING shard=(\d+) phase=workspace-test-build event=(start|end) unix_s=([0-9.]+)"
)
PROGRESS_LINE = re.compile(
    r"CI_TEST_PROGRESS PASS \[\s*([0-9.]+)s\]\s+\(\s*\d+/\d+\)\s+(\S+) (.+)$"
)
TEST_STEP_START = "##[group]Run scripts/run-ci-shard.sh"
STEP_START = "##[group]Run "
# Shard-ratio estimate for K: tests at least this long in both runs.
RATIO_FLOOR_SECONDS = 5.0


def read_held_out(log_root, run):
    """Per shard: lane, build seconds and the Test step's PASS rows."""
    shards = {}
    for path in sorted(Path(log_root, f"job-{run}").glob("shard-*.log.gz")):
        shard = int(path.name.split("-")[1].split(".")[0])
        lane = None
        phase = {}
        tests = {}
        in_test = False
        with gzip.open(path, "rt", errors="replace") as source:
            for line in source:
                line = line.rstrip("\n")
                if lane is None and (match := LANE_LINE.search(line)):
                    lane = match.group(1)
                if match := PHASE_LINE.search(line):
                    phase[match.group(2)] = float(match.group(3))
                if TEST_STEP_START in line:
                    in_test = True
                    continue
                if in_test and STEP_START in line:
                    in_test = False
                if in_test and (match := PROGRESS_LINE.search(line)):
                    identity = f"{match.group(2)} {match.group(3)}"
                    if identity in tests:
                        raise SystemExit(f"{path}: duplicate Test-step row {identity}")
                    tests[identity] = float(match.group(1))
        if lane not in LANES or set(phase) != {"start", "end"} or not tests:
            raise SystemExit(f"{path}: missing lane, build phase or Test-step rows")
        shards[shard] = {"lane": lane, "build": phase["end"] - phase["start"], "tests": tests}
    if set(shards) != set(range(1, planner.N + 1)):
        raise SystemExit(f"run {run}: expected shards 1..{planner.N}")
    return shards


def factors(shards, exponent):
    """Held-out normalization only: (build / median build of the lane) ** exponent."""
    medians = {
        lane: statistics.median(row["build"] for row in shards.values() if row["lane"] == lane)
        for lane in LANES
    }
    return {
        shard: (row["build"] / medians[row["lane"]]) ** exponent
        for shard, row in shards.items()
    }


def fit_exponent(run_a, run_b):
    """Within-lane log slope of the shard test-duration ratio on the build ratio."""
    points = []
    for shard in sorted(run_a):
        a, b = run_a[shard], run_b[shard]
        if a["lane"] != b["lane"]:
            raise SystemExit(f"shard {shard} changed lane between held-out runs")
        ratios = [
            b["tests"][test] / seconds
            for test, seconds in a["tests"].items()
            if test in b["tests"]
            and min(seconds, b["tests"][test]) >= RATIO_FLOOR_SECONDS
        ]
        points.append((a["lane"], math.log(b["build"] / a["build"]),
                       math.log(statistics.median(ratios)), len(ratios), shard))
    centered = []
    for lane in LANES:
        group = [point for point in points if point[0] == lane]
        mean_x = statistics.mean(point[1] for point in group)
        mean_y = statistics.mean(point[2] for point in group)
        centered += [(point[1] - mean_x, point[2] - mean_y) for point in group]
    sxx = math.fsum(x * x for x, _ in centered)
    sxy = math.fsum(x * y for x, y in centered)
    syy = math.fsum(y * y for _, y in centered)
    return {
        "slope": sxy / sxx,
        "r": sxy / math.sqrt(sxx * syy),
        "points": [
            {"shard": shard, "lane": lane, "log_build_ratio": round(x, 4),
             "log_test_ratio": round(y, 4), "tests": count}
            for lane, x, y, count, shard in points
        ],
    }


def ratio(values):
    return max(values) / statistics.median(values)


def score(run, shards, samples, held_factors):
    """Plan the held-out population from `samples`; score on normalized realized time."""
    seats = [{"shard": shard, "lane": shards[shard]["lane"], "pool": "mixed"}
             for shard in sorted(shards)]
    selection = {"matrix": {"include": seats}}
    normalized = {}
    lane_of = {}
    for shard, row in shards.items():
        for test, seconds in row["tests"].items():
            normalized[test] = seconds / held_factors[shard]
            lane_of[test] = row["lane"]
    planned = {}
    realized = {}
    for lane in LANES:
        live = sorted(
            (test, test.split(" ", 1)[0], test.split(" ", 1)[1])
            for test, test_lane in lane_of.items() if test_lane == lane
        )
        weights, _, _ = planner.resolve_duration_sources(live, samples)
        seat = next(seat for seat in seats if seat["lane"] == lane)
        bins = planner._plan_bins(live, weights, None, "sum-lpt", lane, "full", selection, seat)
        for _, index, total, _, selected in bins:
            if selected:
                planned[index + 1] = total
                realized[index + 1] = math.fsum(
                    normalized[f"{binary} {name}"] for binary, name in selected
                )
    if set(realized) != set(shards):
        raise SystemExit(f"run {run}: a planned shard is empty")
    order = sorted(realized)
    return {
        "normalized_max_over_median": round(ratio([realized[s] for s in order]), 3),
        "by_lane": {
            lane: round(ratio([realized[s] for s in order if shards[s]["lane"] == lane]), 3)
            for lane in LANES
        },
        "shards": [
            {"shard": s, "lane": shards[s]["lane"], "planned_s": round(planned[s], 1),
             "realized_normalized_s": round(realized[s], 1)}
            for s in order
        ],
    }


def report(log_root, exponent=None):
    held = {run: read_held_out(log_root, run) for run in HELD_OUT_RUNS}
    fit = fit_exponent(*(held[run] for run in HELD_OUT_RUNS))
    root = Path(__file__).resolve().parent.parent
    raw = basis.read_workspace_durations(root)
    exponents = {f"K={k:g}": k for k in EVALUATION_EXPONENTS}
    if exponent is not None:
        exponents["K=requested"] = exponent
    result = {"basis_run": basis.RUN, "fit": fit, "arms": {}}
    for label, k in exponents.items():
        per_run = {}
        for run, shards in held.items():
            held_factors = factors(shards, k)
            per_run[run] = {
                "held_out_factors": {s: round(f, 3) for s, f in sorted(held_factors.items())},
                "raw": score(run, shards, raw, held_factors),
            }
        result["arms"][label] = {"exponent": k, "runs": per_run}
    return result


def main():
    if len(sys.argv) in (3, 5) and sys.argv[1] == "report":
        exponent = None
        if len(sys.argv) == 5:
            if sys.argv[3] != "--exponent":
                raise SystemExit("usage: report LOG_ROOT [--exponent K]")
            exponent = float(sys.argv[4])
        print(json.dumps(report(sys.argv[2], exponent), indent=1))
        return
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
