# Phase 0 environment

Windows 11 Pro x64 build 26200, i7-13620H, 16 GiB RAM. Initially about 46 GiB free on the workspace volume. Found Visual Studio Build Tools with MSVC 14.42 and 14.50, SDK 10.0.26100.0, WebView2 159.0.4402.78, Git 2.52.0, Node 22.14 and npm 10.9. No existing project, Git repository, tests or instructions in the working directory. Initialized an isolated repository in dropkit.

Rust, Cargo, FFmpeg, FFprobe, qpdf and NSIS were absent from PATH. Installed the official stable Rust MSVC toolchain privately under ignored .local after checking rustup SHA-256. Rust 1.101.0, rustfmt and Clippy installed without changing global PATH. Node 24 LTS is preferred because current jsdom requires a newer runtime than the installed Node 22.14. Use TypeScript 6 because typescript-eslint's peer range excludes 7. Initial npm registry and crates.io checks showed permissive direct dependency options. Verify resolved licenses before release.

The project name is provisional. [Existing macOS utility](https://github.com/chenyuxiaojin/DropKit) and [store listing](https://apps.apple.com/us/app/dropkit-clipboard/id6778846792) overlap the file utility category. Do not publish under this name until a trademark and product-name review or rename. No affiliation.

See [Tauri prerequisites](https://tauri.app/start/prerequisites/), [FFmpeg download sources](https://ffmpeg.org/download.html) and [FFmpeg license notes](https://ffmpeg.org/legal.html). No GPL binary is approved for bundling.

Verified Node 24.24.0 via nodejs.org SHA-256, npm 11.21.3. npm install added 274 packages. cargo check --workspace finished on MSVC with unused manifest dependencies while the shell had no processors. npm run build compiled the React bootstrap with Vite 8.4.6. No user feature was tested at this stage.
