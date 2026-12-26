# Local desktop architecture

The Tauri 2 host serves bundled assets to WebView2. React handles presentation and forms, i18next supplies localized messages, Zustand holds the working selection. TypeScript defines the IPC contracts. Commands accept structured requests. The webview gets neither shell nor general filesystem APIs.

## Trust boundaries

1. Native pickers and host drop events grant access to concrete files. Folder expansion needs separate consent. Validate path components, type and size before decode. Only allow explicit output roots or the DropKit folder next to a granted source.
2. Application services resolve grants and the built-in tool registry. Reject invalid option combinations, unsupported formats, untrusted workflow steps and out-of-policy paths in Rust.
3. One scheduler owns task transitions, priorities, concurrency, cancellation and progress. Store a snapshot in SQLite before execution. Mark unfinished records interrupted on next start. A retry creates a new ID.
4. The processing crate keeps image, media, PDF and file engines independent of Tauri. Engines operate on bounded input and private staging paths. Resolve conflicts at commit time. Never modify sources implicitly.
5. SQLite stores settings and history locally. External engines come from explicit local selection or trusted installation paths. Use argument arrays, timeouts, process-tree containment and probe/decode verification. Keep credentials out of history and diagnostics.

## Decisions

Use one engine crate with focused modules until separate crates bring measurable benefits. Choose rusqlite with bundled SQLite for a single-user embedded store. Tokio handles asynchronous IPC and bounded blocking work. Use the image crate for native formats and evaluate lopdf for object-level PDF editing without rasterization. Keep media binaries out of the distribution. No remote frontend, telemetry, update service, plugin runtime or account backend. Do not add a server-state cache for a single local queue.

## Verification

Exercise engines against generated inputs, the state machine under contention, and the installed webview with native IPC. Compare output content, not just process exit codes. Include cancellation, file races, resource limits and recovery. Keep shell-level automation out of the production IPC contract.
