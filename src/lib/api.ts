import { invoke, convertFileSrc } from "@tauri-apps/api/core";

export type Family = "picture" | "sound" | "movie" | "page" | "caption";

export interface FormatInfo { id: string; label: string; family: Family; extensions: string[] }
export interface Tool {
  id: string; name: string; short: string; group: string; summary: string;
  families: Family[]; takes: "one" | "several" | "any"; pdfOnly: boolean; usesFfmpeg: boolean;
}
export interface QuickAction { id: string; name: string; short: string }
export interface Catalog { formats: FormatInfo[]; tools: Tool[]; actions: QuickAction[] }

export interface AppInfo {
  version: string; platform: string; ffmpeg: string | null; ffprobe: boolean;
  pdfium: boolean; ocr: string | null; routes: number;
}

export interface FileInfo {
  path: string; name: string; size: number; format: string | null; family: Family | null;
  width: number | null; height: number | null; duration: number | null; pages: number | null;
  details: [string, string][];
}

export type Status = "queued" | "running" | "done" | "failed" | "cancelled";
export interface Item {
  name: string; source: string | null; progress: number; status: Status;
  outputs: string[]; error: string | null; needsFfmpeg: boolean; text: string | null;
}
export interface Batch { id: number; title: string; kind: string; items: Item[]; started: number; finished: number | null }

export interface Settings {
  outputSpot: "alongside" | "downloads" | "desktop" | "custom";
  customFolder: string | null;
  quality: number;
  squeeze: "light" | "medium" | "strong";
  ffmpegPath: string | null;
  gestures: boolean;
  excludedApps: string[];
  island: boolean;
  shortcut: string;
  parallel: number;
  openAtLaunch: boolean;
}

export interface Slice { id: string; label: string; detail: string; kind: string }
export interface WheelView {
  mode: "convert" | "tools" | "actions"; files: string[]; clickable: boolean;
  slices: Slice[]; note: string | null; headline: string; side: number;
}

/** Any tool request; the shape is checked by the Rust side. */
export type ToolRequest = { tool: string } & Record<string, unknown>;

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  catalog: () => invoke<Catalog>("catalog"),
  targets: (files: string[]) => invoke<string[]>("targets", { files }),
  toolsFor: (files: string[]) => invoke<string[]>("tools_for", { files }),
  inspect: (path: string) => invoke<FileInfo>("inspect", { path }),
  convert: (files: string[], target: string) => invoke<number>("convert", { files, target }),
  runTool: (request: ToolRequest) => invoke<number>("run_tool", { request }),
  jobs: () => invoke<Batch[]>("jobs"),
  cancel: (id?: number) => invoke<void>("cancel", { id: id ?? null }),
  clearJobs: () => invoke<void>("clear_jobs"),
  action: (id: string, files: string[]) => invoke<void>("action", { id, files }),
  preview: (path: string, max = 1200) => invoke<string>("preview", { path, max }),
  pdfPages: (path: string) => invoke<number>("pdf_pages", { path }),
  pdfPage: (path: string, page: number, width: number) => invoke<string>("pdf_page", { path, page, width }),
  videoFrame: (path: string, at: number, width = 960) => invoke<string>("video_frame", { path, at, width }),
  reveal: (path: string) => invoke<void>("reveal", { path }),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<Settings>("set_settings", { settings }),
  wheelState: () => invoke<WheelView | null>("wheel_state"),
  wheelPick: (mode: string, id: string, files: string[]) => invoke<void>("wheel_pick", { mode, id, files }),
  wheelMode: (mode: string) => invoke<void>("wheel_mode", { mode }),
  wheelHide: () => invoke<void>("wheel_hide"),
  islandFit: (height: number, visible: boolean) => invoke<void>("island_fit", { height, visible }),
  showMain: () => invoke<void>("show_main"),
};

export const fileSrc = (path: string) => convertFileSrc(path);

export const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
export const extOf = (p: string) => (baseName(p).split(".").pop() ?? "").toLowerCase();

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024, i = 0;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return `${v < 10 ? v.toFixed(1) : Math.round(v)} ${units[i]}`;
}

export function clock(s: number | null | undefined): string {
  if (s == null || !isFinite(s) || s < 0) return "–";
  const t = Math.floor(s), tenth = Math.floor((s - t) * 10);
  const h = Math.floor(t / 3600), m = Math.floor(t / 60) % 60, sec = t % 60;
  const pad = (x: number) => String(x).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(sec)}.${tenth}` : `${m}:${pad(sec)}.${tenth}`;
}

/** "75", "1:15", "1:15.5" or "0:01:15" → seconds. */
export function parseClock(text: string): number | null {
  const parts = text.trim().split(":");
  if (!parts.length || parts.length > 3) return null;
  let total = 0;
  for (const p of parts) {
    const v = Number(p);
    if (p.trim() === "" || !isFinite(v) || v < 0) return null;
    total = total * 60 + v;
  }
  return total;
}

/** Formats the webview can play directly. */
export const playable = new Set(["mp4", "m4v", "mov", "mp3", "m4a", "aac", "wav", "aiff", "aif", "flac"]);
/** Pictures the webview can show directly. */
export const showable = new Set(["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "ico", "avif"]);

/** A rectangle as fractions (0…1) of a picture or frame, from the top-left. */
export interface Region { x: number; y: number; w: number; h: number }

/** The desktop Forma runs on, from the webview's user agent. */
export const platform: "mac" | "windows" | "linux" = navigator.userAgent.includes("Mac")
  ? "mac"
  : navigator.userAgent.includes("Windows")
    ? "windows"
    : "linux";

/** Whether the drag wheel and the selection shortcut work here. */
export const hasWheel = platform !== "linux";

/** Wording that differs between macOS and Windows. */
export const words = platform === "mac"
  ? {
      convertKey: "⇧ Shift", toolsKey: "⌘ Command", actionsKey: "⌃ Control", keysInline: "⇧, ⌘ or ⌃",
      fileManager: "Finder", computer: "your Mac", excludeExample: "com.apple.Photos",
      excludeHint: "One app bundle identifier per line.", ffmpegInstall: "brew install ffmpeg",
    }
  : {
      convertKey: "Shift", toolsKey: "Ctrl", actionsKey: "Alt", keysInline: "Shift, Ctrl or Alt",
      fileManager: "Explorer", computer: "your PC", excludeExample: "photos.exe",
      excludeHint: "One program name per line, for example photos.exe.",
      ffmpegInstall: platform === "windows" ? "winget install Gyan.FFmpeg" : "sudo apt install ffmpeg",
    };

/** "Alt+Super+Space" → "⌥⌘ Space" on macOS; unchanged elsewhere. */
export function prettyShortcut(shortcut: string): string {
  if (platform !== "mac") return shortcut;
  const map: Record<string, string> = { alt: "⌥", option: "⌥", super: "⌘", cmd: "⌘", command: "⌘", cmdorctrl: "⌘", shift: "⇧", ctrl: "⌃", control: "⌃" };
  const parts = shortcut.split("+").map((p) => p.trim());
  const key = parts.pop() ?? "";
  return parts.map((p) => map[p.toLowerCase()] ?? p).join("") + " " + key;
}
