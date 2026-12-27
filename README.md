# DropKit

**Drop anything. Do everything.**

DropKit is a free, offline-first Windows file workbench: convert and compress images, transcode and trim video, extract audio, edit PDF pages, rename batches, find duplicates, verify checksums and chain the built-in tools into linear workflows. Local Tauri 2 + React + Rust. No account, no ads, no uploads, no telemetry. The product name is provisional; no public download or signed release exists yet.

[简体中文](README.zh-CN.md)

## What works today (0.5.0-alpha.1, local evaluation build)

- **Images** — convert, compress, resize, crop, flatten transparency and strip metadata for static PNG, JPEG, WebP and BMP. JPEG and WebP support quality control; JPEG and lossy WebP support an approximate target size (bounded retries, never a guarantee). WebP can also be encoded losslessly. Animated images and 16-bit/IPTC edge cases that would silently lose data are refused or require explicit consent.
- **Video** — convertible containers MP4, MOV, MKV and WebM using encoders the connected FFmpeg actually reports. Compress with quality presets, trim (fast keyframe or accurate re-encode), make palette-based GIFs and extract audio tracks.
- **Audio** — convert between MP3, WAV, FLAC, AAC and OGG, trim, join, change gain and remove container metadata.
- **PDF** — merge, split, extract pages, reorder and rotate, with encrypted-input handling (password is asked at run time, never stored) and explicit acknowledgement when a copy becomes unencrypted or signatures may be invalidated.
- **Files** — batch rename with live preview and conflict checks (including cyclic maps with recovery journal and confirmation for in-place edits), find byte-confirmed duplicates without deleting anything, classify by rules and compute SHA-256 / SHA-512 / BLAKE3 / legacy MD5.
- **Workflows** — a versioned linear plan format with JSON import/export, schema validation, four built-in examples, per-step progress and a failure policy. Workflows cannot carry paths or commands.
- **Queue and history** — one scheduler for every tool: priorities, concurrency limit, batch cancel, retry as a new task, crash recovery, SQLite history with search and filters, favorites, presets, redacted diagnostics export.
- **Desktop UX** — bilingual English / Simplified Chinese, light / dark / system theme, compact mode, scale options, a configurable start page, optional start-maximized window, keyboard navigation, accessible names, virtualized lists, native pickers, real OLE drops and clipboard import.
- **Caching** — image previews keep a bounded on-disk thumbnail cache keyed by path, size and modification time; Settings → Privacy → Clear caches removes it together with the WebView cache (history, settings and files are untouched).

Screenshots of the running app (captured from the debug build, Simplified Chinese UI):

![Workbench in light theme](docs/screenshots/workbench-light.png)
![Workbench in dark theme](docs/screenshots/workbench-dark.png)

More in [docs/screenshots](docs/screenshots): a dropped image with suggested actions (`workbench-files.png`), the image conversion editor with a live preview (`image-editor.png`) and Settings with the start-page, start-maximized and caching controls (`settings-light.png`).

## Requirements

- Windows 10 22H2 or Windows 11, x64
- Microsoft Edge WebView2 Runtime (already present on current Windows builds)
- Video and audio tools need a trusted FFmpeg and FFprobe chosen in **Settings → Media engine**; DropKit does not bundle or download them. Both executables must sit in one folder; their SHA-256 hashes are recorded and checked on reuse.

## Quick start

1. Start DropKit. The **Workbench** is the home page.
2. Drop image files (or use **Browse**), pick a suggested action, adjust options and check the preview.
3. Choose an output folder or keep the default `DropKit` folder beside each source, then start.
4. Watch real progress in **Queue**; results, warnings and errors are kept in **History**.

A bilingual walkthrough of the workbench, engine setup, safety rules, keyboard use and troubleshooting is in [docs/user-guide/basics.md](docs/user-guide/basics.md); workflows have their own [guide](docs/user-guide/workflows.md).

Original files are never modified implicitly. Existing outputs are numbered by default; overwriting requires an explicit per-batch confirmation. In-place rename requires confirmation and writes a recovery map next to the files.

## Privacy

- Everything is processed locally. No network requests are made by the app; there is no account or remote service.
- Settings, favorites, presets, history and workflows live in a local SQLite database. History records input/output paths until you clear it in Settings.
- Diagnostics export contains tool names, statuses, stages, error codes, step counts and elapsed times only — no paths or file contents.
- Passwords for encrypted PDFs stay in memory for the run; they are never written to history, settings or logs.

## Known limits

- Cancellation inside a long native codec call (large image or PDF page operation) is cooperative and takes effect at the next checkpoint. FFmpeg tasks are terminated with their process tree.
- Animated images are refused (no frame dropping). Animated WebP/GIF output beyond the video→GIF tool is not implemented.
- PDF output is unencrypted; document-level forms, bookmarks, tags and cross-page links are not guaranteed to survive page edits. Page extraction is not redaction.
- One audio track can be selected per video task; subtitle streams are copied only when the container accepts them.
- No hardware encoders, no HDR tone mapping, GIF length capped at 90 seconds.
- Checked with generated fixtures and the local FFmpeg build whose flags are recorded in [docs/development](docs/development). Not yet validated on a second Windows machine, and not code-signed — SmartScreen may warn.

## Build from source

Install Node 24 LTS (24.15+), Rust stable MSVC, Visual Studio C++ Build Tools, the Windows SDK and WebView2.

```powershell
npm ci
npm run tauri -- dev
```

Standalone build and NSIS installer:

```powershell
npm run tauri -- build --bundles nsis
```

Output appears in `target/release/dropkit.exe` and `target/release/bundle/nsis`. `scripts/build-windows.ps1` also assembles the unsigned portable ZIP, checksums, license files and notices under `artifacts/`.

## Verification

Run from the repository root with a connected Windows desktop for the end-to-end suite:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
npm run check
npm test
npm run build
cargo build -p dropkit --features custom-protocol
npm run e2e
```

`scripts/prepare-test-media.ps1` / `DROPKIT_TEST_MEDIA` document how the opt-in FFmpeg tests obtain a trusted fixture engine. `scripts/benchmark.ps1` measures a fixed batch; `scripts/notices.py` regenerates third-party notices from the lockfiles. Results and limits are tracked in [docs/development](docs/development/quality-review.md).

## Repository layout

- `apps/desktop` — React UI and the Tauri host (commands, grants, clipboard, single-instance window).
- `crates/dropkit-engine` — scheduler, storage, registry, image / media / PDF / file engines and workflow schema.
- `docs` — architecture, development notes, user guide and license texts.
- `tests/e2e` — Playwright + real WebView2 desktop tests with native picker / drop helpers.
- `scripts` — build, notices, benchmark and Windows input tooling.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Bug reports need the app version, Windows build, steps and redacted diagnostics. Security issues: see [SECURITY.md](SECURITY.md). This project follows a [Code of Conduct](CODE_OF_CONDUCT.md).

## License

Apache-2.0 for DropKit's own code. Third-party crates, components and build tools keep their licenses; see [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt) and [NOTICE](NOTICE). FFmpeg/FFprobe are not redistributed. The name and icon are provisional pending a trademark check; do not publish under this name before that review.
