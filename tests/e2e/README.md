# E2E Tests

Active mode on this host: full WebdriverIO suite through `tauri-driver`.

Prerequisites checked during setup:

- `tauri-driver` installed via `cargo install tauri-driver --locked` as v2.0.6.
- `WebKitWebDriver` found at `/usr/bin/WebKitWebDriver`.

The WebdriverIO config creates an isolated temporary `HOME` with a minimal
`~/.claude/projects` fixture, serves the built frontend on the Tauri debug
`devUrl` port, and then launches the debug app through `tauri-driver`.

Run on demand with:

```bash
pnpm e2e
```

For headless Linux runs, use:

```bash
pnpm e2e:headless
```
