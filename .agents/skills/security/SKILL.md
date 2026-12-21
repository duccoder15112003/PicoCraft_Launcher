---
name: security
description: Security invariants for PicoCraft Launcher enforcing HTTPS-only transport, cryptographic hash verification, zip path-traversal protection, OS keyring credential storage, log redaction, verified-only offline play, and cargo audit.
---

# PicoCraft Security Guidelines

These security rules are mandatory and non-negotiable across all crates and stages.

## 1. HTTPS-Only Network Transport
- **Reject plain HTTP**: Validate every URL before issuing a network request (Mojang manifests, asset CDNs, library downloads, Modrinth API/files, Microsoft/Xbox/Minecraft auth endpoints).
- Only allow `https://` scheme; reject `http://`, `file://`, or unexpected schemes with a typed error.

## 2. Cryptographic Hash Verification
- **Verify every download**: Compute the cryptographic digest (`SHA-1`, `SHA-256`, or `SHA-512` matching the upstream manifest or Modrinth API hash metadata) of every downloaded artifact (client JAR, libraries, natives, assets, mods, modpacks).
- **Verify before promotion**: Never move or rename a downloaded file into final storage until both expected size (when provided) and cryptographic hash match. Delete mismatched temp files immediately and surface an error.

## 3. Archive Extraction & Path-Traversal Prevention
When extracting `.zip`, `.jar`, `.mrpack`, or native library archives:
- **Validate entry paths**: Inspect every archive entry path before creating directories or files.
- **Reject dangerous paths**: Immediately reject entries containing `..` (`Component::ParentDir`), leading `/` (`Component::RootDir`), Windows drive/UNC prefixes (`Component::Prefix`), or null bytes.
- **Prevent symlink escapes**: Reject symlink archive entries (or refuse extraction across symlinks) and verify that the resolved/canonical destination path remains strictly inside the intended target root directory.

## 4. Credential Storage & Secret Handling
- **OS credential store only**: Store OAuth refresh/access tokens, Xbox Live tokens, XSTS tokens, and Minecraft access tokens exclusively in the OS credential store via `keyring`.
- **No plaintext tokens on disk**: Never write tokens, authorization codes, or secrets into JSON/TOML config files, instance files, or disk caches.

## 5. Log Redaction
- **Zero secret logging**: Never log OAuth device/authorization codes, access/refresh tokens, Xbox/XSTS tokens, Minecraft session tokens, or authorization headers.
- **Masking on export/copy**: Automatically redact sensitive patterns (bearer tokens, session tokens, query secrets, user-identifying paths if applicable) whenever logs are displayed in the UI, copied to clipboard, or exported.

## 6. Verified Ownership & No Crack/Bypass Mode
- **No crack/offline bypass**: Strictly prohibit arbitrary offline usernames or unauthenticated crack modes.
- **Verified offline only**: Offline launch is allowed **only** for an account profile that has previously completed full online Minecraft ownership verification on the current machine (storing only non-secret account verification metadata such as UUID, username, and verified-entitlement timestamp on disk).

## 7. Supply-Chain Auditing
- Run `cargo audit` at the end of every stage and resolve or address any reported security advisories before completing the stage.
