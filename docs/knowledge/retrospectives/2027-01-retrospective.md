# 2027-01 Monthly Retrospective

**Period:** 2026-12-01 → 2026-12-31
**PRs merged:** ~40 (PR numbers #190–#230; 22 by renovate[bot], rest by brujack)
**Commits:** 46 (incl. 3 direct docs/backlog commits)
**Versions released:** 0.15.0, 0.15.1 (both 2026-12-27)

Data source: `git log` (the `gh pr list` call is blocked in scheduled sessions: GraphQL is refused). PR list is reconstructed from commit subjects.

---

## PRs Merged (human-authored)

| # | Title | Merged |
|---|-------|--------|
| #191 | chore(deny): ignore three unreachable advisories | 12-07 |
| #192 | chore(renovate): disable lockFileMaintenance | 12-07 |
| #193 | chore(renovate): hold vulnerability PRs from auto-merge | 12-08 |
| #195 | chore(deny): drop serde_json advisory ignores | 12-08 |
| #201 | fix(test): drop dead rustls provider install from github test | 12-19 |
| #205 | feat(hooks): scan pushed commits with gitleaks | 12-23 |
| #207 | fix(hooks): resync push secret scan block | 12-23 |
| #208 | feat(hooks): scan commit and tag messages on push | 12-23 |
| #211 | fix(hooks): ask the remote what it holds in push scan | 12-23 |
| #213 | test: keep test state out of the real data dir | 12-25 |
| #214 | ci: shard, cap and fix the mutation test runs | 12-25 |
| #215 | docs: use mktemp in the mutants-diff example | 12-25 |
| #216 | chore(deps): update cookie to 0.18.4 in the lock file | 12-25 |
| #220 | ci: make downloads outlast a short outage | 12-27 |
| #221 | chore(ci): bump shellcheck to 0.12.0 | 12-27 |
| #222 | fix: check GitHub releases for updates | 12-27 |
| #223 | chore(release): bump etch to 0.15.0 | 12-27 |
| #224 | ci(release): record dependencies in the binary | 12-27 |
| #225 | chore(release): bump etch to 0.15.1 | 12-27 |
| #228 | fix: print update notice on stderr | 12-30 |

Renovate (auto-merged dependency/action bumps): #190, #194 (serde_json security), #196, #197–#199, #200, #202–#204, #206, #209, #210, #212, #217–#219, #226, #227, #229, #230 (notable: tera/zip/tokio/indexmap, cargo-deny 0.22.3, semver-checks 0.52.0, tarpaulin 0.38.1, CodeQL v4.39.7).

Direct-to-branch docs commits: backlog rows for rustls/ring post-quantum TLS (P1, then corrected to octocrab/P3), cookie advisory row, macOS `pre_push.bats` failure row.

## Most-Changed Files

`Cargo.lock` (18), `release.yml` (18), `ci.yml` (16), `mutation-testing.yml` (14), `mutation-pr.yml` (14), `cargo-deny-scheduled.yml` (13), `docs/superpowers/README.md` (10), `lib/Cargo.toml` (6), `CLAUDE.md` (6).

## Recurring Patterns / Gotchas

- **Pre-push secret scanning was the month's main theme** (#205, #207, #208, #211): four PRs in one day to get gitleaks scanning of commits, messages and tags right, including asking the remote via `git ls-remote` rather than trusting stale tracking refs. The wiring block is a byte-identical copy of ai-config's template, so fixes arrive as resync PRs.
- **Mutation testing infra churn** (#214 plus edits to two mutation workflows): sharding, resource caps, moving HOME/TMPDIR under `target/`.
- **Test isolation**: #213 stopped tests writing to the real data dir, a gap in the earlier `ETCH_STATE_DIR`/`ETCH_STASH_DIR` rule.
- **Update-check fixes** (#222, #228): the update informer pointed at the wrong place and printed on stdout; both fixed and shipped in 0.15.x.
- **Advisory ignore list churn**: ignores added (#191) and removed (#195) within a day of the fix landing; the ignore list should shrink as upstream releases arrive.
- **Renovate needs guard rails**: two config PRs (#192, #193) to stop lockfile maintenance and hold vulnerability PRs from auto-merge.

## Test Health

- No flaky-test reports surfaced in commit history this period.
- One known failure tracked in the backlog: macOS `tests/pre_push.bats` (row added 12-23). It does not affect Linux CI.
- #201 removed a dead rustls provider install from a test (cleanup, no coverage change expected).
- Coverage numbers (Rust ≥81%, Python ≥90%) were not measured by this run; read them from CI output.

## What Went Well

- Two releases (0.15.0 and 0.15.1) shipped in one day with a same-day follow-up fix path.
- Security posture improved: commit/tag-message secret scanning, vulnerability PRs held from auto-merge, dead advisory ignores removed.
- Renovate kept dependencies current with no manual effort.
- Mutation-testing runs made bounded and safer (caps, shards).

## What to Improve

- Bundle related hook changes: four same-day PRs for one feature suggests the design was iterated on in the open.
- Both update-notice bugs (#222, #228) reached a release; add a test that locks the update check's target and output stream.
- Retrospective tooling: `gh pr list` does not work in scheduled sessions; switch the routine to `gh api` REST (`search/issues`) or commit-subject parsing.
- The routine says to push to `master`, but this repo's default branch is `main` and policy forbids direct commits there; update the routine.

## Action Items for Next Period

1. Fix the macOS `pre_push.bats` failure (backlog row, 12-23).
2. Add a regression test for update-check URL and stderr output.
3. Revisit the rustls/ring post-quantum TLS backlog rows (octocrab, P3).
4. Re-check each remaining `deny.toml` advisory ignore against upstream fixes.
5. Update the retrospective routine prompt: `main` branch, REST-based PR listing.
6. Confirm the coverage floors from the latest CI run and record them here.
