## What does this change?

<!-- A short description of the change and why it is needed. Link the issue: Fixes #123 -->

## How was it tested?

<!-- Commands you ran, files you converted, OS and FFmpeg version if relevant. -->

## Checklist

- [ ] `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass
- [ ] `cargo test -p forma-core` and `pnpm check` pass
- [ ] New conversion routes are covered by the end-to-end test
- [ ] User-visible changes are reflected in `docs/GUIDE.md` and `CHANGELOG.md`
- [ ] Windows and macOS behaviour considered (or the change is platform-neutral)
