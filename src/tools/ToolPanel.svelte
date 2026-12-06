<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, words, type ToolRequest } from "../lib/api";
  import { app, ui, formatFor, toast } from "../lib/state.svelte";
  import FileList from "../components/FileList.svelte";
  import BatchCard from "../components/BatchCard.svelte";
  import Icon from "../components/Icon.svelte";
  import AnyForms from "./AnyForms.svelte";
  import PictureForms from "./PictureForms.svelte";
  import MediaForms from "./MediaForms.svelte";
  import PdfForms from "./PdfForms.svelte";
  import { ArrowLeft, Plus, Play, CircleAlert } from "lucide-svelte";

  let { id }: { id: string } = $props();

  const tool = $derived(app.catalog!.tools.find((t) => t.id === id)!);
  const ordered = $derived(["imagesToPdf", "collage", "join", "mergePdf"].includes(id));
  let request = $state<Record<string, unknown> | null>(null);
  let batchId = $state<number | null>(null);
  const batch = $derived(app.jobs.find((b) => b.id === batchId));

  const problem = $derived.by(() => {
    const files = ui.toolFiles;
    if (!files.length) return tool.takes === "several" ? "Add two or more files." : "Add a file to start.";
    for (const f of files) {
      const fmt = formatFor(f);
      if (!fmt || !tool.families.includes(fmt.family) || (tool.pdfOnly && fmt.id !== "pdf"))
        return `${f.split(/[\\/]/).pop()} doesn't work with ${tool.name}.`;
      if (fmt.id === "gif" && !["compress", "metadata", "resize", "rotate", "imagesToPdf", "collage"].includes(id))
        return "Animated GIFs would lose their animation here. Convert to MP4 first.";
    }
    if (tool.takes === "one" && files.length > 1) return `${tool.name} works on one file at a time — remove the others.`;
    if (tool.takes === "several" && files.length < 2) return "Add at least one more file.";
    return null;
  });
  const needsFfmpeg = $derived(tool.usesFfmpeg && !app.info?.ffmpeg);
  const group = $derived(["compress", "metadata"].includes(id) ? "any" : tool.group);

  async function add() {
    const picked = await open({ multiple: tool.takes !== "one", title: `Choose files for ${tool.name}` });
    if (!picked) return;
    const list: string[] = Array.isArray(picked) ? picked : [picked];
    ui.toolFiles = tool.takes === "one" ? list.slice(0, 1) : [...ui.toolFiles, ...list.filter((p) => !ui.toolFiles.includes(p))];
  }

  async function run() {
    if (!request) return;
    batchId = await api.runTool({ tool: id, ...request } as ToolRequest);
    toast(`${tool.name} started`);
  }
</script>

<section class="page">
  <header class="row">
    <button class="btn ghost icon" aria-label="Back to tools" onclick={() => (ui.page = "tools")}><ArrowLeft size={17} /></button>
    <span class="ic"><Icon id={id} size={20} /></span>
    <div class="grow">
      <h1>{tool.name}</h1>
      <p class="muted">{tool.summary}</p>
    </div>
  </header>

  {#if needsFfmpeg}
    <div class="notice"><CircleAlert size={16} /><span>{tool.name} needs FFmpeg. Install it (<span class="mono">{words.ffmpegInstall}</span>) or locate it in <button class="link" onclick={() => (ui.page = "settings")}>Settings</button>.</span></div>
  {/if}

  <div class="files">
    <div class="row">
      <h2 class="grow">{tool.takes === "one" ? "File" : "Files"}</h2>
      <button class="btn small" onclick={add}><Plus size={14} /> {ui.toolFiles.length && tool.takes === "one" ? "Replace" : "Add"}</button>
    </div>
    {#if ui.toolFiles.length}
      <FileList bind:files={ui.toolFiles} {ordered} />
    {:else}
      <button class="empty" onclick={add}>Drop files here or click to choose</button>
    {/if}
  </div>

  {#if problem}
    <p class="muted">{problem}</p>
  {:else}
    <div class="form">
      {#key ui.toolFiles.join("|")}
        {#if group === "any"}<AnyForms {id} files={ui.toolFiles} bind:request />
        {:else if group === "Pictures"}<PictureForms {id} files={ui.toolFiles} bind:request />
        {:else if group === "PDF"}<PdfForms {id} files={ui.toolFiles} bind:request />
        {:else}<MediaForms {id} files={ui.toolFiles} bind:request />{/if}
      {/key}
    </div>
  {/if}

  <footer class="row">
    <span class="grow small muted">Saved {app.settings?.outputSpot === "alongside" ? "next to the original" : app.settings?.outputSpot === "custom" ? `in ${app.settings?.customFolder}` : `to ${app.settings?.outputSpot}`} · originals are never changed</span>
    <button class="btn primary" disabled={!!problem || !request || needsFfmpeg} onclick={run}><Play size={15} /> {tool.name}</button>
  </footer>

  {#if batch}<BatchCard {batch} onfix={() => (ui.page = "settings")} />{/if}
</section>

<style>
  .page { max-width: 900px; margin: 0 auto; padding: 40px 32px 40px; display: flex; flex-direction: column; gap: 16px; }
  header { gap: 12px; }
  .ic { width: 42px; height: 42px; border-radius: 12px; background: var(--glow); color: white; display: grid; place-items: center; flex-shrink: 0; }
  .files { display: flex; flex-direction: column; gap: 8px; }
  .empty { padding: 26px; border-radius: 12px; border: 2px dashed var(--line-strong); background: var(--panel); color: var(--muted); cursor: pointer; }
  .empty:hover { border-color: var(--brand); }
  .form { display: flex; flex-direction: column; gap: 14px; }
  footer { position: sticky; bottom: 0; padding: 12px 0; background: linear-gradient(transparent, var(--bg) 30%); }
  .link { border: 0; background: none; color: var(--brand); padding: 0; cursor: pointer; font-weight: 600; }
  .notice :global(svg) { color: var(--warn); flex-shrink: 0; }
</style>
