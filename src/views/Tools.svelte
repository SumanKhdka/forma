<script lang="ts">
  import { app, ui, openTool, formatFor } from "../lib/state.svelte";
  import Icon from "../components/Icon.svelte";
  import type { Tool } from "../lib/api";

  const groups = $derived.by(() => {
    const map = new Map<string, Tool[]>();
    for (const t of app.catalog?.tools ?? []) map.set(t.group, [...(map.get(t.group) ?? []), t]);
    return [...map.entries()];
  });

  /** Carry over the Convert selection when it suits the tool. */
  function launch(t: Tool) {
    const fits = ui.files.length > 0 && ui.files.every((f) => {
      const fam = formatFor(f)?.family;
      return fam && t.families.includes(fam) && (!t.pdfOnly || f.toLowerCase().endsWith(".pdf"));
    });
    openTool(t.id, fits ? ui.files : []);
  }
</script>

<section class="page">
  <header>
    <h1>Tools</h1>
    <p class="muted">Twenty-six editors for pictures, video, audio and PDFs. Results are saved as new files — originals are never changed.</p>
  </header>
  {#each groups as [group, tools] (group)}
    <h2 class="section">{group}</h2>
    <div class="grid">
      {#each tools as t (t.id)}
        <button class="card tool" onclick={() => launch(t)}>
          <span class="ic"><Icon id={t.id} size={18} /></span>
          <strong>{t.name}</strong>
          <span class="small muted">{t.summary}</span>
          {#if t.usesFfmpeg && !app.info?.ffmpeg}<span class="badge warn">Needs FFmpeg</span>{/if}
        </button>
      {/each}
    </div>
  {/each}
</section>

<style>
  .page { max-width: 960px; margin: 0 auto; padding: 44px 32px 40px; display: flex; flex-direction: column; gap: 10px; }
  header { display: flex; flex-direction: column; gap: 6px; }
  .section { margin-top: 16px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 10px; }
  .tool { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; padding: 14px; text-align: left; cursor: pointer; transition: transform 0.1s, border-color 0.1s; }
  .tool:hover { border-color: var(--indigo); transform: translateY(-1px); }
  .ic { width: 36px; height: 36px; border-radius: 10px; background: var(--glow); color: white; display: grid; place-items: center; margin-bottom: 6px; }
  .warn { background: rgba(240, 160, 32, 0.14); color: var(--warn); margin-top: 4px; }
</style>
