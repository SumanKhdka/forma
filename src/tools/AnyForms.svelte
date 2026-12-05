<script lang="ts">
  import { api, bytes, clock, type FileInfo } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Segmented from "../components/Segmented.svelte";

  let { id, files, request = $bindable() }: { id: string; files: string[]; request: Record<string, unknown> | null } = $props();

  let infos = $state<FileInfo[]>([]);
  $effect(() => { Promise.all(files.map((f) => api.inspect(f))).then((i) => (infos = i)); });

  const media = $derived(infos.length > 0 && infos.every((i) => i.family === "movie" || i.family === "sound"));
  const hasVideo = $derived(infos.some((i) => i.family === "movie"));
  let maxHeight = $state(0);
  let tagMode = $state<"strip" | "edit">("strip");
  const strip = $derived(tagMode === "strip");
  let tags = $state({ title: "", artist: "", album: "", date: "", comment: "" });

  $effect(() => {
    if (!infos.length) return;
    const first = infos[0].details.reduce<Record<string, string>>((m, [k, v]) => ((m[k.toLowerCase()] = v), m), {});
    tags = { title: first.title ?? "", artist: first.artist ?? "", album: first.album ?? "", date: first.date ?? "", comment: first.comment ?? "" };
  });

  $effect(() => {
    if (id === "compress") request = { files, maxHeight: hasVideo && maxHeight ? maxHeight : null };
    else {
      const t = Object.fromEntries(Object.entries(tags).filter(([, v]) => v.trim() !== ""));
      request = { files, strip: media ? strip : true, tags: media && !strip ? t : {} };
    }
  });

  const squeeze = $derived(app.settings?.squeeze ?? "medium");
  const summary: Record<string, string> = {
    light: "Light: barely visible changes, modest savings.",
    medium: "Balanced: a good trade between size and quality.",
    strong: "Strong: smallest files, softer detail.",
  };
</script>

{#if id === "compress"}
  <div class="card box">
    <p>{summary[squeeze]} <span class="muted">Change the strength in Settings.</span></p>
    <p class="small muted">Pictures keep their format (PNG/TIFF/BMP become JPEG, or WebP when transparent). PDFs recompress large images. Audio becomes AAC/MP3; other files go into a ZIP.</p>
  </div>
  {#if hasVideo}
    <div class="field"><span>Video size</span>
      <Segmented bind:value={maxHeight} options={[[0, "Keep"], [1080, "1080p"], [720, "720p"], [480, "480p"]]} />
    </div>
  {/if}
  <table class="small">
    <tbody>
      {#each infos as i (i.path)}<tr><td class="ellipsis">{i.name}</td><td class="muted">{bytes(i.size)}</td></tr>{/each}
    </tbody>
  </table>
{:else}
  {#each infos.slice(0, 3) as i (i.path)}
    <div class="card box">
      <h3>{i.name}</h3>
      <table class="small">
        <tbody>
          <tr><td>Size</td><td>{bytes(i.size)}</td></tr>
          {#if i.width}<tr><td>Dimensions</td><td>{i.width} × {i.height}</td></tr>{/if}
          {#if i.duration}<tr><td>Duration</td><td>{clock(i.duration)}</td></tr>{/if}
          {#if i.pages}<tr><td>Pages</td><td>{i.pages}</td></tr>{/if}
          {#each i.details as [k, v] (k)}<tr><td>{k}</td><td class="sel">{v}</td></tr>{/each}
        </tbody>
      </table>
    </div>
  {/each}
  {#if media}
    <Segmented bind:value={tagMode} options={[["strip", "Remove all tags"], ["edit", "Edit tags"]]} />
    {#if !strip}
      <div class="tags">
        {#each Object.keys(tags) as k (k)}
          <label class="field"><span>{k[0].toUpperCase() + k.slice(1)}</span><input class="input" bind:value={tags[k as keyof typeof tags]} /></label>
        {/each}
      </div>
      <p class="small muted">Saved to a copy without re-encoding.</p>
    {/if}
  {:else}
    <p class="muted">Makes a clean copy without location, camera, author and other hidden details. Pictures keep their pixels exactly where possible.</p>
  {/if}
{/if}

<style>
  .box { padding: 14px 16px; display: flex; flex-direction: column; gap: 8px; }
  table { border-collapse: collapse; width: 100%; }
  td { padding: 4px 0; border-bottom: 1px solid var(--line); vertical-align: top; }
  td:first-child { width: 34%; color: var(--muted); padding-right: 12px; }
  .sel { user-select: text; -webkit-user-select: text; word-break: break-word; }
  .tags { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
</style>
