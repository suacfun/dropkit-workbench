# Roadmap

The version labels describe engineering milestones, not public releases.

- 0.1 • Foundation, Windows desktop, file grants, persisted queue, PNG/JPEG/WebP conversion, compression and resize.
- 0.2 • Locally supplied FFmpeg and FFprobe, capability checks, transcoding, trimming, GIF and audio.
- 0.3 • PDF page operations, checksums, duplicate reports, reversible renames and classification.
- 0.4 • Batch scheduling, recovery, resource limits, diagnostics, favorites and presets.
- 0.5 • Versioned linear workflows with safe imports, examples and per-step execution. Lossy WebP quality/target-size control and metadata and clipboard import polish landed in the same alpha.
- 0.9 • Public beta after independent Windows 10/11 validation, accessibility, license and naming review.
- 1.0 • Stable signed, reproducible delivery. Hardware encoding, optional OCR, ARM64 and other platforms require their own test matrices.

Track concrete coverage, caveats and measurements in docs/development. A locally built installer does not imply release approval.

The image and media milestones have working Windows builds and test evidence in docs/development. Media engines stay external.

Document and file tools are implemented with known limits in docs/development/phase-3.md.

Scheduling and recovery have regression coverage. See docs/development/phase-4.md.

The 0.5 workflow milestone has four executable examples and a generated version 1 schema.

A full quality review of 0.5.0-alpha.1 is in docs/development/quality-review.md (P0–P3 findings, open items, beta blockers). Startup page, start-maximized, the bounded thumbnail disk cache and a confirmed Clear caches action are implemented. Open follow-ups for 0.9: settings items that are intentionally absent (temporary-file directory — task staging must stay beside the output for same-volume publication; log retention — no log files are persisted; an in-app update check — no update service), a second Windows machine validation, a naming/trademark decision and signing plan.
