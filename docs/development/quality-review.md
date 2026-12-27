# Quality review • 0.5.0-alpha.1

Review of the local evaluation build after Phase 5. Scope: every shipped page and tool, the IPC boundary, file-safety policy, engine isolation, dependency and license posture, and repository readiness. Findings are grouped P0–P3 with the action taken.

## Baseline executed

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | pass — 35 passed, 1 ignored (the opt-in real-FFmpeg test) |
| `cargo test -p dropkit-engine --test media -- --include-ignored` with `DROPKIT_TEST_MEDIA` | pass — 2 passed (19.1 s, generated video/audio fixtures, decode verification) |
| `npm run check` (typecheck + ESLint + Prettier) | pass |
| `npm test` (Vitest) | pass — 2 files, 6 tests |
| `npm run build` | pass (Vite 8, split chunks) |
| `cargo audit --file Cargo.lock` | pass — 0 vulnerabilities; 3 unmaintained-advisory warnings for Linux-only `zbus`/`zvariant` crates below Tauri |
| `npm audit --audit-level=high` | pass — 0 vulnerabilities |
| `cargo build -p dropkit --features custom-protocol` + `npm run e2e` | see "End-to-end" below |
| `scripts/build-windows.ps1` (release, NSIS, portable ZIP, checksums) | pass — `DropKit_0.5.0-alpha.1_x64-setup.exe` (6.83 MiB) and standalone ZIP under `artifacts/DropKit-0.5.0-alpha.1-windows-x64-aba87c18` (installer SHA-256 `7f729860…88a5`) |

There are no `TODO` / `FIXME` / `unimplemented!` markers in production sources.

## Findings

### P0 — data loss, security hole, cannot start

None found in this pass.

### P1 — core failure, crash, data-safety issue (fixed)

1. **Overwrite could race with another selected source or a sibling task's output.**
   `paths::publish` only compared the final destination with the current task's files. Two tasks in one batch (or a batch with an input equal to another task's planned output) could replace each other under the Overwrite policy. The scheduler now hands every task a shared `sources` set and a per-batch `destinations` set; `Control::publish` refuses to overwrite a protected source or a destination claimed earlier in the batch. Regression: `overwrite_protects_selected_sources_and_sibling_outputs`.
2. **WebP output ignored the quality setting.**
   The `image` crate only exposes lossless WebP encoding, so `quality`, lossy compression and target-size mode were unavailable for WebP and "compress to WebP" could grow a file. Fixed in this pass with the pure-Rust `image-webp` encoder (already a transitive dependency, Apache-2.0/MIT): quality-driven lossy WebP, an explicit **Lossless WebP** option, and the bounded target-size search for lossy WebP. Metadata removal on WebP keeps a lossless re-encode. Regression: `webp_lossy_quality_and_lossless_round_trip` (lossy is smaller than lossless and smaller at quality 20 than at 90; lossless rejects a target size; outputs decode).
3. **Storage write failures could lose the visible queue/result.**
   The host now exposes `retry_storage`; the queue slots keep unpublished terminal snapshots, flush them, then drop the slots without re-encoding, and the UI shows a persistent banner with retry. Regression: `compact_updates_and_persistent_recovery`.
4. **Clipboard import is only explicit and foreground-only.**
   Added `clipboard::paste` with focused-window check, native confirmation, PNG / CF_DIB handling bounded to 128 MiB, PNG container truncation at IEND and no-overwrite move. Regression: `paste_png_and_dib_do_not_overwrite`.

### P2 — general defects, gaps, performance

Fixed in this pass (repository readiness and completion):

- Added the missing Simplified Chinese README, CONTRIBUTING, SECURITY, CODE_OF_CONDUCT, issue templates, pull-request template and Dependabot configuration required by the project brief.
- CI now also runs a dependency audit job (RustSec + npm) and a tag/dispatch "Windows candidate artifact" workflow that builds the NSIS installer, portable ZIP, checksums and notices without publishing a release.
- Regenerated the workflow JSON schema and examples after the WebP option was added; the Web example pins lossless WebP to match its description.
- **Settings: start page and start-maximized** — validated in Rust (`startup_page`, `start_maximized`), applied on launch, selectable in Settings → General. The start-page whitelist is home / workflow / queue / history / settings / help.
- **Thumbnail disk cache** — previews are keyed by path, size and mtime under `thumbnails/` in the app data folder, capped at 600 files (oldest pruned), and corrupt or stale entries are regenerated; cache write failures never fail a preview. `Settings → Privacy → Clear caches` asks for confirmation, removes only `<64 hex>.png` entries and clears the WebView cache; history, settings and files are untouched. Regression: `thumbnail_cache_is_keyed_invalidated_and_clearable`.
- **E2E hardening** — the native drop helper temporarily parks whatever fullscreen window covers the test window (minimizes it) and restores it after the drag, so a fullscreen browser no longer breaks the drop step; the layout sweep selects language/theme/scale by accessible label instead of option index after Start page was added.
- **File-list thumbnails** — image rows show a real 34 px thumbnail fetched lazily through the cached preview command, de-duplicated per path and dropped from the client cache when a file is re-inspected; other types keep their icon. Thumbnails failing to load fall back to the icon silently.
- **History search** — matching strips JSON backslash escaping from both the snapshot and the query, so a Windows path typed with one or two backslashes finds the same task; regression `search_matches_paths_without_json_escaping`. Added a bilingual getting-started guide ([docs/user-guide/basics.md](../user-guide/basics.md)).

Open items (tracked in ROADMAP):

- Settings §23 items intentionally not present: **temporary-file directory** (task staging must stay beside the output so publication is a same-volume no-replace move and crash recovery can verify the owner marker — a global temp directory would break both), **log retention** (DropKit persists no log files; diagnostics are exported on demand) and an in-app **update check** (no network or update service). Temporary stage folders are cleaned on return and stale owned stages are removed at startup.
- Preview requests (list thumbnails and editor previews share one command) are serialized by one semaphore; a large folder shows thumbnails progressively as the queue drains.
- Long native codec calls inside the image and PDF engines only react to cancellation at checkpoints. This is documented in the release notes.
- No file-level preview for video/PDF stills; the preview button covers image pipelines only.

### P3 — polish

- List thumbnails are 34 px square crops (`object-fit: cover`); there is no hover enlargement or larger tile mode.
- README "download" section is intentionally absent until a signed public build exists; the candidate artifacts are local/CI only.
- The Vite chunk split keeps each bundle under ~260 kB; no further splitting was needed.

## Security checklist

- **IPC validation** — every command parses typed arguments, checks native grants (`Host::check`, `Host::check_output`) and validates ranges/paths in Rust. Only custom commands are used; the capability file grants webview event listen/unlisten only (dialog/notification APIs are called from Rust, not JS).
- **No shell** — FFmpeg/FFprobe are spawned as argument arrays with fixed flags, protocol/demux whitelists, no standard input, bounded output capture, a Job Object and 24 h timeout; none of the user strings become commands. `explorer.exe` is launched only with the validated output directory.
- **Path policy** — absolute local paths only, no `..`, no symlink/reparse ancestors, reserved device names rejected, 240-unit leaf limit, canonical key comparison for input protection and overwrite checks.
- **Data safety** — staging in a private per-task directory with an owner marker, validation before publish, no-replace moves by default, explicit confirmations for overwrite, in-place rename and unencrypted/signature-losing PDF export, crash recovery only removes marker-verified stage files.
- **Resource limits** — 40 MP / 256 MiB encoded image caps, 128 MiB clipboard bitmap, 256 KiB workflow JSON, 5000 files, max 8 workers with CPU/external/memory-aware scheduling, bounded media timeouts.
- **Secrets** — PDF passwords live in zeroizing in-memory maps keyed by file, are excluded from serialized tasks and diagnostics.
- **Tauri** — CSP is self-only with `ipc.localhost` connect, no remote content, no shell/fs plugin exposed to the webview; window decorations remain native.

## License and distribution posture

- Own code: Apache-2.0; `NOTICE` and `THIRD_PARTY_NOTICES.txt` are bundled in the installer and portable ZIP by `scripts/build-windows.ps1`. `image-webp` is Apache-2.0/MIT and already appears in the notices through `image`.
- FFmpeg/FFprobe are **not** redistributed; the user selects a trusted local folder whose hashes are pinned. Test engine provenance and GPL build flags are recorded in `phase-2.md` / `ffmpeg-build.txt`; any future bundling needs its own license and relinking review.
- Name and icon remain provisional; an existing macOS utility with the same name is recorded in `baseline.md`. Do a trademark check before any public listing.

## End-to-end

`npm run e2e` on the Windows desktop (generated fixtures only) runs five scenarios: native picker + OLE drop + image pipeline + restart + locale/theme, real PDF split / rename preview / checksum, workflow editor with a real WebP output, FFmpeg transcode + audio extraction when `DROPKIT_TEST_MEDIA` is set, and an accessibility/layout sweep (axe, 100–150% scales, zh/en, light/dark).

Result of the final run after the WebP, settings, cache, list-thumbnail and search changes: **5 passed (1.0 m)**, 136 layout states checked. The run used the debug build (`cargo build -p dropkit --features custom-protocol`) and the local FFmpeg folder via `DROPKIT_TEST_MEDIA`; all fixtures were generated. When a fullscreen window covers the test window the same suite takes about 2 minutes because the helper parks the covering window for each synthetic drag.

## Public Beta recommendation

Not yet. Blocking items before a public Beta:

1. Validation on a second Windows 10 22H2 and Windows 11 machine, including a non-100% display scale.
2. Naming/trademark decision and a signed, reproducible build with a documented update/signature plan.
3. Close the remaining §23 settings gaps or explicitly trim the scope in the spec/documentation.
4. An independent pass over a real user's batch with large files and a low-disk scenario.

Everything in this alpha is usable for local evaluation; keep backups of important files.
