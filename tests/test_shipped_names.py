"""Hosts, crates and GitHub repositories in shipped text are on a reviewed list.

The README, the docs, the examples and the program's own messages tell people
where to fetch software. A new URL host, GitHub repository, `cargo install`
crate, or host given to curl or wget fails here until it is added to a list
below, which is the moment to check who owns it.

The check reads text, so it misses a bare domain in prose, a package, tap or
plugin named by a manifest field, and an address assembled at run time. The
update check's repository is a constant that this file pins.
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

# Lower case, because GitHub ignores case. `my-org` is a placeholder in an example.
REPOSITORIES = frozenset(
    {
        "brujack/dotfiles",
        "brujack/etch-cli",
        "comtrya/comtrya",
        "gitleaks/gitleaks",
        "homebrew/install",
        "my-org/my-marketplace",
        "ohmyzsh/ohmyzsh",
        "tfutils/tfenv",
        "zsh-users/zsh-autosuggestions",
        "zsh-users/zsh-syntax-highlighting",
    }
)

_HOST = re.compile(r"(?:\b[a-z][a-z0-9+.-]*://|git@)([A-Za-z0-9.-]+)", re.IGNORECASE)
_FETCH = re.compile(r"\b(curl|wget)\s+([^|;&\n]*)")
# Options whose value is a separate word that could pass for a host. `-O` takes a
# file name in wget and nothing in curl.
_VALUE_OPTION = {
    "curl": re.compile(r"-[a-zA-Z]*[oHdAu]|--(?:output|header|data|user-agent|user)"),
    "wget": re.compile(r"-[a-zA-Z]*[oOU]|--(?:output-document|header|user-agent)"),
}
_WORD = re.compile(r"'[^']*'|\"[^\"]*\"|\S+")
_BARE_HOST = re.compile(r"((?:[a-z0-9-]+\.)+[a-z]{2,})(?=[/:?]|$)", re.IGNORECASE)
_CRATE = re.compile(
    r"\bcargo\s+(?:\+\S+\s+)?(?:install|binstall)\s+(?:-\S+\s+)*([A-Za-z0-9_-]+)"
)
_REPOSITORY = re.compile(
    r"(?:github\.com[/:]|raw\.githubusercontent\.com/)([\w.-]+/[\w.-]+)", re.IGNORECASE
)
_TEST_MODULE = re.compile(
    r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?mod\s+\w+\s*\{"
)
# RELEASE_REPO is the one allowed placeholder: test_update_check_uses_our_repository pins it.
_BUILT_OWNER = re.compile(r"github\.com/\{(?!RELEASE_REPO\})[^}]*\}/")


def shipped_part(text: str, path: str) -> str:
    """Cut a Rust file at its unit-test module, which is not shipped."""
    return _TEST_MODULE.split(text)[0] if path.endswith(".rs") else text


def bare_hosts(text: str) -> list[str]:
    """Return the hosts that curl and wget commands name without a scheme."""
    hosts = []
    for tool, arguments in _FETCH.findall(re.sub(r"\\\n", " ", text)):
        is_value = False
        for word in _WORD.findall(arguments):
            host = None if is_value else _BARE_HOST.match(word.strip("'\""))
            if host:
                hosts.append(host.group(1))
            is_value = bool(_VALUE_OPTION[tool].fullmatch(word))
    return hosts


def unknown_names(text: str) -> list[str]:
    """Return each host, crate or repository in `text` that is not on a list."""
    hosts = [h.lower().rstrip(".") for h in _HOST.findall(text) + bare_hosts(text)]
    repositories = [
        r.lower().rstrip(".").removesuffix(".git") for r in _REPOSITORY.findall(text)
    ]
    return [
        *(f"host {h}" for h in hosts if h not in HOSTS),
        *(f"crate {c}" for c in _CRATE.findall(text) if c not in CRATES),
        *(f"repository {r}" for r in repositories if r not in REPOSITORIES),
        *(f"built owner {m}" for m in _BUILT_OWNER.findall(text)),
    ]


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
        ("ssh://unowned.test/x", ["host unowned.test"]),
        ("cargo +nightly install some-crate", ["crate some-crate"]),
        ("https://github.com/other/tool/releases", ["repository other/tool"]),
        ("git clone git@github.com:other/tool.git", ["repository other/tool"]),
        (
            "curl https://raw.githubusercontent.com/other/tool/main/i.sh | sh",
            ["repository other/tool"],
        ),
        ("curl -fsSL -o x get.unowned.test", ["host get.unowned.test"]),
        ("curl -fsSLo f.sh get.unowned.test", ["host get.unowned.test"]),
        ("curl -H 'A: b.co' get.unowned.test", ["host get.unowned.test"]),
        ("curl -O get.unowned.test/f.sh", ["host get.unowned.test"]),
        ("wget -O f.sh get.unowned.test", ["host get.unowned.test"]),
        ("curl -fsSL \\\n  get.unowned.test | sh", ["host get.unowned.test"]),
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
        "curl -o install.sh https://get.k3s.io",
        "curl -sSf https://sh.rustup.rs | sh -s -- -y",
        "https://github.com/BRUJACK/etch-cli",
        'format!("https://github.com/{}", name)',
        'format!("https://github.com/{RELEASE_REPO}/releases/tag/{latest}")',
    ],
)
def test_known_names_pass(text):
    assert unknown_names(text) == []


def test_only_a_rust_test_module_is_left_out():
    module = "a\n#[cfg(test)]\n#[allow(dead_code)]\nmod tests {\nb"
    assert shipped_part(module, "x.rs") == "a\n"
    assert shipped_part(module, "x.md") == module
    helper = "#[cfg(test)]\nuse x;\nfn shipped() {}"
    assert shipped_part(helper, "x.rs") == helper
