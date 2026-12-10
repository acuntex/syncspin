<!-- Open pull requests as draft; AGENTS.md describes when they become ready. -->
<!-- Title: a Conventional Commit; the squash merge puts it on `main`. -->

## Summary

What changes (before and after) and why, in a few sentences.

## Template fields

<!-- If work of the issue is left, split it into a new issue before the pull request leaves draft, so that this pull
request closes its issue. GitHub closes the issue on merge only if the keyword is in this description. -->

- Issue: Closes #<number> | none
- Plan: <one line on what the plan covered, or "cheap fix" with a reason>
- New dependencies: <one-line reason each> | none
- Created by agent: <yes or no>

## Review loop

- Round 1 (<model>): <findings by severity, what was fixed or dropped; or "none, human-authored">
- Round N (<model>, fresh): <same, only if another round was needed; at most 3>
- Follow-up issues: <links, or "none">

## Evidence

Which tests were run and their result.

## Notes for the reviewer

What the reviewer should check in particular, and decisions that need a human, or "none".

## Checklist

- [ ] `cargo test --workspace --locked` passes.
- [ ] `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` are clean.
- [ ] `cargo doc --workspace --no-deps --locked` is clean with `RUSTDOCFLAGS="-D warnings"`, also with `--all-features`.
- [ ] `cargo deny check` passes.
- [ ] `pnpm exec prettier --check .` is clean (a local hook, not a CI gate).
- [ ] No key material, PSK, pairing record or Noise handshake hash appears in code, fixtures, output or commits.
- [ ] A spec deviation has an entry in `docs/spec-deviations.md` and a test.
- [ ] Commits follow Conventional Commits.
- [ ] Code changes: tests were seen failing first, then passing (docs and harness only: not applicable).
- [ ] The process diagrams (`docs/processes.md`) are still accurate.
- [ ] No `[ci skip]` commits; changes to `.github/workflows/`, `deny.toml`, `lefthook.yml`, `opencode.json`, `scripts/check-commit-msg.sh` and `.claude/` are scrutinised.
