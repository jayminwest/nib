# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
uses [Semantic Versioning](https://semver.org/).

Entries are written for users: what changed for them, not how. Lead each
bullet with the area in bold.

## [Unreleased]

### Added

- **Pen:** `nibd` drives the pen of an XPPen Artist 13.3 Pro V2 without the vendor software: pressure, tilt, the eraser end and both barrel buttons (right click and middle click), with double clicks.
- **Display:** the pen always lands on the tablet's own display. `nibd` finds that display by its EDID each time the pen comes near, on any machine and after any replug or change of arrangement.
- **Login:** `docs/service.md` has a launchd agent that starts `nibd` at login. `nibd` asks for the permissions it needs and says in its log which one is missing.
- **Daemon:** `nibd` follows unplugs and replugs, and leaves the tablet alone while it has no leave to post pointer events.
