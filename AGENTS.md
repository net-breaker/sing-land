# AGENTS.md

This file provides guidance for AI coding agents and contributors working in the **sing-land** repository.

## Project Overview

**sing-land** is a cross-platform desktop GUI client for `sing-box`, built with:

- **Backend**: Rust + Tauri 2 (`singland/src-tauri/`), organized as a Cargo Workspace:
  - `singland` (`singland/src-tauri/src/`): Tauri desktop shell, IPC commands, system tray, window lifecycle, runtime orchestration.
  - `singland-core` (`singland/src-tauri/crates/core/`): Tauri-independent pure domain logic (`clash_converter`, `singbox_migrator`, `singbox_config_utils`, `errors`).
  - `singland-service-protocol` (`singland/src-tauri/crates/service-protocol/`): Shared IPC framing, transport, and security helpers.
  - `singland-service` (`singland/src-tauri/crates/service/`): Independent privileged daemon for TUN / privileged ports.
- **Frontend**: TypeScript + Angular 22 Monorepo (`frontend/projects/`):
  - `controller`: Main desktop application (Angular Signals + Vitest).
  - `editor`: Standalone JSON config editor window powered by Monaco Editor (native Web Workers).
  - `tray-panel`: Lightweight framework-free TypeScript popup bundled with `esbuild`.
  - `shared` (`@singland/shared`): Shared UI directives/services and framework-agnostic typed Tauri IPC bridge (`ipc-commands.ts`).

## Common Commands

### Frontend (`frontend/` or root npm workspace)

```bash
# Install dependencies (from repo root)
npm ci

# Lint (strict zero-warning gate)
npm -w frontend run lint -- --max-warnings 0

# Unit tests (Vitest + happy-dom)
npm -w frontend run test:controller
npm -w frontend run test          # editor tests

# Typecheck tray-panel
npx --prefix frontend tsc --noEmit --skipLibCheck --target ES2022 --module ES2022 --moduleResolution bundler --strict frontend/projects/tray-panel/main.ts

# Build all frontend targets (controller, editor, tray-panel)
npm -w frontend run build
```

### Backend (`singland/src-tauri/`)

```bash
# Run tests for Tauri-independent crates (works on headless/older Linux without GTK/WebKit)
cd singland/src-tauri
cargo test -p singland-core -p singland-service-protocol -p singland-service

# Run full workspace tests & strict Clippy (requires Tauri 2 system deps: glib >= 2.70, webkit2gtk-4.1 on Linux)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Format check
cargo fmt --all -- --check
```

## Architecture & Coding Conventions

### 1. Module Size & Structure
- Keep production source files focused and under **800 lines** (hard guideline: **1,200 lines**, enforced as warnings in `.github/workflows/ci.yml`).
- When a Rust domain module grows large, split it into a directory module (`mod.rs` re-exporting public API, plus `types.rs`, domain submodules, `commands.rs`, and `#[cfg(test)] mod tests;`).
- Keep pure domain logic (no `tauri::*` dependency) inside `crates/core` (`singland-core`) so it stays fast to compile and testable without desktop libraries.

### 2. Sing-box Configuration Pipeline
- All runtime config transformations must flow through `singland/src-tauri/src/config_pipeline.rs` (`build_runtime_config` / `build_dns_preview_configs`) in canonical order:
  1. Legacy migration (`singbox_migrator`)
  2. Proxy settings (`proxy_settings`)
  3. DNS & FakeIP overrides (`dns_settings`)
  4. Managed endpoints (`endpoints`)
  5. Custom routing rules (`rules`)
  6. Internal delay probe injection (`nodes`, runtime only)
- Prefer in-place `serde_json::Value` mutation (`apply_*_to_value`) over repeated JSON string serialization/deserialization.
- Reuse shared config primitives from `singland_core::singbox_config_utils` (`is_ip_host`, `has_default_domain_resolver`, `unique_tag_in_items`, `pick_free_local_port`).

### 3. IPC & Error Handling
- **Backend**: Use `singland_core::errors` (`AppError`, `privilege_required_error`, `is_privilege_required_error`) instead of hardcoding `"PRIVILEGE_REQUIRED:"` string prefixes.
- **Frontend**: Use `@singland/shared` (`typedInvoke`, `safeInvoke`, `formatError`, `isPrivilegeRequiredError`). Keep `TauriCommandMap` in `frontend/projects/shared/src/lib/ipc/ipc-commands.ts` updated when adding or changing IPC commands.
- Never use `catch (err: any)`; use `catch (err: unknown)` with `formatError(err)`.
- When re-throwing inside `catch`, attach `{ cause: err }` to satisfy `preserve-caught-error`.

### 4. Security & File I/O
- All profile/config file paths passed from the frontend must be validated against canonicalized allowed directories (preventing path traversal and symlink escape).
- Use atomic write-then-rename (`write_file_atomic` / `persist_atomic` with unique temp filenames) for config and settings persistence.
- Privileged service IPC authentication must use OS CSPRNG (`getrandom`) and constant-time comparison (`subtle::ConstantTimeEq`).

### 5. Frontend Performance & Styling
- Follow `frontend/.prettierrc`, `frontend/eslint.config.mjs`, and `.editorconfig` (2 spaces for TS/HTML/LESS/JSON, 4 spaces for Rust, LF line endings).
- Keep `tray-panel` free of Angular dependencies; prefer targeted DOM patching (e.g., `patchNodeDelayBadge`) over full `innerHTML` re-renders for high-frequency events.

## CI & Git Workflow

- `.github/workflows/ci.yml` runs on pushes and PRs to `main`:
  - Frontend: `eslint --max-warnings 0`, `controller` & `editor` Vitest suites, `tray-panel` strict `tsc`, and full frontend build.
  - Rust: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.
  - Code Health: file size guard on `.rs` / `.ts` files (excluding `locales/`).
- Use **Conventional Commits** (`feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `ci`, `chore`) with concise imperative English subjects.
