---
name: clean-code
description: Clean-room Rust engineering standards for PicoCraft Launcher covering Cargo workspace separation, panic-free error handling with thiserror, quality gates, and coding conventions.
---

# PicoCraft Clean Code Guidelines

Follow these rules across all Rust crates in the PicoCraft Launcher workspace.

## 1. Workspace Architecture & Modularity
- **Workspace separation**: Keep responsibilities cleanly separated across focused crates:
  - `core`: Domain models, configuration, instance management, asset/library/JVM orchestration, download & atomic storage primitives.
  - `auth`: Microsoft OAuth device-code flow, Xbox Live / XSTS / Minecraft authentication, entitlement check, `keyring` integration, verified offline cache.
  - `modrinth`: Modrinth API client, project/version search, dependency resolution, hash-verified downloads.
  - `ui`: Slint views, localization strings, and thin presentation adapters.
- **Unidirectional dependencies**: Domain crates (`core`, `auth`, `modrinth`) must never depend on `ui`.
- **Focused modules & functions**: Keep modules cohesive and functions small with a single clear responsibility. Separate HTTP/serialization DTOs from internal domain types.

## 2. Panic-Free Error Handling
- **No `.unwrap()` or `.expect()` in production code**: Strictly forbidden in `src/` across all workspace crates (use `#[cfg(test)]` and integration `tests/` only).
- **Typed errors per crate**: Define structured error enums in each crate using `thiserror` with clear, actionable variants.
- **Explicit propagation**: Propagate errors with `?` and map cleanly across crate boundaries without losing failure context. Never silently swallow errors.

## 3. Clean-Room & Dependency Discipline
- **No copied launcher code**: Do not copy or adapt source code from existing open-source Minecraft launchers for core functionality.
- **No core-feature wrapper libraries**: Do not pull in launcher frameworks or all-in-one wrapper crates for Minecraft auth, downloading, or launching; implement these directly over focused foundational crates (`tokio`, `reqwest`, `serde`, `zip`, `sha1`/`sha2`, `keyring`, etc.).
- **Minimal dependencies**: Only add well-maintained, widely audited crates that solve a concrete foundational need.

## 4. Language, Style & Git Conventions
- **English codebase**: Write all identifiers, structs, enums, functions, docstrings, and technical comments in English.
- **Conventional Commits**: Use small, focused commits following Conventional Commits (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`, `chore:`).

## 5. Mandatory Stage Quality Gates
Before marking any stage or milestone complete, ALL of the following MUST pass with zero warnings or failures:
1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test --workspace` (all unit and integration tests)
