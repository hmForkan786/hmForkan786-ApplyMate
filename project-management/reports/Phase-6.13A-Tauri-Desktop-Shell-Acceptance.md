# Phase 6.13A — Tauri Desktop Shell Acceptance

## Objective

Validate the ApplyMate Tauri 2 Desktop Shell and Runtime Manager IPC integration.

## Scope

- Tauri release build.
- Capability configuration.
- Rust runtime commands.
- Vue runtime service and `/runtime` page.
- Desktop launch smoke test.

## Changes made

- `src-tauri/capabilities/default.json`: narrowly scoped, no broad permissions.
- `frontend/src/services/runtime.ts`: typed wrappers for runtime commands.
- `frontend/src/pages/RuntimeStatus.vue`: runtime dashboard.
- `frontend/src/router/index.ts`: `/runtime` route.

## Tests and evidence

- `cargo build --release --locked` for `src-tauri`: PASS.
- `npm run build`: PASS.
- Tauri shell process launched with `APPLYMATE_STATE_DIR` set to a disposable state directory and remained running.
- Runtime Manager helper was running and responsive before launch.

## Limitations

- No full interactive desktop E2E test was performed in this pass.
- Runtime Manager must be provisioned and running for IPC calls to succeed.

## Final verdict

PASS WITH ACCEPTED LIMITATIONS
