# 2026-12 Monthly Retrospective

**Period:** 2026-11-01 → 2026-11-30
**PRs merged:** 26
**Commits:** 27
**Versions released:** none

---

## PRs Merged

| # | Title | Merged | Author |
|---|-------|--------|--------|
| #160 | feat(pre-push): load the shared push-content gate | 2026-11-01 | brujack |
| #161 | style: apply rustfmt style edition 2024 | 2026-11-01 | brujack |
| #162 | test(deny): pin advisory scope keys to all | 2026-11-01 | brujack |
| #163 | test(deny): pin workflow deny calls and licence overrides | 2026-11-01 | brujack |
| #164 | chore(pre-push): re-sync wiring block, drop file-wide disable | 2026-11-02 | brujack |
| #165 | fix(exec): use is_elevated() instead of bare-name check after resolve_program | 2026-11-04 | brujack |
| #166 | chore(ruff): extend ruff defaults at pinned 0.17.4 | 2026-11-09 | brujack |
| #167 | chore(settings): disable code-review and code-simplifier plugins | 2026-11-19 | brujack |
| #168 | fix(deny): clear new RustSec advisories blocking cargo-deny | 2026-11-19 | brujack |
| #169 | fix(plugin): restrict plugin Lua outside a real apply | 2026-11-22 | brujack |
| #170 | fix(hooks): resolve ggshield and never skip the secret scan silently | 2026-11-23 | brujack |
| #171 | feat(pre-push): run the push-time gates through ai-config's stub | 2026-11-26 | brujack |
| #172 | feat(pre-push): exempt docs-only and deletion pushes from the gates | 2026-11-26 | brujack |
| #173 | ci: pin actions by SHA, scope tokens, enable Renovate on the fork | 2026-11-28 | brujack |
| #174 | chore(deps): update orhun/git-cliff-action digest to a9a9552 | 2026-11-29 | renovate[bot] |
| #175 | fix(deps): update all non-major dependencies | 2026-11-29 | renovate[bot] |
| #177 | ci: let Renovate bumps pass CI | 2026-11-29 | brujack |
| #178 | chore(deps): update actions/checkout action to v7 | 2026-11-29 | renovate[bot] |
| #179 | chore(deps): update actions/setup-python action to v7 | 2026-11-29 | renovate[bot] |
| #180 | chore(deps): update dtolnay/rust-toolchain digest to 3900882 | 2026-11-29 | renovate[bot] |
| #181 | chore(deps): update actions/upload-artifact action to v7 | 2026-11-29 | renovate[bot] |
| #183 | fix(deps): update rust crate similar to v3 | 2026-11-29 | renovate[bot] |
| #186 | fix(deps)!: move to tera 2 and comfy-table 8 | 2026-11-29 | brujack |
| #187 | chore(deps): refresh lock files to aged versions | 2026-11-29 | brujack |
| #188 | chore(deps): update all non-major dependencies | 2026-11-29 | renovate[bot] |
| #189 | chore(deps): update rust crate rand to v0.10.4 | 2026-11-29 | renovate[bot] |

---

## Themes

### Security audit follow-through (audit 2026-11-16)

November was dominated by a security audit. All high-priority findings shipped within the month:

- **F9 (pre-commit):** ggshield was silently skipped when not on PATH. `#170` now resolves it from an override variable, then PATH, then fixed Homebrew/Linuxbrew install paths. An unresolvable binary prints `SECRET SCAN DID NOT RUN` rather than passing silently. Regression tests added to `tests/pre_commit.bats`.

- **F15 (plugin Lua):** `etch status` and `--dry-run` both plan actions, and planning a plugin evaluates its Lua source. That evaluation previously ran under full authority (`Lua::unsafe_new` + `StdLib::ALL`). `#169` restricts the default state to string, table, math, utf8 and coroutine only — no `io`/`os`/`package`/`debug`, no `dofile`/`loadfile`, text-only `load`. `etch apply` without `--dry-run` remains the sole caller of `set_plugin_authority(Full)`. ADR-0019 documents the trust model.

- **is_elevated() regression (#165):** `resolve_program()` returns a full absolute path (`/usr/bin/sudo`), but the caller introduced in `#159` compared against bare names (`sudo`, `doas`, `run0`), so `elevate()` was never called for privileged steps. Under an expired credential, `Command::output()` piped stdin, sudo could not prompt, and the step silently failed. `#165` replaces the name check with `self.is_elevated()` and adds a regression test asserting the return value is an absolute path.

### Renovate enabled — first batch of automated dependency PRs

`#173` enabled Renovate fork processing and pinned all GitHub Actions by SHA. On the same day, 7 Renovate PRs arrived. By end of month that resolved all 60 zizmor findings on the five gated rules (ADR-0099 R9, 3B). `#177` updated the bot-hold pattern to let Renovate bumps pass CI automatically.

**Gotcha:** Renovate `lockFileMaintenance` resolves the full tree and `minimumReleaseAge` does not apply to it. The first `#185` lock refresh included 63 crates under 14 days old. These PRs are held (no `automerge-ok`), but merging them by hand takes the young versions. Filed as a P3 backlog item.

### Tera 2 migration (breaking change)

`#186` migrated to Tera 2 (`tera 2.0`) and `comfy-table 8`. Tera 2 drops `get_env`, which manifests use to read secrets (e.g. API keys in `binary.url`). The fix registers a custom `get_env` function scoped narrowly — `binary.url` gets it; general templates do not get file reads through it. Other breaking changes from the upgrade: macros, dotted list indexes, positional test arguments, and several built-ins (`now`, `json_encode`, `urlencode`, `slugify`, `date`) are gone. This is a semver-breaking release (`!`). The upgrade was forced by `hickory-proto 0.26.4` deprecating `TXT::new` in a way that failed clippy under `-D warnings`.

### Pre-push gate improvements

`#160`/`#171`/`#172` wired the ai-config shared push-time gate into `scripts/pre-push`. The gate loads from GitHub on every push and blocks when it cannot load. Exception added in `#172`: pushes where every ref is a deletion or a docs-only update of an existing branch skip the gate and read nothing from GitHub (ADR-0099 R17).

### Code quality and tooling

- `#161`: Applied `rustfmt style_edition = "2024"` across the whole codebase. Previously `rustfmt.toml` declared it but the code had not been reformatted; a dirty push would have forced a reformat.
- `#162`/`#163`: Pinned `test_deny_policy.py` to enforce `unsound`/`unmaintained = "all"` and all four `cargo deny` checks. Closes a loop where a narrowed advisory scope could hide transitive vulnerabilities (reproducing the RUSTSEC-2026-0306/0205 gap from last month).
- `#166`: Updated ruff to `0.17.4` with an extended default rule set.

---

## Recurring Patterns and Gotchas

1. **Lock-file dependency advisories block every open PR.** RUSTSEC advisories for transitive crates show up unpredictably. The `deny.toml` ignore list is now well-established, but each new advisory costs a triage PR (`#168`, `#170`). The `chrono` advisory (RUSTSEC-2026-0543) has no fix yet; the ignore will persist until octocrab stops requiring it.

2. **Breaking dependency upgrades that force migration.** Both `tera 2` and `hickory-proto 0.26` arrived as transitive constraints that failed CI. Each required feature-level code changes, not just a version bump.

3. **Security findings from audits arrive in clusters.** The audit produced ~15 findings. High-priority ones were resolved in one sprint; the medium/low-priority ones landed in the backlog. Having a named audit reference (`audit 2026-11-16 F9`, `F15`) in every commit makes tracing back to the source easy.

4. **Renovate's lockFileMaintenance bypasses stability gates.** `minimumReleaseAge` governs individual package upgrades but not the full-tree refresh. Keep this in mind when considering whether to merge lock-only Renovate PRs.

5. **Hook binaries can drift.** `make install-hooks` copies scripts into `.git/hooks/` as static files. The ggshield fix (`#170`) won't reach any checkout that hasn't re-run `make install-hooks`. Filed as a P3 backlog item (symlink or drift check in `make test`).

---

## Test Health

- **Coverage:** No coverage regressions reported; floor is 81% (Linux CI). The Tera 2 migration added new test coverage for `to_tera` and the unknown-name error headline (surviving mutants from mutation-pr caught these).
- **Mutation testing:** Mutation-pr ran and surfaced two unkillable mutants in the template error path, which were fixed by the Tera 2 PR. Latent risk: the `--timeout 30` fixed value in `mutation-pr.yml` will fail silently once baselines outgrow it (P3 backlog row).
- **New tests added:**
  - `resolve_program_returns_full_path_not_bare_name` — regression for the `is_elevated()` bug
  - `apply_dry_run_fails_an_unguarded_plugin_without_writing` — plugin authority under dry-run
  - `plugin_authority_restricted_outside_apply` / related unit tests
  - Multiple `pre_commit.bats` tests for ggshield resolution branches
- **Known flaky test:** `remove_skips_package_not_installed` (`aptitude.rs`) races PATH stubs under tarpaulin but passes in nextest (separate processes). Not reproduced, but inferred from a `coverage-network` failure on `#173`.

---

## What Went Well

- **Audit → ship turnaround was fast.** Two high-priority audit findings (F9, F15) were fully implemented, tested, documented, and merged within one week of the audit.
- **Renovate is live.** After months of manual dependency management, Renovate is configured and processing. The first batch of 7 PRs merged cleanly, and the bot-hold pattern correctly gates them.
- **Tera 2 migration completed.** This was the biggest source change of the month: a semver-breaking dependency upgrade with custom function registration, test coverage for mutation survivors, and a clean commit message documenting the template breakage. All in one PR.
- **CI is now fully SHA-pinned.** All 60 zizmor findings resolved; supply-chain risk from mutable action tags eliminated.
- **ADR discipline maintained.** ADR-0019 was written for the plugin Lua trust model the same week as the fix, while the rationale was fresh.

---

## What to Improve

1. **Backlog is growing faster than it is being cleared.** November added ~6 new P3 items (aptitude race, Renovate stability bypass, chrono advisory, hook drift, `--timeout 30` on mutation-pr, `--locked` on cargo-deny). None were closed. Consider scheduling a "backlog reduction sprint" after the holiday period.

2. **P2 dry-run exit-code bug is filed but unscheduled.** `apply --dry-run` exits 0 when an action fails to plan. `etch-config`'s DoD runs dry-run as a gate, so a broken action silently passes it. This needs a fix cycle, not just a backlog row.

3. **`mutation-pr.yml` fixed timeout is a latent bomb.** The `--timeout 30` will silently test zero mutants once baselines grow past 30 s. The fix (use `--timeout-multiplier 5 --minimum-test-timeout 30`) is documented in the backlog and is a one-PR change.

4. **cargo-deny runs without `--locked`.** A PR that edits `Cargo.toml` without regenerating the lock is checked against a rewritten lockfile it does not ship. Low risk today but worth fixing before the next time we touch `Cargo.toml` manually.

---

## Action Items for Next Period

| Priority | Item | Notes |
|----------|------|-------|
| P2 | Fix `apply --dry-run` exit code on plan error | `etch-config` DoD gate is affected |
| P3 | Fix `mutation-pr.yml` `--timeout` to use multiplier | One-line change; latent but inevitable |
| P3 | Add `--locked` to cargo-deny CI calls | Low blast radius; straightforward |
| P3 | Decide: symlink git hooks or drift check in `make test` | ggshield fix won't reach existing checkouts |
| P3 | Decide on Renovate `lockFileMaintenance` stability workaround | Disable it, or keep an aged-refresh script |
| P3 | Chrono migration (`jiff` or `time`) | Blocked on octocrab; keep monitoring |
