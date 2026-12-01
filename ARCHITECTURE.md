# Architecture

Read this before you change a contract. Update it in the same commit.

## Layers

```
crates/core   nib-core: domain logic, typed errors. No terminal, process or front-end deps.
              report (the tablet's bytes) -> pen (pointer events on the tablet's display).
crates/cli    nib: argv -> control-socket requests -> output contract (docs/cli.md).
              Does not link the core.
crates/control  nib-control: the control protocol (docs/service.md): requests, replies,
              the wire format and the socket client. Does not link the core.
crates/daemon nibd: owns the IO the core leaves out (tablet, pointer, socket, signals,
              startup): drives the tablet and serves the core. No domain logic.
              driver.rs is the loop, over a Host trait; platform.rs is the Mac behind it
              (hidapi, CoreGraphics) and the only file with FFI.
xtask         quality gates. Not shipped.
```

One request travels this path, and no other:

```
argv ─ crates/cli ─┐
                     ├─ control::Client ─ socket ─ crates/daemon ─ core
other programs ──────┘        (one JSON line each way)
```

The pen travels its own path, inside the daemon:

```
tablet ─ platform (hidapi, exclusive) ─ driver ─ core::PenReport ─ core::Pen ─ platform (CGEvent) ─ apps
                                          └─ platform: where is the tablet's display now? (by EDID)
```

The display is looked up each time the pen comes near and is never stored.

Only the daemon links the core, so each capability has one implementation
and one path to it. No binary crate depends on another. The clients' tests
dev-depend on the daemon's library, so they run against a real socket.
## Boundaries

- Dependencies point inward. Front ends depend on the core. The core never
  depends on a front end.
- Each capability has one implementation, in the core. A front end that
  reimplements logic is a bug.
- Every failure a caller can act on is a typed error with a stable code.
  Front ends map codes to exit codes or statuses. They never parse messages.

Each boundary has something that fails when it is broken:

| Boundary | Held by |
|---|---|
| The core does no process, terminal or network IO and no FFI | `check:layers` rule `core-is-pure` |
| The protocol crate does not link the core | `check:layers` rule `control-is-transport-only` |
| The CLI reaches the core only through the socket | `check:layers` rule `cli-uses-the-socket` |
| Only `crates/daemon/src/platform.rs` touches hidapi, CoreGraphics or `unsafe` | `check:layers` rule `ffi-in-platform` |
| The driver follows unplugs, a dark display and a missing permission | `crates/daemon/src/driver/tests.rs`, on a scripted host |
| The wire format (docs/service.md) | the tests of `crates/control/src/wire.rs` |
| One daemon per socket; a stop loses no reply | `crates/daemon/src/tests.rs`, through a real socket |
| SIGTERM ends the daemon cleanly | `crates/daemon/tests/signals.rs`, against the real binary |
The rules are in `budgets/layer-rules.json`. To exempt one file, add an
`allow` entry with a `why`. An entry that matches no violation fails the gate.

## Adding things

- **A capability:** add it to the core with tests. Then expose it from each
  front end that needs it.
- **A command:** see "Adding a command" in `docs/cli.md`.
- **A verb:** see "Adding a verb" in `docs/service.md`.
- **A front end:** add it as a new consumer of the control socket. Do
  not move logic out of the core to make that easier.
- **A boundary:** add a rule to `budgets/layer-rules.json`, or a test, and a
  row to the table above.
