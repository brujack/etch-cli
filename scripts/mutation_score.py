"""
Score a sharded cargo-mutants run.

Usage:
    python3 scripts/mutation_score.py --shards N --minimum PERCENT DIRECTORY

DIRECTORY holds one subdirectory per shard, each a copy of that shard's
`mutants.out` plus the `exit-code` file `make mutants` writes. The score is
(caught + timed out) / (caught + timed out + missed). A missing shard, or one
that stopped before testing its mutants, fails the gate: its mutants would
otherwise drop out of the score unseen.
"""

import argparse
import sys
from pathlib import Path

# cargo-mutants: 0 all caught, 2 some missed, 3 some timed out. Anything else
# (4 is a failing unmutated baseline) means the shard's mutants were not tested.
TESTED_EXIT_CODES = {"0", "2", "3"}


def count_lines(path):
    if not path.is_file():
        return 0
    return sum(1 for line in path.read_text().splitlines() if line.strip())


def shard_problem(shard):
    """Why this shard's counts cannot be trusted, or None."""
    code_file = shard / "exit-code"
    code = code_file.read_text().strip() if code_file.is_file() else "missing"
    if code in TESTED_EXIT_CODES:
        return None
    return f"{shard.name}: cargo-mutants exit code {code or 'empty'}"


def find_problems(shards, expected):
    problems = [p for p in map(shard_problem, shards) if p]
    if len(shards) != expected:
        problems.insert(0, f"expected {expected} shards, found {len(shards)}")
    return problems


def parse_args(argv):
    parser = argparse.ArgumentParser(description="Score a sharded cargo-mutants run.")
    parser.add_argument("--shards", type=int, required=True)
    parser.add_argument("--minimum", type=int, required=True)
    parser.add_argument("directory", type=Path)
    return parser.parse_args(argv)


def main(argv):
    args = parse_args(argv)
    root = args.directory
    shards = sorted(p for p in root.iterdir() if p.is_dir()) if root.is_dir() else []
    problems = find_problems(shards, args.shards)
    caught, missed, timeout = (
        sum(count_lines(shard / f"{name}.txt") for shard in shards)
        for name in ("caught", "missed", "timeout")
    )
    total = caught + missed + timeout
    if total == 0:
        problems.append("no mutants were tested")
    if problems:
        print("\n".join(f"ERROR: {p}" for p in problems), file=sys.stderr)
        return 1

    detected = caught + timeout
    print(
        f"Mutation score: {100 * detected / total:.1f}% (minimum {args.minimum}%), "
        f"caught={caught} missed={missed} timeout={timeout}"
    )
    # Compared as integers so rounding cannot lift a score over the minimum.
    if 100 * detected < args.minimum * total:
        print("FAIL: score is below the minimum", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
