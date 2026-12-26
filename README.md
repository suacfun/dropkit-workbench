# DropKit

Drop anything. Do everything.

Offline Windows file workbench built with Tauri 2, React and Rust. Developer preview. No account, ads, file uploads or telemetry. The name is provisional. No public download or signed release is available yet.

## Build on Windows x64

Install Node 24 LTS (24.15+), Rust stable MSVC, Visual Studio C++ Build Tools, Windows SDK and WebView2. From the repository root run the following.

```powershell
npm ci
npm run tauri -- dev
```

For a standalone build and NSIS setup run `npm run tauri -- build --bundles nsis`. Output appears in `target/release` and `target/release/bundle/nsis`. The installer expects an existing WebView2 Runtime. Unsigned binaries may trigger SmartScreen.

## Quick start

Drop a static PNG, JPEG, WebP or BMP, select Convert image, choose the target and start processing. Results go into a DropKit directory next to the source unless changed. Click the result to see actual size and destination. The history and settings database lives in local app data. Clear history in Settings.

The image pipeline supports resize, cropping, metadata removal, JPEG quality/approximate target size and lossless WebP or PNG encoding. A compressed image can be larger. Animated images are refused. Review the background and color options before converting. See [the roadmap](ROADMAP.md) and [development notes](docs/development).

Verify with `cargo test --workspace`, `npm run check`, `npm test`, then `npm run build`, `cargo build -p dropkit --features custom-protocol` and `npm run e2e` on an interactive Windows desktop. Keep the test window visible and close other instances first. The native OLE fixture uses the cursor briefly.

Apache-2.0 applies to DropKit's own code. Third-party components retain their licenses.
