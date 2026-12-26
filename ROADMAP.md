# Roadmap

The version labels describe engineering milestones, not public releases.

- 0.1 • Foundation, Windows desktop, file grants, persisted queue, PNG/JPEG/WebP conversion, compression and resize.
- 0.2 • Locally supplied FFmpeg and FFprobe, capability checks, transcoding, trimming, GIF and audio.
- 0.3 • PDF page operations, checksums, duplicate reports, reversible renames and classification.
- 0.4 • Batch scheduling, recovery, resource limits, diagnostics, favorites and presets.
- 0.5 • Versioned linear workflows with safe imports, examples and per-step execution.
- 0.9 • Public beta after independent Windows 10/11 validation, accessibility, license and naming review.
- 1.0 • Stable signed, reproducible delivery. Hardware encoding, optional OCR, ARM64 and other platforms require their own test matrices.

Track concrete coverage, caveats and measurements in docs/development. A locally built installer does not imply release approval.

The image and media milestones have working Windows builds and test evidence in docs/development. Media engines stay external.

Document and file tools are implemented with known limits in docs/development/phase-3.md.

Scheduling and recovery have regression coverage. See docs/development/phase-4.md.

The 0.5 workflow milestone has four executable examples and a generated version 1 schema.
