# Contributing to DropKit

Thanks for helping. DropKit is an offline Windows desktop tool; correctness, data safety and reproducible tests matter more than feature count.

## Ground rules

- Read [AGENTS.md](AGENTS.md), [docs/architecture/overview.md](docs/architecture/overview.md) and the relevant development note before changing code.
- Use Node 24 LTS and stable Rust MSVC. Keep the npm workspace at the repository root and commit both lockfiles when dependencies change.
- Never forward raw command lines, secrets or unrestricted filesystem permission through IPC. Inputs and outputs need native picker / drop authorization; defaults must preserve originals.
- Do not add telemetry, remote assets, auto-update, plugin runtimes or bundled media binaries without a separate design and license review.
- Keep English and Simplified Chinese messages in sync.
- Use generated fixtures only in tests. Never attach a user's private file.

## Before opening a pull request

Run from the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
npm run check
npm test
npm run build
```

On a Windows desktop, also build and exercise the real executable, and run the end-to-end suite:

```powershell
cargo build -p dropkit --features custom-protocol
npm run e2e
```

FFmpeg tests are opt-in and require a locally selected trusted engine directory (`DROPKIT_TEST_MEDIA`, see `scripts/prepare-test-media.ps1`). If you could not run something, say so in the PR; do not mark it as verified.

## What a good PR contains

- The problem, the smallest change that fixes it, and the tradeoff.
- New or changed tests that fail before the fix.
- User-visible strings in both languages, with accessible names for icon-only controls.
- Updated docs (`CHANGELOG.md`, `ROADMAP.md`, development notes, schema examples) when behavior or formats change.
- Dependency changes with license/source notes. Adding a crate that is already in `Cargo.lock` as a transitive dependency is preferred; run `scripts/notices.py` when the dependency graph changes.

## Formatting

Prettier and ESLint own TypeScript formatting; `cargo fmt` owns Rust. Generated files (`docs/user-guide/workflows/*`) come from `cargo run -p dropkit-engine --example export_workflows` and must not be hand edited.

## Commit / PR scope

Keep unrelated refactors out of bug fixes. Do not regenerate artifacts or release notes in a feature PR unless the pipeline requires it.
