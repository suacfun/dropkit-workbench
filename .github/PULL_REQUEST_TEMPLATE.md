## Summary

<!-- What problem does this change solve? Keep unrelated refactors out. -->

## Changes

- 

## Verification

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace --locked`
- [ ] `npm run check`
- [ ] `npm test`
- [ ] `npm run build`
- [ ] `cargo build -p dropkit --features custom-protocol` (and exercised the app on Windows, when relevant)
- [ ] FFmpeg opt-in tests if media code changed (`DROPKIT_TEST_MEDIA` set)
- [ ] End-to-end suite if UI or IPC changed (`npm run e2e` on a Windows desktop)

## Safety / data checklist

- [ ] Originals stay untouched by default; destructive operations keep their confirmations.
- [ ] Inputs/outputs still require native grants; IPC validation added where new commands or options appear.
- [ ] Errors are actionable; no stack traces or secrets in the UI, history or diagnostics.
- [ ] New strings exist in both `en-US` and `zh-CN`; icon-only controls have accessible names.

## Notes for reviewers

<!-- Known limits, follow-up work, screenshots or test evidence. Say clearly what was NOT run. -->
