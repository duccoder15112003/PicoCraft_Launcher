---
name: backend
description: Async backend and I/O engineering rules for PicoCraft Launcher covering tokio non-blocking execution, bounded download concurrency, exponential backoff with jitter, resumable Range downloads, and atomic file writes.
---

# PicoCraft Backend & Async I/O Guidelines

Apply these standards to `crates/core`, `crates/auth`, `crates/modrinth`, and any background task orchestration.

## 1. Tokio Async Runtime Discipline
- **Use `tokio` consistently**: Perform all network I/O and task coordination asynchronously on `tokio`.
- **Never block executor threads**: Offload CPU-heavy or blocking operations (large archive extraction, synchronous file hashing, heavy compression, blocking `keyring` calls) to `tokio::task::spawn_blocking` so UI and async network tasks remain responsive.
- **Stream large payloads**: Stream HTTP response bodies directly to buffered disk writers rather than buffering full files in memory, keeping RAM usage minimal.

## 2. Bounded Concurrency
- **Bound concurrent downloads**: Always cap concurrent HTTP transfers and verification tasks using a `tokio::sync::Semaphore` or bounded task pool (configurable with a conservative default) to prevent memory spikes, socket exhaustion, and CDN throttling.
- **Explicit timeouts**: Configure sensible connect and read/request timeouts on all `reqwest` clients; never allow hung connections to stall queues indefinitely.

## 3. Retries with Exponential Backoff + Jitter
- **Transient failure retries**: Retry transient network errors, timeouts, HTTP `429 Too Many Requests`, and `5xx` server errors up to a bounded retry limit.
- **Exponential backoff + jitter**: Increase delay exponentially between retries with randomized jitter to avoid thundering-herd retries. Honor `Retry-After` headers when returned by the server.
- **Do not retry permanent errors**: Fail fast on `4xx` client errors (except `408`/`429`), invalid HTTPS URLs, or persistent hash mismatches beyond retry limits.

## 4. Resumable Downloads
- **Partial download support**: Write in-progress downloads to a `.part` temporary file in the destination directory.
- **HTTP `Range` resume**: When a `.part` file already exists and its length is less than the expected size, issue an HTTP `Range: bytes=<len>-` request if the server supports range requests:
  - On `206 Partial Content`: verify the `Content-Range` starts at `<len>` and append sequentially.
  - On `200 OK`: truncate/overwrite from offset 0.
  - On `416 Range Not Satisfiable`: verify if `.part` already matches expected size/hash; otherwise delete `.part` and restart cleanly from offset 0.
- Always verify full cryptographic hash before promoting `.part` to the final target path.

## 5. Atomic File Writes
- **Same-directory staging**: For all state files, manifests, configs, and downloaded artifacts, write to a temporary file inside the **same destination directory** (ensuring the temp file and target live on the same filesystem/mount).
- **Flush, sync, verify, rename**: Flush buffered writes, call `sync_all()` / `sync_data()` before closing, verify expected size/hash if applicable, and atomically rename/persist onto the final path so crashes or cancellations never leave truncated or corrupted files.
