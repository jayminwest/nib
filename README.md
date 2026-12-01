# nib

The vendor driver forgets which display the tablet is, so the pen moves the cursor on another monitor after each replug or change of machine. The tablet's own panel has a fixed identity in its EDID, so `nib` finds that display each time and maps the pen to it: there is no display setting to lose. It is a small daemon with a text config and no GUI.

## Why

A user-space macOS driver for XPPen pen displays that always maps the pen to the tablet's own screen, for people who move one tablet between machines.

## Quickstart

```bash
cargo install --locked --path crates/cli
nib --help
```

Start the daemon, then use the CLI. The protocol is in [docs/service.md](docs/service.md).

```bash
cargo run --release --bin nibd &
cargo run --release --bin nib -- hello ada
```

## Development

`cargo xtask check-all` runs every quality gate, the same way the pre-commit hook and CI do.
Agents and contributors start at [AGENTS.md](AGENTS.md). The design rules are in [docs/PHILOSOPHY.md](docs/PHILOSOPHY.md).

## Status

Early (`0.0.0`). See [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE)
