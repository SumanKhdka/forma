# Forma user guide

Forma converts and edits files on your Mac. Nothing is uploaded. Your originals are never changed: every result is a new file, saved next to the original unless you choose another folder in [Settings](#settings).

- [Install](#install)
- [Convert files in the window](#convert-files-in-the-window)
- [The drag wheel](#the-drag-wheel)
- [Tools](#tools)
- [Activity and the progress island](#activity-and-the-progress-island)
- [Quick actions](#quick-actions)
- [Settings](#settings)
- [Supported formats](#supported-formats)
- [Troubleshooting](#troubleshooting)

---

## Install

1. Build or download `Forma.app` (see the [README](../README.md#build-from-source)) and drag it into **Applications**.
2. Open it. Forma shows its window and an icon in the menu bar. Closing the window keeps Forma running in the menu bar, which is what lets the drag wheel open anywhere. To exit, choose **Quit Forma** from the menu bar icon.
3. For video and audio, install FFmpeg once:
   ```bash
   brew install ffmpeg
   ```
   Pictures, PDFs and documents work without it.

> An unsigned build is blocked by macOS the first time you open it on another Mac. Right-click `Forma.app`, choose **Open**, then confirm.

## Convert files in the window

![Converting a picture in the Forma window](media/convert.gif)

1. Drag files onto the Forma window, or click **Choose files…**.
2. Forma lists every format all of the files can become. For example, pictures can become another picture format, a PDF, or text (via OCR).
3. Click a format. The work starts straight away, and the new file appears next to the original.

You can mix many files at once. If they are different kinds, such as a video and a picture, Forma only offers the formats they can all become.

## The drag wheel

![Opening the wheel while dragging a file](media/wheel.gif)

You don't need to open Forma to use it. Start dragging files anywhere on your Mac, in Finder or on the desktop, then hold a key:

| Hold while dragging | Wheel | What a slice does |
|---|---|---|
| **⇧ Shift** | Convert | Converts to that format |
| **⌘ Command** (or **⌥⇧**) | Tools | Opens that tool with the files loaded |
| **⌃ Control** | Quick actions | Runs the action straight away |

Move onto a slice and let go. To cancel, drop outside the wheel or press **Esc**.

**Keyboard wheel.** Select files in Finder and press **⌥⌘ Space**. The wheel opens for the selection and works with the keyboard:

- **← → ↑ ↓** move between slices
- **Enter** picks the highlighted slice
- **Tab** switches between the convert, tools and actions wheels
- **Esc** closes the wheel

The first time you use it, macOS asks for permission for Forma to read Finder's selection. Click **Allow**.

## Tools

![Redacting a boarding pass](media/redact.gif)

Open **Tools** in the sidebar. You can also use the tool cards under **Convert** after you add files, or the tools wheel. Each tool shows a live preview. Click the button at the bottom to save the result.

| Group | Tool | What it does |
|---|---|---|
| Any file | **Compress** | Makes pictures, videos, audio and PDFs smaller. Choose light, balanced or strong. |
| | **Metadata** | Shows file details, edits tags, or strips location and camera data. |
| Pictures | **Adjust photo** | Brightness, contrast, colour, warmth and sharpness. |
| | **Add background** | Padding, rounded corners and a soft shadow. Handy for screenshots. |
| | **Crop image** | Drag to keep a part, with optional fixed ratios. |
| | **Redact image** | Blur, pixelate or black out areas. Drag over each one. |
| | **Resize images** | Exact sizes or a percentage, for many pictures at once. |
| | **Rotate & flip** | Quarter turns and mirror images. |
| | **Images to PDF** | One page per picture, in the order you choose. |
| | **Collage** | Lays pictures out in a tidy grid. |
| Video | **Trim video** | Keeps a stretch, with optional fade in and fade out. |
| | **Crop video** | Draw the area to keep on a preview frame. |
| | **Change speed** | 0.1× to 16×, with presets from ¼× to 8×. The pitch of the sound is kept. |
| | **Join videos** | Plays clips one after another. Drag to reorder. |
| | **Export frames** | Saves one picture every N seconds into a new folder. |
| | **Split video** | Into equal parts, or at the times you choose. |
| | **Redact video** | Blurs or covers fixed areas, for the whole video or a stretch. |
| Audio | **Normalise loudness** | Evens out loudness to a target: streaming −14, podcast −16, voice −19 or broadcast −23 LUFS. |
| | **Audio to video** | Turns sound into an MP4 with a waveform, bars or spectrum. |
| | **Trim audio** | Keeps a stretch, with fades. |
| | **Channels** | Mix to mono, make stereo, keep one side only, or swap sides. |
| | **Bleep audio** | Replaces stretches with a beep or silence. |
| PDF | **Mark up PDF** | Highlight, box, ink and text notes on any page. |
| | **Merge PDFs** | Joins documents in the order you choose. |
| | **Arrange pages** | Reorder, rotate and delete pages. |
| | **Split PDF** | By page ranges (for example `1-3, 5, 8-`) or into single pages. |

## Activity and the progress island

Every conversion and tool run is a job.

- **Activity** in the sidebar lists everything Forma has done this session. Each job has a live progress bar, **Stop**, and buttons to open the result or show it in Finder.
- **The progress island** is a small panel at the top of the screen. It appears while work runs, so you can follow a conversion you started from the wheel without opening Forma. Finished work stays for a few seconds with a **Show in folder** button. Failed work stays until you dismiss it, along with the reason it failed.

## Quick actions

These are on the **⌃ Control** wheel and at the bottom of the **Convert** page:

| Action | What it does |
|---|---|
| **Show in folder** | Reveals the files in Finder |
| **Copy files** | Copies the files so you can paste them anywhere |
| **Copy paths** | Copies the full paths as text |
| **Duplicate** | Makes a copy next to each file |
| **SHA-256** | Calculates checksums and copies them to the clipboard |
| **Make ZIP** | Packs the files into one archive |

## Settings

| Setting | What it does |
|---|---|
| **Save results** | Where new files go: next to the original, Downloads, Desktop, or a folder you choose. |
| **Picture quality** | Quality for JPEG, WebP, AVIF and HEIC (default 85). |
| **Compression** | How hard **Compress** squeezes: light, balanced or strong. |
| **Jobs at once** | How many files are processed at the same time. |
| **Drag gestures** | Turns the drag wheel on or off. |
| **Ignore drags from** | Apps where the wheel should never open (one bundle identifier per line, for example `com.apple.Photos`). |
| **Shortcut** | The key for the keyboard wheel (default ⌥⌘ Space). |
| **Progress island** | Shows or hides the panel at the top of the screen. |
| **Open window at launch** | Otherwise Forma starts quietly in the menu bar. |
| **Helpers** | Shows whether FFmpeg, the PDF renderer and text recognition are available, and where FFmpeg is. |

## Supported formats

| Kind | Formats |
|---|---|
| Pictures | JPEG, PNG, HEIC, WebP, AVIF, TIFF, BMP, GIF, ICO, SVG (input) |
| Video | MP4, MOV, MKV, WebM, AVI, WMV, plus animated GIF |
| Audio | MP3, M4A, WAV, FLAC, OGG, Opus, AIFF, WMA |
| Documents | PDF, DOCX, Markdown, HTML, RTF, TXT |
| Subtitles | SRT, VTT |

There are 251 conversion routes in all. Some of the less obvious ones:

- Picture → TXT reads the text in the picture (OCR).
- PDF → picture saves one picture per page into a folder.
- Video → MP3 / M4A / WAV extracts the sound.
- DOCX ↔ Markdown ↔ HTML keeps headings, lists, bold and links.

## Troubleshooting

| Problem | Fix |
|---|---|
| Video or audio options are greyed out | Install FFmpeg (`brew install ffmpeg`). If it lives somewhere unusual, set its location in **Settings → Helpers**. |
| The wheel doesn't open while dragging | Check **Settings → Drag gestures**. Make sure the app you're dragging from isn't listed in **Ignore drags from**. Forma must be running: look for its icon in the menu bar. |
| ⌥⌘ Space does nothing | Allow Forma to control Finder: **System Settings → Privacy & Security → Automation → Forma → Finder**. Also check that no other app uses the same shortcut. |
| "Forma can't be opened" on another Mac | Right-click the app, choose **Open**, then confirm. |
| A job failed | Open **Activity**. The failed file shows the reason. Fix it, then run the conversion or tool again. |
