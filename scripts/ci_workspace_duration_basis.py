"""Read or derive the pinned shared workspace weighting population (not calibration)."""
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys

from ci_workspace_timings import validate_artifact

RUN = "50599092850"
HEAD = "ff79cb94ecbe95b6e8c196c0cf932989875b958d"
SHARD_COUNTS = (1354, 1354, 1356, 1356, 1356, 208, 209, 222, 209, 209, 221, 209, 221)
PATH = Path(f"docs/program/evidence/ci-workspace-run-{RUN}/duration-basis.jsonl")
DERIVER = "scripts/ci_workspace_duration_basis.py"
# To reproduce the snapshot, run the deriver at this commit.
DERIVER_COMMIT = "33cd0e7f2efb370a3bac0944e42b7cb9cd34a96c"
DERIVER_SHA256 = "e1e7fecd36518e0340e92ea851d27dec8892e9725fa026093ac21f9bc2f489b9"
RULE = "passed terminal records only; exclude all fallback estimates"
RECORDS_SHA256 = "b459d64f9151c676a73d619531a506267dca67f36390098ad24deb50601ad473"
RAW_SHA256 = (
    "fe10d63c862fae154a8b0b3044c450457900d2d66ab340416d1aaa8913fb1444",
    "8533e8772353df080b6255d9ebf52a460d269a246b4d48c42ca58656e7a9f6c3",
    "e0221706e2c4f40d9147acb7a09521318bf3386ba12bf26774e7850537ae3152",
    "59e6441c42428041efddbbf970e2f664a8b510cc796e1b45064ef84a709771bb",
    "e16d2eda1e772f6c9dc977c5027bf0c1487dc78a58c5391323d6adf73574f089",
    "5abefdec7082d75d08b770acde569395ec5ff8e413edfa5c9c4a33146242f14f",
    "a398bcdaa2156db4c63e15ec0882d19acce60605bca6b4a567b25ffddaa5985d",
    "14912b561fa1f094e92a9f424b804c8d07570e2768a8d73388997fa16d969327",
    "3cd42e5d06187866eba80e864e14ac622505b8d784fd08e3361100000fbf8c74",
    "5c12ca982ebd21b65389079920d4ba4c4c7aee69baf5892738e67f0875f36b6e",
    "561153d08219dd8e3967b635118a5ca920cb5e14a63b72847887ef3e899839e9",
    "6f629278f4e9a0d622089067bda150654a78a552186578bd0e3845c51fac1b8d",
    "0acb90b5f92eaa7058ddf80371e9df5c986f52601f3b1d9624cb8670014b5448",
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
