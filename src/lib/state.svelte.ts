import { listen } from "@tauri-apps/api/event";
import { api, extOf, type AppInfo, type Batch, type Catalog, type FormatInfo, type Settings } from "./api";

export const app = $state({
  catalog: null as Catalog | null,
  info: null as AppInfo | null,
  settings: null as Settings | null,
  jobs: [] as Batch[],
});

export function formatFor(path: string): FormatInfo | undefined {
  const ext = extOf(path);
  return app.catalog?.formats.find((f) => f.extensions.includes(ext));
}

export function formatById(id: string): FormatInfo | undefined {
  return app.catalog?.formats.find((f) => f.id === id);
}

let started = false;
export async function boot() {
  if (started) return;
  started = true;
  const [catalog, info, settings, jobs] = await Promise.all([api.catalog(), api.appInfo(), api.getSettings(), api.jobs()]);
  app.catalog = catalog;
  app.info = info;
  app.settings = settings;
  app.jobs = jobs;
  await listen<Batch[]>("jobs", (e) => (app.jobs = e.payload));
  await listen<Settings>("settings", (e) => (app.settings = e.payload));
}

export async function refreshInfo() {
  app.info = await api.appInfo();
}

export async function saveSettings(patch: Partial<Settings>) {
  if (!app.settings) return;
  app.settings = await api.setSettings({ ...app.settings, ...patch });
  await refreshInfo();
}

export type Page = "home" | "tools" | "activity" | "settings" | "tool";

export const ui = $state({
  page: "home" as Page,
  /** Files on the Convert page. */
  files: [] as string[],
  /** The open tool and its files. */
  tool: null as string | null,
  toolFiles: [] as string[],
  toast: null as string | null,
});

let toastTimer: ReturnType<typeof setTimeout> | undefined;
export function toast(text: string) {
  ui.toast = text;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (ui.toast = null), 2600);
}

export function addFiles(paths: string[]) {
  const seen = new Set(ui.files);
  ui.files = [...ui.files, ...paths.filter((p) => !seen.has(p))];
}

export function openTool(id: string, files: string[]) {
  ui.tool = id;
  ui.toolFiles = [...files];
  ui.page = "tool";
}
