#!/usr/bin/env python3
"""Verify exact catalog-feature discovery, selection, and realized partitions."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from ci_formatter_corpus import CATALOG_FORMATTER_CORPUS_TESTS
from ci_workspace_timings import listed_identities, parse_terminal_log, TimingArtifactError

BINARY = "ken-elaborator"
PARTS = 3
PRIVATE_TESTS = frozenset({
    "elab::subset_sigma_census::catalog_five_closures_introduce_thirteen_independently_checked_pairs",
    "modules::namespace_effect_tests::priority_queue_actual_export_table_is_exactly_the_six_name_api",
    "modules::cat_numeric_interval_public_export_tests::rational_interval_public_export_population_requires_review",
    "modules::cat_protocol_encoding_public_export_tests::protocol_encoding_export_tables_are_exactly_the_public_api",
    "modules::cat_protocol_encoding_public_export_tests::crc32_export_table_is_exactly_the_public_api",
    "modules::cat_protocol_encoding_public_export_tests::record_log_export_table_is_exactly_the_public_api",
    "modules::cat_protocol_http1_route_public_export_tests::route_export_table_is_exactly_the_public_api",
    "modules::cat_serialization_public_export_tests::json_text_export_table_is_exactly_the_public_api",
    "modules::cat_serialization_public_export_tests::json_number_text_export_table_is_exactly_the_public_api",
    "modules::cat_serialization_public_export_tests::json_members_export_table_is_exactly_the_public_api",
    "seal2_tests::producer_closure::catalog_source_root_confinement_certificate",
})
PARTITION_PINS = frozenset({
    "r_layer_tests::cat_kenfmt_corpus::formatter_corpus_parts_cover_every_unit_exactly_once",
    "r_layer_tests::cat_kenfmt_corpus::formatter_corpus_language_and_catalog_partition_the_original_population",
})
ALWAYS = frozenset((BINARY, test) for test in PRIVATE_TESTS | PARTITION_PINS)
CATALOG = ALWAYS | CATALOG_FORMATTER_CORPUS_TESTS


def selected_rows(relevant):
    return CATALOG if relevant else ALWAYS


def identities(rows):
    return {f"{binary} {test}" for binary, test in rows}


def filter_expression(relevant):
    tests = " | ".join(f"test(={test})" for _, test in sorted(selected_rows(relevant)))
    return f"binary_id(={BINARY}) & ({tests})"


def check(off, on, selected, relevant):
    all_off, live_off = off
    all_on, live_on = on
    all_selected, live_selected = selected
    gated = identities(CATALOG)
    if gated & all_off or all_on != all_off | gated or live_on != live_off | gated:
        raise ValueError("catalog feature changes the lib inventory by the wrong identities")
    expected = identities(selected_rows(relevant))
    if all_selected != all_on or live_selected != expected:
        raise ValueError("catalog lib selection differs from the exact gated selection")
    return expected


def record_partition(off, on, selected, log, relevant):
    expected = check(off, on, selected, relevant)
    records = parse_terminal_log(log, expected, selected[0], require_complete=False)
    if not records or any(row["result"] != "PASS" for row in records):
        raise ValueError("catalog partition needs non-empty passing terminal results")
    return [row["test_id"] for row in records]


def check_union(parts, relevant, count=PARTS):
    if len(parts) != count:
        raise ValueError(f"expected exactly {count} catalog partitions")
    seen = set()
    for part in parts:
        if not isinstance(part, list) or not part or not all(isinstance(row, str) for row in part):
            raise ValueError("invalid or empty catalog partition")
        unique = set(part)
        if len(unique) != len(part) or seen & unique:
            raise ValueError("duplicate realized catalog identity")
        seen.update(unique)
    expected = identities(selected_rows(relevant))
    if seen != expected:
        raise ValueError(f"catalog partition union differs: missing={sorted(expected - seen)}, "
                         f"unexpected={sorted(seen - expected)}")
    return len(seen)


def assert_rejected(action):
    try:
        action()
    except ValueError:
        return
    raise AssertionError("bad catalog inventory or partition passed")


def matrix_union_self_test():
    expected = sorted(identities(CATALOG))
    with tempfile.TemporaryDirectory() as scratch:
        directory = Path(scratch) / "artifacts"
        first = directory / "catalog-lib-part-7"
        second = directory / "catalog-lib-part-10"
        for artifact, rows in ((first, expected[::2]), (second, expected[1::2])):
            artifact.mkdir(parents=True)
            (artifact / "catalog-unit-partition.json").write_text(json.dumps(rows))
        env = {**os.environ, "CI_FORMATTER_CORPUS_RELEVANT": "true",
               "CI_GROUP_SELECTION": json.dumps({"matrix": {"include": [
                   {"shard": 4, "catalog_part": 0},
                   {"shard": 7, "catalog_part": 1},
                   {"shard": 10, "catalog_part": 2},
               ]}})}
        command = [sys.executable, str(Path(__file__).resolve()), "check-matrix-union", str(directory)]

        def run():
            return subprocess.run(command, env=env, text=True, capture_output=True)

        good = run()
        partition = second / "catalog-unit-partition.json"
        original = partition.read_text()
        partition.write_text(json.dumps(expected[3::2]))
        missing_identity = run()
        partition.write_text(original)
        # Move the artifact out of the input directory without changing its contents.
        parked = Path(scratch) / second.name
        second.rename(parked)
        missing_artifact = run()
        parked.rename(second)
        (directory / "catalog-lib-part-4").mkdir()
        extra_artifact = run()

        controls = (
            ("two parts", good, 0, f"{len(expected)} realized identities"),
            ("missing identity", missing_identity, 2, f"missing={[expected[1]]}"),
            ("missing artifact", missing_artifact, 2, "catalog artifacts differ:"),
            ("extra artifact", extra_artifact, 2, "catalog artifacts differ:"),
        )
        failures = [f"{name}: expected rc{rc} and {message!r}, got rc{result.returncode}: "
                    f"{result.stdout}{result.stderr}"
                    for name, result, rc, message in controls
                    if result.returncode != rc or message not in (result.stdout if rc == 0 else result.stderr)]
        assert not failures, "matrix union controls:\n" + "\n".join(failures)


def self_test():
    base = {f"{BINARY} language_test"}
    gated = identities(CATALOG)
    assert len(gated) == 16 and len(ALWAYS) == 13
    on = base | gated
    for relevant in (False, True):
        expected = identities(selected_rows(relevant))
        selected = (on, expected)
        assert check((base, base), (on, on), selected, relevant) == expected
        one = min(gated)
        assert_rejected(lambda: check((base | {one}, base | {one}), (on, on), selected, relevant))
        assert_rejected(lambda: check((base, base), (on - {one}, on - {one}), selected, relevant))
        wrong_mode = (on, identities(selected_rows(not relevant)))
        assert_rejected(lambda: check((base, base), (on, on), wrong_mode, relevant))
        parts = [sorted(expected)[index::PARTS] for index in range(PARTS)]
        logs = ["".join(f"  PASS [0.123s] ({i}/{len(part)}) {row}\n"
                        for i, row in enumerate(part, 1)) for part in parts]
        realized = [record_partition((base, base), (on, on), selected, log, relevant)
                    for log in logs]
        assert check_union(realized, relevant) == len(expected)
        assert_rejected(lambda: check_union([realized[0], realized[0], realized[2]], relevant))
        assert_rejected(lambda: check_union([realized[0], realized[1], realized[2][1:]], relevant))
    matrix_union_self_test()


def main(argv):
    relevant = os.environ.get("CI_FORMATTER_CORPUS_RELEVANT") != "false"
    try:
        if argv == ["filter"]:
            print(filter_expression(relevant))
        elif argv == ["self-test"]:
            self_test()
            print("catalog lib selection self-test passed")
        elif argv and (len(argv), argv[0]) in ((4, "check"), (6, "record-partition")):
            off, on, selected = (listed_identities(json.loads(Path(path).read_text())) for path in argv[1:4])
            if argv[0] == "check":
                count = len(check(off, on, selected, relevant))
                print(f"catalog lib inventory verified: {len(CATALOG)} gated, {count} selected")
            else:
                realized = record_partition(off, on, selected, Path(argv[4]).read_text(), relevant)
                Path(argv[5]).write_text(json.dumps(realized, indent=2) + "\n")
        elif len(argv) == 2 and argv[0] == "check-matrix-union":
            seats = json.loads(os.environ["CI_GROUP_SELECTION"])["matrix"]["include"]
            directory = Path(argv[1])
            expected = {f'catalog-lib-part-{seat["shard"]}' for seat in seats if seat["catalog_part"]}
            actual = {p.name for p in directory.iterdir()} if directory.is_dir() else set()
            if actual != expected:
                raise ValueError(f"catalog artifacts differ: expected {sorted(expected)}, got {sorted(actual)}")
            if expected:
                parts = [json.loads((directory / name / "catalog-unit-partition.json").read_text())
                         for name in sorted(expected)]
                count = check_union(parts, relevant, count=len(expected))
                print(f"catalog lib partition union verified: {count} realized identities")
        elif len(argv) == PARTS + 1 and argv[0] == "check-union":
            count = check_union([json.loads(Path(path).read_text()) for path in argv[1:]], relevant)
            print(f"catalog lib partition union verified: {count} realized identities")
        else:
            raise ValueError("usage: ci-catalog-unit-scope.py filter | self-test | "
                             "check OFF ON SELECTED | record-partition OFF ON SELECTED LOG OUT | "
                             "check-union PART1 PART2 PART3")
    except (OSError, ValueError, TimingArtifactError) as error:
        print(f"catalog lib selection failed: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
