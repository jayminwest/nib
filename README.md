# nib

A user-space driver for XPPen drawing tablets on macOS, in place of the vendor software.

[![CI](https://github.com/jayminwest/nib/actions/workflows/ci.yml/badge.svg)](https://github.com/jayminwest/nib/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

## Why

The vendor software forgets which display the tablet is, so the pen moves the cursor on another monitor after a replug or a change of machine. The tablet's own panel names itself in its EDID, the same on every machine, so `nib` looks that display up each time the pen comes near: there is no display setting to lose. It is one small daemon with no GUI, and apps get real tablet events (pressure, tilt, the eraser end).

## Supported

- XPPen Artist 13.3 Pro V2: the pen (pressure, tilt, eraser end, both barrel buttons). The lower barrel button is a right click and the upper one a middle click.
- The tablet's keys and dial still send the tablet's built-in shortcuts.

## Quickstart

Quit the vendor software first: two drivers on one pen fight.

```bash
cargo install --locked --git https://github.com/jayminwest/nib nibd nib
nibd
```

`nibd` runs until it is stopped, across unplugs and replugs. The program that starts it (your terminal) needs leave to post pointer events: System Settings > Privacy & Security > Accessibility. `nibd` asks for it; without it `nibd` says so and leaves the tablet alone. To start it at login, see "Running it at login" in [docs/service.md](docs/service.md), which also holds the control socket's protocol.

## Development

`cargo xtask check-all` runs every quality gate, the same way the pre-commit hook and CI do.
Agents and contributors start at [AGENTS.md](AGENTS.md). The design rules are in [docs/PHILOSOPHY.md](docs/PHILOSOPHY.md).

## Status

Early (`0.0.0`). See [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE)
