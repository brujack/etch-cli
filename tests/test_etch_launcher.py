"""Integration tests launch `etch` only through `utils::etch()`.

That launcher points ETCH_STATE_DIR and ETCH_STASH_DIR at a temporary
directory. An `apply` from any other command writes the operator's real etch
data directory. This check matches launches by text: Cargo's binary macros and
a literal `etch` program name. A path assembled at run time gets past it.
"""

import re
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parent.parent
LAUNCHER = "app/tests/utils/mod.rs"

_LAUNCH = re.compile(r'cargo_bin|CARGO_BIN_EXE_etch|Command::new\("(?:[^"]*/)?etch"')


def violations(source: str, path: str) -> list[str]:
    """Return `path:line` for each direct launch outside the shared launcher."""
    if path == LAUNCHER:
        return []
    return [
        f"{path}:{number}"
        for number, line in enumerate(source.splitlines(), 1)
        if _LAUNCH.search(line)
    ]


@pytest.mark.parametrize(
    "line",
    [
        'Command::cargo_bin("etch").unwrap()',
        'Command::new(assert_cmd::cargo::cargo_bin!("etch"))',
        'Command::new(env!("CARGO_BIN_EXE_etch"))',
        "cargo_bin_cmd!()",
        'Command::new("etch")',
        'std::process::Command::new("../target/debug/etch")',
    ],
)
def test_direct_launch_is_flagged(line: str) -> None:
    assert violations(f"fn f() {{\n    {line};\n}}\n", "app/tests/new.rs") == [
        "app/tests/new.rs:2"
    ]


def test_launcher_file_and_plain_source_are_not_flagged() -> None:
    assert violations('Command::cargo_bin("etch")', LAUNCHER) == []
    assert violations("utils::etch().assert();", "app/tests/new.rs") == []
    assert violations('Command::new("fetch")', "app/tests/new.rs") == []
    assert violations("", "app/tests/new.rs") == []


def test_real_tree_is_clean() -> None:
    files = sorted((REPO / "app/tests").rglob("*.rs"))
    assert REPO / LAUNCHER in files
    assert len(files) > 5
    found = [
        hit
        for file in files
        for hit in violations(file.read_text(), str(file.relative_to(REPO)))
    ]
    assert found == []
