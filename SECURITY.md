# Security policy

## Supported versions

Only the latest commit on `main` receives security fixes. Version labels such as `0.5.0-alpha.1` are development milestones, not supported releases. No signed or publicly distributed build exists yet.

## Reporting a vulnerability

Report privately through the repository's **Security → Report a vulnerability** (GitHub Security Advisories). Please do not open a public issue containing exploit details, personal paths or sample private documents.

Include: affected commit or version, Windows version, minimal steps to reproduce, impact and, if possible, a redacted proof. A generated fixture is ideal.

## Threat model and scope

In scope:

- Bypassing file / folder / output grants, path validation (symlinks, reparse points, traversal, reserved device names, zip/PDF path tricks) or output overwrite protection.
- Feeding a crafted image, PDF, audio or video file that escapes restrictions (resource limits, decompression bombs, process containment, temp/stage cleanup, argument injection into FFmpeg/FFprobe).
- Tauri IPC boundary issues: commands reachable from the webview that should require a grant or confirmation, weak CSP settings, missing validation, arbitrary command execution.
- The clipboard importer (only explicit, foreground user action), credential handling for encrypted PDFs, and leak of paths or passwords into history/diagnostics.
- Replacing or masquerading the selected FFmpeg/FFprobe binaries; the engine identity is pinned by SHA-256.

Out of scope:

- Issues that require running with debugger/admin privileges already granted to the attacker's own account.
- Missing code signing for the alpha build (known and documented).
- Third-party codec vulnerabilities themselves; report those upstream, but tell us if DropKit's limits or invocation makes them reachable in an unsafe way.
- Social engineering against users (the app never asks for passwords or uploads).
- Performance-only issues without a denial-of-service angle.

We aim to acknowledge reports within 7 days and to ship a fix or mitigation note in the next alpha when confirmed. Please allow time for a fix before any public write-up.

## Handling secrets

Passwords supplied for encrypted PDFs are kept in memory per run, zeroized where the types allow it, and excluded from serialized task snapshots. If you find a path where they are persisted or logged, treat it as in scope.
