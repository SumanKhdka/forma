<p align="center"><img src="assets/icon.png" width="128" alt="Forma icon"></p>

<h1 align="center">Forma</h1>

<p align="center"><b>Drop files, get them back in any format.</b><br>A fast, private file converter and toolbox for macOS and Windows. Free and open source.</p>

<p align="center">
  <a href="https://github.com/SumanKhdka/forma/actions/workflows/ci.yml"><img src="https://github.com/SumanKhdka/forma/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-FA6403" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows-FD8A05" alt="macOS and Windows">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%202-FBB413" alt="Rust and Tauri 2">
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/PRs-welcome-2fbf71" alt="PRs welcome"></a>
</p>

<p align="center">
  <a href="https://forma.sumankhadka.net"><b>Website</b></a> ·
  <a href="https://forma.sumankhadka.net/download"><b>Download</b></a> ·
  <a href="https://forma.sumankhadka.net/install">Install guide</a> ·
  <a href="docs/GUIDE.md">User guide</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center"><img src="docs/media/hero.jpg" width="860" alt="Forma's Convert page with a picture ready to convert"></p>

Forma converts pictures, video, audio, PDFs, documents and subtitles. It also has 26 small editors for everyday jobs: trim a clip, redact a screenshot, merge PDFs, normalise a podcast.

**Everything runs on your machine.** Nothing is uploaded, there is no account, and originals are never changed. Results are saved as new files.

## Contents

- [Why Forma](#why-forma)
- [See it in action](#see-it-in-action)
- [Install](#install)
- [Highlights](#highlights)
- [Build from source](#build-from-source)
- [Architecture](#architecture)
- [Contributing](#contributing)
- [Project status](#project-status)
- [Brand](#brand)
- [License](#license)

## Why Forma

| | |
|---|---|
| **Private** | No uploads, no accounts, no telemetry in the conversion path. Works offline. |
| **Everything in one place** | 32 formats and 251 conversion routes, plus 26 editing tools, in one small app. |
| **Fast to reach** | Hold a key while dragging files and a wheel opens under your cursor, from any app. |
| **Native** | A Rust engine, a Tauri shell and the operating system's own codecs and OCR. Not a bundled browser. |
| **Safe by default** | Originals are never touched. Cancel a job and any half-written output is deleted. |
| **Open** | MIT licensed. Every conversion route is covered by an end-to-end test. |

## See it in action

**Convert in the window.** Drop files, then pick a format.

![Converting a picture in the Forma window](docs/media/convert.gif)

**Convert from anywhere.** Hold Shift while dragging files and the wheel opens under your cursor. For tools, hold ⌘ (Ctrl on Windows); for quick actions, hold ⌃ (Alt on Windows).

![The drag wheel](docs/media/wheel.gif)

**Edit with a tool.** For example, redact private details before you share a screenshot.

![Redacting a boarding pass](docs/media/redact.gif)

Every feature is explained step by step in the **[user guide](docs/GUIDE.md)**.

## Install

Download Forma from **[forma.sumankhadka.net/download](https://forma.sumankhadka.net/download)**, or [build it yourself](#build-from-source).

| | macOS 12 or later | Windows 10 / 11 |
|---|---|---|
| Download | `Forma-macOS-arm64.zip` (Apple silicon) | `Forma-Windows-x64-setup.exe` |
| Install | Move `Forma.app` into **Applications**. | Run the installer. No admin rights are needed. |
| First launch | macOS may say the developer is unidentified. Open **System Settings → Privacy & Security → Open Anyway**. | If SmartScreen warns, choose **More info → Run anyway**. |
| Video and audio | `brew install ffmpeg` | `winget install Gyan.FFmpeg` |
| HEIC / AVIF | Built in | Install **HEIF Image Extensions**, **HEVC Video Extensions** and **AV1 Video Extension** from the Microsoft Store |
| OCR | Built in (Apple Vision) | Built in (Windows OCR, for your Windows display languages) |

Early builds are not yet signed with a paid developer certificate, which is why the warnings appear. The [install guide](https://forma.sumankhadka.net/install) covers every warning, including "damaged" and blocked installers. Verify a download against the SHA-256 shown on the download page.

Forma lives in the menu bar (macOS) or the notification area (Windows). Closing the window keeps it running, so the drag wheel works anywhere.

## Highlights

- **32 formats, 251 conversion routes.** Every route is covered by an end-to-end test.
  - **Pictures:** JPEG, PNG, HEIC, WebP, AVIF, TIFF, BMP, GIF, ICO, SVG.
  - **Video:** MP4, MOV, MKV, WebM, AVI, WMV, plus animated GIF.
  - **Audio:** MP3, M4A, WAV, FLAC, OGG, Opus, AIFF, WMA.
  - **Documents:** PDF, DOCX, Markdown, HTML, RTF, TXT.
  - **Subtitles:** SRT, VTT.
  - **Text via OCR:** from pictures and scanned PDFs.
- **The wheel.** Hold a key while you drag files, and a radial menu appears under the cursor. On macOS this works anywhere; on Windows, for drags from Explorer or the desktop.

  | Wheel | macOS | Windows |
  |---|---|---|
  | Convert: drop the files on a format | ⇧ Shift | Shift |
  | Tools | ⌘ Command | Ctrl |
  | Quick actions: show in folder, copy, duplicate, SHA-256, ZIP | ⌃ Control | Alt |
  | Wheel for the selected files | ⌥⌘ Space (Finder) | Ctrl+Alt+Space (Explorer) |
- **Progress island.** A small panel at the top of the screen shows running work. You can stop work from it or reveal the results.
- **26 tools:**

  | Group | Tools |
  |---|---|
  | Any file | Compress, Metadata (view, edit, strip location) |
  | Pictures | Adjust photo, Add background, Crop, Redact (blur / pixelate / black), Resize, Rotate & flip, Images to PDF, Collage |
  | Video | Trim (with fades), Crop, Change speed, Join, Export frames, Split, Redact |
  | Audio | Normalise loudness (EBU R128), Audio to video, Trim, Channels, Bleep |
  | PDF | Mark up (highlight, box, ink, text), Merge, Arrange pages (reorder, rotate, delete), Split |

## Build from source

Requirements:

- Rust 1.85 or newer (edition 2024), Node 20 or newer, and [pnpm](https://pnpm.io).
- [FFmpeg](https://ffmpeg.org) (with `ffprobe`), for video and audio. macOS: `brew install ffmpeg`. Windows: `winget install Gyan.FFmpeg`. Forma also looks in Homebrew, winget, Chocolatey and Scoop folders, so it works without a terminal `PATH`. If FFmpeg lacks an encoder (some slim builds miss libvorbis or libopus), Forma uses FFmpeg's built-in one.
- Windows: the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (preinstalled on Windows 11) and, to build, the Visual Studio C++ build tools.
- Optional on Linux: `tesseract`, for OCR.

```bash
pnpm install
pnpm pdfium          # downloads PDFium into src-tauri/resources/pdfium
pnpm tauri dev       # run in development
pnpm tauri build     # Forma.app + .dmg on macOS; setup .exe (NSIS) + .msi on Windows
```

Tests and checks:

```bash
cargo test -p forma-core     # unit tests and the every-route end-to-end test
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
pnpm check                   # svelte-check / TypeScript
```

The end-to-end test needs FFmpeg and PDFium. Without them, it skips the routes that use them and says so.

### Permissions

- **macOS:** The drag gestures read the system drag pasteboard and the modifier keys, which needs no special permission. The **⌥⌘ Space** shortcut asks Finder for its selection, so macOS asks once for Automation access to Finder.
- **Windows:** Nothing to grant. The gesture watcher reads the mouse and keyboard state, and the dragged files arrive when the drag reaches the wheel. The selection shortcut reads Explorer's selection through the Shell's scripting interface.

## Architecture

```
forma/
├─ crates/forma-core/   Pure Rust engines, no UI. Every conversion and tool lives here.
│  ├─ picture.rs        image, imageproc, webp, resvg; system codecs for HEIC/AVIF
│  ├─ wincodec.rs       Windows: WIC (HEIC/AVIF) and Windows.Media.Ocr
│  ├─ media.rs          FFmpeg / ffprobe runner with live progress and cancellation
│  ├─ pdf.rs            PDFium (render, text) + lopdf (merge, split, markup, writing)
│  ├─ document.rs       DOCX / HTML / Markdown / RTF / TXT model, readers and writers
│  ├─ convert.rs        route dispatch      tools.rs   tool requests
│  └─ tests/            end-to-end: builds fixtures in every format, runs every route
├─ src-tauri/           Tauri 2 shell: job queue, windows, tray, gestures, settings
│  ├─ jobs.rs           bounded-parallel queue, progress events, cancellation
│  ├─ windows.rs        main window, wheel and island (transparent, non-activating)
│  ├─ macos.rs          macOS: drag gesture watcher, Finder selection, Apple Vision OCR
│  └─ win/              Windows: drag gesture watcher, Explorer selection, clipboard files
└─ src/                 Svelte 5 + TypeScript UI (main window, wheel, island, tool editors)
```

Design choices:

- **The engine crate knows nothing about the UI.** The shell only schedules work and shows progress, so all of the conversion logic can be tested with plain `cargo test`.
- **Work runs as jobs.** Each job is a batch of files run on the Tokio runtime. A semaphore limits how many run at once, and you set that limit in Settings. FFmpeg reports progress through `-progress pipe:1`. Cancelling a job kills the child process and deletes any half-written output.
- **OCR and HEIC use the operating system.** Apple Vision and ImageIO on macOS; Windows.Media.Ocr and WIC on Windows. Nothing extra is bundled. On Linux, Forma falls back to `tesseract`.
- **PDFium is bundled.** It renders pages and extracts text, so PDF to picture and PDF to text work without system dependencies.

## Contributing

Contributions are welcome: bug reports, fixes, new conversion routes, tools, translations of the guide, and ideas.

- Read **[CONTRIBUTING.md](CONTRIBUTING.md)** for setup, checks and the pull request process.
- New to the codebase? The **[contributor guide](docs/CONTRIBUTOR_GUIDE.md)** explains the architecture and how to add a route, format or tool.
- Look for issues labelled [`good first issue`](https://github.com/SumanKhdka/forma/labels/good%20first%20issue).
- Found a bug? [Open an issue](https://github.com/SumanKhdka/forma/issues/new/choose).
- Found a security problem? Follow **[SECURITY.md](SECURITY.md)** instead of opening a public issue.
- Everyone taking part is expected to follow the **[Code of Conduct](CODE_OF_CONDUCT.md)**.

## Project status

Forma is at **version 0.1.0**. It is usable day to day, and still early:

- Builds are **not yet signed or notarised**, so macOS and Windows show a first-launch warning (see [Install](#install)).
- The published macOS build is for **Apple silicon**. Intel Macs can build from source.
- Linux is not packaged. The engine builds there and OCR falls back to `tesseract`.

See the [changelog](CHANGELOG.md) for what changed in each version.

## Brand

| Colour | Use |
|---|---|
| `#FA6403` Forma orange | primary accent, active states |
| `#FD8A05` | gradient middle |
| `#FBB413` amber | gradient end, highlights |
| `#FDECD4` cream | light surfaces |

The logo lives in [`assets/logo.png`](assets/logo.png). The app icon ([`assets/icon.png`](assets/icon.png)) puts it on a warm dark squircle. Regenerate the platform icons with `pnpm tauri icon assets/icon.png`.

## License

[MIT](LICENSE) © 2026 Forma contributors. The website lives in its own repository, [SumanKhdka/forma-website](https://github.com/SumanKhdka/forma-website).
