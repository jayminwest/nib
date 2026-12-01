# Contributing

Thanks for helping. Read [AGENTS.md](AGENTS.md) for commands and conventions
and [docs/PHILOSOPHY.md](docs/PHILOSOPHY.md) for the design rules. Both apply
to humans and agents.

## Workflow

1. **Claim an issue** before you start, so two people do not do the same work.
2. **Branch** from `main` as `feat/`, `fix/`, `docs/`, `refactor/` or `test/` plus a topic.
3. **Set up.** Install the pinned toolchain (`rustup show` reads
   `rust-toolchain.toml`) and `cargo install --locked cargo-machete cargo-deny cargo-llvm-cov`.
   Then run `git config core.hooksPath scripts/hooks`.4. **Make one change per PR,** with tests. Keep the gates green:
   `cargo xtask check-all`.
5. **Use conventional commits:** `feat(scope): summary (#issue)`.
6. **Open the PR.** Fill in the template, including the agent-disclosure box.
   A human answers the review.

PRs that stay red or unanswered for 7 days are closed. You can reopen one
when it is ready.

## Ratchets

Coverage floors, file-size budgets and debt allowlists only tighten. A PR that
loosens one must say why in its description.
