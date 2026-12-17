#!/usr/bin/env python3
"""Verify realized nextest shard selections partition the filtered inventory."""

from __future__ import annotations

import json
import os
from pathlib import Path
import sys

import ci_workspace_timings
import ci_group_selection as scoped
from ci_workspace_duration_basis import read_workspace_durations
from ci_formatter_corpus import FORMATTER_CORPUS_TESTS
from ci_shard_lanes import SHARD_LANES_BY_MODE, binary_lane, has_catalog_module_rows, test_lane


SHARD_COUNT = 13
RT_PARITY_SHARD_COUNT = 5
ROOT = Path("realized-shards")
RT_PARITY_ROOT = Path("realized-rt-parity")
EXCLUDED_BINARIES = {
    "rt_parity_native",
    "px8f_buffer_native",
    "px8f_write_partition",
}

# D2 (CI-GATE-TIME-REDUCTION) AC-NO-FALSE-GREEN: the required control arms of the
# rt_parity_native grids that were decomposed from monolithic #[test]s into one
# independently-schedulable #[test] per arm. rt_parity_native is excluded from the
# 9-way partition above (it runs in its own native-slow job), but it is still
# DISCOVERED in the authority inventory, so this INDEPENDENT roster verifies every
# decomposed arm is present: a split that silently drops an arm (a per-mutation
# test removed at the source) reds here, because the roster cannot shrink with the
# source. The former monolithic grids' trailing whole-run "mutation_is_exact"
# union is rehomed here. Renaming or retiring an arm is a deliberate, reviewed
# change that must update this roster in lockstep.
REQUIRED_RT_PARITY_ARMS = {
    # direct_application_population (5)
    "checked_ih_direct_application_drop_call_refuses_and_restores",
    "checked_ih_direct_application_vary_transport_refuses_and_restores",
    "checked_ih_direct_application_permute_captures_refuses_and_restores",
    "checked_ih_direct_application_drop_capture_refuses_and_restores",
    "checked_ih_direct_application_environment_for_result_refuses_and_restores",
    # full_demand fan-out / population (1)
    "static_response_full_demand_fan_out_population_is_distinct",
    # full_demand producer/K-row (8)
    "static_response_full_demand_drop_row_reds_and_restores",
    "static_response_full_demand_duplicate_row_reds_and_restores",
    "static_response_full_demand_vary_row_reds_and_restores",
    "static_response_full_demand_merge_k_reds_and_restores",
    "static_response_full_demand_response_operation_reds_and_restores",
    "static_response_full_demand_response_prior_reds_and_restores",
    "static_response_full_demand_response_app_env_reds_and_restores",
    "static_response_full_demand_causal_prefix_reds_and_restores",
    # full_demand census (12): read/write x {drop,permute,vary} x {capture,input}
    "static_response_full_demand_read_drop_capture_reaches_and_restores",
    "static_response_full_demand_read_permute_capture_reaches_and_restores",
    "static_response_full_demand_read_vary_capture_reaches_and_restores",
    "static_response_full_demand_read_drop_input_reaches_and_restores",
    "static_response_full_demand_read_permute_input_reaches_and_restores",
    "static_response_full_demand_read_vary_input_reaches_and_restores",
    "static_response_full_demand_write_drop_capture_reaches_and_restores",
    "static_response_full_demand_write_permute_capture_reaches_and_restores",
    "static_response_full_demand_write_vary_capture_reaches_and_restores",
    "static_response_full_demand_write_drop_input_reaches_and_restores",
    "static_response_full_demand_write_permute_input_reaches_and_restores",
    "static_response_full_demand_write_vary_input_reaches_and_restores",
    # CI-UNDER-TWENTY-MINUTES split arms, each independently schedulable.
    "static_response_context_demand_delete_reaches_and_restores",
    "static_response_context_demand_vary_k_reaches_and_restores",
    "static_response_context_demand_vary_body_reaches_and_restores",
    "static_response_context_demand_vary_capture_reaches_and_restores",
    "static_response_context_demand_vary_input_reaches_and_restores",
    "static_response_context_demand_duplicate_is_idempotent",
    "checked_ih_fresh_result_coemission_only_is_not_paired",
    "checked_ih_fresh_result_source_to_active_edge_is_paired",
    "checked_ih_fresh_result_active_answer_route_is_paired",
    "checked_ih_fresh_result_header_to_ret_input_is_paired",
    "checked_ih_fresh_result_ret_case_body_origin_is_paired",
    "checked_ih_fresh_result_forward_emission_order_is_paired",
    "checked_ih_fresh_result_pairing_leg_roster_covers_all",
    "composed_return_forward_ret_authority_population_is_exact",
    "composed_return_forward_ret_authority_read_removal_stripe_0",
    "composed_return_forward_ret_authority_read_removal_stripe_1",
    "composed_return_forward_ret_authority_read_removal_stripe_2",
    "composed_return_forward_ret_authority_read_removal_stripe_3",
    "composed_return_forward_ret_authority_write_removal_stripe_0",
    "composed_return_forward_ret_authority_write_removal_stripe_1",
    "composed_return_forward_ret_authority_write_removal_stripe_2",
    "composed_return_forward_ret_authority_write_removal_stripe_3",
    "composed_return_forward_ret_authority_removal_stripes_cover_all",
    "composed_return_forward_ret_wrong_member_refuses",
    "composed_return_forward_ret_projection_disagreement_refuses",
    "composed_return_forward_ret_wrong_source_refuses",
    "composed_return_forward_ret_producer_source_from_entry_refuses",
    "composed_return_forward_ret_wrong_sink_refuses",
    # owner_body (11)
    "static_response_owner_body_context_zero_reds_and_restores",
    "static_response_owner_body_response_operation_reds_and_restores",
    "static_response_owner_body_raw_host_result_reds_and_restores",
    "static_response_owner_body_raw_worker_reds_and_restores",
    "static_response_owner_body_omit_k_call_reds_and_restores",
    "static_response_owner_body_duplicate_k_call_reds_and_restores",
    "static_response_owner_body_before_host_validation_reds_and_restores",
    "static_response_owner_body_after_answer_collapse_reds_and_restores",
    "static_response_owner_body_trap_bypass_reds_and_restores",
    "static_response_owner_body_vary_ret_reds_and_restores",
    "static_response_owner_body_omit_owner_definition_reds_and_restores",
}


class ShardCheckError(RuntimeError):
    pass


# The planner weights each test by its row in the pinned duration basis and
# falls back to an estimate for a test with no row. A long test with no row
# can be stacked onto one shard with other long tests. This threshold names
# the tests whose absence is worth a refresh (CI-DURATION-BASIS-REFRESH).
REFRESH_THRESHOLD_SECONDS = 300
REPO_ROOT = Path(__file__).resolve().parent.parent


def basis_refresh_due(records, basis) -> list[str]:
    """Return the realized identities that call for a basis refresh.

    `records` are realized terminal timing records; `basis` holds the
    identities that have a row in the pinned duration basis. An identity is
    due when it passed in more than REFRESH_THRESHOLD_SECONDS and has no row.
    """
    return sorted({
        record["test_id"]
        for record in records
        if record["result"] == "PASS"
        and record["seconds"] > REFRESH_THRESHOLD_SECONDS
        and record["test_id"] not in basis
    })


def report_basis_refresh_due(due: list[str]) -> None:
    """Warn on the run page and record the list in the job summary; never fail."""
    print(f"CI_DURATION_BASIS_REFRESH_DUE count={len(due)}")
    if not due:
        return
    line = "duration basis refresh due: " + ", ".join(due)
    print(f"::warning::{line}")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        try:
            with open(summary, "a", encoding="utf-8") as handle:
                handle.write(line + "\n")
        except OSError:
            pass


def read_listing(path: Path) -> tuple[set[tuple[str, str]], set[tuple[str, str]], set[tuple[str, str]], dict[tuple[str, str], str]]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise ShardCheckError(f"{path}: invalid JSON") from error
    if not isinstance(value, dict):
        raise ShardCheckError(f"{path}: listing is not an object")
    count = value.get("test-count")
    suites = value.get("rust-suites")
    if not isinstance(count, int) or isinstance(count, bool) or count <= 0:
        raise ShardCheckError(f"{path}: test-count must be a positive integer")
    if not isinstance(suites, dict) or not suites:
        raise ShardCheckError(f"{path}: rust-suites must be a non-empty map")

    discovered: set[tuple[str, str]] = set()
    selected: set[tuple[str, str]] = set()
    excluded: set[tuple[str, str]] = set()
    classifications: dict[tuple[str, str], str] = {}
    for suite in suites.values():
        if not isinstance(suite, dict):
            raise ShardCheckError(f"{path}: rust-suites contains a malformed suite")
        binary_id = suite.get("binary-id")
        binary_name = suite.get("binary-name")
        testcases = suite.get("testcases")
        if not isinstance(binary_id, str) or not binary_id:
            raise ShardCheckError(f"{path}: suite has no non-empty binary-id")
        if not isinstance(binary_name, str) or not binary_name:
            raise ShardCheckError(f"{path}: suite has no non-empty binary-name")
        if not isinstance(testcases, dict):
            raise ShardCheckError(f"{path}: suite has no testcase map")
        for testcase, metadata in testcases.items():
            if not isinstance(testcase, str) or not testcase:
                raise ShardCheckError(f"{path}: suite has an invalid testcase")
            if not isinstance(metadata, dict):
                raise ShardCheckError(f"{path}: testcase metadata is not an object")
            filter_match = metadata.get("filter-match")
            status = filter_match.get("status") if isinstance(filter_match, dict) else None
            if status not in {"matches", "mismatch"}:
                raise ShardCheckError(f"{path}: testcase has invalid filter-match status")
            identity = (binary_id, testcase)
            if identity in discovered:
                raise ShardCheckError(
                    f"{path}: duplicate canonical identity {binary_id!r} {testcase!r}"
                )
            discovered.add(identity)
            classifications[identity] = binary_name
            if status == "matches":
                selected.add(identity)
                if binary_name in EXCLUDED_BINARIES:
                    excluded.add(identity)
    if len(discovered) != count:
        raise ShardCheckError(
            f"{path}: test-count {count} differs from {len(discovered)} discovered testcases"
        )
    return discovered, selected, excluded, classifications


def artifact_paths(root: Path, count=SHARD_COUNT) -> list[tuple[Path, Path, Path, Path]]:
    expected = {f"realized-shard-{index}" for index in range(1, count + 1)}
    artifacts = {path.name: path for path in root.iterdir() if path.is_dir()} if root.is_dir() else {}
    if set(artifacts) != expected:
        raise ShardCheckError(f"expected exactly {count} realized-shard artifacts")
    paths = []
    for index in range(1, count + 1):
        artifact = artifacts[f"realized-shard-{index}"]
        members = (
            artifact / "unfiltered-inventory.json",
            artifact / "inventory.json",
            artifact / f"selected-{index}.json",
            artifact / "workspace-timings.json",
        )
        if not all(member.is_file() for member in members):
            raise ShardCheckError(f"{artifact}: required artifact member is missing")
        paths.append(members)
    return paths


def check_rt_parity_shards() -> int:
    expected = {f"rt-parity-shard-{index}" for index in range(1, RT_PARITY_SHARD_COUNT + 1)}
    artifacts = {path.name: path for path in RT_PARITY_ROOT.iterdir() if path.is_dir()} if RT_PARITY_ROOT.is_dir() else {}
    if set(artifacts) != expected:
        raise ShardCheckError(
            f"expected exactly {RT_PARITY_SHARD_COUNT} rt_parity_native shard artifacts"
        )

    inventories = []
    selections = []
    for index in range(1, RT_PARITY_SHARD_COUNT + 1):
        artifact = artifacts[f"rt-parity-shard-{index}"]
        inventory_path = artifact / "inventory.json"
        selected_path = artifact / f"selected-{index}.json"
        if not inventory_path.is_file() or not selected_path.is_file():
            raise ShardCheckError(f"{artifact}: required rt_parity shard member is missing")
        inventories.append(read_listing(inventory_path))
        selections.append(read_listing(selected_path))

    authority_discovered, authority_live, _, _ = inventories[0]
    for discovered, live, _, _ in inventories[1:]:
        if discovered != authority_discovered or live != authority_live:
            raise ShardCheckError("rt_parity_native shard inventories differ")
    union: set[tuple[str, str]] = set()
    for discovered, selected, _, _ in selections:
        if discovered != authority_discovered:
            raise ShardCheckError("rt_parity_native selected listing differs from inventory")
        if not selected:
            raise ShardCheckError("rt_parity_native shard selection is empty")
        if union & selected:
            raise ShardCheckError("rt_parity_native shard selections overlap")
        union |= selected
    if union != authority_live:
        raise ShardCheckError("rt_parity_native shard union differs from full suite")
    return len(union)


def lane_authorities(listings, shard_lanes):
    """Require full catalog discovery; compare any language lane to its projection."""
    full = listings[shard_lanes["catalog"][0]]
    stripped_ids = {identity for identity, name in full[3].items() if binary_lane(name) == "catalog"}
    if not stripped_ids:
        raise ShardCheckError("full inventory has no catalog integration identities")
    if not has_catalog_module_rows(full[1], full[3]):
        raise ShardCheckError("full live inventory has no catalog module tests in non-catalog binaries")
    # The private lib rows are discovered in both trees, but run only on the
    # full-tree lane. Only the catalog integration targets disappear from L.
    projected = (*[rows - stripped_ids for rows in full[:3]],
                 {identity: name for identity, name in full[3].items() if identity not in stripped_ids})
    for lane, slots in shard_lanes.items():
        expected = full if lane == "catalog" else projected
        if any(listings[slot] != expected for slot in slots):
            raise ShardCheckError(f"{lane} unfiltered inventory differs from full-tree authority")
    return full


def main() -> int:
    args = sys.argv[1:]
    catalog_only = args == ["--catalog-only"]
    split = catalog_only or args == ["--catalog-split"]
    if args and not split:
        raise SystemExit("usage: check-ci-shard-union.py [--catalog-split | --catalog-only]")
    selection = json.loads(os.environ["CI_GROUP_SELECTION"]) if "CI_GROUP_SELECTION" in os.environ else None
    seats = selection["matrix"]["include"] if selection is not None else []
    count = len(seats) if selection is not None else SHARD_COUNT
    if selection is not None and count == 0:
        if selection["parity"]:
            print(f"native parity partition verified: {check_rt_parity_shards()} identities")
        return 0
    shard_lanes = (SHARD_LANES_BY_MODE["catalog-only" if catalog_only else "full"]
                   if selection is None else {
                       lane: tuple(i for i, seat in enumerate(seats) if seat["lane"] == lane)
                       for lane in {seat["lane"] for seat in seats}
                   })
    split = split or selection is not None
    try:
        artifacts = artifact_paths(ROOT, count)
        unfiltered = [read_listing(paths[0]) for paths in artifacts]
        inventories = [read_listing(paths[1]) for paths in artifacts]
        selections = [read_listing(paths[2]) for paths in artifacts]
        authority_discovered, authority_live, authority_excluded, authority_classes = (
            lane_authorities(unfiltered, shard_lanes) if split and "catalog" in shard_lanes else unfiltered[0]
        )
        if (not split or "catalog" not in shard_lanes) and any(
            (rows[0], rows[1], rows[2], rows[3]) != (
                authority_discovered, authority_live, authority_excluded, authority_classes
            )
            for rows in unfiltered[1:]
        ):
            raise ShardCheckError("unfiltered inventories differ")
        formatter_relevant = os.environ.get("CI_FORMATTER_CORPUS_RELEVANT", "true")
        if formatter_relevant not in {"true", "false"}:
            raise ShardCheckError("formatter corpus gate must be true or false")
        skips = set()
        if formatter_relevant == "false":
            if not FORMATTER_CORPUS_TESTS <= authority_live:
                raise ShardCheckError("formatter corpus exclusion absent from authority inventory")
            skips = FORMATTER_CORPUS_TESTS
        population = authority_live - authority_excluded - skips
        lanes = {slot: lane for lane, slots in shard_lanes.items() for slot in slots}
        lane_populations = {
            lane: {row for row in population if test_lane(authority_classes[row], row) == lane}
            for lane in shard_lanes
        } if split else {None: population}
        if selection is not None:
            if "catalog" not in shard_lanes and any(binary_lane(name) == "catalog" for name in authority_classes.values()):
                raise ShardCheckError("projected inventory contains catalog integration tests")
            # Re-derive expected selections from the authoritative live rows
            # and the independent classifier output, not from shard filters.
            lanes = {i: (seat["lane"], seat["pool"]) for i, seat in enumerate(seats)}
            lane_populations = {}
            for i, seat in enumerate(seats):
                lane_populations[lanes[i]] = {row for row in population
                    if scoped.accepts(selection, row, authority_classes[row], seat)}
            selected_rows = set().union(*lane_populations.values())
            visible_expected = {row for row in population if scoped.accepts(
                selection, row, authority_classes[row],
                {"lane": test_lane(authority_classes[row], row), "pool": "mixed"})}
            if selected_rows != visible_expected:
                raise ShardCheckError("matrix omits selected targets or lanes")
            population = selected_rows
        elif catalog_only:
            population = lane_populations["catalog"]
        for index, (discovered, selected, _, classes) in enumerate(inventories):
            if discovered != unfiltered[index][0] or (split and classes != unfiltered[index][3]):
                raise ShardCheckError("filtered and unfiltered discovered inventories differ")
            lane = lanes[index] if split else None
            if selected != lane_populations[lane]:
                raise ShardCheckError("filtered inventory differs from unfiltered live complement")
        for index, (discovered, selected, _, classes) in enumerate(selections):
            if discovered != unfiltered[index][0] or (split and classes != unfiltered[index][3]):
                raise ShardCheckError("selected listing differs from unfiltered authority")
            lane = lanes[index] if split else None
            if split and not selected <= lane_populations[lane]:
                raise ShardCheckError("realized shard selection crosses its lane boundary")
        union: set[tuple[str, str]] = set()
        for _, selected, _, _ in selections:
            if union & selected:
                raise ShardCheckError("realized shard selections overlap")
            union |= selected
        if union != population:
            raise ShardCheckError("realized shard union differs from filtered inventory")
        timing_artifacts = []
        fallback_populations = {}
        configured_run_id = os.environ.get("GITHUB_RUN_ID")
        expected_run_id = None
        if configured_run_id is not None:
            try:
                expected_run_id = int(configured_run_id)
            except ValueError as error:
                raise ShardCheckError("GITHUB_RUN_ID is not an integer") from error
            if expected_run_id <= 0:
                raise ShardCheckError("GITHUB_RUN_ID must be positive")
        for shard, paths in enumerate(artifacts, 1):
            selected_ids = {
                f"{binary_id} {testcase}"
                for binary_id, testcase in selections[shard - 1][1]
            }
            try:
                timing_artifact = ci_workspace_timings.load_artifact(paths[3])
                ci_workspace_timings.validate_artifact(
                    timing_artifact,
                    expected_run_id=expected_run_id,
                    expected_shard=shard,
                    expected_shard_count=count,
                    expected_ids=selected_ids,
                )
            except ci_workspace_timings.TimingArtifactError as error:
                raise ShardCheckError(f"{paths[3]}: {error}") from error
            lane = lanes[shard - 1] if split else None
            fallback_population = fallback_populations.setdefault(lane, timing_artifact["fallbacks"])
            if fallback_population != timing_artifact["fallbacks"]:
                raise ShardCheckError("workspace timing artifacts disagree on fallback identities")
            for fallback in timing_artifact["fallbacks"]:
                binary_id, _, testcase = fallback["test_id"].partition(" ")
                if (binary_id, testcase) not in lane_populations[lane]:
                    raise ShardCheckError(
                        "workspace fallback identity is absent from the live inventory: "
                        + fallback["test_id"]
                    )
            timing_artifacts.append(timing_artifact)
        run_ids = {artifact["run_id"] for artifact in timing_artifacts}
        if len(run_ids) != 1:
            raise ShardCheckError("workspace timing artifacts belong to different runs")
        refresh_due = basis_refresh_due(
            [record for artifact in timing_artifacts for record in artifact["records"]],
            read_workspace_durations(REPO_ROOT),
        )
        # AC-NO-FALSE-GREEN: every decomposed rt_parity control arm must be present
        # in the authority inventory. rt_parity_native is excluded from the shard
        # partition (own job) but still discovered, so this catches a silently
        # dropped arm that the union check above cannot -- a dropped arm shrinks
        # BOTH the union and the inventory together, so only an independent roster
        # sees it.
        rt_parity_arms = {
            testcase
            for (binary_id, testcase) in authority_discovered
            if authority_classes[(binary_id, testcase)] == "rt_parity_native"
        }
        missing_arms = REQUIRED_RT_PARITY_ARMS - rt_parity_arms
        if missing_arms:
            raise ShardCheckError(
                "required rt_parity_native control arms missing from the realized "
                "inventory (a decomposed grid silently dropped an arm): "
                + ", ".join(sorted(missing_arms))
            )
        rt_parity_count = (
            check_rt_parity_shards()
            if (selection["parity"] if selection is not None else not catalog_only and RT_PARITY_ROOT.exists())
            else None
        )
    except ShardCheckError as error:
        print(f"realized-shard check failed: {error}", file=sys.stderr)
        return 2
    print(
        f"realized shard partition verified: {len(union)} canonical test identities; "
        f"{len(REQUIRED_RT_PARITY_ARMS)} required rt_parity control arms present"
        + (
            f"; {rt_parity_count} rt_parity_native identities across {RT_PARITY_SHARD_COUNT} shards"
            if rt_parity_count is not None else ""
        )
    )
    report_basis_refresh_due(refresh_due)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
