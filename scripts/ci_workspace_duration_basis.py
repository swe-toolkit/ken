"""Read or derive the pinned shared workspace weighting population (not calibration)."""
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys

from ci_workspace_timings import validate_artifact

RUN = "51609854543"
HEAD = "7232b65460171031823c8328d5b8a01d7660e249"
SHARD_COUNTS = (1420, 1423, 1422, 1422, 1423, 253, 255, 248, 253, 253, 254, 248, 255)
PATH = Path(f"docs/program/evidence/ci-workspace-run-{RUN}/duration-basis.jsonl")
DERIVER = "scripts/ci_workspace_duration_basis.py"
# To reproduce the snapshot, check out this commit and give the deriver the
# run's downloaded realized-shard-* directories:
#   python3 scripts/ci_workspace_duration_basis.py ARTIFACTS OUTPUT DERIVER_COMMIT
# OUTPUT is then this file's snapshot, byte for byte. The three pins below can
# only be written in a later commit; the deriver prints them.
DERIVER_COMMIT = "5fffec450d364c18b31151ff22732dfb4eee687b"
DERIVER_SHA256 = "cabee7e29ec1afc525c1efbd910e33fb74cdf7b0dc29f5fa5fb3265a81fd8437"
RULE = "passed terminal records only; exclude all fallback estimates"
RECORDS_SHA256 = "228bf5b8625bcaf1670d1d80a9824ed60e4f5d5a8362b2871c3615713a002318"
RAW_SHA256 = (
    "1574bf4f90baf45d4ca5e72217ccc41e3ca88fff1add6cc3cc4a2f6cc4772f12",
    "0be4ba6f8663ff854510edbc3bb32e3cb76ce9febb3510dbad72ca638247ad44",
    "6a5cf043ab39bdb3e2b68f4655fb467fa97bd2dfa858ce40c4e6bb1f8db1ec3b",
    "76ced4290fa838a558d05e731c9b0047de6e4a9eb8cc834ab5c715809eecff37",
    "0f7463130b0ce62cdd01559ef8646f51d80e4f38d6dd4cf36be633e4a8a74bd5",
    "b5c5e61faad3c6cf284cdd4fef6362546f50c4b4c085765a112444419f855af0",
    "ccb413dc957b3468030cbfc47729f0eb7c34c3afc4ad4c9d85dc35b0d36092f8",
    "b42f6401b633112ca86a37a4404170d43139b67075914b79d566a67fe9f36f1a",
    "1d1debfec215473a1e99e1a31eff0473c402b1d1b7daf1067756c43ec083bad3",
    "d977ff94fff0e8e982cfa24215513bfae930f5c207ffbe3a9360c7ef077daf25",
    "799e5440e4f8040393c59ce7c1a5470567302c5526e4455a19f02b73083214b2",
    "6abe2da0d6e090c3a6cfcafc131d23a1784d99d4e8bf4251b294af18fe2caeb8",
    "5ef5c6b8ea4b2055c7f7425c83c9679ce53df4659d679e0b4d0fedb7c53bcf88",
)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def validate(path, deriver=None, records=None):
    """Read a snapshot, checking it against the pins unless told what to expect."""
    deriver_commit, deriver_sha256 = deriver or (DERIVER_COMMIT, DERIVER_SHA256)
    try:
        header_line, body = path.read_bytes().split(b"\n", 1)
        h = json.loads(header_line)
        if (h["run_id"], h["head"], h["shard_count"], h["terminal_count"], h["exclusion"],
            h["deriver"]["path"], h["deriver"]["sha256"]) != (
                RUN, HEAD, len(SHARD_COUNTS), sum(SHARD_COUNTS), RULE, DERIVER,
                deriver_sha256):
            raise ValueError("incorrect source or derivation provenance")
        if h["deriver"]["commit"] != deriver_commit:
            raise ValueError("invalid derivation commit")
        if tuple(h["raw_sha256"]) != RAW_SHA256:
            raise ValueError("incorrect raw artifact SHA-256 list in shard order")
        if sha256(body) != h["records_sha256"] or h["records_sha256"] != (records or RECORDS_SHA256):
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
    source = Path(__file__).read_bytes()
    if subprocess.check_output(git + [f"{commit}:{DERIVER}"]) != source:
        raise ValueError("deriver differs from named commit")
    source_sha256 = sha256(source)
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
              "deriver": {"path": DERIVER, "commit": commit, "sha256": source_sha256},
              "records_sha256": sha256(body)}
    output.write_bytes(json.dumps(header, sort_keys=True).encode() + b"\n" + body)
    validate(output, deriver=(commit, source_sha256), records=header["records_sha256"])
    return {"DERIVER_COMMIT": commit, "DERIVER_SHA256": source_sha256,
            "RECORDS_SHA256": header["records_sha256"]}


if __name__ == "__main__":
    source_dir, output, commit = sys.argv[1:]
    for name, value in derive(Path(source_dir), Path(output), commit).items():
        print(f'{name} = "{value}"')
