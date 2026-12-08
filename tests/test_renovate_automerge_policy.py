"""Policy test for the Renovate auto-merge guard label in renovate.json.

The CI auto-merge job merges a bot PR only when it carries `automerge-ok`
(.github/workflows/ci.yml). Vulnerability PRs skip minimumReleaseAge, so they
must never carry that label. `addLabels` is mergeable: a vulnerabilityAlerts
block cannot remove a label an automerging rule placed there, so the guard
label lives only in `labels`, and vulnerabilityAlerts replaces `labels` with
the top-level set. Spec: ai-config
docs/superpowers/specs/2026-12-07-renovate-vulnerability-hold-design.md, R8.

`policy_violations` is checked against the shipped file and against mutated
copies, so each rule is shown to fire as well as to pass.
"""

import copy
import json
from pathlib import Path

import pytest

RENOVATE_JSON = Path(__file__).resolve().parent.parent / "renovate.json"
GUARD_LABEL = "automerge-ok"


def policy_violations(cfg):
    """Return one message per breach of the guard-label policy; empty when clean."""
    problems = []
    top_labels = cfg.get("labels", [])
    expected = [*top_labels, GUARD_LABEL]
    for i, rule in enumerate(cfg.get("packageRules", [])):
        if GUARD_LABEL in rule.get("addLabels", []):
            problems.append(f"packageRules[{i}].addLabels contains {GUARD_LABEL}")
        if rule.get("automerge") is True and rule.get("labels") != expected:
            problems.append(
                f"packageRules[{i}] automerges but labels is {rule.get('labels')!r}, "
                f"not {expected!r}"
            )
    vuln = cfg.get("vulnerabilityAlerts")
    if not isinstance(vuln, dict):
        problems.append("vulnerabilityAlerts block missing")
        return problems
    if "labels" not in vuln:
        problems.append("vulnerabilityAlerts lacks labels")
    elif vuln["labels"] != top_labels:
        problems.append(
            f"vulnerabilityAlerts.labels {vuln['labels']!r} differs from top-level {top_labels!r}"
        )
    if "addLabels" in vuln:
        problems.append("vulnerabilityAlerts has an addLabels key")
    if vuln.get("automerge") is not False:
        problems.append(
            f"vulnerabilityAlerts.automerge is {vuln.get('automerge')!r}, not false"
        )
    return problems


def _shipped():
    return json.loads(RENOVATE_JSON.read_text())


def _automerge_indexes(cfg):
    return [i for i, r in enumerate(cfg["packageRules"]) if r.get("automerge") is True]


def test_shipped_renovate_json_has_no_policy_violations():
    assert policy_violations(_shipped()) == []


def test_shipped_renovate_json_enables_osv_alerts():
    assert _shipped().get("osvVulnerabilityAlerts") is True


def test_shipped_renovate_json_has_automerging_rules():
    # Without at least one automerging rule the label checks pass vacuously.
    assert _automerge_indexes(_shipped())


def _mutate_add_labels(cfg):
    cfg["packageRules"][_automerge_indexes(cfg)[0]]["addLabels"] = [GUARD_LABEL]


def _mutate_extra_add_labels_rule(cfg):
    cfg["packageRules"].append({"matchPackageNames": ["x"], "addLabels": [GUARD_LABEL]})


def _mutate_automerge_labels_missing_guard(cfg):
    cfg["packageRules"][_automerge_indexes(cfg)[0]]["labels"] = list(cfg["labels"])


def _mutate_automerge_labels_absent(cfg):
    del cfg["packageRules"][_automerge_indexes(cfg)[-1]]["labels"]


def _mutate_automerge_labels_extra(cfg):
    cfg["packageRules"][_automerge_indexes(cfg)[0]]["labels"] = [
        *cfg["labels"],
        GUARD_LABEL,
        "x",
    ]


def _mutate_vuln_labels_absent(cfg):
    del cfg["vulnerabilityAlerts"]["labels"]


def _mutate_vuln_labels_differ(cfg):
    cfg["vulnerabilityAlerts"]["labels"] = [*cfg["labels"], GUARD_LABEL]


def _mutate_vuln_labels_empty(cfg):
    cfg["vulnerabilityAlerts"]["labels"] = []


def _mutate_vuln_add_labels(cfg):
    cfg["vulnerabilityAlerts"]["addLabels"] = []


def _mutate_vuln_automerge_true(cfg):
    cfg["vulnerabilityAlerts"]["automerge"] = True


def _mutate_vuln_automerge_absent(cfg):
    del cfg["vulnerabilityAlerts"]["automerge"]


def _mutate_vuln_block_absent(cfg):
    del cfg["vulnerabilityAlerts"]


@pytest.mark.parametrize(
    "mutate",
    [
        _mutate_add_labels,
        _mutate_extra_add_labels_rule,
        _mutate_automerge_labels_missing_guard,
        _mutate_automerge_labels_absent,
        _mutate_automerge_labels_extra,
        _mutate_vuln_labels_absent,
        _mutate_vuln_labels_differ,
        _mutate_vuln_labels_empty,
        _mutate_vuln_add_labels,
        _mutate_vuln_automerge_true,
        _mutate_vuln_automerge_absent,
        _mutate_vuln_block_absent,
    ],
)
def test_each_breach_is_reported(mutate):
    cfg = copy.deepcopy(_shipped())
    mutate(cfg)
    assert policy_violations(cfg) != []


def test_non_automerging_rule_without_guard_label_is_allowed():
    cfg = copy.deepcopy(_shipped())
    cfg["packageRules"].append({"matchPackageNames": ["x"], "automerge": False})
    assert policy_violations(cfg) == []
