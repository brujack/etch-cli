"""Shipped text names only hosts, crates and repositories on a reviewed list.

The README, the docs, the examples and the program's own messages tell people
where to fetch software. A new host or crate in that text fails here until it
is added to a list below, which is the moment to check who owns it.

The check reads text. An address assembled at run time gets past it, except in
the update check, whose repository is a constant that this file pins.
"""

import re
import subprocess
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parent.parent
SHIPPED = ("README.md", "docs/src", "app/src", "lib/src", "examples", "smoke-tests")
OWN_REPO = "brujack/etch-cli"

# Crates that the text may tell people to install. Add one only after its owner
# on crates.io is known.
CRATES: frozenset[str] = frozenset()

HOSTS = frozenset(
    {
        "cht.sh",
        "dl.k8s.io",
        "doc.rust-lang.org",
        "docs.docker.com",
        "docs.sigstore.dev",
        "download.docker.com",
        "example.com",
        "get.helm.sh",
        "get.k3s.io",
        "github.com",
        "google.com",
        "img.shields.io",
        "keats.github.io",
        "macos-defaults.com",
        "raw.githubusercontent.com",
        "releases.hashicorp.com",
        "repository.example.com",
        "sh.rustup.rs",
        "token.actions.githubusercontent.com",
        "www.rust-lang.org",
    }
)

_HOST = re.compile(r"(?:https?://|git@)([A-Za-z0-9.-]+)", re.IGNORECASE)
# A host after curl or wget with no scheme, such as `curl -fsSL get.example.com`.
_BARE_HOST = re.compile(
    r"\b(?:curl|wget)\s+(?:-\S+\s+)*[\"']?((?:[a-z0-9-]+\.)+[a-z]{2,})(?=[/\s\"'|]|$)",
    re.IGNORECASE,
)
_CRATE = re.compile(r"\bcargo\s+(?:install|binstall)\s+((?:-\S+\s+)*)([A-Za-z0-9_-]+)")
_OWN_REPO = re.compile(r"github\.com[/:]([^/\s\"]+)/etch-cli\b")
# RELEASE_REPO is the one allowed placeholder: test_update_check_uses_our_repository pins it.
_BUILT_OWNER = re.compile(r"github\.com/\{(?!RELEASE_REPO\})[^}]*\}/")


def shipped_part(text: str, path: str) -> str:
    """Drop a Rust file's unit tests, which are not shipped."""
    return text.split("#[cfg(test)]")[0] if path.endswith(".rs") else text


def unknown_names(text: str) -> list[str]:
    """Return each host, crate or repository in `text` that is not on a list."""
    hosts = [
        h.lower().rstrip(".") for h in _HOST.findall(text) + _BARE_HOST.findall(text)
    ]
    found = [f"host {h}" for h in hosts if h not in HOSTS]
    found += [f"crate {name}" for _, name in _CRATE.findall(text) if name not in CRATES]
    found += [
        f"repository {owner}/etch-cli"
        for owner in _OWN_REPO.findall(text)
        if f"{owner}/etch-cli" != OWN_REPO
    ]
    found += [f"built owner {m}" for m in _BUILT_OWNER.findall(text)]
    return found


def shipped_files() -> list[str]:
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--", *SHIPPED],
        cwd=REPO,
        capture_output=True,
        text=True,
        check=True,
    )
    return [name for name in listed.stdout.split("\0") if name]


def test_shipped_text_names_only_known_sources():
    offenders, read = [], set()
    for name in shipped_files():
        try:
            text = (REPO / name).read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue  # images and archives
        read.add(name)
        offenders += [
            f"{name}: {what}" for what in unknown_names(shipped_part(text, name))
        ]
    assert {"README.md", "docs/src/installation.md", "app/src/main.rs"} <= read
    assert offenders == []


def test_update_check_uses_our_repository():
    source = (REPO / "app/src/main.rs").read_text(encoding="utf-8")
    assert re.findall(r"registry::(\w+)", source) == ["GitHub"]
    assert f'const RELEASE_REPO: &str = "{OWN_REPO}";' in source


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("curl -fsSL https://get.unowned.test | sh", ["host get.unowned.test"]),
        ("curl -fsSL get.unowned.test | sh", ["host get.unowned.test"]),
        ("wget 'get.unowned.test/x'", ["host get.unowned.test"]),
        ("HTTPS://GET.UNOWNED.TEST/x", ["host get.unowned.test"]),
        ("https://github.com.unowned.test/x", ["host github.com.unowned.test"]),
        ("git@unowned.test:a/b.git", ["host unowned.test"]),
        ("cargo install some-crate", ["crate some-crate"]),
        ("cargo install --locked some-crate", ["crate some-crate"]),
        ("cargo binstall some-crate", ["crate some-crate"]),
        ("https://github.com/other/etch-cli/releases", ["repository other/etch-cli"]),
        (
            '"https://github.com/{pkg}/{pkg}/releases"',
            ["built owner github.com/{pkg}/"],
        ),
    ],
)
def test_unknown_names_are_reported(text, expected):
    assert unknown_names(text) == expected


@pytest.mark.parametrize(
    "text",
    [
        "",
        "https://github.com/brujack/etch-cli/releases",
        "git clone https://github.com/brujack/etch-cli.git",
        "curl -sfL https://get.k3s.io | sh -",
        "curl -o etch.sha256 https://github.com/brujack/etch-cli/releases",
        "tools such as cargo installed",
        'format!("https://github.com/{}", name)',
        'format!("https://github.com/{RELEASE_REPO}/releases/tag/{latest}")',
    ],
)
def test_known_names_pass(text):
    assert unknown_names(text) == []


def test_unit_tests_are_left_out_of_rust_files_only():
    text = "a\n#[cfg(test)]\nb"
    assert shipped_part(text, "x.rs") == "a\n"
    assert shipped_part(text, "x.md") == text
