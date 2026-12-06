# Contributor guide

A practical walkthrough for working on Forma. Read [CONTRIBUTING.md](../CONTRIBUTING.md) first for the rules and the pull request process; this guide covers how the code fits together and how to make the most common changes.

## Contents

1. [Architecture in five minutes](#architecture-in-five-minutes)
2. [Your first contribution](#your-first-contribution)
3. [Recipe: add a conversion route](#recipe-add-a-conversion-route)
4. [Recipe: add a file format](#recipe-add-a-file-format)
5. [Recipe: add a tool](#recipe-add-a-tool)
6. [Testing](#testing)
7. [Debugging tips](#debugging-tips)
8. [Platform notes](#platform-notes)
9. [Commits, branches and reviews](#commits-branches-and-reviews)
10. [Releases](#releases)
11. [Getting help](#getting-help)

## Architecture in five minutes

Forma has three layers. Each only depends on the one below it.

```
src/            Svelte 5 + TypeScript interface (windows, wheel, tool forms)
src-tauri/      Tauri shell: windows, job queue, settings, OS integration
crates/forma-core/   The engine: formats, routes, conversion, tools. No UI code.
```

- **`forma-core`** knows what a file is and how to turn it into another file. It has no idea a window exists, so it is tested with plain `cargo test`.
- **`src-tauri`** schedules conversions as jobs, reports progress and cancellation, stores settings, and handles platform features (Finder and Explorer integration, the global shortcut).
- **`src/`** is the interface. It calls the shell through Tauri commands and renders the results.

### Inside the engine

| File | Responsibility |
|---|---|
| `format.rs` | The `Format` and `Family` enums, detection by extension, and `targets()`, the single source of truth for which conversions exist |
| `convert.rs` | Picks the engine for a source → target route and cleans up partial output on failure |
| `picture.rs` | Image decoding, encoding and resizing |
| `media.rs` | Audio and video through FFmpeg |
| `pdf.rs` | PDF reading and page rendering (PDFium) |
| `document.rs` | Word, RTF, HTML, Markdown and text, through a shared block model |
| `caption.rs` | Subtitle formats |
| `wincodec.rs` | Windows-native image codecs |
| `catalog.rs` | The list of tools and which file types each accepts |
| `tools.rs` | Handlers that run each tool |
| `context.rs` | `Ctx`: settings, output naming and cancellation |
| `external.rs` | Running FFmpeg and other external programs safely |

A conversion flows like this: the interface sends a file and a target, the shell queues a job, `convert::convert` checks the route against `targets()`, picks the right engine, writes to an output path, and returns the files it wrote. If anything fails or is cancelled, the partial file is removed.

## Your first contribution

1. Follow [Set up](../CONTRIBUTING.md#set-up) and confirm `pnpm tauri dev` starts the app.
2. Pick an issue labelled [`good first issue`](https://github.com/SumanKhdka/forma/labels/good%20first%20issue). Comment that you are taking it so two people don't do the same work.
3. Create a branch: `git switch -c fix-short-description`.
4. Make the change, add or update a test, and run the [checks](../CONTRIBUTING.md#before-you-open-a-pull-request).
5. Open a pull request and fill in the template.

Small, focused pull requests get reviewed fastest. Documentation fixes, typo fixes and new tests are always welcome and need no prior issue.

## Recipe: add a conversion route

A route is one source format becoming one target format, for example `docx → md`.

1. **Allow it.** Add the target to the right list in `Format::targets()` in `crates/forma-core/src/format.rs`. Nothing is offered in the interface unless it appears here, and the rule in the code comment applies: every listed route must have an engine behind it.
2. **Implement it** in the engine for that family (`picture.rs`, `media.rs`, `document.rs`, ...). If the family already dispatches on the target, you may only need a new match arm. See `convert.rs` `run()` for how families are routed.
3. **Handle failure honestly.** Return a clear `Error::msg(...)` that tells the user what went wrong, for example "This PDF has no text layer (it may be scanned)." Never panic or `unwrap` on user input.
4. **Cover it in the end-to-end test** in `crates/forma-core/tests/everything.rs`, which walks every route in `targets()`.
5. **Document it.** Add a line to [CHANGELOG.md](../CHANGELOG.md) under **Unreleased**, and update [docs/GUIDE.md](GUIDE.md) if users will notice.

Check by running `cargo test -p forma-core`, then try the route by hand in `pnpm tauri dev`.

## Recipe: add a file format

1. Add the variant to `Format` in `format.rs` and give it a label, an extension and a family. Follow how a similar format is declared.
2. Teach detection about the extension.
3. Add it as a target where it makes sense, and give it its own source list in `targets()`.
4. Implement reading and writing in the family's engine.
5. Extend the end-to-end test so a fixture exists for it.

If the format needs a new external dependency, open an issue first. Forma keeps its dependency list small and avoids anything that sends data off the device.

## Recipe: add a tool

Tools are the actions beyond plain conversion, such as Compress or Merge.

1. Add an entry to `TOOLS` in `crates/forma-core/src/catalog.rs` using the `tool!` macro. Set which families it accepts, whether it takes one file or several, and flags such as `pdf` or `ffmpeg`.
2. Handle the request in `crates/forma-core/src/tools.rs`.
3. Add the form for its options in `src/tools/`. Reuse an existing form file for the same family when you can (`PictureForms.svelte`, `MediaForms.svelte`, `PdfForms.svelte`, `AnyForms.svelte`).
4. Test the handler in the engine, then try the form in the app.

## Testing

```bash
cargo test -p forma-core     # engine unit tests and the end-to-end route test
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
pnpm check                   # TypeScript and Svelte types
pnpm build                   # the production front end build
```

Notes:

- The end-to-end test generates a fixture in every format and runs every route. Routes needing FFmpeg or PDFium are skipped when those are missing, so install both (`pnpm pdfium` fetches PDFium) to exercise everything.
- Prefer testing in `forma-core`. It is fast and does not need a window.
- Tests must not touch the network or write outside a temporary directory.
- A bug fix should come with a test that fails before the fix and passes after.

## Debugging tips

- **A route is missing in the app.** Check `Format::targets()` first. It drives what the interface offers.
- **Conversion fails with a codec error.** Confirm FFmpeg is on your `PATH` (`ffmpeg -version`). The engine reports when it cannot find it.
- **PDF features do nothing.** Run `pnpm pdfium` so PDFium is in `src-tauri/resources/pdfium`.
- **Front end changes don't show.** `pnpm tauri dev` hot reloads the interface, but Rust changes rebuild the shell and restart the app.
- **Need logs.** Run the engine tests with `cargo test -p forma-core -- --nocapture`.

## Platform notes

Forma ships for macOS and Windows, and the same engine runs on both.

- Put platform-specific code behind `#[cfg(target_os = "...")]` and keep it in the dedicated files: `src-tauri/src/macos.rs`, `src-tauri/src/windows.rs`, `src-tauri/src/win/` and `crates/forma-core/src/wincodec.rs`.
- Don't break the other platform. CI builds and tests on both, so a change that only compiles on your machine will fail there.
- If you can only test on one platform, say so in the pull request and a maintainer will check the other.
- Release builds are currently unsigned. See the install guide for what users see on first launch.

## Commits, branches and reviews

- Branch from `main`. Use short, descriptive names such as `fix-heic-orientation` or `add-epub-route`.
- Write commit messages in the imperative mood: "Fix HEIC orientation", not "Fixed" or "Fixes".
- Keep one logical change per pull request. Unrelated cleanups go in their own.
- Reviews are about the code, not the person. Expect questions and suggestions, and feel free to push back with reasons.
- Resolve review comments by pushing commits rather than force-pushing, so reviewers can see what changed.

## Releases

Maintainers cut releases. In short:

1. Move the **Unreleased** notes in [CHANGELOG.md](../CHANGELOG.md) under a new version heading.
2. Bump the version in `package.json`, `Cargo.toml` and `src-tauri/tauri.conf.json`.
3. Tag the commit `vX.Y.Z` and push the tag. CI builds the installers.
4. Publish the release notes, then update the website download files.

## Getting help

- Stuck on setup or unsure about an approach? Open a [discussion or issue](https://github.com/SumanKhdka/forma/issues) and describe what you tried.
- Not sure whether something is a bug? File it anyway with the bug report form.
- Security problems go through [SECURITY.md](../SECURITY.md), never a public issue.

Thank you for contributing.
