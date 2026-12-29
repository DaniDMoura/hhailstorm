## Agent skills

### Issue tracker

Issues and specs are tracked in GitHub Issues for `DaniDMoura/openhailstorm` via `gh`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-label vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain & specs

- **Domain & ADRs:** Single-context layout (`GLOSSARY.md`, `docs/adr/`). See `docs/agents/domain.md`.
- **Wire protocol & 69-key matrix:** `docs/hardware/wire-protocol-verified.md`, `docs/hardware/abnt2-69-key-matrix.md`.
- **UI & review standards:** `docs/design/ui-spec.md`, `CODING_STANDARDS.md`.

### Parallel worktrees & sandbox

- **Worktrees:** Check `git status --porcelain` and `git worktree list` before editing; if unrelated dirty/untracked files exist or another session is active, isolate work under `.worktrees/<slug>` so `HEAD`, Cargo locks, and `./scripts/check.sh` stay clean.
- **Sandbox:** Run `gh` and mutating `git` (`fetch`/`merge`/`add`/`commit`/`push`/`worktree`) outside the sandbox on the first try everywhere; read-only `git` (`status`/`diff`/`log`) only needs the bypass inside `.worktrees/*` (where `.git` points outside the worktree).
- **Review diffs:** Pass small committed diffs (`git diff <base>..HEAD`) inline to read-only review subagents, or export large diffs to `/tmp/<name>.diff` (parent `brain/*/scratch/` is not mounted in subagent sandboxes).

### Verification

Run `./scripts/check.sh` to mirror CI.
