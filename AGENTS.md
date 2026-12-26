# DropKit contributor instructions

Read docs/architecture/overview.md, ROADMAP.md and the relevant engine, command and UI modules first. Run git status and baseline tests before a change. Preserve unrelated files and both lockfiles. Keep the Node workspace at the repository root.

Use Rust stable MSVC, Node 24 LTS and npm ci. Run cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, npm run check, npm test and npm run build. On Windows also exercise the actual executable and npm run tauri -- build. Record failures as well as successes in docs/development. Use generated fixtures only.

Use the shared scheduler for every operation. Validate inputs in Rust even if the UI validated them. Never forward user command lines, secrets, or unrestricted filesystem permissions. Authorize input and output with the native picker or actual drop events. Default to new outputs, validate before publication, and obtain explicit consent for destructive changes. Never commit private files, machine paths, credentials, binaries or user history.

Keep English and Simplified Chinese in sync. Every enabled control needs real behavior and accessible names. Unknown progress stays indeterminate. Unsupported features belong on the roadmap. Review dependency sources and licenses before distributing anything. Do not bundle external media tools or publish releases automatically.
