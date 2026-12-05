<p align="center"><img src="assets/icon.png" width="128" alt="Forma icon"></p>

<h1 align="center">Forma</h1>
<p align="center"><b>Drop files, get them back in any format.</b><br>A fast, private file converter and toolbox for the Mac, built with Rust and Tauri.</p>

<p align="center">
  <a href="docs/GUIDE.md"><b>User guide</b></a> ·
  <a href="#install">Install</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="#architecture">Architecture</a>
</p>

<p align="center"><img src="docs/media/hero.jpg" width="860" alt="Forma's Convert page with a picture ready to convert"></p>

Forma converts pictures, video, audio, PDFs, documents and subtitles. It also has 26 small editors for everyday jobs: trim a clip, redact a screenshot, merge PDFs, normalise a podcast. Everything runs on your machine. Nothing is uploaded, and originals are never changed. Results are saved as new files.

## See it in action

**Convert in the window.** Drop files, then pick a format.

![Converting a picture in the Forma window](docs/media/convert.gif)

**Convert from anywhere.** Hold ⇧ while dragging files and the wheel opens under your cursor. Hold ⌘ instead for tools, or ⌃ for quick actions.

![The drag wheel](docs/media/wheel.gif)

**Edit with a tool.** For example, redact private details before you share a screenshot.

![Redacting a boarding pass](docs/media/redact.gif)

Every feature is explained step by step in the **[user guide](docs/GUIDE.md)**.

## Install

1. Download `Forma.app` from the latest CI build (Actions → CI → **Forma.app** artifact), or [build it yourself](#build-from-source).
2. Move `Forma.app` into **Applications** and open it. On a Mac that didn't build it, right-click the app and choose **Open** the first time.
3. For video and audio, install FFmpeg: `brew install ffmpeg`.

Forma lives in the menu bar. Closing the window keeps it running, so the drag wheel works anywhere.

## Highlights

- **32 formats, 251 conversion routes.** Every route is covered by an end-to-end test.
  - **Pictures:** JPEG, PNG, HEIC, WebP, AVIF, TIFF, BMP, GIF, ICO, SVG.
  - **Video:** MP4, MOV, MKV, WebM, AVI, WMV, plus animated GIF.
  - **Audio:** MP3, M4A, WAV, FLAC, OGG, Opus, AIFF, WMA.
  - **Documents:** PDF, DOCX, Markdown, HTML, RTF, TXT.
  - **Subtitles:** SRT, VTT.
  - **Text via OCR:** from pictures and scanned PDFs.
- **The wheel.** Hold a key while you drag files anywhere on your Mac, and a radial menu appears under the cursor:
  - **⇧ Shift:** convert wheel. Drop the files on a format.
  - **⌘ Command:** tools wheel.
  - **⌃ Control:** quick actions (show in folder, copy, duplicate, SHA-256, ZIP).
  - **⌥⌘ Space:** opens the wheel for the current Finder selection.
- **Progress island.** A small panel at the top of the screen shows running work. You can stop work from it or reveal the results.
- **26 tools:**

  | Group | Tools |
  |---|---|
  | Any file | Compress, Metadata (view, edit, strip location) |
  | Pictures | Adjust photo, Add background, Crop, Redact (blur / pixelate / black), Resize, Rotate & flip, Images to PDF, Collage |
  | Video | Trim (with fades), Crop, Change speed, Join, Export frames, Split, Redact |
  | Audio | Normalise loudness (EBU R128), Audio to video, Trim, Channels, Bleep |
  | PDF | Mark up (highlight, box, ink, text), Merge, Arrange pages (reorder, rotate, delete), Split |

## Architecture

```
forma/
├─ crates/forma-core/   Pure Rust engines, no UI. Every conversion and tool lives here.
│  ├─ picture.rs        image, imageproc, webp, resvg; sips for HEIC/AVIF on macOS
│  ├─ media.rs          FFmpeg / ffprobe runner with live progress and cancellation
│  ├─ pdf.rs            PDFium (render, text) + lopdf (merge, split, markup, writing)
│  ├─ document.rs       DOCX / HTML / Markdown / RTF / TXT model, readers and writers
│  ├─ convert.rs        route dispatch      tools.rs   tool requests
│  └─ tests/            end-to-end: builds fixtures in every format, runs every route
├─ src-tauri/           Tauri 2 shell: job queue, windows, tray, gestures, settings
│  ├─ jobs.rs           bounded-parallel queue, progress events, cancellation
│  ├─ windows.rs        main window, wheel and island (transparent, non-activating)
│  └─ macos.rs          drag gesture watcher, Finder selection, Apple Vision OCR
└─ src/                 Svelte 5 + TypeScript UI (main window, wheel, island, tool editors)
```

Design choices:

- **The engine crate knows nothing about the UI.** The shell only schedules work and shows progress, so all of the conversion logic can be tested with plain `cargo test`.
- **Work runs as jobs.** Each job is a batch of files run on the Tokio runtime. A semaphore limits how many run at once, and you set that limit in Settings. FFmpeg reports progress through `-progress pipe:1`. Cancelling a job kills the child process and deletes any half-written output.
- **OCR uses Apple Vision on macOS.** This needs no extra install. Elsewhere, Forma falls back to `tesseract`.
- **PDFium is bundled.** It renders pages and extracts text, so PDF to picture and PDF to text work without system dependencies.

## Requirements

- Rust 1.85 or newer (edition 2024), Node 20 or newer, and [pnpm](https://pnpm.io).
- [FFmpeg](https://ffmpeg.org) (with `ffprobe`) on your `PATH`, for video and audio. On macOS: `brew install ffmpeg`. Forma looks in Homebrew's folders too, so it also works when launched from Finder.
- Optional: `tesseract`, for OCR off macOS.

## Build from source

```bash
pnpm install
pnpm pdfium          # downloads PDFium into src-tauri/resources/pdfium
pnpm tauri dev       # run in development
pnpm tauri build     # produce Forma.app / .dmg (or .msi / .AppImage elsewhere)
```

Tests:

```bash
cargo test -p forma-core     # unit tests and the every-route end-to-end test
pnpm check                   # svelte-check / TypeScript
```

The end-to-end test needs FFmpeg and PDFium. Without them, it skips the routes that use them and says so.

### macOS permissions

The drag gestures read the system drag pasteboard and the modifier keys, which needs no special permission. The **⌥⌘ Space** shortcut asks Finder for its selection, so macOS will ask once for Automation access to Finder.

## Brand

| Colour | Use |
|---|---|
| `#FA6403` Forma orange | primary accent, active states |
| `#FD8A05` | gradient middle |
| `#FBB413` amber | gradient end, highlights |
| `#FDECD4` cream | light surfaces |

The logo lives in [`assets/logo.png`](assets/logo.png). The app icon ([`assets/icon.png`](assets/icon.png)) puts it on a warm dark squircle. Regenerate the platform icons with `pnpm tauri icon assets/icon.png`.

## License

[MIT](LICENSE)
