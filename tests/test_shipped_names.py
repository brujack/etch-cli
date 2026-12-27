"""The hosts, GitHub repositories and crates in shipped text match a reviewed list.

The README, the docs, the examples and the program's own messages tell people
where to fetch software. A new name in that text fails here until it is added
to NAMES, which is the moment to check who owns it. A listed name that the text
no longer uses fails too.

The check reads text, so it misses a domain written without a scheme whose
ending is not in _BARE_DOMAIN, a package, tap or plugin named by a manifest
field, and an address assembled at run time. The update check's repository is a
constant that this file pins.
"""

import re
import subprocess
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parent.parent
SHIPPED = ("README.md", "docs/src", "app/src", "lib/src", "examples", "smoke-tests")
OWN_REPO = "brujack/etch-cli"

# Lower case, because hosts and GitHub names ignore case. The two example.com
# hosts and my-org are placeholders.
NAMES = frozenset(
    {
        "host cht.sh",
        "host dl.k8s.io",
        "host doc.rust-lang.org",
        "host docs.docker.com",
        "host docs.sigstore.dev",
        "host download.docker.com",
        "host example.com",
        "host get.helm.sh",
        "host get.k3s.io",
        "host github.com",
        "host google.com",
        "host img.shields.io",
        "host keats.github.io",
        "host macos-defaults.com",
        "host raw.githubusercontent.com",
        "host releases.hashicorp.com",
        "host repository.example.com",
        "host sh.rustup.rs",
        "host token.actions.githubusercontent.com",
        "repository brujack/dotfiles",
        "repository brujack/etch-cli",
        "repository comtrya/comtrya",
        "repository gitleaks/gitleaks",
        "repository homebrew/install",
        "repository my-org/my-marketplace",
        "repository ohmyzsh/ohmyzsh",
        "repository tfutils/tfenv",
        "repository zsh-users/zsh-autosuggestions",
        "repository zsh-users/zsh-syntax-highlighting",
    }
)

_URL_HOST = re.compile(r"(?:\b[a-z][a-z0-9+.-]*://|git@)([a-z0-9.-]+)", re.IGNORECASE)
# `.sh` and `.co` are left out: they look like script names and git settings.
_BARE_DOMAIN = re.compile(
    r"(?<![\w.@/-])((?:[a-z0-9-]+\.)+(?:ai|app|cloud|com|dev|io|net|org))(?![\w-]|\.\w)",
    re.IGNORECASE,
)
_REPOSITORY = re.compile(
    r"(?:github\.com[/:]|raw\.githubusercontent\.com/)([\w.-]+/[\w.-]+)", re.IGNORECASE
)
# The whole argument text, so options need no parsing. A local path or a git URL
# fetches no crate by name; the URL's repository is checked like any other.
_CARGO_INSTALL = re.compile(r"\bcargo\s+(?:\+\S+\s+)?b?install\s+([^\n`|;&]+)")
_NOT_BY_NAME = re.compile(r"(?:^|\s)--(?:path|git)\b")
# RELEASE_REPO is the one allowed placeholder: test_update_check_uses_our_repository pins it.
_BUILT_OWNER = re.compile(r"github\.com/\{(?!RELEASE_REPO\})[^}]*\}/")
_TEST_MODULE = re.compile(
    r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?mod\s+\w+\s*\{"
)


def shipped_part(text: str, path: str) -> str:
    """Cut a Rust file at its unit-test module, which is not shipped."""
    return _TEST_MODULE.split(text)[0] if path.endswith(".rs") else text


def names(text: str) -> set[str]:
    """Return each host, repository and crate install that `text` names."""
    hosts = _URL_HOST.findall(text) + _BARE_DOMAIN.findall(text)
    return {
        *(f"host {h.lower().rstrip('.')}" for h in hosts),
        *(
            f"repository {r.lower().rstrip('.').removesuffix('.git')}"
            for r in _REPOSITORY.findall(text)
        ),
        *(
            f"cargo install {a.strip()}"
            for a in _CARGO_INSTALL.findall(text)
            if not _NOT_BY_NAME.search(a)
        ),
        *(f"built owner {b}" for b in _BUILT_OWNER.findall(text)),
    }


def shipped_texts(root: str) -> dict[str, str]:
    """Return the shipped text of each tracked file under `root`."""
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--", root],
        cwd=REPO,
        capture_output=True,
        text=True,
        check=True,
    )
    texts = {}
    for name in filter(None, listed.stdout.split("\0")):
        try:
            text = (REPO / name).read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue  # images and archives
        texts[name] = shipped_part(text, name)
    return texts


def test_shipped_text_matches_the_reviewed_list():
    used, unlisted = set(), []
    for root in SHIPPED:
        texts = shipped_texts(root)
        assert texts, f"no shipped text under {root}"
        for file, text in texts.items():
            found = names(text)
            used |= found
            unlisted += [f"{file}: {name}" for name in sorted(found - NAMES)]
    assert unlisted == []
    assert sorted(NAMES - used) == []


def test_update_check_uses_our_repository():
    source = (REPO / "app/src/main.rs").read_text(encoding="utf-8")
    assert re.findall(r"registry::(\w+)", source) == ["GitHub"]
    assert f'const RELEASE_REPO: &str = "{OWN_REPO}";' in source


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("curl -fsSL https://get.unowned.dev | sh", "host get.unowned.dev"),
        ("HTTPS://GET.UNOWNED.DEV/x", "host get.unowned.dev"),
        ("https://unowned.sh", "host unowned.sh"),
        ("ssh://unowned.test/x", "host unowned.test"),
        ("git@unowned.test:a/b.git", "host unowned.test"),
        ("https://github.com.unowned.test/x", "host github.com.unowned.test"),
        ("curl -o x get.unowned.dev/f", "host get.unowned.dev"),
        ('bash -c "$(curl -fsSL get.unowned.dev)"', "host get.unowned.dev"),
        ("Run `curl get.unowned.dev` first.", "host get.unowned.dev"),
        ("Download it from get.unowned.dev.", "host get.unowned.dev"),
        ("https://github.com/other/etch-cli/x", "repository other/etch-cli"),
        ("git clone git@github.com:other/tool.git", "repository other/tool"),
        (
            "https://raw.githubusercontent.com/other/tool/main/i.sh",
            "repository other/tool",
        ),
        ("cargo install --git https://github.com/other/tool", "repository other/tool"),
        ("cargo install some-crate", "cargo install some-crate"),
        ("cargo +nightly install --locked x", "cargo install --locked x"),
        ("Run `cargo binstall --version 1.0 x`.", "cargo install --version 1.0 x"),
        (
            '"https://github.com/{pkg}/{pkg}/releases"',
            "built owner github.com/{pkg}/",
        ),
    ],
)
def test_an_unlisted_name_is_found(text, expected):
    assert names(text) - NAMES == {expected}


@pytest.mark.parametrize(
    "text",
    [
        "",
        "https://github.com/BRUJACK/etch-cli/releases",
        "git clone https://github.com/brujack/etch-cli.git",
        "See https://github.com/brujack/etch-cli.",
        "curl -sfL https://get.k3s.io > install.sh",
        "curl --cacert ca.pem https://example.com. See docs.md",
        "cargo install --path app",
        "cargo install --git https://github.com/brujack/etch-cli etch-cli",
        "tools such as cargo installed",
        'format!("https://github.com/{}", name)',
        'format!("https://github.com/{RELEASE_REPO}/releases/tag/{latest}")',
    ],
)
def test_listed_names_and_other_text_pass(text):
    assert names(text) <= NAMES


def test_only_a_rust_test_module_is_left_out():
    module = "a\n#[cfg(test)]\n#[allow(dead_code)]\nmod tests {\nb"
    assert shipped_part(module, "x.rs") == "a\n"
    assert shipped_part(module, "x.md") == module
    helper = "#[cfg(test)]\nuse x;\nfn shipped() {}"
    assert shipped_part(helper, "x.rs") == helper
