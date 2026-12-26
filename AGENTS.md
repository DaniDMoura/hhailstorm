## Agent skills

### Issue tracker

Issues and specs are tracked in GitHub Issues for `DaniDMoura/hhailstorm` via `gh`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-label vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain & specs

- **Domain & ADRs:** Single-context layout (`GLOSSARY.md`, `docs/adr/`). See `docs/agents/domain.md`.
- **Wire protocol & 69-key matrix:** `docs/hardware/wire-protocol-verified.md`, `docs/hardware/abnt2-69-key-matrix.md`.
- **UI & review standards:** `docs/design/ui-spec.md`, `CODING_STANDARDS.md`.

### Parallel worktrees & sandbox

When another session is active in this repo, isolate your branch under `.worktrees/<issue>` so `HEAD` and Cargo locks stay separate. Run `gh` and mutating `git` (`fetch`/`merge`/`commit`/`push`) outside the sandbox everywhere; read-only `git` (`status`/`diff`/`log`) only needs the bypass inside `.worktrees/*` (where `.git` points outside the worktree), and export `git diff --merge-base <ref>` to a scratch file before spawning read-only review subagents.

### Verification

Run `./scripts/check.sh` to mirror CI.
