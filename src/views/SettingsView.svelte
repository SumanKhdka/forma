<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { app, saveSettings, refreshInfo } from "../lib/state.svelte";
  import { hasWheel, words } from "../lib/api";
  import Segmented from "../components/Segmented.svelte";
  import { CircleCheck, CircleAlert, FolderOpen } from "lucide-svelte";

  const s = $derived(app.settings);
  const info = $derived(app.info);
  const mac = navigator.userAgent.includes("Mac");
  let excluded = $state("");
  let shortcut = $state("");
  let shortcutError = $state<string | null>(null);

  $effect(() => {
    if (app.settings) { excluded = app.settings.excludedApps.join("\n"); shortcut = app.settings.shortcut; }
  });

  async function chooseFolder() {
    const dir = await open({ directory: true, title: "Save results in…" });
    if (typeof dir === "string") await saveSettings({ outputSpot: "custom", customFolder: dir });
  }
  async function chooseFfmpeg() {
    const file = await open({ title: "Locate the ffmpeg program" });
    if (typeof file === "string") await saveSettings({ ffmpegPath: file });
  }
  async function applyShortcut() {
    shortcutError = null;
    try { await saveSettings({ shortcut: shortcut.trim() }); } catch (e) { shortcutError = String(e); }
  }
</script>

{#if s && info}
<section class="page">
  <header><h1>Settings</h1></header>

  <div class="card group">
    <h2>Output</h2>
    <div class="line">
      <span class="label">Save results</span>
      <Segmented value={s.outputSpot} options={[["alongside", "Next to original"], ["downloads", "Downloads"], ["desktop", "Desktop"], ["custom", "Folder…"]]}
        onchange={(v) => (v === "custom" && !s.customFolder ? chooseFolder() : saveSettings({ outputSpot: v }))} />
    </div>
    {#if s.outputSpot === "custom"}
      <div class="line">
        <span class="label">Folder</span>
        <span class="grow ellipsis mono">{s.customFolder ?? "None chosen"}</span>
        <button class="btn small" onclick={chooseFolder}><FolderOpen size={14} /> Choose…</button>
      </div>
    {/if}
    <div class="line">
      <span class="label">Picture quality</span>
      <input type="range" min="40" max="100" step="1" value={s.quality} onchange={(e) => saveSettings({ quality: +e.currentTarget.value })} />
      <span class="num">{s.quality}</span>
    </div>
    <div class="line">
      <span class="label">Compression</span>
      <Segmented value={s.squeeze} options={[["light", "Light"], ["medium", "Balanced"], ["strong", "Strong"]]} onchange={(v) => saveSettings({ squeeze: v })} />
    </div>
    <div class="line">
      <span class="label">Jobs at once</span>
      <Segmented value={s.parallel} options={[[1, "1"], [2, "2"], [3, "3"], [4, "4"], [6, "6"]]} onchange={(v) => saveSettings({ parallel: v })} />
    </div>
  </div>

  {#if hasWheel}
  <div class="card group">
    <h2>Wheel</h2>
    <label class="line"><span class="label">Drag gestures</span><input type="checkbox" checked={s.gestures} onchange={(e) => saveSettings({ gestures: e.currentTarget.checked })} />
      <span class="small muted">Hold {words.keysInline} while dragging files{#if !mac} from {words.fileManager} or the desktop{/if} to open the wheel.</span></label>
    <div class="line top">
      <span class="label">Ignore drags from</span>
      <div class="grow col">
        <textarea class="input mono" rows="3" placeholder={words.excludeExample} bind:value={excluded}
          onblur={() => saveSettings({ excludedApps: excluded.split(/\s+/).filter(Boolean) })}></textarea>
        <span class="small muted">{words.excludeHint}</span>
      </div>
    </div>
    <div class="line">
      <span class="label">Shortcut</span>
      <input class="input" style="width: 200px" bind:value={shortcut} placeholder={mac ? "Alt+Super+Space" : "Ctrl+Alt+Space"} onkeydown={(e) => e.key === "Enter" && applyShortcut()} onblur={applyShortcut} />
      <span class="small muted">Opens the wheel for the {words.fileManager} selection.</span>
    </div>
    {#if shortcutError}<p class="small" style="color: var(--bad)">{shortcutError}</p>{/if}
  </div>
  {/if}

  <div class="card group">
    <h2>Behaviour</h2>
    <label class="line"><span class="label">Progress island</span><input type="checkbox" checked={s.island} onchange={(e) => saveSettings({ island: e.currentTarget.checked })} />
      <span class="small muted">A small panel at the top of the screen while work runs.</span></label>
    <label class="line"><span class="label">Open window at launch</span><input type="checkbox" checked={s.openAtLaunch} onchange={(e) => saveSettings({ openAtLaunch: e.currentTarget.checked })} />
      <span class="small muted">Otherwise Forma starts quietly in the menu bar.</span></label>
  </div>

  <div class="card group">
    <h2>Helpers</h2>
    <div class="line">
      <span class="label">FFmpeg</span>
      {#if info.ffmpeg}<CircleCheck size={16} class="ok" /><span class="grow ellipsis mono">{info.ffmpeg}</span>
      {:else}<CircleAlert size={16} class="warn" /><span class="grow">Not found. Audio and video need it.</span>{/if}
      <button class="btn small" onclick={chooseFfmpeg}>Locate…</button>
      {#if s.ffmpegPath}<button class="btn small ghost" onclick={() => saveSettings({ ffmpegPath: null })}>Reset</button>{/if}
    </div>
    {#if !info.ffmpeg}
      <p class="small muted indent">Install with <span class="mono">brew install ffmpeg</span> (macOS), <span class="mono">winget install Gyan.FFmpeg</span> (Windows) or your package manager, then
        <button class="link" onclick={refreshInfo}>check again</button> · <button class="link" onclick={() => openUrl("https://ffmpeg.org/download.html")}>ffmpeg.org</button></p>
    {/if}
    <div class="line">
      <span class="label">PDF renderer</span>
      {#if info.pdfium}<CircleCheck size={16} class="ok" /><span>PDFium bundled</span>{:else}<CircleAlert size={16} class="warn" /><span>PDFium missing — page previews and PDF → picture are off.</span>{/if}
    </div>
    <div class="line">
      <span class="label">Text recognition</span>
      {#if info.ocr}<CircleCheck size={16} class="ok" /><span>{info.ocr}</span>{:else}<CircleAlert size={16} class="warn" /><span>Install Tesseract to turn pictures into text.</span>{/if}
    </div>
  </div>

  <p class="small faint about">Forma {info.version} · {info.routes} conversion routes · MIT licence</p>
</section>
{/if}

<style>
  .page { max-width: 780px; margin: 0 auto; padding: 44px 32px 40px; display: flex; flex-direction: column; gap: 14px; }
  .group { padding: 16px 18px; display: flex; flex-direction: column; gap: 12px; }
  .line { display: flex; align-items: center; gap: 10px; min-height: 30px; }
  .line.top { align-items: flex-start; }
  .label { width: 150px; flex-shrink: 0; color: var(--muted); font-weight: 550; }
  .num { width: 30px; text-align: right; font-variant-numeric: tabular-nums; }
  .indent { margin-left: 160px; }
  .link { border: 0; background: none; color: var(--brand); padding: 0; cursor: pointer; font-weight: 600; }
  :global(.ok) { color: var(--ok); }
  :global(.warn) { color: var(--warn); }
  .about { text-align: center; }
</style>
