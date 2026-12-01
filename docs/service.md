# Service contract

`nibd` drives the tablet and serves the core over a local control socket. Programs, scripts
and agents rely on this contract. Breaking it is a breaking change.

## The daemon

```
nibd [--socket <PATH>] [--no-tablet]
```

- It drives the tablet whenever one is plugged in. `--no-tablet` serves the
  socket only and leaves the tablet alone: tests use it.
- While the system does not let it post pointer events (Accessibility), it
  says so once on stderr, leaves the tablet alone and starts by itself when
  allowed.

- Otherwise it says nothing and runs until SIGTERM or SIGINT.
- **One instance per socket path.** The daemon holds a lock on
  `<socket>.lock` for its whole life. A second daemon on the same path exits
  4 with `✗ socket <path> is in use by another nibd` and a hint. A
  socket file left by a daemon that died is replaced.
- **Clean stop.** On SIGTERM or SIGINT the daemon stops accepting, answers
  every request on a connection made before the signal, removes the socket
  file and exits 0. The lock file stays. It is empty and safe to delete while
  no daemon runs.
- **Errors** follow `docs/cli.md`: `✗ message` and an indented hint on
  stderr, and a typed exit code.

| Code | Name | Meaning |
|---|---|---|
| 0 | ok | Stopped by a signal |
| 1 | error | Unexpected failure, such as a socket path that cannot be created |
| 2 | usage | Bad arguments |
| 4 | conflict | Another daemon serves the socket |

## Socket

- A Unix stream socket, mode `0600`: only the daemon's user can connect.
- Default path: `$XDG_RUNTIME_DIR/nib.sock`. When `XDG_RUNTIME_DIR` is
  not set: `nib.sock` in the temporary directory (`$TMPDIR`, per user on
  macOS). The daemon and every client take `--socket <PATH>`.
- There is no network transport.

## Protocol

One connection carries one request and one reply. Each is one line of JSON
(UTF-8, ended by a newline). Try it:

```bash
echo '{"v":1,"op":"hello","name":"ada"}' | nc -U "$SOCKET"
```

**Request:** `v` is the protocol version, `op` names the verb, and the other
fields are the verb's arguments.

```json
{ "v": 1, "op": "hello", "name": "ada" }
```

**Reply:** `ok` and then the verb's result, or the error. `code` is stable
and `error` is for people. Branch on `code`, never on `error`.

```json
{ "ok": true, "greeting": "hello, ada" }
{ "ok": false, "code": "invalid", "error": "name is empty", "hint": "pass a non-empty name" }
```

- A request line is at most 65536 bytes. The daemon reads a longer line to
  its end, then answers `too_large`.
- A request must arrive within 5 seconds of the connection. A connection
  that closes without a request gets no reply.
- The daemon ignores fields it does not know.

### Verbs

| `op` | Arguments | Result |
|---|---|---|
| `hello` | `name`: string | `greeting`: string |

### Error codes

The core's codes pass through unchanged (`not_found`, `conflict`, `invalid`).
The protocol adds:

| Code | Meaning |
|---|---|
| `bad_request` | The line is not JSON, has no `v`, names no known `op`, or has wrong arguments |
| `too_large` | The request line is over the limit |
| `unsupported_version` | `v` is not a version this daemon speaks |
| `unavailable` | Made by the client, never sent: the daemon did not answer |
| `internal` | Made by the client, never sent: it could not read the reply |

## Versioning

- `v` is `1`. Within a version, changes only add: a new verb, a new optional
  argument, a new result field. Clients ignore result fields they do not
  know, and the daemon ignores arguments it does not know.
- Removing or renaming anything, changing a type, or making an argument
  required is a new version. Raise `VERSION` in
  `crates/control/src/wire.rs`. A daemon answers a version it does not speak
  with `unsupported_version`.
- Error codes are never renamed.

## Adding a verb

1. Add the capability to `crates/core` with tests.
2. In `crates/control/src/lib.rs`, add a `Request` variant, a reply type and
   its `Reply` variant. Add a typed method to `Client` in
   `crates/control/src/client.rs`.
3. Add one arm to `answer` in `crates/daemon/src/server.rs`. It calls the
   core and nothing else.
4. Add tests to `crates/daemon/src/tests.rs`. They go through a real socket.
5. Add the verb to the table above, then expose it from each client that
   needs it.

## Running it at login

`nibd` does not fork and writes no pid file, so a launchd agent runs it as
it is. Install the binaries where their path stays the same across updates
(macOS ties a permission to the program's path):

```bash
cargo install --locked --git https://github.com/jayminwest/nib --root ~/.local nibd nib
```

Save this as `~/Library/LaunchAgents/io.github.jayminwest.nibd.plist`, with
your own home directory in the three paths:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>io.github.jayminwest.nibd</string>
	<key>ProgramArguments</key>
	<array>
		<string>/Users/me/.local/bin/nibd</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<dict>
		<key>SuccessfulExit</key>
		<false/>
	</dict>
	<key>ProcessType</key>
	<string>Interactive</string>
	<key>StandardErrorPath</key>
	<string>/Users/me/Library/Logs/nibd.log</string>
</dict>
</plist>
```

```bash
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/io.github.jayminwest.nibd.plist
```

- The first start asks for Accessibility (to post pointer events) and, if
  the system keeps the tablet from it, Input Monitoring. Allow `nibd` in
  System Settings > Privacy & Security. Until then it leaves the tablet
  alone and says why in the log. It starts driving by itself once allowed.
- A new build of `nibd` at the same path may need the permission given
  again: remove `nibd` from the list and add it back.
- launchd restarts it after a crash. A stop by SIGTERM
  (`launchctl bootout gui/$(id -u)/io.github.jayminwest.nibd`) stays stopped.
- Do not use socket activation: the daemon creates and locks its own socket.
