# nib

A user-space driver for XPPen drawing tablets on macOS, in place of the vendor software.

## Principles

Read `docs/PHILOSOPHY.md` before you change any design. In short:

- Deep modules with simple interfaces. Hide each design decision in one place.
- The domain logic lives in the core library. Front ends only translate input and output.
- Define errors out of existence. The errors that remain have a stable code and a hint.
- Text output by default, `--json` for machines. Say nothing extra on success. Fail loudly.
- Ratchets only tighten. Tests verify behavior, not calls to mocks.

## Layout

- `crates/core/`: the core library (`nib-core`). It has no terminal or process IO and no front-end dependencies.
- `crates/cli/`: the CLI (`nib` binary). This is a thin layer over the daemon's control socket: it does not link the core. The output contract is in `docs/cli.md`.
- `crates/control/`: the control protocol (`nib-control`): the requests, the replies, the wire format and the socket client. The contract is in `docs/service.md`.
- `crates/daemon/`: the daemon (`nibd` binary). It owns the tablet, the pointer, the socket, the signals and startup: it drives the tablet and serves the core. It holds no domain logic. `crates/daemon/src/driver.rs` is the driver loop over a `Host` trait; `crates/daemon/src/platform.rs` is the Mac behind it and the only file that may hold `unsafe`, hidapi or CoreGraphics code. No test runs that file and coverage does not measure it.
- `xtask/`: the quality gates (`cargo xtask check-all`). The budgets and the layer rules (`budgets/layer-rules.json`) are in `budgets/`.
- `ARCHITECTURE.md`: the layers, the boundaries and how to add things. Update it in the same commit as any change to a contract.

## Commands

```bash
cargo xtask check-all      # every gate: the verify command (pre-commit and CI run it too)
cargo xtask check-all --bail
cargo xtask check:size     # one gate; `cargo xtask --list` lists them
cargo test --workspace
```

`CHECK_ALL_VERBOSE=1` streams the full gate output. On failure the runner prints each failing gate's error lines and how to re-run that gate.

## Conventions

- Run verify before every commit. Warnings fail.
- Lints are in the root `Cargo.toml`. Make exceptions with `#[expect(lint, reason = "...")]`, never a bare `allow`.
- Use typed errors with `thiserror` in the core and `anyhow` only at the binary edge.
- A layer boundary is a rule in `budgets/layer-rules.json`. Add the rule in the same commit as the boundary.
- A new verb changes four places, in this order: the core, `crates/control`, the daemon's `answer`, then each client. See "Adding a verb" in `docs/service.md`.
- Keep production files within 450 SLOC (non-blank, non-comment code lines outside `#[cfg(test)]`; hard cap 750) and test files within 1000 lines, and functions within 80 lines / cognitive complexity 15. Budgets live in `budgets/` and only tighten; agents never add entries to `budgets/file-size-budgets.json` without operator review—extract a cohesive domain module instead of a shallow `helpers`/`utils` split.
- A daemon you start in a test takes `--no-tablet` and its own `--socket`: without the flag it takes the pen of the tablet that is plugged in.
- Check `crates/daemon/src/platform.rs` by hand with the tablet: run `nibd`, then hover, draw, flip to the eraser, click both barrel buttons, unplug and replug.
- Every TODO/FIXME/HACK/XXX cites a tracker id (`nib-xxxx`), an issue (`#N`) or a URL on the same line.
- Commits use conventional messages: `type(scope): summary (nib-xxxx)`.
- CHANGELOG entries go under `## [Unreleased]`, written for users.
- Release: follow `.agents/skills/release/SKILL.md`.

<!-- seeds:start -->
## Issue Tracking (Seeds)
<!-- seeds-onboard:v0.7.0 -->
<!-- seeds-onboard-schema:8 -->

This project uses [Seeds](https://github.com/jayminwest/seeds) v0.7.0 (`sd`) for git-native issue tracking. Run `sd prime` at session start for the workflow and live state (in-progress and ready issues), or run `sd setup claude` once to do it automatically.

- `sd ready` — Find unblocked work
- `sd update <id> --claim` — Claim work (atomic)
- `sd create --title "..." [--from <id>]` — File work
- `sd close <id>` — Complete work
- `sd plan prompt <id>` — Decompose large or ambiguous work
- `sd sync` — Commit `.seeds/` changes

Never hand-edit `.seeds/*.jsonl`; `sd` locks and validates the store.
<!-- seeds:end -->
