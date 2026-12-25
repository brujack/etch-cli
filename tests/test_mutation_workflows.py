"""The mutation targets run capped and sharded, and the workflows use them."""

import re
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
WORKFLOWS = ROOT / ".github" / "workflows"
MONTHLY = (WORKFLOWS / "mutation-testing.yml").read_text()
PER_PR = (WORKFLOWS / "mutation-pr.yml").read_text()


def dry_run(*args):
    result = subprocess.run(
        ["make", "-n", *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        stdin=subprocess.DEVNULL,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    return result.stdout


@pytest.mark.parametrize(
    "args", [("mutants",), ("mutants-diff", "DIFF=/tmp/pr.diff")], ids=lambda a: a[0]
)
def test_target_is_capped_and_isolated(args):
    recipe = dry_run(*args)
    before_cargo, cargo = recipe.split("cargo mutants", 1)
    for setting in ("ulimit -v 8388608", "ulimit -f 1048576", "ulimit -c 0"):
        assert setting in before_cargo
    assert re.search(r'export HOME="\$t/home" TMPDIR="\$t"', before_cargo)
    assert "--timeout-multiplier 5 --minimum-test-timeout 30" in cargo
    assert not re.search(r"--timeout[ =]", cargo)
    assert "mutants.out/exit-code" in cargo


def test_shard_is_passed_only_when_given():
    assert "--shard 3/10 --sharding round-robin" in dry_run(
        "mutants", "MUTANT_SHARD=3/10"
    )
    assert "--shard" not in dry_run("mutants")


@pytest.mark.parametrize("diff", ["DIFF=", "DIFF=/nonexistent/pr.diff"])
def test_diff_target_refuses_an_unreadable_diff(diff):
    result = subprocess.run(
        ["make", "mutants-diff", diff],
        cwd=ROOT,
        capture_output=True,
        text=True,
        stdin=subprocess.DEVNULL,
        check=False,
    )
    assert result.returncode != 0
    assert "usage: make mutants-diff" in result.stderr


def test_workflows_run_the_capped_targets_only():
    assert "make mutants-diff DIFF=/tmp/pr.diff" in PER_PR
    assert "make mutants MUTANT_SHARD=" in MONTHLY
    for text in (PER_PR, MONTHLY):
        assert not re.search(r"cargo mutants\s+-", text)


def test_shard_count_matches_the_matrix():
    count = int(re.search(r'^  SHARDS: "(\d+)"$', MONTHLY, re.MULTILINE).group(1))
    shards = re.search(r"^        shard: \[([\d, ]+)\]$", MONTHLY, re.MULTILINE).group(
        1
    )
    assert [int(s) for s in shards.split(",")] == list(range(count))


def test_monthly_results_are_read_where_cargo_mutants_writes_them():
    """In a workspace that is the repository root, not the crate directory."""
    assert "path: mutants.out/" in MONTHLY
    assert "lib/mutants.out" not in MONTHLY
    assert "scripts/mutation_score.py" in MONTHLY


def test_score_job_runs_after_a_failed_shard():
    """Without a condition, `needs` skips the job and no shard is named."""
    score_job = MONTHLY.split("\n  score:\n", 1)[1]
    assert "\n    if: ${{ !cancelled() }}\n" in score_job
