<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { app, boot, ui, addFiles, openTool, type Page } from "../lib/state.svelte";
  import Home from "./Home.svelte";
  import Tools from "./Tools.svelte";
  import Activity from "./Activity.svelte";
  import SettingsView from "./SettingsView.svelte";
  import ToolPanel from "../tools/ToolPanel.svelte";
  import { ArrowLeftRight, Wrench, Activity as Pulse, Settings, CircleAlert } from "lucide-svelte";

  let dragging = $state(false);
  const running = $derived(app.jobs.filter((b) => b.items.some((i) => i.status === "running" || i.status === "queued")).length);
  const mac = navigator.userAgent.includes("Mac");

  onMount(() => {
    boot();
    const offs: Promise<() => void>[] = [
      listen<{ tool: string; files: string[] }>("open-tool", (e) => openTool(e.payload.tool, e.payload.files)),
      listen<string[]>("add-files", (e) => { addFiles(e.payload); ui.page = "home"; }),
      listen<Page>("navigate", (e) => (ui.page = e.payload)),
      getCurrentWebview().onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") dragging = true;
        else if (p.type === "leave") dragging = false;
        else if (p.type === "drop") {
          dragging = false;
          if (!p.paths.length) return;
          if (ui.page === "tool") ui.toolFiles = [...ui.toolFiles, ...p.paths.filter((x) => !ui.toolFiles.includes(x))];
          else { addFiles(p.paths); if (ui.page !== "home") ui.page = "home"; }
        }
      }),
    ];
    const keys = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === ",") { e.preventDefault(); ui.page = "settings"; }
    };
    window.addEventListener("keydown", keys);
    return () => { offs.forEach((o) => o.then((f) => f())); window.removeEventListener("keydown", keys); };
  });

  const nav: [Page, string, typeof Settings][] = [
    ["home", "Convert", ArrowLeftRight],
    ["tools", "Tools", Wrench],
    ["activity", "Activity", Pulse],
    ["settings", "Settings", Settings],
  ];
</script>

<div class="shell" class:mac>
  <aside>
    <div class="drag" data-tauri-drag-region></div>
    <div class="brand" data-tauri-drag-region>
      <img src="/icon.png" alt="" width="26" height="26" />
      <span>Forma</span>
    </div>
    <nav>
      {#each nav as [page, label, Glyph] (page)}
        <button class:on={ui.page === page || (page === "tools" && ui.page === "tool")} onclick={() => (ui.page = page)}>
          <Glyph size={16} strokeWidth={2} />
          <span class="grow">{label}</span>
          {#if page === "activity" && running}<span class="count">{running}</span>{/if}
        </button>
      {/each}
    </nav>
    <div class="grow"></div>
    {#if app.info && !app.info.ffmpeg}
      <button class="helper" onclick={() => (ui.page = "settings")}>
        <CircleAlert size={14} />
        <span>FFmpeg not found — audio and video need it.</span>
      </button>
    {/if}
    <p class="small faint version">v{app.info?.version ?? ""} · {app.info?.routes ?? ""} routes</p>
  </aside>

  <main>
    <div class="drag top" data-tauri-drag-region></div>
    {#if !app.catalog}
      <div class="loading muted">Loading…</div>
    {:else if ui.page === "home"}
      <Home />
    {:else if ui.page === "tools"}
      <Tools />
    {:else if ui.page === "tool" && ui.tool}
      {#key ui.tool}<ToolPanel id={ui.tool} />{/key}
    {:else if ui.page === "activity"}
      <Activity />
    {:else if ui.page === "settings"}
      <SettingsView />
    {/if}
  </main>

  {#if dragging}
    <div class="dropveil"><div>{ui.page === "tool" ? "Add to this tool" : "Drop to add files"}</div></div>
  {/if}
  {#if ui.toast}<div class="toast" role="status">{ui.toast}</div>{/if}
</div>

<style>
  .shell { display: grid; grid-template-columns: 212px 1fr; height: 100%; }
  aside {
    background: var(--sidebar); border-right: 1px solid var(--line); display: flex; flex-direction: column;
    padding: 0 10px 12px; backdrop-filter: blur(20px);
  }
  .drag { height: 14px; flex-shrink: 0; }
  .mac aside .drag { height: 34px; }
  .brand { display: flex; align-items: center; gap: 9px; padding: 4px 8px 16px; font-weight: 750; font-size: 16px; letter-spacing: -0.02em; }
  .brand img { border-radius: 7px; pointer-events: none; }
  nav { display: flex; flex-direction: column; gap: 2px; }
  nav button {
    display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px; border: 0; border-radius: 8px;
    background: transparent; cursor: pointer; font-weight: 550; color: var(--muted); text-align: left;
  }
  nav button:hover { background: var(--panel-2); color: var(--text); }
  nav button.on { background: var(--panel); color: var(--text); box-shadow: var(--shadow); }
  nav button.on :global(svg) { color: var(--indigo); }
  .count { font-size: 11px; font-weight: 700; min-width: 18px; height: 18px; border-radius: 9px; display: grid; place-items: center; background: var(--glow); color: white; padding: 0 5px; }
  .helper {
    display: flex; gap: 8px; align-items: flex-start; text-align: left; border: 1px solid rgba(240, 160, 32, 0.35);
    background: rgba(240, 160, 32, 0.1); border-radius: 9px; padding: 8px 10px; font-size: 11.5px; cursor: pointer; margin-bottom: 10px;
  }
  .helper :global(svg) { color: var(--warn); flex-shrink: 0; margin-top: 1px; }
  .version { padding: 0 8px; }
  main { overflow: auto; position: relative; }
  main .top { position: sticky; top: 0; height: 28px; margin-bottom: -28px; z-index: 5; }
  .loading { display: grid; place-items: center; height: 100%; }
  .dropveil {
    position: fixed; inset: 8px; border-radius: 16px; border: 2px dashed var(--indigo); background: rgba(90, 75, 255, 0.08);
    display: grid; place-items: center; pointer-events: none; z-index: 50; backdrop-filter: blur(2px);
  }
  .dropveil div { background: var(--glow); color: white; font-weight: 650; padding: 10px 18px; border-radius: 999px; box-shadow: 0 8px 30px rgba(90, 75, 255, 0.4); }
  .toast {
    position: fixed; bottom: 18px; left: 50%; transform: translateX(-50%); background: var(--text); color: var(--bg);
    padding: 9px 16px; border-radius: 999px; font-weight: 600; box-shadow: var(--shadow); z-index: 60; animation: rise 0.2s ease-out;
  }
  @keyframes rise { from { opacity: 0; transform: translate(-50%, 8px); } }
</style>
