# Workflow

## Roles

- **Tech Lead (Claude)**: Creates issues, writes specs, reviews deliverables, moves statuses, accepts/rejects work. Does NOT write code directly — delegates to Codex.
- **Developer (Codex via codex-ctl)**: Implements code, writes tests, fixes bugs. Receives task prompts from Tech Lead. Runs in `--dangerously-bypass-approvals-and-sandbox` mode via `codex-ctl spawn`.

## Statuses

| Status | Description |
|--------|-------------|
| open | Task created, not yet started |
| spec | Writing or reviewing specification / design |
| impl | Implementation in progress (Codex working on Rust backend and/or Svelte frontend) |
| unit_test | Writing and running unit tests (`cargo test`, `vitest`) |
| audit | Code audit: `cargo clippy`, `cargo audit`, `unsafe` blocks, algorithmic complexity, bloat, bugs, security |
| e2e_test | End-to-end UI tests against a running Tauri app (`tauri-driver` + WebdriverIO) |
| package_test | Production bundle: `cargo tauri build` produces AppImage/deb, install and smoke-test the artifact |
| blocked | Waiting on dependency or external blocker |
| closed | Done — code committed |

## Transitions

```
open ──► spec ──► impl ──► unit_test ──► audit ──► e2e_test ──► package_test ──► closed
                   ▲          │            │           │             │
                   │          ▼            ▼           ▼             ▼
                   └──────────┴────────────┴───────────┴─────────────┘
                                  (backtrack to impl)

* ──► blocked ──► * (return to previous status)
impl ──► spec (rare: spec error discovered)
```

| From | To | Condition |
|------|-----|-----------|
| open | spec | Work begins — Claude writes/reviews spec |
| spec | impl | Spec approved — Codex starts implementing |
| impl | unit_test | Implementation complete — Codex writes unit tests |
| unit_test | audit | All unit tests pass (`cargo test --workspace` + `npm test`) |
| audit | e2e_test | Audit clean — clippy clean, no new `unsafe`, no `cargo audit` advisories, no bloat |
| e2e_test | package_test | WebdriverIO + tauri-driver suite passes against `cargo tauri dev` |
| package_test | closed | `cargo tauri build` produces a working AppImage/deb installed and smoke-tested on Linux |
| impl | spec | Backtrack: implementation reveals spec error or impossibility |
| unit_test | impl | Backtrack: unit test failures require code fix |
| audit | impl | Backtrack: audit finds complexity, bloat, bugs, or unsafe issues requiring fix |
| e2e_test | impl | Backtrack: WebdriverIO failure reveals UI or IPC bug |
| package_test | impl | Backtrack: packaged bundle crashes, missing assets, broken signing, or runtime panic |
| * | blocked | Blocker discovered |
| blocked | * | Blocker resolved — return to previous status |

## Backtrack Rules

1. **spec <- impl**: Rare. Only when spec has an error or is impossible. Default: spec is correct, fix implementation.
2. **impl <- unit_test**: Test failure means code bug. Codex fixes code, re-runs `cargo test` / `vitest`.
3. **impl <- audit**: Audit finds clippy warnings, unjustified `unsafe`, security advisories, or O(N^2) algorithms. Codex fixes, Claude re-audits.
4. **impl <- e2e_test**: WebdriverIO test fails — UI flow broken, Tauri IPC command misbehaving, or frontend/backend contract mismatch. Codex fixes, re-runs E2E suite.
5. **impl <- package_test**: Bundle crashes on launch, icon/asset missing, `tauri.conf.json` misconfigured, dev-only deps leaked into release, or release build hits panic absent in dev. Codex fixes, re-runs `cargo tauri build` and smoke-test.

## Testing Order (mandatory)

Tests MUST pass in this order — never skip to packaging without passing unit/E2E first:

1. **Rust unit tests**: `cargo test --workspace --all-features` — all crates, fast feedback
2. **Rust lints**: `cargo clippy --workspace --all-targets --all-features -- -D warnings`
3. **Rust format**: `cargo fmt --all --check`
4. **Frontend unit tests**: `cd <frontend-dir> && npm test` (vitest)
5. **Frontend type-check**: `cd <frontend-dir> && npm run check` (svelte-check, strict TS)
6. **Security audit**: `cargo audit` — no unpatched advisories
7. **E2E (tauri-driver + WebdriverIO)**: launch app via `cargo tauri dev`, run WebdriverIO suite — full UI flows, IPC commands, window lifecycle
8. **Package smoke test**: `cargo tauri build` → install resulting AppImage/.deb → launch → exercise critical path → uninstall cleanly

Rationale: cargo test catches 90% of logic bugs in seconds. E2E is slower and brittle, so unit must pass first. Packaging issues (missing icons, leaked dev deps, panics in release-only optimizations) are caught last and are expensive to reproduce — never skip.

## Commit Protocol

When a task reaches `closed`:
1. `cargo test --workspace --all-features` passes
2. `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean
3. `cargo fmt --all --check` clean
4. `cargo audit` clean (or advisories explicitly waived in `audit.toml` with justification)
5. Frontend `npm test` + `npm run check` clean
6. WebdriverIO E2E suite passes against `cargo tauri dev`
7. `cargo tauri build` produces a working AppImage/.deb; smoke test on Linux desktop passes
8. Commit (local-only — no git remote configured):
   ```bash
   git add <changed files>
   git commit -m "feat|fix|refactor: <description>"
   ```

## Architecture

- **Components**:
  - `src-tauri/` — Rust backend (Tauri commands, IPC, OS integration, system tray, file system, etc.)
  - `src/` (or `frontend/`) — Svelte 5 + SvelteKit frontend (UI, state, routing)
- **Stack**: Rust (stable), Tauri 2.x, Svelte 5 (SvelteKit), TypeScript strict, Vite
- **Target platform**: Linux desktop (current scope) — AppImage + .deb artifacts
- **IPC**: Tauri commands (`#[tauri::command]`) exposed to frontend via `invoke()`
- **Build artifacts**: `src-tauri/target/release/bundle/{appimage,deb}/`
- **E2E tooling**: `tauri-driver` + WebdriverIO (Selenium WebDriver for WebView)

## Developer (Codex) Task Prompt Templates

### Implementation (Rust backend — `src-tauri/`)
```
Implement <feature/fix>: <description>

Component: src-tauri (Rust / Tauri backend)
Stack: Rust stable, Tauri 2.x
CWD: /home/snjax/Documents/projects/devops/ccsm

Requirements:
- Follow existing patterns in src-tauri/src/
- Expose IPC via #[tauri::command] in src-tauri/src/commands/ (or equivalent)
- Register new commands in tauri::Builder::default().invoke_handler(...)
- Prefer Result<T, String> return types so the frontend can handle errors
- Update src-tauri/tauri.conf.json only if window/bundle/capabilities config changes
- No new `unsafe` blocks without written justification in the code
- All new public functions need doc comments
- Run: cargo build && cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

### Implementation (Svelte frontend)
```
Implement <feature/fix>: <description>

Component: frontend (Svelte 5 + SvelteKit + TypeScript strict)
CWD: /home/snjax/Documents/projects/devops/ccsm

Requirements:
- Follow existing component patterns under src/lib/ and src/routes/
- Types in src/lib/types.ts
- Tauri command invocation via @tauri-apps/api: import { invoke } from "@tauri-apps/api/core"
- Wrap invoke() calls in typed wrappers in src/lib/api.ts (one wrapper per Tauri command)
- Strict TS — no `any`, no `// @ts-ignore` without comment
- Run: npm run check (svelte-check) and npm test (vitest)
```

### Unit Tests (Rust)
```
Write unit tests for <crate>::<module>

Test with: cargo test --workspace --all-features
CWD: /home/snjax/Documents/projects/devops/ccsm
Constraints:
- Pure-Rust tests in #[cfg(test)] mod tests { ... }
- Do NOT spin up the Tauri runtime in unit tests — refactor logic out of #[tauri::command] handlers into plain functions that take inputs and return outputs
- Use tempfile for filesystem tests
- Property-based tests (proptest) where input space is non-trivial
```

### Unit Tests (frontend)
```
Write vitest unit tests for <file>

CWD: /home/snjax/Documents/projects/devops/ccsm
Stack: vitest + @testing-library/svelte
Constraints:
- Mock @tauri-apps/api invoke() — no real Tauri runtime in unit tests
- Test component rendering, state transitions, and prop wiring
- Run: npm test
```

### E2E Tests (tauri-driver + WebdriverIO)
```
Write WebdriverIO E2E tests for <feature/page>

CWD: /home/snjax/Documents/projects/devops/ccsm
Stack: tauri-driver + WebdriverIO
Setup:
  1. Build the app once: cargo tauri build --debug
  2. tauri-driver runs in background and proxies WebDriver to the built binary
  3. WebdriverIO config points at tauri-driver (default port 4444)
Test runner: npx wdio run wdio.conf.ts (or equivalent)

Requirements:
- Follow existing test patterns (see tests/e2e/*.spec.ts if present)
- Test full user flows: window open, navigation, IPC round-trips, dialogs, system tray (where supported)
- Wait on real DOM state — no arbitrary sleep()
- Each test cleans up its own state (temp files, in-app data) so suite is order-independent
- Tests run against the real Tauri WebView, not a browser
```

### Audit
```
RESEARCH TASK - DO NOT EDIT FILES
Audit <path>

Check for:
1. Algorithmic complexity: find O(N^2) or worse where O(N log N) or O(N) is possible
2. Code bloat: unnecessary abstractions, dead code, over-engineering, gratuitous async
3. Bugs: logic errors, edge cases, panics on untrusted input, integer overflow, resource leaks
4. Unsafe: every `unsafe` block must have a SAFETY comment justifying invariants
5. Security: command injection via std::process::Command, path traversal in fs commands, untrusted deserialization, secrets in logs, Tauri allowlist/capabilities scoped tightly
6. Concurrency: deadlocks (Mutex/RwLock ordering), tokio task leaks, blocking calls in async context
7. Tauri-specific: every #[tauri::command] validates inputs, no `fs::*` exposed without scoped capabilities, no `shell::open` to untrusted URLs

Do NOT look for: missing features, style issues, or limit tuning.
Report findings as a structured list with file:line references.
```

### Package Smoke Test
```
RESEARCH TASK - DO NOT EDIT FILES
Smoke-test the release bundle

CWD: /home/snjax/Documents/projects/devops/ccsm
Steps:
1. cargo tauri build  (produces AppImage + .deb in src-tauri/target/release/bundle/)
2. Install: sudo dpkg -i src-tauri/target/release/bundle/deb/*.deb
3. Launch the installed binary (NOT cargo tauri dev)
4. Exercise critical path: <describe per-task>
5. Check stderr/journalctl for panics, missing-asset errors, gtk/webkit warnings
6. Verify icon and .desktop entry are present
7. Uninstall: sudo dpkg -r <package-name>

Report any: panics, missing files, broken icons, sandbox/permission errors,
or behavior that differs from cargo tauri dev.
```

## codex-ctl Usage Patterns

### Spawn for implementation
```bash
ID=$(codex-ctl spawn "<prompt>" --cwd /home/snjax/Documents/projects/devops/ccsm | jq -r .session)
codex-ctl state $ID --wait --timeout 600
codex-ctl last $ID
```

### Follow up on same session (preserves context)
```bash
codex-ctl act $ID "<follow-up task>" enter
codex-ctl state $ID --wait --timeout 300
```

### Handle stuck prompts
```bash
codex-ctl screen $ID          # See what's on screen
codex-ctl act $ID enter       # Approve trust/permission prompt
codex-ctl act $ID y enter     # Approve yes/no prompt
```

### Kill and capture UUID for resume
```bash
UUID=$(codex-ctl kill $ID | jq -r .codex_session_id)
# Later: ID=$(codex-ctl spawn --resume $UUID "new task" | jq -r .session)
```

### Anti-patterns
- **Don't spawn-per-subtask** — use `act` for follow-ups on same session
- **Don't kill without capturing UUID** — session context is lost
- **Don't skip `state --wait`** — always wait for idle before reading output
