<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, hasWheel, prettyShortcut, words, type FormatInfo } from "../lib/api";
  import { app, ui, addFiles, formatById, openTool, toast } from "../lib/state.svelte";
  import FileList from "../components/FileList.svelte";
  import BatchCard from "../components/BatchCard.svelte";
  import Icon from "../components/Icon.svelte";
  import { Plus, Trash2, MousePointerClick } from "lucide-svelte";

  let targets = $state<string[]>([]);
  let toolIds = $state<string[]>([]);

  $effect(() => {
    const files = ui.files;
    if (!files.length) { targets = []; toolIds = []; return; }
    api.targets(files).then((t) => (targets = t));
    api.toolsFor(files).then((t) => (toolIds = t));
  });

  const groups = $derived.by(() => {
    const order: [string, string][] = [["picture", "Pictures"], ["page", "Documents"], ["movie", "Video"], ["sound", "Audio"], ["caption", "Subtitles"]];
    const found = targets.map(formatById).filter(Boolean) as FormatInfo[];
    return order.map(([fam, title]) => [title, found.filter((f) => f.family === fam)] as const).filter(([, list]) => list.length);
  });
  const fromPictures = $derived(ui.files.length > 0 && ui.files.every((f) => app.catalog?.formats.find((x) => x.extensions.includes(f.split(".").pop()!.toLowerCase()))?.family === "picture"));
  const tools = $derived(app.catalog?.tools.filter((t) => toolIds.includes(t.id)) ?? []);
  const recent = $derived(app.jobs.slice(0, 3));

  async function choose() {
    const picked = await open({ multiple: true, directory: false, title: "Choose files to convert" });
    if (picked) addFiles(Array.isArray(picked) ? picked : [picked]);
  }

  async function convert(target: FormatInfo) {
    await api.convert(ui.files, target.id);
    toast(`Converting ${ui.files.length === 1 ? "1 file" : `${ui.files.length} files`} to ${target.label}`);
  }
</script>

<section class="page">
  <header>
    <h1>Convert</h1>
    <p class="muted">Drop files anywhere in this window{#if hasWheel} — or hold <kbd>{words.convertKey}</kbd> while dragging files anywhere on {words.computer} to open the wheel{/if}.</p>
  </header>

  {#if !ui.files.length}
    <button class="dropzone" onclick={choose}>
      <div class="orb"><Plus size={28} /></div>
      <h2>Drop files here</h2>
      <p class="muted">Pictures, video, audio, PDFs, documents and subtitles — {app.catalog?.formats.length} formats.</p>
      <span class="btn">Choose files…</span>
    </button>
    {#if hasWheel}
    <div class="hints">
      <div class="card hint"><kbd>{words.convertKey}</kbd><span>Convert wheel</span></div>
      <div class="card hint"><kbd>{words.toolsKey}</kbd><span>Tools wheel</span></div>
      <div class="card hint"><kbd>{words.actionsKey}</kbd><span>Quick actions</span></div>
      <div class="card hint"><kbd>{prettyShortcut(app.settings?.shortcut ?? "")}</kbd><span>Wheel for {words.fileManager} selection</span></div>
    </div>
    {/if}
  {:else}
    <div class="row between">
      <h2>{ui.files.length} {ui.files.length === 1 ? "file" : "files"}</h2>
      <div class="row">
        <button class="btn small" onclick={choose}><Plus size={14} /> Add</button>
        <button class="btn small ghost" onclick={() => (ui.files = [])}><Trash2 size={14} /> Clear</button>
      </div>
    </div>
    <FileList bind:files={ui.files} />

    <h2 class="section">Convert to</h2>
    {#if !groups.length}
      <p class="muted">These files don't share a format they can all become. Convert them in separate groups.</p>
    {/if}
    {#each groups as [title, list] (title)}
      <h3 class="muted group">{title}</h3>
      <div class="targets">
        {#each list as f (f.id)}
          <button class="target" onclick={() => convert(f)}>
            <strong>{f.label}</strong>
            <span class="small muted">{f.id === "txt" && fromPictures ? "text via OCR" : `.${f.id}`}</span>
          </button>
        {/each}
      </div>
    {/each}

    {#if tools.length}
      <h2 class="section">Tools</h2>
      <div class="tools">
        {#each tools as t (t.id)}
          <button class="tool" onclick={() => openTool(t.id, ui.files)}>
            <span class="ic"><Icon id={t.id} size={17} /></span>
            <span class="grow"><strong>{t.name}</strong><span class="small muted">{t.summary}</span></span>
          </button>
        {/each}
      </div>
    {/if}

    <h2 class="section">Quick actions</h2>
    <div class="row wrap">
      {#each app.catalog?.actions ?? [] as a (a.id)}
        <button class="btn" onclick={async () => { await api.action(a.id, ui.files); if (a.id.startsWith("copy")) toast("Copied"); }}>
          <Icon id={a.id} size={15} /> {a.name}
        </button>
      {/each}
    </div>
  {/if}

  {#if recent.length}
    <div class="row between section">
      <h2>Recent</h2>
      <button class="btn small ghost" onclick={() => (ui.page = "activity")}><MousePointerClick size={14} /> All activity</button>
    </div>
    <div class="col">
      {#each recent as b (b.id)}<BatchCard batch={b} onfix={() => (ui.page = "settings")} />{/each}
    </div>
  {/if}
</section>

<style>
  .page { max-width: 880px; margin: 0 auto; padding: 44px 32px 40px; display: flex; flex-direction: column; gap: 12px; }
  header { display: flex; flex-direction: column; gap: 6px; margin-bottom: 6px; }
  kbd { font-family: inherit; font-size: 11.5px; font-weight: 650; padding: 1px 6px; border-radius: 5px; border: 1px solid var(--line-strong); background: var(--panel); box-shadow: 0 1px 0 var(--line-strong); }
  .dropzone {
    display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 56px 24px; border-radius: 18px;
    border: 2px dashed var(--line-strong); background: var(--panel); cursor: pointer; transition: border-color 0.15s, background 0.15s;
  }
  .dropzone:hover { border-color: var(--brand); background: color-mix(in srgb, var(--brand) 4%, var(--panel)); }
  .orb { width: 64px; height: 64px; border-radius: 20px; background: var(--glow); color: white; display: grid; place-items: center; box-shadow: 0 10px 30px rgba(250, 100, 3, 0.35); margin-bottom: 6px; }
  .hints { display: grid; grid-template-columns: repeat(4, 1fr); gap: 10px; }
  .hint { padding: 12px; display: flex; flex-direction: column; gap: 6px; align-items: flex-start; font-size: 12.5px; }
  .between { justify-content: space-between; }
  .wrap { flex-wrap: wrap; }
  .section { margin-top: 18px; }
  .group { font-size: 12px; text-transform: uppercase; letter-spacing: 0.06em; margin-top: 4px; }
  .targets { display: grid; grid-template-columns: repeat(auto-fill, minmax(104px, 1fr)); gap: 8px; }
  .target {
    display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding: 11px 12px; border-radius: 11px;
    border: 1px solid var(--line); background: var(--panel); cursor: pointer; box-shadow: var(--shadow); transition: transform 0.1s, border-color 0.1s;
  }
  .target strong { font-size: 15px; letter-spacing: 0.01em; }
  .target:hover { border-color: var(--brand); transform: translateY(-1px); }
  .tools { display: grid; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: 8px; }
  .tool { display: flex; gap: 10px; align-items: flex-start; text-align: left; padding: 11px 12px; border-radius: 11px; border: 1px solid var(--line); background: var(--panel); cursor: pointer; }
  .tool:hover { border-color: var(--brand); }
  .tool strong { display: block; }
  .ic { width: 32px; height: 32px; border-radius: 9px; background: var(--panel-2); color: var(--brand); display: grid; place-items: center; flex-shrink: 0; }
</style>
