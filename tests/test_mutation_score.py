"""Tests for scripts/mutation_score.py, the monthly mutation-testing gate."""

import os
import sys

import pytest

# Plain `pytest`, as make and CI run it, does not put the repo root on the path.
sys.path.insert(0, os.path.dirname(os.path.dirname(__file__)))
from scripts.mutation_score import main


def write_shard(root, index, exit_code="2", **counts):
    shard = root / f"mutants-output-{index}"
    shard.mkdir()
    for name in ("caught", "missed", "timeout"):
        (shard / f"{name}.txt").write_text("a mutant\n" * counts.get(name, 0))
    if exit_code is not None:
        (shard / "exit-code").write_text(f"{exit_code}\n")
    return shard


def run(root, shards, minimum=60):
    return main(["--shards", str(shards), "--minimum", str(minimum), str(root)])


def test_score_adds_up_every_shard(tmp_path, capsys):
    write_shard(tmp_path, 0, caught=5, missed=1)
    write_shard(tmp_path, 1, caught=2, missed=3, timeout=1, exit_code="3")
    assert run(tmp_path, 2) == 0
    out = capsys.readouterr().out
    assert "66.7%" in out
    assert "caught=7 missed=4 timeout=1" in out


@pytest.mark.parametrize(("caught", "expected"), [(59, 1), (60, 0), (61, 0)])
def test_threshold_boundary(tmp_path, caught, expected):
    write_shard(tmp_path, 0, caught=caught, missed=100 - caught)
    assert run(tmp_path, 1) == expected


def test_score_just_below_the_minimum_fails(tmp_path):
    write_shard(tmp_path, 0, caught=5999, missed=4001)
    assert run(tmp_path, 1) == 1


def test_missing_shard_fails_even_with_a_good_score(tmp_path, capsys):
    write_shard(tmp_path, 0, caught=10)
    assert run(tmp_path, 2) == 1
    assert "expected 2 shards, found 1" in capsys.readouterr().err


@pytest.mark.parametrize("exit_code", ["1", "4", "70", "", None])
def test_shard_that_did_not_test_its_mutants_fails(tmp_path, capsys, exit_code):
    write_shard(tmp_path, 0, caught=10)
    write_shard(tmp_path, 1, caught=10, exit_code=exit_code)
    assert run(tmp_path, 2) == 1
    assert "mutants-output-1" in capsys.readouterr().err


def test_no_mutants_at_all_fails(tmp_path, capsys):
    write_shard(tmp_path, 0, exit_code="0")
    assert run(tmp_path, 1) == 1
    assert "no mutants" in capsys.readouterr().err


def test_missing_directory_fails(tmp_path, capsys):
    assert run(tmp_path / "absent", 1) == 1
    assert "expected 1 shards, found 0" in capsys.readouterr().err
