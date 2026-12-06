# Contributing to Forma

Thanks for helping make Forma better. This guide gets you from zero to a pull request.

## Ways to help

- **Report a bug** or **request a feature** using the [issue forms](https://github.com/SumanKhdka/forma/issues/new/choose).
- **Fix an issue.** Look for [`good first issue`](https://github.com/SumanKhdka/forma/labels/good%20first%20issue) and [`help wanted`](https://github.com/SumanKhdka/forma/labels/help%20wanted).
- **Add a conversion route or a tool.** See [Where things live](#where-things-live).
- **Improve the docs.** The [user guide](docs/GUIDE.md) and this repository's README are plain Markdown.
- **Test on your hardware.** Windows and macOS combinations vary, so reports from different setups are valuable.

New here? Read the [contributor guide](docs/CONTRIBUTOR_GUIDE.md) for the architecture and step-by-step recipes for adding a route, a format or a tool.

For anything larger than a small fix, please open an issue first so we can agree on the approach before you spend time on it.

## Set up

You need Rust 1.85 or newer, Node 20 or newer, [pnpm](https://pnpm.io) and [FFmpeg](https://ffmpeg.org). On Windows you also need the Visual Studio C++ build tools and the WebView2 runtime. Full requirements are in the [README](README.md#build-from-source).

```bash
git clone https://github.com/SumanKhdka/forma.git
cd forma
pnpm install
pnpm pdfium          # downloads PDFium into src-tauri/resources/pdfium
pnpm tauri dev       # run the app with hot reload
```

## Where things live

| Change | Look in |
|---|---|
| A conversion route or file format | `crates/forma-core/src/format.rs` (formats and targets), `convert.rs` (dispatch), and the engine for that family: `picture.rs`, `media.rs`, `pdf.rs`, `document.rs` |
| A tool | `crates/forma-core/src/catalog.rs` (listing) and `tools.rs` (request handling), plus a form in `src/tools/` |
| Windows-only behaviour | `crates/forma-core/src/wincodec.rs`, `src-tauri/src/win/` |
| macOS-only behaviour | `src-tauri/src/macos.rs` |
| The job queue and progress | `src-tauri/src/jobs.rs` |
| The interface | `src/` (Svelte 5 and TypeScript) |

Keep the engine crate free of UI concerns. The shell schedules work and shows progress; the engine does the converting and is tested with plain `cargo test`.

## Before you open a pull request

Run the same checks CI runs:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p forma-core
pnpm check
pnpm build
```

The end-to-end test builds a fixture in every format and runs every route. It needs FFmpeg and PDFium, and skips the routes that use them when they are missing.

If you add a conversion route, make sure the end-to-end test covers it. If you change behaviour users can see, update the [user guide](docs/GUIDE.md) and add a line to [CHANGELOG.md](CHANGELOG.md) under **Unreleased**.

## Pull request process

1. Fork the repository and create a branch from `main`, for example `fix-heic-orientation`.
2. Make focused commits with clear messages. Describe what changed and why.
3. Open the pull request and fill in the template. Link the issue it fixes.
4. CI must pass on macOS and Windows. A maintainer reviews, may ask for changes, and merges when ready.

## Code style

- Rust: `cargo fmt` formatting, no clippy warnings, and errors returned with context rather than unwrapped in engine code.
- TypeScript and Svelte: types checked by `pnpm check`. Match the surrounding style.
- Prefer small, readable changes over clever ones. Comment the why, not the what.

## Reporting security issues

Do not open a public issue for a vulnerability. Follow [SECURITY.md](SECURITY.md).

## Code of conduct

By taking part you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
