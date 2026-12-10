"""Read or derive the pinned shared workspace weighting population (not calibration)."""
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys

from ci_workspace_timings import validate_artifact

RUN = "48578535860"
HEAD = "44f6075c234f092ed072ccb0a08c987944ee5e70"
SHARD_COUNTS = (912, 912, 912, 913, 914, 914, 913, 230, 230, 232, 232, 231, 232)
PATH = Path(f"docs/program/evidence/ci-workspace-run-{RUN}/duration-basis.jsonl")
DERIVER = "scripts/ci_workspace_duration_basis.py"
# To reproduce the snapshot, run the deriver at this commit.
DERIVER_COMMIT = "41fb6125b8017781e3d173fb1ba8626615008609"
DERIVER_SHA256 = "dbf4e35c1689bc6eff01b2b7d30c5df4b3607e1181a89d06a4af1e0885a108aa"
RULE = "passed terminal records only; exclude all fallback estimates"
RECORDS_SHA256 = "306108d9da2958d9c480501295f75ef86429e2f8c315ee00de3f8ec00f4bb649"
RAW_SHA256 = (
    "f334ff0737c6162966edac50f749dfdcd4e06240699e8fe44fd0bccc865381eb",
    "d29aaf8534c60ab1395b09991116fe01567cdd5a42dfa15c6ba787e796a33d1a",
    "81bd9993e381e84ec2ad17ea747ad0f07e013016a51a60d942d2d053fd35a77d",
    "2539523fcc8ad498e1dccce5f91dd07b58f875322f6129254065551e3ed21f58",
    "201a358a9eed2df0d21faefcfadb3cfc40bd96f3e09552042a3ed0bcc434e8ea",
    "e32bf9714695f1aee09872453ecc84737abf2a50be7d9db5b40ac3a889ff1b56",
    "4cca8e8f78ce1ef260c9f0de88516059d8b5204a1e00e70558d5a6a082d516e4",
    "4e3f2695e522066e6158d78188e99eea1951f87563339ac27452ebb8588df057",
    "03668319f6b4da8ff7f9dec127f7ba963e4751a90743759e4854371dc17d1f94",
    "a07a2c282704610579b03e1430e96a63feae019a5fc4d9644906a377a0b5d5b3",
    "0e595f3e165a1d1e069453b13223742e15ac0f86fb3a8c631a08ada9e228fc38",
    "ab29e3e62e3b73ca033ff2f512c5ccdc7f0945ac8efb71c7e47889a28d80a6cf",
    "6e624a62cadbabbdd398e6eab0fe8fbcbbee52ded3a3017b808ebb3caeb80a0b",
)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def validate(path):
    try:
        header_line, body = path.read_bytes().split(b"\n", 1)
        h = json.loads(header_line)
        if (h["run_id"], h["head"], h["shard_count"], h["terminal_count"], h["exclusion"],
            h["deriver"]["path"], h["deriver"]["sha256"]) != (
                RUN, HEAD, len(SHARD_COUNTS), sum(SHARD_COUNTS), RULE, DERIVER,
                DERIVER_SHA256):
            raise ValueError("incorrect source or derivation provenance")
        if h["deriver"]["commit"] != DERIVER_COMMIT:
            raise ValueError("invalid derivation commit")
        if tuple(h["raw_sha256"]) != RAW_SHA256:
            raise ValueError("incorrect raw artifact SHA-256 list in shard order")
        if sha256(body) != h["records_sha256"] or h["records_sha256"] != RECORDS_SHA256:
            raise ValueError("duration rows do not match header digest")
        seen = {}
        counts = [0] * len(SHARD_COUNTS)
        for line in body.splitlines():
            shard, identity, seconds = json.loads(line)
            if type(shard) is not int or not 1 <= shard <= len(counts):
                raise ValueError("invalid shard number")
            if not isinstance(identity, str) or not re.fullmatch(r"\S+ \S(?:.*\S)?", identity):
                raise ValueError("invalid canonical terminal identity")
            if identity in seen:
                raise ValueError(f"duplicate terminal identity: {identity}")
            if type(seconds) not in (int, float) or not math.isfinite(seconds) or seconds < 0:
                raise ValueError(f"invalid duration: {identity}")
            seen[identity] = (seconds, shard)
            counts[shard - 1] += 1
        if tuple(counts) != SHARD_COUNTS:
            raise ValueError("wrong per-shard passed population")
        return seen
    except (OSError, KeyError, TypeError, ValueError, OverflowError) as exc:
        raise SystemExit(f"{path}: invalid workspace duration basis: {exc}") from exc


def read_workspace_durations(root, source_shards=None):
    samples = {}
    source = f"run:{RUN}"
    for identity, (seconds, shard) in validate(root / PATH).items():
        samples[identity] = {source: seconds}
        if source_shards is not None:
            source_shards[(identity, source)] = shard
    return samples


def derive(source_dir, output, commit):
    git = ["git", "-C", str(Path(__file__).resolve().parent.parent), "show"]
    if subprocess.check_output(git + [f"{commit}:{DERIVER}"]) != Path(__file__).read_bytes():
        raise ValueError("deriver differs from named commit")
    paths = {p.parent.name: p for p in source_dir.glob("realized-shard-*/workspace-timings.json")}
    if set(paths) != {f"realized-shard-{i}" for i in range(1, len(SHARD_COUNTS) + 1)}:
        raise ValueError("raw timing shard set must be exactly 1 through 13")
    raw_hashes, rows, identities = [], [], set()
    for shard, count in enumerate(SHARD_COUNTS, 1):
        raw = paths[f"realized-shard-{shard}"].read_bytes()
        raw_hashes.append(sha256(raw))
        observed = validate_artifact(json.loads(raw), expected_run_id=int(RUN), expected_shard=shard,
                                     expected_shard_count=len(SHARD_COUNTS))
        if len(observed["records"]) != count:
            raise ValueError(f"wrong terminal population on shard {shard}")
        for record in observed["records"]:
            identity = record["test_id"]
            if identity in identities:
                raise ValueError(f"duplicate terminal identity: {identity}")
            identities.add(identity)
            if record["result"] == "PASS":
                rows.append((shard, identity, record["seconds"]))
    if tuple(raw_hashes) != RAW_SHA256:
        raise ValueError("raw artifacts differ from the pinned mirror")
    body = "".join(json.dumps(row, separators=(",", ":")) + "\n" for row in sorted(rows)).encode()
    header = {"run_id": RUN, "head": HEAD, "shard_count": len(SHARD_COUNTS),
              "terminal_count": len(identities), "exclusion": RULE, "raw_sha256": raw_hashes,
              "deriver": {"path": DERIVER, "commit": commit, "sha256": sha256(Path(__file__).read_bytes())},
              "records_sha256": sha256(body)}
    output.write_bytes(json.dumps(header, sort_keys=True).encode() + b"\n" + body)
    validate(output)


if __name__ == "__main__":
    source_dir, output, commit = sys.argv[1:]
    derive(Path(source_dir), Path(output), commit)
