# Changelog

## Unreleased • 0.5.0-alpha.1

### Foundation and images

- Added the native Windows host, bilingual light/dark UI, scoped file access, image identification, crop/resize, compression and conversion.
- Added SQLite history, task cancellation, retry, priorities and no-replace publication.
- Exercised native selection and OLE drops in a real WebView2 window.
- Added lossy WebP encoding with a quality setting and approximate target-size mode (bounded retries, not a guarantee). WebP output also has an explicit **Lossless WebP** toggle; removing metadata from a WebP keeps a lossless re-encode. The `web` workflow example pins lossless WebP.
- Added an image metadata viewer in the workspace info dialog and clipboard import (files or a bitmap saved as a new PNG) with explicit foreground-only confirmation.

### Media

- Added local FFmpeg and FFprobe management, progress, process containment, media conversion and validated playback fixtures.

### PDF and files

- Added page editing, privacy-safe password entry, duplicate reports, staged rename, classification and checksum manifests.

### Scheduling

- Added crash cleanup, priority editing, dispatch pause, searchable SQLite history, redacted diagnostics and contention tests.
- Overwrite publication now protects every selected source and every destination already claimed by another task in the same batch.
- A failed SQLite write no longer drops unpublished terminal snapshots: the queue keeps them and exposes a retry path instead of hiding or re-running work.

### Workflows

- Added versioned JSON import/export, four tested plans, drag and keyboard editing, per-step progress and failure policy.
- Regenerated the workflow schema and examples (`webpLossless` added to image options; the Web example stays lossless).

### Polish after the review

- Image rows in the selected-file list now show a real 34 px thumbnail, loaded lazily through the cached preview command and refreshed when a file is re-inspected.
- History search now matches Windows paths regardless of how backslashes are typed: JSON escaping is removed from both the stored snapshot and the query (single or doubled separators match). Regression: `search_matches_paths_without_json_escaping`.
- Added a bilingual getting-started guide ([docs/user-guide/basics.md](docs/user-guide/basics.md)) covering the workbench, tool editor, engine setup, queue/history, settings, privacy, keyboard use and troubleshooting.

### Settings and caching

- Added a **Start page** selector (home / workflow / queue / history / settings / help) and a **Start maximized** option; both are persisted with settings, validated in Rust and applied on launch.
- Preview thumbnails now use a bounded on-disk cache under the app data folder, keyed by path, size and modification time with a 600-file cap; stale or corrupt entries are regenerated and a cache failure never breaks a preview.
- Settings → Privacy → **Clear caches** (with confirmation) removes the thumbnail cache and the WebView cache; history, settings and files are untouched.
- The native end-to-end drop helper parks windows covering the test window for the duration of the synthetic drag and restores them, so the suite works on a desktop with a fullscreen browser; the layout sweep now selects language/theme/scale by accessible label.

### Quality review and open-source readiness

- Recorded the review, fixes and remaining risks in [docs/development/quality-review.md](docs/development/quality-review.md).
- Added `README.zh-CN.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, issue forms, a pull-request template and Dependabot configuration.
- CI now also audits Rust (RustSec) and npm dependencies and has a tag/dispatch workflow that builds the unsigned Windows installer, portable ZIP, checksums and notices without publishing a release.
- Added real screenshots under `docs/screenshots/` captured from the debug build.
